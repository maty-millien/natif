use std::ffi::{CStr, CString, c_char, c_int, c_void};
use std::fs;
use std::mem::transmute;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, PoisonError};
use std::thread::{sleep, spawn};
use std::time::Duration;

use crate::{Id, live, message};

const NOW: c_int = 2;

static ORDER: Mutex<(usize, bool)> = Mutex::new((0, false));

unsafe extern "C" {
    fn dlopen(path: *const c_char, mode: c_int) -> *mut c_void;
    fn dlsym(library: *mut c_void, name: *const c_char) -> *mut c_void;
    fn dlerror() -> *const c_char;
}

#[cfg(target_os = "ios")]
fn folder() -> Option<PathBuf> {
    Some(std::env::current_exe().ok()?.with_file_name("live"))
}

#[cfg(target_os = "android")]
fn folder() -> Option<PathBuf> {
    let name = fs::read_to_string("/proc/self/cmdline").ok()?;
    let name = name.split('\0').next()?;
    Some(PathBuf::from(format!("/data/data/{name}/files/live")))
}

fn order() -> Option<(usize, bool)> {
    let order = fs::read_to_string(folder()?.join("next")).ok()?;
    let (number, types) = order.strip_suffix('\n')?.split_once(' ')?;
    Some((number.parse().ok()?, types == "same"))
}

pub fn watch(wake: Arc<dyn Fn(Id) + Send + Sync>) {
    spawn(move || {
        let mut last = 0;
        loop {
            if let Some(order) = order().filter(|(number, _)| *number != last) {
                last = order.0;
                *ORDER.lock().unwrap_or_else(PoisonError::into_inner) = order;
                wake(0);
            }
            sleep(Duration::from_millis(20));
        }
    });
}

pub fn load() {
    let (number, same_types) = *ORDER.lock().unwrap_or_else(PoisonError::into_inner);
    let Some(folder) = folder() else {
        return;
    };
    live::set_same_types(same_types);
    let result = swap(&folder.join(format!("{number}.so")).to_string_lossy());
    let answer = result.err().unwrap_or("done".into());
    let _ = fs::write(folder.join("answer"), format!("{number} {answer}\n"));
}

fn swap(path: &str) -> Result<(), String> {
    if message::has_stopped() {
        return Err("it had stopped on an error".into());
    }
    let path = CString::new(path).map_err(|error| error.to_string())?;
    unsafe {
        let library = dlopen(path.as_ptr(), NOW);
        let main = match library.is_null() {
            true => library,
            false => dlsym(library, c"natif_main".as_ptr()),
        };
        if main.is_null() {
            let error = CStr::from_ptr(dlerror()).to_string_lossy();
            return Err(error.replace('\n', " "));
        }
        transmute::<*mut c_void, extern "C" fn()>(main)();
    }
    match message::has_stopped() {
        true => Err("the new code stopped on an error".into()),
        false => Ok(()),
    }
}
