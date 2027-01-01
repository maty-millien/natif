# Alert and confirm

`alert` shows a message. `confirm` asks before it runs an action.

| iPhone | Android | Web |
|---|---|---|
| ![Alert and confirm on iPhone](../images/alert-ios.webp) | ![Alert and confirm on Android](../images/alert-android.webp) | ![Alert and confirm on the web](../images/alert-web.webp) |

```rust
{{#include ../../../../examples/book/src/components/alert.rs}}
```

## Settings

The role of the button is `Role::Normal` or `Role::Danger`. Cancel is added for you.
