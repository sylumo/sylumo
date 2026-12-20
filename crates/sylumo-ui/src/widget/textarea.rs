//! Multiline text area with caret, selection (keyboard and mouse drag), undo/redo, soft wrap,
//! vertical scrolling, and IME (preedit / commit / candidate position).
//!
//! Editing state lives in [`TextEdit`](super::text_edit::TextEdit) and is shared with [`TextInput`](super::TextInput).

use crate::event::{Event, EventCx, EventResult, KeyCode, MouseButton};
use crate::paint::{PaintCx, Painter};
use crate::widget::basics::next_id;
use crate::widget::semantics::{Role, Semantics};
use crate::widget::text_edit::{TextEdit, VisualLine, line_of_caret, wrap_ranges};
use crate::widget::{Widget, hit};
use sylumo_core::geometry::{Insets, Point, Rect, Size};
use sylumo_core::style::Cursor;
use sylumo_core::util::WidgetId;
use sylumo_draw::layout::{Constraints, LayoutCx};
use sylumo_draw::text::{Font, TextRun};

/// Wrapped view of the buffer, with preedit inserted at the caret.
struct View {
    /// Effective characters: the text with IME preedit inserted at the caret.
    chars: Vec<char>,
    lines: Vec<VisualLine>,
    /// Caret index in `chars`, after the preedit.
    caret: usize,
    plen: usize,
    raw_caret: usize,
}

pub struct TextArea {
    id: WidgetId,
    ed: TextEdit,
    bounds: Rect,
    inner: Rect,
    placeholder: String,
    rows: usize,
    ime_preedit: String,
    scroll_line: usize,
    /// Preferred x for vertical caret moves.
    goal_x: Option<f32>,
    line_h: f32,
    chrome: bool,
    on_change: Option<Box<dyn FnMut(&str, &mut EventCx<'_>)>>,
}

fn char_w(font: &Font, ch: char) -> f32 {
    let mut b = [0u8; 4];
    font.measure_line(ch.encode_utf8(&mut b), 1.0).width
}

impl TextArea {
    pub fn new() -> Self {
        Self {
            id: next_id(),
            ed: TextEdit::new(),
            bounds: Rect::ZERO,
            inner: Rect::ZERO,
            placeholder: String::new(),
            rows: 4,
            ime_preedit: String::new(),
            scroll_line: 0,
            goal_x: None,
            line_h: 16.0,
            chrome: true,
            on_change: None,
        }
    }

    /// Initial text, with the caret at the end.
    pub fn with_text(mut self, text: impl Into<String>) -> Self {
        self.ed.set_text(text);
        self
    }

    pub fn placeholder(mut self, text: impl Into<String>) -> Self {
        self.placeholder = text.into();
        self
    }

    pub fn rows(mut self, rows: usize) -> Self {
        self.rows = rows.max(1);
        self
    }

    /// Border, fill, and focus ring. `false` leaves only the text; the parent draws the chrome.
    pub fn chrome(mut self, chrome: bool) -> Self {
        self.chrome = chrome;
        self
    }

    pub fn on_change(mut self, f: impl FnMut(&str, &mut EventCx<'_>) + 'static) -> Self {
        self.on_change = Some(Box::new(f));
        self
    }

    pub fn text(&self) -> &str {
        &self.ed.text
    }

    /// Replace the text. This clears undo history and moves the caret to the end.
    pub fn set_text(&mut self, text: impl Into<String>) {
        self.ed.set_text(text);
        self.scroll_line = 0;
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

    fn view(&self, font: &Font, width: f32) -> View {
        let mut chars: Vec<char> = self.ed.text.chars().collect();
        let raw_caret = self.ed.caret.min(chars.len());
        let pre: Vec<char> = self
            .ime_preedit
            .chars()
            .filter(|c| !c.is_control())
            .collect();
        let plen = pre.len();
        chars.splice(raw_caret..raw_caret, pre);
        let text: String = chars.iter().collect();
        let lines = wrap_ranges(&text, width.max(1.0), |c| char_w(font, c));
        View {
            chars,
            lines,
            caret: raw_caret + plen,
            plen,
            raw_caret,
        }
    }

    /// Visual x, honoring BiDi, of effective character `at` on line `start..end`.
    fn line_x(font: &Font, chars: &[char], start: usize, end: usize, at: usize) -> f32 {
        let line: String = chars[start..end.max(start)].iter().collect();
        font.caret_x(&line, at.saturating_sub(start), 1.0)
    }

    /// Visual segments `(x0, x1)` for effective characters `a..b` on line `start..end`.
    fn line_spans(
        font: &Font,
        chars: &[char],
        start: usize,
        end: usize,
        a: usize,
        b: usize,
    ) -> Vec<(f32, f32)> {
        let line: String = chars[start..end].iter().collect();
        font.selection_spans(&line, a - start, b - start, 1.0)
    }

    /// Character index in the raw text, excluding preedit, nearest point `p`.
    fn index_at(&self, font: &Font, p: Point) -> usize {
        let v = self.view(font, self.inner.width());
        let row = ((p.y - self.inner.top()) / self.line_h).floor().max(0.0) as usize;
        let li = (self.scroll_line + row).min(v.lines.len() - 1);
        let l = v.lines[li];
        let rel = p.x - self.inner.left();
        let line: String = v.chars[l.start..l.end].iter().collect();
        let idx = l.start + font.index_at_x(&line, rel, 1.0);
        // Map the effective index back into the raw text, skipping preedit.
        if idx >= v.raw_caret + v.plen {
            idx - v.plen
        } else {
            idx.min(v.raw_caret)
        }
    }

    fn caret_x(&self, font: &Font, v: &View) -> (usize, f32) {
        let li = line_of_caret(&v.lines, v.caret);
        let l = v.lines[li];
        (li, Self::line_x(font, &v.chars, l.start, l.end, v.caret))
    }

    fn ensure_visible(&mut self, font: &Font) {
        let v = self.view(font, self.inner.width());
        let li = line_of_caret(&v.lines, v.caret);
        if li < self.scroll_line {
            self.scroll_line = li;
        } else if li >= self.scroll_line + self.rows {
            self.scroll_line = li + 1 - self.rows;
        }
        let max_scroll = v.lines.len().saturating_sub(self.rows);
        self.scroll_line = self.scroll_line.min(max_scroll);
    }

    /// Move the caret one visual line up or down, keeping the preferred x.
    fn move_vertical(&mut self, font: &Font, delta: isize, extend: bool) {
        let v = self.view(font, self.inner.width());
        let (li, x) = self.caret_x(font, &v);
        let goal = *self.goal_x.get_or_insert(x);
        let target = li as isize + delta;
        if target < 0 {
            self.ed.move_to(0, extend);
            return;
        }
        if target as usize >= v.lines.len() {
            self.ed.move_to(self.ed.len(), extend);
            return;
        }
        let l = v.lines[target as usize];
        let line: String = v.chars[l.start..l.end].iter().collect();
        let idx = l.start + font.index_at_x(&line, goal, 1.0);
        self.ed.move_to(idx, extend);
    }

    fn line_edge(&mut self, font: &Font, end: bool, extend: bool) {
        let v = self.view(font, self.inner.width());
        let li = line_of_caret(&v.lines, v.caret);
        let l = v.lines[li];
        self.ed.move_to(if end { l.end } else { l.start }, extend);
    }

    fn handle_key(
        &mut self,
        cx: &mut EventCx<'_>,
        key: KeyCode,
        m: crate::event::Modifiers,
    ) -> EventResult {
        let font = Font::new();
        let ctrl = m.ctrl || m.meta;
        let keep_goal = matches!(
            key,
            KeyCode::Up | KeyCode::Down | KeyCode::PageUp | KeyCode::PageDown
        );
        if !keep_goal {
            self.goal_x = None;
        }
        let mut changed = false;
        match key {
            KeyCode::Backspace => changed = self.ed.backspace(),
            KeyCode::Delete => changed = self.ed.delete(),
            KeyCode::Enter => changed = self.ed.insert_str("\n", true),
            KeyCode::Left => {
                let to = if self.ed.has_selection() && !m.shift {
                    self.ed.sel_range().0
                } else {
                    self.ed.caret.saturating_sub(1)
                };
                self.ed.move_to(to, m.shift);
            }
            KeyCode::Right => {
                let to = if self.ed.has_selection() && !m.shift {
                    self.ed.sel_range().1
                } else {
                    self.ed.caret + 1
                };
                self.ed.move_to(to, m.shift);
            }
            KeyCode::Up => self.move_vertical(&font, -1, m.shift),
            KeyCode::Down => self.move_vertical(&font, 1, m.shift),
            KeyCode::PageUp => self.move_vertical(&font, -(self.rows as isize), m.shift),
            KeyCode::PageDown => self.move_vertical(&font, self.rows as isize, m.shift),
            KeyCode::Home if ctrl => self.ed.move_to(0, m.shift),
            KeyCode::End if ctrl => self.ed.move_to(self.ed.len(), m.shift),
            KeyCode::Home => self.line_edge(&font, false, m.shift),
            KeyCode::End => self.line_edge(&font, true, m.shift),
            KeyCode::Char('a') if ctrl => self.ed.select_all(),
            KeyCode::Char('c') if ctrl => {
                if self.ed.has_selection() {
                    cx.clipboard_set = Some(self.ed.selected_text());
                }
            }
            KeyCode::Char('x') if ctrl => {
                if self.ed.has_selection() {
                    cx.clipboard_set = Some(self.ed.selected_text());
                    changed = self.ed.backspace();
                }
            }
            KeyCode::Char('v') if ctrl => {
                if let Some(paste) = cx.clipboard_get.clone() {
                    changed = self.ed.insert_str(&paste, true);
                }
            }
            KeyCode::Char('z') if ctrl && !m.shift => changed = self.ed.undo(),
            KeyCode::Char('z') | KeyCode::Char('y') if ctrl => changed = self.ed.redo(),
            _ => return EventResult::Ignored,
        }
        self.ime_preedit.clear();
        self.ensure_visible(&font);
        if changed {
            self.notify(cx);
        } else {
            cx.request_redraw();
        }
        EventResult::Handled
    }

    /// Publish the caret position so the IME candidate window follows it.
    fn publish_ime_position(&self, cx: &mut EventCx<'_>) {
        if !cx.is_focused(self.id) {
            return;
        }
        let font = Font::new();
        let v = self.view(&font, self.inner.width());
        let (li, x) = self.caret_x(&font, &v);
        let row = li.saturating_sub(self.scroll_line).min(self.rows) as f32;
        cx.ime_position = Some(Point::new(
            self.inner.left() + x,
            self.inner.top() + (row + 1.0) * self.line_h,
        ));
    }

    fn handle_event(&mut self, cx: &mut EventCx<'_>, event: &Event) -> EventResult {
        cx.register_focusable(self.id);
        match event {
            Event::PointerMove { pos, modifiers: _ } => {
                if cx.capture == Some(self.id) {
                    let font = Font::new();
                    let idx = self.index_at(&font, *pos);
                    self.ed.move_to(idx, true);
                    self.goal_x = None;
                    self.ensure_visible(&font);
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
            } if hit(self.bounds, cx, self.id, *pos) => {
                cx.set_focus(self.id);
                cx.set_capture(self.id);
                let font = Font::new();
                let idx = self.index_at(&font, *pos);
                self.ime_preedit.clear();
                self.goal_x = None;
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
            Event::PointerScroll { pos, delta_y, .. } if self.bounds.contains(*pos) => {
                let font = Font::new();
                let v = self.view(&font, self.inner.width());
                let max_scroll = v.lines.len().saturating_sub(self.rows);
                if max_scroll == 0 {
                    return EventResult::Ignored; // Let the parent ScrollView scroll.
                }
                let step = (*delta_y / self.line_h).round() as isize;
                let step = if step == 0 {
                    delta_y.signum() as isize
                } else {
                    step
                };
                let next = (self.scroll_line as isize - step).clamp(0, max_scroll as isize);
                self.scroll_line = next as usize;
                cx.request_redraw();
                EventResult::Handled
            }
            Event::TextInput { ch } if cx.is_focused(self.id) => {
                self.ime_preedit.clear();
                self.goal_x = None;
                let mut b = [0u8; 4];
                if self.ed.insert_str(ch.encode_utf8(&mut b), true) {
                    self.ensure_visible(&Font::new());
                    self.notify(cx);
                }
                EventResult::Handled
            }
            Event::KeyDown { key, modifiers, .. } if cx.is_focused(self.id) => {
                self.handle_key(cx, *key, *modifiers)
            }
            Event::ImeCommit { text } if cx.is_focused(self.id) => {
                self.ime_preedit.clear();
                if self.ed.insert_str(text, true) {
                    self.ensure_visible(&Font::new());
                    self.notify(cx);
                }
                EventResult::Handled
            }
            Event::ImePreedit { text } if cx.is_focused(self.id) => {
                self.ime_preedit = text.clone();
                cx.ime_preedit = text.clone();
                self.ensure_visible(&Font::new());
                cx.request_redraw();
                EventResult::Handled
            }
            _ => EventResult::Ignored,
        }
    }
}

impl Default for TextArea {
    fn default() -> Self {
        Self::new()
    }
}

impl Widget for TextArea {
    fn id(&self) -> WidgetId {
        self.id
    }

    fn layout(&mut self, cx: &mut LayoutCx<'_>, constraints: Constraints) -> Size {
        let font = Font::new();
        self.line_h = font
            .measure_line("Ag", 1.0)
            .height
            .max(font.cell_height() as f32);
        let pad = if self.chrome {
            Insets {
                left: 12.0,
                right: 12.0,
                top: 10.0,
                bottom: 10.0,
            }
        } else {
            Insets {
                left: 4.0,
                right: 4.0,
                top: 2.0,
                bottom: 2.0,
            }
        };
        let h = self.line_h * self.rows as f32 + pad.top + pad.bottom + 2.0;
        let w = if constraints.max_width.is_finite() {
            constraints.max_width
        } else {
            200.0
        };
        let size = constraints.constrain(Size::new(w.max(120.0), h.max(self.line_h + 8.0)));
        self.bounds = Rect::new(cx.origin, size);
        self.inner = self.bounds.inset(pad);
        size
    }

    fn paint(&self, cx: &PaintCx<'_>, painter: &mut Painter) {
        let theme = cx.theme;
        let focused = cx.focus == Some(self.id);
        if self.chrome {
            painter.fill_rounded_rect(self.bounds, theme.radius.value, theme.control);
            let border = if focused { theme.accent } else { theme.border };
            painter.stroke_rect(self.bounds, border, theme.border_width);
        }
        let inner = self.inner;
        let font = Font::new();

        painter.clip_push(inner);
        if self.ed.is_empty() && self.ime_preedit.is_empty() {
            for (i, line) in font
                .wrap(&self.placeholder, 1.0, inner.width().max(1.0))
                .iter()
                .enumerate()
            {
                let y = inner.top() + i as f32 * self.line_h;
                if y > inner.bottom() {
                    break;
                }
                painter.text(
                    Point::new(inner.left(), y + 2.0),
                    TextRun::new(line, 1.0),
                    theme.fg_muted,
                );
            }
        }

        let v = self.view(&font, inner.width());
        let first = self.scroll_line.min(v.lines.len().saturating_sub(1));
        let last = (first + self.rows + 1).min(v.lines.len());
        let (sel_a, sel_b) = if focused && self.ime_preedit.is_empty() && self.ed.has_selection() {
            self.ed.sel_range()
        } else {
            (0, 0)
        };
        let preedit_range = (v.raw_caret, v.raw_caret + v.plen);
        for li in first..last {
            let l = v.lines[li];
            let y = inner.top() + (li - first) as f32 * self.line_h;
            if sel_a != sel_b {
                let a = sel_a.max(l.start);
                let b = sel_b.min(l.end);
                let mut x_end = inner.left();
                if a < b {
                    let spans = Self::line_spans(&font, &v.chars, l.start, l.end, a, b);
                    for &(sx0, sx1) in &spans {
                        painter.fill_rect(
                            Rect::from_xywh(
                                inner.left() + sx0,
                                y,
                                (sx1 - sx0).max(1.0),
                                self.line_h,
                            ),
                            theme.accent.with_alpha(60),
                        );
                    }
                    x_end = inner.left() + spans.iter().map(|s| s.1).fold(0.0, f32::max);
                }
                let hard_break = li + 1 < v.lines.len() && v.lines[li + 1].start > l.end;
                if hard_break && sel_a <= l.end && sel_b > l.end {
                    if a >= b {
                        x_end = inner.left() + Self::line_x(&font, &v.chars, l.start, l.end, l.end);
                    }
                    painter.fill_rect(
                        Rect::from_xywh(x_end, y, 4.0, self.line_h),
                        theme.accent.with_alpha(60),
                    );
                }
            }
            if l.end > l.start {
                let s: String = v.chars[l.start..l.end].iter().collect();
                painter.text(
                    Point::new(inner.left(), y + 2.0),
                    TextRun::new(s, 1.0),
                    theme.foreground,
                );
            }
            if v.plen > 0 {
                let a = preedit_range.0.max(l.start);
                let b = preedit_range.1.min(l.end);
                if a < b {
                    for (sx0, sx1) in Self::line_spans(&font, &v.chars, l.start, l.end, a, b) {
                        painter.line(
                            Point::new(inner.left() + sx0, y + self.line_h - 2.0),
                            Point::new(inner.left() + sx1, y + self.line_h - 2.0),
                            theme.accent,
                        );
                    }
                }
            }
        }
        if focused {
            let (li, x) = self.caret_x(&font, &v);
            if li >= first && li < last {
                let y = inner.top() + (li - first) as f32 * self.line_h;
                let cxp = inner.left() + x;
                painter.line(
                    Point::new(cxp, y + 1.0),
                    Point::new(cxp, y + self.line_h - 1.0),
                    theme.foreground,
                );
            }
        }
        painter.clip_pop();
    }

    fn event(&mut self, cx: &mut EventCx<'_>, event: &Event) -> EventResult {
        let r = self.handle_event(cx, event);
        // Keep the IME candidate window attached to the caret, skipping per-frame ticks.
        if !matches!(event, Event::Tick { .. }) {
            self.publish_ime_position(cx);
        }
        r
    }

    fn bounds(&self) -> Rect {
        self.bounds
    }

    fn semantics(&self) -> Option<Semantics> {
        Some(Semantics::new(Role::TextField, "textarea").with_value(self.ed.text.clone()))
    }
}

#[cfg(test)]
mod bidi_tests {
    use super::*;

    #[test]
    fn caret_x_is_visual_for_mixed_text() {
        let f = Font::new();
        let chars: Vec<char> = "abc שלום".chars().collect();
        let x5 = TextArea::line_x(&f, &chars, 0, chars.len(), 5);
        let x6 = TextArea::line_x(&f, &chars, 0, chars.len(), 6);
        assert!(
            x6 < x5,
            "advancing logically through RTL moves the caret left"
        );
        let spans = TextArea::line_spans(&f, &chars, 0, chars.len(), 4, 6);
        assert_eq!(spans.len(), 1);
        assert!((spans[0].0 - x6).abs() < 0.01 && spans[0].1 > x5);
    }
}
