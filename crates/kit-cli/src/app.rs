use std::path::{Path, PathBuf};
use std::process::Command;

use serde_json::Value;

use crate::{Result, output};

pub struct App {
    pub package: String,
    pub name: String,
    pub id: String,
    pub root: PathBuf,
}

impl App {
    pub fn load() -> Result<Self> {
        let metadata =
            output(Command::new("cargo").args(["metadata", "--no-deps", "--format-version", "1"]))?;
        Self::find(
            &serde_json::from_str(&metadata)?,
            Path::new(&std::env::var("CARGO_MANIFEST_DIR")?),
        )
    }

    fn find(metadata: &Value, folder: &Path) -> Result<Self> {
        let package = metadata["packages"]
            .as_array()
            .into_iter()
            .flatten()
            .find(|package| {
                let manifest = Path::new(package["manifest_path"].as_str().unwrap_or_default());
                package["metadata"]["kit"].is_object()
                    && manifest.parent().is_some_and(|app| folder.starts_with(app))
            })
            .ok_or("[package.metadata.kit] is missing from Cargo.toml")?;
        let config = &package["metadata"]["kit"];
        let setting = |key: &str| {
            config[key]
                .as_str()
                .map(String::from)
                .ok_or(format!("{key} is missing from [package.metadata.kit]"))
        };
        Ok(Self {
            package: package["name"].as_str().unwrap_or_default().into(),
            name: setting("name")?,
            id: setting("id")?,
            root: metadata["workspace_root"]
                .as_str()
                .unwrap_or_default()
                .into(),
        })
    }

    pub fn fill(&self, template: &str) -> String {
        let name = self
            .name
            .replace('&', "&amp;")
            .replace('<', "&lt;")
            .replace('"', "&quot;");
        template
            .replace("{{package}}", &self.package)
            .replace("{{id}}", &self.id)
            .replace("{{name}}", &name)
    }

    pub fn cargo(&self, target_dir: &Path) -> Command {
        let mut cargo = Command::new("cargo");
        cargo
            .current_dir(&self.root)
            .env("CARGO_TARGET_DIR", target_dir)
            .args(["build", "--package", &self.package]);
        cargo
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn metadata(config: Value) -> Value {
        json!({
            "workspace_root": "/work",
            "packages": [{
                "name": "notes",
                "manifest_path": "/work/notes/Cargo.toml",
                "metadata": { "kit": config },
            }],
        })
    }

    #[test]
    fn reads_the_config_and_fills_templates() {
        let metadata = metadata(json!({ "name": "Notes & Co", "id": "com.example.notes" }));
        let app = App::find(&metadata, Path::new("/work/notes/src")).unwrap();
        assert_eq!(
            app.fill("{{package}} {{id}} {{name}}"),
            "notes com.example.notes Notes &amp; Co"
        );
        assert!(App::find(&metadata, Path::new("/work")).is_err());
    }

    #[test]
    fn reports_a_missing_setting() {
        let error = App::find(
            &metadata(json!({ "name": "Notes" })),
            Path::new("/work/notes"),
        )
        .err()
        .unwrap();
        assert_eq!(
            error.to_string(),
            "id is missing from [package.metadata.kit]"
        );
    }
}
