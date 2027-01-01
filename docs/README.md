<img src="assets/cover.webp" alt="natif: iOS, Android and web apps, shown on phones and in a browser" width="100%">

# natif

**Write an app once in Rust and run it on iPhone, Android and the web, with the real components of each system.**

- **One code**: the same Rust app runs on the three systems.
- **Real components**: each system shows its own buttons, fields and switches.
- **Everything included**: pages, data, animations, saved values, camera and location.
- **Quick tests**: the app's tests run without a phone.

[Start](#start) | [Learn](#learn) | [Releases](https://github.com/maty-millien/natif/releases) | [Current limits](#current-limits) | [Repository](#repository) | [Design notes](SPEC.md)

## Start

```sh
curl -fsSL https://raw.githubusercontent.com/maty-millien/natif/main/scripts/new.sh | sh -s my-app
cd my-app
cargo run web
```

The script creates an app in the current folder, with an icon and a test. The app uses the latest version of natif, written in its `Cargo.toml`. The versions are listed on the [releases page](https://github.com/maty-millien/natif/releases).

To work on natif itself, clone the repository and run its `scripts/new.sh my-app` from the folder where you want the app. The new app then uses that copy.

| Command | Result |
|---|---|
| `cargo run <ios, android or web>` | Opens the app in the simulator, in the emulator, or at http://localhost:8000, then shows each change you save ([Live changes](guide/live.md)). Ctrl+C stops it |
| `cargo run doctor` | Lists the tools of the three systems and says which ones are missing. It offers to install them, and asks before each one |
| `cargo run devices` | Lists the simulators, emulators and connected phones |
| `cargo run ios "iPhone 17e"` | Opens the app on the device with this name. Also works with `android` |
| `cargo run build <ios, android or web>` | Lists what is missing before publishing, or builds the files in `target/dist/` |
| `cargo run publish <ios, android or web>` | Builds the app, shows what will be sent and where, and sends it after a yes. See [Before you publish](guide/publish/prepare.md) |
| `cargo test` | Runs the app's tests, without a phone |

Run these commands in the folder of the app. The messages and crashes of the app are shown in the same terminal. If the app's Rust code stops on an error (a panic), the app also shows the message, the file and the line. Fix the code and save it to reopen the app. A published app never shows this screen. After an update of natif, stop the command and run it again.

To use a real iPhone, pair it with Xcode and turn on its Developer Mode. Add your Apple account in the settings of Xcode, and set `team` in the app's `Cargo.toml`.

A complete app is in `examples/recipes`.

<details>
<summary><b>What you need</b></summary>

These commands are only tested on a Mac with an Apple chip. If a tool is missing, the command says which one and how to install it. `cargo run doctor` checks them all at once.

| System | Tools |
|---|---|
| **All** | Rust |
| **iPhone** | Xcode with an iOS 26 simulator or newer |
| **Android** | Java 21, Gradle, the Android command line tools with the NDK, and an emulator named `natif` or a connected phone |
| **Web** | Nothing more, or Node if the app uses npm packages or pages prepared by a server. The first build installs two tools in `target/` and takes a few minutes |

| Variable | Use |
|---|---|
| `DEVICE` | iPhone or simulator to use when no name is given. By default, the simulator already open, or `iPhone 17` |
| `PORT` | Port of the local web server, 8000 by default |
| `JAVA_HOME`, `ANDROID_HOME` | Set them if Homebrew did not install these tools |

</details>

## Learn

The code of an app starts in `src/lib.rs`.

```rust
use natif::*;

fn app() -> impl View {
    let count = state(0);
    screen("Counter").content((
        text(move || format!("{} taps", count.get())),
        button("Add", move || count.update(|n| *n += 1)),
    ))
}

natif::main!(app);

#[test]
fn counts_taps() {
    let app = natif::test::App::launch(app);
    app.tap("Add");
    app.expect("1 taps");
}
```

A screen function runs once. After that, only what reads a changed value is updated. Write `move ||` in front of anything that must follow a value.

| Topic | Pages |
|---|---|
| **Start** | [Your first app](guide/first-app.md), from an empty Mac to the store, without knowing Rust. [Live changes](guide/live.md) |
| **Components** | [Every component](guide/components.md), with its look on each system |
| **Look** | [Style](guide/style.md), [colors and dark mode](guide/colors.md), [animations](guide/animations.md), [fonts, icons and images](guide/assets.md) |
| **Pages and values** | [Values](guide/values.md), [pages](guide/pages.md), [forms](guide/forms.md), [timers and long work](guide/timers.md) |
| **Data** | [Requests](guide/data.md), [database](guide/database.md), [files](guide/files.md) |
| **Device and users** | [Device](guide/device.md), [notifications](guide/notifications.md), [languages](guide/languages.md), [accessibility](guide/accessibility.md) |
| **Check** | [Tests](guide/tests.md), [messages for the developer](guide/messages.md) |
| **Go further** | [Native components and functions](guide/native.md), [extensions](guide/extensions.md), [settings and variants](guide/settings.md) |
| **Publish** | [Before you publish](guide/publish/prepare.md), [iPhone](guide/publish/ios.md), [Android](guide/publish/android.md), [web](guide/publish/web.md), [versions](guide/versions.md) |

A new app has an `AGENTS.md`, with the main rules for AI agents.

## Current limits

- Version 1.0 does not exist yet, so an update can ask for changes in your app. See [Versions](guide/versions.md).
- What is still missing is listed in [GAPS.md](GAPS.md).

## Repository

<details>
<summary><b>Folders and how to contribute</b></summary>

| Folder | Role |
|---|---|
| `crates/natif` | What apps import |
| `crates/natif-core`, `crates/natif-macros` | Views, state, data, pages and the commands sent to each system |
| `crates/natif-ios`, `crates/natif-android`, `crates/natif-web` | Display on each system |
| `crates/natif-dylib` | The engine as a shared library, only for live changes |
| `crates/natif-cli` | The `cargo run` commands of an app and the project templates |
| `examples` | A blank app and a complete one. `examples/blank/AGENTS.md` is copied in each new app |
| `docs/guide` | The pages of this documentation |
| `scripts/new.sh` | Creates an app |

Before sending a change, run `scripts/check.sh`. It needs `cargo-llvm-cov`.

In the documentation, each `rust` block is compiled by `cargo test -p natif --test docs`, and its tests are run. A block without `use natif::*;` continues the one before it. Mark an extract with `rust,ignore`. Link each new page from this README, or from `docs/guide/components.md` for a component.

To release a version:

1. Run `cargo set-version 0.2.0` with the new number. It comes with `cargo-edit`, and changes the number everywhere.
2. Push to `main`. GitHub then creates the tag and the release.
3. To publish on crates.io, add a `CARGO_REGISTRY_TOKEN` secret to the repository once. The token needs the scopes `publish-new` and `publish-update`. Then start the **Release** workflow by hand, on the same commit.

crates.io accepts 5 new crates at once, then one every 10 minutes, so the first time the workflow may stop early. Start it again later. It skips the crates already published.

</details>
