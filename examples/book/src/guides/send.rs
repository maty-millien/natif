use natif::*;
use serde::{Deserialize, Serialize};

#[derive(Serialize)]
struct New {
    name: String,
}

#[derive(Clone, PartialEq, Deserialize)]
struct Added {
    id: u64,
}

fn add(name: String) -> Call<Added> {
    post("https://dummyjson.com/recipes/add").json(&New { name })
}

#[page("/add")]
fn add_recipe() -> impl View {
    let name = state(String::new());
    let sender = send(move || add(name.get()))
        .then(|added| toast(format!("Saved with number {}", added.id)))
        .failed(|error| alert("Not saved", error.to_string()));
    screen("New recipe").content((
        field(name).placeholder("Name"),
        button("Send", move || sender.start()).enabled(move || !sender.sending()),
    ))
}
