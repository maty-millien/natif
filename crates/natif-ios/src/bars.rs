use std::rc::Rc;

use objc2::rc::Retained;
use objc2::runtime::ProtocolObject;
use objc2::{MainThreadOnly, sel};
use objc2_foundation::{NSArray, ns_string};
use objc2_ui_kit::*;

use natif_core::{Kind, Word};

use crate::app::{App, app, node};
use crate::language::word;
use crate::node::Node;

fn page_node(page: &UIViewController) -> Option<Rc<Node>> {
    node(page.viewIfLoaded()?.tag() as usize)
}

impl App {
    pub fn refresh_bars(&self) {
        let (stacks, panel) = (self.stacks.borrow().clone(), self.panel.borrow().clone());
        for stack in stacks.iter().chain(&panel) {
            let mut is_full = false;
            for (index, page) in stack.pages.iter().enumerate() {
                let Some(node) = page_node(page) else {
                    continue;
                };
                is_full |= node.full.get();
                page.setHidesBottomBarWhenPushed(is_full);
                let item = page.navigationItem();
                item.setLargeTitleDisplayMode(match node.header.get().large {
                    _ if item.titleView().is_some() => UINavigationItemLargeTitleDisplayMode::Never,
                    true => UINavigationItemLargeTitleDisplayMode::Always,
                    false if index == 0 => UINavigationItemLargeTitleDisplayMode::Automatic,
                    false => UINavigationItemLargeTitleDisplayMode::Never,
                });
                let asks = node.guarded.get() && index > 0;
                if item.hidesBackButton() != asks {
                    item.setHidesBackButton(asks);
                    node.close.replace(asks.then(back_button));
                    node.update_bar();
                }
                if let Some(close) = node.close.borrow().as_ref().filter(|_| asks) {
                    close.setAccessibilityLabel(Some(&word(Word::Back)), self.mtm);
                }
            }
            if let Some(top) = stack.navigation.topViewController() {
                self.dress(&stack.navigation, &top, false);
            }
        }
        if let Some(panel) = panel {
            let page = panel.pages.first().and_then(|page| page_node(page));
            let guarded = page.as_ref().is_some_and(|page| page.guarded.get());
            let large = page.is_some_and(|page| page.header.get().large);
            let bar = panel.navigation.navigationBar();
            bar.setPrefersLargeTitles(large);
            panel
                .navigation
                .setModalInPresentation(guarded || self.locked.get());
        }
    }

    pub fn dress(
        &self,
        navigation: &UINavigationController,
        page: &UIViewController,
        animated: bool,
    ) {
        let Some(node) = page_node(page) else {
            return;
        };
        let hidden = node.header.get().hidden;
        if navigation.isNavigationBarHidden() != hidden {
            navigation.setNavigationBarHidden_animated(hidden, animated);
        }
        let edge = navigation.interactivePopGestureRecognizer();
        if let Some(edge) = &edge {
            edge.setDelegate(Some(ProtocolObject::from_ref(&*self.events)));
        }
        let inside = navigation.interactiveContentPopGestureRecognizer();
        for swipe in [edge, inside].into_iter().flatten() {
            swipe.setEnabled(!node.guarded.get());
        }
    }

    pub fn is_guarded(&self) -> bool {
        let page = self.page().and_then(|page| page_node(&page));
        page.is_some_and(|page| page.guarded.get())
    }

    pub fn can_swipe_back(&self, swipe: &UIGestureRecognizer) -> bool {
        let stacks = self.stacks.borrow();
        let stack = stacks.iter().find(|stack| {
            stack
                .navigation
                .interactivePopGestureRecognizer()
                .as_deref()
                == Some(swipe)
        });
        stack.is_none_or(|stack| stack.navigation.viewControllers().len() > 1)
    }
}

impl Node {
    pub fn update_bar(&self) {
        let Some(controller) = &self.controller else {
            return;
        };
        let item = controller.navigationItem();
        let children = self.children.borrow();
        let actions = |at_start: bool| {
            let side = children
                .iter()
                .filter(move |child| child.at_start.get() == at_start);
            side.filter_map(|child| child.action.clone())
        };
        let close: Option<Retained<UIBarButtonItem>> = self.close.borrow().clone();
        let start: Vec<_> = close.into_iter().chain(actions(true)).collect();
        let mut end: Vec<_> = actions(false).collect();
        end.reverse();
        item.setLeftItemsSupplementBackButton(true);
        item.setLeftBarButtonItems(Some(&NSArray::from_retained_slice(&start)));
        item.setRightBarButtonItems(Some(&NSArray::from_retained_slice(&end)));
        let title = children.iter().find(|child| child.kind == Kind::Title);
        let title = title.map(|title| title.view.clone());
        if item.titleView() != title {
            item.setTitleView(title.as_deref());
            crate::app::later(|| app().refresh_bars());
        }
    }
}

fn back_button() -> Retained<UIBarButtonItem> {
    let image = UIImage::systemImageNamed(ns_string!("chevron.backward"));
    unsafe {
        UIBarButtonItem::initWithImage_style_target_action(
            UIBarButtonItem::alloc(app().mtm),
            image.as_deref(),
            UIBarButtonItemStyle::Plain,
            Some(&app().events),
            Some(sel!(closePanel:)),
        )
    }
}

pub fn close_button() -> Retained<UIBarButtonItem> {
    unsafe {
        UIBarButtonItem::initWithBarButtonSystemItem_target_action(
            UIBarButtonItem::alloc(app().mtm),
            UIBarButtonSystemItem::Close,
            Some(&app().events),
            Some(sel!(closePanel:)),
        )
    }
}
