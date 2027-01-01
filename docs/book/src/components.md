# Components

Each page of this part shows a component on the three systems, with its code. The code is a whole file: paste it in an app, and open its address.

## Settings of every view

| Setting | Use |
|---|---|
| `.on_tap(action)`, `.on_double_tap(action)`, `.on_long_press(action)` | Runs an action. With a double tap, the single tap waits a moment |
| `.opens(page)` | Opens a [page](guides/pages.md). On the web, this makes a real link, which can open in a new tab |
| `.enabled(state)` | Turns on or off buttons, menus, fields and every view that changes a value |
| `.label(text)` | Names the view for [screen readers](guides/accessibility.md) |
| `.badge(value)` | Adds a [badge](components/badge.md) |
| `.test_id("save")` | Names the view for your [tests](guides/tests.md) |
| `.on_open(action)`, `.on_close(action)` | Runs when the view appears or leaves. Write them after the other settings |

All the settings of [style](guides/style.md) work too.

## What a page can contain

`.content(...)`, `row`, `col` and the others accept:

- one view
- a tuple of up to 24 views. For more, put tuples inside the tuple
- a `Vec` or an `Option` of views
- a `move ||` that returns one of these. If the branches return different views, end each one with `.any()`
