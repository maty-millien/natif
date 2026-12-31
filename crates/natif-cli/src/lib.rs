#![cfg(not(any(target_os = "ios", target_os = "android", target_arch = "wasm32")))]

mod android;
mod app;
mod assets;
mod check;
mod icons;
mod ios;
mod new;
mod server;
mod template;
mod web;

use std::error::Error;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::path::Path;
use std::process::{Command, exit};

use app::App;

type Result<T = ()> = std::result::Result<T, Box<dyn Error>>;

const USAGE: &str = "Commands:
  new <name> [--git <url>]              Create an app
  run <ios|android|web>                 Build and open the app
  check [ios|android|web]               List what is missing before publishing
  build <ios|android|web> [--unsigned]  Build the files to publish";

#[derive(Clone, Copy, Debug, PartialEq)]
enum Platform {
    Ios,
    Android,
    Web,
}

impl Platform {
    const ALL: [Self; 3] = [Self::Ios, Self::Android, Self::Web];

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
    start(false)
}

pub fn natif() {
    start(true)
}

fn start(installed: bool) {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    if let Err(error) = command(&args, installed) {
        eprintln!("{error}");
        exit(1);
    }
}

fn command(args: &[&str], installed: bool) -> Result {
    match args {
        ["new", name] => new::create(name, None),
        ["new", name, "--git", url] => new::create(name, Some(url)),
        ["run" | "build" | "check", ..] if installed => {
            let status = Command::new("cargo")
                .args(["run", "--quiet", "--"])
                .args(args)
                .status()?;
            exit(status.code().unwrap_or(1))
        }
        ["run", platform] | [platform @ ("ios" | "android" | "web")] => {
            launch(Platform::parse(platform)?)
        }
        ["build", platform] => build(Platform::parse(platform)?, true),
        ["build", platform, "--unsigned"] => build(Platform::parse(platform)?, false),
        ["check"] => check::report(&App::load()?, &Platform::ALL),
        ["check", platform] => check::report(&App::load()?, &[Platform::parse(platform)?]),
        _ => Err(USAGE.into()),
    }
}

fn launch(platform: Platform) -> Result {
    let app = App::load()?;
    stop_if_any(check::tools(&app, platform, false))?;
    match platform {
        Platform::Ios => ios::launch(&app),
        Platform::Android => android::launch(&app),
        Platform::Web => web::launch(&app),
    }
}

fn build(platform: Platform, signed: bool) -> Result {
    let app = App::load()?;
    stop_if_any(check::publishing(&app, platform, signed))?;
    let output = match platform {
        Platform::Ios => ios::build(&app, signed),
        Platform::Android => android::build(&app, signed),
        Platform::Web => web::build(&app),
    }?;
    println!("Ready: {}", output.display());
    Ok(())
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
        return Err(format!("{name} failed").into());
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
        return Err(format!("{name} failed: {}", message.trim()).into());
    }
    Ok(String::from_utf8(output.stdout)?)
}

fn hash(bytes: &[u8]) -> String {
    let mut hasher = DefaultHasher::new();
    bytes.hash(&mut hasher);
    format!("{:016x}", hasher.finish())
}

fn empty_folder(folder: &Path) -> Result {
    if folder.exists() {
        std::fs::remove_dir_all(folder)?;
    }
    std::fs::create_dir_all(folder)?;
    Ok(())
}
