use natif::*;

#[page("/button")]
fn example() -> impl View {
    let count = state(0);
    screen("Button").content((
        text(move || format!("{} in the basket", count.get())),
        button("Add", move || count.update(|count| *count += 1)),
        button("Share", || ()).icon(Icon::Share),
        button("Cancel", || ()).plain(),
        button("Empty the basket", move || count.set(0))
            .danger()
            .enabled(move || count.get() > 0),
    ))
}
