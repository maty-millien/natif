# Image

The source is a web address, a photo, a file, or the name of an [image of the app](../assets.md).

| iPhone | Android | Web |
|---|---|---|
| ![Image on iPhone](../images/image-ios.webp) | ![Image on Android](../images/image-android.webp) | ![Image on the web](../images/image-web.webp) |

```rust
use natif::*;

#[page("/image")]
fn example() -> impl View {
    screen("Image").content((
        image("lake").h(40).rounded(Lg).label("A lake"),
        row((
            image("lake").size(20).rounded_full(),
            image("lake").size(20).fit(Fit::Inside).bg(Surface),
            image("lake").w(40).ratio(16.0 / 9.0).rounded(Md),
        ))
        .gap(3),
    ))
}
```

## Settings

| Setting | Use |
|---|---|
| `.fit(Fit::Inside)` | Shows the whole image. `Fit::Natural` keeps its own size. Without it, the image fills its space and is cropped |
| `.placeholder("grey")` | An image of the app, shown during the load |
| `.preview(address)` | A tiny image, shown blurred during the load |
| `.failed("broken")` | An image of the app, shown if the load fails |
| `.fade()` | Makes the image appear softly |
| `.header("Authorization", token)` | Loads a private image. If the value changes, the image loads again. An empty value is not sent |
