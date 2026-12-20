//! Toolbar, status bar, and app bar.

use crate::event::{Event, EventCx, EventResult};
use crate::paint::{PaintCx, Painter};
use crate::widget::basics::next_id;
use crate::widget::semantics::{Role, Semantics};
use crate::widget::{BoxedWidget, Widget};
use sylumo_core::geometry::{Point, Rect, Size};
use sylumo_core::util::WidgetId;
use sylumo_draw::layout::{Align, Constraints, Justify, LayoutCx, align_cross, flex_main_offsets};
use sylumo_draw::text::TextRun;

fn layout_bar(
    children: &mut [BoxedWidget],
    cx: &mut LayoutCx<'_>,
    constraints: Constraints,
    gap: f32,
    height: f32,
) -> (Size, Rect) {
    let child_c = Constraints {
        min_height: height,
        max_height: height,
        ..constraints
    };
    let mut sizes = Vec::new();
    let mut probe = LayoutCx {
        origin: Point::ZERO,
        theme: cx.theme,
        scale: cx.scale,
        safe_insets: sylumo_core::geometry::Insets::ZERO,
        ime_insets: sylumo_core::geometry::Insets::ZERO,
    };
    for child in children.iter_mut() {
        sizes.push(child.layout(&mut probe, child_c));
    }
    let mains: Vec<f32> = sizes.iter().map(|s| s.width).collect();
    let content_w: f32 = mains.iter().sum::<f32>() + gap * children.len().saturating_sub(1) as f32;
    let total_w = constraints.max_width.min(content_w.max(100.0));
    let offsets = flex_main_offsets(&mains, gap, total_w, Justify::Start);
    let mut x = cx.origin.x;
    for (i, child) in children.iter_mut().enumerate() {
        let ox = offsets.get(i).copied().unwrap_or(x) + x - cx.origin.x;
        let oy = cx.origin.y + align_cross(Align::Center, sizes[i].height, height);
        let mut child_cx = cx.child(Point::new(cx.origin.x + ox, oy));
        child.layout(&mut child_cx, Constraints::tight(sizes[i]));
        x += sizes[i].width + gap;
    }
    let size = constraints.constrain(Size::new(total_w, height));
    (size, Rect::new(cx.origin, size))
}

fn event_children(
    children: &mut [BoxedWidget],
    cx: &mut EventCx<'_>,
    event: &Event,
) -> EventResult {
    for child in children.iter_mut().rev() {
        if child.event(cx, event) == EventResult::Handled {
            return EventResult::Handled;
        }
    }
    EventResult::Ignored
}

pub struct Toolbar {
    id: WidgetId,
    children: Vec<BoxedWidget>,
    gap: f32,
    bounds: Rect,
}

impl Toolbar {
    pub fn new() -> Self {
        Self {
            id: next_id(),
            children: Vec::new(),
            gap: 8.0,
            bounds: Rect::ZERO,
        }
    }

    pub fn gap(mut self, gap: f32) -> Self {
        self.gap = gap;
        self
    }

    pub fn child(mut self, child: impl Widget + 'static) -> Self {
        self.children.push(Box::new(child));
        self
    }
}

impl Default for Toolbar {
    fn default() -> Self {
        Self::new()
    }
}

impl Widget for Toolbar {
    fn id(&self) -> WidgetId {
        self.id
    }

    fn layout(&mut self, cx: &mut LayoutCx<'_>, constraints: Constraints) -> Size {
        let h = cx.theme.spacing(5.0);
        let (size, bounds) = layout_bar(&mut self.children, cx, constraints, self.gap, h);
        self.bounds = bounds;
        size
    }

    fn paint(&self, cx: &PaintCx<'_>, painter: &mut Painter) {
        let theme = cx.theme;
        painter.fill_rect(self.bounds, theme.bg_elevated);
        painter.stroke_rect(self.bounds, theme.border, theme.border_width);
        for child in &self.children {
            child.paint(cx, painter);
        }
    }

    fn event(&mut self, cx: &mut EventCx<'_>, event: &Event) -> EventResult {
        event_children(&mut self.children, cx, event)
    }

    fn bounds(&self) -> Rect {
        self.bounds
    }

    fn child_widgets(&self) -> Vec<&dyn Widget> {
        self.children.iter().map(|c| c.as_ref()).collect()
    }
}

/// Bottom status bar with an optional message.
pub struct StatusBar {
    id: WidgetId,
    message: String,
    children: Vec<BoxedWidget>,
    progress: Option<f32>,
    bounds: Rect,
}

impl StatusBar {
    pub fn new(message: impl Into<String>) -> Self {
        Self {
            id: next_id(),
            message: message.into(),
            children: Vec::new(),
            progress: None,
            bounds: Rect::ZERO,
        }
    }

    pub fn child(mut self, child: impl Widget + 'static) -> Self {
        self.children.push(Box::new(child));
        self
    }

    /// Show a thin progress indicator along the bottom edge (`0.0..=1.0`).
    pub fn progress(mut self, value: f32) -> Self {
        self.progress = Some(value.clamp(0.0, 1.0));
        self
    }

    /// Update or clear (`None`) the progress indicator.
    pub fn set_progress(&mut self, value: Option<f32>) {
        self.progress = value.map(|v| v.clamp(0.0, 1.0));
    }

    pub fn progress_value(&self) -> Option<f32> {
        self.progress
    }

    pub fn set_message(&mut self, message: impl Into<String>) {
        self.message = message.into();
    }
}

impl Widget for StatusBar {
    fn id(&self) -> WidgetId {
        self.id
    }

    fn layout(&mut self, cx: &mut LayoutCx<'_>, constraints: Constraints) -> Size {
        let h = 24.0;
        let (size, bounds) = layout_bar(&mut self.children, cx, constraints, 12.0, h);
        self.bounds = bounds;
        size
    }

    fn paint(&self, cx: &PaintCx<'_>, painter: &mut Painter) {
        let theme = cx.theme;
        painter.fill_rect(self.bounds, theme.bg_elevated);
        painter.line(
            Point::new(self.bounds.left(), self.bounds.top()),
            Point::new(self.bounds.right(), self.bounds.top()),
            theme.border,
        );
        painter.text(
            Point::new(self.bounds.left() + 10.0, self.bounds.top() + 5.0),
            TextRun::new(&self.message, 0.85),
            theme.fg_muted,
        );
        for child in &self.children {
            child.paint(cx, painter);
        }
        if let Some(p) = self.progress {
            let h = 3.0;
            let track = Rect::from_xywh(
                self.bounds.left(),
                self.bounds.bottom() - h,
                self.bounds.width(),
                h,
            );
            painter.fill_rect(track, theme.border);
            if p > 0.0 {
                let fill = Rect::from_xywh(track.left(), track.top(), track.width() * p, h);
                painter.fill_rect(fill, theme.accent);
            }
        }
    }

    fn event(&mut self, cx: &mut EventCx<'_>, event: &Event) -> EventResult {
        event_children(&mut self.children, cx, event)
    }

    fn bounds(&self) -> Rect {
        self.bounds
    }

    fn semantics(&self) -> Option<Semantics> {
        let mut s = Semantics::new(Role::Status, self.message.clone());
        if let Some(p) = self.progress {
            s = s.with_value(format!("{}%", (p * 100.0).round() as i32));
        }
        Some(s)
    }

    fn child_widgets(&self) -> Vec<&dyn Widget> {
        self.children.iter().map(|c| c.as_ref()).collect()
    }
}

/// Top app bar with a title and trailing actions.
pub struct AppBar {
    id: WidgetId,
    title: String,
    actions: Vec<BoxedWidget>,
    bounds: Rect,
    title_bounds: Rect,
    back_bounds: Rect,
    show_back: bool,
    on_back: Option<Box<dyn FnMut(&mut EventCx<'_>)>>,
}

impl AppBar {
    pub fn new(title: impl Into<String>) -> Self {
        Self {
            id: next_id(),
            title: title.into(),
            actions: Vec::new(),
            bounds: Rect::ZERO,
            title_bounds: Rect::ZERO,
            back_bounds: Rect::ZERO,
            show_back: false,
            on_back: None,
        }
    }

    pub fn action(mut self, child: impl Widget + 'static) -> Self {
        self.actions.push(Box::new(child));
        self
    }

    /// Shows a leading back control. System [`Event::Back`] stays with [`crate::widget::Router`].
    pub fn on_back(mut self, f: impl FnMut(&mut EventCx<'_>) + 'static) -> Self {
        self.show_back = true;
        self.on_back = Some(Box::new(f));
        self
    }
}

impl Widget for AppBar {
    fn id(&self) -> WidgetId {
        self.id
    }

    fn layout(&mut self, cx: &mut LayoutCx<'_>, constraints: Constraints) -> Size {
        let h = cx
            .theme
            .control_height(sylumo_core::style::ControlSize::Lg)
            .max(if cx.theme.density == sylumo_core::style::Density::Touch {
                56.0
            } else {
                40.0
            });
        let w = Constraints::finite_max(constraints.max_width, 800.0);
        let size = constraints.constrain(Size::new(w, h));
        self.bounds = Rect::new(cx.origin, size);
        let title_x = if self.show_back { 48.0 } else { 12.0 };
        self.back_bounds = Rect::from_xywh(cx.origin.x, cx.origin.y, 44.0, h);
        self.title_bounds = Rect::from_xywh(cx.origin.x + title_x, cx.origin.y, w * 0.5, h);
        let action_w = (w * 0.4).min(200.0);
        let ax = self.bounds.right() - action_w - 8.0;
        let mut probe = LayoutCx {
            origin: Point::ZERO,
            theme: cx.theme,
            scale: cx.scale,
            safe_insets: sylumo_core::geometry::Insets::ZERO,
            ime_insets: sylumo_core::geometry::Insets::ZERO,
        };
        let mut x = ax;
        for action in self.actions.iter_mut() {
            let s = action.layout(&mut probe, Constraints::loose(Size::new(action_w, h)));
            let mut ccx = cx.child(Point::new(x, cx.origin.y + (h - s.height) / 2.0));
            action.layout(&mut ccx, Constraints::tight(s));
            x += s.width + 8.0;
        }
        size
    }

    fn paint(&self, cx: &PaintCx<'_>, painter: &mut Painter) {
        let theme = cx.theme;
        painter.fill_rect(self.bounds, theme.accent);
        if self.show_back {
            painter.text(
                Point::new(
                    self.back_bounds.left() + 14.0,
                    self.back_bounds.top() + 14.0,
                ),
                TextRun::new("<", 1.2),
                theme.accent_fg,
            );
        }
        painter.text(
            Point::new(
                self.title_bounds.left(),
                self.title_bounds.top() + (self.bounds.height() - 16.0) * 0.5,
            ),
            TextRun::new(&self.title, 1.1),
            theme.accent_fg,
        );
        for a in &self.actions {
            a.paint(cx, painter);
        }
    }

    fn event(&mut self, cx: &mut EventCx<'_>, event: &Event) -> EventResult {
        if self.show_back
            && let Event::PointerDown { pos, button, .. } = event
            && *button == crate::event::MouseButton::Left
            && self.back_bounds.contains(*pos)
        {
            if let Some(cb) = self.on_back.as_mut() {
                cb(cx);
            }
            cx.request_redraw();
            return EventResult::Handled;
        }
        event_children(&mut self.actions, cx, event)
    }

    fn bounds(&self) -> Rect {
        self.bounds
    }

    fn child_widgets(&self) -> Vec<&dyn Widget> {
        self.actions.iter().map(|c| c.as_ref()).collect()
    }

    fn semantics(&self) -> Option<Semantics> {
        Some(Semantics::new(Role::Heading, self.title.clone()))
    }
}
