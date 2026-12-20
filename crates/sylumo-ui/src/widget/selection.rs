//! Shared multi-select model for row widgets (`Table`, `TreeView`).
//!
//! Rows are addressed by display index.
//! The model stores the selected set, a *cursor* (last interacted row, returned by single-select APIs), and an *anchor* (start of Shift ranges).

use std::collections::BTreeSet;

use crate::event::Modifiers;

/// Multi-select state keyed by row index.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Selection {
    rows: BTreeSet<usize>,
    cursor: Option<usize>,
    anchor: Option<usize>,
}

impl Selection {
    pub fn new() -> Self {
        Self::default()
    }

    /// Cursor row (last clicked or reached by navigation), if any.
    pub fn cursor(&self) -> Option<usize> {
        self.cursor
    }

    /// Anchor row for Shift ranges, if any.
    pub fn anchor(&self) -> Option<usize> {
        self.anchor
    }

    pub fn contains(&self, row: usize) -> bool {
        self.rows.contains(&row)
    }

    pub fn len(&self) -> usize {
        self.rows.len()
    }

    pub fn is_empty(&self) -> bool {
        self.rows.is_empty()
    }

    pub fn to_vec(&self) -> Vec<usize> {
        self.rows.iter().copied().collect()
    }

    /// Selected rows in ascending order.
    pub fn iter(&self) -> impl Iterator<Item = usize> + '_ {
        self.rows.iter().copied()
    }

    pub fn clear(&mut self) {
        self.rows.clear();
        self.cursor = None;
        self.anchor = None;
    }

    pub fn set_single(&mut self, row: usize) {
        self.rows.clear();
        self.rows.insert(row);
        self.cursor = Some(row);
        self.anchor = Some(row);
    }

    /// Replace the selection with `rows`. Cursor and anchor become the last element.
    pub fn set_rows(&mut self, rows: impl IntoIterator<Item = usize>) {
        self.rows = rows.into_iter().collect();
        self.cursor = self.rows.iter().next_back().copied();
        self.anchor = self.cursor;
    }

    /// Add `row` to the selection and move the cursor there (and the anchor if unset).
    pub fn insert(&mut self, row: usize) {
        self.rows.insert(row);
        self.cursor = Some(row);
        self.anchor.get_or_insert(row);
    }

    pub fn select_all(&mut self, n: usize) {
        self.rows = (0..n).collect();
        if n > 0 {
            self.cursor.get_or_insert(0);
            self.anchor.get_or_insert(0);
        } else {
            self.cursor = None;
            self.anchor = None;
        }
    }

    /// Toggle one row (Ctrl+click). Cursor and anchor move to it.
    pub fn toggle(&mut self, row: usize) {
        if !self.rows.remove(&row) {
            self.rows.insert(row);
        }
        self.cursor = Some(row);
        self.anchor = Some(row);
    }

    /// Select the inclusive range `anchor..=row` (Shift+click or Shift+arrow).
    /// With `additive`, the existing selection is kept (Ctrl+Shift+click).
    /// The anchor stays put; the cursor moves to `row`.
    pub fn extend_to(&mut self, row: usize, additive: bool) {
        let anchor = self.anchor.or(self.cursor).unwrap_or(row);
        if !additive {
            self.rows.clear();
        }
        let (a, b) = if anchor <= row {
            (anchor, row)
        } else {
            (row, anchor)
        };
        self.rows.extend(a..=b);
        self.anchor = Some(anchor);
        self.cursor = Some(row);
    }

    /// Apply a pointer click on `row`, honoring modifiers.
    /// When `multi` is `false`, the result is always a single selection.
    pub fn click(&mut self, row: usize, mods: Modifiers, multi: bool) {
        let ctrl = mods.ctrl || mods.meta;
        if multi && mods.shift {
            self.extend_to(row, ctrl);
        } else if multi && ctrl {
            self.toggle(row);
        } else {
            self.set_single(row);
        }
    }

    /// Keyboard navigation to `row`: Shift extends the range, otherwise the selection is single.
    pub fn navigate(&mut self, row: usize, shift: bool, multi: bool) {
        if multi && shift {
            self.extend_to(row, false);
        } else {
            self.set_single(row);
        }
    }

    /// Drop rows `>= n` after the row set shrinks.
    /// Cursor and anchor are reset if they fall out of range.
    pub fn truncate(&mut self, n: usize) {
        self.rows.retain(|r| *r < n);
        if self.cursor.is_some_and(|c| c >= n) {
            self.cursor = self.rows.iter().next_back().copied();
        }
        if self.anchor.is_some_and(|a| a >= n) {
            self.anchor = self.cursor;
        }
    }

    /// Remap row indices through `map(old) -> Option<new>` after a reorder.
    pub fn remap(&mut self, map: impl Fn(usize) -> Option<usize>) {
        self.rows = self.rows.iter().filter_map(|r| map(*r)).collect();
        self.cursor = self.cursor.and_then(&map);
        self.anchor = self.anchor.and_then(&map);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
    fn plain_click_is_single() {
        let mut s = Selection::new();
        s.click(2, Modifiers::default(), true);
        s.click(4, Modifiers::default(), true);
        assert_eq!(s.to_vec(), vec![4]);
        assert_eq!(s.cursor(), Some(4));
    }

    #[test]
    fn ctrl_click_toggles() {
        let mut s = Selection::new();
        s.click(1, Modifiers::default(), true);
        s.click(3, ctrl(), true);
        assert_eq!(s.to_vec(), vec![1, 3]);
        s.click(1, ctrl(), true);
        assert_eq!(s.to_vec(), vec![3]);
    }

    #[test]
    fn shift_click_ranges_from_anchor() {
        let mut s = Selection::new();
        s.click(2, Modifiers::default(), true);
        s.click(5, shift(), true);
        assert_eq!(s.to_vec(), vec![2, 3, 4, 5]);
        s.click(3, shift(), true);
        assert_eq!(s.to_vec(), vec![2, 3]);
        s.click(0, shift(), true);
        assert_eq!(s.to_vec(), vec![0, 1, 2]);
    }

    #[test]
    fn ctrl_shift_adds_range() {
        let mut s = Selection::new();
        s.click(0, Modifiers::default(), true);
        s.click(5, ctrl(), true);
        let m = Modifiers {
            ctrl: true,
            shift: true,
            ..Modifiers::default()
        };
        s.click(7, m, true);
        assert_eq!(s.to_vec(), vec![0, 5, 6, 7]);
    }

    #[test]
    fn single_mode_ignores_modifiers() {
        let mut s = Selection::new();
        s.click(1, Modifiers::default(), false);
        s.click(4, ctrl(), false);
        s.click(6, shift(), false);
        assert_eq!(s.to_vec(), vec![6]);
    }

    #[test]
    fn select_all_and_truncate() {
        let mut s = Selection::new();
        s.select_all(5);
        assert_eq!(s.len(), 5);
        s.truncate(3);
        assert_eq!(s.to_vec(), vec![0, 1, 2]);
        s.select_all(0);
        assert!(s.is_empty());
    }

    #[test]
    fn navigate_with_shift_extends() {
        let mut s = Selection::new();
        s.navigate(1, false, true);
        s.navigate(2, true, true);
        s.navigate(3, true, true);
        assert_eq!(s.to_vec(), vec![1, 2, 3]);
        s.navigate(4, false, true);
        assert_eq!(s.to_vec(), vec![4]);
    }

    #[test]
    fn remap_follows_reorder() {
        let mut s = Selection::new();
        s.set_rows([0, 2]);
        s.remap(|r| Some(2 - r));
        assert_eq!(s.to_vec(), vec![0, 2]);
        assert_eq!(s.cursor(), Some(0));
    }
}
