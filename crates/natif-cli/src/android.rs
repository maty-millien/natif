use std::collections::BTreeMap;
use std::fs;
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::thread::sleep;
use std::time::Duration;

use crate::app::{App, Orientation, Permission, release};
use crate::device::{Device, find};
use crate::live::{self, Swaps};
use crate::package::{self, add_files};
use crate::template::{android_text, fill, quoted, xml};
use crate::{Console, HasSameTypes, Result, assets, copy_into, empty_folder, icons, output, run};

pub const PHONE: (&str, &str) = ("aarch64-linux-android", "arm64-v8a");
pub const COMPUTER: (&str, &str) = ("x86_64-linux-android", "x86_64");

const WAIT_FOR_BOOT: &str = "until [ \"$(getprop sys.boot_completed)\" = 1 ]; do sleep 1; done";

const MESSAGES: [&str; 4] = ["natif:V", "AndroidRuntime:E", "libc:F", "*:S"];

macro_rules! files {
    ($($path:literal: $source:literal,)*) => {
        &[$(($path, include_str!($source))),*]
    };
}

const PUSH_LIBRARY: &str = "com.google.firebase:firebase-messaging:26.0.3";
const PUSH_PLUGIN: (&str, &str) = ("com.google.gms.google-services", "4.6.0");

const FILES: &[(&str, &str)] = files! {
    "AndroidManifest.xml": "../templates/AndroidManifest.xml",
    "build.gradle.kts": "../templates/build.gradle.kts",
    "settings.gradle.kts": "../templates/settings.gradle.kts",
    "gradle.properties": "../templates/gradle.properties",
    "res/xml/natif_paths.xml": "../templates/natif_paths.xml",
    "res/drawable/natif_bell.xml": "../templates/bell.xml",
    "res/xml/natif_languages.xml": "../templates/languages.xml",
    "rules.pro": "../templates/rules.pro",
    "kotlin/Main.kt": "../../natif-android/kotlin/Main.kt",
    "kotlin/Fields.kt": "../../natif-android/kotlin/Fields.kt",
    "kotlin/Files.kt": "../../natif-android/kotlin/Files.kt",
    "kotlin/Touch.kt": "../../natif-android/kotlin/Touch.kt",
    "kotlin/Controls.kt": "../../natif-android/kotlin/Controls.kt",
    "kotlin/Dates.kt": "../../natif-android/kotlin/Dates.kt",
    "kotlin/Panel.kt": "../../natif-android/kotlin/Panel.kt",
    "kotlin/Lists.kt": "../../natif-android/kotlin/Lists.kt",
    "kotlin/Notices.kt": "../../natif-android/kotlin/Notices.kt",
    "kotlin/Languages.kt": "../../natif-android/kotlin/Languages.kt",
    "kotlin/Natif.kt": "../../natif-android/kotlin/Natif.kt",
    "kotlin/Network.kt": "../../natif-android/kotlin/Network.kt",
    "kotlin/Node.kt": "../../natif-android/kotlin/Node.kt",
    "kotlin/Storage.kt": "../../natif-android/kotlin/Storage.kt",
    "kotlin/Views.kt": "../../natif-android/kotlin/Views.kt",
    "kotlin/Motion.kt": "../../natif-android/kotlin/Motion.kt",
    "kotlin/Layouts.kt": "../../natif-android/kotlin/Layouts.kt",
    "kotlin/Device.kt": "../../natif-android/kotlin/Device.kt",
    "kotlin/Icons.kt": "../../natif-android/kotlin/Icons.kt",
    "kotlin/Native.kt": "../../natif-android/kotlin/Native.kt",
    "kotlin/Assets.kt": "../templates/Assets.kt",
    "kotlin/Packages.kt": "../templates/Packages.kt",
    "res/values/theme.xml": "../templates/theme.xml",
    "res/values-night/theme.xml": "../templates/theme-night.xml",
};

const DRAWING: &str = include_str!("../../natif-android/kotlin/Drawing.kt");
const LIVE: &str = include_str!("../../natif-android/kotlin/Live.kt");

pub struct Tools {
    pub java: PathBuf,
    pub sdk: PathBuf,
    pub ndk: PathBuf,
}

impl Tools {
    pub fn find() -> Result<Self> {
        let (java, sdk, ndk) = (Self::java()?, Self::sdk()?, Self::ndk()?);
        Ok(Self { java, sdk, ndk })
    }

    pub fn java_folder() -> PathBuf {
        folder("JAVA_HOME", "/opt/homebrew/opt/openjdk@21")
    }

    pub fn sdk_folder() -> PathBuf {
        folder(
            "ANDROID_HOME",
            "/opt/homebrew/share/android-commandlinetools",
        )
    }

    pub fn java() -> Result<PathBuf> {
        let java = Self::java_folder();
        match java.join("bin/java").is_file() {
            true => Ok(java),
            false => Err(format!(
                "Java 21: not found in {}. Run `brew install openjdk@21` or set JAVA_HOME",
                java.display()
            )
            .into()),
        }
    }

    pub fn sdk() -> Result<PathBuf> {
        let sdk = Self::sdk_folder();
        match sdk.is_dir() {
            true => Ok(sdk),
            false => Err(format!(
                "the Android tools: not found in {}. Run `brew install --cask android-commandlinetools` or set ANDROID_HOME",
                sdk.display()
            )
            .into()),
        }
    }

    pub fn ndk() -> Result<PathBuf> {
        fs::read_dir(Self::sdk_folder().join("ndk"))
            .into_iter()
            .flatten()
            .filter_map(|entry| Some(entry.ok()?.path()))
            .filter(|path| path.join("toolchains").is_dir())
            .max()
            .ok_or("the Android NDK: run `sdkmanager \"ndk;29.0.14206865\"`".into())
    }

    fn adb(&self) -> Command {
        Command::new(self.sdk.join("platform-tools/adb"))
    }

    fn adb_on(&self, device: &str) -> Command {
        let mut adb = self.adb();
        adb.args(["-s", device]);
        adb
    }

    fn emulator(&self) -> Command {
        Command::new(self.sdk.join("emulator/emulator"))
    }

    fn linker(&self, target: &str) -> PathBuf {
        self.ndk
            .join("toolchains/llvm/prebuilt/darwin-x86_64/bin")
            .join(format!("{target}29-clang"))
    }
}

pub fn devices() -> Result<Vec<Device>> {
    let tools = Tools::find()?;
    let mut devices = vec![];
    for line in output(tools.adb().arg("devices"))?.lines() {
        let Some(id) = line.strip_suffix("\tdevice") else {
            continue;
        };
        let is_phone = !id.starts_with("emulator-");
        let question: &[&str] = match is_phone {
            true => &["shell", "getprop", "ro.product.model"],
            false => &["emu", "avd", "name"],
        };
        let name = output(tools.adb().args(["-s", id]).args(question))?;
        devices.push(Device {
            name: name.lines().next().unwrap_or(id).trim().into(),
            id: id.into(),
            is_phone,
            is_ready: true,
        });
    }
    let emulators = output(tools.emulator().arg("-list-avds")).unwrap_or_default();
    for name in emulators.lines() {
        if !devices.iter().any(|device| device.name == name) {
            devices.push(Device {
                name: name.into(),
                id: name.into(),
                is_phone: false,
                is_ready: false,
            });
        }
    }
    Ok(devices)
}

pub fn launcher(wanted: Option<&str>) -> Result<impl FnMut(&App, HasSameTypes) -> Result + use<>> {
    let devices = devices()?;
    let chosen = match wanted {
        Some(wanted) => find(devices, wanted)?,
        None => devices
            .into_iter()
            .find(|device| device.is_ready || device.name == "natif")
            .ok_or("no Android phone is connected and no emulator is named natif. Create one with `avdmanager create avd --name natif`")?,
    };
    let (mut console, mut swaps) = (Console::default(), Swaps::default());
    let mut id = String::new();
    Ok(move |app: &App, same_types: HasSameTypes| {
        let tools = Tools::find()?;
        let kind = match chosen.is_phone {
            true => Build::Phone,
            false => Build::Emulator,
        };
        let built = compile(app, &tools, PHONE.0, kind)?;
        let engine = built.join(ENGINE);
        if let Some(same_types) = same_types.filter(|_| !chosen.is_phone) {
            let library = built.join(format!("lib{}.so", app.library));
            let number = swaps.next(&engine);
            let swapped = number
                .and_then(|number| swap(app, || tools.adb_on(&id), &library, number, same_types()));
            match swapped {
                Ok(()) => return Ok(()),
                Err(problem) => println!("Restarting the app: {problem}"),
            }
        }
        swaps.restart(&engine);
        let project = project(app, &tools, &[PHONE], kind)?;
        gradle(&tools, &project, "assembleDebug")?;

        id = ready(&tools, &chosen.id)?;
        let adb = || tools.adb_on(&id);
        run(adb()
            .args(["install", "-r"])
            .arg(project.join("build/outputs/apk/debug/app-debug.apk")))?;
        if !chosen.is_phone {
            let empty = format!(
                "run-as {} sh -c 'rm -rf files/live; mkdir -p files/live'",
                app.id
            );
            run(adb().args(["shell", &empty]))?;
        }
        let now = output(adb().args(["shell", "date", "+%s.000"]))?;
        console.show(
            adb()
                .args(["logcat", "-v", "raw", "-T", now.trim()])
                .args(MESSAGES),
        )?;
        let activity = format!("{}/dev.natif.MainActivity", app.id);
        run(adb().args(["shell", "am", "start", "-n", &activity]))
    })
}

fn ready(tools: &Tools, wanted: &str) -> Result<String> {
    let mut device = find(devices()?, wanted)?;
    if !device.is_ready {
        let mut emulator = tools
            .emulator()
            .args(["-avd", wanted])
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .process_group(0)
            .spawn()?;
        while !device.is_ready {
            if emulator.try_wait()?.is_some() {
                return Err(format!("the emulator {wanted} could not start").into());
            }
            sleep(Duration::from_secs(1));
            device = find(devices()?, wanted)?;
        }
    }
    run(tools.adb().args(["-s", &device.id, "shell", WAIT_FOR_BOOT]))?;
    Ok(device.id)
}

pub fn build(app: &App, signed: bool, is_apk: bool) -> Result<PathBuf> {
    let tools = Tools::find()?;
    let project = project(app, &tools, &[PHONE, COMPUTER], Build::Store { signed })?;
    let (task, built, end) = match (is_apk, signed) {
        (false, _) => ("bundleRelease", "bundle/release/app-release.aab", "aab"),
        (true, true) => ("assembleRelease", "apk/release/app-release.apk", "apk"),
        (true, false) => (
            "assembleRelease",
            "apk/release/app-release-unsigned.apk",
            "apk",
        ),
    };
    gradle(&tools, &project, task)?;
    let output = app.dist().join(format!("{}.{end}", app.package));
    fs::create_dir_all(app.dist())?;
    fs::copy(project.join("build/outputs").join(built), &output)?;
    Ok(output)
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

#[derive(Clone, Copy, PartialEq)]
enum Build {
    Emulator,
    Phone,
    Store { signed: bool },
}

const ENGINE: &str = "libnatif_dylib.so";

fn compile(app: &App, tools: &Tools, target: &str, kind: Build) -> Result<PathBuf> {
    let target_dir = app.root.join("target/android");
    let variable = target.to_uppercase().replace('-', "_");
    let mut cargo = app.cargo("rustc", &target_dir);
    cargo.env(
        format!("CARGO_TARGET_{variable}_LINKER"),
        tools.linker(target),
    );
    let profile = if kind == Build::Emulator {
        live::prepare(&mut cargo, target);
        "debug"
    } else {
        cargo.args(["--lib", "--crate-type", "cdylib", "--target", target]);
        release(&mut cargo, kind != Build::Phone);
        "release"
    };
    run(&mut cargo)?;
    Ok(target_dir.join(target).join(profile))
}

fn swap(
    app: &App,
    adb: impl Fn() -> Command,
    library: &Path,
    number: usize,
    same_types: bool,
) -> Result {
    let shared = format!("/data/local/tmp/{}.so", app.id);
    output(adb().arg("push").arg(library).arg(&shared))?;
    let order = live::order(number, same_types);
    let script = format!(
        "cd files/live && cp {shared} {number}.so && echo {} > order && mv order next; for i in $(seq 250); do grep -qs \"^{number} \" answer && break; sleep 0.02; done; cat answer 2>/dev/null || true",
        order.trim()
    );
    let answer = output(adb().args(["shell", &format!("run-as {} sh -c '{script}'", app.id)]))?;
    live::check(&answer, number)
}

fn project(app: &App, tools: &Tools, targets: &[(&str, &str)], kind: Build) -> Result<PathBuf> {
    let target_dir = app.root.join("target/android");
    let name = match kind {
        Build::Store { .. } => "release",
        _ => "debug",
    };
    let project = target_dir.join("projects").join(&app.output).join(name);
    for folder in [
        "jni",
        "kotlin",
        "manifests",
        "res",
        "res/font",
        "res/xml",
        "res/drawable",
        "res/values",
        "res/values-night",
    ] {
        empty_folder(&project.join(folder))?;
    }

    empty_folder(&project.join("src").join(name))?;

    for (target, abi) in targets {
        let built = compile(app, tools, target, kind)?;
        let libraries = project.join("jni").join(abi);
        fs::create_dir_all(&libraries)?;
        fs::copy(
            built.join(format!("lib{}.so", app.library)),
            libraries.join("libapp.so"),
        )?;
        if kind == Build::Emulator {
            let rust = Command::new("rustc")
                .args(["--print", "target-libdir", "--target", target])
                .output()?;
            let rust = package::files(Path::new(String::from_utf8(rust.stdout)?.trim()), "so")?;
            copy_into(&libraries, &rust)?;
            copy_into(&libraries, &[built.join(ENGINE)])?;
        }
    }

    let (mut packages, manifests) = copy_packages(app, &project)?;
    if let Some(icon) = &app.icon {
        icons::android(icon, &project.join("res"))?;
    }
    let orientation = match app.orientation {
        Some(Orientation::Portrait) => r#"android:screenOrientation="portrait""#,
        Some(Orientation::Landscape) => r#"android:screenOrientation="sensorLandscape""#,
        None => "",
    };
    let launch = app.launch.as_ref();
    let launch = launch.map(|launch| icons::android_launch(launch, &project.join("res")));
    let launch = launch.transpose()?.unwrap_or_default();
    let ndk = tools.ndk.file_name().unwrap_or_default().to_string_lossy();
    let signing = match kind {
        Build::Store { signed: true } => "signingConfig = signingConfigs.getByName(\"release\")",
        _ => "",
    };
    let icon = match app.icon {
        Some(_) => "android:icon=\"@mipmap/icon\"",
        None => "",
    };
    let mut libraries: Vec<&str> = app.android.libraries.iter().map(|name| &**name).collect();
    let plugins = app.android.plugins.iter();
    let mut plugins: Vec<_> = plugins
        .map(|plugin| (&*plugin.id, &*plugin.version))
        .collect();
    let mut push = "";
    if app.push {
        if !app.android.files.contains_key("google-services.json") {
            return Err("push needs the google-services.json file of Firebase. Add it to files in [package.metadata.natif.android]".into());
        }
        if !plugins.iter().any(|(id, _)| *id == PUSH_PLUGIN.0) {
            plugins.push(PUSH_PLUGIN);
        }
        libraries.push(PUSH_LIBRARY);
        packages.insert_str(0, "startPush()\n    ");
        push = include_str!("../templates/push.xml");
        let code = include_str!("../../natif-android/kotlin/Push.kt");
        fs::write(project.join("kotlin/Push.kt"), code)?;
    }
    let libraries = libraries.into_iter();
    let libraries = libraries.map(|name| format!("implementation({})\n", quoted(name)));
    let plugins = plugins.into_iter().map(|(id, version)| {
        let (id, version) = (quoted(id), quoted(version));
        format!("id({id}) version {version}\n    ")
    });
    let (fonts, icons, images) = resources(app, &project.join("res"))?;
    let drawings = drawings(app, &project)?;
    let drawer = match drawings.is_empty() {
        true => "",
        false => "implementation(\"com.caverock:androidsvg-aar:1.4\")\n",
    };
    let languages = app.languages()?.into_iter();
    let languages =
        languages.map(|name| format!("<locale android:name=\"{}\" />\n    ", xml(&name)));
    let values = [
        ("name", android_text(&app.name)),
        ("icon", icon.into()),
        ("launch", launch),
        ("orientation", orientation.into()),
        ("links", links(app)?),
        ("id", quoted(&app.id)),
        ("build", app.build.to_string()),
        ("version", quoted(&app.version)),
        ("ndk", quoted(&ndk)),
        ("signing", signing.into()),
        ("permissions", permissions(app)),
        ("push", push.into()),
        ("languages", languages.collect()),
        ("libraries", libraries.collect::<String>() + drawer),
        ("drawings", drawings),
        ("plugins", plugins.collect()),
        ("packages", packages),
        ("manifests", manifests),
        ("fonts", fonts),
        ("icons", icons),
        ("images", images),
    ];
    let live = [("kotlin/Live.kt", LIVE)];
    let live = live.iter().filter(|_| kind == Build::Emulator);
    for (path, template) in FILES.iter().chain(live) {
        fs::write(project.join(path), fill(template, &values)?)?;
    }
    add_files(
        &app.android.files,
        &project.join("src").join(name),
        &project,
    )?;
    Ok(project)
}

fn copy_packages(app: &App, project: &Path) -> Result<(String, String)> {
    let (mut packages, mut manifests) = (String::new(), String::new());
    let mut owners = BTreeMap::new();
    for package in &app.packages {
        let name = &package.name;
        let files = package.files("android", "kt")?;
        let folder = project.join("kotlin").join(name);
        empty_folder(&folder)?;
        copy_into(&folder, &files)?;
        for file in &files {
            let code = fs::read_to_string(file)?;
            let line = code.lines().find_map(|line| line.strip_prefix("package "));
            let space = line.ok_or_else(|| format!("{} has no package", file.display()))?;
            let space = space.trim().to_string();
            let owner = owners.entry(space.clone()).or_insert(name);
            if *owner != name {
                return Err(
                    format!("{owner} and {name} both use the Kotlin package {space}").into(),
                );
            }
            if code.lines().any(|line| line.starts_with("val components")) {
                packages += &format!("native.add({space}.components)\n    ");
            }
            if file.file_name().is_some_and(|name| name == "Start.kt") {
                packages += &format!("{space}.start(native)\n    ");
            }
        }
        let manifest = package.native("android").join("AndroidManifest.xml");
        if manifest.is_file() {
            let path = format!("manifests/{name}.xml");
            fs::copy(manifest, project.join(&path))?;
            manifests += &format!(
                "variant.sources.manifests.addStaticManifestFile({})\n    ",
                quoted(&path)
            );
        }
    }
    Ok((packages, manifests))
}

fn drawings(app: &App, project: &Path) -> Result<String> {
    let drawings = assets::drawings(app)?;
    if !drawings.is_empty() {
        fs::write(project.join("kotlin/Drawing.kt"), DRAWING)?;
    }
    let mut names = vec![];
    for drawing in &drawings {
        let name = &drawing.picture.name;
        let known = names.iter().position(|(known, _)| known == name);
        let index = known.unwrap_or(names.len());
        let night = if drawing.picture.is_dark {
            "-night"
        } else {
            ""
        };
        let folder = project.join(format!("res/raw{night}"));
        fs::create_dir_all(&folder)?;
        fs::write(folder.join(format!("drawing_{index}.svg")), &drawing.svg)?;
        if known.is_none() {
            let size = format!("{}f, {}f", drawing.width, drawing.height);
            names.push((name.clone(), size));
        }
    }
    let names = names.iter().enumerate();
    Ok(names
        .map(|(index, (name, size))| {
            let id = format!("{}.R.raw.drawing_{index}", app.id);
            format!("{} to {{ Drawing(it, {id}, {size}) }}, ", quoted(name))
        })
        .collect())
}

fn resources(app: &App, folder: &Path) -> Result<(String, String, String)> {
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
    let mut names = vec![];
    for (image, file) in assets::images(app)? {
        let known = names.iter().position(|name| *name == image.name);
        let index = known.unwrap_or(names.len());
        let night = if image.is_dark { "-night" } else { "" };
        let density = ["mdpi", "xhdpi", "xxhdpi"][usize::from(image.density) - 1];
        let extension = file.extension().unwrap_or_default().to_string_lossy();
        let drawable = folder.join(format!("drawable{night}-{density}"));
        fs::create_dir_all(&drawable)?;
        fs::copy(&file, drawable.join(format!("image_{index}.{extension}")))?;
        if known.is_none() {
            names.push(image.name);
        }
    }
    let images = names
        .iter()
        .enumerate()
        .map(|(index, name)| format!("{} to {}.R.drawable.image_{index}, ", quoted(name), app.id));
    Ok((fonts, icons, images.collect()))
}

fn permissions(app: &App) -> String {
    let declared = app
        .permissions
        .keys()
        .flat_map(|permission| match permission {
            Permission::Camera => &["CAMERA"][..],
            Permission::Microphone => &["RECORD_AUDIO"],
            Permission::Location => &["ACCESS_COARSE_LOCATION", "ACCESS_FINE_LOCATION"],
            Permission::Notifications => &["POST_NOTIFICATIONS", "RECEIVE_BOOT_COMPLETED"],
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

fn folder(variable: &str, default: &str) -> PathBuf {
    std::env::var_os(variable).unwrap_or(default.into()).into()
}
