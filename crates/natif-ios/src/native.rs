use std::ptr::NonNull;

use block2::RcBlock;
use objc2::msg_send;
use objc2::runtime::{AnyClass, Bool};
use objc2_foundation::{NSInteger, NSString};

use natif_core::Id;

use crate::app::later;

type Receiver = fn(Id, Result<String, String>);

fn class() -> Option<&'static AnyClass> {
    AnyClass::get(c"NatifNative")
}

fn answer(id: Id, receiver: Receiver) -> RcBlock<dyn Fn(Bool, NonNull<NSString>)> {
    RcBlock::new(move |ok: Bool, text: NonNull<NSString>| {
        let text = unsafe { text.as_ref() }.to_string();
        let result = if ok.as_bool() { Ok(text) } else { Err(text) };
        later(move || receiver(id, result));
    })
}

fn missing(id: Id, name: &str, receiver: Receiver) {
    let error = format!("No native function or event is named {name}");
    later(move || receiver(id, Err(error)));
}

pub fn start() {
    if let Some(class) = AnyClass::get(c"NatifStart") {
        let _: () = unsafe { msg_send![class, start] };
    }
}

pub fn call(id: Id, name: &str, input: &str) {
    let Some(class) = class() else {
        return missing(id, name, natif_core::replied);
    };
    let (name, input) = (NSString::from_str(name), NSString::from_str(input));
    let done = answer(id, natif_core::replied);
    let _: () = unsafe { msg_send![class, call: &*name, input: &*input, done: &*done] };
}

pub fn listen(id: Id, name: &str, input: &str) {
    let Some(class) = class() else {
        return missing(id, name, natif_core::happened);
    };
    let (name, input) = (NSString::from_str(name), NSString::from_str(input));
    let send = answer(id, natif_core::happened);
    let id = id as NSInteger;
    let _: () = unsafe { msg_send![class, listen: id, name: &*name, input: &*input, send: &*send] };
}

pub fn stop(id: Id) {
    if let Some(class) = class() {
        let _: () = unsafe { msg_send![class, stop: id as NSInteger] };
    }
}
