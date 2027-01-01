# Alert and confirm

`alert` shows a message. `confirm` asks before it runs an action.

| iPhone | Android | Web |
|---|---|---|
| ![Alert and confirm on iPhone](../images/alert-ios.webp) | ![Alert and confirm on Android](../images/alert-android.webp) | ![Alert and confirm on the web](../images/alert-web.webp) |

```rust
use natif::*;

#[page("/alert")]
fn example() -> impl View {
    let log = state("Nothing yet".to_string());
    screen("Alert").content((
        button("Show a message", || alert("Saved", "Your recipe is saved.")),
        button("Ask first", move || {
            confirm(
                "Delete?",
                "You cannot undo this.",
                "Delete",
                Role::Danger,
                move || log.set("Deleted".into()),
            )
        }),
        text(log),
    ))
}
```

## Settings

The role of the button is `Role::Normal` or `Role::Danger`. Cancel is added for you.
