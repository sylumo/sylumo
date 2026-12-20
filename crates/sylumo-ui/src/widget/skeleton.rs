use crate::event::{Event, EventCx, EventResult};
use crate::paint::{PaintCx, Painter};
use crate::widget::Widget;
use crate::widget::basics::next_id;
use crate::widget::semantics::{Role, Semantics};
use sylumo_core::geometry::{Rect, Size};
use sylumo_core::util::WidgetId;
use sylumo_draw::layout::{Constraints, LayoutCx};

pub struct Skeleton {
    id: WidgetId,
    width: f32,
    height: f32,
    bounds: Rect,
    phase: f32,
    animate: bool,
}

impl Skeleton {
    pub fn new(width: f32, height: f32) -> Self {
        Self {
            id: next_id(),
            width,
            height,
            bounds: Rect::ZERO,
            phase: 0.0,
            animate: true,
        }
    }
}

impl Widget for Skeleton {
    fn id(&self) -> WidgetId {
        self.id
    }

    fn layout(&mut self, cx: &mut LayoutCx<'_>, constraints: Constraints) -> Size {
        let size = constraints.constrain(Size::new(self.width, self.height));
        self.bounds = Rect::new(cx.origin, size);
        self.animate = !cx.theme.reduce_motion;
        size
    }

    fn paint(&self, cx: &PaintCx<'_>, painter: &mut Painter) {
        let theme = cx.theme;
        let base = theme.control_disabled;
        let pulse = ((self.phase.sin() + 1.0) * 0.5 * 40.0) as u8;
        let color = sylumo_core::color::Color::from_rgba(
            base.r.saturating_add(pulse / 2),
            base.g.saturating_add(pulse / 2),
            base.b.saturating_add(pulse / 2),
            255,
        );
        painter.fill_rounded_rect(self.bounds, theme.radius.value, color);
    }

    fn event(&mut self, cx: &mut EventCx<'_>, event: &Event) -> EventResult {
        match event {
            Event::Tick { .. } if self.animate => {
                self.phase += 0.12;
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
        let mut w = Skeleton::new(40.0, 10.0);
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
