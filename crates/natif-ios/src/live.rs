use objc2::rc::Retained;
use objc2_core_foundation::CGPoint;
use objc2_foundation::NSIndexPath;
use objc2_ui_kit::{NSIndexPathUIKitAdditions, UIScrollView, UITableViewScrollPosition, UIView};

use natif_core::Id;

use crate::app::{app, later, node};
use crate::layout::Page;
use crate::list::Table;

struct Place {
    offset: CGPoint,
    row: Option<(Retained<NSIndexPath>, f64)>,
}

fn scrollers() -> Vec<Option<Retained<UIScrollView>>> {
    let pages = app().stacks().into_iter().flat_map(|stack| stack.pages);
    pages
        .map(|page| {
            let page = node(page.viewIfLoaded()?.tag() as Id)?;
            Some(page.view.downcast_ref::<Page>()?.main_scroll(&page))
        })
        .collect()
}

fn place(scroll: &UIScrollView) -> Place {
    let offset = scroll.contentOffset();
    let row = scroll.downcast_ref::<Table>().and_then(|table| {
        let path = table.indexPathsForVisibleRows()?.firstObject()?;
        let top = table.rectForRowAtIndexPath(&path).origin.y;
        Some((path, offset.y - top))
    });
    Place { offset, row }
}

fn restore(scroll: &UIScrollView, Place { offset, row }: Place) {
    let table = scroll.downcast_ref::<Table>();
    let Some((table, (path, below))) = table.zip(row).filter(|(table, (path, _))| {
        let (section, row) = (path.section(), path.row());
        section < table.numberOfSections() && row < table.numberOfRowsInSection(section)
    }) else {
        return scroll.setContentOffset(offset);
    };
    for _ in 0..2 {
        let position = UITableViewScrollPosition::Top;
        table.scrollToRowAtIndexPath_atScrollPosition_animated(&path, position, false);
        table.layoutIfNeeded();
    }
    let top = table.rectForRowAtIndexPath(&path).origin.y;
    table.setContentOffset(CGPoint::new(offset.x, top + below));
}

pub fn swap(restart: impl FnOnce()) {
    let before = scrollers().into_iter();
    let before: Vec<_> = before.map(|scroll| scroll.as_deref().map(place)).collect();
    UIView::setAnimationsEnabled(false, app().mtm);
    restart();
    later(move || {
        if let Some(window) = app().window() {
            window.layoutIfNeeded();
        }
        for (scroll, place) in scrollers().into_iter().zip(before) {
            if let Some((scroll, place)) = scroll.zip(place)
                && scroll.window().is_some()
            {
                restore(&scroll, place);
            }
        }
        UIView::setAnimationsEnabled(true, app().mtm);
    });
}
