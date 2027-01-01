# Pages

```rust
{{#include ../../../../examples/book/src/guides/navigation.rs}}
```

- Pages are found automatically. The arguments have the same names and order as in the address.
- `sections` shows a bar with the main pages. An app with one page can return it alone.
- `.opens(recipe(3))` opens a page on tap. `go(recipe(3))`, `back()` and `open("/recipes/3")` do it from code.
- `replace(recipe(3))` opens a page in place of the current one, with no way back to it. `back_to_start()` closes all pages above the first one of the section.
- `go_full(recipe(3))` opens a page above the tabs.
- To open a page above the current one, see [Panel](../components/panel.md).

## Values after a question mark

```rust
{{#include ../../../../examples/book/src/guides/query_page.rs}}
```

The two lines of `open_it` open the page in two ways. Use `Option` for a value that can be missing. Without it, a link that lacks the value shows "Page not found". Other values in a link are ignored. Two addresses with different values are two pages.

## Pages for signed in users

A protected page shows the login page until the user is signed in, then shows itself.

```rust
{{#include ../../../../examples/book/src/guides/protected.rs}}
```

This only hides the page. Your server must still check the token before it sends private data.

## Ask before leaving

```rust
{{#include ../../../../examples/book/src/guides/leave.rs}}
```

`confirm_leave` works inside a page or a panel, while its first value is true. `back()` and `close_panel()` in code never ask.

## For search engines and shared links

A `screen` also accepts `.description(text)`, `.share_image(source)` and `.canonical(address)`. Only the web uses them.
