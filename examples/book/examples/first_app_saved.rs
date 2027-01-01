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
