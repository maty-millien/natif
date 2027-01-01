use objc2::AnyThread;
use objc2::rc::Retained;
use objc2_foundation::*;
use objc2_javascript_core::JSContext;
use objc2_ui_kit::*;

use natif_core::{DateStyle, Format, Kind, Locale, MomentKind, Word};

use crate::app::{app, later};
use crate::{date, screen, style};

const WANTED: &str = "AppleLanguages";
const CHOSEN: &str = "NatifLanguage";

thread_local! {
    static SCRIPT: Retained<JSContext> = unsafe { JSContext::new() };
}

fn wanted() -> Retained<NSArray<NSString>> {
    let defaults = NSUserDefaults::standardUserDefaults();
    let key = NSString::from_str(WANTED);
    let first = defaults
        .stringArrayForKey(&key)
        .and_then(|all| all.firstObject());
    let chosen = defaults.stringForKey(&NSString::from_str(CHOSEN));
    if chosen.is_none() || chosen != first {
        return NSLocale::preferredLanguages();
    }
    let settings = defaults.persistentDomainForName(unsafe { NSGlobalDomain });
    settings
        .and_then(|settings| settings.objectForKey(&key)?.downcast::<NSArray>().ok())
        .map(|all| unsafe { Retained::cast_unchecked(all) })
        .unwrap_or_else(NSLocale::preferredLanguages)
}

pub fn device() -> Locale {
    let wanted: Vec<_> = wanted().iter().map(|name| name.to_string()).collect();
    let region = NSLocale::currentLocale().regionCode();
    Locale {
        language: wanted.first().cloned().unwrap_or_default(),
        region: region.unwrap_or_default().to_string(),
        wanted,
    }
}

pub fn change(language: String) {
    let name = NSString::from_str(&language);
    app().language.replace(language);
    let direction = NSLocale::characterDirectionForLanguage(&name);
    let is_rtl = direction == NSLocaleLanguageDirection::RightToLeft;
    app().is_rtl.set(is_rtl);
    keep(&name);
    apply_direction();
    let mtm = app().mtm;
    UIApplication::sharedApplication(mtm).setAccessibilityLanguage(Some(&name), mtm);
    for node in app().nodes() {
        if node.kind == Kind::Date {
            let value = node.value.borrow().clone();
            node.set_value(value);
        }
        style::apply(&node, node.style.get());
        node.view.setNeedsLayout();
        node.refresh();
    }
    later(screen::report);
}

fn keep(language: &NSString) {
    let defaults = NSUserDefaults::standardUserDefaults();
    let known = NSBundle::mainBundle().localizations();
    let best = NSBundle::preferredLocalizationsFromArray_forPreferences(&known, Some(&wanted()));
    let (wanted, chosen) = (NSString::from_str(WANTED), NSString::from_str(CHOSEN));
    if best.firstObject().as_deref() != Some(language) {
        unsafe {
            defaults.setObject_forKey(Some(&NSArray::from_slice(&[language])), &wanted);
            defaults.setObject_forKey(Some(language), &chosen);
        }
    } else if defaults.stringForKey(&chosen).is_some() {
        defaults.removeObjectForKey(&wanted);
        defaults.removeObjectForKey(&chosen);
    }
}

pub fn apply_direction() {
    let direction = match style::is_rtl() {
        true => UITraitEnvironmentLayoutDirection::RightToLeft,
        false => UITraitEnvironmentLayoutDirection::LeftToRight,
    };
    if let Some(scene) = app().window().and_then(|window| window.windowScene()) {
        scene.traitOverrides().setLayoutDirection(direction);
    }
}

pub fn word(word: Word) -> Retained<NSString> {
    let words = app().words.borrow();
    let text = words.iter().find(|(name, _)| *name == word);
    NSString::from_str(text.map_or("", |(_, text)| text))
}

pub fn locale(language: &str) -> Retained<NSLocale> {
    let current = NSLocale::currentLocale();
    let name = current.localeIdentifier().to_string();
    if name.split(['_', '@']).next() == Some(language) {
        return current;
    }
    let region = current.regionCode().unwrap_or_default().to_string();
    let name = format!("{language}@rg={}zzzz", region.to_lowercase());
    NSLocale::initWithLocaleIdentifier(NSLocale::alloc(), &NSString::from_str(&name))
}

pub fn format(language: &str, value: Format) -> String {
    let locale = locale(language);
    let number = |style, value, change: &dyn Fn(&NSNumberFormatter)| {
        let format = NSNumberFormatter::new();
        format.setLocale(Some(&locale));
        format.setNumberStyle(style);
        change(&format);
        let text = format.stringFromNumber(&NSNumber::new_f64(value));
        text.unwrap_or_default().to_string()
    };
    let moment = |kind, style, value: String| {
        let style = match style {
            DateStyle::Short => NSDateFormatterStyle::ShortStyle,
            DateStyle::Medium => NSDateFormatterStyle::MediumStyle,
            DateStyle::Long => NSDateFormatterStyle::LongStyle,
        };
        date::text(&locale, kind, style, &value).unwrap_or(value)
    };
    match value {
        Format::Number { value, decimals } => {
            number(NSNumberFormatterStyle::DecimalStyle, value, &|format| {
                if let Some(decimals) = decimals {
                    format.setMinimumFractionDigits(decimals.into());
                    format.setMaximumFractionDigits(decimals.into());
                }
            })
        }
        Format::Percent(value) => number(NSNumberFormatterStyle::PercentStyle, value, &|_| {}),
        Format::Money { value, currency } => {
            let currency = NSString::from_str(&currency);
            number(NSNumberFormatterStyle::CurrencyStyle, value, &|format| {
                format.setCurrencyCode(Some(&currency));
            })
        }
        Format::Date { value, style } => moment(MomentKind::Date, style, value),
        Format::Time(value) => moment(MomentKind::Time, DateStyle::Short, value),
        Format::DateTime { value, style } => moment(MomentKind::DateTime, style, value),
        Format::Ago(seconds) => {
            let format = NSRelativeDateTimeFormatter::new();
            format.setLocale(Some(&locale));
            format.setDateTimeStyle(NSRelativeDateTimeFormatterStyle::Named);
            let text = format.localizedStringFromTimeInterval(-seconds as f64);
            text.to_string()
        }
        Format::Plural(value) => plural(language, value),
    }
}

fn plural(language: &str, value: f64) -> String {
    let code = format!("new Intl.PluralRules({language:?}).select({value})");
    let form = SCRIPT.with(|script| unsafe {
        let form = script.evaluateScript(Some(&NSString::from_str(&code)))?;
        form.toString()
    });
    form.unwrap_or_default().to_string()
}
