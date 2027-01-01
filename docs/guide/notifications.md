# Notifications

```rust
use natif::*;

#[page("/order/{id}")]
fn order(id: u32) -> impl View {
    screen(format!("Order {id}")).content(())
}

fn remind() {
    let reminder = Notification::new("order-7", "Your order", "It is ready")
        .opens(order(7))
        .daily("08:00");
    notify(reminder, |result| {
        if let Err(refusal) = result {
            alert("No reminder", refusal.to_string());
        }
    });
}
```

| When | Code |
|---|---|
| Now | Nothing to add |
| After a delay | `.after(60_000)`, in milliseconds |
| At a date | `.at("2027-01-31T18:30")`. A date already past gives `Refusal::Past` |
| Every day, or every week | `.daily("08:00")`, `.weekly(Day::Monday, "08:00")` |

- Add `notifications` to the [permissions](device.md). `notify` asks the user when needed.
- The first text is an id. A notification with the same id replaces the former one, and `cancel_notification("order-7")` removes it. `cancel_notifications()` removes them all.
- Times are those of the device. Android can show a notification a few minutes late.
- On Android, users can turn off each kind of notification. List the kinds in `app()` with `channels([channel("orders", "Your orders").urgent()])`, and choose one with `.channel("orders")`.
- On the web, only `now` and `.after` work, while the site is open.

## From a server

`push_address(|result| ...)` gives the address of the device. Send it to your server. It can change, so send it at each start of the app. On the web, it gives `Unavailable`.

```toml
[package.metadata.natif]
push = true

[package.metadata.natif.android]
files = { "google-services.json" = "google-services.json" }
```

| System | To prepare | What the server sends |
|---|---|---|
| **iPhone** | With a paid Apple developer account, set `team`, turn on Push Notifications for the app identifier, make a new App Store profile, and create an APNs key (a `.p8` file) | To Apple's service (APNs): `{ "aps": { "alert": { "title": "...", "body": "..." } }, "page": "/orders/7" }` |
| **Android** | Create a Firebase project with an Android app that has the same `id` as yours, and put its `google-services.json` next to `Cargo.toml` | To Google's service (FCM): `{ "message": { "token": "...", "notification": { "title": "...", "body": "..." }, "data": { "page": "/orders/7" } } }` |

- The phone shows the message by itself. A tap opens the page written in `page`.
- `push_address` does not ask for the permission. Ask for it first with `ask(Permission::Notifications, ...)`.
- For iPhone, send the message by HTTP/2 to `https://api.push.apple.com/3/device/ADDRESS`, or to `api.sandbox.push.apple.com` for an app opened with `cargo run ios`. The headers are `apns-topic` with the `id` of the app, `apns-push-type: alert`, `apns-priority: 10`, and `authorization: bearer TOKEN`, a token (JWT) signed with the key. `"sound": "default"` inside `aps` adds a sound.
- For Android, send the message to `https://fcm.googleapis.com/v1/projects/PROJECT/messages:send`, with an access token of the Firebase service account. Inside `message`, `"android": { "notification": { "channel_id": "orders", "tag": "order-7" } }` chooses the channel, and replaces the former message with the same `tag`.
- An Android phone without Google Play services gives `Unavailable`.
