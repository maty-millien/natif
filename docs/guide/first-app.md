# Your first app

You will make a shopping list, from an empty Mac to an app ready for the stores. You do not need to know Rust. Each new idea is explained when you meet it.

The app can add an item, keep the list after it is closed, open a page for each item and remove it. The same code runs on iPhone, Android and the web.

![The finished app on an iPhone](images/first-app-list.webp)

> A part marked **Not tried** needs an account or a clean Mac that we did not have. It follows the official documentation, but nobody has done it with this guide yet.

## 1. Install the tools

You write commands in the **Terminal** app, which is already on your Mac. Copy a command, paste it, and press Enter.

First, install Apple's basic tools. A window opens: accept and wait for the end.

```sh
xcode-select --install
```

Then install Rust, the language of the app. When it asks a question, press Enter.

```sh
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh
```

Close the Terminal and open it again, so that it finds Rust. This command must answer with a version number.

```sh
cargo --version
```

`cargo` is the tool that builds and runs Rust programs. You will use it for everything.

> **Not tried:** `xcode-select --install`, because our Mac already had these tools.

You also need a text editor. [Visual Studio Code](https://code.visualstudio.com) is free, and its **rust-analyzer** extension shows mistakes while you write.

## 2. Create the app

```sh
curl -fsSL https://raw.githubusercontent.com/maty-millien/natif/main/scripts/new.sh | sh -s my-list
cd my-list
```

The first command makes a folder named `my-list`. The second one enters it. Run all the next commands from there.

| File | Role |
|---|---|
| `src/lib.rs` | Your app. You will work here |
| `Cargo.toml` | The name of the app and its settings |
| `assets/icon.png` | The icon |
| `src/main.rs` | Starts the commands. Leave it as it is |
| `AGENTS.md` | Rules for AI agents that write code in this app |

Now check the tools of the three systems.

```sh
cargo run doctor
```

It lists what is ready and what is missing. Then, for each missing tool, it shows a command and asks before it runs it. For now, you only need one: answer `y` to **Rust for wasm32-unknown-unknown**, which is for the web, and `n` to the others. You will add the phones later.

## 3. See it

```sh
cargo run web
```

The first time takes a few minutes. When the Terminal says `Watching for changes`, open <http://localhost:8000> in your browser. You see a counter. Press **Add** and the number grows.

Leave this command running. To stop it, press Ctrl+C.

## 4. Change a text

Open the folder `my-list` in your editor, then the file `src/lib.rs`. Find this line:

```rust,ignore
    screen("Counter").content((
```

Write `My list` in place of `Counter`, and save. The title changes in the browser after about a second, and the number stays.

Here is how to read this file.

| Code | Meaning |
|---|---|
| `use natif::*;` | Use everything natif gives |
| `fn app() -> impl View { ... }` | A **function** named `app`. It gives a view, which is something to show |
| `let count = state(0);` | Give the name `count` to a value that can change. It starts at 0 |
| `screen("My list").content((...))` | A page with its title and its content. The inner parentheses hold several views |
| `move || ...` | A small function without a name. Here, it runs again each time the value it reads changes |
| `natif::main!(app);` | Start the app with the function `app` |

If you make a mistake, the Terminal shows the file, the line and what is wrong. The app stays as it was until you fix it and save.

## 5. Show a list

Replace everything in `src/lib.rs` with this, and save.

```rust
use natif::*;

#[derive(Clone, PartialEq)]
struct Item {
    id: u32,
    name: String,
}

fn line(item: Item) -> impl View {
    text(item.name).py(3)
}

fn app() -> impl View {
    let items = state(vec![
        Item {
            id: 1,
            name: "Bread".into(),
        },
        Item {
            id: 2,
            name: "Milk".into(),
        },
    ]);
    screen("My list").content(list(items, |item| item.id, line))
}

natif::main!(app);
```

- A `struct` groups values under one name. An `Item` has a number, `id`, and a text, `name`. `u32` is a whole number and `String` is a text.
- `#[derive(Clone, PartialEq)]` lets natif copy an item and compare two of them. It needs this to see what changed.
- `vec![...]` is a list of values. `.into()` turns a text written in the code into a `String`.
- `list` takes the items, what makes each one unique, and the function that draws one line.
- `.py(3)` adds space above and below. One step is 4 points.

## 6. Add an item with a form

Replace the file again.

```rust
use natif::*;

#[derive(Clone, PartialEq)]
struct Item {
    id: u32,
    name: String,
}

fn line(item: Item) -> impl View {
    text(item.name).py(3)
}

fn app() -> impl View {
    let items = state(Vec::<Item>::new());
    let name = state(String::new());
    let form = form();
    let add = move || {
        form.submit(move || {
            items.update(|items| {
                let last = items.iter().map(|item| item.id).max().unwrap_or(0);
                items.push(Item {
                    id: last + 1,
                    name: name.get(),
                });
            });
            name.set(String::new());
            form.reset();
        })
    };
    screen("My list").content((
        row((
            field(name)
                .placeholder("New item")
                .rules(form, [required("Write a name first")])
                .on_submit(add)
                .grow(),
            button("Add", add),
        ))
        .gap(2),
        list(items, |item| item.id, line).empty(|| text("Nothing to buy")),
    ))
}

natif::main!(app);
```

Press **Add** with an empty field: a message appears. Write a name and press **Add** or Enter: the item joins the list.

- `field(name)` writes what you type in `name`.
- `form.submit(...)` runs its function only if every rule is respected.
- `items.update(...)` changes the list. The new item gets the highest number plus one. `unwrap_or(0)` means: 0 if the list is empty.
- `row` puts views side by side, and `.grow()` gives the free space to the field.
- `.empty(...)` is shown when there is nothing in the list.

![The form and its message](images/first-app-form.webp)

## 7. Keep the list and open a page

For now, the list is lost when the app closes. To keep it, the app must be able to write an item as text and read it back. A package named `serde` does that. Stop the app with Ctrl+C, add the package, and start the app again.

```sh
cargo add serde --features derive
cargo run web
```

Replace the file with this last version.

```rust
use natif::*;
use serde::{Deserialize, Serialize};

#[derive(Clone, PartialEq, Serialize, Deserialize)]
struct Item {
    id: u32,
    name: String,
}

fn items() -> State<Vec<Item>> {
    saved("items", vec![])
}

fn line(item: Item) -> impl View {
    row((text(item.name).grow(), icon(Icon::Next).color(Muted)))
        .py(3)
        .opens(detail(item.id))
}

#[page("/items/{id}")]
fn detail(id: u32) -> impl View {
    let items = items();
    let name = move || {
        let items = items.get();
        let item = items.iter().find(|item| item.id == id);
        item.map_or("Removed".into(), |item| item.name.clone())
    };
    let remove = move || {
        items.update(|items| items.retain(|item| item.id != id));
        back();
    };
    screen("Item").content((text(name).title(), button("Remove", remove).danger()))
}

fn app() -> impl View {
    let items = items();
    let name = state(String::new());
    let form = form();
    let add = move || {
        form.submit(move || {
            items.update(|items| {
                let last = items.iter().map(|item| item.id).max().unwrap_or(0);
                items.push(Item {
                    id: last + 1,
                    name: name.get(),
                });
            });
            name.set(String::new());
            form.reset();
        })
    };
    screen("My list").content((
        row((
            field(name)
                .placeholder("New item")
                .rules(form, [required("Write a name first")])
                .on_submit(add)
                .grow(),
            button("Add", add),
        ))
        .gap(2),
        list(items, |item| item.id, line).empty(|| text("Nothing to buy")),
    ))
}

natif::main!(app);
```

Add two items and reload the page in the browser: they are still there. Press one to open its page, then press **Remove**.

- `saved("items", vec![])` works like `state`, but keeps the value on the device. Both pages use the same key, `items`, so they share the same list.
- `#[page("/items/{id}")]` gives the page an address. In the browser, it is `http://localhost:8000/items/1`.
- `.opens(...)` opens a page when the line is pressed. `back()` returns to the one before.
- `retain` keeps only the items that pass the test. Here, all except this one. `!=` means "different from".

![The page of an item](images/first-app-item.webp)

## 8. Write a test

A test uses the app for you, without a phone, and says if something broke. Add this at the end of `src/lib.rs`.

```rust
#[test]
fn adds_and_removes_an_item() {
    let app = natif::test::App::launch(app);
    app.tap("Add");
    app.expect("Write a name first");
    app.type_in("New item", "Bread");
    app.tap("Add");
    app.relaunch();
    app.tap("Bread");
    app.tap("Remove");
    app.expect("Nothing to buy");
}
```

Open a second Terminal window, go to the folder of the app with `cd`, and run:

```sh
cargo test
```

The answer must contain `test adds_and_removes_an_item ... ok`. Run it after each change.

## 9. See it on the phones

Stop the app in the browser with Ctrl+C.

**iPhone.** Install **Xcode** from the App Store and open it once. Run `cargo run doctor` again, and answer `y` to the tools listed under **iPhone**. Then:

```sh
cargo run ios
```

**Android.** Install [Homebrew](https://brew.sh), which installs tools on a Mac. Run `cargo run doctor` again, and answer `y` to the tools listed under **Android**. Then:

```sh
cargo run android
```

A phone opens on your screen with your app. Saved changes show there too.

> **Not tried:** the installation of Xcode, Homebrew and the Android tools, because our Mac already had them. The Rust parts that `doctor` adds were tried. On a real iPhone, you also need an Apple account in Xcode and `team` in `Cargo.toml`.

## 10. Change the icon

Make a square picture of 1024 by 1024 pixels, without transparent parts, in any drawing tool. Save it as a PNG, in place of `assets/icon.png`. The app restarts with it, and natif makes all the other sizes.

![The icon on the home screen](images/first-app-icon.webp)

## 11. Prepare the app for the stores

Open `Cargo.toml`. Under `[package.metadata.natif]`, change the name shown to users, and replace the example identifier with yours. An identifier is unique in the world and cannot change after the first release. People often use their website backwards.

```toml
name = "My list"
id = "com.yourname.mylist"
```

Increase `build` by one for each file you send to a store.

### Web

```sh
cargo run build web
```

The site is in `target/dist/my-list/web`. Send this folder to a host that serves it at the root of a domain, over HTTPS.

With Netlify, for example, add this line under `[package.metadata.natif]`:

```toml
publish_web = "npx netlify deploy --prod --dir $NATIF_SITE"
```

Then run this command. It builds the site, shows what will be sent, and waits for your yes.

```sh
cargo run publish web
```

> **Not tried:** `cargo run publish web`, because it needs an account at a host.

### Android

A store only accepts an app signed with your key. Create the key once, and **keep the file and its password safe**: you need them for every update.

```sh
$(brew --prefix openjdk@21)/bin/keytool -genkeypair -keystore ~/upload.jks -alias upload -keyalg RSA -keysize 2048 -validity 10000
```

It asks for a password twice, then a few questions about you. Only your name matters, and you can press Enter for the others. At the end, answer `yes`. Then give the key to natif, with your password in the second line, and build.

```sh
export NATIF_ANDROID_KEYSTORE=~/upload.jks
export NATIF_ANDROID_KEYSTORE_PASSWORD='your password'
export NATIF_ANDROID_KEY_ALIAS=upload
cargo run build android
```

The Terminal shows where the `.aab` file is. Then, in the [Play Console](https://play.google.com/console):

1. Create a developer account. It is paid once.
2. Create the app, and fill in the pages that Google asks for.
3. Under **Testing**, **Internal testing**, create a release and send the `.aab` file.
4. Invite yourself as a tester, and try the app on a phone.
5. When it works, send it to production. If your account is personal and new, [Google first asks for a closed test](https://support.google.com/googleplay/android-developer/answer/14151465) with at least 12 people during 14 days in a row.

> **Not tried:** everything in the Play Console, because it needs a Google developer account. The key and the signed file were made for real, and the signed app was opened in an emulator.

### iPhone

1. Join the [Apple Developer Program](https://developer.apple.com/programs/). It is paid each year.
2. On the [developer site](https://developer.apple.com/account/resources), create the identifier of your app. In Xcode, under Settings, Accounts, Manage Certificates, add an **Apple Distribution** certificate. Back on the site, create an **App Store** profile with both, and download it.
3. Your **Team ID** is on the same site, under Membership. Add it under `[package.metadata.natif]`, as in `team = "ABCDE12345"`.
4. In [App Store Connect](https://appstoreconnect.apple.com), create the app with the same identifier.
5. Build the file, with the path of your profile.

```sh
export NATIF_IOS_PROFILE=~/Downloads/my-list.mobileprovision
cargo run build ios
```

6. Install **Transporter** from the App Store, and send the `.ipa` file with it.
7. The app appears in TestFlight. Try it on your iPhone, then submit it to the App Store.

> **Not tried:** all of these steps, because they need a paid Apple account. We only built the app without a signature, with `cargo run build ios --unsigned`.

## What next

- Change the colors with `.theme(Theme::accent(...))` on what `app()` returns.
- Read the page of each component to know its settings.
- Look at the complete app in [examples/recipes](../../examples/recipes).
