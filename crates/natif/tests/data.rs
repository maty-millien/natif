use natif::test::App;
use natif::*;
use serde::Deserialize;

#[derive(Clone, PartialEq, Deserialize)]
struct Found {
    names: Vec<String>,
    next: Option<u32>,
}

fn names(cursor: Option<u32>) -> Call<Found> {
    get(format!("https://a.com/names?from={}", cursor.unwrap_or(0)))
}

fn directory() -> impl View {
    let found = pages(names, |found: &Found| found.next).keep_offline();
    let add = send(|| post::<()>("https://a.com/add")).refreshes(names(None));
    screen("Names").refreshes(found).content((
        text(move || format!("done: {}", found.is_done())),
        button("Add", move || add.start()),
        found
            .list(|found| found.names, String::clone, text)
            .groups(|name| name[..1].to_string()),
    ))
}

fn page(names: &[&str], next: Option<u32>) -> serde_json::Value {
    json!({ "names": names, "next": next })
}

fn rows(app: &App<impl View>) -> String {
    app.texts().split_off(2).join(" ")
}

#[test]
fn a_long_list_loads_page_by_page() {
    let app = App::launch(directory);
    app.answer("from=0", 200, page(&["Ana", "Bob"], Some(2)));
    app.expect("done: false");
    app.disconnect("from=2");
    app.tap("Try again");
    app.answer("from=2", 200, page(&["Bob", "Cid"], Some(4)));
    assert_eq!(rows(&app), "Add A B C Ana Bob Cid");
    app.answer("from=4", 200, page(&[], None));
    app.expect("done: true");
    assert_eq!(app.requests().len(), 0);

    app.tap("Add");
    app.answer("/add", 200, ());
    app.answer("from=0", 200, page(&["Abe", "Ana"], Some(2)));
    assert_eq!(rows(&app), "Add A B C Abe Ana Bob Cid");
    app.answer("from=2", 200, page(&["Cid"], Some(4)));
    app.answer("from=4", 200, page(&["Dan"], None));
    assert_eq!(rows(&app), "Add A C D Abe Ana Cid Dan");

    app.relaunch();
    app.expect("Abe");
}

#[page("/news")]
fn news() -> impl View {
    let news = query(get::<String>("https://a.com/news"))
        .fresh_for(1000)
        .reload_on_return()
        .reload_on_network();
    screen("News").content(news.show(text))
}

#[page("/score")]
fn score() -> impl View {
    let score = query(get::<String>("https://a.com/score")).reload_every(500);
    screen("Score").content(score.show(text))
}

#[page("/")]
fn home() -> impl View {
    screen("Home")
        .description("All the news")
        .content(text("Open").opens(news()))
}

fn paper() -> impl View {
    sections([section("Home", Icon::Home, home())])
}

#[test]
fn fresh_data_is_not_loaded_again() {
    let app = App::launch(paper);
    go(news());
    app.answer("/news", 200, "One");
    app.back();
    app.wait(900);
    go(news());
    app.expect("One");
    assert!(app.requests().is_empty());
    app.wait(200);
    app.set_active(false);
    app.set_active(true);
    app.expect("One");
    app.answer("/news", 200, "Two");
    app.expect("Two");
    app.set_network(Network::Offline);
    app.set_network(Network::Wifi);
    assert!(app.requests().is_empty());
    app.wait(1000);
    app.set_network(Network::Offline);
    app.set_network(Network::Wifi);
    app.answer("/news", 200, "Three");
    app.back();
    app.wait(1000);
    go(news());
    app.expect_none("Three");
    assert_eq!(app.requests().len(), 1);
}

#[test]
fn a_query_reloads_only_while_its_page_is_shown() {
    let app = App::launch(paper);
    go(score());
    app.answer("/score", 200, "1");
    app.wait(500);
    app.answer("/score", 200, "2");
    app.expect("2");
    go(news());
    app.wait(2000);
    assert_eq!(app.requests(), ["https://a.com/news"]);
    app.back();
    app.wait(500);
    app.answer("/score", 200, "3");
    app.expect("3");
}

#[test]
fn an_address_is_found_without_opening_it() {
    let app = App::launch(paper);
    for address in ["/", "/news", "/news/?from=mail#top"] {
        assert!(natif_core::is_found(address), "{address}");
    }
    assert!(!natif_core::is_found("/nowhere"));
    app.expect("Home");
}
