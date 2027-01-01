# Before you publish

Fill the [settings of the app](../guides/settings.md), with at least its name, its id and its icon.

Then run `cargo run build` with the system, for example `cargo run build web`. If something is missing, it lists it and stops. `build` never sends anything. With `--unsigned`, `cargo run build` skips signing, to test the build without a certificate.

`cargo run publish` builds and checks the app, then asks before it sends anything. On a server, where nobody can answer, add `--yes`. Keep the keys in the variables of the server. natif never shows them, and the command of `publish_web` must do the same.
