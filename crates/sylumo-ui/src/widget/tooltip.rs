use crate::event::{Event, EventCx, EventResult};
use crate::paint::{PaintCx, Painter};
use crate::widget::basics::next_id;
use crate::widget::semantics::{Role, Semantics};
use crate::widget::{BoxedWidget, Widget};
use sylumo_core::geometry::{Point, Rect, Size};
use sylumo_core::util::WidgetId;
use sylumo_draw::layout::{Constraints, LayoutCx};
use sylumo_draw::text::{Font, TextRun};

/// Tooltip shown when the pointer hovers the child widget.
pub struct Tooltip {
    id: WidgetId,
    text: String,
    child: Option<BoxedWidget>,
    bounds: Rect,
    child_bounds: Rect,
    tip_bounds: Rect,
    show_tip: bool,
}

impl Tooltip {
    pub fn new(text: impl Into<String>, child: impl Widget + 'static) -> Self {
        Self {
            id: next_id(),
            text: text.into(),
            child: Some(Box::new(child)),
            bounds: Rect::ZERO,
            child_bounds: Rect::ZERO,
            tip_bounds: Rect::ZERO,
            show_tip: false,
        }
    }
}

impl Widget for Tooltip {
    fn id(&self) -> WidgetId {
        self.id
    }

    fn layout(&mut self, cx: &mut LayoutCx<'_>, constraints: Constraints) -> Size {
        let size = if let Some(child) = self.child.as_mut() {
            let mut child_cx = cx.child(cx.origin);
            child.layout(&mut child_cx, constraints)
        } else {
            Size::ZERO
        };
        let size = constraints.constrain(size);
        self.bounds = Rect::new(cx.origin, size);
        self.child_bounds = self.bounds;
        size
    }

    fn paint(&self, cx: &PaintCx<'_>, painter: &mut Painter) {
        if let Some(child) = self.child.as_ref() {
            let child_cx = PaintCx {
                theme: cx.theme,
                focus: cx.focus,
                scale: cx.scale,
                safe_insets: sylumo_core::geometry::Insets::ZERO,
                ime_insets: sylumo_core::geometry::Insets::ZERO,
            };
            child.paint(&child_cx, painter);
        }
        if self.show_tip && !self.text.is_empty() {
            let theme = cx.theme;
            painter.fill_rounded_rect(self.tip_bounds, theme.radius.value, theme.bg_elevated);
            painter.stroke_rect(self.tip_bounds, theme.border, theme.border_width);
            let pad = theme.spacing(0.5);
            painter.text(
                Point::new(self.tip_bounds.left() + pad, self.tip_bounds.top() + pad),
                TextRun::new(&self.text, 0.85),
                theme.foreground,
            );
        }
    }

    fn event(&mut self, cx: &mut EventCx<'_>, event: &Event) -> EventResult {
        let child_result = if let Some(child) = self.child.as_mut() {
            child.event(cx, event)
        } else {
            EventResult::Ignored
        };
        match event {
            Event::PointerMove { pos, .. } if !cx.from_touch => {
                let inside = self.child_bounds.contains(*pos);
                if inside != self.show_tip {
                    self.show_tip = inside;
                    if inside {
                        let font = Font::new();
                        let text = font.measure_line(&self.text, 0.85);
                        let pad = 8.0;
                        let w = text.width + pad * 2.0;
                        let h = text.height + pad * 2.0;
                        let x = self.bounds.left() + (self.bounds.width() - w) / 2.0;
                        let y = self.bounds.top() - h - 4.0;
                        self.tip_bounds = Rect::from_xywh(x, y, w, h);
                    }
                    cx.request_redraw();
                }
                child_result
            }
            _ => child_result,
        }
    }

    fn bounds(&self) -> Rect {
        self.bounds
    }

    fn semantics(&self) -> Option<Semantics> {
        Some(Semantics::new(Role::Tooltip, self.text.clone()))
    }

    fn child_widgets(&self) -> Vec<&dyn Widget> {
        self.child.iter().map(|c| c.as_ref()).collect()
    }
}
