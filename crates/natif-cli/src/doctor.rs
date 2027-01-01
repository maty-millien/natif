use std::process::Command;

use crate::android::{self, Tools};
use crate::{Result, agrees, check, ios, output, run, web};

struct Tool {
    name: String,
    is_ready: Box<dyn Fn() -> bool>,
    fix: Fix,
}

enum Fix {
    Run(String),
    Tell(&'static str),
}

fn works(program: &'static str, arguments: &'static [&'static str]) -> Box<dyn Fn() -> bool> {
    Box::new(move || output(Command::new(program).args(arguments)).is_ok())
}

fn tool(name: &str, is_ready: Box<dyn Fn() -> bool>, fix: Fix) -> Tool {
    let name = name.into();
    Tool {
        name,
        is_ready,
        fix,
    }
}

fn rust(target: &'static str) -> Tool {
    tool(
        &format!("Rust for {target}"),
        Box::new(move || check::rust_problem(target).is_none()),
        Fix::Run(format!("rustup target add {target}")),
    )
}

fn systems() -> [(&'static str, Vec<Tool>); 4] {
    let brew = |name: &str| Fix::Run(format!("brew install {name}"));
    let sdk = |package: &str| {
        let java = Tools::java_folder();
        let sdk = Tools::sdk_folder();
        format!(
            "JAVA_HOME='{}' '{}/cmdline-tools/latest/bin/sdkmanager' '{package}'",
            java.display(),
            sdk.display()
        )
    };
    let image = "system-images;android-37.0;default;arm64-v8a";
    let emulator = format!(
        "{} && echo no | JAVA_HOME='{}' '{}/cmdline-tools/latest/bin/avdmanager' create avd --name natif --package '{image}' --device pixel_9",
        sdk(image),
        Tools::java_folder().display(),
        Tools::sdk_folder().display()
    );
    [
        (
            "To install the others",
            vec![tool(
                "Homebrew",
                works("brew", &["--version"]),
                Fix::Tell("follow https://brew.sh"),
            )],
        ),
        (
            "iPhone",
            vec![
                tool(
                    "Xcode",
                    works("xcodebuild", &["-version"]),
                    Fix::Tell("install it from the App Store and open it once"),
                ),
                tool(
                    "iPhone simulator",
                    Box::new(|| ios::simulators().is_ok_and(|devices| !devices.is_empty())),
                    Fix::Run("xcodebuild -downloadPlatform iOS".into()),
                ),
                rust(ios::SIMULATOR),
                rust(ios::DEVICE),
            ],
        ),
        (
            "Android",
            vec![
                tool(
                    "Java 21",
                    Box::new(|| Tools::java().is_ok()),
                    brew("openjdk@21"),
                ),
                tool("Gradle", works("gradle", &["--version"]), brew("gradle")),
                tool(
                    "Android tools",
                    Box::new(|| Tools::sdk().is_ok()),
                    brew("--cask android-commandlinetools"),
                ),
                tool(
                    "adb, which talks to the phones",
                    Box::new(|| Tools::sdk_folder().join("platform-tools/adb").is_file()),
                    Fix::Run(sdk("platform-tools")),
                ),
                tool(
                    "Android NDK",
                    Box::new(|| Tools::ndk().is_ok()),
                    Fix::Run(sdk("ndk;29.0.14206865")),
                ),
                tool(
                    "Android emulator",
                    Box::new(|| Tools::sdk_folder().join("emulator/emulator").is_file()),
                    Fix::Run(sdk("emulator")),
                ),
                tool(
                    "An emulator named natif",
                    Box::new(|| {
                        let devices = android::devices().unwrap_or_default();
                        devices.iter().any(|device| device.name == "natif")
                    }),
                    Fix::Run(emulator),
                ),
                rust(android::PHONE.0),
                rust(android::COMPUTER.0),
            ],
        ),
        (
            "Web",
            vec![
                rust(web::TARGET),
                tool(
                    "Node, only for npm packages",
                    works("npm", &["--version"]),
                    brew("node"),
                ),
            ],
        ),
    ]
}

pub fn examine() -> Result {
    let mut missing = vec![];
    for (system, tools) in systems() {
        println!("{system}");
        for tool in tools {
            let is_ready = (tool.is_ready)();
            println!(
                "  {} {}",
                if is_ready { "ok     " } else { "missing" },
                tool.name
            );
            if !is_ready {
                missing.push(tool);
            }
        }
    }
    missing.retain(|tool| !(tool.is_ready)() && !repair(tool));
    match missing.is_empty() {
        true => println!("Everything is ready"),
        false => {
            let names: Vec<_> = missing.iter().map(|tool| tool.name.as_str()).collect();
            println!("Still missing: {}", names.join(", "));
        }
    }
    Ok(())
}

fn repair(tool: &Tool) -> bool {
    let command = match &tool.fix {
        Fix::Run(command) => command,
        Fix::Tell(advice) => {
            println!("{}: {advice}", tool.name);
            return false;
        }
    };
    println!("{} can be installed with:\n  {command}", tool.name);
    if !agrees("Run this command?") {
        return false;
    }
    if let Err(error) = run(Command::new("sh").args(["-c", command])) {
        println!("{error}");
    }
    (tool.is_ready)()
}
