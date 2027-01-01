use std::cell::Cell;

use objc2::rc::Retained;
use objc2::runtime::NSObjectProtocol;
use objc2::{ClassType, DefinedClass, MainThreadOnly, define_class, msg_send, sel};
use objc2_foundation::NSSet;
use objc2_ui_kit::*;

use natif_core::{Id, Kind, Touch};

use crate::app::{app, later};
use crate::node::Node;

define_class!(
    #[unsafe(super(UIGestureRecognizer))]
    #[name = "NatifPress"]
    #[ivars = Cell<bool>]
    struct Press;

    unsafe impl NSObjectProtocol for Press {}

    impl Press {
        #[unsafe(method(touchesBegan:withEvent:))]
        fn began(&self, _: &NSSet<UITouch>, _: &UIEvent) {
            self.set_down(true);
        }

        #[unsafe(method(touchesMoved:withEvent:))]
        fn moved(&self, _: &NSSet<UITouch>, _: &UIEvent) {
            if let Some(view) = self.view() {
                let (point, size) = (self.locationInView(Some(&view)), UIView::bounds(&view).size);
                let is_inside = (0.0..=size.width).contains(&point.x)
                    && (0.0..=size.height).contains(&point.y);
                self.set_down(is_inside);
            }
        }

        #[unsafe(method(touchesEnded:withEvent:))]
        fn ended(&self, _: &NSSet<UITouch>, _: &UIEvent) {
            self.stop();
        }

        #[unsafe(method(touchesCancelled:withEvent:))]
        fn cancelled(&self, _: &NSSet<UITouch>, _: &UIEvent) {
            self.stop();
        }

        #[unsafe(method(reset))]
        fn reset(&self) {
            unsafe { msg_send![super(self), reset] }
            self.set_down(false);
        }

        #[unsafe(method(canBePreventedByGestureRecognizer:))]
        fn can_be_prevented(&self, other: &UIGestureRecognizer) -> bool {
            other.isKindOfClass(UIPanGestureRecognizer::class())
        }
    }
);

impl Press {
    fn new() -> Retained<Self> {
        let this = Self::alloc(app().mtm).set_ivars(Cell::default());
        let press: Retained<Self> = unsafe { msg_send![super(this), init] };
        press.setCancelsTouchesInView(false);
        press.setDelaysTouchesEnded(false);
        press
    }

    fn stop(&self) {
        self.set_down(false);
        self.setState(UIGestureRecognizerState::Failed);
    }

    fn set_down(&self, down: bool) {
        if self.ivars().replace(down) != down
            && let Some(view) = self.view()
        {
            report(view.tag() as Id, Touch::Pressed, down);
        }
    }
}

pub fn report(id: Id, touch: Touch, is_on: bool) {
    later(move || natif_core::touched(id, touch, is_on));
}

impl Node {
    pub fn set_gestures(&self) {
        let events = Some(&***app().events);
        let alloc = || app().mtm;
        let is_button = self.kind == Kind::Button;
        let (doubles, holds) = (self.doubles.get(), self.holds.get());
        let mut actions: Vec<Retained<UIGestureRecognizer>> = vec![];
        let tap = |action| unsafe {
            UITapGestureRecognizer::initWithTarget_action(
                UITapGestureRecognizer::alloc(alloc()),
                events,
                Some(action),
            )
        };
        let double = doubles.then(|| tap(sel!(doubled:)));
        let taps = match is_button || self.in_cell.get() {
            true => doubles && (is_button || self.tappable.get()),
            false => self.tappable.get(),
        };
        if taps {
            let tap = tap(sel!(touch:));
            if let Some(double) = &double {
                tap.requireGestureRecognizerToFail(double);
            }
            actions.push(tap.into_super());
        }
        if let Some(double) = double {
            double.setNumberOfTapsRequired(2);
            actions.push(double.into_super());
        }
        if holds {
            let hold = unsafe {
                UILongPressGestureRecognizer::initWithTarget_action(
                    UILongPressGestureRecognizer::alloc(alloc()),
                    events,
                    Some(sel!(held:)),
                )
            };
            actions.push(hold.into_super());
        }
        let mut gestures = self.gestures.borrow_mut();
        for gesture in gestures.drain(..) {
            if let Some(view) = gesture.view() {
                view.removeGestureRecognizer(&gesture);
            }
        }
        let inner = self.inner.borrow().clone().filter(|_| is_button);
        let target = inner.as_ref().unwrap_or(&self.view);
        for action in actions {
            target.addGestureRecognizer(&action);
            gestures.push(action);
        }
        if self.watched.get() {
            let hover = unsafe {
                UIHoverGestureRecognizer::initWithTarget_action(
                    UIHoverGestureRecognizer::alloc(alloc()),
                    events,
                    Some(sel!(hovered:)),
                )
            };
            for watch in [Press::new().into_super(), hover.into_super()] {
                self.view.addGestureRecognizer(&watch);
                gestures.push(watch);
            }
        }
    }
}
