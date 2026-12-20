//! Simple month-grid date picker.
//!
//! Keyboard (when focused): Left/Right move by one day, Up/Down by one week (crossing into a neighboring month),
//! Home/End go to the first/last day of the month, and PageUp/PageDown go to the previous/next month (Shift: year).
//! The selected date is displayed through [`sylumo_core::locale::format_date_for`].

use crate::event::{Event, EventCx, EventResult, KeyCode, MouseButton};
use crate::paint::{PaintCx, Painter};
use crate::widget::Widget;
use crate::widget::basics::next_id;
use crate::widget::control::focus_ring;
use sylumo_core::geometry::{Point, Rect, Size};
use sylumo_core::locale::{Locale, format_date_for};
use sylumo_core::style::Cursor;
use sylumo_core::util::WidgetId;
use sylumo_draw::layout::{Constraints, LayoutCx};
use sylumo_draw::text::TextRun;

/// Number of days in `month` of `year` in the Gregorian calendar.
pub(crate) fn days_in_month(year: i32, month: u32) -> u32 {
    match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        _ => {
            if (year % 4 == 0 && year % 100 != 0) || year % 400 == 0 {
                29
            } else {
                28
            }
        }
    }
}

/// Days since 1970-01-01 for a civil date in the proleptic Gregorian calendar.
fn days_from_civil(y: i32, m: u32, d: u32) -> i64 {
    let y = i64::from(if m <= 2 { y - 1 } else { y });
    let era = y.div_euclid(400);
    let yoe = y.rem_euclid(400);
    let mp = (i64::from(m) + 9) % 12;
    let doy = (153 * mp + 2) / 5 + i64::from(d) - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

/// Inverse of [`days_from_civil`].
fn civil_from_days(z: i64) -> (i32, u32, u32) {
    let z = z + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    ((y + i64::from(m <= 2)) as i32, m, d)
}

/// Month-grid date picker with seven days per row.
pub struct DatePicker {
    id: WidgetId,
    year: i32,
    month: u32,
    selected_day: u32,
    bounds: Rect,
    day_cells: Vec<Rect>,
    locale: Locale,
    on_change: Option<Box<dyn FnMut(u32, &mut EventCx<'_>)>>,
    on_date_change: Option<Box<dyn FnMut(i32, u32, u32, &mut EventCx<'_>)>>,
}

impl DatePicker {
    pub fn new(year: i32, month: u32, day: u32) -> Self {
        Self {
            id: next_id(),
            year,
            month: month.clamp(1, 12),
            selected_day: day.clamp(1, days_in_month(year, month.clamp(1, 12))),
            bounds: Rect::ZERO,
            day_cells: Vec::new(),
            locale: Locale::new("en"),
            on_change: None,
            on_date_change: None,
        }
    }

    /// Selected date as `(year, month, day)`.
    pub fn date(&self) -> (i32, u32, u32) {
        (self.year, self.month, self.selected_day)
    }

    /// Selected date formatted for the picker's locale (`2026-11-15`, `15.11.2026`, ...).
    pub fn formatted(&self) -> String {
        format_date_for(&self.locale, self.year, self.month, self.selected_day)
    }

    /// Set the date programmatically, clamping the day to the month.
    pub fn set_date(&mut self, year: i32, month: u32, day: u32) {
        self.year = year;
        self.month = month.clamp(1, 12);
        self.selected_day = day.clamp(1, days_in_month(self.year, self.month));
    }

    /// Shift the selection by `delta` days, crossing months and years.
    pub fn shift_days(&mut self, delta: i64) {
        let z = days_from_civil(self.year, self.month, self.selected_day) + delta;
        let (y, m, d) = civil_from_days(z);
        self.year = y;
        self.month = m;
        self.selected_day = d;
    }

    /// Shift the selection by `delta` months, clamping the day.
    pub fn shift_months(&mut self, delta: i32) {
        let total = self.year * 12 + (self.month as i32 - 1) + delta;
        self.year = total.div_euclid(12);
        self.month = total.rem_euclid(12) as u32 + 1;
        self.selected_day = self.selected_day.min(days_in_month(self.year, self.month));
    }

    /// Invoked with `(year, month, day)` whenever the selection changes.
    pub fn on_date_change(
        mut self,
        f: impl FnMut(i32, u32, u32, &mut EventCx<'_>) + 'static,
    ) -> Self {
        self.on_date_change = Some(Box::new(f));
        self
    }

    fn notify(&mut self, cx: &mut EventCx<'_>) {
        if let Some(cb) = self.on_change.as_mut() {
            cb(self.selected_day, cx);
        }
        let (y, m, d) = (self.year, self.month, self.selected_day);
        if let Some(cb) = self.on_date_change.as_mut() {
            cb(y, m, d, cx);
        }
        cx.request_redraw();
    }

    /// Locale for the month title and the accessible date string (defaults to `en`).
    pub fn locale(mut self, locale: Locale) -> Self {
        self.locale = locale;
        self
    }

    /// Title text: localized month name and year, for example `November 2026`.
    pub fn title(&self) -> String {
        format!("{} {}", self.locale.month_name(self.month), self.year)
    }

    pub fn on_change(mut self, f: impl FnMut(u32, &mut EventCx<'_>) + 'static) -> Self {
        self.on_change = Some(Box::new(f));
        self
    }
}

impl Widget for DatePicker {
    fn id(&self) -> WidgetId {
        self.id
    }

    fn layout(&mut self, cx: &mut LayoutCx<'_>, constraints: Constraints) -> Size {
        let w = 224.0;
        let h = 200.0;
        let size = constraints.constrain(Size::new(w, h));
        self.bounds = Rect::new(cx.origin, size);
        self.day_cells.clear();
        let cols = 7_usize;
        let cell = 28.0;
        let grid_top = cx.origin.y + 36.0;
        for d in 1..=days_in_month(self.year, self.month) {
            let idx = (d - 1) as usize;
            let col = idx % cols;
            let row = idx / cols;
            self.day_cells.push(Rect::from_xywh(
                cx.origin.x + 8.0 + col as f32 * cell,
                grid_top + row as f32 * cell,
                cell,
                cell,
            ));
        }
        size
    }

    fn paint(&self, cx: &PaintCx<'_>, painter: &mut Painter) {
        let theme = cx.theme;
        painter.fill_rounded_rect(self.bounds, theme.radius.value, theme.bg_elevated);
        painter.stroke_rect(self.bounds, theme.border, theme.border_width);
        let title = self.title();
        painter.text(
            Point::new(self.bounds.left() + 8.0, self.bounds.top() + 10.0),
            TextRun::new(&title, 0.95),
            theme.foreground,
        );
        for (i, cell) in self.day_cells.iter().enumerate() {
            let day = (i + 1) as u32;
            if day == self.selected_day {
                painter.fill_rounded_rect(*cell, theme.radius.value, theme.accent);
                painter.text(
                    Point::new(cell.left() + 8.0, cell.top() + 6.0),
                    TextRun::new(format!("{day}"), 0.85),
                    theme.accent_fg,
                );
            } else {
                painter.text(
                    Point::new(cell.left() + 8.0, cell.top() + 6.0),
                    TextRun::new(format!("{day}"), 0.85),
                    theme.foreground,
                );
            }
        }
        painter.text(
            Point::new(self.bounds.left() + 8.0, self.bounds.bottom() - 22.0),
            TextRun::new(self.formatted(), 0.85),
            theme.fg_muted,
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
                for (i, cell) in self.day_cells.iter().enumerate() {
                    if cell.contains(*pos) {
                        self.selected_day = (i + 1) as u32;
                        cx.set_focus(self.id);
                        self.notify(cx);
                        return EventResult::Handled;
                    }
                }
            }
            Event::KeyDown { key, modifiers, .. } if cx.is_focused(self.id) => {
                let before = self.date();
                match key {
                    KeyCode::Left => self.shift_days(-1),
                    KeyCode::Right => self.shift_days(1),
                    KeyCode::Up => self.shift_days(-7),
                    KeyCode::Down => self.shift_days(7),
                    KeyCode::Home => self.selected_day = 1,
                    KeyCode::End => self.selected_day = days_in_month(self.year, self.month),
                    KeyCode::PageUp => self.shift_months(if modifiers.shift { -12 } else { -1 }),
                    KeyCode::PageDown => self.shift_months(if modifiers.shift { 12 } else { 1 }),
                    _ => return EventResult::Ignored,
                }
                if self.date() != before {
                    self.notify(cx);
                }
                return EventResult::Handled;
            }
            Event::PointerMove { pos, .. } if self.day_cells.iter().any(|c| c.contains(*pos)) => {
                cx.cursor = Cursor::Pointer;
            }
            _ => {}
        }
        EventResult::Ignored
    }

    fn bounds(&self) -> Rect {
        self.bounds
    }

    fn semantics(&self) -> Option<crate::widget::Semantics> {
        let mut s = crate::widget::Semantics::new(crate::widget::Role::Generic, self.title());
        s.value = self.formatted();
        Some(s)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::event::Modifiers;
    use sylumo_core::style::Theme;

    fn press(p: &mut DatePicker, key: KeyCode, modifiers: Modifiers) {
        let mut f = Vec::new();
        let mut cx = EventCx::new(&mut f);
        cx.focus = Some(p.id());
        p.event(
            &mut cx,
            &Event::KeyDown {
                key,
                modifiers,
                repeat: false,
            },
        );
    }

    fn k(p: &mut DatePicker, key: KeyCode) {
        press(p, key, Modifiers::default());
    }

    #[test]
    fn month_lengths_and_leap_years() {
        assert_eq!(days_in_month(2026, 2), 28);
        assert_eq!(days_in_month(2024, 2), 29);
        assert_eq!(days_in_month(1900, 2), 28);
        assert_eq!(days_in_month(2000, 2), 29);
        assert_eq!(days_in_month(2026, 11), 30);
    }

    #[test]
    fn civil_roundtrip() {
        for (y, m, d) in [(1970, 1, 1), (2000, 2, 29), (2026, 11, 15), (1969, 12, 31)] {
            assert_eq!(civil_from_days(days_from_civil(y, m, d)), (y, m, d));
        }
        assert_eq!(days_from_civil(1970, 1, 1), 0);
    }

    #[test]
    fn arrows_move_and_roll_over() {
        let mut p = DatePicker::new(2026, 11, 29);
        k(&mut p, KeyCode::Right);
        assert_eq!(p.date(), (2026, 11, 30));
        k(&mut p, KeyCode::Right);
        assert_eq!(p.date(), (2026, 12, 1));
        k(&mut p, KeyCode::Up);
        assert_eq!(p.date(), (2026, 11, 24));
        k(&mut p, KeyCode::Down);
        k(&mut p, KeyCode::Down);
        k(&mut p, KeyCode::Down);
        k(&mut p, KeyCode::Down);
        assert_eq!(p.date(), (2026, 12, 22));
        let mut p = DatePicker::new(2026, 1, 1);
        k(&mut p, KeyCode::Left);
        assert_eq!(p.date(), (2025, 12, 31));
    }

    #[test]
    fn home_end_and_paging() {
        let mut p = DatePicker::new(2026, 1, 31);
        k(&mut p, KeyCode::PageDown);
        assert_eq!(p.date(), (2026, 2, 28), "day clamps to the shorter month");
        k(&mut p, KeyCode::Home);
        assert_eq!(p.date(), (2026, 2, 1));
        k(&mut p, KeyCode::End);
        assert_eq!(p.date(), (2026, 2, 28));
        press(
            &mut p,
            KeyCode::PageUp,
            Modifiers {
                shift: true,
                ..Modifiers::default()
            },
        );
        assert_eq!(p.date(), (2025, 2, 28));
        k(&mut p, KeyCode::PageUp);
        assert_eq!(p.date(), (2025, 1, 28));
    }

    #[test]
    fn keys_ignored_when_unfocused() {
        let mut p = DatePicker::new(2026, 11, 15);
        let mut f = Vec::new();
        let mut cx = EventCx::new(&mut f);
        let r = p.event(
            &mut cx,
            &Event::KeyDown {
                key: KeyCode::Right,
                modifiers: Modifiers::default(),
                repeat: false,
            },
        );
        assert_eq!(r, EventResult::Ignored);
        assert_eq!(p.date(), (2026, 11, 15));
    }

    #[test]
    fn grid_matches_month_length_and_formats_by_locale() {
        let theme = Theme::util_light();
        let mut lcx = LayoutCx {
            origin: Point::ZERO,
            theme: &theme,
            scale: 1.0,
            safe_insets: sylumo_core::geometry::Insets::ZERO,
            ime_insets: sylumo_core::geometry::Insets::ZERO,
        };
        let mut p = DatePicker::new(2026, 2, 31);
        assert_eq!(p.date(), (2026, 2, 28));
        p.layout(&mut lcx, Constraints::loose(Size::new(400.0, 400.0)));
        assert_eq!(p.day_cells.len(), 28);
        assert_eq!(p.formatted(), "2026-02-28");
        let ru = DatePicker::new(2026, 11, 15).locale(Locale::new("ru"));
        assert_eq!(ru.formatted(), "15.11.2026");
    }

    #[test]
    fn callbacks_fire_on_keyboard_change() {
        use std::cell::RefCell;
        use std::rc::Rc;
        let seen: Rc<RefCell<Vec<(i32, u32, u32)>>> = Rc::default();
        let s2 = seen.clone();
        let mut p = DatePicker::new(2026, 11, 15)
            .on_date_change(move |y, m, d, _| s2.borrow_mut().push((y, m, d)));
        k(&mut p, KeyCode::Right);
        k(&mut p, KeyCode::Char('x'));
        assert_eq!(*seen.borrow(), vec![(2026, 11, 16)]);
    }
}
