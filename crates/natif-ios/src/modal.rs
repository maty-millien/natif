use block2::RcBlock;
use objc2::rc::Retained;
use objc2::runtime::ProtocolObject;
use objc2::{MainThreadOnly, msg_send, sel};
use objc2_foundation::{NSArray, NSString};
use objc2_ui_kit::*;

use natif_core::{Alert, Id, Role};

use crate::app::{App, Stack, later};
use crate::{device, style};

impl App {
    pub fn set_panel(&'static self, screen: Option<Retained<UIViewController>>) {
        self.panel.replace(screen.map(|screen| self.panel(screen)));
        later(|| self.show_modals());
    }

    fn panel(&self, screen: Retained<UIViewController>) -> Stack {
        let navigation = UINavigationController::initWithRootViewController(
            UINavigationController::alloc(self.mtm),
            &screen,
        );
        style::apply_to_bar(&navigation.navigationBar());
        let close = unsafe {
            UIBarButtonItem::initWithBarButtonSystemItem_target_action(
                UIBarButtonItem::alloc(self.mtm),
                UIBarButtonSystemItem::Close,
                Some(&self.events),
                Some(sel!(closePanel:)),
            )
        };
        screen.navigationItem().setLeftBarButtonItem(Some(&close));
        let sheet: Option<Retained<UISheetPresentationController>> =
            unsafe { msg_send![&navigation, sheetPresentationController] };
        if let Some(sheet) = sheet {
            sheet.setDetents(&NSArray::from_retained_slice(&[
                UISheetPresentationControllerDetent::mediumDetent(self.mtm),
                UISheetPresentationControllerDetent::largeDetent(self.mtm),
            ]));
            sheet.setPrefersGrabberVisible(true);
            let events = ProtocolObject::from_ref(&*self.events);
            unsafe { UIPresentationController::setDelegate(&sheet, Some(events)) };
        }
        let pages = vec![screen];
        Stack { navigation, pages }
    }

    pub fn close_panel(&'static self) {
        if self.panel.take().is_some() {
            natif_core::panel_closed();
        }
        self.show_modals();
    }

    pub fn modal_dismissed(&'static self, modal: &UIViewController) {
        if self.is_panel(modal) {
            return self.close_panel();
        }
        if self.modal.borrow().as_deref() == Some(modal) {
            device::photo_taken(None);
        }
        self.show_modals();
    }

    fn is_panel(&self, modal: &UIViewController) -> bool {
        (self.panel.borrow().as_ref()).is_some_and(|panel| **panel.navigation == *modal)
    }

    pub fn alert(&'static self, alert: Alert) {
        let message = NSString::from_str(&alert.message);
        let controller = UIAlertController::alertControllerWithTitle_message_preferredStyle(
            Some(&NSString::from_str(&alert.title)),
            Some(&*message).filter(|message| !message.is_empty()),
            UIAlertControllerStyle::Alert,
            self.mtm,
        );
        for (index, button) in alert.buttons.iter().enumerate() {
            let id = alert.id;
            controller.addAction(&UIAlertAction::actionWithTitle_style_handler(
                Some(&NSString::from_str(&button.title)),
                match button.role {
                    Role::Normal => UIAlertActionStyle::Default,
                    Role::Cancel => UIAlertActionStyle::Cancel,
                    Role::Danger => UIAlertActionStyle::Destructive,
                },
                Some(&RcBlock::new(move |_| {
                    natif_core::answered(id, index);
                    self.modal.take();
                    later(|| self.show_modals());
                })),
                self.mtm,
            ));
        }
        self.add_modal(controller.into_super());
    }

    pub fn add_modal(&'static self, modal: Retained<UIViewController>) {
        self.modals.borrow_mut().push_back(modal);
        later(|| self.show_modals());
    }

    pub fn pick_photo(&'static self, id: Id, picker: Retained<UIViewController>) {
        if self.photo.get().is_some() {
            return later(move || natif_core::replied(id, Err("cancelled".into())));
        }
        if let Some(sheet) = picker.presentationController() {
            unsafe { sheet.setDelegate(Some(ProtocolObject::from_ref(&*self.events))) };
        }
        self.photo.set(Some(id));
        self.add_modal(picker);
    }

    pub fn close_picker(&'static self) -> Option<Id> {
        if let Some(picker) = self.modal.take() {
            self.dismiss(&picker);
        }
        self.photo.take()
    }

    pub fn top(&self) -> Retained<UIViewController> {
        let mut top: Retained<UIViewController> = self.tabs.clone().into_super();
        while let Some(presented) = top.presentedViewController() {
            top = presented;
        }
        top
    }

    pub fn dismiss(&'static self, modal: &UIViewController) {
        let done = RcBlock::new(|| self.show_modals());
        modal.dismissViewControllerAnimated_completion(true, Some(&done));
    }

    pub fn show_modals(&'static self) {
        later(|| self.focus_waiting());
        let top = self.top();
        if let Some(moving) = top.transitionCoordinator() {
            let done = RcBlock::new(|_| later(|| self.show_modals()));
            moving.animateAlongsideTransition_completion(None, Some(&done));
        }
        if self.modal.borrow().is_some() || top.isBeingPresented() || top.isBeingDismissed() {
            return;
        }
        let shown = self.tabs.presentedViewController();
        let panel = self.panel.borrow().clone();
        let done = RcBlock::new(|| self.show_modals());
        if let Some(shown) = &shown
            && !self.is_panel(shown)
        {
            self.dismiss(&self.tabs);
        } else if let (None, Some(panel)) = (shown, panel) {
            let panel = &panel.navigation;
            (self.tabs).presentViewController_animated_completion(panel, true, Some(&done));
        } else if let Some(modal) = self.modals.borrow_mut().pop_front() {
            top.presentViewController_animated_completion(&modal, true, Some(&done));
            self.modal.replace(Some(modal));
        }
    }
}
