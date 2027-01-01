use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use serde_json::json;

use crate::app::{self, App, Orientation};
use crate::package::{self, add_files};
use crate::server::Server;
use crate::template::{fill, xml};
use crate::{HasSameTypes, Result, assets, empty_folder, hash, icons, output, run};

pub const TARGET: &str = "wasm32-unknown-unknown";

const HEADERS: &str = "/*
  X-Content-Type-Options: nosniff
  Referrer-Policy: strict-origin-when-cross-origin
  Cache-Control: no-cache
/assets/*
  ! Cache-Control
  Cache-Control: public, max-age=31536000, immutable
/.well-known/*
  Content-Type: application/json
";

const DATABASE: &[u8] = b"natif-database";

const SQLITE: [(&str, &[u8]); 4] = [
    ("start.js", include_bytes!("../templates/sqlite/start.js")),
    ("worker.js", include_bytes!("../templates/sqlite/worker.js")),
    (
        "sqlite3.mjs",
        include_bytes!("../templates/sqlite/sqlite3.mjs"),
    ),
    (
        "sqlite3.wasm",
        include_bytes!("../templates/sqlite/sqlite3.wasm"),
    ),
];

pub fn launcher(app: &App) -> Result<impl FnMut(&App, HasSameTypes) -> Result + use<>> {
    let site = app.root.join("target/web/site").join(&app.output);
    let server = Server::start(site.clone())?;
    Ok(move |app: &App, same_types: HasSameTypes| {
        if same_types.is_some() {
            compile(app, &site.join("assets"), false)?;
        } else {
            make(app, &site, false)?;
            add_files(&app.web.files, &site, &site)?;
        }
        server.reload();
        Ok(())
    })
}

pub fn build(app: &App) -> Result<PathBuf> {
    let site = app.dist().join("web");
    make(app, &site, true)?;
    fs::write(site.join("_redirects"), "/* /index.html 200\n")?;
    fs::write(site.join("_headers"), HEADERS)?;
    links(app, &site.join(".well-known"))?;
    add_files(&app.web.files, &site, &site)?;
    match app.web.server {
        true => prepare(app, &site),
        false => Ok(site),
    }
}

fn prepare(app: &App, site: &Path) -> Result<PathBuf> {
    let server = app.dist().join("web-server");
    empty_folder(&server)?;
    let page = fs::read_to_string(site.join("index.html"))?;
    let between = |from: &str, to: &str| {
        let text = page.split_once(from)?.1;
        Some(text.split_once(to)?.0)
    };
    let part = |from: &str, to: &str| between(from, to).ok_or("the page has no script");
    let script = part(r#"await import("/"#, r#"")"#)?;
    let wasm = part(r#"fetch("/"#, r#"")"#)?;
    let code = part("<script type=\"module\">\n", "</script>")?
        .replace(r#"import("/"#, r#"import("./site/"#)
        .replace(
            &format!(
                "for (const address of {}",
                part("for (const address of ", ")")?
            ),
            "for (const address of []",
        );
    fs::write(server.join("natif.mjs"), code)?;

    let folder = app.root.join("target/web/npm/natif-server");
    fs::create_dir_all(&folder)?;
    fs::write(folder.join("package.json"), r#"{"private":true}"#)?;
    fs::write(
        folder.join("server.mjs"),
        include_str!("../templates/server.mjs"),
    )?;
    npm(&folder, &["linkedom@0.18.15"])?;
    run(esbuild(&folder)
        .args(["server.mjs", "--bundle", "--platform=node", "--format=esm"])
        .args(["--external:canvas", "--log-level=warning"])
        .arg(format!("--define:SCRIPT={}", json!(format!("/{script}"))))
        .arg(format!("--define:WASM={}", json!(format!("/{wasm}"))))
        .arg(format!("--define:DOMAIN={}", json!(app.domains.first())))
        .arg("--banner:js=import { createRequire } from 'node:module'; const require = createRequire(import.meta.url);")
        .arg(format!(
            "--outfile={}",
            server.join("server.mjs").display()
        )))?;
    fs::rename(site, server.join("site"))?;
    Ok(server)
}

fn npm(folder: &Path, packages: &[&str]) -> Result {
    run(Command::new("npm")
        .current_dir(folder)
        .args([
            "install",
            "--silent",
            "--prefer-offline",
            "--ignore-scripts",
        ])
        .arg("esbuild@0.28.2")
        .args(packages))
}

fn esbuild(folder: &Path) -> Command {
    let mut esbuild = Command::new(folder.join("node_modules/.bin/esbuild"));
    esbuild.current_dir(folder);
    esbuild
}

fn make(app: &App, site: &Path, release: bool) -> Result {
    let target_dir = app.root.join("target/web");
    let package = output(
        Command::new("cargo")
            .current_dir(&app.root)
            .args(["pkgid", "wasm-bindgen"]),
    )?;
    let version = package.trim().rsplit(['@', '#']).next().unwrap_or_default();
    install(&target_dir, "wasm-bindgen-cli", version)?;

    empty_folder(site)?;
    let assets = site.join("assets");
    compile(app, &assets, release)?;

    let (mut script, mut wasm) = ("app.js".to_string(), "app_bg.wasm".to_string());
    if release {
        install(&target_dir, "wasm-opt", "0.133.0")?;
        run(Command::new(target_dir.join("bin/wasm-opt"))
            .args(["-Oz", "-o"])
            .arg(assets.join(&wasm))
            .arg(assets.join(&wasm)))?;
        let hashed = format!("app-{}.wasm", hash(&fs::read(assets.join(&wasm))?));
        fs::rename(assets.join(&wasm), assets.join(&hashed))?;
        let code = fs::read_to_string(assets.join(&script))?.replace(&wasm, &hashed);
        fs::remove_file(assets.join(&script))?;
        wasm = hashed;
        script = format!("app-{}.js", hash(code.as_bytes()));
        fs::write(assets.join(&script), code)?;
    }

    fs::write(site.join("manifest.webmanifest"), manifest(app)?)?;
    let mut head = String::from(r#"<link rel="manifest" href="/manifest.webmanifest" />"#);
    if !release {
        head += include_str!("../templates/development.html");
    }
    if let Some(icon) = &app.icon {
        icons::web(icon, site)?;
        head += r#"<link rel="icon" type="image/png" href="/icon-32.png" /><link rel="apple-touch-icon" href="/icon-180.png" />"#;
    }
    let (tags, mut starts) = components(app, &target_dir, &assets.join("components"), release)?;
    head += &tags;
    let code = fs::read(assets.join(&wasm))?;
    if !release || code.windows(DATABASE.len()).any(|part| part == DATABASE) {
        starts.push(sqlite(&assets)?);
    }
    head += &fonts_and_icons(app, &assets)?;
    let page = fill(
        include_str!("../templates/index.html"),
        &[
            ("name", xml(&app.name)),
            ("script", format!("/assets/{script}")),
            ("wasm", format!("/assets/{wasm}")),
            ("head", head),
            ("launch", launch(app, &assets)?),
            (
                "app",
                json!({ "version": app.version, "build": app.build, "domain": app.domains.first() })
                    .to_string()
                    .replace("<", r"\u003c"),
            ),
            ("starts", json!(starts).to_string()),
            ("images", images(app, &assets.join("images"))?),
        ],
    )?;
    fs::write(site.join("index.html"), page)?;
    Ok(())
}

fn compile(app: &App, assets: &Path, release: bool) -> Result {
    let target_dir = app.root.join("target/web");
    let mut cargo = app.cargo("build", &target_dir);
    cargo.args(["--bin", &app.package, "--target", TARGET]);
    let profile = if release {
        app::release(&mut cargo, true);
        "release"
    } else {
        cargo
            .env("CARGO_PROFILE_DEV_DEBUG", "0")
            .args(["--features", "natif/live"]);
        "debug"
    };
    run(&mut cargo)?;
    let mut bindgen = Command::new(target_dir.join("bin/wasm-bindgen"));
    bindgen
        .args(["--target", "web", "--no-typescript", "--out-name", "app"])
        .arg("--out-dir")
        .arg(assets)
        .arg(
            target_dir
                .join(TARGET)
                .join(profile)
                .join(format!("{}.wasm", app.package)),
        );
    run(&mut bindgen)
}

fn components(
    app: &App,
    target_dir: &Path,
    folder: &Path,
    release: bool,
) -> Result<(String, Vec<String>)> {
    let mut files = vec![];
    for package in &app.packages {
        for file in package.files("web", "js")? {
            let name = file.file_stem().unwrap_or_default().to_string_lossy();
            files.push((format!("{}/{}", package.name, name.replace(' ', "-")), file));
        }
    }
    let (mut tags, mut starts) = (String::new(), vec![]);
    if files.is_empty() {
        return Ok((tags, starts));
    }
    if app.web.packages.is_empty() {
        for (name, file) in &files {
            let target = folder.join(name).with_file_name(hashed(file)?);
            fs::create_dir_all(target.parent().unwrap_or(folder))?;
            fs::copy(file, target)?;
        }
    } else {
        bundle(app, target_dir, &files, folder, release)?;
    }
    for package in &app.packages {
        let folder = folder.join(&package.name);
        for file in package::files(&folder, "css")? {
            let address = address(&package.name, &file);
            tags += &format!(r#"<link rel="stylesheet" href="{}" />"#, xml(&address));
        }
        for file in package::files(&folder, "js")? {
            let address = address(&package.name, &file);
            tags += &format!(r#"<script type="module" src="{}"></script>"#, xml(&address));
            let name = file.file_stem().unwrap_or_default().to_string_lossy();
            if name
                .rsplit_once('-')
                .is_some_and(|(name, _)| name == "start")
            {
                starts.push(address);
            }
        }
    }
    Ok((tags, starts))
}

fn address(package: &str, file: &Path) -> String {
    let name = file.file_name().unwrap_or_default().to_string_lossy();
    format!("/assets/components/{package}/{name}")
}

fn bundle(
    app: &App,
    target_dir: &Path,
    files: &[(String, PathBuf)],
    out: &Path,
    release: bool,
) -> Result {
    let folder = target_dir.join("npm").join(&app.output);
    fs::create_dir_all(&folder)?;
    fs::write(folder.join("package.json"), r#"{"private":true}"#)?;
    let packages: Vec<&str> = app.web.packages.iter().map(String::as_str).collect();
    npm(&folder, &packages)?;
    let mut esbuild = esbuild(&folder);
    esbuild
        .env("NODE_PATH", folder.join("node_modules"))
        .args([
            "--bundle",
            "--splitting",
            "--format=esm",
            "--log-level=warning",
        ])
        .args([
            "--public-path=/assets/components",
            "--entry-names=[dir]/[name]-[hash]",
        ])
        .args([
            "--chunk-names=files/[name]-[hash]",
            "--asset-names=files/[name]-[hash]",
        ])
        .args(
            ["png", "jpg", "svg", "gif", "woff", "woff2", "ttf"]
                .map(|end| format!("--loader:.{end}=file")),
        )
        .arg(format!("--outdir={}", out.display()))
        .args(
            files
                .iter()
                .map(|(name, file)| format!("{name}={}", file.display())),
        );
    if release {
        esbuild.arg("--minify");
    }
    run(&mut esbuild)
}

fn fonts_and_icons(app: &App, assets: &Path) -> Result<String> {
    let (fonts, icons) = (assets::fonts(app)?, assets::icons(app)?);
    if fonts.is_empty() && icons.is_empty() {
        return Ok(String::new());
    }
    fs::create_dir_all(assets.join("fonts"))?;
    fs::create_dir_all(assets.join("icons"))?;
    let mut rules = String::new();
    for font in fonts {
        let name = hashed(&font.file)?;
        fs::copy(&font.file, assets.join("fonts").join(&name))?;
        rules += &format!(
            "@font-face {{ font-family: {}; font-weight: {}; font-style: {}; font-display: swap; src: url(\"/assets/fonts/{name}\"); }}",
            json!(font.family),
            font.weight,
            if font.italic { "italic" } else { "normal" },
        );
    }
    for icon in icons {
        let svg = icon.svg();
        let name = format!("{}-{}.svg", icon.name, hash(svg.as_bytes()));
        fs::write(assets.join("icons").join(&name), svg)?;
        rules += &format!(
            ":root {{ --icon-{}: url(/assets/icons/{name}); }}",
            icon.name
        );
    }
    Ok(format!("<style>{}</style>", rules.replace('<', "")))
}

fn launch(app: &App, assets: &Path) -> Result<String> {
    let Some(launch) = &app.launch else {
        return Ok(String::new());
    };
    let [light, dark] = launch.colors();
    let mut image = String::new();
    if let Some(file) = &launch.image {
        let name = hashed(file)?;
        fs::copy(file, assets.join(&name))?;
        let width = icons::launch_width(file)?;
        image = format!(
            r#"<img src="/assets/{}" width="{width}" alt="" />"#,
            xml(&name)
        );
    }
    Ok(format!(
        "<div id=\"launch\"><style>#launch {{ position: fixed; inset: 0; z-index: 1; display: grid; place-items: center; background: #{light}; }} #launch img {{ background: none; }} @media (prefers-color-scheme: dark) {{ #launch {{ background: #{dark}; }} }} body:has(.stack) #launch {{ display: none; }}</style>{image}</div>"
    ))
}

fn images(app: &App, folder: &Path) -> Result<String> {
    fs::create_dir_all(folder)?;
    let mut images = json!({});
    for (image, file) in assets::images(app)? {
        let name = hashed(&file)?;
        fs::copy(&file, folder.join(&name))?;
        let kind = if image.is_dark { "dark" } else { "light" };
        images[image.name][kind][format!("{}x", image.density)] =
            format!("/assets/images/{name}").into();
    }
    for drawing in assets::drawings(app)? {
        let picture = drawing.picture;
        let name = format!("{}-{}.svg", picture.name, hash(drawing.svg.as_bytes()));
        fs::write(folder.join(&name), drawing.svg)?;
        let kind = if picture.is_dark { "dark" } else { "light" };
        images[picture.name][kind]["1x"] = format!("/assets/images/{name}").into();
    }
    Ok(images.to_string())
}

fn sqlite(assets: &Path) -> Result<String> {
    let name = format!("sqlite-{}", hash(&SQLITE.map(|(_, code)| code).concat()));
    fs::create_dir_all(assets.join(&name))?;
    for (file, code) in SQLITE {
        fs::write(assets.join(&name).join(file), code)?;
    }
    Ok(format!("/assets/{name}/start.js"))
}

fn hashed(file: &Path) -> Result<String> {
    let name = file.file_stem().unwrap_or_default().to_string_lossy();
    let extension = file.extension().unwrap_or_default().to_string_lossy();
    Ok(format!(
        "{}-{}.{extension}",
        name.replace(' ', "-"),
        hash(&fs::read(file)?)
    ))
}

fn install(folder: &Path, tool: &str, version: &str) -> Result {
    run(Command::new("cargo")
        .args(["install", "--quiet", "--locked", tool, "--version", version])
        .arg("--root")
        .arg(folder))
}

fn manifest(app: &App) -> Result<String> {
    let mut manifest = json!({
        "id": "/",
        "name": app.name,
        "short_name": app.name,
        "start_url": "/",
        "display": "standalone",
    });
    match app.orientation {
        Some(Orientation::Portrait) => manifest["orientation"] = "portrait".into(),
        Some(Orientation::Landscape) => manifest["orientation"] = "landscape".into(),
        None => {}
    }
    if app.icon.is_some() {
        manifest["icons"] = json!([
            { "src": "/icon-192.png", "sizes": "192x192", "type": "image/png" },
            { "src": "/icon-512.png", "sizes": "512x512", "type": "image/png" },
        ]);
    }
    Ok(serde_json::to_string(&manifest)?)
}

fn links(app: &App, folder: &Path) -> Result {
    if app.domains.is_empty() {
        return Ok(());
    }
    fs::create_dir_all(folder)?;
    if let Some(team) = &app.team {
        let association = json!({
            "applinks": {
                "details": [{
                    "appIDs": [format!("{team}.{}", app.id)],
                    "components": [{ "/": "*" }],
                }],
            },
        });
        fs::write(
            folder.join("apple-app-site-association"),
            association.to_string(),
        )?;
    }
    if !app.fingerprints.is_empty() {
        let association = json!([{
            "relation": ["delegate_permission/common.handle_all_urls"],
            "target": {
                "namespace": "android_app",
                "package_name": app.id,
                "sha256_cert_fingerprints": app.fingerprints,
            },
        }]);
        fs::write(folder.join("assetlinks.json"), association.to_string())?;
    }
    Ok(())
}
