use natif::*;
use serde::{Deserialize, Serialize};

#[derive(Clone, PartialEq, Serialize, Deserialize)]
struct Item {
    id: u64,
    name: String,
    done: bool,
}

fn items() -> State<Vec<Item>> {
    saved("shopping", vec![])
}

pub fn add(name: &str) {
    let name = name.trim().to_string();
    if !name.is_empty() {
        items().update(|items| {
            let id = items.iter().map(|item| item.id).max().unwrap_or(0) + 1;
            items.push(Item {
                id,
                name,
                done: false,
            });
        });
    }
}

fn item_row(Item { id, name, done }: Item) -> impl View {
    let check = move || {
        items().update(|items| {
            items
                .iter_mut()
                .filter(|item| item.id == id)
                .for_each(|item| item.done = !item.done)
        })
    };
    let delete = move || items().update(|items| items.retain(|item| item.id != id));
    let delete_label = format!("Delete {name}");
    let (symbol, color) = match done {
        true => (Icon::Check, Accent),
        false => (Icon::Add, Muted),
    };
    row((
        row((
            icon(symbol).color(color),
            text(name).grow().when(done, style().color(Muted)),
        ))
        .gap(3)
        .grow()
        .on_tap(check),
        icon(Icon::Delete)
            .color(Danger)
            .label(delete_label)
            .on_tap(delete),
    ))
    .gap(3)
}

#[page("/shopping")]
pub fn shopping() -> impl View {
    let name = state(String::new());
    let add = move || {
        add(&name.get());
        name.set(String::new());
    };
    let clear = || {
        confirm(
            "Delete the checked items?",
            "",
            "Delete",
            Role::Danger,
            || items().update(|items| items.retain(|item| !item.done)),
        )
    };
    screen("Shopping")
        .action(Icon::Delete, "Delete checked items", clear)
        .content((
            row((
                field(name).placeholder("Add an item").on_submit(add).grow(),
                button("Add", add).enabled(move || !name.get().trim().is_empty()),
            ))
            .gap(2),
            list(items(), |item| item.id, item_row).empty(|| {
                text("Your list is empty. Add an item above, or from a recipe.").color(Muted)
            }),
        ))
}
