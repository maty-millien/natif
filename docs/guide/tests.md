# Tests

`natif::test::App` runs the app without a screen. A test uses it like a person would, then checks what is shown. Run the tests with `cargo test`.

```rust
use natif::*;

fn app() -> impl View {
    let names = query(get::<Vec<String>>("https://example.com/names"));
    let email = saved("email", String::new());
    screen("Team").refreshes(names).content((
        field(email).placeholder("Email"),
        button("Copy", move || copy_text(email.get())),
        names.show(|names| text(names.join(", "))),
    ))
}

#[test]
fn shows_the_team() {
    let app = test::App::launch(app);
    app.answer("/names", 200, ["Ana", "Leo"]);
    app.expect("Ana, Leo");
    app.pull();
    app.disconnect("/names");
    app.expect("Ana, Leo");
}

#[test]
fn keeps_the_email() {
    let app = test::App::launch(app);
    app.type_in("Email", "ana@example.com");
    app.relaunch();
    app.tap("Copy");
    assert_eq!(app.copied().as_deref(), Some("ana@example.com"));
}
```

Files, saved values and databases are kept in memory, and each launch starts empty. `relaunch()` opens the app again with them.

## Use the app

| Need | Code |
|---|---|
| Tap a view | `tap("Add")`, `double_tap("Photo")`, `long_press("Photo")` |
| Write in a field | `type_in("Email", "ana@example.com")`, with its placeholder |
| Enter or leave a field | `focus("Email")`, `blur()` |
| Choose in a `select` or a `menu` | `choose("Options", "Edit")` |
| Move a slider | `slide("Volume", 0.8)` |
| Run the action of a row | `swipe("Mail 2", "Delete")` |
| Pull the page to refresh it | `pull()` |
| Change the section, or go back | `select("About")`, `back()` |
| Let time pass | `wait(300)`, in milliseconds |

A view with `.test_id("save")` is also found by this id.

## Check the result

| Need | Code |
|---|---|
| A text is shown, or not | `expect("1 taps")`, `expect_none("Error")` |
| A field is in use | `expect_focus("Email")` |
| The page is refreshing | `is_refreshing()` |
| The badge of a section or a view | `badge("Mails")` |
| The copied text | `copied()` |
| The notifications sent | `notifications()` |
| The last place a list was asked to scroll to | `scrolled()` |
| The orientation asked | `orientation()` |

## Answer requests

| Need | Code |
|---|---|
| Answer in JSON | `answer("/names", 200, ["Ana"])`. Part of the address is enough. It returns the request, to check what was sent |
| Answer with headers and raw data | `answer_raw("/photo", 200, &[("ETag", "1")], bytes)` |
| Cut the network, or never answer | `disconnect("/names")`, `time_out("/names")` |
| List the requests that wait | `requests()` |

## Change the device

| Need | Code |
|---|---|
| Answer a question to the device, such as a photo, a position, a chosen file or a link to open | `reply(Ok("48.85,-2.35"))` |
| Change the network, or put the app in the background | `set_network(...)`, `set_active(false)` |
| Change the screen | `set_window(...)`, `set_dark(true)` |
| Change the languages | `set_languages(&["fr-FR"])` |
| Choose the device | `App::launch_on(device, app)`, starting from `natif::test::device()` |

For your own native functions, see [Native components and functions](native.md#functions-and-events). The [tests of recipes](../../examples/recipes/src/tests.rs) show a complete app.
