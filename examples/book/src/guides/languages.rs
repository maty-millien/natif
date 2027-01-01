use natif::*;

natif::texts!("texts", default = "en");

#[page("/basket")]
fn basket() -> impl View {
    let count = state(0);
    screen(texts::title).content((
        text(|| texts::hello("Ana")),
        text(move || texts::items(count.get())),
        text(|| texts::invited("female", "Zoe")),
        button("+1", move || count.update(|count| *count += 1)),
    ))
}
