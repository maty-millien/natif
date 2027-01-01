# List

A long list. Only the rows near the screen are created.

| iPhone | Android | Web |
|---|---|---|
| ![List on iPhone](../images/list-ios.webp) | ![List on Android](../images/list-android.webp) | ![List on the web](../images/list-web.webp) |

```rust
use natif::*;

#[page("/list")]
fn example() -> impl View {
    let mails = state((1..=30).collect::<Vec<u32>>());
    let remove = move |id| mails.update(|mails| mails.retain(|mail| *mail != id));
    screen("List").content(
        list(mails, |id| *id, |id| text(format!("Mail {id}")))
            .groups(|id| if *id < 4 { "Today" } else { "Older" }.to_string())
            .swipes(move |id| vec![swipe("Delete", Icon::Delete, move || remove(id)).danger()])
            .empty(|| text("No mail")),
    )
}
```

## Settings

`list(items, key, row)` takes the items, what makes each one unique, and the view of a row.

| Setting | Use |
|---|---|
| `.empty(\|\| text("No mail"))` | Shown when there is nothing |
| `.groups(title)` | Shows a title each time it changes from one row to the next, so sort the items first |
| `.swipes(actions)` | The actions shown when a row is swiped |
| `.on_end(action)` | Runs when one of the last 5 rows is created, then only after the rows have changed |
| `.scroller(place)` | Lets the code scroll the list |

- A swipe action is at the end of the row, or at its start with `.at_start()`. `.danger()` and `.color(color)` change its color.
- On the web, the actions are also in a menu, opened by a right click or with the keyboard.
- To load the rows from a server page by page, see [Data](../data.md).

## Where a list can be

- A page with one list keeps the rest of its content in place, and the list scrolls.
- With several lists, even empty ones, or with a list in a `grid`, the whole page scrolls.
- In a `row`, a list takes the free width.
- A list cannot be inside a row of another list.

## Scroll from the code

`let place = scroller();` gives a place to put in `.scroller(place)`. Then `place.to_top()`, `place.to_end()` and `place.to(&key)` scroll the list. Give `to` the same type as the key of the list. `.scroller(place)` also works on a `screen`, for the top and the end.
