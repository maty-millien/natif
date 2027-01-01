# Text

A text on one or several lines.

| iPhone | Android | Web |
|---|---|---|
| ![Text on iPhone](../images/text-ios.webp) | ![Text on Android](../images/text-android.webp) | ![Text on the web](../images/text-web.webp) |

```rust
use natif::*;

#[page("/text")]
fn example() -> impl View {
    screen("Text").content((
        text("Pasta with tomatoes").title().semibold(),
        text("Ready in 15 minutes").color(Muted),
        text("new recipe").small().uppercase().letter_spacing(1.0),
        text("Boil the water, add some salt, then cook the pasta until it is ready.").max_lines(1),
        text("You can select and copy this text.").selectable(),
    ))
}
```

## Settings

| Setting | Use |
|---|---|
| `.small()`, `.large()`, `.title()`, `.display()` | Size |
| `.medium()`, `.semibold()`, `.bold()`, `.italic()` | Weight and slant |
| `.underline()`, `.strike()`, `.uppercase()` | Lines and capitals |
| `.max_lines(2)`, `.truncate()` | Cuts a long text. `truncate` keeps one line |
| `.selectable()` | Lets the user select and copy the text |

The other text settings are in [Style](../style.md).
