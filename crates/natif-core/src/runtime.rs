use std::any::Any;
use std::cell::{Cell, RefCell};
use std::collections::{BTreeSet, HashMap};
use std::marker::PhantomData;
use std::mem::take;
use std::pin::Pin;
use std::rc::Rc;
use std::sync::Arc;
use std::task::{Context, Wake};

use crate::{Host, Id, Op, Store};

type Cleanup = Box<dyn FnOnce()>;

#[derive(Default)]
struct Runtime {
    last_id: Id,
    scope: Id,
    observer: Option<Id>,
    scopes: HashMap<Id, Scope>,
    values: HashMap<Id, Slot>,
    tasks: HashMap<Id, Task>,
    queue: BTreeSet<Id>,
    closing: Vec<Id>,
    late: Vec<Cleanup>,
    ops: Vec<Op>,
    host: Option<Rc<dyn Host>>,
}

#[derive(Default)]
struct Scope {
    parent: Id,
    children: BTreeSet<Id>,
    closers: Vec<Cleanup>,
    cleanups: Vec<Cleanup>,
    effect: Option<Rc<dyn Fn()>>,
}

struct Slot {
    value: Rc<dyn Any>,
    readers: BTreeSet<Id>,
}

struct Task {
    scope: Id,
    alarm: Arc<Alarm>,
    future: Option<Pin<Box<dyn Future<Output = ()>>>>,
}

struct Alarm(Id, Arc<dyn Fn(Id) + Send + Sync>);

impl Wake for Alarm {
    fn wake(self: Arc<Self>) {
        (self.1)(self.0);
    }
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

#[cfg(feature = "live")]
pub fn is_running() -> bool {
    with(|r| r.host.is_some())
}

#[cfg(feature = "live")]
pub fn restart() {
    with(|r| {
        *r = Runtime {
            last_id: r.last_id,
            host: r.host.take(),
            ..Default::default()
        }
    });
}

#[cfg(feature = "live")]
pub fn path(scope: Id) -> (Id, Vec<usize>) {
    with(|r| {
        let (mut root, mut path) = (scope, vec![]);
        while let Some(parent) = r.scopes.get(&root).map(|scope| scope.parent)
            && let Some(scope) = r.scopes.get(&parent)
        {
            path.push(scope.children.range(..root).count());
            root = parent;
        }
        (root, path)
    })
}

#[cfg(feature = "live")]
pub fn value(id: Id) -> Option<Rc<dyn Any>> {
    with(|r| Some(r.values.get(&id)?.value.clone()))
}

pub fn host() -> Option<Rc<dyn Host>> {
    with(|r| r.host.clone())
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
    host()?.load(store, key)
}

pub fn save(store: Store, key: &str, value: Option<&str>) {
    if let Some(host) = host() {
        host.save(store, key, value);
    }
}

pub fn batch<R>(f: impl FnOnce() -> R) -> R {
    if BATCHING.replace(true) {
        return f();
    }
    let result = f();
    loop {
        if let Some(effect) = with(|r| r.queue.pop_first()) {
            run(effect);
        } else if let Some(scope) = with(|r| r.closing.pop()) {
            leave(scope);
            dispose(scope);
        } else {
            let late = with(|r| take(&mut r.late));
            if late.is_empty() {
                break;
            }
            late.into_iter().for_each(|action| action());
        }
    }
    BATCHING.set(false);
    let (ops, host) = with(|r| (take(&mut r.ops), r.host.clone()));
    if let Some(host) = host.filter(|_| !ops.is_empty()) {
        host.apply(ops);
    }
    result
}

pub fn later(action: impl FnOnce() + 'static) {
    batch(|| with(|r| r.late.push(Box::new(action))));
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

pub fn nearest<T>(find: impl Fn(Id) -> Option<T>) -> Option<T> {
    let mut scope = current_scope();
    loop {
        if let Some(found) = find(scope) {
            return Some(found);
        }
        scope = with(|r| r.scopes.get(&scope).map(|scope| scope.parent))?;
    }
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
        leave(id);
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

pub fn on_close(f: impl FnOnce() + 'static) {
    with(|r| {
        if let Some(scope) = r.scopes.get_mut(&r.scope) {
            scope.closers.push(Box::new(f));
        }
    });
}

fn leave(id: Id) {
    let Some((closers, children)) = with(|r| {
        let scope = r.scopes.get_mut(&id)?;
        Some((take(&mut scope.closers), scope.children.clone()))
    }) else {
        return;
    };
    children.into_iter().for_each(leave);
    closers.into_iter().for_each(|closer| within(id, closer));
}

pub fn spawn(future: impl Future<Output = ()> + 'static) {
    let Some(host) = host() else {
        return;
    };
    let id = new_id();
    let task = Task {
        scope: current_scope(),
        alarm: Arc::new(Alarm(id, host.waker())),
        future: Some(Box::pin(future)),
    };
    with(|r| r.tasks.insert(id, task));
    on_cleanup(move || drop(with(|r| r.tasks.remove(&id))));
    woken(id);
}

pub fn woken(id: Id) {
    let Some((scope, alarm, mut future)) = with(|r| {
        let task = r.tasks.get_mut(&id)?;
        Some((task.scope, task.alarm.clone(), task.future.take()?))
    }) else {
        return;
    };
    batch(|| {
        let waker = alarm.into();
        let mut context = Context::from_waker(&waker);
        if within(scope, || future.as_mut().poll(&mut context)).is_ready() {
            with(|r| r.tasks.remove(&id));
        } else {
            let stopped = with(|r| match r.tasks.get_mut(&id) {
                Some(task) => task.future.replace(future),
                None => Some(future),
            });
            drop(stopped);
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

#[cfg(feature = "live")]
impl<T> State<T> {
    pub(crate) fn id(self) -> Id {
        self.0
    }
}

pub fn state<T: 'static>(value: T) -> State<T> {
    insert(Rc::new(value))
}

pub fn insert<T: 'static>(value: Rc<dyn Any>) -> State<T> {
    let id = new_id();
    let slot = Slot {
        value,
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
            .expect("this state was read after its page or its view was closed. Create it in a place that stays open longer, or use saved(...)");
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
