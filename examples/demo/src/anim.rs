//! Animation example (spring + tween).

use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};
use sylumo::anim::{Easing, Spring, Tween};
use sylumo::event::{Event, EventCx, EventResult, MouseButton};
use sylumo::geometry::{Point, Rect, Size};
use sylumo::layout::{Constraints, LayoutCx};
use sylumo::paint::{PaintCx, Painter};
use sylumo::prelude::*;
use sylumo::text::TextRun;
use sylumo::util::WidgetId;
use sylumo::widget::Widget;

static NEXT: AtomicU64 = AtomicU64::new(8000);

struct AnimDemo {
    id: WidgetId,
    bounds: Rect,
    spring: Spring,
    tween: Tween,
    last: Instant,
    pulse: f32,
}

impl AnimDemo {
    fn new() -> Self {
        let mut spring = Spring::new(40.0);
        spring.set_target(40.0);
        Self {
            id: WidgetId(NEXT.fetch_add(1, Ordering::Relaxed)),
            bounds: Rect::ZERO,
            spring,
            tween: Tween::new(0.0, 1.0, Duration::from_millis(800)).easing(Easing::EaseInOut),
            last: Instant::now(),
            pulse: 0.0,
        }
    }
}

impl Widget for AnimDemo {
    fn id(&self) -> WidgetId {
        self.id
    }

    fn layout(&mut self, cx: &mut LayoutCx<'_>, constraints: Constraints) -> Size {
        let size = constraints.constrain(Size::new(constraints.max_width, constraints.max_height));
        self.bounds = Rect::new(cx.origin, size);
        size
    }

    fn paint(&self, cx: &PaintCx<'_>, painter: &mut Painter) {
        painter.text(
            Point::new(self.bounds.left() + 20.0, self.bounds.top() + 20.0),
            TextRun::new("Click to bounce - Tick drives spring/tween", 1.0),
            cx.theme.foreground,
        );
        let x = self.spring.value;
        let r = 20.0 + self.pulse * 16.0;
        painter.fill_rounded_rect(
            Rect::from_xywh(
                self.bounds.left() + x,
                self.bounds.top() + 120.0 - r / 2.0,
                r,
                r,
            ),
            r / 2.0,
            cx.theme.accent,
        );
    }

    fn event(&mut self, cx: &mut EventCx<'_>, event: &Event) -> EventResult {
        match event {
            Event::Tick { .. } => {
                let now = Instant::now();
                let dt = now.saturating_duration_since(self.last);
                self.last = now;
                self.spring.tick(dt.as_secs_f32());
                self.pulse = self.tween.tick(dt);
                if self.tween.is_finished() {
                    let (from, to) = if self.tween.to > 0.5 {
                        (1.0, 0.0)
                    } else {
                        (0.0, 1.0)
                    };
                    self.tween =
                        Tween::new(from, to, Duration::from_millis(800)).easing(Easing::EaseInOut);
                }
                cx.request_redraw();
                EventResult::Handled
            }
            Event::PointerDown {
                button: MouseButton::Left,
                pos,
                ..
            } if self.bounds.contains(*pos) => {
                let target = if self.spring.target < 200.0 {
                    320.0
                } else {
                    40.0
                };
                self.spring.set_target(target);
                cx.request_redraw();
                EventResult::Handled
            }
            _ => EventResult::Ignored,
        }
    }

    fn bounds(&self) -> Rect {
        self.bounds
    }
}

pub fn run() -> sylumo::Result<()> {
    Application::new()?
        .window(WindowOptions::new("sylumo - anim").size(Size::new(480.0, 280.0)))
        .run(AnimDemo::new())
}
