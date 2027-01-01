use std::ptr::NonNull;

use block2::{RcBlock, StackBlock};
use objc2::rc::Retained;
use objc2::runtime::{AnyClass, AnyObject};
use objc2::{AnyThread, ClassType, Message, define_class, msg_send};
use objc2_core_foundation::{CGAffineTransform, CGPoint, CGRect, CGSize};
use objc2_foundation::{NSArray, NSDictionary, NSMutableDictionary, NSNumber, NSString, ns_string};
use objc2_quartz_core::{CACornerMask, CAGradientLayer};
use objc2_ui_kit::*;

use natif_core::{
    Align, Direction, Edges, Fit, Font, Gradient, Icon, Kind, Line, MomentKind, Rgb, SHIPPED,
    Shadow, Style, Weight,
};

use crate::app::{app, later, theme, with_node};
use crate::log;
use crate::node::Node;
use crate::rich::{self, RichText};
use crate::shape::{self, Corners, Shapes};

const SMALL_ICON: f64 = 24.0;
const ENTER_TIME: u32 = 250;

pub fn color(rgb: Rgb) -> Retained<UIColor> {
    let provider = RcBlock::new(move |traits: NonNull<UITraitCollection>| {
        let dark = unsafe { traits.as_ref().userInterfaceStyle() } == UIUserInterfaceStyle::Dark;
        let alpha = f64::from(rgb.alpha) / 255.0;
        let hex = if dark { rgb.dark } else { rgb.light };
        let channel = |shift: u32| f64::from((hex >> shift) & 0xFF) / 255.0;
        let color =
            UIColor::colorWithRed_green_blue_alpha(channel(16), channel(8), channel(0), alpha);
        NonNull::new(Retained::autorelease_ptr(color)).unwrap()
    });
    unsafe { UIColor::colorWithDynamicProvider(&provider) }
}

pub fn font(style: Style) -> Retained<UIFont> {
    unsafe {
        let (size, text_style) = match style.font.unwrap_or(Font::Body) {
            Font::Small => (13.0, UIFontTextStyleFootnote),
            Font::Body => (17.0, UIFontTextStyleBody),
            Font::Large => (20.0, UIFontTextStyleTitle3),
            Font::Title => (28.0, UIFontTextStyleTitle1),
            Font::Display => (34.0, UIFontTextStyleLargeTitle),
        };
        let weight = match style.weight.unwrap_or(Weight::Regular) {
            Weight::Regular => UIFontWeightRegular,
            Weight::Medium => UIFontWeightMedium,
            Weight::Semibold => UIFontWeightSemibold,
            Weight::Bold => UIFontWeightBold,
        };
        let size = style.text_size.map_or(size, f64::from);
        let family = style.family.or(theme().family).and_then(|family| {
            let name = NSString::from_str(family);
            if UIFont::fontNamesForFamilyName(&name).is_empty() {
                log(&format!("assets/fonts/ has no family named {family}"));
                return None;
            }
            let traits = NSDictionary::from_slices(
                &[UIFontWeightTrait],
                &[&*NSNumber::new_f64(weight) as &AnyObject],
            );
            let attributes = NSDictionary::from_slices(
                &[
                    UIFontDescriptorFamilyAttribute,
                    UIFontDescriptorTraitsAttribute,
                ],
                &[&*name as &AnyObject, &*traits],
            );
            let descriptor = UIFontDescriptor::fontDescriptorWithFontAttributes(&attributes);
            Some(UIFont::fontWithDescriptor_size(&descriptor, size))
        });
        let font = family.unwrap_or_else(|| UIFont::systemFontOfSize_weight(size, weight));
        let font = if style.italic { italic(&font) } else { font };
        UIFontMetrics::metricsForTextStyle(text_style).scaledFontForFont(&font)
    }
}

fn italic(font: &UIFont) -> Retained<UIFont> {
    let descriptor = unsafe { font.fontDescriptor() };
    let traits =
        unsafe { descriptor.symbolicTraits() } | UIFontDescriptorSymbolicTraits::TraitItalic;
    let slanted = || {
        descriptor.fontDescriptorWithMatrix(CGAffineTransform {
            a: 1.0,
            b: 0.0,
            c: 0.2,
            d: 1.0,
            tx: 0.0,
            ty: 0.0,
        })
    };
    let descriptor = (descriptor.fontDescriptorWithSymbolicTraits(traits)).unwrap_or_else(slanted);
    unsafe { UIFont::fontWithDescriptor_size(&descriptor, font.pointSize()) }
}

pub fn bar_font(
    text_size: f32,
    weight: Weight,
) -> Option<Retained<NSDictionary<NSString, AnyObject>>> {
    theme().family?;
    let style = Style {
        text_size: Some(text_size),
        weight: Some(weight),
        ..Style::default()
    };
    Some(rich::attributes(style, None))
}

pub fn apply_to_bar(bar: &UINavigationBar) {
    let title = |size, weight| {
        let attributes = NSMutableDictionary::new();
        if let Some(font) = bar_font(size, weight) {
            attributes.addEntriesFromDictionary(&font);
        }
        let color = color(theme().foreground);
        attributes.insert(
            unsafe { NSForegroundColorAttributeName },
            &*color as &AnyObject,
        );
        attributes
    };
    unsafe {
        bar.setTitleTextAttributes(Some(&title(17.0, Weight::Semibold)));
        bar.setLargeTitleTextAttributes(Some(&title(34.0, Weight::Bold)));
    }
}

fn animate(milliseconds: u32, change: impl Fn()) {
    UIView::animateWithSpringDuration_bounce_initialSpringVelocity_delay_options_animations_completion(
        f64::from(milliseconds) / 1000.0,
        0.0,
        0.0,
        0.0,
        UIViewAnimationOptions::AllowUserInteraction | UIViewAnimationOptions::BeginFromCurrentState,
        &RcBlock::new(change),
        None,
        app().mtm,
    );
}

pub fn animate_changes(root: &Node, change: impl Fn()) {
    match pending(root) {
        Some(milliseconds) if !UIAccessibilityIsReduceMotionEnabled() => {
            animate(milliseconds, change)
        }
        _ => change(),
    }
}

fn pending(node: &Node) -> Option<u32> {
    let changed = node.placed.get() && node.from.get().is_some();
    let own = node.style.get().animate.filter(|_| changed);
    let children = node.children.borrow();
    children
        .iter()
        .map(|child| pending(child))
        .max()
        .flatten()
        .max(own)
}

pub fn show(node: &Node, set_frames: impl Fn()) {
    let style = node.style.get();
    let from = node.from.get();
    let look = |style| {
        if from.is_some() {
            apply(node, style);
        }
        decorate(node, style);
    };
    let reduced = UIAccessibilityIsReduceMotionEnabled();
    let can_animate = UIView::areAnimationsEnabled(app().mtm);
    if from.is_some() && !can_animate {
        let id = node.id;
        later(move || with_node(id, |node| node.refresh()));
    }
    let visible = can_animate && node.view.window().is_some();
    if visible {
        node.from.take();
    }
    if node.placed.replace(visible) && !reduced {
        set_frames();
        return look(style);
    }
    let start = from.map_or(style, |from| match reduced {
        true => Style {
            opacity: from.opacity,
            ..style
        },
        false => from,
    });
    let place = StackBlock::new(|| {
        set_frames();
        look(start);
    });
    UIView::performWithoutAnimation(&place, app().mtm);
    if visible && from.is_some() {
        animate(style.animate.unwrap_or(ENTER_TIME), || look(style));
    }
}

fn background(node: &Node, style: &Style) -> Option<Rgb> {
    let theme = theme();
    let fills = matches!(style.fit, None | Some(Fit::Fill));
    let default = match node.kind {
        Kind::Screen => Some(theme.background),
        Kind::Field | Kind::Select | Kind::Date => Some(theme.surface),
        Kind::Image if fills && !node.value.borrow().starts_with(SHIPPED) => Some(theme.surface),
        _ => None,
    };
    (style.background.or(default)).filter(|_| !node.is_plain_button())
}

pub fn apply(node: &Node, style: Style) {
    let theme = theme();
    let foreground = color(style.color.unwrap_or(match node.kind {
        Kind::Native | Kind::Slider | Kind::Progress => theme.accent,
        _ => theme.foreground,
    }));
    if !node.is_plain_button() {
        let background = background(node, &style);
        node.view
            .setBackgroundColor(background.map(color).as_deref());
    }
    let inner = node.inner.borrow();
    let Some(inner) = &*inner else {
        return;
    };
    if let Some(text) = inner.downcast_ref::<RichText>() {
        return text.show(&node.spans.borrow(), style);
    }
    if node.kind == Kind::Image {
        inner.setContentMode(match style.fit {
            None | Some(Fit::Fill) => UIViewContentMode::ScaleAspectFill,
            Some(Fit::Inside) => UIViewContentMode::ScaleAspectFit,
            Some(Fit::Natural) => UIViewContentMode::Center,
        });
    }
    if matches!(node.kind, Kind::Text | Kind::Field) {
        let font = font(style);
        let _: () = unsafe { msg_send![inner, setFont: &*font] };
        let _: () = unsafe { msg_send![inner, setTextColor: &*foreground] };
        let _: () = unsafe { msg_send![inner, setAdjustsFontForContentSizeCategory: true] };
        if node.kind == Kind::Field {
            let side = match is_rtl() {
                true => NSTextAlignment::Right,
                false => NSTextAlignment::Natural,
            };
            let _: () = unsafe { msg_send![inner, setTextAlignment: side] };
        }
        if let Some(label) = inner.downcast_ref::<UILabel>() {
            label.setNumberOfLines(style.max_lines.unwrap_or(0) as isize);
            let title = node.title.borrow();
            if rich::is_fancy(&style) {
                let attributes = rich::attributes(style, Some(&foreground));
                label.setAttributedText(Some(&rich::attributed(&title, style, &attributes)));
            } else {
                label.setText(Some(&NSString::from_str(&title)));
            }
            label.setLineBreakMode(NSLineBreakMode::ByTruncatingTail);
            label.setTextAlignment(alignment(style.text_align));
        } else if let Some(field) = inner.downcast_ref::<UITextField>()
            && style.letter_spacing.is_some()
        {
            let attributes = rich::attributes(style, Some(&foreground));
            unsafe { field.setDefaultTextAttributes(&attributes) };
        }
    } else if let Some(button) = inner.downcast_ref::<UIButton>()
        && node.is_button()
    {
        apply_button(node, button, style);
    } else if matches!(node.kind, Kind::Checkbox | Kind::Radio) {
        node.show_marks(style);
    } else {
        unsafe { inner.setTintColor(Some(&foreground)) };
    }
}

fn apply_button(node: &Node, button: &UIButton, style: Style) {
    let (theme, is_box) = (theme(), node.is_box());
    let plain =
        is_box || style.gradient.is_some() || (style.background.is_none() && style.color.is_some());
    let configuration = match plain {
        true => UIButtonConfiguration::plainButtonConfiguration(app().mtm),
        false => UIButtonConfiguration::filledButtonConfiguration(app().mtm),
    };
    let text = style.color.unwrap_or(match style.background {
        _ if is_box && node.empty.get() => theme.muted,
        None if !is_box => theme.on_accent,
        _ => theme.foreground,
    });
    configuration.setBaseForegroundColor(Some(&color(text)));
    if !plain {
        let background = style.background.unwrap_or(theme.accent);
        configuration.setBaseBackgroundColor(Some(&color(background)));
        if style.disabled {
            let view = configuration.background();
            view.setBackgroundColor(Some(&color(background)));
        }
    }
    configuration.setImagePadding(8.0);
    let padding = node.padding();
    if padding != Edges::default() {
        configuration.setContentInsets(NSDirectionalEdgeInsets {
            top: padding.top.into(),
            leading: padding.start.into(),
            bottom: padding.bottom.into(),
            trailing: padding.end.into(),
        });
    }
    let radius = Corners::new(node, &style, CGSize::new(f64::MAX, f64::MAX)).same();
    if radius != Some(0.0) && !is_box {
        configuration.setCornerStyle(UIButtonConfigurationCornerStyle::Fixed);
        configuration
            .background()
            .setCornerRadius(radius.unwrap_or_default());
    }
    if let Some(old) = button.configuration() {
        let image = old.image().map(|image| match style.disabled {
            true => image.imageWithTintColor_renderingMode(
                &color(text),
                UIImageRenderingMode::AlwaysOriginal,
            ),
            false => image.imageWithRenderingMode(UIImageRenderingMode::AlwaysTemplate),
        });
        configuration.setImage(image.as_deref());
    }
    let title = node.title.borrow();
    if !title.is_empty() {
        configuration.setTitle(Some(&NSString::from_str(&title)));
        if style.font.is_some()
            || style.weight.is_some()
            || style.text_size.is_some()
            || style.family.or(theme.family).is_some()
            || style.italic
            || style.disabled
            || rich::is_fancy(&style)
        {
            let own = style.disabled.then(|| color(text));
            let attributes = rich::attributes(style, own.as_deref());
            let title = rich::attributed(&title, style, &attributes);
            configuration.setAttributedTitle(Some(&title));
        }
    }
    if is_box {
        let is_time = node.moment.borrow().kind == MomentKind::Time;
        let image = match node.kind {
            Kind::Date if is_time => UIImage::systemImageNamed(ns_string!("clock")).unwrap(),
            Kind::Date => symbol(Icon::Calendar),
            _ => symbol(Icon::Down),
        };
        configuration.setImage(Some(&image));
        configuration.setImagePlacement(NSDirectionalRectEdge::Trailing);
    }
    button.setConfiguration(Some(&configuration));
}

pub fn alignment(align: Option<Align>) -> NSTextAlignment {
    match align {
        Some(Align::Center) => NSTextAlignment::Center,
        _ if is_rtl() != (align == Some(Align::End)) => NSTextAlignment::Right,
        _ => NSTextAlignment::Left,
    }
}

pub fn is_rtl() -> bool {
    app().is_rtl.get()
}

define_class!(
    #[unsafe(super(UIView))]
    #[name = "NatifGradient"]
    pub struct GradientView;

    impl GradientView {
        #[unsafe(method(layerClass))]
        fn layer_class() -> &'static AnyClass {
            CAGradientLayer::class()
        }
    }
);

pub fn decorate(node: &Node, style: Style) {
    let layer = node.view.layer();
    let rtl = is_rtl();
    let resolve = |rgb| {
        let color = color(rgb).resolvedColorWithTraitCollection(&node.view.traitCollection());
        unsafe { color.CGColor() }
    };
    let is_box = node.is_box();
    let size = UIView::bounds(&node.view).size;
    let corners = Corners::new(node, &style, size);
    let (radius, places) = corners.even().unwrap_or((0.0, CACornerMask::empty()));
    layer.setCornerRadius(radius);
    layer.setMaskedCorners(places);
    if let Some(inner) = &*node.inner.borrow() {
        if !node.is_plain_button() {
            if shape::is_cut(node, &style) {
                corners.cut(inner);
            }
        } else if corners.same().is_none() {
            corners.mask(inner);
        } else {
            unsafe { inner.layer().setMask(None) };
        }
    } else if style.clip {
        let holder = node.holder();
        holder.setFrame(CGRect::new(CGPoint::ZERO, size));
        corners.cut(&holder);
    }
    let thin = Edges {
        top: 1.0,
        end: 1.0,
        bottom: 1.0,
        start: 1.0,
    };
    let default = Line {
        widths: thin,
        color: theme().border,
    };
    let mut border = style.border.or(is_box.then_some(default));
    if let Some(border) = border.as_mut().filter(|_| node.has_error()) {
        border.color = theme().danger;
        if border.widths == Edges::default() {
            border.widths = thin;
        }
    }
    let color = border.map(|border| resolve(border.color));
    let widths = border.map_or(Edges::default(), |border| border.widths);
    let is_even = corners.even().is_some();
    let is_full = is_even && [widths.end, widths.bottom, widths.start] == [widths.top; 3];
    layer.setBorderWidth(if is_full { widths.top.into() } else { 0.0 });
    layer.setBorderColor(color.as_deref());
    if !is_full || node.shapes.get().is_some() {
        let fill = (background(node, &style).filter(|_| !is_even)).map(resolve);
        if !is_even {
            node.view.setBackgroundColor(None);
        }
        let line =
            (color.as_deref().filter(|_| !is_full)).map(|color| (shape::turned(widths), color));
        let shapes = node.shapes.get_or_init(|| Shapes::new(node));
        shapes.show(size, &corners, fill.as_deref(), line);
    }
    let (offset, blur, opacity) = match style.shadow {
        None => (0.0, 0.0, 0.0),
        Some(Shadow::Sm) => (1.0, 2.0, 0.08),
        Some(Shadow::Md) => (4.0, 6.0, 0.12),
        Some(Shadow::Lg) => (10.0, 14.0, 0.16),
    };
    layer.setShadowOffset(CGSize::new(0.0, offset));
    layer.setShadowRadius(blur);
    layer.setShadowOpacity(opacity);

    let inner = node.inner_as::<UIControl>();
    let faded = node.kind == Kind::Field
        && !style.disabled
        && inner.is_some_and(|inner| !inner.isEnabled());
    let opacity = f64::from(style.opacity.unwrap_or(1.0));
    node.view
        .setAlpha(if faded { opacity / 2.0 } else { opacity });
    let scale = f64::from(style.scale.unwrap_or(1.0));
    let (sin, cos) = f64::from(style.rotate.unwrap_or(0.0))
        .to_radians()
        .sin_cos();
    let (x, y) = style.offset.unwrap_or_default();
    node.view.setTransform(CGAffineTransform {
        a: scale * cos,
        b: scale * sin,
        c: -scale * sin,
        d: scale * cos,
        tx: f64::from(if rtl { -x } else { x }),
        ty: y.into(),
    });

    if style.gradient.is_none() && node.gradient.get().is_none() {
        return;
    }
    let view = node.gradient.get_or_init(|| {
        let view: Retained<GradientView> = unsafe { msg_send![GradientView::class(), new] };
        view.setUserInteractionEnabled(false);
        node.view.insertSubview_atIndex(&view, 0);
        view
    });
    view.setFrame(UIView::bounds(&node.view));
    view.setAlpha(if style.gradient.is_some() { 1.0 } else { 0.0 });
    if let Some(Gradient {
        from,
        to,
        direction,
    }) = style.gradient
    {
        let layer = view.layer().downcast::<CAGradientLayer>().unwrap();
        let (start, end) = if rtl { (1.0, 0.0) } else { (0.0, 1.0) };
        let (start, end) = match direction {
            Direction::Down => ((0.5, 0.0), (0.5, 1.0)),
            Direction::End => ((start, 0.5), (end, 0.5)),
            Direction::DownEnd => ((start, 0.0), (end, 1.0)),
        };
        let colors = [resolve(from), resolve(to)];
        let colors: Vec<&AnyObject> = colors.iter().map(|color| (**color).as_ref()).collect();
        let colors = NSArray::from_slice(&colors);
        unsafe { layer.setColors(Some(&colors)) };
        layer.setStartPoint(CGPoint::new(start.0, start.1));
        layer.setEndPoint(CGPoint::new(end.0, end.1));
        corners.cut(view);
    }
}

pub fn redraw(image: &UIImage, size: CGSize, scale: f64) -> Retained<UIImage> {
    let format = UIGraphicsImageRendererFormat::preferredFormat();
    format.setScale(scale);
    let renderer = UIGraphicsImageRenderer::initWithSize_format(
        UIGraphicsImageRenderer::alloc(),
        size,
        &format,
    );
    let image = image.retain();
    let draw = RcBlock::new(move |_| image.drawInRect(CGRect::new(CGPoint::ZERO, size)));
    unsafe { renderer.imageWithActions(RcBlock::as_ptr(&draw)) }
}

pub fn small_symbol(icon: Icon) -> Retained<UIImage> {
    let image = symbol(icon);
    let Icon::Custom(_) = icon else {
        return image;
    };
    let scale = unsafe { UITraitCollection::currentTraitCollection().displayScale() };
    redraw(&image, CGSize::new(SMALL_ICON, SMALL_ICON), scale)
        .imageWithRenderingMode(UIImageRenderingMode::AlwaysTemplate)
}

pub fn symbol(icon: Icon) -> Retained<UIImage> {
    let name = match icon {
        Icon::Add => "plus",
        Icon::Back => "chevron.backward",
        Icon::Bell => "bell",
        Icon::Book => "book",
        Icon::Calendar => "calendar",
        Icon::Camera => "camera",
        Icon::Cart => "cart",
        Icon::Check => "checkmark",
        Icon::Close => "xmark",
        Icon::Delete => "trash",
        Icon::Down => "chevron.down",
        Icon::Edit => "pencil",
        Icon::Heart => "heart",
        Icon::HeartFilled => "heart.fill",
        Icon::Home => "house",
        Icon::Info => "info.circle",
        Icon::List => "list.bullet",
        Icon::Lock => "lock",
        Icon::Mail => "envelope",
        Icon::More => "ellipsis",
        Icon::Next => "chevron.forward",
        Icon::Person => "person",
        Icon::Phone => "phone",
        Icon::Pin => "mappin",
        Icon::Refresh => "arrow.clockwise",
        Icon::Search => "magnifyingglass",
        Icon::Send => "paperplane",
        Icon::Settings => "gearshape",
        Icon::Share => "square.and.arrow.up",
        Icon::Star => "star",
        Icon::StarFilled => "star.fill",
        Icon::Up => "chevron.up",
        Icon::Warning => "exclamationmark.triangle",
        Icon::Custom(name) => {
            if let Some(image) = UIImage::imageNamed(&NSString::from_str(name)) {
                return image;
            }
            log(&format!("assets/icons/ has no {name}.svg"));
            "questionmark"
        }
    };
    UIImage::systemImageNamed(&NSString::from_str(name)).unwrap()
}
