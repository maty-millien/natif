# Select

One choice in a list that opens.

| iPhone | Android | Web |
|---|---|---|
| ![Select on iPhone](../images/select-ios.webp) | ![Select on Android](../images/select-android.webp) | ![Select on the web](../images/select-web.webp) |

```rust
use natif::*;

#[page("/select")]
fn example() -> impl View {
    let country = state("fr");
    screen("Select").content((
        text("Country").semibold(),
        select(
            country,
            [("fr", "France"), ("es", "Spain"), ("jp", "Japan")],
        ),
    ))
}
```

## Settings

`.placeholder(...)` is shown when nothing is chosen. `.error(...)` and `.help(...)` show a text under it.

For choices that change, put the `select` inside `move ||`.
