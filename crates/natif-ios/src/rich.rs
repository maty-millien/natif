use std::cell::RefCell;
use std::ptr::{NonNull, null_mut};
use std::rc::Rc;

use block2::RcBlock;
use objc2::rc::Retained;
use objc2::runtime::{AnyObject, Bool, NSObjectProtocol};
use objc2::{AnyThread, DefinedClass, MainThreadOnly, Message, define_class, msg_send, sel};
use objc2_core_foundation::{CGPoint, CGRect, CGSize};
use objc2_foundation::{
    NSArray, NSAttributedString, NSDictionary, NSMutableAttributedString, NSNotFound, NSNumber,
    NSRange, NSString,
};
use objc2_ui_kit::*;

use natif_core::{Icon, Span, Style};

use crate::app::{app, theme};
use crate::style;

const TOUCH_MARGIN: f64 = 4.0;

#[derive(Default)]
pub struct State {
    links: RefCell<Vec<(usize, NSRange)>>,
    described: RefCell<Option<(CGSize, String)>>,
}

define_class!(
    #[unsafe(super(UITextView))]
    #[name = "NatifRichText"]
    #[ivars = State]
    pub struct RichText;

    unsafe impl NSObjectProtocol for RichText {}

    impl RichText {
        #[unsafe(method(pointInside:withEvent:))]
        fn point_inside(&self, point: CGPoint, event: Option<&UIEvent>) -> bool {
            let is_inside: bool =
                unsafe { msg_send![super(self), pointInside: point, withEvent: event] };
            self.link_at(point).is_some() || (self.isSelectable() && is_inside)
        }

        #[unsafe(method(touched:))]
        fn touched(&self, gesture: &UITapGestureRecognizer) {
            if let Some(index) = self.link_at(gesture.locationInView(Some(self))) {
                natif_core::chosen(self.tag() as usize, index);
            }
        }
    }
);

impl RichText {
    pub fn new() -> Retained<Self> {
        let this = Self::alloc(app().mtm).set_ivars(State::default());
        let text: Retained<Self> = unsafe { msg_send![super(this), init] };
        text.setEditable(false);
        text.setSelectable(false);
        text.setScrollEnabled(false);
        text.setBackgroundColor(None);
        text.setTextContainerInset(UIEdgeInsets {
            top: 0.0,
            left: 0.0,
            bottom: 0.0,
            right: 0.0,
        });
        text.textContainer().setLineFragmentPadding(0.0);
        let _: Retained<NSLayoutManager> = text.layoutManager();
        let gesture = unsafe {
            UITapGestureRecognizer::initWithTarget_action(
                UITapGestureRecognizer::alloc(app().mtm),
                Some(&text),
                Some(sel!(touched:)),
            )
        };
        text.addGestureRecognizer(&gesture);
        text
    }

    pub fn has_links(&self) -> bool {
        !self.ivars().links.borrow().is_empty()
    }

    pub fn show(&self, spans: &[Span], base: Style) {
        let whole = NSMutableAttributedString::new();
        let mut links = vec![];
        for (index, span) in spans.iter().enumerate() {
            let start = whole.length();
            whole.appendAttributedString(&piece(span, base));
            if span.tappable {
                links.push((index, NSRange::new(start, whole.length() - start)));
            }
        }
        self.setAttributedText(Some(&whole));
        self.setTextAlignment(style::alignment(base.text_align, self));
        let container = self.textContainer();
        container.setMaximumNumberOfLines(base.max_lines.unwrap_or(0) as usize);
        container.setLineBreakMode(match base.max_lines {
            Some(_) => NSLineBreakMode::ByTruncatingTail,
            None => NSLineBreakMode::ByWordWrapping,
        });
        let words: String = spans.iter().map(|span| span.text.as_str()).collect();
        self.setIsAccessibilityElement(links.is_empty(), app().mtm);
        self.setAccessibilityLabel(Some(&NSString::from_str(&words)), app().mtm);
        self.setAccessibilityTraits(unsafe { UIAccessibilityTraitStaticText }, app().mtm);
        self.ivars().links.replace(links);
        self.ivars().described.take();
    }

    pub fn describe(&self) {
        let size = UIView::bounds(self).size;
        let Some(holder) = self.superview() else {
            return;
        };
        if !self.has_links() {
            return unsafe { holder.setAccessibilityElements(None, app().mtm) };
        }
        let mtm = app().mtm;
        let label = self.accessibilityLabel(mtm).unwrap_or_default();
        let described = Some((size, label.to_string()));
        if self.ivars().described.replace(described.clone()) == described {
            return;
        }
        let element = |label: &NSString, frame: CGRect, traits: UIAccessibilityTraits| {
            let element = unsafe {
                UIAccessibilityElement::initWithAccessibilityContainer(mtm.alloc(), &holder)
            };
            element.setAccessibilityLabel(Some(label));
            let frame = self.convertRect_toView(frame, Some(&holder));
            element.setAccessibilityFrameInContainerSpace(frame);
            element.setAccessibilityTraits(traits);
            element
        };
        let text = self.text();
        let whole = CGRect::new(CGPoint::ZERO, size);
        let mut elements = vec![element(&label, whole, unsafe {
            UIAccessibilityTraitStaticText
        })];
        let id = self.tag() as usize;
        for (index, range) in self.ivars().links.borrow().iter().copied() {
            let Some(frame) = self.rects(range).into_iter().reduce(union) else {
                continue;
            };
            let words = text.substringWithRange(range);
            let link = element(&words, frame, unsafe { UIAccessibilityTraitLink });
            let activate = RcBlock::new(move || {
                natif_core::chosen(id, index);
                Bool::YES
            });
            unsafe { link.setAccessibilityActivateBlock(RcBlock::as_ptr(&activate), mtm) };
            elements.push(link);
        }
        let elements = NSArray::from_retained_slice(&elements);
        unsafe { holder.setAccessibilityElements(Some(elements.cast_unchecked()), mtm) };
    }

    fn link_at(&self, point: CGPoint) -> Option<usize> {
        let links = self.ivars().links.borrow();
        let near = |rect: &CGRect| {
            let (x, y) = (point.x - rect.origin.x, point.y - rect.origin.y);
            (-TOUCH_MARGIN..=rect.size.width + TOUCH_MARGIN).contains(&x)
                && (-TOUCH_MARGIN..=rect.size.height + TOUCH_MARGIN).contains(&y)
        };
        let mut links = links.iter();
        let found = links.find(|(_, range)| self.rects(*range).iter().any(near));
        found.map(|(index, _)| *index)
    }

    fn rects(&self, range: NSRange) -> Vec<CGRect> {
        let found = Rc::new(RefCell::new(vec![]));
        let rects = found.clone();
        let collect = move |rect: CGRect, _: NonNull<Bool>| rects.borrow_mut().push(rect);
        let layout = self.layoutManager();
        let glyphs =
            unsafe { layout.glyphRangeForCharacterRange_actualCharacterRange(range, null_mut()) };
        layout.enumerateEnclosingRectsForGlyphRange_withinSelectedGlyphRange_inTextContainer_usingBlock(
            glyphs,
            NSRange::new(NSNotFound as usize, 0),
            &self.textContainer(),
            &RcBlock::new(collect),
        );
        found.take()
    }
}

fn union(a: CGRect, b: CGRect) -> CGRect {
    let (x, y) = (a.origin.x.min(b.origin.x), a.origin.y.min(b.origin.y));
    let right = (a.origin.x + a.size.width).max(b.origin.x + b.size.width);
    let bottom = (a.origin.y + a.size.height).max(b.origin.y + b.size.height);
    CGRect::new(CGPoint::new(x, y), CGSize::new(right - x, bottom - y))
}

fn piece(span: &Span, base: Style) -> Retained<NSAttributedString> {
    let own = span.style;
    let has_size = own.font.is_some() || own.text_size.is_some();
    let style = Style {
        font: own.font.or(base.font),
        text_size: if has_size {
            own.text_size
        } else {
            base.text_size
        },
        weight: own.weight.or(base.weight),
        family: own.family.or(base.family),
        italic: own.italic || base.italic,
        underline: own.underline || base.underline,
        strike: own.strike || base.strike,
        uppercase: own.uppercase || base.uppercase,
        letter_spacing: own.letter_spacing.or(base.letter_spacing),
        ..base
    };
    let font = style::font(style);
    let theme = theme();
    let inherited = match span.tappable {
        true => theme.accent,
        false => base.color.unwrap_or(theme.foreground),
    };
    let color = style::color(own.color.unwrap_or(inherited));
    let attributes = attributes(style, Some(&color));
    if let Some(icon) = span.icon {
        let attachment = NSTextAttachment::new();
        attachment.setImage(Some(&icon_image(icon, &font)));
        if let Icon::Custom(_) = icon {
            let (side, capital) = unsafe { (font.pointSize(), font.capHeight()) };
            let origin = CGPoint::new(0.0, (capital - side) / 2.0);
            attachment.setBounds(CGRect::new(origin, CGSize::new(side, side)));
        }
        return unsafe {
            NSAttributedString::attributedStringWithAttachment_attributes(&attachment, &attributes)
        };
    }
    attributed(&span.text, style, &attributes)
}

pub fn is_fancy(style: &Style) -> bool {
    style.underline
        || style.strike
        || style.uppercase
        || style.line_height.is_some()
        || style.letter_spacing.is_some()
}

pub fn attributed(
    text: &str,
    style: Style,
    attributes: &NSDictionary<NSString, AnyObject>,
) -> Retained<NSAttributedString> {
    let text = NSString::from_str(text);
    let text = match style.uppercase {
        true => text.localizedUppercaseString(),
        false => text,
    };
    unsafe {
        NSAttributedString::initWithString_attributes(
            NSAttributedString::alloc(),
            &text,
            Some(attributes),
        )
    }
}

pub fn attributes(
    style: Style,
    color: Option<&UIColor>,
) -> Retained<NSDictionary<NSString, AnyObject>> {
    let font = style::font(style);
    let line = NSNumber::new_isize(NSUnderlineStyle::Single.0);
    let mut found: Vec<(&NSString, Retained<AnyObject>)> = vec![];
    unsafe {
        found.push((NSFontAttributeName, font.clone().into()));
        if let Some(color) = color {
            found.push((NSForegroundColorAttributeName, color.retain().into()));
        }
        if style.underline {
            found.push((NSUnderlineStyleAttributeName, line.clone().into()));
        }
        if style.strike {
            found.push((NSStrikethroughStyleAttributeName, line.into()));
        }
        if let Some(spacing) = style.letter_spacing {
            found.push((NSKernAttributeName, NSNumber::new_f32(spacing).into()));
        }
        if let Some(share) = style.line_height {
            let height = font.pointSize() * f64::from(share);
            let paragraph = NSMutableParagraphStyle::new();
            paragraph.setMinimumLineHeight(height);
            paragraph.setMaximumLineHeight(height);
            let lift = NSNumber::new_f64((height - font.lineHeight()) / 2.0);
            found.push((NSParagraphStyleAttributeName, paragraph.into()));
            found.push((NSBaselineOffsetAttributeName, lift.into()));
        }
    }
    let (names, values): (Vec<_>, Vec<_>) = found.into_iter().unzip();
    NSDictionary::from_retained_objects(&names, &values)
}

fn icon_image(icon: Icon, font: &UIFont) -> Retained<UIImage> {
    let image = style::symbol(icon);
    let configuration = UIImageSymbolConfiguration::configurationWithFont(font);
    let sized = image.imageByApplyingSymbolConfiguration(&configuration);
    (sized.unwrap_or(image)).imageWithRenderingMode(UIImageRenderingMode::AlwaysTemplate)
}
