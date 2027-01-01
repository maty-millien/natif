use std::cell::{Cell, RefCell};
use std::fmt;
use std::marker::PhantomData;

use crate::data::saved;
use crate::runtime::{State, detached, effect, host, send, state};
use crate::view::Value;
use crate::words::{self, LANGUAGES};
use crate::{DateStyle, Format, Locale, Op, Word};

pub struct BuiltIn {
    pub name: &'static str,
    pub texts: [&'static str; 10],
}

#[doc(hidden)]
pub struct Texts {
    pub languages: &'static [&'static str],
    pub default: &'static str,
    pub words: &'static [(&'static str, &'static str, &'static str)],
}

inventory::collect!(Texts);

#[derive(Clone, Copy)]
struct Chosen {
    locale: State<Locale>,
    language: State<String>,
    asked: State<Option<String>>,
}

thread_local! {
    static CHOSEN: Cell<Option<Chosen>> = const { Cell::new(None) };
}

fn texts() -> impl Iterator<Item = &'static Texts> {
    inventory::iter::<Texts>.into_iter()
}

pub fn start(locale: Locale) {
    let chosen = Chosen {
        locale: detached(|| state(locale)),
        language: detached(|| state(String::new())),
        asked: saved("natif-language", None),
    };
    CHOSEN.set(Some(chosen));
    detached(|| {
        effect(move || {
            let wanted = chosen.locale.get().wanted;
            let wanted: Vec<_> = chosen.asked.get().into_iter().chain(wanted).collect();
            chosen.language.set(best(&wanted));
        });
        let sent = RefCell::new(String::new());
        effect(move || {
            let language = chosen.language.get();
            if sent.replace(language.clone()) != language {
                send(Op::Language(language));
                send(Op::Words(platform_words()));
            }
        });
    });
}

pub fn set_locale(locale: Locale) {
    if let Some(chosen) = CHOSEN.get() {
        chosen.locale.set(locale);
    }
}

fn best(wanted: &[String]) -> String {
    let mut languages: Vec<_> = texts().flat_map(|texts| texts.languages).copied().collect();
    if languages.is_empty() {
        languages = LANGUAGES.into();
    }
    let default = texts().next().map_or(LANGUAGES[0], |texts| texts.default);
    let mut found = wanted
        .iter()
        .filter_map(|wanted| closest(wanted, &languages));
    found.next().unwrap_or(default).into()
}

fn closest(wanted: &str, languages: &[&'static str]) -> Option<&'static str> {
    let wanted = wanted.replace('_', "-");
    let base = |language: &str| {
        language
            .split('-')
            .next()
            .unwrap_or_default()
            .to_lowercase()
    };
    let ends = wanted.match_indices('-').map(|(end, _)| end).rev();
    let shorter = ends.map(|end| &wanted[..end]);
    let mut exact = [wanted.as_str()].into_iter().chain(shorter);
    let exact = exact.find_map(|wanted| {
        let mut languages = languages.iter();
        languages.find(|language| language.eq_ignore_ascii_case(wanted))
    });
    let close = || {
        languages
            .iter()
            .find(|language| base(language) == base(&wanted))
    };
    exact.or_else(close).copied()
}

#[doc(hidden)]
pub fn language_among(languages: &[&'static str], default: &'static str) -> &'static str {
    closest(&language(), languages).unwrap_or(default)
}

pub fn language() -> String {
    let chosen = CHOSEN.get().filter(|chosen| chosen.language.is_alive());
    chosen.map_or_else(|| best(&[]), |chosen| chosen.language.get())
}

pub fn region() -> String {
    let chosen = CHOSEN.get().filter(|chosen| chosen.locale.is_alive());
    chosen.map_or_else(String::new, |chosen| chosen.locale.get().region)
}

pub fn set_language(language: Option<&str>) {
    if let Some(chosen) = CHOSEN.get() {
        chosen.asked.set(language.map(String::from));
    }
}

pub fn word(word: &BuiltIn) -> String {
    let language = language();
    let own = texts()
        .flat_map(|texts| texts.words)
        .find(|(known, name, _)| *known == language && *name == word.name);
    let built_in = closest(&language, &LANGUAGES);
    let index = LANGUAGES.iter().position(|known| Some(*known) == built_in);
    own.map_or(word.texts[index.unwrap_or_default()], |(_, _, text)| text)
        .into()
}

fn platform_words() -> Vec<(Word, String)> {
    let words = [
        (Word::Actions, &words::actions),
        (Word::Back, &words::back),
        (Word::Cancel, &words::cancel),
        (Word::Clear, &words::clear),
        (Word::Close, &words::close),
        (Word::End, &words::end),
        (Word::Loading, &words::loading),
        (Word::Ok, &words::ok),
        (Word::Resize, &words::resize),
        (Word::Search, &words::search),
        (Word::Start, &words::start),
    ];
    words.map(|(name, text)| (name, word(text))).into()
}

fn format(value: Format) -> String {
    let language = language();
    host().map_or_else(String::new, |host| host.format(&language, value))
}

#[diagnostic::on_unimplemented(
    message = "`{Self}` is not a number",
    label = "a number is needed here",
    note = "if it is a state, read it with `.get()`"
)]
pub trait Numeric: Copy {
    fn to_f64(self) -> f64;
}

macro_rules! numeric {
    ($($type:ty)*) => {
        $(impl Numeric for $type {
            fn to_f64(self) -> f64 {
                self as f64
            }
        })*
    };
}
numeric!(f32 f64 i8 i16 i32 i64 i128 isize u8 u16 u32 u64 u128 usize);

#[doc(hidden)]
pub fn plural(count: impl Numeric) -> String {
    format(Format::Plural(count.to_f64()))
}

pub struct Simple;
pub struct Decimal;
pub struct Dated;

#[derive(Clone)]
pub struct Formatted<K>(Format, PhantomData<K>);

impl<K> fmt::Display for Formatted<K> {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        f.write_str(&format(self.0.clone()))
    }
}

impl<K> From<Formatted<K>> for String {
    fn from(value: Formatted<K>) -> Self {
        value.to_string()
    }
}

impl<K: 'static> Value<String> for Formatted<K> {
    fn read(&self) -> String {
        self.to_string()
    }
}

fn formatted<K>(format: Format) -> Formatted<K> {
    Formatted(format, PhantomData)
}

pub fn number(value: impl Numeric) -> Formatted<Decimal> {
    formatted(Format::Number {
        value: value.to_f64(),
        decimals: None,
    })
}

impl Formatted<Decimal> {
    pub fn decimals(mut self, count: u8) -> Self {
        if let Format::Number { decimals, .. } = &mut self.0 {
            *decimals = Some(count);
        }
        self
    }
}

pub fn percent(share: impl Numeric) -> Formatted<Simple> {
    formatted(Format::Percent(share.to_f64()))
}

pub fn money(value: impl Numeric, currency: impl Into<String>) -> Formatted<Simple> {
    formatted(Format::Money {
        value: value.to_f64(),
        currency: currency.into(),
    })
}

pub fn format_date(day: impl Into<String>) -> Formatted<Dated> {
    formatted(Format::Date {
        value: day.into(),
        style: DateStyle::default(),
    })
}

pub fn format_date_time(moment: impl Into<String>) -> Formatted<Dated> {
    formatted(Format::DateTime {
        value: moment.into(),
        style: DateStyle::default(),
    })
}

impl Formatted<Dated> {
    fn styled(mut self, wanted: DateStyle) -> Self {
        if let Format::Date { style, .. } | Format::DateTime { style, .. } = &mut self.0 {
            *style = wanted;
        }
        self
    }

    pub fn short(self) -> Self {
        self.styled(DateStyle::Short)
    }

    pub fn long(self) -> Self {
        self.styled(DateStyle::Long)
    }
}

pub fn format_time(time: impl Into<String>) -> Formatted<Simple> {
    formatted(Format::Time(time.into()))
}

pub fn ago(seconds: i64) -> Formatted<Simple> {
    formatted(Format::Ago(seconds))
}
