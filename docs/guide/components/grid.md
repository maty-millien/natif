# Grid

Equal columns.

| iPhone | Android | Web |
|---|---|---|
| ![Grid on iPhone](../images/grid-ios.webp) | ![Grid on Android](../images/grid-android.webp) | ![Grid on the web](../images/grid-web.webp) |

```rust
use natif::*;

#[page("/grid")]
fn example() -> impl View {
    let card = |name: &'static str| text(name).p(4).rounded(Lg).bg(Surface);
    screen("Grid").content(
        grid(
            2,
            (
                card("20 min"),
                card("4 people"),
                card("Easy"),
                card("Italian"),
            ),
        )
        .gap(3)
        .md(style().columns(4)),
    )
}
```

## Settings

`.gap(3)` sets the space. `.md(style().columns(4))` changes the number of columns in a wide window.
