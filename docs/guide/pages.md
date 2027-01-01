# Pages

```rust
use natif::*;

#[page("/recipes/{id}")]
fn recipe(id: u64) -> impl View {
    screen(format!("Recipe {id}")).content(button("Next one", move || go(recipe(id + 1))))
}

#[page("/recipes")]
fn recipes() -> impl View {
    screen("Recipes").content(text("Pasta").opens(recipe(3)))
}

fn app() -> impl View {
    sections([
        section("Recipes", Icon::Book, recipes()),
        section("Third one", Icon::Star, recipe(3)),
    ])
}
```

- Pages are found automatically. The arguments have the same names and order as in the address.
- `sections` shows a bar with the main pages. An app with one page can return it alone.
- `.opens(recipe(3))` opens a page on tap. `go(recipe(3))`, `back()` and `open("/recipes/3")` do it from code.
- `replace(recipe(3))` opens a page in place of the current one, with no way back to it. `back_to_start()` closes all pages above the first one of the section.
- `go_full(recipe(3))` opens a page above the tabs.
- To open a page above the current one, see [Panel](components/panel.md).

## Values after a question mark

```rust
use natif::*;

#[page("/find?q={words}&page={number}")]
fn find(words: String, number: Option<u32>) -> impl View {
    screen("Find").content(text(format!("{words}, page {}", number.unwrap_or(1))))
}

fn open_it() {
    go(find("pasta".into(), None));
    open("/find?q=pasta&page=2");
}
```

The two lines of `open_it` open the page in two ways. Use `Option` for a value that can be missing. Without it, a link that lacks the value shows "Page not found". Other values in a link are ignored. Two addresses with different values are two pages.

## Pages for signed in users

A protected page shows the login page until the user is signed in, then shows itself.

```rust
use natif::*;

#[page("/orders", protected)]
fn orders() -> impl View {
    screen("Orders").content(text("Your orders"))
}

#[page("/login")]
fn login() -> impl View {
    let token = secret("token");
    screen("Log in").content(button("Log in", move || token.set(Some("abc".into()))))
}

fn app() -> impl View {
    let token = secret("token");
    sections([section("Orders", Icon::Cart, orders())])
        .login(move || token.get().is_some(), login())
}
```

This only hides the page. Your server must still check the token before it sends private data.

## Ask before leaving

```rust
use natif::*;

#[page("/note")]
fn note() -> impl View {
    let text = state(String::new());
    let is_changed = move || !text.get().is_empty();
    confirm_leave(
        is_changed,
        "Leave without saving?",
        "Your text will be lost.",
        "Leave",
    );
    screen("Note").content(field(text).kind(Input::Multiline))
}
```

`confirm_leave` works inside a page or a panel, while its first value is true. `back()` and `close_panel()` in code never ask.

## For search engines and shared links

A `screen` also accepts `.description(text)`, `.share_image(source)` and `.canonical(address)`. Only the web uses them.
