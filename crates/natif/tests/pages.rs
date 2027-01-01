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
