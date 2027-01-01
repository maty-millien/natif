use natif::*;

#[page("/alert")]
fn example() -> impl View {
    let log = state("Nothing yet".to_string());
    screen("Alert").content((
        button("Show a message", || alert("Saved", "Your recipe is saved.")),
        button("Ask first", move || {
            confirm(
                "Delete?",
                "You cannot undo this.",
                "Delete",
                Role::Danger,
                move || log.set("Deleted".into()),
            )
        }),
        text(log),
    ))
}
