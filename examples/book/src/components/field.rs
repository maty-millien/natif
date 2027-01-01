use natif::*;

#[page("/field")]
fn example() -> impl View {
    let (name, note) = (state(String::new()), state(String::new()));
    screen("Field").content((
        field(name).placeholder("Name").help("As on your card"),
        field(state(String::new()))
            .kind(Input::Password)
            .placeholder("Password"),
        field(note)
            .kind(Input::Multiline)
            .placeholder("Note")
            .max_length(80)
            .counter(),
        text(move || format!("Hello {}", name.get())),
    ))
}
