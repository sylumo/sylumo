use crate::event::{Event, EventCx, EventResult};
use crate::paint::{PaintCx, Painter};
use crate::widget::Widget;
use crate::widget::basics::next_id;
use sylumo_core::geometry::{Point, Rect, Size};
use sylumo_core::util::WidgetId;
use sylumo_draw::layout::{Constraints, LayoutCx};
use sylumo_draw::text::TextRun;

/// Horizontal stepper showing progress through labeled steps.
pub struct Stepper {
    id: WidgetId,
    steps: Vec<String>,
    current: usize,
    bounds: Rect,
}

impl Stepper {
    pub fn new(steps: impl IntoIterator<Item = impl Into<String>>) -> Self {
        Self {
            id: next_id(),
            steps: steps.into_iter().map(|s| s.into()).collect(),
            current: 0,
            bounds: Rect::ZERO,
        }
    }

    pub fn current(mut self, n: usize) -> Self {
        self.current = n;
        self
    }

    pub fn set_current(&mut self, n: usize) {
        self.current = n.min(self.steps.len().saturating_sub(1));
    }
}

impl Widget for Stepper {
    fn id(&self) -> WidgetId {
        self.id
    }

    fn layout(&mut self, cx: &mut LayoutCx<'_>, constraints: Constraints) -> Size {
        let n = self.steps.len().max(1);
        let w = constraints.max_width.min(n as f32 * 100.0);
        let size = constraints.constrain(Size::new(w, 36.0));
        self.bounds = Rect::new(cx.origin, size);
        size
    }

    fn paint(&self, cx: &PaintCx<'_>, painter: &mut Painter) {
        let theme = cx.theme;
        let n = self.steps.len().max(1);
        let step_w = self.bounds.width() / n as f32;
        for (i, label) in self.steps.iter().enumerate() {
            let x = self.bounds.left() + step_w * i as f32;
            let done = i < self.current;
            let active = i == self.current;
            let circle =
                Rect::from_xywh(x + step_w / 2.0 - 10.0, self.bounds.top() + 2.0, 20.0, 20.0);
            let fill = if done || active {
                theme.accent
            } else {
                theme.control
            };
            painter.fill_rounded_rect(circle, 10.0, fill);
            painter.stroke_rect(circle, theme.border, theme.border_width);
            let num = format!("{}", i + 1);
            painter.text(
                Point::new(circle.left() + 6.0, circle.top() + 3.0),
                TextRun::new(&num, 0.85),
                if done || active {
                    theme.accent_fg
                } else {
                    theme.fg_muted
                },
            );
            painter.text(
                Point::new(x + 4.0, self.bounds.top() + 24.0),
                TextRun::new(label, 0.8),
                if active {
                    theme.foreground
                } else {
                    theme.fg_muted
                },
            );
        }
    }

    fn event(&mut self, _cx: &mut EventCx<'_>, _event: &Event) -> EventResult {
        EventResult::Ignored
    }

    fn bounds(&self) -> Rect {
        self.bounds
    }
}
