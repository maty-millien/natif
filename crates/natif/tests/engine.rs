use std::future::poll_fn;
use std::rc::Rc;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::task::Poll;
use std::thread;

use natif::test::{App, Body};
use natif::*;

fn counter() -> impl View {
    let count = state(0);
    let open = state(true);
    screen("Counter").content((
        text("Before"),
        move || {
            open.get()
                .then(|| text(move || format!("{} taps", count.get())))
        },
        text("After"),
        button("Add", move || count.update(|n| *n += count.get() + 1)),
        toggle(open).label("Details"),
    ))
}

#[test]
fn dynamic_content_stays_in_place() {
    let app = App::launch(counter);
    app.tap("Add");
    app.tap("Add");
    app.expect("3 taps");
    app.tap("Details");
    app.expect_none("3 taps");
    app.tap("Details");
    assert_eq!(app.texts()[..4], ["Counter", "Before", "3 taps", "After"]);
}

fn notes() -> impl View {
    let notes = saved("notes", Vec::<String>::new());
    let draft = state(String::new());
    let add = move || {
        notes.update(|notes| notes.push(draft.get()));
        draft.set(String::new());
    };
    let remove = move |note: String| {
        confirm("Delete?", "", "Delete", Role::Danger, move || {
            notes.update(|notes| notes.retain(|n| *n != note))
        })
    };
    screen("Notes").content((
        field(draft).placeholder("New note"),
        button("Add", add).enabled(move || !draft.get().is_empty()),
        list(notes, String::clone, move |note| {
            text(note.clone()).on_tap(move || remove(note.clone()))
        }),
    ))
}

#[test]
fn a_list_follows_a_saved_state() {
    let app = App::launch(notes);
    app.expect("Nothing here yet");
    for note in ["One", "Two", "Two"] {
        app.type_in("New note", note);
        app.tap("Add");
    }
    assert_eq!(app.texts(), ["Notes", "New note", "Add", "One", "Two"]);
    app.tap("One");
    app.tap("Delete");
    app.relaunch();
    app.expect("Two");
    app.expect_none("One");
}

#[page("/")]
fn home() -> impl View {
    screen("Home").content(text("Hello").opens(tag("a/b c".into())))
}

#[page("/tags/{name}")]
fn tag(name: String) -> impl View {
    screen(name).content(button("Settings", || go(settings())))
}

#[page("/tags/new")]
fn new_tag() -> impl View {
    screen("New tag")
}

#[page("/settings")]
fn settings() -> impl View {
    let closed = state(0);
    let close = move || {
        back();
        closed.update(|n| *n += closed.get() + 1);
    };
    screen("Settings").content(button("Close", close))
}

fn tabs() -> impl View {
    sections([
        section("Home", Icon::Home, home()),
        section("Settings", Icon::Settings, settings()),
    ])
}

#[test]
fn pages_open_and_close() {
    let app = App::launch(tabs);
    app.tap("Hello");
    app.expect("a/b c");
    app.tap("Settings");
    app.tap("Close");
    app.expect("a/b c");
    app.back();
    app.expect("Home");
}

#[test]
fn addresses_open_pages() {
    let app = App::launch(tabs);
    for (address, title) in [
        ("/tags/a%2Fb%20c?from=mail", "a/b c"),
        ("/tags/new", "New tag"),
        ("/settings", "Settings"),
        ("/settings/unknown", "Page not found"),
        ("/", "Home"),
        ("/unknown", "Page not found"),
    ] {
        open(address);
        assert_eq!(app.texts()[0], title, "{address}");
    }
    app.back();
    app.expect("Home");
}

fn old_wish() -> impl View {
    let wish = saved("wish", String::new());
    screen("Wish").content(button("Save", move || wish.set("Bike".into())))
}

fn new_wish() -> impl View {
    let wish = saved("wish", 0);
    let backup = saved("wish-unreadable", String::new());
    screen("Wish").content((
        text(move || format!("{} {}", wish.get(), backup.get())),
        button("Add", move || wish.update(|wish| *wish += 1)),
    ))
}

#[test]
fn an_unreadable_saved_value_is_copied() {
    let old = App::launch(old_wish);
    old.tap("Save");
    let app = old.update(new_wish);
    app.tap("Add");
    app.relaunch();
    app.expect("1 Bike");
}

const API: &str = "https://example.com/names";

fn names() -> impl View {
    let token = secret("token");
    before_request(move |request| {
        if let Some(token) = token.get() {
            request.headers.push(("Authorization".into(), token));
        }
    });
    let names = || get::<Vec<String>>(API);
    let add = send(|| post::<()>(API).json(&"Zoe")).refreshes(names());
    screen("Names").content((
        button("Add", move || add.start()).enabled(move || !add.sending()),
        button("Log in", move || token.set(Some("abc".into()))),
        button("Forget", delete_offline_copies),
        query(names())
            .keep_offline()
            .list(|names| names, String::clone, text),
    ))
}

#[test]
fn a_query_retries_refreshes_and_works_offline() {
    let app = App::launch(names);
    app.disconnect("names");
    app.tap("Try again");
    app.answer("names", 200, ["Ana"]);
    app.expect("Ana");

    app.tap("Add");
    app.disconnect("names");
    app.expect("Not sent");
    app.tap("Try again");
    let sent = app.answer("names", 201, ());
    let body = Body::Text("\"Zoe\"".into());
    assert_eq!((sent.method.as_str(), sent.body), ("POST", Some(body)));
    app.answer("names", 200, ["Ana", "Zoe"]);
    app.tap("Add");
    app.answer("names", 201, "unexpected");
    app.expect("Sent, with a problem");
    app.tap("OK");
    app.expect("Zoe");

    app.relaunch();
    app.disconnect("names");
    app.expect("Zoe");

    app.tap("Log in");
    app.relaunch();
    app.expect_none("Zoe");
    let request = app.answer("names", 401, ());
    assert_eq!(request.headers, [("Authorization".into(), "abc".into())]);
    app.expect("The server answered with an error (401).");
    app.tap("Try again");
    app.answer("names", 200, ["Private"]);
    app.expect("Private");
    app.tap("Forget");
    app.relaunch();
    app.expect_none("Private");
}

fn home_with_panel() -> impl View {
    let size = state(1);
    let filters = move || {
        let draft = state(String::new());
        screen("Filters").content((
            field(draft).placeholder("Draft"),
            select(size, [(1, "Small"), (2, "Large")]).placeholder("Size"),
            button("Help", || go(tag("help".into()))),
        ))
    };
    screen("Home").content((
        text(move || format!("Size {}", size.get())),
        button("Filter", move || panel(filters)),
    ))
}

#[test]
fn a_panel_closes_and_forgets_its_states() {
    let app = App::launch(home_with_panel);
    app.tap("Filter");
    app.type_in("Draft", "Hello");
    app.choose("Size", "Large");
    app.back();
    app.expect("Size 2");
    app.tap("Filter");
    app.expect("Large");
    app.expect_none("Hello");
    app.tap("Help");
    app.expect("help");
    app.back();
    app.expect("Size 2");
}

fn finder() -> impl View {
    let place = state(String::new());
    let find = move || {
        location(move |result| {
            place.set(match result {
                Ok(found) => format!("{} {}", found.latitude, found.longitude),
                Err(refusal) => refusal.to_string(),
            })
        })
    };
    screen("Finder").content((
        text(place),
        button("Find", find),
        button("Notify", move || {
            ask(Permission::Notifications, move |result| {
                place.set(format!("{result:?}"))
            })
        }),
        button("Panel", || {
            panel(|| {
                let draft = state(0);
                let read = move || ask(Permission::Camera, move |_| draft.set(draft.get() + 1));
                screen("Panel").content(button("Ask", read))
            })
        }),
    ))
}

#[test]
fn the_device_answers_only_open_pages() {
    let app = App::launch(finder);
    app.tap("Find");
    app.reply(Ok("48.85,-2.35"));
    app.expect("48.85 -2.35");
    app.tap("Find");
    app.reply(Ok("nonsense"));
    app.expect("This is not available right now.");
    app.tap("Notify");
    app.reply(Ok(""));
    app.expect("Ok(())");
    app.tap("Panel");
    app.tap("Ask");
    app.back();
    app.reply(Ok(""));
    app.expect("Finder");
}

thread_local! {
    static TOKEN: Rc<()> = Rc::default();
}

fn token() -> Rc<()> {
    TOKEN.with(Rc::clone)
}

fn tokens_in_use() -> usize {
    TOKEN.with(Rc::strong_count) - 1
}

#[page("/people")]
fn people() -> impl View {
    let names = state(vec!["Ana", "Zoe"]);
    let page_state = state(token());
    let loaded = query(get::<String>("https://example.com/people"));
    screen("People").content((
        button("Remove", move || names.update(|names| names.truncate(1))),
        list(
            names,
            |name| *name,
            move |name| {
                let row_state = state(token());
                let held = token();
                text(move || {
                    let _ = (&held, row_state.get(), page_state.get());
                    format!("{name} {}", names.get().len())
                })
            },
        ),
        loaded.show(text),
    ))
}

#[test]
fn closed_pages_and_rows_are_freed() {
    let app = App::launch(|| screen("Home").content(button("Open", || go(people()))));
    for _ in 0..3 {
        app.tap("Open");
        app.expect("Zoe 2");
        assert_eq!(tokens_in_use(), 5);
        app.tap("Remove");
        app.expect("Ana 1");
        app.expect_none("Zoe 2");
        app.back();
        assert_eq!(tokens_in_use(), 0);
    }
}

fn from_a_thread() -> impl Future<Output = ()> {
    let done = Arc::new(AtomicBool::new(false));
    poll_fn(move |context| {
        if done.load(Ordering::Acquire) {
            return Poll::Ready(());
        }
        let (done, waker) = (done.clone(), context.waker().clone());
        thread::spawn(move || {
            done.store(true, Ordering::Release);
            waker.wake();
        });
        Poll::Pending
    })
}

#[page("/timers")]
fn timers() -> impl View {
    let log = saved("log", String::new());
    let add = move |text: &str| log.update(|log| log.push_str(text));
    let ticks = state(0);
    let shown = state(true);
    every(1000, move || ticks.update(|n| *n += 1));
    effect(move || {
        if ticks.get() == 2 {
            after(500, move || add("late "));
        }
    });
    let compute = move || {
        spawn(async move {
            sleep(100).await;
            let total = background(
                |numbers: Vec<u64>| numbers.iter().sum::<u64>(),
                vec![1, 2, 3],
            );
            add(&format!("sum {} ", total.await));
            from_a_thread().await;
            add("thread ");
        })
    };
    let child = move || {
        shown.get().then(|| {
            after(5000, move || add("never "));
            text("Child")
                .on_open(move || add("open "))
                .on_close(move || add(&format!("close {} ", ticks.peek())))
        })
    };
    screen("Timers").content((
        text(move || format!("{} ticks", ticks.get())),
        text(log),
        button("Compute", compute),
        toggle(shown).label("Shown"),
        child,
    ))
}

fn start() -> impl View {
    screen("Start").content((
        text(saved("log", String::new())),
        button("Open", || go(timers())),
    ))
}

#[test]
fn tasks_run_and_stop_with_their_view() {
    let app = App::launch(start);
    app.tap("Open");
    app.expect("open ");
    app.tap("Compute");
    app.wait(100);
    while !app.texts().contains(&"open sum 6 thread ".into()) {
        thread::yield_now();
    }
    app.wait(2400);
    app.expect("2 ticks");
    app.expect("open sum 6 thread late ");
    app.tap("Shown");
    app.expect("open sum 6 thread late close 2 ");
    app.tap("Shown");
    app.back();
    app.wait(9000);
    app.expect("open sum 6 thread late close 2 open close 2 ");
}
