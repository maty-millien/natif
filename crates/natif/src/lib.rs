#[cfg(all(feature = "live", any(target_os = "ios", target_os = "android")))]
use natif_dylib as _;

pub use natif_core::{api::*, test};
pub use natif_macros::{env_value, page, texts};
pub use serde_json::json;

#[cfg(target_os = "android")]
pub use natif_android::run;
#[cfg(target_os = "ios")]
pub use natif_ios::run;
#[cfg(target_arch = "wasm32")]
pub use natif_web::run;
#[cfg(not(any(target_os = "ios", target_os = "android", target_arch = "wasm32")))]
pub fn run<V: View>(_: fn() -> V) {
    natif_cli::main()
}

#[macro_export]
macro_rules! main {
    ($app:ident()) => {
        ::core::compile_error!(::core::concat!(
            "write natif::main!(",
            ::core::stringify!($app),
            "), without the parentheses after the name"
        ));

        pub fn main() {}
    };
    ($app:path) => {
        pub fn main() {
            $crate::set_variant(::core::option_env!("NATIF_VARIANT"));
            $crate::run($app)
        }

        #[cfg(any(target_os = "android", all(target_os = "ios", debug_assertions)))]
        #[unsafe(no_mangle)]
        extern "C" fn natif_main() {
            main()
        }
    };
}
