use std::sync::Arc;

use serde::{Deserialize, Serialize};

use crate::task::Work;

pub type Id = usize;

pub const SHIPPED: &str = "asset:";

pub trait Host: 'static {
    fn apply(&self, ops: Vec<Op>);
    fn load(&self, store: Store, key: &str) -> Option<String>;
    fn save(&self, store: Store, key: &str, value: Option<&str>);
    fn waker(&self) -> Arc<dyn Fn(Id) + Send + Sync>;
    fn device(&self) -> Device;
    fn now(&self) -> u64;
    fn locale(&self) -> Locale;
    fn format(&self, language: &str, value: Format) -> String;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Store {
    Plain,
    Secret,
}

#[allow(clippy::large_enum_variant)]
#[derive(Clone, Debug, PartialEq, Serialize)]
pub enum Op {
    Theme(Theme),
    Language(String),
    Words(Vec<(Word, String)>),
    Mode(Mode),
    Orientation(Orientation),
    Channels(Vec<Channel>),
    Notify(Id, Notification),
    CancelNotification(Option<String>),
    PushToken(Id),
    Create(Id, Kind),
    Set(Id, Prop),
    Insert {
        parent: Id,
        child: Id,
        index: usize,
    },
    Remove(Id),
    Rows(Id, Vec<u64>),
    Scroll(Id, ScrollTo),
    Tabs(Vec<Tab>),
    Title(usize, String),
    Badge(usize, Option<String>),
    Select(usize),
    Push {
        screen: Id,
        path: String,
        full: bool,
    },
    Replace {
        screen: Id,
        path: String,
    },
    Pop,
    Panel(Id, PanelShape),
    ClosePanel,
    Alert(Alert),
    Sheet(Alert),
    Toast(Toast),
    Fetch(Id, Request),
    Abort(Id),
    Ask(Id, Permission),
    Check(Id, Permission),
    Settings(Id),
    Disk(Id, Disk),
    Pick(Id, Pick),
    Share(Id, Share),
    Copy(Id, Clip),
    Paste(Id),
    Photo(Id, PhotoSource),
    Locate(Id),
    Link(Id, String),
    Focus(Option<Id>),
    Wait(Id, u32),
    Work(Id, Work),
    Call(Id, String, String),
    Listen(Id, String, String),
    Unlisten(Id),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub enum Permission {
    Camera,
    Microphone,
    Location,
    Notifications,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub enum PhotoSource {
    Camera,
    Library,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub enum Kind {
    Screen,
    Action,
    Col,
    Row,
    Layers,
    Grid,
    Text,
    Button,
    Field,
    Toggle,
    Slider,
    Select,
    Radio,
    Segments,
    Checkbox,
    Menu,
    Progress,
    Date,
    Native,
    Image,
    Icon,
    Spinner,
    List,
    Title,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub enum Prop {
    Text(String),
    Spans(Vec<Span>),
    Value(String),
    Placeholder(String),
    Input(Input),
    Capitals(Capitals),
    Correction(bool),
    ReturnKey(ReturnKey),
    MaxLength(u32),
    Counter(bool),
    Help(String),
    Error(Option<String>),
    On(bool),
    Enabled(bool),
    Source(String),
    Icon(Icon),
    Label(String),
    Search(Option<String>),
    Scrolls(bool),
    Refreshable(bool),
    Refreshing(bool),
    Tappable(bool),
    DoubleTappable(bool),
    LongPressable(bool),
    Watched(bool),
    Selectable(bool),
    Autofill(Autofill),
    Described(Description),
    Grouped(bool),
    Unread(bool),
    TestId(String),
    Options(Vec<String>),
    Choice(Option<usize>),
    Items(Vec<MenuItem>),
    Moment(Moment),
    Badge(Option<String>),
    Header(Header),
    AtStart(bool),
    Guarded(bool),
    Link(String),
    Details(PageDetails),
    Groups(Vec<Group>),
    Swipes(Vec<Swipe>),
    Loading(ImageLoading),
    Native(String),
    Style(Style),
    Range { min: f64, max: f64, step: f64 },
    Number(f64),
    Enter(Style),
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize)]
pub enum Input {
    #[default]
    Text,
    Multiline,
    Email,
    Password,
    Number,
    Url,
    Phone,
    Whole,
    Code,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub enum Capitals {
    Never,
    Sentences,
    Words,
    All,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub enum ReturnKey {
    Done,
    Next,
    Go,
    Search,
    Send,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Span {
    pub text: String,
    pub icon: Option<Icon>,
    pub style: Style,
    pub tappable: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Tab {
    pub title: String,
    pub icon: Icon,
    pub screen: Id,
    pub path: String,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Alert {
    pub id: Id,
    pub title: String,
    pub message: String,
    pub buttons: Vec<AlertButton>,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct AlertButton {
    pub title: String,
    pub role: Role,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Toast {
    pub id: Id,
    pub text: String,
    pub button: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct PanelShape {
    pub sizes: Vec<PanelSize>,
    pub locked: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub enum PanelSize {
    Fit,
    Share(f32),
    Full,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize)]
pub struct Header {
    pub large: bool,
    pub hidden: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct MenuItem {
    pub index: usize,
    pub title: String,
    pub icon: Option<Icon>,
    pub danger: bool,
    pub enabled: bool,
    pub checked: bool,
    pub items: Vec<MenuItem>,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Moment {
    pub kind: MomentKind,
    pub min: Option<String>,
    pub max: Option<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub enum MomentKind {
    Date,
    Time,
    DateTime,
    DateRange,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub enum Role {
    Normal,
    Cancel,
    Danger,
}

#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize)]
pub struct Request {
    pub method: String,
    pub url: String,
    pub headers: Vec<(String, String)>,
    pub body: Option<Body>,
    pub files: Vec<Upload>,
    pub timeout: u32,
}

#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize)]
pub enum Body {
    Text(String),
    Base64(String),
    File(String),
}

#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize)]
pub struct Upload {
    pub field: String,
    pub address: String,
    pub name: String,
    pub kind: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Response {
    pub status: u16,
    pub headers: Vec<(String, String)>,
    pub body: Vec<u8>,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub enum Disk {
    Read(String),
    Write { path: String, base64: String },
    Import { address: String, path: String },
    List(String),
    Move { from: String, to: String },
    Delete(String),
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Pick {
    pub kinds: Vec<String>,
    pub many: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct Share {
    pub text: Option<String>,
    pub link: Option<String>,
    pub files: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub enum Clip {
    Text(String),
    Image(String),
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize)]
pub enum Network {
    #[default]
    Wifi,
    Mobile,
    Other,
    Offline,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub struct Rgb {
    pub light: u32,
    pub dark: u32,
    pub alpha: u8,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub struct Theme {
    pub accent: Rgb,
    pub on_accent: Rgb,
    pub background: Rgb,
    pub surface: Rgb,
    pub foreground: Rgb,
    pub muted: Rgb,
    pub border: Rgb,
    pub danger: Rgb,
    pub family: Option<&'static str>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize)]
pub struct Style {
    pub padding: Edges,
    pub gap: f32,
    pub width: Option<Length>,
    pub height: Option<f32>,
    pub min_width: Option<f32>,
    pub max_width: Option<f32>,
    pub min_height: Option<f32>,
    pub max_height: Option<f32>,
    pub grow: Option<f32>,
    pub wrap: bool,
    pub top: Option<f32>,
    pub end: Option<f32>,
    pub bottom: Option<f32>,
    pub start: Option<f32>,
    pub depth: Option<i32>,
    pub pinned: bool,
    pub align: Option<Align>,
    pub justify: Option<Justify>,
    pub background: Option<Rgb>,
    pub color: Option<Rgb>,
    pub corners: Corners,
    pub border: Option<Line>,
    pub shadow: Option<Shadow>,
    pub font: Option<Font>,
    pub weight: Option<Weight>,
    pub text_align: Option<Align>,
    pub max_lines: Option<u32>,
    pub place: Option<Place>,
    pub columns: Option<u32>,
    pub gradient: Option<Gradient>,
    pub family: Option<&'static str>,
    pub text_size: Option<f32>,
    pub opacity: Option<f32>,
    pub scale: Option<f32>,
    pub rotate: Option<f32>,
    pub offset: Option<(f32, f32)>,
    pub animate: Option<u32>,
    pub fit: Option<Fit>,
    pub clip: bool,
    pub ratio: Option<f32>,
    pub italic: bool,
    pub underline: bool,
    pub strike: bool,
    pub line_height: Option<f32>,
    pub letter_spacing: Option<f32>,
    pub uppercase: bool,
    pub stretch: bool,
    pub disabled: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize)]
pub struct Corners {
    pub top_start: f32,
    pub top_end: f32,
    pub bottom_end: f32,
    pub bottom_start: f32,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct Line {
    pub widths: Edges,
    pub color: Rgb,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Mode {
    #[default]
    System,
    Light,
    Dark,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize)]
pub enum Touch {
    Pressed,
    Hovered,
    Focused,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub enum Autofill {
    Username,
    Password,
    NewPassword,
    Name,
    FirstName,
    LastName,
    Email,
    Phone,
    Street,
    City,
    PostalCode,
    Country,
    Code,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub enum Part {
    Button,
    Link,
    Heading,
    Image,
    Checkbox,
    Tab,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct Description {
    pub part: Option<Part>,
    pub hint: Option<String>,
    pub value: Option<String>,
    pub selected: Option<bool>,
    pub expanded: Option<bool>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum System {
    Ios,
    Android,
    Web,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DeviceKind {
    Phone,
    Tablet,
    Computer,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Device {
    pub system: System,
    pub system_version: String,
    pub kind: DeviceKind,
    pub model: String,
    pub memory: Option<u64>,
    pub id: String,
    pub app_version: String,
    pub app_build: String,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Window {
    pub width: f32,
    pub height: f32,
    pub safe: Edges,
    pub density: f32,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub enum Length {
    Points(f32),
    Percent(f32),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub enum Fit {
    Fill,
    Inside,
    Natural,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub struct Gradient {
    pub from: Rgb,
    pub to: Rgb,
    pub direction: Direction,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub enum Direction {
    Down,
    End,
    DownEnd,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub enum Place {
    TopStart,
    Top,
    TopEnd,
    Start,
    Center,
    End,
    BottomStart,
    Bottom,
    BottomEnd,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize)]
pub struct Edges {
    pub top: f32,
    pub end: f32,
    pub bottom: f32,
    pub start: f32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub enum Align {
    Start,
    Center,
    End,
    Stretch,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub enum Justify {
    Start,
    Center,
    End,
    Between,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub enum Shadow {
    Sm,
    Md,
    Lg,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub enum Font {
    Small,
    Body,
    Large,
    Title,
    Display,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub enum Weight {
    Regular,
    Medium,
    Semibold,
    Bold,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub enum Icon {
    Add,
    Back,
    Bell,
    Book,
    Calendar,
    Camera,
    Cart,
    Check,
    Close,
    Delete,
    Down,
    Edit,
    Heart,
    HeartFilled,
    Home,
    Info,
    List,
    Lock,
    Mail,
    More,
    Next,
    Person,
    Phone,
    Pin,
    Refresh,
    Search,
    Send,
    Settings,
    Share,
    Star,
    StarFilled,
    Up,
    Warning,
    Custom(&'static str),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub enum ScrollTo {
    Top,
    End,
    Row(usize),
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Group {
    pub title: String,
    pub start: usize,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Swipe {
    pub title: String,
    pub icon: Icon,
    pub color: Rgb,
    pub at_start: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct ImageLoading {
    pub headers: Vec<(String, String)>,
    pub placeholder: Option<String>,
    pub preview: Option<String>,
    pub failed: Option<String>,
    pub fade: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize)]
pub enum Orientation {
    #[default]
    Free,
    Portrait,
    Landscape,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Channel {
    pub id: String,
    pub name: String,
    pub is_urgent: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Notification {
    pub id: String,
    pub title: String,
    pub body: String,
    pub page: Option<String>,
    pub channel: Option<String>,
    pub when: When,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub enum When {
    Now,
    After(u32),
    At(String),
    Daily(String),
    Weekly { day: u8, time: String },
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Locale {
    pub language: String,
    pub region: String,
    pub wanted: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub enum Format {
    Number { value: f64, decimals: Option<u8> },
    Percent(f64),
    Money { value: f64, currency: String },
    Date { value: String, style: DateStyle },
    Time(String),
    DateTime { value: String, style: DateStyle },
    Ago(i64),
    Plural(f64),
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize)]
pub enum DateStyle {
    Short,
    #[default]
    Medium,
    Long,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize)]
pub enum Word {
    Actions,
    Back,
    Cancel,
    Clear,
    Close,
    Loading,
    Ok,
    Resize,
    Search,
    Start,
    End,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
pub struct PageDetails {
    pub description: Option<String>,
    pub image: Option<String>,
    pub address: Option<String>,
}
