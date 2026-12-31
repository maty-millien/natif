mod android;
mod app;
mod ios;
mod web;

use std::error::Error;
use std::process::{Command, ExitCode};

type Result<T = ()> = std::result::Result<T, Box<dyn Error>>;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let platform = match args[..] {
        ["run", "ios"] => ios::launch,
        ["run", "android"] => android::launch,
        ["run", "web"] => web::launch,
        _ => {
            eprintln!("Usage: kit run <ios|android|web>");
            return ExitCode::FAILURE;
        }
    };
    match app::App::load().and_then(|app| platform(&app)) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("Error: {error}");
            ExitCode::FAILURE
        }
    }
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
