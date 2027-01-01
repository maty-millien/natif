use std::cell::{Cell, RefCell};
use std::collections::{HashMap, HashSet};
use std::hash::{Hash, Hasher};
use std::rc::Rc;

use fnv::FnvHasher;

use crate::data::empty_view;
use crate::message::log_warning;
use crate::node::{Action, act_on, attach, bind, create, edit, is_in_grid, read, screen_of};
use crate::runtime::{
    State, current_scope, effect, later, on_cleanup, scoped, send, state, within,
};
use crate::style::{
    Color,
    colors::{Accent, Danger},
};
use crate::task::after;
use crate::view::{AnyView, Value, View};
use crate::{Group, Icon, Id, Kind, Op, Prop, ScrollTo, protocol};

type Rows<T> = Rc<Vec<(u64, Option<T>)>>;
type Title<T> = Rc<dyn Fn(&T) -> String>;

#[derive(Clone)]
pub struct List<T> {
    items: Rc<dyn Fn() -> Vec<(u64, T)>>,
    row: Rc<dyn Fn(T) -> AnyView>,
    empty: Rc<dyn Fn() -> AnyView>,
    ends: Vec<Rc<dyn Fn()>>,
    waits_for: Rc<dyn Fn() -> Option<AnyView>>,
    more: Option<More>,
    group: Option<Title<T>>,
    swipes: Option<Rc<dyn Fn(T) -> Vec<Swipe>>>,
    scroller: Option<Scroller>,
}

#[derive(Clone)]
struct More {
    key: Rc<dyn Fn() -> Option<u64>>,
    row: Rc<dyn Fn() -> AnyView>,
}

pub struct Swipe {
    title: String,
    icon: Icon,
    color: Color,
    at_start: bool,
    action: Action,
}

pub fn swipe(title: impl Into<String>, icon: Icon, action: impl Fn() + 'static) -> Swipe {
    Swipe {
        title: title.into(),
        icon,
        color: Accent,
        at_start: false,
        action: Rc::new(action),
    }
}

impl Swipe {
    pub fn danger(self) -> Self {
        self.color(Danger)
    }

    pub fn color(self, color: Color) -> Self {
        Self { color, ..self }
    }

    pub fn at_start(self) -> Self {
        Self {
            at_start: true,
            ..self
        }
    }
}

#[derive(Clone)]
struct Target {
    id: Id,
    row: Rc<dyn Fn(u64) -> Option<usize>>,
}

#[derive(Clone, Copy)]
pub struct Scroller(State<Option<Target>>);

pub fn scroller() -> Scroller {
    Scroller(state(None))
}

impl Scroller {
    pub fn to_top(self) {
        self.scroll(|_| Some(ScrollTo::Top));
    }

    pub fn to_end(self) {
        self.scroll(|_| Some(ScrollTo::End));
    }

    pub fn to(self, key: &impl Hash) {
        let key = hash(key);
        self.scroll(move |target| (target.row)(key).map(ScrollTo::Row));
    }

    fn scroll(self, find: impl FnOnce(&Target) -> Option<ScrollTo> + 'static) {
        later(move || {
            if !self.0.is_alive() {
                return;
            }
            let Some(target) = self.0.peek() else {
                return;
            };
            match find(&target) {
                Some(place) => send(Op::Scroll(target.id, place)),
                None => log_warning("No row to scroll to has this key, with this type."),
            }
        });
    }

    pub(crate) fn follow(self, id: Id, row: impl Fn(u64) -> Option<usize> + 'static) {
        let row = Rc::new(row);
        self.0.update(|target| *target = Some(Target { id, row }));
        on_cleanup(move || {
            let is_last = |target: &Target| target.id == id;
            if self.0.is_alive() && self.0.peek().as_ref().is_some_and(is_last) {
                self.0.update(|target| *target = None);
            }
        });
    }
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
        keyed.filter(|(key, _)| seen.insert(*key)).collect()
    };
    List {
        items: Rc::new(items),
        row: Rc::new(move |item| row(item).any()),
        empty: Rc::new(empty_view),
        ends: vec![],
        waits_for: Rc::new(|| None),
        more: None,
        group: None,
        swipes: None,
        scroller: None,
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
        self.ends.push(Rc::new(action));
        self
    }

    pub(crate) fn waits_for(mut self, view: impl Fn() -> Option<AnyView> + 'static) -> Self {
        self.waits_for = Rc::new(view);
        self
    }

    pub(crate) fn with_more(
        mut self,
        key: impl Fn() -> Option<u64> + 'static,
        row: impl Fn() -> AnyView + 'static,
    ) -> Self {
        let (key, row) = (Rc::new(key), Rc::new(row));
        self.more = Some(More { key, row });
        self
    }

    pub fn groups<S: Into<String>>(mut self, title: impl Fn(&T) -> S + 'static) -> Self {
        self.group = Some(Rc::new(move |item| title(item).into()));
        self
    }

    pub fn swipes(mut self, swipes: impl Fn(T) -> Vec<Swipe> + 'static) -> Self {
        self.swipes = Some(Rc::new(swipes));
        self
    }

    pub fn scroller(mut self, scroller: Scroller) -> Self {
        self.scroller = Some(scroller);
        self
    }
}

impl From<Swipe> for protocol::Swipe {
    fn from(swipe: Swipe) -> Self {
        Self {
            title: swipe.title,
            icon: swipe.icon,
            color: swipe.color.rgb(),
            at_start: swipe.at_start,
        }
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
        let (items, more) = (self.items.clone(), self.more.clone());
        effect(move || {
            let items = items().into_iter().map(|(key, item)| (key, Some(item)));
            let more = more.as_ref().and_then(|more| (more.key)());
            let all: Vec<_> = items.chain(more.map(|key| (key, None))).collect();
            is_empty.set(all.is_empty());
            rows.set(Rc::new(all));
        });
        let content = move || match (self.waits_for)() {
            Some(view) => view,
            None if is_empty.get() => (self.empty)(),
            None => NativeList(rows, self.clone()).any(),
        };
        content.build(parent);
    }
}

const NEAR_END: usize = 5;

struct NativeList<T>(State<Rows<T>>, List<T>);

fn grouped<T>(rows: &[(u64, Option<T>)], title: &dyn Fn(&T) -> String) -> Vec<Group> {
    let mut groups: Vec<Group> = vec![];
    for (start, (_, item)) in rows.iter().enumerate() {
        let Some(item) = item else {
            continue;
        };
        let title = title(item);
        if groups.last().is_none_or(|group| group.title != title) {
            groups.push(Group { title, start });
        }
    }
    groups
}

impl<T: Clone + PartialEq + 'static> View for NativeList<T> {
    fn build(self, parent: Id) {
        let Self(rows, list) = self;
        let List {
            row: view,
            ends,
            more,
            group,
            swipes,
            scroller,
            ..
        } = list;
        let list = create(Some(Kind::List), Some(parent));
        let screen = screen_of(parent);
        let scrolls_whole = read(screen, |node| Some(node.scrolls_whole));
        send(Op::Set(
            screen,
            Prop::Scrolls(scrolls_whole.unwrap_or_default()),
        ));
        on_cleanup(move || send(Op::Set(screen, Prop::Scrolls(true))));

        let built = Rc::new(RefCell::new(HashMap::<Id, (u64, State<Option<T>>)>::new()));
        let shown = built.clone();
        let sent = RefCell::new(vec![]);
        let scope = current_scope();
        let ended = Rc::new(Cell::new(false));
        let called = ended.clone();
        let reach_end = Rc::new(move || {
            if !called.replace(true) {
                let ends = ends.clone();
                within(scope, || {
                    after(0, move || ends.iter().for_each(|end| end()))
                });
            }
        });
        let reached = reach_end.clone();
        if let Some(group) = group {
            let groups = move || grouped(&rows.get(), &*group);
            bind(list, groups, Prop::Groups);
        }
        if let Some(scroller) = scroller {
            scroller.follow(list, move |key| {
                rows.peek().iter().position(|(known, _)| *known == key)
            });
        }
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
                    let (built, view, more) = (built.clone(), view.clone(), more.clone());
                    on_cleanup(move || {
                        built.borrow_mut().remove(&row);
                    });
                    if let Some(swipes) = swipes.clone() {
                        let swipes = move || {
                            let swipes = item.get().map(&*swipes).unwrap_or_default();
                            let actions = swipes.iter().map(|swipe| Some(swipe.action.clone()));
                            act_on(row, actions.collect());
                            swipes
                        };
                        bind(row, swipes, |swipes: Vec<Swipe>| {
                            Prop::Swipes(swipes.into_iter().map(Into::into).collect())
                        });
                    }
                    let view = move || match item.get() {
                        Some(item) => Some(view(item)),
                        None => more.as_ref().map(|more| (more.row)()),
                    };
                    view.build(row);
                    row
                })
            })
        };
        edit(list, |node| node.row = Some(Rc::new(build)));
        attach(list);
    }
}
