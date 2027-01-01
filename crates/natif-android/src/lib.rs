#[cfg(not(target_os = "android"))]
mod files;
#[cfg(target_os = "android")]
mod phone;

#[cfg(not(target_os = "android"))]
pub use files::*;
#[cfg(target_os = "android")]
pub use phone::*;
