use natif::json;
use natif::test::App;

use super::app;

fn pasta_json() -> impl serde::Serialize {
    json!({
        "id": 7, "name": "Pasta", "image": "", "cuisine": "Italian", "difficulty": "Easy",
        "prepTimeMinutes": 5, "cookTimeMinutes": 10, "servings": 2, "rating": 4.5,
        "tags": ["Pasta dish"], "ingredients": ["Flour", "Eggs"], "instructions": ["Mix", "Cook"],
    })
}

#[test]
fn a_recipe_goes_to_the_favorites_and_the_shopping_list() {
    let app = App::launch(app);
    app.answer("/recipes?", 200, json!({ "recipes": [pasta_json()] }));
    app.tap("Filters");
    app.choose("Difficulty", "Easy");
    app.choose("Cuisine", "Italian");
    app.slide("Maximum time", 10.0);
    app.expect("Ready in 10 min or less");
    app.slide("Maximum time", 15.0);
    app.tap("Show the recipes");
    app.type_in("Name or cuisine", "soup");
    app.expect_none("Pasta");
    app.type_in("Name or cuisine", "ital");
    app.tap("Pasta");
    app.answer("/recipes/7", 200, pasta_json());
    app.tap("Add to favorites");
    app.expect("Remove from favorites");
    app.type_in("Plan a day", "2027-01-15");
    app.type_in("Video", "ended");
    app.expect("Sample video, watched");
    app.tap("Add to the shopping list");

    app.relaunch();
    app.select("Favorites");
    app.expect("Pasta");
    app.expect("2027-01-15");
    app.select("Shopping");
    app.type_in("Add an item", "Milk");
    app.tap("Add");
    app.tap("Flour");
    app.tap("Delete checked items");
    app.tap("Delete");
    app.expect_none("Flour");
    app.tap("Delete Eggs");
    app.expect_none("Eggs");
    app.expect("Milk");
}

#[test]
fn login_keeps_the_session_until_logout() {
    let app = App::launch(app);
    app.select("Profile");
    app.type_in("Username", "emilys");
    app.type_in("Password", "wrong");
    app.tap("Log in");
    app.answer("/auth/login", 400, ());
    app.expect("Wrong username or password.");
    app.tap("Log in");
    app.answer("/auth/login", 200, json!({ "accessToken": "abc" }));

    app.relaunch();
    app.select("Profile");
    let user = json!({ "firstName": "Emily", "lastName": "Johnson", "email": "", "image": "" });
    let request = app.answer("/auth/me", 200, user);
    assert_eq!(
        request.headers,
        [("Authorization".into(), "Bearer abc".into())]
    );
    app.expect("Emily Johnson");
    app.tap("Log out");
    app.tap("Log out");
    app.expect("Username");
}

#[test]
fn a_recipe_is_sent_with_its_photo() {
    let app = App::launch(app);
    app.tap("New recipe");
    app.tap("Take a photo");
    app.reply(Err("denied"));
    app.expect("You refused the permission.");
    app.tap("OK");
    app.tap("Choose a photo");
    app.reply(Ok("photo.jpg"));
    app.type_in("Name of the recipe", "Soup");
    app.slide("Time", 20.0);
    app.tap("Send");
    let request = app.answer("/recipes/add", 201, json!({ "id": 51 }));
    let [photo] = &request.files[..] else {
        panic!("one photo is expected");
    };
    assert_eq!((&*photo.field, &*photo.address), ("photo", "photo.jpg"));
    app.expect("The server gave it number 51.");
}
