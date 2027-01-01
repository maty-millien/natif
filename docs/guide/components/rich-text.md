# Rich text

Several styles in one paragraph. Each part is a `span`.

| iPhone | Android | Web |
|---|---|---|
| ![Rich text on iPhone](../images/rich-text-ios.webp) | ![Rich text on Android](../images/rich-text-android.webp) | ![Rich text on the web](../images/rich-text-web.webp) |

```rust
use natif::*;

#[page("/rich-text")]
fn example() -> impl View {
    let accepted = state(false);
    screen("Rich text").content((
        rich_text(move || {
            vec![
                span("I accept the "),
                span("terms").semibold().on_tap(move || accepted.set(true)),
                span(" and the "),
                span("rules").italic(),
                span(". "),
                span_icon(Icon::Check).color(if accepted.get() { Accent } else { Muted }),
            ]
        }),
        rich_text(vec![
            span("Old price "),
            span("12 EUR").strike(),
            span(" 9 EUR").bold(),
        ]),
    ))
}
```

## Settings

A part accepts `color`, the text settings, `style`, `on_tap` and `opens`. One that can be tapped has the main color, unless you give another. `span_icon(icon)` adds an icon.

Use `move ||` in front of the `vec!` if it follows a value. `.selectable()` also works here.
