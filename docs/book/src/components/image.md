# Image

The source is a web address, a photo, a file, or the name of an [image of the app](../guides/assets.md).

| iPhone | Android | Web |
|---|---|---|
| ![Image on iPhone](../images/image-ios.webp) | ![Image on Android](../images/image-android.webp) | ![Image on the web](../images/image-web.webp) |

```rust
{{#include ../../../../examples/book/src/components/image.rs}}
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
