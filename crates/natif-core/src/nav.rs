use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::fmt::Display;
use std::rc::Rc;

use percent_encoding::{NON_ALPHANUMERIC, percent_decode_str, utf8_percent_encode};

use crate::device::{AppState, app_state};
use crate::node::{create, free, read};
use crate::runtime::{
    batch, current_scope, detached, effect, in_scope, later, nearest, new_id, on_cleanup, scoped,
    send, state, within,
};
use crate::view::{AnyView, Value, View, screen, text};
use crate::{Alert, AlertButton, Icon, Id, Kind, Op, Prop, Role, Tab};

#[derive(Clone)]
pub struct Page {
    path: String,
    view: Rc<dyn Fn() -> AnyView>,
    protected: bool,
}

impl Page {
    #[doc(hidden)]
    pub fn new<V: View>(
        mut path: String,
        query: &[(&str, Option<String>)],
        view: impl Fn() -> V + 'static,
    ) -> Self {
        let given = query
            .iter()
            .filter_map(|(name, value)| Some((name, value.as_ref()?)));
        for (index, (name, value)) in given.enumerate() {
            let mark = if index == 0 { '?' } else { '&' };
            path += &format!("{mark}{name}={}", encode(value));
        }
        let view = Rc::new(move || view().any());
        Self {
            path,
            view,
            protected: false,
        }
    }

    #[doc(hidden)]
    pub fn protected(self) -> Self {
        Self {
            protected: true,
            ..self
        }
    }

    pub(crate) fn once(path: &str, view: impl View) -> Self {
        let view = Cell::new(Some(view));
        Self::new(path.into(), &[], move || view.take())
    }

    fn build(self) -> OpenPage {
        #[cfg(feature = "live")]
        crate::live::enter_page(&self.path);
        let screen = match self.protected {
            true => build_screen(|| Protected(self.view)),
            false => build_screen(|| (self.view)()),
        };
        let path = self.path;
        OpenPage { path, screen }
    }
}

struct Login {
    signed_in: Box<dyn Fn() -> bool>,
    page: Page,
}

pub fn set_login(signed_in: impl Value<bool>, page: Page) {
    let signed_in = Box::new(move || signed_in.read());
    LOGIN.set(Some(Rc::new(Login { signed_in, page })));
}

struct Protected(Rc<dyn Fn() -> AnyView>);

impl View for Protected {
    fn build(self, screen: Id) {
        let login = LOGIN.with_borrow(Clone::clone);
        let login = login.expect("a protected page needs .login(...) on what the app returns");
        let page = login.page.view.clone();
        let signed_in = state(false);
        effect(move || signed_in.set((login.signed_in)()));
        let shown = move || Isolated(if signed_in.get() { &self.0 } else { &page }.clone());
        shown.build(screen);
    }
}

struct Isolated(Rc<dyn Fn() -> AnyView>);

impl View for Isolated {
    fn build(self, parent: Id) {
        scoped(|| (self.0)().build(parent));
    }
}

fn build_screen<V: View>(view: impl FnOnce() -> V) -> Id {
    detached(|| {
        scoped(|| {
            let screen = create(Some(Kind::Screen), None);
            let scope = current_scope();
            with(|nav| nav.visits.insert(scope, Visit::default()));
            on_cleanup(move || drop(with(|nav| nav.visits.remove(&scope))));
            send(Op::Set(screen, Prop::Scrolls(true)));
            view().build(screen);
            screen
        })
    })
}

#[derive(Clone, Default)]
struct Visit {
    shown: Rc<Cell<bool>>,
    actions: Rc<RefCell<Vec<(Id, VisitAction)>>>,
}

type VisitAction = Rc<dyn Fn(bool)>;

impl Visit {
    fn change(&self, shown: bool) {
        if self.shown.replace(shown) != shown {
            let actions = self.actions.borrow().clone();
            actions.iter().for_each(|(_, action)| action(shown));
        }
    }
}

pub fn on_page_shown(action: impl Fn() + 'static) {
    let action = Rc::new(action);
    let again = action.clone();
    let visit = on_visit(move |shown| {
        if shown {
            again();
        }
    });
    if visit.shown.get() {
        let first = in_scope(move |()| action());
        later(move || first(()));
    }
}

pub fn on_page_hidden(action: impl Fn() + 'static) {
    on_visit(move |shown| {
        if !shown {
            action();
        }
    });
}

fn on_visit(action: impl Fn(bool) + 'static) -> Visit {
    let visit = nearest(|scope| with(|nav| nav.visits.get(&scope).cloned())).unwrap_or_default();
    let (id, scope) = (new_id(), current_scope());
    let action = Rc::new(move |shown| within(scope, || action(shown)));
    visit.actions.borrow_mut().push((id, action));
    let actions = visit.actions.clone();
    on_cleanup(move || actions.borrow_mut().retain(|(action, _)| *action != id));
    visit
}

pub fn update_shown() {
    later(|| {
        let (current, panel) = with(|nav| {
            let page = nav.stack().last().map(|page| page.screen);
            (page, nav.panel)
        });
        let is_active = app_state() == AppState::Active;
        let shown = [current, panel].into_iter().flatten();
        let shown: Vec<Id> = shown.filter(|_| is_active).filter_map(scope_of).collect();
        let visits: Vec<_> = with(|nav| nav.visits.clone().into_iter().collect());
        let (shown, hidden): (Vec<_>, Vec<_>) =
            (visits.into_iter()).partition(|(scope, _)| shown.contains(scope));
        hidden.iter().for_each(|(_, visit)| visit.change(false));
        shown.iter().for_each(|(_, visit)| visit.change(true));
    });
}

fn scope_of(screen: Id) -> Option<Id> {
    read(screen, |node| Some(node.scope))
}

fn close_screen(screen: Id) {
    let visit = scope_of(screen).and_then(|scope| with(|nav| nav.visits.get(&scope).cloned()));
    batch(|| {
        visit.into_iter().for_each(|visit| visit.change(false));
        free(screen);
        update_shown();
    });
}

#[doc(hidden)]
pub struct Route {
    pub path: &'static str,
    pub open: fn(&[Option<String>]) -> Option<Page>,
}

inventory::collect!(Route);

#[doc(hidden)]
pub fn encode(value: impl Display) -> String {
    utf8_percent_encode(&value.to_string(), NON_ALPHANUMERIC).to_string()
}

pub struct Section {
    title: String,
    icon: Icon,
    page: Page,
}

pub fn section(title: impl Into<String>, icon: Icon, page: Page) -> Section {
    let title = title.into();
    Section { title, icon, page }
}

pub struct Sections(Vec<Section>);

pub fn sections(sections: impl IntoIterator<Item = Section>) -> Sections {
    Sections(sections.into_iter().collect())
}

impl View for Sections {
    fn build(self, _: Id) {
        panic!("sections must be returned by the app function");
    }

    fn sections(self) -> Vec<Section> {
        self.0
    }
}

struct OpenPage {
    path: String,
    screen: Id,
}

#[derive(Default)]
struct Nav {
    tabs: Vec<Vec<OpenPage>>,
    current: usize,
    panel: Option<Id>,
    alerts: HashMap<Id, Vec<Rc<dyn Fn()>>>,
    visits: HashMap<Id, Visit>,
}

impl Nav {
    fn stack(&mut self) -> &mut Vec<OpenPage> {
        &mut self.tabs[self.current]
    }
}

thread_local! {
    static NAV: RefCell<Nav> = RefCell::default();
    static LOGIN: RefCell<Option<Rc<Login>>> = const { RefCell::new(None) };
}

pub fn reset() {
    NAV.take();
    LOGIN.take();
    with(|nav| nav.visits.insert(0, Visit::default()));
}

fn with<R>(f: impl FnOnce(&mut Nav) -> R) -> R {
    NAV.with_borrow_mut(f)
}

pub fn launch(sections: Vec<Section>) {
    let mut tabs = vec![];
    for Section { title, icon, page } in sections {
        let page = page.build();
        let (path, screen) = (page.path.clone(), page.screen);
        with(|nav| nav.tabs.push(vec![page]));
        tabs.push(Tab {
            title,
            icon,
            screen,
            path,
        });
    }
    let first = with(|nav| nav.tabs.first().map(|pages| pages[0].screen)).and_then(scope_of);
    with(|nav| {
        let app = nav.visits.remove(&0).unwrap_or_default();
        if let Some(visit) = first.and_then(|first| nav.visits.get(&first)) {
            visit
                .actions
                .borrow_mut()
                .append(&mut app.actions.borrow_mut());
        }
    });
    send(Op::Tabs(tabs));
    update_shown();
}

#[cfg(feature = "live")]
pub fn scopes() -> HashMap<Id, String> {
    with(|nav| {
        let pages = nav.tabs.iter().flatten();
        let pages = pages.filter_map(|page| Some((scope_of(page.screen)?, page.path.clone())));
        pages.chain([(0, String::new())]).collect()
    })
}

#[cfg(feature = "live")]
pub type Places = (Vec<Vec<String>>, usize);

#[cfg(feature = "live")]
pub fn leave() -> Places {
    let nav = NAV.take();
    if let Some(panel) = nav.panel {
        send(Op::ClosePanel);
        free(panel);
    }
    let stacks = nav.tabs.into_iter().map(|stack| {
        let paths = stack.into_iter().map(|page| {
            free(page.screen);
            page.path
        });
        paths.collect()
    });
    (stacks.collect(), nav.current)
}

#[cfg(feature = "live")]
pub fn restore((stacks, current): Places) {
    let count = with(|nav| nav.tabs.len());
    let select = |tab| {
        selected(tab);
        send(Op::Select(tab));
    };
    for (tab, stack) in stacks.iter().enumerate().take(count) {
        select(tab);
        let pages = stack.iter().skip(1).filter_map(|path| find(path));
        pages.for_each(go);
    }
    select(current.min(count.saturating_sub(1)));
}

pub fn panel<V: View>(view: impl FnOnce() -> V) {
    batch(|| {
        close_panel();
        let screen = build_screen(view);
        with(|nav| nav.panel = Some(screen));
        send(Op::Panel(screen));
        update_shown();
    });
}

pub fn close_panel() {
    batch(|| {
        if with(|nav| nav.panel.is_some()) {
            send(Op::ClosePanel);
            panel_closed();
        }
    });
}

pub fn panel_closed() {
    if let Some(screen) = with(|nav| nav.panel.take()) {
        close_screen(screen);
    }
}

pub fn go(page: Page) {
    show(page, false);
}

pub fn replace(page: Page) {
    show(page, true);
}

fn show(page: Page, replaces: bool) {
    batch(|| {
        close_panel();
        if with(|nav| nav.stack().last().is_some_and(|top| top.path == page.path)) {
            return;
        }
        let page = page.build();
        let (screen, path) = (page.screen, page.path.clone());
        if replaces {
            send(Op::Replace { screen, path });
            if let Some(old) = with(|nav| nav.stack().pop()) {
                close_screen(old.screen);
            }
        } else {
            send(Op::Push { screen, path });
        }
        with(|nav| nav.stack().push(page));
        update_shown();
    });
}

pub fn back() {
    batch(|| {
        close_panel();
        if with(|nav| nav.stack().len() > 1) {
            send(Op::Pop);
            popped();
        }
    });
}

pub fn back_to_start() {
    batch(|| {
        close_panel();
        keep(1);
    });
}

pub fn popped() {
    let page = with(|nav| (nav.stack().len() > 1).then(|| nav.stack().pop())?);
    if let Some(page) = page {
        close_screen(page.screen);
    }
}

pub fn selected(tab: usize) {
    close_panel();
    with(|nav| {
        if tab < nav.tabs.len() {
            nav.current = tab;
        }
    });
    update_shown();
}

fn parts(path: &str) -> impl Iterator<Item = &str> {
    path.split('/').filter(|part| !part.is_empty())
}

fn split(address: &str) -> (&str, &str) {
    address.split_once('?').unwrap_or((address, ""))
}

fn fields(query: &str) -> impl Iterator<Item = (&str, &str)> {
    let fields = query.split('&').filter(|field| !field.is_empty());
    fields.map(|field| field.split_once('=').unwrap_or((field, "")))
}

fn decode(text: &str) -> Option<String> {
    Some(percent_decode_str(text).decode_utf8().ok()?.into_owned())
}

fn find(address: &str) -> Option<Page> {
    let (path, query) = split(address);
    let values: Vec<String> = parts(path).map(decode).collect::<Option<_>>()?;
    let matching = inventory::iter::<Route>.into_iter().filter_map(|route| {
        let mut arguments = vec![];
        let names: Vec<&str> = parts(split(route.path).0).collect();
        let matches = names.len() == values.len()
            && names.iter().zip(&values).all(|(name, value)| {
                let is_argument = name.starts_with('{');
                if is_argument {
                    arguments.push(Some(value.clone()));
                }
                is_argument || name == value
            });
        matches.then_some((route, arguments))
    });
    let (route, mut arguments) = matching.min_by_key(|(_, arguments)| arguments.len())?;
    arguments.extend(fields(split(route.path).1).map(|(name, _)| {
        let (_, value) = fields(query).find(|(given, _)| *given == name)?;
        decode(&value.replace('+', " "))
    }));
    (route.open)(&arguments)
}

fn not_found(path: &str) -> Page {
    Page::new(path.into(), &[], || {
        screen("Page not found").content(text("This address does not lead anywhere."))
    })
}

pub fn open(address: &str) {
    let address = address.split('#').next().unwrap_or_default();
    let mut addresses = vec!["/".to_string()];
    let mut parent = String::new();
    for part in parts(split(address).0) {
        parent = format!("{parent}/{part}");
        addresses.push(parent.clone());
    }
    addresses.pop();
    let mut pages: Vec<Page> = addresses.iter().filter_map(|parent| find(parent)).collect();
    match find(address) {
        Some(page) => pages.push(page),
        None if parent.is_empty() => {}
        None => pages.push(not_found(&parent)),
    }
    let path = pages.last().map_or("/".into(), |page| page.path.clone());
    batch(|| {
        close_panel();
        if let Some(depth) = with(|nav| nav.stack().iter().position(|page| page.path == path)) {
            return keep(depth + 1);
        }
        let (tab, start) = with(|nav| {
            let tab_of = |page: &Page| {
                let find = |same: &dyn Fn(&str) -> bool| {
                    nav.tabs.iter().position(|tab| same(&tab[0].path))
                };
                let (path, base) = (&page.path, split(&page.path).0);
                let same = find(&|root| root == path).map(|tab| (tab, 1));
                same.or_else(|| Some((find(&|root| split(root).0 == base)?, 0)))
            };
            let mut indexed = pages.iter().enumerate().rev();
            let root = indexed.find_map(|(index, page)| {
                let (tab, opened) = tab_of(page)?;
                Some((tab, index + opened))
            });
            let fallback = if pages.is_empty() { 0 } else { nav.current };
            root.unwrap_or((fallback, 0))
        });
        if with(|nav| nav.current != tab) {
            selected(tab);
            send(Op::Select(tab));
        }
        let pages = &pages[start..];
        let common = with(|nav| {
            let open = nav.stack()[1..].iter().zip(pages);
            open.take_while(|(open, page)| open.path == page.path)
                .count()
        });
        keep(common + 1);
        pages[common..].iter().cloned().for_each(go);
    });
}

fn keep(count: usize) {
    while with(|nav| nav.stack().len() > count) {
        back();
    }
}

pub fn alert(title: impl Into<String>, message: impl Into<String>) {
    ask(
        title,
        message,
        vec![("OK".into(), Role::Normal, Rc::new(|| {}))],
    );
}

pub fn confirm(
    title: impl Into<String>,
    message: impl Into<String>,
    button: impl Into<String>,
    role: Role,
    action: impl Fn() + 'static,
) {
    let cancel: Choice = ("Cancel".into(), Role::Cancel, Rc::new(|| {}));
    ask(
        title,
        message,
        vec![cancel, (button.into(), role, Rc::new(action))],
    );
}

type Choice = (String, Role, Rc<dyn Fn()>);

fn ask(title: impl Into<String>, message: impl Into<String>, choices: Vec<Choice>) {
    let id = new_id();
    let choices = choices.into_iter();
    let (buttons, actions) = choices
        .map(|(title, role, action)| (AlertButton { title, role }, action))
        .unzip();
    with(|nav| nav.alerts.insert(id, actions));
    let (title, message) = (title.into(), message.into());
    batch(|| {
        send(Op::Alert(Alert {
            id,
            title,
            message,
            buttons,
        }))
    });
}

pub fn answered(alert: Id, button: usize) {
    let actions = with(|nav| nav.alerts.remove(&alert)).unwrap_or_default();
    if let Some(action) = actions.get(button) {
        action();
    }
}
