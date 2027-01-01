use natif::*;

#[page("/note")]
fn note() -> impl View {
    let text = state(String::new());
    let is_changed = move || !text.get().is_empty();
    confirm_leave(
        is_changed,
        "Leave without saving?",
        "Your text will be lost.",
        "Leave",
    );
    screen("Note").content(field(text).kind(Input::Multiline))
}
