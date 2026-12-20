//! Pull-to-refresh wrapper for phone lists and scroll views.

use crate::event::{Event, EventCx, EventResult, MouseButton};
use crate::paint::{PaintCx, Painter};
use crate::widget::basics::next_id;
use crate::widget::semantics::{Role, Semantics};
use crate::widget::{BoxedWidget, Widget};
use sylumo_core::geometry::{Point, Rect, Size};
use sylumo_core::util::WidgetId;
use sylumo_draw::layout::{Constraints, LayoutCx};
use sylumo_draw::text::{Font, TextRun};

const THRESHOLD: f32 = 64.0;
const SLOP: f32 = 10.0;

/// Pulls down past a threshold to fire [`RefreshView::on_refresh`].
pub struct RefreshView {
    id: WidgetId,
    child: Option<BoxedWidget>,
    bounds: Rect,
    pull: f32,
    start_y: f32,
    tracking: bool,
    refreshing: bool,
    refresh_left: f32,
    on_refresh: Option<Box<dyn FnMut(&mut EventCx<'_>)>>,
}

impl RefreshView {
    pub fn new(child: impl Widget + 'static) -> Self {
        Self {
            id: next_id(),
            child: Some(Box::new(child)),
            bounds: Rect::ZERO,
            pull: 0.0,
            start_y: 0.0,
            tracking: false,
            refreshing: false,
            refresh_left: 0.0,
            on_refresh: None,
        }
    }

    pub fn on_refresh(mut self, f: impl FnMut(&mut EventCx<'_>) + 'static) -> Self {
        self.on_refresh = Some(Box::new(f));
        self
    }

    pub fn is_refreshing(&self) -> bool {
        self.refreshing
    }

    fn finish_pull(&mut self, cx: &mut EventCx<'_>) {
        if self.pull >= THRESHOLD && !self.refreshing {
            self.refreshing = true;
            self.refresh_left = 0.6;
            if let Some(cb) = self.on_refresh.as_mut() {
                cb(cx);
            }
        }
        self.pull = 0.0;
        self.tracking = false;
        cx.request_redraw();
    }
}

impl Widget for RefreshView {
    fn id(&self) -> WidgetId {
        self.id
    }

    fn layout(&mut self, cx: &mut LayoutCx<'_>, constraints: Constraints) -> Size {
        let size = constraints.constrain(Size::new(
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
        self.bounds = Rect::new(cx.origin, size);
        if let Some(child) = self.child.as_mut() {
            let mut child_cx = cx.child(cx.origin);
            let _ = child.layout(&mut child_cx, Constraints::tight(size));
        }
        size
    }

    fn paint(&self, cx: &PaintCx<'_>, painter: &mut Painter) {
        if let Some(child) = &self.child {
            child.paint(cx, painter);
        }
        if self.pull > 1.0 || self.refreshing {
            let h = if self.refreshing {
                28.0
            } else {
                self.pull.min(THRESHOLD)
            };
            let bar = Rect::from_xywh(
                self.bounds.left(),
                self.bounds.top(),
                self.bounds.width(),
                h,
            );
            painter.fill_rect(bar, cx.theme.bg_elevated);
            let label = if self.refreshing {
                "Refreshing"
            } else if self.pull >= THRESHOLD {
                "Release to refresh"
            } else {
                "Pull to refresh"
            };
            let font = Font::new();
            let metrics = font.measure_line(label, 0.9);
            painter.text(
                Point::new(
                    bar.left() + ((bar.width() - metrics.width) / 2.0).max(8.0),
                    bar.top() + ((bar.height() - metrics.height) / 2.0).max(4.0),
                ),
                TextRun::new(label, 0.9),
                cx.theme.fg_muted,
            );
        }
    }

    fn event(&mut self, cx: &mut EventCx<'_>, event: &Event) -> EventResult {
        match event {
            Event::PointerDown {
                pos,
                button: MouseButton::Left,
                ..
            } if self.bounds.contains(*pos) => {
                self.tracking = true;
                self.start_y = pos.y;
                self.pull = 0.0;
                if let Some(child) = self.child.as_mut() {
                    let _ = child.event(cx, event);
                }
                EventResult::Handled
            }
            Event::PointerMove { pos, .. } if self.tracking => {
                let dy = pos.y - self.start_y;
                if dy > SLOP {
                    self.pull = (dy - SLOP).min(THRESHOLD * 1.4);
                    cx.request_redraw();
                    return EventResult::Handled;
                }
                if let Some(child) = self.child.as_mut() {
                    return child.event(cx, event);
                }
                EventResult::Handled
            }
            Event::PointerUp {
                button: MouseButton::Left,
                ..
            } if self.tracking => {
                if self.pull > 0.0 {
                    self.finish_pull(cx);
                    return EventResult::Handled;
                }
                self.tracking = false;
                if let Some(child) = self.child.as_mut() {
                    return child.event(cx, event);
                }
                EventResult::Handled
            }
            Event::Tick { dt } => {
                if self.refreshing {
                    self.refresh_left -= *dt;
                    if self.refresh_left <= 0.0 {
                        self.refreshing = false;
                        cx.request_redraw();
                    } else {
                        cx.request_redraw();
                    }
                }
                if let Some(child) = self.child.as_mut() {
                    let _ = child.event(cx, event);
                }
                EventResult::Ignored
            }
            Event::TouchCancel { .. } => {
                self.pull = 0.0;
                self.tracking = false;
                EventResult::Handled
            }
            other => {
                if let Some(child) = self.child.as_mut() {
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
        Some(Semantics::new(Role::ScrollView, "refresh"))
    }

    fn child_widgets(&self) -> Vec<&dyn Widget> {
        self.child.iter().map(|c| c.as_ref()).collect()
    }
}
