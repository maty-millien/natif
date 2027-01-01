use natif::test::App;
use natif::*;

fn order() -> impl View {
    let (agreed, size, place) = (state(false), state(1), state("home"));
    let (start, end, hour) = (
        state(String::new()),
        state(String::new()),
        state(String::new()),
    );
    let (log, form) = (state("nothing".to_string()), form());
    let note = move |name: &'static str| move || log.set(name.into());
    let places = move || {
        let places = ["home", "work"]
            .map(|name| item(name, move || place.set(name)).checked(place.get() == name));
        vec![
            item("Edit", note("edit")).icon(Icon::Edit),
            item("Lock", note("lock")).enabled(false),
            submenu("Move to", places),
        ]
    };
    let cart = move || agreed.get().then(|| "2".to_string());
    screen("Order")
        .menu(Icon::More, "More", [item("Help", note("help"))])
        .action(Icon::Cart, "Cart", || {})
        .badge(cart)
        .title_view(text("Custom title"))
        .content((
            checkbox("I agree", agreed),
            radio(size, [(1, "Small"), (2, "Large")]),
            segmented(size, [(1, "S"), (2, "L")]),
            menu("Options", places),
            text(move || format!("{} {} {}", agreed.get(), size.get(), place.get())),
            text(log),
            (
                date_range(start, end)
                    .placeholder("Stay")
                    .rules(form, [required("Choose the days")]),
                text(move || format!("From {:?} to {:?}", start.get(), end.get())),
                time(hour).placeholder("Hour"),
            ),
            button("Send", move || form.submit(note("sent"))),
            button("Delete", move || {
                let choices = [choice("For everyone", Role::Danger, note("deleted"))];
                action_sheet("Delete?", "", choices);
            }),
            button("Save", || toast("Saved")),
            button("Archive", move || {
                toast_action("Archived", "Undo", note("undone"))
            }),
        ))
}

#[test]
fn a_choice_changes_its_value() {
    let app = App::launch(order);
    app.expect("Custom title");
    assert_eq!(app.badge("Cart"), None);
    app.tap("I agree");
    app.tap("Large");
    app.expect("true 2 home");
    assert_eq!(app.badge("Cart").as_deref(), Some("2"));
    app.tap("S");
    app.choose("Options", "work");
    app.expect("true 1 work");
    app.choose("Options", "Edit");
    app.expect("edit");
    app.choose("More", "Help");
    app.expect("help");
}

#[test]
fn a_range_of_days_fills_two_values() {
    let app = App::launch(order);
    app.tap("Send");
    app.expect("Choose the days");
    app.type_in("Stay", "2027-01-02/2027-01-05");
    app.expect("From \"2027-01-02\" to \"2027-01-05\"");
    app.tap("Send");
    app.expect("sent");
    app.type_in("Stay", "");
    app.expect("From \"\" to \"\"");
}

#[test]
fn a_message_goes_away_or_acts() {
    let app = App::launch(order);
    app.tap("Delete");
    app.tap("Cancel");
    app.expect("nothing");
    app.tap("Delete");
    app.tap("For everyone");
    app.expect("deleted");
    app.tap("Save");
    app.expect("Saved");
    app.wait(4000);
    app.expect_none("Saved");
    app.tap("Archive");
    app.tap("Undo");
    app.expect("undone");
    app.expect_none("Archived");
}

#[page("/draft")]
fn draft() -> impl View {
    let note = state(String::new());
    let is_changed = move || !note.get().is_empty();
    confirm_leave(is_changed, "Leave?", "Your text will be lost.", "Leave");
    screen("Draft").content((
        field(note).placeholder("Note"),
        button("Panel", move || {
            panel_sized(
                PanelShape::new().sizes([PanelSize::Share(0.5)]).locked(),
                || (text("Locked"), button("Done", close_panel)),
            )
        }),
    ))
}

#[page("/")]
fn home() -> impl View {
    let count = saved("count", 0);
    screen("Home").content((
        button("Write", || go_full(draft())),
        button("Count", move || count.update(|count| *count += 1)),
        button("Unsaved panel", || {
            panel(|| {
                confirm_leave(true, "Close?", "", "Close it");
                text("In the panel")
            })
        }),
    ))
}

fn app() -> impl View {
    let count = saved("count", 0);
    let badge = move || (count.get() > 0).then(|| count.get().to_string());
    sections([section("Home", Icon::Home, home()).badge(badge)])
}

#[test]
fn a_page_asks_before_losing_changes() {
    let app = App::launch(app);
    app.tap("Write");
    app.back();
    app.tap("Write");
    app.type_in("Note", "Hi");
    app.back();
    app.expect("Leave?");
    app.tap("Cancel");
    app.expect("Draft");
    app.back();
    app.tap("Leave");
    app.expect("Home");
    app.tap("Unsaved panel");
    app.back();
    app.tap("Close it");
    app.expect_none("In the panel");
    app.tap("Write");
    app.type_in("Note", "Hi");
    back();
    app.expect("Home");
}

#[test]
#[should_panic(expected = "this panel is locked")]
fn a_locked_panel_stays() {
    let app = App::launch(app);
    app.tap("Write");
    app.tap("Panel");
    app.back();
}

#[test]
fn a_section_shows_a_badge() {
    let app = App::launch(app);
    assert_eq!(app.badge("Home"), None);
    app.tap("Count");
    assert_eq!(app.badge("Home").as_deref(), Some("1"));
}
