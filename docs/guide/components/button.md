# Button

Runs an action on a tap.

| iPhone | Android | Web |
|---|---|---|
| ![Button on iPhone](../images/button-ios.webp) | ![Button on Android](../images/button-android.webp) | ![Button on the web](../images/button-web.webp) |

```rust
use natif::*;

#[page("/button")]
fn example() -> impl View {
    let count = state(0);
    screen("Button").content((
        text(move || format!("{} in the basket", count.get())),
        button("Add", move || count.update(|count| *count += 1)),
        button("Share", || ()).icon(Icon::Share),
        button("Cancel", || ()).plain(),
        button("Empty the basket", move || count.set(0))
            .danger()
            .enabled(move || count.get() > 0),
    ))
}
```

## Settings

| Setting | Use |
|---|---|
| `.icon(Icon::Share)` | Adds an icon |
| `.plain()` | No background |
| `.danger()` | For an action that deletes |
| `.enabled(state)` | Turns the button on or off |
