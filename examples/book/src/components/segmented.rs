use natif::*;

#[page("/segmented")]
fn example() -> impl View {
    let view = state("list");
    screen("Segmented").content((
        segmented(view, [("list", "List"), ("map", "Map")]),
        text(move || format!("You see the {}", view.get())),
    ))
}
