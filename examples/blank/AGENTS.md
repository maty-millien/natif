# Writing this app

This app is written in Rust with natif. The same code runs on iPhone, Android and the web. Before using something you do not see here, read its page. All the pages are linked from https://raw.githubusercontent.com/maty-millien/natif/main/docs/README.md

```rust
use natif::*;

#[page("/hello/{name}")]
fn hello(name: String) -> impl View {
    screen("Hello").content(text(name).title())
}

fn app() -> impl View {
    let count = state(0);
    let even = move || count.get() % 2 == 0;
    screen("Counter").content((
        text(move || format!("{} taps", count.get())),
        row((
            button("Add", move || count.update(|n| *n += 1)),
            button("Say hello", || go(hello("Ana".into()))).plain(),
        ))
        .gap(2),
        move || if even() { text("Even").any() } else { icon(Icon::Star).any() },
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

## Rules

- A screen function runs once. Only a `move ||` runs again, when a value it reads changes.
- Several views go in a tuple, 24 at most. Put tuples inside the tuple for more.
- Sizes such as `.p(4)`, `.gap(2)` and `.w(10)` are steps of 4 points. `.width(10.0)` and `.padding(10.0)` are points.
- Values: `state` lasts while the page is open, `saved("key", default)` stays on the device, `secret("key")` is for a login token.
- Files: code in `src/`, images in `assets/images`, icons in `assets/icons`, fonts in `assets/fonts`, native code in `src/native/<ios, android or web>`. Settings and permissions are in `Cargo.toml`.
- Commands: `cargo run <ios, android or web>` opens the app and shows each saved change, `cargo test` runs the tests without a phone, `cargo run doctor` lists the missing tools.

## Usual mistakes

- `text(count)` or `text(count.get())` for a number. Write `text(move || count.get().to_string())`.
- `content("Hello")`. Write `content(text("Hello"))`.
- An `if` with different views. End each branch with `.any()`.
- `state`, `saved` or `query` created inside a `move ||`. Create them at the top of the screen function.
- `.empty(text("None"))` on a list. Give a function, as in `.empty(|| text("None"))`.
- `&str` as an argument of a `#[page]`. Use `String`.
- A type given to `saved` needs `Clone, PartialEq, Serialize, Deserialize`, and `serde` in `Cargo.toml`.
