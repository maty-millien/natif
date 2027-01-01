# Row and col

`col` puts views under each other, and `row` side by side.

| iPhone | Android | Web |
|---|---|---|
| ![Row and col on iPhone](../images/layout-ios.webp) | ![Row and col on Android](../images/layout-android.webp) | ![Row and col on the web](../images/layout-web.webp) |

```rust
use natif::*;

#[page("/layout")]
fn example() -> impl View {
    let tag = |name: &'static str| text(name).small().px(3).py(1).rounded_full().bg(Surface);
    screen("Row and col").content((
        row((text("Left"), space(), text("Right"))),
        divider(),
        row((
            icon(Icon::Person),
            col((text("Ana").semibold(), text("Online").small().color(Muted))),
        ))
        .gap(3),
        row(["Pasta", "Vegetarian", "Quick", "Summer", "Italian"]
            .map(tag)
            .into_iter()
            .collect::<Vec<_>>())
        .wrap()
        .gap(2),
    ))
}
```

## Settings

| Setting | Use |
|---|---|
| `.gap(2)` | Space between the views |
| `.align(Align::Center)` | Place across the direction |
| `.justify(Justify::Between)` | Place along the direction |
| `.wrap()` | A `row` continues on the next line |
| `.scrolls()` | A `row` scrolls sideways |

`divider()` draws a thin line across a `col` or a `row`. `space()` takes the free room between two views.
