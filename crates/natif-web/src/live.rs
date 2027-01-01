use natif_core::{Store, live};
use web_sys::Event;

use crate::{listen, storage};

const KEY: &str = "natif-live";

pub fn recall() {
    let Some((window, storage)) = web_sys::window().zip(storage(Store::Secret)) else {
        return;
    };
    if let Ok(Some(text)) = storage.get_item(KEY) {
        let _ = storage.remove_item(KEY);
        live::read(&text);
    }
    listen(&window, "keep", move |_: Event| {
        let _ = storage.set_item(KEY, &live::write());
    });
}
