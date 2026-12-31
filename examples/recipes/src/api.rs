use natif::*;
use serde::{Deserialize, Serialize};

const API: &str = "https://dummyjson.com";

#[derive(Clone, PartialEq, Deserialize)]
pub struct Recipes {
    pub recipes: Vec<Recipe>,
}

#[derive(Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Recipe {
    pub id: u64,
    pub name: String,
    pub image: String,
    pub cuisine: String,
    pub difficulty: String,
    pub prep_time_minutes: u32,
    pub cook_time_minutes: u32,
    pub servings: u32,
    pub rating: f32,
    pub ingredients: Vec<String>,
    pub instructions: Vec<String>,
    #[serde(default)]
    pub tags: Vec<String>,
}

#[derive(Clone, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Session {
    pub access_token: String,
}

#[derive(Clone, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct User {
    pub first_name: String,
    pub last_name: String,
    pub email: String,
    pub image: String,
}

pub fn recipes() -> Call<Recipes> {
    get(format!("{API}/recipes?limit=0"))
}

pub fn recipe(id: u64) -> Call<Recipe> {
    get(format!("{API}/recipes/{id}"))
}

#[derive(Clone, PartialEq, Deserialize)]
pub struct Added {
    pub id: u64,
}

pub fn add_recipe(name: String, minutes: f64, photo: Option<Photo>) -> Call<Added> {
    let call = post(format!("{API}/recipes/add"))
        .json(&json!({ "name": name, "cookTimeMinutes": minutes }));
    match photo {
        Some(photo) => call.file("photo", photo),
        None => call,
    }
}

pub fn login(username: String, password: String) -> Call<Session> {
    post(format!("{API}/auth/login")).json(&json!({ "username": username, "password": password }))
}

pub fn me() -> Call<User> {
    get(format!("{API}/auth/me"))
}

pub fn token() -> State<Option<String>> {
    secret("token")
}

pub fn add_token(request: &mut Request) {
    if let Some(token) = token().get()
        && request.url.starts_with(&format!("{API}/auth/me"))
    {
        let value = format!("Bearer {token}");
        request.headers.push(("Authorization".into(), value));
    }
}
