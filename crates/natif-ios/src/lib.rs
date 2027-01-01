#![cfg(target_os = "ios")]

mod access;
mod app;
mod badge;
mod bars;
mod choices;
mod date;
mod device;
mod disk;
mod events;
mod field;
mod image;
mod language;
mod layout;
mod list;
#[cfg(feature = "live")]
mod live;
mod modal;
mod native;
mod net;
mod network;
mod node;
mod notify;
mod rich;
mod screen;
mod scroll;
mod shape;
mod share;
mod storage;
mod style;
mod swipe;
mod toast;
mod touch;

use std::cell::OnceCell;

use block2::DynBlock;
use objc2::rc::Retained;
use objc2::runtime::{NSObjectProtocol, ProtocolObject};
use objc2::{ClassType, MainThreadMarker, MainThreadOnly, define_class, msg_send};
use objc2_foundation::{
    NSData, NSDictionary, NSError, NSSet, NSString, NSURL, NSUserActivity, ns_string,
};
use objc2_ui_kit::*;
use objc2_user_notifications::*;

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
    #[cfg(feature = "live")]
    if natif_core::is_running() {
        return live::swap(|| natif_core::restart(view));
    }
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
            UNUserNotificationCenter::currentNotificationCenter()
                .setDelegate(Some(ProtocolObject::from_ref(self)));
            native::start();
            true
        }

        #[unsafe(method(application:didRegisterForRemoteNotificationsWithDeviceToken:))]
        fn address_found(&self, _: &UIApplication, address: &NSData) {
            let bytes = address.to_vec();
            let hex = bytes.iter().map(|byte| format!("{byte:02x}")).collect();
            notify::address_found(Ok(hex));
        }

        #[unsafe(method(application:didFailToRegisterForRemoteNotificationsWithError:))]
        fn address_missing(&self, _: &UIApplication, error: &NSError) {
            log(&format!(
                "No push address: {}",
                error.localizedDescription()
            ));
            notify::address_found(Err("unavailable"));
        }
    }

    unsafe impl UNUserNotificationCenterDelegate for Delegate {
        #[unsafe(method(userNotificationCenter:willPresentNotification:withCompletionHandler:))]
        fn notification_came(
            &self,
            _: &UNUserNotificationCenter,
            _: &UNNotification,
            done: &DynBlock<dyn Fn(UNNotificationPresentationOptions)>,
        ) {
            done.call((UNNotificationPresentationOptions::Banner
                | UNNotificationPresentationOptions::List
                | UNNotificationPresentationOptions::Sound,));
        }

        #[unsafe(method(userNotificationCenter:didReceiveNotificationResponse:withCompletionHandler:))]
        fn notification_tapped(
            &self,
            _: &UNUserNotificationCenter,
            response: &UNNotificationResponse,
            done: &DynBlock<dyn Fn()>,
        ) {
            notify::open(response);
            done.call(());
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
            screen::report_size();
            if first {
                START.with(|start| start.get().unwrap()());
                screen::report_dark();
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
            later(screen::report);
        }

        #[unsafe(method(sceneDidEnterBackground:))]
        fn background(&self, _: &UIScene) {
            natif_core::active(false);
        }
    }

    unsafe impl UIWindowSceneDelegate for Scene {}
);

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
