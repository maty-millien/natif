#![cfg(feature = "live")]

use std::cell::Cell;

use natif::test::App;
use natif::*;
use natif_core::{live, restart};

thread_local! {
    static VERSION: Cell<u32> = const { Cell::new(1) };
}

#[derive(Clone, Debug, PartialEq)]
enum Filter {
    All,
    Recent(u8),
}

fn per_number(number: State<u64>) -> impl Fn() -> String {
    move || number.get().to_string()
}

#[page("/notes")]
fn notes() -> impl View {
    let (text_kept, count, filter) = (
        state("-".to_string()),
        state(None::<u32>),
        state(Filter::All),
    );
    let action = || 1;
    let closure = state(action);
    let change = move || {
        text_kept.set("typed".into());
        count.set(Some(3));
        filter.set(Filter::Recent(7));
    };
    let inner = move || {
        let taps = state(vec![0]);
        button(
            move || format!("{:?} taps", taps.get()),
            move || taps.update(|taps| taps.push(1)),
        )
    };
    let replaced = move || match VERSION.get() {
        1 => text(per_number(state(5u64))).any(),
        _ => text(state("new".to_string())).any(),
    };
    screen("Notes").content((
        text(move || format!("version {}", VERSION.get())),
        text(move || {
            format!(
                "{} {:?} {:?} {}",
                text_kept.get(),
                count.get(),
                filter.get(),
                closure.peek()()
            )
        }),
        button("Change", change),
        button("Open", || go(note(4))),
        inner,
        replaced,
        query(get::<String>("https://a.com/name")).show(text),
    ))
}

#[page("/notes/{id}")]
fn note(id: u64) -> impl View {
    let opened = state(false);
    screen("Note").content((
        text(move || format!("note {id} {} v{}", opened.get(), VERSION.get())),
        button("Mark", move || opened.set(true)),
        button("Panel", || panel(|| text("Above"))),
    ))
}

#[page("/other")]
fn other() -> impl View {
    screen("Other")
}

fn app() -> impl View {
    sections([
        section("Other", Icon::Home, other()),
        section("Notes", Icon::Book, notes()),
    ])
}

fn used() -> App<impl View> {
    VERSION.set(1);
    let app = App::launch(app);
    app.select("Notes");
    app.answer("/name", 200, "Ann");
    app.tap("Change");
    app.tap("[0] taps");
    app.expect("5");
    app.expect("typed Some(3) Recent(7) 1");
    app.tap("Open");
    app.tap("Mark");
    app.expect("note 4 true v1");
    app.set_network(Network::Offline);
    VERSION.set(2);
    app
}

#[test]
fn new_code_keeps_the_pages_and_their_values() {
    let app = used();
    app.tap("Panel");
    live::set_same_types(true);
    restart(self::app);
    app.expect("note 4 true v2");
    assert_eq!(network(), Network::Offline);
    app.back();
    app.expect("version 2");
    app.expect("typed Some(3) Recent(7) 1");
    app.expect("[0, 1] taps");
    app.expect("Ann");
    app.expect("new");
    assert!(app.requests().is_empty());
    app.tap("Open");
    app.expect("note 4 false v2");
}

#[test]
fn values_of_the_types_of_the_app_start_again_after_a_change_of_type() {
    let app = used();
    live::set_same_types(false);
    restart(self::app);
    app.expect("note 4 true v2");
    app.back();
    app.expect("typed Some(3) All 1");
    app.expect("[0, 1] taps");
}

#[test]
fn a_reloaded_page_reads_its_simple_values_from_text() {
    let app = used();
    app.back();
    let text = live::write();
    live::read("not written by natif");
    live::read(&text);
    let app = app.update(self::app);
    app.select("Notes");
    app.expect("typed Some(3) All 1");
    app.expect("[0, 1] taps");
    app.expect("Ann");
}
