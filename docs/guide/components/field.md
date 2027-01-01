# Field

A text typed by the user, kept in a `state`.

| iPhone | Android | Web |
|---|---|---|
| ![Field on iPhone](../images/field-ios.webp) | ![Field on Android](../images/field-android.webp) | ![Field on the web](../images/field-web.webp) |

```rust
use natif::*;

#[page("/field")]
fn example() -> impl View {
    let (name, note) = (state(String::new()), state(String::new()));
    screen("Field").content((
        field(name).placeholder("Name").help("As on your card"),
        field(state(String::new()))
            .kind(Input::Password)
            .placeholder("Password"),
        field(note)
            .kind(Input::Multiline)
            .placeholder("Note")
            .max_length(80)
            .counter(),
        text(move || format!("Hello {}", name.get())),
    ))
}
```

## Settings

| Setting | Use |
|---|---|
| `.kind(Input::Password)` | Chooses the keyboard |
| `.placeholder("Name")` | Text shown while the field is empty |
| `.on_submit(action)` | Runs on the return key |

The others, and the rules that check what is typed, are in [Forms](../forms.md).
