use std::ffi::{CStr, c_char, c_int, c_void};
use std::ptr::null_mut;

use objc2::rc::Retained;
use objc2::runtime::NSObjectProtocol;
use objc2::{AnyThread, MainThreadMarker, MainThreadOnly, define_class, msg_send};
use objc2_foundation::*;
use objc2_ui_kit::*;

use natif_core::{Device, DeviceKind, Edges, Mode, Orientation, System, Window};

use crate::app::{APP, app, later};
use crate::style;

unsafe extern "C" {
    fn sysctlbyname(
        name: *const c_char,
        value: *mut c_void,
        size: *mut usize,
        new: *mut c_void,
        new_size: usize,
    ) -> c_int;
}

define_class!(
    #[unsafe(super(UIWindow))]
    #[name = "NatifWindow"]
    struct AppWindow;

    unsafe impl NSObjectProtocol for AppWindow {}

    impl AppWindow {
        #[unsafe(method(layoutSubviews))]
        fn layout_subviews(&self) {
            unsafe { msg_send![super(self), layoutSubviews] }
            later(|| {
                report();
                app().place_toast();
            });
        }

        #[unsafe(method(safeAreaInsetsDidChange))]
        fn safe_area_changed(&self) {
            unsafe { msg_send![super(self), safeAreaInsetsDidChange] }
            later(report);
        }

        #[unsafe(method(traitCollectionDidChange:))]
        fn traits_changed(&self, old: Option<&UITraitCollection>) {
            unsafe { msg_send![super(self), traitCollectionDidChange: old] }
            later(report);
        }
    }
);

define_class!(
    #[unsafe(super(UITabBarController))]
    #[name = "NatifTabs"]
    struct Tabs;

    unsafe impl NSObjectProtocol for Tabs {}

    impl Tabs {
        #[unsafe(method(supportedInterfaceOrientations))]
        fn orientations(&self) -> UIInterfaceOrientationMask {
            match APP.with(|app| app.get().map(|app| app.orientation.get())) {
                Some(Orientation::Portrait) => UIInterfaceOrientationMask::Portrait,
                Some(Orientation::Landscape) => UIInterfaceOrientationMask::Landscape,
                _ => unsafe { msg_send![super(self), supportedInterfaceOrientations] },
            }
        }
    }
);

pub fn tabs(mtm: MainThreadMarker) -> Retained<UITabBarController> {
    let tabs: Retained<Tabs> = unsafe { msg_send![Tabs::alloc(mtm), init] };
    tabs.into_super()
}

pub fn turn(orientation: Orientation) {
    app().orientation.set(orientation);
    app().tabs.setNeedsUpdateOfSupportedInterfaceOrientations();
    if let Some(scene) = app().window().and_then(|window| window.windowScene()) {
        let wanted = UIWindowSceneGeometryPreferencesIOS::initWithInterfaceOrientations(
            UIWindowSceneGeometryPreferencesIOS::alloc(),
            app().tabs.supportedInterfaceOrientations(),
        );
        scene.requestGeometryUpdateWithPreferences_errorHandler(&wanted, None);
    }
}

pub fn window(scene: &UIWindowScene) -> Retained<UIWindow> {
    let window = AppWindow::alloc(scene.mtm());
    let window: Retained<AppWindow> = unsafe { msg_send![window, initWithWindowScene: scene] };
    window.into_super()
}

pub fn report() {
    let state = UIApplication::sharedApplication(app().mtm).applicationState();
    if state != UIApplicationState::Background {
        report_size();
        report_dark();
    }
}

pub fn report_size() {
    let Some(window) = app().window() else {
        return;
    };
    let (size, safe) = (UIView::bounds(&window).size, window.safeAreaInsets());
    let (start, end) = match style::is_rtl(&window) {
        true => (safe.right, safe.left),
        false => (safe.left, safe.right),
    };
    let shown = Window {
        width: size.width as f32,
        height: size.height as f32,
        safe: Edges {
            top: safe.top as f32,
            end: end as f32,
            bottom: safe.bottom as f32,
            start: start as f32,
        },
        density: unsafe { window.traitCollection().displayScale() } as f32,
    };
    if app().shown.replace(Some(shown)) != Some(shown) {
        natif_core::resized(shown);
    }
}

pub fn report_dark() {
    let Some(window) = app().window() else {
        return;
    };
    let is_dark = match app().mode.get() {
        Mode::Light => false,
        Mode::Dark => true,
        Mode::System => {
            let traits = window.traitCollection();
            unsafe { traits.userInterfaceStyle() == UIUserInterfaceStyle::Dark }
        }
    };
    if app().dark.replace(Some(is_dark)) != Some(is_dark) {
        natif_core::dark(is_dark);
    }
}

pub fn apply_mode() {
    if let Some(window) = app().window() {
        window.setOverrideUserInterfaceStyle(match app().mode.get() {
            Mode::System => UIUserInterfaceStyle::Unspecified,
            Mode::Light => UIUserInterfaceStyle::Light,
            Mode::Dark => UIUserInterfaceStyle::Dark,
        });
    }
}

pub fn device() -> Device {
    let current = UIDevice::currentDevice(app().mtm);
    let process = NSProcessInfo::processInfo();
    let info = |key: &str| {
        let value = NSBundle::mainBundle().objectForInfoDictionaryKey(&NSString::from_str(key));
        let text = value.and_then(|value| value.downcast::<NSString>().ok());
        text.unwrap_or_default().to_string()
    };
    Device {
        system: System::Ios,
        system_version: current.systemVersion().to_string(),
        kind: match current.userInterfaceIdiom() {
            _ if process.isiOSAppOnMac() => DeviceKind::Computer,
            UIUserInterfaceIdiom::Pad => DeviceKind::Tablet,
            UIUserInterfaceIdiom::Mac => DeviceKind::Computer,
            _ => DeviceKind::Phone,
        },
        model: std::env::var("SIMULATOR_MODEL_IDENTIFIER").unwrap_or_else(|_| model()),
        memory: Some(process.physicalMemory()),
        id: (current.identifierForVendor())
            .map(|id| id.UUIDString().to_string())
            .unwrap_or_default(),
        app_version: info("CFBundleShortVersionString"),
        app_build: info("CFBundleVersion"),
    }
}

fn model() -> String {
    let mut name = [0_u8; 64];
    let mut size = name.len() - 1;
    let value = name.as_mut_ptr().cast();
    unsafe { sysctlbyname(c"hw.machine".as_ptr(), value, &mut size, null_mut(), 0) };
    let name = CStr::from_bytes_until_nul(&name).unwrap_or_default();
    name.to_string_lossy().into_owned()
}
