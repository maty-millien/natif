use std::env::current_exe;
use std::fs;
use std::ptr::NonNull;
use std::rc::Rc;

use block2::RcBlock;
use objc2::AnyThread;
use objc2::rc::Retained;
use objc2::runtime::ProtocolObject;
use objc2_foundation::*;
use objc2_ui_kit::{
    UIImage, UIImageView, UIMutableTraits, UITraitCollection, UIUserInterfaceStyle,
};

use natif_core::{Id, Request, Response, SHIPPED};

use crate::app::{app, later, node};
use crate::log;
use crate::node::Node;

const TIMEOUT: f64 = 30.0;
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

fn load(request: &NSURLRequest, done: impl Fn(Loaded) + 'static) {
    let handler = RcBlock::new(move |data, response, error: *mut NSError| {
        let data = unsafe { Retained::retain(data) };
        let response = unsafe { Retained::retain(response) };
        let error = unsafe { error.as_ref() }.map(|error| error.localizedDescription());
        done(match (data.zip(response), error) {
            (Some(loaded), None) => Ok(loaded),
            (_, error) => Err(error.unwrap_or_default().to_string()),
        });
    });
    let session = &app().session;
    unsafe { session.dataTaskWithRequest_completionHandler(request, &handler) }.resume();
}

pub fn fetch(id: Id, request: Request) {
    let Some(url) = NSURL::URLWithString(&NSString::from_str(&request.url)) else {
        let error = format!("Invalid address: {}", request.url);
        return later(move || natif_core::fetched(id, Err(error)));
    };
    let native = NSMutableURLRequest::requestWithURL(&url);
    native.setHTTPMethod(&NSString::from_str(&request.method));
    native.setTimeoutInterval(TIMEOUT);
    native.setCachePolicy(NSURLRequestCachePolicy::ReloadIgnoringLocalCacheData);
    for (name, value) in &request.headers {
        native.setValue_forHTTPHeaderField(
            Some(&NSString::from_str(value)),
            &NSString::from_str(name),
        );
    }
    let body = match request.files.is_empty() {
        true => request.body.map(String::into_bytes),
        false => {
            let kind = ns_string!("multipart/form-data; boundary=natif-boundary");
            native.setValue_forHTTPHeaderField(Some(kind), ns_string!("Content-Type"));
            Some(multipart(&request))
        }
    };
    if let Some(body) = body {
        native.setHTTPBody(Some(&NSData::from_vec(body)));
    }
    load(&native, move |result| {
        let result = result.map(|(data, response)| Response {
            status: (response.downcast_ref::<NSHTTPURLResponse>())
                .map_or(0, |response| response.statusCode() as u16),
            body: String::from_utf8_lossy(&data.to_vec()).into_owned(),
        });
        later(move || natif_core::fetched(id, result));
    });
}

fn multipart(request: &Request) -> Vec<u8> {
    let mut form = vec![];
    let mut part = |name: &str, kind: &str, content: &[u8]| {
        let name = name.replace('"', "%22");
        let head = format!(
            "--natif-boundary\r\nContent-Disposition: form-data; name=\"{name}\"{kind}\r\n\r\n"
        );
        form.extend([head.as_bytes(), content, b"\r\n"].concat());
    };
    if let Some(body) = &request.body {
        part(
            "data",
            "\r\nContent-Type: application/json",
            body.as_bytes(),
        );
    }
    for (name, address) in &request.files {
        let photo = fs::read(address.trim_start_matches("file://")).unwrap_or_default();
        part(
            name,
            "; filename=\"photo.jpg\"\r\nContent-Type: image/jpeg",
            &photo,
        );
    }
    form.extend(b"--natif-boundary--\r\n");
    form
}

pub fn load_image(node: &Rc<Node>) {
    let source = node.value.borrow().clone();
    let key = NSString::from_str(&source);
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
    let Some(url) = NSURL::URLWithString(&key) else {
        return;
    };
    let id = node.id;
    load(&NSURLRequest::requestWithURL(&url), move |result| {
        let image = (result.ok())
            .and_then(|(data, _)| UIImage::imageWithData(&data))
            .and_then(|image| image.imageByPreparingForDisplay());
        let source = source.clone();
        later(move || {
            let Some(image) = image else {
                return;
            };
            let key = NSString::from_str(&source);
            keep(&key, &image);
            if let Some(node) = self::node(id)
                && *node.value.borrow() == source
            {
                show_image(&node, Some(&image));
            }
        });
    });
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
    let image = open("")?;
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
