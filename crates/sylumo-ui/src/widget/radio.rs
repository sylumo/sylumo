use crate::event::{Event, EventCx, EventResult, KeyCode, MouseButton};
use crate::paint::{PaintCx, Painter};
use crate::widget::basics::next_id;
use crate::widget::control::focus_ring;
use crate::widget::semantics::{Role, Semantics};
use crate::widget::{Widget, hit};
use sylumo_core::geometry::{Point, Rect, Size};
use sylumo_core::style::Cursor;
use sylumo_core::util::WidgetId;
use sylumo_draw::layout::{Constraints, LayoutCx};
use sylumo_draw::text::{Font, TextRun};

/// One radio option, used inside [`RadioGroup`] or on its own.
pub struct Radio {
    id: WidgetId,
    label: String,
    value: String,
    selected: bool,
    bounds: Rect,
    on_select: Option<Box<dyn FnMut(&mut EventCx<'_>)>>,
}

impl Radio {
    pub fn new(label: impl Into<String>, value: impl Into<String>) -> Self {
        Self {
            id: next_id(),
            label: label.into(),
            value: value.into(),
            selected: false,
            bounds: Rect::ZERO,
            on_select: None,
        }
    }

    pub fn selected(mut self, selected: bool) -> Self {
        self.selected = selected;
        self
    }

    pub fn on_select(mut self, f: impl FnMut(&mut EventCx<'_>) + 'static) -> Self {
        self.on_select = Some(Box::new(f));
        self
    }

    pub fn value(&self) -> &str {
        &self.value
    }

    pub fn set_selected(&mut self, selected: bool) {
        self.selected = selected;
    }

    fn paint_dot(
        painter: &mut Painter,
        bounds: Rect,
        selected: bool,
        theme: &sylumo_core::style::Theme,
        focused: bool,
    ) {
        let dot = 14.0;
        let dy = bounds.top() + (bounds.height() - dot) / 2.0;
        let circle = Rect::from_xywh(bounds.left(), dy, dot, dot);
        painter.fill_rounded_rect(circle, dot / 2.0, theme.control);
        painter.stroke_rect(circle, theme.border, theme.border_width);
        if selected {
            let inner = circle.inset(sylumo_core::geometry::Insets::all(4.0));
            painter.fill_rounded_rect(inner, inner.width() / 2.0, theme.accent);
        }
        if focused {
            focus_ring(painter, circle, theme, true);
        }
    }
}

impl Widget for Radio {
    fn id(&self) -> WidgetId {
        self.id
    }

    fn layout(&mut self, cx: &mut LayoutCx<'_>, constraints: Constraints) -> Size {
        let font = Font::new();
        let text = font.measure_line(&self.label, 1.0);
        let dot = 14.0;
        let gap = cx.theme.spacing(1.0);
        let size = constraints.constrain(Size::new(dot + gap + text.width, text.height.max(dot)));
        self.bounds = Rect::new(cx.origin, size);
        size
    }

    fn paint(&self, cx: &PaintCx<'_>, painter: &mut Painter) {
        let theme = cx.theme;
        Self::paint_dot(
            painter,
            self.bounds,
            self.selected,
            theme,
            cx.focus == Some(self.id),
        );
        let dot = 14.0;
        let font = Font::new();
        let ty = self.bounds.top() + (self.bounds.height() - font.cell_height() as f32) / 2.0;
        painter.text(
            Point::new(self.bounds.left() + dot + theme.spacing(1.0), ty),
            TextRun::new(&self.label, 1.0),
            theme.foreground,
        );
    }

    fn event(&mut self, cx: &mut EventCx<'_>, event: &Event) -> EventResult {
        cx.register_focusable(self.id);
        match event {
            Event::PointerMove { pos, .. } => {
                if hit(self.bounds, cx, self.id, *pos) {
                    cx.cursor = Cursor::Pointer;
                    EventResult::Handled
                } else {
                    EventResult::Ignored
                }
            }
            Event::PointerDown {
                pos,
                button: MouseButton::Left,
                ..
            } if hit(self.bounds, cx, self.id, *pos) => {
                cx.set_focus(self.id);
                if !self.selected {
                    self.selected = true;
                    if let Some(cb) = self.on_select.as_mut() {
                        cb(cx);
                    }
                    cx.request_redraw();
                }
                EventResult::Handled
            }
            Event::KeyDown {
                key: KeyCode::Space | KeyCode::Enter,
                ..
            } if cx.is_focused(self.id) => {
                if !self.selected {
                    self.selected = true;
                    if let Some(cb) = self.on_select.as_mut() {
                        cb(cx);
                    }
                    cx.request_redraw();
                }
                EventResult::Handled
            }
            _ => EventResult::Ignored,
        }
    }

    fn bounds(&self) -> Rect {
        self.bounds
    }

    fn semantics(&self) -> Option<Semantics> {
        Some(Semantics::new(Role::Radio, self.label.clone()).with_value(self.value.clone()))
    }
}

/// Vertical group of mutually exclusive options.
pub struct RadioGroup {
    id: WidgetId,
    options: Vec<(String, String)>,
    selected: usize,
    bounds: Rect,
    row_bounds: Vec<Rect>,
    on_change: Option<Box<dyn FnMut(usize, &str, &mut EventCx<'_>)>>,
}

impl RadioGroup {
    pub fn new() -> Self {
        Self {
            id: next_id(),
            options: Vec::new(),
            selected: 0,
            bounds: Rect::ZERO,
            row_bounds: Vec::new(),
            on_change: None,
        }
    }

    pub fn option(mut self, label: impl Into<String>, value: impl Into<String>) -> Self {
        self.options.push((label.into(), value.into()));
        self
    }

    pub fn selected(mut self, index: usize) -> Self {
        self.selected = index;
        self
    }

    pub fn on_change(mut self, f: impl FnMut(usize, &str, &mut EventCx<'_>) + 'static) -> Self {
        self.on_change = Some(Box::new(f));
        self
    }

    pub fn selection(&self) -> usize {
        self.selected
    }

    pub fn selected_value(&self) -> Option<&str> {
        self.options.get(self.selected).map(|(_, v)| v.as_str())
    }
}

impl Default for RadioGroup {
    fn default() -> Self {
        Self::new()
    }
}

impl RadioGroup {
    fn pick(&mut self, index: usize, cx: &mut EventCx<'_>) {
        if index >= self.options.len() || index == self.selected {
            return;
        }
        self.selected = index;
        if let Some(cb) = self.on_change.as_mut() {
            let val = self.options[index].1.as_str();
            cb(index, val, cx);
        }
        cx.request_redraw();
    }
}

impl crate::widget::Widget for RadioGroup {
    fn id(&self) -> WidgetId {
        self.id
    }

    fn layout(&mut self, cx: &mut LayoutCx<'_>, constraints: Constraints) -> Size {
        let font = Font::new();
        let gap = cx.theme.spacing(0.75);
        let dot = 14.0;
        let mut row_h = 0.0_f32;
        let mut w = 0.0_f32;
        self.row_bounds.clear();
        let mut y = cx.origin.y;
        for (label, _) in &self.options {
            let text = font.measure_line(label, 1.0);
            let rh = text.height.max(dot);
            row_h += rh + gap;
            w = w.max(dot + cx.theme.spacing(1.0) + text.width);
            self.row_bounds.push(Rect::from_xywh(cx.origin.x, y, w, rh));
            y += rh + gap;
        }
        if row_h > 0.0 {
            row_h -= gap;
        }
        let size = constraints.constrain(Size::new(w, row_h));
        self.bounds = Rect::new(cx.origin, size);
        size
    }

    fn paint(&self, cx: &PaintCx<'_>, painter: &mut Painter) {
        let theme = cx.theme;
        let font = Font::new();
        let dot = 14.0;
        for (i, (label, value)) in self.options.iter().enumerate() {
            let row = self.row_bounds.get(i).copied().unwrap_or(self.bounds);
            Radio::paint_dot(painter, row, i == self.selected, theme, false);
            let ty = row.top() + (row.height() - font.cell_height() as f32) / 2.0;
            painter.text(
                Point::new(row.left() + dot + theme.spacing(1.0), ty),
                TextRun::new(label, 1.0),
                theme.foreground,
            );
            let _ = value;
        }
        if cx.focus == Some(self.id) {
            focus_ring(painter, self.bounds, theme, true);
        }
    }

    fn event(&mut self, cx: &mut EventCx<'_>, event: &Event) -> EventResult {
        if self.options.is_empty() {
            return EventResult::Ignored;
        }
        cx.register_focusable(self.id);
        match event {
            Event::PointerMove { pos, .. } => {
                if self.bounds.contains(*pos) {
                    cx.cursor = Cursor::Pointer;
                    EventResult::Handled
                } else {
                    EventResult::Ignored
                }
            }
            Event::PointerDown {
                pos,
                button: MouseButton::Left,
                ..
            } => {
                for (i, row) in self.row_bounds.iter().enumerate() {
                    if row.contains(*pos) {
                        cx.set_focus(self.id);
                        self.pick(i, cx);
                        return EventResult::Handled;
                    }
                }
                EventResult::Ignored
            }
            Event::KeyDown { key, .. } if cx.is_focused(self.id) => match key {
                KeyCode::Up | KeyCode::Left => {
                    let next = self.selected.saturating_sub(1);
                    self.pick(next, cx);
                    EventResult::Handled
                }
                KeyCode::Down | KeyCode::Right => {
                    let next = (self.selected + 1).min(self.options.len().saturating_sub(1));
                    self.pick(next, cx);
                    EventResult::Handled
                }
                KeyCode::Space | KeyCode::Enter => {
                    self.pick(self.selected, cx);
                    EventResult::Handled
                }
                _ => EventResult::Ignored,
            },
            _ => EventResult::Ignored,
        }
    }

    fn bounds(&self) -> Rect {
        self.bounds
    }

    fn semantics(&self) -> Option<Semantics> {
        let label = self
            .options
            .get(self.selected)
            .map(|(l, _)| l.clone())
            .unwrap_or_default();
        Some(Semantics::new(Role::Radio, "radio-group").with_value(label))
    }
}
