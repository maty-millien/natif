use std::cell::{Cell, OnceCell, RefCell};
use std::collections::HashSet;
use std::ptr::NonNull;
use std::rc::Rc;

use block2::RcBlock;
use objc2::rc::{Allocated, Retained};
use objc2::runtime::{AnyObject, NSObjectProtocol, ProtocolObject};
use objc2::{ClassType, DefinedClass, MainThreadOnly, define_class, msg_send};
use objc2_core_foundation::{CGPoint, CGRect, CGSize};
use objc2_foundation::{NSArray, NSIndexPath, NSNumber, NSString, ns_string};
use objc2_ui_kit::*;

use natif_core::Id;

use crate::app::{app, later, node, theme};
use crate::node::Node;
use crate::{layout, style};

type Source = UITableViewDiffableDataSource<NSNumber, NSNumber>;

#[derive(Default)]
pub struct TableState {
    source: OnceCell<Retained<Source>>,
    keys: RefCell<Option<Vec<u64>>>,
    seen: RefCell<HashSet<u64>>,
}

define_class!(
    #[unsafe(super(UITableView))]
    #[name = "NatifTable"]
    #[ivars = TableState]
    pub struct Table;

    unsafe impl NSObjectProtocol for Table {}

    impl Table {
        #[unsafe(method(layoutSubviews))]
        fn layout_subviews(&self) {
            unsafe { msg_send![super(self), layoutSubviews] }
            let room = self.superview().map_or(0.0, |view| view.bounds().size.height);
            if self.flows()
                && (self.contentSize().height - room).abs() >= 1.0
                && let Some(node) = node(self.tag() as usize)
            {
                node.refresh();
            }
        }
    }
);

impl Table {
    pub fn new() -> Retained<Self> {
        let this = Self::alloc(app().mtm).set_ivars(TableState::default());
        let table: Retained<Self> = unsafe {
            msg_send![super(this), initWithFrame: CGRect::ZERO, style: UITableViewStyle::Plain]
        };
        unsafe {
            table.registerClass_forCellReuseIdentifier(Some(RowCell::class()), ns_string!("row"));
        }
        table.setBackgroundColor(None);
        table.setSeparatorColor(Some(&style::color(theme().border)));
        table.setSeparatorInset(UIEdgeInsets {
            top: 0.0,
            left: layout::ROW_X,
            bottom: 0.0,
            right: layout::ROW_X,
        });
        table.setKeyboardDismissMode(UIScrollViewKeyboardDismissMode::Interactive);
        unsafe { table.setDelegate(Some(ProtocolObject::from_ref(&*app().events))) };

        let provider = RcBlock::new(
            |table: NonNull<UITableView>, path: NonNull<NSIndexPath>, key: NonNull<AnyObject>| {
                let (table, path) = unsafe { (table.as_ref(), path.as_ref()) };
                let key = unsafe { key.cast::<NSNumber>().as_ref() }.as_u64();
                let cell =
                    table.dequeueReusableCellWithIdentifier_forIndexPath(ns_string!("row"), path);
                let row = natif_core::row(table.tag() as usize, path.row() as usize);
                let seen = &table.downcast_ref::<Self>().unwrap().ivars().seen;
                if !seen.borrow_mut().insert(key)
                    && let Some(row) = node(row)
                {
                    row.skip_entrance();
                }
                cell.downcast_ref::<RowCell>().unwrap().show(row);
                Retained::autorelease_ptr(cell)
            },
        );
        let source = unsafe {
            Source::initWithTableView_cellProvider(
                Source::alloc(app().mtm),
                &table,
                RcBlock::as_ptr(&provider),
            )
        };
        table.ivars().source.set(source).unwrap();
        table
    }

    pub fn set_keys(&self, keys: Vec<u64>) {
        self.ivars().keys.replace(Some(keys));
    }

    pub fn set_flows(&self, flows: bool) {
        self.setScrollEnabled(!flows);
        self.setContentInsetAdjustmentBehavior(match flows {
            true => UIScrollViewContentInsetAdjustmentBehavior::Never,
            false => UIScrollViewContentInsetAdjustmentBehavior::Automatic,
        });
    }

    pub fn flows(&self) -> bool {
        !self.isScrollEnabled()
    }

    pub fn show_part(&self, visible: CGRect) {
        let Some(whole) = self.superview().map(|view| view.bounds().size) else {
            return;
        };
        let top = visible.origin.y.clamp(0.0, whole.height);
        let bottom = (visible.origin.y + visible.size.height).clamp(top, whole.height);
        let size = CGSize::new(whole.width, bottom - top);
        self.setFrame(CGRect::new(CGPoint::new(0.0, top), size));
        self.setContentOffset(CGPoint::new(0.0, top));
    }

    pub fn show_rows(&self) {
        let Some(keys) = self.ivars().keys.take() else {
            return;
        };
        let keys: Vec<_> = keys.into_iter().map(NSNumber::new_u64).collect();
        let snapshot = NSDiffableDataSourceSnapshot::new();
        snapshot
            .appendSectionsWithIdentifiers(&NSArray::from_retained_slice(&[NSNumber::new_u64(0)]));
        snapshot.appendItemsWithIdentifiers(&NSArray::from_retained_slice(&keys));
        let animated = !self.visibleCells().is_empty();
        let source = self.ivars().source.get().unwrap();
        source.applySnapshot_animatingDifferences(&snapshot, animated);
    }
}

#[derive(Default)]
pub struct Row(Cell<Option<Id>>);

impl Drop for Row {
    fn drop(&mut self) {
        if let Some(row) = self.0.take() {
            later(move || natif_core::free_row(row));
        }
    }
}

define_class!(
    #[unsafe(super(UITableViewCell))]
    #[name = "NatifRow"]
    #[ivars = Row]
    pub struct RowCell;

    unsafe impl NSObjectProtocol for RowCell {}

    impl RowCell {
        #[unsafe(method_id(initWithStyle:reuseIdentifier:))]
        fn init(
            this: Allocated<Self>,
            style: UITableViewCellStyle,
            identifier: Option<&NSString>,
        ) -> Retained<Self> {
            let this = this.set_ivars(Row::default());
            unsafe { msg_send![super(this), initWithStyle: style, reuseIdentifier: identifier] }
        }

        #[unsafe(method(prepareForReuse))]
        fn prepare_for_reuse(&self) {
            unsafe { msg_send![super(self), prepareForReuse] }
            if let Some(row) = self.ivars().0.take() {
                natif_core::free_row(row);
            }
        }

        #[unsafe(method(didMoveToWindow))]
        fn moved_to_window(&self) {
            unsafe { msg_send![super(self), didMoveToWindow] }
            self.setNeedsLayout();
        }

        #[unsafe(method(layoutSubviews))]
        fn layout_subviews(&self) {
            unsafe { msg_send![super(self), layoutSubviews] }
            if let Some(row) = self.row() {
                layout::place_row(&row, self.contentView().bounds().size.width);
            }
        }

        #[unsafe(method(systemLayoutSizeFittingSize:withHorizontalFittingPriority:verticalFittingPriority:))]
        fn fitting_size(&self, size: CGSize, _: UILayoutPriority, _: UILayoutPriority) -> CGSize {
            let safe = self.safeAreaInsets();
            let width = size.width - safe.left - safe.right;
            let height = self.row().map_or(0.0, |row| layout::row_height(&row, width));
            CGSize::new(size.width, height)
        }
    }
);

impl RowCell {
    pub fn at(table: &UITableView, path: &NSIndexPath) -> Option<Rc<Node>> {
        table
            .cellForRowAtIndexPath(path)?
            .downcast_ref::<Self>()?
            .row()
    }

    fn row(&self) -> Option<Rc<Node>> {
        self.ivars().0.get().and_then(node)
    }

    fn show(&self, id: Id) {
        self.ivars().0.set(Some(id));
        self.setBackgroundColor(Some(&UIColor::clearColor()));
        let content = self.contentView();
        for view in content.subviews() {
            view.removeFromSuperview();
        }
        if let Some(row) = self.row() {
            row.in_cell.set(true);
            row.set_gestures();
            content.addSubview(&row.view);
        }
    }
}
