use natif::*;

#[page("/layout")]
fn example() -> impl View {
    let tag = |name: &'static str| text(name).small().px(3).py(1).rounded_full().bg(Surface);
    screen("Row and col").content((
        row((text("Left"), space(), text("Right"))),
        divider(),
        row((
            icon(Icon::Person),
            col((text("Ana").semibold(), text("Online").small().color(Muted))),
        ))
        .gap(3),
        row(["Pasta", "Vegetarian", "Quick", "Summer", "Italian"]
            .map(tag)
            .into_iter()
            .collect::<Vec<_>>())
        .wrap()
        .gap(2),
    ))
}
