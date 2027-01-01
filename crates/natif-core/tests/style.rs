use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;
use std::sync::Arc;

use natif_core::api::*;
use natif_core::{Edges, Host, Id, Length, Op, Prop, Response, Rgb, SHIPPED, Store, View, start};

#[derive(Clone, Default)]
struct Recorder(Rc<RefCell<Vec<Op>>>, Disk);

type Disk = Rc<RefCell<HashMap<String, String>>>;

impl Host for Recorder {
    fn apply(&self, ops: Vec<Op>) {
        self.0.borrow_mut().extend(ops);
    }

    fn load(&self, _: Store, key: &str) -> Option<String> {
        self.1.borrow().get(key).cloned()
    }

    fn save(&self, _: Store, key: &str, value: Option<&str>) {
        let value = value.unwrap_or_default().to_string();
        self.1.borrow_mut().insert(key.into(), value);
    }

    fn waker(&self) -> Arc<dyn Fn(Id) + Send + Sync> {
        Arc::new(|_| {})
    }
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
fn a_theme_sets_each_color() {
    let ops = launch(|| {
        let theme = Theme::new().surface(Color::hex(0xFEF3C7).dark(0x292524));
        screen("Home").theme(theme)
    });
    let surface = Rgb {
        light: 0xFEF3C7,
        dark: 0x292524,
        alpha: 255,
    };
    let expected = Theme {
        surface,
        ..Theme::new()
    };
    assert_eq!(theme(&ops), expected);
}

#[test]
fn sizes_are_steps_points_or_shares() {
    let ops = launch(|| {
        let first = row(()).w(2).max_h(3).padding(5.5).spacing(7.0).wrap();
        let second = row(()).w_percent(50).grow_by(2.0).top(-4.0).corner(3.0);
        screen("Home").content((first, second))
    });
    let styles = ops.iter().filter_map(|op| match op {
        Op::Set(_, Prop::Style(style)) => Some(*style),
        _ => None,
    });
    let first = natif_core::Style {
        width: Some(Length::Points(8.0)),
        max_height: Some(12.0),
        padding: Edges {
            top: 5.5,
            end: 5.5,
            bottom: 5.5,
            start: 5.5,
        },
        gap: 7.0,
        wrap: true,
        ..Default::default()
    };
    let second = natif_core::Style {
        width: Some(Length::Percent(50.0)),
        grow: Some(2.0),
        top: Some(-4.0),
        radius: 3.0,
        ..Default::default()
    };
    assert!(styles.eq([first, second]));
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

#[test]
fn an_image_is_shipped_or_loaded_from_its_address() {
    let ops = launch(|| {
        screen("Home").content((
            image("logo").fit(Fit::Inside),
            image("https://a.com/logo"),
            image(""),
        ))
    });
    let sources = ops.iter().filter_map(|op| match op {
        Op::Set(_, Prop::Source(source)) => Some(source.clone()),
        _ => None,
    });
    let logo = format!("{SHIPPED}logo");
    assert!(sources.eq([logo, "https://a.com/logo".into(), String::new()]));
    let is_fit =
        |op: &Op| matches!(op, Op::Set(_, Prop::Style(style)) if style.fit == Some(Fit::Inside));
    assert!(ops.iter().any(is_fit));
}

fn offline() -> impl View {
    let tag = |answer: Answer<String>| {
        let headers =
            ["ETag", "Set-Cookie", "X-Csrf-Token"].map(|name| answer.header(name).is_some());
        text(format!("{} {headers:?}", answer.data))
    };
    screen("Offline").content((
        query(get::<String>("https://a.com/plain"))
            .keep_offline()
            .show(text),
        query(get::<String>("https://a.com/full").response())
            .keep_offline()
            .show(tag),
    ))
}

#[test]
fn an_offline_copy_has_no_private_header() {
    const PLAIN: &str = "natif-copy-52845dad961137c3";
    const FULL: &str = "natif-copy-6b4d25ee657ec72a";
    let recorder = Recorder::default();
    let disk = recorder.1.clone();
    disk.borrow_mut().insert(PLAIN.into(), "\"Old\"".into());
    let shows = |ops: &[Op], shown: &str| {
        let is_shown = |op: &Op| matches!(op, Op::Set(_, Prop::Text(text)) if text == shown);
        ops.iter().any(is_shown)
    };
    start(recorder.clone(), offline);
    let ops = recorder.0.take();
    assert!(shows(&ops, "Old"));
    for op in &ops {
        if let Op::Fetch(id, _) = op {
            let headers = ["etag", "set-cookie", "authorization", "x-csrf-token"];
            let response = Response {
                status: 200,
                headers: headers
                    .map(|name| (name.into(), format!("{name}-value")))
                    .into(),
                body: b"\"New\"".into(),
            };
            natif_core::fetched(*id, Ok(response));
        }
    }
    assert_eq!(disk.borrow()[PLAIN], "\"New\"");
    assert!(disk.borrow()[FULL].contains("etag-value"));
    let all: String = disk.borrow().values().cloned().collect();
    for private in ["set-cookie", "authorization", "token"] {
        assert!(!all.contains(private));
    }
    recorder.0.take();
    start(recorder.clone(), offline);
    assert!(shows(&recorder.0.take(), "New [true, false, false]"));
}
