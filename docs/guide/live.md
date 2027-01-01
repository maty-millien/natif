# Live changes

In a simulator, an emulator or a browser, a saved change to the Rust code shows in about one second. The open pages, the scroll position and the values made with `state` stay.

| What | After a change |
|---|---|
| **Text, numbers, true or false**, and an `Option` or a `Vec` of them | Kept |
| **Your own types** | Kept if only the inside of functions changed. Any change to a type, trait, constant or import makes them start again. In a browser, they always start again |
| **A [database](database.md)** | Kept, and its live queries run again |
| **An open panel** | Closed |
| **Timers, tasks and native listeners** | Stopped, then started again by the new code |
| **A notification sent at the start of the app** | Not sent again if it is the same |
| **Other tabs on iPhone** | Their pages stay, but their scroll position returns to the top |

Values are found again by their order in the page. If you add a `state` above another one of the same type, they can be exchanged until the next restart.

The app restarts, without its values, when something else changes, such as `Cargo.toml`, an image, Swift or Kotlin code, or when the new code stops on an error. The terminal says why. On a real iPhone or Android phone, the app always restarts. A published app contains none of this.
