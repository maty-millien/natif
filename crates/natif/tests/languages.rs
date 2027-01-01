use natif::test::App;
use natif::*;

natif::texts!("texts", default = "en");

fn basket() -> impl View {
    let count = state(1);
    let home = screen(texts::title).content((
        text(move || texts::items(count.get(), "Ana")),
        text(move || texts::invited("female", "Zoe")),
        text(|| texts::hello("Ana")),
        text(|| texts::r#type("a", 3)),
        text(|| format!("{} {}", language(), region())),
        text(money(12.5, "EUR")),
        text(|| number(2).decimals(1)),
        button("More", move || count.update(|count| *count += 1)),
        button("None", move || count.set(0)),
        button("French", || set_language(Some("fr"))),
        button("Device", || set_language(None)),
        button("Ask", || confirm("Sure?", "", "Yes", Role::Normal, || {})),
        query(get::<String>("https://a.com/name")).show(text),
    ));
    sections([section(texts::title, Icon::Cart, page_of(home))])
}

fn page_of(view: impl View) -> Page {
    let view = std::cell::Cell::new(Some(view));
    Page::new("/".into(), &[], move || view.take())
}

#[test]
fn texts_follow_the_language() {
    let app = App::launch(basket);
    for text in [
        "Basket",
        "1 item for Ana",
        "Zoe invited you to her party",
        "Hello Ana, {welcome} Ana",
        "a of 3",
        "en US",
        "12.50 EUR",
        "2.0",
    ] {
        app.expect(text);
    }
    app.tap("None");
    app.expect("Nothing");
    app.set_languages(&["pl-PL", "fr-CA"]);
    for text in [
        "Panier",
        "0 article pour Ana",
        "Zoe t'invite à sa fête, elle sera là",
        "fr PL",
    ] {
        app.expect(text);
    }
    app.select("Panier");
    app.set_languages(&["ar-EG"]);
    app.tap("More");
    app.tap("More");
    app.expect("عنصران لـ Ana");
}

#[test]
fn a_chosen_language_is_kept() {
    let app = App::launch(basket);
    app.disconnect("/name");
    app.expect("Try again");
    app.tap("French");
    app.expect("Réessayer");
    app.expect("Le serveur est injoignable. Vérifie ta connexion.");
    app.tap("Ask");
    app.tap("Laisser tomber");
    app.relaunch();
    app.expect("Panier");
    app.tap("Device");
    app.expect("Basket");
}
