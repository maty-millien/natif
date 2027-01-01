use std::any::{Any, type_name};
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::fmt;
use std::future::poll_fn;
use std::hash::{Hash, Hasher};
use std::mem::take;
use std::pin::Pin;
use std::rc::Rc;

use base64::{Engine, prelude::BASE64_STANDARD};
use fnv::FnvHasher;
use serde::{Serialize, de::DeserializeOwned};
use serde_json::{Value, json};

use crate::files::File;
use crate::list::{List, hash, list};
use crate::native::{Bytes, decode, encode};
use crate::nav::{alert, confirm};
use crate::runtime::{self, State, batch, current_scope, detached, dispose, effect, state, within};
use crate::task::answer;
use crate::view::{AnyView, View, button, col, spinner, text};
use crate::{Align, Body, Id, Op, Request, Response, Role, Store, Upload, style::colors::Muted};

pub trait Data: DeserializeOwned + Clone + PartialEq + 'static {}
impl<T: DeserializeOwned + Clone + PartialEq + 'static> Data for T {}

pub trait Loaded: Clone + PartialEq + 'static {}
impl<T: Clone + PartialEq + 'static> Loaded for T {}

type Done = Box<dyn FnOnce(Result<Response, Error>)>;
type Change = Rc<dyn Fn(&mut Request)>;
type Reader<T> = Rc<dyn Fn(&Response) -> Result<T, Error>>;
type Renewal = Pin<Box<dyn Future<Output = bool>>>;

#[derive(Default)]
struct Memory {
    fetches: HashMap<Id, Fetching>,
    parked: Option<Vec<(Fetching, Result<Response, String>)>>,
    renew: Option<Rc<dyn Fn() -> Renewal>>,
    renewals: u32,
    in_renewal: bool,
    queries: HashMap<u64, Entry>,
    stored: HashMap<(Store, String), Rc<dyn Any>>,
    before_request: Option<Change>,
    states: States,
}

struct Fetching {
    call: Id,
    request: Request,
    renewals: u32,
    is_last: bool,
    done: Done,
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

pub fn renew_login<F: Future<Output = bool> + 'static>(renew: impl Fn() -> F + 'static) {
    with(|memory| memory.renew = Some(Rc::new(move || Box::pin(renew()))));
}

#[derive(Clone)]
pub struct Call<T> {
    request: Request,
    read: Reader<T>,
    uses_headers: bool,
}

const TIMEOUT: u32 = 30_000;

pub fn request<T: Data>(method: &str, url: impl Into<String>) -> Call<T> {
    Call {
        request: Request {
            method: method.into(),
            url: url.into(),
            headers: vec![],
            body: None,
            files: vec![],
            timeout: TIMEOUT,
        },
        read: Rc::new(read),
        uses_headers: false,
    }
}

pub fn get<T: Data>(url: impl Into<String>) -> Call<T> {
    request("GET", url)
}

pub fn post<T: Data>(url: impl Into<String>) -> Call<T> {
    request("POST", url)
}

pub fn put<T: Data>(url: impl Into<String>) -> Call<T> {
    request("PUT", url)
}

pub fn patch<T: Data>(url: impl Into<String>) -> Call<T> {
    request("PATCH", url)
}

pub fn delete<T: Data>(url: impl Into<String>) -> Call<T> {
    request("DELETE", url)
}

#[derive(Clone, Debug, PartialEq)]
pub struct Answer<T> {
    pub data: T,
    pub status: u16,
    headers: Vec<(String, String)>,
}

impl<T> Answer<T> {
    pub fn header(&self, name: &str) -> Option<&str> {
        let mut headers = self.headers.iter();
        let (_, value) = headers.find(|(known, _)| known.eq_ignore_ascii_case(name))?;
        Some(value)
    }
}

impl<T: 'static> Call<T> {
    pub fn response(self) -> Call<Answer<T>> {
        let Self { request, read, .. } = self;
        let read = move |response: &Response| {
            Ok(Answer {
                data: read(response)?,
                status: response.status,
                headers: response.headers.clone(),
            })
        };
        Call {
            request,
            read: Rc::new(read),
            uses_headers: true,
        }
    }

    pub fn timeout(mut self, milliseconds: u32) -> Self {
        self.request.timeout = milliseconds;
        self
    }

    pub fn header(mut self, name: impl Into<String>, value: impl Into<String>) -> Self {
        self.request.headers.push((name.into(), value.into()));
        self
    }

    pub fn file(mut self, field: impl Into<String>, file: impl Into<File>) -> Self {
        self.request.files.push(file.into().upload(field.into()));
        self
    }

    pub fn json(self, body: &impl Serialize) -> Self {
        let body = serde_json::to_string(body).expect("the body cannot be written in JSON");
        self.body(Body::Text(body), "application/json")
    }

    pub fn bytes(self, bytes: Bytes, kind: &str) -> Self {
        self.body(Body::Base64(BASE64_STANDARD.encode(bytes.0)), kind)
    }

    pub fn body_file(self, file: impl Into<File>) -> Self {
        let file = file.into();
        let kind = file.kind().to_string();
        self.body(Body::File(file.into()), &kind)
    }

    fn body(mut self, body: Body, kind: &str) -> Self {
        self.request.body = Some(body);
        self.header("Content-Type", kind)
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum Error {
    Offline,
    Timeout,
    Status(u16, String),
    Unreadable(String),
    Database(String),
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            Self::Offline => write!(f, "The server cannot be reached. Check your connection."),
            Self::Timeout => write!(f, "The server took too long to answer."),
            Self::Status(status, _) => write!(f, "The server answered with an error ({status})."),
            Self::Unreadable(_) => write!(f, "The answer of the server could not be read."),
            Self::Database(message) => write!(f, "{message}"),
        }
    }
}

fn read<T: Data>(response: &Response) -> Result<T, Error> {
    let mut raw = None::<T>;
    if let Some(raw) = (&mut raw as &mut dyn Any).downcast_mut::<Option<Bytes>>() {
        *raw = Some(Bytes(response.body.clone()));
    }
    let body: &[u8] = match response.body.as_slice() {
        b"" => b"null",
        body => body,
    };
    let data = raw.map_or_else(|| serde_json::from_slice(body), Ok);
    data.map_err(|error| Error::Unreadable(error.to_string()))
}

fn prepared(mut request: Request) -> Request {
    if let Some(change) = with(|memory| memory.before_request.clone()) {
        detached(|| change(&mut request));
    }
    request
}

fn launch(request: Request, done: impl FnOnce(Result<Response, Error>) + 'static) -> Id {
    let call = runtime::new_id();
    dispatch(Fetching {
        call,
        request,
        renewals: 0,
        is_last: with(|memory| memory.in_renewal),
        done: Box::new(done),
    });
    call
}

fn dispatch(mut fetching: Fetching) {
    let id = runtime::new_id();
    let request = prepared(fetching.request.clone());
    with(|memory| {
        fetching.renewals = memory.renewals;
        memory.fetches.insert(id, fetching);
    });
    batch(|| runtime::send(Op::Fetch(id, request)));
}

fn abort(call: Id) {
    let (fetching, _parked) = with(|memory| {
        let mut fetches = memory.fetches.iter();
        let id = fetches.find_map(|(id, fetching)| (fetching.call == call).then_some(*id));
        let fetching = id.and_then(|id| Some((id, memory.fetches.remove(&id)?)));
        let parked = memory.parked.as_mut().and_then(|parked| {
            let index = parked
                .iter()
                .position(|(fetching, _)| fetching.call == call)?;
            Some(parked.remove(index))
        });
        (fetching, parked)
    });
    if let Some((id, _)) = fetching {
        batch(|| runtime::send(Op::Abort(id)));
    }
}

pub async fn fetch<T: 'static>(call: Call<T>) -> Result<T, Error> {
    let Call { request, read, .. } = call;
    let response = answer(|done| {
        let call = launch(request, done);
        runtime::on_cleanup(move || abort(call));
    })
    .await;
    read(&response?)
}

pub fn fetched(id: Id, result: Result<Response, String>) {
    let Some(mut fetching) = with(|memory| memory.fetches.remove(&id)) else {
        return;
    };
    let is_refused = matches!(&result, Ok(response) if response.status == 401);
    let renew = with(|memory| memory.renew.clone());
    let Some(renew) = renew.filter(|_| is_refused && !fetching.is_last) else {
        return (fetching.done)(outcome(result));
    };
    fetching.is_last = true;
    if with(|memory| memory.renewals) > fetching.renewals {
        return dispatch(fetching);
    }
    let is_first = with(|memory| {
        let is_first = memory.parked.is_none();
        let parked = memory.parked.get_or_insert_default();
        parked.push((fetching, result));
        is_first
    });
    if is_first {
        detached(|| {
            runtime::spawn(async move {
                let mut renewal = None::<Renewal>;
                let is_renewed = poll_fn(move |context| {
                    with(|memory| memory.in_renewal = true);
                    let renewal = renewal.get_or_insert_with(|| renew());
                    let step = renewal.as_mut().poll(context);
                    with(|memory| memory.in_renewal = false);
                    step
                });
                resume(is_renewed.await);
            })
        });
    }
}

fn resume(is_renewed: bool) {
    let parked = with(|memory| {
        memory.renewals += u32::from(is_renewed);
        memory.parked.take()
    });
    for (fetching, refusal) in parked.into_iter().flatten() {
        match is_renewed {
            true => dispatch(fetching),
            false => (fetching.done)(outcome(refusal)),
        }
    }
}

fn outcome(result: Result<Response, String>) -> Result<Response, Error> {
    match result {
        Ok(response) if (200..300).contains(&response.status) => Ok(response),
        Ok(Response { status, body, .. }) => {
            let body = String::from_utf8_lossy(&body).into_owned();
            Err(Error::Status(status, body))
        }
        Err(error) if error == "timeout" => Err(Error::Timeout),
        Err(_) => Err(Error::Offline),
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
    read: State<Reader<T>>,
    uses_headers: bool,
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

pub fn query<T: Loaded>(call: Call<T>) -> Query<T> {
    let file = file(&prepared(call.request.clone()));
    let key = hash((type_name::<T>(), &file));
    open(key, || start(key, file, call))
}

pub fn follow<T: Loaded>(
    file: String,
    known: Option<T>,
    load: impl Fn(Retry, Box<dyn FnOnce(Result<T, Error>)>) + 'static,
) -> Query<T> {
    let key = hash((type_name::<T>(), &file));
    open(key, || {
        let shared = Shared::new(Rc::new(|_| Err(Error::Offline)), false);
        let (scope, turns) = (current_scope(), Rc::new(Cell::new(0)));
        let reload = Rc::new(move || {
            if turns.replace(turns.get().min(1) + 1) > 0 {
                return;
            }
            if shared.load.peek() != Load::Ready(()) {
                shared.load.set(Load::Loading);
            }
            let turns = turns.clone();
            let done = Box::new(move |result| {
                settle(shared, result);
                answer_waiting(key);
                if turns.replace(0) > 1 {
                    Retry(key).run();
                }
            });
            within(scope, || load(Retry(key), done));
        });
        if let Some(known) = known {
            settle(shared, Ok(known));
        }
        add(key, shared, reload.clone(), file, String::new());
        reload();
    })
}

fn open<T: Loaded>(key: u64, start: impl FnOnce()) -> Query<T> {
    if !with(|memory| memory.queries.contains_key(&key)) {
        detached(|| runtime::scoped(start));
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

impl<T: 'static> Shared<T> {
    fn new(read: Reader<T>, uses_headers: bool) -> Self {
        Self {
            load: state(Load::Loading),
            data: state(None),
            kept: state(false),
            read: state(read),
            uses_headers,
        }
    }
}

fn add<T: 'static>(
    key: u64,
    shared: Shared<T>,
    reload: Rc<dyn Fn()>,
    file: String,
    address: String,
) {
    let entry = Entry {
        shared: Rc::new(shared),
        reload,
        file,
        address,
        users: 0,
        scope: current_scope(),
        waiting: vec![],
    };
    with(|memory| memory.queries.insert(key, entry));
}

fn answer_waiting(key: u64) {
    let waiting = with(|memory| Some(take(&mut memory.queries.get_mut(&key)?.waiting)));
    waiting.into_iter().flatten().for_each(|done| done());
}

fn start<T: Loaded>(key: u64, file: String, call: Call<T>) {
    let Call {
        request,
        read,
        uses_headers,
    } = call;
    let shared = Shared::new(read, uses_headers);
    let address = address(&request.url);
    let name = file.clone();
    let running = Rc::new(Cell::new(None));
    let last = running.clone();
    runtime::on_cleanup(move || last.take().into_iter().for_each(abort));
    let reload = Rc::new(move || {
        running.take().into_iter().for_each(abort);
        if shared.load.peek() != Load::Ready(()) {
            shared.load.set(Load::Loading);
        }
        let name = name.clone();
        let call = launch(request.clone(), move |result| {
            receive(&name, shared, result);
            answer_waiting(key);
        });
        running.set(Some(call));
    });
    #[cfg(feature = "live")]
    let known = crate::live::answer(&file).map(|answer| (file.clone(), answer));
    add(key, shared, reload.clone(), file, address);
    #[cfg(feature = "live")]
    if let Some((file, answer)) = known {
        return receive(&file, shared, Ok(answer));
    }
    reload();
}

fn receive<T: Loaded>(file: &str, shared: Shared<T>, result: Result<Response, Error>) {
    let read = shared.read.peek();
    match result.and_then(|response| Ok((read(&response)?, response))) {
        Ok((data, response)) => {
            settle(shared, Ok(data));
            #[cfg(feature = "live")]
            crate::live::answered(file, &response);
            if shared.kept.peek() {
                keep_copy(file, response, shared.uses_headers);
            }
        }
        Err(error) => settle(shared, Err(error)),
    }
}

fn settle<T: Loaded>(shared: Shared<T>, result: Result<T, Error>) {
    match result {
        Ok(data) => {
            shared.data.set(Some(data));
            shared.load.set(Load::Ready(()));
        }
        Err(error) => {
            let refused = matches!(error, Error::Status(400..500, _) | Error::Database(_));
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
    #[derive(Serialize)]
    struct Key<'a> {
        method: &'a str,
        url: &'a str,
        headers: &'a [(String, String)],
        body: Option<Value>,
        files: &'a [Upload],
    }
    let body = request.body.as_ref().map(|body| match body {
        Body::Text(text) => json!(text),
        body => json!(body),
    });
    let key = Key {
        method: &request.method,
        url: &request.url,
        headers: &request.headers,
        body,
        files: &request.files,
    };
    let mut hasher = FnvHasher::default();
    hasher.write(encode(&key).as_bytes());
    format!("natif-copy-{:x}", hasher.finish())
}

const FULL_COPY: &str = "natif-full-copy:";

type FullCopy = (u16, Vec<(String, String)>, Result<String, Bytes>);

fn keep_copy(file: &str, response: Response, uses_headers: bool) {
    let Response {
        status,
        mut headers,
        body,
    } = response;
    let copy = match String::from_utf8(body) {
        Ok(text) if !uses_headers => text,
        body => {
            headers.retain(|(name, _)| uses_headers && !is_private(name));
            let body = body.map_err(|error| Bytes(error.into_bytes()));
            let copy: FullCopy = (status, headers, body);
            format!("{FULL_COPY}{}", encode(&copy))
        }
    };
    runtime::save(Store::Plain, file, Some(&copy));
    copies().update(|copies| {
        copies.retain(|copy| copy != file);
        copies.push(file.into());
        if copies.len() > MAX_COPIES {
            runtime::save(Store::Plain, &copies.remove(0), None);
        }
    });
}

fn is_private(header: &str) -> bool {
    let name = header.to_lowercase();
    name == "set-cookie" || name == "authorization" || name.contains("token")
}

fn read_copy(file: &str) -> Option<Response> {
    let copy = runtime::load(Store::Plain, file)?;
    let (status, headers, body) = match copy.strip_prefix(FULL_COPY) {
        Some(copy) => decode::<FullCopy>(copy).ok()?,
        None => (200, vec![], Ok(copy)),
    };
    Some(Response {
        status,
        headers,
        body: body.map_or_else(|bytes| bytes.0, String::into_bytes),
    })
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

impl<T: Loaded> Query<T> {
    pub fn keep_offline(self) -> Self {
        let Shared {
            load,
            data,
            kept,
            read,
            ..
        } = self.shared;
        kept.set(true);
        if load.peek() == Load::Loading
            && let Some(file) = with(|memory| Some(memory.queries.get(&self.key)?.file.clone()))
            && let Some(copy) = read_copy(&file)
            && let Ok(copy) = (read.peek())(&copy)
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
    running: State<Option<Id>>,
}

impl<T> Copy for Sender<T> {}
impl<T> Clone for Sender<T> {
    fn clone(&self) -> Self {
        *self
    }
}

pub fn send<T: Loaded>(call: impl Fn() -> Call<T> + 'static) -> Sender<T> {
    let plan = state(Plan {
        call: Rc::new(call),
        refreshes: vec![],
        then: Rc::new(|_| {}),
        failed: Rc::new(|_| {}),
    });
    let sender = Sender {
        plan,
        running: state(None),
    };
    sender.failed(move |error| {
        let message = error.to_string();
        let title = match error {
            Error::Unreadable(_) => return alert("Sent, with a problem", message),
            Error::Timeout => "No answer",
            _ => "Not sent",
        };
        let retry = move || sender.start();
        confirm(title, message, "Try again", Role::Normal, retry);
    })
}

impl<T: Loaded> Sender<T> {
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
        self.running.get().is_some()
    }

    pub fn cancel(self) {
        if self.running.is_alive()
            && let Some(call) = self.running.peek()
        {
            abort(call);
            self.running.set(None);
        }
    }

    pub fn start(self) {
        if !self.running.is_alive() || self.running.peek().is_some() {
            return;
        }
        let plan = self.plan.peek();
        let Call { request, read, .. } = (plan.call)();
        let call = launch(request, move |result| {
            let result = result.and_then(|response| read(&response));
            if !matches!(result, Err(Error::Offline | Error::Status(..))) {
                refresh(&plan.refreshes);
            }
            if self.running.is_alive() {
                self.running.set(None);
                match result {
                    Ok(data) => (plan.then)(data),
                    Err(error) => (plan.failed)(error),
                }
            }
        });
        self.running.set(Some(call));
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

pub fn shared<T: Copy + 'static>(name: &str, make: impl FnOnce() -> T) -> T {
    let name = (Store::Plain, name.to_string());
    let known = with(|memory| memory.stored.get(&name).cloned());
    if let Some(known) = known.and_then(|known| known.downcast_ref::<T>().copied()) {
        return known;
    }
    let made = detached(make);
    with(|memory| memory.stored.insert(name, Rc::new(made)));
    made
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
