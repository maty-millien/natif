use natif::*;

#[page("/toggle")]
fn example() -> impl View {
    let wifi = state(true);
    screen("Toggle").content(row((
        text("Only on Wi-Fi"),
        space(),
        toggle(wifi).label("Only on Wi-Fi"),
    )))
}
