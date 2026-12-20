//! Basic widgets: Empty, ColoredBox, Text, and Label.

use crate::event::{Event, EventCx, EventResult};
use crate::paint::{PaintCx, Painter};
use crate::widget::Widget;
use std::sync::atomic::{AtomicU64, Ordering};
use sylumo_core::color::Color;
use sylumo_core::geometry::{Rect, Size};
use sylumo_core::util::WidgetId;
use sylumo_draw::layout::{Constraints, LayoutCx};
use sylumo_draw::text::{Font, TextRun};

static NEXT_ID: AtomicU64 = AtomicU64::new(1);

pub(crate) fn next_id() -> WidgetId {
    WidgetId(NEXT_ID.fetch_add(1, Ordering::Relaxed))
}

/// Invisible empty widget with an optional minimum size.
pub struct Empty {
    id: WidgetId,
    size: Size,
    bounds: Rect,
}

impl Empty {
    pub fn new() -> Self {
        Self {
            id: next_id(),
            size: Size::ZERO,
            bounds: Rect::ZERO,
        }
    }

    pub fn with_size(size: Size) -> Self {
        Self {
            id: next_id(),
            size,
            bounds: Rect::ZERO,
        }
    }
}

impl Default for Empty {
    fn default() -> Self {
        Self::new()
    }
}

impl Widget for Empty {
    fn id(&self) -> WidgetId {
        self.id
    }

    fn layout(&mut self, cx: &mut LayoutCx<'_>, constraints: Constraints) -> Size {
        let size = constraints.constrain(self.size);
        self.bounds = Rect::new(cx.origin, size);
        size
    }

    fn paint(&self, _cx: &PaintCx<'_>, _painter: &mut Painter) {}

    fn event(&mut self, _cx: &mut EventCx<'_>, _event: &Event) -> EventResult {
        EventResult::Ignored
    }

    fn bounds(&self) -> Rect {
        self.bounds
    }
}

pub struct ColoredBox {
    id: WidgetId,
    color: Color,
    size: Option<Size>,
    bounds: Rect,
}

impl ColoredBox {
    pub fn new(color: Color) -> Self {
        Self {
            id: next_id(),
            color,
            size: None,
            bounds: Rect::ZERO,
        }
    }

    pub fn with_size(mut self, size: Size) -> Self {
        self.size = Some(size);
        self
    }
}

impl Widget for ColoredBox {
    fn id(&self) -> WidgetId {
        self.id
    }

    fn layout(&mut self, cx: &mut LayoutCx<'_>, constraints: Constraints) -> Size {
        let size = match self.size {
            Some(s) => constraints.constrain(s),
            None => Size::new(
                if constraints.max_width.is_finite() {
                    constraints.max_width
                } else {
                    constraints.min_width
                },
                if constraints.max_height.is_finite() {
                    constraints.max_height
                } else {
                    constraints.min_height
                },
            ),
        };
        self.bounds = Rect::new(cx.origin, size);
        size
    }

    fn paint(&self, _cx: &PaintCx<'_>, painter: &mut Painter) {
        painter.fill_rect(self.bounds, self.color);
    }

    fn event(&mut self, _cx: &mut EventCx<'_>, _event: &Event) -> EventResult {
        EventResult::Ignored
    }

    fn bounds(&self) -> Rect {
        self.bounds
    }
}

pub struct Text {
    id: WidgetId,
    content: String,
    color: Option<Color>,
    scale: f32,
    ellipsis: bool,
    bounds: Rect,
}

impl Text {
    pub fn new(content: impl Into<String>) -> Self {
        Self {
            id: next_id(),
            content: content.into(),
            color: None,
            scale: 1.0,
            ellipsis: false,
            bounds: Rect::ZERO,
        }
    }

    /// Single-line mode: no wrapping; each line that does not fit the available width is truncated with `...` ([`Font::ellipsize`]).
    pub fn ellipsis(mut self, on: bool) -> Self {
        self.ellipsis = on;
        self
    }

    pub fn color(mut self, color: Color) -> Self {
        self.color = Some(color);
        self
    }

    pub fn scale(mut self, scale: f32) -> Self {
        self.scale = scale;
        self
    }

    pub fn set_text(&mut self, content: impl Into<String>) {
        self.content = content.into();
    }

    pub fn text(&self) -> &str {
        &self.content
    }
}

impl Widget for Text {
    fn id(&self) -> WidgetId {
        self.id
    }

    fn layout(&mut self, cx: &mut LayoutCx<'_>, constraints: Constraints) -> Size {
        let font = Font::new();
        let max_w = if constraints.max_width.is_finite() {
            constraints.max_width
        } else {
            10_000.0
        };
        let metrics = if self.ellipsis {
            let mut w = 0.0_f32;
            let mut lines = 0usize;
            let mut h = 0.0_f32;
            for line in self.content.split('\n') {
                let m = font.measure_line(&font.ellipsize(line, max_w, self.scale), self.scale);
                w = w.max(m.width);
                h = m.height;
                lines += 1;
            }
            sylumo_draw::text::TextMetrics {
                width: w,
                height: h * lines as f32,
                ascent: h,
            }
        } else {
            font.measure_wrapped(&self.content, self.scale, max_w)
        };
        let size = constraints.constrain(Size::new(metrics.width, metrics.height));
        self.bounds = Rect::new(cx.origin, size);
        size
    }

    fn paint(&self, cx: &PaintCx<'_>, painter: &mut Painter) {
        let color = self.color.unwrap_or(cx.theme.foreground);
        let font = Font::new();
        let max_w = self.bounds.width().max(1.0);
        let lines: Vec<String> = if self.ellipsis {
            self.content
                .split('\n')
                .map(|l| font.ellipsize(l, max_w, self.scale))
                .collect()
        } else {
            font.wrap(&self.content, self.scale, max_w)
        };
        let line_h = font.line_height(self.scale);
        for (i, line) in lines.iter().enumerate() {
            let pos = sylumo_core::geometry::Point::new(
                self.bounds.left(),
                self.bounds.top() + i as f32 * line_h,
            );
            painter.text(pos, TextRun::new(line, self.scale), color);
        }
    }

    fn event(&mut self, _cx: &mut EventCx<'_>, _event: &Event) -> EventResult {
        EventResult::Ignored
    }

    fn bounds(&self) -> Rect {
        self.bounds
    }

    fn semantics(&self) -> Option<crate::widget::Semantics> {
        Some(crate::widget::Semantics::new(
            crate::widget::Role::Label,
            self.content.clone(),
        ))
    }
}

/// Type alias of `Text` using the theme body style.
pub type Label = Text;

#[cfg(test)]
mod tests {
    use super::*;
    use sylumo_core::style::Theme;

    #[test]
    fn ellipsis_label_fits_and_truncates() {
        let theme = Theme::util_light();
        let mut cx = LayoutCx {
            origin: sylumo_core::geometry::Point::ZERO,
            theme: &theme,
            scale: 1.0,
            safe_insets: sylumo_core::geometry::Insets::ZERO,
            ime_insets: sylumo_core::geometry::Insets::ZERO,
        };
        let long = "A very long label that cannot possibly fit in sixty pixels";
        let mut plain = Label::new(long);
        let mut ell = Label::new(long).ellipsis(true);
        let c = Constraints::loose(Size::new(60.0, 100.0));
        let p = plain.layout(&mut cx, c);
        let e = ell.layout(&mut cx, c);
        assert!(e.width <= 60.0);
        assert!(e.height < p.height, "ellipsis stays single-line");
        let mut short = Label::new("ok").ellipsis(true);
        assert!(short.layout(&mut cx, c).width < 60.0);
    }

    #[test]
    fn wrapped_text_uses_ui_line_height() {
        let theme = Theme::util_light();
        let mut cx = LayoutCx {
            origin: sylumo_core::geometry::Point::ZERO,
            theme: &theme,
            scale: 1.0,
            safe_insets: sylumo_core::geometry::Insets::ZERO,
            ime_insets: sylumo_core::geometry::Insets::ZERO,
        };
        let mut text = Text::new("one\ntwo\nthree");
        let size = text.layout(&mut cx, Constraints::loose(Size::new(400.0, 400.0)));
        let line_h = sylumo_draw::text::Font::new().line_height(1.0);
        assert!(
            (size.height - line_h * 3.0).abs() < 0.5,
            "height {} vs {}",
            size.height,
            line_h * 3.0
        );
        assert!(line_h > 8.0 || cfg!(not(feature = "sys-fonts")));
    }
}
