use crate::event::{Event, EventCx, EventResult, MouseButton};
use crate::paint::{PaintCx, Painter};
use crate::widget::Widget;
use crate::widget::basics::next_id;
use sylumo_core::geometry::{Point, Rect, Size};
use sylumo_core::style::Cursor;
use sylumo_core::util::WidgetId;
use sylumo_draw::layout::{Constraints, LayoutCx};
use sylumo_draw::text::{Font, TextRun};

/// Path breadcrumbs as clickable segments.
pub struct Breadcrumbs {
    id: WidgetId,
    segments: Vec<String>,
    bounds: Rect,
    seg_bounds: Vec<Rect>,
    hover: Option<usize>,
    on_select: Option<Box<dyn FnMut(usize, &mut EventCx<'_>)>>,
}

impl Breadcrumbs {
    pub fn new(segments: impl IntoIterator<Item = impl Into<String>>) -> Self {
        Self {
            id: next_id(),
            segments: segments.into_iter().map(|s| s.into()).collect(),
            bounds: Rect::ZERO,
            seg_bounds: Vec::new(),
            hover: None,
            on_select: None,
        }
    }

    pub fn on_select(mut self, f: impl FnMut(usize, &mut EventCx<'_>) + 'static) -> Self {
        self.on_select = Some(Box::new(f));
        self
    }
}

impl Widget for Breadcrumbs {
    fn id(&self) -> WidgetId {
        self.id
    }

    fn layout(&mut self, cx: &mut LayoutCx<'_>, constraints: Constraints) -> Size {
        let font = Font::new();
        let sep = " / ";
        let mut w = 0.0_f32;
        for (i, s) in self.segments.iter().enumerate() {
            w += font.measure_line(s, 0.95).width;
            if i + 1 < self.segments.len() {
                w += font.measure_line(sep, 0.95).width;
            }
        }
        let size = constraints.constrain(Size::new(w, 20.0));
        self.bounds = Rect::new(cx.origin, size);
        self.seg_bounds.clear();
        let mut x = cx.origin.x;
        for s in &self.segments {
            let mw = font.measure_line(s, 0.95).width;
            self.seg_bounds
                .push(Rect::from_xywh(x, cx.origin.y, mw, 20.0));
            x += mw + font.measure_line(sep, 0.95).width;
        }
        size
    }

    fn paint(&self, cx: &PaintCx<'_>, painter: &mut Painter) {
        let theme = cx.theme;
        let font = Font::new();
        let mut x = self.bounds.left();
        for (i, s) in self.segments.iter().enumerate() {
            let last = i + 1 == self.segments.len();
            let color = if last {
                theme.foreground
            } else if self.hover == Some(i) {
                theme.accent
            } else {
                theme.fg_muted
            };
            painter.text(
                Point::new(x, self.bounds.top() + 2.0),
                TextRun::new(s, 0.95),
                color,
            );
            x += font.measure_line(s, 0.95).width;
            if !last {
                painter.text(
                    Point::new(x, self.bounds.top() + 2.0),
                    TextRun::new(" / ", 0.95),
                    theme.fg_muted,
                );
                x += font.measure_line(" / ", 0.95).width;
            }
        }
    }

    fn event(&mut self, cx: &mut EventCx<'_>, event: &Event) -> EventResult {
        match event {
            Event::PointerMove { pos, .. } => {
                self.hover = self.seg_bounds.iter().position(|r| {
                    r.contains(*pos) && r != self.seg_bounds.last().unwrap_or(&Rect::ZERO)
                });
                if self.hover.is_some() {
                    cx.cursor = Cursor::Pointer;
                }
                cx.request_redraw();
                EventResult::Ignored
            }
            Event::PointerUp {
                pos,
                button: MouseButton::Left,
                ..
            } => {
                if let Some(i) = self.seg_bounds.iter().position(|r| r.contains(*pos))
                    && i + 1 < self.segments.len()
                {
                    if let Some(cb) = self.on_select.as_mut() {
                        cb(i, cx);
                    }
                    return EventResult::Handled;
                }
                EventResult::Ignored
            }
            _ => EventResult::Ignored,
        }
    }

    fn bounds(&self) -> Rect {
        self.bounds
    }
}
