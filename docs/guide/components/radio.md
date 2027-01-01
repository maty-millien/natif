# Radio

One choice among a few, all visible.

| iPhone | Android | Web |
|---|---|---|
| ![Radio on iPhone](../images/radio-ios.webp) | ![Radio on Android](../images/radio-android.webp) | ![Radio on the web](../images/radio-web.webp) |

```rust
use natif::*;

#[page("/radio")]
fn example() -> impl View {
    let size = state(2);
    screen("Radio").content((
        text("Size").semibold(),
        radio(size, [(1, "Small"), (2, "Medium"), (3, "Large")]),
    ))
}
```

## Settings

The choices are pairs, with the value and its label. `.error(...)` and `.help(...)` show a text under them.
