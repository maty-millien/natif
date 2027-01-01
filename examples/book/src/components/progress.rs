use natif::*;

#[page("/progress")]
fn example() -> impl View {
    screen("Progress").content((
        progress(0.6).label("Download"),
        row((spinner(), text("Loading..."))).gap(3),
    ))
}
