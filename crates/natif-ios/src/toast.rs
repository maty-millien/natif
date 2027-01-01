use block2::RcBlock;
use objc2::rc::Retained;
use objc2::runtime::AnyObject;
use objc2::sel;
use objc2_core_foundation::{CGPoint, CGRect, CGSize};
use objc2_foundation::{NSInteger, NSString, NSTimer};
use objc2_ui_kit::*;

use natif_core::{Id, Style, Toast, Weight};

use crate::app::{App, app, theme};
use crate::style;

const TIME: f64 = 4.0;
const TIME_WITH_BUTTON: f64 = 8.0;
const TIME_WHEN_READ: f64 = 20.0;
const MARGIN: f64 = 16.0;
const PADDING: f64 = 16.0;
const WIDEST: f64 = 560.0;
const RADIUS: f64 = 14.0;

pub struct Shown {
    id: Id,
    view: Retained<UIView>,
    label: Retained<UILabel>,
    button: Option<Retained<UIButton>>,
}

impl App {
    pub fn show_toast(&'static self, toast: Toast) {
        self.end_toast(None, 1);
        let Some(window) = self.window() else {
            return;
        };
        let theme = theme();
        let view = UIView::new(self.mtm);
        view.setBackgroundColor(Some(&style::color(theme.foreground)));
        view.layer().setCornerRadius(RADIUS);
        let label = UILabel::new(self.mtm);
        label.setNumberOfLines(0);
        let text = NSString::from_str(&toast.text);
        label.setText(Some(&text));
        unsafe {
            label.setFont(Some(&style::font(Style::default())));
            label.setTextColor(Some(&style::color(theme.background)));
        }
        view.addSubview(&label);
        let button = toast.button.as_ref().map(|title| {
            let button = UIButton::new(self.mtm);
            let configuration = UIButtonConfiguration::plainButtonConfiguration(self.mtm);
            configuration.setBaseForegroundColor(Some(&style::color(theme.background)));
            let bold = Style {
                weight: Some(Weight::Bold),
                ..Style::default()
            };
            let attributes = crate::rich::attributes(bold, None);
            let title = crate::rich::attributed(title, bold, &attributes);
            configuration.setAttributedTitle(Some(&title));
            button.setConfiguration(Some(&configuration));
            button.setTag(toast.id as NSInteger);
            unsafe {
                button.addTarget_action_forControlEvents(
                    Some(&self.events),
                    sel!(toastTapped:),
                    UIControlEvents::TouchUpInside,
                )
            };
            view.addSubview(&button);
            button
        });
        window.addSubview(&view);
        view.setAlpha(0.0);
        let id = toast.id;
        let time = match &button {
            _ if UIAccessibilityIsVoiceOverRunning() => TIME_WHEN_READ,
            Some(_) => TIME_WITH_BUTTON,
            None => TIME,
        };
        self.toast.replace(Some(Shown {
            id,
            view: view.clone(),
            label,
            button,
        }));
        self.place_toast();
        UIView::animateWithDuration_animations(
            0.2,
            &RcBlock::new(move || view.setAlpha(1.0)),
            self.mtm,
        );
        let end = RcBlock::new(move |_| self.end_toast(Some(id), 1));
        unsafe {
            NSTimer::scheduledTimerWithTimeInterval_repeats_block(time, false, &end);
            UIAccessibilityPostNotification(
                UIAccessibilityAnnouncementNotification,
                Some(&*text as &AnyObject),
            );
        }
    }

    pub fn end_toast(&self, id: Option<Id>, answer: usize) {
        let is_shown =
            (self.toast.borrow().as_ref()).is_some_and(|toast| id.is_none_or(|id| toast.id == id));
        if let Some(toast) = is_shown.then(|| self.toast.take()).flatten() {
            let view = toast.view.clone();
            UIView::animateWithDuration_animations_completion(
                0.2,
                &RcBlock::new(move || view.setAlpha(0.0)),
                Some(&RcBlock::new(move |_| toast.view.removeFromSuperview())),
                self.mtm,
            );
            crate::app::later(move || natif_core::answered(toast.id, answer));
        }
    }

    pub fn place_toast(&self) {
        let toast = self.toast.borrow();
        let (Some(toast), Some(window)) = (&*toast, self.window()) else {
            return;
        };
        let (bounds, safe) = (UIView::bounds(&window).size, window.safeAreaInsets());
        let button = (toast.button.as_ref())
            .map_or(CGSize::ZERO, |button| button.sizeThatFits(CGSize::ZERO));
        let widest = (bounds.width - safe.left - safe.right - 2.0 * MARGIN).min(WIDEST);
        let room = CGSize::new(widest - 2.0 * PADDING - button.width, f64::MAX);
        let text = toast.label.sizeThatFits(room);
        let text = CGSize::new(text.width.min(room.width).ceil(), text.height.ceil());
        let end = if toast.button.is_some() { 0.0 } else { PADDING };
        let size = CGSize::new(
            PADDING + text.width + button.width.ceil() + end,
            (text.height + 2.0 * 12.0).max(button.height),
        );
        let bar = self.tabs.tabBar();
        let has_bar = self.panel.borrow().is_none()
            && !self.tabs.isTabBarHidden()
            && self
                .page()
                .is_none_or(|page| !page.hidesBottomBarWhenPushed());
        let bar = bar.convertRect_toView(UIView::bounds(&bar), Some(&window));
        let mut bottom = bounds.height - safe.bottom;
        if has_bar && bar.origin.y > bounds.height / 2.0 {
            bottom = bottom.min(bar.origin.y);
        }
        bottom = bottom.min(bounds.height - self.keyboard.get());
        let origin = CGPoint::new(
            (bounds.width - size.width) / 2.0,
            bottom - size.height - MARGIN / 2.0,
        );
        toast.view.setFrame(CGRect::new(origin, size));
        let rtl = style::is_rtl(&window);
        let place = |view: &UIView, x: f64, part: CGSize| {
            let x = if rtl { size.width - x - part.width } else { x };
            let y = (size.height - part.height) / 2.0;
            view.setFrame(CGRect::new(CGPoint::new(x, y), part));
        };
        place(&toast.label, PADDING, text);
        if let Some(view) = &toast.button {
            place(view, PADDING + text.width, button);
        }
        window.bringSubviewToFront(&toast.view);
    }
}

pub fn tapped(button: &UIButton) {
    app().end_toast(Some(button.tag() as Id), 0);
}
