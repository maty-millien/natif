#![cfg(target_os = "ios")]

mod app;
mod date;
mod device;
mod events;
mod layout;
mod list;
mod modal;
mod net;
mod node;
mod storage;
mod style;

use std::cell::OnceCell;

use objc2::rc::Retained;
use objc2::runtime::NSObjectProtocol;
use objc2::{ClassType, MainThreadMarker, MainThreadOnly, define_class, msg_send};
use objc2_foundation::{NSSet, NSString, NSURL, NSUserActivity, ns_string};
use objc2_ui_kit::*;

use app::{App, Ios};

unsafe extern "C" {
    fn NSLog(format: &NSString, ...);
}

thread_local! {
    static START: OnceCell<Box<dyn Fn()>> = const { OnceCell::new() };
}

fn log(message: &str) {
    unsafe { NSLog(ns_string!("%@"), &*NSString::from_str(message)) }
}

pub fn run<V: natif_core::View + 'static>(view: fn() -> V) {
    std::panic::set_hook(Box::new(|info| {
        log(&info.to_string());
    }));
    START.with(|start| {
        start
            .set(Box::new(move || natif_core::start(Ios, view)))
            .ok()
    });
    Scene::class();
    UIApplication::main(None, None, MainThreadMarker::new().unwrap());
}

define_class!(
    #[unsafe(super(UIResponder))]
    #[thread_kind = MainThreadOnly]
    #[name = "NatifScene"]
    struct Scene;

    unsafe impl NSObjectProtocol for Scene {}

    unsafe impl UISceneDelegate for Scene {
        #[unsafe(method(scene:willConnectToSession:options:))]
        fn connect(&self, scene: &UIScene, _: &UISceneSession, options: &UISceneConnectionOptions) {
            let scene = scene.downcast_ref::<UIWindowScene>().unwrap();
            let first = App::show(scene);
            resized(scene);
            if first {
                START.with(|start| start.get().unwrap()());
            }
            let contexts: Option<Retained<NSSet<UIOpenURLContext>>> =
                unsafe { msg_send![options, URLContexts] };
            if let Some(contexts) = contexts {
                open_contexts(&contexts);
            }
            for activity in options.userActivities() {
                open_activity(&activity);
            }
        }

        #[unsafe(method(scene:openURLContexts:))]
        fn open_urls(&self, _: &UIScene, contexts: &NSSet<UIOpenURLContext>) {
            open_contexts(contexts);
        }

        #[unsafe(method(scene:continueUserActivity:))]
        fn continue_activity(&self, _: &UIScene, activity: &NSUserActivity) {
            open_activity(activity);
        }
    }

    unsafe impl UIWindowSceneDelegate for Scene {
        #[unsafe(method(windowScene:didUpdateEffectiveGeometry:))]
        fn geometry_changed(&self, scene: &UIWindowScene, _: &UIWindowSceneGeometry) {
            resized(scene);
        }
    }
);

fn resized(scene: &UIWindowScene) {
    let space = scene.effectiveGeometry().coordinateSpace(scene.mtm());
    natif_core::resized(space.bounds().size.width as f32);
}

fn open_contexts(contexts: &NSSet<UIOpenURLContext>) {
    for context in contexts {
        open(&context.URL());
    }
}

fn open_activity(activity: &NSUserActivity) {
    if let Some(url) = activity.webpageURL() {
        open(&url);
    }
}

fn open(url: &NSURL) {
    let url = url.absoluteString().unwrap_or_default().to_string();
    let address = url.split('#').next().unwrap_or_default();
    let (scheme, rest) = address.split_once("://").unwrap_or_default();
    let path = match scheme {
        "http" | "https" => rest.split_once('/').map_or("", |(_, path)| path),
        _ => rest,
    };
    natif_core::open(&format!("/{}", path.trim_start_matches('/')));
}
