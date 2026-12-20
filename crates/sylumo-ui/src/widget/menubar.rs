//! Menu bar with accelerators and cascading submenus.
//!
//! Keyboard (while a menu is open): Left/Right switch top-level menus (Right on a submenu row enters the submenu, Left leaves),
//! Up/Down/Home/End move through the panel (skipping disabled rows, wrapping),
//! Enter / Space activate, and Escape closes.
//! F10 opens the first menu.

use crate::event::{Event, EventCx, EventResult, KeyCode, MouseButton};
use crate::paint::{PaintCx, Painter};
use crate::widget::Widget;
use crate::widget::basics::next_id;
use crate::widget::semantics::{Role, Semantics};
use sylumo_core::geometry::{Point, Rect, Size};
use sylumo_core::style::Cursor;
use sylumo_core::util::WidgetId;
use sylumo_draw::layout::{Constraints, LayoutCx};
use sylumo_draw::text::{Font, TextRun};

/// One menu item, either a leaf or a submenu.
#[derive(Clone)]
pub struct MenuBarItem {
    pub label: String,
    /// Accelerator hint shown on the right (for example `"Ctrl+S"`).
    pub accelerator: String,
    pub checked: bool,
    pub disabled: bool,
    pub children: Vec<MenuBarItem>,
    pub action_id: u32,
}

impl MenuBarItem {
    pub fn new(label: impl Into<String>) -> Self {
        Self {
            label: label.into(),
            accelerator: String::new(),
            checked: false,
            disabled: false,
            children: Vec::new(),
            action_id: 0,
        }
    }

    pub fn accel(mut self, text: impl Into<String>) -> Self {
        self.accelerator = text.into();
        self
    }

    pub fn action(mut self, id: u32) -> Self {
        self.action_id = id;
        self
    }

    pub fn checked(mut self, on: bool) -> Self {
        self.checked = on;
        self
    }

    pub fn submenu(mut self, children: Vec<MenuBarItem>) -> Self {
        self.children = children;
        self
    }
}

pub struct MenuBar {
    id: WidgetId,
    menus: Vec<(String, Vec<MenuBarItem>)>,
    open: Option<usize>,
    hover_top: Option<usize>,
    hover_item: Option<usize>,
    bounds: Rect,
    top_rects: Vec<Rect>,
    panel: Rect,
    item_rects: Vec<Rect>,
    /// Index of the open menu item whose submenu is expanded.
    sub_open: Option<usize>,
    hover_sub: Option<usize>,
    /// Keyboard focus is inside the open submenu.
    in_sub: bool,
    sub_panel: Rect,
    sub_rects: Vec<Rect>,
    on_action: Option<Box<dyn FnMut(u32, &mut EventCx<'_>)>>,
}

impl MenuBar {
    pub fn new() -> Self {
        Self {
            id: next_id(),
            menus: Vec::new(),
            open: None,
            hover_top: None,
            hover_item: None,
            bounds: Rect::ZERO,
            top_rects: Vec::new(),
            panel: Rect::ZERO,
            item_rects: Vec::new(),
            sub_open: None,
            hover_sub: None,
            in_sub: false,
            sub_panel: Rect::ZERO,
            sub_rects: Vec::new(),
            on_action: None,
        }
    }

    pub fn menu(mut self, title: impl Into<String>, items: Vec<MenuBarItem>) -> Self {
        self.menus.push((title.into(), items));
        self
    }

    pub fn on_action(mut self, f: impl FnMut(u32, &mut EventCx<'_>) + 'static) -> Self {
        self.on_action = Some(Box::new(f));
        self
    }

    fn close(&mut self) {
        self.open = None;
        self.hover_item = None;
        self.sub_open = None;
        self.hover_sub = None;
        self.in_sub = false;
    }

    pub fn open_menu(&self) -> Option<usize> {
        self.open
    }

    /// Row highlighted by keyboard or hover in the open panel.
    pub fn highlighted_item(&self) -> Option<usize> {
        self.hover_item
    }

    pub fn highlighted_sub_item(&self) -> Option<usize> {
        self.hover_sub
    }

    /// Open top-level menu `index` and highlight its first enabled row.
    pub fn open_menu_at(&mut self, index: usize) {
        if index >= self.menus.len() {
            return;
        }
        self.open = Some(index);
        self.sub_open = None;
        self.hover_sub = None;
        self.in_sub = false;
        self.hover_item = first_enabled(&self.menus[index].1);
    }

    fn item_has_submenu(&self, index: Option<usize>) -> bool {
        index
            .and_then(|i| self.open_items().and_then(|it| it.get(i)))
            .is_some_and(|it| !it.children.is_empty() && !it.disabled)
    }

    fn enter_submenu(&mut self) {
        if !self.item_has_submenu(self.hover_item) {
            return;
        }
        self.sub_open = self.hover_item;
        self.in_sub = true;
        self.hover_sub = self.sub_items().and_then(first_enabled);
    }

    fn activate_highlighted(&mut self, cx: &mut EventCx<'_>) {
        if self.in_sub && self.sub_open.is_some() {
            let hit = self
                .hover_sub
                .and_then(|i| self.sub_items().and_then(|c| c.get(i)))
                .map(|it| (it.disabled, it.action_id));
            if let Some((false, aid)) = hit {
                self.fire(aid, cx);
                self.close();
            }
            return;
        }
        let hit = self
            .hover_item
            .and_then(|i| self.open_items().and_then(|it| it.get(i)))
            .map(|it| (it.disabled, it.action_id, !it.children.is_empty()));
        match hit {
            Some((false, _, true)) => self.enter_submenu(),
            Some((false, aid, false)) => {
                self.fire(aid, cx);
                self.close();
            }
            _ => {}
        }
    }

    fn handle_nav_key(&mut self, cx: &mut EventCx<'_>, key: KeyCode) -> EventResult {
        let Some(open) = self.open else {
            return EventResult::Ignored;
        };
        let n_menus = self.menus.len();
        let in_sub = self.in_sub && self.sub_open.is_some();
        match key {
            KeyCode::Right => {
                if in_sub {
                } else if self.item_has_submenu(self.hover_item) {
                    self.enter_submenu();
                } else if n_menus > 0 {
                    self.open_menu_at((open + 1) % n_menus);
                }
            }
            KeyCode::Left => {
                if in_sub {
                    self.sub_open = None;
                    self.hover_sub = None;
                    self.in_sub = false;
                } else if n_menus > 0 {
                    self.open_menu_at((open + n_menus - 1) % n_menus);
                }
            }
            KeyCode::Down | KeyCode::Up | KeyCode::Home | KeyCode::End => {
                let (items, cur): (&[MenuBarItem], Option<usize>) = if in_sub {
                    (self.sub_items().unwrap_or(&[]), self.hover_sub)
                } else {
                    (self.open_items().unwrap_or(&[]), self.hover_item)
                };
                let next = match key {
                    KeyCode::Down => step_enabled(items, cur, 1),
                    KeyCode::Up => step_enabled(items, cur, -1),
                    KeyCode::Home => first_enabled(items),
                    _ => last_enabled(items),
                };
                if in_sub {
                    self.hover_sub = next;
                } else {
                    self.hover_item = next;
                    // Keyboard highlight movement collapses a hover-opened submenu.
                    self.sub_open = None;
                    self.hover_sub = None;
                }
            }
            KeyCode::Enter | KeyCode::Space => self.activate_highlighted(cx),
            _ => return EventResult::Ignored,
        }
        cx.request_redraw();
        EventResult::Handled
    }

    fn open_items(&self) -> Option<&[MenuBarItem]> {
        self.open
            .and_then(|oi| self.menus.get(oi))
            .map(|(_, items)| items.as_slice())
    }

    fn sub_items(&self) -> Option<&[MenuBarItem]> {
        let si = self.sub_open?;
        let item = self.open_items()?.get(si)?;
        if item.children.is_empty() {
            None
        } else {
            Some(item.children.as_slice())
        }
    }

    fn fire(&mut self, action_id: u32, cx: &mut EventCx<'_>) {
        if let Some(cb) = self.on_action.as_mut() {
            cb(action_id, cx);
        }
    }
}

fn first_enabled(items: &[MenuBarItem]) -> Option<usize> {
    items.iter().position(|i| !i.disabled)
}

fn last_enabled(items: &[MenuBarItem]) -> Option<usize> {
    items.iter().rposition(|i| !i.disabled)
}

/// Next enabled row after (`dir = 1`) or before (`dir = -1`) `cur`, wrapping.
/// With no current row, Down picks the first enabled row and Up picks the last.
fn step_enabled(items: &[MenuBarItem], cur: Option<usize>, dir: i32) -> Option<usize> {
    let n = items.len() as i32;
    if n == 0 {
        return None;
    }
    let start = match cur {
        Some(c) => c as i32,
        None if dir > 0 => -1,
        None => n,
    };
    (1..=n)
        .map(|k| (start + dir * k).rem_euclid(n) as usize)
        .find(|&i| !items[i].disabled)
}

/// Depth-first search for an enabled leaf whose accelerator ends with `ch`.
fn find_accel(items: &[MenuBarItem], ch: char) -> Option<u32> {
    for item in items {
        if item.disabled {
            continue;
        }
        if !item.children.is_empty() {
            if let Some(a) = find_accel(&item.children, ch) {
                return Some(a);
            }
            continue;
        }
        let acc = item.accelerator.to_ascii_lowercase();
        if acc.contains('+') && acc.ends_with(ch.to_ascii_lowercase()) {
            return Some(item.action_id);
        }
    }
    None
}

fn paint_panel(
    painter: &mut Painter,
    theme: &sylumo_core::style::Theme,
    panel: Rect,
    items: &[MenuBarItem],
    rects: &[Rect],
    hover: Option<usize>,
    expanded: Option<usize>,
) {
    painter.fill_rounded_rect(panel, theme.radius.value, theme.bg_elevated);
    painter.stroke_rect(panel, theme.border, theme.border_width);
    let font = Font::new();
    for (i, item) in items.iter().enumerate() {
        let r = rects.get(i).copied().unwrap_or(Rect::ZERO);
        if (hover == Some(i) || expanded == Some(i)) && !item.disabled {
            painter.fill_rect(r, theme.control_hover);
        }
        let fg = if item.disabled {
            theme.fg_muted
        } else {
            theme.foreground
        };
        let mut label = String::new();
        if item.checked {
            label.push_str("✓ ");
        }
        label.push_str(&item.label);
        painter.text(
            Point::new(r.left() + 10.0, r.top() + 6.0),
            TextRun::new(&label, 0.95),
            fg,
        );
        if !item.children.is_empty() {
            painter.text(
                Point::new(
                    r.right() - 8.0 - font.measure_line("▸", 0.85).width,
                    r.top() + 6.0,
                ),
                TextRun::new("▸", 0.85),
                theme.fg_muted,
            );
        } else if !item.accelerator.is_empty() {
            painter.text(
                Point::new(
                    r.right() - 8.0 - font.measure_line(&item.accelerator, 0.85).width,
                    r.top() + 6.0,
                ),
                TextRun::new(&item.accelerator, 0.85),
                theme.fg_muted,
            );
        }
    }
}

impl Default for MenuBar {
    fn default() -> Self {
        Self::new()
    }
}

impl Widget for MenuBar {
    fn id(&self) -> WidgetId {
        self.id
    }

    fn layout(&mut self, cx: &mut LayoutCx<'_>, constraints: Constraints) -> Size {
        let w = if constraints.max_width.is_finite() {
            constraints.max_width
        } else {
            400.0
        };
        let h = 32.0;
        let size = constraints.constrain(Size::new(w, h));
        self.bounds = Rect::new(cx.origin, size);
        let font = Font::new();
        self.top_rects.clear();
        let mut x = cx.origin.x + 4.0;
        for (title, _) in &self.menus {
            let tw = font.measure_line(title, 0.95).width + 16.0;
            self.top_rects.push(Rect::from_xywh(x, cx.origin.y, tw, h));
            x += tw;
        }
        self.item_rects.clear();
        self.sub_rects.clear();
        self.sub_panel = Rect::ZERO;
        self.panel = Rect::ZERO;
        if let Some(oi) = self.open {
            if let Some((_, items)) = self.menus.get(oi) {
                let tr = self.top_rects.get(oi).copied().unwrap_or(Rect::ZERO);
                let panel_w = 200.0;
                let panel_h = items.len() as f32 * 26.0 + 4.0;
                self.panel = Rect::from_xywh(tr.left(), tr.bottom(), panel_w, panel_h);
                let mut y = self.panel.top() + 2.0;
                for _ in items {
                    self.item_rects
                        .push(Rect::from_xywh(self.panel.left(), y, panel_w, 26.0));
                    y += 26.0;
                }
            }
            if let (Some(si), Some(parent)) = (
                self.sub_open,
                self.sub_open.and_then(|i| self.item_rects.get(i).copied()),
            ) && let Some(children) = self.sub_items()
            {
                let n = children.len();
                let sub_w = 200.0;
                let sub_h = n as f32 * 26.0 + 4.0;
                let _ = si;
                self.sub_panel =
                    Rect::from_xywh(self.panel.right() - 2.0, parent.top() - 2.0, sub_w, sub_h);
                let mut y = self.sub_panel.top() + 2.0;
                for _ in 0..n {
                    self.sub_rects
                        .push(Rect::from_xywh(self.sub_panel.left(), y, sub_w, 26.0));
                    y += 26.0;
                }
            }
        }
        size
    }

    fn paint(&self, cx: &PaintCx<'_>, painter: &mut Painter) {
        let theme = cx.theme;
        painter.fill_rect(self.bounds, theme.bg_elevated);
        painter.line(
            Point::new(self.bounds.left(), self.bounds.bottom()),
            Point::new(self.bounds.right(), self.bounds.bottom()),
            theme.border,
        );
        for (i, (title, _)) in self.menus.iter().enumerate() {
            let r = self.top_rects.get(i).copied().unwrap_or(Rect::ZERO);
            if self.open == Some(i) || self.hover_top == Some(i) {
                let pill = Rect::from_xywh(
                    r.left() + 2.0,
                    r.top() + 4.0,
                    r.width() - 4.0,
                    r.height() - 8.0,
                );
                painter.fill_rounded_rect(pill, theme.radius.value, theme.control_hover);
            }
            painter.text(
                Point::new(r.left() + 8.0, r.top() + 8.0),
                TextRun::new(title, 0.95),
                theme.foreground,
            );
        }
        if self.open.is_some() && self.panel.width() > 0.0 {
            if let Some(items) = self.open_items() {
                paint_panel(
                    painter,
                    theme,
                    self.panel,
                    items,
                    &self.item_rects,
                    self.hover_item,
                    self.sub_open,
                );
            }
            if self.sub_panel.width() > 0.0
                && let Some(children) = self.sub_items()
            {
                paint_panel(
                    painter,
                    theme,
                    self.sub_panel,
                    children,
                    &self.sub_rects,
                    self.hover_sub,
                    None,
                );
            }
        }
    }

    fn event(&mut self, cx: &mut EventCx<'_>, event: &Event) -> EventResult {
        match event {
            Event::PointerMove { pos, .. } => {
                self.hover_top = self.top_rects.iter().position(|r| r.contains(*pos));
                if self.open.is_some() {
                    self.hover_sub = self.sub_rects.iter().position(|r| r.contains(*pos));
                    self.hover_item = self.item_rects.iter().position(|r| r.contains(*pos));
                    // Hovering a parent row opens its submenu; hovering a plain row closes it. The submenu keeps itself open.
                    if let Some(i) = self.hover_item {
                        let has_children = self
                            .open_items()
                            .and_then(|it| it.get(i))
                            .map(|it| !it.children.is_empty() && !it.disabled)
                            .unwrap_or(false);
                        let want = if has_children { Some(i) } else { None };
                        if self.sub_open != want {
                            self.sub_open = want;
                        }
                    }
                    if self.hover_top.is_some()
                        || self.panel.contains(*pos)
                        || self.sub_panel.contains(*pos)
                    {
                        cx.cursor = Cursor::Pointer;
                        cx.request_redraw();
                        return EventResult::Handled;
                    }
                } else if self.hover_top.is_some() {
                    cx.cursor = Cursor::Pointer;
                    cx.request_redraw();
                    return EventResult::Handled;
                }
                EventResult::Ignored
            }
            Event::PointerDown {
                pos,
                button: MouseButton::Left,
                ..
            } => {
                if let Some(i) = self.top_rects.iter().position(|r| r.contains(*pos)) {
                    self.open = if self.open == Some(i) { None } else { Some(i) };
                    self.sub_open = None;
                    self.in_sub = false;
                    self.hover_item = None;
                    cx.request_redraw();
                    return EventResult::Handled;
                }
                if self.open.is_some() {
                    // Test submenu rows first; they overlap the parent panel edge.
                    if let Some(si) = self.sub_rects.iter().position(|r| r.contains(*pos)) {
                        let hit = self
                            .sub_items()
                            .and_then(|c| c.get(si))
                            .map(|it| (it.disabled, it.action_id, !it.children.is_empty()));
                        if let Some((disabled, aid, _)) = hit {
                            if disabled {
                                return EventResult::Handled;
                            }
                            self.fire(aid, cx);
                        }
                        self.close();
                        cx.request_redraw();
                        return EventResult::Handled;
                    }
                    if let Some(ii) = self.item_rects.iter().position(|r| r.contains(*pos)) {
                        let hit = self
                            .open_items()
                            .and_then(|it| it.get(ii))
                            .map(|it| (it.disabled, it.action_id, !it.children.is_empty()));
                        if let Some((disabled, aid, has_children)) = hit {
                            if disabled {
                                return EventResult::Handled;
                            }
                            if has_children {
                                self.sub_open = if self.sub_open == Some(ii) {
                                    None
                                } else {
                                    Some(ii)
                                };
                                cx.request_redraw();
                                return EventResult::Handled;
                            }
                            self.fire(aid, cx);
                        }
                        self.close();
                        cx.request_redraw();
                        return EventResult::Handled;
                    }
                    self.close();
                    cx.request_redraw();
                }
                EventResult::Ignored
            }
            Event::KeyDown {
                key: KeyCode::Escape,
                ..
            } if self.open.is_some() => {
                if self.sub_open.is_some() {
                    self.sub_open = None; // First Escape closes only the submenu.
                    self.hover_sub = None;
                    self.in_sub = false;
                } else {
                    self.close();
                }
                cx.request_redraw();
                EventResult::Handled
            }
            Event::KeyDown {
                key:
                    key @ (KeyCode::Left
                    | KeyCode::Right
                    | KeyCode::Up
                    | KeyCode::Down
                    | KeyCode::Home
                    | KeyCode::End
                    | KeyCode::Enter
                    | KeyCode::Space),
                modifiers,
                ..
            } if self.open.is_some() && !modifiers.ctrl && !modifiers.alt => {
                self.handle_nav_key(cx, *key)
            }
            Event::KeyDown {
                key: KeyCode::F(10),
                ..
            } if self.open.is_none() && !self.menus.is_empty() => {
                self.open_menu_at(0);
                cx.request_redraw();
                EventResult::Handled
            }
            Event::KeyDown {
                key: KeyCode::Char(ch),
                modifiers,
                ..
            } if modifiers.ctrl => {
                let found = self
                    .menus
                    .iter()
                    .find_map(|(_, items)| find_accel(items, *ch));
                if let Some(aid) = found {
                    self.fire(aid, cx);
                    return EventResult::Handled;
                }
                EventResult::Ignored
            }
            _ => EventResult::Ignored,
        }
    }

    fn bounds(&self) -> Rect {
        if self.open.is_some() {
            let b = self.bounds.union(self.panel);
            if self.sub_panel.width() > 0.0 {
                b.union(self.sub_panel)
            } else {
                b
            }
        } else {
            self.bounds
        }
    }

    fn semantics(&self) -> Option<Semantics> {
        Some(Semantics::new(Role::Menu, "menubar"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::event::Modifiers;
    use std::cell::RefCell;
    use std::rc::Rc;
    use sylumo_core::util::WidgetId;

    fn bar(log: Rc<RefCell<Vec<u32>>>) -> MenuBar {
        MenuBar::new()
            .menu(
                "File",
                vec![
                    MenuBarItem::new("Save").accel("Ctrl+S").action(1),
                    MenuBarItem::new("Recent").submenu(vec![
                        MenuBarItem::new("a.txt").action(10),
                        MenuBarItem::new("b.txt")
                            .accel("Ctrl+B")
                            .action(11)
                            .checked(true),
                    ]),
                    MenuBarItem::new("Quit").action(2),
                ],
            )
            .on_action(move |id, _| log.borrow_mut().push(id))
            .laid_out()
    }

    trait LaidOut: Sized {
        fn laid_out(self) -> Self;
    }
    impl LaidOut for MenuBar {
        fn laid_out(mut self) -> Self {
            let theme = sylumo_core::style::Theme::util_light();
            let mut lcx = LayoutCx {
                origin: Point::ZERO,
                theme: &theme,
                scale: 1.0,
                safe_insets: sylumo_core::geometry::Insets::ZERO,
                ime_insets: sylumo_core::geometry::Insets::ZERO,
            };
            self.layout(&mut lcx, Constraints::loose(Size::new(600.0, 100.0)));
            self
        }
    }

    fn drive(bar: &mut MenuBar, ev: Event) -> EventResult {
        let theme = sylumo_core::style::Theme::util_light();
        let mut lcx = LayoutCx {
            origin: Point::ZERO,
            theme: &theme,
            scale: 1.0,
            safe_insets: sylumo_core::geometry::Insets::ZERO,
            ime_insets: sylumo_core::geometry::Insets::ZERO,
        };
        bar.layout(&mut lcx, Constraints::loose(Size::new(600.0, 100.0)));
        let mut f: Vec<WidgetId> = Vec::new();
        let mut ecx = EventCx::new(&mut f);
        let r = bar.event(&mut ecx, &ev);
        bar.layout(&mut lcx, Constraints::loose(Size::new(600.0, 100.0)));
        r
    }

    fn c(r: Rect) -> Point {
        Point::new(r.left() + r.width() / 2.0, r.top() + r.height() / 2.0)
    }

    fn down(p: Point) -> Event {
        Event::PointerDown {
            pos: p,
            button: MouseButton::Left,
            modifiers: Modifiers::default(),
        }
    }

    fn mv(p: Point) -> Event {
        Event::PointerMove {
            pos: p,
            modifiers: Modifiers::default(),
        }
    }

    #[test]
    fn submenu_expands_on_hover_and_fires_child_action() {
        let log = Rc::new(RefCell::new(Vec::new()));
        let mut b = bar(log.clone());
        let t = c(b.top_rects[0]);
        drive(&mut b, down(t));
        assert!(b.open == Some(0));
        let recent = c(b.item_rects[1]);
        drive(&mut b, mv(recent));
        assert_eq!(b.sub_open, Some(1));
        assert_eq!(b.sub_rects.len(), 2);
        let child = c(b.sub_rects[0]);
        drive(&mut b, mv(child));
        assert_eq!(b.hover_sub, Some(0));
        assert_eq!(
            b.sub_open,
            Some(1),
            "pointer inside the submenu keeps it open"
        );
        drive(&mut b, down(child));
        assert_eq!(*log.borrow(), vec![10]);
        assert!(b.open.is_none() && b.sub_open.is_none());
    }

    #[test]
    fn escape_closes_submenu_then_menu_and_accelerators_reach_children() {
        let log = Rc::new(RefCell::new(Vec::new()));
        let mut b = bar(log.clone());
        let t = c(b.top_rects[0]);
        drive(&mut b, down(t));
        let recent = c(b.item_rects[1]);
        drive(&mut b, down(recent));
        assert_eq!(b.sub_open, Some(1));
        let esc = Event::KeyDown {
            key: KeyCode::Escape,
            modifiers: Modifiers::default(),
            repeat: false,
        };
        drive(&mut b, esc.clone());
        assert!(b.sub_open.is_none() && b.open.is_some());
        drive(&mut b, esc);
        assert!(b.open.is_none());
        let ctrl = Modifiers {
            ctrl: true,
            ..Modifiers::default()
        };
        let r = drive(
            &mut b,
            Event::KeyDown {
                key: KeyCode::Char('b'),
                modifiers: ctrl,
                repeat: false,
            },
        );
        assert_eq!(r, EventResult::Handled);
        let r = drive(
            &mut b,
            Event::KeyDown {
                key: KeyCode::Char('s'),
                modifiers: ctrl,
                repeat: false,
            },
        );
        assert_eq!(r, EventResult::Handled);
        assert_eq!(*log.borrow(), vec![11, 1]);
    }

    fn key(k: KeyCode) -> Event {
        Event::KeyDown {
            key: k,
            modifiers: Modifiers::default(),
            repeat: false,
        }
    }

    fn two_menus(log: Rc<RefCell<Vec<u32>>>) -> MenuBar {
        let mut off = MenuBarItem::new("Off");
        off.disabled = true;
        MenuBar::new()
            .menu(
                "File",
                vec![
                    MenuBarItem::new("Save").action(1),
                    off,
                    MenuBarItem::new("Recent").submenu(vec![
                        MenuBarItem::new("a.txt").action(10),
                        MenuBarItem::new("b.txt").action(11),
                    ]),
                    MenuBarItem::new("Quit").action(2),
                ],
            )
            .menu(
                "Edit",
                vec![
                    MenuBarItem::new("Undo").action(20),
                    MenuBarItem::new("Redo").action(21),
                ],
            )
            .menu("Help", vec![MenuBarItem::new("About").action(30)])
            .on_action(move |id, _| log.borrow_mut().push(id))
            .laid_out()
    }

    #[test]
    fn left_right_switch_top_menus_with_wrap() {
        let log = Rc::new(RefCell::new(Vec::new()));
        let mut b = two_menus(log);
        let t = c(b.top_rects[0]);
        drive(&mut b, down(t));
        assert_eq!(b.open_menu(), Some(0));
        drive(&mut b, key(KeyCode::Right));
        assert_eq!(b.open_menu(), Some(1));
        assert_eq!(
            b.highlighted_item(),
            Some(0),
            "first row highlighted on switch"
        );
        drive(&mut b, key(KeyCode::Right));
        drive(&mut b, key(KeyCode::Right));
        assert_eq!(b.open_menu(), Some(0), "wraps to the first menu");
        drive(&mut b, key(KeyCode::Left));
        assert_eq!(b.open_menu(), Some(2), "wraps to the last menu");
    }

    #[test]
    fn up_down_skip_disabled_and_wrap() {
        let log = Rc::new(RefCell::new(Vec::new()));
        let mut b = two_menus(log);
        let t = c(b.top_rects[0]);
        drive(&mut b, down(t));
        assert_eq!(b.highlighted_item(), None);
        drive(&mut b, key(KeyCode::Down));
        assert_eq!(b.highlighted_item(), Some(0));
        drive(&mut b, key(KeyCode::Down));
        assert_eq!(b.highlighted_item(), Some(2), "skips the disabled row");
        drive(&mut b, key(KeyCode::Down));
        drive(&mut b, key(KeyCode::Down));
        assert_eq!(b.highlighted_item(), Some(0), "wraps");
        drive(&mut b, key(KeyCode::Up));
        assert_eq!(b.highlighted_item(), Some(3), "wraps upward");
        drive(&mut b, key(KeyCode::Home));
        assert_eq!(b.highlighted_item(), Some(0));
        drive(&mut b, key(KeyCode::End));
        assert_eq!(b.highlighted_item(), Some(3));
    }

    #[test]
    fn enter_activates_item_and_closes() {
        let log = Rc::new(RefCell::new(Vec::new()));
        let mut b = two_menus(log.clone());
        let t = c(b.top_rects[0]);
        drive(&mut b, down(t));
        drive(&mut b, key(KeyCode::Down));
        let r = drive(&mut b, key(KeyCode::Enter));
        assert_eq!(r, EventResult::Handled);
        assert_eq!(*log.borrow(), vec![1]);
        assert_eq!(b.open_menu(), None);
    }

    #[test]
    fn right_enters_submenu_left_leaves_enter_fires_child() {
        let log = Rc::new(RefCell::new(Vec::new()));
        let mut b = two_menus(log.clone());
        let t = c(b.top_rects[0]);
        drive(&mut b, down(t));
        drive(&mut b, key(KeyCode::Down));
        drive(&mut b, key(KeyCode::Down)); // Recent
        drive(&mut b, key(KeyCode::Right));
        assert_eq!(
            b.open_menu(),
            Some(0),
            "Right on a submenu row stays in this menu"
        );
        assert_eq!(b.highlighted_sub_item(), Some(0));
        drive(&mut b, key(KeyCode::Down));
        assert_eq!(b.highlighted_sub_item(), Some(1));
        drive(&mut b, key(KeyCode::Left));
        assert!(b.sub_open.is_none());
        assert_eq!(b.open_menu(), Some(0));
        assert_eq!(b.highlighted_item(), Some(2));
        // Enter on a parent row also expands; Enter in the submenu fires.
        drive(&mut b, key(KeyCode::Enter));
        assert_eq!(b.highlighted_sub_item(), Some(0));
        drive(&mut b, key(KeyCode::Down));
        drive(&mut b, key(KeyCode::Enter));
        assert_eq!(*log.borrow(), vec![11]);
        assert_eq!(b.open_menu(), None);
    }

    #[test]
    fn nav_keys_ignored_when_closed_and_f10_opens() {
        let log = Rc::new(RefCell::new(Vec::new()));
        let mut b = two_menus(log);
        assert_eq!(drive(&mut b, key(KeyCode::Down)), EventResult::Ignored);
        assert_eq!(drive(&mut b, key(KeyCode::Enter)), EventResult::Ignored);
        assert_eq!(drive(&mut b, key(KeyCode::F(10))), EventResult::Handled);
        assert_eq!(b.open_menu(), Some(0));
        assert_eq!(b.highlighted_item(), Some(0));
    }

    #[test]
    fn step_enabled_handles_all_disabled() {
        let mut a = MenuBarItem::new("a");
        a.disabled = true;
        assert_eq!(step_enabled(&[a], None, 1), None);
        assert_eq!(step_enabled(&[], None, 1), None);
    }
}
