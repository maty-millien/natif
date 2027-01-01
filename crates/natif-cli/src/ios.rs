use std::collections::{BTreeMap, HashMap};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::thread::sleep;
use std::time::Duration;

use serde_json::{Map, Value, json};

use crate::app::{App, Orientation, Permission};
use crate::device::{Device, find};
use crate::live::{self, Swaps};
use crate::package::{self, add_files, merge, text};
use crate::template::{fill, quoted, xml};
use crate::{
    Console, HasSameTypes, Result, assets, check, copy_into, empty_folder, hash, icons, output,
    run, stop_if_any,
};

pub const CERTIFICATE: &str = "NATIF_IOS_CERTIFICATE";
pub const PROFILE: &str = "NATIF_IOS_PROFILE";
pub const DEVICE: &str = "aarch64-apple-ios";
pub const SIMULATOR: &str = "aarch64-apple-ios-sim";

const SIMULATOR_SYSTEM: &str = "arm64-apple-ios26.0-simulator";

const DEFAULTS: [&str; 6] = [
    "CFBundleDevelopmentRegion",
    "ITSAppUsesNonExemptEncryption",
    "UIDeviceFamily",
    "UILaunchScreen",
    "UIRequiredDeviceCapabilities",
    "UISupportedInterfaceOrientations",
];

pub fn devices() -> Result<Vec<Device>> {
    let mut devices = simulators()?;
    devices.extend(phones()?);
    Ok(devices)
}

pub fn simulators() -> Result<Vec<Device>> {
    let list = output(simctl().args(["list", "devices", "available", "--json"]))?;
    let list: serde_json::Value = serde_json::from_str(&list)?;
    let systems = list["devices"].as_object().into_iter().flatten();
    Ok(systems
        .filter(|(system, _)| system.contains("iOS"))
        .flat_map(|(_, devices)| package::list(devices))
        .map(|device| Device {
            name: text(&device["name"]),
            id: text(&device["udid"]),
            is_phone: false,
            is_ready: device["state"] == "Booted",
        })
        .collect())
}

fn phones() -> Result<Vec<Device>> {
    let list = output(
        devicectl()
            .args(["list", "devices", "--quiet"])
            .args(["--json-output", "/dev/stdout"]),
    )?;
    let list: serde_json::Value = serde_json::from_str(&list)?;
    let devices = package::list(&list["result"]["devices"]);
    Ok(devices
        .filter(|device| {
            let (hardware, connection) = (
                &device["hardwareProperties"],
                &device["connectionProperties"],
            );
            hardware["reality"] == "physical"
                && hardware["platform"] == "iOS"
                && connection["pairingState"] == "paired"
                && connection["tunnelState"] != "unavailable"
        })
        .map(|device| Device {
            name: text(&device["deviceProperties"]["name"]),
            id: text(&device["hardwareProperties"]["udid"]),
            is_phone: true,
            is_ready: true,
        })
        .collect())
}

pub fn launcher(
    app: &App,
    wanted: Option<&str>,
) -> Result<impl FnMut(&App, HasSameTypes) -> Result + use<>> {
    let device = match wanted.map(String::from).or(std::env::var("DEVICE").ok()) {
        Some(wanted) => find(devices()?, &wanted)?,
        None => {
            let (booted, others): (Vec<_>, Vec<_>) = simulators()?
                .into_iter()
                .partition(|device| device.is_ready);
            match booted.into_iter().next() {
                Some(device) => device,
                None => find(others, "iPhone 17")?,
            }
        }
    };
    if device.is_phone {
        let problems = check::rust_problem(DEVICE).into_iter();
        stop_if_any(problems.chain(team_problem(app)).collect())?;
    }
    let (mut console, mut swaps) = (Console::default(), Swaps::default());
    Ok(move |app: &App, same_types: HasSameTypes| {
        let id = device.id.as_str();
        if device.is_phone {
            let bundle = sign(app, &bundle(app, DEVICE, false)?, id)?;
            run(devicectl()
                .args(["device", "install", "app", "--quiet", "--device", id])
                .arg(bundle))?;
            return console.show(
                devicectl()
                    .args(["device", "process", "launch", "--quiet", "--console"])
                    .args(["--terminate-existing", "--device", id, &app.id]),
            );
        }
        let (library, engine) = compile(app)?;
        if let Some(same_types) = same_types {
            let number = swaps.next(&engine);
            let swapped = number.and_then(|number| swap(app, id, &library, number, same_types()));
            match swapped {
                Ok(()) => return Ok(()),
                Err(problem) => println!("Restarting the app: {problem}"),
            }
        }
        swaps.restart(&engine);
        let bundle = bundle(app, SIMULATOR, false)?;
        output(simctl().args(["bootstatus", id, "-b"]))?;
        if console.0.is_none() {
            run(Command::new("open").args(["-a", "DeviceHub"]))?;
        }
        run(simctl().args(["install", id]).arg(&bundle))?;
        console.show(simctl().args([
            "launch",
            "--console-pty",
            "--terminate-running-process",
            id,
            &app.id,
        ]))
    })
}

fn compile(app: &App) -> Result<(PathBuf, PathBuf)> {
    let target_dir = app.root.join("target/ios");
    let mut cargo = app.cargo("rustc", &target_dir);
    live::prepare(&mut cargo, SIMULATOR);
    run(cargo.env("IPHONEOS_DEPLOYMENT_TARGET", "26.0"))?;
    let built = target_dir.join(SIMULATOR).join("debug");
    Ok((
        built.join(format!("lib{}.dylib", app.library)),
        built.join("libnatif_dylib.dylib"),
    ))
}

fn swap(app: &App, id: &str, library: &Path, number: usize, same_types: bool) -> Result {
    let installed = output(simctl().args(["get_app_container", id, &app.id]))?;
    let folder = Path::new(installed.trim()).join("live");
    fs::copy(library, folder.join(format!("{number}.so")))?;
    fs::write(folder.join("order"), live::order(number, same_types))?;
    fs::rename(folder.join("order"), folder.join("next"))?;
    let mut answer = String::new();
    for _ in 0..250 {
        sleep(Duration::from_millis(20));
        answer = fs::read_to_string(folder.join("answer")).unwrap_or_default();
        if answer.starts_with(&format!("{number} ")) {
            break;
        }
    }
    live::check(&answer, number)
}

fn link(links: &[String], target_dir: &Path, program: &Path) -> Result {
    let code = target_dir.join("main.c");
    fs::write(&code, include_str!("../templates/main.c"))?;
    let rust =
        output(Command::new("rustc").args(["--print", "target-libdir", "--target", SIMULATOR]))?;
    run(Command::new("xcrun")
        .args(["--sdk", "iphonesimulator", "clang"])
        .args(["-target", SIMULATOR_SYSTEM])
        .arg(code)
        .args(links)
        .arg(format!("-Wl,-rpath,{}", rust.trim()))
        .arg("-o")
        .arg(program))
}

fn sign(app: &App, bundle: &Path, device: &str) -> Result<PathBuf> {
    let folder = app.root.join("target/ios/signing").join(&app.output);
    let project = folder.join("App.xcodeproj");
    empty_folder(&folder)?;
    fs::create_dir(&project)?;
    fs::write(
        project.join("project.pbxproj"),
        include_str!("../templates/project.pbxproj"),
    )?;
    let entitlements = folder.join("app.entitlements");
    plist::to_file_xml(&entitlements, &declared(app, false)?)?;
    let team = app.team.as_deref().unwrap_or_default();
    let setting = |name: &str, value: &Path| format!("{name}={}", value.display());
    run(Command::new("xcodebuild")
        .current_dir(&folder)
        .args(["-quiet", "-scheme", "App", "-derivedDataPath", "build"])
        .args(["-destination", &format!("id={device}")])
        .args(["-allowProvisioningUpdates", "-allowProvisioningDeviceRegistration"])
        .arg(format!("DEVELOPMENT_TEAM={team}"))
        .arg(format!("PRODUCT_BUNDLE_IDENTIFIER={}", app.id))
        .arg(format!("PRODUCT_NAME={}", app.package))
        .arg(setting("INFOPLIST_FILE", &bundle.join("Info.plist")))
        .arg(setting("CODE_SIGN_ENTITLEMENTS", &entitlements))
        .arg(setting("NATIF_BUNDLE", bundle))
        .arg("build"))
    .map_err(|_| {
        format!("the app could not be signed for the phone, see the error above. Check that the phone is unlocked, and that the Apple account of the team {team} is in Xcode, under Settings, Accounts")
    })?;
    Ok(folder
        .join("build/Build/Products/Debug-iphoneos")
        .join(format!("{}.app", app.package)))
}

pub fn build(app: &App, signed: bool) -> Result<PathBuf> {
    let bundle = bundle(app, DEVICE, true)?;
    if !signed {
        return Ok(bundle);
    }
    let folder = app.dist().join("ios");
    let entitlements = folder.join("app.entitlements");
    fs::copy(
        std::env::var(PROFILE)?,
        bundle.join("embedded.mobileprovision"),
    )?;
    plist::to_file_xml(&entitlements, &rights(app, true)?)?;
    let certificate = certificate(app)?;
    let sign = || {
        let mut codesign = Command::new("codesign");
        codesign.args(["--force", "--timestamp=none", "--sign", &certificate]);
        codesign
    };
    if let Ok(frameworks) = fs::read_dir(bundle.join("Frameworks")) {
        for framework in frameworks {
            run(sign().arg(framework?.path()))?;
        }
    }
    run(sign().arg("--entitlements").arg(&entitlements).arg(&bundle))?;

    let ipa = folder.join(format!("{}.ipa", app.package));
    run(Command::new("zip")
        .current_dir(&folder)
        .args(["--quiet", "--recurse-paths", "--symlinks"])
        .arg(&ipa)
        .arg("Payload"))?;
    Ok(ipa)
}

pub fn signing_problems(app: &App) -> Vec<String> {
    let errors = [certificate(app).err(), profile_problem(app).err()];
    team_problem(app)
        .into_iter()
        .chain(errors.into_iter().flatten().map(|error| error.to_string()))
        .collect()
}

fn team_problem(app: &App) -> Option<String> {
    let problem = "the Apple team: set team in [package.metadata.natif]";
    app.team.is_none().then(|| problem.into())
}

fn certificate(app: &App) -> Result<String> {
    let name = std::env::var(CERTIFICATE).unwrap_or("Apple Distribution".into());
    let team = app.team.as_deref().unwrap_or_default();
    output(Command::new("security").args(["find-identity", "-v", "-p", "codesigning"]))?
        .lines()
        .find(|line| line.contains(&name) && line.contains(team))
        .and_then(|line| line.split_whitespace().nth(1))
        .map(String::from)
        .ok_or(format!("the certificate \"{name}\": install it in the Keychain, or set {CERTIFICATE} to the name of another one").into())
}

fn profile_problem(app: &App) -> Result {
    let path = std::env::var(PROFILE).map_err(|_| {
        format!("the App Store profile: set {PROFILE} to the path of the .mobileprovision file")
    })?;
    let content = output(Command::new("security").args(["cms", "-D", "-i", &path]))?;
    let profile = plist::Value::from_reader_xml(content.as_bytes())?;
    let profile = profile.as_dictionary().ok_or("the profile is empty")?;
    let granted = |key: &str| {
        let rights = profile.get("Entitlements")?.as_dictionary()?;
        rights.get(key)
    };
    let id = format!("{}.{}", app.team.as_deref().unwrap_or_default(), app.id);
    let expires = profile
        .get("ExpirationDate")
        .and_then(plist::Value::as_date);
    let declared = declared(app, true)?;
    let mut names = declared.as_object().into_iter().flat_map(Map::keys);
    let problem =
        if granted("application-identifier").and_then(plist::Value::as_string) != Some(&id) {
            format!("is not for {id}")
        } else if expires
            .is_none_or(|date| std::time::SystemTime::from(date) < std::time::SystemTime::now())
        {
            "has expired".into()
        } else if profile.contains_key("ProvisionedDevices") {
            "is not an App Store profile".into()
        } else if let Some(name) = names.find(|name| granted(name).is_none()) {
            format!("does not allow {name}")
        } else {
            return Ok(());
        };
    Err(format!("a valid profile: {path} {problem}").into())
}

fn rights(app: &App, release: bool) -> Result<Value> {
    let team = app.team.as_deref().unwrap_or("SIMULATOR0");
    let id = format!("{team}.{}", app.id);
    let mut rights = json!({
        "application-identifier": id,
        "com.apple.developer.team-identifier": team,
        "keychain-access-groups": [id],
    });
    let declared = declared(app, release)?;
    add_settings(&mut rights, declared.as_object().unwrap(), "entitlements")?;
    Ok(rights)
}

fn declared(app: &App, release: bool) -> Result<Value> {
    let links = app.domains.iter().map(|name| format!("applinks:{name}"));
    let links: Vec<_> = links.collect();
    let mut rights = match links.is_empty() {
        true => json!({}),
        false => json!({ "com.apple.developer.associated-domains": links }),
    };
    if app.push {
        let server = if release { "production" } else { "development" };
        rights["aps-environment"] = server.into();
    }
    add_settings(&mut rights, &app.ios.entitlements, "entitlements")?;
    Ok(rights)
}

fn add_settings(base: &mut Value, added: &Map<String, Value>, setting: &str) -> Result {
    merge(base, &json!(added), "", &|name| {
        let name = name.trim_start_matches('/');
        Err(format!("natif already sets {name}: remove it from ios.{setting}").into())
    })
}

fn bundle(app: &App, target: &str, release: bool) -> Result<PathBuf> {
    let target_dir = app.root.join("target/ios");
    let (folder, profile) = if release {
        (app.dist().join("ios"), "release")
    } else {
        (target_dir.join("run").join(&app.output), "debug")
    };
    let sdk = match target {
        DEVICE => "iphoneos",
        _ => "iphonesimulator",
    };
    empty_folder(&folder)?;
    let bundle = folder.join("Payload").join(format!("{}.app", app.package));
    fs::create_dir_all(&bundle)?;

    let components = target_dir.join("components").join(target);
    let modules = modules(app, &target_dir.join("modules").join(&app.output))?;
    let mut links = if app.ios.packages.is_empty() {
        compile_swift(&modules, sdk, &components)?
    } else {
        build_packages(app, &modules, sdk, &components, &folder, &bundle)?
    };
    if target == SIMULATOR {
        let entitlements = target_dir.join(format!("{}.entitlements", app.output));
        plist::to_file_xml(&entitlements, &rights(app, false)?)?;
        links.push(format!(
            "-Wl,-sectcreate,__TEXT,__entitlements,{}",
            entitlements.display()
        ));
        link(&links, &target_dir, &bundle.join(&app.package))?;
        fs::create_dir(bundle.join("live"))?;
        fs::copy(compile(app)?.0, bundle.join("live/0.so"))?;
        return finish(app, release, sdk, &folder, &bundle);
    }
    let mut cargo = app.cargo("rustc", &target_dir);
    cargo.env("IPHONEOS_DEPLOYMENT_TARGET", "26.0").args([
        "--bin",
        &app.package,
        "--target",
        target,
    ]);
    if release {
        crate::app::release(&mut cargo, true);
        cargo
            .env("CARGO_PROFILE_RELEASE_SPLIT_DEBUGINFO", "packed")
            .env("CARGO_PROFILE_RELEASE_STRIP", "symbols");
    }
    let links = links.iter().map(|link| format!("-Clink-arg={link}"));
    run(cargo.arg("--").args(links))?;
    let binary = target_dir.join(target).join(profile).join(&app.package);
    fs::copy(&binary, bundle.join(&app.package))?;
    if release {
        run(Command::new("cp")
            .arg("-R")
            .arg(binary.with_extension("dSYM"))
            .arg(&folder))?;
    }
    finish(app, release, sdk, &folder, &bundle)
}

fn finish(app: &App, release: bool, sdk: &str, folder: &Path, bundle: &Path) -> Result<PathBuf> {
    fs::write(
        bundle.join("PrivacyInfo.xcprivacy"),
        include_str!("../templates/PrivacyInfo.xcprivacy"),
    )?;
    let info = info(app, release, sdk, folder, bundle)?;
    plist::to_file_binary(bundle.join("Info.plist"), &info)?;
    add_files(&app.ios.files, bundle, bundle)?;
    Ok(bundle.into())
}

struct Module {
    name: String,
    files: Vec<PathBuf>,
    uses: Vec<String>,
}

fn modules(app: &App, folder: &Path) -> Result<Vec<Module>> {
    let support = "Natif".to_string();
    let (mut modules, mut imports, mut starts) = (vec![], String::new(), String::new());
    for package in &app.packages {
        let files = package.files("ios", "swift")?;
        if files.is_empty() {
            continue;
        }
        let name = match package.name == app.package {
            true => "Components".into(),
            false => format!("Extension_{}", package.name.replace('-', "_")),
        };
        if files.iter().any(|file| file.ends_with("Start.swift")) {
            imports += &format!("import {name}\n");
            starts += &format!("{name}.start(Native.shared)\n        ");
        }
        modules.push(Module {
            name,
            files,
            uses: vec![support.clone()],
        });
    }
    if modules.is_empty() {
        return Ok(modules);
    }
    views(&modules)?;
    let written = |name: &str, code: &str| {
        let file = folder.join(name);
        fs::write(&file, code).map(|()| vec![file])
    };
    empty_folder(folder)?;
    let start = fill(
        include_str!("../templates/Start.swift"),
        &[("imports", imports), ("starts", starts)],
    )?;
    let uses = modules.iter().map(|module| module.name.clone());
    modules.push(Module {
        name: "NatifStart".into(),
        files: written("Start.swift", &start)?,
        uses: uses.chain([support.clone()]).collect(),
    });
    let native = include_str!("../../natif-ios/swift/Native.swift");
    modules.insert(
        0,
        Module {
            name: support,
            files: written("Native.swift", native)?,
            uses: vec![],
        },
    );
    Ok(modules)
}

fn views(modules: &[Module]) -> Result {
    let mut owners = HashMap::new();
    for module in modules {
        for file in &module.files {
            let code = fs::read_to_string(file)?;
            for name in code.split("@objc(Natif").skip(1) {
                let name = name.split(')').next().unwrap_or_default().to_string();
                if let Some(other) = owners.insert(name.clone(), file) {
                    let (other, file) = (other.display(), file.display());
                    return Err(format!("{other} and {file} both define @objc(Natif{name})").into());
                }
            }
        }
    }
    Ok(())
}

fn compile_swift(modules: &[Module], sdk: &str, folder: &Path) -> Result<Vec<String>> {
    if modules.is_empty() {
        return Ok(vec![]);
    }
    let target = match sdk {
        "iphoneos" => "arm64-apple-ios26.0",
        _ => SIMULATOR_SYSTEM,
    };
    let path = output(Command::new("xcrun").args(["--sdk", sdk, "--show-sdk-path"]))?;
    let mut links = vec![format!("-L{}/usr/lib/swift", path.trim())];
    for Module { name, files, .. } in modules {
        let code = files.iter().map(fs::read);
        let code = code.collect::<std::io::Result<Vec<_>>>()?.concat();
        let library = folder.join(format!("{name}-{}.a", hash(&code)));
        run(Command::new("xcrun")
            .args(["--sdk", sdk, "swiftc", "-target", target, "-O", "-g"])
            .args(["-emit-library", "-static", "-parse-as-library"])
            .args(["-module-name", name, "-emit-module", "-emit-module-path"])
            .arg(folder.join(format!("{name}.swiftmodule")))
            .arg("-I")
            .arg(folder)
            .arg("-o")
            .arg(&library)
            .args(files))?;
        links.push(format!("-Wl,-force_load,{}", library.display()));
    }
    Ok(links)
}

fn build_packages(
    app: &App,
    modules: &[Module],
    sdk: &str,
    components: &Path,
    folder: &Path,
    bundle: &Path,
) -> Result<Vec<String>> {
    let mut packages = BTreeMap::new();
    let mut products = String::new();
    for package in &app.ios.packages {
        let (url, version) = (quoted(&package.url), quoted(&package.version));
        packages.insert(url, version);
        let name = package.url.trim_end_matches('/').rsplit('/').next();
        let name = quoted(name.unwrap_or_default().trim_end_matches(".git"));
        for product in &package.products {
            let product = format!(".product(name: {}, package: {name}), ", quoted(product));
            if !products.contains(&product) {
                products += &product;
            }
        }
    }
    let packages = packages.iter();
    let packages =
        packages.map(|(url, version)| format!(".package(url: {url}, exact: {version}), "));
    let names = modules.iter().map(|module| quoted(&module.name) + ", ");
    let targets = modules.iter().map(|module| {
        let name = quoted(&module.name);
        let uses: String = module.uses.iter().map(|name| quoted(name) + ", ").collect();
        format!(".target(name: {name}, dependencies: [{uses}{products}]), ")
    });
    let manifest = fill(
        include_str!("../templates/Package.swift"),
        &[
            ("packages", packages.collect()),
            ("names", names.collect()),
            ("targets", targets.collect()),
        ],
    )?;
    let project = components.join(hash(manifest.as_bytes()));
    empty_folder(&project.join("Sources"))?;
    fs::write(project.join("Package.swift"), manifest)?;
    for module in modules {
        let sources = project.join("Sources").join(&module.name);
        fs::create_dir(&sources)?;
        copy_into(&sources, &module.files)?;
    }
    let destination = match sdk {
        "iphoneos" => "generic/platform=iOS",
        _ => "generic/platform=iOS Simulator",
    };
    run(Command::new("xcodebuild")
        .current_dir(&project)
        .args([
            "-quiet",
            "-scheme",
            "Components",
            "-configuration",
            "Release",
        ])
        .args(["-destination", destination, "-derivedDataPath", "build"])
        .args(["ARCHS=arm64", "CODE_SIGNING_ALLOWED=NO", "build"]))?;
    let built = project
        .join("build/Build/Products")
        .join(format!("Release-{sdk}"));
    let frameworks = built.join("PackageFrameworks");
    copy_all(&built, "bundle", bundle)?;
    copy_all(&built, "dSYM", folder)?;
    copy_all(&frameworks, "framework", &bundle.join("Frameworks"))?;
    Ok(vec![
        format!("-F{}", frameworks.display()),
        "-Wl,-needed_framework,Components".into(),
        "-Wl,-rpath,@executable_path/Frameworks".into(),
    ])
}

fn copy_all(from: &Path, extension: &str, to: &Path) -> Result {
    fs::create_dir_all(to)?;
    for entry in fs::read_dir(from)? {
        let path = entry?.path();
        if path.extension().is_some_and(|end| end == extension) {
            run(Command::new("rsync")
                .args(["-aL", "--exclude=Headers", "--exclude=Modules"])
                .args([path.as_path(), to]))?;
        }
    }
    Ok(())
}

fn info(app: &App, release: bool, sdk: &str, folder: &Path, bundle: &Path) -> Result<Value> {
    let text = fill(
        include_str!("../templates/Info.plist"),
        &[
            ("package", xml(&app.package)),
            ("id", xml(&app.id)),
            ("name", xml(&app.name)),
            ("version", xml(&app.version)),
            ("build", app.build.to_string()),
        ],
    )?;
    let mut info: Map<String, Value> = plist::from_bytes(text.as_bytes())?;
    info.retain(|name, _| !DEFAULTS.contains(&name.as_str()) || !app.ios.plist.contains_key(name));
    if let Some(scheme) = &app.scheme {
        let link = json!([{ "CFBundleURLSchemes": [scheme] }]);
        info.insert("CFBundleURLTypes".into(), link);
    }
    let languages = app.languages()?;
    if let Some(region) = info.get_mut("CFBundleDevelopmentRegion")
        && !languages.iter().any(|language| language == "en")
    {
        *region = languages[0].as_str().into();
    }
    info.insert("CFBundleLocalizations".into(), languages.into());
    for (permission, reason) in &app.permissions {
        let key = match permission {
            Permission::Camera => "NSCameraUsageDescription",
            Permission::Microphone => "NSMicrophoneUsageDescription",
            Permission::Location => "NSLocationWhenInUseUsageDescription",
            Permission::Notifications => continue,
        };
        info.insert(key.into(), reason.as_str().into());
    }
    let mut fonts = vec![];
    for font in assets::fonts(app)? {
        let name = font.file.file_name().unwrap_or_default();
        fs::copy(&font.file, bundle.join(name))?;
        fonts.push(Value::from(name.to_string_lossy().into_owned()));
    }
    if !fonts.is_empty() {
        info.insert("UIAppFonts".into(), Value::Array(fonts));
    }
    let images = bundle.join("images");
    fs::create_dir_all(&images)?;
    for (image, file) in assets::images(app)? {
        let end = if image.is_dark { "-dark" } else { "" };
        let name = format!("{}@{}x{end}", image.name, image.density);
        fs::copy(file, images.join(name))?;
    }
    if let Some(orientation) = app.orientation {
        let sides: &[&str] = match orientation {
            Orientation::Portrait => &["Portrait"],
            Orientation::Landscape => &["LandscapeLeft", "LandscapeRight"],
        };
        let sides = sides
            .iter()
            .map(|side| format!("UIInterfaceOrientation{side}"));
        let name = "UISupportedInterfaceOrientations";
        if let Some(all) = info.insert(name.into(), sides.collect()) {
            info.insert(format!("{name}~ipad"), all);
        }
    }
    if let Some(launch) = &app.launch {
        let mut screen = json!({ "UIColorName": icons::LAUNCH });
        if launch.image.is_some() {
            screen["UIImageName"] = icons::LAUNCH.into();
        }
        info.insert("UILaunchScreen".into(), screen);
    }
    info.extend(compile_icons(app, sdk, folder, bundle)?);
    if release {
        info.extend(tool_versions()?);
    } else {
        let local = json!({ "NSAllowsLocalNetworking": true });
        info.insert("NSAppTransportSecurity".into(), local);
    }
    let mut info = Value::Object(info);
    add_settings(&mut info, &app.ios.plist, "plist")?;
    Ok(info)
}

fn compile_icons(app: &App, sdk: &str, folder: &Path, bundle: &Path) -> Result<Map<String, Value>> {
    let (icons, drawings) = (assets::icons(app)?, assets::drawings(app)?);
    let has_settings = app.icon.is_some() || app.launch.is_some();
    if !has_settings && icons.is_empty() && drawings.is_empty() {
        return Ok(Map::new());
    }
    let catalog = folder.join("Assets.xcassets");
    let partial = folder.join("icon.plist");
    let mut actool = Command::new("xcrun");
    actool.arg("actool");
    if let Some(icon) = &app.icon {
        icons::ios(icon, &catalog)?;
        actool.args(["--app-icon", "AppIcon"]);
    }
    if let Some(launch) = &app.launch {
        icons::ios_launch(launch, &catalog)?;
    }
    for name in drawings.iter().filter(|drawing| !drawing.picture.is_dark) {
        let name = &name.picture.name;
        let set = catalog.join(format!("image-{name}.imageset"));
        fs::create_dir_all(&set)?;
        let mut files = vec![];
        for drawing in drawings
            .iter()
            .filter(|drawing| drawing.picture.name == *name)
        {
            let mut file = json!({ "filename": "light.svg", "idiom": "universal" });
            if drawing.picture.is_dark {
                file["filename"] = "dark.svg".into();
                file["appearances"] = json!([{ "appearance": "luminosity", "value": "dark" }]);
            }
            fs::write(set.join(text(&file["filename"])), &drawing.svg)?;
            files.push(file);
        }
        let contents = json!({
            "images": files,
            "info": { "author": "natif", "version": 1 },
            "properties": {
                "preserves-vector-representation": true,
                "template-rendering-intent": "original",
            },
        });
        fs::write(set.join("Contents.json"), contents.to_string())?;
    }
    for icon in icons {
        let set = catalog.join(format!("{}.imageset", icon.name));
        fs::create_dir_all(&set)?;
        fs::write(set.join("icon.svg"), icon.svg())?;
        fs::write(
            set.join("Contents.json"),
            include_str!("../templates/icon.json"),
        )?;
    }
    output(
        actool
            .args(["--platform", sdk, "--minimum-deployment-target", "26.0"])
            .args(["--target-device", "iphone", "--target-device", "ipad"])
            .arg("--output-partial-info-plist")
            .arg(&partial)
            .arg("--compile")
            .args([bundle, &catalog]),
    )?;
    Ok(plist::from_file(partial)?)
}

fn tool_versions() -> Result<Map<String, Value>> {
    let sdk = |option| output(Command::new("xcrun").args(["--sdk", "iphoneos", option]));
    let (version, sdk_build) = (sdk("--show-sdk-version")?, sdk("--show-sdk-build-version")?);
    let xcode = output(Command::new("xcodebuild").arg("-version"))?;
    let mut words = xcode.split_whitespace().skip(1).step_by(3);
    let (number, xcode_build) = (
        words.next().unwrap_or_default(),
        words.next().unwrap_or_default(),
    );
    let mac = output(Command::new("sw_vers").arg("-buildVersion"))?;
    let digits = format!("{:0<4}", number.replace('.', ""));
    let name = format!("iphoneos{}", version.trim());
    let versions = [
        ("DTPlatformName", "iphoneos"),
        ("DTPlatformVersion", version.trim()),
        ("DTPlatformBuild", sdk_build.trim()),
        ("DTSDKName", &name),
        ("DTSDKBuild", sdk_build.trim()),
        ("DTXcode", &digits),
        ("DTXcodeBuild", xcode_build),
        ("DTCompiler", "com.apple.compilers.llvm.clang.1_0"),
        ("BuildMachineOSBuild", mac.trim()),
    ];
    let versions = versions.map(|(name, value)| (name.to_string(), value.into()));
    Ok(versions.into_iter().collect())
}

fn simctl() -> Command {
    let mut command = Command::new("xcrun");
    command.arg("simctl");
    command
}

fn devicectl() -> Command {
    let mut command = Command::new("xcrun");
    command.arg("devicectl");
    command
}
