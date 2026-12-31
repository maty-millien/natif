use std::any::Any;
use std::cell::{Cell, RefCell};
use std::collections::{BTreeSet, HashMap};
use std::marker::PhantomData;
use std::mem::take;
use std::rc::Rc;

use crate::{Host, Id, Op, Store};

type Cleanup = Box<dyn FnOnce()>;

#[derive(Default)]
struct Runtime {
    last_id: Id,
    scope: Id,
    observer: Option<Id>,
    scopes: HashMap<Id, Scope>,
    values: HashMap<Id, Slot>,
    queue: BTreeSet<Id>,
    closing: Vec<Id>,
    ops: Vec<Op>,
    host: Option<Rc<dyn Host>>,
}

#[derive(Default)]
struct Scope {
    parent: Id,
    children: BTreeSet<Id>,
    cleanups: Vec<Cleanup>,
    effect: Option<Rc<dyn Fn()>>,
}

struct Slot {
    value: Rc<dyn Any>,
    readers: BTreeSet<Id>,
}

thread_local! {
    static RUNTIME: RefCell<Runtime> = RefCell::default();
    static BATCHING: Cell<bool> = const { Cell::new(false) };
}

fn with<R>(f: impl FnOnce(&mut Runtime) -> R) -> R {
    RUNTIME.with_borrow_mut(f)
}

pub fn reset(host: impl Host) {
    RUNTIME.replace(Runtime {
        host: Some(Rc::new(host)),
        ..Default::default()
    });
}

pub fn new_id() -> Id {
    with(|r| {
        r.last_id += 1;
        r.last_id
    })
}

pub fn send(op: Op) {
    with(|r| r.ops.push(op));
}

pub fn load(store: Store, key: &str) -> Option<String> {
    with(|r| r.host.clone())?.load(store, key)
}

pub fn save(store: Store, key: &str, value: Option<&str>) {
    if let Some(host) = with(|r| r.host.clone()) {
        host.save(store, key, value);
    }
}

pub fn batch<R>(f: impl FnOnce() -> R) -> R {
    if BATCHING.replace(true) {
        return f();
    }
    let result = f();
    while let Some(effect) = with(|r| r.queue.pop_first()) {
        run(effect);
    }
    with(|r| take(&mut r.closing)).into_iter().for_each(dispose);
    BATCHING.set(false);
    let (ops, host) = with(|r| (take(&mut r.ops), r.host.clone()));
    if let Some(host) = host.filter(|_| !ops.is_empty()) {
        host.apply(ops);
    }
    result
}

fn enter<R>(scope: Id, observer: Option<Id>, f: impl FnOnce() -> R) -> R {
    let previous = with(|r| {
        let previous = (r.scope, r.observer);
        (r.scope, r.observer) = (scope, observer);
        previous
    });
    let result = f();
    with(|r| (r.scope, r.observer) = previous);
    result
}

pub fn detached<R>(f: impl FnOnce() -> R) -> R {
    enter(0, None, f)
}

pub fn within<R>(scope: Id, f: impl FnOnce() -> R) -> R {
    enter(scope, None, f)
}

pub fn in_scope<T>(f: impl FnOnce(T)) -> impl FnOnce(T) {
    let scope = current_scope();
    move |value| {
        if scope == 0 || with(|r| r.scopes.contains_key(&scope)) {
            within(scope, || f(value));
        }
    }
}

pub fn current_scope() -> Id {
    with(|r| r.scope)
}

fn new_scope(effect: Option<Rc<dyn Fn()>>) -> Id {
    let id = new_id();
    with(|r| {
        let parent = r.scope;
        if let Some(scope) = r.scopes.get_mut(&parent) {
            scope.children.insert(id);
        }
        let scope = Scope {
            parent,
            effect,
            ..Default::default()
        };
        r.scopes.insert(id, scope);
    });
    id
}

pub fn scoped<R>(f: impl FnOnce() -> R) -> R {
    within(new_scope(None), f)
}

pub fn effect(f: impl Fn() + 'static) {
    run(new_scope(Some(Rc::new(f))));
}

fn run(id: Id) {
    if let Some(effect) = with(|r| r.scopes.get(&id)?.effect.clone()) {
        clear(id);
        enter(id, Some(id), || effect());
    }
}

pub fn on_cleanup(f: impl FnOnce() + 'static) {
    with(|r| {
        if let Some(scope) = r.scopes.get_mut(&r.scope) {
            scope.cleanups.push(Box::new(f));
        }
    });
}

fn clear(id: Id) {
    let Some((cleanups, children)) = with(|r| {
        let scope = r.scopes.get_mut(&id)?;
        Some((take(&mut scope.cleanups), take(&mut scope.children)))
    }) else {
        return;
    };
    cleanups.into_iter().for_each(|cleanup| cleanup());
    children.into_iter().for_each(dispose);
}

pub fn dispose(id: Id) {
    clear(id);
    with(|r| {
        let parent = r.scopes.remove(&id).map(|scope| scope.parent);
        if let Some(parent) = parent.and_then(|parent| r.scopes.get_mut(&parent)) {
            parent.children.remove(&id);
        }
    });
}

pub fn close(scope: Id) {
    batch(|| with(|r| r.closing.push(scope)));
}

pub struct State<T>(Id, PhantomData<T>);

impl<T> Copy for State<T> {}
impl<T> Clone for State<T> {
    fn clone(&self) -> Self {
        *self
    }
}

pub fn state<T: 'static>(value: T) -> State<T> {
    let id = new_id();
    let slot = Slot {
        value: Rc::new(value),
        readers: BTreeSet::new(),
    };
    with(|r| r.values.insert(id, slot));
    on_cleanup(move || drop(with(|r| r.values.remove(&id))));
    State(id, PhantomData)
}

impl<T: Clone + 'static> State<T> {
    pub fn get(self) -> T {
        with(|r| {
            if let (Some(observer), Some(slot)) = (r.observer, r.values.get_mut(&self.0))
                && slot.readers.insert(observer)
                && let Some(scope) = r.scopes.get_mut(&observer)
            {
                scope.cleanups.push(Box::new(move || {
                    with(|r| {
                        if let Some(slot) = r.values.get_mut(&self.0) {
                            slot.readers.remove(&observer);
                        }
                    })
                }));
            }
        });
        self.peek()
    }

    pub fn peek(self) -> T {
        let value = with(|r| r.values.get(&self.0).map(|slot| slot.value.clone()))
            .expect("this state was read after its page was closed");
        value
            .downcast_ref::<T>()
            .expect("this state was created with another type")
            .clone()
    }

    pub fn update(self, change: impl FnOnce(&mut T)) {
        if self.is_alive() {
            let mut value = self.peek();
            change(&mut value);
            self.replace(value);
        }
    }

    pub fn set(self, value: T)
    where
        T: PartialEq,
    {
        if self.is_alive() && self.peek() != value {
            self.replace(value);
        }
    }

    pub(crate) fn is_alive(self) -> bool {
        with(|r| r.values.contains_key(&self.0))
    }

    fn replace(self, value: T) {
        batch(|| {
            with(|r| {
                if let Some(slot) = r.values.get_mut(&self.0) {
                    slot.value = Rc::new(value);
                    r.queue.extend(&slot.readers);
                }
            })
        });
    }
}

#[test]
fn closed_pages_and_rows_are_freed() {
    use crate::api::*;

    fn page() -> impl View {
        let names = state(vec!["Ana", "Zoe"]);
        let loaded = query(get::<String>("https://example.com"));
        screen("Page").content((
            button("Remove", move || names.update(|names| names.truncate(1))),
            list(
                names,
                |name| *name,
                move |name| move || text(format!("{name} {}", names.get().len())),
            ),
            loaded.show(text),
        ))
    }
    let alive = || with(|r| (r.scopes.len(), r.values.len()));

    let app = crate::test::App::launch(|| {
        screen("Home").content(button("Open", || go(Page::new("/page".into(), page))))
    });
    let before = alive();
    for _ in 0..3 {
        app.tap("Open");
        app.expect("Zoe 2");
        app.tap("Remove");
        app.expect("Ana 1");
        app.expect_none("Zoe 2");
        app.back();
    }
    assert_eq!(alive(), before);
}
