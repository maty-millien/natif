use objc2::runtime::AnyObject;
use objc2::{class, msg_send, rc::Retained};
use objc2_core_foundation::{CGPoint, CGRect, CGSize};
use objc2_foundation::NSString;
use objc2_ui_kit::*;

use natif_core::{Font, Rgb, Style, Weight};

use crate::app::{app, theme};
use crate::node::Node;
use crate::style;

const DOT: f64 = 10.0;
const SIDE: f64 = 18.0;
const TEXT: Rgb = Rgb {
    light: 0xFFFFFF,
    dark: 0x000000,
    alpha: 255,
};

impl Node {
    pub fn set_badge(&self, text: Option<String>) {
        if let Some(action) = &self.action {
            let badge: Option<Retained<AnyObject>> = text.map(|text| unsafe {
                let class = class!(UIBarButtonItemBadge);
                match text.is_empty() {
                    true => msg_send![class, indicatorBadge],
                    false => msg_send![class, badgeWithString: &*NSString::from_str(&text)],
                }
            });
            return unsafe { msg_send![action, setBadge: badge.as_deref()] };
        }
        if text.is_none() && self.badge.get().is_none() {
            return;
        }
        let label = self.badge.get_or_init(|| {
            let label = UILabel::new(app().mtm);
            label.setTextAlignment(NSTextAlignment::Center);
            label.setClipsToBounds(true);
            self.view.addSubview(&label);
            label
        });
        unsafe {
            label.setFont(Some(&style::font(Style {
                font: Some(Font::Small),
                text_size: Some(12.0),
                weight: Some(Weight::Semibold),
                ..Style::default()
            })));
            label.setTextColor(Some(&style::color(TEXT)));
        }
        label.setBackgroundColor(Some(&style::color(theme().danger)));
        label.setHidden(text.is_none());
        label.setText(Some(&NSString::from_str(&text.unwrap_or_default())));
    }

    pub fn place_badge(&self, size: CGSize) {
        let Some(label) = self.badge.get() else {
            return;
        };
        let text = label.sizeThatFits(CGSize::ZERO);
        let size_of_badge = match text.width == 0.0 {
            true => CGSize::new(DOT, DOT),
            false => {
                let height = text.height.ceil().max(SIDE);
                CGSize::new((text.width.ceil() + 10.0).max(height), height)
            }
        };
        let x = if style::is_rtl(&self.view) {
            0.0
        } else {
            size.width
        };
        let origin = CGPoint::new(x - size_of_badge.width / 2.0, -size_of_badge.height / 2.0);
        label.setFrame(CGRect::new(origin, size_of_badge));
        label.layer().setCornerRadius(size_of_badge.height / 2.0);
        self.view.bringSubviewToFront(label);
    }
}
