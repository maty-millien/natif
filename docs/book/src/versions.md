# Versions

> This page is a proposal. The owner of natif has not approved it yet, and version 1.0 does not exist. Until then, the part "Before 1.0" applies.

What changed in each version, and what an app must change, is in the [list of changes](https://github.com/maty-millien/natif/blob/main/docs/CHANGELOG.md).

## Before 1.0

A version is written `0.2.1`.

- When the **last** number grows, your app still builds and works. Only faults are fixed, and new things can be added.
- When the **middle** number grows, something can break. The list of changes says what, with the code before and after.

## From 1.0 on

A version is written `1.4.2`.

| Number that grows | What it means for your app |
|---|---|
| **Last**, `1.4.2` to `1.4.3` | Faults are fixed. Nothing to change |
| **Middle**, `1.4` to `1.5` | New things are added. Nothing to change |
| **First**, `1` to `2` | Something can break. The list of changes says what, with the code before and after |

Cargo follows the same rule: `cargo update` never goes from `1` to `2` by itself.

## What the promise covers

- **The code you write**: everything you can use with `use natif::*`, `natif::test`, and the macros `main!`, `texts!`, `env_value!` and `#[page]`.
- **The settings**: everything under `[package.metadata.natif]`, and the names of the files and folders that natif reads, such as `assets/images` and `texts`.
- **The native code you write**: the form of the start files, of the components and of their events.
- **The commands**: `cargo run` with its words and options, and the variables that start with `NATIF_`.
- **The data on the devices**: after an update, an app still reads its saved values, its secrets, its files and its offline copies.

## What it does not cover

- **The crates used inside**, such as `natif-core` or `natif-ios`. Only add `natif` to your app.
- **What is marked as hidden** in the documentation of the code.
- **The exact look**. Each system draws its own components, and changes them too.
- **The exact words** of the messages, in the app, in the terminal and in the errors of the compiler.
- **Tools for development only**: live changes, and the files in `target`, except those of `target/dist`.
- **The versions of the tools needed to build**. Apple and Google ask for newer ones each year, so a middle version can ask for a newer Rust, Xcode or Android tools.
- **New cases**. A middle version can add an icon, a word to translate or a kind of error. In a `match`, end with `_`.

A security fault can force a change that breaks an app in a small version. The list of changes then says it first.

## How something is retired

1. A middle version brings the new way, and marks the old one as retired. Your app still builds, and the compiler shows a warning with what to write instead.
2. The old way works until the next first number, and for 6 months at least.
3. The next first number removes it.

## Supported systems

| System | From |
|---|---|
| **iPhone** | iOS 26 |
| **Android** | Android 10, on 64-bit phones |
| **Web** | The features that Chrome, Edge, Firefox and Safari have all had for 30 months |
| **Computer used to build** | A Mac with an Apple chip, and the latest stable Rust |

- Dropping an old system needs a middle version, and is announced in the list of changes one version before.
- Fixes go to the latest version only. After a new first number, the former one still receives security fixes for 6 months.
