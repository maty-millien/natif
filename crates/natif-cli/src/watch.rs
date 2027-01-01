use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::thread::sleep;
use std::time::{Duration, SystemTime};

use crate::app::App;
use crate::{Result, output};

pub type Files = BTreeMap<PathBuf, SystemTime>;

pub fn paths(app: &App) -> Result<Vec<PathBuf>> {
    let mut tree = app.cargo("tree", &app.root.join("target"));
    tree.args(["--target", "all", "--edges", "normal,build"])
        .args(["--prefix", "none"]);
    let packages = output(&mut tree)?;
    let local = packages
        .lines()
        .filter_map(|line| line.rsplit_once(" (")?.1.strip_suffix(')'))
        .filter(|source| source.starts_with('/'))
        .flat_map(|folder| {
            ["src", "assets", "texts", "build.rs", "Cargo.toml"]
                .map(|name| Path::new(folder).join(name))
        });
    let settings = [app.root.join("Cargo.toml")];
    let files = [&app.ios.files, &app.android.files, &app.web.files];
    let files = files.into_iter().flat_map(|files| files.values().cloned());
    Ok(local
        .chain(settings)
        .chain(app.icon.clone())
        .chain(app.launch_image().cloned())
        .chain(app.value_files())
        .chain(files)
        .collect())
}

pub fn files(paths: &[PathBuf]) -> Files {
    let mut files = Files::new();
    paths.iter().for_each(|path| collect(path, &mut files));
    files
}

fn collect(path: &Path, files: &mut Files) {
    let Ok(entries) = fs::read_dir(path) else {
        let changed = fs::metadata(path).and_then(|file| file.modified());
        files.extend(changed.map(|time| (path.into(), time)));
        return;
    };
    for entry in entries.flatten() {
        if !entry.file_name().to_string_lossy().starts_with('.') {
            collect(&entry.path(), files);
        }
    }
}

pub fn wait(paths: &[PathBuf], mut before: Files) {
    let mut has_changed = false;
    loop {
        sleep(Duration::from_millis(50));
        let now = files(paths);
        if now != before {
            has_changed = true;
            before = now;
        } else if has_changed {
            return;
        }
    }
}
