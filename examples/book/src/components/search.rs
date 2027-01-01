use natif::*;

#[page("/search")]
fn example() -> impl View {
    let names = ["Apple", "Apricot", "Banana", "Cherry", "Lemon"];
    let wanted = state(String::new());
    let found = move || {
        let wanted = wanted.get().to_lowercase();
        let names = names.into_iter();
        names
            .filter(|name| name.to_lowercase().contains(&wanted))
            .collect::<Vec<_>>()
    };
    screen("Search")
        .search("Fruit", wanted)
        .content(list(found, |name| *name, text))
}
