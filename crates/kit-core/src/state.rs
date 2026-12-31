use std::cell::{Cell, RefCell};

use crate::leak;

type Effect = &'static dyn Fn();

thread_local! {
    static CURRENT: Cell<Option<Effect>> = const { Cell::new(None) };
}

pub(crate) fn watch(effect: Effect) {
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
