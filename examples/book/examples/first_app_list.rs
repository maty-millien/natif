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
