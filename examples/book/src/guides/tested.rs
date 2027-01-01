use natif::*;

fn app() -> impl View {
    let names = query(get::<Vec<String>>("https://example.com/names"));
    let email = saved("email", String::new());
    screen("Team").refreshes(names).content((
        field(email).placeholder("Email"),
        button("Copy", move || copy_text(email.get())),
        names.show(|names| text(names.join(", "))),
    ))
}

#[test]
fn shows_the_team() {
    let app = test::App::launch(app);
    app.answer("/names", 200, ["Ana", "Leo"]);
    app.expect("Ana, Leo");
    app.pull();
    app.disconnect("/names");
    app.expect("Ana, Leo");
}

#[test]
fn keeps_the_email() {
    let app = test::App::launch(app);
    app.type_in("Email", "ana@example.com");
    app.relaunch();
    app.tap("Copy");
    assert_eq!(app.copied().as_deref(), Some("ana@example.com"));
}
