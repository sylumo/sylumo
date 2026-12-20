//! Time picker for hours and minutes.
//!
//! Keyboard (when focused): Left/Right switch the hour and minute fields, Up/Down step the active field (wrapping),
//! PageUp/PageDown step by 10 minutes or 6 hours, and Home/End jump to the field minimum or maximum.
//! Time is displayed through [`sylumo_core::locale::format_time_for`].

use crate::event::{Event, EventCx, EventResult, KeyCode, MouseButton};
use crate::paint::{PaintCx, Painter};
use crate::widget::Widget;
use crate::widget::basics::next_id;
use crate::widget::control::focus_ring;
use sylumo_core::geometry::{Point, Rect, Size};
use sylumo_core::locale::{Locale, format_time_for};
use sylumo_core::style::Cursor;
use sylumo_core::util::WidgetId;
use sylumo_draw::layout::{Constraints, LayoutCx};
use sylumo_draw::text::{Font, TextRun};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TimeField {
    /// Hours, `0-23`.
    Hour,
    /// Minutes, `0-59`.
    Minute,
}

pub struct TimePicker {
    id: WidgetId,
    hour: u8,
    minute: u8,
    bounds: Rect,
    hour_up: Rect,
    hour_dn: Rect,
    min_up: Rect,
    min_dn: Rect,
    field: TimeField,
    locale: Locale,
    on_change: Option<Box<dyn FnMut(u8, u8, &mut EventCx<'_>)>>,
}

impl TimePicker {
    pub fn new(hour: u8, minute: u8) -> Self {
        Self {
            id: next_id(),
            hour: hour % 24,
            minute: minute % 60,
            bounds: Rect::ZERO,
            hour_up: Rect::ZERO,
            hour_dn: Rect::ZERO,
            min_up: Rect::ZERO,
            min_dn: Rect::ZERO,
            field: TimeField::Minute,
            locale: Locale::new("en"),
            on_change: None,
        }
    }

    /// Locale for the accessible label and value (default `en`).
    pub fn locale(mut self, locale: Locale) -> Self {
        self.locale = locale;
        self
    }

    /// Current time formatted for the locale (`HH:MM`).
    pub fn label(&self) -> String {
        format_time_for(&self.locale, u32::from(self.hour), u32::from(self.minute))
    }

    /// Called with `(hour, minute)` whenever the time changes.
    pub fn on_change(mut self, f: impl FnMut(u8, u8, &mut EventCx<'_>) + 'static) -> Self {
        self.on_change = Some(Box::new(f));
        self
    }

    pub fn time(&self) -> (u8, u8) {
        (self.hour, self.minute)
    }

    /// Set the time programmatically. Values wrap into range.
    pub fn set_time(&mut self, hour: u8, minute: u8) {
        self.hour = hour % 24;
        self.minute = minute % 60;
    }

    pub fn active_field(&self) -> TimeField {
        self.field
    }
}

impl TimePicker {
    fn bump_hour(&mut self, delta: i16) {
        let h = self.hour as i16 + delta;
        self.hour = h.rem_euclid(24) as u8;
    }

    fn bump_minute(&mut self, delta: i16) {
        let m = self.minute as i16 + delta;
        self.minute = m.rem_euclid(60) as u8;
    }

    fn notify(&mut self, cx: &mut EventCx<'_>) {
        if let Some(cb) = self.on_change.as_mut() {
            cb(self.hour, self.minute, cx);
        }
        cx.request_redraw();
    }
}

impl Widget for TimePicker {
    fn id(&self) -> WidgetId {
        self.id
    }

    fn layout(&mut self, cx: &mut LayoutCx<'_>, constraints: Constraints) -> Size {
        let w = 120.0;
        let h = 80.0;
        let size = constraints.constrain(Size::new(w, h));
        self.bounds = Rect::new(cx.origin, size);
        self.hour_up = Rect::from_xywh(cx.origin.x + 8.0, cx.origin.y + 4.0, 40.0, 16.0);
        self.hour_dn = Rect::from_xywh(cx.origin.x + 8.0, cx.origin.y + 56.0, 40.0, 16.0);
        self.min_up = Rect::from_xywh(cx.origin.x + 64.0, cx.origin.y + 4.0, 40.0, 16.0);
        self.min_dn = Rect::from_xywh(cx.origin.x + 64.0, cx.origin.y + 56.0, 40.0, 16.0);
        size
    }

    fn paint(&self, cx: &PaintCx<'_>, painter: &mut Painter) {
        let theme = cx.theme;
        painter.fill_rounded_rect(self.bounds, theme.radius.value, theme.control);
        painter.stroke_rect(self.bounds, theme.border, theme.border_width);
        let mut paint_btn = |r: Rect, label: &str| {
            painter.fill_rect(r, theme.control_hover);
            painter.text(
                Point::new(r.left() + 14.0, r.top() + 1.0),
                TextRun::new(label, 0.8),
                theme.foreground,
            );
        };
        paint_btn(self.hour_up, "▲");
        paint_btn(self.hour_dn, "▼");
        paint_btn(self.min_up, "▲");
        paint_btn(self.min_dn, "▼");
        // The locale-formatted time is centered; the field edited by the keyboard is highlighted behind its digits.
        let label = self.label();
        let font = Font::new();
        let scale = 1.1;
        let total = font.measure_line(&label, scale);
        let x0 = self.bounds.left() + (self.bounds.width() - total.width) / 2.0;
        let y = self.bounds.top() + 28.0;
        if let (Some(h), Some(hm)) = (label.get(..2), label.get(..3)) {
            let hour_w = font.measure_line(h, scale).width;
            let min_x = x0 + font.measure_line(hm, scale).width;
            let min_w = font.measure_line(label.get(3..).unwrap_or(""), scale).width;
            let (fx, fw) = match self.field {
                TimeField::Hour => (x0, hour_w),
                TimeField::Minute => (min_x, min_w),
            };
            if cx.focus == Some(self.id) {
                painter.fill_rect(
                    Rect::from_xywh(fx - 2.0, y - 2.0, fw + 4.0, total.height + 4.0),
                    theme.accent.with_alpha(40),
                );
            }
        }
        painter.text(
            Point::new(x0, y),
            TextRun::new(&label, scale),
            theme.foreground,
        );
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
                if self.hour_up.contains(*pos) {
                    self.field = TimeField::Hour;
                    self.bump_hour(1);
                    self.notify(cx);
                    return EventResult::Handled;
                }
                if self.hour_dn.contains(*pos) {
                    self.field = TimeField::Hour;
                    self.bump_hour(-1);
                    self.notify(cx);
                    return EventResult::Handled;
                }
                if self.min_up.contains(*pos) {
                    self.field = TimeField::Minute;
                    self.bump_minute(1);
                    self.notify(cx);
                    return EventResult::Handled;
                }
                if self.min_dn.contains(*pos) {
                    self.field = TimeField::Minute;
                    self.bump_minute(-1);
                    self.notify(cx);
                    return EventResult::Handled;
                }
            }
            Event::PointerMove { pos, .. } => {
                if self.hour_up.contains(*pos)
                    || self.hour_dn.contains(*pos)
                    || self.min_up.contains(*pos)
                    || self.min_dn.contains(*pos)
                {
                    cx.cursor = Cursor::Pointer;
                }
            }
            Event::KeyDown { key, .. } if cx.is_focused(self.id) => {
                let before = (self.hour, self.minute);
                match (key, self.field) {
                    (KeyCode::Left, _) => self.field = TimeField::Hour,
                    (KeyCode::Right, _) => self.field = TimeField::Minute,
                    (KeyCode::Up, TimeField::Hour) => self.bump_hour(1),
                    (KeyCode::Down, TimeField::Hour) => self.bump_hour(-1),
                    (KeyCode::Up, TimeField::Minute) => self.bump_minute(1),
                    (KeyCode::Down, TimeField::Minute) => self.bump_minute(-1),
                    (KeyCode::PageUp, TimeField::Hour) => self.bump_hour(6),
                    (KeyCode::PageDown, TimeField::Hour) => self.bump_hour(-6),
                    (KeyCode::PageUp, TimeField::Minute) => self.bump_minute(10),
                    (KeyCode::PageDown, TimeField::Minute) => self.bump_minute(-10),
                    (KeyCode::Home, TimeField::Hour) => self.hour = 0,
                    (KeyCode::End, TimeField::Hour) => self.hour = 23,
                    (KeyCode::Home, TimeField::Minute) => self.minute = 0,
                    (KeyCode::End, TimeField::Minute) => self.minute = 59,
                    _ => return EventResult::Ignored,
                }
                if (self.hour, self.minute) != before {
                    self.notify(cx);
                } else {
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

    fn semantics(&self) -> Option<crate::widget::Semantics> {
        let (h, m) = self.locale.time_unit_names();
        let mut s =
            crate::widget::Semantics::new(crate::widget::Role::Generic, self.locale.time_name());
        s.value = self.label();
        s.states = vec![
            format!("{h} {:02}", self.hour),
            format!("{m} {:02}", self.minute),
        ];
        Some(s)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn labels_follow_locale() {
        let tp = TimePicker::new(7, 5).locale(Locale::new("ru"));
        let sem = tp.semantics().unwrap();
        assert_eq!(sem.label, "Время");
        assert_eq!(sem.value, "07:05");
        assert_eq!(sem.states[0], "Часы 07");
        let dp = crate::widget::DatePicker::new(2026, 11, 15).locale(Locale::new("de"));
        assert_eq!(dp.title(), "November 2026");
        assert_eq!(dp.semantics().unwrap().value, "15.11.2026");
        let ru = crate::widget::DatePicker::new(2026, 3, 1).locale(Locale::new("ru"));
        assert_eq!(ru.title(), "Март 2026");
    }

    fn press(t: &mut TimePicker, focused: bool, key: KeyCode) -> EventResult {
        let mut f = Vec::new();
        let mut cx = EventCx::new(&mut f);
        if focused {
            cx.focus = Some(t.id());
        }
        t.event(
            &mut cx,
            &Event::KeyDown {
                key,
                modifiers: Default::default(),
                repeat: false,
            },
        )
    }

    #[test]
    fn arrows_edit_active_field_with_wrap() {
        let mut t = TimePicker::new(23, 59);
        assert_eq!(t.active_field(), TimeField::Minute);
        press(&mut t, true, KeyCode::Up);
        assert_eq!(t.time(), (23, 0));
        press(&mut t, true, KeyCode::Down);
        assert_eq!(t.time(), (23, 59));
        press(&mut t, true, KeyCode::Left);
        assert_eq!(t.active_field(), TimeField::Hour);
        press(&mut t, true, KeyCode::Up);
        assert_eq!(t.time(), (0, 59));
        press(&mut t, true, KeyCode::Down);
        press(&mut t, true, KeyCode::Down);
        assert_eq!(t.time(), (22, 59));
        press(&mut t, true, KeyCode::Right);
        press(&mut t, true, KeyCode::PageUp);
        assert_eq!(t.time(), (22, 9));
    }

    #[test]
    fn home_end_jump_within_field() {
        let mut t = TimePicker::new(7, 30);
        press(&mut t, true, KeyCode::End);
        assert_eq!(t.time(), (7, 59));
        press(&mut t, true, KeyCode::Home);
        assert_eq!(t.time(), (7, 0));
        press(&mut t, true, KeyCode::Left);
        press(&mut t, true, KeyCode::End);
        assert_eq!(t.time(), (23, 0));
    }

    #[test]
    fn unfocused_ignores_keys() {
        let mut t = TimePicker::new(7, 30);
        assert_eq!(press(&mut t, false, KeyCode::Up), EventResult::Ignored);
        assert_eq!(t.time(), (7, 30));
    }

    #[test]
    fn label_uses_locale_format_time() {
        let t = TimePicker::new(7, 5);
        assert_eq!(t.label(), sylumo_core::locale::format_time(7, 5));
    }

    #[test]
    fn change_callback_fires_only_on_change() {
        use std::cell::RefCell;
        use std::rc::Rc;
        let seen: Rc<RefCell<Vec<(u8, u8)>>> = Rc::default();
        let s2 = seen.clone();
        let mut t = TimePicker::new(0, 59).on_change(move |h, m, _| s2.borrow_mut().push((h, m)));
        press(&mut t, true, KeyCode::Up);
        press(&mut t, true, KeyCode::End);
        press(&mut t, true, KeyCode::End);
        assert_eq!(*seen.borrow(), vec![(0, 0), (0, 59)]);
    }
}
