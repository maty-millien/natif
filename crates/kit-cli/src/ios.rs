use std::fs;
use std::process::Command;

use crate::{Result, app::App, output, run};

const TARGET: &str = "aarch64-apple-ios-sim";

pub fn launch(app: &App) -> Result {
    let target_dir = app.root.join("target/ios");
    run(app
        .cargo(&target_dir)
        .env("IPHONEOS_DEPLOYMENT_TARGET", "26.0")
        .args(["--bin", &app.package, "--target", TARGET]))?;

    let bundle = target_dir.join(format!("{}.app", app.package));
    fs::create_dir_all(&bundle)?;
    fs::write(
        bundle.join("Info.plist"),
        app.fill(include_str!("../templates/Info.plist")),
    )?;
    fs::copy(
        target_dir.join(TARGET).join("debug").join(&app.package),
        bundle.join(&app.package),
    )?;

    if !output(simctl().args(["list", "devices", "booted"]))?.contains("Booted") {
        let device = std::env::var("DEVICE").unwrap_or("iPhone 17".into());
        run(simctl().args(["boot", &device]))?;
    }
    run(simctl().args(["bootstatus", "booted"]))?;
    run(Command::new("open").args(["-a", "DeviceHub"]))?;
    run(simctl().args(["install", "booted"]).arg(&bundle))?;
    run(simctl().args(["launch", "--terminate-running-process", "booted", &app.id]))
}

fn simctl() -> Command {
    let mut command = Command::new("xcrun");
    command.arg("simctl");
    command
}
