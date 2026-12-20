//! Tabs with optional close buttons and an overflow menu (`...`).

use crate::event::{Event, EventCx, EventResult, KeyCode, MouseButton};
use crate::paint::{PaintCx, Painter};
use crate::widget::basics::next_id;
use crate::widget::{BoxedWidget, Widget};
use sylumo_core::geometry::{Point, Rect, Size};
use sylumo_core::style::Cursor;
use sylumo_core::util::WidgetId;
use sylumo_draw::layout::{Constraints, LayoutCx};
use sylumo_draw::text::{Font, TextRun};

const HEADER_H: f32 = 32.0;
const TAB_GAP: f32 = 4.0;
/// Width of the overflow button (`...`).
const OVERFLOW_W: f32 = 28.0;
const CLOSE_SIZE: f32 = 14.0;
/// Row height of the overflow popup list.
const POPUP_ROW_H: f32 = 24.0;

/// Choose a tab window `[first, end)` that fits in `avail` px.
///
/// Returns `(first, end, overflow)`. If everything fits, `(0, n, false)`.
/// Otherwise space is reserved for the overflow button, and the window is shifted from `first` (the previous window start) so `selected` stays visible.
pub(crate) fn fit_tabs(
    widths: &[f32],
    avail: f32,
    gap: f32,
    selected: usize,
    first: usize,
) -> (usize, usize, bool) {
    let n = widths.len();
    if n == 0 {
        return (0, 0, false);
    }
    let total: f32 = widths.iter().sum::<f32>() + gap * (n - 1) as f32;
    if total <= avail {
        return (0, n, false);
    }
    let avail = (avail - OVERFLOW_W - gap).max(0.0);
    let selected = selected.min(n - 1);
    let mut first = first.min(n - 1);
    if selected < first {
        first = selected;
    }
    loop {
        let mut end = first;
        let mut used = 0.0;
        while end < n {
            let w = widths[end] + if end > first { gap } else { 0.0 };
            if used + w > avail && end > first {
                break;
            }
            used += w;
            end += 1;
        }
        if selected < end {
            return (first, end, true);
        }
        first += 1;
    }
}

/// Tab strip with one visible content pane.
///
/// * `.closable(true)` adds a `*` button on each tab (middle-click also closes); [`Tabs::on_close`] can veto, and [`Tabs::remove_tab`] removes programmatically.
/// * If tabs do not fit the width, extras hide and the overflow button `...` opens a menu listing them. The selected tab always stays visible.
pub struct Tabs {
    id: WidgetId,
    items: Vec<(String, BoxedWidget)>,
    selected: usize,
    closable: bool,
    bounds: Rect,
    header: Rect,
    body: Rect,
    /// Tab rectangle, or `None` if hidden in the overflow menu.
    tab_rects: Vec<Option<Rect>>,
    close_rects: Vec<Option<Rect>>,
    /// Index of the first visible tab (strip scroll position).
    first_visible: usize,
    overflow: bool,
    overflow_btn: Rect,
    overflow_open: bool,
    /// Hidden tab indices shown in the overflow menu.
    hidden: Vec<usize>,
    popup: Rect,
    hover: Option<usize>,
    hover_close: Option<usize>,
    hover_popup: Option<usize>,
    on_close: Option<Box<dyn FnMut(usize, &mut EventCx<'_>) -> bool>>,
    on_change: Option<Box<dyn FnMut(usize, &mut EventCx<'_>)>>,
}

impl Tabs {
    pub fn new() -> Self {
        Self {
            id: next_id(),
            items: Vec::new(),
            selected: 0,
            closable: false,
            bounds: Rect::ZERO,
            header: Rect::ZERO,
            body: Rect::ZERO,
            tab_rects: Vec::new(),
            close_rects: Vec::new(),
            first_visible: 0,
            overflow: false,
            overflow_btn: Rect::ZERO,
            overflow_open: false,
            hidden: Vec::new(),
            popup: Rect::ZERO,
            hover: None,
            hover_close: None,
            hover_popup: None,
            on_close: None,
            on_change: None,
        }
    }

    pub fn tab(mut self, label: impl Into<String>, child: impl Widget + 'static) -> Self {
        self.items.push((label.into(), Box::new(child)));
        self
    }

    pub fn add_tab(&mut self, label: impl Into<String>, child: impl Widget + 'static) {
        self.items.push((label.into(), Box::new(child)));
    }

    pub fn closable(mut self, closable: bool) -> Self {
        self.closable = closable;
        self
    }

    /// Called when the user asks to close tab `index` (click on `*` or middle-click).
    /// Return `false` to veto; `true` removes the tab.
    pub fn on_close(mut self, f: impl FnMut(usize, &mut EventCx<'_>) -> bool + 'static) -> Self {
        self.on_close = Some(Box::new(f));
        self
    }

    pub fn on_change(mut self, f: impl FnMut(usize, &mut EventCx<'_>) + 'static) -> Self {
        self.on_change = Some(Box::new(f));
        self
    }

    pub fn selected(mut self, index: usize) -> Self {
        self.selected = index;
        self
    }

    pub fn set_selected(&mut self, index: usize) {
        if index < self.items.len() {
            self.selected = index;
        }
    }

    pub fn selected_index(&self) -> usize {
        self.selected
    }

    pub fn tab_count(&self) -> usize {
        self.items.len()
    }

    pub fn tab_label(&self, index: usize) -> Option<&str> {
        self.items.get(index).map(|(l, _)| l.as_str())
    }

    pub fn set_tab_label(&mut self, index: usize, label: impl Into<String>) {
        if let Some((l, _)) = self.items.get_mut(index) {
            *l = label.into();
        }
    }

    /// Whether tabs currently overflow the header (after layout).
    pub fn has_overflow(&self) -> bool {
        self.overflow
    }

    /// Indices of tabs hidden in the overflow menu (after layout).
    pub fn hidden_tabs(&self) -> &[usize] {
        &self.hidden
    }

    pub fn is_overflow_open(&self) -> bool {
        self.overflow_open
    }

    /// Remove tab `index` and return its label. Selection shifts so it still points at the same tab, or the nearest one if the selected tab was removed.
    pub fn remove_tab(&mut self, index: usize) -> Option<String> {
        if index >= self.items.len() {
            return None;
        }
        let (label, _) = self.items.remove(index);
        if index < self.selected {
            self.selected -= 1;
        }
        self.selected = self.selected.min(self.items.len().saturating_sub(1));
        self.hover = None;
        self.hover_close = None;
        self.overflow_open = false;
        Some(label)
    }

    fn select_tab(&mut self, index: usize, cx: &mut EventCx<'_>) {
        if index < self.items.len() && index != self.selected {
            self.selected = index;
            if let Some(cb) = self.on_change.as_mut() {
                cb(index, cx);
            }
        }
        cx.request_redraw();
    }

    fn request_close(&mut self, index: usize, cx: &mut EventCx<'_>) {
        let allow = match self.on_close.as_mut() {
            Some(cb) => cb(index, cx),
            None => true,
        };
        if allow {
            self.remove_tab(index);
        }
        cx.request_redraw();
    }

    fn tab_at(&self, pos: Point) -> Option<usize> {
        self.tab_rects
            .iter()
            .position(|r| r.is_some_and(|r| r.contains(pos)))
    }

    fn close_at(&self, pos: Point) -> Option<usize> {
        if !self.closable {
            return None;
        }
        self.close_rects
            .iter()
            .position(|r| r.is_some_and(|r| r.contains(pos)))
    }

    fn popup_row_at(&self, pos: Point) -> Option<usize> {
        if !self.popup.contains(pos) {
            return None;
        }
        let i = ((pos.y - self.popup.top()) / POPUP_ROW_H).floor() as usize;
        (i < self.hidden.len()).then_some(i)
    }
}

impl Default for Tabs {
    fn default() -> Self {
        Self::new()
    }
}

impl Widget for Tabs {
    fn id(&self) -> WidgetId {
        self.id
    }

    fn layout(&mut self, cx: &mut LayoutCx<'_>, constraints: Constraints) -> Size {
        let header_h = HEADER_H;
        let w = Constraints::finite_max(constraints.max_width, 500.0);
        let h = Constraints::finite_max(constraints.max_height, 300.0);
        let size = constraints.constrain(Size::new(w, h));
        let w = size.width;
        let h = size.height;
        self.bounds = Rect::new(cx.origin, size);
        self.header = Rect::from_xywh(cx.origin.x, cx.origin.y, w, header_h);
        self.body = Rect::from_xywh(
            cx.origin.x,
            cx.origin.y + header_h,
            w,
            (h - header_h).max(0.0),
        );

        let font = Font::new();
        let extra = if self.closable { CLOSE_SIZE + 6.0 } else { 0.0 };
        let widths: Vec<f32> = self
            .items
            .iter()
            .map(|(label, _)| font.measure_line(label, 0.95).width + 16.0 + extra)
            .collect();
        let (first, end, overflow) = fit_tabs(
            &widths,
            (w - 16.0).max(0.0),
            TAB_GAP,
            self.selected,
            self.first_visible,
        );
        self.first_visible = first;
        self.overflow = overflow;
        self.tab_rects = vec![None; widths.len()];
        self.close_rects = vec![None; widths.len()];
        self.hidden.clear();
        let mut x = cx.origin.x + 8.0;
        for (i, tw) in widths.iter().enumerate() {
            if i < first || i >= end {
                self.hidden.push(i);
                continue;
            }
            let r = Rect::from_xywh(x, cx.origin.y + 4.0, *tw, header_h - 8.0);
            self.tab_rects[i] = Some(r);
            if self.closable {
                self.close_rects[i] = Some(Rect::from_xywh(
                    r.right() - 6.0 - CLOSE_SIZE,
                    r.top() + (r.height() - CLOSE_SIZE) / 2.0,
                    CLOSE_SIZE,
                    CLOSE_SIZE,
                ));
            }
            x += tw + TAB_GAP;
        }
        if overflow {
            self.overflow_btn = Rect::from_xywh(
                self.header.right() - 8.0 - OVERFLOW_W,
                cx.origin.y + 4.0,
                OVERFLOW_W,
                header_h - 8.0,
            );
            let pw = self
                .hidden
                .iter()
                .map(|&i| font.measure_line(&self.items[i].0, 0.9).width)
                .fold(0.0_f32, f32::max)
                + 24.0;
            let pw = pw.max(120.0);
            self.popup = Rect::from_xywh(
                self.overflow_btn.right() - pw,
                self.header.bottom(),
                pw,
                self.hidden.len() as f32 * POPUP_ROW_H,
            );
        } else {
            self.overflow_btn = Rect::ZERO;
            self.popup = Rect::ZERO;
            self.overflow_open = false;
        }

        if let Some((_, child)) = self.items.get_mut(self.selected) {
            let mut child_cx = cx.child(Point::new(self.body.left() + 8.0, self.body.top() + 8.0));
            child.layout(
                &mut child_cx,
                Constraints::loose(Size::new(
                    (w - 16.0).max(0.0),
                    (h - header_h - 16.0).max(0.0),
                )),
            );
        }
        size
    }

    fn paint(&self, cx: &PaintCx<'_>, painter: &mut Painter) {
        let theme = cx.theme;
        painter.fill_rect(self.header, theme.bg_elevated);
        painter.line(
            Point::new(self.header.left(), self.header.bottom()),
            Point::new(self.header.right(), self.header.bottom()),
            theme.border,
        );
        for (i, (label, _)) in self.items.iter().enumerate() {
            let Some(r) = self.tab_rects.get(i).copied().flatten() else {
                continue;
            };
            let sel = i == self.selected;
            let hov = self.hover == Some(i);
            let bg = if sel {
                theme.control_hover
            } else if hov {
                theme.control
            } else {
                theme.bg_elevated
            };
            painter.fill_rounded_rect(r, theme.radius.value, bg);
            if sel {
                painter.fill_rect(
                    Rect::from_xywh(
                        r.left() + 6.0,
                        r.bottom() - 2.0,
                        (r.width() - 12.0).max(0.0),
                        2.0,
                    ),
                    theme.accent,
                );
            }
            painter.text(
                Point::new(r.left() + 8.0, r.top() + 6.0),
                TextRun::new(label, 0.95),
                if sel {
                    theme.foreground
                } else {
                    theme.fg_muted
                },
            );
            if let Some(c) = self.close_rects.get(i).copied().flatten() {
                if self.hover_close == Some(i) {
                    painter.fill_rounded_rect(c, theme.radius.value, theme.control_active);
                }
                painter.text(
                    Point::new(c.left() + 2.0, c.top() - 1.0),
                    TextRun::new("*", 0.95),
                    if sel || self.hover_close == Some(i) {
                        theme.foreground
                    } else {
                        theme.fg_muted
                    },
                );
            }
        }
        if self.overflow {
            let b = self.overflow_btn;
            let bg = if self.overflow_open {
                theme.control_active
            } else {
                theme.control
            };
            painter.fill_rounded_rect(b, theme.radius.value, bg);
            painter.stroke_rect(b, theme.border, theme.border_width);
            painter.text(
                Point::new(b.left() + 8.0, b.top() + 5.0),
                TextRun::new("...", 0.95),
                theme.foreground,
            );
        }
        painter.fill_rect(self.body, theme.background);
        if let Some((_, child)) = self.items.get(self.selected) {
            child.paint(cx, painter);
        }
        if self.overflow && self.overflow_open {
            painter.fill_rounded_rect(self.popup, theme.radius.value, theme.bg_elevated);
            painter.stroke_rect(self.popup, theme.border, theme.border_width);
            for (row, &i) in self.hidden.iter().enumerate() {
                let r = Rect::from_xywh(
                    self.popup.left(),
                    self.popup.top() + row as f32 * POPUP_ROW_H,
                    self.popup.width(),
                    POPUP_ROW_H,
                );
                if self.hover_popup == Some(row) {
                    painter.fill_rect(r, theme.control_hover);
                }
                painter.text(
                    Point::new(r.left() + 8.0, r.top() + 5.0),
                    TextRun::new(&self.items[i].0, 0.9),
                    theme.foreground,
                );
            }
        }
    }

    fn event(&mut self, cx: &mut EventCx<'_>, event: &Event) -> EventResult {
        match event {
            Event::PointerMove { pos, .. } => {
                let hover = self.tab_at(*pos);
                let hover_close = self.close_at(*pos);
                let hover_popup = if self.overflow_open {
                    self.popup_row_at(*pos)
                } else {
                    None
                };
                if hover != self.hover
                    || hover_close != self.hover_close
                    || hover_popup != self.hover_popup
                {
                    cx.request_redraw();
                }
                self.hover = hover;
                self.hover_close = hover_close;
                self.hover_popup = hover_popup;
                if hover.is_some()
                    || hover_popup.is_some()
                    || (self.overflow && self.overflow_btn.contains(*pos))
                {
                    cx.cursor = Cursor::Pointer;
                }
            }
            Event::PointerDown {
                pos,
                button: MouseButton::Left,
                ..
            } if self.overflow
                && (self.overflow_btn.contains(*pos)
                    || (self.overflow_open && self.popup.contains(*pos))) =>
            {
                return EventResult::Handled;
            }
            Event::PointerUp {
                pos,
                button: MouseButton::Left,
                ..
            } => {
                if self.overflow {
                    if self.overflow_open {
                        if let Some(row) = self.popup_row_at(*pos) {
                            let target = self.hidden[row];
                            self.overflow_open = false;
                            self.select_tab(target, cx);
                            return EventResult::Handled;
                        }
                        let on_popup = self.popup.contains(*pos);
                        let on_btn = self.overflow_btn.contains(*pos);
                        self.overflow_open = false;
                        cx.request_redraw();
                        if on_popup || on_btn {
                            return EventResult::Handled;
                        }
                    } else if self.overflow_btn.contains(*pos) {
                        self.overflow_open = true;
                        self.hover_popup = None;
                        cx.request_redraw();
                        return EventResult::Handled;
                    }
                }
                if let Some(i) = self.close_at(*pos) {
                    self.request_close(i, cx);
                    return EventResult::Handled;
                }
                if let Some(i) = self.tab_at(*pos) {
                    self.select_tab(i, cx);
                    return EventResult::Handled;
                }
            }
            Event::PointerUp {
                pos,
                button: MouseButton::Middle,
                ..
            } if self.closable => {
                if let Some(i) = self.tab_at(*pos) {
                    self.request_close(i, cx);
                    return EventResult::Handled;
                }
            }
            Event::KeyDown {
                key: KeyCode::Escape,
                ..
            } if self.overflow_open => {
                self.overflow_open = false;
                cx.request_redraw();
                return EventResult::Handled;
            }
            _ => {}
        }
        if let Some((_, child)) = self.items.get_mut(self.selected) {
            return child.event(cx, event);
        }
        EventResult::Ignored
    }

    fn bounds(&self) -> Rect {
        self.bounds
    }

    fn child_widgets(&self) -> Vec<&dyn Widget> {
        self.items
            .get(self.selected)
            .map(|(_, w)| vec![w.as_ref()])
            .unwrap_or_default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::event::Modifiers;
    use crate::widget::Empty;
    use sylumo_core::style::Theme;

    fn tabs(n: usize, closable: bool) -> Tabs {
        let mut t = Tabs::new().closable(closable);
        for i in 0..n {
            t.add_tab(format!("Tab number {i}"), Empty::new());
        }
        t
    }

    fn layout(t: &mut Tabs, w: f32) {
        let theme = Theme::util_light();
        let mut lcx = LayoutCx {
            origin: Point::ZERO,
            theme: &theme,
            scale: 1.0,
            safe_insets: sylumo_core::geometry::Insets::ZERO,
            ime_insets: sylumo_core::geometry::Insets::ZERO,
        };
        t.layout(&mut lcx, Constraints::tight(Size::new(w, 200.0)));
    }

    fn dispatch(t: &mut Tabs, ev: Event) {
        let mut f = Vec::new();
        let mut cx = EventCx::new(&mut f);
        t.event(&mut cx, &ev);
    }

    fn up(t: &mut Tabs, pos: Point) {
        dispatch(
            t,
            Event::PointerUp {
                pos,
                button: MouseButton::Left,
                modifiers: Modifiers::default(),
            },
        );
    }

    #[test]
    fn fit_tabs_reports_no_overflow_when_roomy() {
        assert_eq!(fit_tabs(&[50.0, 50.0], 200.0, 4.0, 0, 0), (0, 2, false));
        assert_eq!(fit_tabs(&[], 10.0, 4.0, 0, 0), (0, 0, false));
    }

    #[test]
    fn fit_tabs_keeps_selected_visible() {
        let w = [60.0; 10];
        let (f, e, o) = fit_tabs(&w, 260.0, 4.0, 0, 0);
        assert!(o && f == 0 && e >= 2);
        let (f, e, o) = fit_tabs(&w, 260.0, 4.0, 9, 0);
        assert!(o && f <= 9 && 9 < e);
        let (f2, _, _) = fit_tabs(&w, 260.0, 4.0, 1, f);
        assert_eq!(f2, 1);
    }

    #[test]
    fn narrow_header_overflows_and_wide_does_not() {
        let mut t = tabs(8, false);
        layout(&mut t, 600.0);
        assert!(!t.has_overflow() || !t.hidden_tabs().is_empty());
        layout(&mut t, 5000.0);
        let mut t = tabs(2, false);
        layout(&mut t, 400.0);
        assert!(!t.has_overflow());
        assert!(t.hidden_tabs().is_empty());
        let mut t = tabs(8, false);
        layout(&mut t, 300.0);
        assert!(t.has_overflow());
        assert!(!t.hidden_tabs().is_empty());
        assert!(t.hidden_tabs().iter().all(|&i| t.tab_rects[i].is_none()));
    }

    #[test]
    fn overflow_menu_selects_hidden_tab() {
        let mut t = tabs(8, false);
        layout(&mut t, 300.0);
        let last = 7;
        assert!(t.hidden_tabs().contains(&last));
        let b = t.overflow_btn.center();
        up(&mut t, b);
        assert!(t.is_overflow_open());
        let row = t.hidden_tabs().iter().position(|&i| i == last).unwrap();
        let p = Point::new(
            t.popup.left() + 5.0,
            t.popup.top() + row as f32 * POPUP_ROW_H + 5.0,
        );
        up(&mut t, p);
        assert!(!t.is_overflow_open());
        assert_eq!(t.selected_index(), last);
        layout(&mut t, 300.0);
        assert!(
            !t.hidden_tabs().contains(&last),
            "selected tab scrolled into view"
        );
    }

    #[test]
    fn escape_closes_overflow_menu() {
        let mut t = tabs(8, false);
        layout(&mut t, 300.0);
        let b = t.overflow_btn.center();
        up(&mut t, b);
        assert!(t.is_overflow_open());
        dispatch(
            &mut t,
            Event::KeyDown {
                key: KeyCode::Escape,
                modifiers: Modifiers::default(),
                repeat: false,
            },
        );
        assert!(!t.is_overflow_open());
    }

    #[test]
    fn close_button_removes_tab_and_fixes_selection() {
        let mut t = tabs(3, true).selected(2);
        layout(&mut t, 500.0);
        let c = t.close_rects[0].unwrap().center();
        up(&mut t, c);
        assert_eq!(t.tab_count(), 2);
        assert_eq!(t.tab_label(0), Some("Tab number 1"));
        assert_eq!(
            t.selected_index(),
            1,
            "selection keeps pointing at the same tab"
        );
        layout(&mut t, 500.0);
        let c = t.close_rects[1].unwrap().center();
        up(&mut t, c);
        assert_eq!(t.tab_count(), 1);
        assert_eq!(t.selected_index(), 0);
    }

    #[test]
    fn on_close_can_veto() {
        let mut t = tabs(2, true).on_close(|i, _| i != 0);
        layout(&mut t, 500.0);
        let c = t.close_rects[0].unwrap().center();
        up(&mut t, c);
        assert_eq!(t.tab_count(), 2);
        let c = t.close_rects[1].unwrap().center();
        up(&mut t, c);
        assert_eq!(t.tab_count(), 1);
    }

    #[test]
    fn not_closable_has_no_close_rects_and_middle_click_ignored() {
        let mut t = tabs(2, false);
        layout(&mut t, 500.0);
        assert!(t.close_rects.iter().all(|r| r.is_none()));
        let p = t.tab_rects[0].unwrap().center();
        dispatch(
            &mut t,
            Event::PointerUp {
                pos: p,
                button: MouseButton::Middle,
                modifiers: Modifiers::default(),
            },
        );
        assert_eq!(t.tab_count(), 2);
    }

    #[test]
    fn middle_click_closes_when_closable() {
        let mut t = tabs(2, true);
        layout(&mut t, 500.0);
        let p = t.tab_rects[1].unwrap().center();
        dispatch(
            &mut t,
            Event::PointerUp {
                pos: p,
                button: MouseButton::Middle,
                modifiers: Modifiers::default(),
            },
        );
        assert_eq!(t.tab_count(), 1);
    }
}
