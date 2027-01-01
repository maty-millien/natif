use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use base64::{Engine, prelude::BASE64_STANDARD};
use serde::{Deserialize, Deserializer, Serialize, Serializer, de::DeserializeOwned, de::Error};

use crate::runtime::{batch, current_scope, new_id, on_cleanup, send, within};
use crate::task::reply;
use crate::{Id, Op};

type Listener = Rc<dyn Fn(Result<String, String>)>;

thread_local! {
    static LISTENERS: RefCell<HashMap<Id, Listener>> = RefCell::default();
}

pub fn reset() {
    LISTENERS.take();
}

#[cfg(feature = "live")]
pub fn stop_all() {
    for id in LISTENERS.take().into_keys() {
        send(Op::Unlisten(id));
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Bytes(pub Vec<u8>);

impl Serialize for Bytes {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(&BASE64_STANDARD.encode(&self.0))
    }
}

impl<'de> Deserialize<'de> for Bytes {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let text = String::deserialize(deserializer)?;
        let bytes = BASE64_STANDARD.decode(text).map_err(D::Error::custom)?;
        Ok(Self(bytes))
    }
}

pub fn encode(value: &impl Serialize) -> String {
    serde_json::to_string(value)
        .expect("the value cannot be written in JSON. The keys of a map must be texts or numbers")
}

pub fn decode<T: DeserializeOwned>(text: &str) -> Result<T, String> {
    serde_json::from_str(text).map_err(|error| format!("{text} could not be read: {error}"))
}

pub async fn call_native<T: DeserializeOwned>(
    name: &str,
    input: impl Serialize,
) -> Result<T, String> {
    let input = encode(&input);
    decode(&reply(|id| Op::Call(id, name.into(), input)).await?)
}

pub fn listen_native<T: DeserializeOwned>(
    name: &str,
    input: impl Serialize,
    action: impl Fn(Result<T, String>) + 'static,
) {
    let (id, scope) = (new_id(), current_scope());
    let listener = move |event: Result<String, String>| {
        within(scope, || action(event.and_then(|event| decode(&event))));
    };
    LISTENERS.with_borrow_mut(|listeners| listeners.insert(id, Rc::new(listener)));
    on_cleanup(move || {
        LISTENERS.with_borrow_mut(|listeners| listeners.remove(&id));
        send(Op::Unlisten(id));
    });
    batch(|| send(Op::Listen(id, name.into(), encode(&input))));
}

pub fn happened(id: Id, event: Result<String, String>) {
    if let Some(listener) = LISTENERS.with_borrow(|listeners| listeners.get(&id).cloned()) {
        batch(|| listener(event));
    }
}
