//! Color swatch and a simple hex color picker.
//!
//! `ColorPicker` keyboard (when focused): Left/Right (and Up/Down) move through the palette and select a color,
//! Home/End jump to the first / last swatch, hex digits / `#` edit the hex field, and Backspace deletes.

use crate::event::{Event, EventCx, EventResult, KeyCode, MouseButton};
use crate::paint::{PaintCx, Painter};
use crate::widget::Widget;
use crate::widget::basics::next_id;
use crate::widget::control::focus_ring;
use sylumo_core::color::Color;
use sylumo_core::geometry::{Point, Rect, Size};
use sylumo_core::style::Cursor;
use sylumo_core::util::WidgetId;
use sylumo_draw::layout::{Constraints, LayoutCx};
use sylumo_draw::text::TextRun;

pub struct ColorSwatch {
    id: WidgetId,
    color: Color,
    bounds: Rect,
    on_pick: Option<Box<dyn FnMut(Color, &mut EventCx<'_>)>>,
}

impl ColorSwatch {
    pub fn new(color: Color) -> Self {
        Self {
            id: next_id(),
            color,
            bounds: Rect::ZERO,
            on_pick: None,
        }
    }

    pub fn on_pick(mut self, f: impl FnMut(Color, &mut EventCx<'_>) + 'static) -> Self {
        self.on_pick = Some(Box::new(f));
        self
    }
}

impl Widget for ColorSwatch {
    fn id(&self) -> WidgetId {
        self.id
    }

    fn layout(&mut self, cx: &mut LayoutCx<'_>, constraints: Constraints) -> Size {
        let size = constraints.constrain(Size::new(24.0, 24.0));
        self.bounds = Rect::new(cx.origin, size);
        size
    }

    fn paint(&self, cx: &PaintCx<'_>, painter: &mut Painter) {
        let theme = cx.theme;
        painter.fill_rounded_rect(self.bounds, theme.radius.value, self.color);
        painter.stroke_rect(self.bounds, theme.border, theme.border_width);
    }

    fn event(&mut self, cx: &mut EventCx<'_>, event: &Event) -> EventResult {
        match event {
            Event::PointerUp {
                pos,
                button: MouseButton::Left,
                ..
            } if self.bounds.contains(*pos) => {
                if let Some(cb) = self.on_pick.as_mut() {
                    cb(self.color, cx);
                }
                EventResult::Handled
            }
            Event::PointerMove { pos, .. } if self.bounds.contains(*pos) => {
                cx.cursor = Cursor::Pointer;
                EventResult::Ignored
            }
            _ => EventResult::Ignored,
        }
    }

    fn bounds(&self) -> Rect {
        self.bounds
    }
}

/// Color picker with a palette and a hex field.
pub struct ColorPicker {
    id: WidgetId,
    hex: String,
    palette: Vec<Color>,
    bounds: Rect,
    swatch_rects: Vec<Rect>,
    /// Palette index highlighted by the keyboard or the last click.
    cursor: Option<usize>,
    on_change: Option<Box<dyn FnMut(Color, &mut EventCx<'_>)>>,
}

impl ColorPicker {
    pub fn new(hex: impl Into<String>) -> Self {
        Self {
            id: next_id(),
            hex: hex.into(),
            palette: vec![
                Color::from_rgb(23, 23, 23),
                Color::from_rgb(185, 28, 28),
                Color::from_rgb(21, 128, 61),
                Color::from_rgb(161, 98, 7),
                Color::from_rgb(37, 99, 235),
                Color::from_rgb(147, 51, 234),
            ],
            bounds: Rect::ZERO,
            swatch_rects: Vec::new(),
            cursor: None,
            on_change: None,
        }
    }

    /// Invoked when a valid color is chosen from a swatch, the keyboard, or hex.
    pub fn on_change(mut self, f: impl FnMut(Color, &mut EventCx<'_>) + 'static) -> Self {
        self.on_change = Some(Box::new(f));
        self
    }

    /// Current hex text as entered, for example `#B91C1C`.
    pub fn hex(&self) -> &str {
        &self.hex
    }

    /// Current color, or black if the hex text is incomplete.
    pub fn color(&self) -> Color {
        self.current_color()
    }

    /// Palette index highlighted by the keyboard, if any.
    pub fn palette_cursor(&self) -> Option<usize> {
        self.cursor
    }

    fn pick_palette(&mut self, index: usize, cx: &mut EventCx<'_>) {
        let Some(c) = self.palette.get(index).copied() else {
            return;
        };
        self.cursor = Some(index);
        self.hex = format!("#{:02X}{:02X}{:02X}", c.r, c.g, c.b);
        if let Some(cb) = self.on_change.as_mut() {
            cb(c, cx);
        }
        cx.request_redraw();
    }

    /// Palette index matching the current hex, used as the starting point for arrow navigation.
    fn matching_index(&self) -> Option<usize> {
        let cur = parse_hex(&self.hex)?;
        self.palette
            .iter()
            .position(|c| (c.r, c.g, c.b) == (cur.r, cur.g, cur.b))
    }

    fn current_color(&self) -> Color {
        parse_hex(&self.hex).unwrap_or(Color::BLACK)
    }
}

impl Widget for ColorPicker {
    fn id(&self) -> WidgetId {
        self.id
    }

    fn layout(&mut self, cx: &mut LayoutCx<'_>, constraints: Constraints) -> Size {
        let w = 180.0;
        let h = 64.0;
        let size = constraints.constrain(Size::new(w, h));
        self.bounds = Rect::new(cx.origin, size);
        self.swatch_rects.clear();
        let mut x = cx.origin.x + 8.0;
        for _ in &self.palette {
            self.swatch_rects
                .push(Rect::from_xywh(x, cx.origin.y + 32.0, 22.0, 22.0));
            x += 26.0;
        }
        size
    }

    fn paint(&self, cx: &PaintCx<'_>, painter: &mut Painter) {
        let theme = cx.theme;
        let preview = Rect::from_xywh(
            self.bounds.left() + 8.0,
            self.bounds.top() + 8.0,
            24.0,
            24.0,
        );
        painter.fill_rounded_rect(preview, theme.radius.value, self.current_color());
        painter.stroke_rect(preview, theme.border, theme.border_width);
        painter.text(
            Point::new(self.bounds.left() + 40.0, self.bounds.top() + 12.0),
            TextRun::new(&self.hex, 0.95),
            theme.foreground,
        );
        for (i, color) in self.palette.iter().enumerate() {
            if let Some(r) = self.swatch_rects.get(i) {
                painter.fill_rounded_rect(*r, theme.radius.value, *color);
                painter.stroke_rect(*r, theme.border, theme.border_width);
                if self.cursor == Some(i) || self.matching_index() == Some(i) {
                    painter.stroke_rect(r.inflate(2.0), theme.border_strong, 2.0);
                }
            }
        }
        focus_ring(painter, self.bounds, theme, cx.focus == Some(self.id));
    }

    fn event(&mut self, cx: &mut EventCx<'_>, event: &Event) -> EventResult {
        cx.register_focusable(self.id);
        match event {
            Event::PointerUp {
                pos,
                button: MouseButton::Left,
                ..
            } => {
                if self.bounds.contains(*pos) {
                    cx.set_focus(self.id);
                }
                if let Some(i) = self.swatch_rects.iter().position(|r| r.contains(*pos)) {
                    self.pick_palette(i, cx);
                    return EventResult::Handled;
                }
            }
            Event::KeyDown { key, .. } if cx.is_focused(self.id) && !self.palette.is_empty() => {
                let n = self.palette.len();
                let cur = self.cursor.or_else(|| self.matching_index());
                let next = match key {
                    KeyCode::Right | KeyCode::Down => Some(cur.map_or(0, |i| (i + 1).min(n - 1))),
                    KeyCode::Left | KeyCode::Up => Some(cur.map_or(n - 1, |i| i.saturating_sub(1))),
                    KeyCode::Home => Some(0),
                    KeyCode::End => Some(n - 1),
                    KeyCode::Backspace => {
                        if self.hex.pop().is_some() {
                            self.cursor = None;
                            cx.request_redraw();
                        }
                        return EventResult::Handled;
                    }
                    _ => None,
                };
                if let Some(i) = next {
                    self.pick_palette(i, cx);
                    return EventResult::Handled;
                }
            }
            Event::PointerMove { pos, .. } => {
                if self.swatch_rects.iter().any(|r| r.contains(*pos)) {
                    cx.cursor = Cursor::Pointer;
                }
            }
            Event::TextInput { ch }
                if cx.is_focused(self.id) && (ch.is_ascii_hexdigit() || *ch == '#') =>
            {
                if self.hex.len() < 9 {
                    self.cursor = None;
                    self.hex.push(*ch);
                    if let Some(c) = parse_hex(&self.hex)
                        && let Some(cb) = self.on_change.as_mut()
                    {
                        cb(c, cx);
                    }
                    cx.request_redraw();
                }
                return EventResult::Handled;
            }
            _ => {}
        }
        EventResult::Ignored
    }

    fn bounds(&self) -> Rect {
        self.bounds
    }
}

fn parse_hex(s: &str) -> Option<Color> {
    let s = s.trim().trim_start_matches('#');
    if s.len() == 6 {
        let r = u8::from_str_radix(&s[0..2], 16).ok()?;
        let g = u8::from_str_radix(&s[2..4], 16).ok()?;
        let b = u8::from_str_radix(&s[4..6], 16).ok()?;
        Some(Color::from_rgb(r, g, b))
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn press(p: &mut ColorPicker, focused: bool, key: KeyCode) -> EventResult {
        let mut f = Vec::new();
        let mut cx = EventCx::new(&mut f);
        if focused {
            cx.focus = Some(p.id());
        }
        p.event(
            &mut cx,
            &Event::KeyDown {
                key,
                modifiers: Default::default(),
                repeat: false,
            },
        )
    }

    #[test]
    fn arrows_walk_palette_and_select() {
        use std::cell::RefCell;
        use std::rc::Rc;
        let seen: Rc<RefCell<Vec<Color>>> = Rc::default();
        let s2 = seen.clone();
        let mut p = ColorPicker::new("#171717").on_change(move |c, _| s2.borrow_mut().push(c));
        press(&mut p, true, KeyCode::Right);
        assert_eq!(p.palette_cursor(), Some(1));
        assert_eq!(p.hex(), "#B91C1C");
        press(&mut p, true, KeyCode::End);
        assert_eq!(p.palette_cursor(), Some(5));
        press(&mut p, true, KeyCode::Right);
        assert_eq!(p.palette_cursor(), Some(5));
        press(&mut p, true, KeyCode::Left);
        assert_eq!(p.palette_cursor(), Some(4));
        press(&mut p, true, KeyCode::Home);
        assert_eq!(p.hex(), "#171717");
        assert_eq!(p.color(), Color::from_rgb(23, 23, 23));
        assert!(seen.borrow().len() >= 5);
        assert_eq!(seen.borrow()[0], Color::from_rgb(185, 28, 28));
    }

    #[test]
    fn unfocused_ignores_keys_and_text() {
        let mut p = ColorPicker::new("#171717");
        let r = press(&mut p, false, KeyCode::Right);
        assert_eq!(r, EventResult::Ignored);
        let mut f = Vec::new();
        let mut cx = EventCx::new(&mut f);
        assert_eq!(
            p.event(&mut cx, &Event::TextInput { ch: 'a' }),
            EventResult::Ignored
        );
        assert_eq!(p.hex(), "#171717");
    }

    #[test]
    fn backspace_and_typing_edit_hex_when_focused() {
        let mut p = ColorPicker::new("#17");
        press(&mut p, true, KeyCode::Backspace);
        assert_eq!(p.hex(), "#1");
        let mut f = Vec::new();
        let mut cx = EventCx::new(&mut f);
        cx.focus = Some(p.id());
        p.event(&mut cx, &Event::TextInput { ch: 'f' });
        assert_eq!(p.hex(), "#1f");
    }
}
