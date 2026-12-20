use crate::event::{Event, EventCx, EventResult, KeyCode, MouseButton};
use crate::paint::{PaintCx, Painter};
use crate::widget::basics::next_id;
use crate::widget::control::{control_font_scale, control_pad_x, focus_ring};
use crate::widget::semantics::{Role, Semantics};
use crate::widget::{Widget, hit};
use sylumo_core::color::Color;
use sylumo_core::geometry::{Rect, Size};
use sylumo_core::style::{ControlSize, Cursor, Variant};
use sylumo_core::util::WidgetId;
use sylumo_draw::layout::{Constraints, LayoutCx};
use sylumo_draw::text::{Font, TextRun};

pub struct Button {
    id: WidgetId,
    label: String,
    bounds: Rect,
    hovered: bool,
    pressed: bool,
    enabled: bool,
    variant: Variant,
    size: ControlSize,
    on_click: Option<Box<dyn FnMut(&mut EventCx<'_>)>>,
}

impl Button {
    pub fn new(label: impl Into<String>) -> Self {
        Self {
            id: next_id(),
            label: label.into(),
            bounds: Rect::ZERO,
            hovered: false,
            pressed: false,
            enabled: true,
            variant: Variant::Primary,
            size: ControlSize::Md,
            on_click: None,
        }
    }

    pub fn variant(mut self, variant: Variant) -> Self {
        self.variant = variant;
        self
    }

    pub fn size(mut self, size: ControlSize) -> Self {
        self.size = size;
        self
    }

    pub fn on_click(mut self, f: impl FnMut(&mut EventCx<'_>) + 'static) -> Self {
        self.on_click = Some(Box::new(f));
        self
    }

    pub fn enabled(mut self, enabled: bool) -> Self {
        self.enabled = enabled;
        self
    }

    pub fn label(&self) -> &str {
        &self.label
    }

    pub fn set_label(&mut self, label: impl Into<String>) {
        self.label = label.into();
    }

    fn fire(&mut self, cx: &mut EventCx<'_>) {
        if let Some(cb) = self.on_click.as_mut() {
            cb(cx);
        }
        cx.request_redraw();
    }

    fn background(&self, theme: &sylumo_core::style::Theme) -> Color {
        if !self.enabled {
            return theme.control_disabled;
        }
        match self.variant {
            Variant::Primary => {
                if self.pressed {
                    shift_rgb(theme.accent, -18)
                } else if self.hovered {
                    shift_rgb(theme.accent, 16)
                } else {
                    theme.accent
                }
            }
            Variant::Secondary => {
                if self.pressed {
                    theme.control_active
                } else if self.hovered {
                    theme.control_hover
                } else {
                    theme.control
                }
            }
            Variant::Ghost => {
                if self.pressed {
                    theme.control_active
                } else if self.hovered {
                    theme.control_hover
                } else {
                    Color::TRANSPARENT
                }
            }
            Variant::Danger => {
                if self.pressed {
                    theme.danger
                } else if self.hovered {
                    theme.danger.with_alpha(230)
                } else {
                    theme.danger
                }
            }
            Variant::Link => Color::TRANSPARENT,
        }
    }

    fn label_color(&self, theme: &sylumo_core::style::Theme) -> Color {
        if !self.enabled {
            return theme.fg_muted;
        }
        match self.variant {
            Variant::Primary => theme.accent_fg,
            Variant::Danger => theme.danger_fg,
            Variant::Link => theme.accent,
            _ => theme.foreground,
        }
    }
}

impl Widget for Button {
    fn id(&self) -> WidgetId {
        self.id
    }

    fn layout(&mut self, cx: &mut LayoutCx<'_>, constraints: Constraints) -> Size {
        let font = Font::new();
        let scale = control_font_scale(self.size);
        let text = font.measure_line(&self.label, scale);
        let pad_x = control_pad_x(self.size, cx.theme);
        let h = self.size.height_for(cx.theme.density);
        let size = constraints.constrain(Size::new(
            text.width + pad_x * 2.0,
            h.max(text.height + 4.0),
        ));
        self.bounds = Rect::new(cx.origin, size);
        size
    }

    fn paint(&self, cx: &PaintCx<'_>, painter: &mut Painter) {
        let theme = cx.theme;
        let radius = theme.radius.value;
        let bg = self.background(theme);
        if self.variant != Variant::Link && bg.a > 0 {
            painter.fill_rounded_rect(self.bounds, radius, bg);
        }
        if self.variant == Variant::Secondary {
            painter.stroke_rect(self.bounds, theme.border, theme.border_width);
        }
        let font = Font::new();
        let scale = control_font_scale(self.size);
        let text = font.measure_line(&self.label, scale);
        let tx = self.bounds.left() + (self.bounds.width() - text.width) / 2.0;
        let ty = self.bounds.top() + (self.bounds.height() - text.height) / 2.0;
        painter.text(
            sylumo_core::geometry::Point::new(tx, ty),
            TextRun::new(&self.label, scale),
            self.label_color(theme),
        );
        focus_ring(painter, self.bounds, theme, cx.focus == Some(self.id));
    }

    fn event(&mut self, cx: &mut EventCx<'_>, event: &Event) -> EventResult {
        if !self.enabled {
            return EventResult::Ignored;
        }
        cx.register_focusable(self.id);
        match event {
            Event::PointerMove { pos, .. } => {
                let inside = hit(self.bounds, cx, self.id, *pos);
                if inside {
                    cx.cursor = Cursor::Pointer;
                    cx.hover = Some(self.id);
                }
                if inside != self.hovered {
                    self.hovered = inside;
                    cx.request_redraw();
                }
                if inside {
                    EventResult::Handled
                } else {
                    EventResult::Ignored
                }
            }
            Event::PointerDown {
                pos,
                button: MouseButton::Left,
                ..
            } => {
                if hit(self.bounds, cx, self.id, *pos) {
                    self.pressed = true;
                    cx.set_capture(self.id);
                    cx.set_focus(self.id);
                    cx.request_redraw();
                    EventResult::Handled
                } else {
                    EventResult::Ignored
                }
            }
            Event::PointerUp {
                pos,
                button: MouseButton::Left,
                ..
            } => {
                let was = self.pressed;
                self.pressed = false;
                if cx.capture == Some(self.id) {
                    cx.clear_capture();
                }
                if was && hit(self.bounds, cx, self.id, *pos) {
                    self.fire(cx);
                    EventResult::Handled
                } else if was {
                    cx.request_redraw();
                    EventResult::Handled
                } else {
                    EventResult::Ignored
                }
            }
            Event::KeyDown {
                key: KeyCode::Enter | KeyCode::Space,
                ..
            } if cx.is_focused(self.id) => {
                self.fire(cx);
                EventResult::Handled
            }
            _ => EventResult::Ignored,
        }
    }

    fn bounds(&self) -> Rect {
        self.bounds
    }

    fn semantics(&self) -> Option<Semantics> {
        Some(Semantics::new(Role::Button, self.label.clone()).disabled(!self.enabled))
    }
}

fn shift_rgb(color: Color, delta: i16) -> Color {
    let ch = |v: u8| (v as i16 + delta).clamp(0, 255) as u8;
    Color::from_rgb(ch(color.r), ch(color.g), ch(color.b))
}
