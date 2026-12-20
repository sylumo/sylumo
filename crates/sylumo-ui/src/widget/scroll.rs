use crate::event::{Event, EventCx, EventResult, MouseButton};
use crate::gesture::ScrollPan;
use crate::paint::{PaintCx, Painter};
use crate::widget::basics::next_id;
use crate::widget::semantics::{Role, Semantics};
use crate::widget::{BoxedWidget, Widget};
use sylumo_core::geometry::{Point, Rect, Size};
use sylumo_core::util::WidgetId;
use sylumo_draw::layout::{Constraints, LayoutCx};

pub struct ScrollView {
    id: WidgetId,
    child: Option<BoxedWidget>,
    offset: Point,
    content_size: Size,
    bounds: Rect,
    pan: ScrollPan,
    /// Last child `PointerUp` is swallowed when the contact became a pan.
    suppress_click: bool,
}

impl ScrollView {
    pub fn new(child: impl Widget + 'static) -> Self {
        Self {
            id: next_id(),
            child: Some(Box::new(child)),
            offset: Point::ZERO,
            content_size: Size::ZERO,
            bounds: Rect::ZERO,
            pan: ScrollPan::new(),
            suppress_click: false,
        }
    }

    pub fn offset(&self) -> Point {
        self.offset
    }

    fn clamp_offset(&mut self) {
        let max_x = (self.content_size.width - self.bounds.width()).max(0.0);
        let max_y = (self.content_size.height - self.bounds.height()).max(0.0);
        self.offset.x = self.offset.x.clamp(0.0, max_x);
        self.offset.y = self.offset.y.clamp(0.0, max_y);
    }
}

impl Widget for ScrollView {
    fn id(&self) -> WidgetId {
        self.id
    }

    fn layout(&mut self, cx: &mut LayoutCx<'_>, constraints: Constraints) -> Size {
        let viewport = constraints.constrain(Size::new(
            if constraints.max_width.is_finite() {
                constraints.max_width
            } else {
                200.0
            },
            if constraints.max_height.is_finite() {
                constraints.max_height
            } else {
                200.0
            },
        ));
        self.bounds = Rect::new(cx.origin, viewport);
        self.pan.reduce_motion = cx.theme.reduce_motion;
        let unbounded = Constraints {
            min_width: viewport.width,
            max_width: viewport.width,
            min_height: 0.0,
            max_height: f32::INFINITY,
        };
        if let Some(child) = self.child.as_mut() {
            let origin = Point::new(cx.origin.x - self.offset.x, cx.origin.y - self.offset.y);
            let mut child_cx = cx.child(origin);
            self.content_size = child.layout(&mut child_cx, unbounded);
        }
        self.clamp_offset();
        if let Some(child) = self.child.as_mut() {
            let origin = Point::new(cx.origin.x - self.offset.x, cx.origin.y - self.offset.y);
            let mut child_cx = cx.child(origin);
            self.content_size = child.layout(&mut child_cx, unbounded);
        }
        viewport
    }

    fn paint(&self, cx: &PaintCx<'_>, painter: &mut Painter) {
        painter.clip_push(self.bounds);
        if let Some(child) = &self.child {
            child.paint(cx, painter);
        }
        if self.content_size.height > self.bounds.height() + 0.5 {
            let ratio = self.bounds.height() / self.content_size.height;
            let thumb_h = (self.bounds.height() * ratio).max(16.0);
            let max_off = (self.content_size.height - self.bounds.height()).max(1.0);
            let t = self.offset.y / max_off;
            let thumb_y = self.bounds.top() + (self.bounds.height() - thumb_h) * t;
            painter.fill_rounded_rect(
                Rect::from_xywh(self.bounds.right() - 6.0, thumb_y, 4.0, thumb_h),
                2.0,
                cx.theme.fg_muted.with_alpha(160),
            );
        }
        painter.clip_pop();
        #[cfg(feature = "debug-layout")]
        {
            painter.stroke_rect(self.bounds, cx.theme.danger, 1.0);
        }
    }

    fn event(&mut self, cx: &mut EventCx<'_>, event: &Event) -> EventResult {
        match event {
            Event::PointerScroll { pos, delta_y, .. } if self.bounds.contains(*pos) => {
                self.offset.y -= *delta_y;
                self.clamp_offset();
                cx.request_redraw();
                if let Some(child) = self.child.as_mut() {
                    let _ = child.event(cx, event);
                }
                EventResult::Handled
            }
            Event::PointerDown {
                pos,
                button: MouseButton::Left,
                ..
            } if self.bounds.contains(*pos) || cx.capture == Some(self.id) => {
                self.pan.down(*pos);
                self.suppress_click = false;
                cx.set_capture(self.id);
                if let Some(child) = self.child.as_mut() {
                    let _ = child.event(cx, event);
                }
                EventResult::Handled
            }
            Event::PointerMove { pos, .. }
                if self.pan.gesture.is_down() || cx.capture == Some(self.id) =>
            {
                if let Some(delta) = self.pan.moved(*pos, cx.dt) {
                    self.offset.y += delta;
                    self.clamp_offset();
                    self.suppress_click = true;
                    cx.request_redraw();
                    return EventResult::Handled;
                }
                if let Some(child) = self.child.as_mut() {
                    return child.event(cx, event);
                }
                EventResult::Handled
            }
            Event::PointerUp {
                pos,
                button: MouseButton::Left,
                ..
            } if self.pan.gesture.is_down() || cx.capture == Some(self.id) => {
                let panned = self.pan.up(*pos);
                if cx.capture == Some(self.id) {
                    cx.clear_capture();
                }
                if panned || self.suppress_click {
                    cx.request_redraw();
                    return EventResult::Handled;
                }
                if let Some(child) = self.child.as_mut() {
                    return child.event(cx, event);
                }
                EventResult::Handled
            }
            Event::Tick { dt } => {
                let fling = self.pan.tick_fling(*dt);
                if fling.abs() > 0.01 {
                    self.offset.y += fling;
                    self.clamp_offset();
                    cx.request_redraw();
                }
                let _ = self.pan.gesture.tick(*dt);
                if let Some(child) = self.child.as_mut() {
                    let _ = child.event(cx, event);
                }
                EventResult::Ignored
            }
            Event::TouchCancel { .. } => {
                self.pan.cancel();
                EventResult::Handled
            }
            other => {
                let forward = match other {
                    Event::PointerMove { pos, .. }
                    | Event::PointerDown { pos, .. }
                    | Event::PointerUp { pos, .. } => self.bounds.contains(*pos),
                    _ => true,
                };
                if forward && let Some(child) = self.child.as_mut() {
                    return child.event(cx, other);
                }
                EventResult::Ignored
            }
        }
    }

    fn bounds(&self) -> Rect {
        self.bounds
    }

    fn semantics(&self) -> Option<Semantics> {
        Some(Semantics::new(Role::ScrollView, "scroll"))
    }

    fn child_widgets(&self) -> Vec<&dyn Widget> {
        self.child.iter().map(|c| c.as_ref()).collect()
    }
}
