//! CSS-like grid with a fixed column count.

use crate::event::{Event, EventCx, EventResult};
use crate::paint::{PaintCx, Painter};
use crate::widget::basics::next_id;
use crate::widget::{BoxedWidget, Widget};
use sylumo_core::geometry::{Point, Rect, Size};
use sylumo_core::util::WidgetId;
use sylumo_draw::layout::{Constraints, LayoutCx};

pub struct Grid {
    id: WidgetId,
    columns: usize,
    gap: f32,
    children: Vec<BoxedWidget>,
    bounds: Rect,
    child_bounds: Vec<Rect>,
}

impl Grid {
    pub fn new(columns: usize) -> Self {
        Self {
            id: next_id(),
            columns: columns.max(1),
            gap: 8.0,
            children: Vec::new(),
            bounds: Rect::ZERO,
            child_bounds: Vec::new(),
        }
    }

    pub fn gap(mut self, gap: f32) -> Self {
        self.gap = gap;
        self
    }

    /// Add a child, filling cells left to right, then top to bottom.
    pub fn child(mut self, child: impl Widget + 'static) -> Self {
        self.children.push(Box::new(child));
        self
    }

    pub fn add(&mut self, child: impl Widget + 'static) {
        self.children.push(Box::new(child));
    }
}

impl Widget for Grid {
    fn id(&self) -> WidgetId {
        self.id
    }

    fn layout(&mut self, cx: &mut LayoutCx<'_>, constraints: Constraints) -> Size {
        let cols = self.columns;
        let gap = self.gap;
        let max_w = if constraints.max_width.is_finite() {
            constraints.max_width
        } else {
            400.0
        };
        let cell_w = (max_w - gap * (cols.saturating_sub(1) as f32)) / cols as f32;
        let cell_c = Constraints::loose(Size::new(cell_w.max(0.0), f32::INFINITY));

        let mut probe = LayoutCx {
            origin: Point::ZERO,
            theme: cx.theme,
            scale: cx.scale,
            safe_insets: sylumo_core::geometry::Insets::ZERO,
            ime_insets: sylumo_core::geometry::Insets::ZERO,
        };
        let mut heights: Vec<f32> = Vec::with_capacity(self.children.len());
        for child in self.children.iter_mut() {
            heights.push(child.layout(&mut probe, cell_c).height);
        }

        let rows = self.children.len().div_ceil(cols);
        let mut row_heights = vec![0.0_f32; rows];
        for (i, h) in heights.iter().enumerate() {
            let r = i / cols;
            row_heights[r] = row_heights[r].max(*h);
        }

        let total_h: f32 = row_heights.iter().sum::<f32>() + gap * rows.saturating_sub(1) as f32;
        let size = constraints.constrain(Size::new(max_w, total_h));
        self.bounds = Rect::new(cx.origin, size);
        self.child_bounds.clear();

        let mut y = cx.origin.y;
        for (row, &rh) in row_heights.iter().enumerate().take(rows) {
            let mut x = cx.origin.x;
            for col in 0..cols {
                let idx = row * cols + col;
                if idx >= self.children.len() {
                    break;
                }
                let r = Rect::from_xywh(x, y, cell_w, rh);
                self.child_bounds.push(r);
                let mut child_cx = cx.child(Point::new(x, y));
                let _ = self.children[idx]
                    .layout(&mut child_cx, Constraints::tight(Size::new(cell_w, rh)));
                x += cell_w + gap;
            }
            y += rh + gap;
        }
        size
    }

    fn paint(&self, cx: &PaintCx<'_>, painter: &mut Painter) {
        for child in &self.children {
            child.paint(cx, painter);
        }
    }

    fn event(&mut self, cx: &mut EventCx<'_>, event: &Event) -> EventResult {
        for child in self.children.iter_mut().rev() {
            if child.event(cx, event) == EventResult::Handled {
                return EventResult::Handled;
            }
        }
        EventResult::Ignored
    }

    fn bounds(&self) -> Rect {
        self.bounds
    }

    fn child_widgets(&self) -> Vec<&dyn Widget> {
        self.children.iter().map(|c| c.as_ref()).collect()
    }
}
