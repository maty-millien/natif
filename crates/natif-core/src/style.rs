use std::cell::Cell;
use std::rc::Rc;

use crate::protocol::{
    self, Align, Direction, Edges, Fit, Font, Gradient, Justify, Length, Place, Rgb, Shadow, Theme,
    Weight,
};
use crate::rich::Span;
use crate::runtime::{State, detached, state};
use crate::view::{Element, Grid, Image, Row, Spaced, Stack, Value};

thread_local! {
    static THEME: Cell<Theme> = Cell::default();
    static WIDTH: Cell<(f32, Option<State<f32>>)> = const { Cell::new((0.0, None)) };
}

pub fn reset() {
    THEME.take();
    WIDTH.set((WIDTH.get().0, Some(detached(|| state(WIDTH.get().0)))));
}

pub fn theme() -> Theme {
    THEME.get()
}

pub fn set_theme(theme: Theme) {
    THEME.set(theme);
}

pub fn set_width(width: f32) {
    let (_, state) = WIDTH.get();
    WIDTH.set((width, state));
    if let Some(state) = state {
        state.set(width);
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
        assert!(percent <= 100, "alpha goes from 0 to 100");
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
    radius: f32,
    border: (f32, Color),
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
}

macro_rules! settings {
    ([$($target:tt)+] $($name:ident($($arg:ident: $type:ty),*) => $($field:ident: $value:expr),+;)+) => {
        impl Style {
            $(pub const fn $name(mut self, $($arg: $type),*) -> Self {
                $(self.$field = Some($value);)+
                self
            })+
        }

        shortcuts! { [$($target)+] $($name($($arg: $type),*);)+ }
    };
}

macro_rules! shortcuts {
    ([$($target:tt)+] $($name:ident($($arg:ident: $type:ty),*);)+) => {
        impl $($target)+ {
            $(pub fn $name(self, $($arg: $type),*) -> Self {
                self.style(style().$name($($arg),*))
            })+
        }
    };
}

shortcuts! {
    [Span]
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
}

const fn steps(count: u16) -> f32 {
    count as f32 * 4.0
}

const fn percent(share: u16) -> Length {
    assert!(share <= 100, "w_percent goes from 0 to 100");
    Length::Percent(share as f32)
}

settings! {
    [<K: 'static> Element<K>]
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
    border(width: u16, color: Color) => border: (width as f32, color);
    shadow(size: Shadow) => shadow: size;
    rounded(size: Shadow) => radius: match size {
        Shadow::Sm => 4.0,
        Shadow::Md => 8.0,
        Shadow::Lg => 16.0,
    };
    rounded_full() => radius: 9999.0;
    corner(points: f32) => radius: points;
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
    [<K: Spaced> Element<K>]
    gap(n: u16) => gap: steps(n);
    spacing(points: f32) => gap: points;
}

settings! {
    [Element<Row>]
    wrap() => wrap: true;
}

settings! {
    [Element<Image>]
    fit(fit: Fit) => fit: fit;
}

settings! {
    [Element<Grid>]
    columns(count: u32) => columns: count;
}

settings! {
    [<K: Stack> Element<K>]
    align(align: Align) => align: align;
    justify(justify: Justify) => justify: justify;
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
            radius: style.radius.unwrap_or_default(),
            border: style.border.map(|(width, color)| (width, color.rgb())),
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
        }
    }
}

pub type Condition = Rc<dyn Fn() -> bool>;

pub fn resolve(layers: &[(Condition, Style)]) -> protocol::Style {
    let active = layers.iter().filter(|(applies, _)| applies());
    active
        .fold(style(), |base, (_, style)| style.over(base))
        .into()
}

impl<K: 'static> Element<K> {
    pub fn style(self, style: Style) -> Self {
        self.when(true, style)
    }

    pub fn when(mut self, condition: impl Value<bool>, style: Style) -> Self {
        self.layers.push((Rc::new(move || condition.read()), style));
        self
    }

    fn when_wider(self, minimum: f32, style: Style) -> Self {
        let wide = move || WIDTH.get().1.is_some_and(|width| width.get() >= minimum);
        self.when(wide, style)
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
