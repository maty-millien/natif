use std::cell::RefCell;
use std::rc::Rc;

use natif_core::api::*;
use natif_core::{Host, Op, Prop, Rgb, Store, View, start};

#[derive(Clone, Default)]
struct Recorder(Rc<RefCell<Vec<Op>>>);

impl Host for Recorder {
    fn apply(&self, ops: Vec<Op>) {
        self.0.borrow_mut().extend(ops);
    }

    fn load(&self, _: Store, _: &str) -> Option<String> {
        None
    }

    fn save(&self, _: Store, _: &str, _: Option<&str>) {}
}

fn launch<V: View>(app: fn() -> V) -> Vec<Op> {
    let recorder = Recorder::default();
    start(recorder.clone(), app);
    recorder.0.take()
}

fn theme(ops: &[Op]) -> Theme {
    ops.iter()
        .find_map(|op| match op {
            Op::Theme(theme) => Some(*theme),
            _ => None,
        })
        .unwrap()
}

#[test]
fn text_on_the_accent_is_readable() {
    let plain = launch(|| screen("Home"));
    let same = launch(|| screen("Home").theme(Theme::accent(Accent)));
    assert_eq!(theme(&same), theme(&plain));

    let custom =
        launch(|| screen("Home").theme(Theme::accent(Color::hex(0x7C3AED).dark(0xFDE047))));
    let on_accent = Rgb {
        light: 0xFFFFFF,
        dark: 0x000000,
        alpha: 255,
    };
    assert_eq!(theme(&custom).on_accent, on_accent);
}

#[test]
fn a_color_can_be_transparent() {
    const FADED: Color = Accent.alpha(20);
    let ops = launch(|| screen("Home").content(text("Hello").bg(FADED)));
    let background = ops.iter().find_map(|op| match op {
        Op::Set(_, Prop::Style(style)) => style.background,
        _ => None,
    });
    let expected = Rgb {
        alpha: 51,
        ..theme(&ops).accent
    };
    assert_eq!(background, Some(expected));
}
