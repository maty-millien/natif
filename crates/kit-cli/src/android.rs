use std::fs;
use std::os::unix::process::CommandExt;
use std::path::PathBuf;
use std::process::{Command, Stdio};

use crate::{Result, app::App, output, run};

const TARGET: &str = "aarch64-linux-android";
const WAIT_FOR_BOOT: &str = "until [ \"$(getprop sys.boot_completed)\" = 1 ]; do sleep 1; done";

pub fn launch(app: &App) -> Result {
    let java = folder("JAVA_HOME", "/opt/homebrew/opt/openjdk@21");
    let sdk = folder(
        "ANDROID_HOME",
        "/opt/homebrew/share/android-commandlinetools",
    );
    let ndk = fs::read_dir(sdk.join("ndk"))?
        .filter_map(|entry| Some(entry.ok()?.path()))
        .max()
        .ok_or("the Android NDK is not installed")?;
    let linker =
        ndk.join("toolchains/llvm/prebuilt/darwin-x86_64/bin/aarch64-linux-android29-clang");

    let target_dir = app.root.join("target/android");
    run(app
        .cargo(&target_dir)
        .env("CARGO_TARGET_AARCH64_LINUX_ANDROID_LINKER", linker)
        .args(["--release", "--lib", "--target", TARGET]))?;

    let project = target_dir.join("projects").join(&app.package);
    let libraries = project.join("jni/arm64-v8a");
    fs::create_dir_all(&libraries)?;
    fs::create_dir_all(project.join("kotlin"))?;
    fs::copy(
        target_dir.join(TARGET).join("release/libapp.so"),
        libraries.join("libapp.so"),
    )?;
    for (path, template) in [
        (
            "AndroidManifest.xml",
            include_str!("../templates/AndroidManifest.xml"),
        ),
        (
            "build.gradle.kts",
            include_str!("../templates/build.gradle.kts"),
        ),
        (
            "settings.gradle.kts",
            include_str!("../templates/settings.gradle.kts"),
        ),
    ] {
        fs::write(project.join(path), app.fill(template))?;
    }
    fs::write(
        project.join("kotlin/Main.kt"),
        include_str!("../../kit-android/kotlin/Main.kt"),
    )?;
    run(Command::new("gradle")
        .current_dir(&project)
        .env("JAVA_HOME", java)
        .env("ANDROID_HOME", &sdk)
        .args(["--quiet", "-Dorg.gradle.jvmargs=-Xmx3g", "assembleDebug"]))?;

    let adb = || Command::new(sdk.join("platform-tools/adb"));
    if output(adb().arg("get-state")).is_err() {
        Command::new(sdk.join("emulator/emulator"))
            .args(["-avd", "kit"])
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .process_group(0)
            .spawn()?;
        run(adb().args(["wait-for-device", "shell", WAIT_FOR_BOOT]))?;
    }
    run(adb().args(["install", "-r"]).arg(
        project
            .join("build/outputs/apk/debug")
            .join(format!("{}-debug.apk", app.package)),
    ))?;
    let activity = format!("{}/dev.kit.MainActivity", app.id);
    run(adb().args(["shell", "am", "start", "-n", &activity]))
}

fn folder(variable: &str, default: &str) -> PathBuf {
    std::env::var_os(variable).unwrap_or(default.into()).into()
}
