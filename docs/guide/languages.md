# Languages

Write one file per language, such as `texts/en.toml` and `texts/fr.toml`.

```toml
title = "Basket"
hello = "Hello {name}"

[items]
zero = "Nothing"
one = "{count} item"
other = "{count} items"

[invited]
by = "gender"
female = "{name} invited you to her party"
other = "{name} invited you to their party"
```

```rust
use natif::*;

natif::texts!("texts", default = "en");

#[page("/basket")]
fn basket() -> impl View {
    let count = state(0);
    screen(texts::title).content((
        text(|| texts::hello("Ana")),
        text(move || texts::items(count.get())),
        text(|| texts::invited("female", "Zoe")),
        button("+1", move || count.update(|count| *count += 1)),
    ))
}
```

- Each key becomes a function. Its arguments are the names between braces. Write `{{` or `}}` to show a brace.
- If a key or an argument is missing in one language, the app is not built, and the message gives the file and the key.
- A table follows the number `count`, with the forms `zero`, `one`, `two`, `few`, `many` and `other`. Each language only writes the forms it needs, and `other` is always needed. With `by`, it follows another argument, and the forms have the names you want.
- Put `||` or `move ||` in front of a text with arguments, so that it changes with the language. A text without arguments can be given alone, as in `screen(texts::title)` or `section(texts::title, ...)`.
- After adding a file for a new language, save the file that contains `texts!` once.

| Need | Code |
|---|---|
| Know the language and the region | `language()`, `region()` |
| Change the language in the app, and keep it | `set_language(Some("fr"))`. `None` follows the device again |
| Write a number | `number(12.5)`, `number(12.5).decimals(2)`, `percent(0.25)`, `money(12.5, "EUR")` |
| Write a date | `format_date("2027-01-31")`, `format_time("18:30")`, `format_date_time("2027-01-31T18:30")`, with `.short()` or `.long()` for the dates |
| Write how long ago | `ago(300)`, in seconds. A negative number is in the future |

The app uses the first language wanted by the user that it has, otherwise the default one. The words of natif, such as "Try again", exist in English, French, Spanish, German, Italian, Portuguese, Dutch, Arabic, Japanese and simplified Chinese. To add a language or change a word, write a `[natif]` table in your files, such as `try_again = "Once more"`. The names are in `crates/natif-core/src/words.rs`.
