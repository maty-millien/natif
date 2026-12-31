use std::fs;
use std::process::Command;

use crate::{Result, app::App, output, run};

const TARGET: &str = "wasm32-unknown-unknown";

pub fn launch(app: &App) -> Result {
    let target_dir = app.root.join("target/web");
    let site = target_dir.join("site").join(&app.package);
    let package = output(
        Command::new("cargo")
            .current_dir(&app.root)
            .args(["pkgid", "wasm-bindgen"]),
    )?;
    let version = package.trim().rsplit(['@', '#']).next().unwrap_or_default();
    run(Command::new("cargo")
        .args([
            "install",
            "--quiet",
            "wasm-bindgen-cli",
            "--version",
            version,
        ])
        .arg("--root")
        .arg(&target_dir))?;
    run(app
        .cargo(&target_dir)
        .args(["--release", "--bin", &app.package, "--target", TARGET]))?;

    fs::create_dir_all(&site)?;
    run(Command::new(target_dir.join("bin/wasm-bindgen"))
        .args(["--target", "web", "--no-typescript", "--out-name", "app"])
        .arg("--out-dir")
        .arg(&site)
        .arg(
            target_dir
                .join(TARGET)
                .join("release")
                .join(format!("{}.wasm", app.package)),
        ))?;
    fs::write(
        site.join("index.html"),
        include_str!("../templates/index.html"),
    )?;

    println!("Open http://localhost:8000");
    run(Command::new("python3")
        .args(["-m", "http.server", "8000", "--directory"])
        .arg(&site))
}
