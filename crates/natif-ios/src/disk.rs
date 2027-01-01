use std::fs;
use std::io::{self, ErrorKind};
use std::path::{Path, PathBuf};
use std::sync::LazyLock;
use std::sync::mpsc::{Sender, channel};
use std::thread;

use base64::{Engine, prelude::BASE64_STANDARD};
use objc2_foundation::{NSHomeDirectory, NSString, NSTemporaryDirectory, NSURL, NSUUID};

use natif_core::{Disk, Id};

use crate::app::later;

const APP: &str = "app:";

type Job = Box<dyn FnOnce() + Send>;

static JOBS: LazyLock<Sender<Job>> = LazyLock::new(|| {
    let (sender, jobs) = channel::<Job>();
    thread::spawn(move || jobs.into_iter().for_each(|job| job()));
    sender
});

pub fn aside(job: impl FnOnce() + Send + 'static) {
    JOBS.send(Box::new(job)).unwrap();
}

pub fn run(id: Id, disk: Disk) {
    aside(move || {
        let result = act(disk).map_err(|error| match error.kind() {
            ErrorKind::NotFound => "missing".into(),
            _ => error.to_string(),
        });
        later(move || natif_core::replied(id, result));
    });
}

fn act(disk: Disk) -> io::Result<String> {
    match disk {
        Disk::Read(path) => return Ok(BASE64_STANDARD.encode(fs::read(file(&path))?)),
        Disk::List(folder) => return list(&folder),
        Disk::Write { path, base64 } => {
            let bytes = BASE64_STANDARD.decode(base64).map_err(io::Error::other)?;
            put(&path, |draft| fs::write(draft, bytes))?;
        }
        Disk::Import { address, path } => {
            let from = self::path(&address)?;
            put(&path, |draft| fs::copy(from, draft).map(drop))?;
        }
        Disk::Move { from, to } => {
            fs::metadata(file(&from))?;
            fs::rename(file(&from), with_folder(&to)?)?;
        }
        Disk::Delete(path) => {
            let path = file(&path);
            match fs::metadata(&path)?.is_dir() {
                true => fs::remove_dir_all(path)?,
                false => fs::remove_file(path)?,
            }
        }
    }
    Ok(String::new())
}

fn list(folder: &str) -> io::Result<String> {
    let folder = file(folder);
    if folder == file("") {
        fs::create_dir_all(&folder)?;
    }
    let names = fs::read_dir(folder)?.map(|entry| {
        let entry = entry?;
        let end = if entry.file_type()?.is_dir() { "/" } else { "" };
        Ok(format!("{}{end}", entry.file_name().to_string_lossy()))
    });
    let mut names = names.collect::<io::Result<Vec<_>>>()?;
    names.sort();
    Ok(serde_json::to_string(&names)?)
}

fn put(path: &str, write: impl FnOnce(&Path) -> io::Result<()>) -> io::Result<()> {
    let draft = temporary("draft");
    write(&draft)?;
    fs::rename(draft, with_folder(path)?)
}

fn with_folder(path: &str) -> io::Result<PathBuf> {
    let path = file(path);
    fs::create_dir_all(path.parent().unwrap())?;
    Ok(path)
}

fn file(path: &str) -> PathBuf {
    PathBuf::from(NSHomeDirectory().to_string())
        .join("Library/Application Support/files")
        .join(path)
}

pub fn temporary(name: &str) -> PathBuf {
    let unique = NSUUID::UUID().UUIDString();
    PathBuf::from(NSTemporaryDirectory().to_string()).join(format!("{unique}-{name}"))
}

pub fn is_app_file(address: &str) -> bool {
    address.starts_with(APP)
}

pub fn path(address: &str) -> io::Result<PathBuf> {
    if let Some(path) = address.strip_prefix(APP) {
        return Ok(file(path));
    }
    let url = NSURL::URLWithString(&NSString::from_str(address));
    let path = url.filter(|url| url.isFileURL()).and_then(|url| url.path());
    path.map(|path| path.to_string().into())
        .ok_or(ErrorKind::NotFound.into())
}
