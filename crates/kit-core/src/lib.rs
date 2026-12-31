mod data;
mod device;
mod list;
mod nav;
mod node;
mod protocol;
mod runtime;
mod style;
pub mod test;
mod view;

pub use nav::{open, panel_closed, popped, selected};
pub use protocol::*;
pub use view::View;

pub mod api {
    pub use crate::data::{
        Call, Error, Load, Query, Retry, Sender, States, before_request, delete,
        delete_offline_copies, get, post, put, query, saved, secret, send,
    };
    pub use crate::device::{Location, Photo, Refusal, ask, choose_photo, location, take_photo};
    pub use crate::list::list;
    pub use crate::nav::{
        Page, Route, Section, alert, back, close_panel, confirm, encode, go, open, panel, section,
        sections,
    };
    pub use crate::protocol::{
        Align, Direction, Icon, Input, Justify, Permission, Place, Request, Role, Shadow as Size,
        Shadow::*, Theme,
    };
    pub use crate::runtime::{State, state};
    pub use crate::style::{Color, Style, colors::*, style};
    pub use crate::view::{
        AnyView, View, button, col, date, field, grid, icon, image, layers, native, row, screen,
        select, slider, spinner, text, toggle,
    };
    pub use Load::*;
    pub use inventory::submit;
}

pub fn start<V: View>(host: impl Host, app: fn() -> V) {
    runtime::reset(host);
    node::reset();
    style::reset();
    data::reset();
    device::reset();
    runtime::batch(|| {
        let sections = app().sections();
        runtime::send(Op::Theme(style::theme()));
        nav::launch(sections);
    });
}

pub fn tap(id: Id) {
    node::handle(id, |node| node.tap.clone(), |tap| tap());
}

pub fn submitted(id: Id) {
    tap(id);
}

pub fn input(id: Id, text: String) {
    node::handle(id, |node| node.input.clone(), |change| change(text));
}

pub fn toggled(id: Id, on: bool) {
    node::handle(id, |node| node.toggle.clone(), |change| change(on));
}

pub fn chosen(id: Id, index: usize) {
    node::handle(id, |node| node.choose.clone(), |choose| choose(index));
}

pub fn slid(id: Id, value: f64) {
    node::handle(id, |node| node.slide.clone(), |slide| slide(value));
}

pub fn replied(id: Id, reply: Result<String, String>) {
    runtime::batch(|| device::replied(id, reply));
}

pub fn row(list: Id, index: usize) -> Id {
    let build = node::read(list, |node| node.row.clone());
    build.map_or(0, |build| runtime::batch(|| build(index)))
}

pub fn free_row(row: Id) {
    node::free(row);
}

pub fn fetched(id: Id, result: Result<Response, String>) {
    runtime::batch(|| data::fetched(id, result));
}

pub fn answered(alert: Id, button: usize) {
    runtime::batch(|| nav::answered(alert, button));
}

pub fn resized(width: f32) {
    style::set_width(width);
}
