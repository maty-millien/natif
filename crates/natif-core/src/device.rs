use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::fmt;

use crate::runtime::{
    State, batch, current_scope, detached, effect, in_scope, new_id, send, state, within,
};
use crate::{Id, Network, Op, Orientation, Permission, PhotoSource};

type Reply = Result<String, String>;
type Done = Box<dyn FnOnce(Reply)>;

thread_local! {
    static WAITING: RefCell<HashMap<Id, Done>> = RefCell::default();
    static SYSTEM: Cell<Option<(State<Network>, State<AppState>)>> = const { Cell::new(None) };
}

pub fn reset() {
    WAITING.take();
    let system = detached(|| (state(Network::default()), state(AppState::Active)));
    SYSTEM.set(Some(system));
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum AppState {
    Active,
    Background,
}

fn system() -> (State<Network>, State<AppState>) {
    SYSTEM.get().expect("the app is not started")
}

pub fn network() -> Network {
    system().0.get()
}

pub fn is_online() -> bool {
    network() != Network::Offline
}

pub fn app_state() -> AppState {
    system().1.get()
}

pub fn on_app_state(action: impl Fn(AppState) + 'static) {
    let (scope, known) = (current_scope(), Cell::new(system().1.peek()));
    effect(move || {
        let now = app_state();
        if known.replace(now) != now {
            within(scope, || action(now));
        }
    });
}

pub fn set_network(network: Network) {
    system().0.set(network);
}

pub fn set_active(active: bool) {
    system().1.set(match active {
        true => AppState::Active,
        false => AppState::Background,
    });
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Refusal {
    Denied,
    Blocked,
    Undeclared,
    Cancelled,
    Past,
    Unavailable,
}

impl fmt::Display for Refusal {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        f.write_str(match self {
            Self::Denied => "You refused the permission.",
            Self::Blocked => "Allow it in the settings of the device.",
            Self::Undeclared => "This app did not declare the permission.",
            Self::Cancelled => "Cancelled.",
            Self::Past => "This time is already past.",
            Self::Unavailable => "This is not available right now.",
        })
    }
}

impl From<String> for Refusal {
    fn from(error: String) -> Self {
        match error.as_str() {
            "denied" => Self::Denied,
            "blocked" => Self::Blocked,
            "undeclared" => Self::Undeclared,
            "cancelled" => Self::Cancelled,
            "past" => Self::Past,
            _ => Self::Unavailable,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Photo(String);

impl From<Photo> for String {
    fn from(photo: Photo) -> Self {
        photo.0
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Location {
    pub latitude: f64,
    pub longitude: f64,
}

pub fn request(op: impl FnOnce(Id) -> Op, done: impl FnOnce(Reply) + 'static) {
    let id = new_id();
    WAITING.with_borrow_mut(|waiting| waiting.insert(id, Box::new(in_scope(done))));
    batch(|| send(op(id)));
}

pub fn replied(id: Id, reply: Reply) {
    if let Some(done) = WAITING.with_borrow_mut(|waiting| waiting.remove(&id)) {
        done(reply);
    }
}

pub fn ask(permission: Permission, done: impl FnOnce(Result<(), Refusal>) + 'static) {
    attempt(|id| Op::Ask(id, permission), done);
}

pub fn open_link(address: impl Into<String>, done: impl FnOnce(Result<(), Refusal>) + 'static) {
    attempt(|id| Op::Link(id, address.into()), done);
}

pub fn orientation(orientation: Orientation) {
    batch(|| send(Op::Orientation(orientation)));
}

pub fn open_settings() {
    attempt(Op::Settings, |_| {});
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum PermissionState {
    Granted,
    Refused,
    Blocked,
    NotAsked,
    Undeclared,
}

pub fn permission(permission: Permission, done: impl FnOnce(PermissionState) + 'static) {
    request(
        |id| Op::Check(id, permission),
        |reply| {
            done(match reply.unwrap_or_else(|error| error).as_str() {
                "granted" => PermissionState::Granted,
                "denied" => PermissionState::Refused,
                "blocked" => PermissionState::Blocked,
                "undeclared" => PermissionState::Undeclared,
                _ => PermissionState::NotAsked,
            })
        },
    );
}

pub fn attempt(op: impl FnOnce(Id) -> Op, done: impl FnOnce(Result<(), Refusal>) + 'static) {
    request(op, |reply| done(reply.map(drop).map_err(Refusal::from)));
}

pub fn take_photo(done: impl FnOnce(Result<Photo, Refusal>) + 'static) {
    photo(PhotoSource::Camera, done);
}

pub fn choose_photo(done: impl FnOnce(Result<Photo, Refusal>) + 'static) {
    photo(PhotoSource::Library, done);
}

fn photo(source: PhotoSource, done: impl FnOnce(Result<Photo, Refusal>) + 'static) {
    request(
        |id| Op::Photo(id, source),
        |reply| done(reply.map(Photo).map_err(Refusal::from)),
    );
}

pub fn location(done: impl FnOnce(Result<Location, Refusal>) + 'static) {
    request(Op::Locate, |reply| {
        let reply = reply.map_err(Refusal::from);
        done(reply.and_then(|text| parse(&text).ok_or(Refusal::Unavailable)))
    });
}

fn parse(text: &str) -> Option<Location> {
    let (latitude, longitude) = text.split_once(',')?;
    Some(Location {
        latitude: latitude.parse().ok()?,
        longitude: longitude.parse().ok()?,
    })
}
