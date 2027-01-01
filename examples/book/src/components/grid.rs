use natif::*;

#[page("/grid")]
fn example() -> impl View {
    let card = |name: &'static str| text(name).p(4).rounded(Lg).bg(Surface);
    screen("Grid").content(
        grid(
            2,
            (
                card("20 min"),
                card("4 people"),
                card("Easy"),
                card("Italian"),
            ),
        )
        .gap(3)
        .md(style().columns(4)),
    )
}
