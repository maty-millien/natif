use natif::*;

#[page("/icon")]
fn example() -> impl View {
    screen("Icon").content(
        row((
            icon(Icon::Home),
            icon(Icon::Heart).color(Danger),
            icon(Icon::StarFilled).color(Accent).size(10),
            icon(Icon::Custom("leaf")),
        ))
        .gap(5),
    )
}
