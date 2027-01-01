use objc2::rc::Retained;
use objc2::runtime::{AnyObject, NSObject, NSObjectProtocol};
use objc2::{MainThreadMarker, MainThreadOnly, define_class, msg_send};
use objc2_core_foundation::CGFloat;
use objc2_foundation::{
    NSArray, NSDateComponents, NSDictionary, NSIndexPath, NSInteger, NSNotification, NSRange,
    NSString, NSURL, NSValue,
};
use objc2_photos_ui::*;
use objc2_ui_kit::*;

use natif_core::Touch;

use crate::app::{app, later, node, with_node};
use crate::list::{RowCell, Table};
use crate::{date, device, share, toast, touch};

define_class!(
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "NatifEvents"]
    pub struct Events;

    unsafe impl NSObjectProtocol for Events {}

    impl Events {
        #[unsafe(method(tap:))]
        fn tap(&self, sender: &AnyObject) {
            let id: NSInteger = unsafe { msg_send![sender, tag] };
            if !node(id as usize).is_some_and(|node| node.doubles.get()) {
                natif_core::tap(id as usize);
            }
        }

        #[unsafe(method(touch:))]
        fn touch(&self, gesture: &UITapGestureRecognizer) {
            if let Some(view) = gesture.view() {
                natif_core::tap(view.tag() as usize);
            }
        }

        #[unsafe(method(doubled:))]
        fn doubled(&self, gesture: &UITapGestureRecognizer) {
            if let Some(view) = gesture.view() {
                natif_core::double_tapped(view.tag() as usize);
            }
        }

        #[unsafe(method(held:))]
        fn held(&self, gesture: &UILongPressGestureRecognizer) {
            if gesture.state() == UIGestureRecognizerState::Began
                && let Some(view) = gesture.view()
            {
                UIImpactFeedbackGenerator::new(self.mtm()).impactOccurred();
                natif_core::long_pressed(view.tag() as usize);
            }
        }

        #[unsafe(method(hovered:))]
        fn hovered(&self, gesture: &UIHoverGestureRecognizer) {
            let is_over = match gesture.state() {
                UIGestureRecognizerState::Began => true,
                UIGestureRecognizerState::Changed => return,
                _ => false,
            };
            if let Some(view) = gesture.view() {
                touch::report(view.tag() as usize, Touch::Hovered, is_over);
            }
        }

        #[unsafe(method(typed:))]
        fn typed(&self, field: &UITextField) {
            with_node(field.tag() as usize, |node| {
                if node.entry.counts.get() {
                    node.text_changed();
                }
            });
            input(field, field.text());
        }

        #[unsafe(method(focused:))]
        fn focused(&self, field: &UITextField) {
            focused(field, true);
        }

        #[unsafe(method(blurred:))]
        fn blurred(&self, field: &UITextField) {
            focused(field, false);
        }

        #[unsafe(method(pulled:))]
        fn pulled(&self, control: &UIRefreshControl) {
            natif_core::pulled(control.tag() as usize);
        }

        #[unsafe(method(submitted:))]
        fn submitted(&self, field: &UITextField) {
            natif_core::submitted(field.tag() as usize);
        }

        #[unsafe(method(toggled:))]
        fn toggled(&self, switch: &UISwitch) {
            natif_core::toggled(switch.tag() as usize, switch.isOn());
        }

        #[unsafe(method(openCalendar:))]
        fn open_calendar(&self, button: &UIButton) {
            with_node(button.tag() as usize, |node| date::open(node));
        }

        #[unsafe(method(closePanel:))]
        fn close_panel(&self, _: &UIBarButtonItem) {
            app().close_tapped();
        }

        #[unsafe(method(dateDone:))]
        fn date_done(&self, _: &UIBarButtonItem) {
            date::done();
        }

        #[unsafe(method(toastTapped:))]
        fn toast_tapped(&self, button: &UIButton) {
            toast::tapped(button);
        }

        #[unsafe(method(checked:))]
        fn checked(&self, button: &UIButton) {
            let id = button.tag() as usize;
            if let Some(on) = node(id).map(|node| node.on.get()) {
                natif_core::toggled(id, !on);
            }
        }

        #[unsafe(method(segment:))]
        fn segment(&self, segments: &UISegmentedControl) {
            if let Ok(index) = usize::try_from(segments.selectedSegmentIndex()) {
                natif_core::chosen(segments.tag() as usize, index);
            }
        }

        #[unsafe(method(slid:))]
        fn slid(&self, slider: &UISlider) {
            with_node(slider.tag() as usize, |node| node.slid(slider));
        }

        #[unsafe(method(located:))]
        fn located(&self, _: &NSNotification) {
            crate::app::later(|| natif_core::located(crate::language::device()));
        }

        #[unsafe(method(keyboard:))]
        fn keyboard(&self, notification: &NSNotification) {
            let frame = notification.userInfo().and_then(|info| {
                let key: &AnyObject = unsafe { UIKeyboardFrameEndUserInfoKey };
                info.objectForKey(key)?.downcast::<NSValue>().ok()
            });
            if let Some(frame) = frame {
                app().avoid_keyboard(unsafe { frame.CGRectValue() });
            }
        }
    }

    unsafe impl UITabBarControllerDelegate for Events {
        #[unsafe(method(tabBarController:shouldSelectViewController:))]
        fn tab_allowed(&self, tabs: &UITabBarController, tab: &UIViewController) -> bool {
            let is_same = unsafe { tabs.selectedViewController() }.as_deref() == Some(tab);
            let stays = is_same && app().is_guarded();
            if stays {
                natif_core::leaving();
            }
            !stays
        }

        #[unsafe(method(tabBarController:didSelectViewController:))]
        fn tab_selected(&self, _: &UITabBarController, _: &UIViewController) {
            app().tab_selected();
        }
    }

    unsafe impl UINavigationControllerDelegate for Events {
        #[unsafe(method(navigationController:willShowViewController:animated:))]
        fn page_coming(
            &self,
            navigation: &UINavigationController,
            page: &UIViewController,
            animated: bool,
        ) {
            app().dress(navigation, page, animated);
        }

        #[unsafe(method(navigationController:didShowViewController:animated:))]
        fn page_shown(&self, navigation: &UINavigationController, _: &UIViewController, _: bool) {
            app().page_shown(navigation);
        }
    }

    unsafe impl UIGestureRecognizerDelegate for Events {
        #[unsafe(method(gestureRecognizerShouldBegin:))]
        fn can_begin(&self, gesture: &UIGestureRecognizer) -> bool {
            app().can_swipe_back(gesture)
        }
    }

    unsafe impl UIAdaptivePresentationControllerDelegate for Events {
        #[unsafe(method(presentationControllerDidAttemptToDismiss:))]
        fn panel_kept(&self, _: &UIPresentationController) {
            if app().is_guarded() {
                natif_core::leaving();
            }
        }

        #[unsafe(method(adaptivePresentationStyleForPresentationController:traitCollection:))]
        fn adaptive_style(
            &self,
            _: &UIPresentationController,
            _: &UITraitCollection,
        ) -> UIModalPresentationStyle {
            UIModalPresentationStyle::None
        }

        #[unsafe(method(presentationControllerDidDismiss:))]
        fn modal_dismissed(&self, controller: &UIPresentationController) {
            app().modal_dismissed(&controller.presentedViewController());
        }
    }

    unsafe impl UICalendarSelectionSingleDateDelegate for Events {
        #[unsafe(method(dateSelection:didSelectDate:))]
        fn date_picked(
            &self,
            _: &UICalendarSelectionSingleDate,
            date: Option<&NSDateComponents>,
        ) {
            date::picked(date);
        }
    }

    unsafe impl UICalendarSelectionMultiDateDelegate for Events {
        #[unsafe(method(multiDateSelection:didSelectDate:))]
        fn range_grown(&self, selection: &UICalendarSelectionMultiDate, date: &NSDateComponents) {
            date::range_touched(selection, date);
        }

        #[unsafe(method(multiDateSelection:didDeselectDate:))]
        fn range_cut(&self, selection: &UICalendarSelectionMultiDate, date: &NSDateComponents) {
            date::range_touched(selection, date);
        }
    }

    unsafe impl PHPickerViewControllerDelegate for Events {
        #[unsafe(method(picker:didFinishPicking:))]
        fn photo_chosen(&self, _: &UIViewController, photos: &NSArray<PHPickerResult>) {
            device::photo_chosen(photos.firstObject());
        }
    }

    unsafe impl UIDocumentPickerDelegate for Events {
        #[unsafe(method(documentPicker:didPickDocumentsAtURLs:))]
        fn files_chosen(&self, _: &UIDocumentPickerViewController, urls: &NSArray<NSURL>) {
            share::files_chosen(urls);
        }

        #[unsafe(method(documentPickerWasCancelled:))]
        fn files_cancelled(&self, _: &UIDocumentPickerViewController) {
            device::photo_taken(None);
        }
    }

    unsafe impl UIImagePickerControllerDelegate for Events {
        #[unsafe(method(imagePickerController:didFinishPickingMediaWithInfo:))]
        fn photo_taken(&self, _: &UIImagePickerController, info: &NSDictionary) {
            let key: &AnyObject = unsafe { UIImagePickerControllerOriginalImage };
            let image = info.objectForKey(key);
            device::photo_taken(image.and_then(|image| image.downcast().ok()));
        }

        #[unsafe(method(imagePickerControllerDidCancel:))]
        fn photo_cancelled(&self, _: &UIImagePickerController) {
            device::photo_taken(None);
        }
    }

    unsafe impl UIBarPositioningDelegate for Events {}

    unsafe impl UISearchBarDelegate for Events {
        #[unsafe(method(searchBar:textDidChange:))]
        fn searched(&self, bar: &UISearchBar, text: &NSString) {
            natif_core::input(bar.tag() as usize, text.to_string());
        }

        #[unsafe(method(searchBarCancelButtonClicked:))]
        fn search_cancelled(&self, bar: &UISearchBar) {
            natif_core::input(bar.tag() as usize, String::new());
        }
    }

    unsafe impl UITextFieldDelegate for Events {
        #[unsafe(method(textField:shouldChangeCharactersInRange:replacementString:))]
        fn accepts(&self, field: &UITextField, range: NSRange, new: &NSString) -> bool {
            accepts(field, range, new)
        }

        #[unsafe(method(textFieldShouldReturn:))]
        fn returned(&self, field: &UITextField) -> bool {
            let id = field.tag() as usize;
            let stays = node(id).is_some_and(|node| node.entry.stays_open.get());
            if stays {
                natif_core::submitted(id);
            }
            !stays
        }
    }

    unsafe impl UITextViewDelegate for Events {
        #[unsafe(method(textView:shouldChangeTextInRange:replacementText:))]
        fn area_accepts(&self, area: &UITextView, range: NSRange, new: &NSString) -> bool {
            accepts(area, range, new)
        }

        #[unsafe(method(textViewDidBeginEditing:))]
        fn area_focused(&self, area: &UITextView) {
            focused(area, true);
        }

        #[unsafe(method(textViewDidEndEditing:))]
        fn area_blurred(&self, area: &UITextView) {
            focused(area, false);
        }

        #[unsafe(method(textViewDidChange:))]
        fn text_view_typed(&self, area: &UITextView) {
            with_node(area.tag() as usize, |node| node.text_changed());
            input(area, Some(area.text()));
            later(|| app().reveal_focus());
        }
    }

    unsafe impl UIScrollViewDelegate for Events {
        #[unsafe(method(scrollViewDidEndScrollingAnimation:))]
        fn scroll_ended(&self, _: &UIScrollView) {
            app().scroll_ended();
        }

        #[unsafe(method(scrollViewWillBeginDragging:))]
        fn scroll_taken(&self, _: &UIScrollView) {
            app().scroll_taken();
        }
    }

    unsafe impl UITableViewDelegate for Events {
        #[unsafe(method(tableView:heightForHeaderInSection:))]
        fn title_height(&self, table: &UITableView, section: NSInteger) -> CGFloat {
            (table.downcast_ref::<Table>())
                .map_or(0.0, |table| table.title_height(section as usize))
        }

        #[unsafe(method_id(tableView:viewForHeaderInSection:))]
        fn title(&self, table: &UITableView, section: NSInteger) -> Option<Retained<UIView>> {
            let table = table.downcast_ref::<Table>();
            table.and_then(|table| table.title(section as usize))
        }

        #[unsafe(method_id(tableView:leadingSwipeActionsConfigurationForRowAtIndexPath:))]
        fn swipes_at_start(
            &self,
            table: &UITableView,
            path: &NSIndexPath,
        ) -> Option<Retained<UISwipeActionsConfiguration>> {
            RowCell::at(table, path).and_then(|row| row.swipe_actions(true))
        }

        #[unsafe(method_id(tableView:trailingSwipeActionsConfigurationForRowAtIndexPath:))]
        fn swipes_at_end(
            &self,
            table: &UITableView,
            path: &NSIndexPath,
        ) -> Option<Retained<UISwipeActionsConfiguration>> {
            RowCell::at(table, path).and_then(|row| row.swipe_actions(false))
        }

        #[unsafe(method(tableView:shouldHighlightRowAtIndexPath:))]
        fn highlights(&self, table: &UITableView, path: &NSIndexPath) -> bool {
            RowCell::at(table, path).is_some_and(|row| row.tappable.get() && !row.doubles.get())
        }

        #[unsafe(method(tableView:didSelectRowAtIndexPath:))]
        fn row_selected(&self, table: &UITableView, path: &NSIndexPath) {
            table.deselectRowAtIndexPath_animated(path, true);
            if let Some(row) = RowCell::at(table, path) {
                natif_core::tap(row.id);
            }
        }
    }
);

impl Events {
    pub fn new(mtm: MainThreadMarker) -> Retained<Self> {
        unsafe { msg_send![Self::alloc(mtm), init] }
    }
}

fn input(view: &UIView, text: Option<Retained<NSString>>) {
    natif_core::input(view.tag() as usize, text.unwrap_or_default().to_string());
}

fn focused(view: &UIView, focused: bool) {
    let id = view.tag() as usize;
    if node(id).is_some_and(|node| node.watched.get()) {
        touch::report(id, Touch::Focused, focused);
    }
    later(move || natif_core::focused(id, focused));
}

fn accepts(view: &UIView, range: NSRange, new: &NSString) -> bool {
    node(view.tag() as usize).is_none_or(|node| node.accepts(range, new))
}
