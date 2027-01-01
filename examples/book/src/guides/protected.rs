use natif::*;

#[page("/orders", protected)]
fn orders() -> impl View {
    screen("Orders").content(text("Your orders"))
}

#[page("/login")]
fn login() -> impl View {
    let token = secret("token");
    screen("Log in").content(button("Log in", move || token.set(Some("abc".into()))))
}

fn app() -> impl View {
    let token = secret("token");
    sections([section("Orders", Icon::Cart, orders())])
        .login(move || token.get().is_some(), login())
}
