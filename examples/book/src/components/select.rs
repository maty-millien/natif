use natif::*;

#[page("/select")]
fn example() -> impl View {
    let country = state("fr");
    screen("Select").content((
        text("Country").semibold(),
        select(
            country,
            [("fr", "France"), ("es", "Spain"), ("jp", "Japan")],
        ),
    ))
}
