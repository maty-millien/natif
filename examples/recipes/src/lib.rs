use kit::*;

fn app() -> impl View {
    let count = state(10_000);

    screen(
        "Recipes",
        (
            text(move || format!("{} recipes", count.get())),
            button("Add", move || count.update(|n| *n += 1)),
            list(move || count.get(), |i| format!("Recipe {}", i + 1)),
        ),
    )
}

kit::main!(app);
