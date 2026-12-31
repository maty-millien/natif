# Kit

Write an app once in Rust and run it on iPhone, Android and the web, with the real components of each system. The name `kit` is provisional.

The project is at an early stage. For now, it has four parts: `screen`, `text`, `button` and `list`. The full plan is in [design.md](design.md).

## Run the example

```sh
cd examples/blank
cargo run web
```

| Command | Result |
|---|---|
| `cargo run ios` | Opens in the iPhone simulator |
| `cargo run android` | Opens in the Android emulator |
| `cargo run web` | Served at http://localhost:8000 until you press Ctrl+C |

After a code change, run the command again.

## What you need

These commands are only tested on a Mac with an Apple chip.

| System | Tools |
|---|---|
| **All** | Rust |
| **iPhone** | Xcode with an iOS 26 simulator or newer, and `rustup target add aarch64-apple-ios-sim` |
| **Android** | Java 21, Gradle, the Android command line tools with the NDK, an emulator named `kit`, and `rustup target add aarch64-linux-android` |
| **Web** | Python 3, and `rustup target add wasm32-unknown-unknown` |

If no iPhone simulator is open, `cargo run ios` starts `iPhone 17`. Set `DEVICE` to use another one.

For Android, Java and the Android tools are expected where Homebrew installs them. Set `JAVA_HOME` and `ANDROID_HOME` if yours are elsewhere.

## Create an app

Copy `examples/blank` to a new folder in `examples/`. It must stay in this repository for now, because it uses the settings of the root `Cargo.toml`.

Then change these values in its `Cargo.toml`:

| Setting | Meaning |
|---|---|
| `name` under `[package]` | Name of the project |
| `name` under `[package.metadata.kit]` | Name shown to users |
| `id` under `[package.metadata.kit]` | Unique identifier, like `com.example.notes` |

Keep `name = "app"` under `[lib]`. The Android build needs it.

The app itself is in `src/lib.rs`:

```rust
use kit::*;

fn app() -> impl View {
    let count = state(0);

    screen(
        "Counter",
        (
            text(move || format!("{} taps", count.get())),
            button("Add", move || count.update(|n| *n += 1)),
        ),
    )
}

kit::main!(app);
```

The Android, iPhone and web project files are generated in `target/` on each run. There is nothing to edit there.

## Repository

| Folder | Role |
|---|---|
| `crates/kit` | What apps import |
| `crates/kit-core` | Views, state and the commands sent to each system |
| `crates/kit-ios`, `crates/kit-android`, `crates/kit-web` | Display on each system |
| `crates/kit-cli` | Builds and launches apps, and holds the project file templates |
| `examples/blank` | Starting point for a new app |

Before sending a change, run `scripts/ci.sh`. It needs `cargo-llvm-cov`.
