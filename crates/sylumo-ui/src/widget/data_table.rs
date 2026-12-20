//! Typed data table: owns `Vec<T>` and maps it through per-column `Fn(&T) -> String` closures on top of
//! [`Table`] (sorting, resizing, virtualization, multi-select, TSV copy).
//!
//! ```
//! use sylumo_ui::widget::DataTable;
//!
//! struct User { name: String, age: u32 }
//! let table = DataTable::new()
//!     .column("Name", |u: &User| u.name.clone())
//!     .numeric_column("Age", |u: &User| u.age.to_string())
//!     .items(vec![User { name: "Ada".into(), age: 36 }]);
//! assert_eq!(table.len(), 1);
//! ```

use std::cell::RefCell;
use std::rc::Rc;

use crate::event::{Event, EventCx, EventResult};
use crate::paint::{PaintCx, Painter};
use crate::widget::Widget;
use crate::widget::semantics::Semantics;
use crate::widget::table::Table;
use sylumo_core::geometry::{Rect, Size};
use sylumo_core::util::WidgetId;
use sylumo_draw::layout::{Constraints, LayoutCx};

/// Typed column: a title and a closure that renders a cell for `T`.
pub struct DataColumn<T> {
    title: String,
    value: Box<dyn Fn(&T) -> String>,
    numeric: bool,
}

impl<T> DataColumn<T> {
    pub fn new(title: impl Into<String>, value: impl Fn(&T) -> String + 'static) -> Self {
        Self {
            title: title.into(),
            value: Box::new(value),
            numeric: false,
        }
    }

    /// Sort this column by numeric value rather than text.
    pub fn numeric(mut self) -> Self {
        self.numeric = true;
        self
    }

    pub fn title(&self) -> &str {
        &self.title
    }
}

type SelectionCb<T> = Box<dyn FnMut(&[&T], &mut EventCx<'_>)>;
type ActivateCb<T> = Box<dyn FnMut(&T, &mut EventCx<'_>)>;

/// Table over rows of a caller-defined type.
///
/// Items stay in the order they were passed ([`DataTable::items`]); visible order after the user sorts a column is handled internally,
/// and selection and callbacks always return the real `&T`.
pub struct DataTable<T> {
    table: Table,
    items: Vec<T>,
    columns: Vec<DataColumn<T>>,
    /// Display rows activated with Enter in the inner table; drained after each event.
    activated: Rc<RefCell<Vec<usize>>>,
    on_selection_change: Option<SelectionCb<T>>,
    on_activate: Option<ActivateCb<T>>,
}

impl<T> DataTable<T> {
    pub fn new() -> Self {
        let activated: Rc<RefCell<Vec<usize>>> = Rc::default();
        let sink = activated.clone();
        let table = Table::new(Vec::<String>::new()).on_activate(move |row, _| {
            sink.borrow_mut().push(row);
        });
        Self {
            table,
            items: Vec::new(),
            columns: Vec::new(),
            activated,
            on_selection_change: None,
            on_activate: None,
        }
    }

    pub fn column(self, title: impl Into<String>, value: impl Fn(&T) -> String + 'static) -> Self {
        self.with_column(DataColumn::new(title, value))
    }

    pub fn numeric_column(
        self,
        title: impl Into<String>,
        value: impl Fn(&T) -> String + 'static,
    ) -> Self {
        self.with_column(DataColumn::new(title, value).numeric())
    }

    pub fn with_column(mut self, column: DataColumn<T>) -> Self {
        let idx = self.columns.len();
        self.table.push_column(column.title.clone());
        if column.numeric {
            self.table.set_numeric_column(idx);
        }
        self.columns.push(column);
        self.rebuild();
        self
    }

    pub fn items(mut self, items: Vec<T>) -> Self {
        self.set_items(items);
        self
    }

    /// Replace items. Selection is cleared.
    pub fn set_items(&mut self, items: Vec<T>) {
        self.items = items;
        self.table.clear_selection();
        self.rebuild();
    }

    pub fn row_height(mut self, h: f32) -> Self {
        self.table.set_row_height(h);
        self
    }

    /// Enable or disable multi-select (on by default).
    pub fn multi_select(mut self, on: bool) -> Self {
        self.table.set_multi_select(on);
        self
    }

    /// Called when the set of selected items changes.
    pub fn on_selection_change(mut self, f: impl FnMut(&[&T], &mut EventCx<'_>) + 'static) -> Self {
        self.on_selection_change = Some(Box::new(f));
        self
    }

    /// Called when Enter activates the selected row.
    pub fn on_activate(mut self, f: impl FnMut(&T, &mut EventCx<'_>) + 'static) -> Self {
        self.on_activate = Some(Box::new(f));
        self
    }

    pub fn as_slice(&self) -> &[T] {
        &self.items
    }

    /// Items in the order they were passed. Alias of [`DataTable::as_slice`].
    pub fn get_items(&self) -> &[T] {
        &self.items
    }

    pub fn len(&self) -> usize {
        self.items.len()
    }

    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }

    /// Mutable access to items. Call [`DataTable::refresh`] afterward.
    pub fn items_mut(&mut self) -> &mut Vec<T> {
        &mut self.items
    }

    /// Rebuild all cells after items were changed in place.
    pub fn refresh(&mut self) {
        self.rebuild();
    }

    /// Inner [`Table`] (sort state, scroll, column widths, ...).
    pub fn table(&self) -> &Table {
        &self.table
    }

    pub fn table_mut(&mut self) -> &mut Table {
        &mut self.table
    }

    /// Item at display row `row`, honoring the current sort order.
    pub fn item_at_row(&self, row: usize) -> Option<&T> {
        self.table.source_row(row).and_then(|i| self.items.get(i))
    }

    pub fn selected_item(&self) -> Option<&T> {
        self.table.selected().and_then(|r| self.item_at_row(r))
    }

    pub fn selected_items(&self) -> Vec<&T> {
        self.table
            .selected_rows()
            .into_iter()
            .filter_map(|r| self.item_at_row(r))
            .collect()
    }

    /// Indices in [`DataTable::as_slice`] of selected items, ascending.
    pub fn selected_indices(&self) -> Vec<usize> {
        let mut v: Vec<usize> = self
            .table
            .selected_rows()
            .into_iter()
            .filter_map(|r| self.table.source_row(r))
            .collect();
        v.sort_unstable();
        v
    }

    /// Selected rows as TSV. This is what Ctrl+C copies.
    pub fn selected_tsv(&self) -> Option<String> {
        self.table.selected_rows_tsv()
    }

    fn rebuild(&mut self) {
        let rows: Vec<Vec<String>> = self
            .items
            .iter()
            .map(|item| self.columns.iter().map(|c| (c.value)(item)).collect())
            .collect();
        self.table.set_rows(rows);
    }
}

impl<T> Default for DataTable<T> {
    fn default() -> Self {
        Self::new()
    }
}

impl<T> Widget for DataTable<T> {
    fn id(&self) -> WidgetId {
        self.table.id()
    }

    fn layout(&mut self, cx: &mut LayoutCx<'_>, constraints: Constraints) -> Size {
        self.table.layout(cx, constraints)
    }

    fn paint(&self, cx: &PaintCx<'_>, painter: &mut Painter) {
        self.table.paint(cx, painter);
    }

    fn event(&mut self, cx: &mut EventCx<'_>, event: &Event) -> EventResult {
        let before = self.selected_indices();
        let result = self.table.event(cx, event);

        let after = self.selected_indices();
        if after != before
            && let Some(cb) = self.on_selection_change.as_mut()
        {
            let refs: Vec<&T> = after.iter().filter_map(|&i| self.items.get(i)).collect();
            cb(&refs, cx);
        }

        let rows: Vec<usize> = self.activated.borrow_mut().drain(..).collect();
        for row in rows {
            let item = self.table.source_row(row).and_then(|i| self.items.get(i));
            if let (Some(item), Some(cb)) = (item, self.on_activate.as_mut()) {
                cb(item, cx);
            }
        }
        result
    }

    fn bounds(&self) -> Rect {
        self.table.bounds()
    }

    fn semantics(&self) -> Option<Semantics> {
        self.table.semantics()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::event::{KeyCode, Modifiers, MouseButton};
    use sylumo_core::geometry::Point;
    use sylumo_core::style::Theme;

    #[derive(Debug, PartialEq)]
    struct User {
        name: &'static str,
        age: u32,
    }

    fn users() -> Vec<User> {
        vec![
            User {
                name: "Carol",
                age: 100,
            },
            User {
                name: "alice",
                age: 9,
            },
            User {
                name: "Bob",
                age: 20,
            },
        ]
    }

    fn table() -> DataTable<User> {
        let mut t = DataTable::new()
            .column("Name", |u: &User| u.name.to_string())
            .numeric_column("Age", |u: &User| u.age.to_string())
            .items(users());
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

    fn dispatch(t: &mut DataTable<User>, ev: Event) {
        let mut f = Vec::new();
        let mut cx = EventCx::new(&mut f);
        cx.focus = Some(t.id());
        t.event(&mut cx, &ev);
    }

    fn click(t: &mut DataTable<User>, x: f32, y: f32, modifiers: Modifiers) {
        let pos = Point::new(x, y);
        dispatch(
            t,
            Event::PointerDown {
                pos,
                button: MouseButton::Left,
                modifiers,
            },
        );
        dispatch(
            t,
            Event::PointerUp {
                pos,
                button: MouseButton::Left,
                modifiers,
            },
        );
    }

    /// Click the header of column `col`. Columns are 150 wide at 300px.
    fn sort_by_col(t: &mut DataTable<User>, col: usize) {
        click(t, 20.0 + col as f32 * 150.0, 10.0, Modifiers::default());
    }

    fn click_row(t: &mut DataTable<User>, row: usize, modifiers: Modifiers) {
        click(t, 10.0, 28.0 + row as f32 * 26.0 + 5.0, modifiers);
    }

    #[test]
    fn renders_cells_through_column_closures() {
        let t = table();
        assert_eq!(t.len(), 3);
        assert_eq!(t.table().row(0).unwrap(), ["Carol", "100"]);
        assert_eq!(t.table().row(1).unwrap(), ["alice", "9"]);
    }

    #[test]
    fn selected_item_is_typed_and_survives_sorting() {
        let mut t = table();
        click_row(&mut t, 1, Modifiers::default()); // alice
        assert_eq!(t.selected_item().map(|u| u.name), Some("alice"));
        sort_by_col(&mut t, 0); // Ascending by text: Bob, Carol, alice.
        assert_eq!(t.item_at_row(0).map(|u| u.name), Some("Bob"));
        assert_eq!(t.selected_item().map(|u| u.name), Some("alice"));
        assert_eq!(t.as_slice(), users().as_slice());
        assert_eq!(t.selected_indices(), vec![1]);
    }

    #[test]
    fn numeric_column_sorts_by_value() {
        let mut t = table();
        sort_by_col(&mut t, 1);
        let ages: Vec<u32> = (0..3).map(|r| t.item_at_row(r).unwrap().age).collect();
        assert_eq!(ages, vec![9, 20, 100]);
    }

    #[test]
    fn multi_select_returns_items_in_display_order() {
        let mut t = table();
        click_row(&mut t, 0, Modifiers::default());
        click_row(
            &mut t,
            2,
            Modifiers {
                ctrl: true,
                ..Modifiers::default()
            },
        );
        let names: Vec<_> = t.selected_items().iter().map(|u| u.name).collect();
        assert_eq!(names, vec!["Carol", "Bob"]);
        assert_eq!(t.selected_tsv().as_deref(), Some("Carol\t100\nBob\t20"));
    }

    #[test]
    fn callbacks_receive_items() {
        let seen: Rc<RefCell<Vec<Vec<&'static str>>>> = Rc::default();
        let act: Rc<RefCell<Vec<&'static str>>> = Rc::default();
        let (s2, a2) = (seen.clone(), act.clone());
        let mut t = table()
            .on_selection_change(move |items, _| {
                s2.borrow_mut().push(items.iter().map(|u| u.name).collect())
            })
            .on_activate(move |u, _| a2.borrow_mut().push(u.name));
        click_row(&mut t, 2, Modifiers::default());
        sort_by_col(&mut t, 1); // Selection follows the item; no new callback.
        dispatch(
            &mut t,
            Event::KeyDown {
                key: KeyCode::Enter,
                modifiers: Modifiers::default(),
                repeat: false,
            },
        );
        assert_eq!(*seen.borrow(), vec![vec!["Bob"]]);
        assert_eq!(*act.borrow(), vec!["Bob"]);
    }

    #[test]
    fn set_items_rebuilds_and_clears_selection() {
        let mut t = table();
        click_row(&mut t, 0, Modifiers::default());
        t.set_items(vec![User {
            name: "Zed",
            age: 1,
        }]);
        assert_eq!(t.len(), 1);
        assert!(t.selected_item().is_none());
        assert_eq!(t.table().row(0).unwrap(), ["Zed", "1"]);
        t.items_mut()[0].age = 2;
        t.refresh();
        assert_eq!(t.table().row(0).unwrap(), ["Zed", "2"]);
    }
}
