# Changes

What is new in each version of natif, and what an app must change.

## Next version

These are the changes since 0.1.4.

### What an app must change

Most apps build without any change. Look for these points in yours.

**The body and the files of a request have a new form.** This concerns tests that read a request, and `before_request` if it reads the body.

Before:

```rust
let request = app.answer("/notes", 201, ());
assert_eq!(request.body.as_deref(), Some("\"Hello\""));
assert_eq!(request.files, [("photo".into(), "photo.jpg".into())]);
```

After:

```rust
use natif::test::Body;

let request = app.answer("/notes", 201, ());
assert_eq!(request.body, Some(Body::Text("\"Hello\"".into())));
assert_eq!(request.files[0].field, "photo");
assert_eq!(request.files[0].address, "photo.jpg");
```

**`Error` and `Refusal` have more cases.** A `match` that lists every case must add `Error::Timeout`, `Error::Database` and `Refusal::Past`, or end with `_`.

Before:

```rust
match error {
    Error::Offline => "No network",
    Error::Status(..) => "The server refused",
    Error::Unreadable(_) => "Strange answer",
}
```

After:

```rust
match error {
    Error::Offline => "No network",
    Error::Timeout => "Too slow",
    Error::Status(..) => "The server refused",
    Error::Unreadable(_) => "Strange answer",
    Error::Database(_) => "The database failed",
}
```

**`section` takes a title that can change.** It accepts `"Notes"`, a `String` or a function, but no longer a `&String`, nor the result of `.into()`.

Before:

```rust
section(&name, Icon::Book, notes())
```

After:

```rust
section(name.clone(), Icon::Book, notes())
```

### What works differently

Nothing to change in the code, but the app behaves in another way.

- **Words of natif**: "Try again", "Cancel" and the error messages are now in the language of the device, in 10 languages. To keep English, call `set_language(Some("en"))` in `app()`.
- **Time limit of a request**: still 30 seconds, but only while no data moves. A long transfer that still progresses is no longer cut. After this limit, the error is `Error::Timeout` instead of `Error::Offline`.
- **Stopped loads**: when no page needs the data any more, the request is stopped.
- **Web links**: a view with `.opens(page)` is now a real link, which can open in a new tab.
- **Live changes**: `cargo run` now changes the running app instead of opening it again, and keeps the page and the values.
- **Android permission**: the app now has the `ACCESS_NETWORK_STATE` permission, to know if the device is online. Android does not ask the user.
- **Tests**: the messages of a failed test have changed. This only matters for a test that checks the text of a panic.

### What is new

**Views**
- `checkbox`, `radio`, `segmented`, `menu`, `progress`, `time`, `date_time`, `date_range`, `rich_text`, `divider`, `space`, `count_badge`.
- `toast`, `action_sheet`, and badges on views, sections and header buttons.
- Lists: groups, swipe actions, scrolling to a row, loading at the end.
- Images: headers, a placeholder, a blurred preview, another image on failure. SVG images with colors.
- Up to 24 views in a tuple, instead of 12.

**Fields and forms**
- Rules and messages with `form`, help, errors, a counter and a maximum length.
- Phone, whole number and code keyboards, capitals, correction, return key and autofill.
- Focus from the code, and events when a field is entered or left.

**Style**
- Every color of the theme, dark mode from the code, one style per system.
- Styles for a pressed, hovered, focused or disabled view.
- Wrapping rows, percentages, shares of the free space, minimum and maximum sizes, free positions, pinned views, exact values.
- One side of a border or of the corners, clipping, ratio, italic, underline, strike, line height, letter spacing.

**Pages**
- `replace`, `go_full`, `back_to_start`, protected pages with `.login`, and `confirm_leave`.
- Panels with a size. Large title, no header, a view as title, menu in the header.
- `on_page_shown` and `on_page_hidden`.

**Data**
- `pages` for long lists, and `fresh_for`, `reload_on_return`, `reload_on_network`, `reload_every`.
- `patch` and any other method, headers of the answer, raw data, files, `timeout`, `cancel`, `fetch(call).await`, token renewal with `renew_login`.
- Files of the app, and files chosen on the device. `debounced`. Pull to refresh.

**Database**
- SQLite on the three systems with `database`: versions of the tables, transactions, and `live` queries that follow the changes.

**Languages**
- `natif::texts!`, with plurals and choices. Numbers, money and dates in the language of the user.

**Device**
- Notifications now, later, repeated, or sent by a server.
- Share, copy, paste, open a link or the settings, read a permission, network state, app in the background.
- Details of the device and the window, orientation, double tap and long press.
- Settings for screen readers.

**Tools**
- `cargo run doctor`, `cargo run publish`, an `.apk` with `--apk`, variants, `.env` files, a launch screen, and a web server that prepares the first page.
- Mistakes in the code of an app are explained in simple words by the compiler.

**Tests**
- `natif::test::App` can give the focus, pull, swipe, double tap, press for long, change the network, the language, the window and the device, and read badges, notifications and requests.

## Versions up to 0.1.4

Their changes are on the [releases page](https://github.com/maty-millien/natif/releases).
