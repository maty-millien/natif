# Text

A text on one or several lines.

| iPhone | Android | Web |
|---|---|---|
| ![Text on iPhone](../images/text-ios.webp) | ![Text on Android](../images/text-android.webp) | ![Text on the web](../images/text-web.webp) |

```rust
{{#include ../../../../examples/book/src/components/text.rs}}
```

## Settings

| Setting | Use |
|---|---|
| `.small()`, `.large()`, `.title()`, `.display()` | Size |
| `.medium()`, `.semibold()`, `.bold()`, `.italic()` | Weight and slant |
| `.underline()`, `.strike()`, `.uppercase()` | Lines and capitals |
| `.max_lines(2)`, `.truncate()` | Cuts a long text. `truncate` keeps one line |
| `.selectable()` | Lets the user select and copy the text |

The other text settings are in [Style](../guides/style.md).
