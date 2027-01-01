#![cfg(feature = "live")]

use std::cell::{Cell, RefCell};

use natif::test::{App, ScrollTo};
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

thread_local! {
    static EVENTS: RefCell<Vec<String>> = const { RefCell::new(vec![]) };
}

fn note_event(name: &str) -> impl Fn() + use<> {
    let event = format!("{name}{}", VERSION.get());
    move || EVENTS.with_borrow_mut(|events| events.push(event.clone()))
}

fn greet(id: &str) {
    let note = note_event(id);
    notify(Notification::new(id, "Hello", ""), move |_| note());
}

#[page("/mails")]
fn mails() -> impl View {
    let note = note_event("page");
    listen_native("page", (), move |_: Result<u8, String>| note());
    let (place, count) = (scroller(), state(0));
    let delete = move || count.update(|count| *count += 1);
    let mails = vec![(1_u64, "Today"), (2, "Older")];
    screen("Mails").content((
        button("Again", || greet("start")),
        button("End", move || place.to_end()),
        text(move || format!("{} deleted", count.get())),
        list(
            mails,
            |mail| mail.0,
            |mail| text(format!("Mail {}", mail.0)),
        )
        .groups(|mail| mail.1)
        .swipes(move |_| vec![swipe("Delete", Icon::Delete, delete)])
        .scroller(place),
    ))
}

fn mail_app() -> impl View {
    let note = note_event("app");
    listen_native("app", (), move |_: Result<u8, String>| note());
    every(1000, note_event("timer"));
    greet("start");
    after(100, || greet("later"));
    sections([section("Mails", Icon::Mail, mails())])
}

#[test]
fn what_the_former_code_started_has_ended() {
    VERSION.set(1);
    let app = App::launch(mail_app);
    app.wait(100);
    let notifications = app.notifications().len();
    assert_eq!(notifications, 2);
    app.reply(Ok(""));
    app.reply(Ok(""));
    app.wait(900);
    assert_eq!(EVENTS.take(), ["start1", "later1", "timer1"]);
    app.swipe("Mail 2", "Delete");

    VERSION.set(2);
    live::set_same_types(true);
    restart(mail_app);
    app.wait(1000);
    app.send_native("app", Ok(json!(1)));
    app.send_native("page", Ok(json!(1)));
    let events = ["start2", "later2", "timer2", "app2", "page2"];
    assert_eq!(EVENTS.take(), events);
    app.expect("1 deleted");
    app.expect("Older");
    app.tap("End");
    assert_eq!(app.scrolled(), Some(ScrollTo::End));

    app.tap("Again");
    app.reply(Ok(""));
    assert_eq!(EVENTS.take(), ["start2"]);
}
