use natif::test::App;
use natif::*;

#[page("/")]
fn home() -> impl View {
    screen("Home").content(text("Welcome").opens(search("a&b é".into(), Some(2))))
}

#[page("/search?q={text}&page={number}")]
fn search(text: String, number: Option<u32>) -> impl View {
    screen("Results").content(natif::text(format!("{text:?} {number:?}")))
}

#[page("/shop?sort={sort}")]
fn shop(sort: Option<String>) -> impl View {
    screen("Shop").content((
        text(format!("Sorted by {sort:?}")),
        button("Cheapest", || open("/shop?sort=price&from=mail")),
    ))
}

fn app() -> impl View {
    sections([
        section("Home", Icon::Home, home()),
        section("Shop", Icon::Cart, shop(None)),
    ])
}

#[test]
fn values_after_the_question_mark_reach_the_page() {
    let app = App::launch(app);
    app.tap("Welcome");
    app.expect("\"a&b é\" Some(2)");
    for (address, shown) in [
        (
            "/search?page=3&q=a+b%2B&utm_source=mail",
            "\"a b+\" Some(3)",
        ),
        ("/search?q=&page=many", "\"\" None"),
        ("/search?page=3", "This address does not lead anywhere."),
    ] {
        open(address);
        app.expect(shown);
    }

    app.select("Shop");
    app.tap("Cheapest");
    app.expect("Sorted by Some(\"price\")");
    app.back();
    app.expect("Sorted by None");
}

#[page("/orders/{id}", protected)]
fn order(id: u32) -> impl View {
    let token = saved("token", String::new());
    screen(format!("Order {id}")).content(button("Log out", move || token.set(String::new())))
}

#[page("/login")]
fn login() -> impl View {
    let token = saved("token", String::new());
    let (draft, help) = (state(String::new()), state(String::new()));
    screen("Log in").search("Help", help).content((
        field(draft).placeholder("Code"),
        button("Enter", move || token.set(draft.get())),
    ))
}

fn shop_with_login() -> impl View {
    let token = saved("token", String::new());
    app().login(move || !token.get().is_empty(), login())
}

#[test]
fn a_protected_page_shows_the_login_first() {
    let app = App::launch(shop_with_login);
    open("/orders/3");
    app.expect_none("Order 3");
    app.expect("Help");
    app.type_in("Code", "1234");
    app.tap("Enter");
    assert_eq!(app.texts(), ["Order 3", "Log out"]);
    app.tap("Log out");
    app.expect("Log in");
    app.back();
    app.expect("Welcome");
}

#[test]
#[should_panic(expected = "add .login(signed_in, login())")]
fn a_protected_page_needs_a_login() {
    App::launch(app);
    go(order(1));
}

#[test]
fn pages_are_replaced_and_closed_together() {
    let app = App::launch(app);
    go(shop(None));
    replace(search("new".into(), None));
    app.expect("Results");
    app.back();
    app.expect("Welcome");

    replace(shop(None));
    app.expect_none("Welcome");
    go(search("a".into(), None));
    go(search("b".into(), None));
    panel(|| text("Filters"));
    back_to_start();
    app.expect("Shop");
    app.expect_none("Filters");
}

fn links() -> impl View {
    let result = state(String::new());
    screen("Links").content((
        button("Call", move || {
            open_link("tel:112", move |reply| result.set(format!("{reply:?}")))
        }),
        text(result),
    ))
}

#[test]
fn a_link_says_if_it_was_opened() {
    let app = App::launch(links);
    for (reply, shown) in [(Ok(""), "Ok(())"), (Err("unavailable"), "Err(Unavailable)")] {
        app.tap("Call");
        app.reply(reply);
        app.expect(shown);
    }
}

fn two_lists() -> impl View {
    let fruits = state(vec!["Apple".to_string()]);
    let row = |name: String| text(name);
    screen("Market").content((
        text("Fruits"),
        list(fruits, String::clone, row).empty(|| text("No fruit")),
        button("Sell", move || fruits.update(Vec::clear)),
        list(vec!["Leek".to_string()], String::clone, row),
    ))
}

#[test]
fn a_page_shows_several_lists() {
    let app = App::launch(two_lists);
    app.expect("Apple");
    app.expect("Leek");
    app.tap("Sell");
    app.expect("No fruit");
    app.expect("Leek");
}
