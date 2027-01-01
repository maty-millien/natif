use std::cell::{Cell, OnceCell, RefCell};

use objc2::rc::Retained;
use objc2::runtime::AnyObject;
use objc2::{msg_send, sel};
use objc2_core_foundation::{CGPoint, CGRect, CGSize};
use objc2_foundation::{NSRange, NSString};
use objc2_ui_kit::*;

use natif_core::{Autofill, Capitals, Font, Kind, ReturnKey, Style};

use crate::app::{app, theme};
use crate::node::{Node, set_trait};
use crate::style;

const COUNTER_GAP: f64 = 8.0;

#[derive(Default)]
pub struct Entry {
    pub digits: Cell<bool>,
    pub max: Cell<Option<u32>>,
    pub counts: Cell<bool>,
    pub stays_open: Cell<bool>,
    pub help: RefCell<String>,
    pub error: RefCell<Option<String>>,
    note: OnceCell<Note>,
}

struct Note {
    message: Retained<UILabel>,
    counter: Retained<UILabel>,
}

impl Node {
    fn text(&self) -> String {
        let inner = self.inner.borrow();
        let text: Option<Retained<NSString>> = match &*inner {
            Some(inner) if self.is_text_input() => unsafe { msg_send![inner, text] },
            _ => None,
        };
        text.unwrap_or_default().to_string()
    }

    pub fn is_text_input(&self) -> bool {
        self.inner_as::<UITextField>().is_some() || self.inner_as::<UITextView>().is_some()
    }

    pub fn set_capitals(&self, capitals: Capitals) {
        let kind = match capitals {
            Capitals::Never => UITextAutocapitalizationType::None,
            Capitals::Sentences => UITextAutocapitalizationType::Sentences,
            Capitals::Words => UITextAutocapitalizationType::Words,
            Capitals::All => UITextAutocapitalizationType::AllCharacters,
        };
        self.set_trait(sel!(setAutocapitalizationType:), kind);
    }

    pub fn set_correction(&self, corrects: bool) {
        let (correction, spelling) = match corrects {
            true => (UITextAutocorrectionType::Yes, UITextSpellCheckingType::Yes),
            false => (UITextAutocorrectionType::No, UITextSpellCheckingType::No),
        };
        self.set_trait(sel!(setAutocorrectionType:), correction);
        self.set_trait(sel!(setSpellCheckingType:), spelling);
    }

    pub fn set_autofill(&self, autofill: Autofill) {
        let content = unsafe {
            match autofill {
                Autofill::Username => UITextContentTypeUsername,
                Autofill::Password => UITextContentTypePassword,
                Autofill::NewPassword => UITextContentTypeNewPassword,
                Autofill::Name => UITextContentTypeName,
                Autofill::FirstName => UITextContentTypeGivenName,
                Autofill::LastName => UITextContentTypeFamilyName,
                Autofill::Email => UITextContentTypeEmailAddress,
                Autofill::Phone => UITextContentTypeTelephoneNumber,
                Autofill::Street => UITextContentTypeFullStreetAddress,
                Autofill::City => UITextContentTypeAddressCity,
                Autofill::PostalCode => UITextContentTypePostalCode,
                Autofill::Country => UITextContentTypeCountryName,
                Autofill::Code => UITextContentTypeOneTimeCode,
            }
        };
        self.set_trait(sel!(setTextContentType:), content);
    }

    pub fn set_return_key(&self, key: ReturnKey) {
        if self.inner_as::<UITextField>().is_none() {
            return;
        }
        self.entry.stays_open.set(key == ReturnKey::Next);
        let key = match key {
            ReturnKey::Done => UIReturnKeyType::Done,
            ReturnKey::Next => UIReturnKeyType::Next,
            ReturnKey::Go => UIReturnKeyType::Go,
            ReturnKey::Search => UIReturnKeyType::Search,
            ReturnKey::Send => UIReturnKeyType::Send,
        };
        self.set_trait(sel!(setReturnKeyType:), key);
    }

    fn set_trait<T>(&self, setter: objc2::runtime::Sel, value: T) {
        if let Some(inner) = self
            .inner
            .borrow()
            .as_ref()
            .filter(|_| self.is_text_input())
        {
            set_trait(inner, setter, value);
        }
    }

    pub fn accepts(&self, range: NSRange, new: &NSString) -> bool {
        let (digits, max) = (self.entry.digits.get(), self.entry.max.get());
        let text = NSString::from_str(&self.text());
        if range.location + range.length > text.length() {
            return false;
        }
        let chars = |text: &NSString| text.to_string().chars().count();
        let kept = chars(&text) - chars(&text.substringWithRange(range));
        let room = max.map_or(usize::MAX, |max| (max as usize).saturating_sub(kept));
        let new = new.to_string();
        let accepted = new.chars().filter(|c| !digits || c.is_ascii_digit());
        let accepted: String = accepted.take(room).collect();
        if accepted == new {
            return true;
        }
        if let Some(inner) = self
            .inner
            .borrow()
            .as_ref()
            .filter(|_| !accepted.is_empty())
        {
            let _: () = unsafe { msg_send![inner, insertText: &*NSString::from_str(&accepted)] };
        }
        false
    }

    pub fn set_error(&self, error: Option<String>) {
        if let Some(error) = error
            .as_ref()
            .filter(|_| *self.entry.error.borrow() != error)
        {
            let error = NSString::from_str(error);
            unsafe {
                UIAccessibilityPostNotification(
                    UIAccessibilityAnnouncementNotification,
                    Some(&*error as &AnyObject),
                )
            };
        }
        self.entry.error.replace(error);
        self.update_note();
        if matches!(self.kind, Kind::Checkbox | Kind::Radio) {
            self.show_marks(self.style.get());
        }
    }

    pub fn has_error(&self) -> bool {
        self.entry.error.borrow().is_some()
    }

    pub fn message(&self) -> String {
        let error = self.entry.error.borrow().clone();
        error.unwrap_or_else(|| self.entry.help.borrow().clone())
    }

    pub fn has_note(&self) -> bool {
        self.entry.counts.get() || !self.message().is_empty()
    }

    pub fn update_note(&self) {
        if !self.has_note() && self.entry.note.get().is_none() {
            return;
        }
        let note = self.entry.note.get_or_init(|| {
            let label = || {
                let label = UILabel::new(app().mtm);
                label.setNumberOfLines(0);
                self.view.addSubview(&label);
                label
            };
            Note {
                message: label(),
                counter: label(),
            }
        });
        let message = NSString::from_str(&self.message());
        let counter = match (self.entry.counts.get(), self.entry.max.get()) {
            (false, _) => String::new(),
            (true, None) => self.text().chars().count().to_string(),
            (true, Some(max)) => format!("{}/{max}", self.text().chars().count()),
        };
        let small = Style {
            font: Some(Font::Small),
            ..Style::default()
        };
        let theme = theme();
        let color = match self.has_error() {
            true => theme.danger,
            false => theme.muted,
        };
        for (label, text, color) in [
            (&note.message, &*message, color),
            (&note.counter, &*NSString::from_str(&counter), theme.muted),
        ] {
            unsafe {
                label.setFont(Some(&style::font(small)));
                label.setTextColor(Some(&style::color(color)));
            }
            label.setText(Some(text));
            label.setHidden(text.is_empty());
        }
    }

    pub fn note_height(&self, width: f64) -> f64 {
        self.note_sizes(width)
            .map_or(0.0, |(message, counter)| message.height.max(counter.height))
    }

    fn note_sizes(&self, width: f64) -> Option<(CGSize, CGSize)> {
        let note = self.entry.note.get()?;
        let counter = note.counter.sizeThatFits(CGSize::ZERO);
        let taken = match self.entry.counts.get() {
            true => counter.width.ceil() + COUNTER_GAP,
            false => 0.0,
        };
        let room = CGSize::new((width - taken).max(0.0), f64::MAX);
        let message = note.message.sizeThatFits(room);
        Some((CGSize::new(room.width, message.height), counter))
    }

    pub fn place_note(&self, frame: CGRect) {
        let sizes = self.note_sizes(frame.size.width);
        let (Some(note), Some((message, counter))) = (self.entry.note.get(), sizes) else {
            return;
        };
        let rtl = style::is_rtl(&self.view);
        let place = |label: &UILabel, size: CGSize, at_start: bool| {
            let x = match at_start != rtl {
                true => 0.0,
                false => frame.size.width - size.width.ceil(),
            };
            let origin = CGPoint::new(frame.origin.x + x, frame.origin.y);
            let size = CGSize::new(size.width.ceil(), size.height.ceil());
            label.setFrame(CGRect::new(origin, size));
        };
        place(&note.message, message, true);
        place(&note.counter, counter, false);
    }
}
