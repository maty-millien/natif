use std::cell::{Cell, OnceCell, RefCell};
use std::mem::transmute;
use std::ptr::NonNull;
use std::rc::{Rc, Weak};

use block2::RcBlock;
use objc2::ffi::objc_msgSend;
use objc2::rc::Retained;
use objc2::runtime::{NSObject, ProtocolObject, Sel};
use objc2::{MainThreadOnly, Message, msg_send, sel};
use objc2_core_foundation::{CGPoint, CGRect, CGSize};
use objc2_foundation::{NSArray, NSClassFromString, NSInteger, NSString, ns_string};
use objc2_ui_kit::*;

use natif_core::{Edges, Icon, Id, Input, Kind, Prop, Span, Style};

use crate::app::{app, later, theme};
use crate::field::Entry;
use crate::layout::Page;
use crate::list::Table;
use crate::rich::RichText;
use crate::style::GradientView;
use crate::{date, log, net, style};

const AREA_TEXT_ORIGIN: CGPoint = CGPoint::new(5.0, 8.0);

pub struct Node {
    pub id: Id,
    pub kind: Kind,
    pub view: Retained<UIView>,
    pub inner: RefCell<Option<Retained<UIView>>>,
    pub controller: Option<Retained<UIViewController>>,
    pub children: RefCell<Vec<Rc<Node>>>,
    pub style: Cell<Style>,
    pub tappable: Cell<bool>,
    pub value: RefCell<String>,
    pub empty: Cell<bool>,
    pub placed: Cell<bool>,
    pub from: Cell<Option<Style>>,
    pub gradient: OnceCell<Retained<GradientView>>,
    pub entry: Entry,
    pub spans: RefCell<Vec<Span>>,
    range: Cell<(f64, f64, f64)>,
    number: Cell<f64>,
    placeholder: RefCell<String>,
    options: RefCell<Vec<String>>,
    action: Option<Retained<UIBarButtonItem>>,
    parent: RefCell<Weak<Node>>,
}

impl Node {
    pub fn new(id: Id, kind: Kind) -> Rc<Self> {
        let mtm = app().mtm;
        let view = match kind {
            Kind::Screen => Page::new().into_super(),
            _ => UIView::new(mtm),
        };
        view.setTag(id as NSInteger);
        let inner = inner(kind);
        if let Some(inner) = &inner {
            inner.setTag(id as NSInteger);
            view.addSubview(inner);
        }
        let controller = (kind == Kind::Screen).then(|| {
            view.setBackgroundColor(Some(&style::color(theme().background)));
            let controller = UIViewController::new(mtm);
            controller.setView(Some(&view));
            controller
        });
        let action = (kind == Kind::Action).then(|| {
            let item = UIBarButtonItem::new(mtm);
            item.setTag(id as NSInteger);
            unsafe {
                item.setTarget(Some(&app().events));
                item.setAction(Some(sel!(tap:)));
            }
            item
        });
        let style = match kind {
            Kind::Screen => Style {
                gap: 12.0,
                padding: Edges {
                    top: 16.0,
                    end: 16.0,
                    bottom: 16.0,
                    start: 16.0,
                },
                ..Style::default()
            },
            _ => Style::default(),
        };
        let node = Rc::new(Self {
            id,
            kind,
            view,
            inner: RefCell::new(inner),
            controller,
            children: RefCell::default(),
            style: Cell::default(),
            tappable: Cell::default(),
            value: RefCell::default(),
            empty: Cell::new(true),
            placed: Cell::default(),
            from: Cell::default(),
            gradient: OnceCell::new(),
            entry: Entry::default(),
            spans: RefCell::default(),
            range: Cell::new((0.0, 1.0, 0.0)),
            number: Cell::default(),
            placeholder: RefCell::default(),
            options: RefCell::default(),
            action,
            parent: RefCell::default(),
        });
        node.set(Prop::Style(style));
        node
    }

    pub fn inner_as<T: objc2::DowncastTarget>(&self) -> Option<Retained<T>> {
        self.inner.borrow().clone()?.downcast().ok()
    }

    pub fn set(self: &Rc<Self>, prop: Prop) {
        match prop {
            Prop::Text(text) => self.set_text(&NSString::from_str(&text)),
            Prop::Spans(spans) => {
                self.spans.replace(spans);
                if self.inner_as::<RichText>().is_none() {
                    self.set_inner(&RichText::new());
                }
                style::apply(self, self.style.get());
            }
            Prop::Value(value) => self.set_value(value),
            Prop::Placeholder(text) => {
                let native = NSString::from_str(&text);
                self.placeholder.replace(text);
                if let Some(field) = self.inner_as::<UITextField>() {
                    field.setPlaceholder(Some(&native));
                } else if let Some(label) = self.area_placeholder() {
                    label.setText(Some(&native));
                    self.text_changed();
                } else if self.empty.get() {
                    self.show_choice(None);
                }
            }
            Prop::Input(input) => self.set_input(input),
            Prop::Capitals(capitals) => self.set_capitals(capitals),
            Prop::Correction(corrects) => self.set_correction(corrects),
            Prop::ReturnKey(key) => self.set_return_key(key),
            Prop::MaxLength(max) => {
                self.entry.max.set(Some(max));
                self.update_note();
            }
            Prop::Counter(counts) => {
                self.entry.counts.set(counts);
                self.update_note();
            }
            Prop::Help(help) => {
                self.entry.help.replace(help);
                self.update_note();
            }
            Prop::Error(error) => self.set_error(error),
            Prop::On(on) => {
                if let Some(switch) = self.inner_as::<UISwitch>() {
                    switch.setOn_animated(on, true);
                }
            }
            Prop::Enabled(enabled) => {
                if let Some(control) = self.inner_as::<UIControl>() {
                    control.setEnabled(enabled);
                } else if let Some(action) = &self.action {
                    action.setEnabled(enabled);
                }
            }
            Prop::Source(source) => {
                self.value.replace(source);
                net::load_image(self);
                style::apply(self, self.style.get());
            }
            Prop::Icon(icon) => self.set_icon(icon),
            Prop::Label(label) => {
                let label = NSString::from_str(&label);
                if let Some(action) = &self.action {
                    action.setAccessibilityLabel(Some(&label), app().mtm);
                } else {
                    let inner = self.inner.borrow();
                    let view = inner.as_ref().unwrap_or(&self.view);
                    view.setIsAccessibilityElement(self.kind != Kind::Native, app().mtm);
                    view.setAccessibilityLabel(Some(&label), app().mtm);
                }
            }
            Prop::Search(placeholder) => self.set_search(placeholder),
            Prop::Scrolls(scrolls) => {
                if let Some(page) = self.view.downcast_ref::<Page>() {
                    page.set_scrolls(scrolls);
                } else if scrolls {
                    let scroll = UIScrollView::new(app().mtm);
                    scroll.setShowsHorizontalScrollIndicator(false);
                    for child in self.children.borrow().iter() {
                        scroll.addSubview(&child.view);
                    }
                    self.set_inner(&scroll);
                }
            }
            Prop::Refreshable(refreshable) => {
                if let Some(page) = self.view.downcast_ref::<Page>().filter(|_| refreshable) {
                    page.set_refreshable();
                }
            }
            Prop::Refreshing(refreshing) => {
                if let Some(page) = self.view.downcast_ref::<Page>() {
                    page.set_refreshing(refreshing);
                }
                return;
            }
            Prop::Options(options) => {
                self.options.replace(options);
            }
            Prop::Choice(choice) => self.set_choice(choice),
            Prop::Native(name) => self.set_native(&name),
            Prop::Tappable(tappable) => {
                self.tappable.set(tappable);
                let gesture = unsafe {
                    UITapGestureRecognizer::initWithTarget_action(
                        UITapGestureRecognizer::alloc(app().mtm),
                        Some(&app().events),
                        Some(sel!(touch:)),
                    )
                };
                let gestures = tappable.then(|| NSArray::from_slice(&[&**gesture]));
                self.view.setGestureRecognizers(gestures.as_deref());
            }
            Prop::Style(style) => {
                let old = self.style.replace(style);
                if style.animate.is_some() && self.placed.get() {
                    self.from.set(self.from.get().or(Some(old)));
                } else {
                    style::apply(self, style);
                }
            }
            Prop::Enter(style) => self.from.set(Some(style)),
            Prop::Range { min, max, step } => {
                self.range.set((min, max, step));
                self.show_number();
            }
            Prop::Number(number) => {
                self.number.set(number);
                self.show_number();
            }
        }
        self.refresh();
    }

    fn set_text(&self, text: &NSString) {
        if let Some(controller) = &self.controller {
            controller.navigationItem().setTitle(Some(text));
        } else if let Some(action) = &self.action {
            action.setTitle(Some(text));
        } else if let Some(label) = self.inner_as::<UILabel>() {
            label.setText(Some(text));
        } else {
            self.configure_button(|button| button.setTitle(Some(text)));
            style::apply(self, self.style.get());
        }
    }

    fn set_icon(&self, icon: Icon) {
        let image = style::small_symbol(icon);
        if let Some(action) = &self.action {
            action.setImage(Some(&image));
        } else if let Some(view) = self.inner_as::<UIImageView>() {
            view.setImage(Some(&style::symbol(icon)));
        } else {
            self.configure_button(|button| button.setImage(Some(&image)));
        }
    }

    fn configure_button(&self, change: impl FnOnce(&UIButtonConfiguration)) {
        if let Some(button) = self.inner_as::<UIButton>()
            && let Some(configuration) = button.configuration()
        {
            change(&configuration);
            button.setConfiguration(Some(&configuration));
        }
    }

    fn set_value(&self, text: String) {
        let value = &*NSString::from_str(&text);
        if self.kind == Kind::Date {
            self.show_choice(date::title(&text));
            self.value.replace(text);
            return;
        }
        let search = self.search().map(|search| search.searchBar().into_super());
        let Some(input) = search.or(self.inner.borrow().clone()) else {
            return;
        };
        if self.kind == Kind::Native {
            let _: () = unsafe { msg_send![&input, setValue: value] };
            return;
        }
        let old: Option<Retained<NSString>> = unsafe { msg_send![&input, text] };
        if old.as_deref() != Some(value) {
            let _: () = unsafe { msg_send![&input, setText: value] };
        }
        self.text_changed();
    }

    fn show_number(&self) {
        if let Some(slider) = self.inner_as::<UISlider>()
            && !slider.isTracking()
        {
            let (min, max, _) = self.range.get();
            slider.setMinimumValue(min as f32);
            slider.setMaximumValue(max as f32);
            slider.setValue(self.number.get() as f32);
        }
    }

    pub fn slid(&self, slider: &UISlider) {
        let (min, max, step) = self.range.get();
        let mut value = f64::from(slider.value());
        if step > 0.0 {
            value = (min + ((value - min) / step).round() * step).min(max);
            slider.setValue(value as f32);
        }
        natif_core::slid(self.id, value);
    }

    pub fn skip_entrance(&self) {
        self.from.take();
        self.children
            .borrow()
            .iter()
            .for_each(|child| child.skip_entrance());
    }

    fn set_choice(&self, choice: Option<usize>) {
        let (id, options) = (self.id, self.options.borrow());
        let actions = options.iter().enumerate().map(|(index, option)| unsafe {
            let action = UIAction::actionWithTitle_image_identifier_handler(
                &NSString::from_str(option),
                None,
                None,
                RcBlock::as_ptr(&RcBlock::new(move |_| natif_core::chosen(id, index))),
                app().mtm,
            );
            if choice == Some(index) {
                action.setState(UIMenuElementState::On);
            }
            action.into_super()
        });
        let actions = NSArray::from_retained_slice(&actions.collect::<Vec<_>>());
        if let Some(button) = self.inner_as::<UIButton>() {
            button.setMenu(Some(&UIMenu::menuWithChildren(&actions, app().mtm)));
        }
        self.show_choice(choice.and_then(|choice| options.get(choice).cloned()));
    }

    fn show_choice(&self, text: Option<String>) {
        self.empty.set(text.is_none());
        let text = text.unwrap_or_else(|| self.placeholder.borrow().clone());
        let text = NSString::from_str(&text);
        self.set_text(&text);
        if let Some(button) = self.inner_as::<UIButton>() {
            button.setAccessibilityValue(Some(&text), app().mtm);
        }
    }

    fn set_native(&self, name: &str) {
        let class = NSClassFromString(&NSString::from_str(&format!("Natif{name}")));
        let object = class.map(|class| -> Retained<NSObject> { unsafe { msg_send![class, new] } });
        let Some(view) = object.and_then(|object| object.downcast::<UIView>().ok()) else {
            return log(&format!(
                "src/native/ios/ has no UIView with @objc(Natif{name})"
            ));
        };
        let id = self.id;
        let send = RcBlock::new(move |text: NonNull<NSString>| {
            let text = unsafe { text.as_ref() }.to_string();
            later(move || natif_core::input(id, text));
        });
        let _: () = unsafe { msg_send![&view, setSend: &*send] };
        self.set_inner(&view);
    }

    fn set_inner(&self, inner: &UIView) {
        inner.setTag(self.id as NSInteger);
        self.view.addSubview(inner);
        if let Some(old) = self.inner.replace(Some(inner.retain())) {
            old.removeFromSuperview();
        }
    }

    pub fn is_scroller(&self) -> bool {
        self.kind == Kind::Row && self.inner.borrow().is_some()
    }

    pub fn is_box(&self) -> bool {
        matches!(self.kind, Kind::Field | Kind::Select | Kind::Date)
    }

    pub fn is_pinned(&self) -> bool {
        self.style.get().pinned && self.is_on_page()
    }

    pub fn is_on_page(&self) -> bool {
        (self.parent.borrow().upgrade()).is_some_and(|parent| parent.kind == Kind::Screen)
    }

    fn set_input(&self, input: Input) {
        if input == Input::Multiline {
            let area = UITextView::new(app().mtm);
            area.setScrollEnabled(false);
            area.setBackgroundColor(None);
            unsafe { area.setDelegate(Some(ProtocolObject::from_ref(&*app().events))) };
            let label = UILabel::new(app().mtm);
            unsafe { label.setTextColor(Some(&UIColor::placeholderTextColor())) };
            area.addSubview(&label);
            self.set_inner(&area);
            style::apply(self, self.style.get());
        } else if let Some(field) = self.inner_as::<UITextField>() {
            let (keyboard, content) = unsafe {
                match input {
                    Input::Email => (UIKeyboardType::EmailAddress, UITextContentTypeEmailAddress),
                    Input::Password => (UIKeyboardType::Default, UITextContentTypePassword),
                    Input::Number => (UIKeyboardType::DecimalPad, ns_string!("")),
                    Input::Url => (UIKeyboardType::URL, UITextContentTypeURL),
                    Input::Phone => (UIKeyboardType::PhonePad, UITextContentTypeTelephoneNumber),
                    Input::Whole => (UIKeyboardType::NumberPad, ns_string!("")),
                    Input::Code => (UIKeyboardType::NumberPad, UITextContentTypeOneTimeCode),
                    Input::Text | Input::Multiline => return,
                }
            };
            self.entry.digits.set(input == Input::Whole);
            set_trait(&field, sel!(setKeyboardType:), keyboard);
            set_trait(&field, sel!(setTextContentType:), content);
            set_trait(&field, sel!(setSecureTextEntry:), input == Input::Password);
            let no_capitals = UITextAutocapitalizationType::None;
            set_trait(&field, sel!(setAutocapitalizationType:), no_capitals);
            set_trait(
                &field,
                sel!(setAutocorrectionType:),
                UITextAutocorrectionType::No,
            );
        }
    }

    fn area_placeholder(&self) -> Option<Retained<UILabel>> {
        let area = self.inner_as::<UITextView>()?;
        (area.subviews().iter()).find_map(|view| view.downcast::<UILabel>().ok())
    }

    pub fn text_changed(&self) {
        if let (Some(area), Some(label)) = (self.inner_as::<UITextView>(), self.area_placeholder())
        {
            label.setHidden(!area.text().is_empty());
            unsafe { label.setFont(area.font().as_deref()) };
            let size = label.sizeThatFits(CGSize::ZERO);
            label.setFrame(CGRect::new(AREA_TEXT_ORIGIN, size));
        }
        self.update_note();
        self.refresh();
    }

    fn search(&self) -> Option<Retained<UISearchController>> {
        self.controller
            .as_ref()?
            .navigationItem()
            .searchController()
    }

    fn set_search(&self, placeholder: Option<String>) {
        let Some(controller) = &self.controller else {
            return;
        };
        let Some(placeholder) = placeholder else {
            if let Some(search) = self.search() {
                search.setActive(false);
                controller.navigationItem().setSearchController(None);
            }
            return;
        };
        let search = self.search().unwrap_or_else(|| {
            let search = UISearchController::initWithSearchResultsController(
                UISearchController::alloc(app().mtm),
                None,
            );
            search.setObscuresBackgroundDuringPresentation(false);
            let is_phone = UIDevice::currentDevice(app().mtm).userInterfaceIdiom()
                == UIUserInterfaceIdiom::Phone;
            search.setHidesNavigationBarDuringPresentation(is_phone);
            let bar = search.searchBar();
            bar.setTag(self.id as NSInteger);
            bar.setDelegate(Some(ProtocolObject::from_ref(&*app().events)));
            let item = controller.navigationItem();
            item.setSearchController(Some(&search));
            item.setPreferredSearchBarPlacement(UINavigationItemSearchBarPlacement::Stacked);
            item.setHidesSearchBarWhenScrolling(false);
            search
        });
        let placeholder = NSString::from_str(&placeholder);
        search.searchBar().setPlaceholder(Some(&placeholder));
    }

    pub fn set_rows(&self, keys: Vec<u64>) {
        if let Some(table) = self.inner_as::<Table>() {
            table.set_keys(keys);
            self.refresh();
        }
    }

    pub fn show_rows(&self) {
        if let Some(table) = self.inner_as::<Table>() {
            table.show_rows();
        }
    }

    pub fn insert(self: &Rc<Self>, child: &Rc<Node>, index: usize) {
        child.detach();
        child.parent.replace(Rc::downgrade(self));
        if self.controller.is_none() {
            let inner = self.inner.borrow().clone().filter(|_| self.is_scroller());
            let parent = inner.as_ref().unwrap_or(&self.view);
            let index = index + usize::from(self.gradient.get().is_some());
            parent.insertSubview_atIndex(&child.view, index as NSInteger);
        }
        self.children.borrow_mut().insert(index, child.clone());
        self.children_changed();
    }

    pub fn detach(&self) {
        if let Some(parent) = self.parent.take().upgrade() {
            self.view.removeFromSuperview();
            parent
                .children
                .borrow_mut()
                .retain(|child| child.id != self.id);
            parent.children_changed();
        }
    }

    fn children_changed(&self) {
        if let Some(controller) = &self.controller {
            let children = self.children.borrow();
            let actions: Vec<_> = (children.iter().rev())
                .filter_map(|child| child.action.clone())
                .collect();
            let actions = NSArray::from_retained_slice(&actions);
            controller
                .navigationItem()
                .setRightBarButtonItems(Some(&actions));
        }
        self.refresh();
    }

    pub fn refresh(&self) {
        if let Some(parent) = self.parent.borrow().upgrade() {
            return parent.refresh();
        }
        if let Some(page) = self.view.downcast_ref::<Page>() {
            page.refresh();
        } else if let Some(cell) = self
            .view
            .superview()
            .and_then(|content| content.superview())
        {
            cell.invalidateIntrinsicContentSize();
            cell.setNeedsLayout();
        }
    }

    pub fn padding(&self) -> Edges {
        let padding = self.style.get().padding;
        if self.is_box() && padding == Edges::default() {
            return Edges {
                start: 12.0,
                end: 12.0,
                ..padding
            };
        }
        padding
    }

    pub fn is_button(&self) -> bool {
        matches!(self.kind, Kind::Button | Kind::Select | Kind::Date)
    }

    pub fn describe(&self) {
        if let Some(text) = self.inner_as::<RichText>() {
            text.describe();
        }
        if self.tappable.get()
            && let Some(words) = self.words()
        {
            let (view, mtm) = (&self.view, app().mtm);
            view.setIsAccessibilityElement(true, mtm);
            view.setAccessibilityLabel(Some(&NSString::from_str(&words.join(", "))), mtm);
            view.setAccessibilityTraits(unsafe { UIAccessibilityTraitButton }, mtm);
        }
    }

    fn words(&self) -> Option<Vec<String>> {
        if self.is_button()
            || matches!(
                self.kind,
                Kind::Field | Kind::Toggle | Kind::Slider | Kind::Native
            )
            || (self.inner_as::<RichText>()).is_some_and(|text| text.has_links())
        {
            return None;
        }
        let inner = self.inner.borrow().clone();
        let label = inner
            .filter(|inner| inner.isAccessibilityElement(app().mtm))
            .and_then(|inner| inner.accessibilityLabel(app().mtm));
        let mut words: Vec<_> = label.iter().map(|label| label.to_string()).collect();
        for child in self.children.borrow().iter() {
            if child.tappable.get() {
                return None;
            }
            words.extend(child.words()?);
        }
        Some(words)
    }
}

pub fn set_trait<T>(field: &UIView, setter: Sel, value: T) {
    type Send<T> = unsafe extern "C-unwind" fn(&UIView, Sel, T);
    let send = objc_msgSend as unsafe extern "C-unwind" fn();
    unsafe { transmute::<unsafe extern "C-unwind" fn(), Send<T>>(send)(field, setter, value) }
}

fn inner(kind: Kind) -> Option<Retained<UIView>> {
    let mtm = app().mtm;
    let events = &*app().events;
    let listen = |control: &UIControl, action, event| unsafe {
        control.addTarget_action_forControlEvents(Some(events), action, event)
    };
    Some(match kind {
        Kind::Screen
        | Kind::Action
        | Kind::Col
        | Kind::Row
        | Kind::Layers
        | Kind::Grid
        | Kind::Native => {
            return None;
        }
        Kind::Text => UILabel::new(mtm).into_super(),
        Kind::Button => {
            let button = UIButton::new(mtm);
            listen(&button, sel!(tap:), UIControlEvents::TouchUpInside);
            button.into_super().into_super()
        }
        Kind::Select | Kind::Date => {
            let button = UIButton::new(mtm);
            button.setContentHorizontalAlignment(UIControlContentHorizontalAlignment::Leading);
            match kind {
                Kind::Select => button.setShowsMenuAsPrimaryAction(true),
                _ => listen(&button, sel!(openCalendar:), UIControlEvents::TouchUpInside),
            }
            button.into_super().into_super()
        }
        Kind::Field => {
            let field = UITextField::new(mtm);
            field.setClearButtonMode(UITextFieldViewMode::WhileEditing);
            field.setDelegate(Some(ProtocolObject::from_ref(events)));
            listen(&field, sel!(typed:), UIControlEvents::EditingChanged);
            listen(&field, sel!(focused:), UIControlEvents::EditingDidBegin);
            listen(&field, sel!(blurred:), UIControlEvents::EditingDidEnd);
            listen(
                &field,
                sel!(submitted:),
                UIControlEvents::EditingDidEndOnExit,
            );
            field.into_super().into_super()
        }
        Kind::Slider => {
            let slider = UISlider::new(mtm);
            listen(&slider, sel!(slid:), UIControlEvents::ValueChanged);
            slider.into_super().into_super()
        }
        Kind::Toggle => {
            let switch = UISwitch::new(mtm);
            listen(&switch, sel!(toggled:), UIControlEvents::ValueChanged);
            switch.into_super().into_super()
        }
        Kind::Image | Kind::Icon => {
            let image = UIImageView::new(mtm);
            image.setClipsToBounds(true);
            image.setContentMode(UIViewContentMode::ScaleAspectFit);
            image.into_super()
        }
        Kind::Spinner => {
            let spinner = UIActivityIndicatorView::new(mtm);
            spinner.startAnimating();
            spinner.into_super()
        }
        Kind::List => Table::new().into_super().into_super().into_super(),
    })
}
