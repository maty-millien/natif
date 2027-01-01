use natif::*;

#[page("/badge")]
fn example() -> impl View {
    let count = state(3);
    let unread = move || (count.get() > 0).then(|| count.get().to_string());
    screen("Badge").content((
        row((
            icon(Icon::Mail).badge(unread),
            icon(Icon::Bell).badge(Some(String::new())),
        ))
        .gap(8),
        row((
            text("Messages"),
            space(),
            count_badge(move || count.get().to_string()),
        )),
        button("Read one", move || {
            count.update(|count| *count = (*count - 1).max(0))
        }),
    ))
}
