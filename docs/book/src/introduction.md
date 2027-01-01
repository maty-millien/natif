# natif

natif lets you write an app once in Rust, and run it on iPhone, Android and the web, with the real components of each system.

```rust
{{#include ../../../examples/book/src/guides/counter.rs}}
```

`natif::main!(app);`, at the end of `src/lib.rs`, starts the app. A screen function runs once. After that, only what reads a changed value is updated. Write `move ||` in front of anything that must follow a value.

## Where to go

- **You never wrote Rust**: follow [Your first app](first-app.md), from an empty Mac to the store.
- **You want to try it now**: the [README](https://github.com/maty-millien/natif#start) creates an app in three commands.
- **You look for a component**: open [Components](components.md).
- **You want to read a complete app**: see [recipes](https://github.com/maty-millien/natif/tree/main/examples/recipes), in the repository.

All the examples of this book are in [examples/book](https://github.com/maty-millien/natif/tree/main/examples/book), and are checked at each change of natif.
