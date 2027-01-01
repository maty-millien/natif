# Panel

A page that opens above the current one.

| iPhone | Android | Web |
|---|---|---|
| ![Panel on iPhone](../images/panel-ios.webp) | ![Panel on Android](../images/panel-android.webp) | ![Panel on the web](../images/panel-web.webp) |

```rust
{{#include ../../../../examples/book/src/components/panel.rs}}
```

## Settings

`close_panel()` closes it from the code. Create the values to keep in the page, because those created in the panel are lost when it closes.

`panel_sized(shape, view)` chooses the height with a `PanelShape`.

| Setting | Use |
|---|---|
| `.sizes([...])` | The possible heights. The first one is used at the opening |
| `PanelSize::Fit` | The height of the content |
| `PanelSize::Share(0.5)` | A part of the screen |
| `PanelSize::Full` | The whole screen |
| `.locked()` | Only `close_panel()` closes the panel |
