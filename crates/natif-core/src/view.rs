use std::marker::PhantomData;
use std::ops::RangeInclusive;
use std::rc::Rc;

use serde::{Serialize, de::DeserializeOwned};

use crate::data::{States, set_states};
use crate::device::Photo;
use crate::native::{decode, encode};
use crate::nav::{Page, Section, go, section, set_login};
use crate::node::{attach, bind, create, edit, read, screen_of};
use crate::protocol::{Icon, Id, Input, Kind, Op, Prop, SHIPPED, Theme};
use crate::runtime::{State, current_scope, effect, on_close, send, within};
use crate::style::colors::{Accent, Danger};
use crate::style::{Color, Condition, Style, resolve, set_theme, style};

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
tuple_views!(A B C D E F G H I J K L);

pub trait Value<T>: 'static {
    fn read(&self) -> T;
}

impl<T, R: Into<T>, F: Fn() -> R + 'static> Value<T> for F {
    fn read(&self) -> T {
        self().into()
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
fixed_values!(&'static str => String, String => String, bool => bool, Icon => Icon, Photo => String);

impl<T: Clone + 'static> Value<Vec<T>> for Vec<T> {
    fn read(&self) -> Vec<T> {
        self.clone()
    }
}

pub struct Element<K> {
    kind: Kind,
    setup: Vec<Box<dyn FnOnce(Id)>>,
    pub(crate) layers: Vec<(Condition, Style)>,
    marker: PhantomData<K>,
}

pub struct Plain;
pub struct Image;
pub struct Col;
pub struct Row;
pub struct Grid;
pub struct Slider;
pub struct Button;
pub struct Toggle;
pub struct Field;
pub struct Picker;
pub struct Native;

pub trait Spaced: 'static {}
impl Spaced for Col {}
impl Spaced for Row {}
impl Spaced for Grid {}

pub trait Stack: Spaced {}
impl Stack for Col {}
impl Stack for Row {}

pub trait Control: 'static {}
impl Control for Button {}
impl Control for Toggle {}
impl Control for Field {}
impl Control for Picker {}
impl Control for Slider {}

pub trait Entry: Control {}
impl Entry for Field {}
impl Entry for Picker {}

impl<K: 'static> Element<K> {
    fn new(kind: Kind) -> Self {
        Self {
            kind,
            setup: vec![],
            layers: vec![],
            marker: PhantomData,
        }
    }

    fn with(mut self, setup: impl FnOnce(Id) + 'static) -> Self {
        self.setup.push(Box::new(setup));
        self
    }

    fn set<T: 'static>(self, value: impl Value<T>, prop: fn(T) -> Prop) -> Self {
        self.with(move |id| bind(id, value, prop))
    }

    fn runs(self, action: impl Fn() + 'static) -> Self {
        self.with(|id| edit(id, |node| node.tap = Some(Rc::new(action))))
    }

    fn receives(self, change: impl Fn(String) + 'static) -> Self {
        self.with(|id| edit(id, |node| node.input = Some(Rc::new(change))))
    }

    pub fn enter(self, style: Style) -> Self {
        self.with(move |id| send(Op::Set(id, Prop::Enter(style.into()))))
    }

    pub fn label(self, label: impl Value<String>) -> Self {
        self.set(label, Prop::Label)
    }

    pub fn on_tap(self, action: impl Fn() + 'static) -> Self {
        self.runs(action)
            .with(|id| send(Op::Set(id, Prop::Tappable(true))))
    }

    pub fn opens(self, page: Page) -> Self {
        self.on_tap(move || go(page.clone()))
    }
}

impl<K: 'static> View for Element<K> {
    fn build(self, parent: Id) {
        let id = create(Some(self.kind), Some(parent));
        self.setup.into_iter().for_each(|setup| setup(id));
        if !self.layers.is_empty() {
            bind(id, move || resolve(&self.layers), Prop::Style);
        }
        attach(id);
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
        self.with(|id| send(Op::Set(id, Prop::Scrolls(true))))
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

pub fn text(content: impl Value<String>) -> Element<Plain> {
    Element::new(Kind::Text).set(content, Prop::Text)
}

pub fn image(source: impl Value<String>) -> Element<Image> {
    Element::new(Kind::Image).set(source, |source: String| {
        let is_shipped = !source.is_empty() && !source.contains([':', '/']);
        Prop::Source(match is_shipped {
            true => format!("{SHIPPED}{source}"),
            false => source,
        })
    })
}

pub fn icon(icon: impl Value<Icon>) -> Element<Plain> {
    Element::new(Kind::Icon).set(icon, Prop::Icon)
}

pub fn spinner() -> Element<Plain> {
    Element::new(Kind::Spinner)
}

pub fn toggle(on: State<bool>) -> Element<Toggle> {
    Element::new(Kind::Toggle)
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

impl<K: Control> Element<K> {
    pub fn enabled(self, enabled: impl Value<bool>) -> Self {
        self.set(enabled, Prop::Enabled)
    }
}

impl<K: Entry> Element<K> {
    pub fn placeholder(self, placeholder: impl Value<String>) -> Self {
        self.set(placeholder, Prop::Placeholder)
    }
}

impl Element<Button> {
    pub fn icon(self, icon: impl Value<Icon>) -> Self {
        self.set(icon, Prop::Icon)
    }

    pub fn plain(self) -> Self {
        self.color(Accent)
    }

    pub fn danger(self) -> Self {
        let text = Color::hex(0xFFFFFF).dark(0x000000);
        self.style(style().bg(Danger).color(text))
    }
}

pub fn field(value: State<String>) -> Element<Field> {
    Element::new(Kind::Field)
        .receives(move |text| value.set(text))
        .set(value, Prop::Value)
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

pub fn date(value: State<String>) -> Element<Picker> {
    Element::new(Kind::Date)
        .receives(move |day| value.set(day))
        .set(value, Prop::Value)
}

pub fn select<T: Clone + PartialEq + 'static>(
    value: State<T>,
    options: impl IntoIterator<Item = (T, impl Into<String>)>,
) -> Element<Picker> {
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
    Element::new(Kind::Select)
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

pub struct Screen<C> {
    setup: Vec<Box<dyn FnOnce(Id)>>,
    actions: Vec<Element<Button>>,
    content: C,
}

pub fn screen(title: impl Value<String>) -> Screen<()> {
    Screen {
        setup: vec![Box::new(|id| bind(id, title, Prop::Text))],
        actions: vec![],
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
        }));
        self
    }

    pub fn action(
        mut self,
        icon: impl Value<Icon>,
        label: impl Value<String>,
        action: impl Fn() + 'static,
    ) -> Self {
        let button = Element::new(Kind::Action)
            .runs(action)
            .icon(icon)
            .label(label);
        self.actions.push(button);
        self
    }

    pub fn content<V: View>(self, content: V) -> Screen<V> {
        Screen {
            setup: self.setup,
            actions: self.actions,
            content,
        }
    }
}

impl<C: View> View for Screen<C> {
    fn build(self, parent: Id) {
        let screen = screen_of(parent);
        self.setup.into_iter().for_each(|setup| setup(screen));
        self.actions.build(parent);
        self.content.build(parent);
    }
}
