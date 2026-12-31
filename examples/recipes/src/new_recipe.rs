use natif::*;

use crate::api;

pub fn new_recipe() -> impl View {
    let name = state(String::new());
    let minutes = state(30.0);
    let photo = state(None::<Photo>);
    let send =
        send(move || api::add_recipe(name.get(), minutes.get(), photo.get())).then(|added| {
            close_panel();
            alert(
                "Recipe sent",
                format!("The server gave it number {}.", added.id),
            );
        });
    let receive = move |result| match result {
        Ok(taken) => photo.set(Some(taken)),
        Err(Refusal::Cancelled) => {}
        Err(refusal) => alert("No photo", refusal.to_string()),
    };
    screen("New recipe").content((
        move || photo.get().map(|photo| image(photo).h(48).rounded(Lg)),
        row((
            button("Take a photo", move || take_photo(receive))
                .icon(Icon::Camera)
                .plain(),
            button("Choose a photo", move || choose_photo(receive)).plain(),
        ))
        .gap(2),
        field(name).placeholder("Name of the recipe"),
        text(move || format!("Ready in {} min", minutes.get())),
        slider(minutes, 5.0..=120.0).step(5.0).label("Time"),
        button(
            move || if send.sending() { "Sending" } else { "Send" },
            move || send.start(),
        )
        .icon(Icon::Send)
        .enabled(move || !send.sending() && !name.get().trim().is_empty()),
    ))
}
