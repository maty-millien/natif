# Forms

```rust
use natif::*;

#[page("/sign-up")]
fn sign_up() -> impl View {
    let (name, email) = (state(String::new()), state(String::new()));
    let next = focus();
    let form = form();
    screen("Sign up").content((
        field(name)
            .placeholder("Name")
            .capitals(Capitals::Words)
            .return_key(ReturnKey::Next)
            .on_submit(move || next.open())
            .rules(form, [required("Enter your name")]),
        field(email)
            .kind(Input::Email)
            .placeholder("Email")
            .focus(next)
            .rules(
                form,
                [
                    required("Enter your email"),
                    is_email("This email is not valid"),
                ],
            ),
        button("Create", move || {
            form.submit(move || log_info("Ready to send"))
        }),
    ))
}
```

| Need | Code |
|---|---|
| Choose the keyboard | `.kind` with `Input::Text`, `Multiline`, `Email`, `Password`, `Number`, `Url`, `Phone`, `Whole` (digits only) or `Code` (code received by SMS) |
| Change the keyboard | `.capitals(Capitals::Words)`, `.correction(false)`, `.return_key(ReturnKey::Next)` |
| Limit and count the characters | `.max_length(80)`, `.counter()` |
| Fill the field from the device | `.autofill(Autofill::NewPassword)`, or `Username`, `Password`, `Name`, `FirstName`, `LastName`, `Email`, `Phone`, `Street`, `City`, `PostalCode`, `Country`, `Code` |
| Show a text under the field | `.help(text)`, or `.error(state)` with an `Option<String>`. Also for `select`, `radio`, `checkbox` and the dates |
| Open and close the keyboard | `next.open()`, `close_keyboard()` |
| Know when a field is in use | `.on_focus(action)`, `.on_blur(action)` |
| Check what is typed | `.rules(form, [...])` on a `field` or the dates, with `required`, `is_email`, `min_length(8, message)` or `rule(\|text\| ..., message)` |
| Wait for a pause in typing | `debounced(search, 300)` gives a state that changes 300 milliseconds after the last change |

- `form.submit(action)` runs the action if everything is valid. Otherwise, it shows the messages and moves to the first wrong field.
- A message appears when the user leaves the field, or after a `submit`. `form.reset()` hides the messages.
- `form.is_valid()` can be used in `move ||`, for example to turn a button on.
- An empty text only breaks `required`.
- On iPhone, the keyboards of `Number`, `Phone`, `Whole` and `Code` have no return key, so `.on_submit` does not run there. Add a button.
- A message given with `.error` comes before those of the rules. Use it for an answer from your server.
