//! Code editor with caret, selection, undo/redo, line numbers, no soft wrap, vertical and horizontal scrolling, and IME.
//!
//! The buffer is [`CodeBuffer`] over [`TextEdit`](super::text_edit::TextEdit). Text is drawn with a monospace font.

use crate::event::{Event, EventCx, EventResult, KeyCode, MouseButton};
use crate::paint::{PaintCx, Painter};
use crate::widget::basics::next_id;
use crate::widget::control::focus_ring;
use crate::widget::semantics::{Role, Semantics};
use crate::widget::text_edit::TextEdit;
use crate::widget::{Widget, hit};
use std::cell::RefCell;
use std::rc::Rc;
use sylumo_core::geometry::{Point, Rect, Size};
use sylumo_core::style::Cursor;
use sylumo_core::util::WidgetId;
use sylumo_draw::layout::{Constraints, LayoutCx};
#[cfg(feature = "sys-fonts")]
use sylumo_draw::text::px_for_scale;
use sylumo_draw::text::{Font, TextRun};

const SCALE: f32 = 0.95;
const GUTTER_PAD: f32 = 8.0;
const TEXT_PAD: f32 = 8.0;

/// Shared editor buffer that can be read and replaced without holding the tab widget.
#[derive(Clone)]
pub struct CodeBuffer {
    inner: Rc<RefCell<TextEdit>>,
}

impl CodeBuffer {
    pub fn new() -> Self {
        Self {
            inner: Rc::new(RefCell::new(TextEdit::new())),
        }
    }

    pub fn with_text(text: impl Into<String>) -> Self {
        let buf = Self::new();
        buf.set_text(text);
        buf
    }

    pub fn text(&self) -> String {
        self.inner.borrow().text.clone()
    }

    /// Replace the text, clearing undo and moving the caret to the end.
    pub fn set_text(&self, text: impl Into<String>) {
        self.inner.borrow_mut().set_text(text);
    }
}

impl Default for CodeBuffer {
    fn default() -> Self {
        Self::new()
    }
}

/// Multiline code editor without line wrapping.
pub struct CodeEditor {
    id: WidgetId,
    buf: CodeBuffer,
    bounds: Rect,
    inner: Rect,
    gutter: Rect,
    text_area: Rect,
    ime_preedit: String,
    scroll_line: usize,
    scroll_x: f32,
    goal_x: Option<f32>,
    line_h: f32,
    char_w: f32,
    gutter_w: f32,
    read_only: bool,
    on_change: Option<Box<dyn FnMut(&str, &mut EventCx<'_>)>>,
}

fn mono_width(text: &str, scale: f32) -> f32 {
    #[cfg(feature = "sys-fonts")]
    {
        let px = px_for_scale(scale);
        if let Ok(w) =
            sylumo_draw::text::SysFont::with_embedded_mono(px, |sf| sf.measure_width(text))
        {
            return w;
        }
    }
    Font::new().measure_line(text, scale).width
}

fn mono_caret_x(text: &str, char_index: usize) -> f32 {
    let prefix: String = text.chars().take(char_index).collect();
    mono_width(&prefix, SCALE)
}

fn mono_index_at_x(text: &str, x: f32) -> usize {
    if x <= 0.0 {
        return 0;
    }
    let mut prev = 0.0;
    for (i, (b, _)) in text.char_indices().enumerate() {
        let ch_len = text[b..].chars().next().map(|c| c.len_utf8()).unwrap_or(0);
        let next = mono_width(&text[..b + ch_len], SCALE);
        let mid = (prev + next) / 2.0;
        if mid >= x {
            return i;
        }
        prev = next;
    }
    text.chars().count()
}

fn line_ranges(chars: &[char]) -> Vec<(usize, usize)> {
    let mut out = Vec::new();
    let mut start = 0usize;
    for (i, c) in chars.iter().enumerate() {
        if *c == '\n' {
            out.push((start, i));
            start = i + 1;
        }
    }
    out.push((start, chars.len()));
    out
}

fn line_of_caret(lines: &[(usize, usize)], caret: usize) -> usize {
    for (i, &(_, end)) in lines.iter().enumerate() {
        if caret <= end {
            return i;
        }
    }
    lines.len().saturating_sub(1)
}

fn line_text(chars: &[char], start: usize, end: usize) -> String {
    chars[start..end.max(start)].iter().collect()
}

impl CodeEditor {
    pub fn new() -> Self {
        Self::from_buffer(CodeBuffer::new())
    }

    pub fn from_buffer(buf: CodeBuffer) -> Self {
        Self {
            id: next_id(),
            buf,
            bounds: Rect::ZERO,
            inner: Rect::ZERO,
            gutter: Rect::ZERO,
            text_area: Rect::ZERO,
            ime_preedit: String::new(),
            scroll_line: 0,
            scroll_x: 0.0,
            goal_x: None,
            line_h: 16.0,
            char_w: 8.0,
            gutter_w: 36.0,
            read_only: false,
            on_change: None,
        }
    }

    pub fn with_text(self, text: impl Into<String>) -> Self {
        self.buf.set_text(text);
        self
    }

    /// Read-only: typing, paste, and delete are ignored.
    pub fn read_only(mut self, on: bool) -> Self {
        self.read_only = on;
        self
    }

    pub fn set_read_only(&mut self, on: bool) {
        self.read_only = on;
    }

    pub fn on_change(mut self, f: impl FnMut(&str, &mut EventCx<'_>) + 'static) -> Self {
        self.on_change = Some(Box::new(f));
        self
    }

    pub fn buffer(&self) -> CodeBuffer {
        self.buf.clone()
    }

    pub fn text(&self) -> String {
        self.buf.text()
    }

    pub fn set_text(&mut self, text: impl Into<String>) {
        self.buf.set_text(text);
        self.scroll_line = 0;
        self.scroll_x = 0.0;
    }

    fn ed(&self) -> std::cell::Ref<'_, TextEdit> {
        self.buf.inner.borrow()
    }

    fn ed_mut(&self) -> std::cell::RefMut<'_, TextEdit> {
        self.buf.inner.borrow_mut()
    }

    fn notify(&mut self, cx: &mut EventCx<'_>) {
        if let Some(cb) = self.on_change.as_mut() {
            let text = self.buf.text();
            cb(&text, cx);
        }
        cx.request_redraw();
    }

    fn chars_with_preedit(&self) -> (Vec<char>, usize, usize, usize) {
        let ed = self.ed();
        let mut chars: Vec<char> = ed.text.chars().collect();
        let raw_caret = ed.caret.min(chars.len());
        let pre: Vec<char> = self
            .ime_preedit
            .chars()
            .filter(|c| !c.is_control())
            .collect();
        let plen = pre.len();
        chars.splice(raw_caret..raw_caret, pre);
        (chars, raw_caret + plen, plen, raw_caret)
    }

    fn visible_rows(&self) -> usize {
        ((self.text_area.height() / self.line_h).floor() as usize).max(1)
    }

    fn max_line_width(&self, chars: &[char], lines: &[(usize, usize)]) -> f32 {
        lines
            .iter()
            .map(|&(s, e)| mono_width(&line_text(chars, s, e), SCALE))
            .fold(0.0, f32::max)
    }

    fn index_at(&self, p: Point) -> usize {
        let (chars, _, plen, raw_caret) = self.chars_with_preedit();
        let lines = line_ranges(&chars);
        let row = ((p.y - self.text_area.top()) / self.line_h)
            .floor()
            .max(0.0) as usize;
        let li = (self.scroll_line + row).min(lines.len().saturating_sub(1));
        let (start, end) = lines[li];
        let line = line_text(&chars, start, end);
        let rel = (p.x - self.text_area.left() + self.scroll_x).max(0.0);
        let idx = start + mono_index_at_x(&line, rel);
        if idx >= raw_caret + plen {
            idx - plen
        } else {
            idx.min(raw_caret)
        }
    }

    fn caret_metrics(&self) -> (usize, f32) {
        let (chars, caret, _, _) = self.chars_with_preedit();
        let lines = line_ranges(&chars);
        let li = line_of_caret(&lines, caret);
        let (start, end) = lines[li];
        let line = line_text(&chars, start, end);
        let col = caret.saturating_sub(start).min(end.saturating_sub(start));
        (li, mono_caret_x(&line, col))
    }

    fn ensure_visible(&mut self) {
        let (li, x) = self.caret_metrics();
        let rows = self.visible_rows();
        if li < self.scroll_line {
            self.scroll_line = li;
        } else if li >= self.scroll_line + rows {
            self.scroll_line = li + 1 - rows;
        }
        let (chars, _, _, _) = self.chars_with_preedit();
        let lines = line_ranges(&chars);
        let max_scroll = lines.len().saturating_sub(rows);
        self.scroll_line = self.scroll_line.min(max_scroll);

        let view_w = self.text_area.width().max(1.0);
        if x < self.scroll_x {
            self.scroll_x = x;
        } else if x > self.scroll_x + view_w - self.char_w {
            self.scroll_x = (x - view_w + self.char_w).max(0.0);
        }
        let max_x = (self.max_line_width(&chars, &lines) - view_w).max(0.0);
        self.scroll_x = self.scroll_x.clamp(0.0, max_x);
    }

    fn move_vertical(&mut self, delta: isize, extend: bool) {
        let (chars, caret, plen, raw_caret) = self.chars_with_preedit();
        let lines = line_ranges(&chars);
        let li = line_of_caret(&lines, caret);
        let (start, end) = lines[li];
        let line = line_text(&chars, start, end);
        let x = *self
            .goal_x
            .get_or_insert(mono_caret_x(&line, caret.saturating_sub(start)));
        let target = li as isize + delta;
        if target < 0 {
            self.ed_mut().move_to(0, extend);
            return;
        }
        if target as usize >= lines.len() {
            let len = self.ed().len();
            self.ed_mut().move_to(len, extend);
            return;
        }
        let (ts, te) = lines[target as usize];
        let tline = line_text(&chars, ts, te);
        let mut idx = ts + mono_index_at_x(&tline, x);
        if plen > 0 {
            if idx >= raw_caret + plen {
                idx -= plen;
            } else {
                idx = idx.min(raw_caret);
            }
        }
        self.ed_mut().move_to(idx, extend);
    }

    fn line_edge(&mut self, end: bool, extend: bool) {
        let (chars, caret, plen, raw_caret) = self.chars_with_preedit();
        let lines = line_ranges(&chars);
        let li = line_of_caret(&lines, caret);
        let (start, stop) = lines[li];
        let mut idx = if end { stop } else { start };
        if plen > 0 {
            if idx >= raw_caret + plen {
                idx -= plen;
            } else {
                idx = idx.min(raw_caret);
            }
        }
        self.ed_mut().move_to(idx, extend);
    }

    fn handle_key(
        &mut self,
        cx: &mut EventCx<'_>,
        key: KeyCode,
        m: crate::event::Modifiers,
    ) -> EventResult {
        let ctrl = m.ctrl || m.meta;
        if ctrl && matches!(key, KeyCode::Char('s') | KeyCode::Char('S')) {
            return EventResult::Ignored;
        }
        let keep_goal = matches!(
            key,
            KeyCode::Up | KeyCode::Down | KeyCode::PageUp | KeyCode::PageDown
        );
        if !keep_goal {
            self.goal_x = None;
        }
        let mut changed = false;
        match key {
            KeyCode::Backspace if !self.read_only => changed = self.ed_mut().backspace(),
            KeyCode::Delete if !self.read_only => changed = self.ed_mut().delete(),
            KeyCode::Enter if !self.read_only => changed = self.ed_mut().insert_str("\n", true),
            KeyCode::Tab if !self.read_only => changed = self.ed_mut().insert_str("    ", true),
            KeyCode::Left => {
                let to = {
                    let ed = self.ed();
                    if ed.has_selection() && !m.shift {
                        ed.sel_range().0
                    } else {
                        ed.caret.saturating_sub(1)
                    }
                };
                self.ed_mut().move_to(to, m.shift);
            }
            KeyCode::Right => {
                let to = {
                    let ed = self.ed();
                    if ed.has_selection() && !m.shift {
                        ed.sel_range().1
                    } else {
                        ed.caret + 1
                    }
                };
                self.ed_mut().move_to(to, m.shift);
            }
            KeyCode::Up => self.move_vertical(-1, m.shift),
            KeyCode::Down => self.move_vertical(1, m.shift),
            KeyCode::PageUp => self.move_vertical(-(self.visible_rows() as isize), m.shift),
            KeyCode::PageDown => self.move_vertical(self.visible_rows() as isize, m.shift),
            KeyCode::Home if ctrl => self.ed_mut().move_to(0, m.shift),
            KeyCode::End if ctrl => {
                let len = self.ed().len();
                self.ed_mut().move_to(len, m.shift);
            }
            KeyCode::Home => self.line_edge(false, m.shift),
            KeyCode::End => self.line_edge(true, m.shift),
            KeyCode::Char('a') if ctrl => self.ed_mut().select_all(),
            KeyCode::Char('c') if ctrl => {
                let ed = self.ed();
                if ed.has_selection() {
                    cx.clipboard_set = Some(ed.selected_text());
                }
            }
            KeyCode::Char('x') if ctrl && !self.read_only => {
                let selected = {
                    let ed = self.ed();
                    ed.has_selection().then(|| ed.selected_text())
                };
                if let Some(sel) = selected {
                    cx.clipboard_set = Some(sel);
                    changed = self.ed_mut().backspace();
                }
            }
            KeyCode::Char('v') if ctrl && !self.read_only => {
                if let Some(paste) = cx.clipboard_get.clone() {
                    changed = self.ed_mut().insert_str(&paste, true);
                }
            }
            KeyCode::Char('z') if ctrl && !m.shift && !self.read_only => {
                changed = self.ed_mut().undo();
            }
            KeyCode::Char('z') | KeyCode::Char('y') if ctrl && !self.read_only => {
                changed = self.ed_mut().redo();
            }
            KeyCode::Backspace | KeyCode::Delete | KeyCode::Enter | KeyCode::Tab
                if self.read_only => {}
            _ => return EventResult::Ignored,
        }
        self.ime_preedit.clear();
        self.ensure_visible();
        if changed {
            self.notify(cx);
        } else {
            cx.request_redraw();
        }
        EventResult::Handled
    }

    fn publish_ime_position(&self, cx: &mut EventCx<'_>) {
        if !cx.is_focused(self.id) {
            return;
        }
        let (li, x) = self.caret_metrics();
        let row = li.saturating_sub(self.scroll_line) as f32;
        cx.ime_position = Some(Point::new(
            self.text_area.left() + x - self.scroll_x,
            self.text_area.top() + (row + 1.0) * self.line_h,
        ));
    }

    fn handle_event(&mut self, cx: &mut EventCx<'_>, event: &Event) -> EventResult {
        cx.register_focusable(self.id);
        match event {
            Event::PointerMove { pos, .. } => {
                if cx.capture == Some(self.id) {
                    let idx = self.index_at(*pos);
                    self.ed_mut().move_to(idx, true);
                    self.goal_x = None;
                    self.ensure_visible();
                    cx.cursor = Cursor::Text;
                    cx.request_redraw();
                    EventResult::Handled
                } else if hit(self.bounds, cx, self.id, *pos) {
                    cx.cursor = if self.gutter.contains(*pos) {
                        Cursor::Pointer
                    } else {
                        Cursor::Text
                    };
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
                let idx = if self.gutter.contains(*pos) {
                    let (chars, _, _, _) = self.chars_with_preedit();
                    let lines = line_ranges(&chars);
                    let row = ((pos.y - self.text_area.top()) / self.line_h)
                        .floor()
                        .max(0.0) as usize;
                    let li = (self.scroll_line + row).min(lines.len().saturating_sub(1));
                    lines[li].0
                } else {
                    self.index_at(*pos)
                };
                self.ime_preedit.clear();
                self.goal_x = None;
                self.ed_mut().move_to(idx, modifiers.shift);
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
            Event::PointerScroll {
                pos,
                delta_x,
                delta_y,
                modifiers,
            } if self.bounds.contains(*pos) => {
                let (chars, _, _, _) = self.chars_with_preedit();
                let lines = line_ranges(&chars);
                let rows = self.visible_rows();
                let max_scroll = lines.len().saturating_sub(rows);
                let view_w = self.text_area.width().max(1.0);
                let max_x = (self.max_line_width(&chars, &lines) - view_w).max(0.0);
                if modifiers.shift || delta_x.abs() > delta_y.abs() {
                    let dx = if delta_x.abs() > 0.1 {
                        *delta_x
                    } else {
                        *delta_y
                    };
                    self.scroll_x = (self.scroll_x - dx).clamp(0.0, max_x);
                } else if max_scroll > 0 {
                    let step = (*delta_y / self.line_h).round() as isize;
                    let step = if step == 0 {
                        delta_y.signum() as isize
                    } else {
                        step
                    };
                    let next = (self.scroll_line as isize - step).clamp(0, max_scroll as isize);
                    self.scroll_line = next as usize;
                } else if max_x <= 0.0 {
                    return EventResult::Ignored;
                }
                cx.request_redraw();
                EventResult::Handled
            }
            Event::TextInput { ch } if cx.is_focused(self.id) => {
                if self.read_only {
                    return EventResult::Handled;
                }
                self.ime_preedit.clear();
                self.goal_x = None;
                let mut b = [0u8; 4];
                if self.ed_mut().insert_str(ch.encode_utf8(&mut b), true) {
                    self.ensure_visible();
                    self.notify(cx);
                }
                EventResult::Handled
            }
            Event::KeyDown { key, modifiers, .. } if cx.is_focused(self.id) => {
                self.handle_key(cx, *key, *modifiers)
            }
            Event::ImeCommit { text } if cx.is_focused(self.id) => {
                if self.read_only {
                    return EventResult::Handled;
                }
                self.ime_preedit.clear();
                if self.ed_mut().insert_str(text, true) {
                    self.ensure_visible();
                    self.notify(cx);
                }
                EventResult::Handled
            }
            Event::ImePreedit { text } if cx.is_focused(self.id) => {
                if self.read_only {
                    return EventResult::Handled;
                }
                self.ime_preedit = text.clone();
                cx.ime_preedit = text.clone();
                self.ensure_visible();
                cx.request_redraw();
                EventResult::Handled
            }
            _ => EventResult::Ignored,
        }
    }
}

impl Default for CodeEditor {
    fn default() -> Self {
        Self::new()
    }
}

impl Widget for CodeEditor {
    fn id(&self) -> WidgetId {
        self.id
    }

    fn layout(&mut self, cx: &mut LayoutCx<'_>, constraints: Constraints) -> Size {
        let font = Font::new();
        self.line_h = font.line_height(SCALE).max(font.cell_height() as f32);
        self.char_w = mono_width("M", SCALE).max(1.0);
        let (chars, _, _, _) = self.chars_with_preedit();
        let nlines = line_ranges(&chars).len().max(1);
        let digits = nlines.to_string().len().max(2);
        self.gutter_w = GUTTER_PAD * 2.0 + digits as f32 * self.char_w;
        let w = if constraints.max_width.is_finite() {
            constraints.max_width
        } else {
            400.0
        };
        let h = if constraints.max_height.is_finite() {
            constraints.max_height
        } else {
            240.0
        };
        let size = constraints.constrain(Size::new(w.max(80.0), h.max(self.line_h + 8.0)));
        self.bounds = Rect::new(cx.origin, size);
        self.inner = self.bounds;
        self.gutter = Rect::from_xywh(
            self.bounds.left(),
            self.bounds.top(),
            self.gutter_w.min(self.bounds.width()),
            self.bounds.height(),
        );
        self.text_area = Rect::from_xywh(
            self.bounds.left() + self.gutter.width(),
            self.bounds.top() + 2.0,
            (self.bounds.width() - self.gutter.width() - TEXT_PAD).max(1.0),
            (self.bounds.height() - 4.0).max(1.0),
        );
        let _ = cx;
        size
    }

    fn paint(&self, cx: &PaintCx<'_>, painter: &mut Painter) {
        let theme = cx.theme;
        let focused = cx.focus == Some(self.id);
        painter.fill_rect(self.bounds, theme.background);
        painter.fill_rect(self.gutter, theme.bg_elevated);
        painter.line(
            Point::new(self.gutter.right(), self.gutter.top()),
            Point::new(self.gutter.right(), self.gutter.bottom()),
            theme.border,
        );

        let (chars, caret, plen, raw_caret) = self.chars_with_preedit();
        let lines = line_ranges(&chars);
        let rows = self.visible_rows();
        let first = self.scroll_line.min(lines.len().saturating_sub(1));
        let last = (first + rows + 1).min(lines.len());
        let (sel_a, sel_b) = {
            let ed = self.ed();
            if focused && self.ime_preedit.is_empty() && ed.has_selection() {
                ed.sel_range()
            } else {
                (0, 0)
            }
        };
        let caret_line = line_of_caret(&lines, caret);

        painter.clip_push(self.gutter);
        for li in first..last {
            let y = self.text_area.top() + (li - first) as f32 * self.line_h;
            let label = format!("{}", li + 1);
            let lw = mono_width(&label, SCALE);
            painter.text(
                Point::new(self.gutter.right() - GUTTER_PAD - lw, y),
                TextRun::mono(label, SCALE),
                if li == caret_line {
                    theme.foreground
                } else {
                    theme.fg_muted
                },
            );
        }
        painter.clip_pop();

        painter.clip_push(self.text_area);
        for li in first..last {
            let (start, end) = lines[li];
            let y = self.text_area.top() + (li - first) as f32 * self.line_h;
            if li == caret_line && focused {
                painter.fill_rect(
                    Rect::from_xywh(
                        self.text_area.left(),
                        y,
                        self.text_area.width(),
                        self.line_h,
                    ),
                    theme.accent.with_alpha(18),
                );
            }
            if sel_a != sel_b {
                let a = sel_a.max(start);
                let b = sel_b.min(end);
                if a < b {
                    let line = line_text(&chars, start, end);
                    let x0 = mono_caret_x(&line, a - start);
                    let x1 = mono_caret_x(&line, b - start);
                    painter.fill_rect(
                        Rect::from_xywh(
                            self.text_area.left() + x0 - self.scroll_x,
                            y,
                            (x1 - x0).max(1.0),
                            self.line_h,
                        ),
                        theme.accent.with_alpha(60),
                    );
                }
                let hard_break = li + 1 < lines.len() && lines[li + 1].0 > end;
                if hard_break && sel_a <= end && sel_b > end {
                    let line = line_text(&chars, start, end);
                    let x_end = mono_caret_x(&line, end - start);
                    painter.fill_rect(
                        Rect::from_xywh(
                            self.text_area.left() + x_end - self.scroll_x,
                            y,
                            4.0,
                            self.line_h,
                        ),
                        theme.accent.with_alpha(60),
                    );
                }
            }
            if end > start {
                let s = line_text(&chars, start, end);
                painter.text(
                    Point::new(self.text_area.left() - self.scroll_x, y),
                    TextRun::mono(s, SCALE),
                    theme.foreground,
                );
            }
            if plen > 0 {
                let a = raw_caret.max(start);
                let b = (raw_caret + plen).min(end);
                if a < b {
                    let line = line_text(&chars, start, end);
                    let x0 = mono_caret_x(&line, a - start);
                    let x1 = mono_caret_x(&line, b - start);
                    painter.line(
                        Point::new(
                            self.text_area.left() + x0 - self.scroll_x,
                            y + self.line_h - 2.0,
                        ),
                        Point::new(
                            self.text_area.left() + x1 - self.scroll_x,
                            y + self.line_h - 2.0,
                        ),
                        theme.accent,
                    );
                }
            }
        }
        if focused {
            let (li, x) = self.caret_metrics();
            if li >= first && li < last {
                let y = self.text_area.top() + (li - first) as f32 * self.line_h;
                let cxp = self.text_area.left() + x - self.scroll_x;
                painter.line(
                    Point::new(cxp, y + 1.0),
                    Point::new(cxp, y + self.line_h - 1.0),
                    theme.foreground,
                );
            }
        }
        painter.clip_pop();
        focus_ring(painter, self.bounds, theme, focused);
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
        Some(Semantics::new(Role::TextField, "code editor").with_value(self.buf.text()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::event::Modifiers;
    use sylumo_core::style::Theme;

    fn dispatch_event(
        root: &mut CodeEditor,
        event: &Event,
        focus: &mut Option<WidgetId>,
        capture: &mut Option<WidgetId>,
        pointer: Point,
    ) {
        let mut focusables = Vec::new();
        let mut ecx = EventCx::new(&mut focusables);
        ecx.pointer = pointer;
        ecx.focus = *focus;
        ecx.capture = *capture;
        let _ = root.event(&mut ecx, event);
        *focus = ecx.focus;
        *capture = ecx.capture;
    }

    fn layout(ed: &mut CodeEditor) {
        let theme = Theme::util_light();
        let mut cx = LayoutCx {
            origin: Point::ZERO,
            theme: &theme,
            scale: 1.0,
            safe_insets: sylumo_core::geometry::Insets::ZERO,
            ime_insets: sylumo_core::geometry::Insets::ZERO,
        };
        ed.layout(&mut cx, Constraints::tight(Size::new(400.0, 200.0)));
    }

    #[test]
    fn set_text_roundtrip_and_no_wrap_buffer() {
        let mut ed = CodeEditor::new().with_text("fn main() {\n    1\n}");
        layout(&mut ed);
        assert_eq!(ed.text(), "fn main() {\n    1\n}");
        ed.set_text("ab");
        assert_eq!(ed.text(), "ab");
        let buf = ed.buffer();
        buf.set_text("xy");
        assert_eq!(ed.text(), "xy");
    }

    #[test]
    fn read_only_ignores_text_input() {
        let mut ed = CodeEditor::new().with_text("hi").read_only(true);
        layout(&mut ed);
        let mut focus = Some(ed.id());
        let mut capture = None;
        dispatch_event(
            &mut ed,
            &Event::TextInput { ch: 'x' },
            &mut focus,
            &mut capture,
            Point::new(80.0, 20.0),
        );
        assert_eq!(ed.text(), "hi");
        dispatch_event(
            &mut ed,
            &Event::KeyDown {
                key: KeyCode::Char('s'),
                modifiers: Modifiers {
                    ctrl: true,
                    ..Modifiers::default()
                },
                repeat: false,
            },
            &mut focus,
            &mut capture,
            Point::new(80.0, 20.0),
        );
        assert_eq!(ed.text(), "hi");
    }
}
