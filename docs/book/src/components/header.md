# Header

Every page starts with `screen(title)`. These settings change its top.

| iPhone | Android | Web |
|---|---|---|
| ![Header on iPhone](../images/header-ios.webp) | ![Header on Android](../images/header-android.webp) | ![Header on the web](../images/header-web.webp) |

```rust
{{#include ../../../../examples/book/src/components/header.rs}}
```

## Settings

| Setting | Use |
|---|---|
| `.action(icon, label, action)` | A button. The label is for screen readers |
| `.start_action(icon, label, action)` | A button on the other side |
| `.menu(icon, label, items)` | A button that opens a [menu](menu.md) |
| `.large_title()` | A large title |
| `.no_header()` | No header. The title is still used by screen readers |
| `.title_view(view)` | A view in place of the title |
| `.search(placeholder, state)` | A [search field](search.md) |
| `.refreshes(query)` | Pull the page down to [load the data again](../guides/data.md) |
