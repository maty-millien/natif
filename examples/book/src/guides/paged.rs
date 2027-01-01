use natif::*;
use serde::Deserialize;

#[derive(Clone, PartialEq, Deserialize)]
struct Notes {
    items: Vec<String>,
    next: Option<String>,
}

fn load(after: Option<String>) -> Call<Notes> {
    get(format!(
        "https://example.com/notes?after={}",
        after.unwrap_or_default()
    ))
}

#[page("/notes")]
fn notes() -> impl View {
    let notes = pages(load, |notes: &Notes| notes.next.clone());
    screen("Notes").content(notes.list(|notes| notes.items, String::clone, text))
}
