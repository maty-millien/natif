use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;
use std::sync::Arc;

use natif_core::api::*;
use natif_core::{
    Corners, Edges, Format, Host, Id, ImageLoading, Length, Line, Locale, Op, PageDetails, Prop,
    Response, Rgb, SHIPPED, Store, Touch, View, start,
};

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

    fn device(&self) -> Device {
        natif_core::test::device()
    }

    fn now(&self) -> u64 {
        0
    }

    fn locale(&self) -> Locale {
        Locale::default()
    }

    fn format(&self, _: &str, _: Format) -> String {
        String::new()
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
        corners: Corners {
            top_start: 3.0,
            top_end: 3.0,
            bottom_end: 3.0,
            bottom_start: 3.0,
        },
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

fn last_styles(ops: &[Op]) -> HashMap<Id, natif_core::Style> {
    let styles = ops.iter().filter_map(|op| match op {
        Op::Set(id, Prop::Style(style)) => Some((*id, *style)),
        _ => None,
    });
    styles.collect()
}

#[test]
fn a_style_follows_the_touch_the_system_and_the_state() {
    let recorder = Recorder::default();
    start(recorder.clone(), || {
        let enabled = state(true);
        screen("Home").content(
            button("Send", move || enabled.set(false))
                .enabled(enabled)
                .ios(style().border_t(2, Danger))
                .android(style().opacity(0.1))
                .rounded(Lg)
                .rounded_t(Sm)
                .pressed(style().opacity(0.5))
                .disabled(style().opacity(0.2)),
        )
    });
    let ops = recorder.0.take();
    let styles = last_styles(&ops);
    let (id, first) = styles.iter().next().unwrap();
    let border = first.border.unwrap();
    assert_eq!(
        border,
        Line {
            widths: Edges {
                top: 2.0,
                ..Default::default()
            },
            color: theme(&ops).danger,
        }
    );
    assert_eq!(
        first.corners,
        Corners {
            top_start: 4.0,
            top_end: 4.0,
            bottom_end: 16.0,
            bottom_start: 16.0,
        }
    );
    assert!(ops.contains(&Op::Set(*id, Prop::Watched(true))));
    let opacity = || {
        last_styles(&recorder.0.take())
            .get(id)
            .map(|style| style.opacity)
    };
    assert_eq!(first.opacity, None);
    natif_core::touched(*id, Touch::Pressed, true);
    assert_eq!(opacity(), Some(Some(0.5)));
    natif_core::touched(*id, Touch::Hovered, true);
    assert_eq!(opacity(), None);
    natif_core::touched(*id, Touch::Pressed, false);
    assert_eq!(opacity(), Some(None));
    assert!(!first.disabled);
    natif_core::tap(*id);
    let last = last_styles(&recorder.0.take())[id];
    assert_eq!((last.opacity, last.disabled), (Some(0.2), true));
}

#[test]
fn a_divider_crosses_its_parent() {
    let ops = launch(|| screen("Home").content((row(divider), divider())));
    let lines = ops.iter().filter_map(|op| match op {
        Op::Set(_, Prop::Style(style)) if style.stretch => Some((style.width, style.height)),
        _ => None,
    });
    assert!(lines.eq([(Some(Length::Points(1.0)), None), (None, Some(1.0))]));
}

#[test]
fn an_image_loads_again_with_a_new_token() {
    let recorder = Recorder::default();
    start(recorder.clone(), || {
        let token = state(String::new());
        screen("Home").content(
            image("https://a.com/photo")
                .header("Authorization", token)
                .placeholder("grey")
                .fade()
                .on_tap(move || token.set("new".into())),
        )
    });
    let loading = || {
        let ops = recorder.0.take().into_iter();
        let mut loading = ops.filter_map(|op| match op {
            Op::Set(id, Prop::Loading(loading)) => Some((id, loading)),
            _ => None,
        });
        loading.next().unwrap()
    };
    let (id, first) = loading();
    let expected = ImageLoading {
        placeholder: Some(format!("{SHIPPED}grey")),
        fade: true,
        ..Default::default()
    };
    assert_eq!(first, expected);
    natif_core::tap(id);
    let headers = vec![("Authorization".into(), "new".into())];
    assert_eq!(
        loading().1,
        ImageLoading {
            headers,
            ..expected
        }
    );
}

#[test]
fn a_page_describes_itself_and_its_links() {
    let ops = launch(|| {
        let page = Page::new("/orders/7".into(), &[], || screen("Order"));
        screen("Home")
            .description("A shop")
            .share_image("logo")
            .content(text("Order").opens(page))
    });
    let details = PageDetails {
        description: Some("A shop".into()),
        image: Some(format!("{SHIPPED}logo")),
        address: None,
    };
    let has = |wanted: &Prop| {
        let is_wanted = |op: &Op| matches!(op, Op::Set(_, prop) if prop == wanted);
        ops.iter().any(is_wanted)
    };
    assert!(has(&Prop::Details(details)));
    assert!(has(&Prop::Link("/orders/7".into())));
}
