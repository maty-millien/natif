#![cfg(target_arch = "wasm32")]

use kit_core::{Kind, Op, View};
use wasm_bindgen::prelude::*;
use web_sys::{Document, Element, HtmlElement};

const BATCH: u32 = 100;

pub fn run<V: View>(app: fn() -> V) {
    let document = web_sys::window().unwrap().document().unwrap();
    kit_core::start(move |op| apply(&document, op), app);
}

fn apply(document: &Document, op: Op) {
    let find = |id: usize| -> HtmlElement {
        document
            .get_element_by_id(&id.to_string())
            .unwrap()
            .unchecked_into()
    };
    match op {
        Op::Add(id, kind) => {
            let tag = match kind {
                Kind::Title => "h1",
                Kind::Text => "p",
                Kind::Button => "button",
                Kind::List => "ul",
            };
            let element = append(&document.body().unwrap(), tag);
            element.set_id(&id.to_string());
            if kind == Kind::Button {
                let click = Closure::<dyn Fn()>::new(move || kit_core::tap(id)).into_js_value();
                element.set_onclick(Some(click.unchecked_ref()));
            }
        }
        Op::Text(id, text) => {
            let element = find(id);
            element.set_text_content(Some(&text));
            if element.tag_name() == "H1" {
                document.set_title(&text);
            }
        }
        Op::Count(id, count) => {
            let list = find(id);
            let loaded = list.child_element_count().max(BATCH);
            list.set_text_content(None);
            add_rows(&list, id, count, loaded);
            let scrolled = list.clone();
            let scroll = Closure::<dyn Fn()>::new(move || {
                let below =
                    scrolled.scroll_height() - scrolled.scroll_top() - scrolled.client_height();
                if below < 2000 {
                    add_rows(&scrolled, id, count, BATCH);
                }
            });
            list.set_onscroll(Some(scroll.into_js_value().unchecked_ref()));
        }
    }
}

fn add_rows(list: &Element, id: usize, count: usize, more: u32) {
    let loaded = list.child_element_count() as usize;
    for index in loaded..count.min(loaded + more as usize) {
        append(list, "li").set_text_content(Some(&kit_core::row(id, index)));
    }
}

fn append(parent: &Element, tag: &str) -> HtmlElement {
    let element = parent
        .owner_document()
        .unwrap()
        .create_element(tag)
        .unwrap();
    parent.append_child(&element).unwrap();
    element.unchecked_into()
}
