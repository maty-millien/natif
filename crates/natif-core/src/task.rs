use std::cell::RefCell;
use std::future::poll_fn;
use std::mem::transmute;
use std::rc::Rc;
use std::task::{Poll, Waker};

use serde::{Deserialize, Serialize, de::DeserializeOwned};

use crate::device::request;
use crate::message::guard;
use crate::runtime::{State, current_scope, effect, spawn, state, within};
use crate::view::Value;
use crate::{Id, Op};

pub async fn answer<T: 'static>(start: impl FnOnce(Box<dyn FnOnce(T)>)) -> T {
    let slot = Rc::new(RefCell::new((None, None::<Waker>)));
    let filled = slot.clone();
    start(Box::new(move |reply| {
        let (answer, waker) = &mut *filled.borrow_mut();
        *answer = Some(reply);
        waker.take().into_iter().for_each(Waker::wake);
    }));
    poll_fn(move |context| {
        let (answer, waker) = &mut *slot.borrow_mut();
        *waker = Some(context.waker().clone());
        answer.take().map_or(Poll::Pending, Poll::Ready)
    })
    .await
}

pub async fn reply(op: impl FnOnce(Id) -> Op) -> Result<String, String> {
    answer(|done| request(op, done)).await
}

pub async fn sleep(milliseconds: u32) {
    let _ = reply(|id| Op::Wait(id, milliseconds)).await;
}

pub fn after(milliseconds: u32, action: impl FnOnce() + 'static) {
    spawn(async move {
        sleep(milliseconds).await;
        action();
    });
}

pub fn debounced<T: Clone + PartialEq + 'static>(
    value: impl Value<T>,
    milliseconds: u32,
) -> State<T> {
    let settled = state(within(current_scope(), || value.read()));
    effect(move || {
        let value = value.read();
        after(milliseconds, move || settled.set(value));
    });
    settled
}

pub fn every(milliseconds: u32, action: impl Fn() + 'static) {
    spawn(async move {
        loop {
            sleep(milliseconds).await;
            action();
        }
    });
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Work {
    run: usize,
    function: usize,
    input: String,
}

impl Work {
    fn new<I: Serialize + DeserializeOwned, O: Serialize>(function: fn(I) -> O, input: &I) -> Self {
        Self {
            run: run::<I, O> as *const () as usize,
            function: function as usize,
            input: serde_json::to_string(input).expect("the input cannot be written in JSON"),
        }
    }

    pub fn run(&self) -> String {
        let run = unsafe { transmute::<usize, fn(usize, &str) -> String>(self.run) };
        guard(|| run(self.function, &self.input))
    }
}

fn run<I: DeserializeOwned, O: Serialize>(function: usize, input: &str) -> String {
    let function = unsafe { transmute::<usize, fn(I) -> O>(function) };
    let input = serde_json::from_str(input).expect("the input cannot be read from JSON");
    serde_json::to_string(&function(input)).expect("the result cannot be written in JSON")
}

pub async fn background<I, O>(function: fn(I) -> O, input: I) -> O
where
    I: Serialize + DeserializeOwned,
    O: Serialize + DeserializeOwned,
{
    let work = Work::new(function, &input);
    let result = reply(|id| Op::Work(id, work)).await;
    let result = result.expect("the background work failed");
    serde_json::from_str(&result).expect("the result cannot be read from JSON")
}
