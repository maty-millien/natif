# Settings and variants

The settings are in the app's `Cargo.toml`. The version comes from `version` under `[package]`.

```toml
[package.metadata.natif]
name = "My notes"
id = "com.mycompany.notes"
build = 1
icon = "assets/icon.png"
scheme = "mynotes"
domains = ["notes.mycompany.com"]
team = "ABCDE12345"
fingerprints = ["12:34:..."]
```

| Setting | Meaning |
|---|---|
| `name`, `id` | Name shown to users, and unique identifier. Use only letters, digits and dots in the identifier |
| `build` | Increase it for each file sent to a store. The `NATIF_BUILD` variable replaces it |
| `icon` | PNG of 1024 by 1024 pixels. The other sizes are made from it |
| `launch` | Optional. The [screen shown](#launch-screen) while the app opens |
| `orientation` | Optional. `"portrait"` or `"landscape"` keeps the app in this direction from its launch. In the code, `orientation(...)` can change it later. On Android it replaces this setting, and on iPhone it can only choose among the directions allowed here. To change direction in the code, leave this setting out. iPads and Android tablets ignore it, and on the web it only works once the site is installed |
| `scheme` | Optional. `mynotes://recipes/3` opens the page `/recipes/3` |
| `domains` | Optional. Links to these sites open the app |
| `team` | Apple team ID. Needed for a real iPhone, to publish on iPhone, and for `domains` |
| `publish_web` | Command that sends the site. Needed for `cargo run publish web` |
| `fingerprints` | SHA-256 of the signing key shown by the Play Console. Needed for `domains` |

The `name` under `[lib]` must be different from the name of the package. If several apps share a workspace, give each one its own, like `notes_app`.

## Launch screen

The launch screen stays until the first page is ready.

```toml
launch = { image = "assets/launch.png", background = "#FFFFFF", background_dark = "#000000" }
```

- Each part is optional. Without `background_dark`, `background` is used in dark mode too.
- The image is a PNG, three times larger than its size on the screen. 600 pixels give 200 points.
- Since Android 12, the system shows the image in a circle of 192 points, so natif makes it smaller to fit.
- iOS keeps a copy of this screen. After a change, restart the simulator or the iPhone to see the new one.
- This screen follows the light or dark mode of the device. The app has not started yet, so a mode chosen in the app cannot be known.

## Variants

To have a second version of the app, such as one for tests, add a variant. It can replace any setting of the app. The values it does not write stay the same.

```toml
[package.metadata.natif.variants.staging]
name = "My notes, test"
id = "com.mycompany.notes.staging"
icon = "assets/icon-staging.png"
```

Add `--variant staging` to `cargo run ios` or `cargo run build ios`. With its own `id`, it is installed next to the normal app. In the code, `variant()` gives `Some("staging")`, or `None`. Its files are in `target/dist/my-app-staging/`.

## Values that change between servers

Write them in a file named `.env`, next to `Cargo.toml`.

```sh
API_URL=https://test.mycompany.com
```

`env_value!("API_URL")` gives this text in the code. It is read when the app is built, and a missing value stops the build. With `--variant staging`, the values of `.env.staging` replace those of `.env`.

**Never write a secret there.** These values end up inside the app, and anyone can read them. Keep secrets on your server.

- A new app does not send these files to git. In another app, add `.env` and `.env.*` to `.gitignore`.
- Write each name in `.env` too. `cargo test` only reads this file.
