use natif::*;
use serde::Deserialize;

#[derive(Clone, PartialEq, Deserialize)]
struct Recipe {
    name: String,
}

fn recipe(id: u64) -> Call<Recipe> {
    get(format!("https://dummyjson.com/recipes/{id}"))
}

#[page("/meals/{id}")]
fn meal(id: u64) -> impl View {
    let recipe = query(recipe(id)).keep_offline();
    screen("Meal")
        .refreshes(recipe)
        .content(recipe.show(|recipe| text(recipe.name).title()))
}
