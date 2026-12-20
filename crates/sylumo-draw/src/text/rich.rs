//! Rich text spans (no HTML): strong / mono / link / code.

use crate::paint::Painter;
use crate::text::{Font, TextRun};
use sylumo_core::color::Color;
use sylumo_core::geometry::{Point, Rect};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SpanStyle {
    #[default]
    Regular,
    /// Stronger weight (drawn slightly larger / with an accent).
    Strong,
    Mono,
    Code,
    /// Link (underline plus accent).
    Link,
}

#[derive(Debug, Clone)]
pub struct TextSpan {
    pub text: String,
    pub style: SpanStyle,
}

impl TextSpan {
    pub fn new(text: impl Into<String>, style: SpanStyle) -> Self {
        Self {
            text: text.into(),
            style,
        }
    }
}

#[derive(Debug, Clone, Default)]
pub struct RichText {
    pub spans: Vec<TextSpan>,
}

impl RichText {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn plain(text: impl Into<String>) -> Self {
        Self {
            spans: vec![TextSpan::new(text, SpanStyle::Regular)],
        }
    }

    pub fn push(mut self, text: impl Into<String>, style: SpanStyle) -> Self {
        self.spans.push(TextSpan::new(text, style));
        self
    }

    pub fn as_plain(&self) -> String {
        self.spans.iter().map(|s| s.text.as_str()).collect()
    }

    /// Measures the total width at body-text scale.
    pub fn measure_width(&self, font: &Font, scale: f32) -> f32 {
        self.spans
            .iter()
            .map(|s| {
                let sc = match s.style {
                    SpanStyle::Strong => scale * 1.05,
                    SpanStyle::Mono | SpanStyle::Code => scale * 0.95,
                    _ => scale,
                };
                font.measure_line(&s.text, sc).width
            })
            .sum()
    }

    /// Paints at `origin`; returns the advance width.
    pub fn paint(
        &self,
        painter: &mut Painter,
        origin: Point,
        font: &Font,
        scale: f32,
        fg: Color,
        accent: Color,
        code_bg: Color,
    ) -> f32 {
        let mut x = origin.x;
        for span in &self.spans {
            let (sc, color, underline) = match span.style {
                SpanStyle::Regular => (scale, fg, false),
                SpanStyle::Strong => (scale * 1.05, fg, false),
                SpanStyle::Mono => (scale * 0.95, fg, false),
                SpanStyle::Code => (scale * 0.95, fg, false),
                SpanStyle::Link => (scale, accent, true),
            };
            let m = font.measure_line(&span.text, sc);
            if span.style == SpanStyle::Code {
                painter.fill_rect(
                    Rect::from_xywh(x - 2.0, origin.y, m.width + 4.0, m.height + 2.0),
                    code_bg,
                );
            }
            painter.text(Point::new(x, origin.y), TextRun::new(&span.text, sc), color);
            if underline {
                painter.line(
                    Point::new(x, origin.y + m.height),
                    Point::new(x + m.width, origin.y + m.height),
                    accent,
                );
            }
            x += m.width;
        }
        x - origin.x
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plain_concat() {
        let r = RichText::new()
            .push("Hello ", SpanStyle::Regular)
            .push("world", SpanStyle::Strong);
        assert_eq!(r.as_plain(), "Hello world");
    }
}
