use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use serde::Deserialize;
use serde_json::{Map, Value};

use crate::package::{self, Package, files, list, same_versions, text};
use crate::{Result, hash, output};

const LANGUAGES: [&str; 10] = ["en", "fr", "es", "de", "it", "pt", "nl", "ar", "ja", "zh"];

pub type Files = BTreeMap<String, PathBuf>;

#[derive(Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct App {
    pub name: String,
    pub id: String,
    #[serde(default = "first_build")]
    pub build: u32,
    pub icon: Option<PathBuf>,
    pub launch: Option<Launch>,
    pub orientation: Option<Orientation>,
    pub scheme: Option<String>,
    #[serde(default)]
    pub domains: Vec<String>,
    pub team: Option<String>,
    pub publish_web: Option<String>,
    #[serde(default)]
    pub fingerprints: Vec<String>,
    #[serde(default)]
    pub permissions: BTreeMap<Permission, String>,
    #[serde(default)]
    pub push: bool,
    #[serde(default)]
    pub ios: Ios,
    #[serde(default)]
    pub android: Android,
    #[serde(default)]
    pub web: Web,
    #[serde(skip)]
    pub packages: Vec<Package>,
    #[serde(skip)]
    pub package: String,
    #[serde(skip)]
    pub variant: Option<String>,
    #[serde(skip)]
    pub output: String,
    #[serde(skip)]
    pub library: String,
    #[serde(skip)]
    pub version: String,
    #[serde(skip)]
    pub folder: PathBuf,
    #[serde(skip)]
    pub root: PathBuf,
}

#[derive(Clone, Copy, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Orientation {
    Portrait,
    Landscape,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Launch {
    pub image: Option<PathBuf>,
    background: Option<Color>,
    background_dark: Option<Color>,
}

impl Launch {
    pub fn colors(&self) -> [&str; 2] {
        let light = self.background.as_ref().map(|color| color.0.as_str());
        let dark = self.background_dark.as_ref().map(|color| color.0.as_str());
        [
            light.unwrap_or("FFFFFF"),
            dark.or(light).unwrap_or("000000"),
        ]
    }
}

#[derive(Deserialize)]
#[serde(try_from = "String")]
struct Color(String);

impl TryFrom<String> for Color {
    type Error = String;

    fn try_from(text: String) -> std::result::Result<Self, String> {
        match text.strip_prefix('#') {
            Some(code) if code.len() == 6 && u32::from_str_radix(code, 16).is_ok() => {
                Ok(Self(code.into()))
            }
            _ => Err(format!("the color {text} is not written like #FF8800")),
        }
    }
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, Ord, PartialEq, PartialOrd)]
#[serde(rename_all = "lowercase")]
pub enum Permission {
    Camera,
    Microphone,
    Location,
    Notifications,
}

#[derive(Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Ios {
    pub plist: Map<String, Value>,
    pub entitlements: Map<String, Value>,
    pub files: Files,
    pub packages: Vec<SwiftPackage>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SwiftPackage {
    pub url: String,
    pub version: String,
    pub products: Vec<String>,
}

#[derive(Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Android {
    pub permissions: Vec<String>,
    pub libraries: Vec<String>,
    pub plugins: Vec<GradlePlugin>,
    pub files: Files,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GradlePlugin {
    pub id: String,
    pub version: String,
}

#[derive(Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Web {
    pub server: bool,
    pub files: Files,
    pub packages: Vec<String>,
}

fn first_build() -> u32 {
    1
}

impl App {
    pub fn load(variant: Option<&str>) -> Result<Self> {
        let folder = std::env::var("CARGO_MANIFEST_DIR")
            .map_err(|_| "run this command with cargo run, in the folder of an app")?;
        let metadata = output(Command::new("cargo").current_dir(&folder).args([
            "metadata",
            "--format-version",
            "1",
        ]))?;
        let mut app = Self::find(
            &serde_json::from_str(&metadata)?,
            Path::new(&folder),
            variant,
        )?;
        if let Ok(build) = std::env::var("NATIF_BUILD") {
            app.build = build.parse().map_err(|_| "NATIF_BUILD must be a number")?;
        }
        Ok(app)
    }

    fn find(metadata: &Value, folder: &Path, variant: Option<&str>) -> Result<Self> {
        let manifest = folder.join("Cargo.toml");
        let package = list(&metadata["packages"])
            .find(|package| Path::new(&text(&package["manifest_path"])) == manifest)
            .filter(|package| package["metadata"]["natif"].is_object())
            .ok_or("[package.metadata.natif] is missing from Cargo.toml")?;
        let extensions = package::extensions(metadata, package)?;
        let mut app = Self::deserialize(package::settings(package, &extensions, variant)?)
            .map_err(|error| format!("[package.metadata.natif] is wrong: {error}"))?;
        same_versions(
            (app.ios
                .packages
                .iter()
                .map(|package| (&*package.url, &*package.version)))
            .chain(
                app.android
                    .plugins
                    .iter()
                    .map(|plugin| (&*plugin.id, &*plugin.version)),
            )
            .chain(
                app.web
                    .packages
                    .iter()
                    .filter_map(|name| name.rsplit_once('@')),
            ),
        )?;
        let plain = |value: &&String| {
            !value.is_empty()
                && value
                    .chars()
                    .all(|letter| letter.is_ascii_alphanumeric() || ".-".contains(letter))
        };
        if let Some(wrong) = [&app.id]
            .into_iter()
            .chain(&app.scheme)
            .chain(&app.domains)
            .find(|value| !plain(value))
        {
            return Err(format!(
                "\"{wrong}\" is wrong: use only letters, digits, dots and hyphens"
            )
            .into());
        }
        app.icon = app.icon.map(|icon| folder.join(icon));
        if let Some(launch) = &mut app.launch {
            launch.image = launch.image.take().map(|image| folder.join(image));
        }
        app.folder = folder.into();
        app.packages = extensions
            .into_iter()
            .chain([package])
            .map(package::package)
            .collect();
        app.package = text(&package["name"]);
        app.variant = variant.map(String::from);
        app.output = match variant {
            Some(variant) => format!("{}-{variant}", app.package),
            None => app.package.clone(),
        };
        app.library = list(&package["targets"])
            .find(|target| {
                let mut kinds = list(&target["kind"]);
                kinds.any(|kind| kind == "lib" || kind == "cdylib")
            })
            .map(|target| text(&target["name"]))
            .unwrap_or_default();
        app.version = text(&package["version"]);
        app.root = text(&metadata["workspace_root"]).into();
        Ok(app)
    }

    pub fn cargo(&self, command: &str, target_dir: &Path) -> Command {
        let mut cargo = Command::new("cargo");
        cargo
            .current_dir(&self.root)
            .env("CARGO_TARGET_DIR", target_dir)
            .args([command, "--package", &self.package])
            .envs(self.permissions.keys().map(|permission| {
                let name = format!("{permission:?}").to_uppercase();
                (format!("NATIF_{name}"), "1")
            }))
            .env("NATIF_ENV", self.values());
        match &self.variant {
            Some(variant) => cargo.env("NATIF_VARIANT", variant),
            None => cargo.env_remove("NATIF_VARIANT"),
        };
        cargo
    }

    pub fn value_files(&self) -> Vec<PathBuf> {
        let variant = self.variant.iter().map(|name| format!(".env.{name}"));
        let names = [".env".to_string()].into_iter().chain(variant);
        names.map(|name| self.folder.join(name)).collect()
    }

    pub fn launch_image(&self) -> Option<&PathBuf> {
        self.launch.as_ref()?.image.as_ref()
    }

    fn values(&self) -> String {
        let files = self.value_files().into_iter().map(fs::read);
        hash(
            &files
                .map(|file| file.unwrap_or_default())
                .collect::<Vec<_>>()
                .join(&0),
        )
    }

    pub fn files(&self, folder: &str, extension: &str) -> Result<Vec<PathBuf>> {
        files(&self.folder.join(folder), extension)
    }

    pub fn languages(&self) -> Result<Vec<String>> {
        let texts = self.files("texts", "toml")?;
        let names = texts.iter().filter_map(|file| file.file_stem()?.to_str());
        let names: Vec<String> = names.map(Into::into).collect();
        Ok(match names.is_empty() {
            true => LANGUAGES.map(Into::into).into(),
            false => names,
        })
    }

    pub fn dist(&self) -> PathBuf {
        self.root.join("target/dist").join(&self.output)
    }
}

pub fn release(cargo: &mut Command, publish: bool) {
    cargo.arg("--release");
    if publish {
        cargo.envs([
            ("CARGO_PROFILE_RELEASE_OPT_LEVEL", "s"),
            ("CARGO_PROFILE_RELEASE_LTO", "fat"),
            ("CARGO_PROFILE_RELEASE_CODEGEN_UNITS", "1"),
            ("CARGO_PROFILE_RELEASE_PANIC", "abort"),
            ("CARGO_PROFILE_RELEASE_DEBUG", "line-tables-only"),
        ]);
    }
}
