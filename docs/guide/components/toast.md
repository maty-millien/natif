# Toast

A short message that goes away alone.

| iPhone | Android | Web |
|---|---|---|
| ![Toast on iPhone](../images/toast-ios.webp) | ![Toast on Android](../images/toast-android.webp) | ![Toast on the web](../images/toast-web.webp) |

```rust
use natif::*;

#[page("/toast")]
fn example() -> impl View {
    let log = state("Nothing yet".to_string());
    screen("Toast").content((
        button("Save", || toast("Saved")),
        button("Delete", move || {
            log.set("Deleted".into());
            toast_action("Deleted", "Undo", move || log.set("Back again".into()))
        }),
        text(log),
    ))
}
```

## Settings

`toast_action(text, button, action)` adds a button. A new message replaces the former one.
