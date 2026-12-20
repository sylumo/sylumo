//! Virtualized list of text rows with optional sections and sticky headers.

use crate::event::{Event, EventCx, EventResult, KeyCode, MouseButton};
use crate::paint::{PaintCx, Painter};
use crate::widget::basics::next_id;
use crate::widget::semantics::{Role, Semantics};
use crate::widget::{Widget, focus_ring};
use sylumo_core::geometry::{Point, Rect, Size};
use sylumo_core::style::Cursor;
use sylumo_core::util::WidgetId;
use sylumo_draw::layout::{Constraints, LayoutCx};
use sylumo_draw::text::TextRun;

/// One visual row: a section header or a selectable item.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Row {
    /// Index into `headers`.
    Header(usize),
    /// Index into `items`.
    Item(usize),
}

/// Virtualized column of items; only visible rows are painted.
///
/// Selection indices always refer to **items** (section headers are not selectable), so `selected()` stays stable whether or not sections are used.
pub struct List {
    id: WidgetId,
    items: Vec<String>,
    /// `(first_item_index, title)` for each section, in ascending order.
    headers: Vec<(usize, String)>,
    /// Display rows with headers interleaved among items.
    rows: Vec<Row>,
    /// Item index to display-row index.
    item_row: Vec<usize>,
    sticky_headers: bool,
    row_height: f32,
    scroll_y: f32,
    selected: Option<usize>,
    bounds: Rect,
    on_select: Option<Box<dyn FnMut(usize, &mut EventCx<'_>)>>,
    on_activate: Option<Box<dyn FnMut(usize, &mut EventCx<'_>)>>,
    pan: crate::gesture::ScrollPan,
}

impl List {
    pub fn new(items: impl IntoIterator<Item = impl Into<String>>) -> Self {
        let mut l = Self::empty();
        l.items = items.into_iter().map(|s| s.into()).collect();
        l.rebuild();
        l
    }

    pub fn sections(sections: impl IntoIterator<Item = (impl Into<String>, Vec<String>)>) -> Self {
        let mut l = Self::empty();
        l.set_sections(sections);
        l
    }

    fn empty() -> Self {
        Self {
            id: next_id(),
            items: Vec::new(),
            headers: Vec::new(),
            rows: Vec::new(),
            item_row: Vec::new(),
            sticky_headers: true,
            row_height: 22.0,
            scroll_y: 0.0,
            selected: None,
            bounds: Rect::ZERO,
            on_select: None,
            on_activate: None,
            pan: crate::gesture::ScrollPan::new(),
        }
    }

    pub fn row_height(mut self, h: f32) -> Self {
        self.row_height = h.max(12.0);
        self
    }

    /// Pin the current section header at the top while scrolling (enabled by default).
    pub fn sticky_headers(mut self, on: bool) -> Self {
        self.sticky_headers = on;
        self
    }

    pub fn on_select(mut self, f: impl FnMut(usize, &mut EventCx<'_>) + 'static) -> Self {
        self.on_select = Some(Box::new(f));
        self
    }

    pub fn on_activate(mut self, f: impl FnMut(usize, &mut EventCx<'_>) + 'static) -> Self {
        self.on_activate = Some(Box::new(f));
        self
    }

    pub fn selected(&self) -> Option<usize> {
        self.selected
    }

    /// Select an item programmatically (`None` clears the selection).
    pub fn select(&mut self, index: Option<usize>) {
        self.selected = index.filter(|i| *i < self.items.len());
        self.ensure_visible();
    }

    pub fn len(&self) -> usize {
        self.items.len()
    }

    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }

    /// Replace the items and drop any sections.
    pub fn set_items(&mut self, items: impl IntoIterator<Item = impl Into<String>>) {
        self.items = items.into_iter().map(|s| s.into()).collect();
        self.headers.clear();
        self.after_replace();
    }

    /// Replace the content with sections of `(title, items)`.
    pub fn set_sections(
        &mut self,
        sections: impl IntoIterator<Item = (impl Into<String>, Vec<String>)>,
    ) {
        self.items.clear();
        self.headers.clear();
        for (title, items) in sections {
            self.headers.push((self.items.len(), title.into()));
            self.items.extend(items);
        }
        self.after_replace();
    }

    fn after_replace(&mut self) {
        if self.selected.is_some_and(|i| i >= self.items.len()) {
            self.selected = None;
        }
        self.rebuild();
        self.clamp_scroll();
    }

    fn rebuild(&mut self) {
        self.rows.clear();
        self.item_row.clear();
        self.rows.reserve(self.items.len() + self.headers.len());
        self.item_row.reserve(self.items.len());
        let mut h = 0;
        for i in 0..self.items.len() {
            while h < self.headers.len() && self.headers[h].0 == i {
                self.rows.push(Row::Header(h));
                h += 1;
            }
            self.item_row.push(self.rows.len());
            self.rows.push(Row::Item(i));
        }
        // Trailing empty sections.
        while h < self.headers.len() {
            self.rows.push(Row::Header(h));
            h += 1;
        }
    }

    fn content_height(&self) -> f32 {
        self.rows.len() as f32 * self.row_height
    }

    fn clamp_scroll(&mut self) {
        let max = (self.content_height() - self.bounds.height()).max(0.0);
        self.scroll_y = self.scroll_y.clamp(0.0, max);
    }

    fn ensure_visible(&mut self) {
        let Some(sel) = self.selected else { return };
        let Some(&row) = self.item_row.get(sel) else {
            return;
        };
        let top = row as f32 * self.row_height;
        let bottom = top + self.row_height;
        let view = self.bounds.height();
        // Leave room for the sticky header when scrolling the selection into view from below.
        let pin = if self.sticky_headers && !self.headers.is_empty() {
            self.row_height
        } else {
            0.0
        };
        if top - pin < self.scroll_y {
            self.scroll_y = (top - pin).max(0.0);
        } else if bottom > self.scroll_y + view {
            self.scroll_y = bottom - view;
        }
        self.clamp_scroll();
    }

    fn visible_range(&self) -> (usize, usize) {
        if self.rows.is_empty() || self.bounds.height() <= 0.0 {
            return (0, 0);
        }
        let start = (self.scroll_y / self.row_height).floor() as usize;
        let count = (self.bounds.height() / self.row_height).ceil() as usize + 2;
        let end = (start + count).min(self.rows.len());
        (start.min(self.rows.len()), end)
    }

    fn page_items(&self) -> usize {
        ((self.bounds.height() / self.row_height).floor() as usize).max(1)
    }

    /// Header-row index that owns display row `row` (the section that contains it).
    fn header_for_row(&self, row: usize) -> Option<usize> {
        if self.headers.is_empty() {
            return None;
        }
        // Headers occupy known display rows; otherwise binary-search by item index.
        let first_item = match self.rows.get(row)? {
            Row::Header(h) => return Some(*h),
            Row::Item(i) => *i,
        };
        let pos = self
            .headers
            .partition_point(|(start, _)| *start <= first_item);
        pos.checked_sub(1)
    }

    fn move_selection(&mut self, to: usize, cx: &mut EventCx<'_>) {
        if self.items.is_empty() {
            return;
        }
        let to = to.min(self.items.len() - 1);
        if self.selected != Some(to) {
            self.selected = Some(to);
            if let Some(cb) = self.on_select.as_mut() {
                cb(to, cx);
            }
        }
        self.ensure_visible();
        cx.request_redraw();
    }
}

impl Widget for List {
    fn id(&self) -> WidgetId {
        self.id
    }

    fn layout(&mut self, cx: &mut LayoutCx<'_>, constraints: Constraints) -> Size {
        let size = constraints.constrain(Size::new(
            if constraints.max_width.is_finite() {
                constraints.max_width
            } else {
                200.0
            },
            if constraints.max_height.is_finite() {
                constraints.max_height
            } else {
                200.0
            },
        ));
        self.bounds = Rect::new(cx.origin, size);
        self.pan.reduce_motion = cx.theme.reduce_motion;
        self.clamp_scroll();
        size
    }

    fn paint(&self, cx: &PaintCx<'_>, painter: &mut Painter) {
        let theme = cx.theme;
        painter.fill_rect(self.bounds, theme.bg_elevated);
        painter.clip_push(self.bounds);
        let (start, end) = self.visible_range();
        for ri in start..end {
            let y = self.bounds.top() + ri as f32 * self.row_height - self.scroll_y;
            let row_r =
                Rect::from_xywh(self.bounds.left(), y, self.bounds.width(), self.row_height);
            match self.rows[ri] {
                Row::Header(h) => {
                    painter.fill_rect(row_r, theme.control);
                    painter.text(
                        Point::new(row_r.left() + 8.0, row_r.top() + 5.0),
                        TextRun::new(&self.headers[h].1, 0.85),
                        theme.fg_muted,
                    );
                }
                Row::Item(i) => {
                    if self.selected == Some(i) {
                        painter.fill_rect(row_r, theme.accent.with_alpha(42));
                    }
                    painter.text(
                        Point::new(row_r.left() + 8.0, row_r.top() + 6.0),
                        TextRun::new(&self.items[i], 1.0),
                        theme.foreground,
                    );
                }
            }
        }
        // Sticky header: pin the section that owns the first visible row.
        if self.sticky_headers
            && !self.headers.is_empty()
            && start < self.rows.len()
            && let Some(h) = self.header_for_row(start)
        {
            let pinned = Rect::from_xywh(
                self.bounds.left(),
                self.bounds.top(),
                self.bounds.width(),
                self.row_height,
            );
            painter.fill_rect(pinned, theme.control);
            painter.stroke_rect(pinned, theme.border, theme.border_width);
            painter.text(
                Point::new(pinned.left() + 8.0, pinned.top() + 5.0),
                TextRun::new(&self.headers[h].1, 0.85),
                theme.foreground,
            );
        }
        if self.content_height() > self.bounds.height() + 0.5 {
            let ratio = self.bounds.height() / self.content_height();
            let thumb_h = (self.bounds.height() * ratio).max(16.0);
            let max_off = (self.content_height() - self.bounds.height()).max(1.0);
            let t = self.scroll_y / max_off;
            let thumb_y = self.bounds.top() + (self.bounds.height() - thumb_h) * t;
            painter.fill_rounded_rect(
                Rect::from_xywh(self.bounds.right() - 6.0, thumb_y, 4.0, thumb_h),
                2.0,
                theme.fg_muted.with_alpha(160),
            );
        }
        painter.clip_pop();
        painter.stroke_rect(self.bounds, theme.border, 1.0);
        focus_ring(painter, self.bounds, theme, cx.focus == Some(self.id));
    }

    fn event(&mut self, cx: &mut EventCx<'_>, event: &Event) -> EventResult {
        cx.register_focusable(self.id);
        match event {
            Event::PointerDown {
                pos,
                button: MouseButton::Left,
                ..
            } if self.bounds.contains(*pos) => {
                self.pan.down(*pos);
                cx.set_capture(self.id);
                cx.set_focus(self.id);
                let rel = pos.y - self.bounds.top() + self.scroll_y;
                let row = (rel / self.row_height).floor() as isize;
                if row >= 0
                    && let Some(Row::Item(i)) = self.rows.get(row as usize).copied()
                {
                    self.selected = Some(i);
                    if let Some(cb) = self.on_select.as_mut() {
                        cb(i, cx);
                    }
                    cx.request_redraw();
                }
                EventResult::Handled
            }
            Event::PointerMove { pos, .. } if self.pan.gesture.is_down() => {
                if let Some(delta) = self.pan.moved(*pos, cx.dt) {
                    self.scroll_y += delta;
                    self.clamp_scroll();
                    cx.request_redraw();
                    return EventResult::Handled;
                }
                if self.bounds.contains(*pos) {
                    cx.cursor = Cursor::Pointer;
                    return EventResult::Handled;
                }
                EventResult::Ignored
            }
            Event::PointerUp {
                pos,
                button: MouseButton::Left,
                ..
            } if self.pan.gesture.is_down() => {
                let _ = self.pan.up(*pos);
                if cx.capture == Some(self.id) {
                    cx.clear_capture();
                }
                EventResult::Handled
            }
            Event::Tick { dt } => {
                let fling = self.pan.tick_fling(*dt);
                if fling.abs() > 0.01 {
                    self.scroll_y += fling;
                    self.clamp_scroll();
                    cx.request_redraw();
                }
                EventResult::Ignored
            }
            Event::PointerScroll { pos, delta_y, .. } if self.bounds.contains(*pos) => {
                self.scroll_y -= *delta_y;
                self.clamp_scroll();
                cx.request_redraw();
                EventResult::Handled
            }
            Event::KeyDown { key, .. } if cx.is_focused(self.id) => {
                let n = self.items.len();
                if n == 0 {
                    return EventResult::Ignored;
                }
                match key {
                    KeyCode::Down => {
                        let to = self.selected.map_or(0, |i| i + 1);
                        self.move_selection(to, cx);
                        EventResult::Handled
                    }
                    KeyCode::Up => {
                        let to = self.selected.map_or(0, |i| i.saturating_sub(1));
                        self.move_selection(to, cx);
                        EventResult::Handled
                    }
                    KeyCode::Home => {
                        self.move_selection(0, cx);
                        EventResult::Handled
                    }
                    KeyCode::End => {
                        self.move_selection(n - 1, cx);
                        EventResult::Handled
                    }
                    KeyCode::PageDown => {
                        let page = self.page_items();
                        let to = self.selected.map_or(0, |i| i + page);
                        self.move_selection(to, cx);
                        EventResult::Handled
                    }
                    KeyCode::PageUp => {
                        let page = self.page_items();
                        let to = self.selected.map_or(0, |i| i.saturating_sub(page));
                        self.move_selection(to, cx);
                        EventResult::Handled
                    }
                    KeyCode::Enter => {
                        if let Some(i) = self.selected {
                            if let Some(cb) = self.on_activate.as_mut() {
                                cb(i, cx);
                            }
                            EventResult::Handled
                        } else {
                            EventResult::Ignored
                        }
                    }
                    _ => EventResult::Ignored,
                }
            }
            _ => EventResult::Ignored,
        }
    }

    fn bounds(&self) -> Rect {
        self.bounds
    }

    fn semantics(&self) -> Option<Semantics> {
        let mut s =
            Semantics::new(Role::List, "list").with_value(format!("{} items", self.items.len()));
        if let Some(i) = self.selected {
            s = s.with_state(format!("selected={i}"));
        }
        Some(s)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sylumo_core::style::Theme;

    fn layout(list: &mut List, h: f32) {
        let theme = Theme::util_light();
        let mut lcx = LayoutCx {
            origin: Point::ZERO,
            theme: &theme,
            scale: 1.0,
            safe_insets: sylumo_core::geometry::Insets::ZERO,
            ime_insets: sylumo_core::geometry::Insets::ZERO,
        };
        list.layout(&mut lcx, Constraints::tight(Size::new(200.0, h)));
    }

    #[test]
    fn sections_map_rows() {
        let mut l = List::sections([
            ("A", vec!["a1".to_string(), "a2".to_string()]),
            ("B", vec!["b1".to_string()]),
        ]);
        layout(&mut l, 100.0);
        assert_eq!(l.rows.len(), 5);
        assert_eq!(l.item_row, vec![1, 2, 4]);
        assert_eq!(l.header_for_row(2), Some(0));
        assert_eq!(l.header_for_row(4), Some(1));
    }

    #[test]
    fn select_scrolls_into_view() {
        let mut l = List::new((0..10_000).map(|i| format!("row {i}")));
        layout(&mut l, 200.0);
        l.select(Some(9_000));
        assert!(l.scroll_y > 0.0);
        let (s, e) = l.visible_range();
        assert!(e - s < 20, "virtualized window stays small");
        assert!(s <= 9_000 && 9_000 < e + 1);
    }
}
