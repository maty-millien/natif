#![cfg(target_os = "ios")]

mod app;
mod date;
mod device;
mod disk;
mod events;
mod field;
mod layout;
mod list;
mod modal;
mod native;
mod net;
mod network;
mod node;
mod rich;
mod share;
mod storage;
mod style;

use std::cell::OnceCell;

use objc2::rc::Retained;
use objc2::runtime::NSObjectProtocol;
use objc2::{ClassType, MainThreadMarker, MainThreadOnly, define_class, msg_send};
use objc2_foundation::{NSDictionary, NSSet, NSString, NSURL, NSUserActivity, ns_string};
use objc2_ui_kit::*;

use natif_core::Level;

use app::{App, Ios, app, later};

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
    natif_core::report(|level, text| {
        log(text);
        if level == Level::Panic {
            let text = text.to_string();
            later(move || app().show_error(&text));
        }
    });
    START.with(|start| {
        start
            .set(Box::new(move || natif_core::start(Ios, view)))
            .ok()
    });
    Scene::class();
    let delegate = NSString::from_class(Delegate::class());
    UIApplication::main(None, Some(&delegate), MainThreadMarker::new().unwrap());
}

define_class!(
    #[unsafe(super(UIResponder))]
    #[thread_kind = MainThreadOnly]
    #[name = "NatifDelegate"]
    struct Delegate;

    unsafe impl NSObjectProtocol for Delegate {}

    unsafe impl UIApplicationDelegate for Delegate {
        #[unsafe(method(application:didFinishLaunchingWithOptions:))]
        fn launched(&self, _: &UIApplication, _: Option<&NSDictionary>) -> bool {
            native::start();
            true
        }
    }
);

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
                network::watch();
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

        #[unsafe(method(sceneWillEnterForeground:))]
        fn foreground(&self, _: &UIScene) {
            natif_core::active(true);
        }

        #[unsafe(method(sceneDidEnterBackground:))]
        fn background(&self, _: &UIScene) {
            natif_core::active(false);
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
