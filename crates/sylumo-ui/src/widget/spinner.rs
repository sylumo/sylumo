use crate::event::{Event, EventCx, EventResult};
use crate::paint::{PaintCx, Painter};
use crate::widget::Widget;
use crate::widget::basics::next_id;
use crate::widget::semantics::{Role, Semantics};
use sylumo_core::geometry::{Point, Rect, Size};
use sylumo_core::util::WidgetId;
use sylumo_draw::layout::{Constraints, LayoutCx};

/// Rotating arc spinner driven by [`Event::Tick`].
pub struct Spinner {
    id: WidgetId,
    size: f32,
    bounds: Rect,
    angle: f32,
    animate: bool,
}

impl Spinner {
    pub fn new(size: f32) -> Self {
        Self {
            id: next_id(),
            size,
            bounds: Rect::ZERO,
            angle: 0.0,
            animate: true,
        }
    }
}

impl Widget for Spinner {
    fn id(&self) -> WidgetId {
        self.id
    }

    fn layout(&mut self, cx: &mut LayoutCx<'_>, constraints: Constraints) -> Size {
        let s = constraints.constrain(Size::new(self.size, self.size));
        self.bounds = Rect::new(cx.origin, s);
        self.animate = !cx.theme.reduce_motion;
        s
    }

    fn paint(&self, cx: &PaintCx<'_>, painter: &mut Painter) {
        let theme = cx.theme;
        let c = Point::new(
            self.bounds.left() + self.bounds.width() / 2.0,
            self.bounds.top() + self.bounds.height() / 2.0,
        );
        let rad = self.bounds.width().min(self.bounds.height()) * 0.38;
        let segs = 10;
        let arc = 7;
        for i in 0..arc {
            let t = i as f32 / arc as f32;
            let a0 = self.angle + (i as f32 / segs as f32) * std::f32::consts::TAU;
            let a1 = self.angle + ((i + 1) as f32 / segs as f32) * std::f32::consts::TAU;
            let alpha = (255.0 * (0.25 + t * 0.75)) as u8;
            let color = theme.accent.with_alpha(alpha);
            painter.line(
                Point::new(c.x + a0.cos() * rad, c.y + a0.sin() * rad),
                Point::new(c.x + a1.cos() * rad, c.y + a1.sin() * rad),
                color,
            );
        }
    }

    fn event(&mut self, cx: &mut EventCx<'_>, event: &Event) -> EventResult {
        match event {
            Event::Tick { .. } if self.animate => {
                self.angle += 0.18;
                cx.request_redraw();
                EventResult::Handled
            }
            _ => EventResult::Ignored,
        }
    }

    fn bounds(&self) -> Rect {
        self.bounds
    }

    fn semantics(&self) -> Option<Semantics> {
        Some(Semantics::new(Role::Status, "loading"))
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::event::{Event, EventResult};
    use sylumo_core::geometry::Point;
    use sylumo_core::util::WidgetId;

    fn tick_result(reduce_motion: bool) -> EventResult {
        let mut theme = sylumo_core::style::Theme::util_light();
        theme.reduce_motion = reduce_motion;
        let mut w = Spinner::new(20.0);
        let mut lcx = LayoutCx {
            origin: Point::ZERO,
            theme: &theme,
            scale: 1.0,
            safe_insets: sylumo_core::geometry::Insets::ZERO,
            ime_insets: sylumo_core::geometry::Insets::ZERO,
        };
        w.layout(&mut lcx, Constraints::loose(Size::new(100.0, 100.0)));
        let mut focusables: Vec<WidgetId> = Vec::new();
        let mut ecx = EventCx::new(&mut focusables);
        w.event(&mut ecx, &Event::Tick { dt: 0.016 })
    }

    #[test]
    fn honors_reduce_motion() {
        assert_eq!(tick_result(false), EventResult::Handled);
        assert_eq!(tick_result(true), EventResult::Ignored);
    }
}
