//! Text input with selection, undo, IME, and password mode.

use crate::event::{Event, EventCx, EventResult, KeyCode, MouseButton};
use crate::paint::{PaintCx, Painter};
use crate::widget::basics::next_id;
use crate::widget::semantics::{Role, Semantics};
use crate::widget::text_edit::TextEdit;
use crate::widget::{Widget, hit};
use sylumo_core::geometry::{Insets, Point, Rect, Size};
use sylumo_core::style::Cursor;
use sylumo_core::util::WidgetId;
use sylumo_draw::layout::{Constraints, LayoutCx};
use sylumo_draw::text::{Font, TextRun};

/// Single-line text input.
///
/// Editing (caret, selection, undo/redo) is delegated to the shared [`TextEdit`] core, also used by [`TextArea`](super::TextArea).
pub struct TextInput {
    id: WidgetId,
    ed: TextEdit,
    bounds: Rect,
    placeholder: String,
    password: bool,
    disabled: bool,
    error: bool,
    ime_preedit: String,
    on_change: Option<Box<dyn FnMut(&str, &mut EventCx<'_>)>>,
    on_submit: Option<Box<dyn FnMut(&str, &mut EventCx<'_>)>>,
}

impl TextInput {
    pub fn new() -> Self {
        Self {
            id: next_id(),
            ed: TextEdit::new(),
            bounds: Rect::ZERO,
            placeholder: String::new(),
            password: false,
            disabled: false,
            error: false,
            ime_preedit: String::new(),
            on_change: None,
            on_submit: None,
        }
    }

    pub fn with_text(mut self, text: impl Into<String>) -> Self {
        self.ed.set_text(text);
        self
    }

    pub fn placeholder(mut self, text: impl Into<String>) -> Self {
        self.placeholder = text.into();
        self
    }

    /// Password mode that masks characters as dots.
    pub fn password(mut self, on: bool) -> Self {
        self.password = on;
        self
    }

    pub fn disabled(mut self, on: bool) -> Self {
        self.disabled = on;
        self
    }

    pub fn error(mut self, on: bool) -> Self {
        self.error = on;
        self
    }

    pub fn on_change(mut self, f: impl FnMut(&str, &mut EventCx<'_>) + 'static) -> Self {
        self.on_change = Some(Box::new(f));
        self
    }

    pub fn on_submit(mut self, f: impl FnMut(&str, &mut EventCx<'_>) + 'static) -> Self {
        self.on_submit = Some(Box::new(f));
        self
    }

    pub fn text(&self) -> &str {
        &self.ed.text
    }

    pub fn set_text(&mut self, text: impl Into<String>) {
        self.ed.set_text(text);
    }

    pub fn caret(&self) -> usize {
        self.ed.caret
    }

    /// Selected character range `(start, end)`, if any.
    pub fn selection(&self) -> Option<(usize, usize)> {
        self.ed.has_selection().then(|| self.ed.sel_range())
    }

    fn notify(&mut self, cx: &mut EventCx<'_>) {
        if let Some(cb) = self.on_change.as_mut() {
            cb(&self.ed.text, cx);
        }
        cx.request_redraw();
    }

    fn edit(&mut self, cx: &mut EventCx<'_>, f: impl FnOnce(&mut TextEdit) -> bool) {
        if self.disabled {
            return;
        }
        if f(&mut self.ed) {
            self.notify(cx);
        }
    }

    fn display_text(&self) -> String {
        if self.password {
            "•".repeat(self.ed.len())
        } else {
            self.ed.text.clone()
        }
    }

    /// Caret x in *visual* order, correct for mixed RTL and LTR text.
    fn caret_x(&self, font: &Font, inner_left: f32) -> f32 {
        inner_left + font.caret_x(&self.display_text(), self.ed.caret, 1.0)
    }

    /// Character index nearest `rel_x` in visual order. Inverse of `caret_x`.
    fn index_at_x(&self, font: &Font, rel_x: f32) -> usize {
        font.index_at_x(&self.display_text(), rel_x, 1.0)
    }

    fn inner_rect(&self) -> Rect {
        self.bounds.inset(Insets::symmetric(10.0, 6.0))
    }

    /// Publish the caret position so the IME candidate window follows it.
    fn publish_ime_position(&self, cx: &mut EventCx<'_>) {
        if self.disabled || !cx.is_focused(self.id) {
            return;
        }
        let inner = self.inner_rect();
        let x = self.caret_x(&Font::new(), inner.left());
        cx.ime_position = Some(Point::new(x, inner.bottom()));
    }
}

impl TextInput {
    fn handle_event(&mut self, cx: &mut EventCx<'_>, event: &Event) -> EventResult {
        if !self.disabled {
            cx.register_focusable(self.id);
        }
        match event {
            Event::PointerMove { pos, .. } => {
                if cx.capture == Some(self.id) {
                    let rel = (pos.x - self.inner_rect().left()).max(0.0);
                    let idx = self.index_at_x(&Font::new(), rel);
                    self.ed.move_to(idx, true);
                    cx.cursor = Cursor::Text;
                    cx.request_redraw();
                    EventResult::Handled
                } else if hit(self.bounds, cx, self.id, *pos) {
                    cx.cursor = Cursor::Text;
                    EventResult::Handled
                } else {
                    EventResult::Ignored
                }
            }
            Event::PointerDown {
                pos,
                button: MouseButton::Left,
                modifiers,
                ..
            } if hit(self.bounds, cx, self.id, *pos) && !self.disabled => {
                cx.set_focus(self.id);
                cx.set_capture(self.id);
                let rel = (pos.x - self.inner_rect().left()).max(0.0);
                let idx = self.index_at_x(&Font::new(), rel);
                self.ime_preedit.clear();
                self.ed.move_to(idx, modifiers.shift);
                cx.request_redraw();
                EventResult::Handled
            }
            Event::PointerUp {
                button: MouseButton::Left,
                ..
            } if cx.capture == Some(self.id) => {
                cx.clear_capture();
                EventResult::Handled
            }
            Event::TextInput { ch } if cx.is_focused(self.id) => {
                self.ime_preedit.clear();
                let mut b = [0u8; 4];
                let s = ch.encode_utf8(&mut b).to_string();
                self.edit(cx, |ed| ed.insert_str(&s, false));
                EventResult::Handled
            }
            Event::KeyDown { key, modifiers, .. } if cx.is_focused(self.id) => match key {
                KeyCode::Backspace => {
                    self.edit(cx, |ed| ed.backspace());
                    EventResult::Handled
                }
                KeyCode::Delete => {
                    self.edit(cx, |ed| ed.delete());
                    EventResult::Handled
                }
                KeyCode::Left => {
                    let to = if self.ed.has_selection() && !modifiers.shift {
                        self.ed.sel_range().0
                    } else {
                        self.ed.caret.saturating_sub(1)
                    };
                    self.ed.move_to(to, modifiers.shift);
                    cx.request_redraw();
                    EventResult::Handled
                }
                KeyCode::Right => {
                    let to = if self.ed.has_selection() && !modifiers.shift {
                        self.ed.sel_range().1
                    } else {
                        self.ed.caret + 1
                    };
                    self.ed.move_to(to, modifiers.shift);
                    cx.request_redraw();
                    EventResult::Handled
                }
                KeyCode::Home => {
                    self.ed.move_to(0, modifiers.shift);
                    cx.request_redraw();
                    EventResult::Handled
                }
                KeyCode::End => {
                    self.ed.move_to(self.ed.len(), modifiers.shift);
                    cx.request_redraw();
                    EventResult::Handled
                }
                KeyCode::Enter => {
                    if let Some(cb) = self.on_submit.as_mut() {
                        cb(&self.ed.text, cx);
                    }
                    EventResult::Handled
                }
                KeyCode::Char('a') if modifiers.ctrl || modifiers.meta => {
                    self.ed.select_all();
                    cx.request_redraw();
                    EventResult::Handled
                }
                KeyCode::Char('c') if modifiers.ctrl || modifiers.meta => {
                    if !self.password {
                        cx.clipboard_set = Some(if self.ed.has_selection() {
                            self.ed.selected_text()
                        } else {
                            self.ed.text.clone()
                        });
                    }
                    EventResult::Handled
                }
                KeyCode::Char('x') if modifiers.ctrl || modifiers.meta => {
                    if !self.password && self.ed.has_selection() {
                        cx.clipboard_set = Some(self.ed.selected_text());
                        self.edit(cx, |ed| ed.backspace());
                    }
                    EventResult::Handled
                }
                KeyCode::Char('v') if modifiers.ctrl || modifiers.meta => {
                    if let Some(paste) = cx.clipboard_get.clone() {
                        self.edit(cx, |ed| ed.insert_str(&paste, false));
                    }
                    EventResult::Handled
                }
                KeyCode::Char('z') if modifiers.ctrl && !modifiers.shift => {
                    self.edit(cx, |ed| ed.undo());
                    EventResult::Handled
                }
                KeyCode::Char('z') if modifiers.ctrl && modifiers.shift => {
                    self.edit(cx, |ed| ed.redo());
                    EventResult::Handled
                }
                KeyCode::Char('y') if modifiers.ctrl => {
                    self.edit(cx, |ed| ed.redo());
                    EventResult::Handled
                }
                _ => EventResult::Ignored,
            },
            Event::ImeCommit { text } if cx.is_focused(self.id) => {
                self.ime_preedit.clear();
                let t = text.clone();
                self.edit(cx, |ed| ed.insert_str(&t, false));
                EventResult::Handled
            }
            Event::ImePreedit { text } if cx.is_focused(self.id) => {
                self.ime_preedit = text.clone();
                cx.ime_preedit = text.clone();
                cx.request_redraw();
                EventResult::Handled
            }
            _ => EventResult::Ignored,
        }
    }
}

impl Default for TextInput {
    fn default() -> Self {
        Self::new()
    }
}

impl Widget for TextInput {
    fn id(&self) -> WidgetId {
        self.id
    }

    fn layout(&mut self, cx: &mut LayoutCx<'_>, constraints: Constraints) -> Size {
        let h = cx.theme.control_height(sylumo_core::style::ControlSize::Md);
        let w = if constraints.max_width.is_finite() {
            constraints.max_width
        } else {
            160.0
        };
        let size = constraints.constrain(Size::new(w.max(80.0), h.max(24.0)));
        self.bounds = Rect::new(cx.origin, size);
        size
    }

    fn paint(&self, cx: &PaintCx<'_>, painter: &mut Painter) {
        let theme = cx.theme;
        let bg = if self.disabled {
            theme.control_disabled
        } else {
            theme.bg_elevated
        };
        painter.fill_rounded_rect(self.bounds, theme.radius.value, bg);
        let border = if self.error {
            theme.danger
        } else if cx.focus == Some(self.id) {
            theme.accent
        } else {
            theme.border
        };
        painter.stroke_rect(self.bounds, border, theme.border_width);
        let inner = self.inner_rect();
        let font = Font::new();
        painter.clip_push(inner);

        let focused = cx.focus == Some(self.id);
        if focused && self.ed.has_selection() && !self.password {
            let (a, b) = self.ed.sel_range();
            let display = self.display_text();
            // One logical selection can span several visual segments in BiDi text.
            for (x0, x1) in font.selection_spans(&display, a, b, 1.0) {
                painter.fill_rect(
                    Rect::from_xywh(inner.left() + x0, inner.top(), x1 - x0, inner.height()),
                    theme.accent.with_alpha(60),
                );
            }
        }

        let (display, color) = if self.ed.is_empty() && self.ime_preedit.is_empty() {
            (self.placeholder.clone(), theme.fg_muted)
        } else {
            let mut d = self.display_text();
            if !self.ime_preedit.is_empty() {
                d.push_str(&self.ime_preedit);
            }
            (d, theme.foreground)
        };
        let text_h = font.line_height(1.0);
        let ty = inner.top() + ((inner.height() - text_h) / 2.0).max(0.0);
        painter.text(
            Point::new(inner.left(), ty),
            TextRun::new(&display, 1.0),
            color,
        );

        if focused && !self.disabled {
            let cx_pos = self.caret_x(&font, inner.left());
            painter.line(
                Point::new(cx_pos, inner.top() + 1.0),
                Point::new(cx_pos, inner.bottom() - 1.0),
                theme.foreground,
            );
            if !self.ime_preedit.is_empty() {
                let w = font.measure_line(&self.ime_preedit, 1.0).width;
                painter.line(
                    Point::new(cx_pos, inner.bottom() - 2.0),
                    Point::new(cx_pos + w, inner.bottom() - 2.0),
                    theme.accent,
                );
            }
        }
        painter.clip_pop();
    }

    fn event(&mut self, cx: &mut EventCx<'_>, event: &Event) -> EventResult {
        let r = self.handle_event(cx, event);
        if !matches!(event, Event::Tick { .. }) {
            self.publish_ime_position(cx);
        }
        r
    }

    fn bounds(&self) -> Rect {
        self.bounds
    }

    fn semantics(&self) -> Option<Semantics> {
        Some(
            Semantics::new(Role::TextField, "input").with_value(if self.password {
                String::new()
            } else {
                self.ed.text.clone()
            }),
        )
    }
}

#[cfg(test)]
mod bidi_tests {
    use super::*;

    #[test]
    fn caret_and_hit_test_follow_visual_order() {
        let t = TextInput::new().with_text("abc שלום");
        let f = Font::new();
        let mut t = t;
        t.ed.move_to(5, false);
        let x5 = t.caret_x(&f, 0.0);
        t.ed.move_to(6, false);
        let x6 = t.caret_x(&f, 0.0);
        assert!(x6 < x5);
        assert_eq!(t.index_at_x(&f, x6), 6);
        assert_eq!(t.index_at_x(&f, x5), 5);
    }
}
