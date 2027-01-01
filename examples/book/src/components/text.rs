use natif::*;

#[page("/text")]
fn example() -> impl View {
    screen("Text").content((
        text("Pasta with tomatoes").title().semibold(),
        text("Ready in 15 minutes").color(Muted),
        text("new recipe").small().uppercase().letter_spacing(1.0),
        text("Boil the water, add some salt, then cook the pasta until it is ready.").max_lines(1),
        text("You can select and copy this text.").selectable(),
    ))
}
