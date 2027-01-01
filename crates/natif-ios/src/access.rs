use std::cell::{Cell, RefCell};

use objc2_foundation::NSString;
use objc2_ui_kit::*;

use natif_core::{Description, Kind, Part};

use crate::app::app;
use crate::node::Node;
use crate::rich::RichText;

#[derive(Default)]
pub struct Access {
    pub label: RefCell<Option<String>>,
    pub description: RefCell<Description>,
    pub grouped: Cell<bool>,
    pub unread: Cell<bool>,
    pub test_id: RefCell<Option<String>>,
    pub is_set: Cell<bool>,
    is_item: Cell<bool>,
}

impl Node {
    pub fn describe(&self) {
        let (access, mtm) = (&self.access, app().mtm);
        let inner = self.inner.borrow().clone();
        let rich = self.inner_as::<RichText>();
        let description = access.description.borrow();
        let is_described = *description != Description::default();
        let uppercase = self.style.get().uppercase && rich.is_none();
        if access.is_set.get()
            || self.tappable.get()
            || access.is_item.get()
            || uppercase
            || self.is_box()
        {
            self.view
                .setAccessibilityElementsHidden(access.unread.get(), mtm);
            let words = if access.grouped.get() {
                self.words(true)
            } else if self.tappable.get()
                || (is_described && inner.is_none())
                || !self.swipes.borrow().is_empty()
            {
                self.words(false)
            } else {
                None
            };
            let is_item = words.is_some();
            if access.is_item.replace(is_item) != is_item {
                self.view.setIsAccessibilityElement(is_item, mtm);
            }
            let target = inner.as_ref().filter(|_| !is_item).unwrap_or(&self.view);
            self.describe_swipes(target);
            let label = access.label.borrow().clone();
            if (label.is_some() || is_described) && !is_item {
                let has_links = rich.as_ref().is_some_and(|text| text.has_links());
                let has_parts = has_links || self.holds_parts();
                target.setIsAccessibilityElement(!has_parts, mtm);
                if self.holds_parts() {
                    let group = UIAccessibilityContainerType::SemanticGroup;
                    target.setAccessibilityContainerType(group, mtm);
                }
            }
            let words = words.map(|words| words.join(", "));
            let title = || uppercase.then(|| self.title.borrow().clone());
            if let Some(label) = label.or(words).or_else(title) {
                target.setAccessibilityLabel(Some(&NSString::from_str(&label)), mtm);
            }
            if is_item || is_described {
                let old = if is_item {
                    0
                } else {
                    target.accessibilityTraits(mtm)
                };
                let traits = traits(&description, is_item && self.tappable.get());
                let selected = unsafe { UIAccessibilityTraitSelected };
                target.setAccessibilityTraits(old & !selected | traits, mtm);
            }
            let is_checkbox = description.part == Some(Part::Checkbox);
            let checked = description.selected.filter(|_| is_checkbox);
            let checked = checked.map(|checked| if checked { "1" } else { "0" }.to_string());
            if let Some(value) = description.value.clone().or(checked) {
                target.setAccessibilityValue(Some(&NSString::from_str(&value)), mtm);
            }
            let message = Some(self.message()).filter(|message| !message.is_empty());
            let hints: Vec<_> = message
                .into_iter()
                .chain(description.hint.clone())
                .collect();
            let hint = NSString::from_str(&hints.join(". "));
            target.setAccessibilityHint(Some(&*hint).filter(|hint| !hint.is_empty()), mtm);
            if let Some(expanded) = description.expanded {
                let status = match expanded {
                    true => UIAccessibilityExpandedStatus::Expanded,
                    false => UIAccessibilityExpandedStatus::Collapsed,
                };
                target.setAccessibilityExpandedStatus(status, mtm);
            }
            if let Some(id) = &*access.test_id.borrow() {
                target.setAccessibilityIdentifier(Some(&NSString::from_str(id)));
            }
        }
        if let Some(rich) = rich {
            rich.describe();
        }
    }

    pub fn describe_action(&self, action: &UIBarButtonItem) {
        let (access, mtm) = (&self.access, app().mtm);
        let description = access.description.borrow();
        let native = |text: &Option<String>| text.as_deref().map(NSString::from_str);
        action.setAccessibilityLabel(native(&access.label.borrow()).as_deref(), mtm);
        action.setAccessibilityHint(native(&description.hint).as_deref(), mtm);
        action.setAccessibilityValue(native(&description.value).as_deref(), mtm);
        action.setAccessibilityIdentifier(native(&access.test_id.borrow()).as_deref());
    }

    fn holds_parts(&self) -> bool {
        matches!(self.kind, Kind::Native | Kind::Radio | Kind::Segments)
    }

    fn words(&self, all: bool) -> Option<Vec<String>> {
        if self.access.unread.get() {
            return Some(vec![]);
        }
        let is_control = self.is_button()
            || matches!(
                self.kind,
                Kind::Field
                    | Kind::Toggle
                    | Kind::Slider
                    | Kind::Native
                    | Kind::Checkbox
                    | Kind::Radio
                    | Kind::Segments
                    | Kind::Progress
            )
            || (self.inner_as::<RichText>()).is_some_and(|text| text.has_links());
        if is_control && !all {
            return None;
        }
        if let Some(label) = &*self.access.label.borrow() {
            return Some(vec![label.clone()]);
        }
        let mtm = app().mtm;
        let inner = self.inner.borrow().clone();
        let inner = inner.filter(|inner| is_control || inner.isAccessibilityElement(mtm));
        let mut words = vec![];
        if self.kind == Kind::Text && self.spans.borrow().is_empty() {
            words.push(self.title.borrow().clone());
        } else if let Some(inner) = inner {
            let value = inner.accessibilityValue(mtm).filter(|_| is_control);
            let own = [inner.accessibilityLabel(mtm), value].into_iter().flatten();
            words.extend(
                own.map(|word| word.to_string())
                    .filter(|word| !word.is_empty()),
            );
        }
        for child in self.children.borrow().iter() {
            if child.tappable.get() && !all {
                return None;
            }
            words.extend(child.words(all)?);
        }
        Some(words)
    }
}

fn traits(description: &Description, is_tappable: bool) -> UIAccessibilityTraits {
    unsafe {
        let part = match description.part {
            Some(Part::Link) => UIAccessibilityTraitLink,
            Some(Part::Heading) => UIAccessibilityTraitHeader,
            Some(Part::Image) => UIAccessibilityTraitImage,
            Some(Part::Checkbox) => UIAccessibilityTraitToggleButton,
            Some(Part::Button | Part::Tab) => UIAccessibilityTraitButton,
            None if is_tappable => UIAccessibilityTraitButton,
            None => 0,
        };
        match description.selected {
            Some(true) if description.part != Some(Part::Checkbox) => {
                part | UIAccessibilityTraitSelected
            }
            _ => part,
        }
    }
}
