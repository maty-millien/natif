use std::cell::Cell;
use std::marker::PhantomData;
use std::ops::RangeInclusive;
use std::rc::Rc;

use serde::{Serialize, de::DeserializeOwned};

use crate::data::{Refreshable, States, set_states};
use crate::device::Photo;
use crate::files::File;
use crate::list::Scroller;
use crate::menu::{Item, show_items};
use crate::native::{decode, encode};
use crate::nav::{Page, Section, go, section, set_login};
use crate::node::{attach, bind, create, edit, read, screen_of, undo, wrap_input};
use crate::protocol::{
    Align, Autofill, Capitals, Description, Header, Icon, Id, ImageLoading, Input, Kind, Mode,
    Moment, MomentKind, Op, PageDetails, Part, Prop, ReturnKey, SHIPPED, Theme,
};
use crate::runtime::{State, current_scope, effect, in_scope, on_close, send, spawn, within};
use crate::style::colors::{Accent, Danger};
use crate::style::{Color, Condition, Style, resolve, set_mode, set_theme, style};

#[diagnostic::on_unimplemented(
    message = "`{Self}` cannot be shown on a page",
    label = "this is not a view, or one of its parts is not",
    note = "to show a text, write `text(\"Hello\")`. To show a number, write `text(count.to_string())`. A function in a page must return a view too",
    note = "in a group like `(a, b, c)`, each part must be a view, and there can be 24 at most. For more, put groups inside the group"
)]
pub trait View: Sized + 'static {
    #[doc(hidden)]
    fn build(self, parent: Id);

    #[doc(hidden)]
    fn sections(self) -> Vec<Section> {
        vec![section("", Icon::Home, Page::once("/", self))]
    }

    fn any(self) -> AnyView {
        AnyView(Box::new(move |parent| self.build(parent)))
    }

    fn on_open(self, action: impl FnOnce() + 'static) -> AnyView {
        AnyView(Box::new(move |parent| {
            self.build(parent);
            within(current_scope(), action);
        }))
    }

    fn on_close(self, action: impl FnOnce() + 'static) -> AnyView {
        AnyView(Box::new(move |parent| {
            self.build(parent);
            on_close(action);
        }))
    }

    fn theme(self, theme: Theme) -> Self {
        set_theme(theme);
        self
    }

    fn mode(self, mode: impl Value<Mode>) -> Self {
        set_mode(mode);
        self
    }

    fn states(self, states: States) -> Self {
        set_states(states);
        self
    }

    fn login(self, signed_in: impl Value<bool>, login: Page) -> Self {
        set_login(signed_in, login);
        self
    }
}

pub struct AnyView(Box<dyn FnOnce(Id)>);

impl View for AnyView {
    fn build(self, parent: Id) {
        (self.0)(parent)
    }
}

impl View for () {
    fn build(self, _: Id) {}
}

impl<V: View> View for Option<V> {
    fn build(self, parent: Id) {
        if let Some(view) = self {
            view.build(parent);
        }
    }
}

impl<V: View> View for Vec<V> {
    fn build(self, parent: Id) {
        self.into_iter().for_each(|view| view.build(parent));
    }
}

#[diagnostic::do_not_recommend]
impl<V: View, F: Fn() -> V + 'static> View for F {
    fn build(self, parent: Id) {
        let group = create(None, Some(parent));
        attach(group);
        effect(move || self().build(group));
    }
}

macro_rules! tuple_views {
    ($first:ident $($rest:ident)*) => {
        impl<$first: View, $($rest: View),*> View for ($first, $($rest,)*) {
            #[allow(non_snake_case)]
            fn build(self, parent: Id) {
                let ($first, $($rest,)*) = self;
                $first.build(parent);
                $($rest.build(parent);)*
            }
        }
        tuple_views!($($rest)*);
    };
    () => {};
}
tuple_views!(A B C D E F G H I J K L M N O P Q R S T U V W X);

#[diagnostic::on_unimplemented(
    message = "this needs `{T}`, and got `{Self}`",
    label = "give `{T}`, a state that holds it, or `move || ...` that returns it",
    note = "to write a number in a text, use `text(move || count.get().to_string())`, or `text(move || format!(\"{{}} taps\", count.get()))`"
)]
pub trait Value<T>: 'static {
    fn read(&self) -> T;
}

#[diagnostic::on_unimplemented(
    message = "this function must return `{T}`, and it returns `{Self}`",
    label = "this returns `{Self}`",
    note = "to write a number in a text, use `text(move || count.get().to_string())`, or `text(move || format!(\"{{}} taps\", count.get()))`"
)]
pub trait Gives<T> {
    fn give(self) -> T;
}

#[diagnostic::do_not_recommend]
impl<T, R: Into<T>> Gives<T> for R {
    fn give(self) -> T {
        self.into()
    }
}

impl<T, R: Gives<T>, F: Fn() -> R + 'static> Value<T> for F {
    fn read(&self) -> T {
        self().give()
    }
}

impl<T: Clone + 'static> Value<T> for State<T> {
    fn read(&self) -> T {
        self.get()
    }
}

macro_rules! fixed_values {
    ($($from:ty => $to:ty),+) => {
        $(impl Value<$to> for $from {
            fn read(&self) -> $to {
                self.clone().into()
            }
        })+
    };
}
fixed_values!(
    &'static str => String, String => String, bool => bool, Icon => Icon, Photo => String,
    File => String, f64 => f64, Option<String> => Option<String>, Mode => Mode, Part => Part
);

impl<T: Clone + 'static, const N: usize> Value<Vec<T>> for [T; N] {
    fn read(&self) -> Vec<T> {
        self.to_vec()
    }
}

impl<T: Clone + 'static> Value<Vec<T>> for Vec<T> {
    fn read(&self) -> Vec<T> {
        self.clone()
    }
}

type Change<T> = Box<dyn Fn(&mut T)>;

pub struct Element<K> {
    kind: Kind,
    setup: Vec<Box<dyn FnOnce(Id)>>,
    pub(crate) layers: Vec<(Condition, Style)>,
    pub(crate) errors: Vec<Rc<dyn Fn(Id) -> Option<String>>>,
    descriptions: Vec<Change<Description>>,
    limits: Vec<Change<Moment>>,
    loading: Vec<Change<ImageLoading>>,
    marker: PhantomData<K>,
}

pub struct Plain;
pub struct Text;
pub struct Image;
pub struct Col;
pub struct Row;
pub struct Grid;
pub struct Slider;
pub struct Button;
pub struct Toggle;
pub struct Field;
pub struct Picker;
pub struct Date;
pub struct Checkbox;
pub struct Radio;
pub struct Segments;
pub struct Native;

#[diagnostic::on_unimplemented(
    message = "only `row`, `col` and `grid` have a space between their views",
    label = "this view has no gap"
)]
pub trait Spaced: 'static {}
impl Spaced for Col {}
impl Spaced for Row {}
impl Spaced for Grid {}

#[diagnostic::on_unimplemented(
    message = "only `row` and `col` can place their views",
    label = "this view does not place other views",
    note = "put the view in a `row` or a `col`, and write the setting on it"
)]
pub trait Stack: Spaced {}
impl Stack for Col {}
impl Stack for Row {}

#[diagnostic::on_unimplemented(
    message = "only a `row` can continue on the next line",
    label = "this view cannot wrap"
)]
pub trait Wraps: 'static {}
impl Wraps for Row {}

#[diagnostic::on_unimplemented(
    message = "only an `image` has a way to fit its box",
    label = "this view is not an image"
)]
pub trait Fits: 'static {}
impl Fits for Image {}

#[diagnostic::on_unimplemented(
    message = "only a `grid` has columns",
    label = "this view has no columns",
    note = "to put views side by side, use `row((a, b))`"
)]
pub trait Divided: 'static {}
impl Divided for Grid {}

pub trait Anything: 'static {}
impl<K: 'static> Anything for K {}

#[diagnostic::on_unimplemented(
    message = "only views that the user can use, such as a button or a field, can be turned off",
    label = "this view cannot be turned off"
)]
pub trait Control: 'static {}
impl Control for Button {}
impl Control for Toggle {}
impl Control for Field {}
impl Control for Picker {}
impl Control for Date {}
impl Control for Slider {}
impl Control for Checkbox {}
impl Control for Radio {}
impl Control for Segments {}

#[diagnostic::on_unimplemented(
    message = "only fields, dates and choices can show a help or an error",
    label = "this view has no help or error"
)]
pub trait Helped: Control {}
impl Helped for Field {}
impl Helped for Picker {}
impl Helped for Date {}
impl Helped for Checkbox {}
impl Helped for Radio {}

#[diagnostic::on_unimplemented(
    message = "only `field`, `select`, `image` and the dates have a placeholder",
    label = "this view has no placeholder"
)]
pub trait Entry: Sized + 'static {
    #[doc(hidden)]
    fn set_placeholder(element: Element<Self>, text: impl Value<String>) -> Element<Self> {
        element.set(text, Prop::Placeholder)
    }
}
impl Entry for Field {}
impl Entry for Picker {}
impl Entry for Date {}
impl Entry for Image {
    fn set_placeholder(element: Element<Self>, image: impl Value<String>) -> Element<Self> {
        element.loads(move |loading| loading.placeholder = Some(image_address(image.read())))
    }
}

#[diagnostic::on_unimplemented(
    message = "only `field` and the dates can have rules",
    label = "this view has no rules"
)]
pub trait Written: Helped {}
impl Written for Field {}
impl Written for Date {}

impl<K: 'static> Element<K> {
    pub(crate) fn new(kind: Kind) -> Self {
        Self {
            kind,
            setup: vec![],
            layers: vec![],
            errors: vec![],
            descriptions: vec![],
            limits: vec![],
            loading: vec![],
            marker: PhantomData,
        }
    }

    pub(crate) fn with(mut self, setup: impl FnOnce(Id) + 'static) -> Self {
        self.setup.push(Box::new(setup));
        self
    }

    pub(crate) fn set<T: 'static>(self, value: impl Value<T>, prop: fn(T) -> Prop) -> Self {
        self.with(move |id| bind(id, value, prop))
    }

    fn runs(self, action: impl Fn() + 'static) -> Self {
        self.with(|id| edit(id, |node| node.tap = Some(Rc::new(action))))
    }

    fn sets(self, prop: Prop) -> Self {
        self.with(|id| send(Op::Set(id, prop)))
    }

    fn receives(self, change: impl Fn(String) + 'static) -> Self {
        self.with(|id| edit(id, |node| node.input = Some(Rc::new(change))))
    }

    pub fn enter(self, style: Style) -> Self {
        self.sets(Prop::Enter(style.into()))
    }

    pub fn label(self, label: impl Value<String>) -> Self {
        self.set(label, Prop::Label)
    }

    pub fn on_tap(self, action: impl Fn() + 'static) -> Self {
        self.runs(action).sets(Prop::Tappable(true))
    }

    pub fn opens(self, page: Page) -> Self {
        let link = Prop::Link(page.path.clone());
        self.on_tap(move || go(page.clone())).sets(link)
    }

    pub fn on_double_tap(self, action: impl Fn() + 'static) -> Self {
        self.with(|id| edit(id, |node| node.double_tap = Some(Rc::new(action))))
            .sets(Prop::DoubleTappable(true))
    }

    pub fn on_long_press(self, action: impl Fn() + 'static) -> Self {
        self.with(|id| edit(id, |node| node.long_press = Some(Rc::new(action))))
            .sets(Prop::LongPressable(true))
    }

    fn describes(mut self, describe: impl Fn(&mut Description) + 'static) -> Self {
        self.descriptions.push(Box::new(describe));
        self
    }

    pub fn role(self, role: impl Value<Part>) -> Self {
        self.describes(move |description| description.part = Some(role.read()))
    }

    pub fn hint(self, hint: impl Value<String>) -> Self {
        self.describes(move |description| description.hint = Some(hint.read()))
    }

    pub fn value_text(self, value: impl Value<String>) -> Self {
        self.describes(move |description| description.value = Some(value.read()))
    }

    pub fn selected(self, selected: impl Value<bool>) -> Self {
        self.describes(move |description| description.selected = Some(selected.read()))
    }

    pub fn expanded(self, expanded: impl Value<bool>) -> Self {
        self.describes(move |description| description.expanded = Some(expanded.read()))
    }

    pub fn badge(self, badge: impl Value<Option<String>>) -> Self {
        self.set(badge, Prop::Badge)
    }

    pub fn grouped(self) -> Self {
        self.sets(Prop::Grouped(true))
    }

    pub fn unread(self) -> Self {
        self.sets(Prop::Unread(true))
    }

    pub fn test_id(self, id: impl Into<String>) -> Self {
        self.sets(Prop::TestId(id.into()))
    }
}

impl<K: 'static> View for Element<K> {
    fn build(self, parent: Id) {
        let id = create(Some(self.kind), Some(parent));
        if !self.loading.is_empty() {
            let loading = all_of(ImageLoading::default(), self.loading);
            bind(id, loading, Prop::Loading);
        }
        self.setup.into_iter().for_each(|setup| setup(id));
        if !self.layers.is_empty() {
            bind(id, move || resolve(id, &self.layers), Prop::Style);
        }
        if !self.errors.is_empty() {
            let error = move || self.errors.iter().find_map(|error| error(id));
            bind(id, error, Prop::Error);
        }
        if !self.descriptions.is_empty() {
            let description = all_of(Description::default(), self.descriptions);
            bind(id, description, Prop::Described);
        }
        if !self.limits.is_empty() {
            let moment = Moment {
                kind: MomentKind::Date,
                min: None,
                max: None,
            };
            bind(id, all_of(moment, self.limits), Prop::Moment);
        }
        attach(id);
    }
}

fn all_of<T: Clone + 'static>(start: T, changes: Vec<Change<T>>) -> impl Fn() -> T {
    move || {
        let mut value = start.clone();
        changes.iter().for_each(|change| change(&mut value));
        value
    }
}

pub fn col(content: impl View) -> Element<Col> {
    Element::new(Kind::Col).with(|id| content.build(id))
}

pub fn row(content: impl View) -> Element<Row> {
    Element::new(Kind::Row).with(|id| content.build(id))
}

impl Element<Row> {
    pub fn scrolls(self) -> Self {
        self.sets(Prop::Scrolls(true))
    }
}

pub fn grid(columns: u32, content: impl View) -> Element<Grid> {
    Element::new(Kind::Grid)
        .with(|id| content.build(id))
        .columns(columns)
}

pub fn layers(content: impl View) -> Element<Plain> {
    Element::new(Kind::Layers).with(|id| content.build(id))
}

pub fn space() -> Element<Plain> {
    Element::new(Kind::Col).grow()
}

pub fn text(content: impl Value<String>) -> Element<Text> {
    Element::new(Kind::Text).set(content, Prop::Text)
}

impl Element<Text> {
    pub fn selectable(self) -> Self {
        self.sets(Prop::Selectable(true))
    }
}

pub fn image(source: impl Value<String>) -> Element<Image> {
    Element::new(Kind::Image).set(source, |source: String| Prop::Source(image_address(source)))
}

fn image_address(source: String) -> String {
    let is_shipped = !source.is_empty() && !source.contains([':', '/']);
    match is_shipped {
        true => format!("{SHIPPED}{source}"),
        false => source,
    }
}

impl Element<Image> {
    fn loads(mut self, change: impl Fn(&mut ImageLoading) + 'static) -> Self {
        self.loading.push(Box::new(change));
        self
    }

    pub fn header(self, name: impl Into<String>, value: impl Value<String>) -> Self {
        let name = name.into();
        self.loads(move |loading| {
            let value = value.read();
            if !value.is_empty() {
                loading.headers.push((name.clone(), value));
            }
        })
    }

    pub fn preview(self, source: impl Value<String>) -> Self {
        self.loads(move |loading| loading.preview = Some(image_address(source.read())))
    }

    pub fn failed(self, image: impl Into<String>) -> Self {
        let image = image_address(image.into());
        self.loads(move |loading| loading.failed = Some(image.clone()))
    }

    pub fn fade(self) -> Self {
        self.loads(|loading| loading.fade = true)
    }
}

pub fn icon(icon: impl Value<Icon>) -> Element<Plain> {
    Element::new(Kind::Icon).set(icon, Prop::Icon)
}

pub fn spinner() -> Element<Plain> {
    Element::new(Kind::Spinner)
}

pub fn progress(value: impl Value<f64>) -> Element<Plain> {
    let share = move || match value.read() {
        share if share.is_nan() => 0.0,
        share => share.clamp(0.0, 1.0),
    };
    Element::new(Kind::Progress).set(share, Prop::Number)
}

pub fn count_badge(content: impl Value<String>) -> Element<Text> {
    const PILL: Style = style()
        .px(2)
        .min_width(20.0)
        .text_align(Align::Center)
        .rounded_full()
        .bg(Danger)
        .color(ON_DANGER)
        .small()
        .semibold();
    const DOT: Style = style().px(0).min_width(8.0).width(8.0).height(8.0);
    let content = Rc::new(move || content.read());
    let shown = content.clone();
    text(move || shown())
        .style(PILL)
        .when(move || content().is_empty(), DOT)
}

pub fn toggle(on: State<bool>) -> Element<Toggle> {
    switch(Kind::Toggle, on)
}

pub fn checkbox(label: impl Value<String>, on: State<bool>) -> Element<Checkbox> {
    switch(Kind::Checkbox, on).set(label, Prop::Text)
}

fn switch<K: Control>(kind: Kind, on: State<bool>) -> Element<K> {
    Element::new(kind)
        .with(move |id| {
            edit(id, |node| {
                node.toggle = Some(Rc::new(move |value| on.set(value)))
            })
        })
        .set(on, Prop::On)
}

pub fn button(title: impl Value<String>, action: impl Fn() + 'static) -> Element<Button> {
    Element::new(Kind::Button)
        .runs(action)
        .set(title, Prop::Text)
}

impl<K: 'static> Element<K> {
    pub fn enabled(self, enabled: impl Value<bool>) -> Self
    where
        K: Control,
    {
        let enabled: Rc<dyn Fn() -> bool> = Rc::new(move || enabled.read());
        let value = enabled.clone();
        self.with(|id| edit(id, |node| node.enabled = Some(value)))
            .set(move || enabled(), Prop::Enabled)
    }
}

impl<K: 'static> Element<K> {
    pub fn placeholder(self, placeholder: impl Value<String>) -> Self
    where
        K: Entry,
    {
        K::set_placeholder(self, placeholder)
    }
}

impl<K: 'static> Element<K> {
    pub fn help(self, help: impl Value<String>) -> Self
    where
        K: Helped,
    {
        self.set(help, Prop::Help)
    }

    pub fn error(mut self, error: impl Value<Option<String>>) -> Self
    where
        K: Helped,
    {
        self.errors.insert(0, Rc::new(move |_| error.read()));
        self
    }
}

const ON_DANGER: Color = Color::hex(0xFFFFFF).dark(0x000000);

impl Element<Button> {
    pub fn icon(self, icon: impl Value<Icon>) -> Self {
        self.set(icon, Prop::Icon)
    }

    pub fn plain(self) -> Self {
        self.color(Accent)
    }

    pub fn danger(self) -> Self {
        self.style(style().bg(Danger).color(ON_DANGER))
    }
}

fn written<K: Written>(kind: Kind, value: State<String>) -> Element<K> {
    receiving(kind, move || value.get(), move |text| value.set(text))
}

fn receiving<K: Written>(
    kind: Kind,
    value: impl Fn() -> String + 'static,
    change: impl Fn(String) + 'static,
) -> Element<K> {
    let value: Rc<dyn Fn() -> String> = Rc::new(value);
    let shown = value.clone();
    let value = move || value();
    Element::new(kind)
        .receives(change)
        .with(move |id| edit(id, |node| node.value = Some(shown)))
        .set(value, Prop::Value)
}

pub fn field(value: State<String>) -> Element<Field> {
    written(Kind::Field, value)
}

impl Element<Field> {
    pub fn kind(mut self, kind: Input) -> Self {
        let setup = move |id| send(Op::Set(id, Prop::Input(kind)));
        self.setup.insert(0, Box::new(setup));
        self
    }

    pub fn on_submit(self, action: impl Fn() + 'static) -> Self {
        self.runs(action)
    }

    pub fn capitals(self, capitals: Capitals) -> Self {
        self.sets(Prop::Capitals(capitals))
    }

    pub fn correction(self, correction: bool) -> Self {
        self.sets(Prop::Correction(correction))
    }

    pub fn return_key(self, key: ReturnKey) -> Self {
        self.sets(Prop::ReturnKey(key))
    }

    pub fn autofill(self, autofill: Autofill) -> Self {
        self.sets(Prop::Autofill(autofill))
    }

    pub fn counter(self) -> Self {
        self.sets(Prop::Counter(true))
    }

    pub fn max_length(self, count: u32) -> Self {
        self.sets(Prop::MaxLength(count)).with(move |id| {
            wrap_input(id, |change| {
                Rc::new(move |text| change(text.chars().take(count as usize).collect()))
            })
        })
    }
}

pub fn slider(value: State<f64>, range: RangeInclusive<f64>) -> Element<Slider> {
    let (min, max) = range.into_inner();
    Element::new(Kind::Slider)
        .with(move |id| {
            edit(id, |node| {
                node.slide = Some(Rc::new(move |number| value.set(number)));
                node.range = Some((min, max));
            });
        })
        .step(0.0)
        .set(value, Prop::Number)
}

impl Element<Slider> {
    pub fn step(self, step: f64) -> Self {
        self.with(move |id| {
            if let Some((min, max)) = read(id, |node| node.range) {
                send(Op::Set(id, Prop::Range { min, max, step }));
            }
        })
    }
}

pub fn date(value: State<String>) -> Element<Date> {
    written(Kind::Date, value)
}

pub fn time(value: State<String>) -> Element<Date> {
    date(value).moment(MomentKind::Time)
}

pub fn date_time(value: State<String>) -> Element<Date> {
    date(value).moment(MomentKind::DateTime)
}

pub fn date_range(start: State<String>, end: State<String>) -> Element<Date> {
    let range = move || match (start.get(), end.get()) {
        (start, end) if start.is_empty() || end.is_empty() => String::new(),
        (start, end) => format!("{start}/{end}"),
    };
    let change = move |range: String| {
        let (first, last) = range.split_once('/').unwrap_or_default();
        start.set(first.into());
        end.set(last.into());
    };
    receiving(Kind::Date, range, change).moment(MomentKind::DateRange)
}

impl Element<Date> {
    fn limit(mut self, limit: impl Fn(&mut Moment) + 'static) -> Self {
        self.limits.push(Box::new(limit));
        self
    }

    fn moment(self, kind: MomentKind) -> Self {
        self.limit(move |moment| moment.kind = kind)
    }

    pub fn min(self, min: impl Value<String>) -> Self {
        self.limit(move |moment| moment.min = Some(min.read()).filter(|min| !min.is_empty()))
    }

    pub fn max(self, max: impl Value<String>) -> Self {
        self.limit(move |moment| moment.max = Some(max.read()).filter(|max| !max.is_empty()))
    }
}

pub fn select<T: Clone + PartialEq + 'static>(
    value: State<T>,
    options: impl IntoIterator<Item = (T, impl Into<String>)>,
) -> Element<Picker> {
    choices(Kind::Select, value, options)
}

pub fn radio<T: Clone + PartialEq + 'static>(
    value: State<T>,
    options: impl IntoIterator<Item = (T, impl Into<String>)>,
) -> Element<Radio> {
    choices(Kind::Radio, value, options)
}

pub fn segmented<T: Clone + PartialEq + 'static>(
    value: State<T>,
    options: impl IntoIterator<Item = (T, impl Into<String>)>,
) -> Element<Segments> {
    choices(Kind::Segments, value, options)
}

fn choices<T: Clone + PartialEq + 'static, K: Control>(
    kind: Kind,
    value: State<T>,
    options: impl IntoIterator<Item = (T, impl Into<String>)>,
) -> Element<K> {
    let options = options
        .into_iter()
        .map(|(value, label)| (value, label.into()));
    let (values, labels): (Vec<T>, Vec<String>) = options.unzip();
    let values = Rc::new(values);
    let choices = values.clone();
    let choose = move |index: usize| {
        if let Some(choice) = choices.get(index) {
            value.set(choice.clone());
        }
    };
    let choice = move || values.iter().position(|choice| *choice == value.get());
    Element::new(kind)
        .with(|id| {
            edit(id, |node| node.choose = Some(Rc::new(choose)));
            send(Op::Set(id, Prop::Options(labels)));
        })
        .set(choice, Prop::Choice)
}

pub fn native(name: &'static str, value: impl Value<String>) -> Element<Native> {
    Element::new(Kind::Native)
        .set(name, Prop::Native)
        .set(value, Prop::Value)
}

pub fn native_data<T: Serialize>(
    name: &'static str,
    value: impl Fn() -> T + 'static,
) -> Element<Native> {
    native(name, move || encode(&value()))
}

impl Element<Native> {
    pub fn on_data<T: DeserializeOwned>(
        self,
        action: impl Fn(Result<T, String>) + 'static,
    ) -> Self {
        self.on_event(move |text| action(decode(&text)))
    }

    pub fn on_event(self, action: impl Fn(String) + 'static) -> Self {
        self.receives(action)
    }
}

type Refresh = Rc<dyn Fn(Box<dyn FnOnce()>)>;

pub struct Screen<C> {
    setup: Vec<Box<dyn FnOnce(Id)>>,
    actions: Vec<Element<Button>>,
    refreshes: Vec<Refresh>,
    header: Header,
    title: Option<Element<Plain>>,
    details: Vec<Change<PageDetails>>,
    content: C,
}

pub fn screen(title: impl Value<String>) -> Screen<()> {
    Screen {
        setup: vec![Box::new(|id| bind(id, title, Prop::Text))],
        actions: vec![],
        refreshes: vec![],
        header: Header::default(),
        title: None,
        details: vec![],
        content: (),
    }
}

impl<C> Screen<C> {
    pub fn search(mut self, placeholder: impl Value<String>, text: State<String>) -> Self {
        self.setup.push(Box::new(move |id| {
            edit(id, |node| {
                node.input = Some(Rc::new(move |value| text.set(value)))
            });
            bind(id, placeholder, |text| Prop::Search(Some(text)));
            undo(id, Prop::Search(None));
        }));
        self
    }

    pub fn refreshes(mut self, query: impl Refreshable) -> Self {
        self.refreshes
            .push(Rc::new(move |done| query.refresh(done)));
        self
    }

    pub fn on_refresh<F: Future<Output = ()> + 'static>(
        mut self,
        action: impl Fn() -> F + 'static,
    ) -> Self {
        self.refreshes.push(Rc::new(move |done| {
            let work = action();
            spawn(async move {
                work.await;
                done();
            });
        }));
        self
    }

    pub fn action(
        mut self,
        icon: impl Value<Icon>,
        label: impl Value<String>,
        action: impl Fn() + 'static,
    ) -> Self {
        self.actions.push(header_button(icon, label).runs(action));
        self
    }

    pub fn start_action(
        mut self,
        icon: impl Value<Icon>,
        label: impl Value<String>,
        action: impl Fn() + 'static,
    ) -> Self {
        let button = header_button(icon, label).runs(action);
        self.actions.push(button.sets(Prop::AtStart(true)));
        self
    }

    pub fn menu(
        mut self,
        icon: impl Value<Icon>,
        label: impl Value<String>,
        items: impl Value<Vec<Item>>,
    ) -> Self {
        let button = header_button(icon, label).with(|id| show_items(id, items));
        self.actions.push(button);
        self
    }

    pub fn badge(mut self, badge: impl Value<Option<String>>) -> Self {
        let button = self.actions.pop();
        let button = button
            .expect("on a screen, write .badge(...) just after the .action(...) it belongs to");
        self.actions.push(button.badge(badge));
        self
    }

    pub fn scroller(mut self, scroller: Scroller) -> Self {
        self.setup
            .push(Box::new(move |id| scroller.follow(id, |_| None)));
        self
    }

    fn detail(mut self, change: impl Fn(&mut PageDetails) + 'static) -> Self {
        self.details.push(Box::new(change));
        self
    }

    pub fn description(self, text: impl Value<String>) -> Self {
        self.detail(move |details| details.description = Some(text.read()))
    }

    pub fn share_image(self, source: impl Value<String>) -> Self {
        self.detail(move |details| details.image = Some(image_address(source.read())))
    }

    pub fn canonical(self, address: impl Value<String>) -> Self {
        self.detail(move |details| details.address = Some(address.read()))
    }

    pub fn large_title(mut self) -> Self {
        self.header.large = true;
        self
    }

    pub fn no_header(mut self) -> Self {
        self.header.hidden = true;
        self
    }

    pub fn title_view(mut self, view: impl View) -> Self {
        self.title = Some(Element::new(Kind::Title).with(|id| view.build(id)));
        self
    }

    pub fn content<V: View>(self, content: V) -> Screen<V> {
        Screen {
            setup: self.setup,
            actions: self.actions,
            refreshes: self.refreshes,
            header: self.header,
            title: self.title,
            details: self.details,
            content,
        }
    }
}

fn header_button(icon: impl Value<Icon>, label: impl Value<String>) -> Element<Button> {
    Element::new(Kind::Action).icon(icon).label(label)
}

impl<C: View> View for Screen<C> {
    fn build(self, parent: Id) {
        let screen = screen_of(parent);
        self.setup.into_iter().for_each(|setup| setup(screen));
        if !self.refreshes.is_empty() {
            follow_pulls(screen, self.refreshes);
        }
        if self.header != Header::default() {
            send(Op::Set(screen, Prop::Header(self.header)));
            undo(screen, Prop::Header(Header::default()));
        }
        if !self.details.is_empty() {
            let details = all_of(PageDetails::default(), self.details);
            bind(screen, details, Prop::Details);
            undo(screen, Prop::Details(PageDetails::default()));
        }
        self.title.build(parent);
        self.actions.build(parent);
        self.content.build(parent);
    }
}

fn follow_pulls(screen: Id, refreshes: Vec<Refresh>) {
    let running = Rc::new(Cell::new(0));
    let pull = move || {
        if running.get() > 0 {
            return;
        }
        running.set(refreshes.len());
        send(Op::Set(screen, Prop::Refreshing(true)));
        for refresh in &refreshes {
            let running = running.clone();
            let done = in_scope(move |()| {
                running.set(running.get() - 1);
                if running.get() == 0 {
                    send(Op::Set(screen, Prop::Refreshing(false)));
                }
            });
            refresh(Box::new(move || done(())));
        }
    };
    edit(screen, |node| node.pull = Some(Rc::new(pull)));
    send(Op::Set(screen, Prop::Refreshable(true)));
    undo(screen, Prop::Refreshing(false));
    undo(screen, Prop::Refreshable(false));
}
