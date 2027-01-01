# Badge

A small number on an icon, a section or any other view.

| iPhone | Android | Web |
|---|---|---|
| ![Badge on iPhone](../images/badge-ios.webp) | ![Badge on Android](../images/badge-android.webp) | ![Badge on the web](../images/badge-web.webp) |

```rust
{{#include ../../../../examples/book/src/components/badge.rs}}
```

## Settings

`.badge(value)` takes an `Option<String>`. An empty text shows a dot, and `None` shows nothing. It works on any view, on a `section`, and on the header button written just before it.

`count_badge("3")` is the same pill alone, to put in a `row`.
