# Menu

A button that opens a list of actions.

| iPhone | Android | Web |
|---|---|---|
| ![Menu on iPhone](../images/menu-ios.webp) | ![Menu on Android](../images/menu-android.webp) | ![Menu on the web](../images/menu-web.webp) |

```rust
{{#include ../../../../examples/book/src/components/menu.rs}}
```

## Settings

| Setting of an item | Use |
|---|---|
| `.icon(Icon::Edit)` | Adds an icon |
| `.danger()` | For an action that deletes |
| `.checked(true)` | Shows a check mark |
| `.enabled(false)` | Turns the item off |

- `submenu(title, items)` puts a list inside the list.
- The items are a list, or a `move ||` that returns a `vec!`.
- The button accepts `.icon`, `.plain` and the styles, as any [button](button.md).
- To put a menu in the header, see [Header](header.md).
