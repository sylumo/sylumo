use crate::event::{Event, EventCx, EventResult, KeyCode, MouseButton};
use crate::paint::{PaintCx, Painter};
use crate::widget::basics::next_id;
use crate::widget::semantics::{Role, Semantics};
use crate::widget::{Widget, hit};
use sylumo_core::geometry::{Point, Rect, Size};
use sylumo_core::style::Cursor;
use sylumo_core::util::WidgetId;
use sylumo_draw::layout::{Constraints, LayoutCx};
use sylumo_draw::text::{Font, TextRun};

pub struct Checkbox {
    id: WidgetId,
    label: String,
    checked: bool,
    bounds: Rect,
    on_change: Option<Box<dyn FnMut(bool, &mut EventCx<'_>)>>,
}

impl Checkbox {
    pub fn new(label: impl Into<String>) -> Self {
        Self {
            id: next_id(),
            label: label.into(),
            checked: false,
            bounds: Rect::ZERO,
            on_change: None,
        }
    }

    pub fn checked(mut self, checked: bool) -> Self {
        self.checked = checked;
        self
    }

    pub fn on_change(mut self, f: impl FnMut(bool, &mut EventCx<'_>) + 'static) -> Self {
        self.on_change = Some(Box::new(f));
        self
    }

    pub fn is_checked(&self) -> bool {
        self.checked
    }

    pub fn set_checked(&mut self, checked: bool) {
        self.checked = checked;
    }

    fn toggle(&mut self, cx: &mut EventCx<'_>) {
        self.checked = !self.checked;
        if let Some(cb) = self.on_change.as_mut() {
            cb(self.checked, cx);
        }
        cx.request_redraw();
    }
}

impl Widget for Checkbox {
    fn id(&self) -> WidgetId {
        self.id
    }

    fn layout(&mut self, cx: &mut LayoutCx<'_>, constraints: Constraints) -> Size {
        let font = Font::new();
        let text = font.measure_line(&self.label, 1.0);
        let box_s = 14.0;
        let gap = cx.theme.spacing(1.0);
        let min_h = if cx.theme.density == sylumo_core::style::Density::Touch {
            44.0
        } else {
            text.height.max(box_s)
        };
        let size = constraints.constrain(Size::new(
            box_s + gap + text.width,
            min_h.max(text.height.max(box_s)),
        ));
        self.bounds = Rect::new(cx.origin, size);
        size
    }

    fn paint(&self, cx: &PaintCx<'_>, painter: &mut Painter) {
        let theme = cx.theme;
        let box_s = 14.0;
        let by = self.bounds.top() + (self.bounds.height() - box_s) / 2.0;
        let box_r = Rect::from_xywh(self.bounds.left(), by, box_s, box_s);
        painter.fill_rounded_rect(box_r, theme.radius.value, theme.control);
        painter.stroke_rect(
            box_r,
            if cx.focus == Some(self.id) {
                theme.border_strong
            } else {
                theme.border
            },
            theme.border_width,
        );
        if self.checked {
            painter.fill_rounded_rect(
                box_r.inset(sylumo_core::geometry::Insets::all(3.0)),
                1.0,
                theme.accent,
            );
        }
        let font = Font::new();
        let ty = self.bounds.top() + (self.bounds.height() - font.cell_height() as f32) / 2.0;
        painter.text(
            Point::new(self.bounds.left() + box_s + theme.spacing(1.0), ty),
            TextRun::new(&self.label, 1.0),
            theme.foreground,
        );
    }

    fn event(&mut self, cx: &mut EventCx<'_>, event: &Event) -> EventResult {
        cx.register_focusable(self.id);
        match event {
            Event::PointerMove { pos, .. } => {
                if hit(self.bounds, cx, self.id, *pos) {
                    cx.cursor = Cursor::Pointer;
                    cx.hover = Some(self.id);
                    EventResult::Handled
                } else {
                    EventResult::Ignored
                }
            }
            Event::PointerDown {
                pos,
                button: MouseButton::Left,
                ..
            } if hit(self.bounds, cx, self.id, *pos) => {
                cx.set_focus(self.id);
                self.toggle(cx);
                EventResult::Handled
            }
            Event::KeyDown {
                key: KeyCode::Space | KeyCode::Enter,
                ..
            } if cx.is_focused(self.id) => {
                self.toggle(cx);
                EventResult::Handled
            }
            _ => EventResult::Ignored,
        }
    }

    fn bounds(&self) -> Rect {
        self.bounds
    }

    fn semantics(&self) -> Option<Semantics> {
        Some(
            Semantics::new(Role::Checkbox, self.label.clone())
                .with_value(if self.checked { "true" } else { "false" })
                .checked(self.checked),
        )
    }
}
