use std::cell::{Cell, RefCell};
use std::rc::Rc;

use crate::node::{edit, is_in_row, read};
use crate::protocol::{
    self, Align, Corners, Device, Direction, Edges, Fit, Font, Gradient, Id, Justify, Kind, Length,
    Line, Mode, Op, Place, Prop, Rgb, Shadow, System, Theme, Touch, Weight, Window,
};
use crate::rich::Span;
use crate::runtime::{State, detached, effect, send, state};
use crate::view::{Anything, Divided, Element, Fits, Plain, Spaced, Stack, Value, Wraps};

thread_local! {
    static THEME: Cell<Theme> = Cell::default();
    static WINDOW: Cell<Window> = Cell::default();
    static DARK: Cell<bool> = const { Cell::new(false) };
    static SHOWN: Cell<Option<(State<Window>, State<bool>)>> = const { Cell::new(None) };
    static DEVICE: RefCell<Option<Device>> = const { RefCell::new(None) };
}

pub fn reset(device: Device) {
    THEME.take();
    DEVICE.set(Some(device));
    SHOWN.set(Some(detached(|| (state(WINDOW.get()), state(DARK.get())))));
}

fn shown() -> (State<Window>, State<bool>) {
    SHOWN
        .get()
        .expect("this only works once the app is started: call it in app() or in a page")
}

pub fn device() -> Device {
    DEVICE
        .with_borrow(Clone::clone)
        .expect("this only works once the app is started: call it in app() or in a page")
}

pub fn per_system<T>(ios: T, android: T, web: T) -> T {
    match device().system {
        System::Ios => ios,
        System::Android => android,
        System::Web => web,
    }
}

pub fn window() -> Window {
    shown().0.get()
}

pub fn is_landscape() -> bool {
    let window = window();
    window.width > window.height
}

pub fn is_dark() -> bool {
    shown().1.get()
}

pub fn set_mode(mode: impl Value<Mode>) {
    let sent = Cell::new(None);
    effect(move || {
        let mode = mode.read();
        if sent.replace(Some(mode)) != Some(mode) {
            send(Op::Mode(mode));
        }
    });
}

pub fn theme() -> Theme {
    THEME.get()
}

pub fn set_theme(theme: Theme) {
    THEME.set(theme);
}

pub fn set_window(window: Window) {
    WINDOW.set(window);
    if let Some((state, _)) = SHOWN.get() {
        state.set(window);
    }
}

pub fn set_dark(dark: bool) {
    DARK.set(dark);
    if let Some((_, state)) = SHOWN.get() {
        state.set(dark);
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Color {
    base: Base,
    alpha: u8,
}

macro_rules! theme_colors {
    ($($name:ident: $field:ident),+) => {
        #[derive(Clone, Copy, Debug, PartialEq)]
        enum Base { $($name,)+ Custom(u32, u32) }

        #[allow(non_upper_case_globals)]
        pub mod colors {
            use super::{Base, Color};
            $(pub const $name: Color = Color { base: Base::$name, alpha: 255 };)+
        }

        impl Color {
            pub fn rgb(self) -> Rgb {
                let color = match self.base {
                    $(Base::$name => theme().$field,)+
                    Base::Custom(light, dark) => rgb(light, dark),
                };
                Rgb { alpha: self.alpha, ..color }
            }
        }
    };
}

theme_colors!(
    Accent: accent, OnAccent: on_accent, Background: background, Surface: surface,
    Foreground: foreground, Muted: muted, Border: border, Danger: danger
);

impl Color {
    pub const fn hex(hex: u32) -> Self {
        Self {
            base: Base::Custom(hex, hex),
            alpha: 255,
        }
    }

    pub const fn dark(self, dark: u32) -> Self {
        let base = match self.base {
            Base::Custom(light, _) => Base::Custom(light, dark),
            base => base,
        };
        Self { base, ..self }
    }

    pub const fn alpha(self, percent: u8) -> Self {
        assert!(
            percent <= 100,
            "alpha goes from 0, invisible, to 100, opaque"
        );
        let alpha = (percent as u16 * 255 / 100) as u8;
        Self { alpha, ..self }
    }
}

const fn rgb(light: u32, dark: u32) -> Rgb {
    Rgb {
        light,
        dark,
        alpha: 255,
    }
}

impl Default for Theme {
    fn default() -> Self {
        Self {
            accent: rgb(0x2563EB, 0x60A5FA),
            on_accent: rgb(0xFFFFFF, 0x000000),
            background: rgb(0xFFFFFF, 0x0B0D12),
            surface: rgb(0xF4F5F7, 0x181B22),
            foreground: rgb(0x111827, 0xF3F4F6),
            muted: rgb(0x5B6472, 0x9CA3AF),
            border: rgb(0xE1E4E9, 0x2C313B),
            danger: rgb(0xC81E1E, 0xF87171),
            family: None,
        }
    }
}

macro_rules! theme_setters {
    ($($name:ident),+) => {
        impl Theme {
            $(pub fn $name(self, color: Color) -> Self {
                Self { $name: color.rgb(), ..self }
            })+
        }
    };
}

theme_setters!(
    on_accent, background, surface, foreground, muted, border, danger
);

impl Theme {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn accent(color: Color) -> Self {
        let accent = color.rgb();
        Self {
            accent,
            on_accent: rgb(readable_on(accent.light), readable_on(accent.dark)),
            ..Self::new()
        }
    }

    pub fn family(self, family: &'static str) -> Self {
        Self {
            family: Some(family),
            ..self
        }
    }
}

fn readable_on(background: u32) -> u32 {
    let channel = |shift: u32, weight: f32| {
        let value = (background >> shift & 0xFF) as f32 / 255.0;
        let linear = if value <= 0.04045 {
            value / 12.92
        } else {
            ((value + 0.055) / 1.055).powf(2.4)
        };
        linear * weight
    };
    let luminance = channel(16, 0.2126) + channel(8, 0.7152) + channel(0, 0.0722);
    if luminance > 0.179 {
        0x000000
    } else {
        0xFFFFFF
    }
}

macro_rules! fields {
    ($($field:ident: $type:ty),+ $(,)?) => {
        #[derive(Clone, Copy)]
        pub struct Style { $($field: Option<$type>),+ }

        pub const fn style() -> Style {
            Style { $($field: None),+ }
        }

        impl Style {
            pub(crate) fn over(self, base: Self) -> Self {
                Self { $($field: self.$field.or(base.$field)),+ }
            }
        }
    };
}

fields! {
    pad_top: f32,
    pad_end: f32,
    pad_bottom: f32,
    pad_start: f32,
    gap: f32,
    width: Length,
    height: f32,
    min_width: f32,
    max_width: f32,
    min_height: f32,
    max_height: f32,
    grow: f32,
    wrap: bool,
    top: f32,
    end: f32,
    bottom: f32,
    start: f32,
    depth: i32,
    pinned: bool,
    align: Align,
    justify: Justify,
    background: Color,
    color: Color,
    top_start: f32,
    top_end: f32,
    bottom_end: f32,
    bottom_start: f32,
    line_top: f32,
    line_end: f32,
    line_bottom: f32,
    line_start: f32,
    line_color: Color,
    shadow: Shadow,
    font: Font,
    weight: Weight,
    text_align: Align,
    max_lines: u32,
    place: Place,
    columns: u32,
    gradient: (Direction, Color, Color),
    family: &'static str,
    text_size: f32,
    opacity: f32,
    scale: f32,
    rotate: f32,
    offset: (f32, f32),
    animate: u32,
    fit: Fit,
    clip: bool,
    ratio: f32,
    italic: bool,
    underline: bool,
    strike: bool,
    line_height: f32,
    letter_spacing: f32,
    uppercase: bool,
    stretch: bool,
    disabled: bool,
}

macro_rules! settings {
    ($kind:ident $($name:ident($($arg:ident: $type:ty),*) => $($field:ident: $value:expr),+;)+) => {
        impl Style {
            $(pub const fn $name(mut self, $($arg: $type),*) -> Self {
                $(self.$field = Some($value);)+
                self
            })+
        }

        impl<K: 'static> Element<K> {
            $(pub fn $name(self, $($arg: $type),*) -> Self
            where
                K: $kind,
            {
                self.style(style().$name($($arg),*))
            })+
        }
    };
}

macro_rules! span_settings {
    ($($name:ident($($arg:ident: $type:ty),*);)+) => {
        impl Span {
            $(pub fn $name(self, $($arg: $type),*) -> Self {
                self.style(style().$name($($arg),*))
            })+
        }
    };
}

span_settings! {
    color(color: Color);
    small();
    large();
    title();
    display();
    medium();
    semibold();
    bold();
    family(family: &'static str);
    text_size(points: f32);
    italic();
    underline();
    strike();
    uppercase();
    letter_spacing(points: f32);
}

const fn steps(count: u16) -> f32 {
    count as f32 * 4.0
}

const fn radius(size: Shadow) -> f32 {
    match size {
        Shadow::Sm => 4.0,
        Shadow::Md => 8.0,
        Shadow::Lg => 16.0,
    }
}

const fn percent(share: u16) -> Length {
    assert!(
        share <= 100,
        "w_percent goes from 0 to 100. Use width for a size in points"
    );
    Length::Percent(share as f32)
}

settings! {
    Anything
    p(n: u16) => pad_top: steps(n), pad_end: steps(n), pad_bottom: steps(n), pad_start: steps(n);
    px(n: u16) => pad_start: steps(n), pad_end: steps(n);
    py(n: u16) => pad_top: steps(n), pad_bottom: steps(n);
    pt(n: u16) => pad_top: steps(n);
    pb(n: u16) => pad_bottom: steps(n);
    ps(n: u16) => pad_start: steps(n);
    pe(n: u16) => pad_end: steps(n);
    padding(points: f32) => pad_top: points, pad_end: points, pad_bottom: points, pad_start: points;
    w(n: u16) => width: Length::Points(steps(n));
    w_percent(n: u16) => width: percent(n);
    h(n: u16) => height: steps(n);
    size(n: u16) => width: Length::Points(steps(n)), height: steps(n);
    min_w(n: u16) => min_width: steps(n);
    max_w(n: u16) => max_width: steps(n);
    min_h(n: u16) => min_height: steps(n);
    max_h(n: u16) => max_height: steps(n);
    width(points: f32) => width: Length::Points(points);
    height(points: f32) => height: points;
    min_width(points: f32) => min_width: points;
    max_width(points: f32) => max_width: points;
    min_height(points: f32) => min_height: points;
    max_height(points: f32) => max_height: points;
    grow() => grow: 1.0;
    grow_by(share: f32) => grow: share;
    top(points: f32) => top: points;
    end(points: f32) => end: points;
    bottom(points: f32) => bottom: points;
    start(points: f32) => start: points;
    depth(depth: i32) => depth: depth;
    pinned() => pinned: true;
    bg(color: Color) => background: color;
    color(color: Color) => color: color;
    border(width: u16, color: Color) => line_top: width as f32, line_end: width as f32,
        line_bottom: width as f32, line_start: width as f32, line_color: color;
    border_t(width: u16, color: Color) => line_top: width as f32, line_color: color;
    border_b(width: u16, color: Color) => line_bottom: width as f32, line_color: color;
    border_s(width: u16, color: Color) => line_start: width as f32, line_color: color;
    border_e(width: u16, color: Color) => line_end: width as f32, line_color: color;
    shadow(size: Shadow) => shadow: size;
    rounded(size: Shadow) => top_start: radius(size), top_end: radius(size),
        bottom_end: radius(size), bottom_start: radius(size);
    rounded_t(size: Shadow) => top_start: radius(size), top_end: radius(size);
    rounded_b(size: Shadow) => bottom_end: radius(size), bottom_start: radius(size);
    rounded_s(size: Shadow) => top_start: radius(size), bottom_start: radius(size);
    rounded_e(size: Shadow) => top_end: radius(size), bottom_end: radius(size);
    rounded_full() => top_start: 9999.0, top_end: 9999.0, bottom_end: 9999.0, bottom_start: 9999.0;
    corner(points: f32) => top_start: points, top_end: points, bottom_end: points, bottom_start: points;
    corners(top_start: f32, top_end: f32, bottom_end: f32, bottom_start: f32) =>
        top_start: top_start, top_end: top_end, bottom_end: bottom_end, bottom_start: bottom_start;
    clip() => clip: true;
    ratio(ratio: f32) => ratio: ratio;
    italic() => italic: true;
    underline() => underline: true;
    strike() => strike: true;
    uppercase() => uppercase: true;
    line_height(times: f32) => line_height: times;
    letter_spacing(points: f32) => letter_spacing: points;
    small() => font: Font::Small;
    large() => font: Font::Large;
    title() => font: Font::Title;
    display() => font: Font::Display;
    medium() => weight: Weight::Medium;
    semibold() => weight: Weight::Semibold;
    bold() => weight: Weight::Bold;
    text_align(align: Align) => text_align: align;
    max_lines(count: u32) => max_lines: count;
    truncate() => max_lines: 1;
    place(place: Place) => place: place;
    gradient(direction: Direction, from: Color, to: Color) => gradient: (direction, from, to);
    family(family: &'static str) => family: family;
    text_size(points: f32) => text_size: points;
    opacity(opacity: f32) => opacity: opacity;
    scale(scale: f32) => scale: scale;
    rotate(degrees: f32) => rotate: degrees;
    offset(x: f32, y: f32) => offset: (x, y);
    animate(milliseconds: u32) => animate: milliseconds;
}

settings! {
    Spaced
    gap(n: u16) => gap: steps(n);
    spacing(points: f32) => gap: points;
}

settings! {
    Wraps
    wrap() => wrap: true;
}

settings! {
    Fits
    fit(fit: Fit) => fit: fit;
}

settings! {
    Divided
    columns(count: u32) => columns: count;
}

settings! {
    Stack
    align(align: Align) => align: align;
    justify(justify: Justify) => justify: justify;
}

pub fn divider() -> Element<Plain> {
    let line = Style {
        stretch: Some(true),
        ..style().bg(colors::Border)
    };
    Element::new(Kind::Col)
        .style(line)
        .layer(is_in_row, style().width(1.0).min_width(1.0))
        .layer(|id| !is_in_row(id), style().height(1.0).min_height(1.0))
}

impl From<Style> for protocol::Style {
    fn from(style: Style) -> Self {
        Self {
            padding: Edges {
                top: style.pad_top.unwrap_or_default(),
                end: style.pad_end.unwrap_or_default(),
                bottom: style.pad_bottom.unwrap_or_default(),
                start: style.pad_start.unwrap_or_default(),
            },
            gap: style.gap.unwrap_or_default(),
            width: style.width,
            height: style.height,
            min_width: style.min_width,
            max_width: style.max_width,
            min_height: style.min_height,
            max_height: style.max_height,
            grow: style.grow,
            wrap: style.wrap.unwrap_or_default(),
            top: style.top,
            end: style.end,
            bottom: style.bottom,
            start: style.start,
            depth: style.depth,
            pinned: style.pinned.unwrap_or_default(),
            align: style.align,
            justify: style.justify,
            background: style.background.map(Color::rgb),
            color: style.color.map(Color::rgb),
            corners: Corners {
                top_start: style.top_start.unwrap_or_default(),
                top_end: style.top_end.unwrap_or_default(),
                bottom_end: style.bottom_end.unwrap_or_default(),
                bottom_start: style.bottom_start.unwrap_or_default(),
            },
            border: style.line_color.map(|color| Line {
                widths: Edges {
                    top: style.line_top.unwrap_or_default(),
                    end: style.line_end.unwrap_or_default(),
                    bottom: style.line_bottom.unwrap_or_default(),
                    start: style.line_start.unwrap_or_default(),
                },
                color: color.rgb(),
            }),
            shadow: style.shadow,
            font: style.font,
            weight: style.weight,
            text_align: style.text_align,
            max_lines: style.max_lines,
            place: style.place,
            columns: style.columns,
            gradient: style.gradient.map(|(direction, from, to)| Gradient {
                from: from.rgb(),
                to: to.rgb(),
                direction,
            }),
            family: style.family,
            text_size: style.text_size,
            opacity: style.opacity,
            scale: style.scale,
            rotate: style.rotate,
            offset: style.offset,
            animate: style.animate,
            fit: style.fit,
            clip: style.clip.unwrap_or_default(),
            ratio: style.ratio,
            italic: style.italic.unwrap_or_default(),
            underline: style.underline.unwrap_or_default(),
            strike: style.strike.unwrap_or_default(),
            line_height: style.line_height,
            letter_spacing: style.letter_spacing,
            uppercase: style.uppercase.unwrap_or_default(),
            stretch: style.stretch.unwrap_or_default(),
            disabled: style.disabled.unwrap_or_default(),
        }
    }
}

pub type Condition = Rc<dyn Fn(Id) -> bool>;

pub fn resolve(id: Id, layers: &[(Condition, Style)]) -> protocol::Style {
    let active = layers.iter().filter(|(applies, _)| applies(id));
    active
        .fold(style(), |base, (_, style)| style.over(base))
        .into()
}

impl<K: 'static> Element<K> {
    pub fn style(self, style: Style) -> Self {
        self.when(true, style)
    }

    pub fn when(self, condition: impl Value<bool>, style: Style) -> Self {
        self.layer(move |_| condition.read(), style)
    }

    pub(crate) fn layer(mut self, applies: impl Fn(Id) -> bool + 'static, style: Style) -> Self {
        self.layers.push((Rc::new(applies), style));
        self
    }

    fn touched(self, touch: Touch, style: Style) -> Self {
        let is_touched = move |id| {
            let touches = read(id, |node| node.touches);
            touches.is_some_and(|touches| touches.get().contains(&touch))
        };
        self.with(|id| {
            if read(id, |node| node.touches).is_none() {
                let touches = state(vec![]);
                edit(id, |node| node.touches = Some(touches));
                send(Op::Set(id, Prop::Watched(true)));
            }
        })
        .layer(is_touched, style)
    }

    pub fn pressed(self, style: Style) -> Self {
        self.touched(Touch::Pressed, style)
    }

    pub fn hovered(self, style: Style) -> Self {
        self.touched(Touch::Hovered, style)
    }

    pub fn focused(self, style: Style) -> Self {
        self.touched(Touch::Focused, style)
    }

    pub fn disabled(self, style: Style) -> Self {
        let is_disabled = |id| {
            let enabled = read(id, |node| node.enabled.clone());
            enabled.is_some_and(|enabled| !enabled())
        };
        let style = Style {
            disabled: Some(true),
            ..style
        };
        self.layer(is_disabled, style)
    }

    fn on_system(self, system: System, style: Style) -> Self {
        self.when(move || device().system == system, style)
    }

    pub fn ios(self, style: Style) -> Self {
        self.on_system(System::Ios, style)
    }

    pub fn android(self, style: Style) -> Self {
        self.on_system(System::Android, style)
    }

    pub fn web(self, style: Style) -> Self {
        self.on_system(System::Web, style)
    }

    fn when_wider(self, minimum: f32, style: Style) -> Self {
        self.when(move || window().width >= minimum, style)
    }

    pub fn sm(self, style: Style) -> Self {
        self.when_wider(640.0, style)
    }

    pub fn md(self, style: Style) -> Self {
        self.when_wider(768.0, style)
    }

    pub fn lg(self, style: Style) -> Self {
        self.when_wider(1024.0, style)
    }

    pub fn xl(self, style: Style) -> Self {
        self.when_wider(1280.0, style)
    }
}
