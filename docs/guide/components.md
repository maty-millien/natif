# Components

Each page shows a component on the three systems, with its code. A page with an address, such as `/list`, opens with `open("/list")`.

| Kind | Components |
|---|---|
| **Show** | [Text](components/text.md), [rich text](components/rich-text.md), [image](components/image.md), [icon](components/icon.md), [progress and spinner](components/progress.md), [badge](components/badge.md) |
| **Press** | [Button](components/button.md), [menu](components/menu.md) |
| **Enter** | [Field](components/field.md), [search](components/search.md), [toggle](components/toggle.md), [checkbox](components/checkbox.md), [radio](components/radio.md), [segmented](components/segmented.md), [select](components/select.md), [slider](components/slider.md), [date and time](components/date.md) |
| **Place** | [List](components/list.md), [row and col](components/layout.md), [grid](components/grid.md), [layers](components/layers.md) |
| **Page** | [Header](components/header.md), [panel](components/panel.md), [alert and confirm](components/alert.md), [action sheet](components/action-sheet.md), [toast](components/toast.md) |

## Settings of every view

| Setting | Use |
|---|---|
| `.on_tap(action)`, `.on_double_tap(action)`, `.on_long_press(action)` | Runs an action. With a double tap, the single tap waits a moment |
| `.opens(page)` | Opens a [page](pages.md). On the web, this makes a real link, which can open in a new tab |
| `.enabled(state)` | Turns on or off buttons, menus, fields and every view that changes a value |
| `.label(text)` | Names the view for [screen readers](accessibility.md) |
| `.badge(value)` | Adds a [badge](components/badge.md) |
| `.test_id("save")` | Names the view for your [tests](tests.md) |
| `.on_open(action)`, `.on_close(action)` | Runs when the view appears or leaves. Write them after the other settings |

All the settings of [style](style.md) work too.

## What a page can contain

`.content(...)`, `row`, `col` and the others accept:

- one view
- a tuple of up to 24 views. For more, put tuples inside the tuple
- a `Vec` or an `Option` of views
- a `move ||` that returns one of these. If the branches return different views, end each one with `.any()`
