use std::fs;
use std::path::Path;

use block2::RcBlock;
use objc2::MainThreadOnly;
use objc2::rc::Retained;
use objc2::runtime::{AnyObject, Bool, ProtocolObject};
use objc2_core_foundation::{CGPoint, CGRect, CGSize};
use objc2_foundation::*;
use objc2_ui_kit::*;
use objc2_uniform_type_identifiers::*;
use serde_json::{Value, json};

use natif_core::{Clip, Id, Pick, Share};

use crate::app::{App, app, later};
use crate::device::{Answer, reply};
use crate::{disk, style};

impl App {
    pub fn share(&'static self, id: Id, share: Share) {
        let Some(items) = items(&share).filter(|items| !items.is_empty()) else {
            return reply(id, Err("unavailable"));
        };
        let window = unsafe {
            UIActivityViewController::initWithActivityItems_applicationActivities(
                UIActivityViewController::alloc(self.mtm),
                &NSArray::from_retained_slice(&items),
                None,
            )
        };
        let done = RcBlock::new(
            move |activity: *mut UIActivityType, done: Bool, _: *mut NSArray, _: *mut NSError| {
                let is_open = (self.modal.borrow().as_ref()).is_some_and(|window| {
                    window.presentingViewController().is_some() && !window.isBeingDismissed()
                });
                if !done.as_bool() && !activity.is_null() && is_open {
                    return;
                }
                if self.modal.take().is_some() {
                    reply(id, done.as_bool().then(String::new).ok_or("cancelled"));
                    later(|| self.show_modals());
                }
            },
        );
        unsafe { window.setCompletionWithItemsHandler(RcBlock::as_ptr(&done)) };
        if let (Some(popover), Some(view)) = (
            window.popoverPresentationController(),
            self.top().viewIfLoaded(),
        ) {
            let size = UIView::bounds(&view).size;
            let center = CGPoint::new(size.width / 2.0, size.height / 2.0);
            popover.setSourceView(Some(&view));
            popover.setSourceRect(CGRect::new(center, CGSize::ZERO));
            popover.setPermittedArrowDirections(UIPopoverArrowDirection::empty());
        }
        self.add_modal(window.into_super());
    }

    pub fn pick_files(&'static self, id: Id, pick: Pick) {
        let kinds: Vec<_> = pick
            .kinds
            .iter()
            .filter_map(|kind| file_type(kind))
            .collect();
        let kinds = match kinds.is_empty() {
            true => NSArray::from_slice(&[unsafe { UTTypeItem }]),
            false => NSArray::from_retained_slice(&kinds),
        };
        let picker = UIDocumentPickerViewController::initForOpeningContentTypes_asCopy(
            UIDocumentPickerViewController::alloc(self.mtm),
            &kinds,
            true,
        );
        picker.setAllowsMultipleSelection(pick.many);
        picker.setDelegate(Some(ProtocolObject::from_ref(&*self.events)));
        self.pick_photo(id, picker.into_super());
    }
}

fn items(share: &Share) -> Option<Vec<Retained<AnyObject>>> {
    let mut items: Vec<Retained<AnyObject>> = vec![];
    if let Some(text) = &share.text {
        items.push(NSString::from_str(text).into());
    }
    if let Some(link) = &share.link {
        items.push(NSURL::URLWithString(&NSString::from_str(link))?.into());
    }
    for address in &share.files {
        let path = disk::path(address).ok().filter(|path| path.exists())?;
        items.push(file_url(&path).into());
    }
    Some(items)
}

pub fn file_url(path: &Path) -> Retained<NSURL> {
    NSURL::fileURLWithPath(&NSString::from_str(&path.to_string_lossy()))
}

fn file_type(kind: &str) -> Option<Retained<UTType>> {
    let family = unsafe {
        match kind {
            "*/*" => UTTypeItem,
            "image/*" => UTTypeImage,
            "video/*" => UTTypeMovie,
            "audio/*" => UTTypeAudio,
            "text/*" => UTTypeText,
            _ => return UTType::typeWithMIMEType(&NSString::from_str(kind)),
        }
    };
    Some(family.into())
}

pub fn files_chosen(urls: &NSArray<NSURL>) {
    if let Some(id) = app().close_picker() {
        let files: Vec<Value> = urls.iter().map(|url| describe(&url)).collect();
        reply(id, Ok(Value::from(files).to_string()));
    }
}

fn describe(url: &NSURL) -> Value {
    let path = url.path().unwrap_or_default().to_string();
    let end = url.pathExtension().unwrap_or_default();
    let name = url.lastPathComponent().unwrap_or_default();
    let kind = UTType::typeWithFilenameExtension(&end).and_then(|kind| kind.preferredMIMEType());
    json!({
        "name": name.precomposedStringWithCanonicalMapping().to_string(),
        "address": url.absoluteString().unwrap_or_default().to_string(),
        "kind": kind.map_or("application/octet-stream".into(), |kind| kind.to_string()),
        "size": fs::metadata(path).map_or(0, |file| file.len()),
    })
}

pub fn copy(id: Id, clip: Clip) {
    match clip {
        Clip::Text(text) => {
            let text = NSString::from_str(&text);
            unsafe { UIPasteboard::generalPasteboard().setString(Some(&text)) };
            reply(id, Ok(String::new()));
        }
        Clip::Image(address) => disk::aside(move || {
            let bytes = disk::path(&address).and_then(fs::read);
            later(move || {
                let image =
                    (bytes.ok()).and_then(|bytes| UIImage::imageWithData(&NSData::from_vec(bytes)));
                if let Some(image) = &image {
                    unsafe { UIPasteboard::generalPasteboard().setImage(Some(image)) };
                }
                reply(id, image.map(|_| String::new()).ok_or("unavailable"));
            });
        }),
    }
}

pub fn paste(id: Id) {
    let board = UIPasteboard::generalPasteboard();
    reply(id, pasted(&board).map(|value| value.to_string()));
}

fn pasted(board: &UIPasteboard) -> Answer<Value> {
    unsafe {
        if board.hasImages() {
            let Some(image) = board.image() else {
                return Ok(Value::Null);
            };
            let upright = match image.imageOrientation() {
                UIImageOrientation::Up => image,
                _ => style::redraw(&image, image.size(), image.scale()),
            };
            let path = disk::temporary("pasted.png");
            let data = upright.png_representation().ok_or("unavailable")?;
            fs::write(&path, data.to_vec()).map_err(|_| "unavailable")?;
            let address = file_url(&path).absoluteString().unwrap_or_default();
            return Ok(json!({ "Image": address.to_string() }));
        }
        let text = board.string().filter(|_| board.hasStrings());
        Ok(text.map_or(Value::Null, |text| json!({ "Text": text.to_string() })))
    }
}
