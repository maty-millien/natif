use std::cell::{Cell, OnceCell, RefCell};
use std::collections::{HashMap, VecDeque};
use std::rc::Rc;
use std::sync::Arc;
use std::thread;

use block2::RcBlock;
use objc2::rc::Retained;
use objc2::runtime::{NSObject, ProtocolObject};
use objc2::{MainThreadMarker, MainThreadOnly, sel};
use objc2_core_foundation::CGRect;
use objc2_foundation::{
    NSArray, NSCache, NSCurrentLocaleDidChangeNotification, NSDate, NSNotificationCenter,
    NSOperationQueue, NSRunLoop, NSRunLoopCommonModes, NSString, NSTimer, NSURLSession,
    NSURLSessionDataTask, ns_string,
};
use objc2_ui_kit::*;

use natif_core::{
    Device, Format, Host, Id, Locale, Mode, Op, Orientation, PanelShape, ScrollTo, Store, Tab,
    Theme, Weight, Window, Word,
};

use crate::device::Waiting;
use crate::events::Events;
use crate::node::Node;
use crate::toast::Shown;
use crate::{device, disk, language, native, net, notify, screen, share, storage, style};

pub struct App {
    pub mtm: MainThreadMarker,
    pub events: Retained<Events>,
    pub session: Retained<NSURLSession>,
    pub private: Retained<NSURLSession>,
    pub loads: RefCell<HashMap<Id, Option<Retained<NSURLSessionDataTask>>>>,
    pub images: Retained<NSCache<NSString, UIImage>>,
    window: RefCell<Option<Retained<UIWindow>>>,
    pub tabs: Retained<UITabBarController>,
    pub panel: RefCell<Option<Stack>>,
    pub modals: RefCell<VecDeque<Retained<UIViewController>>>,
    pub modal: RefCell<Option<Retained<UIViewController>>>,
    pub photo: Cell<Option<Id>>,
    pub locators: RefCell<HashMap<Id, Retained<NSObject>>>,
    pub dated: Cell<Id>,
    pub picker: RefCell<Option<Retained<UIDatePicker>>>,
    pub range: RefCell<(String, String)>,
    pub toast: RefCell<Option<Shown>>,
    pub keyboard: Cell<f64>,
    pub locked: Cell<bool>,
    pub fits: Cell<Option<(Id, f64)>>,
    focus: Cell<Option<Id>>,
    selected: Cell<usize>,
    pub stacks: RefCell<Vec<Stack>>,
    changing: Cell<bool>,
    nodes: RefCell<HashMap<Id, Rc<Node>>>,
    theme: Cell<Option<Theme>>,
    pub language: RefCell<String>,
    pub is_rtl: Cell<bool>,
    pub words: RefCell<Vec<(Word, String)>>,
    pub mode: Cell<Mode>,
    pub orientation: Cell<Orientation>,
    pub aims: RefCell<HashMap<Id, (ScrollTo, bool)>>,
    pub addresses: RefCell<Vec<Id>>,
    pub asking: RefCell<Vec<Waiting>>,
    pub shown: Cell<Option<Window>>,
    pub dark: Cell<Option<bool>>,
}

#[derive(Clone)]
pub struct Stack {
    pub navigation: Retained<UINavigationController>,
    pub pages: Vec<Retained<UIViewController>>,
}

thread_local! {
    pub static APP: OnceCell<&'static App> = const { OnceCell::new() };
}

pub fn app() -> &'static App {
    APP.with(|app| *app.get().unwrap())
}

pub fn node(id: Id) -> Option<Rc<Node>> {
    app().nodes.borrow().get(&id).cloned()
}

pub fn with_node(id: Id, action: impl FnOnce(&Rc<Node>)) {
    if let Some(node) = node(id) {
        action(&node);
    }
}

fn controller(id: Id) -> Option<Retained<UIViewController>> {
    node(id)?.controller.clone()
}

pub fn theme() -> Theme {
    app().theme.get().unwrap()
}

pub fn later(action: impl FnOnce() + 'static) {
    let action = Cell::new(Some(action));
    let block = RcBlock::new(move || action.take().into_iter().for_each(|action| action()));
    unsafe { NSOperationQueue::mainQueue().addOperationWithBlock(&block) }
}

fn wait(id: Id, milliseconds: u32) {
    let block = RcBlock::new(move |_| natif_core::replied(id, Ok(String::new())));
    let seconds = f64::from(milliseconds) / 1000.0;
    unsafe {
        let timer = NSTimer::timerWithTimeInterval_repeats_block(seconds, false, &block);
        NSRunLoop::mainRunLoop().addTimer_forMode(&timer, NSRunLoopCommonModes);
    }
}

pub struct Ios;

impl Host for Ios {
    fn apply(&self, ops: Vec<Op>) {
        for op in ops {
            app().apply(op);
        }
    }

    fn load(&self, store: Store, key: &str) -> Option<String> {
        storage::load(store, key)
    }

    fn save(&self, store: Store, key: &str, value: Option<&str>) {
        storage::save(store, key, value)
    }

    fn waker(&self) -> Arc<dyn Fn(Id) + Send + Sync> {
        Arc::new(|id| later(move || natif_core::woken(id)))
    }

    fn device(&self) -> Device {
        screen::device()
    }

    fn now(&self) -> u64 {
        let now = NSDate::now().timeIntervalSince1970();
        (now * 1000.0) as u64
    }

    fn locale(&self) -> Locale {
        language::device()
    }

    fn format(&self, language: &str, value: Format) -> String {
        language::format(language, value)
    }
}

impl App {
    pub fn show(scene: &UIWindowScene) -> bool {
        let mtm = scene.mtm();
        let first = APP.with(|app| app.set(Box::leak(Box::new(Self::new(mtm)))).is_ok());
        let window = screen::window(scene);
        window.setRootViewController(Some(&app().tabs));
        window.makeKeyAndVisible();
        app().window.replace(Some(window));
        app().tint();
        screen::apply_mode();
        language::apply_direction();
        first
    }

    pub fn nodes(&self) -> Vec<Rc<Node>> {
        self.nodes.borrow().values().cloned().collect()
    }

    pub fn window(&self) -> Option<Retained<UIWindow>> {
        self.window.borrow().clone()
    }

    pub fn show_error(&self, text: &str) {
        let scene = self
            .window
            .borrow()
            .as_ref()
            .and_then(|window| window.windowScene());
        let Some(scene) = scene else {
            return;
        };
        let page = UITextView::new(self.mtm);
        page.setText(Some(&NSString::from_str(text)));
        page.setEditable(false);
        let font = unsafe { UIFont::monospacedSystemFontOfSize_weight(15.0, UIFontWeightRegular) };
        page.setFont(Some(&font));
        page.setTextContainerInset(UIEdgeInsets {
            top: 16.0,
            left: 12.0,
            bottom: 16.0,
            right: 12.0,
        });
        let controller = UIViewController::new(self.mtm);
        controller.setTitle(Some(ns_string!("The app stopped")));
        controller.setView(Some(&page));
        let navigation = UINavigationController::initWithRootViewController(
            UINavigationController::alloc(self.mtm),
            &controller,
        );
        let window = UIWindow::initWithWindowScene(UIWindow::alloc(self.mtm), &scene);
        window.setWindowLevel(unsafe { UIWindowLevelAlert });
        window.setRootViewController(Some(&navigation));
        window.makeKeyAndVisible();
        self.window.replace(Some(window));
    }

    fn new(mtm: MainThreadMarker) -> Self {
        let events = Events::new(mtm);
        let tabs = screen::tabs(mtm);
        tabs.setMode(UITabBarControllerMode::TabSidebar);
        tabs.setDelegate(Some(ProtocolObject::from_ref(&*events)));
        unsafe {
            NSNotificationCenter::defaultCenter().addObserver_selector_name_object(
                &events,
                sel!(keyboard:),
                Some(UIKeyboardWillChangeFrameNotification),
                None,
            );
            NSNotificationCenter::defaultCenter().addObserver_selector_name_object(
                &events,
                sel!(located:),
                Some(NSCurrentLocaleDidChangeNotification),
                None,
            );
        };
        Self {
            mtm,
            events,
            session: net::session(true),
            private: net::session(false),
            loads: RefCell::default(),
            images: net::image_cache(),
            window: RefCell::default(),
            tabs,
            panel: RefCell::default(),
            modals: RefCell::default(),
            modal: RefCell::default(),
            photo: Cell::default(),
            locators: RefCell::default(),
            dated: Cell::default(),
            picker: RefCell::default(),
            range: RefCell::default(),
            toast: RefCell::default(),
            keyboard: Cell::default(),
            locked: Cell::default(),
            fits: Cell::default(),
            focus: Cell::default(),
            selected: Cell::default(),
            stacks: RefCell::default(),
            changing: Cell::default(),
            nodes: RefCell::default(),
            theme: Cell::default(),
            language: RefCell::default(),
            is_rtl: Cell::default(),
            words: RefCell::default(),
            mode: Cell::default(),
            orientation: Cell::default(),
            aims: RefCell::default(),
            addresses: RefCell::default(),
            asking: RefCell::default(),
            shown: Cell::default(),
            dark: Cell::default(),
        }
    }

    fn apply(&'static self, op: Op) {
        match op {
            Op::Mode(mode) => {
                self.mode.set(mode);
                screen::apply_mode();
                later(screen::report);
            }
            Op::Language(language) => language::change(language),
            Op::Words(words) => {
                self.words.replace(words);
                later(|| self.refresh_bars());
            }
            Op::Orientation(orientation) => screen::turn(orientation),
            Op::Channels(_) => {}
            Op::Notify(id, notification) => notify::send(id, notification),
            Op::CancelNotification(id) => notify::cancel(id),
            Op::PushToken(id) => notify::push_address(id),
            Op::Theme(theme) => {
                self.theme.set(Some(theme));
                self.tint();
            }
            Op::Create(id, kind) => {
                self.nodes.borrow_mut().insert(id, Node::new(id, kind));
            }
            Op::Set(id, prop) => with_node(id, |node| node.set(prop)),
            Op::Insert {
                parent,
                child,
                index,
            } => {
                with_node(parent, |parent| {
                    with_node(child, |child| parent.insert(child, index))
                });
            }
            Op::Remove(id) => {
                with_node(id, |node| {
                    node.detach();
                    self.forget(node);
                });
            }
            Op::Rows(id, keys) => with_node(id, |node| node.set_rows(keys)),
            Op::Scroll(id, to) => self.scroll_to(id, to),
            Op::Tabs(tabs) => self.build_tabs(tabs),
            Op::Select(tab) => {
                self.selected.set(tab);
                later(|| self.show_pages());
            }
            Op::Title(tab, title) => {
                if let Some(stack) = self.stacks.borrow().get(tab)
                    && let Some(item) = stack.navigation.tabBarItem()
                {
                    let title = NSString::from_str(&title);
                    item.setTitle(Some(&title));
                    item.setAccessibilityLabel(Some(&title), self.mtm);
                }
            }
            Op::Badge(tab, text) => {
                if let Some(stack) = self.stacks.borrow().get(tab)
                    && let Some(item) = stack.navigation.tabBarItem()
                {
                    item.setBadgeValue(text.as_deref().map(NSString::from_str).as_deref());
                }
            }
            Op::Push { screen, full, .. } => {
                with_node(screen, |node| node.full.set(full));
                let screen = controller(screen);
                self.change_pages(|pages| pages.extend(screen));
            }
            Op::Replace { screen, .. } => {
                let screen = controller(screen);
                self.change_pages(|pages| {
                    let old = pages.pop().and_then(|old| node(old.view()?.tag() as Id));
                    let new = screen
                        .as_ref()
                        .and_then(|new| node(new.view()?.tag() as Id));
                    if let (Some(old), Some(new)) = (old, new) {
                        new.full.set(old.full.get());
                    }
                    pages.extend(screen);
                });
            }
            Op::Pop => self.change_pages(|pages| {
                pages.pop();
            }),
            Op::Panel(id, shape) => self.set_panel(Some(id), &shape),
            Op::ClosePanel => self.set_panel(None, &PanelShape::default()),
            Op::Alert(alert) => self.alert(alert, UIAlertControllerStyle::Alert),
            Op::Sheet(sheet) => self.alert(sheet, UIAlertControllerStyle::ActionSheet),
            Op::Toast(toast) => self.show_toast(toast),
            Op::Fetch(id, request) => net::fetch(id, request),
            Op::Abort(id) => net::abort(id),
            Op::Ask(id, permission) => device::ask(id, permission),
            Op::Check(id, permission) => device::check(id, permission),
            Op::Settings(id) => {
                let address = unsafe { UIApplicationOpenSettingsURLString };
                device::open_link(id, &address.to_string());
            }
            Op::Disk(id, disk) => disk::run(id, disk),
            Op::Pick(id, pick) => self.pick_files(id, pick),
            Op::Share(id, share) => self.share(id, share),
            Op::Copy(id, clip) => share::copy(id, clip),
            Op::Paste(id) => share::paste(id),
            Op::Photo(id, source) => device::photo(id, source),
            Op::Locate(id) => device::locate(id),
            Op::Link(id, address) => device::open_link(id, &address),
            Op::Focus(id) => {
                self.focus.set(id);
                later(move || match id {
                    Some(_) => self.focus_waiting(),
                    None => self.close_keyboard(),
                });
            }
            Op::Wait(id, milliseconds) => wait(id, milliseconds),
            Op::Call(id, name, input) => native::call(id, &name, &input),
            Op::Listen(id, name, input) => native::listen(id, &name, &input),
            Op::Unlisten(id) => native::stop(id),
            Op::Work(id, work) => drop(thread::spawn(move || {
                let result = work.run();
                later(move || natif_core::replied(id, Ok(result)));
            })),
        }
    }

    fn forget(&self, node: &Node) {
        self.nodes.borrow_mut().remove(&node.id);
        for child in node.children.borrow().iter() {
            self.forget(child);
        }
    }

    fn tint(&self) {
        if let (Some(window), Some(theme)) = (&*self.window.borrow(), self.theme.get()) {
            unsafe { window.setTintColor(Some(&style::color(theme.accent))) }
        }
    }

    fn build_tabs(&'static self, tabs: Vec<Tab>) {
        let stacks = tabs.iter().filter_map(|tab| {
            let navigation = UINavigationController::new(self.mtm);
            navigation.navigationBar().setPrefersLargeTitles(true);
            style::apply_to_bar(&navigation.navigationBar());
            let font = style::bar_font(10.0, Weight::Medium);
            let item = UITabBarItem::initWithTitle_image_selectedImage(
                UITabBarItem::alloc(self.mtm),
                Some(&NSString::from_str(&tab.title)),
                Some(&style::small_symbol(tab.icon)),
                None,
            );
            unsafe {
                navigation.setDelegate(Some(ProtocolObject::from_ref(&*self.events)));
                item.setTitleTextAttributes_forState(font.as_deref(), UIControlState::Normal);
                navigation.setTabBarItem(Some(&item));
            }
            let pages = vec![controller(tab.screen)?];
            Some(Stack { navigation, pages })
        });
        self.stacks.replace(stacks.collect());
        self.tabs.setTabBarHidden(tabs.len() < 2);
        let show = || {
            let stacks = self.stacks.borrow().clone();
            let roots: Vec<_> = stacks.iter().map(|stack| &**stack.navigation).collect();
            let roots = NSArray::from_slice(&roots);
            self.tabs.setViewControllers_animated(Some(&roots), false);
            self.show_pages();
        };
        match self.tabs.viewControllers() {
            Some(shown) if !shown.is_empty() => later(show),
            _ => show(),
        }
    }

    fn change_pages(&'static self, change: impl FnOnce(&mut Vec<Retained<UIViewController>>)) {
        if let Some(stack) = self.stacks.borrow_mut().get_mut(self.selected.get()) {
            change(&mut stack.pages);
        }
        self.changing.set(true);
        later(|| self.show_pages());
    }

    fn show_pages(&self) {
        self.changing.set(false);
        self.refresh_bars();
        let stacks = self.stacks.borrow().clone();
        for Stack { navigation, pages } in stacks {
            let pages = NSArray::from_retained_slice(&pages);
            if navigation.viewControllers() != pages {
                let window = navigation.viewIfLoaded().and_then(|view| view.window());
                navigation.setViewControllers_animated(&pages, window.is_some());
            }
        }
        self.tabs.setSelectedIndex(self.selected.get());
    }

    pub fn tab_selected(&self) {
        self.selected.set(self.tabs.selectedIndex());
        natif_core::selected(self.selected.get());
        later(|| app().focus_waiting());
    }

    pub fn page_shown(&self, navigation: &UINavigationController) {
        let shown = navigation.viewControllers().len();
        let mut popped = 0;
        for stack in self.stacks.borrow_mut().iter_mut() {
            if &*stack.navigation == navigation && !self.changing.get() {
                popped = stack.pages.len().saturating_sub(shown);
                stack.pages.truncate(shown);
            }
        }
        for _ in 0..popped {
            natif_core::popped();
        }
        if let Some(page) = navigation.topViewController() {
            self.dress(navigation, &page, false);
        }
        later(|| {
            app().focus_waiting();
            app().scroll_waiting();
            app().place_toast();
        });
    }

    pub fn avoid_keyboard(&self, keyboard: CGRect) {
        let height = self.window().map_or(0.0, |window| {
            let keyboard = window.convertRect_fromWindow(keyboard, None);
            UIView::bounds(&window).size.height - keyboard.origin.y
        });
        self.keyboard.set(height.max(0.0));
        self.place_toast();
        for stack in self.stacks.borrow().iter().chain(&*self.panel.borrow()) {
            let Some(view) = stack.navigation.viewIfLoaded() else {
                continue;
            };
            let covered = view.window().map_or(0.0, |window| {
                let keyboard = window.convertRect_fromWindow(keyboard, None);
                let keyboard = view.convertRect_fromView(keyboard, None);
                UIView::bounds(&view).size.height - keyboard.origin.y
            });
            let insets = UIEdgeInsets {
                top: 0.0,
                left: 0.0,
                bottom: (covered - view.safeAreaInsets().bottom).max(0.0),
                right: 0.0,
            };
            for page in &stack.pages {
                page.setAdditionalSafeAreaInsets(insets);
            }
        }
        later(|| app().reveal_focus());
    }

    pub fn reveal_focus(&self) {
        let focused = self.nodes.borrow().values().find_map(|node| {
            let inner = node.inner.borrow().clone();
            inner.filter(|inner| inner.isFirstResponder())
        });
        if let Some(field) = focused {
            self.reveal(&field);
        }
    }

    fn reveal(&self, field: &UIView) {
        let Some(page) = self.page() else {
            return;
        };
        if let Some(view) = page.viewIfLoaded() {
            view.layoutIfNeeded();
        }
        let scroll = page.contentScrollViewForEdge(NSDirectionalRectEdge::Bottom);
        if let Some(scroll) = scroll
            && field.isDescendantOfView(&scroll)
        {
            let frame = field.convertRect_toView(UIView::bounds(field), Some(&scroll));
            scroll.scrollRectToVisible_animated(frame, true);
        }
    }

    fn close_keyboard(&self) {
        if let Some(window) = self.window() {
            window.endEditing(true);
        }
    }

    pub fn focus_waiting(&self) {
        let Some(id) = self.focus.get() else {
            return;
        };
        let Some(node) = node(id) else {
            return self.focus.set(None);
        };
        let Some(page) = self.page() else {
            return;
        };
        let top = self.top();
        let is_moving = top.isBeingPresented()
            || top.isBeingDismissed()
            || self.modal.borrow().is_some()
            || page.transitionCoordinator().is_some();
        let Some(view) = page.viewIfLoaded().filter(|view| view.window().is_some()) else {
            return;
        };
        view.layoutIfNeeded();
        if is_moving || !node.view.isDescendantOfView(&view) {
            return;
        }
        self.focus.set(None);
        let inner = node.inner.borrow().clone();
        match inner.filter(|_| node.is_text_input()) {
            Some(inner) => drop(inner.becomeFirstResponder()),
            None => self.close_keyboard(),
        }
        self.reveal(&node.view);
    }

    #[cfg(feature = "live")]
    pub fn stacks(&self) -> Vec<Stack> {
        self.stacks.borrow().clone()
    }

    pub fn page(&self) -> Option<Retained<UIViewController>> {
        let (stacks, panel) = (self.stacks.borrow(), self.panel.borrow());
        let stack = panel.as_ref().or(stacks.get(self.selected.get()))?;
        stack.pages.last().cloned()
    }
}
