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
