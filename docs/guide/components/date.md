# Date and time

The value is a text, or an empty text when nothing is chosen.

| iPhone | Android | Web |
|---|---|---|
| ![Date and time on iPhone](../images/date-ios.webp) | ![Date and time on Android](../images/date-android.webp) | ![Date and time on the web](../images/date-web.webp) |

```rust
use natif::*;

#[page("/date")]
fn example() -> impl View {
    let (day, hour) = (state("2027-03-14".to_string()), state("18:30".to_string()));
    let (start, end) = (state(String::new()), state(String::new()));
    screen("Date").content((
        date(day).min("2027-01-01").placeholder("Day"),
        time(hour).placeholder("Hour"),
        date_range(start, end).placeholder("Stay"),
    ))
}
```

## Settings

| View | Text |
|---|---|
| `date(state)` | `YYYY-MM-DD` |
| `time(state)` | `HH:MM` |
| `date_time(state)` | `YYYY-MM-DDTHH:MM` |
| `date_range(start, end)` | Two dates |

`.min("2027-01-01")` and `.max(...)` limit the choice. `.placeholder(...)`, `.error(...)`, `.help(...)` and `.rules(...)` work as on a [field](../forms.md).
