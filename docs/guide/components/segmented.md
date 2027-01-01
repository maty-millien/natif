# Segmented

Two to five short choices side by side, often to change the view.

| iPhone | Android | Web |
|---|---|---|
| ![Segmented on iPhone](../images/segmented-ios.webp) | ![Segmented on Android](../images/segmented-android.webp) | ![Segmented on the web](../images/segmented-web.webp) |

```rust
use natif::*;

#[page("/segmented")]
fn example() -> impl View {
    let view = state("list");
    screen("Segmented").content((
        segmented(view, [("list", "List"), ("map", "Map")]),
        text(move || format!("You see the {}", view.get())),
    ))
}
```

## Settings

The choices are pairs, with the value and its label.
