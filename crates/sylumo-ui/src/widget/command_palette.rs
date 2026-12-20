use crate::event::{Event, EventCx, EventResult, KeyCode, MouseButton};
use crate::paint::{PaintCx, Painter};
use crate::widget::Widget;
use crate::widget::basics::next_id;
use sylumo_core::geometry::{Point, Rect, Size};
use sylumo_core::style::Cursor;
use sylumo_core::util::WidgetId;
use sylumo_draw::layout::{Constraints, LayoutCx};
use sylumo_draw::text::TextRun;

/// Filterable command list shown as a modal strip.
pub struct CommandPalette {
    id: WidgetId,
    commands: Vec<String>,
    filter: String,
    open: bool,
    highlight: usize,
    bounds: Rect,
    panel: Rect,
    input_h: f32,
    row_h: f32,
    on_run: Option<Box<dyn FnMut(usize, &mut EventCx<'_>)>>,
}

impl CommandPalette {
    pub fn new(commands: impl IntoIterator<Item = impl Into<String>>) -> Self {
        Self {
            id: next_id(),
            commands: commands.into_iter().map(|s| s.into()).collect(),
            filter: String::new(),
            open: false,
            highlight: 0,
            bounds: Rect::ZERO,
            panel: Rect::ZERO,
            input_h: 36.0,
            row_h: 28.0,
            on_run: None,
        }
    }

    pub fn open(mut self, open: bool) -> Self {
        self.open = open;
        self
    }

    pub fn set_open(&mut self, open: bool) {
        self.open = open;
    }

    /// Run handler, receiving the command index.
    pub fn on_run(mut self, f: impl FnMut(usize, &mut EventCx<'_>) + 'static) -> Self {
        self.on_run = Some(Box::new(f));
        self
    }

    fn filtered(&self) -> Vec<(usize, &str)> {
        let mut scored: Vec<(i32, usize, &str)> = self
            .commands
            .iter()
            .enumerate()
            .filter_map(|(i, c)| {
                let score = fuzzy_score(&self.filter, c)?;
                Some((score, i, c.as_str()))
            })
            .collect();
        scored.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)));
        scored.into_iter().map(|(_, i, c)| (i, c)).collect()
    }
}

/// Fuzzy subsequence score with bonuses; `None` if there is no match.
fn fuzzy_score(pattern: &str, candidate: &str) -> Option<i32> {
    if pattern.is_empty() {
        return Some(0);
    }
    let p: Vec<char> = pattern.to_lowercase().chars().collect();
    let c: Vec<char> = candidate.to_lowercase().chars().collect();
    let mut pi = 0usize;
    let mut score = 0i32;
    let mut prev_match = false;
    for (i, &ch) in c.iter().enumerate() {
        if pi < p.len() && ch == p[pi] {
            score += 10;
            if prev_match {
                score += 5;
            }
            if i == 0 || c[i - 1] == ' ' || c[i - 1] == '/' {
                score += 8;
            }
            prev_match = true;
            pi += 1;
        } else {
            prev_match = false;
        }
    }
    if pi == p.len() {
        score -= (c.len() as i32 - p.len() as i32).max(0);
        Some(score)
    } else {
        None
    }
}

impl Widget for CommandPalette {
    fn id(&self) -> WidgetId {
        self.id
    }

    fn layout(&mut self, cx: &mut LayoutCx<'_>, constraints: Constraints) -> Size {
        let size = constraints.constrain(Size::new(
            Constraints::finite_max(constraints.max_width, 800.0),
            Constraints::finite_max(constraints.max_height, 600.0),
        ));
        self.bounds = Rect::new(cx.origin, size);
        if self.open {
            let pw = 420.0_f32.min(size.width - 40.0);
            let rows = self.filtered().len().min(8) as f32;
            let ph = self.input_h + rows * self.row_h + 16.0;
            let px = cx.origin.x + (size.width - pw) / 2.0;
            let py = cx.origin.y + size.height * 0.15;
            self.panel = Rect::from_xywh(px, py, pw, ph);
        } else {
            self.panel = Rect::ZERO;
        }
        size
    }

    fn paint(&self, cx: &PaintCx<'_>, painter: &mut Painter) {
        if !self.open {
            return;
        }
        let theme = cx.theme;
        painter.fill_rect(
            self.bounds,
            sylumo_core::color::Color::BLACK.with_alpha(140),
        );
        painter.fill_rounded_rect(self.panel, theme.radius.value, theme.bg_elevated);
        painter.stroke_rect(self.panel, theme.border, theme.border_width);
        let input = Rect::from_xywh(
            self.panel.left() + 8.0,
            self.panel.top() + 8.0,
            self.panel.width() - 16.0,
            self.input_h,
        );
        painter.fill_rounded_rect(input, theme.radius.value, theme.control);
        painter.stroke_rect(input, theme.border_strong, theme.border_width);
        let hint = if self.filter.is_empty() {
            "Type to filter...".to_string()
        } else {
            self.filter.clone()
        };
        painter.text(
            Point::new(input.left() + 8.0, input.top() + 10.0),
            TextRun::new(&hint, 0.95),
            if self.filter.is_empty() {
                theme.fg_muted
            } else {
                theme.foreground
            },
        );
        let filtered = self.filtered();
        for (row, (idx, label)) in filtered.iter().enumerate() {
            let y = self.panel.top() + 8.0 + self.input_h + row as f32 * self.row_h;
            let r = Rect::from_xywh(
                self.panel.left() + 8.0,
                y,
                self.panel.width() - 16.0,
                self.row_h,
            );
            if row == self.highlight {
                painter.fill_rect(r, theme.control_hover);
            }
            painter.text(
                Point::new(r.left() + 8.0, r.top() + 6.0),
                TextRun::new(*label, 0.9),
                theme.foreground,
            );
            let _ = idx;
        }
    }

    fn event(&mut self, cx: &mut EventCx<'_>, event: &Event) -> EventResult {
        if !self.open {
            return EventResult::Ignored;
        }
        match event {
            Event::KeyDown {
                key: KeyCode::Escape,
                ..
            } => {
                self.open = false;
                cx.request_redraw();
                EventResult::Handled
            }
            Event::KeyDown {
                key: KeyCode::Enter,
                ..
            } => {
                let idx = self.filtered().get(self.highlight).map(|(i, _)| *i);
                if let Some(idx) = idx {
                    if let Some(cb) = self.on_run.as_mut() {
                        cb(idx, cx);
                    }
                    self.open = false;
                    cx.request_redraw();
                }
                EventResult::Handled
            }
            Event::KeyDown {
                key: KeyCode::Down, ..
            } => {
                let n = self.filtered().len();
                if n > 0 {
                    self.highlight = (self.highlight + 1) % n;
                    cx.request_redraw();
                }
                EventResult::Handled
            }
            Event::KeyDown {
                key: KeyCode::Up, ..
            } => {
                let n = self.filtered().len();
                if n > 0 {
                    self.highlight = (self.highlight + n - 1) % n;
                    cx.request_redraw();
                }
                EventResult::Handled
            }
            Event::TextInput { ch } if !ch.is_control() => {
                self.filter.push(*ch);
                self.highlight = 0;
                cx.request_redraw();
                EventResult::Handled
            }
            Event::KeyDown {
                key: KeyCode::Backspace,
                ..
            } => {
                self.filter.pop();
                self.highlight = 0;
                cx.request_redraw();
                EventResult::Handled
            }
            Event::PointerDown {
                pos,
                button: MouseButton::Left,
                ..
            } => {
                if !self.panel.contains(*pos) {
                    self.open = false;
                    cx.request_redraw();
                    return EventResult::Handled;
                }
                let list_top = self.panel.top() + 8.0 + self.input_h;
                if pos.y >= list_top {
                    let row = ((pos.y - list_top) / self.row_h).floor() as usize;
                    let idx = self.filtered().get(row).map(|(i, _)| *i);
                    if let Some(idx) = idx {
                        if let Some(cb) = self.on_run.as_mut() {
                            cb(idx, cx);
                        }
                        self.open = false;
                        cx.request_redraw();
                    }
                    return EventResult::Handled;
                }
                EventResult::Handled
            }
            Event::PointerMove { pos, .. } => {
                if self.panel.contains(*pos) {
                    cx.cursor = Cursor::Pointer;
                }
                EventResult::Handled
            }
            _ => EventResult::Handled,
        }
    }

    fn bounds(&self) -> Rect {
        self.bounds
    }
}
