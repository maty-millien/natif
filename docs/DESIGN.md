# Design of the native Rust framework

Version 7, December 30, 2026.

## 1. The promise

**A single Rust toolbox to build the whole app, from the first button to publishing.**

You write your app once. It feels at home on iPhone, on Android and on the web.

### What is decided

| Topic | Decision |
|---|---|
| **First systems** | iPhone, Android and web |
| **Minimum versions** | iOS 26, Android 10 and the browsers tracked by Baseline |
| **Computers** | Mac, Windows and Linux, much later |
| **Language** | Rust everywhere |
| **Engine** | Written by us, from scratch. The rest relies on well-known building blocks |
| **Style** | Short settings like Tailwind, as real Rust methods |
| **Default look** | The shapes of each system, with the same colors everywhere. On the web, a sober theme created by us |
| **Screen updates** | When a value changes, only what uses it is modified |
| **Layout calculation** | Each system calculates on the device, with the same rules |
| **Long lists** | The system's list asks the engine for its rows |
| **Page addresses** | Written above each page, and found automatically |
| **Large screens** | The menu adapts on its own. The dev sets the rest by size, as with Tailwind |
| **Loading and errors** | A basic screen for each case, which the dev can hide or replace entirely |
| **Fresh data** | Each send states what it modifies, and the affected screens reload |
| **First page of the site** | Prepared by a server on each visit |
| **During development** | The app is rebuilt and relaunched on each change |
| **Fixes** | Through the store, as with Swift |

## 2. The central idea

> **You describe the app. Each system builds it with its own parts.**

It is like an architect giving the same plan to three craftspeople. Each one builds the same house with the materials of their country. Your sections become tabs on iPhone, a bottom bar on Android and a menu on the web.

## 3. Everything in the box

| Part | What you write | What is handled for you |
|---|---|---|
| **Screens** | Text, button, list, form, image | The system's real components |
| **Navigation** | Sections, pages, panels | Tabs, menu, back button, web addresses, direct links |
| **Data** | "Load this list" | Loading, errors, offline copy, retry |
| **Storage** | "Keep this" | Files, database, vault for secrets |
| **Device** | "Take a photo" | Permissions, camera, location, notifications, payments |
| **Style** | Short settings, like `.p(4)`, and a theme | Dark mode, large text size, Liquid Glass on iPhone |
| **Motion** | "This page opens" | Transitions, gestures, scrolling, keyboard |
| **Languages and accessibility** | Your translated texts | Plurals, reading direction, screen readers |
| **Tests** | "Tap this button, expect this text" | A quick test without opening a phone |
| **Publishing** | One command | Icons, signing, sending to the stores and the site |
| **Extensions** | An ordinary Rust package | The link with Swift, Kotlin or JavaScript when needed |

All these parts are released together, with the same version number. An update therefore changes a single line.

## 4. What an app looks like

A complete recipe app, with a list loaded from a server, a search, a photo and three sections.

```rust
#[page("/recipes")]
fn recipes() -> impl View {
    let recipes = query(api::recipes).keep_offline();

    screen("Recipes")
        .search("Search for a recipe")
        .action(icon("camera"), || {
            camera::take(send(api::add_photo).refreshes(api::recipes))
        })
        .content(list(recipes, |r: Recipe| {
            row((image(r.photo), text(r.name))).opens(detail(r.id))
        }))
}

#[page("/recipes/{id}")]
fn detail(id: u64) -> impl View {
    let recipe = query((api::recipe, id)).keep_offline();

    screen("Recipe").content(recipe.show(|r: Recipe| text(r.name)))
}

fn app() -> impl View {
    sections((
        section("Recipes", icon("book"), recipes()),
        section("Shopping", icon("cart"), shopping()),
        section("Profile", icon("person"), profile()),
    ))
    .theme(Theme::accent(ORANGE))
}
```

- **`query`** loads the data. `keep_offline` keeps a copy of it, so the app works without a network.
- **`send`** sends something to the server, and `refreshes` states which data to reload afterwards.
- **`screen`** describes a screen. The system puts the title, the search and the photo button in their usual place.
- **`#[page]`** gives a page an address. `{id}` is the part that changes.
- **`opens`** opens a page, with the right transition and the right back gesture.
- **`sections`** gives the structure of the whole app.
- **`theme`** applies everywhere, in light mode and in dark mode.

### Page addresses

Each page has an address, on the web as well as on phones. It is used to share a link, to open the right page from a notification and to return to the same place when the system has closed the app.

- **Pages are found automatically.** There is no list to keep up to date.
- **The dev organizes their files as they like.** Moving or renaming a file does not change the addresses.
- **Rust checks links before launch.** A forgotten `id` or a page that does not exist prevents the app from being built.
- **The back button follows the address.** A link to `/recipes/42` leads back to `/recipes`.
- **`kit publish` connects the site and the app**, so that a link opens the app when it is installed.

### Data

`query` shows a basic screen for loading, errors, an empty list and offline mode. The dev has three levels of control.

| Need | What the dev writes |
|---|---|
| Hide a basic screen | `.loading(none())` |
| Replace it on one screen | `.error(my_error)` |
| Replace it in the whole app | `.states(States::new().loading(my_loader))` |

To handle everything themselves, the dev reads the state of the data directly. No basic screen is shown in that case.

```rust
screen("Recipes").content(move || match recipes.state() {
    Loading => my_loader().any(),
    Failed(error) => my_error(error).any(),
    Ready(recipes) => my_page(recipes).any(),
})
```

`move ||` lets the engine read the state again on each change. `any` makes it possible to return screens of different types.

After a send, all the screens that use the modified data reload.

```rust
send(api::add_recipe).refreshes(api::recipes)
```

- **Two screens that use the same data** share a single load.
- **Without a network**, the app reads the copies kept by `keep_offline`. A send shows an error and offers to retry.

## 5. Style

The settings are short like Tailwind's, but they are Rust methods. There are no text strings to remember.

```rust
const CARD: Style = style().p(4).rounded(Lg).bg(Surface).shadow(Sm);

fn recipe_card(r: Recipe) -> impl View {
    row((
        image(r.photo).size(16).rounded(Md),
        col((
            text(r.name).semibold().truncate(),
            text(r.time).small().color(Muted),
        ))
        .gap(1),
    ))
    .gap(3)
    .style(CARD)
    .hover(style().shadow(Lg))
    .when(r.favorite, style().border(2, Accent))
}
```

| Rule | What it means |
|---|---|
| **One step equals 4 points** | `p(4)` gives 16 points of space, as with Tailwind |
| **A color knows its dark mode** | The theme colors already have both versions. `dark` sets the dark version of a color created by the app |
| **A style can be reused** | `CARD` is a constant, shared by the whole app |
| **A condition is written with** `when` | The style changes when the value changes |
| **A setting exists only where it makes sense** | `gap` works on `row` and `col`, and Rust refuses it on a text |
| **No** `div` | You write `row`, `col`, `text` or `image` |
| **Native first** | A button keeps the system's shape as long as you do not style it. Its colors come from the theme |

Rust reports errors before launching the app. If you write `rouded`, it suggests `rounded`.

### The default look

An app has the same colors on iPhone, Android and web from the first launch. The shapes remain those of each system.

| Set by the shared theme | Left to the system |
|---|---|
| Accent color, for the main action and the selected item | Shape of buttons, bars and switches |
| Backgrounds and separators | Glass on iPhone, shadows |
| Text colors | Font and size of texts |
| Light and dark versions of each color | Gestures and animations |

- **The app changes the theme** in a single place, and the three systems follow.
- **Text placed on the accent** turns white or black, depending on which is easier to read.
- **On Android**, the theme colors replace those taken from the wallpaper.
- **On the web**, the theme dresses the browser's real buttons and fields. The keyboard and screen readers keep working.
- **The default accent is blue**, `0x2563EB` in light mode and `0x60A5FA` in dark mode.

### Theme colors

| Name | Used for |
|---|---|
| `Accent` | Main action, selected item |
| `Background` | Screen background |
| `Surface` | Cards and bars |
| `Foreground` | Main text |
| `Muted` | Secondary text |
| `Border` | Separators and outlines |
| `Danger` | Delete, errors |

Changing the theme changes the whole app. For a special color, the app creates a constant.

```rust
const PROMO: Color = Color::hex(0x7C3AED).dark(0xA78BFA);
```

### Large screens

**The menu adapts on its own.** On iPhone, iPad and Android, the system chooses between a bar and a side menu. On the web, our theme does it.

**The dev sets the rest by size**, as with Tailwind. The base style applies to phones, and each size adds its changes.

```rust
col((photo, info)).p(4).md(style().row().p(8))
```

| Setting | Starting at |
|---|---|
| `sm` | 640 |
| `md` | 768 |
| `lg` | 1024 |
| `xl` | 1280 |

- **The size is that of the window.** A small window on a computer has the phone layout.
- **`split`** shows a list and the open page side by side. The dev turns it on if they want it.

## 6. One code, each system in its own way

| System | Built with | When | What remains to be proven |
|---|---|---|---|
| **iPhone** | UIKit, driven by Rust | Version 1 | No known blockers |
| **Android** | Jetpack Compose, with a small Kotlin program | Version 1 | The speed of the link between Rust and Kotlin |
| **Web** | Real HTML elements, created by Rust in the browser | Version 1 | The weight of the page on first load |
| **Mac, Windows, Linux** | AppKit, WinUI 3 and GTK 4 | Much later | To be reviewed when the time comes |

- **On Android,** Google now puts [Compose first](https://developer.android.com/blog/posts/android-ui-development-is-compose-first), and Compose is driven from Kotlin. Rust therefore sends it commands.
- **On the web,** Rust is translated into WebAssembly, a format that browsers can read. A server prepares the first page in HTML, so that it appears quickly and can be read by Google.

### The first page of the site

The server uses the same code as the app. On each visit, this is what happens.

1. The server loads the data and prepares the page in HTML.
2. The browser shows it right away, and its links work.
3. The engine arrives and makes the buttons active, without reloading the data already received.
4. The following pages open directly in the browser.

- **A personal page** is prepared for a single person, and is never kept for someone else.
- **The iPhone and Android apps** do not need this server to show their screens.

### Minimum versions

| System | Minimum | Why |
|---|---|---|
| **iPhone** | iOS 26 | Apple's glass effect is present everywhere |
| **Android** | Android 10 | The system dark mode has existed since this version |
| **Web** | The [Baseline](https://web.dev/baseline) features available for at least 30 months | They work in Chrome, Edge, Firefox and Safari |

An app can require a newer version, but not an older one.

## 7. The engine

```text
Your app in Rust      screens, data, actions
       |
Shared core           watched values, navigation, data
       |
Command list          "set this text", "open this page"
       |
   +---+--------+-----------+
   |            |           |
iPhone       Android       Web
UIKit        Compose       HTML
Taffy        FlexBox       Browser         layout calculation
```

- **Watched values** notify only what uses them. Changing a title does not rebuild the page.
- **The command list** is the same for all. Computers can be added later without changing your app.
- **Heavy work** (network, files, calculations) is done on the side, so that the screen stays smooth.
- **An escape hatch** gives access to the system's real component when a detail is missing.

### Updating the screen

A screen function runs only once. After that, the engine modifies only what uses the value that changed.

```rust
fn counter() -> impl View {
    let count = state(0);

    col((
        text("Servings"),
        text(move || format!("{} people", count.get())),
        button("Add", move || count.update(|n| *n += 1)),
    ))
}
```

- **`state(0)`** creates a watched value, which starts at 0.
- **`move ||`** creates a small function that the engine runs again when the value changes.
- **Without `move ||`**, the text is calculated once and stays frozen. A warning message points this out during development.
- **In a list**, only the row whose data changed is rebuilt.

### Calculating the layout

The app only states `row`, `col`, `gap` and the desired sizes. Each system calculates the final position with the flexbox rules, the web's layout rules.

| System | Who calculates |
|---|---|
| **iPhone** | Taffy |
| **Android** | Compose's `FlexBox`, stable since version 1.13 |
| **Web** | The browser |

- **Default values** are set by the framework, so that they are the same everywhere.
- **If `FlexBox` is not suitable**, Taffy can replace it on Android without changing the apps.

### Showing a long list

The engine creates a row when the system's list asks for it.

| System | List used |
|---|---|
| **iPhone** | `UICollectionView` |
| **Android** | `LazyColumn` |
| **Web** | No system list. Rows are added in batches, and the browser avoids drawing the hidden ones |

- **Each row has an identifier**, like `id` for a recipe. The app states it only once.
- **A row's code runs in the same place as the display**, to respond right away.

### What we write and what we use

The engine, the syntax, the theme and the tools are written by us. Network, photos, notifications and secrets go through the tools already present in each system. For the rest, we reuse well-known building blocks.

| Building block | Role | License |
|---|---|---|
| [`objc2`](https://github.com/madsmtm/objc2) | Talk to Apple's components | MIT |
| [`jni`](https://github.com/jni-rs/jni-rs) | Talk to Kotlin on Android | MIT or Apache 2.0 |
| [`web-sys`](https://wasm-bindgen.github.io/wasm-bindgen/web-sys/index.html) | Talk to the browser | MIT or Apache 2.0 |
| [Taffy](https://github.com/DioxusLabs/taffy) | Calculate the position of each element on iPhone | MIT |
| [`serde`](https://github.com/serde-rs/serde) | Read a server's responses | MIT or Apache 2.0 |
| [SQLite](https://www.sqlite.org/) | Database, loaded on the web only if the app needs it | Public domain |

A new building block is accepted if it follows three rules.

1. It does not touch what makes the framework unique.
2. It is open source, widely used and still maintained.
3. It stays hidden behind our code, so that it can be replaced without changing the apps.

## 8. The tools

The name `kit` is provisional.

| Command | Result |
|---|---|
| `kit new recipes` | An app ready to launch |
| `kit run` | The app opened on iPhone, Android or in the browser, then relaunched on each change |
| `kit test` | The app's tests |
| `kit check` | What is missing before publishing, such as an icon or a permission |
| `kit publish` | The app signed and sent to the stores, and the site put online with its server |

For now, each change rebuilds the app. This is simpler and safer. Seeing changes without relaunching the app may come later.

## 9. Publishing and fixing an app

We do it like Swift. Each code change goes through the store, and `kit publish` takes care of sending it.

Texts, images and settings can come from your server. On the web, a fix is visible as soon as the site is updated.

## 10. Native details

They are handled by the framework. The app has nothing to set.

| Detail | Handled by |
|---|---|
| Scrolling, bounce, long lists | The system's list component |
| Transitions and back gesture | The system's navigation |
| Keyboard, typing, correction | The system's text field and keyboard guide |
| Glass, shadows, dark mode | The system's materials |
| Addresses, browser back, links | The browser's history |
| Screen reader, large text size | The system's accessibility settings |

## 11. Compared to the others

| Tool | Real components | All in Rust | iPhone, Android and web | Complete box | Ready today |
|---|---|---|---|---|---|
| **Our design** | Planned | Planned | Planned for version 1 | Planned | No, nothing is built |
| **Expo** | Yes | No, TypeScript | Yes | Yes | Yes |
| **Prism** | Yes | Yes | Yes, the web runs on a server | Yes | No, very young |
| **Flutter** | No, it draws everything | No, Dart | Yes | Yes | Yes |
| **WaterUI** | iPhone, but drawn on Android and the web | Yes | Yes | Partly | No, before version 1.0 |
| **Exact** | Mostly iPhone and web | Partly | Android in testing | Partly | No, preview |
| **Rune** | No, it draws everything | Yes | iPhone in progress | Not verified | No, preview |
| **NitroUI** | Yes | No, TypeScript | No web | Partly | No, released in December |
| **Tauri** | No, a web page | Partly | Yes, with a web interface | Yes | Mostly on computers |
| **Swift** | Yes | No | Mostly iPhone | Yes | Yes |

### The real rival is now Expo

Expo targets the same three systems, and it is ready.

| Point | Expo | Our design |
|---|---|---|
| **Language** | TypeScript, easy to learn | Rust, stricter and compiled |
| **Style** | Tailwind possible with an extension, in a text string | Methods checked before launch |
| **Structure** | You choose each component | You say "sections", each system chooses |
| **Parts** | A base and many extensions | Eleven parts, a single version number |
| **Seeing your changes** | Live, much better | The app is relaunched |
| **Fixes** | Without going through the store | Through the store |
| **Maturity** | Years ahead | Everything is still to be built |

## 12. The price to pay

- **Nothing is built.** This is a plan.
- **Starting from scratch is a huge undertaking.** Three systems and eleven parts call for a strict order.
- **Expo and Flutter are years ahead**, with thousands of extensions and online answers.
- **Rust is harder to learn** than TypeScript or Dart.
- **The app is relaunched on each change**, and each mobile fix goes through the store.
- **The site needs a server**, to pay for and to monitor.
- **Two points remain to be proven**, the speed of the link with Android and the weight of the web page.

## 13. The steps

1. **The first screen.** A title, a list and a button, shown by our engine on iPhone, Android and web.
2. **The core.** Screens, style, navigation, data, command list and first page prepared by the server.
3. **The reference app.** The recipes with our framework, next to the same app made with Expo.
4. **The tools.** Launch, test and publish.
5. **Version 1.** Device, languages, accessibility, and a real app published on the three systems.
6. **Much later.** Mac, Windows, Linux, and changes without relaunching the app.

Step 1 is the most important. It shows very early whether the same code really works on the three systems.

## 14. How to know if it is a success

| Test with the reference app | Goal |
|---|---|
| Write the app | A single code for the three systems |
| Use it | People cannot guess which one is in Rust |
| Open it and scroll | At least as fast as the Expo version |
| Open the site | Shown quickly, even on an average network |
| Weigh the site | No heavier than the Expo version |
| Cut the network | The app remains usable |
| Update the framework | A single line to change |

## 15. What is not verified

- The code examples follow Rust's rules, checked with empty components. Nothing is displayed yet.
- The competitors were studied by reading their code and documentation, without running them.
- App size, site weight and compilation speed remain to be measured.
- `FlexBox` on Android and a list of 10,000 rows remain to be tested in step 1.
- Automatic page discovery has been tested on Mac only.
- The handover from the page prepared by the server to the engine in the browser remains to be tested in step 2.
- `gap` and `row` also go through `style()`. We still need to find how Rust can refuse them on a text in that case.

## 16. What can wait

| Topic | To decide before |
|---|---|
| Icon set on Android and the web | Step 2 |
| Exact form of the escape hatch | Step 2 |
| Site host offered by `kit publish` | Step 4 |
| Pages prepared only once at publishing, chosen page by page | After version 1 |
| Rust translated into JavaScript instead of WebAssembly, if a tool becomes solid | After version 1 |
| Writing the server functions in the same project as the app | After version 1 |
| Final name and license | The first release |
