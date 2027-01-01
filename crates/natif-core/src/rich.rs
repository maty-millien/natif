use std::rc::Rc;

use crate::nav::{Page, go};
use crate::node::{bind, edit};
use crate::protocol::{self, Icon, Kind, Prop};
use crate::style::{Style, colors::Accent, style};
use crate::view::{Element, Plain, Value};

#[derive(Clone)]
pub struct Span {
    text: String,
    icon: Option<Icon>,
    style: Style,
    tap: Option<Rc<dyn Fn()>>,
}

pub fn span(text: impl Into<String>) -> Span {
    Span {
        text: text.into(),
        icon: None,
        style: style(),
        tap: None,
    }
}

pub fn span_icon(icon: Icon) -> Span {
    Span {
        icon: Some(icon),
        ..span("")
    }
}

impl Span {
    pub fn style(self, style: Style) -> Self {
        Self {
            style: style.over(self.style),
            ..self
        }
    }

    pub fn on_tap(self, action: impl Fn() + 'static) -> Self {
        Self {
            tap: Some(Rc::new(action)),
            ..self
        }
    }

    pub fn opens(self, page: Page) -> Self {
        self.on_tap(move || go(page.clone()))
    }
}

impl From<Span> for protocol::Span {
    fn from(span: Span) -> Self {
        let tappable = span.tap.is_some();
        let base = if tappable {
            style().color(Accent)
        } else {
            style()
        };
        Self {
            text: span.text,
            icon: span.icon,
            style: span.style.over(base).into(),
            tappable,
        }
    }
}

pub fn rich_text(value: impl Value<Vec<Span>>) -> Element<Plain> {
    Element::new(Kind::Text).with(move |id| {
        let spans = move || {
            let spans = value.read();
            let taps: Vec<_> = spans.iter().map(|span| span.tap.clone()).collect();
            let choose = move |index: usize| {
                if let Some(Some(tap)) = taps.get(index) {
                    tap();
                }
            };
            edit(id, |node| node.choose = Some(Rc::new(choose)));
            spans
        };
        bind(id, spans, |spans: Vec<Span>| {
            Prop::Spans(spans.into_iter().map(Into::into).collect())
        });
    })
}
