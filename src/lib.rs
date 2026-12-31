use std::cell::{Cell, RefCell};

#[cfg_attr(target_os = "ios", path = "ios.rs")]
#[cfg_attr(target_os = "android", path = "android.rs")]
#[cfg_attr(target_arch = "wasm32", path = "web.rs")]
#[cfg(any(target_os = "ios", target_os = "android", target_arch = "wasm32"))]
mod host;
#[cfg(any(target_os = "ios", target_os = "android", target_arch = "wasm32"))]
pub use host::run;
#[cfg(not(any(target_os = "ios", target_os = "android", target_arch = "wasm32")))]
pub fn run<V: View>(app: fn() -> V) {
    start(|op| println!("{op:?}"), app);
}

#[derive(Debug, PartialEq)]
pub enum Op {
    Add(usize, Kind),
    Text(usize, String),
    Count(usize, usize),
}

#[derive(Debug, PartialEq)]
pub enum Kind {
    Title,
    Text,
    Button,
    List,
}

#[derive(Clone, Copy)]
enum Event {
    None,
    Tap(&'static dyn Fn()),
    Row(&'static dyn Fn(usize) -> String),
}

type Effect = &'static dyn Fn();

thread_local! {
    static HOST: Cell<&'static dyn Fn(Op)> = const { Cell::new(&|_| {}) };
    static EVENTS: RefCell<Vec<Event>> = const { RefCell::new(vec![]) };
    static CURRENT: Cell<Option<Effect>> = const { Cell::new(None) };
}

pub fn start<V: View>(host: impl Fn(Op) + 'static, app: fn() -> V) {
    HOST.set(leak(host));
    EVENTS.take();
    app().build();
}

pub fn tap(id: usize) {
    if let Event::Tap(action) = event(id) {
        action()
    }
}

pub fn row(id: usize, index: usize) -> String {
    match event(id) {
        Event::Row(row) => row(index),
        _ => String::new(),
    }
}

fn event(id: usize) -> Event {
    EVENTS.with_borrow(|events| events[id])
}

fn leak<T>(value: T) -> &'static T {
    Box::leak(Box::new(value))
}

fn send(op: Op) {
    HOST.get()(op)
}

fn add(kind: Kind, event: Event) -> usize {
    let id = EVENTS.with_borrow_mut(|e| {
        e.push(event);
        e.len() - 1
    });
    send(Op::Add(id, kind));
    id
}

fn watch(effect: Effect) {
    let previous = CURRENT.replace(Some(effect));
    effect();
    CURRENT.set(previous);
}

pub struct State<T: 'static>(&'static (RefCell<T>, RefCell<Vec<Effect>>));

impl<T> Copy for State<T> {}
impl<T> Clone for State<T> {
    fn clone(&self) -> Self {
        *self
    }
}

pub fn state<T>(value: T) -> State<T> {
    State(leak((RefCell::new(value), RefCell::default())))
}

impl<T: Clone> State<T> {
    pub fn get(self) -> T {
        if let Some(effect) = CURRENT.get() {
            let mut readers = self.0.1.borrow_mut();
            if !readers.iter().any(|r| std::ptr::addr_eq(*r, effect)) {
                readers.push(effect);
            }
        }
        self.0.0.borrow().clone()
    }

    pub fn update(self, change: impl FnOnce(&mut T)) {
        change(&mut self.0.0.borrow_mut());
        self.0.1.take().into_iter().for_each(watch);
    }
}

pub trait View {
    fn build(self);
}

impl<F: FnOnce()> View for F {
    fn build(self) {
        self()
    }
}

macro_rules! tuple_views {
    ($($name:ident)+) => {
        impl<$($name: View),+> View for ($($name,)+) {
            #[allow(non_snake_case)]
            fn build(self) {
                let ($($name,)+) = self;
                $($name.build();)+
            }
        }
    };
}
tuple_views!(A);
tuple_views!(A B);
tuple_views!(A B C);
tuple_views!(A B C D);

pub trait Content: 'static {
    fn read(&self) -> String;
}

impl Content for &'static str {
    fn read(&self) -> String {
        self.to_string()
    }
}

impl<F: Fn() -> String + 'static> Content for F {
    fn read(&self) -> String {
        self()
    }
}

fn label(kind: Kind, content: impl Content, event: Event) {
    let id = add(kind, event);
    watch(leak(move || send(Op::Text(id, content.read()))));
}

pub fn screen(title: impl Content, content: impl View) -> impl View {
    move || {
        label(Kind::Title, title, Event::None);
        content.build();
    }
}

pub fn text(content: impl Content) -> impl View {
    move || label(Kind::Text, content, Event::None)
}

pub fn button(content: impl Content, action: impl Fn() + 'static) -> impl View {
    move || label(Kind::Button, content, Event::Tap(leak(action)))
}

pub fn list(
    count: impl Fn() -> usize + 'static,
    row: impl Fn(usize) -> String + 'static,
) -> impl View {
    move || {
        let id = add(Kind::List, Event::Row(leak(row)));
        watch(leak(move || send(Op::Count(id, count()))));
    }
}

#[macro_export]
macro_rules! main {
    ($app:path) => {
        #[cfg(target_os = "android")]
        #[unsafe(no_mangle)]
        pub extern "C" fn kit_main() {
            $crate::run($app)
        }
        #[cfg(not(target_os = "android"))]
        pub fn main() {
            $crate::run($app)
        }
    };
}

#[test]
fn only_readers_update() {
    let ops: &'static RefCell<Vec<Op>> = leak(RefCell::default());
    start(
        |op| ops.borrow_mut().push(op),
        || {
            let n = state(1);
            screen(
                "T",
                (
                    text(move || n.get().to_string()),
                    button("+", move || n.update(|n| *n += 1)),
                    list(move || n.get(), |i| i.to_string()),
                ),
            )
        },
    );
    ops.take();
    tap(2);
    assert_eq!(ops.take(), [Op::Text(1, "2".into()), Op::Count(3, 2)]);
    assert_eq!(row(3, 7), "7");
}
