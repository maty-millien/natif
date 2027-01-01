use std::fmt;

use base64::{Engine, prelude::BASE64_STANDARD};
use serde::{Deserialize, Deserializer};

use crate::device::{Photo, Refusal, attempt, request};
use crate::language::word;
use crate::native::{Bytes, decode};
use crate::task::reply;
use crate::words;
use crate::{Disk, Id, Op, Pick, Share, Upload, protocol};

const OWN: &str = "app:";

#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct File {
    name: String,
    address: String,
    kind: String,
    size: Option<u64>,
}

impl File {
    fn new(name: &str, address: String) -> Self {
        let kind = mime_guess::from_path(name).first_or_octet_stream();
        Self {
            name: name.into(),
            address,
            kind: kind.to_string(),
            size: None,
        }
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    pub fn kind(&self) -> &str {
        &self.kind
    }

    pub fn size(&self) -> Option<u64> {
        self.size
    }

    pub(crate) fn upload(self, field: String) -> Upload {
        Upload {
            field,
            address: self.address,
            name: self.name,
            kind: self.kind,
        }
    }
}

impl From<File> for String {
    fn from(file: File) -> Self {
        file.address
    }
}

impl From<Photo> for File {
    fn from(photo: Photo) -> Self {
        Self::new("photo.jpg", photo.into())
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum FileError {
    Missing,
    WrongPath,
    Other(String),
}

impl fmt::Display for FileError {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            Self::Missing => f.write_str(&word(&words::missing_file)),
            Self::WrongPath => f.write_str(&word(&words::wrong_path)),
            Self::Other(message) => write!(f, "{message}"),
        }
    }
}

impl From<String> for FileError {
    fn from(error: String) -> Self {
        match error.as_str() {
            "missing" => Self::Missing,
            _ => Self::Other(error),
        }
    }
}

fn checked(path: &str) -> Result<String, FileError> {
    let is_wrong = |part: &str| matches!(part, "" | "." | "..");
    match path.split('/').any(is_wrong) {
        true => Err(FileError::WrongPath),
        false => Ok(path.into()),
    }
}

async fn disk(action: Disk) -> Result<String, FileError> {
    Ok(reply(|id| Op::Disk(id, action)).await?)
}

pub async fn read_file(path: &str) -> Result<Bytes, FileError> {
    let text = disk(Disk::Read(checked(path)?)).await?;
    let bytes = BASE64_STANDARD.decode(text);
    Ok(Bytes(bytes.map_err(|error| error.to_string())?))
}

pub async fn read_text(path: &str) -> Result<String, FileError> {
    let Bytes(bytes) = read_file(path).await?;
    Ok(String::from_utf8(bytes).map_err(|error| error.to_string())?)
}

pub async fn write_file(path: &str, bytes: Bytes) -> Result<(), FileError> {
    let path = checked(path)?;
    let base64 = BASE64_STANDARD.encode(bytes.0);
    disk(Disk::Write { path, base64 }).await.map(drop)
}

pub async fn write_text(path: &str, text: impl Into<String>) -> Result<(), FileError> {
    write_file(path, Bytes(text.into().into_bytes())).await
}

pub async fn keep_file(file: impl Into<File>, path: &str) -> Result<(), FileError> {
    let (address, path) = (file.into().address, checked(path)?);
    disk(Disk::Import { address, path }).await.map(drop)
}

pub async fn list_files(folder: &str) -> Result<Vec<String>, FileError> {
    let folder = match folder.strip_suffix('/').unwrap_or(folder) {
        "" if folder.is_empty() => String::new(),
        folder => checked(folder)?,
    };
    Ok(decode(&disk(Disk::List(folder)).await?)?)
}

pub async fn move_file(from: &str, to: &str) -> Result<(), FileError> {
    let (from, to) = (checked(from)?, checked(to)?);
    disk(Disk::Move { from, to }).await.map(drop)
}

pub async fn delete_file(path: &str) -> Result<(), FileError> {
    disk(Disk::Delete(checked(path)?)).await.map(drop)
}

pub fn app_file(path: &str) -> File {
    let path = checked(path).unwrap_or_default();
    let name = path.rsplit('/').next().unwrap_or_default();
    File::new(name, format!("{OWN}{path}"))
}

pub fn choose_file(kinds: &[&str], done: impl FnOnce(Result<File, Refusal>) + 'static) {
    pick(kinds, false, |files| {
        done(files.and_then(|files| files.into_iter().next().ok_or(Refusal::Cancelled)))
    });
}

pub fn choose_files(kinds: &[&str], done: impl FnOnce(Result<Vec<File>, Refusal>) + 'static) {
    pick(kinds, true, done);
}

fn pick(kinds: &[&str], many: bool, done: impl FnOnce(Result<Vec<File>, Refusal>) + 'static) {
    let kinds = kinds.iter().map(|kind| kind.to_string()).collect();
    request(
        |id| Op::Pick(id, Pick { kinds, many }),
        |reply| {
            done(
                reply
                    .and_then(|files| decode(&files))
                    .map_err(Refusal::from),
            )
        },
    );
}

impl Share {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn text(text: impl Into<String>) -> Self {
        Self {
            text: Some(text.into()),
            ..Self::new()
        }
    }

    pub fn link(self, link: impl Into<String>) -> Self {
        Self {
            link: Some(link.into()),
            ..self
        }
    }

    pub fn file(mut self, file: impl Into<File>) -> Self {
        self.files.push(file.into().address);
        self
    }
}

pub fn share(share: Share, done: impl FnOnce(Result<(), Refusal>) + 'static) {
    attempt(|id| Op::Share(id, share), done);
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
pub enum Clip {
    Text(String),
    Image(#[serde(deserialize_with = "pasted")] File),
}

pub fn copy_text(text: impl Into<String>) {
    copy(protocol::Clip::Text(text.into()));
}

pub fn copy_image(image: impl Into<File>) {
    copy(protocol::Clip::Image(image.into().address));
}

fn copy(clip: protocol::Clip) {
    attempt(|id: Id| Op::Copy(id, clip), |_| {});
}

pub fn paste(done: impl FnOnce(Result<Option<Clip>, Refusal>) + 'static) {
    request(Op::Paste, |reply| {
        done(reply.and_then(|clip| decode(&clip)).map_err(Refusal::from))
    });
}

fn pasted<'de, D: Deserializer<'de>>(deserializer: D) -> Result<File, D::Error> {
    let address = String::deserialize(deserializer)?;
    let name = address.rsplit('/').next().unwrap_or_default();
    let has_kind = mime_guess::from_path(name).first().is_some();
    let name = if has_kind { name } else { "image.png" }.to_string();
    Ok(File::new(&name, address))
}
