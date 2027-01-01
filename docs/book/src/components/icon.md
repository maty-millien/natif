# Icon

A small drawing that takes the color of the text. `Icon::Custom("leaf")` shows an [icon of your app](../guides/assets.md).

| iPhone | Android | Web |
|---|---|---|
| ![Icon on iPhone](../images/icon-ios.webp) | ![Icon on Android](../images/icon-android.webp) | ![Icon on the web](../images/icon-web.webp) |

```rust
{{#include ../../../../examples/book/src/components/icon.rs}}
```

## Settings

`.size(10)` and `.color(Accent)` change its look. Add `.label(...)` if the icon is the only sign of what it does.
