# Field

A text typed by the user, kept in a `state`.

| iPhone | Android | Web |
|---|---|---|
| ![Field on iPhone](../images/field-ios.webp) | ![Field on Android](../images/field-android.webp) | ![Field on the web](../images/field-web.webp) |

```rust
{{#include ../../../../examples/book/src/components/field.rs}}
```

## Settings

| Setting | Use |
|---|---|
| `.kind(Input::Password)` | Chooses the keyboard |
| `.placeholder("Name")` | Text shown while the field is empty |
| `.on_submit(action)` | Runs on the return key |

The others, and the rules that check what is typed, are in [Forms](../guides/forms.md).
