use std::cell::Cell;
use std::ffi::{c_int, c_void};

use block2::{DynBlock, RcBlock};
use objc2::rc::Retained;
use objc2::runtime::NSObject;

use natif_core::Network;

const SATISFIED: c_int = 1;
const WIFI: c_int = 1;
const MOBILE: c_int = 2;

#[link(name = "Network", kind = "framework")]
unsafe extern "C" {
    static _dispatch_main_q: c_void;
    fn nw_path_monitor_create() -> *mut NSObject;
    fn nw_path_monitor_set_queue(monitor: &NSObject, queue: *const c_void);
    fn nw_path_monitor_set_update_handler(
        monitor: &NSObject,
        handler: &DynBlock<dyn Fn(*mut NSObject)>,
    );
    fn nw_path_monitor_start(monitor: &NSObject);
    fn nw_path_get_status(path: *mut NSObject) -> c_int;
    fn nw_path_uses_interface_type(path: *mut NSObject, kind: c_int) -> bool;
}

pub fn watch() {
    let last = Cell::new(None);
    let changed = RcBlock::new(move |path: *mut NSObject| {
        let uses = |kind| unsafe { nw_path_uses_interface_type(path, kind) };
        let network = match unsafe { nw_path_get_status(path) } {
            SATISFIED if uses(WIFI) => Network::Wifi,
            SATISFIED if uses(MOBILE) => Network::Mobile,
            SATISFIED => Network::Other,
            _ => Network::Offline,
        };
        if last.replace(Some(network)) != Some(network) {
            natif_core::network(network);
        }
    });
    unsafe {
        let monitor = Retained::from_raw(nw_path_monitor_create()).unwrap();
        nw_path_monitor_set_queue(&monitor, &raw const _dispatch_main_q);
        nw_path_monitor_set_update_handler(&monitor, &changed);
        nw_path_monitor_start(&monitor);
        std::mem::forget(monitor);
    }
}
