# Layers

Views on top of each other. The first one sets the size.

| iPhone | Android | Web |
|---|---|---|
| ![Layers on iPhone](../images/layers-ios.webp) | ![Layers on Android](../images/layers-android.webp) | ![Layers on the web](../images/layers-web.webp) |

```rust
use natif::*;

#[page("/layers")]
fn example() -> impl View {
    screen("Layers").content(layers((
        image("lake").h(50).rounded(Lg),
        row(text("New")
            .small()
            .px(3)
            .py(1)
            .rounded_full()
            .bg(Accent)
            .color(OnAccent))
        .p(3)
        .place(Place::TopEnd),
        text("The lake")
            .title()
            .color(Color::hex(0xFFFFFF))
            .start(16.0)
            .bottom(12.0),
    )))
}
```

## Settings

Each view after the first is placed in one of these ways.

- `.place(Place::TopEnd)` puts it in a corner, on a side or in the center.
- `.top`, `.end`, `.bottom` and `.start` give its distance from an edge, in points. Two opposite edges stretch the view between them.
- With nothing, it fills the same space as the first view.

To keep a view with `.place` away from the edge, wrap it in a `row` with `.p(...)`, and put `.place` on that row. The view with the highest `.depth(number)` is on top. The default is 0.
