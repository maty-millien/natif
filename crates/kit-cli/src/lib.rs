#![cfg(not(any(target_os = "ios", target_os = "android", target_arch = "wasm32")))]

mod android;
mod app;
mod ios;
mod web;

use std::error::Error;
use std::process::{Command, exit};

type Result<T = ()> = std::result::Result<T, Box<dyn Error>>;

pub fn main() {
    if let Err(error) = launch() {
        eprintln!("{error}");
        exit(1);
    }
}

fn launch() -> Result {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let platform = match args[..] {
        ["ios"] => ios::launch,
        ["android"] => android::launch,
        ["web"] => web::launch,
        _ => return Err("Usage: cargo run <ios|android|web>".into()),
    };
    platform(&app::App::load()?)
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
