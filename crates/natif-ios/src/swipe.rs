use std::ptr::NonNull;

use block2::{DynBlock, RcBlock};
use objc2::MainThreadOnly;
use objc2::rc::Retained;
use objc2::runtime::Bool;
use objc2_foundation::{NSArray, NSString};
use objc2_ui_kit::*;

use crate::app::app;
use crate::node::Node;
use crate::style;

impl Node {
    pub fn swipe_actions(&self, at_start: bool) -> Option<Retained<UISwipeActionsConfiguration>> {
        let (row, swipes) = (self.id, self.swipes.borrow());
        let side = (swipes.iter().enumerate()).filter(|(_, swipe)| swipe.at_start == at_start);
        let actions: Vec<_> = side
            .map(|(index, swipe)| {
                let run = RcBlock::new(
                    move |_: NonNull<UIContextualAction>,
                          _: NonNull<UIView>,
                          done: NonNull<DynBlock<dyn Fn(Bool)>>| {
                        unsafe { done.as_ref() }.call((Bool::YES,));
                        natif_core::swiped(row, index);
                    },
                );
                let action = unsafe {
                    UIContextualAction::contextualActionWithStyle_title_handler(
                        UIContextualActionStyle::Normal,
                        Some(&NSString::from_str(&swipe.title)),
                        RcBlock::as_ptr(&run),
                        app().mtm,
                    )
                };
                action.setBackgroundColor(Some(&style::color(swipe.color)));
                action.setImage(Some(&style::small_symbol(swipe.icon)));
                action
            })
            .collect();
        (!actions.is_empty()).then(|| {
            UISwipeActionsConfiguration::configurationWithActions(
                &NSArray::from_retained_slice(&actions),
                app().mtm,
            )
        })
    }

    pub fn describe_swipes(&self, target: &UIView) {
        let (row, swipes) = (self.id, self.swipes.borrow());
        let actions: Vec<_> = (swipes.iter().enumerate())
            .map(|(index, swipe)| {
                let run = RcBlock::new(move |_: NonNull<UIAccessibilityCustomAction>| {
                    natif_core::swiped(row, index);
                    Bool::YES
                });
                unsafe {
                    UIAccessibilityCustomAction::initWithName_actionHandler(
                        UIAccessibilityCustomAction::alloc(app().mtm),
                        &NSString::from_str(&swipe.title),
                        RcBlock::as_ptr(&run),
                    )
                }
            })
            .collect();
        let actions = NSArray::from_retained_slice(&actions);
        target.setAccessibilityCustomActions(Some(&actions), app().mtm);
    }
}
