use kit::*;

fn app() -> impl View {
    let count = state(10_000);

    screen(
        "Recettes",
        (
            text(move || format!("{} recettes", count.get())),
            button("Ajouter", move || count.update(|n| *n += 1)),
            list(move || count.get(), |i| format!("Recette {}", i + 1)),
        ),
    )
}

kit::main!(app);
