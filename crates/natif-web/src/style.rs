use natif_core::{Align, Direction, Fit, Font, Justify, Rgb, Shadow, Style, Theme, Weight};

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
    let sized = style.width.or(style.height).is_some();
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
    add("flex", sized.then(|| "none".into()));
    add(
        "flex",
        style.grow.then(|| "1 1 0;min-width:0;min-height:0".into()),
    );
    add("object-fit", style.fit.map(fit));
    add("width", style.width.map(px));
    add("height", style.height.map(px));
    add("max-width", style.max_width.map(px));
    add("align-items", style.align.map(align));
    add("justify-content", style.justify.map(justify));
    add("text-align", style.text_align.map(align));
    add("color", style.color.map(color));
    let is_plain = is_button && style.color.is_some();
    add("background-color", is_plain.then(|| "transparent".into()));
    add("background-color", style.background.map(color));
    add("border-radius", some(style.radius, || px(style.radius)));
    add(
        "border",
        style
            .border
            .map(|(width, line)| format!("{width}px solid {}", color(line))),
    );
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
        Direction::End => "right",
        Direction::DownEnd => "bottom right",
    };
    format!("linear-gradient(to {side},var(--from),var(--to))")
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
