use natif::*;

const API: &str = env_value!("API_URL");

#[test]
fn values_come_from_the_env_file() {
    assert_eq!(API, "https://api.example.com/?a=b");
    assert_eq!(env_value!("QUOTED"), "two words");
    assert_eq!(env_value!("EMPTY"), "");
    assert_eq!(variant(), None);
}

fn missing() -> &'static str {
    env_value!("API_KEY")
}

#[test]
#[should_panic(expected = "API_KEY is missing: add API_KEY=... to .env")]
fn a_missing_value_is_reported() {
    missing();
}
