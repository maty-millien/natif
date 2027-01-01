use std::sync::Arc;

use serde::Serialize;

use crate::task::Work;

pub type Id = usize;

pub const SHIPPED: &str = "asset:";

pub trait Host: 'static {
    fn apply(&self, ops: Vec<Op>);
    fn load(&self, store: Store, key: &str) -> Option<String>;
    fn save(&self, store: Store, key: &str, value: Option<&str>);
    fn waker(&self) -> Arc<dyn Fn(Id) + Send + Sync>;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Store {
    Plain,
    Secret,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub enum Op {
    Theme(Theme),
    Create(Id, Kind),
    Set(Id, Prop),
    Insert { parent: Id, child: Id, index: usize },
    Remove(Id),
    Rows(Id, Vec<u64>),
    Tabs(Vec<Tab>),
    Select(usize),
    Push { screen: Id, path: String },
    Replace { screen: Id, path: String },
    Pop,
    Panel(Id),
    ClosePanel,
    Alert(Alert),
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
    Date,
    Native,
    Image,
    Icon,
    Spinner,
    List,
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
    Options(Vec<String>),
    Choice(Option<usize>),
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
    pub radius: f32,
    pub border: Option<(f32, Rgb)>,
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
