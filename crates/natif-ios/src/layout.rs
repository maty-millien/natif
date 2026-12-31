use std::cell::Cell;
use std::rc::Rc;

use objc2::rc::Retained;
use objc2::runtime::NSObjectProtocol;
use objc2::{DefinedClass, MainThreadOnly, define_class, msg_send};
use objc2_core_foundation::{CGPoint, CGRect, CGSize};
use objc2_foundation::NSString;
use objc2_ui_kit::*;
use taffy::prelude::*;

use natif_core::{Align, Edges, Justify, Kind, Place};

use crate::app::{app, node};
use crate::node::Node;
use crate::style;

pub const ROW_X: f64 = 16.0;
const ROW_Y: f64 = 12.0;
const ROW_MIN: f64 = 44.0;
const NATIVE_HEIGHT: f32 = 200.0;
const ICON_SIZE: f32 = 24.0;

struct Layout {
    tree: TaffyTree<Rc<Node>>,
    root: NodeId,
}

impl Layout {
    fn new(node: &Rc<Node>, size: Size<Dimension>, min_height: f32) -> Self {
        let mut tree = TaffyTree::new();
        let root = branch(&mut tree, node, None);
        let style = Style {
            size,
            min_size: Size {
                width: auto(),
                height: length(min_height),
            },
            ..tree.style(root).unwrap().clone()
        };
        tree.set_style(root, style).unwrap();
        tree.compute_layout_with_measure(root, Size::MAX_CONTENT, |input, _, node, style| {
            let node = node.unwrap();
            taffy::compute_leaf_layout(input, style, |_, _| 0.0, |_, space| measure(node, space))
        })
        .unwrap();
        Self { tree, root }
    }

    fn height(&self) -> f64 {
        self.tree.layout(self.root).unwrap().size.height.into()
    }

    fn place(&self, id: NodeId, x: f64, y: f64) {
        let layout = self.tree.layout(id).unwrap();
        let node = self.tree.get_node_context(id).unwrap();
        let size = CGSize::new(layout.size.width.into(), layout.size.height.into());
        let center = CGPoint::new(
            x + layout.location.x as f64 + size.width / 2.0,
            y + layout.location.y as f64 + size.height / 2.0,
        );
        let overflow = layout.scrollable_overflow_rect;
        let shift = if node.is_scroller() {
            -overflow.left()
        } else {
            0.0
        };
        let set_frames = || {
            node.view.setBounds(CGRect::new(CGPoint::ZERO, size));
            node.view.setCenter(center);
            let Some(inner) = &*node.inner.borrow() else {
                return;
            };
            if let Some(scroll) = inner
                .downcast_ref::<UIScrollView>()
                .filter(|_| node.is_scroller())
            {
                let width = f64::from(overflow.right() + shift);
                let is_new = scroll.contentSize().width == 0.0;
                scroll.setFrame(CGRect::new(CGPoint::ZERO, size));
                scroll.setContentSize(CGSize::new(width, size.height));
                if is_new {
                    scroll.setContentOffset(CGPoint::new(shift.into(), 0.0));
                }
            } else {
                let size = layout.content_box_size();
                inner.setFrame(CGRect::new(
                    CGPoint::new(layout.padding.left.into(), layout.padding.top.into()),
                    CGSize::new(size.width.into(), size.height.into()),
                ));
            }
        };
        style::show(node, set_frames);
        node.describe();
        node.show_rows();
        self.place_children(id, shift.into(), 0.0);
    }

    fn place_children(&self, id: NodeId, x: f64, y: f64) {
        for child in self.tree.children(id).unwrap() {
            self.place(child, x, y);
        }
    }
}

fn branch(tree: &mut TaffyTree<Rc<Node>>, node: &Rc<Node>, parent: Option<&Node>) -> NodeId {
    let children = node.children.borrow();
    let children: Vec<_> = (children.iter())
        .filter(|child| child.kind != Kind::Action)
        .map(|child| branch(tree, child, Some(node)))
        .collect();
    let id = tree
        .new_with_children(rules(node, parent), &children)
        .unwrap();
    tree.set_node_context(id, Some(node.clone())).unwrap();
    id
}

fn rules(node: &Node, parent: Option<&Node>) -> Style {
    let style = node.style.get();
    let is_row = node.kind == Kind::Row;
    let in_row = parent.is_some_and(|parent| parent.kind == Kind::Row);
    let grow = style.grow || (node.kind == Kind::List && style.height.is_none());
    let natural = node.kind == Kind::Button
        && style.width.is_none()
        && !parent.is_some_and(|parent| matches!(parent.kind, Kind::Row | Kind::Grid));
    let aligned = parent.is_some_and(|parent| parent.style.get().align.is_some());
    let shrinks = in_row
        && !parent.is_some_and(Node::is_scroller)
        && (node.is_box()
            || matches!(
                node.kind,
                Kind::Text | Kind::Col | Kind::Row | Kind::Grid | Kind::Slider
            ));
    let under = parent.filter(|parent| {
        let children = parent.children.borrow();
        parent.kind == Kind::Layers && children.first().is_some_and(|first| first.id != node.id)
    });
    let icon = (node.kind == Kind::Icon).then_some(ICON_SIZE);
    let size = |value: Option<f32>| value.or(icon).map_or(auto(), length);
    let zero_if = |zero: bool| if zero { length(0.0) } else { auto() };
    let height = (style.height).or((node.kind == Kind::Native && !grow).then_some(NATIVE_HEIGHT));
    let padding = if node.is_button() {
        Edges::default()
    } else {
        node.padding()
    };
    let rtl = node.view.effectiveUserInterfaceLayoutDirection()
        == UIUserInterfaceLayoutDirection::RightToLeft;
    let sides = |edges: Edges| Rect {
        left: if rtl { edges.end } else { edges.start },
        right: if rtl { edges.start } else { edges.end },
        top: edges.top,
        bottom: edges.bottom,
    };
    let around = under.map_or(Rect::zero(), |under| sides(under.padding()));
    let (justify_self, align_self) = style.place.map(position).unzip();
    Style {
        display: match node.kind {
            Kind::Layers | Kind::Grid => Display::Grid,
            _ => Display::Flex,
        },
        grid_template_columns: match node.kind {
            Kind::Grid => evenly_sized_tracks(style.columns.unwrap_or(1) as u16),
            _ => vec![],
        },
        direction: if rtl {
            taffy::Direction::Rtl
        } else {
            taffy::Direction::Ltr
        },
        position: if under.is_some() {
            Position::Absolute
        } else {
            Position::Relative
        },
        inset: match style.place {
            None if under.is_some() => around.map(length),
            _ => Rect::auto(),
        },
        margin: match style.place {
            Some(_) => around.map(length),
            None => Rect::zero(),
        },
        flex_direction: match is_row {
            true => FlexDirection::Row,
            false => FlexDirection::Column,
        },
        gap: length(style.gap),
        padding: sides(padding).map(length),
        size: Size {
            width: size(style.width),
            height: size(height),
        },
        min_size: Size {
            width: zero_if(in_row && (grow || shrinks)),
            height: match node.kind {
                _ if node.is_box() => length(44.0),
                _ => zero_if(grow && !in_row),
            },
        },
        max_size: Size {
            width: style.max_width.map_or(auto(), length),
            height: auto(),
        },
        flex_grow: grow.into(),
        flex_shrink: (grow || shrinks).into(),
        flex_basis: if grow { zero() } else { auto() },
        align_items: match style.align {
            Some(align) => items(align),
            None if is_row => AlignItems::CENTER,
            None => AlignItems::STRETCH,
        },
        align_self: match under {
            Some(_) => align_self,
            None => (natural && !aligned).then_some(AlignSelf::FLEX_START),
        },
        justify_self: justify_self.filter(|_| under.is_some()),
        justify_content: match style.justify {
            _ if node.kind == Kind::Layers => JustifyContent::STRETCH,
            Some(Justify::Center) => JustifyContent::CENTER,
            Some(Justify::End) => JustifyContent::FLEX_END,
            Some(Justify::Between) => JustifyContent::SPACE_BETWEEN,
            Some(Justify::Start) | None => JustifyContent::FLEX_START,
        },
        ..Style::default()
    }
}

fn position(place: Place) -> (AlignSelf, AlignSelf) {
    use AlignSelf as At;
    match place {
        Place::TopStart => (At::START, At::START),
        Place::Top => (At::CENTER, At::START),
        Place::TopEnd => (At::END, At::START),
        Place::Start => (At::START, At::CENTER),
        Place::Center => (At::CENTER, At::CENTER),
        Place::End => (At::END, At::CENTER),
        Place::BottomStart => (At::START, At::END),
        Place::Bottom => (At::CENTER, At::END),
        Place::BottomEnd => (At::END, At::END),
    }
}

fn items(align: Align) -> AlignItems {
    match align {
        Align::Start => AlignItems::FLEX_START,
        Align::Center => AlignItems::CENTER,
        Align::End => AlignItems::FLEX_END,
        Align::Stretch => AlignItems::STRETCH,
    }
}

fn measure(node: &Node, space: Size<AvailableSpace>) -> Size<f32> {
    let width = match space.width {
        AvailableSpace::Definite(width) => width.floor(),
        AvailableSpace::MinContent => 0.0,
        AvailableSpace::MaxContent => f32::MAX,
    };
    let limit = CGSize::new(width.into(), f64::MAX);
    let size =
        (node.inner.borrow().as_ref()).map_or(CGSize::ZERO, |inner| inner.sizeThatFits(limit));
    Size {
        width: width.min(size.width.ceil() as f32),
        height: size.height.ceil() as f32,
    }
}

fn row_layout(row: &Rc<Node>, width: f64) -> Layout {
    let size = Size {
        width: length((width - 2.0 * ROW_X) as f32),
        height: auto(),
    };
    Layout::new(row, size, 0.0)
}

pub fn row_height(row: &Rc<Node>, width: f64) -> f64 {
    (row_layout(row, width).height() + 2.0 * ROW_Y).max(ROW_MIN)
}

pub fn place_row(row: &Rc<Node>, width: f64) {
    let layout = row_layout(row, width);
    let y = ROW_Y.max((ROW_MIN - layout.height()) / 2.0);
    style::animate_changes(row, || layout.place(layout.root, ROW_X, y));
}

type Shown = (
    CGSize,
    UIEdgeInsets,
    UIUserInterfaceStyle,
    Retained<NSString>,
    bool,
);

pub struct PageState {
    scroll: Retained<UIScrollView>,
    scrolls: Cell<bool>,
    shown: Cell<Option<Shown>>,
}

define_class!(
    #[unsafe(super(UIView))]
    #[name = "NatifPage"]
    #[ivars = PageState]
    pub struct Page;

    unsafe impl NSObjectProtocol for Page {}

    impl Page {
        #[unsafe(method(didMoveToWindow))]
        fn moved_to_window(&self) {
            self.setNeedsLayout();
        }

        #[unsafe(method(layoutSubviews))]
        fn layout_subviews(&self) {
            unsafe { msg_send![super(self), layoutSubviews] }
            let traits = self.traitCollection();
            let (dark, text_size) = unsafe {
                (traits.userInterfaceStyle(), traits.preferredContentSizeCategory())
            };
            let size = UIView::bounds(self).size;
            let shown = Some((size, self.safeAreaInsets(), dark, text_size, self.window().is_some()));
            if self.ivars().shown.replace(shown.clone()) != shown
                && let Some(node) = node(self.tag() as usize)
            {
                self.place(&node);
            }
        }
    }
);

impl Page {
    pub fn new() -> Retained<Self> {
        let scroll = UIScrollView::new(app().mtm);
        scroll.setAlwaysBounceVertical(true);
        scroll.setKeyboardDismissMode(UIScrollViewKeyboardDismissMode::Interactive);
        let insets = UIScrollViewContentInsetAdjustmentBehavior::Always;
        scroll.setContentInsetAdjustmentBehavior(insets);
        let this = Self::alloc(app().mtm).set_ivars(PageState {
            scroll,
            scrolls: Cell::new(true),
            shown: Cell::default(),
        });
        let page: Retained<Self> = unsafe { msg_send![super(this), init] };
        page.addSubview(&page.ivars().scroll);
        page
    }

    pub fn set_scrolls(&self, scrolls: bool) {
        self.ivars().scrolls.set(scrolls);
    }

    pub fn refresh(&self) {
        self.ivars().shown.take();
        self.setNeedsLayout();
    }

    fn place(&self, node: &Rc<Node>) {
        let (bounds, safe) = (UIView::bounds(self), self.safeAreaInsets());
        let width = bounds.size.width - safe.left - safe.right;
        let height = (bounds.size.height - safe.top - safe.bottom).max(0.0);
        let scroll = &*self.ivars().scroll;
        let scrolls = self.ivars().scrolls.get();
        let size = Size {
            width: length(width as f32),
            height: if scrolls {
                auto()
            } else {
                length(height as f32)
            },
        };
        let layout = Layout::new(node, size, height as f32);
        style::decorate(node, node.style.get());
        let parent: &UIView = if scrolls { scroll } else { self };
        for child in node.children.borrow().iter() {
            if child.kind != Kind::Action && child.view.superview().as_deref() != Some(parent) {
                parent.addSubview(&child.view);
            }
        }
        scroll.setFrame(bounds);
        if scrolls {
            scroll.setContentSize(CGSize::new(width, layout.height()));
            style::animate_changes(node, || layout.place_children(layout.root, 0.0, 0.0));
            set_main_scroll(node, scroll);
        } else {
            style::animate_changes(node, || {
                layout.place_children(layout.root, safe.left, safe.top);
                self.stretch_list(node);
            });
        }
    }

    fn stretch_list(&self, node: &Node) {
        let children = node.children.borrow();
        let content: Vec<_> = (children.iter())
            .filter(|child| child.kind != Kind::Action)
            .collect();
        let Some(index) = content.iter().position(|child| child.kind == Kind::List) else {
            return;
        };
        let list = content[index];
        let (bounds, frame) = (UIView::bounds(self).size, list.view.frame());
        let top = if index == 0 { 0.0 } else { frame.origin.y };
        let bottom = match index + 1 == content.len() {
            true => bounds.height,
            false => frame.origin.y + frame.size.height,
        };
        let size = CGSize::new(bounds.width, bottom - top);
        list.view
            .setFrame(CGRect::new(CGPoint::new(0.0, top), size));
        if let Some(inner) = &*list.inner.borrow()
            && let Some(table) = inner.downcast_ref::<UIScrollView>()
        {
            table.setFrame(CGRect::new(CGPoint::ZERO, size));
            set_main_scroll(node, table);
        }
    }
}

fn set_main_scroll(screen: &Node, scroll: &UIScrollView) {
    if let Some(controller) = &screen.controller {
        let edges = NSDirectionalRectEdge::Top | NSDirectionalRectEdge::Bottom;
        controller.setContentScrollView_forEdge(Some(scroll), edges);
    }
}
