use natif::*;

#[page("/radio")]
fn example() -> impl View {
    let size = state(2);
    screen("Radio").content((
        text("Size").semibold(),
        radio(size, [(1, "Small"), (2, "Medium"), (3, "Large")]),
    ))
}
