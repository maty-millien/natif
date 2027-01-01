use std::ptr::NonNull;

use block2::RcBlock;
use objc2::rc::Retained;
use objc2::runtime::ProtocolObject;
use objc2::{MainThreadOnly, msg_send};
use objc2_core_foundation::{CGPoint, CGRect, CGSize};
use objc2_foundation::{NSArray, NSString};
use objc2_ui_kit::*;

use natif_core::{Alert, Id, PanelShape, PanelSize, Role};

use crate::app::{App, Stack, app, later, node};
use crate::layout::Page;
use crate::{bars, device, style};

const FIT: &str = "natif-fit";

impl App {
    pub fn set_panel(&'static self, screen: Option<Id>, shape: &PanelShape) {
        self.locked.set(shape.locked);
        self.fits.take();
        let panel = screen.and_then(|screen| self.panel(screen, shape));
        self.panel.replace(panel);
        later(|| {
            self.refresh_bars();
            self.show_modals();
        });
    }

    fn panel(&self, id: Id, shape: &PanelShape) -> Option<Stack> {
        let node = node(id)?;
        let screen = node.controller.clone()?;
        let navigation = UINavigationController::initWithRootViewController(
            UINavigationController::alloc(self.mtm),
            &screen,
        );
        style::apply_to_bar(&navigation.navigationBar());
        let close = (!shape.locked).then(bars::close_button);
        node.close.replace(close);
        node.update_bar();
        let sheet: Option<Retained<UISheetPresentationController>> =
            unsafe { msg_send![&navigation, sheetPresentationController] };
        if let Some(sheet) = sheet {
            let medium = UISheetPresentationControllerDetent::mediumDetent(self.mtm);
            let large = UISheetPresentationControllerDetent::largeDetent(self.mtm);
            let first = shape.sizes.first().map(|size| self.detent(id, *size));
            let mut sizes = shape.sizes.clone();
            sizes.sort_by(|a, b| self.part(id, *a).total_cmp(&self.part(id, *b)));
            let detents: Vec<_> = match sizes.is_empty() {
                true => vec![medium, large],
                false => sizes.iter().map(|size| self.detent(id, *size)).collect(),
            };
            sheet.setDetents(&NSArray::from_retained_slice(&detents));
            if let Some(first) = first {
                sheet.setSelectedDetentIdentifier(Some(&first.identifier()));
            }
            sheet.setPrefersGrabberVisible(detents.len() > 1);
            let events = ProtocolObject::from_ref(&*self.events);
            unsafe { UIPresentationController::setDelegate(&sheet, Some(events)) };
        }
        let pages = vec![screen];
        Some(Stack { navigation, pages })
    }

    fn part(&self, id: Id, size: PanelSize) -> f32 {
        match size {
            PanelSize::Fit => (self.fit_height(id) / self.screen_height()) as f32,
            PanelSize::Share(share) => share,
            PanelSize::Full => f32::MAX,
        }
    }

    fn screen_height(&self) -> f64 {
        (self.window()).map_or(1.0, |window| UIView::bounds(&window).size.height)
    }

    fn fit_height(&self, id: Id) -> f64 {
        let Some(node) = node(id) else {
            return 0.0;
        };
        let height = (node.view.downcast_ref::<Page>()).map_or(0.0, |page| page.natural_height());
        self.fits.set(Some((id, height)));
        height
    }

    fn detent(&self, id: Id, size: PanelSize) -> Retained<UISheetPresentationControllerDetent> {
        let (name, share) = match size {
            PanelSize::Full => {
                return UISheetPresentationControllerDetent::largeDetent(self.mtm);
            }
            PanelSize::Fit => (FIT.to_string(), None),
            PanelSize::Share(share) => (format!("natif-{share}"), Some(f64::from(share))),
        };
        let height = RcBlock::new(
            move |context: NonNull<
                ProtocolObject<dyn UISheetPresentationControllerDetentResolutionContext>,
            >| {
                let safe = (app().window()).map_or(0.0, |window| window.safeAreaInsets().bottom);
                let height = match share {
                    Some(share) => app().screen_height() * share - safe,
                    None => app().fit_height(id),
                };
                height.min(unsafe { context.as_ref() }.maximumDetentValue())
            },
        );
        UISheetPresentationControllerDetent::customDetentWithIdentifier_resolver(
            Some(&NSString::from_str(&name)),
            &height,
            self.mtm,
        )
    }

    pub fn content_changed(&'static self, page: &Page) {
        let Some((id, old)) = self.fits.get() else {
            return;
        };
        if page.tag() as Id == id && (page.natural_height() - old).abs() >= 1.0 {
            later(|| {
                let Some(panel) = self.panel.borrow().clone() else {
                    return;
                };
                let sheet: Option<Retained<UISheetPresentationController>> =
                    unsafe { msg_send![&panel.navigation, sheetPresentationController] };
                if let Some(sheet) = sheet {
                    let changed = sheet.clone();
                    sheet.animateChanges(&RcBlock::new(move || changed.invalidateDetents()));
                }
            });
        }
    }

    pub fn close_tapped(&'static self) {
        match self.is_guarded() {
            true => natif_core::leaving(),
            false => self.close_panel(),
        }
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

    pub fn center(&self, modal: &UIViewController) {
        if let (Some(popover), Some(view)) = (
            modal.popoverPresentationController(),
            self.top().viewIfLoaded(),
        ) {
            let size = UIView::bounds(&view).size;
            let center = CGPoint::new(size.width / 2.0, size.height / 2.0);
            popover.setSourceView(Some(&view));
            popover.setSourceRect(CGRect::new(center, CGSize::ZERO));
            popover.setPermittedArrowDirections(UIPopoverArrowDirection::empty());
        }
    }

    pub fn alert(&'static self, alert: Alert, style: UIAlertControllerStyle) {
        let message = NSString::from_str(&alert.message);
        let title = NSString::from_str(&alert.title);
        let controller = UIAlertController::alertControllerWithTitle_message_preferredStyle(
            Some(&*title).filter(|title| !title.is_empty()),
            Some(&*message).filter(|message| !message.is_empty()),
            style,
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
        if style == UIAlertControllerStyle::ActionSheet {
            self.center(&controller);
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
