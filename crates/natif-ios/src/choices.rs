use block2::RcBlock;
use objc2::rc::Retained;
use objc2_core_foundation::{CGPoint, CGRect, CGSize};
use objc2_foundation::{NSArray, NSInteger, NSString};
use objc2_ui_kit::*;

use natif_core::{Id, Kind, MenuItem, Style};

use crate::app::{app, theme};
use crate::node::Node;
use crate::{rich, style};

const ROW_Y: f64 = 10.0;
const ROW_GAP: f64 = 12.0;

impl Node {
    pub fn fill_options(&self) {
        let (id, options) = (self.id, self.options.borrow());
        if let Some(segments) = self.inner_as::<UISegmentedControl>() {
            segments.removeAllSegments();
            for (index, option) in options.iter().enumerate() {
                let title = NSString::from_str(option);
                segments.insertSegmentWithTitle_atIndex_animated(Some(&title), index, false);
            }
        } else if let Some(rows) = self
            .inner
            .borrow()
            .as_ref()
            .filter(|_| self.kind == Kind::Radio)
        {
            rows.subviews()
                .iter()
                .for_each(|row| row.removeFromSuperview());
            for index in 0..options.len() {
                let row = UIButton::new(app().mtm);
                let chosen = RcBlock::new(move |_| natif_core::chosen(id, index));
                let action =
                    unsafe { UIAction::actionWithHandler(RcBlock::as_ptr(&chosen), app().mtm) };
                row.addAction_forControlEvents(&action, UIControlEvents::TouchUpInside);
                rows.addSubview(&row);
            }
        }
        drop(options);
        self.show_options();
    }

    pub fn show_options(&self) {
        let choice = self.choice.get();
        if let Some(segments) = self.inner_as::<UISegmentedControl>() {
            segments.setSelectedSegmentIndex(choice.map_or(-1, |choice| choice as NSInteger));
        } else {
            self.show_marks(self.style.get());
        }
    }

    pub fn show_marks(&self, style: Style) {
        if let Some(button) = self.inner_as::<UIButton>() {
            let symbols = ("square", "checkmark.square.fill");
            self.show_mark(&button, &self.title.borrow(), self.on.get(), symbols, style);
            let value = if self.on.get() { "1" } else { "0" };
            button.setAccessibilityValue(Some(&NSString::from_str(value)), app().mtm);
            set_traits(&button, unsafe { UIAccessibilityTraitToggleButton });
        } else if let Some(rows) = &*self.inner.borrow() {
            let options = self.options.borrow();
            for (index, (row, title)) in rows.subviews().iter().zip(options.iter()).enumerate() {
                let (button, symbols) = (
                    row.downcast::<UIButton>().unwrap(),
                    ("circle", "inset.filled.circle"),
                );
                let is_chosen = self.choice.get() == Some(index);
                self.show_mark(&button, title, is_chosen, symbols, style);
                let traits = unsafe {
                    match is_chosen {
                        true => UIAccessibilityTraitButton | UIAccessibilityTraitSelected,
                        false => UIAccessibilityTraitButton,
                    }
                };
                set_traits(&button, traits);
            }
        }
    }

    fn show_mark(
        &self,
        button: &UIButton,
        title: &str,
        is_on: bool,
        (off, on): (&str, &str),
        style: Style,
    ) {
        let theme = theme();
        let configuration = UIButtonConfiguration::plainButtonConfiguration(app().mtm);
        let text = style.color.unwrap_or(theme.foreground);
        configuration.setBaseForegroundColor(Some(&style::color(text)));
        let own = style.disabled.then(|| style::color(text));
        let attributes = rich::attributes(style, own.as_deref());
        let title = rich::attributed(title, style, &attributes);
        configuration.setAttributedTitle(Some(&title));
        let mark = match is_on {
            _ if self.has_error() => theme.danger,
            true => theme.accent,
            false => theme.muted,
        };
        let name = NSString::from_str(if is_on { on } else { off });
        let image = UIImage::systemImageNamed(&name).unwrap();
        let image = match button.isEnabled() {
            true => image.imageWithTintColor_renderingMode(
                &style::color(mark),
                UIImageRenderingMode::AlwaysOriginal,
            ),
            false => image,
        };
        configuration.setImage(Some(&image));
        configuration.setImagePadding(ROW_GAP);
        configuration.setContentInsets(NSDirectionalEdgeInsets {
            top: ROW_Y,
            leading: 0.0,
            bottom: ROW_Y,
            trailing: 0.0,
        });
        button.setContentHorizontalAlignment(UIControlContentHorizontalAlignment::Leading);
        button.setConfiguration(Some(&configuration));
    }

    pub fn enable_options(&self, enabled: bool) {
        if let Some(rows) = self
            .inner
            .borrow()
            .as_ref()
            .filter(|_| self.kind == Kind::Radio)
        {
            for row in rows.subviews() {
                row.downcast::<UIButton>().unwrap().setEnabled(enabled);
            }
        }
        if matches!(self.kind, Kind::Radio | Kind::Checkbox) {
            self.show_marks(self.style.get());
        }
    }

    pub fn place_options(&self, width: f64, moves: bool) -> CGSize {
        let mut size = CGSize::ZERO;
        let inner = self.inner.borrow();
        for row in inner.iter().flat_map(|rows| rows.subviews()) {
            let row_size = row.sizeThatFits(CGSize::new(width, f64::MAX));
            if moves {
                let frame = CGSize::new(width, row_size.height.ceil());
                row.setFrame(CGRect::new(CGPoint::new(0.0, size.height), frame));
            }
            size.width = size.width.max(row_size.width);
            size.height += row_size.height.ceil();
        }
        size
    }

    pub fn set_items(&self, items: &[MenuItem]) {
        let menu = UIMenu::menuWithChildren(&elements(self.id, items), app().mtm);
        if let Some(action) = &self.action {
            unsafe {
                action.setTarget(None);
                action.setAction(None);
            }
            action.setMenu(Some(&menu));
        } else if let Some(button) = self.inner_as::<UIButton>() {
            button.setMenu(Some(&menu));
        }
    }
}

fn set_traits(button: &UIButton, traits: UIAccessibilityTraits) {
    let off = match button.isEnabled() {
        true => 0,
        false => unsafe { UIAccessibilityTraitNotEnabled },
    };
    button.setAccessibilityTraits(traits | off, app().mtm);
}

fn elements(id: Id, items: &[MenuItem]) -> Retained<NSArray<UIMenuElement>> {
    let elements = items.iter().map(|item| {
        let title = NSString::from_str(&item.title);
        let image = item.icon.map(style::small_symbol);
        if !item.items.is_empty() {
            let menu = UIMenu::menuWithTitle_image_identifier_options_children(
                &title,
                image.as_deref(),
                None,
                UIMenuOptions::empty(),
                &elements(id, &item.items),
                app().mtm,
            );
            return menu.into_super();
        }
        let index = item.index;
        let chosen = RcBlock::new(move |_| natif_core::chosen(id, index));
        let action = unsafe {
            UIAction::actionWithTitle_image_identifier_handler(
                &title,
                image.as_deref(),
                None,
                RcBlock::as_ptr(&chosen),
                app().mtm,
            )
        };
        let mut attributes = UIMenuElementAttributes::empty();
        attributes.set(UIMenuElementAttributes::Destructive, item.danger);
        attributes.set(UIMenuElementAttributes::Disabled, !item.enabled);
        action.setAttributes(attributes);
        if item.checked {
            action.setState(UIMenuElementState::On);
        }
        action.into_super()
    });
    NSArray::from_retained_slice(&elements.collect::<Vec<_>>())
}
