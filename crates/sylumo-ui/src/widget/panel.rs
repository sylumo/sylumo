use crate::event::{Event, EventCx, EventResult};
use crate::paint::{PaintCx, Painter};
use crate::widget::basics::next_id;
use crate::widget::{BoxedWidget, Widget};
use sylumo_core::geometry::{Insets, Point, Rect, Size};
use sylumo_core::util::WidgetId;
use sylumo_draw::layout::{Constraints, LayoutCx};
use sylumo_draw::text::TextRun;

pub struct Panel {
    id: WidgetId,
    child: Option<BoxedWidget>,
    bounds: Rect,
    inner: Rect,
}

impl Panel {
    pub fn new() -> Self {
        Self {
            id: next_id(),
            child: None,
            bounds: Rect::ZERO,
            inner: Rect::ZERO,
        }
    }

    pub fn child(mut self, child: impl Widget + 'static) -> Self {
        self.child = Some(Box::new(child));
        self
    }
}

impl Default for Panel {
    fn default() -> Self {
        Self::new()
    }
}

impl Widget for Panel {
    fn id(&self) -> WidgetId {
        self.id
    }

    fn layout(&mut self, cx: &mut LayoutCx<'_>, constraints: Constraints) -> Size {
        let pad = Insets::all(8.0);
        let inner_c = constraints.deflate(pad.horizontal(), pad.vertical());
        let mut cs = Size::new(inner_c.max_width.min(200.0), 40.0);
        if let Some(child) = self.child.as_mut() {
            let mut probe = LayoutCx {
                origin: Point::ZERO,
                theme: cx.theme,
                scale: cx.scale,
                safe_insets: sylumo_core::geometry::Insets::ZERO,
                ime_insets: sylumo_core::geometry::Insets::ZERO,
            };
            cs = child.layout(&mut probe, inner_c);
        }
        let size = constraints.constrain(Size::new(
            cs.width + pad.horizontal(),
            cs.height + pad.vertical(),
        ));
        self.bounds = Rect::new(cx.origin, size);
        self.inner = self.bounds.inset(pad);
        if let Some(child) = self.child.as_mut() {
            let mut child_cx = cx.child(self.inner.origin);
            child.layout(&mut child_cx, Constraints::loose(self.inner.size));
        }
        size
    }

    fn paint(&self, cx: &PaintCx<'_>, painter: &mut Painter) {
        let theme = cx.theme;
        painter.fill_rect(self.bounds, theme.background);
        painter.stroke_rect(self.bounds, theme.border, theme.border_width);
        if let Some(child) = &self.child {
            child.paint(cx, painter);
        }
    }

    fn event(&mut self, cx: &mut EventCx<'_>, event: &Event) -> EventResult {
        if let Some(child) = self.child.as_mut() {
            return child.event(cx, event);
        }
        EventResult::Ignored
    }

    fn bounds(&self) -> Rect {
        self.bounds
    }

    fn child_widgets(&self) -> Vec<&dyn Widget> {
        self.child.iter().map(|c| c.as_ref()).collect()
    }
}

pub struct Section {
    id: WidgetId,
    title: String,
    child: Option<BoxedWidget>,
    bounds: Rect,
}

impl Section {
    pub fn new(title: impl Into<String>) -> Self {
        Self {
            id: next_id(),
            title: title.into(),
            child: None,
            bounds: Rect::ZERO,
        }
    }

    pub fn child(mut self, child: impl Widget + 'static) -> Self {
        self.child = Some(Box::new(child));
        self
    }
}

impl Widget for Section {
    fn id(&self) -> WidgetId {
        self.id
    }

    fn layout(&mut self, cx: &mut LayoutCx<'_>, constraints: Constraints) -> Size {
        let title_h = 22.0;
        let gap = 8.0;
        let inner_c = Constraints {
            min_height: 0.0,
            max_height: constraints.max_height - title_h - gap,
            ..constraints
        };
        let mut body_h = 0.0_f32;
        if let Some(child) = self.child.as_mut() {
            let mut probe = LayoutCx {
                origin: Point::ZERO,
                theme: cx.theme,
                scale: cx.scale,
                safe_insets: sylumo_core::geometry::Insets::ZERO,
                ime_insets: sylumo_core::geometry::Insets::ZERO,
            };
            body_h = child.layout(&mut probe, inner_c).height;
        }
        let w = if constraints.max_width.is_finite() {
            constraints.max_width
        } else {
            300.0
        };
        let size = constraints.constrain(Size::new(w, title_h + gap + body_h));
        self.bounds = Rect::new(cx.origin, size);
        if let Some(child) = self.child.as_mut() {
            let oy = cx.origin.y + title_h + gap;
            let mut child_cx = cx.child(Point::new(cx.origin.x, oy));
            child.layout(
                &mut child_cx,
                Constraints::loose(Size::new(w, body_h.max(0.0))),
            );
        }
        size
    }

    fn paint(&self, cx: &PaintCx<'_>, painter: &mut Painter) {
        let theme = cx.theme;
        painter.text(
            Point::new(self.bounds.left(), self.bounds.top()),
            TextRun::new(&self.title, 1.1),
            theme.foreground,
        );
        let sep_y = self.bounds.top() + 20.0;
        painter.stroke_rect(
            Rect::from_xywh(self.bounds.left(), sep_y, self.bounds.width(), 1.0),
            theme.border,
            1.0,
        );
        if let Some(child) = &self.child {
            child.paint(cx, painter);
        }
    }

    fn event(&mut self, cx: &mut EventCx<'_>, event: &Event) -> EventResult {
        if let Some(child) = self.child.as_mut() {
            return child.event(cx, event);
        }
        EventResult::Ignored
    }

    fn bounds(&self) -> Rect {
        self.bounds
    }

    fn child_widgets(&self) -> Vec<&dyn Widget> {
        self.child.iter().map(|c| c.as_ref()).collect()
    }
}
