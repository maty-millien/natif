pub use crate::{Body, ScrollTo, Upload, When};

use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::mem::{replace, take};
use std::rc::Rc;
use std::sync::{Arc, Mutex};

use base64::{Engine, prelude::BASE64_STANDARD};
use serde::Serialize;
use serde_json::Value;

use crate::{
    Alert, Clip, Device, DeviceKind, Disk, Format, Group, Host, Id, Kind, Locale, MenuItem, Mode,
    Network, Notification, Op, Orientation, Prop, Request, Response, Span, Store, Swipe, System,
    Tab, Toast, View, Window,
};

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
    double_tappable: bool,
    long_pressable: bool,
    test_id: String,
    badge: Option<String>,
    is_guarded: bool,
    items: Vec<MenuItem>,
    groups: Vec<Group>,
    swipes: Vec<Swipe>,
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
    is_locked: bool,
    badges: HashMap<usize, Option<String>>,
    toast: Option<(u64, Toast)>,
    focused: Option<Id>,
    wanted: Option<Option<Id>>,
    alerts: Vec<Alert>,
    fetches: Vec<(Id, Request)>,
    asked: Vec<Id>,
    calls: Vec<(Id, String, String)>,
    listeners: Vec<(Id, String)>,
    woken: Arc<Mutex<Vec<Id>>>,
    time: u64,
    due: Vec<(u64, Id, Result<String, String>)>,
    disk: HashMap<(Store, String), String>,
    files: BTreeMap<String, Vec<u8>>,
    copied: Option<Clip>,
    notifications: Vec<Notification>,
    scrolled: Option<ScrollTo>,
    orientation: Orientation,
    mode: Mode,
    system_is_dark: bool,
    is_dark: bool,
}

struct TestHost(Rc<RefCell<Model>>, Device);

pub fn device() -> Device {
    Device {
        system: System::Ios,
        system_version: "26.0".into(),
        kind: DeviceKind::Phone,
        model: "Test".into(),
        memory: None,
        id: "test".into(),
        app_version: "1.0.0".into(),
        app_build: "1".into(),
    }
}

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

    fn device(&self) -> Device {
        self.1.clone()
    }

    fn now(&self) -> u64 {
        self.0.borrow().time
    }

    fn locale(&self) -> Locale {
        Locale {
            language: "en-US".into(),
            region: "US".into(),
            wanted: vec!["en-US".into()],
        }
    }

    fn format(&self, language: &str, value: Format) -> String {
        let decimals = |value: f64, count: usize| format!("{value:.count$}");
        match value {
            Format::Number {
                value,
                decimals: None,
            } => value.to_string(),
            Format::Number {
                value,
                decimals: Some(count),
            } => decimals(value, count.into()),
            Format::Percent(share) => format!("{}%", share * 100.0),
            Format::Money { value, currency } => format!("{} {currency}", decimals(value, 2)),
            Format::Date { value, .. } | Format::DateTime { value, .. } | Format::Time(value) => {
                value
            }
            Format::Ago(seconds) => format!("{seconds} seconds ago"),
            Format::Plural(count) => plural_form(language, count).into(),
        }
    }

    fn waker(&self) -> Arc<dyn Fn(Id) + Send + Sync> {
        let woken = self.0.borrow().woken.clone();
        Arc::new(move |id| woken.lock().unwrap().push(id))
    }
}

fn plural_form(language: &str, count: f64) -> &'static str {
    match (language, count) {
        ("ja" | "zh", _) => "other",
        ("ar", 0.0) => "zero",
        ("ar", 2.0) => "two",
        ("ar", 3.0..=10.0) => "few",
        ("ar", 11.0..=99.0) => "many",
        ("fr" | "pt", 0.0..2.0) | (_, 1.0) => "one",
        _ => "other",
    }
}

impl Model {
    fn apply(&mut self, op: Op) {
        match op {
            Op::Theme(_) | Op::Words(_) | Op::Language(_) => {}
            Op::Mode(mode) => self.mode = mode,
            Op::Orientation(orientation) => self.orientation = orientation,
            Op::Channels(_) => {}
            Op::Notify(id, notification) => {
                self.cancel(Some(&notification.id));
                self.notifications.push(notification);
                self.asked.push(id);
            }
            Op::CancelNotification(id) => self.cancel(id.as_deref()),
            Op::Scroll(_, place) => self.scrolled = Some(place),
            Op::Create(id, kind) => {
                let node = Node {
                    kind: Some(kind),
                    enabled: true,
                    tappable: matches!(
                        kind,
                        Kind::Button | Kind::Action | Kind::Toggle | Kind::Checkbox
                    ),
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
                        Prop::DoubleTappable(tappable) => node.double_tappable = tappable,
                        Prop::LongPressable(pressable) => node.long_pressable = pressable,
                        Prop::TestId(id) => node.test_id = id,
                        Prop::Badge(badge) => node.badge = badge,
                        Prop::Guarded(guarded) => node.is_guarded = guarded,
                        Prop::Items(items) => node.items = items,
                        Prop::Groups(groups) => node.groups = groups,
                        Prop::Swipes(swipes) => node.swipes = swipes,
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
            Op::Panel(screen, shape) => {
                self.panel = Some(screen);
                self.is_locked = shape.locked;
            }
            Op::ClosePanel => self.panel = None,
            Op::Alert(alert) | Op::Sheet(alert) => self.alerts.push(alert),
            Op::Toast(toast) => {
                let seconds = if toast.button.is_some() { 8 } else { 4 };
                self.toast = Some((self.time + seconds * 1000, toast));
            }
            Op::Title(tab, title) => self.tabs[tab].title = title,
            Op::Badge(tab, badge) => drop(self.badges.insert(tab, badge)),
            Op::Fetch(id, request) => self.fetches.push((id, request)),
            Op::Abort(id) => self.fetches.retain(|(fetch, _)| *fetch != id),
            Op::Ask(id, _)
            | Op::Check(id, _)
            | Op::Photo(id, _)
            | Op::Locate(id)
            | Op::Link(id, _)
            | Op::Settings(id)
            | Op::Pick(id, _)
            | Op::Share(id, _)
            | Op::PushToken(id)
            | Op::Paste(id) => self.asked.push(id),
            Op::Copy(id, clip) => {
                self.copied = Some(clip);
                self.due.push((self.time, id, Ok(String::new())));
            }
            Op::Disk(id, action) => {
                let reply = self.work_on_files(action);
                self.due.push((self.time, id, reply));
            }
            Op::Wait(id, milliseconds) => {
                let time = self.time + u64::from(milliseconds);
                self.due.push((time, id, Ok(String::new())));
            }
            Op::Work(id, work) => self.due.push((self.time, id, Ok(work.run()))),
            Op::Call(id, name, input) => self.calls.push((id, name, input)),
            Op::Focus(field) => self.wanted = Some(field),
            Op::Listen(id, name, _) => self.listeners.push((id, name)),
            Op::Unlisten(id) => self.listeners.retain(|(listener, _)| *listener != id),
        }
    }

    fn node(&mut self, id: Id) -> &mut Node {
        self.nodes.get_mut(&id).expect("this node does not exist")
    }

    fn cancel(&mut self, id: Option<&str>) {
        let notifications = &mut self.notifications;
        notifications.retain(|notification| id.is_some_and(|id| notification.id != id));
    }

    fn work_on_files(&mut self, action: Disk) -> Result<String, String> {
        match action {
            Disk::Read(path) => {
                let bytes = self.files.get(&path).ok_or("missing")?;
                return Ok(BASE64_STANDARD.encode(bytes));
            }
            Disk::List(folder) => {
                let inside = format!("{folder}/");
                let start = if folder.is_empty() { "" } else { &inside };
                let paths = self.files.keys();
                let paths = paths.filter_map(|path| path.strip_prefix(start));
                let names: BTreeSet<_> = paths
                    .filter_map(|path| path.split_inclusive('/').next())
                    .collect();
                if names.is_empty() && !folder.is_empty() {
                    return Err("missing".into());
                }
                return Ok(crate::native::encode(&names));
            }
            Disk::Write { path, base64 } => {
                let bytes = BASE64_STANDARD.decode(base64);
                let bytes = bytes.map_err(|error| error.to_string())?;
                self.files.insert(path, bytes);
            }
            Disk::Import { address, path } => {
                let bytes = match address.strip_prefix("app:") {
                    Some(source) => self.files.get(source).ok_or("missing")?.clone(),
                    None => address.into_bytes(),
                };
                self.files.insert(path, bytes);
            }
            Disk::Move { from, to } => {
                for (end, bytes) in self.take_files(&from)? {
                    self.files.insert(format!("{to}{end}"), bytes);
                }
            }
            Disk::Delete(path) => drop(self.take_files(&path)?),
        }
        Ok(String::new())
    }

    fn take_files(&mut self, path: &str) -> Result<Vec<(String, Vec<u8>)>, String> {
        let end = |file: &str| {
            let end = file.strip_prefix(path)?;
            (end.is_empty() || end.starts_with('/')).then(|| end.to_string())
        };
        let taken = self.files.extract_if(.., |file, _| end(file).is_some());
        let taken: Vec<_> = taken
            .filter_map(|(file, bytes)| Some((end(&file)?, bytes)))
            .collect();
        match taken.is_empty() {
            true => Err("missing".into()),
            false => Ok(taken),
        }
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

impl Node {
    fn visible_options(&self) -> impl Iterator<Item = &String> {
        let is_list = matches!(self.kind, Some(Kind::Radio | Kind::Segments));
        self.options.iter().filter(move |_| is_list)
    }
}

fn list_items(items: &[MenuItem], options: &mut Vec<(usize, String)>) {
    for item in items.iter().filter(|item| item.enabled) {
        options.push((item.index, item.title.clone()));
        list_items(&item.items, options);
    }
}

fn written(value: Result<Value, &str>) -> Result<String, String> {
    value.map(|value| value.to_string()).map_err(String::from)
}

pub struct App<V: View> {
    model: Rc<RefCell<Model>>,
    app: fn() -> V,
    device: Device,
}

impl<V: View> App<V> {
    pub fn launch(app: fn() -> V) -> Self {
        Self::launch_on(device(), app)
    }

    pub fn launch_on(device: Device, app: fn() -> V) -> Self {
        #[cfg(not(any(target_os = "ios", target_os = "android", target_arch = "wasm32")))]
        crate::sqlite::forget_all();
        let model = Rc::default();
        Self { model, app, device }.update(app)
    }

    pub fn relaunch(&self) {
        self.update(self.app);
    }

    pub fn update<W: View>(&self, app: fn() -> W) -> App<W> {
        let Model { disk, files, .. } = self.model.take();
        self.model.replace(Model {
            disk,
            files,
            ..Default::default()
        });
        crate::start(TestHost(self.model.clone(), self.device.clone()), app);
        let model = self.model.clone();
        App {
            model,
            app,
            device: self.device.clone(),
        }
    }

    pub fn wait(&self, milliseconds: u32) {
        let end = self.model.borrow().time + u64::from(milliseconds);
        loop {
            let woken = take(&mut *self.model.borrow().woken.lock().unwrap());
            if !woken.is_empty() {
                woken.into_iter().for_each(crate::woken);
                continue;
            }
            let mut model = self.model.borrow_mut();
            let is_dark = match model.mode {
                Mode::System => model.system_is_dark,
                mode => mode == Mode::Dark,
            };
            if replace(&mut model.is_dark, is_dark) != is_dark {
                drop(model);
                crate::dark(is_dark);
                continue;
            }
            let wanted = model.wanted.take();
            drop(model);
            if let Some(field) = wanted {
                self.move_focus(field);
                continue;
            }
            let mut model = self.model.borrow_mut();
            let due = model.due.iter().enumerate();
            let next = due.min_by_key(|(_, due)| due.0).map(|(index, _)| index);
            let Some(index) = next.filter(|index| model.due[*index].0 <= end) else {
                model.time = end;
                let gone = model.toast.take_if(|(until, _)| *until <= end);
                drop(model);
                if let Some((_, toast)) = gone {
                    crate::answered(toast.id, 1);
                }
                return;
            };
            let (time, id, reply) = model.due.remove(index);
            model.time = time;
            drop(model);
            crate::replied(id, reply);
        }
    }

    fn move_focus(&self, field: Option<Id>) {
        let mut model = self.model.borrow_mut();
        if field == model.focused || field.is_some_and(|id| !model.nodes.contains_key(&id)) {
            return;
        }
        let left = replace(&mut model.focused, field);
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
        assert!(
            can_refresh,
            "this page cannot be refreshed: add .refreshes(query) to its screen"
        );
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
        let toast = model.toast.iter();
        let toast = toast.flat_map(|(_, toast)| [Some(toast.text.clone()), toast.button.clone()]);
        let nodes = shown.iter().map(|id| &model.nodes[id]);
        nodes
            .flat_map(|node| {
                let message = node.error.as_ref().unwrap_or(&node.help);
                let texts = [&node.text, &node.placeholder, &node.value, message];
                let titles = node.groups.iter().map(|group| &group.title);
                let options = node.visible_options();
                texts.into_iter().chain(options).chain(titles)
            })
            .cloned()
            .chain(alert)
            .chain(toast.flatten())
            .filter(|text| !text.is_empty())
            .collect()
    }

    #[track_caller]
    pub fn expect(&self, text: &str) {
        let texts = self.texts();
        assert!(
            self.has(text),
            "{text:?} is not on the page, which shows {texts:?}"
        );
    }

    #[track_caller]
    pub fn expect_none(&self, text: &str) {
        let texts = self.texts();
        assert!(
            !self.has(text),
            "{text:?} is still on the page, which shows {texts:?}"
        );
    }

    fn has(&self, text: &str) -> bool {
        let shown = self.shown();
        let model = self.model.borrow();
        let has_id = shown.iter().any(|id| model.nodes[id].test_id == text);
        drop(model);
        has_id || self.texts().iter().any(|shown| shown == text)
    }

    #[track_caller]
    fn find(&self, text: &str, accepts: impl Fn(&Node) -> bool) -> Id {
        let shown = self.shown();
        let model = self.model.borrow();
        let nodes = shown.iter().map(|id| (*id, &model.nodes[id]));
        let mut nodes = nodes.filter(|(_, node)| node.enabled && accepts(node));
        let named = nodes.clone().find(|(_, node)| node.test_id == text);
        let with_text = nodes.find(|(_, node)| node.text == text || node.placeholder == text);
        let found = with_text.or(named).map(|(id, _)| id);
        drop(model);
        found.unwrap_or_else(|| {
            panic!(
                "{text:?} is not on the page, or cannot be used this way. The page shows {:?}",
                self.texts()
            )
        })
    }

    #[track_caller]
    pub fn tap(&self, text: &str) {
        self.wait(0);
        let alert = self.model.borrow_mut().alerts.pop();
        if let Some(alert) = alert {
            let button = alert.buttons.iter().position(|button| button.title == text);
            let button = button.unwrap_or_else(|| {
                panic!("a message is open, and has no button {text:?}: {alert:?}")
            });
            return crate::answered(alert.id, button);
        }
        let shown = self.shown();
        let mut model = self.model.borrow_mut();
        let is_button = |(_, toast): &mut (u64, Toast)| toast.button.as_deref() == Some(text);
        if let Some((_, toast)) = model.toast.take_if(is_button) {
            drop(model);
            return crate::answered(toast.id, 0);
        }
        let option = shown.iter().find_map(|id| {
            let node = &model.nodes[id];
            let mut options = node.visible_options().filter(|_| node.enabled);
            Some((*id, options.position(|option| option == text)?))
        });
        let span = shown.iter().find_map(|id| {
            let mut spans = model.nodes[id].spans.iter();
            Some((
                *id,
                spans.position(|span| span.tappable && span.text == text)?,
            ))
        });
        drop(model);
        if let Some((id, index)) = span.or(option) {
            return crate::chosen(id, index);
        }
        let id = self.target(text, |node| node.tappable);
        let switched = match self.model.borrow().nodes.get(&id) {
            Some(node) if matches!(node.kind, Some(Kind::Toggle | Kind::Checkbox)) => {
                Some(!node.on)
            }
            _ => None,
        };
        match switched {
            Some(on) => crate::toggled(id, on),
            None => crate::tap(id),
        }
    }

    #[track_caller]
    fn target(&self, text: &str, accepts: fn(&Node) -> bool) -> Id {
        let mut id = self.find(text, |node| node.kind != Some(Kind::Screen));
        while let Some(node) = self.model.borrow().nodes.get(&id)
            && !accepts(node)
        {
            id = node.parent;
        }
        id
    }

    #[track_caller]
    pub fn double_tap(&self, text: &str) {
        crate::double_tapped(self.target(text, |node| node.double_tappable));
    }

    #[track_caller]
    pub fn long_press(&self, text: &str) {
        crate::long_pressed(self.target(text, |node| node.long_pressable));
    }

    #[track_caller]
    pub fn swipe(&self, text: &str, action: &str) {
        let row = self.target(text, |node| !node.swipes.is_empty());
        let model = self.model.borrow();
        let swipes = model.nodes.get(&row).map_or(&[][..], |node| &node.swipes);
        let index = swipes.iter().position(|swipe| swipe.title == action);
        let index = index.unwrap_or_else(|| panic!("{action:?} is not in {swipes:?}"));
        drop(model);
        crate::swiped(row, index);
    }

    pub fn scrolled(&self) -> Option<ScrollTo> {
        self.wait(0);
        self.model.borrow().scrolled
    }

    pub fn orientation(&self) -> Orientation {
        self.model.borrow().orientation
    }

    pub fn notifications(&self) -> Vec<Notification> {
        self.wait(0);
        self.model.borrow().notifications.clone()
    }

    pub fn set_window(&self, window: Window) {
        crate::resized(window);
    }

    pub fn set_languages(&self, languages: &[&str]) {
        let wanted: Vec<String> = languages
            .iter()
            .map(|language| language.to_string())
            .collect();
        let first = wanted.first().cloned().unwrap_or_default();
        let region = first.split_once('-').map_or("", |(_, region)| region);
        crate::located(Locale {
            region: region.into(),
            language: first.clone(),
            wanted,
        });
    }

    pub fn set_dark(&self, dark: bool) {
        self.model.borrow_mut().system_is_dark = dark;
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
        let id = self.find(label, |node| {
            !node.options.is_empty() || !node.items.is_empty()
        });
        let mut options = vec![];
        let model = self.model.borrow();
        let node = &model.nodes[&id];
        options.extend(node.options.iter().cloned().enumerate());
        list_items(&node.items, &mut options);
        drop(model);
        let index = options.iter().find(|(_, text)| text == option);
        let index = index.map(|(index, _)| *index);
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
        assert!(
            !model.asked.is_empty(),
            "the app waits for no answer: tap what asks for it first"
        );
        let id = model.asked.remove(0);
        drop(model);
        crate::replied(id, reply.map(String::from).map_err(String::from));
    }

    #[track_caller]
    pub fn answer_native(&self, name: &str, answer: Result<Value, &str>) -> Value {
        self.wait(0);
        let mut model = self.model.borrow_mut();
        let index = model.calls.iter().position(|(_, called, _)| called == name);
        let index = index.unwrap_or_else(|| {
            panic!(
                "the app did not call {name:?}. Calls waiting: {:?}",
                model.calls
            )
        });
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

    #[track_caller]
    pub fn badge(&self, text: &str) -> Option<String> {
        self.wait(0);
        let model = self.model.borrow();
        let tab = model.tabs.iter().position(|tab| tab.title == text);
        if let Some(tab) = tab {
            return model.badges.get(&tab).cloned()?;
        }
        drop(model);
        let id = self.find(text, |_| true);
        self.model.borrow().nodes[&id].badge.clone()
    }

    #[track_caller]
    pub fn back(&self) {
        let screen = self.screen();
        let mut model = self.model.borrow_mut();
        if model.nodes[&screen].is_guarded {
            drop(model);
            return crate::leaving();
        }
        assert!(
            model.panel.is_none() || !model.is_locked,
            "this panel is locked"
        );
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
            None => panic!("no request to {url:?} is waiting. Requests waiting: {fetches:?}"),
        }
    }

    #[track_caller]
    pub fn answer(&self, url: &str, status: u16, body: impl Serialize) -> Request {
        let body = serde_json::to_vec(&body).expect("the body cannot be written in JSON");
        self.answer_raw(url, status, &[], body)
    }

    #[track_caller]
    pub fn answer_raw(
        &self,
        url: &str,
        status: u16,
        headers: &[(&str, &str)],
        body: impl Into<Vec<u8>>,
    ) -> Request {
        let (id, request) = self.take_request(url);
        let headers = headers.iter();
        let headers = headers.map(|(name, value)| (name.to_lowercase(), value.to_string()));
        let response = Response {
            status,
            headers: headers.collect(),
            body: body.into(),
        };
        crate::fetched(id, Ok(response));
        request
    }

    pub fn requests(&self) -> Vec<String> {
        self.wait(0);
        let model = self.model.borrow();
        let urls = model.fetches.iter().map(|(_, request)| request.url.clone());
        urls.collect()
    }

    pub fn copied(&self) -> Option<String> {
        self.wait(0);
        match self.model.borrow().copied.clone()? {
            Clip::Text(content) | Clip::Image(content) => Some(content),
        }
    }

    pub fn set_network(&self, network: Network) {
        crate::network(network);
    }

    pub fn set_active(&self, active: bool) {
        crate::active(active);
    }

    #[track_caller]
    pub fn disconnect(&self, url: &str) {
        let (id, _) = self.take_request(url);
        crate::fetched(id, Err("no network".into()));
    }

    #[track_caller]
    pub fn time_out(&self, url: &str) {
        let (id, _) = self.take_request(url);
        crate::fetched(id, Err("timeout".into()));
    }
}
