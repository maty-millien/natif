#![cfg_attr(target_os = "android", allow(clippy::missing_const_for_thread_local))]

mod data;
mod database;
mod device;
mod files;
mod form;
mod language;
mod list;
#[cfg(feature = "live")]
pub mod live;
mod menu;
mod message;
mod native;
mod nav;
mod node;
mod notify;
mod pages;
mod protocol;
mod rich;
mod runtime;
mod sql;
#[cfg(not(target_arch = "wasm32"))]
mod sqlite;
mod style;
#[cfg(all(feature = "live", any(target_os = "ios", target_os = "android")))]
mod swap;
mod task;
pub mod test;
mod view;
#[doc(hidden)]
pub mod words;

pub use message::{Level, report};
pub use nav::is_found;
pub use protocol::*;
#[cfg(feature = "live")]
pub use runtime::is_running;
pub use task::Work;
pub use view::View;

use std::sync::{Mutex, PoisonError};

use message::guard;

pub mod api {
    pub use crate::data::{
        Answer, Call, Error, Load, Query, Retry, Sender, States, before_request, delete,
        delete_offline_copies, fetch, get, patch, post, put, query, renew_login, request, saved,
        secret, send,
    };
    pub use crate::database::{Changes, Database, DatabaseError, Transaction, database};
    pub use crate::device::{
        AppState, Location, PermissionState, Photo, Refusal, app_state, ask, choose_photo,
        is_online, location, network, on_app_state, open_link, open_settings, orientation,
        permission, take_photo,
    };
    pub use crate::files::{
        Clip, File, FileError, app_file, choose_file, choose_files, copy_image, copy_text,
        delete_file, keep_file, list_files, move_file, paste, read_file, read_text, share,
        write_file, write_text,
    };
    pub use crate::form::{
        Focus, Form, Rule, close_keyboard, focus, form, is_email, min_length, required, rule,
    };
    #[doc(hidden)]
    pub use crate::language::{Numeric, Texts, language_among, plural};
    pub use crate::language::{
        ago, format_date, format_date_time, format_time, language, money, number, percent, region,
        set_language,
    };
    pub use crate::list::{Scroller, Swipe, list, scroller, swipe};
    #[cfg(feature = "live")]
    pub use crate::live::state;
    pub use crate::menu::{Item, item, menu, submenu};
    pub use crate::message::{log_error, log_info, log_warning};
    pub use crate::native::{Bytes, call_native, listen_native};
    pub use crate::nav::{
        Choice, Page, PageValue, Route, Section, action_sheet, alert, back, back_to_start, choice,
        close_panel, confirm, confirm_leave, encode, go, go_full, on_page_hidden, on_page_shown,
        open, panel, panel_sized, replace, section, sections, toast, toast_action,
    };
    pub use crate::notify::{
        Day, cancel_notification, cancel_notifications, channel, channels, notify, push_address,
    };
    pub use crate::pages::{PagedQuery, pages};
    pub use crate::protocol::{
        Align, Autofill, Capitals, Channel, Device, DeviceKind, Direction, Fit, Icon, Input,
        Justify, Mode, Network, Notification, Orientation, PanelShape, PanelSize, Part, Permission,
        Place, Request, ReturnKey, Role, Shadow as Size, Shadow::*, Share, System, Theme, Window,
    };
    pub use crate::rich::{Span, rich_text, span, span_icon};
    #[cfg(not(feature = "live"))]
    pub use crate::runtime::state;
    pub use crate::runtime::{State, effect, spawn};
    pub use crate::sql::{Params, SqlValue};
    pub use crate::style::{
        Color, Style, colors::*, device, divider, is_dark, is_landscape, per_system, style, window,
    };
    pub use crate::task::{after, background, debounced, every, sleep};
    pub use crate::view::{
        AnyView, Element, Native, View, button, checkbox, col, count_badge, date, date_range,
        date_time, field, grid, icon, image, layers, native, native_data, progress, radio, row,
        screen, segmented, select, slider, space, spinner, text, time, toggle,
    };
    #[doc(hidden)]
    pub use crate::words;
    pub use crate::{set_variant, variant};
    pub use Load::*;
    pub use inventory::submit;
}

static VARIANT: Mutex<Option<&str>> = Mutex::new(None);

#[doc(hidden)]
pub fn set_variant(variant: Option<&'static str>) {
    *VARIANT.lock().unwrap_or_else(PoisonError::into_inner) = variant;
}

pub fn variant() -> Option<&'static str> {
    *VARIANT.lock().unwrap_or_else(PoisonError::into_inner)
}

pub fn start<V: View>(host: impl Host, app: fn() -> V) {
    runtime::reset(host);
    launch(app, || {});
    #[cfg(all(feature = "live", any(target_os = "ios", target_os = "android")))]
    runtime::host()
        .into_iter()
        .for_each(|host| swap::watch(host.waker()));
}

#[cfg(feature = "live")]
pub fn restart<V: View>(app: fn() -> V) {
    guard(|| {
        live::keep();
        let (network, state) = (api::network(), api::app_state());
        let places = runtime::batch(|| {
            native::stop_all();
            nav::leave()
        });
        runtime::restart();
        launch(app, move || {
            device::set_network(network);
            device::set_active(state == api::AppState::Active);
            nav::restore(places);
        });
        live::forget();
    });
}

fn launch<V: View>(app: fn() -> V, then: impl FnOnce()) {
    let Some(host) = runtime::host() else {
        return;
    };
    node::reset();
    style::reset(host.device());
    data::reset();
    device::reset();
    nav::reset();
    native::reset();
    guard(|| {
        runtime::batch(|| {
            language::start(host.locale());
            let sections = app().sections();
            runtime::send(Op::Theme(style::theme()));
            nav::launch(sections);
            then();
        })
    });
}

pub fn woken(id: Id) {
    #[cfg(all(feature = "live", any(target_os = "ios", target_os = "android")))]
    if id == 0 {
        return swap::load();
    }
    guard(|| runtime::woken(id))
}

macro_rules! entries {
    ($($name:ident($($argument:ident: $type:ty),*) $(-> $result:ty)? $body:block)+) => {
        $(pub fn $name($($argument: $type),*) $(-> $result)? {
            guard(|| $body)
        })+
    };
}

entries! {
    tap(id: Id) { node::handle(id, |node| node.tap.clone(), |tap| tap()) }
    double_tapped(id: Id) { node::handle(id, |node| node.double_tap.clone(), |tap| tap()) }
    long_pressed(id: Id) { node::handle(id, |node| node.long_press.clone(), |press| press()) }
    touched(id: Id, touch: Touch, on: bool) {
        if let Some(touches) = node::read(id, |node| node.touches) {
            let mut now = touches.peek();
            now.retain(|known| *known != touch);
            now.extend(on.then_some(touch));
            touches.set(now);
        }
    }
    submitted(id: Id) { tap(id) }
    input(id: Id, text: String) {
        node::handle(id, |node| node.input.clone(), |change| change(text))
    }
    focused(id: Id, focused: bool) {
        node::handle(id, |node| Some(node.focus.clone()), |actions| {
            actions.iter().for_each(|action| action(focused))
        })
    }
    pulled(id: Id) { node::handle(id, |node| node.pull.clone(), |pull| pull()) }
    toggled(id: Id, on: bool) {
        node::handle(id, |node| node.toggle.clone(), |change| change(on))
    }
    chosen(id: Id, index: usize) {
        node::handle(id, |node| node.choose.clone(), |choose| choose(index))
    }
    swiped(row: Id, index: usize) { chosen(row, index) }
    slid(id: Id, value: f64) {
        node::handle(id, |node| node.slide.clone(), |slide| slide(value))
    }
    replied(id: Id, reply: Result<String, String>) {
        runtime::batch(|| device::replied(id, reply))
    }
    happened(id: Id, event: Result<String, String>) { native::happened(id, event) }
    row(list: Id, index: usize) -> Id {
        let build = node::read(list, |node| node.row.clone());
        build.map_or(0, |build| runtime::batch(|| build(index)))
    }
    free_row(row: Id) { node::free(row) }
    fetched(id: Id, result: Result<Response, String>) {
        runtime::batch(|| data::fetched(id, result))
    }
    answered(alert: Id, button: usize) { runtime::batch(|| nav::answered(alert, button)) }
    open(address: &str) { nav::open(address) }
    popped() { nav::popped() }
    leaving() { runtime::batch(nav::leaving) }
    panel_closed() { nav::panel_closed() }
    selected(tab: usize) { nav::selected(tab) }
    resized(window: Window) { style::set_window(window) }
    dark(dark: bool) { style::set_dark(dark) }
    located(locale: Locale) { language::set_locale(locale) }
    network(network: Network) { device::set_network(network) }
    active(active: bool) {
        runtime::batch(|| {
            device::set_active(active);
            nav::update_shown();
        })
    }
}
