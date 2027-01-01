# Device

## Camera, location, sharing and links

Declare what the app needs, with the reason shown to users.

```toml
[package.metadata.natif.permissions]
camera = "Take a photo of your recipe"
location = "Show the shops near you"
```

```rust
use natif::*;

fn shops() -> impl View {
    let place = state("Unknown".to_string());
    let find = move || {
        location(move |result| match result {
            Ok(here) => place.set(format!("{}, {}", here.latitude, here.longitude)),
            Err(refusal) => alert("No position", refusal.to_string()),
        })
    };
    (button("Shops near me", find), text(place))
}
```

| Need | Code | Permission |
|---|---|---|
| Take a photo | `take_photo(\|result\| ...)` | `camera` |
| Choose a photo | `choose_photo(\|result\| ...)` | None |
| Get the position | `location(\|result\| ...)` | `location` |
| Only ask the user | `ask(Permission::Notifications, \|result\| ...)` | `camera`, `microphone`, `location` or `notifications` |
| Open a website, a mail, a call, a map or another app | `open_link("tel:+33123456789", \|result\| ...)` | None |
| Share | `share(Share::text("Hello").link(url).file(file), \|result\| ...)`. Without text, start with `Share::new()` | None |
| Copy | `copy_text("Hello")`, `copy_image(file)` | None |
| Paste | `paste(\|result\| ...)` gives `Some(Clip::Text(text))`, `Some(Clip::Image(file))` or `None` | None |
| Read a permission without asking | `permission(Permission::Camera, \|state\| ...)` gives `Granted`, `Refused`, `Blocked`, `NotAsked` or `Undeclared` | None |
| Open the settings of the app | `open_settings()`. It does nothing on the web | None |

- natif asks the user when needed. A refusal is `Denied`, `Blocked` (only the system settings can change it), `Undeclared`, `Cancelled` or `Unavailable`. `to_string()` gives a message to show.
- `image(photo)` shows a photo. It is lost when the app is closed, so send it to your server to keep it, with `post(url).file("photo", photo)`. If the request also has a `.json(...)` body, it becomes the part named `data`.
- The function does not run if its page was closed in the meantime.

## Device and window

| Need | Code |
|---|---|
| Know the device | `device()` gives `system`, `system_version`, `kind`, `model`, `memory`, `id`, `app_version` and `app_build` |
| Use one value per system | `per_system("iPhone", "Android", "Web")` |
| Read the size of the window | `window()` gives `width`, `height`, `safe` (the edges to avoid) and `density`. `is_landscape()` is true when it is wider than tall |
| Keep the screen upright | `orientation(Orientation::Portrait)`, `Landscape` or `Free`. Most browsers refuse it |

`window()` and `is_landscape()` can be followed in `move ||`.
