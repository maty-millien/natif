# Timers and long work

```rust
use natif::*;

fn total(prices: Vec<f64>) -> f64 {
    prices.iter().sum()
}

fn calculate() -> impl View {
    let result = state(0.0);
    let start = move || {
        spawn(async move {
            sleep(500).await;
            result.set(background(total, vec![2.5, 4.0]).await);
        });
    };
    (
        button("Calculate", start),
        text(move || result.get().to_string()),
    )
}
```

| Need | Code |
|---|---|
| Run async code | `spawn(async move { ... })` |
| Run a long calculation without freezing the page | `background(function, input).await`, inside `spawn` |
| Wait | `sleep(500).await`, inside `spawn` |
| Run once later, or repeat | `after(500, \|\| ...)`, `every(1000, \|\| ...)` |
| React to a change | `effect(move \|\| ...)` runs now, then each time a value it reads with `get` changes |
| Run code when the page is shown or hidden | `on_page_shown(\|\| ...)` and `on_page_hidden(\|\| ...)`, inside the page |
| Know if the app is in the background | `app_state()`, or `on_app_state(\|state\| ...)` to run code at each change |

- Times are in milliseconds.
- Everything stops when its page or view closes. A calculation already started finishes, but its result is dropped.
- `background` takes a function, or a closure that uses no outside value. Its input and result need `Serialize` and `Deserialize`.
- All sections open at launch, and a page stays open while another one is above it.
- A page is hidden when another page or section covers it, when the app goes to the background, and when it closes. A panel does not hide it.
