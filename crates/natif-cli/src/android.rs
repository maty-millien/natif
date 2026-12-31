use std::collections::BTreeMap;
use std::fs;
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use crate::app::{App, Permission, release};
use crate::template::{android_text, fill, quoted, xml};
use crate::{Result, assets, empty_folder, icons, output, run};

pub const PHONE: (&str, &str) = ("aarch64-linux-android", "arm64-v8a");
pub const COMPUTER: (&str, &str) = ("x86_64-linux-android", "x86_64");

const WAIT_FOR_BOOT: &str = "until [ \"$(getprop sys.boot_completed)\" = 1 ]; do sleep 1; done";

pub struct Tools {
    pub java: PathBuf,
    pub sdk: PathBuf,
    pub ndk: PathBuf,
}

impl Tools {
    pub fn find() -> Result<Self> {
        let java = folder("JAVA_HOME", "/opt/homebrew/opt/openjdk@21");
        if !java.join("bin/java").is_file() {
            return Err(format!(
                "Java 21: not found in {}. Run `brew install openjdk@21` or set JAVA_HOME",
                java.display()
            )
            .into());
        }
        let sdk = folder(
            "ANDROID_HOME",
            "/opt/homebrew/share/android-commandlinetools",
        );
        if !sdk.is_dir() {
            return Err(format!(
                "the Android tools: not found in {}. Run `brew install --cask android-commandlinetools` or set ANDROID_HOME",
                sdk.display()
            )
            .into());
        }
        let ndk = fs::read_dir(sdk.join("ndk"))
            .into_iter()
            .flatten()
            .filter_map(|entry| Some(entry.ok()?.path()))
            .filter(|path| path.join("toolchains").is_dir())
            .max()
            .ok_or("the Android NDK: run `sdkmanager \"ndk;29.0.14206865\"`")?;
        Ok(Self { java, sdk, ndk })
    }

    fn linker(&self, target: &str) -> PathBuf {
        self.ndk
            .join("toolchains/llvm/prebuilt/darwin-x86_64/bin")
            .join(format!("{target}29-clang"))
    }
}

pub fn launch(app: &App) -> Result {
    let tools = Tools::find()?;
    let project = project(app, &tools, &[PHONE], None)?;
    gradle(&tools, &project, "assembleDebug")?;

    let adb = || Command::new(tools.sdk.join("platform-tools/adb"));
    if output(adb().arg("get-state")).is_err() {
        start_emulator(&tools)?;
        run(adb().args(["wait-for-device", "shell", WAIT_FOR_BOOT]))?;
    }
    run(adb()
        .args(["install", "-r"])
        .arg(project.join("build/outputs/apk/debug/app-debug.apk")))?;
    let activity = format!("{}/dev.natif.MainActivity", app.id);
    run(adb().args(["shell", "am", "start", "-n", &activity]))
}

pub fn build(app: &App, signed: bool) -> Result<PathBuf> {
    let tools = Tools::find()?;
    let project = project(app, &tools, &[PHONE, COMPUTER], Some(signed))?;
    gradle(&tools, &project, "bundleRelease")?;
    let bundle = app.dist().join(format!("{}.aab", app.package));
    fs::create_dir_all(app.dist())?;
    fs::copy(
        project.join("build/outputs/bundle/release/app-release.aab"),
        &bundle,
    )?;
    Ok(bundle)
}

pub fn signing_problem() -> Option<String> {
    const VARIABLES: [&str; 3] = [
        "NATIF_ANDROID_KEYSTORE",
        "NATIF_ANDROID_KEYSTORE_PASSWORD",
        "NATIF_ANDROID_KEY_ALIAS",
    ];
    let java = Tools::find().ok()?.java;
    let [Ok(keystore), Ok(_), Ok(alias)] = VARIABLES.map(std::env::var) else {
        return Some(format!("the signing key: set {}", VARIABLES.join(", ")));
    };
    let key = output(
        Command::new(java.join("bin/keytool"))
            .args(["-list", "-storepass:env", VARIABLES[1]])
            .args(["-alias", &alias, "-keystore", &keystore]),
    );
    if key.is_err() || !Path::new(&keystore).is_absolute() {
        return Some(format!(
            "a valid signing key: check that {} are right, with a full path",
            VARIABLES.join(", ")
        ));
    }
    None
}

fn project(
    app: &App,
    tools: &Tools,
    targets: &[(&str, &str)],
    publish: Option<bool>,
) -> Result<PathBuf> {
    let target_dir = app.root.join("target/android");
    let name = if publish.is_some() {
        "release"
    } else {
        "debug"
    };
    let project = target_dir.join("projects").join(&app.package).join(name);
    for folder in [
        "jni",
        "kotlin",
        "kotlin/app",
        "res/font",
        "res/xml",
        "res/drawable",
        "res/values",
        "res/values-night",
    ] {
        empty_folder(&project.join(folder))?;
    }

    for (target, abi) in targets {
        let variable = target.to_uppercase().replace('-', "_");
        let mut cargo = app.cargo("rustc", &target_dir);
        cargo
            .env(
                format!("CARGO_TARGET_{variable}_LINKER"),
                tools.linker(target),
            )
            .args(["--lib", "--crate-type", "cdylib", "--target", target]);
        release(&mut cargo, publish.is_some());
        run(&mut cargo)?;
        let libraries = project.join("jni").join(abi);
        fs::create_dir_all(&libraries)?;
        fs::copy(
            target_dir
                .join(target)
                .join("release")
                .join(format!("lib{}.so", app.library)),
            libraries.join("libapp.so"),
        )?;
    }

    let components = app.files("src/native/android", "kt")?;
    if components.is_empty() {
        fs::write(
            project.join("kotlin/app/Components.kt"),
            include_str!("../templates/Components.kt"),
        )?;
    }
    for file in components {
        fs::copy(
            &file,
            project.join("kotlin/app").join(file.file_name().unwrap()),
        )?;
    }
    if let Some(icon) = &app.icon {
        icons::android(icon, &project.join("res"))?;
    }
    let ndk = tools.ndk.file_name().unwrap_or_default().to_string_lossy();
    let signing = match publish {
        Some(true) => "signingConfig = signingConfigs.getByName(\"release\")",
        _ => "",
    };
    let icon = match app.icon {
        Some(_) => "android:icon=\"@mipmap/icon\"",
        None => "",
    };
    let libraries = app.android.libraries.iter();
    let libraries = libraries.map(|name| format!("implementation({})\n", quoted(name)));
    let (fonts, icons) = resources(app, &project.join("res"))?;
    let provider = match app.permissions.contains_key(&Permission::Camera) {
        true => include_str!("../templates/provider.xml"),
        false => "",
    };
    let values = [
        ("name", android_text(&app.name)),
        ("icon", icon.into()),
        ("links", links(app)?),
        ("id", quoted(&app.id)),
        ("build", app.build.to_string()),
        ("version", quoted(&app.version)),
        ("ndk", quoted(&ndk)),
        ("signing", signing.into()),
        ("permissions", permissions(app)),
        ("provider", provider.into()),
        ("libraries", libraries.collect()),
        ("fonts", fonts),
        ("icons", icons),
    ];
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
        (
            "gradle.properties",
            include_str!("../templates/gradle.properties"),
        ),
        (
            "res/xml/natif_paths.xml",
            include_str!("../templates/natif_paths.xml"),
        ),
        ("rules.pro", include_str!("../templates/rules.pro")),
        (
            "kotlin/Main.kt",
            include_str!("../../natif-android/kotlin/Main.kt"),
        ),
        (
            "kotlin/Fields.kt",
            include_str!("../../natif-android/kotlin/Fields.kt"),
        ),
        (
            "kotlin/Natif.kt",
            include_str!("../../natif-android/kotlin/Natif.kt"),
        ),
        (
            "kotlin/Network.kt",
            include_str!("../../natif-android/kotlin/Network.kt"),
        ),
        (
            "kotlin/Node.kt",
            include_str!("../../natif-android/kotlin/Node.kt"),
        ),
        (
            "kotlin/Storage.kt",
            include_str!("../../natif-android/kotlin/Storage.kt"),
        ),
        (
            "kotlin/Views.kt",
            include_str!("../../natif-android/kotlin/Views.kt"),
        ),
        (
            "kotlin/Motion.kt",
            include_str!("../../natif-android/kotlin/Motion.kt"),
        ),
        (
            "kotlin/Layouts.kt",
            include_str!("../../natif-android/kotlin/Layouts.kt"),
        ),
        (
            "kotlin/Device.kt",
            include_str!("../../natif-android/kotlin/Device.kt"),
        ),
        (
            "kotlin/Icons.kt",
            include_str!("../../natif-android/kotlin/Icons.kt"),
        ),
        ("kotlin/Assets.kt", include_str!("../templates/Assets.kt")),
        (
            "res/values/theme.xml",
            include_str!("../templates/theme.xml"),
        ),
        (
            "res/values-night/theme.xml",
            include_str!("../templates/theme-night.xml"),
        ),
    ] {
        fs::write(project.join(path), fill(template, &values)?)?;
    }
    Ok(project)
}

fn resources(app: &App, folder: &Path) -> Result<(String, String)> {
    let mut families = BTreeMap::<String, String>::new();
    for (index, font) in assets::fonts(app)?.into_iter().enumerate() {
        let extension = font.file.extension().unwrap_or_default().to_string_lossy();
        fs::copy(
            &font.file,
            folder.join(format!("font/font_{index}.{extension}")),
        )?;
        let style = if font.italic { "Italic" } else { "Normal" };
        *families.entry(font.family).or_default() += &format!(
            "Font({}.R.font.font_{index}, FontWeight({}), FontStyle.{style}), ",
            app.id, font.weight
        );
    }
    let fonts = families
        .iter()
        .map(|(name, files)| format!("{} to FontFamily({files}), ", quoted(name)))
        .collect();
    let mut icons = String::new();
    for (index, icon) in assets::icons(app)?.iter().enumerate() {
        fs::write(
            folder.join(format!("drawable/icon_{index}.xml")),
            icon.android(),
        )?;
        icons += &format!(
            "{} to {}.R.drawable.icon_{index}, ",
            quoted(&icon.name),
            app.id
        );
    }
    Ok((fonts, icons))
}

fn permissions(app: &App) -> String {
    let declared = app
        .permissions
        .keys()
        .flat_map(|permission| match permission {
            Permission::Camera => &["CAMERA"][..],
            Permission::Microphone => &["RECORD_AUDIO"],
            Permission::Location => &["ACCESS_COARSE_LOCATION", "ACCESS_FINE_LOCATION"],
            Permission::Notifications => &["POST_NOTIFICATIONS"],
        });
    let mut lines: String = declared
        .map(|name| format!("android.permission.{name}"))
        .chain(app.android.permissions.iter().map(|name| xml(name)))
        .map(|name| format!("<uses-permission android:name=\"{name}\" />\n    "))
        .collect();
    if app.permissions.contains_key(&Permission::Camera) {
        lines +=
            "<uses-feature android:name=\"android.hardware.camera\" android:required=\"false\" />";
    }
    lines
}

fn links(app: &App) -> Result<String> {
    let data = |key: &str, value: &str| format!("<data android:{key}=\"{value}\" />");
    let filter = |verify: bool, data: String| {
        fill(
            include_str!("../templates/link.xml"),
            &[("verify", verify.to_string()), ("data", data)],
        )
    };
    let mut links = String::new();
    if let Some(scheme) = &app.scheme {
        links += &filter(false, data("scheme", scheme))?;
    }
    if !app.domains.is_empty() {
        let hosts: String = app.domains.iter().map(|name| data("host", name)).collect();
        links += &filter(true, data("scheme", "https") + &hosts)?;
    }
    Ok(links)
}

fn gradle(tools: &Tools, project: &Path, task: &str) -> Result {
    run(Command::new("gradle")
        .current_dir(project)
        .env("JAVA_HOME", &tools.java)
        .env("ANDROID_HOME", &tools.sdk)
        .args(["--quiet", task]))
}

fn start_emulator(tools: &Tools) -> Result {
    let emulator = || Command::new(tools.sdk.join("emulator/emulator"));
    if !output(emulator().arg("-list-avds"))?
        .lines()
        .any(|name| name == "natif")
    {
        return Err(
            "no Android phone is connected and no emulator is named natif. Create one with `avdmanager create avd --name natif`"
                .into(),
        );
    }
    emulator()
        .args(["-avd", "natif"])
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .process_group(0)
        .spawn()?;
    Ok(())
}

fn folder(variable: &str, default: &str) -> PathBuf {
    std::env::var_os(variable).unwrap_or(default.into()).into()
}
