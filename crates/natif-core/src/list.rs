use std::cell::{Cell, RefCell};
use std::collections::{HashMap, HashSet};
use std::hash::{Hash, Hasher};
use std::rc::Rc;

use fnv::FnvHasher;

use crate::data::empty_view;
use crate::node::{attach, create, edit, is_in_grid, read, screen_of};
use crate::runtime::{State, current_scope, effect, on_cleanup, scoped, send, state, within};
use crate::task::after;
use crate::view::{AnyView, Value, View};
use crate::{Id, Kind, Op, Prop};

type Rows<T> = Rc<Vec<(u64, T)>>;

#[derive(Clone)]
pub struct List<T> {
    items: Rc<dyn Fn() -> Rows<T>>,
    row: Rc<dyn Fn(T) -> AnyView>,
    empty: Rc<dyn Fn() -> AnyView>,
    end: Rc<dyn Fn()>,
}

pub fn list<T: 'static, K: Hash, V: View>(
    items: impl Value<Vec<T>>,
    key: impl Fn(&T) -> K + 'static,
    row: impl Fn(T) -> V + 'static,
) -> List<T> {
    let items = move || {
        let mut seen = HashSet::new();
        let keyed = items
            .read()
            .into_iter()
            .map(|item| (hash(key(&item)), item));
        Rc::new(keyed.filter(|(key, _)| seen.insert(*key)).collect())
    };
    List {
        items: Rc::new(items),
        row: Rc::new(move |item| row(item).any()),
        empty: Rc::new(empty_view),
        end: Rc::new(|| {}),
    }
}

pub fn hash(value: impl Hash) -> u64 {
    let mut hasher = FnvHasher::default();
    value.hash(&mut hasher);
    hasher.finish() >> 1
}

impl<T> List<T> {
    pub fn empty<V: View>(mut self, view: impl Fn() -> V + 'static) -> Self {
        self.empty = Rc::new(move || view().any());
        self
    }

    pub fn on_end(mut self, action: impl Fn() + 'static) -> Self {
        self.end = Rc::new(action);
        self
    }
}

impl<T: Clone + PartialEq + 'static> View for List<T> {
    fn build(self, parent: Id) {
        let screen = screen_of(parent);
        let in_grid = is_in_grid(parent);
        edit(screen, |node| {
            node.lists += 1;
            node.scrolls_whole |= node.lists > 1 || in_grid;
            if node.scrolls_whole {
                send(Op::Set(screen, Prop::Scrolls(true)));
            }
        });
        on_cleanup(move || edit(screen, |node| node.lists -= 1));
        let rows = state(Rows::default());
        let is_empty = state(true);
        effect(move || {
            let items = (self.items)();
            is_empty.set(items.is_empty());
            rows.set(items);
        });
        let (row, empty, end) = (self.row, self.empty, self.end);
        let content = move || match is_empty.get() {
            true => empty(),
            false => NativeList(rows, row.clone(), end.clone()).any(),
        };
        content.build(parent);
    }
}

const NEAR_END: usize = 5;

struct NativeList<T>(State<Rows<T>>, Rc<dyn Fn(T) -> AnyView>, Rc<dyn Fn()>);

impl<T: Clone + PartialEq + 'static> View for NativeList<T> {
    fn build(self, parent: Id) {
        let Self(rows, view, end) = self;
        let list = create(Some(Kind::List), Some(parent));
        let screen = screen_of(parent);
        let scrolls_whole = read(screen, |node| Some(node.scrolls_whole));
        send(Op::Set(
            screen,
            Prop::Scrolls(scrolls_whole.unwrap_or_default()),
        ));
        on_cleanup(move || send(Op::Set(screen, Prop::Scrolls(true))));

        let built = Rc::new(RefCell::new(HashMap::<Id, (u64, State<T>)>::new()));
        let shown = built.clone();
        let sent = RefCell::new(vec![]);
        let scope = current_scope();
        let ended = Rc::new(Cell::new(false));
        let called = ended.clone();
        let reach_end = Rc::new(move || {
            if !called.replace(true) {
                let end = end.clone();
                within(scope, || after(0, move || end()));
            }
        });
        let reached = reach_end.clone();
        effect(move || {
            let rows = rows.get();
            let keys: Vec<u64> = rows.iter().map(|(key, _)| *key).collect();
            let shown: Vec<_> = shown.borrow().values().copied().collect();
            if sent.replace(keys.clone()) != keys {
                ended.set(false);
                let last = &keys[keys.len().saturating_sub(NEAR_END)..];
                if shown.iter().any(|(key, _)| last.contains(key)) {
                    reached();
                }
                send(Op::Rows(list, keys));
            }
            for (key, state) in shown {
                if let Some((_, item)) = rows.iter().find(|row| row.0 == key) {
                    state.set(item.clone());
                }
            }
        });

        let build = move |index: usize| {
            let items = rows.peek();
            let Some((key, item)) = items.get(index).cloned() else {
                return 0;
            };
            if index + NEAR_END >= items.len() {
                reach_end();
            }
            within(scope, || {
                scoped(|| {
                    let item = state(item);
                    let row = create(Some(Kind::Col), Some(list));
                    built.borrow_mut().insert(row, (key, item));
                    let (built, view) = (built.clone(), view.clone());
                    on_cleanup(move || {
                        built.borrow_mut().remove(&row);
                    });
                    (move || view(item.get())).build(row);
                    row
                })
            })
        };
        edit(list, |node| node.row = Some(Rc::new(build)));
        attach(list);
    }
}
