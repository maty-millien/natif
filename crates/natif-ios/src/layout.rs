use std::cell::{Cell, OnceCell};
use std::rc::Rc;

use objc2::rc::Retained;
use objc2::runtime::{NSObjectProtocol, ProtocolObject};
use objc2::{DefinedClass, MainThreadOnly, define_class, msg_send, sel};
use objc2_core_foundation::{CGPoint, CGRect, CGSize};
use objc2_foundation::NSString;
use objc2_ui_kit::*;
use taffy::prelude::*;

use natif_core::{Align, Edges, Fit, Justify, Kind, Length, Place};

use crate::app::{app, later, node, with_node};
use crate::list::Table;
use crate::node::Node;
use crate::style;

pub const ROW_X: f64 = 16.0;
const ROW_Y: f64 = 12.0;
const ROW_MIN: f64 = 44.0;
const NATIVE_HEIGHT: f32 = 200.0;
const ICON_SIZE: f32 = 24.0;
const BOX_MIN: f32 = 44.0;
const GROW_SCALE: f32 = 1000.0;
const NOTE_GAP: f32 = 4.0;
const BAR: f64 = 70.0;

enum Item {
    View(Rc<Node>),
    Note(Rc<Node>),
}

struct Layout {
    tree: TaffyTree<Item>,
    root: NodeId,
}

impl Layout {
    fn new(node: &Rc<Node>, size: Size<Dimension>, min_height: f32) -> Self {
        let mut tree = TaffyTree::new();
        let root = branch(&mut tree, node, None);
        let own_min = node.style.get().min_height.unwrap_or(0.0);
        let style = Style {
            size,
            min_size: Size {
                width: auto(),
                height: length(min_height.max(own_min)),
            },
            ..tree.style(root).unwrap().clone()
        };
        tree.set_style(root, style).unwrap();
        Self::compute(tree, root)
    }

    fn pinned(screen: &Node, size: Size<Dimension>) -> Self {
        let mut tree = TaffyTree::new();
        let children = screen.children.borrow();
        let children: Vec<_> = (children.iter().filter(|child| child.is_pinned()))
            .map(|child| anchor(&mut tree, child, screen, Rect::zero()))
            .collect();
        let style = Style {
            size,
            ..Style::default()
        };
        let root = tree.new_with_children(style, &children).unwrap();
        Self::compute(tree, root)
    }

    fn compute(tree: TaffyTree<Item>, root: NodeId) -> Self {
        let mut layout = Self { tree, root };
        layout.measure();
        if layout.keep_ratios(root) {
            layout.measure();
        }
        layout
    }

    fn keep_ratios(&mut self, id: NodeId) -> bool {
        let (rules, size) = (
            self.tree.style(id).unwrap(),
            self.tree.layout(id).unwrap().size,
        );
        let height = (rules.aspect_ratio)
            .filter(|_| rules.size.height.is_auto())
            .map(|ratio| size.width / ratio)
            .filter(|height| (height - size.height).abs() > 1.0);
        if let Some(height) = height {
            let mut rules = rules.clone();
            rules.size.height = length(height);
            self.tree.set_style(id, rules).unwrap();
        }
        let children = self.tree.children(id).unwrap();
        (children.into_iter()).fold(height.is_some(), |changed, child| {
            self.keep_ratios(child) || changed
        })
    }

    fn measure(&mut self) {
        let root = self.root;
        self.tree
            .compute_layout_with_measure(root, Size::MAX_CONTENT, |input, _, item, style| {
                taffy::compute_leaf_layout(
                    input,
                    style,
                    |_, _| 0.0,
                    |known, space| match item.as_deref() {
                        Some(Item::View(node)) => measure(node, known, space),
                        Some(Item::Note(node)) => Size {
                            width: 0.0,
                            height: known
                                .width
                                .or(space.width.into_option())
                                .map_or(0.0, |width| node.note_height(width.into()).ceil() as f32),
                        },
                        None => Size::ZERO,
                    },
                )
            })
            .unwrap();
    }

    fn height(&self) -> f64 {
        self.tree.layout(self.root).unwrap().size.height.into()
    }

    fn size(&self) -> CGSize {
        let size = self.tree.layout(self.root).unwrap().size;
        CGSize::new(size.width.into(), size.height.into())
    }

    fn place(&self, id: NodeId, x: f64, y: f64) {
        let layout = self.tree.layout(id).unwrap();
        let (x, y) = (
            x + f64::from(layout.location.x),
            y + f64::from(layout.location.y),
        );
        let size = CGSize::new(layout.size.width.into(), layout.size.height.into());
        let node = match self.tree.get_node_context(id) {
            Some(Item::View(node)) => node,
            Some(Item::Note(node)) => {
                let origin = CGPoint::new(layout.location.x.into(), layout.location.y.into());
                return node.place_note(CGRect::new(origin, size));
            }
            None => return self.place_children(id, x, y),
        };
        let center = CGPoint::new(x + size.width / 2.0, y + size.height / 2.0);
        let overflow = layout.scrollable_overflow_rect;
        let shift = if node.is_scroller() {
            -overflow.left()
        } else {
            0.0
        };
        let set_frames = || {
            if fills_page(node) {
                return;
            }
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
            } else if let Some(table) = flowing(node) {
                let shown = table.frame();
                let size = CGSize::new(size.width, shown.size.height);
                table.setFrame(CGRect::new(shown.origin, size));
            } else {
                let size = layout.content_box_size();
                inner.setFrame(CGRect::new(
                    CGPoint::new(layout.padding.left.into(), layout.padding.top.into()),
                    CGSize::new(size.width.into(), size.height.into()),
                ));
                if node.kind == Kind::Radio {
                    node.place_options(size.width.into(), true);
                }
            }
        };
        style::show(node, set_frames);
        node.place_badge(size);
        node.describe();
        node.show_rows();
        stack(&node.holder(), node.children.borrow().iter());
        self.place_children(id, shift.into(), 0.0);
    }

    fn place_children(&self, id: NodeId, x: f64, y: f64) {
        for child in self.tree.children(id).unwrap() {
            self.place(child, x, y);
        }
    }
}

fn flowing(node: &Node) -> Option<Retained<Table>> {
    node.inner_as::<Table>().filter(|table| table.flows())
}

fn fills_page(node: &Node) -> bool {
    node.kind == Kind::List && node.is_on_page() && flowing(node).is_none()
}

fn has_list(node: &Node, kind: &impl Fn(&Table) -> bool) -> bool {
    node.inner_as::<Table>().is_some_and(|table| kind(&table))
        || (node.children.borrow().iter()).any(|child| has_list(child, kind))
}

fn each_table(node: &Node, action: &impl Fn(&Node, &Table)) {
    if let Some(table) = node.inner_as::<Table>() {
        action(node, &table);
    }
    for child in node.children.borrow().iter() {
        each_table(child, action);
    }
}

fn content(children: &[Rc<Node>]) -> impl Iterator<Item = &Rc<Node>> {
    (children.iter())
        .filter(|child| !matches!(child.kind, Kind::Action | Kind::Title) && !child.is_pinned())
}

fn stack<'a>(parent: &UIView, children: impl Iterator<Item = &'a Rc<Node>>) {
    let mut children: Vec<_> = children.collect();
    children.sort_by_key(|child| (child.is_pinned(), child.style.get().depth.unwrap_or(0)));
    let shown = (parent.subviews().into_iter()).map(|view| view.tag() as usize);
    if (shown.filter(|id| *id != 0)).eq(children.iter().map(|child| child.id)) {
        return;
    }
    for child in children {
        if child.view.superview().as_deref() == Some(parent) {
            parent.bringSubviewToFront(&child.view);
        } else {
            parent.addSubview(&child.view);
        }
    }
}

fn branch(tree: &mut TaffyTree<Item>, node: &Rc<Node>, parent: Option<&Node>) -> NodeId {
    if node.has_note() {
        return noted(tree, node, parent);
    }
    let children = node.children.borrow();
    let children: Vec<_> = content(&children)
        .enumerate()
        .map(|(index, child)| match node.kind {
            Kind::Layers if index > 0 => anchor(tree, child, node, sides(node, node.padding())),
            _ => branch(tree, child, Some(node)),
        })
        .collect();
    let id = tree
        .new_with_children(rules(node, parent), &children)
        .unwrap();
    tree.set_node_context(id, Some(Item::View(node.clone())))
        .unwrap();
    id
}

fn noted(tree: &mut TaffyTree<Item>, node: &Rc<Node>, parent: Option<&Node>) -> NodeId {
    let rules = rules(node, parent);
    let inner = Style {
        padding: rules.padding,
        size: Size {
            width: auto(),
            ..rules.size
        },
        min_size: Size {
            width: auto(),
            ..rules.min_size
        },
        max_size: Size {
            width: auto(),
            ..rules.max_size
        },
        flex_grow: 1.0,
        flex_shrink: 0.0,
        aspect_ratio: rules.aspect_ratio,
        ..Style::default()
    };
    let outer = Style {
        padding: Rect::zero(),
        aspect_ratio: None,
        gap: length(NOTE_GAP),
        size: Size {
            height: auto(),
            ..rules.size
        },
        min_size: Size {
            height: auto(),
            ..rules.min_size
        },
        max_size: Size {
            height: auto(),
            ..rules.max_size
        },
        ..rules
    };
    let inner = tree
        .new_leaf_with_context(inner, Item::View(node.clone()))
        .unwrap();
    let note = tree
        .new_leaf_with_context(Style::default(), Item::Note(node.clone()))
        .unwrap();
    tree.new_with_children(outer, &[inner, note]).unwrap()
}

fn anchor(tree: &mut TaffyTree<Item>, node: &Rc<Node>, parent: &Node, around: Rect<f32>) -> NodeId {
    let child = branch(tree, node, Some(parent));
    let style = node.style.get();
    let fills = [style.top, style.end, style.bottom, style.start] == [None; 4]
        && style.place.is_none()
        && !node.is_pinned();
    let inset = |edge: Option<f32>| edge.or(fills.then_some(0.0));
    let align = |from: Option<f32>, to: Option<f32>, place| match from.and(to) {
        Some(_) => AlignSelf::STRETCH,
        None => place,
    };
    let edges = match style::is_rtl(&node.view) {
        true => (style.end, style.start),
        false => (style.start, style.end),
    };
    let edges = Rect {
        left: inset(edges.0),
        right: inset(edges.1),
        top: inset(style.top),
        bottom: inset(style.bottom),
    };
    let (across, down) = style
        .place
        .map_or((AlignSelf::START, AlignSelf::START), position);
    let rules = Style {
        position: Position::Absolute,
        inset: edges.map(|edge| edge.map_or(auto(), length)),
        justify_self: Some(align(edges.left, edges.right, across)),
        align_self: Some(align(edges.top, edges.bottom, down)),
        ..tree.style(child).unwrap().clone()
    };
    tree.set_style(child, rules).unwrap();
    let area = Style {
        display: Display::Grid,
        direction: direction(node),
        position: Position::Absolute,
        inset: around.map(length),
        ..Style::default()
    };
    tree.new_with_children(area, &[child]).unwrap()
}

fn direction(node: &Node) -> taffy::Direction {
    match style::is_rtl(&node.view) {
        true => taffy::Direction::Rtl,
        false => taffy::Direction::Ltr,
    }
}

fn sides(node: &Node, edges: Edges) -> Rect<f32> {
    let rtl = style::is_rtl(&node.view);
    Rect {
        left: if rtl { edges.end } else { edges.start },
        right: if rtl { edges.start } else { edges.end },
        top: edges.top,
        bottom: edges.bottom,
    }
}

fn rules(node: &Node, parent: Option<&Node>) -> Style {
    let style = node.style.get();
    let is_row = node.kind == Kind::Row;
    let in_row = parent.is_some_and(|parent| parent.kind == Kind::Row);
    let wrapped = in_row && parent.is_some_and(|parent| parent.style.get().wrap);
    let flows = flowing(node).is_some();
    let holds_list = has_list(node, &|_| true);
    let fills = has_list(node, &|table| !table.flows());
    let share = (style.grow).or((fills || (in_row && holds_list)).then_some(1.0));
    let grow = share.is_some();
    let natural = (node.is_plain_button() || style.fit == Some(Fit::Natural))
        && style.width.is_none()
        && !parent.is_some_and(|parent| matches!(parent.kind, Kind::Row | Kind::Grid));
    let aligned = parent.is_some_and(|parent| parent.style.get().align.is_some());
    let percent = matches!(style.width, Some(Length::Percent(_)));
    let can_shrink = in_row
        && !parent.is_some_and(Node::is_scroller)
        && (node.is_box()
            || matches!(
                node.kind,
                Kind::Text
                    | Kind::Col
                    | Kind::Row
                    | Kind::Grid
                    | Kind::Slider
                    | Kind::Checkbox
                    | Kind::Radio
                    | Kind::Segments
                    | Kind::Progress
            ));
    let shrinks = wrapped || (can_shrink && !percent);
    let icon = (node.kind == Kind::Icon).then_some(ICON_SIZE);
    let size = |value: Option<f32>| value.map_or(auto(), length);
    let has_both = style.width.is_some() && style.height.is_some();
    let ratio = style.ratio.filter(|_| !has_both);
    let ratio_width = ratio
        .zip(style.height)
        .map(|(ratio, height)| ratio * height);
    let zero_if = |zero: bool| if zero { length(0.0) } else { auto() };
    let height = (style.height).or((node.kind == Kind::Native && !grow).then_some(NATIVE_HEIGHT));
    let padding = if node.is_button() {
        Edges::default()
    } else {
        node.padding()
    };
    Style {
        display: match node.kind {
            Kind::Layers | Kind::Grid => Display::Grid,
            _ => Display::Flex,
        },
        grid_template_columns: match node.kind {
            Kind::Grid => evenly_sized_tracks(style.columns.unwrap_or(1) as u16),
            _ => vec![],
        },
        direction: direction(node),
        position: Position::Relative,
        margin: match flows {
            true => Rect {
                left: length(-ROW_X as f32),
                right: length(-ROW_X as f32),
                ..Rect::zero()
            },
            false => Rect::zero(),
        },
        flex_direction: match is_row {
            true => FlexDirection::Row,
            false => FlexDirection::Column,
        },
        flex_wrap: match style.wrap {
            true => FlexWrap::Wrap,
            false => FlexWrap::NoWrap,
        },
        align_content: match style.wrap {
            true => AlignContent::FLEX_START,
            false => AlignContent::STRETCH,
        },
        gap: length(style.gap),
        padding: sides(node, padding).map(length),
        size: Size {
            width: match style.width {
                Some(Length::Points(points)) => length(points),
                Some(Length::Percent(share)) => taffy::prelude::percent(share / 100.0),
                None => size(ratio_width.or(icon.filter(|_| ratio.is_none()))),
            },
            height: size(height.or(icon.filter(|_| ratio.is_none()))),
        },
        aspect_ratio: ratio,
        min_size: Size {
            width: match style.min_width {
                Some(width) => length(width),
                None => zero_if(in_row && (grow || shrinks)),
            },
            height: match style.min_height {
                _ if node.is_box() => length(style.min_height.unwrap_or(0.0).max(BOX_MIN)),
                Some(height) => length(height),
                None => zero_if(grow && !in_row),
            },
        },
        max_size: Size {
            width: style.max_width.map_or(auto(), length),
            height: style.max_height.map_or(auto(), length),
        },
        flex_grow: share.unwrap_or(0.0) * GROW_SCALE,
        flex_shrink: (grow || shrinks).into(),
        flex_basis: if grow && !wrapped { zero() } else { auto() },
        align_items: match style.align {
            Some(align) => items(align),
            None if holds_list && (is_row || node.kind == Kind::Grid) => AlignItems::FLEX_START,
            None if is_row => AlignItems::CENTER,
            None => AlignItems::STRETCH,
        },
        align_self: match style.stretch || (in_row && fills) {
            true => Some(AlignSelf::STRETCH),
            false => (natural && !aligned).then_some(AlignSelf::FLEX_START),
        },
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

fn measure(node: &Node, known: Size<Option<f32>>, space: Size<AvailableSpace>) -> Size<f32> {
    let width = match space.width {
        AvailableSpace::Definite(width) => width.floor(),
        AvailableSpace::MinContent => 0.0,
        AvailableSpace::MaxContent => f32::MAX,
    };
    let limit = CGSize::new(width.into(), f64::MAX);
    let size = match flowing(node) {
        Some(table) => CGSize::new(0.0, table.contentSize().height),
        None if node.kind == Kind::List => CGSize::ZERO,
        None if node.kind == Kind::Radio => node.place_options(limit.width, false),
        None => {
            (node.inner.borrow().as_ref()).map_or(CGSize::ZERO, |inner| inner.sizeThatFits(limit))
        }
    };
    let size = Size {
        width: size.width.ceil() as f32,
        height: size.height.ceil() as f32,
    };
    if node.style.get().fit == Some(Fit::Inside) && size.width > 0.0 {
        let natural = known
            .height
            .map_or(size.width, |height| height * size.width / size.height);
        let width = known.width.unwrap_or(width.min(natural));
        return Size {
            width,
            height: width * size.height / size.width,
        };
    }
    Size {
        width: width.min(size.width),
        ..size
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

define_class!(
    #[unsafe(super(UIView))]
    #[name = "NatifTitle"]
    pub struct TitleView;

    unsafe impl NSObjectProtocol for TitleView {}

    impl TitleView {
        #[unsafe(method(sizeThatFits:))]
        fn fitting_size(&self, room: CGSize) -> CGSize {
            let size = self.layout(None).map_or(CGSize::ZERO, |layout| layout.size());
            match size.width > room.width {
                true => self.layout(Some(room.width)).map_or(size, |layout| layout.size()),
                false => size,
            }
        }

        #[unsafe(method(intrinsicContentSize))]
        fn natural_size(&self) -> CGSize {
            self.layout(None).map_or(CGSize::ZERO, |layout| layout.size())
        }

        #[unsafe(method(layoutSubviews))]
        fn layout_subviews(&self) {
            unsafe { msg_send![super(self), layoutSubviews] }
            let size = UIView::bounds(self).size;
            if let Some(layout) = self.layout(Some(size.width)) {
                let y = (size.height - layout.height()) / 2.0;
                layout.place_children(layout.root, 0.0, y);
            }
        }
    }
);

impl TitleView {
    pub fn new() -> Retained<Self> {
        let title: Retained<Self> = unsafe { msg_send![Self::alloc(app().mtm), init] };
        title.setTranslatesAutoresizingMaskIntoConstraints(false);
        title
    }

    fn layout(&self, width: Option<f64>) -> Option<Layout> {
        let size = Size {
            width: width.map_or(auto(), |width| length(width as f32)),
            height: auto(),
        };
        Some(Layout::new(&node(self.tag() as usize)?, size, 0.0))
    }
}

type Shown = (
    CGSize,
    UIEdgeInsets,
    UIUserInterfaceStyle,
    Retained<NSString>,
    bool,
);

define_class!(
    #[unsafe(super(UIScrollView))]
    #[name = "NatifScroll"]
    struct PageScroll;

    unsafe impl NSObjectProtocol for PageScroll {}

    impl PageScroll {
        #[unsafe(method(layoutSubviews))]
        fn layout_subviews(&self) {
            unsafe { msg_send![super(self), layoutSubviews] }
            if let Some(node) = self.superview().and_then(|page| node(page.tag() as usize)) {
                each_table(&node, &|list, table| {
                    if table.flows() {
                        let visible =
                            list.view.convertRect_fromView(UIView::bounds(self), Some(self));
                        table.show_part(visible, self.adjustedContentInset().top);
                    }
                });
            }
        }
    }
);

pub struct PageState {
    scroll: Retained<PageScroll>,
    scrolls: Cell<bool>,
    refresh: OnceCell<Retained<UIRefreshControl>>,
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
        let scroll: Retained<PageScroll> = unsafe { msg_send![PageScroll::alloc(app().mtm), init] };
        scroll.setAlwaysBounceVertical(true);
        scroll.setKeyboardDismissMode(UIScrollViewKeyboardDismissMode::Interactive);
        let insets = UIScrollViewContentInsetAdjustmentBehavior::Always;
        scroll.setContentInsetAdjustmentBehavior(insets);
        unsafe { scroll.setDelegate(Some(ProtocolObject::from_ref(&*app().events))) };
        let this = Self::alloc(app().mtm).set_ivars(PageState {
            scroll,
            scrolls: Cell::new(true),
            refresh: OnceCell::new(),
            shown: Cell::default(),
        });
        let page: Retained<Self> = unsafe { msg_send![super(this), init] };
        page.addSubview(&page.ivars().scroll);
        page
    }

    pub fn set_scrolls(&self, scrolls: bool) {
        self.ivars().scrolls.set(scrolls);
    }

    pub fn main_scroll(&self, node: &Node) -> Retained<UIScrollView> {
        let children = node.children.borrow();
        let list = children.iter().find(|child| fills_page(child));
        let table = list.and_then(|list| list.inner_as::<Table>());
        table.map_or_else(
            || self.ivars().scroll.clone().into_super(),
            |table| table.into_super().into_super(),
        )
    }

    pub fn natural_height(&self) -> f64 {
        let Some(node) = node(self.tag() as usize) else {
            return 0.0;
        };
        let (width, safe) = (UIView::bounds(self).size.width, self.safeAreaInsets());
        let window = app().window();
        let room = match width > 0.0 {
            true => width - safe.left - safe.right,
            false => window.map_or(0.0, |window| UIView::bounds(&window).size.width),
        };
        let size = Size {
            width: length(room as f32),
            height: auto(),
        };
        let lists = Cell::new(0.0);
        each_table(&node, &|_, table| {
            if !table.flows() {
                lists.set(lists.get() + table.contentSize().height);
            }
        });
        let bar = if safe.top > 0.0 { safe.top } else { BAR };
        bar + Layout::new(&node, size, 0.0).height() + lists.get()
    }

    pub fn refresh(&self) {
        self.ivars().shown.take();
        self.setNeedsLayout();
    }

    pub fn set_refreshable(&self) {
        self.ivars().refresh.get_or_init(|| {
            let control = UIRefreshControl::new(app().mtm);
            control.setTag(self.tag());
            unsafe {
                control.addTarget_action_forControlEvents(
                    Some(&app().events),
                    sel!(pulled:),
                    UIControlEvents::ValueChanged,
                )
            };
            control
        });
    }

    pub fn set_refreshing(&self, refreshing: bool) {
        if let Some(control) = self.ivars().refresh.get()
            && control.isRefreshing() != refreshing
        {
            match refreshing {
                true => control.beginRefreshing(),
                false => control.endRefreshing(),
            }
        }
    }

    fn set_main_scroll(&self, screen: &Node, scroll: &UIScrollView) {
        if let Some(controller) = &screen.controller {
            let edges = NSDirectionalRectEdge::Top | NSDirectionalRectEdge::Bottom;
            controller.setContentScrollView_forEdge(Some(scroll), edges);
        }
        if let Some(control) = self.ivars().refresh.get()
            && scroll.refreshControl().as_ref() != Some(control)
        {
            self.ivars().scroll.setRefreshControl(None);
            scroll.setRefreshControl(Some(control));
        }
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
        each_table(node, &|_, table| {
            table.set_flows(scrolls);
            if scrolls {
                table.show_rows();
            }
        });
        let layout = Layout::new(node, size, height as f32);
        style::decorate(node, node.style.get());
        let children = node.children.borrow();
        let pinned = children.iter().filter(|child| child.is_pinned());
        if scrolls {
            stack(scroll, content(&children));
            stack(self, pinned.clone());
        } else {
            stack(self, content(&children).chain(pinned.clone()));
        }
        let pinned = (pinned.count() > 0).then(|| {
            let size = Size {
                width: length(width as f32),
                height: length(height as f32),
            };
            Layout::pinned(node, size)
        });
        let place_pinned = || {
            if let Some(pinned) = &pinned {
                pinned.place_children(pinned.root, safe.left, safe.top);
            }
        };
        scroll.setFrame(bounds);
        if scrolls {
            scroll.setContentSize(CGSize::new(width, layout.height()));
            style::animate_changes(node, || {
                layout.place_children(layout.root, 0.0, 0.0);
                place_pinned();
            });
            scroll.setNeedsLayout();
            self.set_main_scroll(node, scroll);
        } else {
            style::animate_changes(node, || {
                layout.place_children(layout.root, safe.left, safe.top);
                self.stretch_list(node, &layout, safe.top);
                place_pinned();
            });
        }
        app().content_changed(self);
        if !app().aims.borrow().is_empty() {
            app().scroll_early(node);
            later(|| app().scroll_waiting());
        }
        if node.view.window().is_some() {
            let id = node.id;
            later(move || with_node(id, |node| node.was_shown.set(true)));
        }
    }

    fn stretch_list(&self, node: &Node, layout: &Layout, safe_top: f64) {
        let children = node.children.borrow();
        let content: Vec<_> = content(&children).collect();
        let Some(index) = content.iter().position(|child| fills_page(child)) else {
            return;
        };
        let list = content[index];
        let bounds = UIView::bounds(self).size;
        let id = layout.tree.child_at_index(layout.root, index).unwrap();
        let place = layout.tree.layout(id).unwrap();
        let start = safe_top + f64::from(place.location.y);
        let top = if index == 0 { 0.0 } else { start };
        let bottom = match index + 1 == content.len() {
            true => bounds.height,
            false => start + f64::from(place.size.height),
        };
        let size = CGSize::new(bounds.width, bottom - top);
        list.view
            .setFrame(CGRect::new(CGPoint::new(0.0, top), size));
        if let Some(table) = list.inner_as::<UIScrollView>() {
            table.setFrame(CGRect::new(CGPoint::ZERO, size));
            self.set_main_scroll(node, &table);
        }
    }
}
