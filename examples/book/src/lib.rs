use natif::*;

mod components;
mod guides;

#[page("/")]
fn home() -> impl View {
    let link = |name: &'static str| button(name, move || open(&format!("/{name}"))).plain();
    screen("Components").content(components::ALL.map(link).into_iter().collect::<Vec<_>>())
}

fn app() -> impl View {
    sections([
        section("Components", Icon::Home, home()),
        section("About", Icon::Info, about()),
    ])
}

#[page("/about")]
fn about() -> impl View {
    screen("About").content(text("The examples of the book of natif."))
}

natif::main!(app);

#[test]
fn every_component_opens() {
    let app = test::App::launch(app);
    for name in components::ALL {
        app.tap(name);
        app.expect_none("Page not found");
        app.back();
    }
}
