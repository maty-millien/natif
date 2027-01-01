# Menu

A button that opens a list of actions.

| iPhone | Android | Web |
|---|---|---|
| ![Menu on iPhone](../images/menu-ios.webp) | ![Menu on Android](../images/menu-android.webp) | ![Menu on the web](../images/menu-web.webp) |

```rust
use natif::*;

#[page("/menu")]
fn example() -> impl View {
    let place = state("Inbox");
    let move_to = move |name| item(name, move || place.set(name)).checked(place.get() == name);
    screen("Menu").content((
        text(move || format!("In {}", place.get())),
        menu("Options", move || {
            vec![
                item("Edit", || toast("Edit")).icon(Icon::Edit),
                submenu("Move to", [move_to("Inbox"), move_to("Archive")]),
                item("Delete", || toast("Deleted"))
                    .icon(Icon::Delete)
                    .danger(),
            ]
        }),
    ))
}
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
