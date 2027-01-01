use natif_core::{
    Align, Corners, Direction, Fit, Font, Justify, Length, Line, Rgb, Shadow, Style, Theme, Weight,
};

const ABOVE_THE_PAGE: i32 = 1_000_000;
const AROUND_A_FIELD: [&str; 13] = [
    "flex:",
    "width:",
    "min-width:",
    "max-width:",
    "top:",
    "bottom:",
    "inset-",
    "--between-",
    "z-index:",
    "opacity:",
    "scale:",
    "rotate:",
    "translate:",
];

pub fn theme(theme: &Theme) -> String {
    let family = theme.family.map(family).unwrap_or_default();
    let colors = [
        ("accent", theme.accent),
        ("on-accent", theme.on_accent),
        ("background", theme.background),
        ("surface", theme.surface),
        ("foreground", theme.foreground),
        ("muted", theme.muted),
        ("border", theme.border),
        ("danger", theme.danger),
    ]
    .map(|(name, value)| format!("--{name}:{};", color(value)));
    colors.concat() + &family
}

pub fn css(style: &Style, is_button: bool) -> String {
    let mut css = String::new();
    let mut add = |name: &str, value: Option<String>| {
        if let Some(value) = value {
            css += &format!("{name}:{value};");
        }
    };
    let pad = style.padding;
    let sized = style.width.is_some() || style.height.is_some();
    add(
        "padding-block",
        some(pad.top + pad.bottom, || {
            format!("{}px {}px", pad.top, pad.bottom)
        }),
    );
    add(
        "padding-inline",
        some(pad.start + pad.end, || {
            format!("{}px {}px", pad.start, pad.end)
        }),
    );
    add("gap", some(style.gap, || px(style.gap)));
    add(
        "flex-wrap",
        style.wrap.then(|| "wrap;align-content:start".into()),
    );
    add("flex", sized.then(|| "none".into()));
    add(
        "flex",
        style
            .grow
            .map(|share| format!("{} 1 0;min-width:0;min-height:0", share * 1000.0)),
    );
    add("object-fit", style.fit.map(fit));
    let width_from_ratio = match (style.height, style.ratio, style.grow) {
        (Some(height), Some(ratio), None) => Some(px(height * ratio)),
        _ => None,
    };
    add("width", style.width.map(length).or(width_from_ratio));
    add("align-self", style.stretch.then(|| "stretch".into()));
    add("height", style.height.map(px));
    add("aspect-ratio", style.ratio.map(|ratio| ratio.to_string()));
    add("overflow", style.clip.then(|| "clip".into()));
    add("min-width", style.min_width.map(px));
    add("max-width", style.max_width.map(px));
    add("min-height", style.min_height.map(px));
    add("max-height", style.max_height.map(px));
    add("top", style.top.map(px));
    add("bottom", style.bottom.map(px));
    add("inset-inline-start", style.start.map(px));
    add("inset-inline-end", style.end.map(px));
    add("--between-y", between(style.top, style.bottom));
    add("--between-x", between(style.start, style.end));
    let depth = style.depth.unwrap_or(0) + if style.pinned { ABOVE_THE_PAGE } else { 0 };
    add("z-index", (depth != 0).then(|| depth.to_string()));
    add("align-items", style.align.map(align));
    add("justify-content", style.justify.map(justify));
    add("text-align", style.text_align.map(align));
    add("color", style.color.map(color));
    let is_plain = is_button && style.color.is_some();
    add("background-color", is_plain.then(|| "transparent".into()));
    add("background-color", style.background.map(color));
    let corners = style.corners;
    for (name, radius) in [
        ("border-start-start-radius", corners.top_start),
        ("border-start-end-radius", corners.top_end),
        ("border-end-end-radius", corners.bottom_end),
        ("border-end-start-radius", corners.bottom_start),
    ] {
        add(name, (corners != Corners::default()).then(|| px(radius)));
    }
    if let Some(Line {
        widths,
        color: line,
    }) = style.border
    {
        add("border-style", Some("solid".into()));
        add("border-color", Some(color(line)));
        let sides = |from, to| Some(format!("{from}px {to}px"));
        add("border-block-width", sides(widths.top, widths.bottom));
        add("border-inline-width", sides(widths.start, widths.end));
    }
    add("box-shadow", style.shadow.map(shadow));
    add("font-size", style.font.map(font));
    add("font-weight", style.weight.map(weight));
    add(
        "-webkit-line-clamp",
        style
            .max_lines
            .map(|n| format!("{n};display:-webkit-box;overflow:hidden")),
    );
    add(
        "font-size",
        style.text_size.map(|size| format!("{}rem", size / 16.0)),
    );
    add("font-style", style.italic.then(|| "italic".into()));
    let lines = [
        (style.underline, "underline"),
        (style.strike, "line-through"),
    ];
    let lines: Vec<_> = lines
        .iter()
        .filter(|line| line.0)
        .map(|line| line.1)
        .collect();
    add(
        "text-decoration",
        (!lines.is_empty()).then(|| lines.join(" ")),
    );
    add(
        "line-height",
        style.line_height.map(|size| size.to_string()),
    );
    add("letter-spacing", style.letter_spacing.map(px));
    add(
        "text-transform",
        style.uppercase.then(|| "uppercase".into()),
    );
    add(
        "grid-template-columns",
        style
            .columns
            .map(|count| format!("repeat({count},minmax(0,1fr))")),
    );
    if let Some(gradient) = style.gradient {
        add("--from", Some(color(gradient.from)));
        add("--to", Some(color(gradient.to)));
        add("background-image", Some(direction(gradient.direction)));
    }
    add("opacity", style.disabled.then(|| "1".into()));
    add("opacity", style.opacity.map(|opacity| opacity.to_string()));
    add("scale", style.scale.map(|scale| scale.to_string()));
    add("rotate", style.rotate.map(|angle| format!("{angle}deg")));
    add(
        "translate",
        style.offset.map(|(x, y)| format!("{x}px {y}px")),
    );
    add(
        "transition",
        style
            .animate
            .map(|ms| format!("all {ms}ms ease,--from {ms}ms ease,--to {ms}ms ease")),
    );
    css += &style.family.map(family).unwrap_or_default();
    css
}

pub fn field(style: &Style) -> (String, String) {
    let (around, mut inside) = split(&css(style, false));
    if style.disabled {
        inside += "opacity:1;";
    }
    (around, inside)
}

pub fn split(css: &str) -> (String, String) {
    let (mut around, mut inside): (String, String) = css
        .split_inclusive(';')
        .partition(|line| AROUND_A_FIELD.iter().any(|name| line.starts_with(name)));
    if let Some(start) = inside.find("transition:") {
        let end = inside.find("font-family:").unwrap_or(inside.len());
        around += &inside[start..end];
    }
    if inside.split(';').any(|line| line.starts_with("height:")) {
        inside += "flex:none;";
    }
    (around, inside)
}

pub fn position(style: &Style) -> Option<(&'static str, &'static str)> {
    let edges = [style.top, style.bottom, style.start, style.end];
    if style.place.is_none() && !style.pinned && edges.iter().all(Option::is_none) {
        return None;
    }
    let place = style.place.map(|place| format!("{place:?}"));
    let axis = |from: Option<f32>, to: Option<f32>, first: &str, last: &str| match (
        from,
        to,
        place.as_deref(),
    ) {
        (Some(_), Some(_), _) => "stretch",
        (Some(_), None, _) | (None, None, None) => "start",
        (None, Some(_), _) => "end",
        (None, None, Some(place)) if place.contains(first) => "start",
        (None, None, Some(place)) if place.contains(last) => "end",
        _ => "center",
    };
    Some((
        axis(style.start, style.end, "Start", "End"),
        axis(style.top, style.bottom, "Top", "Bottom"),
    ))
}

fn between(from: Option<f32>, to: Option<f32>) -> Option<String> {
    Some(format!("calc(100% - {}px)", from? + to?))
}

fn length(length: Length) -> String {
    match length {
        Length::Points(points) => px(points),
        Length::Percent(percent) => format!("{percent}%"),
    }
}

fn some(size: f32, value: impl Fn() -> String) -> Option<String> {
    (size > 0.0).then(value)
}

fn px(size: f32) -> String {
    format!("{size}px")
}

fn family(name: &str) -> String {
    format!("font-family:'{name}',system-ui,sans-serif;")
}

fn direction(direction: Direction) -> String {
    let side = match direction {
        Direction::Down => "bottom",
        Direction::End => "var(--end,right)",
        Direction::DownEnd => "bottom var(--end,right)",
    };
    format!("linear-gradient(to {side},var(--from),var(--to))")
}

pub fn filled(background: Rgb) -> String {
    let text = Rgb {
        light: readable_on(background.light),
        dark: readable_on(background.dark),
        alpha: 255,
    };
    format!("background:{};color:{}", color(background), color(text))
}

fn readable_on(background: u32) -> u32 {
    let channel = |shift: u32| {
        let value = (background >> shift & 0xFF) as f32 / 255.0;
        value.powf(2.2)
    };
    let luminance = 0.2126 * channel(16) + 0.7152 * channel(8) + 0.0722 * channel(0);
    if luminance > 0.179 {
        0x000000
    } else {
        0xFFFFFF
    }
}

fn color(color: Rgb) -> String {
    let Rgb { light, dark, alpha } = color;
    format!("light-dark(#{light:06x}{alpha:02x},#{dark:06x}{alpha:02x})")
}

fn fit(fit: Fit) -> String {
    match fit {
        Fit::Fill => "cover",
        Fit::Inside => "contain;background-color:transparent",
        Fit::Natural => "none;background-color:transparent;width:max-content",
    }
    .into()
}

fn align(align: Align) -> String {
    match align {
        Align::Start => "start",
        Align::Center => "center",
        Align::End => "end",
        Align::Stretch => "stretch",
    }
    .into()
}

fn justify(justify: Justify) -> String {
    match justify {
        Justify::Start => "start",
        Justify::Center => "center",
        Justify::End => "end",
        Justify::Between => "space-between",
    }
    .into()
}

fn shadow(shadow: Shadow) -> String {
    match shadow {
        Shadow::Sm => "0 1px 3px #0002",
        Shadow::Md => "0 4px 10px #0002",
        Shadow::Lg => "0 10px 24px #0003",
    }
    .into()
}

fn font(font: Font) -> String {
    match font {
        Font::Small => ".875rem",
        Font::Body => "1rem",
        Font::Large => "1.25rem",
        Font::Title => "1.5rem",
        Font::Display => "2.25rem",
    }
    .into()
}

fn weight(weight: Weight) -> String {
    match weight {
        Weight::Regular => "400",
        Weight::Medium => "500",
        Weight::Semibold => "600",
        Weight::Bold => "700",
    }
    .into()
}
