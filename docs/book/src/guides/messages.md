# Messages for the developer

| Code | Use |
|---|---|
| `log_info("Page open")` | Follow what the app does |
| `log_warning("No photo")` | Something unusual |
| `log_error(error)` | Something failed |

- The messages are shown in the terminal of `cargo run`.
- In tests, `cargo test -- --nocapture` shows them all. Without it, only those of a failed test are shown.
- Published apps also write them, in the system's log or the browser's console. Never put a password or a login token in them.
