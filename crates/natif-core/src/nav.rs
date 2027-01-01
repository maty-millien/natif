use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::fmt::Display;
use std::rc::Rc;
use std::str::FromStr;

use percent_encoding::{NON_ALPHANUMERIC, percent_decode_str, utf8_percent_encode};

use crate::device::{AppState, app_state};
use crate::language::word;
use crate::node::{Action, create, free, read};
use crate::runtime::{
    batch, current_scope, detached, effect, in_scope, later, nearest, new_id, on_cleanup, scoped,
    send, state, within,
};
use crate::view::{AnyView, Value, View, screen, text};
use crate::words;
use crate::{
    Alert, AlertButton, Icon, Id, Kind, Op, PanelShape, PanelSize, Prop, Role, Tab, Toast,
};

#[derive(Clone)]
pub struct Page {
    pub(crate) path: String,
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
        OpenPage {
            path,
            screen,
            is_full: false,
        }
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
        let login = login.expect("a protected page needs a login page: add .login(signed_in, login()) to what app() returns");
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
            let visit = Visit {
                screen,
                ..Default::default()
            };
            with(|nav| nav.visits.insert(scope, visit));
            on_cleanup(move || drop(with(|nav| nav.visits.remove(&scope))));
            send(Op::Set(screen, Prop::Scrolls(true)));
            view().build(screen);
            screen
        })
    })
}

#[derive(Clone, Default)]
struct Visit {
    screen: Id,
    guards: Rc<RefCell<Vec<Rc<Guard>>>>,
    is_guarded: Rc<Cell<bool>>,
    is_asking: Rc<Cell<bool>>,
    shown: Rc<Cell<bool>>,
    actions: Rc<RefCell<Vec<(Id, VisitAction)>>>,
}

type VisitAction = Rc<dyn Fn(bool)>;

struct Guard {
    is_active: Cell<bool>,
    title: String,
    message: String,
    button: String,
}

impl Visit {
    fn guard(&self) -> Option<Rc<Guard>> {
        let guards = self.guards.borrow();
        guards.iter().find(|guard| guard.is_active.get()).cloned()
    }

    fn update_guard(&self) {
        let is_guarded = self.guard().is_some();
        let was_guarded = self.is_guarded.replace(is_guarded);
        if was_guarded != is_guarded && read(self.screen, |node| node.kind).is_some() {
            send(Op::Set(self.screen, Prop::Guarded(is_guarded)));
        }
    }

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

pub fn confirm_leave(
    when: impl Value<bool>,
    title: impl Into<String>,
    message: impl Into<String>,
    button: impl Into<String>,
) {
    let visit = current_visit();
    let guard = Rc::new(Guard {
        is_active: Cell::new(false),
        title: title.into(),
        message: message.into(),
        button: button.into(),
    });
    visit.guards.borrow_mut().push(guard.clone());
    let (guarded, left) = (visit.clone(), guard.clone());
    effect(move || {
        guard.is_active.set(when.read());
        guarded.update_guard();
    });
    on_cleanup(move || {
        let mut guards = visit.guards.borrow_mut();
        guards.retain(|guard| !Rc::ptr_eq(guard, &left));
        drop(guards);
        visit.update_guard();
    });
}

pub fn leaving() {
    let top = || {
        with(|nav| {
            let can_go_back = nav.stack().len() > 1;
            let page = nav.stack().last().filter(|_| can_go_back);
            let page = page.map(|page| page.screen);
            nav.panel.or(page)
        })
    };
    let Some(screen) = top() else {
        return;
    };
    let leave = move || {
        if top() == Some(screen) {
            match with(|nav| nav.panel.is_some()) {
                true => close_panel(),
                false => back(),
            }
        }
    };
    let Some(visit) = visit_of(screen) else {
        return;
    };
    let Some(guard) = visit.guard() else {
        return leave();
    };
    if visit.is_asking.replace(true) {
        return;
    }
    let (stay, accept) = (visit.is_asking.clone(), visit.is_asking);
    let choices = vec![
        choice(word(&words::cancel), Role::Cancel, move || stay.set(false)),
        choice(guard.button.clone(), Role::Danger, move || {
            accept.set(false);
            leave();
        }),
    ];
    ask(
        Op::Alert,
        guard.title.clone(),
        guard.message.clone(),
        choices,
    );
}

fn visit_of(screen: Id) -> Option<Visit> {
    let scope = scope_of(screen)?;
    with(|nav| nav.visits.get(&scope).cloned())
}

fn current_visit() -> Visit {
    nearest(|scope| with(|nav| nav.visits.get(&scope).cloned())).unwrap_or_default()
}

fn on_visit(action: impl Fn(bool) + 'static) -> Visit {
    let visit = current_visit();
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
    let visit = visit_of(screen);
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

#[diagnostic::on_unimplemented(
    message = "`{Self}` cannot be written in the address of a page",
    label = "use `String`, a number or `bool`",
    note = "to use your own type, derive `Clone` for it, and write `Display` and `FromStr`"
)]
pub trait PageValue: Sized + 'static {
    #[doc(hidden)]
    fn read(text: &str) -> Option<Self>;
    #[doc(hidden)]
    fn write(&self) -> String;
    #[doc(hidden)]
    fn again(&self) -> Self;
}

#[diagnostic::do_not_recommend]
impl<T: FromStr + Display + Clone + 'static> PageValue for T {
    fn read(text: &str) -> Option<Self> {
        text.parse().ok()
    }

    fn write(&self) -> String {
        self.to_string()
    }

    fn again(&self) -> Self {
        self.clone()
    }
}

#[doc(hidden)]
pub fn encode(value: impl Display) -> String {
    utf8_percent_encode(&value.to_string(), NON_ALPHANUMERIC).to_string()
}

pub struct Section {
    title: Rc<dyn Fn() -> String>,
    icon: Icon,
    page: Page,
    badge: Option<Rc<dyn Fn() -> Option<String>>>,
}

impl Section {
    pub fn badge(self, badge: impl Value<Option<String>>) -> Self {
        Self {
            badge: Some(Rc::new(move || badge.read())),
            ..self
        }
    }
}

pub fn section(title: impl Value<String>, icon: Icon, page: Page) -> Section {
    let title = Rc::new(move || title.read());
    Section {
        title,
        icon,
        page,
        badge: None,
    }
}

pub struct Sections(Vec<Section>);

pub fn sections(sections: impl IntoIterator<Item = Section>) -> Sections {
    Sections(sections.into_iter().collect())
}

impl View for Sections {
    fn build(self, _: Id) {
        panic!("sections(...) cannot be inside a page: app() must return it");
    }

    fn sections(self) -> Vec<Section> {
        self.0
    }
}

struct OpenPage {
    path: String,
    screen: Id,
    is_full: bool,
}

#[derive(Default)]
struct Nav {
    tabs: Vec<Vec<OpenPage>>,
    current: usize,
    panel: Option<Id>,
    alerts: HashMap<Id, Vec<Action>>,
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
    let (mut titles, mut badges) = (vec![], vec![]);
    for section in sections {
        let Section {
            title,
            icon,
            page,
            badge,
        } = section;
        badges.extend(badge.map(|badge| (tabs.len(), badge)));
        titles.push(title.clone());
        let title = title();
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
    for (tab, title) in titles.into_iter().enumerate() {
        follow(title(), move || title(), move |title| Op::Title(tab, title));
    }
    for (tab, badge) in badges {
        follow(None, move || badge(), move |badge| Op::Badge(tab, badge));
    }
    update_shown();
}

fn follow<T: Clone + PartialEq + 'static>(
    sent: T,
    value: impl Fn() -> T + 'static,
    op: impl Fn(T) -> Op + 'static,
) {
    let sent = RefCell::new(sent);
    effect(move || {
        let value = value();
        if sent.replace(value.clone()) != value {
            send(op(value));
        }
    });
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
pub type Places = (Vec<Vec<(String, bool)>>, usize);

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
            (page.path, page.is_full)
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
        let pages = stack.iter().skip(1);
        let pages = pages.filter_map(|(path, is_full)| Some((find(path)?, *is_full)));
        pages.for_each(|(page, is_full)| show(page, false, is_full));
    }
    select(current.min(count.saturating_sub(1)));
}

impl PanelShape {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn sizes(self, sizes: impl IntoIterator<Item = PanelSize>) -> Self {
        Self {
            sizes: sizes.into_iter().collect(),
            ..self
        }
    }

    pub fn locked(self) -> Self {
        Self {
            locked: true,
            ..self
        }
    }
}

pub fn panel<V: View>(view: impl FnOnce() -> V) {
    panel_sized(PanelShape::new(), view);
}

pub fn panel_sized<V: View>(shape: PanelShape, view: impl FnOnce() -> V) {
    batch(|| {
        close_panel();
        let screen = build_screen(view);
        with(|nav| nav.panel = Some(screen));
        send(Op::Panel(screen, shape));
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
    show(page, false, false);
}

pub fn go_full(page: Page) {
    show(page, false, true);
}

pub fn replace(page: Page) {
    show(page, true, false);
}

fn show(page: Page, replaces: bool, is_full: bool) {
    batch(|| {
        close_panel();
        if with(|nav| nav.stack().last().is_some_and(|top| top.path == page.path)) {
            return;
        }
        let mut page = page.build();
        page.is_full = is_full || with(|nav| nav.stack().last().is_some_and(|top| top.is_full));
        let (screen, path, full) = (page.screen, page.path.clone(), page.is_full);
        if replaces {
            send(Op::Replace { screen, path });
            if let Some(old) = with(|nav| nav.stack().pop()) {
                close_screen(old.screen);
            }
        } else {
            send(Op::Push { screen, path, full });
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

pub fn is_found(address: &str) -> bool {
    let address = address.split('#').next().unwrap_or_default();
    let base: fn(&str) -> Vec<&str> = |address| parts(split(address).0).collect();
    let is_section = |nav: &mut Nav| {
        let mut sections = nav.tabs.iter().filter_map(|tab| tab.first());
        sections.any(|page| base(&page.path) == base(address))
    };
    with(is_section) || find(address).is_some()
}

fn not_found(path: &str) -> Page {
    Page::new(path.into(), &[], || {
        screen(|| word(&words::page_not_found)).content(text(|| word(&words::leads_nowhere)))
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
        Op::Alert,
        title,
        message,
        vec![choice(word(&words::ok), Role::Normal, || {})],
    );
}

pub fn confirm(
    title: impl Into<String>,
    message: impl Into<String>,
    button: impl Into<String>,
    role: Role,
    action: impl Fn() + 'static,
) {
    let choices = vec![cancel(), choice(button, role, action)];
    ask(Op::Alert, title, message, choices);
}

pub fn action_sheet(
    title: impl Into<String>,
    message: impl Into<String>,
    choices: impl IntoIterator<Item = Choice>,
) {
    let choices = choices.into_iter().chain([cancel()]).collect();
    ask(Op::Sheet, title, message, choices);
}

pub struct Choice(String, Role, Action);

pub fn choice(title: impl Into<String>, role: Role, action: impl Fn() + 'static) -> Choice {
    Choice(title.into(), role, Rc::new(action))
}

fn cancel() -> Choice {
    choice(word(&words::cancel), Role::Cancel, || {})
}

pub fn toast(text: impl Into<String>) {
    show_toast(text.into(), None, Rc::new(|| {}));
}

pub fn toast_action(
    text: impl Into<String>,
    button: impl Into<String>,
    action: impl Fn() + 'static,
) {
    show_toast(text.into(), Some(button.into()), Rc::new(action));
}

fn show_toast(text: String, button: Option<String>, action: Action) {
    let id = new_id();
    with(|nav| nav.alerts.insert(id, vec![action]));
    batch(|| send(Op::Toast(Toast { id, text, button })));
}

fn ask(
    op: fn(Alert) -> Op,
    title: impl Into<String>,
    message: impl Into<String>,
    choices: Vec<Choice>,
) {
    let id = new_id();
    let choices = choices.into_iter();
    let (buttons, actions) = choices
        .map(|Choice(title, role, action)| (AlertButton { title, role }, action))
        .unzip();
    with(|nav| nav.alerts.insert(id, actions));
    let (title, message) = (title.into(), message.into());
    batch(|| {
        send(op(Alert {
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
