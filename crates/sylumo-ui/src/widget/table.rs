//! Data table with sortable and resizable columns, single or multi-row selection, keyboard navigation,
//! clipboard copy as TSV, and vertical virtualization.

use crate::event::{Event, EventCx, EventResult, KeyCode, Modifiers, MouseButton};
use crate::paint::{PaintCx, Painter};
use crate::widget::basics::next_id;
use crate::widget::selection::Selection;
use crate::widget::semantics::{Role, Semantics};
use crate::widget::{Widget, focus_ring};
use sylumo_core::geometry::{Point, Rect, Size};
use sylumo_core::style::Cursor;
use sylumo_core::util::WidgetId;
use sylumo_draw::layout::{Constraints, LayoutCx};
use sylumo_draw::text::TextRun;

/// Minimum column width while resizing, in logical pixels.
const MIN_COL_W: f32 = 40.0;
/// Grab zone around a header column edge, in logical pixels.
const EDGE_GRAB: f32 = 4.0;

/// Data table with a sortable header, selection, and keyboard navigation.
///
/// * Clicking a header sorts; dragging a header edge resizes the column.
/// * Clicking a row (or Up/Down/Home/End/PageUp/PageDown while focused) selects it; Enter activates; Ctrl+C copies selected rows as TSV.
/// * Multi-select is on by default; see [`Table::multi_select`]. Ctrl+click toggles a row, Shift+click (or Shift+arrows) selects a range, Ctrl+A selects all. Ctrl+C copies every selected row as one TSV line each.
/// * Only visible rows are painted.
pub struct Table {
    id: WidgetId,
    columns: Vec<String>,
    rows: Vec<Vec<String>>,
    /// `source[display_row]` is the index the row had when last passed through `rows` / `set_rows`. Sorting only reorders display.
    source: Vec<usize>,
    numeric: Vec<bool>,
    sort_col: Option<usize>,
    sort_asc: bool,
    row_h: f32,
    header_h: f32,
    scroll_y: f32,
    bounds: Rect,
    header: Rect,
    col_widths: Vec<f32>,
    /// Set if the user dragged a column edge, which disables automatic equal widths.
    user_resized: bool,
    hover_col: Option<usize>,
    sel: Selection,
    multi: bool,
    resize_col: Option<usize>,
    resize_start_x: f32,
    resize_start_w: f32,
    /// Set if the last pointer gesture was a resize, which suppresses sorting.
    resized_gesture: bool,
    on_select: Option<Box<dyn FnMut(usize, &mut EventCx<'_>)>>,
    on_selection_change: Option<Box<dyn FnMut(&[usize], &mut EventCx<'_>)>>,
    on_activate: Option<Box<dyn FnMut(usize, &mut EventCx<'_>)>>,
    pan: crate::gesture::ScrollPan,
}

impl Table {
    pub fn new(columns: impl IntoIterator<Item = impl Into<String>>) -> Self {
        Self {
            id: next_id(),
            columns: columns.into_iter().map(|s| s.into()).collect(),
            rows: Vec::new(),
            source: Vec::new(),
            numeric: Vec::new(),
            sort_col: None,
            sort_asc: true,
            row_h: 26.0,
            header_h: 28.0,
            scroll_y: 0.0,
            bounds: Rect::ZERO,
            header: Rect::ZERO,
            col_widths: Vec::new(),
            user_resized: false,
            hover_col: None,
            sel: Selection::new(),
            multi: true,
            resize_col: None,
            resize_start_x: 0.0,
            resize_start_w: 0.0,
            resized_gesture: false,
            pan: crate::gesture::ScrollPan::new(),
            on_select: None,
            on_selection_change: None,
            on_activate: None,
        }
    }

    pub fn rows(mut self, rows: Vec<Vec<String>>) -> Self {
        self.source = (0..rows.len()).collect();
        self.rows = rows;
        self
    }

    /// Sort column `col` numerically: cells that parse as numbers compare by value and sort before text; other cells compare as strings.
    pub fn numeric_column(mut self, col: usize) -> Self {
        if self.numeric.len() <= col {
            self.numeric.resize(col + 1, false);
        }
        self.numeric[col] = true;
        self
    }

    /// Mark column `col` as numeric. Mutable form of [`Table::numeric_column`].
    pub fn set_numeric_column(&mut self, col: usize) {
        if self.numeric.len() <= col {
            self.numeric.resize(col + 1, false);
        }
        self.numeric[col] = true;
    }

    /// Set row height. Mutable form of [`Table::row_height`].
    pub fn set_row_height(&mut self, h: f32) {
        self.row_h = h.max(16.0);
    }

    /// Enable or disable multi-select. Mutable form of [`Table::multi_select`].
    pub fn set_multi_select(&mut self, on: bool) {
        self.multi = on;
    }

    /// Add a column. This resets column widths to equal shares.
    pub fn push_column(&mut self, title: impl Into<String>) {
        self.columns.push(title.into());
        self.user_resized = false;
    }

    pub fn row_count(&self) -> usize {
        self.rows.len()
    }

    pub fn row(&self, row: usize) -> Option<&[String]> {
        self.rows.get(row).map(|r| r.as_slice())
    }

    /// Index that display row `row` had in the last passed row set. Stable under sorting, so it maps back to the caller's data.
    pub fn source_row(&self, row: usize) -> Option<usize> {
        self.source.get(row).copied()
    }

    /// Replace rows. Selection is cleared if it falls out of range.
    pub fn set_rows(&mut self, rows: Vec<Vec<String>>) {
        self.source = (0..rows.len()).collect();
        self.rows = rows;
        self.sel.truncate(self.rows.len());
        self.clamp_scroll();
    }

    pub fn row_height(mut self, h: f32) -> Self {
        self.row_h = h.max(16.0);
        self
    }

    /// Enable or disable Ctrl+click, Shift+click, and Ctrl+A multi-select (on by default). When off, the table is single-select.
    pub fn multi_select(mut self, on: bool) -> Self {
        self.multi = on;
        self
    }

    /// Called on every change to the selected-row set, with selected row indices in ascending order.
    pub fn on_selection_change(
        mut self,
        f: impl FnMut(&[usize], &mut EventCx<'_>) + 'static,
    ) -> Self {
        self.on_selection_change = Some(Box::new(f));
        self
    }

    /// Selection-change callback. Receives the cursor row.
    pub fn on_select(mut self, f: impl FnMut(usize, &mut EventCx<'_>) + 'static) -> Self {
        self.on_select = Some(Box::new(f));
        self
    }

    pub fn on_activate(mut self, f: impl FnMut(usize, &mut EventCx<'_>) + 'static) -> Self {
        self.on_activate = Some(Box::new(f));
        self
    }

    /// Primary selected row: the cursor row if selected, otherwise the smallest selected row.
    pub fn selected(&self) -> Option<usize> {
        self.sel
            .cursor()
            .filter(|c| self.sel.contains(*c))
            .or_else(|| self.sel.iter().next())
    }

    /// Indices of all selected rows in the current display order, ascending.
    pub fn selected_rows(&self) -> Vec<usize> {
        self.sel.to_vec()
    }

    pub fn is_selected(&self, row: usize) -> bool {
        self.sel.contains(row)
    }

    /// Select one row programmatically. `None` clears the selection.
    pub fn select(&mut self, index: Option<usize>) {
        match index.filter(|i| *i < self.rows.len()) {
            Some(i) => self.sel.set_single(i),
            None => self.sel.clear(),
        }
        self.ensure_visible();
    }

    /// Replace the selection with several rows. Out-of-range indices are ignored.
    pub fn select_rows(&mut self, rows: impl IntoIterator<Item = usize>) {
        let n = self.rows.len();
        self.sel.set_rows(rows.into_iter().filter(|r| *r < n));
        self.ensure_visible();
    }

    pub fn select_all(&mut self) {
        self.sel.select_all(self.rows.len());
    }

    pub fn clear_selection(&mut self) {
        self.sel.clear();
    }

    pub fn selected_row(&self) -> Option<&[String]> {
        self.selected()
            .and_then(|i| self.rows.get(i))
            .map(|r| r.as_slice())
    }

    fn row_tsv(row: &[String]) -> String {
        row.iter()
            .map(|c| c.replace(['\t', '\n', '\r'], " "))
            .collect::<Vec<_>>()
            .join("\t")
    }

    /// Primary selected row as a tab-separated string. Tabs and newlines in cells become spaces.
    pub fn selected_tsv(&self) -> Option<String> {
        self.selected_row().map(Self::row_tsv)
    }

    /// All selected rows as TSV: one tab-separated line each in display order, joined by `\n`, with no trailing newline. `None` if nothing is selected.
    pub fn selected_rows_tsv(&self) -> Option<String> {
        if self.sel.is_empty() {
            return None;
        }
        let lines: Vec<String> = self
            .sel
            .iter()
            .filter_map(|i| self.rows.get(i))
            .map(|r| Self::row_tsv(r))
            .collect();
        (!lines.is_empty()).then(|| lines.join("\n"))
    }

    /// Current column widths after layout or resize.
    pub fn column_widths(&self) -> &[f32] {
        &self.col_widths
    }

    pub fn resize_col(&self) -> Option<usize> {
        self.resize_col
    }

    pub fn sort_state(&self) -> Option<(usize, bool)> {
        self.sort_col.map(|c| (c, self.sort_asc))
    }

    fn body_height(&self) -> f32 {
        (self.bounds.height() - self.header_h).max(0.0)
    }

    fn max_scroll(&self) -> f32 {
        (self.rows.len() as f32 * self.row_h - self.body_height()).max(0.0)
    }

    fn clamp_scroll(&mut self) {
        self.scroll_y = self.scroll_y.clamp(0.0, self.max_scroll());
    }

    fn ensure_visible(&mut self) {
        let Some(sel) = self.sel.cursor() else { return };
        let top = sel as f32 * self.row_h;
        let bottom = top + self.row_h;
        let view = self.body_height();
        if top < self.scroll_y {
            self.scroll_y = top;
        } else if bottom > self.scroll_y + view {
            self.scroll_y = bottom - view;
        }
        self.clamp_scroll();
    }

    fn page_rows(&self) -> usize {
        ((self.body_height() / self.row_h).floor() as usize).max(1)
    }

    /// Index of the column whose right edge is in the grab zone for `x`.
    fn edge_at(&self, x: f32) -> Option<usize> {
        let mut edge = self.header.left();
        for (i, w) in self.col_widths.iter().enumerate() {
            edge += w;
            if (x - edge).abs() <= EDGE_GRAB {
                return Some(i);
            }
        }
        None
    }

    fn col_at(&self, x: f32) -> Option<usize> {
        let mut left = self.header.left();
        for (i, w) in self.col_widths.iter().enumerate() {
            if x >= left && x < left + w {
                return Some(i);
            }
            left += w;
        }
        None
    }

    fn row_at(&self, pos: Point) -> Option<usize> {
        let body_top = self.header.bottom();
        if pos.y < body_top || pos.y > self.bounds.bottom() || !self.bounds.contains(pos) {
            return None;
        }
        let idx = ((pos.y - body_top + self.scroll_y) / self.row_h).floor();
        if idx < 0.0 {
            return None;
        }
        let idx = idx as usize;
        (idx < self.rows.len()).then_some(idx)
    }

    fn mutate_selection(&mut self, cx: &mut EventCx<'_>, change: impl FnOnce(&mut Selection)) {
        let before = self.sel.clone();
        change(&mut self.sel);
        if self.sel != before {
            if let (Some(cur), Some(cb)) = (self.selected(), self.on_select.as_mut()) {
                cb(cur, cx);
            }
            if let Some(cb) = self.on_selection_change.as_mut() {
                let rows = self.sel.to_vec();
                cb(&rows, cx);
            }
        }
        self.ensure_visible();
        cx.request_redraw();
    }

    fn click_row(&mut self, idx: usize, mods: Modifiers, cx: &mut EventCx<'_>) {
        let multi = self.multi;
        self.mutate_selection(cx, |s| s.click(idx, mods, multi));
    }

    fn navigate_to(&mut self, idx: usize, shift: bool, cx: &mut EventCx<'_>) {
        let multi = self.multi;
        self.mutate_selection(cx, |s| s.navigate(idx, shift, multi));
    }

    fn sort_by(&mut self, col: usize) {
        if self.sort_col == Some(col) {
            self.sort_asc = !self.sort_asc;
        } else {
            self.sort_col = Some(col);
            self.sort_asc = true;
        }
        let asc = self.sort_asc;
        let rows = &self.rows;
        // Sort indices stably so selection follows its rows exactly, including among duplicate rows.
        let numeric = self.numeric.get(col).copied().unwrap_or(false);
        let mut order: Vec<usize> = (0..rows.len()).collect();
        order.sort_by(|&a, &b| {
            let av = rows[a].get(col).map(|s| s.as_str()).unwrap_or("");
            let bv = rows[b].get(col).map(|s| s.as_str()).unwrap_or("");
            let ord = if numeric {
                cmp_numeric(av, bv)
            } else {
                av.cmp(bv)
            };
            if asc { ord } else { ord.reverse() }
        });
        let mut new_pos = vec![0usize; order.len()];
        for (new, &old) in order.iter().enumerate() {
            new_pos[old] = new;
        }
        self.source = order.iter().map(|&i| self.source[i]).collect();
        let mut old_rows = std::mem::take(&mut self.rows);
        self.rows = order
            .iter()
            .map(|&i| std::mem::take(&mut old_rows[i]))
            .collect();
        self.sel.remap(|r| new_pos.get(r).copied());
        self.ensure_visible();
    }
}

/// Numbers by value (before text); everything else lexicographically.
fn cmp_numeric(a: &str, b: &str) -> std::cmp::Ordering {
    match (a.trim().parse::<f64>(), b.trim().parse::<f64>()) {
        (Ok(x), Ok(y)) => x.partial_cmp(&y).unwrap_or(std::cmp::Ordering::Equal),
        (Ok(_), Err(_)) => std::cmp::Ordering::Less,
        (Err(_), Ok(_)) => std::cmp::Ordering::Greater,
        (Err(_), Err(_)) => a.cmp(b),
    }
}

impl Widget for Table {
    fn id(&self) -> WidgetId {
        self.id
    }

    fn layout(&mut self, cx: &mut LayoutCx<'_>, constraints: Constraints) -> Size {
        let max_w = if constraints.max_width.is_finite() {
            constraints.max_width
        } else {
            600.0
        };
        let max_h = if constraints.max_height.is_finite() {
            constraints.max_height
        } else {
            400.0
        };
        let w = max_w.min(600.0);
        let h = max_h.min(400.0);
        let size = constraints.constrain(Size::new(w, h));
        self.bounds = Rect::new(cx.origin, size);
        self.pan.reduce_motion = cx.theme.reduce_motion;
        self.header = Rect::from_xywh(cx.origin.x, cx.origin.y, size.width, self.header_h);
        let n = self.columns.len();
        if !self.user_resized || self.col_widths.len() != n {
            let cw = size.width / n.max(1) as f32;
            self.col_widths = vec![cw; n];
            self.user_resized = false;
        }
        self.clamp_scroll();
        size
    }

    fn paint(&self, cx: &PaintCx<'_>, painter: &mut Painter) {
        let theme = cx.theme;
        painter.fill_rect(self.bounds, theme.bg_elevated);

        // Virtualized body, clipped below the header.
        let body = Rect::from_xywh(
            self.bounds.left(),
            self.header.bottom(),
            self.bounds.width(),
            self.body_height(),
        );
        painter.clip_push(body);
        let body_top = body.top();
        let start = (self.scroll_y / self.row_h).floor() as usize;
        let visible = (self.body_height() / self.row_h).ceil() as usize + 2;
        for (ri, row) in self.rows.iter().enumerate().skip(start).take(visible) {
            let y = body_top + ri as f32 * self.row_h - self.scroll_y;
            if y + self.row_h < body_top || y > self.bounds.bottom() {
                continue;
            }
            let row_r = Rect::from_xywh(self.bounds.left(), y, self.bounds.width(), self.row_h);
            if self.sel.contains(ri) {
                painter.fill_rect(row_r, theme.accent.with_alpha(48));
                painter.stroke_rect(row_r, theme.accent, 1.0);
            } else if ri % 2 == 1 {
                painter.fill_rect(row_r, theme.control_hover.with_alpha(80));
            }
            let mut x = self.bounds.left();
            for (ci, cell) in row.iter().enumerate() {
                let cw = self.col_widths.get(ci).copied().unwrap_or(80.0);
                painter.clip_push(Rect::from_xywh(x, y, cw, self.row_h));
                painter.text(
                    Point::new(x + 8.0, y + 6.0),
                    TextRun::new(cell, 0.85),
                    theme.foreground,
                );
                painter.clip_pop();
                x += cw;
            }
        }
        painter.clip_pop();

        // The sticky header is painted last so rows do not cover it.
        painter.clip_push(self.bounds);
        painter.fill_rect(self.header, theme.control);
        painter.stroke_rect(self.header, theme.border, theme.border_width);
        let mut x = self.header.left();
        for (i, col) in self.columns.iter().enumerate() {
            let cw = self.col_widths.get(i).copied().unwrap_or(80.0);
            let mut label = col.clone();
            if self.sort_col == Some(i) {
                label.push_str(if self.sort_asc { " ↑" } else { " ↓" });
            }
            painter.clip_push(Rect::from_xywh(x, self.header.top(), cw, self.header_h));
            painter.text(
                Point::new(x + 8.0, self.header.top() + 7.0),
                TextRun::new(&label, 0.9),
                theme.foreground,
            );
            painter.clip_pop();
            x += cw;
            let active = self.resize_col == Some(i);
            painter.line(
                Point::new(x, self.header.top() + 4.0),
                Point::new(x, self.header.bottom() - 4.0),
                if active {
                    theme.accent
                } else {
                    theme.border_strong
                },
            );
        }
        painter.clip_pop();

        let content = self.rows.len() as f32 * self.row_h;
        if content > self.body_height() + 0.5 {
            let ratio = self.body_height() / content;
            let thumb_h = (self.body_height() * ratio).max(16.0);
            let t = self.scroll_y / self.max_scroll().max(1.0);
            let thumb_y = body_top + (self.body_height() - thumb_h) * t;
            painter.fill_rounded_rect(
                Rect::from_xywh(self.bounds.right() - 6.0, thumb_y, 4.0, thumb_h),
                2.0,
                theme.fg_muted.with_alpha(160),
            );
        }

        painter.stroke_rect(self.bounds, theme.border, theme.border_width);
        focus_ring(painter, self.bounds, theme, cx.focus == Some(self.id));
    }

    fn event(&mut self, cx: &mut EventCx<'_>, event: &Event) -> EventResult {
        cx.register_focusable(self.id);
        match event {
            Event::PointerMove { pos, .. }
                if self.pan.gesture.is_down() && self.resize_col.is_none() =>
            {
                if let Some(delta) = self.pan.moved(*pos, cx.dt) {
                    self.scroll_y = (self.scroll_y + delta).clamp(0.0, self.max_scroll());
                    cx.request_redraw();
                    return EventResult::Handled;
                }
                EventResult::Ignored
            }
            Event::PointerMove { pos, .. } => {
                if let Some(col) = self.resize_col {
                    let w = (self.resize_start_w + pos.x - self.resize_start_x).max(MIN_COL_W);
                    if let Some(slot) = self.col_widths.get_mut(col) {
                        *slot = w;
                        self.user_resized = true;
                        self.resized_gesture = true;
                    }
                    cx.cursor = Cursor::ResizeEw;
                    cx.request_redraw();
                    return EventResult::Handled;
                }
                if self.header.contains(*pos) {
                    self.hover_col = self.col_at(pos.x);
                    cx.cursor = if self.edge_at(pos.x).is_some() {
                        Cursor::ResizeEw
                    } else {
                        Cursor::Pointer
                    };
                } else if self.row_at(*pos).is_some() {
                    self.hover_col = None;
                    cx.cursor = Cursor::Pointer;
                }
                EventResult::Ignored
            }
            Event::PointerUp {
                pos,
                button: MouseButton::Left,
                ..
            } if self.pan.gesture.is_down() && self.resize_col.is_none() => {
                let _ = self.pan.up(*pos);
                if cx.capture == Some(self.id) {
                    cx.clear_capture();
                }
                EventResult::Handled
            }
            Event::Tick { dt } => {
                let fling = self.pan.tick_fling(*dt);
                if fling.abs() > 0.01 {
                    self.scroll_y = (self.scroll_y + fling).clamp(0.0, self.max_scroll());
                    cx.request_redraw();
                }
                EventResult::Ignored
            }
            Event::PointerDown {
                pos,
                button: MouseButton::Left,
                modifiers,
            } if self.bounds.contains(*pos) => {
                cx.set_focus(self.id);
                self.resized_gesture = false;
                if !self.header.contains(*pos) {
                    self.pan.down(*pos);
                    cx.set_capture(self.id);
                }
                if self.header.contains(*pos) {
                    if let Some(col) = self.edge_at(pos.x) {
                        self.resize_col = Some(col);
                        self.resize_start_x = pos.x;
                        self.resize_start_w = self.col_widths[col];
                        cx.set_capture(self.id);
                        cx.request_redraw();
                    }
                    return EventResult::Handled;
                }
                if let Some(row) = self.row_at(*pos) {
                    self.click_row(row, *modifiers, cx);
                }
                EventResult::Handled
            }
            Event::PointerUp {
                pos,
                button: MouseButton::Left,
                ..
            } => {
                if self.resize_col.take().is_some() {
                    if cx.capture == Some(self.id) {
                        cx.clear_capture();
                    }
                    cx.request_redraw();
                    return EventResult::Handled;
                }
                if self.header.contains(*pos)
                    && !self.resized_gesture
                    && let Some(i) = self.col_at(pos.x)
                {
                    self.sort_by(i);
                    cx.request_redraw();
                    return EventResult::Handled;
                }
                self.resized_gesture = false;
                EventResult::Ignored
            }
            Event::PointerScroll { pos, delta_y, .. } if self.bounds.contains(*pos) => {
                self.scroll_y = (self.scroll_y - delta_y * 20.0).clamp(0.0, self.max_scroll());
                cx.request_redraw();
                EventResult::Handled
            }
            Event::KeyDown { key, modifiers, .. } if cx.is_focused(self.id) => {
                let n = self.rows.len();
                let shift = modifiers.shift;
                let cursor = self.sel.cursor();
                match key {
                    KeyCode::Char('c') if modifiers.ctrl || modifiers.meta => {
                        if let Some(tsv) = self.selected_rows_tsv() {
                            cx.clipboard_set = Some(tsv);
                        }
                        EventResult::Handled
                    }
                    KeyCode::Char('a') if self.multi && (modifiers.ctrl || modifiers.meta) => {
                        if n > 0 {
                            self.mutate_selection(cx, |s| s.select_all(n));
                        }
                        EventResult::Handled
                    }
                    _ if n == 0 => EventResult::Ignored,
                    KeyCode::Down => {
                        let next = cursor.map_or(0, |i| (i + 1).min(n - 1));
                        self.navigate_to(next, shift, cx);
                        EventResult::Handled
                    }
                    KeyCode::Up => {
                        let next = cursor.map_or(0, |i| i.saturating_sub(1));
                        self.navigate_to(next, shift, cx);
                        EventResult::Handled
                    }
                    KeyCode::Home => {
                        self.navigate_to(0, shift, cx);
                        EventResult::Handled
                    }
                    KeyCode::End => {
                        self.navigate_to(n - 1, shift, cx);
                        EventResult::Handled
                    }
                    KeyCode::PageDown => {
                        let page = self.page_rows();
                        let next = cursor.map_or(0, |i| (i + page).min(n - 1));
                        self.navigate_to(next, shift, cx);
                        EventResult::Handled
                    }
                    KeyCode::PageUp => {
                        let page = self.page_rows();
                        let next = cursor.map_or(0, |i| i.saturating_sub(page));
                        self.navigate_to(next, shift, cx);
                        EventResult::Handled
                    }
                    KeyCode::Enter => {
                        if let Some(i) = self.selected() {
                            if let Some(cb) = self.on_activate.as_mut() {
                                cb(i, cx);
                            }
                            return EventResult::Handled;
                        }
                        EventResult::Ignored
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
            Semantics::new(Role::Table, "table").with_value(format!("{} rows", self.rows.len()));
        if let Some(i) = self.selected() {
            s = s.with_state(format!("selected-row={i}"));
        }
        if self.sel.len() > 1 {
            s = s.with_state(format!("selected-count={}", self.sel.len()));
        }
        Some(s)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sylumo_core::style::Theme;

    fn table() -> Table {
        let mut t = Table::new(["A", "B"]).rows(
            (0..50)
                .map(|i| vec![format!("a{i}"), format!("b\t{i}")])
                .collect(),
        );
        let theme = Theme::util_light();
        let mut lcx = LayoutCx {
            origin: Point::ZERO,
            theme: &theme,
            scale: 1.0,
            safe_insets: sylumo_core::geometry::Insets::ZERO,
            ime_insets: sylumo_core::geometry::Insets::ZERO,
        };
        t.layout(&mut lcx, Constraints::tight(Size::new(300.0, 200.0)));
        t
    }

    #[test]
    fn tsv_escapes_tabs() {
        let mut t = table();
        t.select(Some(3));
        assert_eq!(t.selected_tsv().as_deref(), Some("a3\tb 3"));
    }

    #[test]
    fn select_scrolls_into_view() {
        let mut t = table();
        t.select(Some(40));
        assert!(t.scroll_y > 0.0);
        assert!(t.scroll_y <= t.max_scroll());
    }

    #[test]
    fn edge_detection() {
        let t = table();
        assert_eq!(t.edge_at(150.0), Some(0));
        assert_eq!(t.edge_at(75.0), None);
    }

    fn dispatch(t: &mut Table, ev: Event) -> Option<String> {
        let mut f = Vec::new();
        let mut cx = EventCx::new(&mut f);
        cx.focus = Some(t.id);
        t.event(&mut cx, &ev);
        cx.clipboard_set.take()
    }

    fn click_row(t: &mut Table, row: usize, modifiers: Modifiers) {
        let pos = Point::new(10.0, 28.0 + row as f32 * 26.0 + 5.0);
        dispatch(
            t,
            Event::PointerDown {
                pos,
                button: MouseButton::Left,
                modifiers,
            },
        );
    }

    fn key(t: &mut Table, key: KeyCode, modifiers: Modifiers) -> Option<String> {
        dispatch(
            t,
            Event::KeyDown {
                key,
                modifiers,
                repeat: false,
            },
        )
    }

    fn ctrl() -> Modifiers {
        Modifiers {
            ctrl: true,
            ..Modifiers::default()
        }
    }
    fn shift() -> Modifiers {
        Modifiers {
            shift: true,
            ..Modifiers::default()
        }
    }

    #[test]
    fn ctrl_click_toggles_and_shift_click_ranges() {
        let mut t = table();
        click_row(&mut t, 1, Modifiers::default());
        click_row(&mut t, 3, ctrl());
        assert_eq!(t.selected_rows(), vec![1, 3]);
        click_row(&mut t, 1, ctrl());
        assert_eq!(t.selected_rows(), vec![3]);
        click_row(&mut t, 6, shift());
        assert_eq!(t.selected_rows(), vec![1, 2, 3, 4, 5, 6]);
        click_row(&mut t, 0, Modifiers::default());
        assert_eq!(t.selected_rows(), vec![0]);
        assert_eq!(t.selected(), Some(0));
    }

    #[test]
    fn single_mode_ignores_ctrl() {
        let mut t = table().multi_select(false);
        click_row(&mut t, 1, Modifiers::default());
        click_row(&mut t, 3, ctrl());
        assert_eq!(t.selected_rows(), vec![3]);
        key(&mut t, KeyCode::Char('a'), ctrl());
        assert_eq!(t.selected_rows(), vec![3]);
    }

    #[test]
    fn ctrl_a_selects_all_and_ctrl_c_copies_tsv() {
        let mut t = table();
        key(&mut t, KeyCode::Char('a'), ctrl());
        assert_eq!(t.selected_rows().len(), 50);
        let tsv = key(&mut t, KeyCode::Char('c'), ctrl()).unwrap();
        let lines: Vec<&str> = tsv.split('\n').collect();
        assert_eq!(lines.len(), 50);
        assert_eq!(lines[0], "a0\tb 0");
        assert_eq!(lines[49], "a49\tb 49");
    }

    #[test]
    fn copy_subset_in_display_order() {
        let mut t = table();
        click_row(&mut t, 4, Modifiers::default());
        click_row(&mut t, 2, ctrl());
        let tsv = key(&mut t, KeyCode::Char('c'), ctrl()).unwrap();
        assert_eq!(tsv, "a2\tb 2\na4\tb 4");
    }

    #[test]
    fn shift_arrows_extend() {
        let mut t = table();
        click_row(&mut t, 2, Modifiers::default());
        key(&mut t, KeyCode::Down, shift());
        key(&mut t, KeyCode::Down, shift());
        assert_eq!(t.selected_rows(), vec![2, 3, 4]);
        key(&mut t, KeyCode::Up, shift());
        assert_eq!(t.selected_rows(), vec![2, 3]);
        key(&mut t, KeyCode::Down, Modifiers::default());
        assert_eq!(t.selected_rows(), vec![4]);
    }

    #[test]
    fn selection_follows_rows_when_sorting() {
        let mut t =
            Table::new(["A"]).rows(vec![vec!["c".into()], vec!["a".into()], vec!["b".into()]]);
        t.select_rows([0, 2]);
        t.sort_by(0);
        assert_eq!(t.selected_rows(), vec![1, 2]);
    }

    #[test]
    fn selection_change_callback_fires() {
        use std::cell::RefCell;
        use std::rc::Rc;
        let seen: Rc<RefCell<Vec<Vec<usize>>>> = Rc::default();
        let s2 = seen.clone();
        let mut t = table().on_selection_change(move |rows, _| s2.borrow_mut().push(rows.to_vec()));
        click_row(&mut t, 1, Modifiers::default());
        click_row(&mut t, 1, Modifiers::default());
        click_row(&mut t, 2, ctrl());
        assert_eq!(*seen.borrow(), vec![vec![1], vec![1, 2]]);
    }

    #[test]
    fn source_row_tracks_sorting() {
        let mut t =
            Table::new(["A"]).rows(vec![vec!["c".into()], vec!["a".into()], vec!["b".into()]]);
        assert_eq!(t.source_row(0), Some(0));
        t.sort_by(0); // a b c from source rows 1, 2, 0.
        assert_eq!(
            (0..3).map(|i| t.source_row(i).unwrap()).collect::<Vec<_>>(),
            vec![1, 2, 0]
        );
        t.sort_by(0); // Descending: c b a.
        assert_eq!(
            (0..3).map(|i| t.source_row(i).unwrap()).collect::<Vec<_>>(),
            vec![0, 2, 1]
        );
        t.set_rows(vec![vec!["x".into()]]);
        assert_eq!(t.source_row(0), Some(0));
        assert_eq!(t.source_row(1), None);
    }

    #[test]
    fn numeric_column_sorts_by_value() {
        let rows = ["10", "9", "100", "n/a"]
            .iter()
            .map(|s| vec![s.to_string()])
            .collect();
        let mut t = Table::new(["N"]).rows(rows).numeric_column(0);
        t.sort_by(0);
        let col: Vec<_> = (0..4).map(|i| t.row(i).unwrap()[0].clone()).collect();
        assert_eq!(col, vec!["9", "10", "100", "n/a"]);
        let mut t = Table::new(["N"]).rows(
            ["10", "9", "100"]
                .iter()
                .map(|s| vec![s.to_string()])
                .collect(),
        );
        t.sort_by(0);
        let col: Vec<_> = (0..3).map(|i| t.row(i).unwrap()[0].clone()).collect();
        assert_eq!(col, vec!["10", "100", "9"], "default sort is lexicographic");
    }
}
