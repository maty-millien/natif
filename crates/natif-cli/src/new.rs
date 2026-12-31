use std::fs;
use std::path::Path;

use crate::template::{fill, quoted};
use crate::{Result, icons};

pub const EXAMPLE_ID: &str = "com.example.";

pub fn create(name: &str, git: Option<&str>) -> Result {
    let valid = name.starts_with(|first: char| first.is_ascii_lowercase())
        && name
            .chars()
            .all(|letter| letter.is_ascii_lowercase() || letter.is_ascii_digit() || letter == '-');
    if !valid || ["app", "natif", "test"].contains(&name) {
        return Err(format!(
            "{name} cannot be used: choose lowercase letters, digits and hyphens, like my-notes"
        )
        .into());
    }
    let natif = match git {
        Some(url) => format!("{{ git = {} }}", quoted(url)),
        None => {
            let source = env!("CARGO_MANIFEST_DIR");
            if source.contains("/git/checkouts/") {
                format!(
                    "{{ git = {}, tag = {} }}",
                    quoted(env!("CARGO_PKG_REPOSITORY")),
                    quoted(concat!("v", env!("CARGO_PKG_VERSION")))
                )
            } else {
                let folder = Path::new(source).with_file_name("natif");
                if !folder.is_dir() {
                    return Err(format!(
                        "natif is no longer in {}, use --git <url>",
                        folder.display()
                    )
                    .into());
                }
                format!("{{ path = {} }}", quoted(&folder.to_string_lossy()))
            }
        }
    };
    let folder = Path::new(name);
    fs::create_dir(folder).map_err(|error| format!("could not create {name}: {error}"))?;
    fs::create_dir(folder.join("src"))?;
    let title = name.replace('-', " ");
    let manifest = fill(
        include_str!("../templates/new/Cargo.toml"),
        &[
            ("package", name.into()),
            ("name", title[..1].to_uppercase() + &title[1..]),
            ("id", name.replace('-', "")),
            ("natif", natif),
        ],
    )?;
    fs::write(folder.join("Cargo.toml"), manifest)?;
    fs::write(folder.join(".gitignore"), "target/\n")?;
    fs::write(
        folder.join("src/lib.rs"),
        include_str!("../templates/new/lib.rs"),
    )?;
    fs::write(
        folder.join("src/main.rs"),
        "fn main() {\n    app::main()\n}\n",
    )?;
    icons::default().save(folder.join("icon.png"))?;
    println!("Created. Next: cd {name}, then cargo run web");
    Ok(())
}
