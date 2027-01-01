use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use crate::runtime::{
    State, batch, close, current_scope, effect, new_id, on_cleanup, send, within,
};
use crate::{Id, Kind, Op, Prop, Touch, view::Value};

#[derive(Default)]
pub struct Node {
    pub kind: Option<Kind>,
    parent: Option<Id>,
    children: Vec<Id>,
    pub scope: Id,
    pub tap: Option<Rc<dyn Fn()>>,
    pub input: Option<Rc<dyn Fn(String)>>,
    pub value: Option<Rc<dyn Fn() -> String>>,
    pub focus: Vec<Rc<dyn Fn(bool)>>,
    pub pull: Option<Rc<dyn Fn()>>,
    pub double_tap: Option<Rc<dyn Fn()>>,
    pub long_press: Option<Rc<dyn Fn()>>,
    pub touches: Option<State<Vec<Touch>>>,
    pub enabled: Option<Rc<dyn Fn() -> bool>>,
    pub toggle: Option<Rc<dyn Fn(bool)>>,
    pub choose: Option<Rc<dyn Fn(usize)>>,
    pub slide: Option<Rc<dyn Fn(f64)>>,
    pub range: Option<(f64, f64)>,
    pub row: Option<Rc<dyn Fn(usize) -> Id>>,
    pub lists: usize,
    pub scrolls_whole: bool,
}

type Nodes = HashMap<Id, Node>;

thread_local! {
    static NODES: RefCell<Nodes> = RefCell::default();
}

pub fn reset() {
    NODES.take();
}

pub fn read<R>(id: Id, f: impl FnOnce(&Node) -> Option<R>) -> Option<R> {
    NODES.with_borrow(|nodes| f(nodes.get(&id)?))
}

pub fn edit(id: Id, f: impl FnOnce(&mut Node)) {
    NODES.with_borrow_mut(|nodes| nodes.get_mut(&id).map(f));
}

pub type Action = Rc<dyn Fn()>;

pub fn act_on(id: Id, actions: Vec<Option<Action>>) {
    let choose = move |index: usize| {
        if let Some(Some(action)) = actions.get(index) {
            action();
        }
    };
    edit(id, |node| node.choose = Some(Rc::new(choose)));
}

type Change = Rc<dyn Fn(String)>;

pub fn wrap_input(id: Id, wrap: impl FnOnce(Change) -> Change) {
    edit(id, |node| node.input = node.input.take().map(wrap));
}

pub fn undo(id: Id, prop: Prop) {
    on_cleanup(move || {
        if read(id, |node| node.kind).is_some() {
            send(Op::Set(id, prop));
        }
    });
}

pub fn path(id: Id) -> Vec<usize> {
    let Some(parent) = read(id, |node| node.parent) else {
        return vec![];
    };
    let index = read(parent, |node| {
        node.children.iter().position(|child| *child == id)
    });
    let mut path = path(parent);
    path.push(index.unwrap_or_default());
    path
}

pub fn create(kind: Option<Kind>, parent: Option<Id>) -> Id {
    let id = new_id();
    let node = Node {
        kind,
        parent,
        scope: current_scope(),
        ..Default::default()
    };
    NODES.with_borrow_mut(|nodes| nodes.insert(id, node));
    if let Some(kind) = kind {
        send(Op::Create(id, kind));
    }
    on_cleanup(move || remove(id));
    id
}

pub fn attach(id: Id) {
    NODES.with_borrow_mut(|nodes| {
        if let Some(parent) = nodes[&id].parent.and_then(|parent| nodes.get_mut(&parent)) {
            parent.children.push(id);
        }
        if nodes[&id].kind.is_some() {
            let (parent, index) = position(nodes, id);
            send(Op::Insert {
                parent,
                child: id,
                index,
            });
        }
    });
}

fn position(nodes: &Nodes, id: Id) -> (Id, usize) {
    let parent = nodes[&id].parent.unwrap_or_default();
    let before = nodes[&parent]
        .children
        .iter()
        .take_while(|child| **child != id);
    let index = before.map(|child| visible(nodes, *child).len()).sum();
    if nodes[&parent].kind.is_some() {
        return (parent, index);
    }
    let (parent, start) = position(nodes, parent);
    (parent, start + index)
}

fn visible(nodes: &Nodes, id: Id) -> Vec<Id> {
    match &nodes[&id] {
        Node { kind: Some(_), .. } => vec![id],
        group => group
            .children
            .iter()
            .flat_map(|child| visible(nodes, *child))
            .collect(),
    }
}

fn remove(id: Id) {
    NODES.with_borrow_mut(|nodes| {
        let parent = nodes[&id].parent;
        if parent.is_none_or(|parent| nodes.contains_key(&parent)) {
            for id in visible(nodes, id) {
                send(Op::Remove(id));
            }
        }
        nodes.remove(&id);
        if let Some(parent) = parent.and_then(|parent| nodes.get_mut(&parent)) {
            parent.children.retain(|child| *child != id);
        }
    });
}

pub fn free(id: Id) {
    if let Some(scope) = read(id, |node| Some(node.scope)) {
        close(scope);
    }
}

pub fn screen_of(id: Id) -> Id {
    let parent = read(id, |node| {
        node.parent.filter(|_| node.kind != Some(Kind::Screen))
    });
    parent.map_or(id, screen_of)
}

pub fn is_in_row(id: Id) -> bool {
    let Some(parent) = read(id, |node| node.parent) else {
        return false;
    };
    match read(parent, |node| node.kind) {
        Some(kind) => kind == Kind::Row,
        None => is_in_row(parent),
    }
}

pub fn is_in_grid(id: Id) -> bool {
    let found = read(id, |node| {
        Some(node.kind == Some(Kind::Grid) || node.parent.is_some_and(is_in_grid))
    });
    found.unwrap_or_default()
}

pub fn bind<T: 'static>(id: Id, value: impl Value<T>, prop: fn(T) -> Prop) {
    let sent = RefCell::new(None);
    effect(move || {
        let prop = prop(value.read());
        if sent.replace(Some(prop.clone())).as_ref() != Some(&prop) {
            send(Op::Set(id, prop));
        }
    });
}

pub fn handle<F>(id: Id, handler: fn(&Node) -> Option<F>, call: impl FnOnce(F)) {
    if let Some(handler) = read(id, handler) {
        let page = read(screen_of(id), |node| Some(node.scope));
        batch(|| within(page.unwrap_or_default(), || call(handler)));
    }
}
