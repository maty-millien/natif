use natif::*;

#[page("/toast")]
fn example() -> impl View {
    let log = state("Nothing yet".to_string());
    screen("Toast").content((
        button("Save", || toast("Saved")),
        button("Delete", move || {
            log.set("Deleted".into());
            toast_action("Deleted", "Undo", move || log.set("Back again".into()))
        }),
        text(log),
    ))
}
