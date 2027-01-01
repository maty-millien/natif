# Date and time

The value is a text, or an empty text when nothing is chosen.

| iPhone | Android | Web |
|---|---|---|
| ![Date and time on iPhone](../images/date-ios.webp) | ![Date and time on Android](../images/date-android.webp) | ![Date and time on the web](../images/date-web.webp) |

```rust
{{#include ../../../../examples/book/src/components/date.rs}}
```

## Settings

| View | Text |
|---|---|
| `date(state)` | `YYYY-MM-DD` |
| `time(state)` | `HH:MM` |
| `date_time(state)` | `YYYY-MM-DDTHH:MM` |
| `date_range(start, end)` | Two dates |

`.min("2027-01-01")` and `.max(...)` limit the choice. `.placeholder(...)`, `.error(...)`, `.help(...)` and `.rules(...)` work as on a [field](../guides/forms.md).
