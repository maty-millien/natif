use std::collections::HashMap;
use std::fs;
use std::path::{Component, Path, PathBuf};

use serde_json::{Map, Value, json};

use crate::Result;
use crate::app::Files;

const SYSTEMS: [&str; 3] = ["ios", "android", "web"];

pub struct Package {
    pub name: String,
    pub folder: PathBuf,
}

impl Package {
    pub fn native(&self, system: &str) -> PathBuf {
        self.folder.join("src/native").join(system)
    }

    pub fn files(&self, system: &str, extension: &str) -> Result<Vec<PathBuf>> {
        files(&self.native(system), extension)
    }
}

pub fn files(folder: &Path, extension: &str) -> Result<Vec<PathBuf>> {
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

pub fn text(value: &Value) -> String {
    value.as_str().unwrap_or_default().into()
}

pub fn list(value: &Value) -> impl Iterator<Item = &Value> {
    value.as_array().into_iter().flatten()
}

pub fn package(metadata: &Value) -> Package {
    let manifest = PathBuf::from(text(&metadata["manifest_path"]));
    Package {
        name: text(&metadata["name"]),
        folder: manifest.parent().unwrap_or(&manifest).into(),
    }
}

pub fn extensions<'a>(metadata: &'a Value, app: &Value) -> Result<Vec<&'a Value>> {
    let nodes: HashMap<_, _> = list(&metadata["resolve"]["nodes"])
        .map(|node| (&node["id"], node))
        .collect();
    let mut ids = vec![&app["id"]];
    let mut index = 0;
    while let Some(id) = ids.get(index) {
        for dependency in nodes
            .get(id)
            .into_iter()
            .flat_map(|node| list(&node["deps"]))
        {
            let is_used = list(&dependency["dep_kinds"]).any(|kind| kind["kind"].is_null());
            if is_used && !ids.contains(&&dependency["pkg"]) {
                ids.push(&dependency["pkg"]);
            }
        }
        index += 1;
    }
    let mut extensions: Vec<_> = list(&metadata["packages"])
        .filter(|package| ids[1..].contains(&&package["id"]))
        .filter(|package| package["metadata"]["natif"].is_object())
        .collect();
    extensions.sort_by_key(|package| text(&package["name"]));
    for pair in extensions.windows(2) {
        if pair[0]["name"] == pair[1]["name"] {
            return Err(format!(
                "the app uses two versions of the extension {}",
                pair[0]["name"]
            )
            .into());
        }
    }
    Ok(extensions)
}

pub fn settings(app: &Value, extensions: &[&Value], variant: Option<&str>) -> Result<Value> {
    let (own, mut all) = (located(&chosen(app, variant)?), json!({}));
    for extension in extensions {
        let settings = located(extension);
        let allowed = ["permissions", "ios", "android", "web"];
        let mut names = settings.as_object().into_iter().flat_map(Map::keys);
        let name = text(&extension["name"]);
        if let Some(wrong) = names.find(|name| !allowed.contains(&name.as_str())) {
            return Err(format!(
                "the extension {name} cannot set {wrong} in [package.metadata.natif]"
            )
            .into());
        }
        merge(&mut all, &settings, "", &|path| {
            match own.pointer(path) {
            Some(_) => Ok(()),
            None => Err(format!(
                "the extension {name} and another one give different values to {}. Choose one in [package.metadata.natif] of the app",
                path.trim_start_matches('/')
            )
            .into()),
        }
        })?;
    }
    merge(&mut all, &own, "", &|_| Ok(()))?;
    Ok(all)
}

fn chosen(app: &Value, variant: Option<&str>) -> Result<Value> {
    let mut app = app.clone();
    let settings = app["metadata"]["natif"].as_object_mut();
    let variants = settings.and_then(|settings| settings.remove("variants"));
    if let Some(name) = variant {
        let changes = variants.as_ref().and_then(|variants| variants.get(name));
        let changes = changes.ok_or_else(|| {
            format!("no variant is named {name}: add [package.metadata.natif.variants.{name}]")
        })?;
        replace(&mut app["metadata"]["natif"], changes);
    }
    Ok(app)
}

fn replace(base: &mut Value, changes: &Value) {
    match (base, changes) {
        (Value::Object(base), Value::Object(changes)) => {
            for (key, value) in changes {
                replace(base.entry(key).or_insert(Value::Null), value);
            }
        }
        (base, value) => *base = value.clone(),
    }
}

fn located(package: &Value) -> Value {
    let folder = self::package(package).folder;
    let mut settings = package["metadata"]["natif"].clone();
    for system in SYSTEMS {
        let files = settings.pointer_mut(&format!("/{system}/files"));
        for source in files
            .and_then(Value::as_object_mut)
            .into_iter()
            .flat_map(Map::values_mut)
        {
            *source = json!(folder.join(text(source)));
        }
    }
    settings
}

pub fn merge(
    base: &mut Value,
    added: &Value,
    path: &str,
    replace: &dyn Fn(&str) -> Result,
) -> Result {
    match (base, added) {
        (Value::Object(base), Value::Object(added)) => {
            for (key, value) in added {
                let path = format!("{path}/{}", key.replace('~', "~0").replace('/', "~1"));
                match base.get_mut(key) {
                    Some(base) => merge(base, value, &path, replace)?,
                    None => drop(base.insert(key.clone(), value.clone())),
                }
            }
        }
        (Value::Array(base), Value::Array(added)) => {
            for value in added {
                if !base.contains(value) {
                    base.push(value.clone());
                }
            }
        }
        (base, added) if base == added => {}
        (base, added) => {
            replace(path)?;
            *base = added.clone();
        }
    }
    Ok(())
}

pub fn same_versions<'a>(libraries: impl Iterator<Item = (&'a str, &'a str)>) -> Result {
    let mut versions = HashMap::new();
    for (name, version) in libraries {
        let other = *versions.entry(name).or_insert(version);
        if other != version {
            return Err(format!("{name} is needed in two versions, {other} and {version}").into());
        }
    }
    Ok(())
}

pub fn add_files(files: &Files, folder: &Path, used: &Path) -> Result {
    for (name, source) in files {
        let mut parts = Path::new(name).components();
        if !parts.all(|part| matches!(part, Component::Normal(_))) {
            return Err(format!("{name} is not a path inside the app").into());
        }
        if used.join(name).exists() {
            return Err(format!("the file {name} is already made by natif").into());
        }
        let target = folder.join(name);
        fs::create_dir_all(target.parent().unwrap_or(folder))?;
        fs::copy(source, target)
            .map_err(|error| format!("could not copy {}: {error}", source.display()))?;
    }
    Ok(())
}
