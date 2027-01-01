use natif::*;

#[page("/rich-text")]
fn example() -> impl View {
    let accepted = state(false);
    screen("Rich text").content((
        rich_text(move || {
            vec![
                span("I accept the "),
                span("terms").semibold().on_tap(move || accepted.set(true)),
                span(" and the "),
                span("rules").italic(),
                span(". "),
                span_icon(Icon::Check).color(if accepted.get() { Accent } else { Muted }),
            ]
        }),
        rich_text(vec![
            span("Old price "),
            span("12 EUR").strike(),
            span(" 9 EUR").bold(),
        ]),
    ))
}
