use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;
use std::sync::{Arc, Mutex};

use serde::Serialize;
use serde_json::Value;

use crate::{Alert, Host, Id, Kind, Op, Prop, Request, Response, Span, Store, Tab, View};

#[derive(Default)]
struct Node {
    kind: Option<Kind>,
    parent: Id,
    text: String,
    placeholder: String,
    value: String,
    help: String,
    error: Option<String>,
    spans: Vec<Span>,
    refreshable: bool,
    refreshing: bool,
    enabled: bool,
    on: bool,
    tappable: bool,
    options: Vec<String>,
    children: Vec<Id>,
    keys: Vec<u64>,
    rows: HashMap<u64, Id>,
}

#[derive(Default)]
struct Model {
    nodes: HashMap<Id, Node>,
    tabs: Vec<Tab>,
    current: usize,
    stacks: Vec<Vec<Id>>,
    panel: Option<Id>,
    focused: Option<Id>,
    wanted: Option<Option<Id>>,
    alerts: Vec<Alert>,
    fetches: Vec<(Id, Request)>,
    asked: Vec<Id>,
    calls: Vec<(Id, String, String)>,
    listeners: Vec<(Id, String)>,
    woken: Arc<Mutex<Vec<Id>>>,
    time: u64,
    due: Vec<(u64, Id, String)>,
    disk: HashMap<(Store, String), String>,
}

struct TestHost(Rc<RefCell<Model>>);

impl Host for TestHost {
    fn apply(&self, ops: Vec<Op>) {
        let model = &mut *self.0.borrow_mut();
        ops.into_iter().for_each(|op| model.apply(op));
    }

    fn load(&self, store: Store, key: &str) -> Option<String> {
        self.0.borrow().disk.get(&(store, key.into())).cloned()
    }

    fn save(&self, store: Store, key: &str, value: Option<&str>) {
        let disk = &mut self.0.borrow_mut().disk;
        let key = (store, key.to_string());
        match value {
            Some(value) => disk.insert(key, value.into()),
            None => disk.remove(&key),
        };
    }

    fn waker(&self) -> Arc<dyn Fn(Id) + Send + Sync> {
        let woken = self.0.borrow().woken.clone();
        Arc::new(move |id| woken.lock().unwrap().push(id))
    }
}

impl Model {
    fn apply(&mut self, op: Op) {
        match op {
            Op::Theme(_) => {}
            Op::Create(id, kind) => {
                let node = Node {
                    kind: Some(kind),
                    enabled: true,
                    tappable: matches!(kind, Kind::Button | Kind::Action | Kind::Toggle),
                    ..Default::default()
                };
                self.nodes.insert(id, node);
            }
            Op::Set(id, prop) => {
                if let Some(node) = self.nodes.get_mut(&id) {
                    match prop {
                        Prop::Text(text) | Prop::Label(text) => node.text = text,
                        Prop::Spans(spans) => {
                            node.text = spans.iter().map(|span| span.text.as_str()).collect();
                            node.spans = spans;
                        }
                        Prop::Help(help) => node.help = help,
                        Prop::Error(error) => node.error = error,
                        Prop::Refreshable(refreshable) => node.refreshable = refreshable,
                        Prop::Refreshing(refreshing) => node.refreshing = refreshing,
                        Prop::Placeholder(text) => node.placeholder = text,
                        Prop::Search(text) => node.placeholder = text.unwrap_or_default(),
                        Prop::Native(name) => node.placeholder = name,
                        Prop::Value(value) => node.value = value,
                        Prop::Number(number) => node.value = number.to_string(),
                        Prop::Options(options) => node.options = options,
                        Prop::Choice(choice) => {
                            let label = choice.map(|index| node.options[index].clone());
                            node.value = label.unwrap_or_default();
                        }
                        Prop::Enabled(enabled) => node.enabled = enabled,
                        Prop::On(on) => node.on = on,
                        Prop::Tappable(tappable) => node.tappable = tappable,
                        _ => {}
                    }
                }
            }
            Op::Insert {
                parent,
                child,
                index,
            } => {
                self.node(child).parent = parent;
                self.node(parent).children.insert(index, child);
            }
            Op::Remove(id) => self.remove(id),
            Op::Rows(id, keys) => self.node(id).keys = keys,
            Op::Tabs(tabs) => {
                self.stacks = tabs.iter().map(|tab| vec![tab.screen]).collect();
                self.tabs = tabs;
            }
            Op::Select(tab) => self.current = tab,
            Op::Push { screen, .. } => self.stacks[self.current].push(screen),
            Op::Replace { screen, .. } => {
                self.stacks[self.current].pop();
                self.stacks[self.current].push(screen);
            }
            Op::Pop => drop(self.stacks[self.current].pop()),
            Op::Panel(screen) => self.panel = Some(screen),
            Op::ClosePanel => self.panel = None,
            Op::Alert(alert) => self.alerts.push(alert),
            Op::Fetch(id, request) => self.fetches.push((id, request)),
            Op::Ask(id, _) | Op::Photo(id, _) | Op::Locate(id) | Op::Link(id, _) => {
                self.asked.push(id)
            }
            Op::Wait(id, milliseconds) => {
                let time = self.time + u64::from(milliseconds);
                self.due.push((time, id, String::new()));
            }
            Op::Work(id, work) => self.due.push((self.time, id, work.run())),
            Op::Call(id, name, input) => self.calls.push((id, name, input)),
            Op::Focus(field) => self.wanted = Some(field),
            Op::Listen(id, name, _) => self.listeners.push((id, name)),
            Op::Unlisten(id) => self.listeners.retain(|(listener, _)| *listener != id),
        }
    }

    fn node(&mut self, id: Id) -> &mut Node {
        self.nodes.get_mut(&id).expect("this node does not exist")
    }

    fn remove(&mut self, id: Id) {
        let node = self
            .nodes
            .remove(&id)
            .expect("this node was already removed");
        self.focused = self.focused.filter(|focused| *focused != id);
        if let Some(parent) = self.nodes.get_mut(&node.parent) {
            parent.children.retain(|child| *child != id);
        }
        let rows = node.rows.into_values();
        for child in node.children.into_iter().chain(rows) {
            if self.nodes.contains_key(&child) {
                self.remove(child);
            }
        }
    }
}

fn written(value: Result<Value, &str>) -> Result<String, String> {
    value.map(|value| value.to_string()).map_err(String::from)
}

pub struct App<V: View> {
    model: Rc<RefCell<Model>>,
    app: fn() -> V,
}

impl<V: View> App<V> {
    pub fn launch(app: fn() -> V) -> Self {
        let model = Rc::default();
        Self { model, app }.update(app)
    }

    pub fn relaunch(&self) {
        self.update(self.app);
    }

    pub fn update<W: View>(&self, app: fn() -> W) -> App<W> {
        let disk = std::mem::take(&mut self.model.borrow_mut().disk);
        self.model.replace(Model {
            disk,
            ..Default::default()
        });
        crate::start(TestHost(self.model.clone()), app);
        let model = self.model.clone();
        App { model, app }
    }

    pub fn wait(&self, milliseconds: u32) {
        let end = self.model.borrow().time + u64::from(milliseconds);
        loop {
            let woken = std::mem::take(&mut *self.model.borrow().woken.lock().unwrap());
            if !woken.is_empty() {
                woken.into_iter().for_each(crate::woken);
                continue;
            }
            let wanted = self.model.borrow_mut().wanted.take();
            if let Some(field) = wanted {
                self.move_focus(field);
                continue;
            }
            let mut model = self.model.borrow_mut();
            let due = model.due.iter().enumerate();
            let next = due.min_by_key(|(_, due)| due.0).map(|(index, _)| index);
            let Some(index) = next.filter(|index| model.due[*index].0 <= end) else {
                model.time = end;
                return;
            };
            let (time, id, reply) = model.due.remove(index);
            model.time = time;
            drop(model);
            crate::replied(id, Ok(reply));
        }
    }

    fn move_focus(&self, field: Option<Id>) {
        let mut model = self.model.borrow_mut();
        if field == model.focused || field.is_some_and(|id| !model.nodes.contains_key(&id)) {
            return;
        }
        let left = std::mem::replace(&mut model.focused, field);
        drop(model);
        left.into_iter().for_each(|id| crate::focused(id, false));
        field.into_iter().for_each(|id| crate::focused(id, true));
    }

    #[track_caller]
    pub fn focus(&self, placeholder: &str) {
        let field = self.find(placeholder, |node| node.kind == Some(Kind::Field));
        self.move_focus(Some(field));
    }

    pub fn blur(&self) {
        self.wait(0);
        self.move_focus(None);
    }

    #[track_caller]
    pub fn expect_focus(&self, placeholder: &str) {
        let field = self.find(placeholder, |node| node.kind == Some(Kind::Field));
        let focused = self.model.borrow().focused;
        assert_eq!(
            focused,
            Some(field),
            "{placeholder:?} does not have the focus"
        );
    }

    #[track_caller]
    pub fn pull(&self) {
        let screen = self.screen();
        let can_refresh = self.model.borrow().nodes[&screen].refreshable;
        assert!(can_refresh, "this page cannot be refreshed");
        crate::pulled(screen);
    }

    pub fn is_refreshing(&self) -> bool {
        let screen = self.screen();
        self.model.borrow().nodes[&screen].refreshing
    }

    fn screen(&self) -> Id {
        self.wait(0);
        let model = self.model.borrow();
        let page = model.stacks[model.current].last().copied();
        model.panel.or(page).unwrap_or_default()
    }

    fn shown(&self) -> Vec<Id> {
        self.walk(self.screen())
    }

    fn walk(&self, id: Id) -> Vec<Id> {
        let keys = self.model.borrow_mut().node(id).keys.clone();
        for (index, key) in keys.iter().enumerate() {
            if !self.model.borrow_mut().node(id).rows.contains_key(key) {
                let row = crate::row(id, index);
                self.model.borrow_mut().node(id).rows.insert(*key, row);
            }
        }
        let mut children = self.model.borrow_mut().node(id).children.clone();
        children.extend(
            keys.iter()
                .map(|key| self.model.borrow().nodes[&id].rows[key]),
        );
        let below = children.into_iter().flat_map(|child| self.walk(child));
        std::iter::once(id).chain(below).collect()
    }

    pub fn texts(&self) -> Vec<String> {
        let shown = self.shown();
        let model = self.model.borrow();
        let alert = model.alerts.last().into_iter();
        let alert = alert.flat_map(|alert| [alert.title.clone(), alert.message.clone()]);
        let nodes = shown.iter().map(|id| &model.nodes[id]);
        nodes
            .flat_map(|node| {
                let message = node.error.as_ref().unwrap_or(&node.help);
                [&node.text, &node.placeholder, &node.value, message]
            })
            .cloned()
            .chain(alert)
            .filter(|text| !text.is_empty())
            .collect()
    }

    #[track_caller]
    pub fn expect(&self, text: &str) {
        let texts = self.texts();
        assert!(
            texts.iter().any(|t| t == text),
            "{text:?} is not in {texts:?}"
        );
    }

    #[track_caller]
    pub fn expect_none(&self, text: &str) {
        let texts = self.texts();
        assert!(!texts.iter().any(|t| t == text), "{text:?} is in {texts:?}");
    }

    #[track_caller]
    fn find(&self, text: &str, accepts: impl Fn(&Node) -> bool) -> Id {
        let shown = self.shown();
        let model = self.model.borrow();
        let has_text = |id: &&Id| {
            let node = &model.nodes[*id];
            node.enabled && accepts(node) && (node.text == text || node.placeholder == text)
        };
        let found = shown.iter().find(has_text).copied();
        drop(model);
        found.unwrap_or_else(|| panic!("{text:?} is not in {:?}", self.texts()))
    }

    #[track_caller]
    pub fn tap(&self, text: &str) {
        self.wait(0);
        let alert = self.model.borrow_mut().alerts.pop();
        if let Some(alert) = alert {
            let button = alert.buttons.iter().position(|button| button.title == text);
            let button = button.unwrap_or_else(|| panic!("{text:?} is not in {alert:?}"));
            return crate::answered(alert.id, button);
        }
        let shown = self.shown();
        let model = self.model.borrow();
        let span = shown.iter().find_map(|id| {
            let mut spans = model.nodes[id].spans.iter();
            Some((
                *id,
                spans.position(|span| span.tappable && span.text == text)?,
            ))
        });
        drop(model);
        if let Some((id, span)) = span {
            return crate::chosen(id, span);
        }
        let mut id = self.find(text, |node| node.kind != Some(Kind::Screen));
        while let Some(node) = self.model.borrow().nodes.get(&id)
            && !node.tappable
        {
            id = node.parent;
        }
        let switched = match self.model.borrow().nodes.get(&id) {
            Some(node) if node.kind == Some(Kind::Toggle) => Some(!node.on),
            _ => None,
        };
        match switched {
            Some(on) => crate::toggled(id, on),
            None => crate::tap(id),
        }
    }

    #[track_caller]
    pub fn type_in(&self, placeholder: &str, text: &str) {
        let id = self.find(placeholder, |node| {
            matches!(
                node.kind,
                Some(Kind::Field | Kind::Screen | Kind::Date | Kind::Native)
            )
        });
        crate::input(id, text.into());
    }

    #[track_caller]
    pub fn choose(&self, label: &str, option: &str) {
        let id = self.find(label, |node| node.kind == Some(Kind::Select));
        let options = self.model.borrow().nodes[&id].options.clone();
        let index = options.iter().position(|text| text == option);
        let index = index.unwrap_or_else(|| panic!("{option:?} is not in {options:?}"));
        crate::chosen(id, index);
    }

    #[track_caller]
    pub fn slide(&self, label: &str, value: f64) {
        let id = self.find(label, |node| node.kind == Some(Kind::Slider));
        crate::slid(id, value);
    }

    #[track_caller]
    pub fn reply(&self, reply: Result<&str, &str>) {
        self.wait(0);
        let mut model = self.model.borrow_mut();
        assert!(!model.asked.is_empty(), "the app asked for nothing");
        let id = model.asked.remove(0);
        drop(model);
        crate::replied(id, reply.map(String::from).map_err(String::from));
    }

    #[track_caller]
    pub fn answer_native(&self, name: &str, answer: Result<Value, &str>) -> Value {
        self.wait(0);
        let mut model = self.model.borrow_mut();
        let index = model.calls.iter().position(|(_, called, _)| called == name);
        let index = index.unwrap_or_else(|| panic!("no call to {name:?} in {:?}", model.calls));
        let (id, _, input) = model.calls.remove(index);
        drop(model);
        crate::replied(id, written(answer));
        serde_json::from_str(&input).unwrap()
    }

    #[track_caller]
    pub fn send_native(&self, name: &str, event: Result<Value, &str>) {
        self.wait(0);
        let mut listeners = self.model.borrow().listeners.clone();
        listeners.retain(|(_, source)| source == name);
        assert!(!listeners.is_empty(), "nothing listens to {name:?}");
        for (id, _) in listeners {
            crate::happened(id, written(event.clone()));
        }
    }

    pub fn select(&self, tab: &str) {
        let mut model = self.model.borrow_mut();
        let index = model.tabs.iter().position(|section| section.title == tab);
        let index = index.unwrap_or_else(|| panic!("there is no section {tab:?}"));
        model.current = index;
        drop(model);
        crate::selected(index);
    }

    pub fn back(&self) {
        let mut model = self.model.borrow_mut();
        if model.panel.take().is_some() {
            drop(model);
            return crate::panel_closed();
        }
        let current = model.current;
        assert!(
            model.stacks[current].len() > 1,
            "this page is the first one"
        );
        model.stacks[current].pop();
        drop(model);
        crate::popped();
    }

    #[track_caller]
    fn take_request(&self, url: &str) -> (Id, Request) {
        self.wait(0);
        let fetches = &mut self.model.borrow_mut().fetches;
        match fetches
            .iter()
            .position(|(_, request)| request.url.contains(url))
        {
            Some(index) => fetches.remove(index),
            None => panic!("no request to {url:?} in {fetches:?}"),
        }
    }

    #[track_caller]
    pub fn answer(&self, url: &str, status: u16, body: impl Serialize) -> Request {
        let (id, request) = self.take_request(url);
        let body = serde_json::to_string(&body).expect("the body cannot be written in JSON");
        crate::fetched(id, Ok(Response { status, body }));
        request
    }

    #[track_caller]
    pub fn disconnect(&self, url: &str) {
        let (id, _) = self.take_request(url);
        crate::fetched(id, Err("no network".into()));
    }
}
