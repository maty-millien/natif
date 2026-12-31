use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use serde::Deserialize;
use serde_json::Value;

use crate::{Result, output};

#[derive(Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct App {
    pub name: String,
    pub id: String,
    #[serde(default = "first_build")]
    pub build: u32,
    pub icon: Option<PathBuf>,
    pub scheme: Option<String>,
    #[serde(default)]
    pub domains: Vec<String>,
    pub team: Option<String>,
    #[serde(default)]
    pub fingerprints: Vec<String>,
    #[serde(default)]
    pub permissions: BTreeMap<Permission, String>,
    #[serde(default)]
    pub ios: Ios,
    #[serde(default)]
    pub android: Android,
    #[serde(default)]
    pub web: Web,
    #[serde(skip)]
    pub package: String,
    #[serde(skip)]
    pub library: String,
    #[serde(skip)]
    pub version: String,
    #[serde(skip)]
    pub folder: PathBuf,
    #[serde(skip)]
    pub root: PathBuf,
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
    pub plist: plist::Dictionary,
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
}

#[derive(Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Web {
    pub packages: Vec<String>,
}

fn first_build() -> u32 {
    1
}

impl App {
    pub fn load() -> Result<Self> {
        let folder = std::env::var("CARGO_MANIFEST_DIR")
            .map_err(|_| "run this command with cargo run or natif, in the folder of an app")?;
        let metadata = output(Command::new("cargo").current_dir(&folder).args([
            "metadata",
            "--no-deps",
            "--format-version",
            "1",
        ]))?;
        let mut app = Self::find(&serde_json::from_str(&metadata)?, Path::new(&folder))?;
        if let Ok(build) = std::env::var("NATIF_BUILD") {
            app.build = build.parse().map_err(|_| "NATIF_BUILD must be a number")?;
        }
        Ok(app)
    }

    fn find(metadata: &Value, folder: &Path) -> Result<Self> {
        let text = |value: &Value| value.as_str().unwrap_or_default().to_string();
        let manifest = folder.join("Cargo.toml");
        let package = metadata["packages"]
            .as_array()
            .into_iter()
            .flatten()
            .find(|package| Path::new(&text(&package["manifest_path"])) == manifest)
            .filter(|package| package["metadata"]["natif"].is_object())
            .ok_or("[package.metadata.natif] is missing from Cargo.toml")?;
        let mut app = Self::deserialize(&package["metadata"]["natif"])
            .map_err(|error| format!("[package.metadata.natif] is wrong: {error}"))?;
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
        app.folder = folder.into();
        app.package = text(&package["name"]);
        app.library = package["targets"]
            .as_array()
            .into_iter()
            .flatten()
            .find(|target| {
                let kinds = target["kind"].as_array().into_iter().flatten();
                kinds
                    .into_iter()
                    .any(|kind| kind == "lib" || kind == "cdylib")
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
            }));
        cargo
    }

    pub fn files(&self, folder: &str, extension: &str) -> Result<Vec<PathBuf>> {
        let folder = self.folder.join(folder);
        if !folder.is_dir() {
            return Ok(vec![]);
        }
        let mut files = fs::read_dir(folder)?
            .map(|entry| Ok(entry?.path()))
            .collect::<Result<Vec<_>>>()?;
        files.retain(|file| file.extension().is_some_and(|end| end == extension));
        files.sort();
        Ok(files)
    }

    pub fn dist(&self) -> PathBuf {
        self.root.join("target/dist").join(&self.package)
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

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn find(config: Value) -> Result<App> {
        let metadata = json!({
            "workspace_root": "/work",
            "packages": [{
                "name": "notes",
                "version": "1.2.0",
                "manifest_path": "/work/notes/Cargo.toml",
                "metadata": { "natif": config },
                "targets": [
                    { "kind": ["bin"], "name": "notes" },
                    { "kind": ["lib", "cdylib"], "name": "notes_app" },
                ],
            }],
        });
        App::find(&metadata, Path::new("/work/notes"))
    }

    #[test]
    fn reads_the_settings() {
        let app = find(json!({ "name": "Notes", "id": "com.a.notes", "icon": "i.png" })).unwrap();
        assert_eq!((app.version.as_str(), app.build), ("1.2.0", 1));
        assert_eq!(app.library, "notes_app");
        assert_eq!(app.icon, Some("/work/notes/i.png".into()));
    }

    #[test]
    fn reports_wrong_settings() {
        for (config, message) in [
            (json!({ "name": "Notes" }), "missing field `id`"),
            (json!({ "name": "N", "id": "a.b", "icn": "" }), "`icn`"),
            (json!({ "name": "N", "id": "a\"b" }), "\"a\"b\" is wrong"),
        ] {
            let error = find(config).err().unwrap().to_string();
            assert!(error.contains(message), "{error}");
        }
    }
}
