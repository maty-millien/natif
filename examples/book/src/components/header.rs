use natif::*;

#[page("/header")]
fn example() -> impl View {
    screen("Header")
        .large_title()
        .start_action(Icon::Info, "About", || toast("About"))
        .action(Icon::Add, "Add", || toast("Add"))
        .menu(Icon::More, "More", [item("Settings", || toast("Settings"))])
        .content(
            (1..=30)
                .map(|line| text(format!("Line {line}")))
                .collect::<Vec<_>>(),
        )
}
