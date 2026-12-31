use objc2::rc::Retained;
use objc2::runtime::ProtocolObject;
use objc2::{AnyThread, MainThreadOnly};
use objc2_core_foundation::CGSize;
use objc2_foundation::*;
use objc2_ui_kit::*;

use crate::app::app;
use crate::node::Node;

const NOON: isize = 12;
const CALENDAR_SIZE: CGSize = CGSize::new(340.0, 400.0);

pub fn title(value: &str) -> Option<String> {
    let components = components(value)?;
    let date = calendar().dateFromComponents(&components)?;
    let formatter = NSDateFormatter::new();
    formatter.setLocale(Some(&locale()));
    formatter.setDateStyle(NSDateFormatterStyle::MediumStyle);
    Some(formatter.stringFromDate(&date).to_string())
}

fn components(value: &str) -> Option<Retained<NSDateComponents>> {
    let mut parts = value.splitn(3, '-').map(|part| part.parse::<isize>().ok());
    let components = NSDateComponents::new();
    components.setYear(parts.next()??);
    components.setMonth(parts.next()??);
    components.setDay(parts.next()??);
    components.setHour(NOON);
    Some(components)
}

fn calendar() -> Retained<NSCalendar> {
    unsafe { NSCalendar::calendarWithIdentifier(NSCalendarIdentifierGregorian) }.unwrap()
}

fn locale() -> Retained<NSLocale> {
    let language = NSLocale::preferredLanguages().firstObject();
    language.map_or_else(NSLocale::currentLocale, |language| {
        NSLocale::initWithLocaleIdentifier(NSLocale::alloc(), &language)
    })
}

pub fn open(node: &Node) {
    let mtm = app().mtm;
    app().dated.set(node.id);
    let picker = UICalendarView::new(mtm);
    picker.setCalendar(&calendar());
    picker.setLocale(&locale());
    let selection = UICalendarSelectionSingleDate::initWithDelegate(
        UICalendarSelectionSingleDate::alloc(mtm),
        Some(ProtocolObject::from_ref(&*app().events)),
    );
    if let Some(date) = components(&node.value.borrow()) {
        selection.setSelectedDate(Some(&date));
        picker.setVisibleDateComponents(&date);
    }
    picker.setSelectionBehavior(Some(&selection));

    let controller = UIViewController::new(mtm);
    controller.setView(Some(&picker));
    controller.setPreferredContentSize(CALENDAR_SIZE);
    controller.setModalPresentationStyle(UIModalPresentationStyle::Popover);
    if let Some(popover) = controller.popoverPresentationController() {
        popover.setSourceView(Some(&node.view));
        let events = ProtocolObject::from_ref(&*app().events);
        unsafe { UIPresentationController::setDelegate(&popover, Some(events)) };
    }
    let top = app().top();
    top.presentViewController_animated_completion(&controller, true, None);
}

pub fn picked(date: Option<&NSDateComponents>) {
    app().dismiss(&app().top());
    if let Some(date) = date {
        let (year, month, day) = (date.year(), date.month(), date.day());
        natif_core::input(app().dated.get(), format!("{year:04}-{month:02}-{day:02}"));
    }
}
