# Search

The search field of the system, in the header of a page.

| iPhone | Android | Web |
|---|---|---|
| ![Search on iPhone](../images/search-ios.webp) | ![Search on Android](../images/search-android.webp) | ![Search on the web](../images/search-web.webp) |

```rust
use natif::*;

#[page("/search")]
fn example() -> impl View {
    let names = ["Apple", "Apricot", "Banana", "Cherry", "Lemon"];
    let wanted = state(String::new());
    let found = move || {
        let wanted = wanted.get().to_lowercase();
        let names = names.into_iter();
        names
            .filter(|name| name.to_lowercase().contains(&wanted))
            .collect::<Vec<_>>()
    };
    screen("Search")
        .search("Fruit", wanted)
        .content(list(found, |name| *name, text))
}
```

## Settings

The text typed is in the `state`. To wait for a pause before you ask a server, see `debounced` in [Forms](../forms.md).
