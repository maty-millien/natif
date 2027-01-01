#![cfg(target_arch = "wasm32")]

mod icons;
mod style;

use std::cell::Cell;
use std::collections::HashMap;
use std::sync::Arc;

use js_sys::{Array, Reflect};
use natif_core::{
    Alert, Host, Icon, Id, Input, Kind, Level, Op, Prop, Request, Response, Role, SHIPPED, Store,
    View, Work,
};
use wasm_bindgen::{convert::FromWasmAbi, prelude::*};
use wasm_bindgen_futures::{JsFuture, spawn_local};
use web_sys::*;

const TIMEOUT: u32 = 30_000;
const PRELOAD: &str = "800px";
const PANEL: &str = "panel";

thread_local! {
    static OPENING: Cell<bool> = const { Cell::new(false) };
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
    listen(&window, "close", closed);
    listen(&window, "send", sent);

    let path = address();
    OPENING.set(true);
    natif_core::start(Web, app);
    resized();
    open(&path);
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
    async fn form(
        names: Vec<String>,
        addresses: Vec<String>,
        body: Option<String>,
    ) -> Result<JsValue, JsValue>;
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
        for op in ops {
            match op {
                Op::Theme(theme) => {
                    let root = document().document_element().unwrap();
                    set(&root, "style", &style::theme(&theme));
                    theme.family.map(check_font);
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
                Op::Select(tab) => {
                    select(tab);
                    pushed = true;
                }
                Op::Push { screen, path } => {
                    push(&query(".active"), screen, &path);
                    pushed = true;
                }
                Op::Replace { screen, path } => {
                    let stack = query(".active");
                    if stack.child_element_count() == 1 {
                        set(&query("nav [aria-current=page]"), "href", &path);
                    }
                    push(&stack, screen, &path);
                }
                Op::Pop => {}
                Op::Panel(screen) => {
                    show_panel(&find(screen));
                    pushed = true;
                }
                Op::ClosePanel => {
                    if let Some(panel) = panel() {
                        panel.close();
                        closed = true;
                    }
                }
                Op::Alert(alert) => show(alert),
                Op::Fetch(id, request) => spawn_local(async move {
                    let result = fetch(request).await.map_err(|error| {
                        error
                            .dyn_into::<js_sys::Error>()
                            .map_or("Network error".into(), |error| error.message().into())
                    });
                    natif_core::fetched(id, result);
                }),
                Op::Ask(id, permission) => reply(id, ask(format!("{permission:?}"))),
                Op::Photo(id, source) => reply(id, photo(format!("{source:?}"))),
                Op::Locate(id) => reply(id, locate()),
                Op::Link(id, address) => reply(id, open_link(address)),
                Op::Wait(id, milliseconds) => {
                    reply(id, async move { Ok(wait(milliseconds).await) })
                }
                Op::Call(id, name, input) => reply(id, call(name, input)),
                Op::Listen(id, name, input) => {
                    HAPPENED.with(|happened| listen_native(id, name, input, happened.as_ref()))
                }
                Op::Unlisten(id) => stop(id),
                Op::Work(id, work) => {
                    let work = serde_json::to_string(&work).unwrap();
                    reply(id, compute(wasm_bindgen::module(), work));
                }
            }
        }
        if pushed || popped {
            navigated(popped);
        } else if closed {
            record(false);
        }
        if let Some(title) = document()
            .query_selector(".active > :last-child h1")
            .unwrap()
        {
            document().set_title(&title.text_content().unwrap());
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

    fn waker(&self) -> Arc<dyn Fn(Id) + Send + Sync> {
        Arc::new(|id| spawn_local(async move { natif_core::woken(id) }))
    }
}

fn reply(id: Id, answer: impl Future<Output = Result<JsValue, JsValue>> + 'static) {
    let text = |value: JsValue| value.as_string().unwrap_or("unavailable".into());
    spawn_local(async move { natif_core::replied(id, answer.await.map(text).map_err(text)) });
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
        Kind::Field | Kind::Toggle | Kind::Date | Kind::Slider => ("input", "", ""),
        Kind::Select => ("select", "", "<option hidden></option>"),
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
    match kind {
        Kind::Screen => part(&node, "i").set_inner_html(&icons::svg(Icon::Back)),
        Kind::Toggle => {
            set(&node, "type", "checkbox");
            set(&node, "role", "switch");
        }
        Kind::Date => set(&node, "type", "date"),
        Kind::Slider => set(&node, "type", "range"),
        Kind::Image => {
            set(&node, "alt", "");
            set(&node, "loading", "lazy");
        }
        Kind::Spinner => {
            set(&node, "role", "status");
            set(&node, "aria-label", "Loading");
        }
        _ => {}
    }
}

fn update(node: &Element, prop: Prop) {
    match prop {
        Prop::Text(text) => part(node, "h1, span").set_text_content(Some(&text)),
        Prop::Value(value) if node.class_name() == "native" => set(node, "value", &value),
        Prop::Value(value) => fill(&part(node, "[type=search]"), value),
        Prop::Number(value) => fill(node, value.to_string()),
        Prop::Range { min, max, step } => {
            set(node, "min", &min.to_string());
            set(node, "max", &max.to_string());
            let step = (step > 0.0).then(|| step.to_string());
            set(node, "step", step.as_deref().unwrap_or("any"));
        }
        Prop::Enter(style) => enter(node, style::css(&style, false)),
        Prop::Placeholder(text) => {
            set(node, "placeholder", &text);
            if node.tag_name() == "SELECT" {
                part(node, "option").set_text_content(Some(&text));
            }
            if !node.has_attribute("aria-label") {
                set(node, "aria-label", &text);
            }
        }
        Prop::Options(labels) => {
            for label in labels {
                append(node, "option").set_text_content(Some(&label));
            }
        }
        Prop::Choice(choice) => write(
            node,
            "selectedIndex",
            choice.map_or(0, |index| index as u32 + 1),
        ),
        Prop::Native(name) => {
            let tag = format!("natif-{}", name.to_lowercase());
            if window().unwrap().custom_elements().get(&tag).is_undefined() {
                console::error_1(&format!("No web component is named <{tag}>").into());
            }
            replace(node, &tag).set_class_name("native");
        }
        Prop::Input(input) => {
            let (kind, keyboard) = match input {
                Input::Multiline => {
                    replace(node, "textarea");
                    return;
                }
                Input::Email => ("email", "email"),
                Input::Password => ("password", "text"),
                Input::Number => ("text", "decimal"),
                Input::Url => ("url", "url"),
                Input::Text => ("text", "text"),
            };
            set(node, "type", kind);
            set(node, "inputmode", keyboard);
        }
        Prop::On(on) => write(node, "checked", on),
        Prop::Enabled(enabled) => write(node, "disabled", !enabled),
        Prop::Source(source) => match source.strip_prefix(SHIPPED) {
            Some(name) => {
                node.remove_attribute("src").unwrap();
                set(node, "data-image", name);
                show_image(node);
            }
            None => {
                node.remove_attribute("data-image").unwrap();
                node.remove_attribute("srcset").unwrap();
                set(node, "src", &source);
            }
        },
        Prop::Icon(icon) => part(node, "i").set_inner_html(&icons::svg(icon)),
        Prop::Label(label) => match node.tag_name().as_str() {
            "IMG" => set(node, "alt", &label),
            "I" => {
                set(node, "role", "img");
                set(node, "aria-label", &label);
            }
            _ => set(node, "aria-label", &label),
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
        Prop::Tappable(true) => {
            set(node, "role", "button");
            set(node, "tabindex", "0");
        }
        Prop::Tappable(false) => {
            node.remove_attribute("role").unwrap();
            node.remove_attribute("tabindex").unwrap();
        }
        Prop::Style(style) => {
            let css = style::css(&style, node.tag_name() == "BUTTON");
            set(&part(node, "main"), "style", &css);
            style.family.map(check_font);
            node.toggle_attribute_with_force("data-pinned", style.pinned)
                .unwrap();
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

fn fill(field: &Element, value: String) {
    if read(field, "value") != value {
        write(field, "value", value);
    }
}

fn replace(node: &Element, tag: &str) -> Element {
    let new = document().create_element(tag).unwrap();
    new.set_id(&node.id());
    node.replace_with_with_node_1(&new).unwrap();
    new
}

fn insert(parent: &Element, child: &Element, index: usize) {
    let actions = parent.query_selector(":scope > header > .actions").unwrap();
    let (parent, index) = match actions {
        Some(actions) if child.class_name() == "action" => (actions, index),
        Some(actions) => (
            part(parent, "main"),
            index - actions.child_element_count() as usize,
        ),
        None => (parent.clone(), index),
    };
    place(&parent, child, index);
}

fn place(parent: &Element, child: &Element, index: usize) {
    let next = parent.children().item(index as u32);
    if next.as_ref() != Some(child) {
        parent.insert_before(child, next.as_deref()).unwrap();
    }
}

fn rows(list: &Element, keys: &[u64]) {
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
            spawn_local(async move { natif_core::free_row(id(&content)) });
        }
    }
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
                let index = Array::from(&list.children()).index_of(&row, 0);
                let content = find(natif_core::row(id(&list), index as usize));
                row.append_child(&content).unwrap();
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
        panel.close();
    } else {
        open(&address());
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
    let width = window().unwrap().inner_width().unwrap();
    natif_core::resized(width.as_f64().unwrap() as f32);
}

fn click(event: MouseEvent) {
    let Some(target) = own_target(&event) else {
        return;
    };
    if let Some(link) = target.closest("nav a").unwrap() {
        if event.ctrl_key() || event.meta_key() || event.shift_key() {
            return;
        }
        event.prevent_default();
        let tab = Array::from(&query("nav").children()).index_of(&link, 0) as usize;
        select(tab);
        navigated(false);
        natif_core::selected(tab);
    } else if target.closest(".back").unwrap().is_some() {
        match panel() {
            Some(panel) => panel.close(),
            None => natif_core::popped(),
        }
    } else if let Some(node) = target.closest("button[id], [role=button]").unwrap() {
        natif_core::tap(id(&node));
    }
}

fn keydown(event: KeyboardEvent) {
    let Some(target) = own_target(&event) else {
        return;
    };
    let enter = event.key() == "Enter" && !event.is_composing();
    if enter && target.matches("input[id]").unwrap() {
        natif_core::submitted(id(&target));
    } else if (enter || event.key() == " ") && target.matches("[role=button]").unwrap() {
        event.prevent_default();
        target.unchecked_into::<HtmlElement>().click();
    }
}

fn input(event: Event) {
    let Some(target) = own_target(&event) else {
        return;
    };
    let id = id(&target.closest("[id]").unwrap().unwrap());
    if target.matches("[role=switch]").unwrap() {
        natif_core::toggled(id, read(&target, "checked").is_truthy());
    } else if target.matches("[type=range]").unwrap() {
        natif_core::slid(id, read(&target, "valueAsNumber").as_f64().unwrap());
    } else if target.tag_name() == "SELECT" {
        let index = read(&target, "selectedIndex").as_f64().unwrap() as usize;
        natif_core::chosen(id, index - 1);
    } else {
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

fn show_panel(screen: &Element) {
    let dialog = dialog(PANEL, &part(screen, "h1").text_content().unwrap());
    let close = part(screen, ".back");
    set(&close, "aria-label", "Close");
    part(&close, "i").set_inner_html(&icons::svg(Icon::Close));
    dialog.append_child(screen).unwrap();
    dialog.show_modal().unwrap();
}

fn show(alert: Alert) {
    let dialog = dialog("alert", &alert.title);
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
        if dialog.first_element_child().is_some() {
            natif_core::panel_closed();
            record(false);
        }
        return;
    }
    let choice = dialog.return_value().parse().ok();
    let cancel = || dialog.get_attribute("data-cancel")?.parse().ok();
    natif_core::answered(id(&dialog), choice.or_else(cancel).unwrap());
}

async fn fetch(request: Request) -> Result<Response, JsValue> {
    let headers = Headers::new()?;
    let has_files = !request.files.is_empty();
    for (name, value) in &request.headers {
        if !(has_files && name.eq_ignore_ascii_case("content-type")) {
            headers.set(name, value)?;
        }
    }
    let options = RequestInit::new();
    options.set_method(&request.method);
    options.set_headers(&headers);
    options.set_signal(Some(&AbortSignal::timeout_with_u32(TIMEOUT)));
    if has_files {
        let (names, addresses) = request.files.into_iter().unzip();
        options.set_body(&form(names, addresses, request.body).await?);
    } else if let Some(body) = &request.body {
        options.set_body(&body.into());
    }
    let sent = window()
        .unwrap()
        .fetch_with_str_and_init(&request.url, &options);
    let response: web_sys::Response = JsFuture::from(sent).await?.unchecked_into();
    let body = JsFuture::from(response.text()?).await?;
    Ok(Response {
        status: response.status(),
        body: body.as_string().unwrap_or_default(),
    })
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

fn set(node: &Element, name: &str, value: &str) {
    node.set_attribute(name, value).unwrap();
}

fn write(node: &Element, name: &str, value: impl Into<JsValue>) {
    Reflect::set(node, &name.into(), &value.into()).unwrap();
}

fn read(node: &Element, name: &str) -> JsValue {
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
