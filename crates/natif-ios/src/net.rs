use std::env::current_exe;
use std::fs::{self, File};
use std::io::{self, Write};
use std::path::PathBuf;
use std::ptr::NonNull;
use std::rc::Rc;

use base64::{Engine, prelude::BASE64_STANDARD};
use block2::RcBlock;
use objc2::AnyThread;
use objc2::rc::Retained;
use objc2::runtime::ProtocolObject;
use objc2_foundation::*;
use objc2_ui_kit::{
    UIImage, UIImageView, UIMutableTraits, UITraitCollection, UIUserInterfaceStyle,
};

use natif_core::{Body, Id, Request, Response, SHIPPED, Upload};

use crate::app::{app, later, node};
use crate::node::Node;
use crate::{disk, log, share};

const BOUNDARY: &str = "natif-boundary";
const MEMORY_CACHE: usize = 20 << 20;
const DISK_CACHE: usize = 200 << 20;
const IMAGE_CACHE: usize = 64 << 20;

pub fn image_cache() -> Retained<NSCache<NSString, UIImage>> {
    let cache = unsafe { NSCache::new() };
    unsafe { cache.setTotalCostLimit(IMAGE_CACHE) };
    cache
}

pub fn session() -> Retained<NSURLSession> {
    let configuration = NSURLSessionConfiguration::defaultSessionConfiguration();
    configuration.setURLCache(Some(
        &NSURLCache::initWithMemoryCapacity_diskCapacity_directoryURL(
            NSURLCache::alloc(),
            MEMORY_CACHE,
            DISK_CACHE,
            None,
        ),
    ));
    NSURLSession::sessionWithConfiguration(&configuration)
}

type Loaded = Result<(Retained<NSData>, Retained<NSURLResponse>), String>;
type Receiver = RcBlock<dyn Fn(*mut NSData, *mut NSURLResponse, *mut NSError)>;

fn receiver(done: impl Fn(Loaded) + 'static) -> Receiver {
    RcBlock::new(move |data, response, error: *mut NSError| {
        let data = unsafe { Retained::retain(data) };
        let response = unsafe { Retained::retain(response) };
        let error = unsafe { error.as_ref() }.map(|error| match error.code() {
            code if code == NSURLErrorTimedOut => "timeout".into(),
            _ => error.localizedDescription().to_string(),
        });
        done(match (data.zip(response), error) {
            (Some(loaded), None) => Ok(loaded),
            (_, error) => Err(error.unwrap_or_default()),
        });
    })
}

enum Content {
    Nothing,
    Bytes(Vec<u8>),
    File(PathBuf),
    Draft(PathBuf),
}

pub fn fetch(id: Id, mut request: Request) {
    app().loads.borrow_mut().insert(id, None);
    let (body, files) = (request.body.take(), std::mem::take(&mut request.files));
    if body.is_none() && files.is_empty() {
        return start(id, &request, Content::Nothing);
    }
    if !files.is_empty() {
        let kind = format!("multipart/form-data; boundary={BOUNDARY}");
        request.headers.push(("Content-Type".into(), kind));
    }
    disk::aside(move || {
        let content = content(body, &files);
        later(move || match content {
            Ok(content) => start(id, &request, content),
            Err(error) => finish(id, Err(format!("The file cannot be read: {error}"))),
        });
    });
}

pub fn abort(id: Id) {
    if let Some(Some(task)) = app().loads.borrow_mut().remove(&id) {
        task.cancel();
    }
}

fn finish(id: Id, result: Result<Response, String>) {
    let is_wanted = app().loads.borrow_mut().remove(&id).is_some();
    if is_wanted {
        natif_core::fetched(id, result);
    }
}

fn start(id: Id, request: &Request, content: Content) {
    let draft = match &content {
        Content::Draft(path) => Some(path.clone()),
        _ => None,
    };
    let clean = move || draft.iter().for_each(|path| drop(fs::remove_file(path)));
    if !app().loads.borrow().contains_key(&id) {
        return clean();
    }
    let Some(url) = NSURL::URLWithString(&NSString::from_str(&request.url)) else {
        let error = format!("Invalid address: {}", request.url);
        clean();
        return later(move || finish(id, Err(error)));
    };
    let native = NSMutableURLRequest::requestWithURL(&url);
    native.setHTTPMethod(&NSString::from_str(&request.method));
    native.setTimeoutInterval(f64::from(request.timeout) / 1000.0);
    native.setCachePolicy(NSURLRequestCachePolicy::ReloadIgnoringLocalCacheData);
    for (name, value) in &request.headers {
        native.setValue_forHTTPHeaderField(
            Some(&NSString::from_str(value)),
            &NSString::from_str(name),
        );
    }
    let receive = receiver(move |result| {
        clean();
        let result = result.map(|(data, response)| {
            let response = response.downcast_ref::<NSHTTPURLResponse>();
            Response {
                status: response.map_or(0, |response| response.statusCode() as u16),
                headers: response.map(headers).unwrap_or_default(),
                body: data.to_vec(),
            }
        });
        later(move || finish(id, result));
    });
    let session = &app().session;
    let task = match content {
        Content::File(path) | Content::Draft(path) => unsafe {
            let file = share::file_url(&path);
            session
                .uploadTaskWithRequest_fromFile_completionHandler(&native, &file, &receive)
                .into_super()
        },
        content => {
            if let Content::Bytes(bytes) = content {
                native.setHTTPBody(Some(&NSData::from_vec(bytes)));
            }
            unsafe { session.dataTaskWithRequest_completionHandler(&native, &receive) }
        }
    };
    task.resume();
    app().loads.borrow_mut().insert(id, Some(task));
}

fn headers(response: &NSHTTPURLResponse) -> Vec<(String, String)> {
    let (names, values) = response.allHeaderFields().to_vecs();
    let pairs = names.iter().zip(&values).filter_map(|(name, value)| {
        let name = name.downcast_ref::<NSString>()?.to_string();
        let value = value.downcast_ref::<NSString>()?.to_string();
        Some((name.to_lowercase(), value))
    });
    pairs.collect()
}

fn content(body: Option<Body>, files: &[Upload]) -> io::Result<Content> {
    if !files.is_empty() {
        let path = disk::temporary("upload");
        multipart(&mut File::create(&path)?, body, files)?;
        return Ok(Content::Draft(path));
    }
    Ok(match body {
        Some(Body::File(address)) => {
            let path = disk::path(&address)?;
            fs::metadata(&path)?;
            Content::File(path)
        }
        Some(body) => Content::Bytes(bytes(body)?),
        None => Content::Nothing,
    })
}

fn bytes(body: Body) -> io::Result<Vec<u8>> {
    match body {
        Body::Text(text) => Ok(text.into_bytes()),
        Body::Base64(text) => BASE64_STANDARD.decode(text).map_err(io::Error::other),
        Body::File(address) => fs::read(disk::path(&address)?),
    }
}

fn multipart(form: &mut File, body: Option<Body>, files: &[Upload]) -> io::Result<()> {
    let quoted = |text: &str| text.replace('"', "%22").replace(['\r', '\n'], " ");
    let part = |form: &mut File, place: String, kind: &str| {
        write!(
            form,
            "--{BOUNDARY}\r\nContent-Disposition: form-data; {place}\r\nContent-Type: {kind}\r\n\r\n"
        )
    };
    if let Some(body) = body {
        let kind = match body {
            Body::Text(_) => "application/json",
            _ => "application/octet-stream",
        };
        part(form, "name=\"data\"".into(), kind)?;
        form.write_all(&bytes(body)?)?;
        form.write_all(b"\r\n")?;
    }
    for file in files {
        let (field, name) = (quoted(&file.field), quoted(&file.name));
        let place = format!("name=\"{field}\"; filename=\"{name}\"");
        part(form, place, &file.kind)?;
        io::copy(&mut File::open(disk::path(&file.address)?)?, form)?;
        form.write_all(b"\r\n")?;
    }
    write!(form, "--{BOUNDARY}--\r\n")
}

pub fn load_image(node: &Rc<Node>) {
    let source = node.value.borrow().clone();
    let file = (disk::path(&source).ok()).filter(|_| disk::is_app_file(&source));
    let changed = (file.as_ref()).and_then(|file| fs::metadata(file).ok()?.modified().ok());
    let name = match changed {
        Some(changed) => format!("{source} {changed:?}"),
        None => source.clone(),
    };
    let key = NSString::from_str(&name);
    let cached = unsafe { app().images.objectForKey(&key) };
    show_image(node, cached.as_deref());
    if cached.is_some() {
        return;
    }
    if let Some(name) = source.strip_prefix(SHIPPED) {
        match shipped(name) {
            Some(image) => {
                keep(&key, &image);
                show_image(node, Some(&image));
            }
            None => log(&format!(
                "No image is named {name} in assets/images. Write the name without its end, such as .png or @2x"
            )),
        }
        return;
    }
    let url = match file {
        Some(file) => Some(share::file_url(&file)),
        None => NSURL::URLWithString(&key),
    };
    let Some(url) = url else {
        return;
    };
    let id = node.id;
    let receive = receiver(move |result| {
        let image = (result.ok())
            .and_then(|(data, _)| UIImage::imageWithData(&data))
            .and_then(|image| image.imageByPreparingForDisplay());
        let (source, name) = (source.clone(), name.clone());
        later(move || {
            let Some(image) = image else {
                return;
            };
            keep(&NSString::from_str(&name), &image);
            if let Some(node) = self::node(id)
                && *node.value.borrow() == source
            {
                show_image(&node, Some(&image));
            }
        });
    });
    let request = NSURLRequest::requestWithURL(&url);
    let session = &app().session;
    unsafe { session.dataTaskWithRequest_completionHandler(&request, &receive) }.resume();
}

fn keep(key: &NSString, image: &UIImage) {
    let size = unsafe { image.size() };
    let bytes = (size.width * size.height * 4.0) as usize;
    unsafe { app().images.setObject_forKey_cost(image, key, bytes) };
}

fn shipped(name: &str) -> Option<Retained<UIImage>> {
    let folder = current_exe().ok()?.with_file_name("images");
    let densities = match unsafe { UITraitCollection::currentTraitCollection().displayScale() } {
        3.0.. => [3, 2, 1],
        _ => [2, 3, 1],
    };
    let open = |end: &str| {
        densities.iter().find_map(|density| {
            let data = fs::read(folder.join(format!("{name}@{density}x{end}"))).ok()?;
            UIImage::imageWithData_scale(&NSData::from_vec(data), f64::from(*density))
        })
    };
    let Some(image) = open("") else {
        return UIImage::imageNamed(&NSString::from_str(&format!("image-{name}")));
    };
    if let Some(dark) = open("-dark") {
        let scale = unsafe { dark.scale() };
        let change = RcBlock::new(
            move |traits: NonNull<ProtocolObject<dyn UIMutableTraits>>| {
                let traits = unsafe { traits.as_ref() };
                traits.setUserInterfaceStyle(UIUserInterfaceStyle::Dark);
                traits.setDisplayScale(scale);
            },
        );
        let traits =
            unsafe { UITraitCollection::traitCollectionWithTraits(RcBlock::as_ptr(&change)) };
        unsafe {
            image
                .imageAsset()?
                .registerImage_withTraitCollection(&dark, &traits)
        };
    }
    Some(image)
}

fn show_image(node: &Node, image: Option<&UIImage>) {
    if let Some(view) = node.inner_as::<UIImageView>() {
        view.setImage(image);
    }
    node.refresh();
}
