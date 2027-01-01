# Slider

A number in a range. The state is a number with decimals (`f64`).

| iPhone | Android | Web |
|---|---|---|
| ![Slider on iPhone](../images/slider-ios.webp) | ![Slider on Android](../images/slider-android.webp) | ![Slider on the web](../images/slider-web.webp) |

```rust
use natif::*;

#[page("/slider")]
fn example() -> impl View {
    let volume = state(40.0);
    screen("Slider").content((
        slider(volume, 0.0..=100.0).step(5.0).label("Volume"),
        text(move || format!("Volume {}", volume.get())),
    ))
}
```

## Settings

`.step(0.5)` makes it move by steps.
