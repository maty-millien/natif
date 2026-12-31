pub use kit_core::{Content, State, View, button, list, screen, state, text};

#[cfg(target_os = "android")]
pub use kit_android::run;
#[cfg(target_os = "ios")]
pub use kit_ios::run;
#[cfg(target_arch = "wasm32")]
pub use kit_web::run;
#[cfg(not(any(target_os = "ios", target_os = "android", target_arch = "wasm32")))]
pub fn run<V: View>(app: fn() -> V) {
    kit_core::start(|op| println!("{op:?}"), app);
}

#[macro_export]
macro_rules! main {
    ($app:path) => {
        pub fn main() {
            $crate::run($app)
        }

        #[cfg(target_os = "android")]
        #[unsafe(no_mangle)]
        extern "C" fn kit_main() {
            main()
        }
    };
}
