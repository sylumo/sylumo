//! Drop-down Select / ComboBox.
//!
//! The list is virtualized: at most [`Select::max_visible_rows`] rows are laid out and painted, and the list scrolls with the wheel, arrows, and typeahead.

use crate::event::{Event, EventCx, EventResult, KeyCode, MouseButton};
use crate::paint::{PaintCx, Painter};
use crate::widget::basics::next_id;
use crate::widget::control::focus_ring;
use crate::widget::{Widget, hit};
use sylumo_core::geometry::{Point, Rect, Size};
use sylumo_core::util::WidgetId;
use sylumo_draw::layout::{Constraints, LayoutCx};
use sylumo_draw::text::TextRun;

pub struct Select {
    id: WidgetId,
    options: Vec<String>,
    selected: usize,
    open: bool,
    bounds: Rect,
    list_bounds: Rect,
    max_rows: usize,
    scroll: usize,
    filter: String,
    /// Seconds since the last typeahead keystroke. Idle time resets the filter.
    filter_idle: f32,
    /// Row highlighted by typeahead or arrows. Enter commits it.
    highlight: usize,
    on_change: Option<Box<dyn FnMut(usize, &mut EventCx<'_>)>>,
}

/// Row height in the drop-down, in logical pixels.
const ROW_H: f32 = 24.0;
/// Default number of list rows before the list starts scrolling.
const DEFAULT_MAX_ROWS: usize = 8;

/// Idle time after which the typeahead filter resets, in seconds.
const TYPEAHEAD_RESET: f32 = 1.2;

/// Index of the first option matching `filter` (case-insensitive prefix, then substring), or `None`.
/// Search starts at `from` so repeated identical keystrokes can cycle; the list wraps.
pub(crate) fn typeahead_match(options: &[String], filter: &str, from: usize) -> Option<usize> {
    if filter.is_empty() || options.is_empty() {
        return None;
    }
    let f = filter.to_lowercase();
    let n = options.len();
    let order = (0..n).map(|k| (from + k) % n);
    order
        .clone()
        .find(|&i| options[i].to_lowercase().starts_with(&f))
        .or_else(|| {
            order
                .into_iter()
                .find(|&i| options[i].to_lowercase().contains(&f))
        })
}

impl Select {
    pub fn new(options: impl IntoIterator<Item = impl Into<String>>) -> Self {
        Self {
            id: next_id(),
            options: options.into_iter().map(|s| s.into()).collect(),
            selected: 0,
            open: false,
            bounds: Rect::ZERO,
            list_bounds: Rect::ZERO,
            max_rows: DEFAULT_MAX_ROWS,
            scroll: 0,
            filter: String::new(),
            filter_idle: 0.0,
            highlight: 0,
            on_change: None,
        }
    }

    /// Current typeahead filter. Non-empty only while the list is open and the user is typing.
    pub fn filter(&self) -> &str {
        &self.filter
    }

    pub fn highlighted_index(&self) -> usize {
        self.highlight
    }

    pub fn is_open(&self) -> bool {
        self.open
    }

    /// Maximum number of visible rows in the open list (at least 1).
    pub fn max_visible_rows(mut self, rows: usize) -> Self {
        self.max_rows = rows.max(1);
        self
    }

    /// Number of list rows visible at once (`min(options, max rows)`).
    pub fn visible_rows(&self) -> usize {
        self.options.len().min(self.max_rows)
    }

    /// Index of the first currently visible list row.
    pub fn scroll_offset(&self) -> usize {
        self.scroll
    }

    /// Range of option indices painted while the list is open.
    pub fn painted_range(&self) -> std::ops::Range<usize> {
        let end = (self.scroll + self.visible_rows()).min(self.options.len());
        self.scroll.min(end)..end
    }

    fn max_scroll(&self) -> usize {
        self.options.len().saturating_sub(self.visible_rows())
    }

    fn ensure_highlight_visible(&mut self) {
        let vis = self.visible_rows().max(1);
        if self.highlight < self.scroll {
            self.scroll = self.highlight;
        } else if self.highlight >= self.scroll + vis {
            self.scroll = self.highlight + 1 - vis;
        }
        self.scroll = self.scroll.min(self.max_scroll());
    }

    fn open_list(&mut self) {
        self.open = true;
        self.highlight = self.selected;
        self.filter.clear();
        self.filter_idle = 0.0;
        self.scroll = 0;
        self.ensure_highlight_visible();
    }

    fn close_list(&mut self) {
        self.open = false;
        self.filter.clear();
    }

    fn commit(&mut self, idx: usize, cx: &mut EventCx<'_>) {
        self.selected = idx;
        self.close_list();
        if let Some(cb) = self.on_change.as_mut() {
            cb(idx, cx);
        }
        cx.request_redraw();
    }

    /// Called with the selected index when the selection changes.
    pub fn on_change(mut self, f: impl FnMut(usize, &mut EventCx<'_>) + 'static) -> Self {
        self.on_change = Some(Box::new(f));
        self
    }

    pub fn selected_index(&self) -> usize {
        self.selected
    }
}

pub type ComboBox = Select;

impl Widget for Select {
    fn id(&self) -> WidgetId {
        self.id
    }

    fn layout(&mut self, cx: &mut LayoutCx<'_>, constraints: Constraints) -> Size {
        let w = constraints.max_width.min(200.0);
        let h = 32.0;
        let list_h = self.visible_rows() as f32 * ROW_H;
        let total_h = if self.open { h + list_h } else { h };
        let size = constraints.constrain(Size::new(w, total_h));
        self.bounds = Rect::from_xywh(cx.origin.x, cx.origin.y, w, h);
        self.list_bounds = Rect::from_xywh(cx.origin.x, cx.origin.y + h, w, list_h);
        self.bounds = Rect::new(cx.origin, Size::new(w, h));
        size
    }

    fn paint(&self, cx: &PaintCx<'_>, painter: &mut Painter) {
        let theme = cx.theme;
        painter.fill_rounded_rect(self.bounds, theme.radius.value, theme.control);
        painter.stroke_rect(self.bounds, theme.border, theme.border_width);
        let label = if self.open && !self.filter.is_empty() {
            self.filter.as_str()
        } else {
            self.options
                .get(self.selected)
                .map(|s| s.as_str())
                .unwrap_or("-")
        };
        painter.text(
            Point::new(self.bounds.left() + 8.0, self.bounds.top() + 8.0),
            TextRun::new(label, 0.95),
            theme.foreground,
        );
        painter.text(
            Point::new(self.bounds.right() - 16.0, self.bounds.top() + 8.0),
            TextRun::new("▾", 0.9),
            theme.fg_muted,
        );
        focus_ring(painter, self.bounds, theme, cx.focus == Some(self.id));
        if self.open {
            painter.fill_rounded_rect(self.list_bounds, theme.radius.value, theme.bg_elevated);
            painter.stroke_rect(self.list_bounds, theme.border, theme.border_width);
            let range = self.painted_range();
            for i in range {
                let opt = &self.options[i];
                let y = self.list_bounds.top() + (i - self.scroll) as f32 * ROW_H;
                let row =
                    Rect::from_xywh(self.list_bounds.left(), y, self.list_bounds.width(), ROW_H);
                if i == self.highlight {
                    painter.fill_rect(row, theme.control_hover);
                }
                painter.text(
                    Point::new(row.left() + 8.0, row.top() + 5.0),
                    TextRun::new(opt, 0.9),
                    theme.foreground,
                );
            }
            if self.options.len() > self.visible_rows() {
                let total = self.options.len() as f32;
                let vis = self.visible_rows() as f32;
                let track = self.list_bounds.height();
                let thumb_h = (track * vis / total).max(16.0).min(track);
                let t = self.scroll as f32 / self.max_scroll().max(1) as f32;
                painter.fill_rounded_rect(
                    Rect::from_xywh(
                        self.list_bounds.right() - 6.0,
                        self.list_bounds.top() + (track - thumb_h) * t,
                        4.0,
                        thumb_h,
                    ),
                    2.0,
                    theme.fg_muted.with_alpha(160),
                );
            }
        }
    }

    fn event(&mut self, cx: &mut EventCx<'_>, event: &Event) -> EventResult {
        cx.register_focusable(self.id);
        match event {
            Event::PointerDown {
                pos,
                button: MouseButton::Left,
                ..
            } => {
                if self.open && self.list_bounds.contains(*pos) {
                    let idx =
                        self.scroll + ((pos.y - self.list_bounds.top()) / ROW_H).floor() as usize;
                    if idx < self.options.len() {
                        self.commit(idx, cx);
                    }
                    return EventResult::Handled;
                }
                if hit(self.bounds, cx, self.id, *pos) {
                    if self.open {
                        self.close_list();
                    } else {
                        self.open_list();
                    }
                    cx.set_focus(self.id);
                    cx.request_redraw();
                    return EventResult::Handled;
                }
                if self.open {
                    self.close_list();
                    cx.request_redraw();
                }
            }
            Event::PointerScroll { pos, delta_y, .. }
                if self.open
                    && self.options.len() > self.visible_rows()
                    && (self.list_bounds.contains(*pos) || self.bounds.contains(*pos)) =>
            {
                // `delta_y` is in logical pixels; positive means scroll up, matching `List`.
                let rows = (*delta_y / ROW_H).round() as i32;
                let rows = if rows == 0 {
                    delta_y.signum() as i32
                } else {
                    rows
                };
                let max = self.max_scroll() as i32;
                self.scroll = (self.scroll as i32 - rows).clamp(0, max) as usize;
                cx.request_redraw();
                return EventResult::Handled;
            }
            Event::KeyDown {
                key: KeyCode::Enter | KeyCode::Space,
                ..
            } if !self.open && cx.is_focused(self.id) => {
                self.open_list();
                cx.request_redraw();
                return EventResult::Handled;
            }
            Event::KeyDown {
                key: KeyCode::Escape,
                ..
            } if self.open => {
                if self.filter.is_empty() {
                    self.close_list();
                } else {
                    self.filter.clear(); // First Escape clears the filter.
                }
                cx.request_redraw();
                return EventResult::Handled;
            }
            Event::KeyDown {
                key: KeyCode::Enter,
                ..
            } if self.open => {
                self.commit(self.highlight.min(self.options.len().saturating_sub(1)), cx);
                return EventResult::Handled;
            }
            Event::KeyDown {
                key: KeyCode::Down, ..
            } if self.open => {
                self.filter.clear();
                self.highlight = (self.highlight + 1).min(self.options.len().saturating_sub(1));
                self.ensure_highlight_visible();
                cx.request_redraw();
                return EventResult::Handled;
            }
            Event::KeyDown {
                key: KeyCode::Up, ..
            } if self.open => {
                self.filter.clear();
                self.highlight = self.highlight.saturating_sub(1);
                self.ensure_highlight_visible();
                cx.request_redraw();
                return EventResult::Handled;
            }
            Event::KeyDown {
                key: KeyCode::Backspace,
                ..
            } if self.open && !self.filter.is_empty() => {
                self.filter.pop();
                self.filter_idle = 0.0;
                if let Some(i) = typeahead_match(&self.options, &self.filter, 0) {
                    self.highlight = i;
                    self.ensure_highlight_visible();
                }
                cx.request_redraw();
                return EventResult::Handled;
            }
            Event::TextInput { ch } if self.open && !ch.is_control() => {
                // Space with an empty filter is not a typeahead character.
                if !(*ch == ' ' && self.filter.is_empty()) {
                    self.filter.push(*ch);
                    self.filter_idle = 0.0;
                    if let Some(i) = typeahead_match(&self.options, &self.filter, 0) {
                        self.highlight = i;
                        self.ensure_highlight_visible();
                    }
                    cx.request_redraw();
                    return EventResult::Handled;
                }
            }
            Event::Tick { dt } if self.open && !self.filter.is_empty() => {
                self.filter_idle += *dt;
                if self.filter_idle >= TYPEAHEAD_RESET {
                    self.filter.clear();
                    cx.request_redraw();
                }
            }
            _ => {}
        }
        EventResult::Ignored
    }

    fn bounds(&self) -> Rect {
        if self.open {
            self.bounds.union(self.list_bounds)
        } else {
            self.bounds
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;

    fn opts() -> Vec<String> {
        ["Apple", "Banana", "Blueberry", "Cherry"]
            .iter()
            .map(|s| s.to_string())
            .collect()
    }

    fn dispatch_event(
        root: &mut Select,
        event: &Event,
        focus: &mut Option<sylumo_core::util::WidgetId>,
        capture: &mut Option<sylumo_core::util::WidgetId>,
        pointer: sylumo_core::geometry::Point,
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

    #[test]
    fn typeahead_prefix_then_substring() {
        let o = opts();
        assert_eq!(typeahead_match(&o, "b", 0), Some(1));
        assert_eq!(typeahead_match(&o, "BL", 0), Some(2));
        assert_eq!(typeahead_match(&o, "err", 0), Some(2)); // Substring fallback matches Blueberry.
        assert_eq!(typeahead_match(&o, "zzz", 0), None);
        assert_eq!(typeahead_match(&o, "", 0), None);
    }

    #[test]
    fn select_typeahead_filters_while_open() {
        use sylumo_core::geometry::Point;
        use sylumo_core::util::WidgetId;
        let theme = sylumo_core::style::Theme::util_light();
        let mut sel = Select::new(["Apple", "Banana", "Blueberry", "Cherry"]);
        let mut lcx = LayoutCx {
            origin: Point::ZERO,
            theme: &theme,
            scale: 1.0,
            safe_insets: sylumo_core::geometry::Insets::ZERO,
            ime_insets: sylumo_core::geometry::Insets::ZERO,
        };
        sel.layout(&mut lcx, Constraints::loose(Size::new(300.0, 300.0)));
        let (mut focus, mut capture): (Option<WidgetId>, Option<WidgetId>) = (None, None);
        let mut send = |sel: &mut Select, ev: Event| {
            dispatch_event(sel, &ev, &mut focus, &mut capture, Point::ZERO)
        };
        send(&mut sel, Event::TextInput { ch: 'c' });
        assert_eq!(sel.filter(), "");
        let click = Event::PointerDown {
            pos: Point::new(10.0, 10.0),
            button: MouseButton::Left,
            modifiers: Default::default(),
        };
        send(&mut sel, click);
        assert!(sel.is_open());
        send(&mut sel, Event::TextInput { ch: 'b' });
        send(&mut sel, Event::TextInput { ch: 'l' });
        assert_eq!(sel.filter(), "bl");
        assert_eq!(sel.highlighted_index(), 2);
        send(
            &mut sel,
            Event::KeyDown {
                key: KeyCode::Backspace,
                modifiers: Default::default(),
                repeat: false,
            },
        );
        assert_eq!(sel.filter(), "b");
        assert_eq!(sel.highlighted_index(), 1);
        send(
            &mut sel,
            Event::KeyDown {
                key: KeyCode::Enter,
                modifiers: Default::default(),
                repeat: false,
            },
        );
        assert!(!sel.is_open());
        assert_eq!(sel.selected_index(), 1);
        assert_eq!(sel.filter(), "");
    }

    #[test]
    fn typeahead_filter_resets_after_idle() {
        use sylumo_core::geometry::Point;
        use sylumo_core::util::WidgetId;
        let theme = sylumo_core::style::Theme::util_light();
        let mut sel = Select::new(["Apple", "Banana"]);
        let mut lcx = LayoutCx {
            origin: Point::ZERO,
            theme: &theme,
            scale: 1.0,
            safe_insets: sylumo_core::geometry::Insets::ZERO,
            ime_insets: sylumo_core::geometry::Insets::ZERO,
        };
        sel.layout(&mut lcx, Constraints::loose(Size::new(300.0, 300.0)));
        let (mut focus, mut capture): (Option<WidgetId>, Option<WidgetId>) = (None, None);
        let mut send = |sel: &mut Select, ev: Event| {
            dispatch_event(sel, &ev, &mut focus, &mut capture, Point::ZERO)
        };
        send(
            &mut sel,
            Event::PointerDown {
                pos: Point::new(10.0, 10.0),
                button: MouseButton::Left,
                modifiers: Default::default(),
            },
        );
        send(&mut sel, Event::TextInput { ch: 'b' });
        assert_eq!(sel.filter(), "b");
        send(&mut sel, Event::Tick { dt: 2.0 });
        assert_eq!(sel.filter(), "");
    }

    fn setup(n: usize) -> Select {
        let theme = sylumo_core::style::Theme::util_light();
        let mut sel = Select::new((0..n).map(|i| format!("opt {i}")));
        let mut lcx = LayoutCx {
            origin: Point::ZERO,
            theme: &theme,
            scale: 1.0,
            safe_insets: sylumo_core::geometry::Insets::ZERO,
            ime_insets: sylumo_core::geometry::Insets::ZERO,
        };
        sel.layout(&mut lcx, Constraints::loose(Size::new(300.0, 300.0)));
        sel
    }

    fn send(
        sel: &mut Select,
        focus: Option<sylumo_core::util::WidgetId>,
        ev: Event,
    ) -> Option<sylumo_core::util::WidgetId> {
        let mut f = Vec::new();
        let mut cx = EventCx::new(&mut f);
        cx.focus = focus;
        sel.event(&mut cx, &ev);
        cx.focus
    }

    fn key(k: KeyCode) -> Event {
        Event::KeyDown {
            key: k,
            modifiers: Default::default(),
            repeat: false,
        }
    }

    #[test]
    fn space_and_enter_open_when_focused_and_closed() {
        for k in [KeyCode::Space, KeyCode::Enter] {
            let mut sel = setup(5);
            send(&mut sel, None, key(k));
            assert!(!sel.is_open());
            let id = sel.id();
            send(&mut sel, Some(id), key(k));
            assert!(sel.is_open());
        }
    }

    #[test]
    fn escape_closes_and_enter_commits_when_open() {
        let mut sel = setup(5);
        let id = sel.id();
        send(&mut sel, Some(id), key(KeyCode::Space));
        send(&mut sel, Some(id), key(KeyCode::Down));
        send(&mut sel, Some(id), key(KeyCode::Escape));
        assert!(!sel.is_open());
        assert_eq!(sel.selected_index(), 0);
        send(&mut sel, Some(id), key(KeyCode::Enter));
        send(&mut sel, Some(id), key(KeyCode::Down));
        send(&mut sel, Some(id), key(KeyCode::Enter));
        assert!(!sel.is_open());
        assert_eq!(sel.selected_index(), 1);
    }

    #[test]
    fn click_focuses_select() {
        let mut sel = setup(3);
        let f = send(
            &mut sel,
            None,
            Event::PointerDown {
                pos: Point::new(10.0, 10.0),
                button: MouseButton::Left,
                modifiers: Default::default(),
            },
        );
        assert_eq!(f, Some(sel.id()));
    }

    #[test]
    fn dropdown_is_virtualized() {
        use crate::paint::DrawCmd;
        let theme = sylumo_core::style::Theme::util_light();
        let mut sel = setup(10_000);
        let id = sel.id();
        send(&mut sel, Some(id), key(KeyCode::Space));
        let mut lcx = LayoutCx {
            origin: Point::ZERO,
            theme: &theme,
            scale: 1.0,
            safe_insets: sylumo_core::geometry::Insets::ZERO,
            ime_insets: sylumo_core::geometry::Insets::ZERO,
        };
        let size = sel.layout(&mut lcx, Constraints::loose(Size::new(300.0, 10_000.0)));
        assert_eq!(size.height, 32.0 + 8.0 * ROW_H);
        let pcx = PaintCx {
            theme: &theme,
            focus: None,
            scale: 1.0,
            safe_insets: sylumo_core::geometry::Insets::ZERO,
            ime_insets: sylumo_core::geometry::Insets::ZERO,
        };
        let count_texts = |sel: &Select| {
            let mut p = Painter::new();
            sel.paint(&pcx, &mut p);
            p.commands()
                .iter()
                .filter(|c| matches!(c, DrawCmd::Text { .. }))
                .count()
        };
        assert_eq!(count_texts(&sel), 8 + 2);
        assert_eq!(sel.painted_range(), 0..8);
        for _ in 0..50 {
            send(&mut sel, Some(id), key(KeyCode::Down));
        }
        assert_eq!(sel.highlighted_index(), 50);
        assert!(sel.painted_range().contains(&50));
        assert_eq!(count_texts(&sel), 8 + 2);
        let first = sel.scroll_offset();
        send(
            &mut sel,
            Some(id),
            Event::PointerDown {
                pos: Point::new(10.0, 32.0 + 5.0),
                button: MouseButton::Left,
                modifiers: Default::default(),
            },
        );
        assert_eq!(sel.selected_index(), first);
    }

    #[test]
    fn wheel_scrolls_open_list() {
        let mut sel = setup(100);
        let id = sel.id();
        send(&mut sel, Some(id), key(KeyCode::Space));
        let pos = Point::new(10.0, 40.0);
        let wheel = |dy: f32| Event::PointerScroll {
            pos,
            delta_x: 0.0,
            delta_y: dy,
            modifiers: Default::default(),
        };
        send(&mut sel, Some(id), wheel(-48.0));
        assert_eq!(sel.scroll_offset(), 2);
        send(&mut sel, Some(id), wheel(24.0));
        assert_eq!(sel.scroll_offset(), 1);
        send(&mut sel, Some(id), wheel(1000.0));
        assert_eq!(sel.scroll_offset(), 0);
        send(&mut sel, Some(id), wheel(-100_000.0));
        assert_eq!(sel.scroll_offset(), 92);
    }

    #[test]
    fn short_lists_do_not_scroll() {
        let sel = setup(3);
        assert_eq!(sel.visible_rows(), 3);
        assert_eq!(sel.painted_range(), 0..3);
        let sel = setup(3).max_visible_rows(2);
        assert_eq!(sel.visible_rows(), 2);
    }
}
