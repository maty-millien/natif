use std::fs;
use std::io::{BufRead, BufReader, Lines, Read, Write};
use std::mem::take;
use std::net::{TcpListener, TcpStream};
use std::os::unix::fs::symlink;
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdout, Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::{self, sleep};
use std::time::{Duration, SystemTime};

use base64::{Engine, prelude::BASE64_URL_SAFE_NO_PAD};
use image::{Rgba, RgbaImage};

const SETTINGS: &str = r#"name = "Notes"
id = "com.a.notes"
icon = "i.png""#;

struct Project(PathBuf);

impl Project {
    fn new(name: &str, settings: &str) -> Self {
        let root = Path::new(env!("CARGO_TARGET_TMPDIR")).join(name);
        if root.exists() {
            fs::remove_dir_all(&root).unwrap();
        }
        for folder in [
            "src",
            "assets/icons",
            "tools",
            "java/bin",
            "sdk/platform-tools",
            "sdk/ndk/29/toolchains",
        ] {
            fs::create_dir_all(root.join(folder)).unwrap();
        }
        for tool in [
            "tools/cargo",
            "tools/rustc",
            "tools/gradle",
            "tools/xcrun",
            "tools/xcodebuild",
            "tools/sw_vers",
            "tools/open",
            "tools/brew",
            "tools/npm",
            "tools/security",
            "tools/codesign",
            "tools/curl",
            "java/bin/java",
            "java/bin/keytool",
            "sdk/platform-tools/adb",
        ] {
            symlink(tools(), root.join(tool)).unwrap();
        }
        fs::write(root.join("src/lib.rs"), "").unwrap();
        fs::write(root.join("src/main.rs"), "fn main() {}").unwrap();
        let project = Self(root);
        project.settings(settings);
        default_icon().save(project.0.join("i.png")).unwrap();
        project
    }

    fn settings(&self, settings: &str) {
        let manifest = format!(
            r#"[workspace]
[package]
name = "notes"
version = "1.2.0"
edition = "2024"
[lib]
name = "notes_app"
crate-type = ["lib", "cdylib"]
[package.metadata.natif]
{settings}
"#
        );
        fs::write(self.0.join("Cargo.toml"), manifest).unwrap();
    }

    fn change_icon(&self) {
        let mut icon = default_icon();
        icon.put_pixel(512, 512, Rgba([0; 4]));
        icon.save(self.0.join("i.png")).unwrap();
    }

    fn command(&self, args: &[&str]) -> Command {
        let path = std::env::var("PATH").unwrap();
        let mut command = Command::new("sh");
        command
            .args(["-c", "exec \"$0\" \"$@\" 2>&1"])
            .arg(env!("CARGO_BIN_EXE_natif-cli-test"))
            .args(args)
            .env("CARGO_MANIFEST_DIR", &self.0)
            .env("PATH", format!("{}:{path}", self.0.join("tools").display()))
            .env("REAL_CARGO", env!("CARGO"))
            .env("TOOLS", tools())
            .env("JAVA_HOME", self.0.join("java"))
            .env("ANDROID_HOME", self.0.join("sdk"))
            .env_remove("NATIF_BUILD")
            .env_remove("DEVICE");
        command
    }

    fn reply(&self, args: &[&str], answer: &str) -> String {
        Self::answer(&mut self.command(args), answer)
    }

    fn answer(command: &mut Command, answer: &str) -> String {
        let mut process = command
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        let mut input = process.stdin.take().unwrap();
        input.write_all(answer.as_bytes()).unwrap();
        drop(input);
        let output = process.wait_with_output().unwrap();
        String::from_utf8(output.stdout).unwrap()
    }

    #[track_caller]
    fn run(&self, args: &[&str]) {
        let output = self.command(args).output().unwrap();
        let text = String::from_utf8_lossy(&output.stdout);
        assert!(output.status.success(), "{text}");
    }

    fn launch(&self, args: &[&str]) -> Launch {
        Launch::new(&mut self.command(args))
    }

    #[track_caller]
    fn expect_error(&self, args: &[&str], message: &str) {
        let output = self.command(args).output().unwrap();
        let error = String::from_utf8_lossy(&output.stdout);
        assert!(!output.status.success(), "the command worked");
        assert!(error.contains(message), "{message:?} is not in {error}");
    }

    #[track_caller]
    fn expect(&self, file: &str, text: &str) {
        let content = fs::read_to_string(self.0.join(file)).unwrap();
        assert!(content.contains(text), "{text:?} is not in {content}");
    }

    fn image(&self, file: &str) -> image::DynamicImage {
        image::open(self.0.join(file)).unwrap()
    }
}

fn tools() -> &'static Path {
    Path::new(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/tests/support/tools.sh"
    ))
}

fn default_icon() -> RgbaImage {
    let file = concat!(env!("CARGO_MANIFEST_DIR"), "/templates/icon.png");
    image::open(file).unwrap().to_rgba8()
}

struct Launch {
    process: Child,
    output: Lines<BufReader<ChildStdout>>,
}

impl Drop for Launch {
    fn drop(&mut self) {
        drop(self.process.stdin.take());
        let _ = self.process.wait();
    }
}

impl Launch {
    fn new(command: &mut Command) -> Self {
        let mut process = command
            .env("STOP_WITH_INPUT", "1")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        let output = BufReader::new(process.stdout.take().unwrap()).lines();
        Self { process, output }
    }

    #[track_caller]
    fn wait(&mut self, text: &str) -> String {
        let mut printed = String::new();
        while !printed.contains(text) {
            let line = self.output.next();
            let line = line.unwrap_or_else(|| panic!("{text:?} is not in {printed}"));
            printed += &(line.unwrap() + "\n");
        }
        printed
    }
}

const WATCHING: &str = "Watching for changes";

const ANDROID: &str = "target/android/projects/notes/debug";

#[test]
fn the_settings_fill_the_android_project() {
    let project = Project::new(
        "settings",
        r#"name = '''@<{{id}}&"'\n'''
id = "com.a.notes"
icon = "i.png"
android.libraries = ['a"$b']"#,
    );
    project.launch(&["android"]).wait(WATCHING);
    let gradle = format!("{ANDROID}/build.gradle.kts");
    project.expect(&gradle, r#"namespace = "com.a.notes""#);
    project.expect(&gradle, "versionCode = 1\n");
    project.expect(&gradle, r#"versionName = "1.2.0""#);
    project.expect(&gradle, r#"implementation("a\"\$b")"#);
    project.expect(&format!("{ANDROID}/jni/arm64-v8a/libapp.so"), "library");
    project.expect(
        &format!("{ANDROID}/AndroidManifest.xml"),
        r#"android:label="\@&lt;{{id}}&amp;&quot;&#39;\\n""#,
    );
    project.expect(&format!("{ANDROID}/res/values/icon.xml"), "#124FB8");
    let languages = format!("{ANDROID}/res/xml/natif_languages.xml");
    project.expect(&languages, r#"android:name="zh""#);

    let push = "name = 'N'\nid = 'com.a.notes'\npush = true";
    fs::create_dir(project.0.join("texts")).unwrap();
    fs::write(project.0.join("texts/pt-BR.toml"), "").unwrap();
    project.settings(push);
    project.launch(&["android"]).wait("google-services.json");
    fs::write(project.0.join("services.json"), "{}").unwrap();
    project.settings(&format!(
        "{push}\nandroid.files = {{ 'google-services.json' = 'services.json' }}"
    ));
    project.launch(&["android"]).wait(WATCHING);
    project.expect(&gradle, "com.google.gms.google-services");
    project.expect(&format!("{ANDROID}/kotlin/Push.kt"), "PushService");
    project.expect(&format!("{ANDROID}/AndroidManifest.xml"), "MESSAGING_EVENT");
    project.expect(&languages, r#"android:name="pt-BR""#);
}

#[test]
fn wrong_settings_are_reported() {
    let project = Project::new("wrong-settings", "");
    for (settings, message) in [
        (r#"name = "Notes""#, "missing field `id`"),
        ("name = \"N\"\nid = \"a.b\"\nicn = \"\"", "`icn`"),
        ("name = \"N\"\nid = 'a\"b'", "\"a\"b\" is wrong"),
    ] {
        project.settings(settings);
        project.expect_error(&["web"], message);
    }
}

#[test]
fn shipped_images_have_densities_and_a_dark_version() {
    let project = Project::new("images", SETTINGS);
    project.change_icon();
    fs::create_dir(project.0.join("assets/images")).unwrap();
    let add = |name: &str| fs::write(project.0.join("assets/images").join(name), name).unwrap();
    ["logo.png", "logo@3x.webp", "logo-dark@2x.jpg"]
        .into_iter()
        .for_each(add);
    let mut launch = project.launch(&["android"]);
    launch.wait(WATCHING);
    project.run(&["build", "ios", "--unsigned"]);
    project.run(&["build", "web"]);
    let app = "target/dist/notes/ios/Payload/notes.app/images";
    for (file, text) in [
        (
            &*format!("{ANDROID}/res/drawable-mdpi/image_0.png"),
            "logo.png",
        ),
        (
            &format!("{ANDROID}/res/drawable-xxhdpi/image_0.webp"),
            "logo@3x.webp",
        ),
        (
            &format!("{ANDROID}/res/drawable-night-xhdpi/image_0.jpg"),
            "logo-dark@2x.jpg",
        ),
        (
            &format!("{ANDROID}/kotlin/Assets.kt"),
            r#""logo" to com.a.notes.R.drawable.image_0"#,
        ),
        (&format!("{app}/logo@3x"), "logo@3x.webp"),
        (&format!("{app}/logo@2x-dark"), "logo-dark@2x.jpg"),
        (
            "target/dist/notes/web/index.html",
            r#""dark":{"2x":"/assets/images/logo-dark@2x-"#,
        ),
    ] {
        project.expect(file, text);
    }
    add("logo@3x.png");
    launch.wait("are the same image");
}

#[test]
fn the_launch_screen_is_made_for_each_system() {
    let launch =
        r##"launch = { image = "l.png", background = "#AB1020", background_dark = "#00FF10" }"##;
    let project = Project::new("launch", &format!("{SETTINGS}\n{launch}"));
    project.change_icon();
    RgbaImage::new(900, 300)
        .save(project.0.join("l.png"))
        .unwrap();
    project.launch(&["android"]).wait(WATCHING);
    project.run(&["build", "ios", "--unsigned"]);
    project.run(&["build", "web"]);
    let resources = format!("{ANDROID}/res");
    for (file, text) in [
        ("values/launch.xml", "#AB1020"),
        ("values-night/launch.xml", "#00FF10"),
        ("values/theme.xml", "windowSplashScreenAnimatedIcon"),
        ("drawable/launch.xml", r#"android:width="300dp""#),
    ] {
        project.expect(&format!("{resources}/{file}"), text);
    }
    let icon = project.image(&format!("{resources}/drawable-xxxhdpi/launch_icon.png"));
    assert_eq!((icon.width(), icon.height()), (1152, 1152));
    let ios = "target/dist/notes/ios";
    let color = format!("{ios}/Assets.xcassets/NatifLaunch.colorset/Contents.json");
    project.expect(&color, r#""red":"0xAB""#);
    let info = plist::Value::from_file(project.0.join(ios).join("Payload/notes.app/Info.plist"));
    let info = info.unwrap().into_dictionary().unwrap();
    let screen = info["UILaunchScreen"].as_dictionary().unwrap();
    assert_eq!(screen["UIImageName"].as_string(), Some("NatifLaunch"));
    let page = "target/dist/notes/web/index.html";
    project.expect(page, "background: #AB1020");
    project.expect(page, r#"width="300""#);

    project.settings(&format!("{SETTINGS}\nlaunch = {{ background = \"red\" }}"));
    project.expect_error(
        &["build", "web"],
        "the color red is not written like #FF8800",
    );
}

#[test]
fn the_app_can_stay_in_one_direction() {
    let project = Project::new(
        "orientation",
        &format!("{SETTINGS}\norientation = \"landscape\""),
    );
    project.change_icon();
    project.launch(&["android"]).wait(WATCHING);
    project.run(&["build", "ios", "--unsigned"]);
    project.run(&["build", "web"]);
    let manifest = format!("{ANDROID}/AndroidManifest.xml");
    project.expect(&manifest, r#"android:screenOrientation="sensorLandscape""#);
    project.expect(
        "target/dist/notes/web/manifest.webmanifest",
        r#""orientation":"landscape""#,
    );
    let info = project
        .0
        .join("target/dist/notes/ios/Payload/notes.app/Info.plist");
    let info = plist::Value::from_file(info)
        .unwrap()
        .into_dictionary()
        .unwrap();
    for (name, count) in [("", 2), ("~ipad", 4)] {
        let sides = &info[&format!("UISupportedInterfaceOrientations{name}")];
        assert_eq!(sides.as_array().unwrap().len(), count);
    }
    project.settings(&format!("{SETTINGS}\norientation = \"up\""));
    project.expect_error(&["build", "web"], "unknown variant `up`");
}

#[test]
fn a_colored_svg_is_shipped_as_a_drawing() {
    let project = Project::new("drawings", SETTINGS);
    project.change_icon();
    let svg = |color: &str| {
        format!(
            r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 40 20"><rect width="40" height="20" fill="{color}"/></svg>"#
        )
    };
    project.write("assets/images/logo.svg", &svg("#ff8800"));
    project.write("assets/images/logo-dark.svg", &svg("#0088ff"));
    let mut launch = project.launch(&["android"]);
    launch.wait(WATCHING);
    project.run(&["build", "ios", "--unsigned"]);
    project.run(&["build", "web"]);
    let set = "target/dist/notes/ios/Assets.xcassets/image-logo.imageset";
    for (file, text) in [
        (format!("{ANDROID}/res/raw/drawing_0.svg"), "#ff8800"),
        (format!("{ANDROID}/res/raw-night/drawing_0.svg"), "#0088ff"),
        (
            format!("{ANDROID}/kotlin/Assets.kt"),
            r#""logo" to { Drawing(it, com.a.notes.R.raw.drawing_0, 40f, 20f) }"#,
        ),
        (format!("{ANDROID}/build.gradle.kts"), "androidsvg"),
        (format!("{set}/light.svg"), "#ff8800"),
        (format!("{set}/dark.svg"), "#0088ff"),
        (
            format!("{set}/Contents.json"),
            r#""template-rendering-intent":"original""#,
        ),
        (
            "target/dist/notes/web/index.html".into(),
            r#"{"logo":{"dark":{"1x":"/assets/images/logo-"#,
        ),
    ] {
        project.expect(&file, text);
    }
    project.write("assets/images/logo@2x.png", "");
    launch.wait("are the same image");
}

#[test]
fn an_svg_becomes_an_android_drawable() {
    let project = Project::new("drawable", SETTINGS);
    let icon = |size: &str| {
        let svg = format!(
            r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {size}"><g transform="scale(2)"><path d="M1 1h4" fill="none" stroke="red"/></g></svg>"#
        );
        fs::write(project.0.join("assets/icons/line.svg"), svg).unwrap();
    };
    icon("24 24");
    let mut launch = project.launch(&["android"]);
    launch.wait(WATCHING);
    let drawable = format!("{ANDROID}/res/drawable/icon_0.xml");
    project.expect(&drawable, "M2,2L10,2");
    project.expect(&drawable, r#"strokeWidth="2""#);
    icon("24 12");
    launch.wait("not square");
}

#[test]
fn the_app_icon_is_checked_and_resized() {
    let project = Project::new("icon", SETTINGS);
    let web = ["build", "web"];
    project.expect_error(&web, "still the default one");

    project.change_icon();
    project.run(&web);
    for size in [32, 180, 192, 512] {
        let icon = project.image(&format!("target/dist/notes/web/icon-{size}.png"));
        assert_eq!((icon.width(), icon.height()), (size, size));
    }

    project.run(&["build", "ios", "--unsigned"]);
    let flat = project.image("target/dist/notes/ios/Assets.xcassets/AppIcon.appiconset/icon.png");
    assert!(!flat.color().has_alpha());
    assert_eq!(flat.to_rgb8().get_pixel(512, 512).0, [255; 3]);

    let small = project.0.join("target/dist/notes/web/icon-32.png");
    fs::copy(small, project.0.join("i.png")).unwrap();
    project.expect_error(&web, "is 32 by 32");
}

struct Server {
    launch: Launch,
    port: u16,
}

impl Server {
    fn start(project: &Project) -> Self {
        let free = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = free.local_addr().unwrap().port();
        drop(free);
        let mut command = project.command(&["web"]);
        let mut launch = Launch::new(command.env("PORT", port.to_string()));
        launch.wait(WATCHING);
        Self { launch, port }
    }

    fn get(&self, path: &str, accept: &str) -> String {
        let mut stream = TcpStream::connect(("127.0.0.1", self.port)).unwrap();
        write!(
            stream,
            "GET {path} HTTP/1.1\r\nHost: localhost\r\nAccept: {accept}\r\nConnection: close\r\n\r\n"
        )
        .unwrap();
        let mut response = String::new();
        stream.read_to_string(&mut response).unwrap();
        response
    }
}

#[test]
fn the_server_finds_files_and_falls_back_for_pages() {
    let project = Project::new("server", SETTINGS);
    let server = Server::start(&project);
    let script = server.get("/assets/app.js?v=1", "*/*");
    assert!(script.starts_with("HTTP/1.1 200"), "{script}");
    assert!(script.contains("script\n"), "{script}");
    let page = server.get("/recipes/42", "text/html");
    assert!(page.starts_with("HTTP/1.1 200"), "{page}");
    assert!(page.contains("<title>Notes</title>"), "{page}");
    let outside = "/../../../../Cargo.toml";
    assert!(
        project
            .0
            .join("target/web/site/notes")
            .join(&outside[1..])
            .is_file()
    );
    project.write("target/web/site/notes/big", &"a".repeat(8_000_000));
    let mut stuck = TcpStream::connect(("127.0.0.1", server.port)).unwrap();
    write!(stuck, "GET /big HTTP/1.1\r\nHost: localhost\r\n\r\n").unwrap();
    stuck.read_exact(&mut [0; 9]).unwrap();
    for path in ["/missing.js", outside] {
        let missing = server.get(path, "*/*");
        assert!(missing.starts_with("HTTP/1.1 404"), "{missing}");
    }
}

#[test]
fn a_change_reloads_the_page_and_an_error_is_reported() {
    let project = Project::new("watch", SETTINGS);
    let code = project.0.join("src/lib.rs");
    let mut server = Server::start(&project);
    fs::write(&code, "broken").unwrap();
    server.launch.wait("the code is broken");
    server.launch.wait(WATCHING);

    thread::scope(|scope| {
        let page = scope.spawn(|| server.get("/natif/reload", "*/*"));
        while !page.is_finished() {
            fs::write(&code, format!("// {:?}", SystemTime::now())).unwrap();
            sleep(Duration::from_secs(1));
        }
        assert!(page.join().unwrap().starts_with("HTTP/1.1 204"));
    });

    project.settings("");
    server.launch.wait("missing field `name`");
}

#[test]
fn new_code_is_swapped_and_any_problem_restarts_the_app() {
    let project = Project::new("swap", SETTINGS);
    project.write("src/lib.rs", "struct Note(u8);\nfn size() -> u8 { 1 }");
    project.write("installed/live/answer", "1 done\n");
    let mut launch = project.launch(&["ios"]);
    launch.wait(WATCHING);

    project.write(
        "src/lib.rs",
        "// new\nstruct Note(u8);\nfn size() -> u8 { 2 }",
    );
    launch.wait(WATCHING);
    project.expect("installed/live/next", "1 same\n");
    project.expect("installed/live/1.so", "library");

    for (number, code) in [
        (2, "struct Note(u16);\nfn size() -> u8 { 2 }"),
        (3, "struct Note(u16);\nfn size() -> u8 { enum In {} 2 }"),
        (
            4,
            "struct Note(u16);\nconst fn size() -> u8 { enum In {} 2 }",
        ),
        (
            5,
            "struct Note(u16);\nconst fn size() -> u8 { enum In {} 3 }",
        ),
    ] {
        project.write("installed/live/answer", &format!("{number} done\n"));
        project.write("src/lib.rs", code);
        launch.wait(WATCHING);
        project.expect("installed/live/next", &format!("{number} changed\n"));
    }

    project.write("src/lib.rs", "broken");
    launch.wait("the code is broken");
    launch.wait(WATCHING);

    project.write("installed/live/answer", "6 it had stopped on an error\n");
    project.write("src/lib.rs", "");
    launch.wait("Restarting the app: it had stopped on an error");
    launch.wait("launched on simulator-id");

    project.write("src/lib.rs", "fn a() {}");
    launch.wait("Restarting the app: it did not answer");
    launch.wait(WATCHING);

    let engine = "target/ios/aarch64-apple-ios-sim/debug/libnatif_dylib.dylib";
    project.write(engine, "new");
    project.write("src/lib.rs", "fn b() {}");
    launch.wait("Restarting the app: natif itself changed");
    launch.wait(WATCHING);

    project.settings(&format!("{SETTINGS}\nbuild = 2"));
    launch.wait("Restarting the app: Cargo.toml changed");
    launch.wait("launched on simulator-id");
}

#[test]
fn an_emulator_swaps_the_code_and_a_phone_reopens_the_app() {
    let project = Project::new("emulator", SETTINGS);
    let mut emulator = project.launch(&["android", "Tablet"]);
    emulator.wait("launched on emulator-1");
    emulator.wait(WATCHING);
    project.expect(
        &format!("{ANDROID}/jni/arm64-v8a/libnatif_dylib.so"),
        "engine",
    );
    project.write("src/lib.rs", "fn a() {}");
    assert!(!emulator.wait(WATCHING).contains("launched"));
    drop(emulator);

    let mut phone = project.launch(&["android", "Pixel 9"]);
    phone.wait(WATCHING);
    assert!(!project.0.join(ANDROID).join("kotlin/Live.kt").exists());
    project.write("src/lib.rs", "fn b() {}");
    phone.wait("launched on pixel-id");
}

#[test]
fn a_variant_replaces_settings_and_has_its_own_files() {
    let settings = format!(
        "{SETTINGS}\nscheme = \"notes\"\npermissions.camera = \"Scan\"\n[package.metadata.natif.variants.staging]\nname = \"Notes S\"\nid = \"com.a.notes.staging\"\nandroid.permissions = [\"a.b.C\"]"
    );
    let project = Project::new("variants", &settings);
    project.write(".env", "API=one");
    project.launch(&["android"]).wait(WATCHING);
    project.expect("target/android/built-with", "variant none");
    let first = fs::read_to_string(project.0.join("target/android/built-with")).unwrap();

    let mut launch = project.launch(&["android", "--variant", "staging"]);
    launch.wait(WATCHING);
    let staging = "target/android/projects/notes-staging/debug";
    project.expect(
        &format!("{staging}/build.gradle.kts"),
        r#"namespace = "com.a.notes.staging""#,
    );
    let manifest = format!("{staging}/AndroidManifest.xml");
    for text in [
        "Notes S",
        "android:scheme=\"notes\"",
        "a.b.C",
        "permission.CAMERA",
    ] {
        project.expect(&manifest, text);
    }
    project.expect(
        &format!("{ANDROID}/build.gradle.kts"),
        r#"namespace = "com.a.notes""#,
    );
    project.expect("target/android/built-with", "variant staging");

    project.write(".env.staging", "API=two");
    launch.wait("Restarting the app: .env.staging changed");
    launch.wait(WATCHING);
    let changed = fs::read_to_string(project.0.join("target/android/built-with")).unwrap();
    assert_ne!(first.split(", ").last(), changed.split(", ").last());

    project.expect_error(&["web", "--variant", "beta"], "no variant is named beta");
    project.expect_error(&["web", "--unsigned"], "Commands:");
}

#[test]
fn android_is_built_for_the_store_or_for_one_phone() {
    let project = Project::new("apk", SETTINGS);
    project.change_icon();
    for (args, file, content) in [
        (
            &["build", "android", "--unsigned"][..],
            "notes.aab",
            "bundle",
        ),
        (
            &["build", "android", "--unsigned", "--apk"],
            "notes.apk",
            "app-release-unsigned",
        ),
    ] {
        project.run(args);
        project.expect(&format!("target/dist/notes/{file}"), content);
    }
    project.expect_error(&["build", "web", "--apk"], "Commands:");
    project.expect_error(&["build", "android", "--apk"], "the signing key");
}

#[test]
fn the_doctor_lists_the_tools_and_installs_after_a_yes() {
    let project = Project::new("doctor", SETTINGS);
    project.write("no-gradle", "");
    fs::create_dir_all(project.0.join("sdk/emulator")).unwrap();
    symlink(tools(), project.0.join("sdk/emulator/emulator")).unwrap();
    for answer in ["", "\n", "no\n"] {
        let report = project.reply(&["doctor"], answer);
        for line in [
            "ok      Xcode",
            "missing Gradle",
            "ok      Node",
            "brew install gradle",
        ] {
            assert!(report.contains(line), "{line:?} is not in {report}");
        }
        assert!(report.ends_with("Still missing: Gradle\n"), "{report}");
        assert!(project.0.join("no-gradle").exists());
    }
    let report = project.reply(&["doctor"], "yes\n");
    assert!(report.ends_with("Everything is ready\n"), "{report}");
    assert!(project.0.join("installed-gradle").exists());
}

#[test]
fn a_device_is_chosen_by_name() {
    let project = Project::new("devices", SETTINGS);
    let mut list = project.launch(&["devices"]);
    for name in ["iPhone 17e", "My iPhone", "Pixel 9"] {
        list.wait(name);
    }
    project.expect_error(&["ios", "Nokia"], "no device is named Nokia");
    project.launch(&["ios"]).wait("launched on simulator-id");
    project
        .launch(&["android", "Pixel 9"])
        .wait("launched on pixel-id");

    project.expect_error(&["ios", "My iPhone"], "set team");
    project.settings(&format!("{SETTINGS}\nteam = \"TEAM\""));
    let mut phone = project.launch(&["ios", "My iPhone"]);
    phone.wait("signed by TEAM for phone-id");
    phone.wait("launched on phone-id");
}

impl Project {
    fn write(&self, file: &str, text: &str) {
        let file = self.0.join(file);
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        fs::write(file, text).unwrap();
    }

    fn extension(&self, name: &str, settings: &str) {
        let manifest = format!(
            "[package]\nname = \"{name}\"\nedition = \"2024\"\n[package.metadata.natif]\n{settings}"
        );
        self.write(&format!("{name}/Cargo.toml"), &manifest);
        self.write(&format!("{name}/src/lib.rs"), "");
        let space = name.replace('-', "_");
        for (file, code) in [
            ("ios/Start.swift", "swift".to_string()),
            ("android/Start.kt", format!("package test.{space}\n")),
            ("android/AndroidManifest.xml", "<manifest />".into()),
            ("web/start.js", "js".into()),
        ] {
            self.write(&format!("{name}/src/native/{file}"), &code);
        }
    }
}

#[test]
fn extensions_bring_their_code_and_settings() {
    let app = |settings: &str| {
        format!(
            "{SETTINGS}\n{settings}\n[dependencies]\nmaps = {{ path = \"maps\" }}\nblue-tooth = {{ path = \"blue-tooth\" }}"
        )
    };
    let project = Project::new("extensions", SETTINGS);
    project.change_icon();
    project.write("maps/key.json", "key");
    project.extension(
        "maps",
        r#"permissions.location = "Show the map"
ios.plist = { UIBackgroundModes = ["location"], MapKey = "one" }
ios.entitlements = { "com.apple.developer.maps" = true }
ios.files = { "Map.json" = "key.json" }
android.plugins = [{ id = "maps", version = "1.0" }]
android.files = { "key.json" = "key.json" }
web.files = { "map.json" = "key.json" }"#,
    );
    project.extension(
        "blue-tooth",
        "ios.plist = { UIBackgroundModes = [\"audio\"], MapKey = \"two\" }",
    );

    project.settings(&app(""));
    project.expect_error(&["build", "web"], "different values to ios/plist/MapKey");
    project.settings(&app("ios.plist = { MapKey = \"mine\" }"));
    project.run(&["build", "web"]);
    project.run(&["build", "ios", "--unsigned"]);
    project.launch(&["android"]).wait(WATCHING);

    project.expect("target/dist/notes/web/map.json", "key");
    let page = "target/dist/notes/web/index.html";
    project.expect(page, r#"of ["/assets/components/blue-tooth/start-"#);

    let bundle = "target/dist/notes/ios/Payload/notes.app";
    project.expect(&format!("{bundle}/Map.json"), "key");
    let info = plist::Value::from_file(project.0.join(bundle).join("Info.plist")).unwrap();
    let info = info.as_dictionary().unwrap();
    assert_eq!(info["UIBackgroundModes"].as_array().unwrap().len(), 2);
    assert_eq!(info["MapKey"].as_string(), Some("mine"));
    let start = "target/ios/modules/notes/Start.swift";
    project.expect(start, "Extension_blue_tooth.start(Native.shared)");

    let gradle = format!("{ANDROID}/build.gradle.kts");
    project.expect(&gradle, r#"id("maps") version "1.0""#);
    project.expect(&gradle, r#"addStaticManifestFile("manifests/maps.xml")"#);
    project.expect(&format!("{ANDROID}/src/debug/key.json"), "key");
    let packages = format!("{ANDROID}/kotlin/Packages.kt");
    project.expect(&packages, "test.blue_tooth.start(native)");

    for (settings, message) in [
        (
            "ios.plist = { MapKey = \"\", CFBundleName = \"a\" }",
            "natif already sets CFBundleName",
        ),
        (
            "ios.plist = { MapKey = \"\" }\nios.files = { \"Info.plist\" = \"i.png\" }",
            "Info.plist is already made by natif",
        ),
        (
            "ios.plist = { MapKey = \"\" }\nandroid.plugins = [{ id = \"maps\", version = \"2.0\" }]",
            "maps is needed in two versions",
        ),
    ] {
        project.settings(&app(settings));
        project.expect_error(&["build", "ios", "--unsigned"], message);
    }
}

#[test]
fn the_published_site_has_its_files_and_links() {
    let settings = r#"name = "Notes"
id = "com.a.notes"
icon = "i.png"
domains = ["notes.a.com"]
team = "TEAM"
fingerprints = ["AA:BB"]"#;
    let project = Project::new("site", settings);
    project.change_icon();
    for (folder, file) in [
        ("assets/fonts", "YoungSerif-Regular.ttf"),
        ("assets/icons", "filter.svg"),
        ("src/native/web", "video.js"),
    ] {
        let source = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../examples/recipes")
            .join(folder);
        fs::create_dir_all(project.0.join(folder)).unwrap();
        fs::copy(source.join(file), project.0.join(folder).join(file)).unwrap();
    }
    project.run(&["build", "web"]);
    let site = "target/dist/notes/web";
    for text in [
        r#"font-family: "Young Serif"; font-weight: 400; font-style: normal"#,
        "--icon-filter: url(/assets/icons/filter-",
        r#"<script type="module" src="/assets/components/notes/video-"#,
    ] {
        project.expect(&format!("{site}/index.html"), text);
    }
    project.expect(&format!("{site}/_redirects"), "/* /index.html 200");
    let links = format!("{site}/.well-known");
    project.expect(
        &format!("{links}/apple-app-site-association"),
        "TEAM.com.a.notes",
    );
    project.expect(&format!("{links}/assetlinks.json"), r#"["AA:BB"]"#);
}

#[test]
fn sqlite_is_only_published_with_an_app_that_uses_it() {
    let project = Project::new("database", SETTINGS);
    project.change_icon();
    let page = "target/dist/notes/web/index.html";
    project.run(&["build", "web"]);
    project.expect(page, "for (const address of [])");
    project.write("wasm", "code natif-database code");
    project.run(&["build", "web"]);
    project.expect(page, r#"for (const address of ["/assets/sqlite-"#);
    let html = fs::read_to_string(project.0.join(page)).unwrap();
    let (_, start) = html.split_once("/assets/sqlite-").unwrap();
    let folder = start.split_once('/').unwrap().0;
    for file in ["start.js", "worker.js", "sqlite3.mjs", "sqlite3.wasm"] {
        let file = format!("target/dist/notes/web/assets/sqlite-{folder}/{file}");
        assert!(project.0.join(&file).is_file(), "{file} is missing");
    }
}

#[test]
fn a_server_can_prepare_the_pages() {
    let settings = "name = 'Notes'\nid = 'com.a.notes'\nicon = 'i.png'\nweb.server = true";
    let project = Project::new("server", settings);
    project.change_icon();
    project.run(&["build", "web"]);
    let server = "target/dist/notes/web-server";
    project.expect(&format!("{server}/server.mjs"), "createServer");
    project.expect(
        &format!("{server}/natif.mjs"),
        r#"import("./site/assets/app-"#,
    );
    project.expect(&format!("{server}/natif.mjs"), "for (const address of [])");
    project.expect(&format!("{server}/site/index.html"), "<!--natif-page-->");
}

#[test]
fn everything_missing_is_listed_before_publishing() {
    let project = Project::new(
        "missing",
        r#"name = "Notes"
id = "com.example.notes"
domains = ["notes.a.com"]
permissions.camera = " "
ios.packages = [{ url = "https://a.com", version = "1.0.0", products = ["A"] }]"#,
    );
    for message in [
        "an icon: set icon",
        "a reason for the permission camera",
        "set team",
        "set fingerprints",
    ] {
        project.expect_error(&["build", "web"], message);
    }
    for message in [
        "com.example.notes is an example",
        "a file in src/native/ios/*.swift",
    ] {
        project.expect_error(&["build", "ios", "--unsigned"], message);
    }
}

struct Google {
    address: String,
    requests: Arc<Mutex<Vec<String>>>,
    refuses: Arc<AtomicBool>,
}

impl Google {
    fn start() -> Self {
        let server = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = format!("http://{}", server.local_addr().unwrap());
        let requests = Arc::<Mutex<Vec<String>>>::default();
        let refuses = Arc::<AtomicBool>::default();
        let (known, refusing) = (requests.clone(), refuses.clone());
        thread::spawn(move || {
            for stream in server.incoming() {
                let request = Self::read(stream.as_ref().unwrap());
                let (status, body) = match request.split_whitespace().nth(1).unwrap() {
                    "/token" => (200, r#"{"access_token":"secret-token"}"#),
                    path if path.ends_with("/edits") => (200, r#"{"id":"7"}"#),
                    path if path.contains("/bundles") && refusing.load(Ordering::Relaxed) => (
                        403,
                        r#"{"error":{"message":"Version code 1 was already used"}}"#,
                    ),
                    path if path.contains("/bundles") => (200, r#"{"versionCode":41}"#),
                    _ => (200, "{}"),
                };
                known.lock().unwrap().push(request);
                write!(
                    stream.unwrap(),
                    "HTTP/1.1 {status} A\r\nConnection: close\r\nContent-Length: {}\r\n\r\n{body}",
                    body.len()
                )
                .unwrap();
            }
        });
        Self {
            address,
            requests,
            refuses,
        }
    }

    fn read(stream: &TcpStream) -> String {
        let mut reader = BufReader::new(stream);
        let mut request = String::new();
        while !request.ends_with("\r\n\r\n") {
            reader.read_line(&mut request).unwrap();
        }
        let length = request.lines().find_map(|line| {
            let (name, value) = line.split_once(": ")?;
            name.eq_ignore_ascii_case("content-length")
                .then(|| value.parse().unwrap())
        });
        let mut body = vec![0; length.unwrap_or(0)];
        reader.read_exact(&mut body).unwrap();
        request + &String::from_utf8(body).unwrap()
    }
}

fn openssl(args: &[&str]) -> String {
    let output = Command::new("openssl").args(args).output().unwrap();
    assert!(output.status.success(), "{output:?}");
    String::from_utf8(output.stdout).unwrap()
}

#[test]
fn android_is_sent_to_the_chosen_track_after_a_yes() {
    let project = Project::new("play", SETTINGS);
    project.change_icon();
    let publish = ["publish", "android", "--track", "beta"];
    project.expect_error(&publish, "set NATIF_ANDROID_SERVICE_ACCOUNT");

    let google = Google::start();
    let path = |name: &str| project.0.join(name).to_str().unwrap().to_string();
    let (private, public) = (path("private.pem"), path("public.pem"));
    openssl(&["genpkey", "-algorithm", "RSA", "-out", &private]);
    openssl(&["pkey", "-in", &private, "-pubout", "-out", &public]);
    let key = fs::read_to_string(&private).unwrap();
    let account = serde_json::json!({
        "client_email": "robot@a.com",
        "private_key": key,
        "token_uri": format!("{}/token", google.address),
    });
    project.write("account.json", &account.to_string());
    let command = |args: &[&str]| {
        let mut command = project.command(args);
        command
            .env("GOOGLE", &google.address)
            .env("NATIF_ANDROID_SERVICE_ACCOUNT", path("account.json"))
            .env("NATIF_ANDROID_KEYSTORE", path("account.json"))
            .env("NATIF_ANDROID_KEYSTORE_PASSWORD", "hidden-password")
            .env("NATIF_ANDROID_KEY_ALIAS", "upload");
        command
    };

    for answer in ["", "no\n"] {
        let report = Project::answer(&mut command(&publish), answer);
        assert!(report.contains("com.a.notes"), "{report}");
        assert!(report.contains("Google Play, track beta"), "{report}");
        assert!(report.contains("Nothing was sent"), "{report}");
        assert!(google.requests.lock().unwrap().is_empty());
    }

    let report = Project::answer(&mut command(&publish), "y\n");
    assert!(report.ends_with("Sent\n"), "{report}");
    let requests = take(&mut *google.requests.lock().unwrap());
    let edits = "/androidpublisher/v3/applications/com.a.notes/edits";
    let expected = [
        ("POST /token ".into(), "assertion="),
        (format!("POST {edits} "), "Bearer secret-token"),
        (
            format!("POST /upload{edits}/7/bundles?uploadType=media "),
            "bundle\n",
        ),
        (
            format!("PUT {edits}/7/tracks/beta "),
            r#""versionCodes":["41"]"#,
        ),
        (format!("POST {edits}/7:commit "), "Bearer secret-token"),
    ];
    assert_eq!(requests.len(), expected.len());
    for (request, (start, content)) in requests.iter().zip(&expected) {
        assert!(
            request.starts_with(start) && request.contains(content),
            "{request}"
        );
    }

    let assertion = requests[0].split("assertion=").nth(1).unwrap();
    let (signed, signature) = assertion.rsplit_once('.').unwrap();
    project.write("signed", signed);
    let signature = BASE64_URL_SAFE_NO_PAD.decode(signature).unwrap();
    fs::write(path("signature"), signature).unwrap();
    openssl(&[
        "dgst",
        "-sha256",
        "-verify",
        &public,
        "-signature",
        &path("signature"),
        &path("signed"),
    ]);
    let claims = BASE64_URL_SAFE_NO_PAD
        .decode(signed.split('.').nth(1).unwrap())
        .unwrap();
    let claims: serde_json::Value = serde_json::from_slice(&claims).unwrap();
    assert_eq!(claims["iss"], "robot@a.com");

    google.refuses.store(true, Ordering::Relaxed);
    let refused = Project::answer(&mut command(&["publish", "android", "--yes"]), "");
    assert!(
        refused.contains("Version code 1 was already used"),
        "{refused}"
    );
    assert!(refused.contains("track internal"), "{refused}");
    assert_eq!(google.requests.lock().unwrap().len(), 3);
    for report in [report, refused] {
        for secret in ["PRIVATE KEY", "secret-token", "hidden-password"] {
            assert!(!report.contains(secret), "{report}");
        }
    }
}

#[test]
fn an_iphone_app_is_checked_then_sent_by_the_tool_of_apple() {
    let project = Project::new("apple", &format!("{SETTINGS}\nteam = \"TEAM\""));
    project.change_icon();
    project.write("profile", "");
    let publish = ["publish", "ios", "--yes"];
    project.expect_error(&publish, "set NATIF_APPLE_ISSUER");
    let send = || {
        let mut command = project.command(&publish);
        command
            .env("NATIF_IOS_PROFILE", project.0.join("profile"))
            .env("NATIF_APPLE_KEY", "/keys/secret.p8")
            .env("NATIF_APPLE_KEY_ID", "KEYID")
            .env("NATIF_APPLE_ISSUER", "ISSUER");
        Project::answer(&mut command, "")
    };
    let report = send();
    assert!(report.ends_with("Sent\n"), "{report}");
    for secret in ["secret.p8", "KEYID", "ISSUER"] {
        assert!(!report.contains(secret), "{report}");
    }
    project.expect("sent-to-apple", "altool --validate-app");
    project.expect("sent-to-apple", "altool --upload-package");
    project.expect(
        "sent-to-apple",
        "notes.ipa --api-key KEYID --api-issuer ISSUER --p8-file-path /keys/secret.p8",
    );

    project.write("refused", "");
    project.write("sent-to-apple", "");
    assert!(send().contains("Apple refused the app"));
    let sent = fs::read_to_string(project.0.join("sent-to-apple")).unwrap();
    assert!(!sent.contains("--upload-package"), "{sent}");
}

#[test]
fn a_site_is_sent_by_the_command_of_the_app() {
    let project = Project::new("host", SETTINGS);
    project.change_icon();
    project.expect_error(&["publish", "web"], "set publish_web");
    let command = r#"publish_web = 'cp "$NATIF_SITE/index.html" sent.html'"#;
    project.settings(&format!("{SETTINGS}\n{command}"));
    project.expect_error(&["publish", "web"], "Nothing was sent");
    assert!(!project.0.join("sent.html").exists());
    project.run(&["publish", "web", "--yes"]);
    project.expect("sent.html", "<title>Notes</title>");
}
