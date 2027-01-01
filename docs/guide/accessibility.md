# Accessibility

These settings work on every view.

| Setting | What a screen reader says |
|---|---|
| `.label("Close")` | The name of the view |
| `.role(Part::Heading)` | What the view is: `Button`, `Link`, `Heading`, `Image`, `Checkbox` or `Tab` |
| `.hint("Shows more text")` | What happens on a tap |
| `.value_text("3 pieces")` | The value |
| `.selected(state)`, `.expanded(state)` | The state |
| `.grouped()` | The view and its content, read as one item |
| `.unread()` | Nothing |
