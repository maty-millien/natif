#![cfg(target_arch = "wasm32")]

mod icons;
#[cfg(feature = "live")]
mod live;
mod style;

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::sync::Arc;

use js_sys::{Array, Reflect, Uint8Array};
use natif_core::{
    Alert, Autofill, Capitals, Description, Device, DeviceKind, Edges, Format, Group, Host, Icon,
    Id, Input, Kind, Level, Locale, MenuItem, Mode, Moment, MomentKind, Network, Op, Orientation,
    Part, Prop, Request, Response, Role, SHIPPED, Span, Store, Swipe, System, Toast, Touch, View,
    Work,
};
use serde::Serialize;
use wasm_bindgen::{convert::FromWasmAbi, prelude::*};
use wasm_bindgen_futures::spawn_local;
use web_sys::*;

const PRELOAD: &str = "800px";
const PANEL: &str = "panel";
const APP_FILE: &str = "app:";

thread_local! {
    static OPENING: Cell<bool> = const { Cell::new(false) };
    static WANTED: Cell<Option<Id>> = const { Cell::new(None) };
    static FOCUSED: Cell<Option<Id>> = const { Cell::new(None) };
    static GROUPS: RefCell<HashMap<Id, Vec<Group>>> = RefCell::default();
    static WORDS: RefCell<HashMap<String, String>> = RefCell::default();
    static AGE: Cell<f64> = const { Cell::new(0.0) };
    static LEAVING: Cell<Option<bool>> = const { Cell::new(None) };
    static HAPPENED: Closure<dyn Fn(Id, bool, String)> = Closure::new(|id, ok, text| {
        spawn_local(async move { natif_core::happened(id, if ok { Ok(text) } else { Err(text) }) })
    });
    static POOL: DocumentFragment = document().create_document_fragment();
}

pub fn run<V: View + 'static>(app: fn() -> V) {
    natif_core::report(|level, text| {
        let text = text.into();
        match level {
            Level::Info => console::info_1(&text),
            Level::Warning => console::warn_1(&text),
            Level::Error | Level::Panic => console::error_1(&text),
        }
    });
    let Some(window) = window() else {
        return;
    };
    listen(&window, "resize", |_: Event| resized());
    listen(&window, "popstate", |_: Event| returned());
    listen(&window, "click", click);
    listen(&window, "keydown", keydown);
    listen(&window, "input", input);
    listen(&window, "compositionend", input);
    listen(&window, "focusin", |_: Event| follow_focus());
    listen(&window, "focusout", |_: Event| follow_focus());
    listen(&window, "pull", |event: Event| {
        natif_core::pulled(id(&target(&event)))
    });
    listen(&window, "cancel", |event: Event| {
        if target(&event).matches(".panel").unwrap() {
            event.prevent_default();
        }
    });
    listen(&window, "dismiss", |event: Event| {
        match target(&event).class_name() == PANEL {
            true => leave_panel(),
            false => target(&event).unchecked_into::<HtmlDialogElement>().close(),
        }
    });
    listen(&window, "toast", |event: CustomEvent| {
        let detail = Array::from(&event.detail());
        let number = |index| detail.get(index).as_f64().unwrap() as usize;
        natif_core::answered(number(0), number(1));
    });
    listen(&window, "visit", |event: CustomEvent| {
        natif_core::open(&event.detail().as_string().unwrap())
    });
    listen(&window, "swiped", |event: CustomEvent| {
        let index = event.detail().as_f64().unwrap() as usize;
        natif_core::swiped(id(&target(&event)), index);
    });
    listen(&window, "languagechange", |_: Event| {
        natif_core::located(Web.locale())
    });
    listen(&window, "dark", |_: Event| shaded());
    listen(&window, "double", |event: Event| {
        natif_core::double_tapped(id(&target(&event)))
    });
    listen(&window, "long", |event: Event| {
        natif_core::long_pressed(id(&target(&event)))
    });
    listen(&window, "touched", touched);
    listen(&window, "network", |_: Event| told());
    listen(&window, "visibilitychange", |_: Event| seen());
    listen(&window, "close", closed);
    listen(&window, "send", sent);

    #[cfg(feature = "live")]
    live::recall();
    let path = address();
    OPENING.set(true);
    natif_core::start(Web, app);
    shaded();
    told();
    seen();
    resized();
    open(&path);
    #[cfg(feature = "live")]
    natif_core::live::forget();
}

#[wasm_bindgen(js_namespace = natif)]
extern "C" {
    #[wasm_bindgen(catch)]
    async fn ask(permission: String) -> Result<JsValue, JsValue>;
    #[wasm_bindgen(catch)]
    async fn photo(source: String) -> Result<JsValue, JsValue>;
    #[wasm_bindgen(catch)]
    async fn locate() -> Result<JsValue, JsValue>;
    #[wasm_bindgen(catch)]
    async fn open_link(address: String) -> Result<JsValue, JsValue>;
    #[wasm_bindgen(catch)]
    async fn load(id: Id, request: String) -> Result<JsValue, JsValue>;
    fn abort(id: Id);
    #[wasm_bindgen(catch)]
    async fn check(permission: String) -> Result<JsValue, JsValue>;
    #[wasm_bindgen(catch)]
    async fn disk(action: String) -> Result<JsValue, JsValue>;
    #[wasm_bindgen(catch)]
    async fn choose(wanted: String) -> Result<JsValue, JsValue>;
    #[wasm_bindgen(catch)]
    async fn share(content: String) -> Result<JsValue, JsValue>;
    #[wasm_bindgen(catch)]
    async fn copy(clip: String) -> Result<JsValue, JsValue>;
    #[wasm_bindgen(catch)]
    async fn paste() -> Result<JsValue, JsValue>;
    fn network() -> String;
    fn device() -> JsValue;
    fn locale() -> JsValue;
    fn format(language: &str, region: &str, value: String) -> String;
    fn set_language(language: &str);
    fn describe_page(details: Option<String>);
    fn safe() -> Vec<f32>;
    fn set_mode(mode: &str);
    fn is_dark() -> bool;
    async fn wait(milliseconds: u32) -> JsValue;
    #[wasm_bindgen(catch)]
    async fn compute(module: JsValue, work: String) -> Result<JsValue, JsValue>;
    #[wasm_bindgen(catch)]
    async fn call(name: String, input: String) -> Result<JsValue, JsValue>;
    fn listen_native(id: Id, name: String, input: String, happened: &JsValue);
    fn stop(id: Id);
    fn enter(node: &Element, css: String);
    fn check_font(family: &str);
    fn show_image(node: &Element);
    fn show_file(image: &Element, address: &str);
    fn limit(field: &Element, composing: bool) -> bool;
    fn set_plan(image: &Element, plan: String);
    fn show_planned(image: &Element, source: &str);
    fn scroll(node: &Element, to: String);
    fn turn(orientation: &str);
    #[wasm_bindgen(catch)]
    async fn notify(notification: String) -> Result<JsValue, JsValue>;
    fn cancel_notification(id: Option<String>);
    fn show_toast(toast: String);
    fn place_toast();
    fn set_menu(button: &Element, menu: &Element);
    fn toggle_menu(button: &Element);
    fn close_menu();
    fn shape_panel(panel: &Element, shape: String, resize: Option<String>);
}

#[wasm_bindgen]
pub fn is_found(address: &str) -> bool {
    natif_core::is_found(address)
}

#[wasm_bindgen]
pub fn work(work: &str) -> String {
    let work: Work = serde_json::from_str(work).unwrap();
    work.run()
}

struct Web;

impl Host for Web {
    fn apply(&self, ops: Vec<Op>) {
        let mut pushed = false;
        let mut popped = false;
        let mut closed = false;
        let mut toast: Option<Toast> = None;
        for op in ops {
            match op {
                Op::Theme(theme) => {
                    let root = document().document_element().unwrap();
                    set(&root, "style", &style::theme(&theme));
                    theme.family.map(check_font);
                }
                Op::Language(language) => set_language(&language),
                Op::Words(words) => {
                    let words = words.into_iter();
                    WORDS.set(
                        words
                            .map(|(word, text)| (format!("{word:?}"), text))
                            .collect(),
                    );
                    speak(&document().document_element().unwrap());
                }
                Op::Mode(mode) => set_mode(match mode {
                    Mode::System => "",
                    Mode::Light => "light",
                    Mode::Dark => "dark",
                }),
                Op::Orientation(orientation) => turn(match orientation {
                    Orientation::Free => "",
                    Orientation::Portrait => "portrait",
                    Orientation::Landscape => "landscape",
                }),
                Op::Channels(_) => {}
                Op::Notify(id, notification) => reply(id, notify(json(&notification))),
                Op::CancelNotification(id) => cancel_notification(id),
                Op::PushToken(id) => reply(id, async { Err("unavailable".into()) }),
                Op::Scroll(id, to) => {
                    if let Some(node) = get(id) {
                        scroll(&node, json(&to));
                    }
                }
                Op::Create(id, kind) => create(id, kind),
                Op::Set(id, prop) => {
                    if let Some(node) = get(id) {
                        update(&node, prop);
                    }
                }
                Op::Insert {
                    parent,
                    child,
                    index,
                } => insert(&find(parent), &find(child), index),
                Op::Remove(id) => {
                    GROUPS.with_borrow_mut(|all| all.remove(&id));
                    if let Some(node) = get(id) {
                        popped |= node.matches(".stack > *").unwrap();
                        node.remove();
                    }
                }
                Op::Rows(id, keys) => rows(&find(id), &keys),
                Op::Tabs(tabs) => {
                    for (index, tab) in tabs.iter().enumerate() {
                        let link = append(&query("nav"), "a");
                        set(&link, "href", &tab.path);
                        link.set_inner_html(&format!(
                            "<i>{}</i><span></span>",
                            icons::svg(tab.icon)
                        ));
                        part(&link, "span").set_text_content(Some(&tab.title));
                        let stack = append(&query("#pages"), "div");
                        stack.set_class_name("stack");
                        push(&stack, tab.screen, &tab.path);
                        if index == 0 {
                            select(0);
                        }
                    }
                }
                Op::Title(tab, title) => {
                    let link = query("nav").children().item(tab as u32).unwrap();
                    part(&link, "span").set_text_content(Some(&title));
                }
                Op::Badge(tab, badge) => {
                    let link = query("nav").children().item(tab as u32).unwrap();
                    put(&link, "data-badge", badge.as_deref());
                }
                Op::Select(tab) => {
                    select(tab);
                    pushed = true;
                }
                Op::Push { screen, path, full } => {
                    push(&query(".active"), screen, &path);
                    mark(&find(screen), "data-full", full);
                    pushed = true;
                }
                Op::Replace { screen, path } => {
                    let stack = query(".active");
                    if stack.child_element_count() == 1 {
                        set(&query("nav [aria-current=page]"), "href", &path);
                    }
                    let is_full = stack
                        .last_element_child()
                        .unwrap()
                        .has_attribute("data-full");
                    push(&stack, screen, &path);
                    mark(&find(screen), "data-full", is_full);
                }
                Op::Pop => {}
                Op::Panel(screen, shape) => {
                    let panel = show_panel(&find(screen));
                    mark(&panel, "data-locked", shape.locked);
                    let resize = WORDS.with_borrow(|words| words.get("Resize").cloned());
                    shape_panel(&panel, json(&shape), resize);
                    pushed = true;
                }
                Op::ClosePanel => {
                    if let Some(panel) = panel() {
                        panel.close();
                        closed = true;
                    }
                }
                Op::Alert(alert) => show(alert, "alert"),
                Op::Sheet(alert) => show(alert, "alert sheet"),
                Op::Toast(new) => toast = Some(new),
                Op::Fetch(id, request) => spawn_local(async move {
                    let (answer, age) = fetch(id, request).await;
                    AGE.set(age);
                    natif_core::fetched(id, answer);
                    AGE.set(0.0);
                }),
                Op::Abort(id) => abort(id),
                Op::Ask(id, permission) => reply(id, ask(format!("{permission:?}"))),
                Op::Check(id, permission) => reply(id, check(format!("{permission:?}"))),
                Op::Settings(id) => reply(id, async { Err("unavailable".into()) }),
                Op::Disk(id, action) => reply(id, disk(json(&action))),
                Op::Pick(id, wanted) => reply(id, choose(json(&wanted))),
                Op::Share(id, content) => reply(id, share(json(&content))),
                Op::Copy(id, clip) => reply(id, copy(json(&clip))),
                Op::Paste(id) => reply(id, paste()),
                Op::Photo(id, source) => reply(id, photo(format!("{source:?}"))),
                Op::Locate(id) => reply(id, locate()),
                Op::Link(id, address) => reply(id, open_link(address)),
                Op::Focus(id) => {
                    WANTED.set(id);
                    if id.is_none() && focused_field().is_some() {
                        let field = document().active_element().unwrap();
                        field.unchecked_into::<HtmlElement>().blur().unwrap();
                    }
                }
                Op::Wait(id, milliseconds) => {
                    reply(id, async move { Ok(wait(milliseconds).await) })
                }
                Op::Call(id, name, input) => reply(id, call(name, input)),
                Op::Listen(id, name, input) => {
                    HAPPENED.with(|happened| listen_native(id, name, input, happened.as_ref()))
                }
                Op::Unlisten(id) => stop(id),
                Op::Work(id, work) => {
                    reply(id, compute(wasm_bindgen::module(), json(&work)));
                }
            }
        }
        if pushed || popped {
            navigated(popped);
        } else if closed {
            record(false);
        }
        focus_wanted();
        follow_focus();
        place_toast();
        toast.inspect(|toast| show_toast(json(toast)));
        if let Some(page) = document().query_selector(".active > :last-child").unwrap() {
            document().set_title(&part(&page, "h1").text_content().unwrap());
            describe_page(page.get_attribute("data-details"));
        }
    }

    fn load(&self, store: Store, key: &str) -> Option<String> {
        storage(store)?.get_item(key).ok()?
    }

    fn save(&self, store: Store, key: &str, value: Option<&str>) {
        let Some(storage) = storage(store) else {
            return;
        };
        let saved = match value {
            Some(value) => storage.set_item(key, value),
            None => storage.remove_item(key),
        };
        if let Err(error) = saved {
            console::warn_1(&error);
        }
    }

    fn device(&self) -> Device {
        let device = device();
        let text = |name| text(read(&device, name));
        Device {
            system: System::Web,
            system_version: text("version"),
            kind: match text("kind").as_str() {
                "phone" => DeviceKind::Phone,
                "tablet" => DeviceKind::Tablet,
                _ => DeviceKind::Computer,
            },
            model: text("model"),
            memory: read(&device, "memory").as_f64().map(|bytes| bytes as u64),
            id: text("id"),
            app_version: text("app_version"),
            app_build: text("app_build"),
        }
    }

    fn locale(&self) -> Locale {
        let locale = locale();
        let wanted = Array::from(&read(&locale, "wanted"));
        Locale {
            language: text(read(&locale, "language")),
            region: text(read(&locale, "region")),
            wanted: wanted.iter().map(text).collect(),
        }
    }

    fn now(&self) -> u64 {
        (js_sys::Date::now() - AGE.get()) as u64
    }

    fn format(&self, language: &str, value: Format) -> String {
        format(language, &self.locale().region, json(&value))
    }

    fn waker(&self) -> Arc<dyn Fn(Id) + Send + Sync> {
        Arc::new(|id| spawn_local(async move { natif_core::woken(id) }))
    }
}

fn reply(id: Id, answer: impl Future<Output = Result<JsValue, JsValue>> + 'static) {
    spawn_local(async move { natif_core::replied(id, answer.await.map(text).map_err(text)) });
}

fn text(value: JsValue) -> String {
    value.as_string().unwrap_or("unavailable".into())
}

fn json(value: &impl Serialize) -> String {
    serde_json::to_string(value).unwrap()
}

fn create(id: Id, kind: Kind) {
    let (tag, class, content) = match kind {
        Kind::Screen => ("section", "", include_str!("screen.html")),
        Kind::Action => ("button", "action", "<i></i>"),
        Kind::Col => ("div", "col", ""),
        Kind::Row => ("div", "row", ""),
        Kind::Layers => ("div", "layers", ""),
        Kind::Grid => ("div", "grid", ""),
        Kind::Text => ("p", "", ""),
        Kind::Button => ("button", "", "<i></i><span></span>"),
        Kind::Field | Kind::Date | Kind::Select | Kind::Checkbox | Kind::Radio | Kind::Segments => {
            ("div", "field", include_str!("field.html"))
        }
        Kind::Menu => ("button", "", "<i></i><span></span>"),
        Kind::Progress => ("progress", "", ""),
        Kind::Title => ("div", "title-view", ""),
        Kind::Toggle | Kind::Slider => ("input", "", ""),
        Kind::Native => ("div", "", ""),
        Kind::Image => ("img", "", ""),
        Kind::Icon => ("i", "", ""),
        Kind::Spinner => ("div", "spinner", ""),
        Kind::List => ("ul", "", ""),
    };
    let node = POOL.with(|pool| append(pool, tag));
    node.set_id(&id.to_string());
    node.set_class_name(class);
    node.set_inner_html(content);
    speak(&node);
    match kind {
        Kind::Screen => part(&node, "i").set_inner_html(&icons::svg(Icon::Back)),
        Kind::Toggle => {
            set(&node, "type", "checkbox");
            set(&node, "role", "switch");
        }
        Kind::Field | Kind::Date | Kind::Select | Kind::Checkbox | Kind::Radio | Kind::Segments => {
            let first = boxed(&node);
            match kind {
                Kind::Select => {
                    replace(&first, "select").set_inner_html("<option hidden></option>");
                }
                Kind::Date => {
                    set(&first, "type", "date");
                    mark(&node, "data-moment", true);
                }
                Kind::Checkbox => {
                    let label = replace(&first, "label");
                    label.set_class_name("check");
                    label.set_inner_html("<input type=checkbox><span></span>");
                }
                Kind::Radio | Kind::Segments => {
                    let group = replace(&first, "fieldset");
                    set(&group, "role", "radiogroup");
                    if kind == Kind::Segments {
                        group.set_class_name("segments");
                    }
                }
                _ => {}
            }
            let control = control(&node);
            part(&node, ".message").set_id(&message_id(&node));
            part(&node, ".hint").set_id(&format!("hint-{id}"));
            set(&control, "aria-describedby", &notes(&node));
        }
        Kind::Slider => set(&node, "type", "range"),
        Kind::Image => {
            set(&node, "alt", "");
            set(&node, "loading", "lazy");
        }
        Kind::Spinner => {
            set(&node, "role", "status");
            say(&node, "Loading");
        }
        _ => {}
    }
}

fn update(node: &Element, prop: Prop) {
    let control = &control(node);
    match prop {
        Prop::Text(text) => {
            let selector = ":scope > header > h1, :scope > span, .check > span";
            let holder = node.query_selector(selector).unwrap();
            let holder = holder.as_ref().unwrap_or(control);
            holder.set_text_content(Some(&text));
        }
        Prop::Value(value) if node.class_name() == "native" => set(node, "value", &value),
        Prop::Value(value) if node.has_attribute("data-moment") => {
            set(node, "data-value", &value);
            if moment(control) != value {
                write_moment(control, &value);
            }
        }
        Prop::Moment(moment) => set_moment(node, moment),
        Prop::Items(items) => {
            mark(node, "data-menu", true);
            set(node, "aria-haspopup", "menu");
            set_menu(node, &menu(node, &items));
        }
        Prop::Badge(badge) => {
            let node = match node.tag_name().as_str() {
                "IMG" | "INPUT" => &frame(node),
                _ => node,
            };
            put(node, "data-badge", badge.as_deref());
            explain(node);
        }
        Prop::Header(header) => {
            mark(node, "data-large", header.large);
            mark(node, "data-bare", header.hidden);
        }
        Prop::Loading(loading) => set_plan(control, json(&loading)),
        Prop::Groups(groups) => {
            GROUPS.with_borrow_mut(|all| all.insert(id(node), groups));
            let list = node.clone();
            spawn_local(async move { title_groups(&list) });
        }
        Prop::Swipes(swipes) => {
            write(node, "swipes", swipe_actions(node, &swipes));
            dress_row(node);
        }
        Prop::AtStart(at_start) => mark(node, "data-start", at_start),
        Prop::Guarded(guarded) => mark(node, "data-guarded", guarded),
        Prop::Value(value) => {
            fill(&part(control, "[type=search]"), value);
            count(node);
        }
        Prop::Spans(spans) => write_spans(control, spans),
        Prop::Link(address) => set(&link(node), "href", &address),
        Prop::Details(details) => set(node, "data-details", &json(&details)),
        Prop::Capitals(capitals) => set(
            control,
            "autocapitalize",
            match capitals {
                Capitals::Never => "none",
                Capitals::Sentences => "sentences",
                Capitals::Words => "words",
                Capitals::All => "characters",
            },
        ),
        Prop::Correction(corrects) => {
            set(control, "autocorrect", if corrects { "on" } else { "off" });
            set(control, "spellcheck", &corrects.to_string());
        }
        Prop::ReturnKey(key) => {
            set(control, "enterkeyhint", &format!("{key:?}").to_lowercase());
        }
        Prop::MaxLength(max) => {
            set(control, "data-max", &max.to_string());
            count(node);
        }
        Prop::Counter(counter) => {
            mark(node, "data-counter", counter);
            count(node);
        }
        Prop::Help(help) => {
            set(node, "data-help", &help);
            if !node.has_attribute("data-wrong") {
                part(node, ".message").set_text_content(Some(&help));
            }
        }
        Prop::Error(error) => {
            mark(node, "data-wrong", error.is_some());
            set(control, "aria-invalid", &error.is_some().to_string());
            let message = error.or_else(|| node.get_attribute("data-help"));
            part(node, ".message").set_text_content(message.as_deref());
        }
        Prop::Refreshable(refreshable) => {
            mark(node, "data-refreshable", refreshable);
        }
        Prop::Refreshing(refreshing) => {
            mark(node, "data-refreshing", refreshing);
        }
        Prop::Number(value) => fill(control, value.to_string()),
        Prop::Range { min, max, step } => {
            set(control, "min", &min.to_string());
            set(control, "max", &max.to_string());
            let step = (step > 0.0).then(|| step.to_string());
            set(control, "step", step.as_deref().unwrap_or("any"));
        }
        Prop::Enter(style) if boxed(node) != *node => {
            let (around, inside) = style::field(&style);
            enter(node, around);
            enter(&boxed(node), inside);
        }
        Prop::Enter(style) => enter(node, style::css(&style, false)),
        Prop::Placeholder(text) => {
            set(control, "placeholder", &text);
            if control.tag_name() == "SELECT" {
                part(control, "option").set_text_content(Some(&text));
            }
            if !control.has_attribute("aria-label") {
                set(control, "aria-label", &text);
            }
        }
        Prop::Options(labels) if control.tag_name() == "FIELDSET" => {
            for text in labels {
                let label = append(control, "label");
                label.set_class_name("check");
                label.set_inner_html("<input type=radio><span></span>");
                set(
                    &part(&label, "input"),
                    "name",
                    &format!("choice-{}", node.id()),
                );
                part(&label, "span").set_text_content(Some(&text));
            }
        }
        Prop::Choice(choice) if control.tag_name() == "FIELDSET" => {
            let labels = control.children();
            for index in 0..labels.length() {
                let radio = part(&labels.item(index).unwrap(), "input");
                write(&radio, "checked", choice == Some(index as usize));
            }
        }
        Prop::Options(labels) => {
            for label in labels {
                append(control, "option").set_text_content(Some(&label));
            }
        }
        Prop::Choice(choice) => write(
            control,
            "selectedIndex",
            choice.map_or(0, |index| index as u32 + 1),
        ),
        Prop::Native(name) => {
            let tag = format!("natif-{}", name.to_lowercase());
            if window().unwrap().custom_elements().get(&tag).is_undefined() {
                console::error_1(&format!("No web component is named <{tag}>").into());
            }
            let native = replace(node, &tag);
            native.set_id(&node.id());
            native.set_class_name("native");
        }
        Prop::Input(input) => {
            let (kind, keyboard) = match input {
                Input::Multiline => {
                    let area = replace(control, "textarea");
                    set(&area, "aria-describedby", &notes(node));
                    return;
                }
                Input::Email => ("email", "email"),
                Input::Password => ("password", "text"),
                Input::Number => ("text", "decimal"),
                Input::Url => ("url", "url"),
                Input::Text => ("text", "text"),
                Input::Phone => ("tel", "tel"),
                Input::Whole | Input::Code => ("text", "numeric"),
            };
            set(control, "type", kind);
            set(control, "inputmode", keyboard);
            match input {
                Input::Phone => set(control, "autocomplete", "tel"),
                Input::Code => set(control, "autocomplete", "one-time-code"),
                Input::Whole => set(control, "data-whole", ""),
                _ => {}
            }
        }
        Prop::On(on) => write(control, "checked", on),
        Prop::Enabled(enabled) => {
            write(control, "disabled", !enabled);
            if control.tag_name() == "A" {
                mark(control, "inert", !enabled);
            }
        }
        Prop::Source(source) if read(control, "plan").is_truthy() => {
            show_planned(control, &source);
        }
        Prop::Source(source) => match source.strip_prefix(SHIPPED) {
            Some(name) => {
                control.remove_attribute("src").unwrap();
                set(control, "data-image", name);
                show_image(control);
            }
            None => {
                control.remove_attribute("data-image").unwrap();
                control.remove_attribute("srcset").unwrap();
                if source.starts_with(APP_FILE) {
                    control.remove_attribute("src").unwrap();
                    show_file(control, &source);
                } else {
                    set(control, "src", &source);
                }
            }
        },
        Prop::Icon(icon) => part(node, "i").set_inner_html(&icons::svg(icon)),
        Prop::Label(label) => match control.tag_name().as_str() {
            "IMG" => set(control, "alt", &label),
            "I" => {
                set(control, "aria-label", &label);
                describe(control);
            }
            _ => {
                control.remove_attribute("data-word").unwrap();
                set(control, "aria-label", &label);
            }
        },
        Prop::Search(placeholder) => {
            let search = part(node, "[type=search]");
            write(&search, "hidden", placeholder.is_none());
            match placeholder {
                Some(placeholder) => set(&search, "placeholder", &placeholder),
                None => fill(&search, String::new()),
            }
        }
        Prop::Scrolls(scrolls) => {
            let classes = node.class_list();
            classes.toggle_with_force("fixed", !scrolls).unwrap();
            classes.toggle_with_force("scrolls", scrolls).unwrap();
            let lists = node.get_elements_by_tag_name("ul");
            (0..lists.length())
                .filter_map(|index| lists.item(index))
                .for_each(observe);
        }
        Prop::Tappable(tappable) => {
            mark(node, "data-tap", tappable);
            put(node, "tabindex", tappable.then_some("0"));
            describe(node);
        }
        Prop::DoubleTappable(tappable) => mark(node, "data-double", tappable),
        Prop::LongPressable(pressable) => mark(node, "data-long", pressable),
        Prop::Watched(watched) => mark(node, "data-watched", watched),
        Prop::Selectable(selectable) => mark(node, "data-selectable", selectable),
        Prop::Autofill(autofill) => set(
            control,
            "autocomplete",
            match autofill {
                Autofill::Username => "username",
                Autofill::Password => "current-password",
                Autofill::NewPassword => "new-password",
                Autofill::Name => "name",
                Autofill::FirstName => "given-name",
                Autofill::LastName => "family-name",
                Autofill::Email => "email",
                Autofill::Phone => "tel",
                Autofill::Street => "address-line1",
                Autofill::City => "address-level2",
                Autofill::PostalCode => "postal-code",
                Autofill::Country => "country-name",
                Autofill::Code => "one-time-code",
            },
        ),
        Prop::Described(description) => {
            write_description(node, control, description);
            describe(control);
        }
        Prop::Grouped(grouped) => {
            mark(node, "data-grouped", grouped);
            describe(node);
        }
        Prop::Unread(unread) => put(node, "aria-hidden", unread.then_some("true")),
        Prop::TestId(name) => set(node, "data-testid", &name),
        Prop::Style(style) => {
            let first = boxed(node);
            if first != *node {
                let (around, inside) = style::field(&style);
                set(node, "style", &around);
                set(&first, "style", &inside);
            } else {
                let css = style::css(&style, is_button(node));
                set(&part(node, "main"), "style", &css);
            }
            style.family.map(check_font);
            mark(node, "data-pinned", style.pinned);
            match style::position(&style) {
                Some((x, y)) => {
                    set(node, "data-x", x);
                    set(node, "data-y", y);
                }
                None => {
                    node.remove_attribute("data-x").unwrap();
                    node.remove_attribute("data-y").unwrap();
                }
            }
        }
    }
}

fn boxed(node: &Element) -> Element {
    let inside = node.first_element_child();
    inside
        .filter(|_| ["field", "framed"].contains(&node.class_name().as_str()))
        .unwrap_or_else(|| node.clone())
}

fn control(node: &Element) -> Element {
    let first = boxed(node);
    match first.tag_name().as_str() {
        "LABEL" => part(&first, "input"),
        _ => first,
    }
}

fn is_button(node: &Element) -> bool {
    node.tag_name() == "BUTTON" || node.class_name() == "button"
}

fn link(node: &Element) -> Element {
    let node = match node.tag_name().as_str() {
        "A" => return node.clone(),
        "IMG" | "INPUT" | "I" | "P" => &frame(node),
        _ => node,
    };
    let link = document().create_element("a").unwrap();
    for name in node.get_attribute_names() {
        let name = text(name);
        put(&link, &name, node.get_attribute(&name).as_deref());
    }
    if node.tag_name() == "BUTTON" {
        link.set_class_name("button");
    }
    while let Some(child) = node.first_child() {
        link.append_child(&child).unwrap();
    }
    node.replace_with_with_node_1(&link).unwrap();
    describe(&link);
    link
}

fn speak(root: &Element) {
    let nodes = root.query_selector_all("[data-word]").unwrap();
    for index in 0..nodes.length() {
        let node: Element = nodes.item(index).unwrap().unchecked_into();
        say(&node, &node.get_attribute("data-word").unwrap());
    }
}

fn say(node: &Element, word: &str) {
    set(node, "data-word", word);
    WORDS.with_borrow(|words| put(node, "aria-label", words.get(word).map(String::as_str)));
}

fn frame(node: &Element) -> Element {
    let frame = document().create_element("div").unwrap();
    frame.set_class_name("framed");
    node.replace_with_with_node_1(&frame).unwrap();
    frame.append_child(node).unwrap();
    for name in [
        "id",
        "data-tap",
        "tabindex",
        "data-double",
        "data-long",
        "data-watched",
        "data-testid",
        "data-pinned",
        "data-x",
        "data-y",
    ] {
        put(&frame, name, node.get_attribute(name).as_deref());
        node.remove_attribute(name).unwrap();
    }
    let css = node.get_attribute("style").unwrap_or_default();
    let (around, inside) = style::split(&css);
    set(&frame, "style", &around);
    set(node, "style", &inside);
    describe(&frame);
    describe(node);
    frame
}

fn moment_inputs(control: &Element) -> Vec<Element> {
    match control.tag_name().as_str() {
        "FIELDSET" => {
            let inputs = control.children();
            (0..inputs.length())
                .filter_map(|index| inputs.item(index))
                .collect()
        }
        _ => vec![control.clone()],
    }
}

fn moment(control: &Element) -> String {
    let inputs = moment_inputs(control);
    let values: Vec<String> = inputs
        .iter()
        .filter(|input| !input.matches(":out-of-range").unwrap())
        .filter_map(|input| read(input, "value").as_string())
        .filter(|value| !value.is_empty())
        .collect();
    match values.len() == inputs.len() && values.is_sorted() {
        true => values.join("/"),
        false => String::new(),
    }
}

fn write_moment(control: &Element, value: &str) {
    let mut values = value.split('/');
    for input in moment_inputs(control) {
        fill(&input, values.next().unwrap_or_default().into());
    }
}

fn set_moment(node: &Element, moment: Moment) {
    let kind = match moment.kind {
        MomentKind::Time => "time",
        MomentKind::DateTime => "datetime-local",
        MomentKind::Date | MomentKind::DateRange => "date",
    };
    let mut control = control(node);
    let mut is_new = control.get_attribute("type").is_some_and(|old| old != kind);
    if moment.kind == MomentKind::DateRange && control.tag_name() == "INPUT" {
        let notes = control.get_attribute("aria-describedby");
        control = replace(&control, "fieldset");
        control.set_class_name("range");
        is_new = true;
        put(&control, "aria-describedby", notes.as_deref());
        control.set_inner_html("<input data-word=Start><input data-word=End>");
        speak(&control);
    }
    for input in moment_inputs(&control) {
        set(&input, "type", kind);
        put(&input, "min", moment.min.as_deref());
        put(&input, "max", moment.max.as_deref());
    }
    if is_new {
        write_moment(
            &control,
            &node.get_attribute("data-value").unwrap_or_default(),
        );
    }
}

fn menu(button: &Element, items: &[MenuItem]) -> Element {
    let menu = document().create_element("div").unwrap();
    menu.set_class_name("menu");
    set(&menu, "role", "menu");
    set(&menu, "data-owner", &button.id());
    add_items(&menu, items);
    menu
}

fn add_items(menu: &Element, items: &[MenuItem]) {
    for item in items {
        let button = append(menu, "button");
        button.set_inner_html("<i></i><span></span><i></i>");
        part(&button, "span").set_text_content(Some(&item.title));
        if let Some(icon) = item.icon {
            part(&button, "i").set_inner_html(&icons::svg(icon));
        }
        set(&button, "data-index", &item.index.to_string());
        mark(&button, "data-danger", item.danger);
        write(&button, "disabled", !item.enabled);
        let end = part(&button, "i:last-child");
        if item.items.is_empty() {
            set(
                &button,
                "role",
                if item.checked {
                    "menuitemcheckbox"
                } else {
                    "menuitem"
                },
            );
            if item.checked {
                set(&button, "aria-checked", "true");
                end.set_inner_html(&icons::svg(Icon::Check));
            }
        } else {
            set(&button, "role", "menuitem");
            set(&button, "aria-expanded", "false");
            end.set_inner_html(&icons::svg(Icon::Down));
            let group = append(menu, "div");
            set(&group, "role", "group");
            set(&group, "aria-label", &item.title);
            mark(&group, "hidden", true);
            add_items(&group, &item.items);
        }
    }
}

fn explain(node: &Element) {
    let texts = ["data-badge", "data-hint"].map(|name| node.get_attribute(name));
    let texts: Vec<_> = texts.into_iter().flatten().collect();
    let text = texts.join(", ");
    put(
        node,
        "aria-description",
        Some(text.as_str()).filter(|text| !text.is_empty()),
    );
}

fn write_description(node: &Element, control: &Element, description: Description) {
    let Description {
        part: kind,
        hint,
        value,
        selected,
        expanded,
    } = description;
    let text = |on: Option<bool>| on.map(|on| on.to_string());
    let role = kind.map(|kind| match kind {
        Part::Button => "button",
        Part::Link => "link",
        Part::Heading => "heading",
        Part::Image => "img",
        Part::Checkbox => "checkbox",
        Part::Tab => "tab",
    });
    put(control, "data-part", role);
    put(control, "data-selected", text(selected).as_deref());
    put(control, "aria-expanded", text(expanded).as_deref());
    let is_slider = control.matches("[type=range]").unwrap();
    put(
        control,
        "aria-valuetext",
        value.as_deref().filter(|_| is_slider),
    );
    let more = [value.filter(|_| !is_slider), hint];
    let more = more.into_iter().flatten().collect::<Vec<_>>().join(", ");
    let more = Some(more.as_str()).filter(|more| !more.is_empty());
    if node == control {
        put(node, "data-hint", more);
        explain(node);
    } else {
        part(node, ".hint").set_text_content(more);
    }
}

fn describe(node: &Element) {
    let default = match node.tag_name().as_str() {
        "INPUT" if node.matches("[role=switch]").unwrap() => Some("switch"),
        "I" if node.has_attribute("aria-label") => Some("img"),
        "BUTTON" | "A" => None,
        _ if node.class_name() == "spinner" => Some("status"),
        _ if node.has_attribute("data-tap") => Some("button"),
        _ if node.has_attribute("data-grouped") => Some("text group"),
        _ => None,
    };
    let default = match node.has_attribute("data-tap") {
        true if node.tag_name() == "A" => None,
        true => default.filter(|role| *role != "img").or(Some("button")),
        false => default,
    };
    let chosen = node.get_attribute("data-part");
    let role = chosen.as_deref().or(default);
    put(node, "role", role);
    put(
        node,
        "aria-level",
        role.filter(|role| *role == "heading").map(|_| "2"),
    );
    let native = match node.tag_name().as_str() {
        "BUTTON" => Some("button"),
        "A" => Some("link"),
        _ => None,
    };
    let state = match role.or(native) {
        Some("button") => "aria-pressed",
        Some("checkbox" | "switch") => "aria-checked",
        Some("link") => "aria-current",
        _ => "aria-selected",
    };
    let selected = node.get_attribute("data-selected");
    for name in [
        "aria-pressed",
        "aria-checked",
        "aria-current",
        "aria-selected",
    ] {
        put(node, name, selected.as_deref().filter(|_| name == state));
    }
}

fn message_id(field: &Element) -> String {
    format!("message-{}", field.id())
}

fn notes(field: &Element) -> String {
    format!("hint-{} {}", field.id(), message_id(field))
}

fn count(field: &Element) {
    if !field.has_attribute("data-counter") {
        return;
    }
    let control = control(field);
    let count = read(&control, "value").as_string().unwrap().chars().count();
    let text = match control.get_attribute("data-max") {
        Some(max) => format!("{count}/{max}"),
        None => count.to_string(),
    };
    part(field, ".counter").set_text_content(Some(&text));
}

fn write_spans(paragraph: &Element, spans: Vec<Span>) {
    let old = paragraph.children();
    for index in (spans.len() as u32..old.length()).rev() {
        old.item(index).unwrap().remove();
    }
    for (index, span) in spans.into_iter().enumerate() {
        let node = old
            .item(index as u32)
            .unwrap_or_else(|| append(paragraph, "span"));
        node.set_text_content(Some(&span.text));
        if let Some(icon) = span.icon {
            append(&node, "i").set_inner_html(&icons::svg(icon));
        }
        set(&node, "style", &style::css(&span.style, false));
        span.style.family.map(check_font);
        if span.tappable {
            set(&node, "data-span", &index.to_string());
            set(&node, "data-tap", "");
            set(&node, "role", "button");
            set(&node, "tabindex", "0");
        } else {
            for name in ["data-span", "data-tap", "role", "tabindex"] {
                node.remove_attribute(name).unwrap();
            }
        }
    }
}

fn fill(field: &Element, value: String) {
    if read(field, "value") != value {
        write(field, "value", value);
    }
}

fn replace(node: &Element, tag: &str) -> Element {
    let new = document().create_element(tag).unwrap();
    node.replace_with_with_node_1(&new).unwrap();
    new
}

fn insert(parent: &Element, child: &Element, index: usize) {
    let Some(header) = parent.query_selector(":scope > header").unwrap() else {
        return place(parent, child, index);
    };
    let [starts, title, actions] =
        [".starts", ".title", ".actions"].map(|name| part(&header, name));
    let holder = match child.class_name().as_str() {
        "action" if child.has_attribute("data-start") => &starts,
        "action" => &actions,
        "title-view" => &title,
        _ => {
            let above = [&starts, &title, &actions].map(|part| part.child_element_count());
            let above = above.iter().sum::<u32>() as usize;
            return place(&part(parent, "main"), child, index - above);
        }
    };
    holder.append_child(child).unwrap();
}

fn place(parent: &Element, child: &Element, index: usize) {
    let next = parent.children().item(index as u32);
    if next.as_ref() != Some(child) {
        parent.insert_before(child, next.as_deref()).unwrap();
    }
}

fn list_rows(list: &Element) -> Array {
    let children = Array::from(&list.children());
    children.filter(&mut |child, _, _| {
        let child: Element = child.unchecked_into();
        child.has_attribute("data-key")
    })
}

fn remove_titles(list: &Element) {
    while let Some(title) = list.query_selector(":scope > .group").unwrap() {
        title.remove();
    }
}

fn title_groups(list: &Element) {
    remove_titles(list);
    let groups = GROUPS.with_borrow(|all| all.get(&id(list)).cloned());
    let rows = list_rows(list);
    for Group { title: text, start } in groups.unwrap_or_default() {
        let Ok(row) = rows.get(start as u32).dyn_into::<Element>() else {
            continue;
        };
        let title = document().create_element("li").unwrap();
        title.set_class_name("group");
        let heading = append(&title, "p");
        set(&heading, "role", "heading");
        set(&heading, "aria-level", "2");
        heading.set_text_content(Some(&text));
        list.insert_before(&title, Some(&row)).unwrap();
    }
}

fn swipe_actions(row: &Element, swipes: &[Swipe]) -> Element {
    let holder = document().create_element("div").unwrap();
    for class in ["swipes start", "swipes end"] {
        let strip = append(&holder, "div");
        strip.set_class_name(class);
        set(&strip, "aria-hidden", "true");
    }
    let mut items = vec![];
    for (index, swipe) in swipes.iter().enumerate() {
        let side = if swipe.at_start { ".start" } else { ".end" };
        let button = append(&part(&holder, side), "button");
        set(&button, "tabindex", "-1");
        set(&button, "data-index", &index.to_string());
        set(&button, "style", &style::filled(swipe.color));
        button.set_inner_html(&format!("<i>{}</i><span></span>", icons::svg(swipe.icon)));
        part(&button, "span").set_text_content(Some(&swipe.title));
        items.push(MenuItem {
            index,
            title: swipe.title.clone(),
            icon: Some(swipe.icon),
            danger: false,
            enabled: true,
            checked: false,
            items: vec![],
        });
    }
    if !items.is_empty() {
        let more = append(&holder, "button");
        more.set_class_name("more");
        say(&more, "Actions");
        set(&more, "aria-haspopup", "menu");
        mark(&more, "data-menu", true);
        more.set_inner_html(&format!("<i>{}</i>", icons::svg(Icon::More)));
        let menu = menu(row, &items);
        mark(&menu, "data-swipes", true);
        set_menu(&more, &menu);
    }
    holder
}

fn dress_row(content: &Element) {
    let Some(row) = content
        .parent_element()
        .filter(|row| row.tag_name() == "LI")
    else {
        return;
    };
    while let Some(old) = content.next_element_sibling() {
        old.remove();
    }
    if let Ok(holder) = read(content, "swipes").dyn_into::<Element>() {
        content.remove_attribute("style").unwrap();
        mark(&row, "data-swipes", holder.child_element_count() > 2);
        while let Some(part) = holder.first_element_child() {
            row.append_child(&part).unwrap();
        }
    }
}

fn rows(list: &Element, keys: &[u64]) {
    remove_titles(list);
    let children = list.children();
    let mut old: HashMap<String, Element> = (0..children.length())
        .filter_map(|index| children.item(index))
        .map(|row| (row.get_attribute("data-key").unwrap(), row))
        .collect();
    for (index, key) in keys.iter().enumerate() {
        let key = key.to_string();
        let row = old.remove(&key).unwrap_or_else(|| {
            let row = document().create_element("li").unwrap();
            set(&row, "data-key", &key);
            row
        });
        place(list, &row, index);
    }
    for row in old.into_values() {
        row.remove();
        if let Some(content) = row.first_element_child() {
            POOL.with(|pool| pool.append_child(&content)).unwrap();
            spawn_local(async move { natif_core::free_row(id(&content)) });
        }
    }
    title_groups(list);
    observe(list.clone());
}

fn observe(list: Element) {
    spawn_local(async move { watch(&list) });
}

fn watch(list: &Element) {
    let build = |entries: Array, observer: IntersectionObserver| {
        for entry in entries {
            let entry: IntersectionObserverEntry = entry.unchecked_into();
            let row = entry.target();
            if let Some(list) = row.parent_element().filter(|_| entry.is_intersecting()) {
                observer.unobserve(&row);
                let index = list_rows(&list).index_of(&row, 0);
                let content = find(natif_core::row(id(&list), index as usize));
                row.append_child(&content).unwrap();
                dress_row(&content);
                focus_wanted();
            }
        }
    };
    let build = Closure::<dyn Fn(Array, IntersectionObserver)>::new(build).into_js_value();
    let options = IntersectionObserverInit::new();
    let is_fixed = list.closest(".fixed").unwrap().is_some();
    let page = list.closest("main").unwrap();
    options.set_root(if is_fixed { Some(list) } else { page.as_ref() });
    options.set_root_margin(PRELOAD);
    let observer = IntersectionObserver::new_with_options(build.unchecked_ref(), &options).unwrap();
    let rows = list.children();
    (0..rows.length())
        .filter_map(|index| rows.item(index))
        .filter(|row| row.first_element_child().is_none())
        .for_each(|row| observer.observe(&row));
    if let Ok(old) = read(list, "observer").dyn_into::<IntersectionObserver>() {
        old.disconnect();
    }
    write(list, "observer", observer);
}

fn push(stack: &Element, screen: Id, path: &str) {
    let screen = find(screen);
    set(&screen, "data-path", path);
    write(&screen, "born", js_sys::Date::now());
    stack.append_child(&screen).unwrap();
}

fn select(tab: usize) {
    let (links, stacks) = (query("nav").children(), query("#pages").children());
    for index in 0..links.length() {
        let (link, stack) = (links.item(index).unwrap(), stacks.item(index).unwrap());
        let active = index as usize == tab;
        set(&link, "aria-current", if active { "page" } else { "false" });
        stack
            .class_list()
            .toggle_with_force("active", active)
            .unwrap();
    }
}

fn open(path: &str) {
    OPENING.set(true);
    natif_core::open(path);
    OPENING.set(false);
    navigated(true);
}

fn returned() {
    if let Some(replace) = LEAVING.take() {
        record(replace);
    } else if let Some(panel) = panel() {
        if panel.has_attribute("data-locked") || guarded().is_some() {
            record(false);
            leave_panel();
        } else {
            panel.close();
        }
    } else if guarded().is_some() {
        record(false);
        natif_core::leaving();
    } else {
        open(&address());
    }
}

fn guarded() -> Option<Element> {
    let page = panel().map_or_else(|| query(".active > :last-child"), Element::from);
    let screen = page.closest("section").unwrap();
    screen
        .or_else(|| page.query_selector("section").unwrap())
        .filter(|screen| screen.has_attribute("data-guarded"))
}

fn leave_panel() {
    let Some(panel) = panel().filter(|panel| !panel.has_attribute("data-locked")) else {
        return;
    };
    match guarded() {
        Some(_) => natif_core::leaving(),
        None => panel.close(),
    }
}

fn navigated(replace: bool) {
    if OPENING.get() {
        return;
    }
    record(replace);
    let focus = FocusOptions::new();
    focus.set_prevent_scroll(true);
    let page = panel().map_or_else(|| query(".active > :last-child"), Element::from);
    part(&page, "h1")
        .unchecked_into::<HtmlElement>()
        .focus_with_options(&focus)
        .unwrap();
    focus_wanted();
}

fn focus_wanted() {
    if OPENING.get() {
        return;
    }
    let wanted = WANTED.get().map(|id| id.to_string());
    if let Some(field) = wanted.and_then(|id| document().get_element_by_id(&id)) {
        WANTED.set(None);
        let control = match control(&field) {
            group if group.tag_name() == "FIELDSET" => part(&group, "input"),
            control => control,
        };
        let control: HtmlElement = control.unchecked_into();
        control.focus().unwrap();
    }
}

fn focused_field() -> Option<Id> {
    let field = document().active_element()?.closest(".field").unwrap()?;
    Some(id(&field))
}

fn follow_focus() {
    spawn_local(async {
        let new = focused_field();
        let old = FOCUSED.replace(new);
        if old != new {
            old.inspect(|old| natif_core::focused(*old, false));
            new.inspect(|new| natif_core::focused(*new, true));
        }
    });
}

fn record(replace: bool) {
    if let Some(leaving) = LEAVING.get() {
        return LEAVING.set(Some(leaving || replace));
    }
    let history = window().unwrap().history().unwrap();
    let trail = history.state().unwrap().as_string().unwrap_or_default();
    let on_panel = trail == PANEL;
    let leave = |steps: usize, replace: bool| {
        LEAVING.set(Some(replace));
        history.go_with_delta(-(steps as i32)).unwrap();
    };
    if on_panel && panel().is_none() {
        return leave(1, replace);
    }
    let page = query(".active > :last-child");
    let path = page.get_attribute("data-path").unwrap();
    let current = address();
    if path != current {
        let longer = format!("{trail} {current}");
        let steps_to = |path: &str| longer.rsplit(' ').position(|earlier| earlier == path);
        let under = || page.previous_element_sibling()?.get_attribute("data-path");
        let steps = match replace {
            true => steps_to(&path).or_else(|| steps_to(&under()?)),
            false => Some(0),
        };
        match steps {
            Some(0) => history.push_state_with_url(&longer.into(), "", Some(&path)),
            Some(steps) => return leave(steps, false),
            None => history.replace_state_with_url(&trail.into(), "", Some(&path)),
        }
        .unwrap();
    }
    if panel().is_some() && !on_panel {
        history.push_state(&PANEL.into(), "").unwrap();
    }
}

fn address() -> String {
    let location = window().unwrap().location();
    location.pathname().unwrap() + &location.search().unwrap()
}

fn resized() {
    let window = window().unwrap();
    let points = |size: JsValue| size.as_f64().unwrap() as f32;
    let safe = safe();
    natif_core::resized(natif_core::Window {
        width: points(window.inner_width().unwrap()),
        height: points(window.inner_height().unwrap()),
        safe: Edges {
            top: safe[0],
            end: safe[1],
            bottom: safe[2],
            start: safe[3],
        },
        density: window.device_pixel_ratio() as f32,
    });
}

fn click(event: MouseEvent) {
    let Some(target) = own_target(&event) else {
        return;
    };
    if let Some(link) = target.closest("nav a").unwrap() {
        if opens_apart(&event) {
            return;
        }
        event.prevent_default();
        let tab = Array::from(&query("nav").children()).index_of(&link, 0) as usize;
        select(tab);
        navigated(false);
        natif_core::selected(tab);
    } else if target.closest(".back").unwrap().is_some() {
        match panel() {
            Some(_) => leave_panel(),
            None if guarded().is_some() => natif_core::leaving(),
            None => natif_core::popped(),
        }
    } else if let Some(item) = target.closest(".menu button").unwrap() {
        if item.has_attribute("aria-expanded") {
            let group = item.next_element_sibling().unwrap();
            let opens = group.has_attribute("hidden");
            mark(&group, "hidden", !opens);
            set(&item, "aria-expanded", &opens.to_string());
        } else {
            let menu = item.closest(".menu").unwrap().unwrap();
            let number = |node: &Element, name| node.get_attribute(name).unwrap().parse().unwrap();
            let (owner, index) = (number(&menu, "data-owner"), number(&item, "data-index"));
            close_menu();
            match menu.has_attribute("data-swipes") {
                true => natif_core::swiped(owner, index),
                false => natif_core::chosen(owner, index),
            }
        }
    } else if let Some(button) = target.closest("[data-menu]").unwrap() {
        toggle_menu(&button);
    } else if let Some(node) = target.closest("button[id], [data-tap]").unwrap() {
        match node.get_attribute("data-span") {
            Some(index) => {
                let paragraph = node.closest("[id]").unwrap().unwrap();
                natif_core::chosen(id(&paragraph), index.parse().unwrap());
            }
            None if node.tag_name() == "A" && opens_apart(&event) => {}
            None => {
                if node.tag_name() == "A" {
                    event.prevent_default();
                }
                natif_core::tap(id(&node));
            }
        }
    }
}

fn opens_apart(event: &MouseEvent) -> bool {
    event.ctrl_key() || event.meta_key() || event.shift_key()
}

fn keydown(event: KeyboardEvent) {
    let Some(target) = own_target(&event) else {
        return;
    };
    let enter = event.key() == "Enter" && !event.is_composing();
    if enter && target.matches(".field > input").unwrap() {
        natif_core::submitted(id(&target.parent_element().unwrap()));
    } else if (enter || event.key() == " ") && target.matches("[data-tap]").unwrap() {
        event.prevent_default();
        target.unchecked_into::<HtmlElement>().click();
    }
}

fn input(event: Event) {
    let Some(target) = own_target(&event) else {
        return;
    };
    let node = target.closest("[id]").unwrap().unwrap();
    let id = id(&node);
    if target.matches("[type=radio]").unwrap() {
        let label = target.parent_element().unwrap();
        let labels = Array::from(&label.parent_element().unwrap().children());
        natif_core::chosen(id, labels.index_of(&label, 0) as usize);
    } else if node.has_attribute("data-moment") {
        natif_core::input(id, moment(&control(&node)));
    } else if target.matches("[type=checkbox]").unwrap() {
        natif_core::toggled(id, read(&target, "checked").is_truthy());
    } else if target.matches("[type=range]").unwrap() {
        natif_core::slid(id, read(&target, "valueAsNumber").as_f64().unwrap());
    } else if target.tag_name() == "SELECT" {
        let index = read(&target, "selectedIndex").as_f64().unwrap() as usize;
        natif_core::chosen(id, index - 1);
    } else if limit(&target, read(&event, "isComposing").is_truthy()) {
        count(&node);
        natif_core::input(id, read(&target, "value").as_string().unwrap());
    }
}

fn sent(event: CustomEvent) {
    if let Some(node) = target(&event).closest(".native").unwrap() {
        let text = event.detail().as_string().unwrap_or_default();
        spawn_local(async move { natif_core::input(id(&node), text) });
    }
}

fn panel() -> Option<HtmlDialogElement> {
    let panel = document().query_selector(".panel[open]").unwrap();
    panel.map(JsCast::unchecked_into)
}

fn dialog(class: &str, label: &str) -> HtmlDialogElement {
    let dialog = append(&document().body().unwrap(), "dialog");
    dialog.set_class_name(class);
    set(&dialog, "aria-label", label);
    dialog.unchecked_into()
}

fn show_panel(screen: &Element) -> Element {
    let dialog = dialog(PANEL, &part(screen, "h1").text_content().unwrap());
    let close = part(screen, ".back");
    say(&close, "Close");
    part(&close, "i").set_inner_html(&icons::svg(Icon::Close));
    dialog.append_child(screen).unwrap();
    set(&dialog, "closedby", "none");
    dialog.show_modal().unwrap();
    dialog.into()
}

fn show(alert: Alert, class: &str) {
    let dialog = dialog(class, &alert.title);
    dialog.set_id(&alert.id.to_string());
    dialog.set_inner_html("<h2></h2><p></p><form method=dialog></form>");
    part(&dialog, "h2").set_text_content(Some(&alert.title));
    part(&dialog, "p").set_text_content(Some(&alert.message));
    for (index, choice) in alert.buttons.iter().enumerate() {
        let button = append(&part(&dialog, "form"), "button");
        set(&button, "value", &index.to_string());
        button.set_class_name(&format!("{:?}", choice.role));
        button.set_text_content(Some(&choice.title));
    }
    let cancel = alert.buttons.iter().position(|b| b.role == Role::Cancel);
    let cancel = cancel.unwrap_or(alert.buttons.len() - 1);
    set(&dialog, "data-cancel", &cancel.to_string());
    dialog.show_modal().unwrap();
}

fn closed(event: Event) {
    let dialog: HtmlDialogElement = target(&event).unchecked_into();
    dialog.remove();
    if dialog.class_name() == PANEL {
        if dialog.query_selector("section").unwrap().is_some() {
            natif_core::panel_closed();
            record(false);
        }
        place_toast();
        return;
    }
    let choice = dialog.return_value().parse().ok();
    let cancel = || dialog.get_attribute("data-cancel")?.parse().ok();
    natif_core::answered(id(&dialog), choice.or_else(cancel).unwrap());
}

async fn fetch(id: Id, request: Request) -> (Result<Response, String>, f64) {
    let answer = match load(id, json(&request)).await {
        Ok(answer) => answer,
        Err(error) => return (Err(text(error)), 0.0),
    };
    let age = read(&answer, "age").as_f64().unwrap_or_default();
    let headers = text(read(&answer, "headers"));
    let response = Response {
        status: read(&answer, "status").as_f64().unwrap() as u16,
        headers: serde_json::from_str(&headers).unwrap(),
        body: Uint8Array::new(&read(&answer, "body")).to_vec(),
    };
    (Ok(response), age)
}

fn shaded() {
    spawn_local(async { natif_core::dark(is_dark()) });
}

fn touched(event: CustomEvent) {
    let id = id(&target(&event));
    let detail = Array::from(&event.detail());
    let touch = match detail.get(0).as_string().as_deref() {
        Some("pressed") => Touch::Pressed,
        Some("hovered") => Touch::Hovered,
        _ => Touch::Focused,
    };
    let on = detail.get(1).is_truthy();
    spawn_local(async move { natif_core::touched(id, touch, on) });
}

fn told() {
    natif_core::network(match network().as_str() {
        "Wifi" => Network::Wifi,
        "Mobile" => Network::Mobile,
        "Offline" => Network::Offline,
        _ => Network::Other,
    });
}

fn seen() {
    natif_core::active(!document().hidden());
}

fn storage(store: Store) -> Option<Storage> {
    let window = window()?;
    match store {
        Store::Plain => window.local_storage(),
        Store::Secret => window.session_storage(),
    }
    .ok()?
}

fn document() -> Document {
    window().unwrap().document().unwrap()
}

fn query(selector: &str) -> Element {
    document().query_selector(selector).unwrap().unwrap()
}

fn find(id: Id) -> Element {
    get(id).unwrap()
}

fn get(id: Id) -> Option<Element> {
    let id = id.to_string();
    let shown = document().get_element_by_id(&id);
    shown.or_else(|| POOL.with(|pool| pool.get_element_by_id(&id)))
}

fn part(node: &Element, selector: &str) -> Element {
    let part = node.query_selector(selector).unwrap();
    part.unwrap_or_else(|| node.clone())
}

fn append(parent: &Node, tag: &str) -> Element {
    let node = document().create_element(tag).unwrap();
    parent.append_child(&node).unwrap();
    node
}

fn mark(node: &Element, name: &str, on: bool) {
    node.toggle_attribute_with_force(name, on).unwrap();
}

fn put(node: &Element, name: &str, value: Option<&str>) {
    match value {
        Some(value) => set(node, name, value),
        None => node.remove_attribute(name).unwrap(),
    }
}

fn set(node: &Element, name: &str, value: &str) {
    node.set_attribute(name, value).unwrap();
}

fn write(node: &Element, name: &str, value: impl Into<JsValue>) {
    Reflect::set(node, &name.into(), &value.into()).unwrap();
}

fn read(node: &JsValue, name: &str) -> JsValue {
    Reflect::get(node, &name.into()).unwrap()
}

fn id(node: &Element) -> Id {
    node.id().parse().unwrap()
}

fn target(event: &Event) -> Element {
    event.target().unwrap().unchecked_into()
}

fn own_target(event: &Event) -> Option<Element> {
    let target = target(event);
    let native = target.closest(".native").unwrap();
    native
        .is_none_or(|native| native == target)
        .then_some(target)
}

fn listen<E: FromWasmAbi + 'static>(window: &Window, name: &str, handler: impl Fn(E) + 'static) {
    let handler = Closure::<dyn Fn(E)>::new(handler).into_js_value();
    window
        .add_event_listener_with_callback_and_bool(name, handler.unchecked_ref(), true)
        .unwrap();
}
