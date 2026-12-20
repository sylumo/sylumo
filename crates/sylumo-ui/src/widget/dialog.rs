//! Modal dialog overlay.
//!
//! Enter always activates the *default* action: the one chosen with [`Dialog::default_button`], otherwise the last primary action,
//! otherwise the last action.
//! The default action is drawn with an accent outline.

use crate::event::{Event, EventCx, EventResult, KeyCode, MouseButton};
use crate::paint::{PaintCx, Painter};
use crate::widget::basics::next_id;
use crate::widget::semantics::{Role, Semantics};
use crate::widget::{BoxedWidget, Widget};
use sylumo_core::color::Color;
use sylumo_core::geometry::{Insets, Point, Rect, Size};
use sylumo_core::util::WidgetId;
use sylumo_draw::layout::{Constraints, LayoutCx};
use sylumo_draw::text::{Font, TextRun};

pub struct DialogAction {
    pub label: String,
    /// Primary style (accent fill).
    pub primary: bool,
    pub on_press: Option<Box<dyn FnMut(&mut EventCx<'_>)>>,
}

impl DialogAction {
    pub fn new(label: impl Into<String>) -> Self {
        Self {
            label: label.into(),
            primary: false,
            on_press: None,
        }
    }

    pub fn primary(mut self, primary: bool) -> Self {
        self.primary = primary;
        self
    }

    pub fn on_press(mut self, f: impl FnMut(&mut EventCx<'_>) + 'static) -> Self {
        self.on_press = Some(Box::new(f));
        self
    }
}

/// Modal dialog with a title, a body, and action buttons.
pub struct Dialog {
    id: WidgetId,
    title: String,
    open: bool,
    /// If `true`, traps focus and a backdrop click does not close the dialog; only Cancel or Escape do.
    modal: bool,
    body: Option<BoxedWidget>,
    actions: Vec<DialogAction>,
    bounds: Rect,
    backdrop: Rect,
    action_rects: Vec<Rect>,
    hover_action: Option<usize>,
    trap_active: bool,
    /// Explicit default action index (the Enter target); `None` means the primary action.
    default_action: Option<usize>,
    on_ok: Option<Box<dyn FnMut(&mut EventCx<'_>)>>,
    on_cancel: Option<Box<dyn FnMut(&mut EventCx<'_>)>>,
}

impl Dialog {
    /// Create a closed dialog with default Cancel / OK actions.
    pub fn new(title: impl Into<String>) -> Self {
        Self {
            id: next_id(),
            title: title.into(),
            open: false,
            modal: true,
            body: None,
            actions: vec![
                DialogAction::new("Cancel"),
                DialogAction::new("OK").primary(true),
            ],
            bounds: Rect::ZERO,
            backdrop: Rect::ZERO,
            action_rects: Vec::new(),
            hover_action: None,
            trap_active: false,
            default_action: None,
            on_ok: None,
            on_cancel: None,
        }
    }

    /// Modal (the default) or non-modal.
    pub fn modal(mut self, modal: bool) -> Self {
        self.modal = modal;
        self
    }

    /// Replace the actions (right-aligned).
    pub fn actions(mut self, actions: Vec<DialogAction>) -> Self {
        self.actions = actions;
        self
    }

    /// Make action `index` the default button: it is highlighted and fires on Enter.
    /// Without this, the default action is the primary one.
    pub fn default_button(mut self, index: usize) -> Self {
        self.default_action = Some(index);
        self
    }

    /// Alias for [`Dialog::default_button`].
    pub fn default_action(self, index: usize) -> Self {
        self.default_button(index)
    }

    /// Index of the action that Enter fires (and that is highlighted): the explicit default if it is in range, otherwise the primary action.
    pub fn default_index(&self) -> Option<usize> {
        self.default_action
            .filter(|i| *i < self.actions.len())
            .or_else(|| self.primary_index())
    }

    pub fn add_action(&mut self, action: DialogAction) {
        self.actions.push(action);
    }

    pub fn body(mut self, child: impl Widget + 'static) -> Self {
        self.body = Some(Box::new(child));
        self
    }

    pub fn open(mut self, open: bool) -> Self {
        self.open = open;
        self
    }

    pub fn is_open(&self) -> bool {
        self.open
    }

    pub fn set_open(&mut self, open: bool) {
        self.open = open;
        if !open {
            self.trap_active = false;
        }
    }

    fn sync_trap(&mut self, cx: &mut EventCx<'_>) {
        if self.modal && self.open && !self.trap_active {
            cx.push_trap(self.id);
            self.trap_active = true;
        } else if (!self.open || !self.modal) && self.trap_active {
            cx.pop_trap(self.id);
            self.trap_active = false;
        }
    }

    /// OK callback (the default primary action / Enter).
    pub fn on_ok(mut self, f: impl FnMut(&mut EventCx<'_>) + 'static) -> Self {
        self.on_ok = Some(Box::new(f));
        self
    }

    /// Cancel callback (Escape, the backdrop, or Cancel).
    pub fn on_cancel(mut self, f: impl FnMut(&mut EventCx<'_>) + 'static) -> Self {
        self.on_cancel = Some(Box::new(f));
        self
    }

    fn ensure_default_actions(&mut self) {
        if self.actions.is_empty() {
            self.actions = vec![
                DialogAction::new("Cancel"),
                DialogAction::new("OK").primary(true),
            ];
        }
    }

    fn primary_index(&self) -> Option<usize> {
        self.actions
            .iter()
            .rposition(|a| a.primary)
            .or_else(|| self.actions.len().checked_sub(1))
    }

    fn cancel_index(&self) -> Option<usize> {
        self.actions
            .iter()
            .position(|a| !a.primary)
            .or_else(|| self.actions.first().map(|_| 0))
    }

    fn fire_action(&mut self, index: usize, cx: &mut EventCx<'_>) {
        self.open = false;
        self.sync_trap(cx);
        let is_primary = self.actions.get(index).is_some_and(|a| a.primary);
        if let Some(action) = self.actions.get_mut(index)
            && let Some(cb) = action.on_press.as_mut()
        {
            cb(cx);
        }
        if is_primary {
            if let Some(cb) = self.on_ok.as_mut() {
                cb(cx);
            }
        } else if let Some(cb) = self.on_cancel.as_mut() {
            cb(cx);
        }
        cx.request_redraw();
    }

    fn close_ok(&mut self, cx: &mut EventCx<'_>) {
        if let Some(i) = self.default_index() {
            self.fire_action(i, cx);
        } else {
            self.open = false;
            if let Some(cb) = self.on_ok.as_mut() {
                cb(cx);
            }
            cx.request_redraw();
        }
    }

    fn close_cancel(&mut self, cx: &mut EventCx<'_>) {
        if let Some(i) = self.cancel_index() {
            self.fire_action(i, cx);
        } else {
            self.open = false;
            if let Some(cb) = self.on_cancel.as_mut() {
                cb(cx);
            }
            cx.request_redraw();
        }
    }
}

impl Widget for Dialog {
    fn id(&self) -> WidgetId {
        self.id
    }

    fn layout(&mut self, cx: &mut LayoutCx<'_>, constraints: Constraints) -> Size {
        let size = constraints.constrain(Size::new(
            if constraints.max_width.is_finite() {
                constraints.max_width
            } else {
                400.0
            },
            if constraints.max_height.is_finite() {
                constraints.max_height
            } else {
                300.0
            },
        ));
        self.backdrop = Rect::new(cx.origin, size);
        if !self.open {
            self.bounds = Rect::ZERO;
            return size;
        }
        self.ensure_default_actions();
        let panel_w = if size.width < 420.0 {
            (size.width - 16.0).max(200.0)
        } else {
            size.width.clamp(220.0, 360.0)
        };
        let pad = Insets::all(16.0);
        let title_h = 24.0;
        let actions_h = 36.0;
        let mut body_h = 40.0;
        if let Some(body) = self.body.as_mut() {
            let inner = Constraints::loose(Size::new(panel_w - pad.horizontal(), 200.0));
            let mut probe = LayoutCx {
                origin: Point::ZERO,
                theme: cx.theme,
                scale: cx.scale,
                safe_insets: sylumo_core::geometry::Insets::ZERO,
                ime_insets: sylumo_core::geometry::Insets::ZERO,
            };
            body_h = body.layout(&mut probe, inner).height;
        }
        let panel_h = pad.vertical() + title_h + 8.0 + body_h + 12.0 + actions_h;
        let px = cx.origin.x + (size.width - panel_w) / 2.0;
        let py = cx.origin.y + (size.height - panel_h) / 2.0;
        self.bounds = Rect::from_xywh(px, py, panel_w, panel_h);
        if let Some(body) = self.body.as_mut() {
            let origin = Point::new(px + pad.left, py + pad.top + title_h + 8.0);
            let mut child_cx = cx.child(origin);
            let _ = body.layout(
                &mut child_cx,
                Constraints::loose(Size::new(panel_w - pad.horizontal(), body_h)),
            );
        }
        let btn_w = 80.0;
        let btn_y = self.bounds.bottom() - pad.bottom - actions_h + 4.0;
        let n = self.actions.len();
        let total_w = n as f32 * btn_w + n.saturating_sub(1) as f32 * 8.0;
        let mut x = self.bounds.right() - pad.right - total_w;
        self.action_rects.clear();
        for _ in 0..n {
            self.action_rects
                .push(Rect::from_xywh(x, btn_y, btn_w, 28.0));
            x += btn_w + 8.0;
        }
        size
    }

    fn paint(&self, cx: &PaintCx<'_>, painter: &mut Painter) {
        if !self.open {
            return;
        }
        let theme = cx.theme;
        painter.fill_rect(self.backdrop, Color::BLACK.with_alpha(150));
        painter.fill_rounded_rect(self.bounds, theme.radius.value, theme.bg_elevated);
        painter.stroke_rect(self.bounds, theme.border, theme.border_width);
        painter.text(
            Point::new(self.bounds.left() + 16.0, self.bounds.top() + 16.0),
            TextRun::new(&self.title, 1.5),
            theme.foreground,
        );
        if let Some(body) = &self.body {
            body.paint(cx, painter);
        }
        let font = Font::new();
        for (i, action) in self.actions.iter().enumerate() {
            let r = self.action_rects.get(i).copied().unwrap_or(Rect::ZERO);
            let hover = self.hover_action == Some(i);
            let mut bg = if action.primary {
                theme.accent
            } else {
                theme.control
            };
            if hover {
                bg = if action.primary {
                    theme.accent
                } else {
                    theme.control_hover
                };
            }
            painter.fill_rounded_rect(r, theme.radius.value, bg);
            if !action.primary {
                painter.stroke_rect(r, theme.border, theme.border_width);
            }
            if self.default_index() == Some(i) {
                // Default button (Enter): accent outline just outside the fill.
                painter.stroke_rect(r.inflate(2.0), theme.accent, theme.focus_ring);
            }
            let m = font.measure_line(&action.label, 1.0);
            let fg = if action.primary {
                theme.accent_fg
            } else {
                theme.foreground
            };
            painter.text(
                Point::new(
                    r.left() + (r.width() - m.width) / 2.0,
                    r.top() + (r.height() - m.height) / 2.0,
                ),
                TextRun::new(&action.label, 1.0),
                fg,
            );
        }
    }

    fn event(&mut self, cx: &mut EventCx<'_>, event: &Event) -> EventResult {
        if self.open {
            self.sync_trap(cx);
            cx.register_focusable(self.id);
        } else if self.trap_active {
            self.sync_trap(cx);
        }
        if !self.open {
            return EventResult::Ignored;
        }
        match event {
            Event::Back
            | Event::KeyDown {
                key: KeyCode::Escape,
                ..
            } => {
                self.close_cancel(cx);
                EventResult::Handled
            }
            Event::KeyDown {
                key: KeyCode::Enter,
                ..
            } => {
                self.close_ok(cx);
                EventResult::Handled
            }
            Event::PointerMove { pos, .. } => {
                self.hover_action = self.action_rects.iter().position(|r| r.contains(*pos));
                if self.hover_action.is_some() {
                    cx.cursor = sylumo_core::style::Cursor::Pointer;
                }
                if let Some(body) = self.body.as_mut() {
                    let _ = body.event(cx, event);
                }
                EventResult::Handled
            }
            Event::PointerDown {
                pos,
                button: MouseButton::Left,
                ..
            } => {
                if let Some(i) = self.action_rects.iter().position(|r| r.contains(*pos)) {
                    self.fire_action(i, cx);
                    return EventResult::Handled;
                }
                if self.bounds.contains(*pos) {
                    if let Some(body) = self.body.as_mut() {
                        return body.event(cx, event);
                    }
                    return EventResult::Handled;
                }
                if self.backdrop.contains(*pos) {
                    self.close_cancel(cx);
                    return EventResult::Handled;
                }
                EventResult::Handled
            }
            other => {
                if let Some(body) = self.body.as_mut() {
                    let _ = body.event(cx, other);
                }
                EventResult::Handled
            }
        }
    }

    fn bounds(&self) -> Rect {
        // While the dialog is open, hit testing uses the dimmed backdrop, not only the panel.
        #[allow(clippy::misnamed_getters)]
        {
            self.backdrop
        }
    }

    fn semantics(&self) -> Option<Semantics> {
        Some(Semantics::new(Role::Dialog, self.title.clone()))
    }

    fn child_widgets(&self) -> Vec<&dyn Widget> {
        if !self.open {
            return Vec::new();
        }
        self.body.iter().map(|b| b.as_ref()).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::event::Modifiers;
    use crate::paint::DrawCmd;
    use std::cell::RefCell;
    use std::rc::Rc;
    use sylumo_core::style::Theme;

    fn enter() -> Event {
        Event::KeyDown {
            key: KeyCode::Enter,
            modifiers: Modifiers::default(),
            repeat: false,
        }
    }

    fn send(d: &mut Dialog, ev: Event) {
        let mut f = Vec::new();
        let mut cx = EventCx::new(&mut f);
        d.event(&mut cx, &ev);
    }

    fn log() -> Rc<RefCell<Vec<&'static str>>> {
        Rc::default()
    }

    #[test]
    fn enter_fires_primary_by_default() {
        let l = log();
        let (a, b) = (l.clone(), l.clone());
        let mut d = Dialog::new("t")
            .actions(vec![
                DialogAction::new("Cancel").on_press(move |_| a.borrow_mut().push("cancel")),
                DialogAction::new("Save")
                    .primary(true)
                    .on_press(move |_| b.borrow_mut().push("save")),
            ])
            .open(true);
        assert_eq!(d.default_index(), Some(1));
        send(&mut d, enter());
        assert_eq!(*l.borrow(), vec!["save"]);
        assert!(!d.is_open());
    }

    #[test]
    fn primary_not_last_still_wins_on_enter() {
        let l = log();
        let (a, b) = (l.clone(), l.clone());
        let mut d = Dialog::new("t")
            .actions(vec![
                DialogAction::new("Go")
                    .primary(true)
                    .on_press(move |_| a.borrow_mut().push("go")),
                DialogAction::new("Later").on_press(move |_| b.borrow_mut().push("later")),
            ])
            .open(true);
        send(&mut d, enter());
        assert_eq!(*l.borrow(), vec!["go"]);
    }

    #[test]
    fn explicit_default_button_overrides_primary() {
        let l = log();
        let (a, b) = (l.clone(), l.clone());
        let mut d = Dialog::new("t")
            .actions(vec![
                DialogAction::new("No").on_press(move |_| a.borrow_mut().push("no")),
                DialogAction::new("Yes")
                    .primary(true)
                    .on_press(move |_| b.borrow_mut().push("yes")),
            ])
            .default_button(0)
            .open(true);
        assert_eq!(d.default_index(), Some(0));
        send(&mut d, enter());
        assert_eq!(*l.borrow(), vec!["no"]);
    }

    #[test]
    fn out_of_range_default_falls_back_to_primary() {
        let d = Dialog::new("t").default_button(9);
        assert_eq!(d.default_index(), Some(1));
    }

    #[test]
    fn enter_ignored_when_closed() {
        let l = log();
        let a = l.clone();
        let mut d = Dialog::new("t").on_ok(move |_| a.borrow_mut().push("ok"));
        send(&mut d, enter());
        assert!(l.borrow().is_empty());
    }

    #[test]
    fn default_button_is_highlighted() {
        let theme = Theme::util_light();
        let mut d = Dialog::new("t").open(true);
        let mut lcx = LayoutCx {
            origin: Point::ZERO,
            theme: &theme,
            scale: 1.0,
            safe_insets: sylumo_core::geometry::Insets::ZERO,
            ime_insets: sylumo_core::geometry::Insets::ZERO,
        };
        d.layout(&mut lcx, Constraints::tight(Size::new(500.0, 400.0)));
        let pcx = PaintCx {
            theme: &theme,
            focus: None,
            scale: 1.0,
            safe_insets: sylumo_core::geometry::Insets::ZERO,
            ime_insets: sylumo_core::geometry::Insets::ZERO,
        };
        let highlight_rects = |d: &Dialog| {
            let mut p = Painter::new();
            d.paint(&pcx, &mut p);
            p.commands()
                .iter()
                .filter_map(|c| match c {
                    DrawCmd::StrokeRect { rect, width, color }
                        if *width == theme.focus_ring && *color == theme.accent =>
                    {
                        Some(*rect)
                    }
                    _ => None,
                })
                .collect::<Vec<_>>()
        };
        let r = highlight_rects(&d);
        assert_eq!(r.len(), 1);
        assert_eq!(
            r[0],
            d.action_rects[1].inflate(2.0),
            "OK (primary) outlined"
        );
        let mut d = Dialog::new("t").default_button(0).open(true);
        d.layout(&mut lcx, Constraints::tight(Size::new(500.0, 400.0)));
        let r = highlight_rects(&d);
        assert_eq!(r, vec![d.action_rects[0].inflate(2.0)]);
    }
}
