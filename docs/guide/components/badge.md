# Badge

A small number on an icon, a section or any other view.

| iPhone | Android | Web |
|---|---|---|
| ![Badge on iPhone](../images/badge-ios.webp) | ![Badge on Android](../images/badge-android.webp) | ![Badge on the web](../images/badge-web.webp) |

```rust
use natif::*;

#[page("/badge")]
fn example() -> impl View {
    let count = state(3);
    let unread = move || (count.get() > 0).then(|| count.get().to_string());
    screen("Badge").content((
        row((
            icon(Icon::Mail).badge(unread),
            icon(Icon::Bell).badge(Some(String::new())),
        ))
        .gap(8),
        row((
            text("Messages"),
            space(),
            count_badge(move || count.get().to_string()),
        )),
        button("Read one", move || {
            count.update(|count| *count = (*count - 1).max(0))
        }),
    ))
}
```

## Settings

`.badge(value)` takes an `Option<String>`. An empty text shows a dot, and `None` shows nothing. It works on any view, on a `section`, and on the header button written just before it.

`count_badge("3")` is the same pill alone, to put in a `row`.
