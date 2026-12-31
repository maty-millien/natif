use std::collections::BTreeSet;

use natif::*;

use crate::api::{self, Recipe};
use crate::new_recipe::new_recipe;
use crate::shopping;

const VIDEO: &str = "https://interactive-examples.mdn.mozilla.net/media/cc0-videos/flower.mp4";
const BLACK: Color = Color::hex(0x000000);
const CARD: Style = style().p(4).rounded(Lg).bg(Surface);

fn favorite_recipes() -> State<Vec<Recipe>> {
    saved("favorites", vec![])
}

fn planned(id: u64) -> State<String> {
    saved(&format!("planned-{id}"), String::new())
}

fn total_minutes(recipe: &Recipe) -> u32 {
    recipe.prep_time_minutes + recipe.cook_time_minutes
}

fn recipe_row(recipe: Recipe) -> impl View {
    let minutes = total_minutes(&recipe);
    let planned = planned(recipe.id);
    let is_planned =
        move || (!planned.get().is_empty()).then(|| text(planned).small().color(Accent));
    row((
        image(recipe.image).size(16).rounded(Md),
        col((
            text(recipe.name).semibold().max_lines(2),
            text(format!("{} · {minutes} min", recipe.cuisine))
                .small()
                .color(Muted),
            is_planned,
        ))
        .gap(1)
        .grow(),
        icon(Icon::Next).size(5).color(Muted),
    ))
    .gap(3)
    .opens(detail(recipe.id))
}

#[derive(Clone, Copy)]
struct Filters {
    cuisine: State<String>,
    difficulty: State<String>,
    minutes: State<f64>,
}

const MAX_MINUTES: f64 = 120.0;

impl Filters {
    fn accept(self, recipe: &Recipe) -> bool {
        let matches = |filter: State<String>, value: &str| {
            let filter = filter.get();
            filter.is_empty() || filter == value
        };
        matches(self.cuisine, &recipe.cuisine)
            && matches(self.difficulty, &recipe.difficulty)
            && f64::from(total_minutes(recipe)) <= self.minutes.get()
    }

    fn panel(self, recipes: Query<api::Recipes>) -> impl View {
        let options = |value: fn(&Recipe) -> &String| {
            let recipes = match recipes.state() {
                Ready(all) => all.recipes,
                _ => vec![],
            };
            let values: BTreeSet<String> = recipes.iter().map(value).cloned().collect();
            let all = (String::new(), "All".to_string());
            std::iter::once(all).chain(values.into_iter().map(|value| (value.clone(), value)))
        };
        let clear = move || {
            self.cuisine.set(String::new());
            self.difficulty.set(String::new());
            self.minutes.set(MAX_MINUTES);
        };
        screen("Filters").content((
            text("Cuisine").semibold(),
            select(self.cuisine, options(|recipe| &recipe.cuisine)).label("Cuisine"),
            text("Difficulty").semibold(),
            select(self.difficulty, options(|recipe| &recipe.difficulty)).label("Difficulty"),
            text(move || format!("Ready in {} min or less", self.minutes.get())).semibold(),
            slider(self.minutes, 10.0..=MAX_MINUTES)
                .step(5.0)
                .label("Maximum time"),
            button("Show the recipes", close_panel),
            button("Clear", clear).plain(),
        ))
    }
}

#[page("/recipes")]
pub fn recipes() -> impl View {
    let search = state(String::new());
    let filters = Filters {
        cuisine: state(String::new()),
        difficulty: state(String::new()),
        minutes: state(MAX_MINUTES),
    };
    let matching = move |mut all: api::Recipes| {
        let search = search.get().to_lowercase();
        all.recipes.retain(|recipe| {
            let words = format!("{} {}", recipe.name, recipe.cuisine).to_lowercase();
            words.contains(&search) && filters.accept(recipe)
        });
        all.recipes
    };
    let recipes = query(api::recipes()).keep_offline();
    screen("Recipes")
        .search("Name or cuisine", search)
        .action(Icon::Add, "New recipe", || panel(new_recipe))
        .action(Icon::Custom("filter"), "Filters", move || {
            panel(|| filters.panel(recipes))
        })
        .content(recipes.list(matching, |recipe| recipe.id, recipe_row))
}

#[page("/favorites")]
pub fn favorites() -> impl View {
    screen("Favorites").content(list(favorite_recipes(), |recipe| recipe.id, recipe_row))
}

#[page("/recipes/{id}")]
fn detail(id: u64) -> impl View {
    screen("Recipe").content(query(api::recipe(id)).keep_offline().show(recipe_page))
}

fn plan(id: u64) -> impl View {
    let favorites = favorite_recipes();
    move || {
        let is_favorite = favorites.get().iter().any(|recipe| recipe.id == id);
        is_favorite.then(|| date(planned(id)).placeholder("Plan a day"))
    }
}

fn heart(recipe: Recipe) -> impl View {
    let favorites = favorite_recipes();
    let id = recipe.id;
    let is_favorite = move || favorites.get().iter().any(|recipe| recipe.id == id);
    let title = move || match is_favorite() {
        true => "Remove from favorites",
        false => "Add to favorites",
    };
    let heart = move || match is_favorite() {
        true => Icon::HeartFilled,
        false => Icon::Heart,
    };
    let change = move || {
        if is_favorite() {
            favorites.update(|all| all.retain(|recipe| recipe.id != id));
            planned(id).set(String::new());
        } else {
            favorites.update(|all| all.push(recipe.clone()));
        }
    };
    icon(heart)
        .size(8)
        .color(Color::hex(0xFFFFFF))
        .label(title)
        .on_tap(change)
        .animate(250)
        .when(is_favorite, style().scale(1.25).rotate(-12.0))
}

fn ingredients(names: Vec<String>) -> impl View {
    let added = state(false);
    let lines: Vec<_> = names.iter().cloned().map(text).collect();
    let title = move || match added.get() {
        true => "Added to the shopping list",
        false => "Add to the shopping list",
    };
    let add = move || {
        names.iter().for_each(|name| shopping::add(name));
        added.set(true);
    };
    (
        text("Ingredients").large().semibold(),
        col(lines).gap(2).style(CARD),
        button(title, add).plain().enabled(move || !added.get()),
    )
}

fn video() -> impl View {
    let watched = state(false);
    let title = move || match watched.get() {
        true => "Sample video, watched",
        false => "Sample video",
    };
    (
        text(title).large().semibold(),
        native("Video", VIDEO)
            .h(56)
            .label("Sample video")
            .on_event(move |_| watched.set(true)),
    )
}

fn cover(recipe: Recipe) -> impl View {
    let badge = row((
        icon(Icon::StarFilled).size(4),
        text(recipe.rating.to_string()).semibold(),
    ))
    .gap(1)
    .px(3)
    .py(1)
    .rounded_full()
    .bg(Background);
    let title = text(recipe.name.clone())
        .family("Young Serif")
        .text_size(24.0)
        .color(Color::hex(0xFFFFFF))
        .grow();
    let banner = row((title, heart(recipe.clone())))
        .gap(3)
        .p(4)
        .pt(20)
        .rounded(Lg)
        .gradient(Direction::Down, BLACK.alpha(0), BLACK.alpha(90));
    layers((
        image(recipe.image).h(72).rounded(Lg),
        row(badge).p(3).place(Place::TopEnd),
        col(banner).justify(Justify::End),
    ))
}

fn recipe_page(recipe: Recipe) -> impl View {
    let tag = |tag: &String| {
        text(tag.clone())
            .small()
            .px(3)
            .py(1)
            .rounded_full()
            .bg(Surface)
    };
    let tags: Vec<_> = recipe.tags.iter().map(tag).collect();
    let fact = |name: &'static str, value: String| {
        col((text(value).semibold(), text(name).small().color(Muted)))
            .gap(1)
            .style(CARD)
    };
    let step = |(index, step): (usize, &String)| {
        let number = text((index + 1).to_string()).bold().color(Accent);
        row((number, text(step.clone()).grow()))
            .gap(3)
            .align(Align::Start)
    };
    let steps: Vec<_> = recipe.instructions.iter().enumerate().map(step).collect();

    col((
        cover(recipe.clone()),
        row(tags).gap(2).scrolls(),
        grid(
            2,
            (
                fact("Preparation", format!("{} min", recipe.prep_time_minutes)),
                fact("Cooking", format!("{} min", recipe.cook_time_minutes)),
                fact("Servings", recipe.servings.to_string()),
                fact("Difficulty", recipe.difficulty),
            ),
        )
        .gap(3)
        .md(style().columns(4)),
        plan(recipe.id),
        ingredients(recipe.ingredients),
        text("Steps").large().semibold(),
        col(steps).gap(3),
        video(),
    ))
    .gap(4)
    .animate(300)
    .enter(style().opacity(0.0).offset(0.0, 16.0))
}
