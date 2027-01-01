use std::collections::HashMap;
use std::fs;
use std::path::Path;
use std::process::Command;

use serde_json::Value;

const PROGRAMS: [(&str, &str, &str); 22] = [
    (
        "not_a_view",
        "fn app() -> impl View { screen(\"A\").content(\"hello\") }",
        "write `text(\"Hello\")`",
    ),
    (
        "part_not_a_view",
        "fn app() -> impl View { col((text(\"a\"), 3)) }",
        "each part must be a view",
    ),
    (
        "too_many_parts",
        "fn app() -> impl View { col(((), (), (), (), (), (), (), (), (), (), (), (), (), (), (), (), (), (), (), (), (), (), (), (), ())) }",
        "put groups inside the group",
    ),
    (
        "function_without_view",
        "fn app() -> impl View { col(move || 3) }",
        "A function in a page must return a view too",
    ),
    (
        "number_in_text",
        "fn app() -> impl View { text(3) }",
        "this needs `String`",
    ),
    (
        "state_number_in_text",
        "fn app() -> impl View { let count = state(0); text(count) }",
        "text(move || count.get().to_string())",
    ),
    (
        "function_gives_number",
        "fn app() -> impl View { let count = state(0); text(move || count.get()) }",
        "this function must return `String`",
    ),
    (
        "condition_is_not_bool",
        "fn app() -> impl View { text(\"a\").when(1, style().bold()) }",
        "this needs `bool`",
    ),
    (
        "gap_on_text",
        "fn app() -> impl View { text(\"a\").gap(2) }",
        "only `row`, `col` and `grid` have a space between their views",
    ),
    (
        "wrap_on_col",
        "fn app() -> impl View { col(text(\"a\")).wrap() }",
        "only a `row` can continue on the next line",
    ),
    (
        "enabled_on_text",
        "fn app() -> impl View { text(\"a\").enabled(false) }",
        "this view cannot be turned off",
    ),
    (
        "placeholder_on_button",
        "fn app() -> impl View { button(\"a\", || {}).placeholder(\"b\") }",
        "this view has no placeholder",
    ),
    (
        "saved_without_derive",
        "struct Note; fn app() -> impl View { let _ = saved(\"a\", Note); text(\"a\") }",
        "derive(Clone, PartialEq, Serialize, Deserialize)",
    ),
    (
        "refreshes_a_call",
        "fn app() -> impl View { screen(\"A\").refreshes(get::<String>(\"a\")) }",
        "give what `query(...)`",
    ),
    (
        "page_without_slash",
        "#[page(\"home\")] fn app() -> impl View { text(\"a\") }",
        "the address must start with /: \"/home\"",
    ),
    (
        "page_without_address",
        "#[page] fn app() -> impl View { text(\"a\") }",
        "a page needs an address",
    ),
    (
        "page_address_misses_argument",
        "#[page(\"/notes\")] fn app(id: u32) -> impl View { text(\"a\") }",
        "add /{id} or ?id={id}",
    ),
    (
        "page_misses_argument",
        "#[page(\"/notes/{id}\")] fn app() -> impl View { text(\"a\") }",
        "{id} needs an argument of the function",
    ),
    (
        "page_order",
        "#[page(\"/{id}/{tab}\")] fn app(tab: String, id: u32) -> impl View { text(\"a\") }",
        "in the order of the address: id, tab",
    ),
    (
        "page_with_reference",
        "#[page(\"/{id}\")] fn app(id: &str) -> impl View { text(\"a\") }",
        "use String instead of &str",
    ),
    (
        "page_with_own_type",
        "struct Id; #[page(\"/{id}\")] fn app(id: Id) -> impl View { text(\"a\") }",
        "derive `Clone` for it, and write `Display` and `FromStr`",
    ),
    (
        "main_with_parentheses",
        "fn app() -> impl View { text(\"a\") } natif::main!(app());",
        "write natif::main!(app), without the parentheses",
    ),
];

fn texts(message: &Value) -> String {
    let own = message["message"].as_str().unwrap_or_default();
    let spans = message["spans"].as_array().into_iter().flatten();
    let labels = spans.filter_map(|span| span["label"].as_str());
    let children = message["children"].as_array().into_iter().flatten();
    let parts = [own].into_iter().chain(labels).map(String::from);
    parts
        .chain(children.map(texts))
        .collect::<Vec<_>>()
        .join("\n")
}

#[test]
fn a_mistake_is_explained() {
    let natif = Path::new(env!("CARGO_MANIFEST_DIR"));
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join("errors");
    let programs = folder.join("src/bin");
    fs::create_dir_all(&programs).unwrap();
    let settings = format!(
        "[package]\nname = \"errors\"\nedition = \"2024\"\n\n[dependencies]\nnatif = {{ path = {natif:?} }}\n\n[workspace]\n"
    );
    fs::write(folder.join("Cargo.toml"), settings).unwrap();
    fs::copy(natif.join("../../Cargo.lock"), folder.join("Cargo.lock")).unwrap();
    for (name, code, _) in PROGRAMS {
        let end = if code.contains("main!") {
            ""
        } else {
            "fn main() {}"
        };
        let code = format!("#![allow(unused)]\nuse natif::*;\n{code}\n{end}\n");
        fs::write(programs.join(name).with_extension("rs"), code).unwrap();
    }

    let output = Command::new(env!("CARGO"))
        .args(["check", "--bins", "--keep-going", "--message-format=json"])
        .env("CARGO_TARGET_DIR", folder.join("target"))
        .env_remove("RUSTFLAGS")
        .env_remove("CARGO_ENCODED_RUSTFLAGS")
        .env_remove("RUSTC_WORKSPACE_WRAPPER")
        .current_dir(&folder)
        .output()
        .unwrap();
    let mut messages = HashMap::<String, String>::new();
    for line in String::from_utf8_lossy(&output.stdout).lines() {
        let line: Value = serde_json::from_str(line).unwrap();
        if let Some(name) = line["target"]["name"].as_str() {
            *messages.entry(name.into()).or_default() += &texts(&line["message"]);
        }
    }
    let wrong = PROGRAMS.iter().filter(|(name, _, expected)| {
        let message = messages.get(*name);
        !message.is_some_and(|message| message.contains(expected))
    });
    let wrong = wrong.map(|(name, _, expected)| {
        let message = messages.get(*name).map_or("no message", |message| message);
        format!("{name} does not say {expected:?}:\n{message}\n")
    });
    let wrong: Vec<_> = wrong.collect();
    let errors = String::from_utf8_lossy(&output.stderr);
    assert!(wrong.is_empty(), "{}\n{errors}", wrong.join("\n"));
}
