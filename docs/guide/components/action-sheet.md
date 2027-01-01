# Action sheet

A list of choices that comes from the bottom of a phone.

| iPhone | Android | Web |
|---|---|---|
| ![Action sheet on iPhone](../images/action-sheet-ios.webp) | ![Action sheet on Android](../images/action-sheet-android.webp) | ![Action sheet on the web](../images/action-sheet-web.webp) |

```rust
use natif::*;

#[page("/action-sheet")]
fn example() -> impl View {
    let log = state("Nothing yet".to_string());
    screen("Action sheet").content((
        button("Photo options", move || {
            action_sheet(
                "This photo",
                "",
                [
                    choice("Share", Role::Normal, move || log.set("Shared".into())),
                    choice("Delete", Role::Danger, move || log.set("Deleted".into())),
                ],
            )
        }),
        text(log),
    ))
}
```

## Settings

Each `choice` has a title, a role and an action. Cancel is added for you.
