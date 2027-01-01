use natif::test::{App, ScrollTo, When};
use natif::*;

fn mails() -> impl View {
    let mails = state(vec![(1_u64, "Today"), (2, "Today"), (3, "Older")]);
    let (place, log) = (scroller(), state(String::new()));
    let swipes = move |(id, _)| {
        let remove = move || mails.update(|mails| mails.retain(|mail| mail.0 != id));
        vec![
            swipe("Delete", Icon::Delete, remove).danger(),
            swipe("Pin", Icon::Pin, move || log.set(format!("Pinned {id}"))).at_start(),
        ]
    };
    screen("Mails").content((
        text(log),
        button("Write", move || {
            mails.update(|mails| mails.push((4, "Older")));
            place.to(&4_u64);
        }),
        button("End", move || place.to_end()),
        button("Nowhere", move || place.to(&9_u64)),
        list(
            mails,
            |mail| mail.0,
            |mail| text(format!("Mail {}", mail.0)),
        )
        .groups(|mail| mail.1)
        .swipes(swipes)
        .scroller(place),
    ))
}

#[test]
fn a_row_is_swiped_and_keeps_its_group() {
    let app = App::launch(mails);
    let titles = |app: &App<_>| {
        let texts = app.texts().into_iter();
        let titles = texts.filter(|text| ["Today", "Older"].contains(&text.as_str()));
        titles.collect::<Vec<_>>()
    };
    assert_eq!(titles(&app), ["Today", "Older"]);
    app.swipe("Mail 2", "Pin");
    app.expect("Pinned 2");
    app.swipe("Mail 3", "Delete");
    app.expect_none("Mail 3");
    assert_eq!(titles(&app), ["Today"]);
}

#[test]
fn a_list_scrolls_to_a_new_row() {
    let app = App::launch(mails);
    app.tap("Nowhere");
    assert_eq!(app.scrolled(), None);
    app.tap("Write");
    assert_eq!(app.scrolled(), Some(ScrollTo::Row(3)));
    app.tap("End");
    assert_eq!(app.scrolled(), Some(ScrollTo::End));
}

#[page("/orders/{id}")]
fn order(id: u32) -> impl View {
    screen(format!("Order {id}"))
}

fn reminders() -> impl View {
    let result = state(String::new());
    let send = move |notification: Notification| {
        notify(notification, move |reply| result.set(format!("{reply:?}")));
    };
    orientation(Orientation::Portrait);
    screen("Reminders").content((
        button("Order", move || {
            send(
                Notification::new("order", "Ready", "Come")
                    .opens(order(7))
                    .channel("orders"),
            )
        }),
        button("Weekly", move || {
            send(Notification::new("order", "Market", "").weekly(Day::Sunday, "08:00"))
        }),
        button("Cancel", || cancel_notification("order")),
        button("Address", move || {
            push_address(move |address| result.set(format!("{address:?}")))
        }),
        text(result),
    ))
}

#[test]
fn a_notification_is_replaced_and_cancelled() {
    let app = App::launch(reminders);
    assert_eq!(app.orientation(), Orientation::Portrait);
    app.tap("Order");
    app.reply(Ok(""));
    app.expect("Ok(())");
    assert_eq!(app.notifications()[0].page.as_deref(), Some("/orders/7"));
    app.tap("Weekly");
    app.reply(Err("past"));
    app.expect("Err(Past)");
    let notifications = app.notifications();
    let time = "08:00".to_string();
    assert_eq!(notifications.len(), 1);
    assert_eq!(notifications[0].when, When::Weekly { day: 7, time });
    app.tap("Cancel");
    assert_eq!(app.notifications(), []);
    app.tap("Address");
    app.reply(Ok("abc"));
    app.expect("Ok(\"abc\")");
}
