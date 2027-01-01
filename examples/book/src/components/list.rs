use natif::*;

#[page("/list")]
fn example() -> impl View {
    let mails = state((1..=30).collect::<Vec<u32>>());
    let remove = move |id| mails.update(|mails| mails.retain(|mail| *mail != id));
    screen("List").content(
        list(mails, |id| *id, |id| text(format!("Mail {id}")))
            .groups(|id| if *id < 4 { "Today" } else { "Older" }.to_string())
            .swipes(move |id| vec![swipe("Delete", Icon::Delete, move || remove(id)).danger()])
            .empty(|| text("No mail")),
    )
}
