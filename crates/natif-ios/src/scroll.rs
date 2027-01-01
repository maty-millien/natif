use objc2::rc::Retained;
use objc2_core_foundation::CGPoint;
use objc2_foundation::NSInteger;
use objc2_ui_kit::*;

use natif_core::{Id, Kind, ScrollTo};

use crate::app::{App, later, node};
use crate::layout::Page;
use crate::list::Table;
use crate::node::Node;

const TRIES: usize = 12;

impl App {
    pub fn scroll_to(&'static self, id: Id, to: ScrollTo) {
        self.aims.borrow_mut().insert(id, (to, false));
        later(move || self.aim(id));
    }

    pub fn scroll_waiting(&'static self) {
        let waiting: Vec<_> = self.aims.borrow().keys().copied().collect();
        waiting.into_iter().for_each(|id| self.aim(id));
    }

    pub fn scroll_early(&self, page: &Node) {
        if !page.was_shown.get() {
            let aims = self.aims.borrow().clone();
            for (id, (to, _)) in aims {
                let own = node(id).and_then(|node| node.page());
                if own.is_some_and(|own| own.id == page.id) {
                    jump(id, to);
                }
            }
        }
    }

    fn aim(&'static self, id: Id) {
        let Some((to, is_moving)) = self.aims.borrow().get(&id).copied() else {
            return;
        };
        let Some(node) = node(id) else {
            self.aims.borrow_mut().remove(&id);
            return;
        };
        if is_moving {
            return;
        }
        let was_shown = node.view.window().is_some()
            && node.page().is_some_and(|page| page.was_shown.replace(true));
        let Some(page) = node.page().filter(|page| page.view.window().is_some()) else {
            return;
        };
        page.view.layoutIfNeeded();
        let Some((scroll, y)) = target(id, to) else {
            return;
        };
        if was_shown && !UIAccessibilityIsReduceMotionEnabled() {
            if (scroll.contentOffset().y - y).abs() >= 1.0 {
                self.aims.borrow_mut().insert(id, (to, true));
                scroll.setContentOffset_animated(CGPoint::new(0.0, y), true);
                return;
            }
            self.aims.borrow_mut().remove(&id);
            return;
        }
        land(id, to, &page.view);
        let controller = page.controller.as_ref();
        if controller.is_none_or(|page| page.transitionCoordinator().is_none()) {
            self.aims.borrow_mut().remove(&id);
        }
    }

    pub fn scroll_ended(&self) {
        let moving: Vec<_> = (self.aims.borrow().iter())
            .filter(|(_, (_, is_moving))| *is_moving)
            .map(|(id, (to, _))| (*id, *to))
            .collect();
        for (id, to) in moving {
            self.aims.borrow_mut().remove(&id);
            if let Some(page) = node(id).and_then(|node| node.page()) {
                land(id, to, &page.view);
            }
        }
    }

    pub fn scroll_taken(&self) {
        self.aims
            .borrow_mut()
            .retain(|_, (_, is_moving)| !*is_moving);
    }
}

fn land(id: Id, to: ScrollTo, page: &UIView) {
    for _ in 0..TRIES {
        page.layoutIfNeeded();
        if jump(id, to) {
            return;
        }
        let Some((scroll, y)) = target(id, to) else {
            return;
        };
        if (scroll.contentOffset().y - y).abs() < 1.0 {
            return;
        }
        scroll.setContentOffset(CGPoint::new(0.0, y));
        scroll.layoutIfNeeded();
    }
}

fn jump(id: Id, to: ScrollTo) -> bool {
    let table = node(id).and_then(|node| node.inner_as::<Table>());
    if let (ScrollTo::Row(index), Some(table)) = (to, table.filter(|table| !table.flows()))
        && let Some(path) = table.path(index)
    {
        let position = UITableViewScrollPosition::Top;
        table.scrollToRowAtIndexPath_atScrollPosition_animated(&path, position, false);
        table.layoutIfNeeded();
        table.scrollToRowAtIndexPath_atScrollPosition_animated(&path, position, false);
        return true;
    }
    false
}

fn target(id: Id, to: ScrollTo) -> Option<(Retained<UIScrollView>, f64)> {
    let node = node(id)?;
    let (scroll, table) = match node.kind {
        Kind::Screen => (node.view.downcast_ref::<Page>()?.main_scroll(&node), None),
        _ => {
            let table = node.inner_as::<Table>()?;
            let scroll = match table.flows() {
                true => {
                    let page = node.page()?;
                    page.view.downcast_ref::<Page>()?.main_scroll(&page)
                }
                false => table.clone().into_super().into_super(),
            };
            (scroll, Some(table))
        }
    };
    let (inset, height) = (
        scroll.adjustedContentInset(),
        UIView::bounds(&scroll).size.height,
    );
    let highest = -inset.top;
    let lowest = (scroll.contentSize().height + inset.bottom - height).max(highest);
    let part = table.filter(|table| table.flows()).map(|_| {
        let frame = UIView::bounds(&node.view);
        node.view.convertRect_toView(frame, Some(&scroll))
    });
    let list_top = part.map_or(0.0, |part| part.origin.y);
    let y = match to {
        ScrollTo::Top => list_top - inset.top,
        ScrollTo::End => match part {
            Some(part) => part.origin.y + part.size.height + inset.bottom - height,
            None => lowest,
        },
        ScrollTo::Row(index) => {
            let table = node.inner_as::<Table>()?;
            let path = table.path(index)?;
            let title = table.rectForHeaderInSection(path.section() as NSInteger);
            let row = table.rectForRowAtIndexPath(&path);
            list_top + row.origin.y - title.size.height - inset.top
        }
    };
    Some((scroll, y.clamp(highest, lowest)))
}
