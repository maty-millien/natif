# Toggle

A switch, for a setting that changes at once.

| iPhone | Android | Web |
|---|---|---|
| ![Toggle on iPhone](../images/toggle-ios.webp) | ![Toggle on Android](../images/toggle-android.webp) | ![Toggle on the web](../images/toggle-web.webp) |

```rust
use natif::*;

#[page("/toggle")]
fn example() -> impl View {
    let wifi = state(true);
    screen("Toggle").content(row((
        text("Only on Wi-Fi"),
        space(),
        toggle(wifi).label("Only on Wi-Fi"),
    )))
}
```

## Settings

`.enabled(...)` turns it on or off.
