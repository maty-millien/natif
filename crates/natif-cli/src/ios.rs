use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use plist::{Dictionary, Value};

use crate::app::{App, Permission};
use crate::template::{fill, quoted, xml};
use crate::{Result, assets, empty_folder, hash, icons, output, run};

pub const CERTIFICATE: &str = "NATIF_IOS_CERTIFICATE";
pub const PROFILE: &str = "NATIF_IOS_PROFILE";
pub const DEVICE: &str = "aarch64-apple-ios";
pub const SIMULATOR: &str = "aarch64-apple-ios-sim";

pub fn launch(app: &App) -> Result {
    let bundle = bundle(app, false)?;
    if !output(simctl().args(["list", "devices", "booted"]))?.contains("Booted") {
        let device = std::env::var("DEVICE").unwrap_or("iPhone 17".into());
        run(simctl().args(["boot", &device]))?;
    }
    run(simctl().args(["bootstatus", "booted"]))?;
    run(Command::new("open").args(["-a", "DeviceHub"]))?;
    run(simctl().args(["install", "booted"]).arg(&bundle))?;
    run(simctl().args(["launch", "--terminate-running-process", "booted", &app.id]))
}

pub fn build(app: &App, signed: bool) -> Result<PathBuf> {
    let bundle = bundle(app, true)?;
    if !signed {
        return Ok(bundle);
    }
    let folder = app.dist().join("ios");
    let entitlements = folder.join("app.entitlements");
    fs::copy(
        std::env::var(PROFILE)?,
        bundle.join("embedded.mobileprovision"),
    )?;
    Value::Dictionary(rights(app)).to_file_xml(&entitlements)?;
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
    let certificate = certificate(app).err();
    let profile = profile_problem(app).err();
    let team = app
        .team
        .is_none()
        .then(|| "the Apple team: set team in [package.metadata.natif]".into());
    let errors = [certificate, profile];
    team.into_iter()
        .chain(errors.into_iter().flatten().map(|error| error.to_string()))
        .collect()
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
    let profile = Value::from_reader_xml(content.as_bytes())?;
    let profile = profile.as_dictionary().ok_or("the profile is empty")?;
    let granted = |key: &str| {
        let rights = profile.get("Entitlements")?.as_dictionary()?;
        rights.get(key)
    };
    let id = format!("{}.{}", app.team.as_deref().unwrap_or_default(), app.id);
    let expires = profile.get("ExpirationDate").and_then(Value::as_date);
    let problem = if granted("application-identifier").and_then(Value::as_string) != Some(&id) {
        format!("is not for {id}")
    } else if expires
        .is_none_or(|date| std::time::SystemTime::from(date) < std::time::SystemTime::now())
    {
        "has expired".into()
    } else if profile.contains_key("ProvisionedDevices") {
        "is not an App Store profile".into()
    } else if !app.domains.is_empty() && granted("com.apple.developer.associated-domains").is_none()
    {
        "does not allow Associated Domains, which domains needs".into()
    } else {
        return Ok(());
    };
    Err(format!("a valid profile: {path} {problem}").into())
}

fn rights(app: &App) -> Dictionary {
    let team = app.team.as_deref().unwrap_or("SIMULATOR0");
    let id = Value::from(format!("{team}.{}", app.id));
    let mut rights = Dictionary::from_iter([
        ("application-identifier", id.clone()),
        ("com.apple.developer.team-identifier", team.into()),
        ("keychain-access-groups", Value::Array(vec![id])),
    ]);
    if !app.domains.is_empty() {
        let domains = app
            .domains
            .iter()
            .map(|name| format!("applinks:{name}").into());
        rights.insert(
            "com.apple.developer.associated-domains".into(),
            Value::Array(domains.collect()),
        );
    }
    rights
}

fn bundle(app: &App, release: bool) -> Result<PathBuf> {
    let target_dir = app.root.join("target/ios");
    let (folder, target, profile, sdk) = if release {
        (app.dist().join("ios"), DEVICE, "release", "iphoneos")
    } else {
        let folder = target_dir.join("run").join(&app.package);
        (folder, SIMULATOR, "debug", "iphonesimulator")
    };
    empty_folder(&folder)?;
    let bundle = folder.join("Payload").join(format!("{}.app", app.package));
    fs::create_dir_all(&bundle)?;

    let mut cargo = app.cargo("rustc", &target_dir);
    cargo.env("IPHONEOS_DEPLOYMENT_TARGET", "26.0").args([
        "--bin",
        &app.package,
        "--target",
        target,
    ]);
    let components = target_dir.join("components").join(target);
    let mut links = if app.ios.packages.is_empty() {
        compile_swift(app, sdk, &components)?
    } else {
        build_packages(app, sdk, &components, &folder, &bundle)?
    };
    if release {
        crate::app::release(&mut cargo, true);
        cargo
            .env("CARGO_PROFILE_RELEASE_SPLIT_DEBUGINFO", "packed")
            .env("CARGO_PROFILE_RELEASE_STRIP", "symbols");
    } else {
        let entitlements = target_dir.join(format!("{}.entitlements", app.package));
        Value::Dictionary(rights(app)).to_file_xml(&entitlements)?;
        links.push(format!(
            "-Wl,-sectcreate,__TEXT,__entitlements,{}",
            entitlements.display()
        ));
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

    fs::write(
        bundle.join("PrivacyInfo.xcprivacy"),
        include_str!("../templates/PrivacyInfo.xcprivacy"),
    )?;
    info(app, release, sdk, &folder, &bundle)?.to_file_binary(bundle.join("Info.plist"))?;
    Ok(bundle)
}

fn compile_swift(app: &App, sdk: &str, folder: &Path) -> Result<Vec<String>> {
    let files = app.files("src/native/ios", "swift")?;
    if files.is_empty() {
        return Ok(vec![]);
    }
    empty_folder(folder)?;
    let code = files
        .iter()
        .map(fs::read)
        .collect::<std::io::Result<Vec<_>>>()?;
    let library = folder.join(format!("{}.a", hash(&code.concat())));
    let target = match sdk {
        "iphoneos" => "arm64-apple-ios26.0",
        _ => "arm64-apple-ios26.0-simulator",
    };
    run(Command::new("xcrun")
        .args(["--sdk", sdk, "swiftc", "-target", target, "-O", "-g"])
        .args(["-emit-library", "-static", "-parse-as-library"])
        .args(["-module-name", "Components", "-o"])
        .arg(&library)
        .args(files))?;
    let sdk = output(Command::new("xcrun").args(["--sdk", sdk, "--show-sdk-path"]))?;
    Ok(vec![
        format!("-Wl,-force_load,{}", library.display()),
        format!("-L{}/usr/lib/swift", sdk.trim()),
    ])
}

fn build_packages(
    app: &App,
    sdk: &str,
    components: &Path,
    folder: &Path,
    bundle: &Path,
) -> Result<Vec<String>> {
    let (mut packages, mut products) = (String::new(), String::new());
    for package in &app.ios.packages {
        let (url, version) = (quoted(&package.url), quoted(&package.version));
        packages += &format!(".package(url: {url}, exact: {version}), ");
        let name = package.url.trim_end_matches('/').rsplit('/').next();
        let name = quoted(name.unwrap_or_default().trim_end_matches(".git"));
        for product in &package.products {
            let product = quoted(product);
            products += &format!(".product(name: {product}, package: {name}), ");
        }
    }
    let manifest = fill(
        include_str!("../templates/Package.swift"),
        &[("packages", packages), ("products", products)],
    )?;
    let project = components.join(hash(manifest.as_bytes()));
    empty_folder(&project.join("Sources"))?;
    fs::write(project.join("Package.swift"), manifest)?;
    for file in app.files("src/native/ios", "swift")? {
        fs::copy(
            &file,
            project.join("Sources").join(file.file_name().unwrap()),
        )?;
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
    let mut info: Dictionary = plist::from_bytes(text.as_bytes())?;
    if let Some(scheme) = &app.scheme {
        let schemes = Value::Array(vec![scheme.as_str().into()]);
        let link = Dictionary::from_iter([("CFBundleURLSchemes", schemes)]);
        info.insert("CFBundleURLTypes".into(), Value::Array(vec![link.into()]));
    }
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
    info.extend(compile_icons(app, sdk, folder, bundle)?);
    info.extend(app.ios.plist.clone());
    if release {
        info.extend(tool_versions()?);
    } else {
        let local = Dictionary::from_iter([("NSAllowsLocalNetworking", true)]);
        info.insert("NSAppTransportSecurity".into(), local.into());
    }
    Ok(info.into())
}

fn compile_icons(app: &App, sdk: &str, folder: &Path, bundle: &Path) -> Result<Dictionary> {
    let icons = assets::icons(app)?;
    if app.icon.is_none() && icons.is_empty() {
        return Ok(Dictionary::new());
    }
    let catalog = folder.join("Assets.xcassets");
    let partial = folder.join("icon.plist");
    let mut actool = Command::new("xcrun");
    actool.arg("actool");
    if let Some(icon) = &app.icon {
        icons::ios(icon, &catalog)?;
        actool.args(["--app-icon", "AppIcon"]);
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

fn tool_versions() -> Result<Dictionary> {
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
    Ok(Dictionary::from_iter([
        ("DTPlatformName", "iphoneos"),
        ("DTPlatformVersion", version.trim()),
        ("DTPlatformBuild", sdk_build.trim()),
        ("DTSDKName", &name),
        ("DTSDKBuild", sdk_build.trim()),
        ("DTXcode", &digits),
        ("DTXcodeBuild", xcode_build),
        ("DTCompiler", "com.apple.compilers.llvm.clang.1_0"),
        ("BuildMachineOSBuild", mac.trim()),
    ]))
}

fn simctl() -> Command {
    let mut command = Command::new("xcrun");
    command.arg("simctl");
    command
}
