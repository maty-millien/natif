use objc2::rc::Retained;
use objc2_ui_kit::{UIScrollView, UIView, UIViewController};

use crate::app::{app, later};

fn scroller(page: &UIViewController) -> Option<Retained<UIScrollView>> {
    fn find(view: &UIView) -> Option<Retained<UIScrollView>> {
        let mut views = view.subviews().into_iter();
        views.find_map(|view| match view.downcast::<UIScrollView>() {
            Ok(view) => Some(view),
            Err(view) => find(&view),
        })
    }
    find(&*page.viewIfLoaded()?)
}

fn scrollers() -> Vec<Option<Retained<UIScrollView>>> {
    let pages = app().stacks().into_iter().flat_map(|stack| stack.pages);
    pages.map(|page| scroller(&page)).collect()
}

pub fn swap(restart: impl FnOnce()) {
    let before = scrollers().into_iter();
    let before: Vec<_> = before
        .map(|view| view.map(|view| view.contentOffset()))
        .collect();
    UIView::setAnimationsEnabled(false, app().mtm);
    restart();
    later(move || {
        for (view, offset) in scrollers().into_iter().zip(before) {
            if let Some((view, offset)) = view.zip(offset)
                && let Some(window) = view.window()
            {
                window.layoutIfNeeded();
                view.setContentOffset(offset);
            }
        }
        UIView::setAnimationsEnabled(true, app().mtm);
    });
}
