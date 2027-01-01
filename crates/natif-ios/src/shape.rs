use objc2::rc::Retained;
use objc2_core_foundation::{CGPoint, CGRect, CGSize};
use objc2_core_graphics::CGColor;
use objc2_quartz_core::*;
use objc2_ui_kit::{UIBezierPath, UIView};

use natif_core::{Edges, Kind, Style};

use crate::node::Node;
use crate::style::is_rtl;

const FIELD_RADIUS: f64 = 10.0;
const CURVE: f64 = 0.552_284_75;

pub struct Shapes {
    fill: Retained<CAShapeLayer>,
    line: Retained<CAShapeLayer>,
}

impl Shapes {
    pub fn new(node: &Node) -> Self {
        let layer = |depth: f64| {
            let shape = CAShapeLayer::new();
            shape.setZPosition(depth);
            node.view.layer().addSublayer(&shape);
            shape
        };
        let (fill, line) = (layer(-1.0), layer(1.0));
        line.setFillRule(unsafe { kCAFillRuleEvenOdd });
        Self { fill, line }
    }

    pub fn show(
        &self,
        size: CGSize,
        corners: &Corners,
        fill: Option<&CGColor>,
        line: Option<(Edges, &CGColor)>,
    ) {
        CATransaction::begin();
        CATransaction::setDisableActions(true);
        self.fill.setPath(Some(&corners.path(size).CGPath()));
        self.fill.setFillColor(fill);
        self.line.setFillColor(line.map(|(_, color)| color));
        if let Some((widths, _)) = line {
            let path = corners.path(size);
            path.appendPath(&corners.inner_path(size, widths));
            self.line.setPath(Some(&path.CGPath()));
        }
        CATransaction::commit();
    }
}

pub struct Corners([f64; 4]);

impl Corners {
    pub fn new(node: &Node, style: &Style, size: CGSize) -> Self {
        let given = style.corners;
        let (top, bottom) = (
            (given.top_start, given.top_end),
            (given.bottom_start, given.bottom_end),
        );
        let turn = |(start, end)| {
            if is_rtl(&node.view) {
                (end, start)
            } else {
                (start, end)
            }
        };
        let (top, bottom) = (turn(top), turn(bottom));
        let mut corners = [top.0, top.1, bottom.1, bottom.0].map(f64::from);
        if node.is_box() && corners == [0.0; 4] {
            corners = [FIELD_RADIUS; 4];
        }
        let [a, b, c, d] = corners;
        let sides = [
            (size.width, a + b),
            (size.height, b + c),
            (size.width, c + d),
            (size.height, d + a),
        ];
        let shrink = (sides.iter())
            .filter(|(_, taken)| *taken > 0.0)
            .fold(1.0, |shrink: f64, (side, taken)| shrink.min(side / taken));
        Self(corners.map(|corner| corner * shrink))
    }

    pub fn same(&self) -> Option<f64> {
        (self.0 == [self.0[0]; 4]).then_some(self.0[0])
    }

    pub fn even(&self) -> Option<(f64, CACornerMask)> {
        let radius = self.0.into_iter().fold(0.0, f64::max);
        let places = [
            CACornerMask::LayerMinXMinYCorner,
            CACornerMask::LayerMaxXMinYCorner,
            CACornerMask::LayerMaxXMaxYCorner,
            CACornerMask::LayerMinXMaxYCorner,
        ];
        let rounded = self
            .0
            .iter()
            .zip(places)
            .filter(|(corner, _)| **corner > 0.0);
        let is_even = rounded.clone().all(|(corner, _)| *corner == radius);
        is_even.then(|| (radius, rounded.map(|(_, place)| place).collect()))
    }

    pub fn cut(&self, view: &UIView) {
        let layer = view.layer();
        if let Some((radius, places)) = self.even() {
            layer.setCornerRadius(radius);
            layer.setMaskedCorners(places);
            unsafe { layer.setMask(None) };
        } else {
            layer.setCornerRadius(0.0);
            self.mask(view);
        }
        view.setClipsToBounds(true);
    }

    pub fn mask(&self, view: &UIView) {
        let mask = CAShapeLayer::new();
        mask.setPath(Some(&self.path(UIView::bounds(view).size).CGPath()));
        unsafe { view.layer().setMask(Some(&mask)) };
    }

    fn path(&self, size: CGSize) -> Retained<UIBezierPath> {
        let radii = self.0.map(|radius| CGSize::new(radius, radius));
        rounded(CGRect::new(CGPoint::ZERO, size), radii)
    }

    fn inner_path(&self, size: CGSize, widths: Edges) -> Retained<UIBezierPath> {
        let [left, right, top, bottom] =
            [widths.start, widths.end, widths.top, widths.bottom].map(f64::from);
        let room = CGSize::new(
            (size.width - left - right).max(0.0),
            (size.height - top - bottom).max(0.0),
        );
        let [a, b, c, d] = self.0;
        let shrink =
            |radius: f64, x: f64, y: f64| CGSize::new((radius - x).max(0.0), (radius - y).max(0.0));
        let radii = [
            shrink(a, left, top),
            shrink(b, right, top),
            shrink(c, right, bottom),
            shrink(d, left, bottom),
        ];
        rounded(CGRect::new(CGPoint::new(left, top), room), radii)
    }
}

pub fn turned(node: &Node, widths: Edges) -> Edges {
    match is_rtl(&node.view) {
        true => Edges {
            start: widths.end,
            end: widths.start,
            ..widths
        },
        false => widths,
    }
}

pub fn is_cut(node: &Node, style: &Style) -> bool {
    node.kind == Kind::Image || style.clip
}

fn rounded(rect: CGRect, [a, b, c, d]: [CGSize; 4]) -> Retained<UIBezierPath> {
    let (left, top) = (rect.origin.x, rect.origin.y);
    let (right, bottom) = (left + rect.size.width, top + rect.size.height);
    let path = UIBezierPath::bezierPath();
    let curve = |from: CGPoint, corner: CGPoint, to: CGPoint| {
        let near = |point: CGPoint| {
            CGPoint::new(
                point.x + (corner.x - point.x) * CURVE,
                point.y + (corner.y - point.y) * CURVE,
            )
        };
        path.addLineToPoint(from);
        path.addCurveToPoint_controlPoint1_controlPoint2(to, near(from), near(to));
    };
    let at = CGPoint::new;
    path.moveToPoint(at(left + a.width, top));
    curve(
        at(right - b.width, top),
        at(right, top),
        at(right, top + b.height),
    );
    curve(
        at(right, bottom - c.height),
        at(right, bottom),
        at(right - c.width, bottom),
    );
    curve(
        at(left + d.width, bottom),
        at(left, bottom),
        at(left, bottom - d.height),
    );
    curve(
        at(left, top + a.height),
        at(left, top),
        at(left + a.width, top),
    );
    path.closePath();
    path
}
