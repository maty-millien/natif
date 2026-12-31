use std::fs;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::os::unix::fs::symlink;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};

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
        ] {
            fs::create_dir_all(root.join(folder)).unwrap();
        }
        fs::create_dir_all(root.join("sdk/ndk/29/toolchains")).unwrap();
        for tool in [
            "tools/cargo",
            "tools/rustc",
            "tools/gradle",
            "tools/xcrun",
            "tools/xcodebuild",
            "tools/sw_vers",
            "java/bin/java",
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

    fn command(&self, args: &[&str]) -> Command {
        let path = std::env::var("PATH").unwrap();
        let mut command = Command::new(env!("CARGO_BIN_EXE_natif-cli-test"));
        command
            .args(args)
            .env("CARGO_MANIFEST_DIR", &self.0)
            .env("PATH", format!("{}:{path}", self.0.join("tools").display()))
            .env("REAL_CARGO", env!("CARGO"))
            .env("TOOLS", tools())
            .env("JAVA_HOME", self.0.join("java"))
            .env("ANDROID_HOME", self.0.join("sdk"))
            .env_remove("NATIF_BUILD");
        command
    }

    #[track_caller]
    fn run(&self, args: &[&str]) {
        let output = self.command(args).output().unwrap();
        let error = String::from_utf8_lossy(&output.stderr);
        assert!(output.status.success(), "{error}");
    }

    #[track_caller]
    fn expect_error(&self, args: &[&str], message: &str) {
        let output = self.command(args).output().unwrap();
        let error = String::from_utf8_lossy(&output.stderr);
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
    let file = concat!(env!("CARGO_MANIFEST_DIR"), "/../../examples/blank/icon.png");
    image::open(file).unwrap().to_rgba8()
}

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
    project.run(&["android"]);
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
fn an_svg_becomes_an_android_drawable() {
    let project = Project::new("drawable", SETTINGS);
    let icon = |size: &str| {
        let svg = format!(
            r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {size}"><g transform="scale(2)"><path d="M1 1h4" fill="none" stroke="red"/></g></svg>"#
        );
        fs::write(project.0.join("assets/icons/line.svg"), svg).unwrap();
    };
    icon("24 24");
    project.run(&["android"]);
    let drawable = format!("{ANDROID}/res/drawable/icon_0.xml");
    project.expect(&drawable, "M2,2L10,2");
    project.expect(&drawable, r#"strokeWidth="2""#);
    icon("24 12");
    project.expect_error(&["android"], "not square");
}

#[test]
fn the_app_icon_is_checked_and_resized() {
    let project = Project::new("icon", SETTINGS);
    let web = ["build", "web"];
    project.expect_error(&web, "still the default one");

    let mut icon = default_icon();
    icon.put_pixel(512, 512, Rgba([0; 4]));
    icon.save(project.0.join("i.png")).unwrap();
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
    process: Child,
    port: u16,
}

impl Drop for Server {
    fn drop(&mut self) {
        let _ = self.process.kill();
        let _ = self.process.wait();
    }
}

impl Server {
    fn start(project: &Project) -> Self {
        let free = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = free.local_addr().unwrap().port();
        drop(free);
        let process = project
            .command(&["web"])
            .env("PORT", port.to_string())
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        let mut server = Self { process, port };
        let output = BufReader::new(server.process.stdout.take().unwrap());
        let ready = output
            .lines()
            .any(|line| line.unwrap().starts_with("Open http"));
        assert!(ready, "the server did not start");
        server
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
    for path in ["/missing.js", outside] {
        let missing = server.get(path, "*/*");
        assert!(missing.starts_with("HTTP/1.1 404"), "{missing}");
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
    let mut icon = default_icon();
    icon.put_pixel(512, 512, Rgba([0; 4]));
    icon.save(project.0.join("i.png")).unwrap();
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
        r#"<script type="module" src="/assets/components/video-"#,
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
