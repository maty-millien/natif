use natif::*;

#[page("/action-sheet")]
fn example() -> impl View {
    let log = state("Nothing yet".to_string());
    screen("Action sheet").content((
        button("Photo options", move || {
            action_sheet(
                "This photo",
                "",
                [
                    choice("Share", Role::Normal, move || log.set("Shared".into())),
                    choice("Delete", Role::Danger, move || log.set("Deleted".into())),
                ],
            )
        }),
        text(log),
    ))
}
