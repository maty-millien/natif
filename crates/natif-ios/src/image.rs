use std::env::current_exe;
use std::fs;
use std::ptr::NonNull;
use std::rc::Rc;

use block2::{DynBlock, RcBlock};
use objc2::rc::Retained;
use objc2::runtime::{NSObject, NSObjectProtocol, ProtocolObject};
use objc2::{AnyThread, define_class, msg_send};
use objc2_core_foundation::{CGPoint, CGRect, CGSize};
use objc2_core_image::CIImage;
use objc2_foundation::*;
use objc2_ui_kit::*;

use natif_core::{ImageLoading, SHIPPED};

use crate::app::{app, later, node};
use crate::node::Node;
use crate::{disk, log, net, share, style};

const PREVIEW_SIDE: f64 = 240.0;
const BLUR: f64 = 20.0;
const FADE: f64 = 0.25;

define_class!(
    #[unsafe(super(NSObject))]
    #[name = "NatifRedirects"]
    struct Redirects;

    unsafe impl NSObjectProtocol for Redirects {}

    unsafe impl NSURLSessionDelegate for Redirects {}

    unsafe impl NSURLSessionTaskDelegate for Redirects {
        #[unsafe(method(URLSession:task:willPerformHTTPRedirection:newRequest:completionHandler:))]
        fn redirected(
            &self,
            _: &NSURLSession,
            task: &NSURLSessionTask,
            from: &NSHTTPURLResponse,
            request: &NSURLRequest,
            done: &DynBlock<dyn Fn(*mut NSURLRequest)>,
        ) {
            let place = |url: Option<Retained<NSURL>>| {
                url.map(|url| (url.scheme(), url.host(), url.port()))
            };
            let next: Retained<NSMutableURLRequest> = unsafe { msg_send![request, mutableCopy] };
            let first = task.originalRequest();
            if place(from.URL()) != place(request.URL())
                && let Some(headers) = first.and_then(|first| first.allHTTPHeaderFields())
            {
                for name in headers.allKeys() {
                    next.setValue_forHTTPHeaderField(None, &name);
                }
            }
            done.call((Retained::as_ptr(&next).cast_mut().cast(),));
        }
    }
);

fn key(node: &Node) -> String {
    let source = node.value.borrow().clone();
    let headers = &node.loading.borrow().headers;
    if disk::is_app_file(&source) {
        let changed = disk::path(&source).and_then(|file| fs::metadata(file)?.modified());
        return changed.map_or(source.clone(), |changed| format!("{source} {changed:?}"));
    }
    match source.starts_with("http") && !headers.is_empty() {
        true => format!("{source} {headers:?}"),
        false => source,
    }
}

pub fn load_image(node: &Rc<Node>) {
    let (source, key) = (node.value.borrow().clone(), key(node));
    let loading = node.loading.borrow().clone();
    let cached = unsafe { app().images.objectForKey(&NSString::from_str(&key)) };
    if let Some(image) = cached {
        return show_image(node, Some(&image));
    }
    if let Some(name) = source.strip_prefix(SHIPPED) {
        let image = shipped(name);
        if let Some(image) = &image {
            keep(&key, image);
        }
        return show_image(node, image.as_deref());
    }
    let waiting = (loading.preview.as_deref().and_then(preview))
        .or_else(|| loading.placeholder.as_deref().and_then(at_once));
    show_image(node, waiting.as_deref());
    let url = match disk::is_app_file(&source) {
        true => disk::path(&source).ok().map(|file| share::file_url(&file)),
        false => NSURL::URLWithString(&NSString::from_str(&source)),
    };
    let Some(url) = url else {
        return show_failed(node, &loading);
    };
    let request = NSMutableURLRequest::requestWithURL(&url);
    let is_private = source.starts_with("http") && !loading.headers.is_empty();
    if is_private {
        for (name, value) in &loading.headers {
            let (name, value) = (NSString::from_str(name), NSString::from_str(value));
            request.setValue_forHTTPHeaderField(Some(&value), &name);
        }
    }
    let id = node.id;
    let strict = loading != ImageLoading::default();
    let receive = net::receiver(move |result| {
        let image = (result.ok())
            .filter(|(_, response)| {
                let response = response.downcast_ref::<NSHTTPURLResponse>();
                !strict || response.is_none_or(|response| response.statusCode() < 400)
            })
            .and_then(|(data, _)| UIImage::imageWithData(&data))
            .and_then(|image| image.imageByPreparingForDisplay());
        let key = key.clone();
        later(move || loaded(id, &key, image));
    });
    let session = if is_private {
        &app().private
    } else {
        &app().session
    };
    let task = unsafe { session.dataTaskWithRequest_completionHandler(&request, &receive) };
    if is_private {
        let redirects: Retained<Redirects> = unsafe { msg_send![Redirects::alloc(), init] };
        task.setDelegate(Some(ProtocolObject::from_ref(&*redirects)));
    }
    task.resume();
}

fn loaded(id: usize, loaded: &str, image: Option<Retained<UIImage>>) {
    if let Some(image) = &image {
        keep(loaded, image);
    }
    let Some(node) = node(id).filter(|node| key(node) == loaded) else {
        return;
    };
    let loading = node.loading.borrow().clone();
    let show = move || match &image {
        Some(image) => show_image(&node, Some(image)),
        None => show_failed(&node, &loading),
    };
    let view = self::node(id).and_then(|node| node.inner_as::<UIImageView>());
    match view.filter(|_| fades(id)) {
        Some(view) => UIView::transitionWithView_duration_options_animations_completion(
            &view,
            FADE,
            UIViewAnimationOptions::TransitionCrossDissolve,
            Some(&RcBlock::new(show)),
            None,
        ),
        None => show(),
    }
}

fn fades(id: usize) -> bool {
    node(id).is_some_and(|node| node.loading.borrow().fade)
}

fn show_failed(node: &Node, loading: &ImageLoading) {
    if let Some(image) = loading.failed.as_deref().and_then(at_once) {
        show_image(node, Some(&image));
    }
}

fn at_once(source: &str) -> Option<Retained<UIImage>> {
    if let Some(name) = source.strip_prefix(SHIPPED) {
        return shipped(name);
    }
    if disk::is_app_file(source) {
        let data = fs::read(disk::path(source).ok()?).ok()?;
        return UIImage::imageWithData(&NSData::from_vec(data));
    }
    if !source.starts_with("data:") && !source.starts_with("file:") {
        return None;
    }
    let url = NSURL::URLWithString(&NSString::from_str(source))?;
    UIImage::imageWithData(&*NSData::dataWithContentsOfURL(&url)?)
}

fn preview(source: &str) -> Option<Retained<UIImage>> {
    let image = at_once(source)?;
    let size = unsafe { image.size() };
    let larger = PREVIEW_SIDE / size.width.max(size.height).max(1.0);
    let size = CGSize::new(size.width * larger, size.height * larger);
    let image = style::redraw(&image, size, 1.0);
    let blurred = unsafe {
        CIImage::initWithImage(CIImage::alloc(), &image)?
            .imageByClampingToExtent()
            .imageByApplyingGaussianBlurWithSigma(BLUR)
            .imageByCroppingToRect(CGRect::new(CGPoint::ZERO, size))
    };
    let blurred = UIImage::imageWithCIImage(&blurred);
    Some(style::redraw(&blurred, size, 1.0))
}

fn keep(key: &str, image: &UIImage) {
    let size = unsafe { image.size() };
    let bytes = (size.width * size.height * 4.0) as usize;
    let key = NSString::from_str(key);
    unsafe { app().images.setObject_forKey_cost(image, &key, bytes) };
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
        let drawing = UIImage::imageNamed(&NSString::from_str(&format!("image-{name}")));
        if drawing.is_none() {
            log(&format!(
                "No image is named {name} in assets/images. Write the name without its end, such as .png or @2x"
            ));
        }
        return drawing;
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
