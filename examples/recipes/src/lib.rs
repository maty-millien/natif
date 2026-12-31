mod api;
mod new_recipe;
mod profile;
mod recipes;
mod shopping;

use natif::*;

fn app() -> impl View {
    before_request(api::add_token);
    sections([
        section("Recipes", Icon::Book, recipes::recipes()),
        section("Favorites", Icon::Heart, recipes::favorites()),
        section("Shopping", Icon::Cart, shopping::shopping()),
        section("Profile", Icon::Person, profile::profile()),
    ])
    .theme(Theme::accent(Color::hex(0xC2410C).dark(0xFB923C)))
}

natif::main!(app);

#[cfg(test)]
mod tests;
