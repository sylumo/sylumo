//! Tree with expand/collapse, lazy child loading, and multi-select.
//!
//! * Clicking the ▸/▾ marker (or Right/Left/Enter) expands or collapses.
//! * Clicking a row selects it; Ctrl+click toggles, Shift+click (or Shift+arrows) selects a range of visible rows, Ctrl+A selects all, and Ctrl+C copies selected labels, one per line.
//! * Lazy nodes ([`TreeNode::lazy`]) receive children from the [`TreeView::lazy`] loader on first expand; [`TreeView::on_expand`] observes every expand or collapse.
//! * Only rows that intersect the visible (clipped) region are painted.

use crate::event::{Event, EventCx, EventResult, KeyCode, Modifiers, MouseButton};
use crate::paint::{PaintCx, Painter};
use crate::widget::Widget;
use crate::widget::basics::next_id;
use crate::widget::control::focus_ring;
use crate::widget::selection::Selection;
use sylumo_core::geometry::{Point, Rect, Size};
use sylumo_core::style::Cursor;
use sylumo_core::util::WidgetId;
use sylumo_draw::layout::{Constraints, LayoutCx};
use sylumo_draw::text::TextRun;

#[derive(Clone)]
pub struct TreeNode {
    pub label: String,
    pub children: Vec<TreeNode>,
    pub expanded: bool,
    /// Children exist but are not loaded yet. Shows an expand marker; see [`TreeView::lazy`].
    pub lazy: bool,
}

impl TreeNode {
    pub fn leaf(label: impl Into<String>) -> Self {
        Self {
            label: label.into(),
            children: Vec::new(),
            expanded: false,
            lazy: false,
        }
    }

    pub fn branch(label: impl Into<String>, children: Vec<TreeNode>) -> Self {
        Self {
            label: label.into(),
            children,
            expanded: true,
            lazy: false,
        }
    }

    /// Collapsed branch whose children load on first expand, through [`TreeView::lazy`] or [`TreeView::set_children`].
    pub fn lazy(label: impl Into<String>) -> Self {
        Self {
            label: label.into(),
            children: Vec::new(),
            expanded: false,
            lazy: true,
        }
    }

    /// Whether the node can expand: it has children or lazy children are pending.
    pub fn has_children(&self) -> bool {
        self.lazy || !self.children.is_empty()
    }
}

/// Loader for lazy nodes: receives the node's path of child indices.
type Loader = Box<dyn FnMut(&[usize]) -> Vec<TreeNode>>;

pub struct TreeView {
    id: WidgetId,
    roots: Vec<TreeNode>,
    row_h: f32,
    indent: f32,
    bounds: Rect,
    sel: Selection,
    multi: bool,
    loader: Option<Loader>,
    on_expand: Option<Box<dyn FnMut(&[usize], bool, &mut EventCx<'_>)>>,
    on_select: Option<Box<dyn FnMut(&[usize], &mut EventCx<'_>)>>,
    on_selection_change: Option<Box<dyn FnMut(&[usize], &mut EventCx<'_>)>>,
    scroll_y: f32,
    pan: crate::gesture::ScrollPan,
}

impl TreeView {
    pub fn new(roots: Vec<TreeNode>) -> Self {
        Self {
            id: next_id(),
            roots,
            row_h: 24.0,
            indent: 16.0,
            bounds: Rect::ZERO,
            sel: Selection::new(),
            multi: true,
            loader: None,
            on_expand: None,
            on_select: None,
            on_selection_change: None,
            scroll_y: 0.0,
            pan: crate::gesture::ScrollPan::new(),
        }
    }

    /// Loader that supplies children for [`TreeNode::lazy`] nodes on first expand.
    /// Receives the node's path of child indices.
    pub fn lazy(mut self, f: impl FnMut(&[usize]) -> Vec<TreeNode> + 'static) -> Self {
        self.loader = Some(Box::new(f));
        self
    }

    /// Called after a node expands (`true`) or collapses (`false`), with its path of child indices.
    /// For async loading, start the request here and deliver the result through [`TreeView::set_children`].
    pub fn on_expand(mut self, f: impl FnMut(&[usize], bool, &mut EventCx<'_>) + 'static) -> Self {
        self.on_expand = Some(Box::new(f));
        self
    }

    /// Called when the selection changes; receives the cursor row path.
    pub fn on_select(mut self, f: impl FnMut(&[usize], &mut EventCx<'_>) + 'static) -> Self {
        self.on_select = Some(Box::new(f));
        self
    }

    /// Called on every change to the selected set, with selected visible-row indices in ascending order.
    pub fn on_selection_change(
        mut self,
        f: impl FnMut(&[usize], &mut EventCx<'_>) + 'static,
    ) -> Self {
        self.on_selection_change = Some(Box::new(f));
        self
    }

    /// Enable or disable Ctrl+click, Shift+click, and Ctrl+A multi-select (on by default).
    pub fn multi_select(mut self, on: bool) -> Self {
        self.multi = on;
        self
    }

    pub fn roots(&self) -> &[TreeNode] {
        &self.roots
    }

    pub fn set_roots(&mut self, roots: Vec<TreeNode>) {
        self.roots = roots;
        self.sel.clear();
    }

    /// Node at `path` (child indices from the roots).
    pub fn node(&self, path: &[usize]) -> Option<&TreeNode> {
        node_at(&self.roots, path)
    }

    pub fn visible_row_count(&self) -> usize {
        row_count(&self.roots)
    }

    pub fn selected_rows(&self) -> Vec<usize> {
        self.sel.to_vec()
    }

    pub fn selected_paths(&self) -> Vec<Vec<usize>> {
        self.sel
            .iter()
            .filter_map(|r| path_of_row(&self.roots, r))
            .collect()
    }

    pub fn selected_labels(&self) -> Vec<String> {
        let mut all = Vec::new();
        collect_labels(&self.roots, &mut all);
        self.sel
            .iter()
            .filter_map(|r| all.get(r).map(|s| s.to_string()))
            .collect()
    }

    /// Selected labels joined by newlines. This is what Ctrl+C copies.
    pub fn selected_text(&self) -> Option<String> {
        let labels = self.selected_labels();
        (!labels.is_empty()).then(|| labels.join("\n"))
    }

    /// Select one visible row. `None` clears the selection.
    pub fn select(&mut self, row: Option<usize>) {
        match row.filter(|r| *r < row_count(&self.roots)) {
            Some(r) => self.sel.set_single(r),
            None => self.sel.clear(),
        }
    }

    pub fn select_all(&mut self) {
        let n = row_count(&self.roots);
        self.sel.select_all(n);
    }

    pub fn is_expanded(&self, path: &[usize]) -> bool {
        self.node(path).is_some_and(|n| n.expanded)
    }

    /// Expand or collapse the node at `path` programmatically. Loads lazy children through the loader and does not fire callbacks.
    pub fn set_expanded(&mut self, path: &[usize], expanded: bool) {
        let _ = self.apply_expand(path, expanded);
    }

    /// Set or replace children of the node at `path` and mark it loaded.
    /// Selection of rows below it stays consistent.
    pub fn set_children(&mut self, path: &[usize], children: Vec<TreeNode>) {
        let row = row_of_path(&self.roots, path);
        let Some(node) = node_at_mut(&mut self.roots, path) else {
            return;
        };
        let old = if node.expanded {
            row_count(&node.children)
        } else {
            0
        };
        node.children = children;
        node.lazy = false;
        let new = if node.expanded {
            row_count(&node.children)
        } else {
            0
        };
        if let Some(row) = row {
            self.remap_rows(row, old, new);
        }
    }

    /// Shift selected rows after the subtree below `row` changes from `old` to `new` visible rows.
    /// Selected rows that disappeared collapse into `row`.
    fn remap_rows(&mut self, row: usize, old: usize, new: usize) {
        if old == new {
            return;
        }
        let lost = new < old && self.sel.iter().any(|x| x > row + new && x <= row + old);
        self.sel.remap(|x| {
            if x <= row {
                Some(x)
            } else {
                let off = x - row;
                if off <= old {
                    (off <= new).then_some(x)
                } else {
                    Some(x - old + new)
                }
            }
        });
        if lost {
            self.sel.insert(row);
        }
    }

    /// Expand or collapse `path`. Returns `Some(changed_to)` if the state changed.
    /// Expanding loads lazy children.
    fn apply_expand(&mut self, path: &[usize], expand: bool) -> Option<bool> {
        let row = row_of_path(&self.roots, path);
        let node = node_at_mut(&mut self.roots, path)?;
        if !node.has_children() || node.expanded == expand {
            return None;
        }
        let old = if node.expanded {
            row_count(&node.children)
        } else {
            0
        };
        node.expanded = expand;
        if expand
            && node.lazy
            && let Some(loader) = self.loader.as_mut()
        {
            node.children = loader(path);
            node.lazy = false;
        }
        let new = if node.expanded {
            row_count(&node.children)
        } else {
            0
        };
        if let Some(row) = row {
            self.remap_rows(row, old, new);
        }
        Some(expand)
    }

    fn toggle_path(&mut self, path: &[usize], cx: &mut EventCx<'_>) {
        let Some(node) = node_at(&self.roots, path) else {
            return;
        };
        let want = !node.expanded;
        self.expand_path(path, want, cx);
    }

    fn expand_path(&mut self, path: &[usize], expand: bool, cx: &mut EventCx<'_>) {
        if let Some(state) = self.apply_expand(path, expand) {
            if let Some(cb) = self.on_expand.as_mut() {
                cb(path, state, cx);
            }
            self.fire_selection_callbacks(cx);
            cx.request_redraw();
        }
    }

    fn fire_selection_callbacks(&mut self, cx: &mut EventCx<'_>) {
        // Expanding can remove or shift selected rows; report the new set.
        if let Some(cb) = self.on_selection_change.as_mut() {
            let rows = self.sel.to_vec();
            cb(&rows, cx);
        }
    }

    fn mutate_selection(&mut self, cx: &mut EventCx<'_>, change: impl FnOnce(&mut Selection)) {
        let before = self.sel.clone();
        change(&mut self.sel);
        if self.sel != before {
            if let Some(path) = self.sel.cursor().and_then(|r| path_of_row(&self.roots, r))
                && let Some(cb) = self.on_select.as_mut()
            {
                cb(&path, cx);
            }
            self.fire_selection_callbacks(cx);
        }
        cx.request_redraw();
    }

    fn click_row(&mut self, row: usize, mods: Modifiers, cx: &mut EventCx<'_>) {
        let multi = self.multi;
        self.mutate_selection(cx, |s| s.click(row, mods, multi));
    }

    fn navigate_to(&mut self, row: usize, shift: bool, cx: &mut EventCx<'_>) {
        let multi = self.multi;
        self.mutate_selection(cx, |s| s.navigate(row, shift, multi));
    }

    fn row_at(&self, pos: Point) -> Option<usize> {
        if !self.bounds.contains(pos) {
            return None;
        }
        let row = ((pos.y - self.bounds.top() + self.scroll_y) / self.row_h).floor();
        if row < 0.0 {
            return None;
        }
        let row = row as usize;
        (row < row_count(&self.roots)).then_some(row)
    }

    fn marker_hit(&self, pos: Point, depth: usize) -> bool {
        let x = self.bounds.left() + 8.0 + depth as f32 * self.indent;
        pos.x >= x - 4.0 && pos.x < x + 14.0
    }

    fn handle_key(&mut self, cx: &mut EventCx<'_>, key: KeyCode, mods: Modifiers) -> EventResult {
        let n = row_count(&self.roots);
        let ctrl = mods.ctrl || mods.meta;
        match key {
            KeyCode::Char('c') if ctrl => {
                if let Some(t) = self.selected_text() {
                    cx.clipboard_set = Some(t);
                }
                return EventResult::Handled;
            }
            KeyCode::Char('a') if ctrl && self.multi => {
                if n > 0 {
                    self.mutate_selection(cx, |s| s.select_all(n));
                }
                return EventResult::Handled;
            }
            _ => {}
        }
        if n == 0 {
            return EventResult::Ignored;
        }
        let cursor = self.sel.cursor();
        let shift = mods.shift;
        let page = 10;
        match key {
            KeyCode::Down => self.navigate_to(cursor.map_or(0, |i| (i + 1).min(n - 1)), shift, cx),
            KeyCode::Up => self.navigate_to(cursor.map_or(0, |i| i.saturating_sub(1)), shift, cx),
            KeyCode::PageDown => {
                self.navigate_to(cursor.map_or(0, |i| (i + page).min(n - 1)), shift, cx)
            }
            KeyCode::PageUp => {
                self.navigate_to(cursor.map_or(0, |i| i.saturating_sub(page)), shift, cx)
            }
            KeyCode::Home => self.navigate_to(0, shift, cx),
            KeyCode::End => self.navigate_to(n - 1, shift, cx),
            KeyCode::Right | KeyCode::Left | KeyCode::Enter => {
                let Some(row) = cursor else {
                    return EventResult::Ignored;
                };
                let Some(path) = path_of_row(&self.roots, row) else {
                    return EventResult::Ignored;
                };
                let node = node_at(&self.roots, &path).expect("path from row");
                match key {
                    KeyCode::Enter => self.toggle_path(&path, cx),
                    KeyCode::Right => {
                        if node.has_children() && !node.expanded {
                            self.expand_path(&path, true, cx);
                        } else if node.expanded && !node.children.is_empty() {
                            self.navigate_to(row + 1, false, cx);
                        }
                    }
                    _ => {
                        if node.expanded {
                            self.expand_path(&path, false, cx);
                        } else if path.len() > 1 {
                            let parent = &path[..path.len() - 1];
                            if let Some(pr) = row_of_path(&self.roots, parent) {
                                self.navigate_to(pr, false, cx);
                            }
                        }
                    }
                }
            }
            _ => return EventResult::Ignored,
        }
        EventResult::Handled
    }
}

/// Number of visible rows in `nodes`, including expanded subtrees.
fn row_count(nodes: &[TreeNode]) -> usize {
    let mut n = 0;
    for node in nodes {
        n += 1;
        if node.expanded {
            n += row_count(&node.children);
        }
    }
    n
}

fn node_at<'a>(nodes: &'a [TreeNode], path: &[usize]) -> Option<&'a TreeNode> {
    let (first, rest) = path.split_first()?;
    let n = nodes.get(*first)?;
    if rest.is_empty() {
        Some(n)
    } else {
        node_at(&n.children, rest)
    }
}

fn node_at_mut<'a>(nodes: &'a mut [TreeNode], path: &[usize]) -> Option<&'a mut TreeNode> {
    let (first, rest) = path.split_first()?;
    let n = nodes.get_mut(*first)?;
    if rest.is_empty() {
        Some(n)
    } else {
        node_at_mut(&mut n.children, rest)
    }
}

/// Child-index path for visible row `target`. Skips collapsed or out-of-range subtrees without walking them.
fn path_of_row(nodes: &[TreeNode], target: usize) -> Option<Vec<usize>> {
    fn walk(nodes: &[TreeNode], target: usize, cur: &mut usize, path: &mut Vec<usize>) -> bool {
        for (i, n) in nodes.iter().enumerate() {
            path.push(i);
            if *cur == target {
                return true;
            }
            *cur += 1;
            if n.expanded {
                let sub = row_count(&n.children);
                if target < *cur + sub {
                    return walk(&n.children, target, cur, path);
                }
                *cur += sub;
            }
            path.pop();
        }
        false
    }
    let mut path = Vec::new();
    let mut cur = 0;
    walk(nodes, target, &mut cur, &mut path).then_some(path)
}

/// Visible-row index for `path`, or `None` if it (or an ancestor) is hidden.
fn row_of_path(nodes: &[TreeNode], path: &[usize]) -> Option<usize> {
    let mut row = 0;
    let mut level = nodes;
    for (depth, &idx) in path.iter().enumerate() {
        if idx >= level.len() {
            return None;
        }
        for n in &level[..idx] {
            row += 1;
            if n.expanded {
                row += row_count(&n.children);
            }
        }
        if depth + 1 < path.len() {
            let n = &level[idx];
            if !n.expanded {
                return None;
            }
            row += 1;
            level = &n.children;
        }
    }
    Some(row)
}

fn collect_labels<'a>(nodes: &'a [TreeNode], out: &mut Vec<&'a str>) {
    for n in nodes {
        out.push(n.label.as_str());
        if n.expanded {
            collect_labels(&n.children, out);
        }
    }
}

impl TreeView {
    fn row_window(&self, visible: Rect) -> (usize, usize) {
        let first = ((visible.top() - self.bounds.top() + self.scroll_y) / self.row_h)
            .floor()
            .max(0.0) as usize;
        let last = ((visible.bottom() - self.bounds.top() + self.scroll_y) / self.row_h)
            .ceil()
            .max(0.0) as usize;
        (first, last)
    }

    /// Rows that would be painted when `viewport` is visible, in absolute coordinates.
    pub fn painted_row_count(&self, viewport: Rect) -> usize {
        let vis = viewport.intersect(self.bounds);
        if vis.height() <= 0.0 {
            return 0;
        }
        let (first, last) = self.row_window(vis);
        last.min(row_count(&self.roots)).saturating_sub(first)
    }

    #[allow(clippy::too_many_arguments)]
    fn paint_nodes(
        &self,
        nodes: &[TreeNode],
        depth: usize,
        row: &mut usize,
        first: usize,
        last: usize,
        theme: &sylumo_core::style::Theme,
        painter: &mut Painter,
    ) {
        for n in nodes {
            if *row >= last {
                return;
            }
            let has_kids = n.has_children();
            let subtree = 1 + if n.expanded {
                row_count(&n.children)
            } else {
                0
            };
            if *row + subtree <= first {
                *row += subtree; // Entirely above the window.
                continue;
            }
            if *row >= first {
                let y = self.bounds.top() + *row as f32 * self.row_h - self.scroll_y;
                let r = Rect::from_xywh(self.bounds.left(), y, self.bounds.width(), self.row_h);
                if self.sel.contains(*row) {
                    let sel = Rect::from_xywh(
                        r.left() + 4.0,
                        r.top() + 1.0,
                        (r.width() - 8.0).max(0.0),
                        (r.height() - 2.0).max(0.0),
                    );
                    painter.fill_rounded_rect(sel, theme.radius.value, theme.accent.with_alpha(42));
                }
                let x = self.bounds.left() + 8.0 + depth as f32 * self.indent;
                if has_kids {
                    let mark = if n.expanded { "▾" } else { "▸" };
                    painter.text(
                        Point::new(x, y + 5.0),
                        TextRun::new(mark, 0.85),
                        theme.fg_muted,
                    );
                }
                painter.text(
                    Point::new(x + 14.0, y + 5.0),
                    TextRun::new(n.label.as_str(), 0.9),
                    theme.foreground,
                );
            }
            *row += 1;
            if n.expanded && !n.children.is_empty() {
                self.paint_nodes(&n.children, depth + 1, row, first, last, theme, painter);
            }
        }
    }
}

impl Widget for TreeView {
    fn id(&self) -> WidgetId {
        self.id
    }

    fn layout(&mut self, cx: &mut LayoutCx<'_>, constraints: Constraints) -> Size {
        let h = row_count(&self.roots) as f32 * self.row_h;
        let w = Constraints::finite_max(constraints.max_width, 280.0);
        let size = constraints.constrain(Size::new(w, h.max(self.row_h)));
        self.bounds = Rect::new(cx.origin, size);
        self.pan.reduce_motion = cx.theme.reduce_motion;
        let max_scroll = (h - size.height).max(0.0);
        self.scroll_y = self.scroll_y.clamp(0.0, max_scroll);
        size
    }

    fn paint(&self, cx: &PaintCx<'_>, painter: &mut Painter) {
        let theme = cx.theme;
        // Paint only rows that intersect the clipped visible region.
        let visible = painter.visible_rect().intersect(self.bounds);
        if visible.height() <= 0.0 || visible.width() <= 0.0 {
            return;
        }
        let (first, last) = self.row_window(visible);
        let mut row = 0usize;
        self.paint_nodes(&self.roots, 0, &mut row, first, last, theme, painter);
        focus_ring(painter, self.bounds, theme, cx.focus == Some(self.id));
    }

    fn event(&mut self, cx: &mut EventCx<'_>, event: &Event) -> EventResult {
        cx.register_focusable(self.id);
        match event {
            Event::PointerMove { pos, .. } if self.pan.gesture.is_down() => {
                if let Some(delta) = self.pan.moved(*pos, cx.dt) {
                    let content = row_count(&self.roots) as f32 * self.row_h;
                    let max_scroll = (content - self.bounds.height()).max(0.0);
                    self.scroll_y = (self.scroll_y + delta).clamp(0.0, max_scroll);
                    cx.request_redraw();
                    return EventResult::Handled;
                }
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
                return EventResult::Handled;
            }
            Event::Tick { dt } => {
                let fling = self.pan.tick_fling(*dt);
                if fling.abs() > 0.01 {
                    let content = row_count(&self.roots) as f32 * self.row_h;
                    let max_scroll = (content - self.bounds.height()).max(0.0);
                    self.scroll_y = (self.scroll_y + fling).clamp(0.0, max_scroll);
                    cx.request_redraw();
                }
            }
            Event::PointerScroll { pos, delta_y, .. } if self.bounds.contains(*pos) => {
                let content = row_count(&self.roots) as f32 * self.row_h;
                let max_scroll = (content - self.bounds.height()).max(0.0);
                self.scroll_y = (self.scroll_y - *delta_y).clamp(0.0, max_scroll);
                cx.request_redraw();
                return EventResult::Handled;
            }
            Event::PointerDown {
                pos,
                button: MouseButton::Left,
                modifiers,
            } if self.bounds.contains(*pos) => {
                self.pan.down(*pos);
                cx.set_capture(self.id);
                cx.set_focus(self.id);
                if let Some(row) = self.row_at(*pos) {
                    let path = path_of_row(&self.roots, row).unwrap_or_default();
                    let on_marker = node_at(&self.roots, &path).is_some_and(|n| n.has_children())
                        && self.marker_hit(*pos, path.len().saturating_sub(1));
                    if on_marker {
                        self.toggle_path(&path, cx);
                    } else {
                        self.click_row(row, *modifiers, cx);
                    }
                    return EventResult::Handled;
                }
                cx.request_redraw();
                return EventResult::Handled;
            }
            Event::PointerMove { pos, .. } if self.bounds.contains(*pos) => {
                cx.cursor = Cursor::Pointer;
            }
            Event::KeyDown { key, modifiers, .. } if cx.is_focused(self.id) => {
                return self.handle_key(cx, *key, *modifiers);
            }
            _ => {}
        }
        EventResult::Ignored
    }

    fn bounds(&self) -> Rect {
        self.bounds
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::paint::DrawCmd;
    use sylumo_core::style::Theme;
    use sylumo_draw::layout::{Constraints, LayoutCx};

    fn big_tree() -> TreeView {
        let roots = (0..100)
            .map(|i| {
                TreeNode::branch(
                    format!("dir {i}"),
                    (0..100)
                        .map(|j| TreeNode::leaf(format!("file {i}/{j}")))
                        .collect(),
                )
            })
            .collect();
        let mut t = TreeView::new(roots);
        let theme = Theme::util_light();
        let mut lcx = LayoutCx {
            origin: Point::ZERO,
            theme: &theme,
            scale: 1.0,
            safe_insets: sylumo_core::geometry::Insets::ZERO,
            ime_insets: sylumo_core::geometry::Insets::ZERO,
        };
        t.layout(&mut lcx, Constraints::loose(Size::new(300.0, 1.0e7)));
        t
    }

    fn texts(p: &Painter) -> usize {
        p.commands()
            .iter()
            .filter(|c| matches!(c, DrawCmd::Text { .. }))
            .count()
    }

    #[test]
    fn only_visible_rows_are_painted() {
        let t = big_tree();
        let theme = Theme::util_light();
        let pcx = PaintCx {
            theme: &theme,
            focus: None,
            scale: 1.0,
            safe_insets: sylumo_core::geometry::Insets::ZERO,
            ime_insets: sylumo_core::geometry::Insets::ZERO,
        };

        let mut p = Painter::new();
        p.clip_push(Rect::from_xywh(0.0, 120_000.0, 300.0, 240.0));
        t.paint(&pcx, &mut p);
        p.clip_pop();
        let n = texts(&p);
        assert!((10..=30).contains(&n), "painted {n} text runs for ~10 rows");
        assert_eq!(
            t.painted_row_count(Rect::from_xywh(0.0, 120_000.0, 300.0, 240.0)),
            10
        );

        let first_y = p
            .commands()
            .iter()
            .filter_map(|c| match c {
                DrawCmd::Text { pos, .. } => Some(pos.y),
                _ => None,
            })
            .fold(f32::MAX, f32::min);
        assert!(
            (first_y - (120_000.0 + 5.0)).abs() < 1.0,
            "first row y = {first_y}"
        );

        let mut p = Painter::new();
        p.clip_push(Rect::from_xywh(0.0, -500.0, 300.0, 100.0));
        t.paint(&pcx, &mut p);
        assert_eq!(texts(&p), 0);
    }

    #[test]
    fn visible_rect_tracks_clip_and_translation() {
        let mut p = Painter::new();
        assert!(p.visible_rect().width() > 1.0e8);
        p.clip_push(Rect::from_xywh(10.0, 10.0, 100.0, 100.0));
        p.clip_push(Rect::from_xywh(50.0, 0.0, 200.0, 40.0));
        assert_eq!(p.visible_rect(), Rect::from_xywh(50.0, 10.0, 60.0, 30.0));
        p.clip_pop();
        assert_eq!(p.visible_rect(), Rect::from_xywh(10.0, 10.0, 100.0, 100.0));
        p.translate(5.0, 5.0);
        assert_eq!(p.visible_rect(), Rect::from_xywh(5.0, 5.0, 100.0, 100.0));
    }

    fn dispatch(t: &mut TreeView, ev: Event) -> Option<String> {
        let mut f = Vec::new();
        let mut cx = EventCx::new(&mut f);
        cx.focus = Some(t.id());
        t.event(&mut cx, &ev);
        cx.clipboard_set.take()
    }

    fn small() -> TreeView {
        let roots = vec![
            TreeNode::branch("a", vec![TreeNode::leaf("a0"), TreeNode::leaf("a1")]),
            TreeNode {
                label: "b".into(),
                children: vec![TreeNode::leaf("b0"), TreeNode::leaf("b1")],
                expanded: false,
                lazy: false,
            },
            TreeNode::leaf("c"),
        ];
        let mut t = TreeView::new(roots);
        let theme = Theme::util_light();
        let mut lcx = LayoutCx {
            origin: Point::ZERO,
            theme: &theme,
            scale: 1.0,
            safe_insets: sylumo_core::geometry::Insets::ZERO,
            ime_insets: sylumo_core::geometry::Insets::ZERO,
        };
        t.layout(&mut lcx, Constraints::loose(Size::new(300.0, 1.0e4)));
        t
    }

    fn click(t: &mut TreeView, row: usize, x: f32, modifiers: Modifiers) {
        dispatch(
            t,
            Event::PointerDown {
                pos: Point::new(x, row as f32 * 24.0 + 10.0),
                button: MouseButton::Left,
                modifiers,
            },
        );
    }

    fn relayout(t: &mut TreeView) {
        let theme = Theme::util_light();
        let mut lcx = LayoutCx {
            origin: Point::ZERO,
            theme: &theme,
            scale: 1.0,
            safe_insets: sylumo_core::geometry::Insets::ZERO,
            ime_insets: sylumo_core::geometry::Insets::ZERO,
        };
        t.layout(&mut lcx, Constraints::loose(Size::new(300.0, 1.0e4)));
    }

    fn key(t: &mut TreeView, key: KeyCode, modifiers: Modifiers) -> Option<String> {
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
    fn path_row_roundtrip() {
        let mut t = small();
        assert_eq!(path_of_row(&t.roots, 0), Some(vec![0]));
        assert_eq!(path_of_row(&t.roots, 2), Some(vec![0, 1]));
        assert_eq!(path_of_row(&t.roots, 3), Some(vec![1]));
        assert_eq!(path_of_row(&t.roots, 5), None);
        assert_eq!(row_of_path(&t.roots, &[0, 1]), Some(2));
        assert_eq!(row_of_path(&t.roots, &[1, 0]), None);
        t.set_expanded(&[1], true);
        assert_eq!(row_of_path(&t.roots, &[1, 1]), Some(5));
        assert_eq!(row_of_path(&t.roots, &[2]), Some(6));
        for r in 0..t.visible_row_count() {
            let p = path_of_row(&t.roots, r).unwrap();
            assert_eq!(row_of_path(&t.roots, &p), Some(r));
        }
    }

    #[test]
    fn marker_click_toggles_row_click_selects() {
        let mut t = small();
        click(&mut t, 3, 10.0, Modifiers::default());
        assert!(t.is_expanded(&[1]));
        assert!(t.selected_rows().is_empty());
        click(&mut t, 3, 100.0, Modifiers::default());
        assert_eq!(t.selected_rows(), vec![3]);
        assert!(t.is_expanded(&[1]), "label click does not toggle");
    }

    #[test]
    fn ctrl_and_shift_multi_select() {
        let mut t = small();
        click(&mut t, 0, 100.0, Modifiers::default());
        click(&mut t, 2, 100.0, ctrl());
        assert_eq!(t.selected_rows(), vec![0, 2]);
        click(&mut t, 4, 100.0, shift());
        assert_eq!(t.selected_rows(), vec![2, 3, 4]);
        key(&mut t, KeyCode::Char('a'), ctrl());
        assert_eq!(t.selected_rows(), vec![0, 1, 2, 3, 4]);
        let text = key(&mut t, KeyCode::Char('c'), ctrl()).unwrap();
        assert_eq!(text, "a\na0\na1\nb\nc");
    }

    #[test]
    fn single_mode_ignores_modifiers() {
        let mut t = small().multi_select(false);
        click(&mut t, 0, 100.0, Modifiers::default());
        click(&mut t, 2, 100.0, ctrl());
        assert_eq!(t.selected_rows(), vec![2]);
    }

    #[test]
    fn selection_survives_expand_above_and_collapse_selects_parent() {
        let mut t = small();
        click(&mut t, 4, 100.0, Modifiers::default());
        t.set_expanded(&[1], true); // b gains two children above c.
        assert_eq!(t.selected_rows(), vec![6]);
        assert_eq!(t.selected_labels(), vec!["c".to_string()]);
        click(&mut t, 4, 100.0, ctrl()); // b0, row 4.
        assert_eq!(t.selected_labels(), vec!["b0".to_string(), "c".to_string()]);
        t.set_expanded(&[1], false);
        assert_eq!(t.selected_labels(), vec!["b".to_string(), "c".to_string()]);
        assert_eq!(t.selected_rows(), vec![3, 4]);
    }

    #[test]
    fn keyboard_expand_collapse_navigate() {
        let mut t = small();
        click(&mut t, 3, 100.0, Modifiers::default());
        key(&mut t, KeyCode::Right, Modifiers::default());
        assert!(t.is_expanded(&[1]));
        key(&mut t, KeyCode::Right, Modifiers::default()); // Into the first child.
        assert_eq!(t.selected_rows(), vec![4]);
        key(&mut t, KeyCode::Left, Modifiers::default());
        assert_eq!(t.selected_rows(), vec![3]);
        key(&mut t, KeyCode::Left, Modifiers::default());
        assert!(!t.is_expanded(&[1]));
        key(&mut t, KeyCode::Enter, Modifiers::default());
        assert!(t.is_expanded(&[1]));
        key(&mut t, KeyCode::Down, shift());
        key(&mut t, KeyCode::Down, shift());
        assert_eq!(t.selected_rows(), vec![3, 4, 5]);
    }

    #[test]
    fn lazy_children_load_on_first_expand() {
        use std::cell::{Cell, RefCell};
        use std::rc::Rc;
        let loads = Rc::new(Cell::new(0));
        let expanded: Rc<RefCell<Vec<(Vec<usize>, bool)>>> = Rc::default();
        let (l2, e2) = (loads.clone(), expanded.clone());
        let mut t = TreeView::new(vec![TreeNode::lazy("root"), TreeNode::leaf("z")])
            .lazy(move |path| {
                l2.set(l2.get() + 1);
                assert_eq!(path, &[0]);
                vec![TreeNode::leaf("k0"), TreeNode::lazy("k1")]
            })
            .on_expand(move |p, state, _| e2.borrow_mut().push((p.to_vec(), state)));
        relayout(&mut t);
        assert_eq!(t.visible_row_count(), 2);
        click(&mut t, 0, 10.0, Modifiers::default()); // Marker: expand and load.
        assert_eq!(loads.get(), 1);
        assert_eq!(t.visible_row_count(), 4);
        assert_eq!(t.node(&[0, 1]).map(|n| n.lazy), Some(true));
        click(&mut t, 0, 10.0, Modifiers::default());
        click(&mut t, 0, 10.0, Modifiers::default());
        assert_eq!(loads.get(), 1);
        assert_eq!(
            *expanded.borrow(),
            vec![(vec![0], true), (vec![0], false), (vec![0], true)]
        );
    }

    #[test]
    fn lazy_without_loader_then_set_children() {
        let mut t = TreeView::new(vec![TreeNode::lazy("root"), TreeNode::leaf("z")]);
        relayout(&mut t);
        click(&mut t, 1, 100.0, Modifiers::default());
        click(&mut t, 0, 10.0, Modifiers::default()); // Expand; nothing to load.
        assert!(t.is_expanded(&[0]));
        assert_eq!(t.visible_row_count(), 2);
        t.set_children(&[0], vec![TreeNode::leaf("x"), TreeNode::leaf("y")]);
        assert_eq!(t.visible_row_count(), 4);
        assert_eq!(
            t.selected_labels(),
            vec!["z".to_string()],
            "selection shifted with z"
        );
        assert!(!t.node(&[0]).unwrap().lazy);
    }

    #[test]
    fn selection_callbacks() {
        use std::cell::RefCell;
        use std::rc::Rc;
        let seen: Rc<RefCell<Vec<Vec<usize>>>> = Rc::default();
        let s2 = seen.clone();
        let mut t = small().on_select(move |p, _| s2.borrow_mut().push(p.to_vec()));
        click(&mut t, 2, 100.0, Modifiers::default());
        click(&mut t, 2, 100.0, Modifiers::default());
        click(&mut t, 4, 100.0, Modifiers::default());
        assert_eq!(*seen.borrow(), vec![vec![0, 1], vec![2]]);
    }
}
