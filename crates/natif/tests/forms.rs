use natif::test::App;
use natif::*;

fn sign_up() -> impl View {
    let (name, email, day) = (
        state(String::new()),
        state(String::new()),
        state(String::new()),
    );
    let (has_name, sent) = (state(false), state(0));
    let taken = state(None::<String>);
    let (next, form) = (focus(), form());
    screen("Sign up").content((
        toggle(has_name).label("Add a name"),
        move || {
            has_name.get().then(|| {
                field(name)
                    .placeholder("Name")
                    .max_length(3)
                    .rules(form, [required("Enter your name")])
                    .on_submit(move || next.open())
            })
        },
        field(email)
            .placeholder("Email")
            .help("We never share it")
            .focus(next)
            .error(taken)
            .rules(
                form,
                [
                    required("Enter your email"),
                    is_email("This email is not valid"),
                    rule(|text| !text.ends_with(".test"), "Use a real email"),
                ],
            ),
        date(day)
            .placeholder("Birthday")
            .rules(form, [min_length(10, "Not a day")]),
        button("Send", move || {
            form.submit(move || sent.update(|n| *n += 1))
        }),
        button("Taken", move || taken.set(Some("Already used".into()))),
        button("Forget", move || {
            taken.set(None);
            form.reset();
        }),
        text(move || format!("{} sent, valid: {}", sent.get(), form.is_valid())),
        text(move || format!("Name: {}", name.get())),
    ))
}

#[test]
fn a_form_shows_the_first_problem_of_each_field() {
    let app = App::launch(sign_up);
    app.type_in("Email", "ann");
    app.expect("We never share it");
    app.focus("Email");
    app.expect_none("This email is not valid");
    app.blur();
    app.expect("This email is not valid");
    app.expect_none("We never share it");
    for (email, message) in [
        ("", "Enter your email"),
        ("ann@b.test", "Use a real email"),
        ("ann@b.com", "We never share it"),
    ] {
        app.type_in("Email", email);
        app.expect(message);
    }
    app.type_in("Birthday", "2000");
    app.expect("Not a day");
    app.type_in("Birthday", "");
    app.expect_none("Not a day");

    app.tap("Taken");
    app.expect("Already used");
    app.tap("Forget");
    app.expect("We never share it");
    app.type_in("Email", "");
    app.focus("Email");
    app.tap("Forget");
    app.blur();
    app.expect("We never share it");
    app.focus("Email");
    app.blur();
    app.expect("Enter your email");
    app.type_in("Email", "ann@b.com");
    app.tap("Send");
    app.expect("1 sent, valid: true");
}

#[test]
fn a_wrong_form_moves_the_focus_to_its_first_problem() {
    let app = App::launch(sign_up);
    app.tap("Send");
    app.expect_focus("Email");
    app.tap("Add a name");
    app.expect_none("Enter your name");
    app.tap("Send");
    app.expect_focus("Name");
    app.expect("Enter your name");
    app.type_in("Name", "Éloïse");
    app.expect("Name: Élo");
    app.tap("Forget");
    app.expect_none("Enter your email");
    app.type_in("Email", "ann@b.com");
    app.type_in("Name", "");
    app.expect("0 sent, valid: false");
    app.tap("Add a name");
    app.expect("0 sent, valid: true");
}

fn focus_events() -> impl View {
    let (shown, events) = (state(false), state(String::new()));
    let code = focus();
    screen("Focus").content((
        button("Show", move || {
            code.open();
            shown.set(true);
        }),
        button("Close", close_keyboard),
        move || {
            shown.get().then(|| {
                field(state(String::new()))
                    .placeholder("Code")
                    .focus(code)
                    .on_focus(move || events.update(|events| *events += "in "))
                    .on_blur(move || events.update(|events| *events += "out "))
            })
        },
        text(events),
    ))
}

#[test]
fn a_field_can_get_the_focus_as_it_appears() {
    let app = App::launch(focus_events);
    app.tap("Show");
    app.expect_focus("Code");
    app.tap("Close");
    app.expect("in out ");
}

fn terms() -> impl View {
    let tapped = state("nothing".to_string());
    screen("Terms").content((
        rich_text(move || {
            vec![
                span("I accept the "),
                span("terms").on_tap(move || tapped.set("terms".into())),
                span_icon(Icon::Check),
            ]
        })
        .on_tap(move || tapped.set("paragraph".into())),
        text(move || format!("Tapped: {}", tapped.get())),
    ))
}

#[test]
fn a_part_of_a_text_can_be_tapped() {
    let app = App::launch(terms);
    app.tap("terms");
    app.expect("Tapped: terms");
    app.tap("I accept the terms");
    app.expect("Tapped: paragraph");
}

fn feed() -> impl View {
    let (count, loads) = (state(8), state(0));
    let (search, name) = (
        state(String::new()),
        query(get::<String>("https://a.com/name")),
    );
    let settled = debounced(search, 300);
    let rows = move || (0..count.get()).collect::<Vec<u32>>();
    screen("Feed")
        .refreshes(name)
        .on_refresh(|| sleep(1000))
        .content((
            field(search).placeholder("Search"),
            text(move || format!("Search for {:?}", settled.get())),
            name.show(text),
            text(move || format!("{} loads", loads.get())),
            button("Shorten", move || count.set(7)),
            list(rows, |row| *row, |row| text(format!("Row {row}"))).on_end(move || {
                loads.update(|loads| *loads += 1);
                count.set(12);
            }),
        ))
}

#[test]
fn a_pull_waits_for_everything() {
    let app = App::launch(feed);
    app.answer("/name", 200, "Ann");
    app.expect("Ann");
    app.pull();
    assert!(app.is_refreshing());
    app.wait(1000);
    assert!(app.is_refreshing());
    app.disconnect("/name");
    assert!(!app.is_refreshing());
    app.expect("Ann");
}

#[test]
fn a_list_asks_for_more_once_near_its_end() {
    let app = App::launch(feed);
    app.texts();
    app.expect("Row 11");
    app.texts();
    app.expect("2 loads");
    app.tap("Shorten");
    app.expect("Row 11");
    app.expect("4 loads");
}

#[test]
fn a_debounced_value_waits_for_a_pause() {
    let app = App::launch(feed);
    for text in ["p", "pa"] {
        app.type_in("Search", text);
        app.wait(200);
    }
    app.expect("Search for \"\"");
    app.wait(100);
    app.expect("Search for \"pa\"");
}
