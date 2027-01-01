# Button

Runs an action on a tap.

| iPhone | Android | Web |
|---|---|---|
| ![Button on iPhone](../images/button-ios.webp) | ![Button on Android](../images/button-android.webp) | ![Button on the web](../images/button-web.webp) |

```rust
{{#include ../../../../examples/book/src/components/button.rs}}
```

## Settings

| Setting | Use |
|---|---|
| `.icon(Icon::Share)` | Adds an icon |
| `.plain()` | No background |
| `.danger()` | For an action that deletes |
| `.enabled(state)` | Turns the button on or off |
