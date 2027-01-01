use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

pub fn package(name: &str) -> (PathBuf, Command) {
    let natif = Path::new(env!("CARGO_MANIFEST_DIR"));
    let target = Path::new(env!("CARGO_TARGET_TMPDIR"));
    let folder = target.join(name);
    fs::create_dir_all(folder.join("src")).unwrap();
    let settings = format!(
        "[package]\nname = {name:?}\nedition = \"2024\"\n\n[dependencies]\nnatif = {{ path = {natif:?} }}\nserde = {{ version = \"1\", features = [\"derive\"] }}\n\n[workspace]\n"
    );
    fs::write(folder.join("Cargo.toml"), settings).unwrap();
    fs::copy(natif.join("../../Cargo.lock"), folder.join("Cargo.lock")).unwrap();
    let mut cargo = Command::new(env!("CARGO"));
    cargo
        .env("CARGO_TARGET_DIR", target.join("target"))
        .env_remove("RUSTFLAGS")
        .env_remove("CARGO_ENCODED_RUSTFLAGS")
        .env_remove("RUSTC_WORKSPACE_WRAPPER")
        .current_dir(&folder);
    (folder, cargo)
}
