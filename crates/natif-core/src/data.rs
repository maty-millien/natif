use std::any::{Any, type_name};
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::fmt;
use std::hash::{Hash, Hasher};
use std::marker::PhantomData;
use std::mem::take;
use std::rc::Rc;

use fnv::FnvHasher;
use serde::{Serialize, de::DeserializeOwned};

use crate::device::Photo;
use crate::list::{List, hash, list};
use crate::nav::{alert, confirm};
use crate::runtime::{self, State, batch, current_scope, detached, dispose, effect, state};
use crate::view::{AnyView, View, button, col, spinner, text};
use crate::{Align, Id, Op, Request, Response, Role, Store, style::colors::Muted};

pub trait Data: DeserializeOwned + Clone + PartialEq + 'static {}
impl<T: DeserializeOwned + Clone + PartialEq + 'static> Data for T {}

type Done = Box<dyn FnOnce(Result<Response, String>)>;
type Change = Rc<dyn Fn(&mut Request)>;

#[derive(Default)]
struct Memory {
    fetches: HashMap<Id, Done>,
    queries: HashMap<u64, Entry>,
    stored: HashMap<(Store, String), Rc<dyn Any>>,
    before_request: Option<Change>,
    states: States,
}

struct Entry {
    shared: Rc<dyn Any>,
    reload: Rc<dyn Fn()>,
    file: String,
    address: String,
    users: usize,
    scope: Id,
    waiting: Vec<Box<dyn FnOnce()>>,
}

thread_local! {
    static MEMORY: RefCell<Memory> = RefCell::default();
}

fn with<R>(f: impl FnOnce(&mut Memory) -> R) -> R {
    MEMORY.with_borrow_mut(f)
}

pub fn reset() {
    MEMORY.take();
}

pub fn before_request(change: impl Fn(&mut Request) + 'static) {
    with(|memory| memory.before_request = Some(Rc::new(change)));
}

#[derive(Clone)]
pub struct Call<T> {
    request: Request,
    answer: PhantomData<T>,
}

fn call<T>(method: &str, url: impl Into<String>) -> Call<T> {
    Call {
        request: Request {
            method: method.into(),
            url: url.into(),
            headers: vec![],
            body: None,
            files: vec![],
        },
        answer: PhantomData,
    }
}

pub fn get<T>(url: impl Into<String>) -> Call<T> {
    call("GET", url)
}

pub fn post<T>(url: impl Into<String>) -> Call<T> {
    call("POST", url)
}

pub fn put<T>(url: impl Into<String>) -> Call<T> {
    call("PUT", url)
}

pub fn delete<T>(url: impl Into<String>) -> Call<T> {
    call("DELETE", url)
}

impl<T> Call<T> {
    pub fn header(mut self, name: impl Into<String>, value: impl Into<String>) -> Self {
        self.request.headers.push((name.into(), value.into()));
        self
    }

    pub fn file(mut self, name: impl Into<String>, photo: Photo) -> Self {
        self.request.files.push((name.into(), photo.into()));
        self
    }

    pub fn json(mut self, body: &impl Serialize) -> Self {
        let body = serde_json::to_string(body).expect("the body cannot be written in JSON");
        self.request.body = Some(body);
        self.header("Content-Type", "application/json")
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum Error {
    Offline,
    Status(u16, String),
    Unreadable(String),
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            Self::Offline => write!(f, "The server cannot be reached. Check your connection."),
            Self::Status(status, _) => write!(f, "The server answered with an error ({status})."),
            Self::Unreadable(_) => write!(f, "The answer of the server could not be read."),
        }
    }
}

fn decode<T: Data>(body: &str) -> Result<T, Error> {
    let body = if body.is_empty() { "null" } else { body };
    serde_json::from_str(body).map_err(|error| Error::Unreadable(error.to_string()))
}

fn prepared(mut request: Request) -> Request {
    if let Some(change) = with(|memory| memory.before_request.clone()) {
        detached(|| change(&mut request));
    }
    request
}

fn fetch(request: Request, done: impl FnOnce(Result<String, Error>) + 'static) {
    let id = runtime::new_id();
    let done = move |result: Result<Response, String>| {
        done(match result {
            Ok(Response { status, body }) if (200..300).contains(&status) => Ok(body),
            Ok(Response { status, body }) => Err(Error::Status(status, body)),
            Err(_) => Err(Error::Offline),
        })
    };
    with(|memory| memory.fetches.insert(id, Box::new(done)));
    batch(|| runtime::send(Op::Fetch(id, prepared(request))));
}

pub fn fetched(id: Id, result: Result<Response, String>) {
    if let Some(done) = with(|memory| memory.fetches.remove(&id)) {
        done(result);
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum Load<T> {
    Loading,
    Failed(Error),
    Ready(T),
}

#[derive(Clone, Copy)]
pub struct Retry(u64);

impl Retry {
    pub fn run(self) {
        if let Some(reload) = with(|memory| Some(memory.queries.get(&self.0)?.reload.clone())) {
            batch(|| reload());
        }
    }
}

#[derive(Clone)]
pub struct States {
    loading: Rc<dyn Fn() -> AnyView>,
    error: Rc<dyn Fn(Error, Retry) -> AnyView>,
    empty: Rc<dyn Fn() -> AnyView>,
}

impl Default for States {
    fn default() -> Self {
        let centered = |view: AnyView| col(view).p(8).gap(4).align(Align::Center);
        Self {
            loading: Rc::new(move || centered(spinner().any()).any()),
            error: Rc::new(move |error, retry| {
                let message = text(error.to_string()).text_align(Align::Center);
                centered((message, button("Try again", move || retry.run())).any()).any()
            }),
            empty: Rc::new(move || centered(text("Nothing here yet").color(Muted).any()).any()),
        }
    }
}

impl States {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn loading<V: View>(mut self, view: impl Fn() -> V + 'static) -> Self {
        self.loading = Rc::new(move || view().any());
        self
    }

    pub fn error<V: View>(mut self, view: impl Fn(Error, Retry) -> V + 'static) -> Self {
        self.error = Rc::new(move |error, retry| view(error, retry).any());
        self
    }

    pub fn empty<V: View>(mut self, view: impl Fn() -> V + 'static) -> Self {
        self.empty = Rc::new(move || view().any());
        self
    }
}

pub fn set_states(states: States) {
    with(|memory| memory.states = states);
}

pub fn empty_view() -> AnyView {
    let empty = with(|memory| memory.states.empty.clone());
    empty()
}

struct Shared<T> {
    load: State<Load<()>>,
    data: State<Option<T>>,
    kept: State<bool>,
}

impl<T> Copy for Shared<T> {}
impl<T> Clone for Shared<T> {
    fn clone(&self) -> Self {
        *self
    }
}

pub struct Query<T> {
    key: u64,
    shared: Shared<T>,
    states: State<States>,
}

impl<T> Copy for Query<T> {}
impl<T> Clone for Query<T> {
    fn clone(&self) -> Self {
        *self
    }
}

pub fn query<T: Data>(call: Call<T>) -> Query<T> {
    let request = call.request;
    let file = file(&prepared(request.clone()));
    let key = hash((type_name::<T>(), &file));
    if !with(|memory| memory.queries.contains_key(&key)) {
        detached(|| runtime::scoped(|| start::<T>(key, file, request)));
    }
    let shared = with(|memory| {
        let entry = memory.queries.get_mut(&key)?;
        entry.users += 1;
        entry.shared.downcast_ref::<Shared<T>>().copied()
    });
    runtime::on_cleanup(move || leave(key));
    Query {
        key,
        shared: shared.expect("two types share the same data"),
        states: state(with(|memory| memory.states.clone())),
    }
}

fn start<T: Data>(key: u64, file: String, request: Request) {
    let shared = Shared {
        load: state(Load::Loading),
        data: state(None::<T>),
        kept: state(false),
    };
    let address = address(&request.url);
    let name = file.clone();
    let latest = Rc::new(Cell::new(0));
    let reload = Rc::new(move || {
        let turn = latest.get() + 1;
        latest.set(turn);
        if shared.load.peek() != Load::Ready(()) {
            shared.load.set(Load::Loading);
        }
        let (latest, name) = (latest.clone(), name.clone());
        fetch(request.clone(), move |result| {
            if latest.get() == turn && shared.load.is_alive() {
                receive(&name, shared, result);
                let waiting = with(|memory| Some(take(&mut memory.queries.get_mut(&key)?.waiting)));
                waiting.into_iter().flatten().for_each(|done| done());
            }
        });
    });
    let entry = Entry {
        shared: Rc::new(shared),
        reload: reload.clone(),
        file,
        address,
        users: 0,
        scope: current_scope(),
        waiting: vec![],
    };
    with(|memory| memory.queries.insert(key, entry));
    reload();
}

fn receive<T: Data>(file: &str, shared: Shared<T>, result: Result<String, Error>) {
    match result.and_then(|body| Ok((decode(&body)?, body))) {
        Ok((data, body)) => {
            shared.data.set(Some(data));
            shared.load.set(Load::Ready(()));
            if shared.kept.peek() {
                keep_copy(file, &body);
            }
        }
        Err(error) => {
            let refused = matches!(error, Error::Status(400..500, _));
            if refused || shared.load.peek() != Load::Ready(()) {
                shared.load.set(Load::Failed(error));
            }
        }
    }
}

const MAX_COPIES: usize = 100;

fn copies() -> State<Vec<String>> {
    saved("natif-copies", vec![])
}

fn file(request: &Request) -> String {
    let mut hasher = FnvHasher::default();
    hasher.write(&serde_json::to_vec(request).unwrap_or_default());
    format!("natif-copy-{:x}", hasher.finish())
}

fn keep_copy(file: &str, body: &str) {
    runtime::save(Store::Plain, file, Some(body));
    copies().update(|copies| {
        copies.retain(|copy| copy != file);
        copies.push(file.into());
        if copies.len() > MAX_COPIES {
            runtime::save(Store::Plain, &copies.remove(0), None);
        }
    });
}

pub fn delete_offline_copies() {
    for file in copies().peek() {
        runtime::save(Store::Plain, &file, None);
    }
    copies().set(vec![]);
}

fn leave(key: u64) {
    let unused = with(|memory| {
        let entry = memory.queries.get_mut(&key)?;
        entry.users -= 1;
        (entry.users == 0).then(|| memory.queries.remove(&key))?
    });
    if let Some(entry) = unused {
        dispose(entry.scope);
        entry.waiting.into_iter().for_each(|done| done());
    }
}

impl<T> Query<T> {
    pub(crate) fn refresh(self, done: Box<dyn FnOnce()>) {
        let unused = with(|memory| match memory.queries.get_mut(&self.key) {
            Some(entry) => {
                entry.waiting.push(done);
                None
            }
            None => Some(done),
        });
        match unused {
            Some(done) => done(),
            None => Retry(self.key).run(),
        }
    }
}

impl<T: Data> Query<T> {
    pub fn keep_offline(self) -> Self {
        let Shared { load, data, kept } = self.shared;
        kept.set(true);
        if load.peek() == Load::Loading
            && let Some(file) = with(|memory| Some(memory.queries.get(&self.key)?.file.clone()))
            && let Some(body) = runtime::load(Store::Plain, &file)
            && let Ok(copy) = decode(&body)
        {
            data.set(Some(copy));
            load.set(Load::Ready(()));
        }
        self
    }

    fn change(self, change: impl FnOnce(States) -> States) -> Self {
        self.states
            .update(|states| *states = change(states.clone()));
        self
    }

    pub fn loading<V: View>(self, view: impl Fn() -> V + 'static) -> Self {
        self.change(|states| states.loading(view))
    }

    pub fn error<V: View>(self, view: impl Fn(Error, Retry) -> V + 'static) -> Self {
        self.change(|states| states.error(view))
    }

    pub fn reload(self) {
        Retry(self.key).run();
    }

    pub fn state(self) -> Load<T> {
        match (self.shared.load.get(), self.shared.data.get()) {
            (Load::Ready(()), Some(data)) => Load::Ready(data),
            (Load::Failed(error), _) => Load::Failed(error),
            _ => Load::Loading,
        }
    }

    pub fn show<V: View>(self, view: impl Fn(T) -> V + 'static) -> impl View {
        let view = Rc::new(view);
        self.when_ready(move || {
            let view = view.clone();
            move || self.shared.data.get().map(|data| view(data))
        })
    }

    pub fn list<I, K, V>(
        self,
        items: impl Fn(T) -> Vec<I> + 'static,
        key: impl Fn(&I) -> K + 'static,
        row: impl Fn(I) -> V + 'static,
    ) -> impl View
    where
        I: Clone + PartialEq + 'static,
        K: Hash,
        V: View,
    {
        let items = move || self.shared.data.get().map(&items).unwrap_or_default();
        let list: List<I> = list(items, key, row);
        self.when_ready(move || list.clone())
    }

    fn when_ready<V: View>(self, view: impl Fn() -> V + 'static) -> impl View {
        move || match self.shared.load.get() {
            Load::Loading => (self.states.get().loading)(),
            Load::Failed(error) => (self.states.get().error)(error, Retry(self.key)),
            Load::Ready(()) => view().any(),
        }
    }
}

type Then<T> = Rc<dyn Fn(T)>;

#[derive(Clone)]
struct Plan<T> {
    call: Rc<dyn Fn() -> Call<T>>,
    refreshes: Vec<String>,
    then: Then<T>,
    failed: Then<Error>,
}

pub struct Sender<T> {
    plan: State<Plan<T>>,
    sending: State<bool>,
}

impl<T> Copy for Sender<T> {}
impl<T> Clone for Sender<T> {
    fn clone(&self) -> Self {
        *self
    }
}

pub fn send<T: Data>(call: impl Fn() -> Call<T> + 'static) -> Sender<T> {
    let plan = state(Plan {
        call: Rc::new(call),
        refreshes: vec![],
        then: Rc::new(|_| {}),
        failed: Rc::new(|_| {}),
    });
    let sender = Sender {
        plan,
        sending: state(false),
    };
    sender.failed(move |error| {
        let message = error.to_string();
        if let Error::Unreadable(_) = error {
            return alert("Sent, with a problem", message);
        }
        let retry = move || sender.start();
        confirm("Not sent", message, "Try again", Role::Normal, retry);
    })
}

impl<T: Data> Sender<T> {
    fn change(self, change: impl FnOnce(&mut Plan<T>)) -> Self {
        self.plan.update(change);
        self
    }

    pub fn refreshes<U>(self, call: Call<U>) -> Self {
        self.change(|plan| plan.refreshes.push(address(&call.request.url)))
    }

    pub fn then(self, action: impl Fn(T) + 'static) -> Self {
        self.change(|plan| plan.then = Rc::new(action))
    }

    pub fn failed(self, action: impl Fn(Error) + 'static) -> Self {
        self.change(|plan| plan.failed = Rc::new(action))
    }

    pub fn sending(self) -> bool {
        self.sending.get()
    }

    pub fn start(self) {
        if !self.sending.is_alive() || self.sending.peek() {
            return;
        }
        self.sending.set(true);
        let plan = self.plan.peek();
        fetch((plan.call)().request, move |result| {
            let result = result.and_then(|body| decode(&body));
            if !matches!(result, Err(Error::Offline | Error::Status(..))) {
                refresh(&plan.refreshes);
            }
            if self.sending.is_alive() {
                self.sending.set(false);
                match result {
                    Ok(data) => (plan.then)(data),
                    Err(error) => (plan.failed)(error),
                }
            }
        });
    }
}

fn address(url: &str) -> String {
    url.split('?').next().unwrap_or_default().into()
}

fn refresh(addresses: &[String]) {
    let reloads: Vec<_> = with(|memory| {
        let entries = memory.queries.values();
        let stale = entries.filter(|entry| addresses.contains(&entry.address));
        stale.map(|entry| entry.reload.clone()).collect()
    });
    reloads.into_iter().for_each(|reload| reload());
}

pub fn saved<T: Data + Serialize>(key: &str, default: T) -> State<T> {
    stored(Store::Plain, key, default)
}

pub fn secret(key: &str) -> State<Option<String>> {
    stored(Store::Secret, key, None)
}

fn stored<T: Data + Serialize>(store: Store, key: &str, default: T) -> State<T> {
    let name = (store, key.to_string());
    let existing = with(|memory| memory.stored.get(&name).cloned());
    if let Some(existing) = existing.and_then(|state| state.downcast_ref::<State<T>>().copied()) {
        return existing;
    }
    let text = runtime::load(store, key);
    let saved = text.as_deref().and_then(|text| decode(text).ok());
    if saved.is_none() && text.is_some() {
        runtime::save(store, &format!("{key}-unreadable"), text.as_deref());
    }
    let value = detached(|| state(saved.unwrap_or(default)));
    with(|memory| memory.stored.insert(name, Rc::new(value)));
    let (key, written) = (key.to_string(), RefCell::new(value.peek()));
    detached(|| {
        effect(move || {
            let value = value.get();
            if written.replace(value.clone()) != value {
                let text = serde_json::to_string(&value)
                    .ok()
                    .filter(|text| text != "null");
                runtime::save(store, &key, text.as_deref());
            }
        })
    });
    value
}
