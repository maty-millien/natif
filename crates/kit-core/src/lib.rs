mod state;
mod view;

use std::cell::{Cell, RefCell};

pub use state::{State, state};
pub use view::{Content, View, button, list, screen, text};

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

thread_local! {
    static HOST: Cell<&'static dyn Fn(Op)> = const { Cell::new(&|_| {}) };
    static EVENTS: RefCell<Vec<Event>> = const { RefCell::new(vec![]) };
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
