# Toast

A short message that goes away alone.

| iPhone | Android | Web |
|---|---|---|
| ![Toast on iPhone](../images/toast-ios.webp) | ![Toast on Android](../images/toast-android.webp) | ![Toast on the web](../images/toast-web.webp) |

```rust
{{#include ../../../../examples/book/src/components/toast.rs}}
```

## Settings

`toast_action(text, button, action)` adds a button. A new message replaces the former one.
