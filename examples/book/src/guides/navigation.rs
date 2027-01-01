use natif::*;

#[page("/recipes/{id}")]
fn recipe(id: u64) -> impl View {
    screen(format!("Recipe {id}")).content(button("Next one", move || go(recipe(id + 1))))
}

#[page("/recipes")]
fn recipes() -> impl View {
    screen("Recipes").content(text("Pasta").opens(recipe(3)))
}

fn app() -> impl View {
    sections([
        section("Recipes", Icon::Book, recipes()),
        section("Third one", Icon::Star, recipe(3)),
    ])
}
