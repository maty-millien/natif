<img src="assets/cover.webp" alt="natif: iOS, Android and web apps, shown on phones and in a browser" width="100%">

# natif

**Write an app once in Rust and run it on iPhone, Android and the web, with the real components of each system.**

- **One code**: the same Rust app runs on the three systems.
- **Real components**: each system shows its own buttons, fields and switches.
- **Everything included**: pages, data, animations, saved values, camera and location.
- **Quick tests**: the app's tests run without a phone.

[Start](#start) | [Write an app](#write-an-app) | [Publish an app](#publish-an-app) | [Current limits](#current-limits) | [Repository](#repository) | [Design notes](SPEC.md)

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
| `cargo run <ios, android or web>` | Opens the app in the simulator, in the emulator, or at http://localhost:8000, then shows each change you save ([Live changes](#live-changes)). Ctrl+C stops it |
| `cargo run doctor` | Lists the tools of the three systems and says which ones are missing. It offers to install them, and asks before each one |
| `cargo run devices` | Lists the simulators, emulators and connected phones |
| `cargo run ios "iPhone 17e"` | Opens the app on the device with this name. Also works with `android` |
| `cargo run build <ios, android or web>` | Lists what is missing before publishing, or builds the files in `target/dist/` |
| `cargo run publish <ios, android or web>` | Builds the app, shows what will be sent and where, and sends it after a yes. See [Publish an app](#publish-an-app) |
| `cargo test` | Runs the app's tests, without a phone |

Run these commands in the folder of the app. The messages and crashes of the app are shown in the same terminal. If the app's Rust code stops on an error (a panic), the app also shows the message, the file and the line. Fix the code and save it to reopen the app. A published app never shows this screen. After an update of natif, stop the command and run it again.

### Live changes

In a simulator, an emulator or a browser, a saved change to the Rust code shows in about one second. The open pages, the scroll position and the values made with `state` stay.

| What | After a change |
|---|---|
| **Text, numbers, true or false**, and an `Option` or a `Vec` of them | Kept |
| **Your own types** | Kept if only the inside of functions changed. Any change to a type, trait, constant or import makes them start again. In a browser, they always start again |
| **An open panel** | Closed |
| **Timers, tasks and native listeners** | Stopped, then started again by the new code |
| **A notification sent at the start of the app** | Not sent again if it is the same |
| **Other tabs on iPhone** | Their pages stay, but their scroll position returns to the top |

Values are found again by their order in the page. If you add a `state` above another one of the same type, they can be exchanged until the next restart.

The app restarts, without its values, when something else changes, such as `Cargo.toml`, an image, Swift or Kotlin code, or when the new code stops on an error. The terminal says why. On a real iPhone or Android phone, the app always restarts. A published app contains none of this.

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
| **Web** | Nothing more, or Node if the app uses npm packages. The first build installs two tools in `target/` and takes a few minutes |

| Variable | Use |
|---|---|
| `DEVICE` | iPhone or simulator to use when no name is given. By default, the simulator already open, or `iPhone 17` |
| `PORT` | Port of the local web server, 8000 by default |
| `JAVA_HOME`, `ANDROID_HOME` | Set them if Homebrew did not install these tools |

</details>

## Write an app

The app is in `src/lib.rs`.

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

<details>
<summary><b>Values</b></summary>

| Function | Meaning |
|---|---|
| `state(value)` | Kept while the page is open |
| `saved("key", default)` | Kept on the device |
| `secret("key")` | Text kept in the system's vault, for a login token. On the web, it is only kept until the tab is closed |

- `get`, `set` and `update` read and change a value. `peek` reads it without following its changes.
- The same key always gives the same value.
- If an update of the app can no longer read a saved value, the default is used. The old text is kept under `<key>-unreadable`.

</details>

<details>
<summary><b>Views</b></summary>

| View | Settings |
|---|---|
| `screen(title)` | `.search(placeholder, state)`, `.action(icon, label, action)`, `.refreshes(query)`, `.content(view)` |
| `text(value)`, `icon(Icon::Heart)`, `spinner()` | |
| `image(source)` | `.fit(Fit::Inside)`, and the settings below. The source is a web address, a photo, or the name of an image of the app |
| `button(title, action)` | `.icon`, `.plain`, `.danger` |
| `rich_text(vec![...])` | Several styles in one paragraph, see below |
| `field(state)` | `.kind(Input::Password)`, `.placeholder`, `.on_submit`. The others are in "Fields and forms" |
| `toggle(state)` | |
| `checkbox("I agree", state)` | |
| `select(state, [(value, "Label"), ...])` | `.placeholder` |
| `radio(state, [(value, "Label"), ...])`, `segmented(...)` | The same choices, all visible. `segmented` puts them side by side |
| `menu("Options", items)` | A button that opens a list of actions, see below |
| `progress(value)` | A bar, from `0.0` to `1.0` |
| `slider(state, 0.0..=10.0)` | `.step(0.5)`. The state is a number (`f64`) |
| `date(state)` | `.placeholder`. The text is `YYYY-MM-DD`, or empty for no date. `.min("2027-01-01")` and `.max(...)` limit the choice |
| `time(state)`, `date_time(state)`, `date_range(start, end)` | Like `date`, with `HH:MM`, with `YYYY-MM-DDTHH:MM`, or with two dates |
| `grid(columns, views)` | Equal columns. `.gap`, and `.md(style().columns(4))` for wide windows |
| `row(views)`, `col(views)` | `.gap`, `.align`, `.justify`. A row can scroll sideways with `.scrolls()`, or continue on the next line with `.wrap()` |
| `layers(views)` | Views on top of each other. The first sets the size, and the others can use `.place(Place::TopEnd)`, or a distance from an edge such as `.top(8.0)` |
| `list(items, key, row)` | `.empty(view)`, `.on_end(action)` to load more rows, `.groups`, `.swipes` and `.scroller`, see below |

- An image fills its space and is cropped. `Fit::Inside` shows all of it, and `Fit::Natural` keeps its own size.
- A page with one list keeps the rest of its content in place, and the list scrolls. With several lists, even empty ones, or with a list in a `grid`, the whole page scrolls. Only the rows near the screen are created. In a `row`, a list takes the free width. A list cannot be inside a row of another list.
- `.enabled(...)` works on buttons, menus, fields and every view that changes a value.
- For `select` options that change, put the `select` inside `move ||`.
- To keep a layer away from the edge, wrap it in a `row` with `.p(...)`, and put `.place` on that row.
- Every view accepts `.label` for screen readers, `.on_tap` and `.opens(page)`.
- `.on_double_tap(action)` and `.on_long_press(action)` also work on every view. With a double tap, the single tap waits a moment.
- `divider()` draws a thin line across a `col` or a `row`. `space()` takes the free room between two views.
- `.selectable()` lets the user select and copy a `text` or a `rich_text`.
- Content can be a view, a tuple of up to 24 views, a `Vec`, an `Option`, or a `move ||` that returns one of them. For more views, put tuples inside the tuple. If the branches return different views, end each one with `.any()`.
- `alert(title, message)` and `confirm(title, message, button, Role::Danger, action)` show a message.
- `toast("Saved")` shows a message that goes away alone. `toast_action("Deleted", "Undo", action)` adds a button.
- `action_sheet(title, message, [choice("Delete", Role::Danger, action)])` shows a list of choices. Cancel is added for you.
- `.badge(state)` puts a small number on any view, a section, or the header button written just before. It takes an `Option<String>`, and an empty text shows a dot. `count_badge("3")` is the same pill alone, to put in a `row`.
- On the web, `.opens(page)` makes a real link, which can open in a new tab.
- A `screen` also accepts `.description(text)`, `.share_image(source)` and `.canonical(address)`, for search engines and shared links. Only the web uses them.
- A `screen` also accepts `.large_title()`, `.no_header()`, `.title_view(view)`, `.start_action(icon, label, action)` for a button on the other side, and `.menu(icon, label, items)`.
- While an image loads, `.placeholder("grey")` shows an image of the app, and `.preview(address)` shows a tiny image, blurred. `.failed("broken")` is shown if it cannot be loaded, and `.fade()` makes it appear softly.
- `.header("Authorization", token)` loads a private image. If the value changes, the image loads again. An empty value is not sent.
- `on_end` runs when one of the last 5 rows is created, then only after the rows have changed.

```rust
let place = scroller();

list(mails, |mail| mail.id, mail_row)
    .groups(|mail| mail.day.clone())
    .swipes(move |mail| vec![
        swipe("Delete", Icon::Delete, move || remove(mail.id)).danger(),
        swipe("Pin", Icon::Pin, move || pin(mail.id)).at_start(),
    ])
    .scroller(place)
```

- `groups` shows a title each time it changes from one row to the next, so sort the items first.
- `swipes` are the actions shown when a row is swiped. Without `.at_start()`, they are at the end of the row. `.color(color)` changes their color.
- `place.to_top()`, `place.to_end()` and `place.to(&mail.id)` scroll the list. Give `to` the same type as the key of the list. `.scroller(place)` also works on a `screen`, for the top and the end.

```rust
rich_text(vec![
    span("I accept the "),
    span("terms").semibold().opens(terms()),
    span_icon(Icon::Check).color(Muted),
])
```

A part (`span`) accepts `color`, the text settings, `style`, `on_tap` and `opens`. One that can be tapped has the main color, unless you give another. Use `move ||` in front of the `vec!` if it follows a value.

```rust
menu("Options", [
    item("Edit", edit).icon(Icon::Edit),
    submenu("Move to", [item("Work", move_to_work).checked(true)]),
    item("Delete", remove).danger().enabled(false),
])
```

The items can also be a `move ||` that returns a `vec!`.

</details>

<details>
<summary><b>Fields and forms</b></summary>

```rust
let (name, email) = (state(String::new()), state(String::new()));
let next = focus();
let form = form();

screen("Sign up").content((
    field(name)
        .placeholder("Name")
        .capitals(Capitals::Words)
        .return_key(ReturnKey::Next)
        .on_submit(move || next.open())
        .rules(form, [required("Enter your name")]),
    field(email)
        .kind(Input::Email)
        .placeholder("Email")
        .focus(next)
        .rules(form, [required("Enter your email"), is_email("This email is not valid")]),
    button("Create", move || form.submit(move || log_info("Ready to send"))),
))
```

| Need | Code |
|---|---|
| Choose the keyboard | `.kind` with `Input::Text`, `Multiline`, `Email`, `Password`, `Number`, `Url`, `Phone`, `Whole` (digits only) or `Code` (code received by SMS) |
| Change the keyboard | `.capitals(Capitals::Words)`, `.correction(false)`, `.return_key(ReturnKey::Next)` |
| Limit and count the characters | `.max_length(80)`, `.counter()` |
| Fill the field from the device | `.autofill(Autofill::NewPassword)`, or `Username`, `Password`, `Name`, `FirstName`, `LastName`, `Email`, `Phone`, `Street`, `City`, `PostalCode`, `Country`, `Code` |
| Show a text under the field | `.help(text)`, or `.error(state)` with an `Option<String>`. Also for `select`, `radio`, `checkbox` and the dates |
| Open and close the keyboard | `next.open()`, `close_keyboard()` |
| Know when a field is in use | `.on_focus(action)`, `.on_blur(action)` |
| Check what is typed | `.rules(form, [...])` on a `field` or the dates, with `required`, `is_email`, `min_length(8, message)` or `rule(\|text\| ..., message)` |
| Wait for a pause in typing | `debounced(search, 300)` gives a state that changes 300 milliseconds after the last change |

- `form.submit(action)` runs the action if everything is valid. Otherwise, it shows the messages and moves to the first wrong field.
- A message appears when the user leaves the field, or after a `submit`. `form.reset()` hides the messages.
- `form.is_valid()` can be used in `move ||`, for example to turn a button on.
- An empty text only breaks `required`.
- On iPhone, the keyboards of `Number`, `Phone`, `Whole` and `Code` have no return key, so `.on_submit` does not run there. Add a button.
- A message given with `.error` comes before those of the rules. Use it for an answer from your server.

</details>

<details>
<summary><b>Style</b></summary>

One step is 4 points, so `.p(4)` gives 16 points of space.

```rust
const CARD: Style = style().p(4).rounded(Lg).bg(Surface);

col((text("Pasta").semibold(), text("15 min").small().color(Muted)))
    .gap(1)
    .style(CARD)
    .when(selected, style().border(2, Accent))
    .md(style().p(8))
```

| Topic | Settings |
|---|---|
| **Space** | `p`, `px`, `py`, `pt`, `pb`, `ps`, `pe`, `gap` |
| **Size** | `w`, `h`, `size`, `min_w`, `max_w`, `min_h`, `max_h`, `w_percent(50)` for half of the width, `grow`, `grow_by(2.0)` for a double share of the free space |
| **Exact size, in points** | `width`, `height`, `min_width`, `max_width`, `min_height`, `max_height`, `padding`, `spacing` for the gap, `corner` |
| **Position, in points** | `top`, `end`, `bottom`, `start`, `depth`, `pinned` |
| **Shape** | `ratio(16.0 / 9.0)` finds the missing size, and `clip()` hides what goes outside the box |
| **Look** | `bg`, `color`, `border`, `rounded`, `rounded_full`, `shadow` |
| **One side** | `border_t`, `border_b`, `border_s`, `border_e`, `rounded_t`, `rounded_b`, `rounded_s`, `rounded_e`, or `corners` with four sizes in points |
| **Text** | `small`, `large`, `title`, `display`, `medium`, `semibold`, `bold`, `italic`, `underline`, `strike`, `uppercase`, `text_align`, `max_lines`, `truncate`, `family`, `text_size` in points, `line_height(1.5)`, `letter_spacing` in points |
| **Effects** | `opacity`, `scale`, `rotate` in degrees, `offset` in points, `gradient(Direction::Down, from, to)` |
| **Wide windows** | `sm`, `md`, `lg`, `xl` |
| **Touch and mouse** | `pressed`, `hovered`, `focused`, `disabled` |
| **One system** | `ios`, `android`, `web` |
| **Colors** | `Accent`, `OnAccent`, `Background`, `Surface`, `Foreground`, `Muted`, `Border`, `Danger`, or `Color::hex(0x7C3AED).dark(0xA78BFA)` |

- `Accent.alpha(20)` makes a color transparent, in percent. 0 is invisible and 100 is opaque.
- `.pressed(style().opacity(0.5))`, `.md(...)`, `.ios(...)` and the others take a style. If two settings change the same thing, the last one written wins, so put these after the normal ones.
- All the borders of a view have the same color.
- `.mode(Mode::Dark)` on what `app()` returns forces dark mode. To let the user choose, give it `saved("mode", Mode::System)`, and change that value with a `select`. `Mode::System` follows the device. `is_dark()` gives the mode shown.
- To change the main color, add `.theme(Theme::accent(color))` to what `app()` returns. The other colors are set the same way, as in `Theme::accent(color).background(color).surface(color)`. `Theme::new()` keeps the default main color.
- To add your own color, write a constant, such as `const PROMO: Color = Color::hex(0x7C3AED).dark(0xA78BFA);`.
- `.pinned()` keeps a view in place while the page scrolls. It only works on a view placed directly in the content of a page. Choose its position with `.bottom(16.0)`, `.end(16.0)` or `.place(Place::Bottom)`.
- `top`, `end`, `bottom` and `start` only work on a pinned view, or in `layers` after the first view. Two opposite edges stretch the view between them.
- Among `layers`, the view with the highest `.depth(number)` is on top. The default is 0.

</details>

<details>
<summary><b>Accessibility</b></summary>

| Setting | What a screen reader says |
|---|---|
| `.label("Close")` | The name of the view |
| `.role(Part::Heading)` | What the view is: `Button`, `Link`, `Heading`, `Image`, `Checkbox` or `Tab` |
| `.hint("Shows more text")` | What happens on a tap |
| `.value_text("3 pieces")` | The value |
| `.selected(state)`, `.expanded(state)` | The state |
| `.grouped()` | The view and its content, read as one item |
| `.unread()` | Nothing |

</details>

<details>
<summary><b>Device and screen</b></summary>

| Need | Code |
|---|---|
| Know the device | `device()` gives `system`, `system_version`, `kind`, `model`, `memory`, `id`, `app_version` and `app_build` |
| Use one value per system | `per_system("iPhone", "Android", "Web")` |
| Read the size of the window | `window()` gives `width`, `height`, `safe` (the edges to avoid) and `density`. `is_landscape()` is true when it is wider than tall |
| Keep the screen upright | `orientation(Orientation::Portrait)`, `Landscape` or `Free`. Most browsers refuse it |

`window()` and `is_landscape()` can be followed in `move ||`.

</details>

<details>
<summary><b>Animations</b></summary>

```rust
icon(Icon::Heart)
    .when(liked, style().scale(1.2).color(Danger))
    .animate(250)
    .enter(style().opacity(0.0))
```

With `animate`, a change of style is animated, here in 250 milliseconds. `enter` is the look a view starts from when it appears. If the user asked the system for less motion, only the opacity is animated.

</details>

<details>
<summary><b>Fonts, icons and images</b></summary>

Put the files next to the app's `Cargo.toml`. There is nothing to declare.

| Files | Use |
|---|---|
| `assets/fonts/*.ttf` or `.otf`, one per weight | `.family("Young Serif")` on a view, or `Theme::accent(color).family("Young Serif")` for the whole app. The name is the family name written in the font file |
| `assets/icons/*.svg`, square, with one color | `Icon::Custom("filter")` shows `assets/icons/filter.svg`. Texts must be turned into shapes |
| `assets/images/*.png`, `.jpg`, `.jpeg`, `.webp` or `.svg` | `image("logo")` shows `assets/images/logo.png`. An SVG keeps its colors and is sharp at any size. Its texts must be turned into shapes |

- For sharper images, add `logo@2x.png` and `logo@3x.png`, two and three times larger. One file is enough, and the system picks the best one.
- `logo-dark.png` is used in dark mode. It can also have `@2x` and `@3x`.
- Names of images can only have letters, digits, hyphens and underscores.

</details>

<details>
<summary><b>Pages</b></summary>

```rust
#[page("/recipes/{id}")]
fn detail(id: u64) -> impl View {
    screen("Recipe").content(query(api::recipe(id)).show(recipe_page))
}

fn app() -> impl View {
    sections([
        section("Recipes", Icon::Book, recipes()),
        section("Profile", Icon::Person, profile()),
    ])
}
```

- Pages are found automatically. The arguments have the same names and order as in the address.
- An address can have values after a question mark, as below. Use `Option` for a value that can be missing. Without it, a link that lacks the value shows "Page not found". Other values in a link are ignored.
- `search("pasta".into(), None)` and `open("/search?q=pasta")` open the same page. Two addresses with different values are two pages.
- `.opens(detail(3))` opens a page on tap. `go(detail(3))`, `back()` and `open("/recipes/3")` do it from code.
- `replace(detail(3))` opens a page in place of the current one, with no way back to it. `back_to_start()` closes all pages above the first one of the section.
- `panel(|| screen("Filters").content(...))` opens a panel above the page, and `close_panel()` closes it. Create the values to keep in the page, because those created in the panel are lost when it closes.
- `panel_sized(PanelShape::new().sizes([PanelSize::Share(0.5), PanelSize::Full]), view)` opens a panel at half height that can grow. `PanelSize::Fit` follows the content. With `.locked()`, only `close_panel()` closes it.
- `go_full(detail(3))` opens a page above the tabs.
- `confirm_leave(is_changed, title, message, button)`, written inside a page or a panel, asks the user before leaving while `is_changed` is true. `back()` and `close_panel()` in code never ask.

```rust
#[page("/search?q={text}&page={number}")]
fn search(text: String, number: Option<u32>) -> impl View {
    screen("Search").content(results(text, number.unwrap_or(1)))
}
```

A protected page shows the login page until the user is signed in, then shows itself.

```rust
#[page("/orders", protected)]
fn orders() -> impl View {
    screen("Orders").content(text("Your orders"))
}

fn app() -> impl View {
    let token = secret("token");
    sections([section("Orders", Icon::Cart, orders())])
        .login(move || token.get().is_some(), login())
}
```

This only hides the page. Your server must still check the token before it sends private data.

</details>

<details>
<summary><b>Data</b></summary>

```rust
fn recipe(id: u64) -> Call<Recipe> {
    get(format!("https://example.com/recipes/{id}"))
}
```

| Need | Code |
|---|---|
| Describe a request | `get`, `post`, `put`, `patch`, `delete` or `request("PURGE", url)`, then `.json(&body)` and `.header(name, value)` |
| Send files or raw data | `.file("photo", file)` for a form, `.body_file(file)` or `.bytes(Bytes(data), "image/png")` for the whole body |
| Receive raw data | A `Call<Bytes>` |
| Read the headers of the answer | `call.response()` gives an `Answer`, with `data`, `status` and `header("ETag")` |
| Change the time limit | `.timeout(5000)`, in milliseconds. By default, 30 seconds without any data |
| Load and show | `query(call).show(view)` or `.list(items, key, row)`, which accepts the same settings as `list` |
| Load a long list page by page | `pages(call, next)`, see below |
| Keep data fresh | `.fresh_for(60_000)`, `.reload_on_return()`, `.reload_on_network()`, `.reload_every(5000)`, see below |
| Keep a copy for offline use | `query(call).keep_offline()` |
| Replace the loading or error screen | `.loading(view)`, `.error(view)`, or `.states(States::new()...)` for the whole app |
| Handle each case yourself | `.state()` gives `Loading`, `Failed(error)` or `Ready(data)` |
| Reload by pulling the page down | `screen(...).refreshes(query)`, once per query, or `.on_refresh(\|\| async { ... })` for other work |
| Send | `send(move \|\| call).refreshes(call).then(...).failed(...)`, then `.start()` |
| Stop a send | `.cancel()`. Neither `then` nor `failed` runs |
| Wait for an answer in async code | `fetch(call).await`, inside `spawn` |
| Add a login token | `before_request(\|request\| ...)` |
| Renew a login token | `renew_login(\|\| async { ... })`, which gives `true` if it worked |
| Know if the device is online | `is_online()`, or `network()` for `Wifi`, `Mobile`, `Other` or `Offline` |

```rust
renew_login(move || async move {
    match fetch(post::<String>("https://example.com/renew")).await {
        Ok(new) => {
            token.set(Some(new));
            true
        }
        Err(_) => false,
    }
});
```

```rust
fn notes(cursor: Option<String>) -> Call<Notes> {
    get(format!("https://example.com/notes?after={}", cursor.unwrap_or_default()))
}

let notes = pages(notes, |notes: &Notes| notes.next.clone());

notes.list(|notes| notes.items, |note| note.id, note_row)
```

- `pages` loads the next page near the end of the list. The second function gives what to ask for the next page, or `None` at the end. Rows with a key already shown are left out. `notes.is_done()` is true when everything is loaded.
- `keep_offline` only keeps the first page.
- `fresh_for` keeps an answer for that time, in milliseconds. The page can close and open again without a new request. `reload_on_return` loads again when the page or the app is shown again, and `reload_on_network` when the network is back, unless the answer is still fresh. `reload_every` only works while the page is shown. To use them in the whole app, add them to `States::new()`.
- When the server answers 401, natif renews the token once, even if several requests fail together, then sends each request once more. If that fails too, the app receives the 401.
- A request stops by itself when no page needs its data any more.
- The data type needs `Clone`, `PartialEq` and `Deserialize`.
- Create the query outside `move ||`.
- In `before_request`, check `request.url` first, so that the token only goes to your own server.
- On logout, call `delete_offline_copies()`. Up to 100 copies are kept.
- While a send is running, `.sending()` is true and a second `start` does nothing. If the page is closed, `then` and `failed` do not run, but `refreshes` does.

</details>

<details>
<summary><b>Timers and long work</b></summary>

```rust
fn total(prices: Vec<f64>) -> f64 {
    prices.iter().sum()
}

let result = state(0.0);

button("Calculate", move || {
    spawn(async move {
        sleep(500).await;
        result.set(background(total, vec![2.5, 4.0]).await);
    })
})
```

| Need | Code |
|---|---|
| Run async code | `spawn(async move { ... })` |
| Run a long calculation without freezing the page | `background(function, input).await`, inside `spawn` |
| Wait | `sleep(500).await`, inside `spawn` |
| Run once later, or repeat | `after(500, \|\| ...)`, `every(1000, \|\| ...)` |
| React to a change | `effect(move \|\| ...)` runs now, then each time a value it reads with `get` changes |
| Run code when a view appears or leaves | `.on_open(\|\| ...)` and `.on_close(\|\| ...)`, after the other settings |
| Run code when the page is shown or hidden | `on_page_shown(\|\| ...)` and `on_page_hidden(\|\| ...)`, inside the page |
| Know if the app is in the background | `app_state()`, or `on_app_state(\|state\| ...)` to run code at each change |

- Times are in milliseconds.
- Everything stops when its page or view closes. A calculation already started finishes, but its result is dropped.
- `background` takes a function, or a closure that uses no outside value. Its input and result need `Serialize` and `Deserialize`.
- All sections open at launch, and a page stays open while another one is above it.
- A page is hidden when another page or section covers it, when the app goes to the background, and when it closes. A panel does not hide it.
- In tests, `app.wait(500)` moves the clock forward.

</details>

<details>
<summary><b>Messages</b></summary>

| Code | Use |
|---|---|
| `log_info("Page open")` | Follow what the app does |
| `log_warning("No photo")` | Something unusual |
| `log_error(error)` | Something failed |

- The messages are shown in the terminal of `cargo run`.
- In tests, `cargo test -- --nocapture` shows them all. Without it, only those of a failed test are shown.
- Published apps also write them, in the system's log or the browser's console. Never put a password or a login token in them.

</details>

<details>
<summary><b>Native components, functions and extensions</b></summary>

When natif has no view for something, write it with the system's own tools and use it with `native`. This slider has one file per system, in `src/native`.

```rust
let volume = state("0.5".to_string());

native("Slider", volume)
    .on_event(move |text| volume.set(text))
    .h(12)
    .label("Volume")
```

`src/native/ios/Slider.swift`

```swift
import UIKit

@objc(NatifSlider)
final class NatifSlider: UIView {
    private let slider = UISlider()

    @objc var send: ((String) -> Void)?

    @objc var value: String {
        get { String(slider.value) }
        set { slider.value = Float(newValue) ?? 0 }
    }

    override init(frame: CGRect) {
        super.init(frame: frame)
        slider.frame = bounds
        slider.autoresizingMask = [.flexibleWidth, .flexibleHeight]
        slider.addAction(UIAction { [unowned self] _ in send?(value) }, for: .valueChanged)
        addSubview(slider)
    }

    required init?(coder: NSCoder) {
        fatalError()
    }
}
```

`src/native/android/Components.kt`

```kotlin
package dev.natif

import androidx.compose.material3.Slider
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier

val components: Map<String, @Composable (value: String, send: (String) -> Unit, modifier: Modifier) -> Unit> = mapOf(
    "Slider" to { value, send, modifier ->
        Slider(value.toFloatOrNull() ?: 0f, { send(it.toString()) }, modifier)
    },
)
```

`src/native/web/slider.js`

```js
customElements.define("natif-slider", class extends HTMLElement {
  static observedAttributes = ["value"];

  input = Object.assign(document.createElement("input"), { type: "range", max: 1, step: "any" });

  connectedCallback() {
    this.input.style.width = "100%";
    this.input.oninput = () =>
      this.dispatchEvent(new CustomEvent("send", { detail: this.input.value, bubbles: true }));
    this.append(this.input);
  }

  attributeChangedCallback(name, old, value) {
    this.input.value = value;
  }
});
```

| Rule | iPhone | Android | Web |
|---|---|---|---|
| **Name for `"Slider"`** | `@objc(NatifSlider)` | `"Slider"` in `components` | `<natif-slider>` |
| **Files** | `src/native/ios/*.swift` | `src/native/android/*.kt`, with one `components` map, needed only for views | `src/native/web/*.js`, which can import each other only with an npm package |

- The value and the events are texts. Use JSON to send several values.
- The size comes from the style. The default height is 200 points.
- For a permission that natif does not ask for itself, such as contacts, declare it as below. The component must ask the user.

For typed values, use `native_data("Map", move || pins.get())` and `.on_data(|pin: Result<Pin, String>| ...)`. The component receives and sends JSON.

#### Functions and events

```rust
let level: Result<f64, String> = call_native("batteryLevel", ()).await;

listen_native("batteryChanges", (), move |level: Result<f64, String>| { ... });
```

`call_native` is used inside `spawn`. `listen_native` stops when its page or view closes. Inputs and results can be any type with `Serialize` and `Deserialize`. Use `Bytes` for raw data.

Write the native side in a start file. Its `start` function runs before the first screen, so it can also prepare a library.

`src/native/ios/Start.swift`

```swift
import Natif
import UIKit

public func start(_ native: Native) {
    native.function("batteryLevel") { () -> Float in
        UIDevice.current.isBatteryMonitoringEnabled = true
        return UIDevice.current.batteryLevel
    }
    native.events("batteryChanges") { (send: @escaping (Float) -> Void) in
        UIDevice.current.isBatteryMonitoringEnabled = true
        let observer = NotificationCenter.default.addObserver(
            forName: UIDevice.batteryLevelDidChangeNotification, object: nil, queue: .main
        ) { _ in send(UIDevice.current.batteryLevel) }
        return { NotificationCenter.default.removeObserver(observer) }
    }
}
```

| System | File | Form |
|---|---|---|
| **iPhone** | `Start.swift` | `public func start(_ native: Native)` |
| **Android** | `Start.kt` | `fun start(native: Native)`. `native.app` and `native.activity` give access to Android. With no input, write `{ _: Unit -> ... }` |
| **Web** | `start.js` | `export default function start(native)` |

- A function can wait for slow work. An error it throws becomes the `Err` in Rust. So does a result or an event that cannot be written in JSON, such as a number that is not valid (NaN). On the web, NaN becomes `null`.
- `events` returns the function that stops it.
- In tests, `app.answer_native("batteryLevel", Ok(json!(0.5)))` answers a call, and `app.send_native("batteryChanges", Ok(json!(0.4)))` sends an event.

#### Libraries

```toml
[package.metadata.natif.ios]
plist = { NSContactsUsageDescription = "Find your friends" }
packages = [
    { url = "https://github.com/onevcat/Kingfisher", version = "8.9.0", products = ["Kingfisher"] },
]

[package.metadata.natif.android]
permissions = ["android.permission.READ_CONTACTS"]
libraries = ["com.airbnb.android:lottie-compose:6.6.7"]

[package.metadata.natif.web]
packages = ["leaflet@1.9.4"]
```

| System | What can be added |
|---|---|
| **iPhone** | Swift packages, with an exact version. Their resources are included |
| **Android** | Libraries from Google's repository and Maven Central |
| **Web** | npm packages. Node must be installed. The files in `src/native/web/` can then import each other, CSS and images |

#### Other settings

```toml
[package.metadata.natif.ios]
entitlements = { "aps-environment" = "production" }
files = { "GoogleService-Info.plist" = "GoogleService-Info.plist" }

[package.metadata.natif.android]
plugins = [{ id = "com.google.gms.google-services", version = "4.4.2" }]
files = { "google-services.json" = "google-services.json" }
```

- In `files`, the first path is the place in the app, and the second is the file to copy. It also works for `web`.
- For Android manifest entries, write a normal manifest in `src/native/android/AndroidManifest.xml`. It is merged with the one of natif.
- natif stops with an error if a setting would replace one of its own.

#### Extensions

An extension is an ordinary Rust package, added to `[dependencies]`. It has the same `src/native` folder and the same `permissions`, `ios`, `android` and `web` settings as an app. Its `Cargo.toml` must contain `[package.metadata.natif]`, even empty.

- Its Kotlin files need their own package name, such as `package com.example.battery`.
- If two extensions give different values to a setting, write the right one in the app.
- Start the names of functions, events and components with the name of the extension, because they are shared by the whole app.

</details>

<details>
<summary><b>Values that change between servers</b></summary>

Write them in a file named `.env`, next to `Cargo.toml`.

```sh
API_URL=https://test.mycompany.com
```

`env_value!("API_URL")` gives this text in the code. It is read when the app is built, and a missing value stops the build. With `--variant staging`, the values of `.env.staging` replace those of `.env`.

**Never write a secret there.** These values end up inside the app, and anyone can read them. Keep secrets on your server.

- A new app does not send these files to git. In another app, add `.env` and `.env.*` to `.gitignore`.
- Write each name in `.env` too. `cargo test` only reads this file.

</details>

<details>
<summary><b>Files</b></summary>

An app has its own folder of files. Paths are relative, such as `"notes/first.txt"`, and missing folders are created.

```rust
spawn(async move {
    match write_text("notes/first.txt", "Hello").await {
        Ok(()) => saved.set(true),
        Err(error) => alert("Not saved", error.to_string()),
    }
});
```

| Need | Code |
|---|---|
| Read | `read_text(path)`, or `read_file(path)` for `Bytes` |
| Write | `write_text(path, text)`, `write_file(path, bytes)` |
| Organize | `list_files(folder)`, `move_file(from, to)`, `delete_file(path)` |
| Choose a file of the device | `choose_file(&["application/pdf"], \|result\| ...)`, or `choose_files` for several. An empty list accepts every kind |
| Keep a chosen file or a photo | `keep_file(file, "photos/cat.jpg")` |
| Show, send or share a file of the app | `app_file(path)`, for example `image(app_file("photos/cat.jpg"))` |

- Except for `choose_file`, `choose_files` and `app_file`, these functions need `.await`, and their result can be a `FileError`.
- In `list_files`, the name of a folder ends with `/`. `list_files("")` lists the main folder.
- `delete_file` on a folder also deletes what it contains.
- A chosen file has a `name()`, a `kind()` and a `size()`, which can be unknown. Keep it in the app if you need it after the app closes.

</details>

<details>
<summary><b>Camera, location, notifications, sharing and links</b></summary>

Declare what the app needs, with the reason shown to users.

```toml
[package.metadata.natif.permissions]
camera = "Take a photo of your recipe"
location = "Show the shops near you"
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

</details>

<details>
<summary><b>Languages</b></summary>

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
natif::texts!("texts", default = "en");

screen(texts::title).content((
    text(|| texts::hello("Ana")),
    text(move || texts::items(count.get())),
    text(|| texts::invited("female", "Zoe")),
))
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

</details>

<details>
<summary><b>Notifications</b></summary>

```rust
let reminder = Notification::new("order-7", "Your order", "It is ready")
    .opens(order(7))
    .daily("08:00");

notify(reminder, |result| ...);
```

| When | Code |
|---|---|
| Now | Nothing to add |
| After a delay | `.after(60_000)`, in milliseconds |
| At a date | `.at("2027-01-31T18:30")`. A date already past gives `Refusal::Past` |
| Every day, or every week | `.daily("08:00")`, `.weekly(Day::Monday, "08:00")` |

- Add `notifications` to the permissions, as above. `notify` asks the user when needed.
- The first text is an id. A notification with the same id replaces the former one, and `cancel_notification("order-7")` removes it. `cancel_notifications()` removes them all.
- Times are those of the device. Android can show a notification a few minutes late.
- On Android, users can turn off each kind of notification. List the kinds in `app()` with `channels([channel("orders", "Your orders").urgent()])`, and choose one with `.channel("orders")`.
- On the web, only `now` and `.after` work, while the site is open.

#### From a server

`push_address(|result| ...)` gives the address of the device. Send it to your server. It can change, so send it at each start of the app. On the web, it gives `Unavailable`.

```toml
[package.metadata.natif]
push = true

[package.metadata.natif.android]
files = { "google-services.json" = "google-services.json" }
```

| System | To prepare | What the server sends |
|---|---|---|
| **iPhone** | With a paid Apple developer account, set `team`, turn on Push Notifications for the app identifier, make a new App Store profile, and create an APNs key (a `.p8` file) | To Apple's service (APNs): `{ "aps": { "alert": { "title": "...", "body": "..." } }, "page": "/orders/7" }` |
| **Android** | Create a Firebase project with an Android app that has the same `id` as yours, and put its `google-services.json` next to `Cargo.toml` | To Google's service (FCM): `{ "message": { "token": "...", "notification": { "title": "...", "body": "..." }, "data": { "page": "/orders/7" } } }` |

- The phone shows the message by itself. A tap opens the page written in `page`.
- `push_address` does not ask for the permission. Ask for it first with `ask(Permission::Notifications, ...)`.
- For iPhone, send the message by HTTP/2 to `https://api.push.apple.com/3/device/ADDRESS`, or to `api.sandbox.push.apple.com` for an app opened with `cargo run ios`. The headers are `apns-topic` with the `id` of the app, `apns-push-type: alert`, `apns-priority: 10`, and `authorization: bearer TOKEN`, a token (JWT) signed with the key. `"sound": "default"` inside `aps` adds a sound.
- For Android, send the message to `https://fcm.googleapis.com/v1/projects/PROJECT/messages:send`, with an access token of the Firebase service account. Inside `message`, `"android": { "notification": { "channel_id": "orders", "tag": "order-7" } }` chooses the channel, and replaces the former message with the same `tag`.
- An Android phone without Google Play services gives `Unavailable`.

</details>

<details>
<summary><b>Tests</b></summary>

`natif::test::App` runs the app without a screen. It has `tap`, `type_in`, `choose` for a `select` or a `menu`, `select` for a section, `back`, `answer` and `disconnect` for requests, `expect`, `expect_none` and `relaunch`. `slide` moves a slider, `focus`, `blur` and `expect_focus` work on a field, `pull` and `is_refreshing` on the page, and `reply` answers a question to the device, such as a photo, a position, a chosen file or a link to open. `answer_raw` answers with headers and raw data, `time_out` ends a request without an answer, `requests` lists those that wait, `copied` gives the copied text, and `set_network` and `set_active` change the state of the device. `double_tap` and `long_press` work like `tap`. `set_window` and `set_dark` change the screen, `set_languages(&["fr-FR"])` changes the languages of the device, and `App::launch_on(device, app)` chooses the device, starting from `natif::test::device()`. A view with `.test_id("save")` is also found by this id. `badge` gives the badge of a section or a view. `swipe("Mail 2", "Delete")` runs the action of a row, `scrolled` gives the last place asked, `notifications` lists those that were sent, and `orientation` gives the one asked. Files are kept in memory. See `examples/recipes/src/tests.rs`.

</details>

## Publish an app

<details>
<summary><b>Settings and build</b></summary>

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
| `launch` | Optional. The screen shown while the app opens, see below |
| `orientation` | Optional. `"portrait"` or `"landscape"` keeps the app in this direction from its launch. In the code, `orientation(...)` can change it later: on Android it replaces this setting, and on iPhone it can only choose among the directions allowed here. To change direction in the code, leave this setting out. iPads and Android tablets ignore it, and on the web it only works once the site is installed |
| `scheme` | Optional. `mynotes://recipes/3` opens the page `/recipes/3` |
| `domains` | Optional. Links to these sites open the app |
| `team` | Apple team ID. Needed for a real iPhone, to publish on iPhone, and for `domains` |
| `publish_web` | Command that sends the site. Needed for `cargo run publish web` |
| `fingerprints` | SHA-256 of the signing key shown by the Play Console. Needed for `domains` |

The `name` under `[lib]` must be different from the name of the package. If several apps share a workspace, give each one its own, like `notes_app`.

The launch screen stays until the first page is ready.

```toml
launch = { image = "assets/launch.png", background = "#FFFFFF", background_dark = "#000000" }
```

- Each part is optional. Without `background_dark`, `background` is used in dark mode too.
- The image is a PNG, three times larger than its size on the screen. 600 pixels give 200 points.
- Since Android 12, the system shows the image in a circle of 192 points, so natif makes it smaller to fit.
- iOS keeps a copy of this screen. After a change, restart the simulator or the iPhone to see the new one.
- This screen follows the light or dark mode of the device. The app has not started yet, so a mode chosen in the app cannot be known.

To have a second version of the app, such as one for tests, add a variant. It can replace any setting above. The values it does not write stay the same.

```toml
[package.metadata.natif.variants.staging]
name = "My notes, test"
id = "com.mycompany.notes.staging"
icon = "assets/icon-staging.png"
```

Add `--variant staging` to `cargo run ios` or `cargo run build ios`. With its own `id`, it is installed next to the normal app. In the code, `variant()` gives `Some("staging")`, or `None`. Its files are in `target/dist/my-app-staging/`.

Run `cargo run build` with the system, for example `cargo run build web`. If something is missing, it lists it and stops. `build` never sends anything. With `--unsigned`, `cargo run build` skips signing, to test the build without a certificate.

</details>

`cargo run publish` builds and checks the app, then asks before it sends anything. On a server, where nobody can answer, add `--yes`. Keep the keys in the variables of the server. natif never shows them, and the command of `publish_web` must do the same.

<details>
<summary><b>iPhone</b></summary>

1. In the Apple developer site, create the app identifier, an **Apple Distribution** certificate and an **App Store** profile. Turn on Associated Domains if you use `domains`.
2. Install the certificate in the Keychain of the Mac.
3. Set `NATIF_IOS_PROFILE` to the path of the `.mobileprovision` file. Set `NATIF_IOS_CERTIFICATE` only if the certificate has another name.
4. Run `cargo run build ios`, then send the `.ipa` with Apple's Transporter app. Or let natif send it, see below.

To send it with `cargo run publish ios`, create a key in App Store Connect, under Users and Access, Integrations. Then set three variables.

| Variable | Value |
|---|---|
| `NATIF_APPLE_KEY` | Path of the `.p8` file |
| `NATIF_APPLE_KEY_ID` | ID of the key |
| `NATIF_APPLE_ISSUER` | Issuer ID, shown above the keys |

After your yes, Apple's own tool checks the app, then sends it. It then appears in TestFlight. You still submit it to the App Store yourself.

Keep the `.dSYM` folder next to it. It makes crash reports readable.

The app declares that it only uses the system's encryption (HTTPS), and that it does not collect data. If your app collects data, such as an email, declare it in App Store Connect.

</details>

<details>
<summary><b>Android</b></summary>

```sh
export NATIF_ANDROID_KEYSTORE=/full/path/upload.jks
export NATIF_ANDROID_KEYSTORE_PASSWORD=...
export NATIF_ANDROID_KEY_ALIAS=upload
cargo run build android
```

If the key has its own password, also set `NATIF_ANDROID_KEY_PASSWORD`. These values are never written to a file. Send the `.aab` in the Play Console, or let natif send it, see below. It covers 64-bit phones, on Android 10 and newer.

`cargo run build android --apk` makes an `.apk` instead, signed with the same key. It is one file that can be installed on a phone without the store, for example with `adb install`. With `--unsigned`, a phone refuses it.

To send the app with `cargo run publish android`:

1. Send the first version by hand in the Play Console. Google requires it.
2. In Google Cloud, turn on the Google Play Android Developer API and create a service account with a JSON key.
3. In the Play Console, under Users and permissions, invite the address of this account and let it release your app.
4. Set `NATIF_ANDROID_SERVICE_ACCOUNT` to the path of the JSON file.

The app goes to the `internal` track, for your testers. Choose another one with `--track beta` or `--track production`. It is released to everyone on that track at once.

</details>

<details>
<summary><b>Web</b></summary>

To send the site with `cargo run publish web`, write the command of your host in `publish_web`. It runs in the folder of the app, and `$NATIF_SITE` is the folder to send.

```toml
publish_web = "npx netlify deploy --prod --dir $NATIF_SITE"
```

Or run `cargo run build web`, then put the `web` folder at the root of a domain, over HTTPS. Three rules are needed.

| Address | Rule |
|---|---|
| An address with no file | Answer with `index.html` and status 200 |
| `/assets/*` | Keep for one year. The names change with the content |
| Everything else | Check for a new version on each visit |

Hosts that read `_redirects` and `_headers`, such as Netlify, need nothing else. For nginx:

```nginx
location / {
    add_header Cache-Control "no-cache";
    try_files $uri /index.html;
}
location /assets/ {
    add_header Cache-Control "public, max-age=31536000, immutable";
}
location /.well-known/ {
    default_type application/json;
}
```

Your server must allow requests from the site's domain (CORS). Browsers add two rules for a server on another domain:

- Before files or raw data are sent, the browser first sends an `OPTIONS` request. The server must answer it.
- The app only sees most headers of an answer if the server lists them in `Access-Control-Expose-Headers`.

</details>

## Current limits

- The site has no page prepared by a server, so search engines may read it poorly.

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
| `examples` | A blank app and a complete one |
| `scripts/new.sh` | Creates an app |

Before sending a change, run `scripts/check.sh`. It needs `cargo-llvm-cov`.

To release a version, change `version` in the root `Cargo.toml` and push to `main`. GitHub then creates the tag and the release.

</details>
