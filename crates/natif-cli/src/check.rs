use std::process::Command;

use crate::app::App;
use crate::{Platform, Result, android, assets, icons, ios, new, output, web};

pub fn report(app: &App, platforms: &[Platform]) -> Result {
    let mut ready = true;
    for &platform in platforms {
        let problems = publishing(app, platform, true);
        ready &= problems.is_empty();
        let state = if problems.is_empty() {
            "ready"
        } else {
            "missing"
        };
        println!("{platform:?}: {state}");
        for problem in problems {
            println!("- {problem}");
        }
    }
    if !ready {
        return Err("Not ready to publish".into());
    }
    Ok(())
}

pub fn tools(app: &App, platform: Platform, release: bool) -> Vec<String> {
    let mut problems = vec![];
    let targets = match (platform, release) {
        (Platform::Ios, false) => vec![ios::SIMULATOR],
        (Platform::Ios, true) => vec![ios::DEVICE],
        (Platform::Android, false) => vec![android::PHONE.0],
        (Platform::Android, true) => vec![android::PHONE.0, android::COMPUTER.0],
        (Platform::Web, _) => vec![web::TARGET],
    };
    for target in targets {
        let library =
            output(Command::new("rustc").args(["--print", "target-libdir", "--target", target]));
        if !library.is_ok_and(|path| std::path::Path::new(path.trim()).is_dir()) {
            problems.push(format!(
                "Rust for {target}: run `rustup target add {target}`"
            ));
        }
    }
    match platform {
        Platform::Ios if output(Command::new("xcodebuild").arg("-version")).is_err() => {
            problems.push("Xcode: install it from the App Store and open it once".into());
        }
        Platform::Android => {
            problems.extend(android::Tools::find().err().map(|error| error.to_string()));
            if output(Command::new("gradle").arg("--version")).is_err() {
                problems.push("Gradle: run `brew install gradle`".into());
            }
        }
        Platform::Web
            if !app.web.packages.is_empty()
                && output(Command::new("npm").arg("--version")).is_err() =>
        {
            problems.push("Node, for the npm packages: run `brew install node`".into());
        }
        _ => {}
    }
    problems
}

pub fn publishing(app: &App, platform: Platform, signed: bool) -> Vec<String> {
    let mut problems = tools(app, platform, true);
    match &app.icon {
        Some(icon) => problems.extend(icons::problem(icon)),
        None => problems.push("an icon: set icon in [package.metadata.natif]".into()),
    }
    problems.extend(assets::fonts(app).err().map(|error| error.to_string()));
    problems.extend(assets::icons(app).err().map(|error| error.to_string()));
    for (permission, reason) in &app.permissions {
        if reason.trim().is_empty() {
            let name = format!("{permission:?}").to_lowercase();
            problems.push(format!(
                "a reason for the permission {name}, shown to users"
            ));
        }
    }
    problems.extend(unused(app, platform));
    if platform != Platform::Web && app.id.starts_with(new::EXAMPLE_ID) {
        problems.push(format!("your own id: {} is an example", app.id));
    }
    if platform == Platform::Ios && app.version.contains(['-', '+']) {
        problems.push(format!(
            "a version made of three numbers: {} is refused",
            app.version
        ));
    }
    if platform == Platform::Web && !app.domains.is_empty() {
        if app.team.is_none() {
            problems.push("the Apple team, so that links open the iPhone app: set team".into());
        }
        if app.fingerprints.is_empty() {
            problems.push("the SHA-256 of the Play Store key, so that links open the Android app: set fingerprints".into());
        }
    }
    if signed {
        match platform {
            Platform::Ios => problems.extend(ios::signing_problems(app)),
            Platform::Android => problems.extend(android::signing_problem()),
            Platform::Web => {}
        }
    }
    problems
}

fn unused(app: &App, platform: Platform) -> Option<String> {
    let (folder, extension, setting, empty) = match platform {
        Platform::Ios => ("ios", "swift", "packages", app.ios.packages.is_empty()),
        Platform::Android => (
            "android",
            "kt",
            "libraries",
            app.android.libraries.is_empty(),
        ),
        Platform::Web => ("web", "js", "packages", app.web.packages.is_empty()),
    };
    let files = app.files(folder, extension).unwrap_or_default();
    (!empty && files.is_empty()).then(|| {
        format!("a file in {folder}/*.{extension}: without one, {setting} in [package.metadata.natif.{folder}] is unused")
    })
}
