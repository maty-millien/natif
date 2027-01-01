#![cfg(not(any(target_os = "ios", target_os = "android", target_arch = "wasm32")))]

mod android;
mod app;
mod assets;
mod check;
mod device;
mod doctor;
mod icons;
mod ios;
mod live;
mod package;
mod publish;
mod server;
mod template;
mod watch;
mod web;

use std::collections::BTreeMap;
use std::error::Error;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, exit};

use app::App;
use live::Running;

type Result<T = ()> = std::result::Result<T, Box<dyn Error>>;

const USAGE: &str = "Commands:
  cargo run <ios|android|web> [device]            Open the app, and again after each change
  cargo run doctor                                Check the tools of this computer, and offer to install them
  cargo run devices                               List the simulators, emulators and phones
  cargo run build <ios|android|web> [--unsigned]  Build the files to publish
  cargo run build android --apk                   Build one file to install on a phone
  cargo run publish <ios|android|web> [--yes]     Build, show what will be sent, and send it after a yes
  cargo run publish android --track <name>        Choose the track of Google Play, internal by default

Add --variant <name> to run or build a variant of the app";

#[derive(Clone, Copy, PartialEq)]
enum Platform {
    Ios,
    Android,
    Web,
}

impl Platform {
    fn parse(name: &str) -> Result<Self> {
        match name {
            "ios" => Ok(Self::Ios),
            "android" => Ok(Self::Android),
            "web" => Ok(Self::Web),
            _ => Err(format!("unknown system {name}, use ios, android or web").into()),
        }
    }
}

pub fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    if let Err(error) = command(&args) {
        eprintln!("{error}");
        exit(1);
    }
}

fn command(args: &[&str]) -> Result {
    let (words, options) = options(args)?;
    let variant = options.get("--variant").copied();
    let has = |name| options.contains_key(name);
    let allowed: &[&str] = match words[..] {
        ["devices" | "doctor"] => &[],
        ["publish", "android"] => &["--variant", "--yes", "--track"],
        ["publish", _] => &["--variant", "--yes"],
        ["build", "android"] => &["--variant", "--unsigned", "--apk"],
        ["build", _] => &["--variant", "--unsigned"],
        _ => &["--variant"],
    };
    if options.keys().any(|name| !allowed.contains(name)) {
        return Err(USAGE.into());
    }
    match words[..] {
        ["devices"] => device::list(),
        ["doctor"] => doctor::examine(),
        [platform] => launch(Platform::parse(platform)?, None, variant),
        [platform @ ("ios" | "android"), device] => {
            launch(Platform::parse(platform)?, Some(device), variant)
        }
        ["build", platform] => {
            let app = App::load(variant)?;
            let platform = Platform::parse(platform)?;
            let output = build(&app, platform, !has("--unsigned"), has("--apk"))?;
            println!("Ready: {}", output.display());
            Ok(())
        }
        ["publish", platform] => {
            let track = options.get("--track").copied().unwrap_or("internal");
            publish::send(
                &App::load(variant)?,
                Platform::parse(platform)?,
                track,
                has("--yes"),
            )
        }
        _ => Err(USAGE.into()),
    }
}

type Options<'a> = BTreeMap<&'a str, &'a str>;

fn options<'a>(args: &[&'a str]) -> Result<(Vec<&'a str>, Options<'a>)> {
    let (mut words, mut options) = (vec![], Options::new());
    let mut args = args.iter().copied();
    while let Some(arg) = args.next() {
        if ["--variant", "--track"].contains(&arg) {
            options.insert(arg, args.next().ok_or(USAGE)?);
        } else if arg.starts_with("--") {
            options.insert(arg, "");
        } else {
            words.push(arg);
        }
    }
    Ok((words, options))
}

fn launch(platform: Platform, device: Option<&str>, variant: Option<&str>) -> Result {
    let mut app = App::load(variant)?;
    stop_if_any(check::tools(&app, platform, false))?;
    let mut open: Box<Open> = match platform {
        Platform::Ios => Box::new(ios::launcher(&app, device)?),
        Platform::Android => Box::new(android::launcher(device)?),
        Platform::Web => Box::new(web::launcher(&app)?),
    };
    let mut paths = watch::paths(&app)?;
    let mut running = None::<Running>;
    loop {
        let mut files = watch::files(&paths);
        let changed = running
            .as_ref()
            .map(|running| running.needs_restart(&files));
        if let Some(Some(file)) = &changed {
            println!("Restarting the app: {file} changed");
        }
        if changed != Some(None) {
            running = None;
        }
        let mut sources = live::sources(&files);
        let opened = match &running {
            Some(running) => open(&app, Some(&|| running.has_same_types(&files, &sources))),
            None => App::load(variant).and_then(|loaded| {
                app = loaded;
                paths = watch::paths(&app)?;
                files = watch::files(&paths)
                    .into_iter()
                    .chain(files.clone())
                    .collect();
                sources = live::sources(&files);
                open(&app, None)
            }),
        };
        match opened {
            Ok(()) => running = Some(Running::new(files.clone(), sources)),
            Err(error) => eprintln!("{error}"),
        }
        println!("Watching for changes. Press Ctrl+C to stop");
        watch::wait(&paths, files);
    }
}

type HasSameTypes<'a> = Option<&'a dyn Fn() -> bool>;
type Open = dyn FnMut(&App, HasSameTypes) -> Result;

#[derive(Default)]
struct Console(Option<Child>);

impl Console {
    fn show(&mut self, command: &mut Command) -> Result {
        if let Some(mut previous) = self.0.replace(command.spawn()?) {
            previous.kill()?;
            previous.wait()?;
        }
        Ok(())
    }
}

fn build(app: &App, platform: Platform, signed: bool, is_apk: bool) -> Result<PathBuf> {
    stop_if_any(check::publishing(app, platform, signed))?;
    match platform {
        Platform::Ios => ios::build(app, signed),
        Platform::Android => android::build(app, signed, is_apk),
        Platform::Web => web::build(app),
    }
}

fn agrees(question: &str) -> bool {
    print!("{question} [y/N] ");
    let mut answer = String::new();
    let read = std::io::stdout()
        .flush()
        .and_then(|()| std::io::stdin().read_line(&mut answer));
    read.is_ok() && ["y", "yes"].contains(&answer.trim().to_lowercase().as_str())
}

fn stop_if_any(problems: Vec<String>) -> Result {
    if problems.is_empty() {
        return Ok(());
    }
    Err(format!("Missing:\n- {}", problems.join("\n- ")).into())
}

fn run(command: &mut Command) -> Result {
    let name = command.get_program().to_string_lossy().into_owned();
    let status = command
        .status()
        .map_err(|error| format!("could not start {name}: {error}"))?;
    if !status.success() {
        return Err(format!("{name} failed ({status})").into());
    }
    Ok(())
}

fn output(command: &mut Command) -> Result<String> {
    let name = command.get_program().to_string_lossy().into_owned();
    let output = command
        .output()
        .map_err(|error| format!("could not start {name}: {error}"))?;
    if !output.status.success() {
        let message = String::from_utf8_lossy(&output.stderr);
        return Err(format!("{name} failed ({}): {}", output.status, message.trim()).into());
    }
    Ok(String::from_utf8(output.stdout)?)
}

fn hash(bytes: &[u8]) -> String {
    let mut hasher = DefaultHasher::new();
    bytes.hash(&mut hasher);
    format!("{:016x}", hasher.finish())
}

fn copy_into(folder: &Path, files: &[PathBuf]) -> Result {
    for file in files {
        std::fs::copy(file, folder.join(file.file_name().unwrap()))?;
    }
    Ok(())
}

fn empty_folder(folder: &Path) -> Result {
    if folder.exists() {
        std::fs::remove_dir_all(folder)?;
    }
    std::fs::create_dir_all(folder)?;
    Ok(())
}
