use natif::test::{App, Body};
use natif::*;

fn calls() -> impl View {
    let (token, renewals) = (state("old".to_string()), state(0));
    before_request(move |request| {
        let token = ("Authorization".to_string(), token.get());
        request.headers.push(token);
    });
    renew_login(move || async move {
        renewals.update(|count| *count += 1);
        match fetch(post::<String>("https://a.com/renew").json(&())).await {
            Ok(new) => {
                token.set(new);
                true
            }
            Err(_) => false,
        }
    });
    let result = state(String::new());
    let name = query(get::<String>("https://a.com/name").response());
    let raw =
        send(|| request::<Bytes>("PATCH", "https://a.com/raw").bytes(Bytes(vec![0, 255]), "a/b"))
            .then(move |bytes| result.set(format!("{bytes:?}")))
            .failed(move |error| result.set(format!("{error:?}")));
    let is_open = state(true);
    screen("Calls").content((
        name.show(|answer| text(format!("{} {:?}", answer.data, answer.header("ETag")))),
        move || {
            let slow = || query(get::<String>("https://a.com/slow")).show(text);
            is_open.get().then(slow)
        },
        button("Close", move || is_open.set(false)),
        button("Send", move || raw.start()),
        button("Cancel", move || raw.cancel()),
        text(result),
        text(move || format!("{} renewals, sending: {}", renewals.get(), raw.sending())),
    ))
}

#[test]
fn a_login_is_renewed_once_for_all_the_calls() {
    let app = App::launch(calls);
    app.tap("Send");
    app.answer("/raw", 401, ());
    app.answer("/name", 401, ());
    app.expect("1 renewals, sending: true");
    app.answer("/renew", 200, "new");
    let request = app.answer_raw("/name", 200, &[("etag", "7")], "\"Ann\"");
    assert_eq!(request.headers[0].1, "new");
    app.expect("Ann Some(\"7\")");
    let request = app.answer_raw("/raw", 200, &[], [1, 200]);
    assert_eq!(request.body, Some(Body::Base64("AP8=".into())));
    app.expect("Bytes([1, 200])");
    app.answer("/slow", 401, ());
    app.answer("/slow", 200, "Late");
    app.expect("Late");
    app.expect("1 renewals, sending: false");
}

#[test]
fn a_login_that_cannot_be_renewed_gives_the_refusal() {
    let app = App::launch(calls);
    app.tap("Send");
    app.answer("/raw", 401, "no");
    app.answer("/renew", 401, ());
    app.expect("Status(401, \"\\\"no\\\"\")");
    app.tap("Send");
    app.answer("/raw", 401, ());
    app.answer("/renew", 200, "new");
    app.answer("/raw", 401, "again");
    app.expect("Status(401, \"\\\"again\\\"\")");
    app.expect("2 renewals, sending: false");
}

#[test]
fn a_call_is_cancelled_or_takes_too_long() {
    let app = App::launch(calls);
    app.tap("Close");
    app.tap("Send");
    app.tap("Cancel");
    assert_eq!(app.requests(), ["https://a.com/name"]);
    app.expect("0 renewals, sending: false");
    app.expect_none("Timeout");
    app.tap("Send");
    app.time_out("/raw");
    app.expect("Timeout");
}

async fn work_on_files() -> Result<String, FileError> {
    write_text("notes/a.txt", "Hello").await?;
    write_file("notes/deep/b", Bytes(vec![1])).await?;
    move_file("notes/a.txt", "c.txt").await?;
    keep_file(app_file("c.txt"), "notes/d.txt").await?;
    let before = list_files("notes/").await?;
    delete_file("notes/deep").await?;
    let refused = [
        read_text("notes/../c.txt").await,
        read_text("/c.txt").await,
        read_text("notes/a.txt").await,
    ];
    let (root, text) = (list_files("").await?, read_text("notes/d.txt").await?);
    Ok(format!("{before:?} {root:?} {text} {refused:?}"))
}

fn files() -> impl View {
    let result = state(String::new());
    spawn(async move { result.set(work_on_files().await.unwrap()) });
    let sent = send(move || {
        post::<()>("https://a.com/files")
            .file("one", app_file("notes/d.txt"))
            .file("two", app_file("photos/e.png"))
    });
    let chosen = move |file: Result<File, Refusal>| {
        result.set(file.map_or_else(
            |refusal| refusal.to_string(),
            |file| format!("{} {} {:?}", file.name(), file.kind(), file.size()),
        ));
    };
    screen("Files").content((
        text(result),
        button("Send", move || sent.start()),
        button("Choose", move || choose_file(&["text/plain"], chosen)),
        button("Copy", || copy_text("Copied")),
        button("Paste", move || {
            paste(move |clip| result.set(format!("{clip:?}")))
        }),
        button("Camera", move || {
            permission(Permission::Camera, move |state| {
                result.set(format!("{state:?}"))
            })
        }),
    ))
}

#[test]
fn files_stay_in_the_folder_of_the_app() {
    let app = App::launch(files);
    app.expect(
        "[\"d.txt\", \"deep/\"] [\"c.txt\", \"notes/\"] Hello \
         [Err(WrongPath), Err(WrongPath), Err(Missing)]",
    );
    app.tap("Send");
    let request = app.answer("/files", 200, ());
    let sent = request.files.iter();
    let sent: Vec<_> = sent
        .map(|file| {
            (
                file.address.as_str(),
                file.name.as_str(),
                file.kind.as_str(),
            )
        })
        .collect();
    let expected = [
        ("app:notes/d.txt", "d.txt", "text/plain"),
        ("app:photos/e.png", "e.png", "image/png"),
    ];
    assert_eq!(sent, expected);
}

#[test]
fn the_system_answers_the_app() {
    let app = App::launch(files);
    app.tap("Choose");
    app.reply(Ok(
        r#"[{"name":"a.txt","address":"file:///a.txt","kind":"text/plain","size":3}]"#,
    ));
    app.expect("a.txt text/plain Some(3)");
    app.tap("Choose");
    app.reply(Err("cancelled"));
    app.expect("Cancelled.");
    app.tap("Copy");
    assert_eq!(app.copied().as_deref(), Some("Copied"));
    for (reply, shown) in [
        ("null", "Ok(None)"),
        (r#"{"Text":"Hi"}"#, "Ok(Some(Text(\"Hi\")))"),
    ] {
        app.tap("Paste");
        app.reply(Ok(reply));
        app.expect(shown);
    }
    app.tap("Camera");
    app.reply(Ok("unasked"));
    app.expect("NotAsked");
}

thread_local! {
    static VISITS: std::cell::RefCell<Vec<String>> = const { std::cell::RefCell::new(vec![]) };
}

fn visits() -> String {
    VISITS.take().join(" ")
}

#[page("/visits/{name}")]
fn visited(name: String) -> impl View {
    let note = |name: String, mark| {
        move || VISITS.with_borrow_mut(|visits| visits.push(format!("{name}{mark}")))
    };
    on_page_shown(note(name.clone(), '+'));
    on_page_hidden(note(name.clone(), '-'));
    screen(name)
}

#[test]
fn a_page_knows_when_it_is_shown() {
    let app = App::launch(|| {
        sections([
            section("One", Icon::Home, visited("a".into())),
            section("Two", Icon::Home, visited("b".into())),
        ])
    });
    assert_eq!(visits(), "a+");
    app.select("Two");
    assert_eq!(visits(), "a- b+");
    go(visited("c".into()));
    assert_eq!(visits(), "b- c+");
    replace(visited("d".into()));
    assert_eq!(visits(), "c- d+");
    panel(|| text("Above"));
    app.back();
    assert_eq!(visits(), "");
    app.set_active(false);
    assert_eq!(visits(), "d-");
    app.set_active(true);
    open("/visits/a");
    assert_eq!(visits(), "d+ d- a+");
}

fn status() -> impl View {
    let changes = state(String::new());
    on_app_state(move |state| changes.update(|changes| *changes += &format!("{state:?} ")));
    let shown = state(0);
    on_page_shown(move || shown.update(|count| *count += 1));
    screen("Status").content((
        text(move || format!("{:?} {}", network(), is_online())),
        text(move || format!("{changes}{:?}", app_state(), changes = changes.get())),
        text(move || format!("Shown {}", shown.get())),
    ))
}

#[test]
fn the_app_follows_the_network_and_its_own_state() {
    let app = App::launch(status);
    app.expect("Wifi true");
    app.expect("Shown 1");
    app.set_network(Network::Offline);
    app.expect("Offline false");
    app.set_active(false);
    app.expect("Background Background");
    app.set_active(true);
    app.expect("Background Active Active");
    app.expect("Shown 2");
}
