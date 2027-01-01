# Values

| Function | Meaning |
|---|---|
| `state(value)` | Kept while the page is open |
| `saved("key", default)` | Kept on the device |
| `secret("key")` | Text kept in the system's vault, for a login token. On the web, it is only kept until the tab is closed |

- `get`, `set` and `update` read and change a value. `peek` reads it without following its changes.
- The same key always gives the same value.
- If an update of the app can no longer read a saved value, the default is used. The old text is kept under `<key>-unreadable`.
- To run code when a value changes, use `effect`, in [Timers and long work](timers.md).
