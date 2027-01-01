use natif::*;

const CARD: Style = style().p(4).rounded(Lg).bg(Surface);

fn card(selected: State<bool>) -> impl View {
    col((
        text("Pasta").semibold(),
        text("15 min").small().color(Muted),
    ))
    .gap(1)
    .style(CARD)
    .when(selected, style().border(2, Accent))
    .md(style().p(8))
}
