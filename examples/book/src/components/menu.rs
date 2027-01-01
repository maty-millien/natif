use natif::*;

#[page("/menu")]
fn example() -> impl View {
    let place = state("Inbox");
    let move_to = move |name| item(name, move || place.set(name)).checked(place.get() == name);
    screen("Menu").content((
        text(move || format!("In {}", place.get())),
        menu("Options", move || {
            vec![
                item("Edit", || toast("Edit")).icon(Icon::Edit),
                submenu("Move to", [move_to("Inbox"), move_to("Archive")]),
                item("Delete", || toast("Deleted"))
                    .icon(Icon::Delete)
                    .danger(),
            ]
        }),
    ))
}
