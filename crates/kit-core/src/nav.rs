use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::fmt::Display;
use std::rc::Rc;

use percent_encoding::{NON_ALPHANUMERIC, percent_decode_str, utf8_percent_encode};

use crate::node::{create, free};
use crate::runtime::{batch, detached, new_id, scoped, send};
use crate::view::{AnyView, View, screen, text};
use crate::{Alert, AlertButton, Icon, Id, Kind, Op, Prop, Role, Tab};

#[derive(Clone)]
pub struct Page {
    path: String,
    view: Rc<dyn Fn() -> AnyView>,
}

impl Page {
    #[doc(hidden)]
    pub fn new<V: View>(path: String, view: impl Fn() -> V + 'static) -> Self {
        let view = Rc::new(move || view().any());
        Self { path, view }
    }

    pub(crate) fn once(path: &str, view: impl View) -> Self {
        let view = Cell::new(Some(view));
        Self::new(path.into(), move || view.take())
    }

    fn build(self) -> OpenPage {
        let screen = build_screen(|| (self.view)());
        let path = self.path;
        OpenPage { path, screen }
    }
}

fn build_screen<V: View>(view: impl FnOnce() -> V) -> Id {
    detached(|| {
        scoped(|| {
            let screen = create(Some(Kind::Screen), None);
            send(Op::Set(screen, Prop::Scrolls(true)));
            view().build(screen);
            screen
        })
    })
}

#[doc(hidden)]
pub struct Route {
    pub path: &'static str,
    pub open: fn(&[String]) -> Option<Page>,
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
}

impl Nav {
    fn stack(&mut self) -> &mut Vec<OpenPage> {
        &mut self.tabs[self.current]
    }
}

thread_local! {
    static NAV: RefCell<Nav> = RefCell::default();
}

fn with<R>(f: impl FnOnce(&mut Nav) -> R) -> R {
    NAV.with_borrow_mut(f)
}

pub fn launch(sections: Vec<Section>) {
    NAV.take();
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
    send(Op::Tabs(tabs));
}

pub fn panel<V: View>(view: impl FnOnce() -> V) {
    batch(|| {
        close_panel();
        let screen = build_screen(view);
        with(|nav| nav.panel = Some(screen));
        send(Op::Panel(screen));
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
        free(screen);
    }
}

pub fn go(page: Page) {
    batch(|| {
        close_panel();
        if with(|nav| nav.stack().last().is_some_and(|top| top.path == page.path)) {
            return;
        }
        let page = page.build();
        send(Op::Push {
            screen: page.screen,
            path: page.path.clone(),
        });
        with(|nav| nav.stack().push(page));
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

pub fn popped() {
    let page = with(|nav| (nav.stack().len() > 1).then(|| nav.stack().pop())?);
    if let Some(page) = page {
        free(page.screen);
    }
}

pub fn selected(tab: usize) {
    close_panel();
    with(|nav| {
        if tab < nav.tabs.len() {
            nav.current = tab;
        }
    });
}

fn parts(path: &str) -> impl Iterator<Item = &str> {
    path.split('/').filter(|part| !part.is_empty())
}

fn find(path: &str) -> Option<Page> {
    let decode = |part| Some(percent_decode_str(part).decode_utf8().ok()?.into_owned());
    let values: Vec<String> = parts(path).map(decode).collect::<Option<_>>()?;
    let matching = inventory::iter::<Route>.into_iter().filter_map(|route| {
        let mut arguments = vec![];
        let names: Vec<&str> = parts(route.path).collect();
        let matches = names.len() == values.len()
            && names.iter().zip(&values).all(|(name, value)| {
                let is_argument = name.starts_with('{');
                if is_argument {
                    arguments.push(value.clone());
                }
                is_argument || name == value
            });
        matches.then_some((route, arguments))
    });
    let (route, arguments) = matching.min_by_key(|(_, arguments)| arguments.len())?;
    (route.open)(&arguments)
}

fn not_found(path: &str) -> Page {
    Page::new(path.into(), || {
        screen("Page not found").content(text("This address does not lead anywhere."))
    })
}

pub fn open(address: &str) {
    let path = address.split(['?', '#']).next().unwrap_or_default();
    let mut pages = vec![];
    let mut parent = String::new();
    pages.extend(find("/"));
    for part in parts(path) {
        parent = format!("{parent}/{part}");
        pages.extend(find(&parent));
    }
    if find(path).is_none() && !parent.is_empty() {
        pages.push(not_found(&parent));
    }
    let path = pages.last().map_or("/".into(), |page| page.path.clone());
    batch(|| {
        close_panel();
        if let Some(depth) = with(|nav| nav.stack().iter().position(|page| page.path == path)) {
            return keep(depth + 1);
        }
        let (tab, start) = with(|nav| {
            let tab_of = |page: &Page| nav.tabs.iter().position(|tab| tab[0].path == page.path);
            let root = pages.iter().rposition(|page| tab_of(page).is_some());
            match root {
                Some(root) => (tab_of(&pages[root]).unwrap_or_default(), root + 1),
                None if pages.is_empty() => (0, 0),
                None => (nav.current, 0),
            }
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
    let mut buttons = vec![];
    let mut actions = vec![];
    for (title, role, action) in choices {
        buttons.push(AlertButton { title, role });
        actions.push(action);
    }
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
