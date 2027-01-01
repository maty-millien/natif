use objc2::rc::Retained;
use objc2::runtime::ProtocolObject;
use objc2::{AnyThread, MainThreadOnly, sel};
use objc2_core_foundation::CGSize;
use objc2_foundation::*;
use objc2_ui_kit::*;

use natif_core::{Moment, MomentKind};

use crate::app::{app, node};
use crate::language;
use crate::node::Node;

const NOON: isize = 12;
const CALENDAR_SIZE: CGSize = CGSize::new(340.0, 400.0);
const RANGE_SIZE: CGSize = CGSize::new(340.0, 460.0);
const TIME_SIZE: CGSize = CGSize::new(300.0, 280.0);
const DATE_TIME_SIZE: CGSize = CGSize::new(340.0, 500.0);

pub fn title(kind: MomentKind, value: &str) -> Option<String> {
    if kind == MomentKind::DateRange {
        let (start, end) = value.split_once('/')?;
        let formatter = NSDateIntervalFormatter::new();
        formatter.setLocale(Some(&locale()));
        formatter.setDateStyle(NSDateIntervalFormatterStyle::MediumStyle);
        formatter.setTimeStyle(NSDateIntervalFormatterStyle::NoStyle);
        let (start, end) = (read(MomentKind::Date, start)?, read(MomentKind::Date, end)?);
        return Some(formatter.stringFromDate_toDate(&start, &end).to_string());
    }
    text(&locale(), kind, NSDateFormatterStyle::MediumStyle, value)
}

pub fn text(
    locale: &NSLocale,
    kind: MomentKind,
    style: NSDateFormatterStyle,
    value: &str,
) -> Option<String> {
    let formatter = NSDateFormatter::new();
    formatter.setLocale(Some(locale));
    if kind != MomentKind::Time {
        formatter.setDateStyle(style);
    }
    if kind != MomentKind::Date {
        formatter.setTimeStyle(NSDateFormatterStyle::ShortStyle);
    }
    let date = read(kind, value)?;
    Some(formatter.stringFromDate(&date).to_string())
}

fn read(kind: MomentKind, value: &str) -> Option<Retained<NSDate>> {
    let components = match kind {
        MomentKind::Time => parts(&NSDate::now()),
        _ => day(value)?,
    };
    let time = match kind {
        MomentKind::Time => Some(value),
        MomentKind::DateTime => value.split_once('T').map(|(_, time)| time),
        _ => None,
    };
    if let Some(time) = time {
        let (hour, minute) = time.split_once(':')?;
        components.setHour(hour.parse().ok()?);
        components.setMinute(minute.get(..2)?.parse().ok()?);
    }
    calendar().dateFromComponents(&components)
}

fn day(value: &str) -> Option<Retained<NSDateComponents>> {
    let day = value.split('T').next()?;
    let mut parts = day.splitn(3, '-').map(|part| part.parse::<isize>().ok());
    let components = NSDateComponents::new();
    components.setYear(parts.next()??);
    components.setMonth(parts.next()??);
    components.setDay(parts.next()??);
    components.setHour(NOON);
    Some(components)
}

pub fn moment(text: &str) -> Option<Retained<NSDate>> {
    read(MomentKind::DateTime, text)
}

pub fn parts(date: &NSDate) -> Retained<NSDateComponents> {
    let units = NSCalendarUnit::Year
        | NSCalendarUnit::Month
        | NSCalendarUnit::Day
        | NSCalendarUnit::Hour
        | NSCalendarUnit::Minute;
    calendar().components_fromDate(units, date)
}

fn write_day(date: &NSDateComponents) -> String {
    format!("{:04}-{:02}-{:02}", date.year(), date.month(), date.day())
}

fn write(kind: MomentKind, date: &NSDate) -> String {
    let parts = parts(date);
    let time = format!("{:02}:{:02}", parts.hour(), parts.minute());
    match kind {
        MomentKind::Time => time,
        _ => format!("{}T{time}", write_day(&parts)),
    }
}

fn calendar() -> Retained<NSCalendar> {
    let calendar =
        unsafe { NSCalendar::calendarWithIdentifier(NSCalendarIdentifierGregorian) }.unwrap();
    calendar.setLocale(Some(&locale()));
    calendar
}

fn locale() -> Retained<NSLocale> {
    language::locale(&app().language.borrow())
}

pub fn open(node: &Node) {
    app().dated.set(node.id);
    let moment = node.moment.borrow().clone();
    let value = node.value.borrow().clone();
    match moment.kind {
        MomentKind::Date => show(node, &days(&moment, &value), CALENDAR_SIZE, false),
        MomentKind::DateRange => {
            let (start, end) = value.split_once('/').unwrap_or_default();
            app().range.replace((start.into(), end.into()));
            show(node, &range(&moment), RANGE_SIZE, true);
        }
        MomentKind::Time => show(node, &wheel(&moment, &value), TIME_SIZE, true),
        MomentKind::DateTime => show(node, &wheel(&moment, &value), DATE_TIME_SIZE, true),
    }
}

fn show(node: &Node, picker: &UIView, size: CGSize, has_done: bool) {
    let mtm = app().mtm;
    let mut controller = UIViewController::new(mtm);
    controller.setView(Some(picker));
    if has_done {
        let done = unsafe {
            UIBarButtonItem::initWithBarButtonSystemItem_target_action(
                UIBarButtonItem::alloc(mtm),
                UIBarButtonSystemItem::Done,
                Some(&app().events),
                Some(sel!(dateDone:)),
            )
        };
        controller
            .navigationItem()
            .setRightBarButtonItem(Some(&done));
        let navigation = UINavigationController::alloc(mtm);
        controller = UINavigationController::initWithRootViewController(navigation, &controller)
            .into_super();
    }
    controller.setPreferredContentSize(size);
    controller.setModalPresentationStyle(UIModalPresentationStyle::Popover);
    if let Some(popover) = controller.popoverPresentationController() {
        popover.setSourceView(Some(&node.view));
        let events = ProtocolObject::from_ref(&*app().events);
        unsafe { UIPresentationController::setDelegate(&popover, Some(events)) };
    }
    let top = app().top();
    top.presentViewController_animated_completion(&controller, true, None);
}

fn month(moment: &Moment) -> Retained<UICalendarView> {
    let picker = UICalendarView::new(app().mtm);
    picker.setCalendar(&calendar());
    picker.setLocale(&locale());
    if moment.min.is_some() || moment.max.is_some() {
        let limit = |text: &Option<String>| read(MomentKind::Date, text.as_deref()?);
        let start = limit(&moment.min).unwrap_or_else(NSDate::distantPast);
        let end = limit(&moment.max).unwrap_or_else(NSDate::distantFuture);
        if start.compare(&end) != NSComparisonResult::Descending {
            let limits =
                NSDateInterval::initWithStartDate_endDate(NSDateInterval::alloc(), &start, &end);
            picker.setAvailableDateRange(&limits);
        }
    }
    picker
}

fn days(moment: &Moment, value: &str) -> Retained<UICalendarView> {
    let picker = month(moment);
    let selection = UICalendarSelectionSingleDate::initWithDelegate(
        UICalendarSelectionSingleDate::alloc(app().mtm),
        Some(ProtocolObject::from_ref(&*app().events)),
    );
    if let Some(date) = day(value) {
        selection.setSelectedDate(Some(&date));
        picker.setVisibleDateComponents(&date);
    }
    picker.setSelectionBehavior(Some(&selection));
    picker
}

fn range(moment: &Moment) -> Retained<UICalendarView> {
    let picker = month(moment);
    let selection = UICalendarSelectionMultiDate::initWithDelegate(
        UICalendarSelectionMultiDate::alloc(app().mtm),
        Some(ProtocolObject::from_ref(&*app().events)),
    );
    show_range(&selection);
    if let Some(date) = day(&app().range.borrow().0) {
        picker.setVisibleDateComponents(&date);
    }
    picker.setSelectionBehavior(Some(&selection));
    picker
}

fn show_range(selection: &UICalendarSelectionMultiDate) {
    let (start, end) = app().range.borrow().clone();
    let (Some(mut date), calendar) = (read(MomentKind::Date, &start), calendar()) else {
        return selection.setSelectedDates(&NSArray::new());
    };
    let mut days = vec![];
    loop {
        let parts = parts(&date);
        let text = write_day(&parts);
        days.push(parts);
        let next = calendar.dateByAddingUnit_value_toDate_options(
            NSCalendarUnit::Day,
            1,
            &date,
            NSCalendarOptions::empty(),
        );
        match next {
            Some(next) if text < end => date = next,
            _ => break,
        }
    }
    selection.setSelectedDates(&NSArray::from_retained_slice(&days));
}

pub fn range_touched(selection: &UICalendarSelectionMultiDate, date: &NSDateComponents) {
    let day = write_day(date);
    let (start, end) = app().range.borrow().clone();
    let range = match end.is_empty() && !start.is_empty() && start <= day {
        true => (start, day),
        false => (day, String::new()),
    };
    app().range.replace(range);
    show_range(selection);
}

fn wheel(moment: &Moment, value: &str) -> Retained<UIDatePicker> {
    let picker = UIDatePicker::new(app().mtm);
    let (mode, look) = match moment.kind {
        MomentKind::Time => (UIDatePickerMode::Time, UIDatePickerStyle::Wheels),
        _ => (UIDatePickerMode::DateAndTime, UIDatePickerStyle::Inline),
    };
    picker.setDatePickerMode(mode);
    picker.setPreferredDatePickerStyle(look);
    picker.setCalendar(Some(&calendar()));
    picker.setLocale(Some(&locale()));
    let limit = |text: &Option<String>| read(moment.kind, text.as_deref()?);
    picker.setMinimumDate(limit(&moment.min).as_deref());
    picker.setMaximumDate(limit(&moment.max).as_deref());
    if let Some(date) = read(moment.kind, value) {
        picker.setDate(&date);
    }
    app().picker.replace(Some(picker.clone()));
    picker
}

pub fn picked(date: Option<&NSDateComponents>) {
    app().dismiss(&app().top());
    if let Some(date) = date {
        natif_core::input(app().dated.get(), write_day(date));
    }
}

pub fn done() {
    app().dismiss(&app().top());
    let id = app().dated.get();
    let Some(kind) = node(id).map(|node| node.moment.borrow().kind) else {
        return;
    };
    if kind == MomentKind::DateRange {
        let (start, end) = app().range.take();
        if !start.is_empty() {
            let end = if end.is_empty() { &start } else { &end };
            natif_core::input(id, format!("{start}/{end}"));
        }
    } else if let Some(picker) = app().picker.take() {
        natif_core::input(id, write(kind, &picker.date()));
    }
}
