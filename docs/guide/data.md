# Data

```rust
use natif::*;
use serde::Deserialize;

#[derive(Clone, PartialEq, Deserialize)]
struct Recipe {
    name: String,
}

fn recipe(id: u64) -> Call<Recipe> {
    get(format!("https://dummyjson.com/recipes/{id}"))
}

#[page("/meals/{id}")]
fn meal(id: u64) -> impl View {
    let recipe = query(recipe(id)).keep_offline();
    screen("Meal")
        .refreshes(recipe)
        .content(recipe.show(|recipe| text(recipe.name).title()))
}
```

A `Call` describes a request, and `query` loads it. Its data type needs `Clone`, `PartialEq` and `Deserialize`. Create the query outside `move ||`.

| Need | Code |
|---|---|
| Describe a request | `get`, `post`, `put`, `patch`, `delete` or `request("PURGE", url)`, then `.json(&body)` and `.header(name, value)` |
| Send files or raw data | `.file("photo", file)` for a form, `.body_file(file)` or `.bytes(Bytes(data), "image/png")` for the whole body |
| Receive raw data | A `Call<Bytes>` |
| Read the headers of the answer | `call.response()` gives an `Answer`, with `data`, `status` and `header("ETag")` |
| Change the time limit | `.timeout(5000)`, in milliseconds. By default, 30 seconds without any data |
| Load and show | `query(call).show(view)` or `.list(items, key, row)`, which accepts the same settings as [list](components/list.md) |
| Replace the loading or error screen | `.loading(view)`, `.error(view)`, or `.states(States::new()...)` for the whole app |
| Handle each case yourself | `.state()` gives `Loading`, `Failed(error)` or `Ready(data)` |
| Reload by pulling the page down | `screen(...).refreshes(query)`, once per query, or `.on_refresh(\|\| async { ... })` for other work |
| Keep a copy for offline use | `query(call).keep_offline()`. Up to 100 copies are kept. On logout, call `delete_offline_copies()` |
| Wait for an answer in async code | `fetch(call).await`, inside `spawn` |
| Know if the device is online | `is_online()`, or `network()` for `Wifi`, `Mobile`, `Other` or `Offline` |

A request stops by itself when no page needs its data any more.

## Send

```rust
use natif::*;
use serde::{Deserialize, Serialize};

#[derive(Serialize)]
struct New {
    name: String,
}

#[derive(Clone, PartialEq, Deserialize)]
struct Added {
    id: u64,
}

fn add(name: String) -> Call<Added> {
    post("https://dummyjson.com/recipes/add").json(&New { name })
}

#[page("/add")]
fn add_recipe() -> impl View {
    let name = state(String::new());
    let sender = send(move || add(name.get()))
        .then(|added| toast(format!("Saved with number {}", added.id)))
        .failed(|error| alert("Not saved", error.to_string()));
    screen("New recipe").content((
        field(name).placeholder("Name"),
        button("Send", move || sender.start()).enabled(move || !sender.sending()),
    ))
}
```

- `.refreshes(call)` loads that data again once it is sent, on every page that shows it.
- While a send is running, `.sending()` is true and a second `start` does nothing.
- `.cancel()` stops it. Neither `then` nor `failed` runs.
- If the page is closed, `then` and `failed` do not run, but `refreshes` does.

## Long lists, page by page

```rust
use natif::*;
use serde::Deserialize;

#[derive(Clone, PartialEq, Deserialize)]
struct Notes {
    items: Vec<String>,
    next: Option<String>,
}

fn load(after: Option<String>) -> Call<Notes> {
    get(format!(
        "https://example.com/notes?after={}",
        after.unwrap_or_default()
    ))
}

#[page("/notes")]
fn notes() -> impl View {
    let notes = pages(load, |notes: &Notes| notes.next.clone());
    screen("Notes").content(notes.list(|notes| notes.items, String::clone, text))
}
```

- `pages` loads the next page near the end of the list. The second function gives what to ask for the next page, or `None` at the end.
- Rows with a key already shown are left out.
- `notes.is_done()` is true when everything is loaded.
- `keep_offline` only keeps the first page.

## Fresh data

| Setting of a query | When it loads again |
|---|---|
| `.fresh_for(60_000)` | Not before this time, in milliseconds. The page can close and open again without a new request |
| `.reload_on_return()` | When the page or the app is shown again, unless the answer is still fresh |
| `.reload_on_network()` | When the network is back, unless the answer is still fresh |
| `.reload_every(5000)` | Each time this delay ends, only while the page is shown |

To use them in the whole app, add them to `States::new()`.

## Login token

```rust
use natif::*;

const SERVER: &str = "https://example.com";

fn use_token() {
    let token = secret("token");
    before_request(move |request| {
        if let Some(token) = token.get().filter(|_| request.url.starts_with(SERVER)) {
            let header = ("Authorization".into(), format!("Bearer {token}"));
            request.headers.push(header);
        }
    });
    renew_login(move || async move {
        match fetch(post::<String>(format!("{SERVER}/renew"))).await {
            Ok(new) => {
                token.set(Some(new));
                true
            }
            Err(_) => false,
        }
    });
}
```

- `before_request` changes each request. Check `request.url` first, so that the token only goes to your own server.
- `renew_login` gives `true` if it worked. When the server answers 401, natif renews the token once, even if several requests fail together, then sends each request once more. If that fails too, the app receives the 401.
