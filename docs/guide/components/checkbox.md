# Checkbox

A box to tick, for a choice that is part of a form.

| iPhone | Android | Web |
|---|---|---|
| ![Checkbox on iPhone](../images/checkbox-ios.webp) | ![Checkbox on Android](../images/checkbox-android.webp) | ![Checkbox on the web](../images/checkbox-web.webp) |

```rust
use natif::*;

#[page("/checkbox")]
fn example() -> impl View {
    let agreed = state(false);
    screen("Checkbox").content((
        checkbox("I agree to the terms", agreed)
            .error(move || (!agreed.get()).then(|| "You must agree".to_string())),
        checkbox("Send me news", state(true)),
    ))
}
```

## Settings

`.error(...)` and `.help(...)` show a text under it, as for a [field](../forms.md).
