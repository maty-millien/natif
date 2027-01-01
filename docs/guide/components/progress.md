# Progress and spinner

`progress` shows a known part, from `0.0` to `1.0`. `spinner` shows that something is going on.

| iPhone | Android | Web |
|---|---|---|
| ![Progress and spinner on iPhone](../images/progress-ios.webp) | ![Progress and spinner on Android](../images/progress-android.webp) | ![Progress and spinner on the web](../images/progress-web.webp) |

```rust
use natif::*;

#[page("/progress")]
fn example() -> impl View {
    screen("Progress").content((
        progress(0.6).label("Download"),
        row((spinner(), text("Loading..."))).gap(3),
    ))
}
```
