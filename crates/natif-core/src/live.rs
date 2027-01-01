use std::any::{Any, TypeId, type_name};
use std::cell::RefCell;
use std::collections::{BTreeMap, HashMap};
use std::mem::take;
use std::rc::Rc;

use serde::{Serialize, de::DeserializeOwned};
use serde_json::{Value, from_str, from_value, json, to_value};

use crate::native::{Bytes, encode};
use crate::runtime::{self, State, current_scope, on_cleanup};
use crate::task::after;
use crate::{Id, Notification, Response, nav};

type Name = (String, Vec<usize>, usize);

#[derive(Default)]
struct Live {
    page: String,
    made: BTreeMap<Id, Id>,
    answers: HashMap<String, Response>,
    notified: HashMap<String, String>,
    repeated: HashMap<String, String>,
    kept: HashMap<Name, Rc<dyn Any>>,
    is_restoring: bool,
    same_types: bool,
}

thread_local! {
    static LIVE: RefCell<Live> = RefCell::default();
}

fn with<R>(f: impl FnOnce(&mut Live) -> R) -> R {
    LIVE.with_borrow_mut(f)
}

pub fn state<T: 'static>(value: T) -> State<T> {
    let scope = current_scope();
    let state = runtime::insert(kept::<T>(scope).unwrap_or_else(|| Rc::new(value)));
    with(|live| live.made.insert(state.id(), scope));
    on_cleanup(move || {
        with(|live| live.made.remove(&state.id()));
    });
    state
}

fn kept<T: 'static>(scope: Id) -> Option<Rc<dyn Any>> {
    with(|live| {
        if !live.is_restoring {
            return None;
        }
        let index = live.made.values().filter(|made| **made == scope).count();
        let (_, path) = runtime::path(scope);
        let value = live.kept.get(&(live.page.clone(), path, index))?;
        let is_own = live.same_types && !type_name::<T>().contains("{{");
        (value.is::<T>() && (is_own || is_basic(TypeId::of::<T>()))).then(|| value.clone())
    })
}

pub fn enter_page(path: &str) {
    with(|live| live.page = path.into());
}

pub fn answered(file: &str, response: &Response) {
    with(|live| live.answers.insert(file.into(), response.clone()));
}

pub fn answer(file: &str) -> Option<Response> {
    with(|live| {
        live.answers
            .get(file)
            .filter(|_| live.is_restoring)
            .cloned()
    })
}

pub fn was_notified(notification: &Notification) -> bool {
    let (id, content) = (notification.id.clone(), encode(notification));
    with(|live| {
        let is_repeated = live.repeated.remove(&id).as_ref() == Some(&content);
        live.notified.insert(id, content);
        is_repeated
    })
}

pub fn forget_notifications(id: Option<&str>) {
    with(|live| {
        for known in [&mut live.notified, &mut live.repeated] {
            known.retain(|known, _| id.is_some_and(|id| id != known));
        }
    });
}

pub fn set_same_types(same: bool) {
    with(|live| live.same_types = same);
}

pub fn keep() {
    let pages = nav::scopes();
    let mut counts = HashMap::<Id, usize>::new();
    let mut kept = HashMap::new();
    for (id, scope) in with(|live| take(&mut live.made)) {
        let index = counts.entry(scope).or_default();
        let (root, path) = runtime::path(scope);
        if let (Some(page), Some(value)) = (pages.get(&root), runtime::value(id)) {
            kept.insert((page.clone(), path, *index), value);
        }
        *index += 1;
    }
    with(|live| {
        live.page.clear();
        live.kept = kept;
        live.repeated = live.notified.clone();
        live.is_restoring = true;
    });
}

pub fn forget() {
    with(|live| {
        live.kept.clear();
        live.is_restoring = false;
    });
    after(START, || with(|live| live.repeated.clear()));
}

const START: u32 = 1000;

struct Basic {
    id: TypeId,
    write: fn(&dyn Any) -> Option<Value>,
    read: fn(Value) -> Option<Rc<dyn Any>>,
}

fn basic<T: Serialize + DeserializeOwned + 'static>() -> Basic {
    Basic {
        id: TypeId::of::<T>(),
        write: |value| to_value(value.downcast_ref::<T>()?).ok(),
        read: |value| Some(Rc::new(from_value::<T>(value).ok()?)),
    }
}

macro_rules! basics {
    ($($type:ty)*) => {
        fn basics() -> Vec<Basic> {
            vec![$(basic::<$type>(), basic::<Option<$type>>(), basic::<Vec<$type>>()),*]
        }
    };
}

basics!(String bool char f32 f64 i8 i16 i32 i64 i128 isize u8 u16 u32 u64 u128 usize);

fn is_basic(id: TypeId) -> bool {
    id == TypeId::of::<&'static str>() || basics().iter().any(|basic| basic.id == id)
}

type Written = (
    Vec<(Name, usize, Value)>,
    Vec<(String, u16, Headers, Bytes)>,
    HashMap<String, String>,
);
type Headers = Vec<(String, String)>;

pub fn write() -> String {
    keep();
    with(|live| {
        let basics = basics();
        let values = live.kept.iter().filter_map(|(name, value)| {
            let kind = basics
                .iter()
                .position(|basic| value.as_ref().type_id() == basic.id)?;
            Some((name, kind, (basics[kind].write)(&**value)?))
        });
        let answers = live.answers.iter().map(|(file, answer)| {
            let body = Bytes(answer.body.clone());
            (file, answer.status, &answer.headers, body)
        });
        json!((
            values.collect::<Vec<_>>(),
            answers.collect::<Vec<_>>(),
            &live.notified
        ))
        .to_string()
    })
}

pub fn read(text: &str) {
    let Ok((values, answers, notified)) = from_str::<Written>(text) else {
        return;
    };
    let basics = basics();
    let values = values
        .into_iter()
        .filter_map(|(name, kind, value)| Some((name, (basics.get(kind)?.read)(value)?)));
    let answers = answers.into_iter().map(|(file, status, headers, body)| {
        let body = body.0;
        (
            file,
            Response {
                status,
                headers,
                body,
            },
        )
    });
    with(|live| {
        live.kept = values.collect();
        live.answers = answers.collect();
        live.notified = notified.clone();
        live.repeated = notified;
        live.is_restoring = true;
    });
}
