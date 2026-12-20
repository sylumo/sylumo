use crate::event::{Event, EventCx, EventResult, KeyCode, MouseButton};
use crate::paint::{PaintCx, Painter};
use crate::widget::basics::next_id;
use crate::widget::semantics::{Role, Semantics};
use crate::widget::{Widget, hit};
use sylumo_core::geometry::{Rect, Size};
use sylumo_core::style::Cursor;
use sylumo_core::util::WidgetId;
use sylumo_draw::layout::{Constraints, LayoutCx};

pub struct Toggle {
    id: WidgetId,
    on: bool,
    bounds: Rect,
    on_change: Option<Box<dyn FnMut(bool, &mut EventCx<'_>)>>,
}

impl Toggle {
    pub fn new(on: bool) -> Self {
        Self {
            id: next_id(),
            on,
            bounds: Rect::ZERO,
            on_change: None,
        }
    }

    pub fn on_change(mut self, f: impl FnMut(bool, &mut EventCx<'_>) + 'static) -> Self {
        self.on_change = Some(Box::new(f));
        self
    }

    pub fn is_on(&self) -> bool {
        self.on
    }

    fn toggle(&mut self, cx: &mut EventCx<'_>) {
        self.on = !self.on;
        if let Some(cb) = self.on_change.as_mut() {
            cb(self.on, cx);
        }
        cx.request_redraw();
    }
}

impl Widget for Toggle {
    fn id(&self) -> WidgetId {
        self.id
    }

    fn layout(&mut self, cx: &mut LayoutCx<'_>, constraints: Constraints) -> Size {
        let h = if cx.theme.density == sylumo_core::style::Density::Touch {
            44.0
        } else {
            22.0
        };
        let w = if cx.theme.density == sylumo_core::style::Density::Touch {
            52.0
        } else {
            40.0
        };
        let size = constraints.constrain(Size::new(w, h));
        self.bounds = Rect::new(cx.origin, size);
        size
    }

    fn paint(&self, cx: &PaintCx<'_>, painter: &mut Painter) {
        let theme = cx.theme;
        let bg = if self.on {
            theme.accent
        } else {
            theme.control_active
        };
        painter.stroke_rect(self.bounds, theme.border, theme.border_width);
        painter.fill_rounded_rect(
            self.bounds.inset(sylumo_core::geometry::Insets::all(1.0)),
            self.bounds.height() / 2.0,
            bg,
        );
        let kn = self.bounds.height() - 4.0;
        let kx = if self.on {
            self.bounds.right() - kn - 2.0
        } else {
            self.bounds.left() + 2.0
        };
        let ky = self.bounds.top() + 2.0;
        painter.fill_rounded_rect(Rect::from_xywh(kx, ky, kn, kn), kn / 2.0, theme.control);
        if cx.focus == Some(self.id) {
            painter.stroke_rect(
                self.bounds.inflate(theme.focus_ring),
                theme.border_strong,
                theme.focus_ring.max(1.0),
            );
        }
    }

    fn event(&mut self, cx: &mut EventCx<'_>, event: &Event) -> EventResult {
        cx.register_focusable(self.id);
        match event {
            Event::PointerMove { pos, .. } => {
                if hit(self.bounds, cx, self.id, *pos) {
                    cx.cursor = Cursor::Pointer;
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
            Semantics::new(Role::Switch, "toggle")
                .with_value(if self.on { "on" } else { "off" })
                .checked(self.on),
        )
    }
}
