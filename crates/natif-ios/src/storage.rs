use std::fs;
use std::path::PathBuf;
use std::ptr::null_mut;

use objc2_core_foundation::{CFBoolean, CFData, CFMutableDictionary, CFRetained, CFString, CFType};
use objc2_foundation::NSHomeDirectory;
use objc2_security::*;

use natif_core::Store;

use crate::log;

pub fn load(store: Store, key: &str) -> Option<String> {
    match store {
        Store::Plain => fs::read_to_string(file(key)).ok(),
        Store::Secret => load_secret(key),
    }
}

pub fn save(store: Store, key: &str, value: Option<&str>) {
    match store {
        Store::Plain => save_file(key, value).unwrap_or_else(|error| {
            log(&format!("could not save {key}: {error}"));
        }),
        Store::Secret => save_secret(key, value),
    }
}

fn file(key: &str) -> PathBuf {
    let hash = (key.bytes()).fold(0xcbf2_9ce4_8422_2325_u64, |hash, byte| {
        (hash ^ u64::from(byte)).wrapping_mul(0x100_0000_01b3)
    });
    PathBuf::from(NSHomeDirectory().to_string())
        .join("Library/Application Support/natif")
        .join(format!("{hash:016x}"))
}

fn save_file(key: &str, value: Option<&str>) -> std::io::Result<()> {
    let path = file(key);
    let Some(value) = value else {
        return if path.exists() {
            fs::remove_file(path)
        } else {
            Ok(())
        };
    };
    fs::create_dir_all(path.parent().unwrap())?;
    let draft = path.with_extension("draft");
    fs::write(&draft, value)?;
    fs::rename(draft, path)
}

fn secret(key: &str) -> CFRetained<CFMutableDictionary<CFString, CFType>> {
    let query = CFMutableDictionary::<CFString, CFType>::with_capacity(5);
    unsafe {
        query.set(kSecClass, kSecClassGenericPassword);
        query.set(kSecAttrService, &CFString::from_static_str("natif"));
        query.set(kSecAttrAccount, &CFString::from_str(key));
    }
    query
}

fn load_secret(key: &str) -> Option<String> {
    let query = secret(key);
    let mut found: *const CFType = null_mut();
    unsafe {
        query.set(kSecReturnData, CFBoolean::new(true));
        SecItemCopyMatching(query.as_opaque(), &mut found);
        let found = CFRetained::from_raw(std::ptr::NonNull::new(found.cast_mut())?);
        String::from_utf8(found.downcast_ref::<CFData>()?.to_vec()).ok()
    }
}

fn save_secret(key: &str, value: Option<&str>) {
    let query = secret(key);
    unsafe {
        SecItemDelete(query.as_opaque());
        if let Some(value) = value {
            query.set(kSecValueData, &CFData::from_bytes(value.as_bytes()));
            query.set(kSecAttrAccessible, kSecAttrAccessibleAfterFirstUnlock);
            let status = SecItemAdd(query.as_opaque(), null_mut());
            if status != 0 {
                log(&format!("could not save the secret {key}: error {status}"));
            }
        }
    }
}
