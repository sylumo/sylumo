use crate::event::{Event, EventCx, EventResult, MouseButton};
use crate::paint::{PaintCx, Painter};
use crate::widget::basics::next_id;
use crate::widget::{BoxedWidget, Widget};
use sylumo_core::geometry::{Point, Rect, Size};
use sylumo_core::style::Cursor;
use sylumo_core::util::WidgetId;
use sylumo_draw::layout::{Constraints, LayoutCx};
use sylumo_draw::text::TextRun;

pub struct AccordionSection {
    title: String,
    child: Option<BoxedWidget>,
    open: bool,
    header: Rect,
    body_h: f32,
}

pub struct Accordion {
    id: WidgetId,
    sections: Vec<AccordionSection>,
    bounds: Rect,
    header_h: f32,
}

impl Accordion {
    pub fn new() -> Self {
        Self {
            id: next_id(),
            sections: Vec::new(),
            bounds: Rect::ZERO,
            header_h: 32.0,
        }
    }

    pub fn section(mut self, title: impl Into<String>, child: impl Widget + 'static) -> Self {
        self.sections.push(AccordionSection {
            title: title.into(),
            child: Some(Box::new(child)),
            open: false,
            header: Rect::ZERO,
            body_h: 40.0,
        });
        self
    }
}

impl Default for Accordion {
    fn default() -> Self {
        Self::new()
    }
}

impl Widget for Accordion {
    fn id(&self) -> WidgetId {
        self.id
    }

    fn layout(&mut self, cx: &mut LayoutCx<'_>, constraints: Constraints) -> Size {
        let w = constraints.max_width.min(400.0);
        let mut y = cx.origin.y;
        for section in &mut self.sections {
            section.header = Rect::from_xywh(cx.origin.x, y, w, self.header_h);
            y += self.header_h;
            if section.open {
                if let Some(child) = section.child.as_mut() {
                    let mut probe = LayoutCx {
                        origin: Point::ZERO,
                        theme: cx.theme,
                        scale: cx.scale,
                        safe_insets: sylumo_core::geometry::Insets::ZERO,
                        ime_insets: sylumo_core::geometry::Insets::ZERO,
                    };
                    section.body_h = child
                        .layout(&mut probe, Constraints::loose(Size::new(w, 200.0)))
                        .height;
                    let mut child_cx = cx.child(Point::new(cx.origin.x, y));
                    child.layout(
                        &mut child_cx,
                        Constraints::loose(Size::new(w, section.body_h)),
                    );
                }
                y += section.body_h;
            }
        }
        let size = constraints.constrain(Size::new(w, y - cx.origin.y));
        self.bounds = Rect::new(cx.origin, size);
        size
    }

    fn paint(&self, cx: &PaintCx<'_>, painter: &mut Painter) {
        let theme = cx.theme;
        for section in &self.sections {
            painter.fill_rounded_rect(section.header, theme.radius.value, theme.control);
            painter.stroke_rect(section.header, theme.border, theme.border_width);
            let mark = if section.open { "▾" } else { "▸" };
            painter.text(
                Point::new(section.header.left() + 8.0, section.header.top() + 8.0),
                TextRun::new(mark, 0.9),
                theme.fg_muted,
            );
            painter.text(
                Point::new(section.header.left() + 24.0, section.header.top() + 8.0),
                TextRun::new(&section.title, 0.95),
                theme.foreground,
            );
            if section.open
                && let Some(child) = &section.child
            {
                child.paint(cx, painter);
            }
        }
    }

    fn event(&mut self, cx: &mut EventCx<'_>, event: &Event) -> EventResult {
        match event {
            Event::PointerUp {
                pos,
                button: MouseButton::Left,
                ..
            } => {
                for section in &mut self.sections {
                    if section.header.contains(*pos) {
                        section.open = !section.open;
                        cx.request_redraw();
                        return EventResult::Handled;
                    }
                }
            }
            Event::PointerMove { pos, .. } => {
                for section in &self.sections {
                    if section.header.contains(*pos) {
                        cx.cursor = Cursor::Pointer;
                    }
                }
            }
            _ => {}
        }
        for section in &mut self.sections {
            if section.open
                && let Some(child) = section.child.as_mut()
                && child.event(cx, event) == EventResult::Handled
            {
                return EventResult::Handled;
            }
        }
        EventResult::Ignored
    }

    fn bounds(&self) -> Rect {
        self.bounds
    }
}
