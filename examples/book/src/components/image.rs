use natif::*;

#[page("/image")]
fn example() -> impl View {
    screen("Image").content((
        image("lake").h(40).rounded(Lg).label("A lake"),
        row((
            image("lake").size(20).rounded_full(),
            image("lake").size(20).fit(Fit::Inside).bg(Surface),
            image("lake").w(40).ratio(16.0 / 9.0).rounded(Md),
        ))
        .gap(3),
    ))
}
