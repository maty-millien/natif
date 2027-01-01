# Icon

A small drawing that takes the color of the text. `Icon::Custom("leaf")` shows an [icon of your app](../assets.md).

| iPhone | Android | Web |
|---|---|---|
| ![Icon on iPhone](../images/icon-ios.webp) | ![Icon on Android](../images/icon-android.webp) | ![Icon on the web](../images/icon-web.webp) |

```rust
use natif::*;

#[page("/icon")]
fn example() -> impl View {
    screen("Icon").content(
        row((
            icon(Icon::Home),
            icon(Icon::Heart).color(Danger),
            icon(Icon::StarFilled).color(Accent).size(10),
            icon(Icon::Custom("leaf")),
        ))
        .gap(5),
    )
}
```

## Settings

`.size(10)` and `.color(Accent)` change its look. Add `.label(...)` if the icon is the only sign of what it does.
