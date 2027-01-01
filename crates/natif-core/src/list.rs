use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::hash::{Hash, Hasher};
use std::rc::Rc;

use fnv::FnvHasher;

use crate::data::empty_view;
use crate::node::{attach, create, edit, is_in_grid, read, screen_of};
use crate::runtime::{State, current_scope, effect, on_cleanup, scoped, send, state, within};
use crate::view::{AnyView, Value, View};
use crate::{Id, Kind, Op, Prop};

type Rows<T> = Rc<Vec<(u64, T)>>;

#[derive(Clone)]
pub struct List<T> {
    items: Rc<dyn Fn() -> Rows<T>>,
    row: Rc<dyn Fn(T) -> AnyView>,
    empty: Rc<dyn Fn() -> AnyView>,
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
        let (row, empty) = (self.row, self.empty);
        let content = move || match is_empty.get() {
            true => empty(),
            false => NativeList(rows, row.clone()).any(),
        };
        content.build(parent);
    }
}

struct NativeList<T>(State<Rows<T>>, Rc<dyn Fn(T) -> AnyView>);

impl<T: Clone + PartialEq + 'static> View for NativeList<T> {
    fn build(self, parent: Id) {
        let Self(rows, view) = self;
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
        effect(move || {
            let rows = rows.get();
            let keys: Vec<u64> = rows.iter().map(|(key, _)| *key).collect();
            if sent.replace(keys.clone()) != keys {
                send(Op::Rows(list, keys));
            }
            let shown: Vec<_> = shown.borrow().values().copied().collect();
            for (key, state) in shown {
                if let Some((_, item)) = rows.iter().find(|row| row.0 == key) {
                    state.set(item.clone());
                }
            }
        });

        let scope = current_scope();
        let build = move |index: usize| {
            let Some((key, item)) = rows.peek().get(index).cloned() else {
                return 0;
            };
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
