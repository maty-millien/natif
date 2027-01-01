# Rich text

Several styles in one paragraph. Each part is a `span`.

| iPhone | Android | Web |
|---|---|---|
| ![Rich text on iPhone](../images/rich-text-ios.webp) | ![Rich text on Android](../images/rich-text-android.webp) | ![Rich text on the web](../images/rich-text-web.webp) |

```rust
{{#include ../../../../examples/book/src/components/rich_text.rs}}
```

## Settings

A part accepts `color`, the text settings, `style`, `on_tap` and `opens`. One that can be tapped has the main color, unless you give another. `span_icon(icon)` adds an icon.

Use `move ||` in front of the `vec!` if it follows a value. `.selectable()` also works here.
