use std::cell::{Cell, OnceCell};
use std::fs;

use block2::RcBlock;
use objc2::rc::{Allocated, Retained};
use objc2::runtime::{Bool, NSObject, NSObjectProtocol, ProtocolObject};
use objc2::{DefinedClass, MainThreadOnly, class, define_class, msg_send};
use objc2_core_foundation::CGSize;
use objc2_core_location::*;
use objc2_foundation::*;
use objc2_photos_ui::*;
use objc2_ui_kit::*;
use objc2_user_notifications::*;

use natif_core::{Id, Permission, PhotoSource};

use crate::app::{app, later};
use crate::{log, style};

const CAMERA: bool = option_env!("NATIF_CAMERA").is_some();
const MICROPHONE: bool = option_env!("NATIF_MICROPHONE").is_some();
const LOCATION: bool = option_env!("NATIF_LOCATION").is_some();
const NOTIFICATIONS: bool = option_env!("NATIF_NOTIFICATIONS").is_some();
const LOCATION_TIMEOUT: f64 = 15.0;
const PHOTO_SIDE: f64 = 2048.0;
const PHOTO_QUALITY: f64 = 0.85;

pub type Answer<T = String> = Result<T, &'static str>;
pub type Waiting = Box<dyn FnOnce(Answer)>;

#[link(name = "AVFoundation", kind = "framework")]
unsafe extern "C" {
    static AVMediaTypeVideo: &'static NSString;
    static AVMediaTypeAudio: &'static NSString;
}

pub fn reply(id: Id, answer: Answer) {
    later(move || natif_core::replied(id, answer.map_err(String::from)));
}

fn undeclared(id: Id, permission: Permission) {
    log(&format!(
        "{permission:?} is missing from [package.metadata.natif.permissions]"
    ));
    reply(id, Err("undeclared"));
}

fn granted(granted: Bool) -> Answer {
    granted.as_bool().then(String::new).ok_or("denied")
}

pub fn ask(id: Id, permission: Permission) {
    match permission {
        Permission::Camera if CAMERA => {
            capture(unsafe { AVMediaTypeVideo }, move |answer| reply(id, answer))
        }
        Permission::Microphone if MICROPHONE => {
            capture(unsafe { AVMediaTypeAudio }, move |answer| reply(id, answer))
        }
        Permission::Location if LOCATION => Locator::start(id, false),
        Permission::Notifications if NOTIFICATIONS => notifications(id),
        _ => undeclared(id, permission),
    }
}

pub fn check(id: Id, permission: Permission) {
    let media = |media| match capture_status(media) {
        0 => "unasked",
        3 => "granted",
        _ => "blocked",
    };
    let state = match permission {
        Permission::Camera if CAMERA => media(unsafe { AVMediaTypeVideo }),
        Permission::Microphone if MICROPHONE => media(unsafe { AVMediaTypeAudio }),
        Permission::Location if LOCATION => {
            match unsafe { CLLocationManager::new().authorizationStatus() } {
                CLAuthorizationStatus::NotDetermined => "unasked",
                CLAuthorizationStatus::Denied | CLAuthorizationStatus::Restricted => "blocked",
                _ => "granted",
            }
        }
        Permission::Notifications if NOTIFICATIONS => {
            return notification_status(move |status| {
                let state = match status {
                    UNAuthorizationStatus::NotDetermined => "unasked",
                    UNAuthorizationStatus::Denied => "blocked",
                    _ => "granted",
                };
                reply(id, Ok(state.into()));
            });
        }
        _ => "undeclared",
    };
    reply(id, Ok(state.into()));
}

fn capture_status(media: &NSString) -> NSInteger {
    unsafe { msg_send![class!(AVCaptureDevice), authorizationStatusForMediaType: media] }
}

fn capture(media: &NSString, done: impl Fn(Answer) + 'static) {
    let device = class!(AVCaptureDevice);
    match capture_status(media) {
        0 => {
            let block = RcBlock::new(move |answer: Bool| done(granted(answer)));
            unsafe {
                msg_send![device, requestAccessForMediaType: media, completionHandler: &*block]
            }
        }
        3 => done(Ok(String::new())),
        _ => done(Err("blocked")),
    }
}

fn notifications(id: Id) {
    allow_notifications(id, move |answer| reply(id, answer));
}

pub fn allow_notifications(id: Id, done: impl FnOnce(Answer) + 'static) {
    if !NOTIFICATIONS {
        return undeclared(id, Permission::Notifications);
    }
    let mut asking = app().asking.borrow_mut();
    asking.push(Box::new(done));
    if asking.len() > 1 {
        return;
    }
    let request = RcBlock::new(|answer, _| notifications_allowed(granted(answer)));
    notification_status(move |status| match status {
        UNAuthorizationStatus::NotDetermined => {
            UNUserNotificationCenter::currentNotificationCenter()
                .requestAuthorizationWithOptions_completionHandler(
                    UNAuthorizationOptions::Alert
                        | UNAuthorizationOptions::Badge
                        | UNAuthorizationOptions::Sound,
                    &request,
                )
        }
        UNAuthorizationStatus::Denied => notifications_allowed(Err("blocked")),
        _ => notifications_allowed(Ok(String::new())),
    });
}

fn notifications_allowed(answer: Answer) {
    later(move || {
        for done in app().asking.take() {
            done(answer.clone());
        }
    });
}

fn notification_status(done: impl Fn(UNAuthorizationStatus) + 'static) {
    let read = RcBlock::new(move |settings: std::ptr::NonNull<UNNotificationSettings>| {
        done(unsafe { settings.as_ref() }.authorizationStatus())
    });
    UNUserNotificationCenter::currentNotificationCenter()
        .getNotificationSettingsWithCompletionHandler(&read);
}

pub fn locate(id: Id) {
    match LOCATION {
        true => Locator::start(id, true),
        false => undeclared(id, Permission::Location),
    }
}

pub struct Search {
    id: Id,
    wants_position: bool,
    asked: Cell<bool>,
    manager: OnceCell<Retained<CLLocationManager>>,
}

define_class!(
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "NatifLocator"]
    #[ivars = Search]
    struct Locator;

    unsafe impl NSObjectProtocol for Locator {}

    unsafe impl CLLocationManagerDelegate for Locator {
        #[unsafe(method(locationManagerDidChangeAuthorization:))]
        fn changed(&self, manager: &CLLocationManager) {
            let search = self.ivars();
            match unsafe { manager.authorizationStatus() } {
                CLAuthorizationStatus::NotDetermined => {
                    search.asked.set(true);
                    unsafe { manager.requestWhenInUseAuthorization() };
                }
                CLAuthorizationStatus::Denied | CLAuthorizationStatus::Restricted => {
                    let refused = if search.asked.get() {
                        "denied"
                    } else {
                        "blocked"
                    };
                    finish(search.id, Err(refused));
                }
                _ if search.wants_position => {
                    let id = search.id;
                    let expire = RcBlock::new(move |_| finish(id, Err("unavailable")));
                    unsafe {
                        manager.requestLocation();
                        NSTimer::scheduledTimerWithTimeInterval_repeats_block(
                            LOCATION_TIMEOUT,
                            false,
                            &expire,
                        );
                    }
                }
                _ => finish(search.id, Ok(String::new())),
            }
        }

        #[unsafe(method(locationManager:didUpdateLocations:))]
        fn found(&self, _: &CLLocationManager, locations: &NSArray<CLLocation>) {
            if let Some(location) = locations.lastObject() {
                let place = unsafe { location.coordinate() };
                let place = format!("{},{}", place.latitude, place.longitude);
                finish(self.ivars().id, Ok(place));
            }
        }

        #[unsafe(method(locationManager:didFailWithError:))]
        fn failed(&self, _: &CLLocationManager, _: &NSError) {
            finish(self.ivars().id, Err("unavailable"));
        }
    }
);

impl Locator {
    fn start(id: Id, wants_position: bool) {
        if !unsafe { CLLocationManager::locationServicesEnabled_class() } {
            let refused = if wants_position {
                "unavailable"
            } else {
                "blocked"
            };
            return reply(id, Err(refused));
        }
        let this = Self::alloc(app().mtm).set_ivars(Search {
            id,
            wants_position,
            asked: Cell::default(),
            manager: OnceCell::new(),
        });
        let locator: Retained<Self> = unsafe { msg_send![super(this), init] };
        let manager = unsafe { CLLocationManager::new() };
        unsafe { manager.setDelegate(Some(ProtocolObject::from_ref(&*locator))) };
        locator.ivars().manager.set(manager).unwrap();
        app().locators.borrow_mut().insert(id, locator.into_super());
    }
}

fn finish(id: Id, answer: Answer) {
    let locator = app().locators.borrow_mut().remove(&id);
    if let Some(locator) = locator {
        later(move || drop(locator));
        reply(id, answer);
    }
}

pub fn open_link(id: Id, address: &str) {
    let address = match address.strip_prefix("geo:") {
        Some(place) => map_address(place),
        None => address.into(),
    };
    let Some(url) = NSURL::URLWithString(&NSString::from_str(&address)) else {
        return reply(id, Err("unavailable"));
    };
    let done = RcBlock::new(move |opened: Bool| {
        reply(id, opened.as_bool().then(String::new).ok_or("unavailable"))
    });
    unsafe {
        UIApplication::sharedApplication(app().mtm).openURL_options_completionHandler(
            &url,
            &NSDictionary::new(),
            Some(&done),
        )
    };
}

fn map_address(place: &str) -> String {
    let (point, query) = place.split_once('?').unwrap_or((place, ""));
    let point = point.split(';').next().unwrap_or_default();
    let search = query.split('&').find_map(|field| field.strip_prefix("q="));
    format!("https://maps.apple.com/?q={}", search.unwrap_or(point))
}

pub fn photo(id: Id, source: PhotoSource) {
    let camera = UIImagePickerControllerSourceType::Camera;
    match source {
        PhotoSource::Library => {
            let configuration = unsafe { PHPickerConfiguration::new() };
            unsafe { configuration.setFilter(Some(&PHPickerFilter::imagesFilter())) };
            let class = class!(PHPickerViewController);
            let picker: Allocated<UIViewController> = unsafe { msg_send![class, alloc] };
            let picker: Retained<UIViewController> =
                unsafe { msg_send![picker, initWithConfiguration: &*configuration] };
            let _: () = unsafe { msg_send![&picker, setDelegate: &*app().events] };
            app().pick_photo(id, picker);
        }
        PhotoSource::Camera if !CAMERA => undeclared(id, Permission::Camera),
        _ if !UIImagePickerController::isSourceTypeAvailable(camera, app().mtm) => {
            reply(id, Err("unavailable"))
        }
        _ => capture(unsafe { AVMediaTypeVideo }, move |answer| match answer {
            Err(error) => reply(id, Err(error)),
            Ok(_) => later(move || {
                let picker = UIImagePickerController::new(app().mtm);
                picker.setSourceType(camera);
                unsafe { picker.setDelegate(Some(&app().events)) };
                app().pick_photo(id, picker.into_super().into_super());
            }),
        }),
    }
}

pub fn photo_taken(image: Option<Retained<UIImage>>) {
    if let Some(id) = app().close_picker() {
        reply(id, image.map_or(Err("cancelled"), |image| save(&image)));
    }
}

pub fn photo_chosen(photo: Option<Retained<PHPickerResult>>) {
    let Some(id) = app().close_picker() else {
        return;
    };
    let Some(photo) = photo else {
        return reply(id, Err("cancelled"));
    };
    let load = RcBlock::new(move |data: *mut NSData, _: *mut NSError| {
        let image = unsafe { data.as_ref() }.and_then(UIImage::imageWithData);
        reply(id, image.map_or(Err("unavailable"), |image| save(&image)));
    });
    unsafe {
        photo
            .itemProvider()
            .loadDataRepresentationForTypeIdentifier_completionHandler(
                ns_string!("public.image"),
                &load,
            )
    };
}

fn save(image: &UIImage) -> Answer {
    let size = unsafe { image.size() };
    let shrink = (PHOTO_SIDE / size.width.max(size.height)).min(1.0);
    let size = CGSize::new(
        (size.width * shrink).round(),
        (size.height * shrink).round(),
    );
    let image = style::redraw(image, size, 1.0);
    let name = NSUUID::UUID().UUIDString();
    let path = format!("{}{name}.jpg", NSTemporaryDirectory());
    let data = image
        .jpeg_representation(PHOTO_QUALITY)
        .ok_or("unavailable")?;
    fs::write(&path, data.to_vec()).map_err(|_| "unavailable")?;
    Ok(format!("file://{path}"))
}
