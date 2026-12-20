//! File-picker button and a drop zone.
//!
//! Keyboard (when focused): Enter / Space open the picker, Delete / Backspace clear the path, and Up / Down cycle [`FilePicker::suggestions`] (recent files) if they are set.

use crate::event::{Event, EventCx, EventResult, KeyCode, MouseButton};
use crate::paint::{PaintCx, Painter};
use crate::widget::Widget;
use crate::widget::basics::next_id;
use crate::widget::control::focus_ring;
use sylumo_core::geometry::{Point, Rect, Size};
use sylumo_core::style::Cursor;
use sylumo_core::util::WidgetId;
use sylumo_draw::layout::{Constraints, LayoutCx};
use sylumo_draw::text::TextRun;

pub struct FilePicker {
    id: WidgetId,
    label: String,
    path: String,
    bounds: Rect,
    hover: bool,
    suggestions: Vec<String>,
    on_path: Option<Box<dyn FnMut(String, &mut EventCx<'_>)>>,
}

impl FilePicker {
    pub fn new(label: impl Into<String>) -> Self {
        Self {
            id: next_id(),
            label: label.into(),
            path: String::new(),
            bounds: Rect::ZERO,
            hover: false,
            suggestions: Vec::new(),
            on_path: None,
        }
    }

    /// Recent or suggested paths that Up / Down step through.
    pub fn suggestions(mut self, paths: impl IntoIterator<Item = impl Into<String>>) -> Self {
        self.suggestions = paths.into_iter().map(Into::into).collect();
        self
    }

    fn set_path(&mut self, path: String, cx: &mut EventCx<'_>) {
        self.path = path.clone();
        if let Some(cb) = self.on_path.as_mut() {
            cb(path, cx);
        }
        cx.request_redraw();
    }

    /// Step through suggestions: Down is next, Up is previous, clamped at the ends.
    fn step_suggestion(&mut self, down: bool, cx: &mut EventCx<'_>) {
        if self.suggestions.is_empty() {
            return;
        }
        let cur = self.suggestions.iter().position(|p| *p == self.path);
        let next = match (cur, down) {
            (None, true) => 0,
            (None, false) => self.suggestions.len() - 1,
            (Some(i), true) => (i + 1).min(self.suggestions.len() - 1),
            (Some(i), false) => i.saturating_sub(1),
        };
        if self.suggestions[next] != self.path {
            let p = self.suggestions[next].clone();
            self.set_path(p, cx);
        }
    }

    pub fn on_path(mut self, f: impl FnMut(String, &mut EventCx<'_>) + 'static) -> Self {
        self.on_path = Some(Box::new(f));
        self
    }

    pub fn path(&self) -> &str {
        &self.path
    }

    fn request_pick(&mut self, cx: &mut EventCx<'_>) {
        cx.request_file_dialog(self.id);
        cx.request_redraw();
    }
}

impl Widget for FilePicker {
    fn id(&self) -> WidgetId {
        self.id
    }

    fn layout(&mut self, cx: &mut LayoutCx<'_>, constraints: Constraints) -> Size {
        let size = constraints.constrain(Size::new(160.0, 32.0));
        self.bounds = Rect::new(cx.origin, size);
        size
    }

    fn paint(&self, cx: &PaintCx<'_>, painter: &mut Painter) {
        let theme = cx.theme;
        let bg = if self.hover {
            theme.control_hover
        } else {
            theme.control
        };
        painter.fill_rounded_rect(self.bounds, theme.radius.value, bg);
        painter.stroke_rect(self.bounds, theme.border, theme.border_width);
        painter.text(
            Point::new(self.bounds.left() + 10.0, self.bounds.top() + 8.0),
            TextRun::new(&self.label, 0.95),
            theme.foreground,
        );
        focus_ring(painter, self.bounds, theme, cx.focus == Some(self.id));
    }

    fn event(&mut self, cx: &mut EventCx<'_>, event: &Event) -> EventResult {
        cx.register_focusable(self.id);
        match event {
            Event::FileDialog { widget, path } if *widget == self.id => {
                self.set_path(path.clone(), cx);
                EventResult::Handled
            }
            Event::KeyDown { key, .. } if cx.is_focused(self.id) => match key {
                KeyCode::Enter | KeyCode::Space => {
                    self.request_pick(cx);
                    EventResult::Handled
                }
                KeyCode::Down | KeyCode::Up => {
                    self.step_suggestion(*key == KeyCode::Down, cx);
                    EventResult::Handled
                }
                KeyCode::Delete | KeyCode::Backspace => {
                    if !self.path.is_empty() {
                        self.path.clear();
                        cx.request_redraw();
                    }
                    EventResult::Handled
                }
                _ => EventResult::Ignored,
            },
            Event::PointerMove { pos, .. } => {
                self.hover = self.bounds.contains(*pos);
                if self.hover {
                    cx.cursor = Cursor::Pointer;
                }
                cx.request_redraw();
                EventResult::Ignored
            }
            Event::PointerUp {
                pos,
                button: MouseButton::Left,
                ..
            } if self.bounds.contains(*pos) => {
                cx.set_focus(self.id);
                self.request_pick(cx);
                EventResult::Handled
            }
            _ => EventResult::Ignored,
        }
    }

    fn bounds(&self) -> Rect {
        self.bounds
    }
}

pub struct DropZone {
    id: WidgetId,
    hint: String,
    path: String,
    bounds: Rect,
    drag_over: bool,
    on_drop: Option<Box<dyn FnMut(String, &mut EventCx<'_>)>>,
}

impl DropZone {
    pub fn new(hint: impl Into<String>) -> Self {
        Self {
            id: next_id(),
            hint: hint.into(),
            path: String::new(),
            bounds: Rect::ZERO,
            drag_over: false,
            on_drop: None,
        }
    }

    pub fn on_drop(mut self, f: impl FnMut(String, &mut EventCx<'_>) + 'static) -> Self {
        self.on_drop = Some(Box::new(f));
        self
    }

    pub fn path(&self) -> &str {
        &self.path
    }

    fn accept_path(&mut self, path: String, cx: &mut EventCx<'_>) {
        self.path = path.clone();
        if let Some(cb) = self.on_drop.as_mut() {
            cb(path, cx);
        }
        cx.request_redraw();
    }

    fn request_pick(&mut self, cx: &mut EventCx<'_>) {
        cx.request_file_dialog(self.id);
        cx.request_redraw();
    }
}

impl Widget for DropZone {
    fn id(&self) -> WidgetId {
        self.id
    }

    fn layout(&mut self, cx: &mut LayoutCx<'_>, constraints: Constraints) -> Size {
        let w = constraints.max_width.min(280.0);
        let size = constraints.constrain(Size::new(w, 80.0));
        self.bounds = Rect::new(cx.origin, size);
        size
    }

    fn paint(&self, cx: &PaintCx<'_>, painter: &mut Painter) {
        let theme = cx.theme;
        let bg = if self.drag_over {
            theme.accent.with_alpha(30)
        } else {
            theme.bg_elevated
        };
        painter.fill_rounded_rect(self.bounds, theme.radius.value, bg);
        painter.stroke_rect(self.bounds, theme.border_strong, theme.border_width);
        let msg = if self.path.is_empty() {
            self.hint.as_str()
        } else {
            self.path.as_str()
        };
        painter.text(
            Point::new(self.bounds.left() + 12.0, self.bounds.top() + 30.0),
            TextRun::new(msg, 0.95),
            theme.fg_muted,
        );
        focus_ring(painter, self.bounds, theme, cx.focus == Some(self.id));
    }

    fn event(&mut self, cx: &mut EventCx<'_>, event: &Event) -> EventResult {
        cx.register_focusable(self.id);
        match event {
            Event::FileDialog { widget, path } if *widget == self.id => {
                self.accept_path(path.clone(), cx);
                EventResult::Handled
            }
            Event::Drop { pos, paths, .. } if self.bounds.contains(*pos) => {
                if let Some(path) = paths.first() {
                    self.accept_path(path.clone(), cx);
                    self.drag_over = false;
                    EventResult::Handled
                } else {
                    EventResult::Ignored
                }
            }
            Event::DragEnter { pos, .. } | Event::DragOver { pos } => {
                self.drag_over = self.bounds.contains(*pos);
                cx.request_redraw();
                if self.drag_over {
                    EventResult::Handled
                } else {
                    EventResult::Ignored
                }
            }
            Event::DragLeave => {
                if self.drag_over {
                    self.drag_over = false;
                    cx.request_redraw();
                }
                EventResult::Ignored
            }
            Event::KeyDown {
                key: KeyCode::Enter | KeyCode::Space,
                ..
            } if cx.is_focused(self.id) => {
                self.request_pick(cx);
                EventResult::Handled
            }
            Event::PointerMove { pos, .. } => {
                self.drag_over = self.bounds.contains(*pos);
                cx.request_redraw();
                EventResult::Ignored
            }
            Event::PointerUp {
                pos,
                button: MouseButton::Left,
                ..
            } if self.bounds.contains(*pos) => {
                cx.set_focus(self.id);
                self.request_pick(cx);
                EventResult::Handled
            }
            _ => EventResult::Ignored,
        }
    }

    fn bounds(&self) -> Rect {
        self.bounds
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::event::FileDialogKind;

    fn press(
        w: &mut dyn Widget,
        focused: bool,
        key: KeyCode,
    ) -> (EventResult, Option<FileDialogKind>) {
        let mut f = Vec::new();
        let mut cx = EventCx::new(&mut f);
        if focused {
            cx.focus = Some(w.id());
        }
        let result = w.event(
            &mut cx,
            &Event::KeyDown {
                key,
                modifiers: Default::default(),
                repeat: false,
            },
        );
        (result, cx.file_dialog.map(|r| r.kind))
    }

    #[test]
    fn enter_and_space_pick_when_focused() {
        let mut p = FilePicker::new("Browse...");
        let (ignored, dialog) = press(&mut p, false, KeyCode::Enter);
        assert_eq!(ignored, EventResult::Ignored);
        assert!(dialog.is_none());
        assert_eq!(p.path(), "");
        let (handled, dialog) = press(&mut p, true, KeyCode::Space);
        assert_eq!(handled, EventResult::Handled);
        assert_eq!(dialog, Some(FileDialogKind::OpenFile));
        assert_eq!(p.path(), "");
        let mut f = Vec::new();
        let mut cx = EventCx::new(&mut f);
        p.event(
            &mut cx,
            &Event::FileDialog {
                widget: p.id(),
                path: "/tmp/chosen.txt".into(),
            },
        );
        assert_eq!(p.path(), "/tmp/chosen.txt");
    }

    #[test]
    fn arrows_cycle_suggestions_and_delete_clears() {
        let mut p = FilePicker::new("Browse...").suggestions(["/a", "/b", "/c"]);
        press(&mut p, true, KeyCode::Down);
        assert_eq!(p.path(), "/a");
        press(&mut p, true, KeyCode::Down);
        press(&mut p, true, KeyCode::Down);
        press(&mut p, true, KeyCode::Down);
        assert_eq!(p.path(), "/c");
        press(&mut p, true, KeyCode::Up);
        assert_eq!(p.path(), "/b");
        press(&mut p, true, KeyCode::Delete);
        assert_eq!(p.path(), "");
        press(&mut p, true, KeyCode::Up);
        assert_eq!(
            p.path(),
            "/c",
            "Up from empty starts at the last suggestion"
        );
    }

    #[test]
    fn drop_zone_accepts_drop_and_requests_dialog() {
        let mut z = DropZone::new("Drop files");
        let (ignored, _) = press(&mut z, false, KeyCode::Enter);
        assert_eq!(ignored, EventResult::Ignored);
        let (handled, dialog) = press(&mut z, true, KeyCode::Enter);
        assert_eq!(handled, EventResult::Handled);
        assert_eq!(dialog, Some(FileDialogKind::OpenFile));
        let mut f = Vec::new();
        let mut cx = EventCx::new(&mut f);
        z.layout(
            &mut sylumo_draw::layout::LayoutCx {
                origin: Point::ZERO,
                theme: &sylumo_core::style::Theme::util_light(),
                scale: 1.0,
                safe_insets: sylumo_core::geometry::Insets::ZERO,
                ime_insets: sylumo_core::geometry::Insets::ZERO,
            },
            Constraints::tight(Size::new(280.0, 80.0)),
        );
        z.event(
            &mut cx,
            &Event::Drop {
                pos: Point::new(10.0, 10.0),
                paths: vec!["/tmp/real.bin".into()],
                text: String::new(),
            },
        );
        assert_eq!(z.path(), "/tmp/real.bin");
    }
}
