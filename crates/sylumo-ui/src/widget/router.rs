//! Simple multi-page router for desktop applications.

use crate::event::{Event, EventCx, EventResult};
use crate::paint::{PaintCx, Painter};
use crate::widget::basics::next_id;
use crate::widget::{BoxedWidget, Widget};
use std::collections::HashMap;
use sylumo_core::geometry::{Rect, Size};
use sylumo_core::util::WidgetId;
use sylumo_draw::layout::{Constraints, LayoutCx};

/// Named page router with one active child.
pub struct Router {
    id: WidgetId,
    pages: HashMap<String, BoxedWidget>,
    active: String,
    history: Vec<String>,
    bounds: Rect,
    on_navigate: Option<Box<dyn FnMut(&str, &mut EventCx<'_>)>>,
}

impl Router {
    /// Create a router with the initial route name. Add the page later.
    pub fn new(initial: impl Into<String>) -> Self {
        Self {
            id: next_id(),
            pages: HashMap::new(),
            active: initial.into(),
            history: Vec::new(),
            bounds: Rect::ZERO,
            on_navigate: None,
        }
    }

    pub fn page(mut self, name: impl Into<String>, child: impl Widget + 'static) -> Self {
        self.pages.insert(name.into(), Box::new(child));
        self
    }

    pub fn on_navigate(mut self, f: impl FnMut(&str, &mut EventCx<'_>) + 'static) -> Self {
        self.on_navigate = Some(Box::new(f));
        self
    }

    pub fn active(&self) -> &str {
        &self.active
    }

    pub fn navigate(&mut self, name: impl Into<String>, cx: &mut EventCx<'_>) {
        let name = name.into();
        if self.pages.contains_key(&name) && name != self.active {
            self.history.push(self.active.clone());
            self.active = name.clone();
            if let Some(cb) = self.on_navigate.as_mut() {
                cb(&name, cx);
            }
            cx.request_redraw();
        }
    }

    /// Returns to the previous route. Returns `true` when a route was popped.
    pub fn pop(&mut self, cx: &mut EventCx<'_>) -> bool {
        let Some(prev) = self.history.pop() else {
            return false;
        };
        self.active = prev.clone();
        if let Some(cb) = self.on_navigate.as_mut() {
            cb(&prev, cx);
        }
        cx.request_redraw();
        true
    }

    pub fn set_active(&mut self, name: impl Into<String>) {
        let name = name.into();
        if self.pages.contains_key(&name) {
            self.active = name;
        }
    }
}

impl Widget for Router {
    fn id(&self) -> WidgetId {
        self.id
    }

    fn layout(&mut self, cx: &mut LayoutCx<'_>, constraints: Constraints) -> Size {
        let size = constraints.constrain(Size::new(constraints.max_width, constraints.max_height));
        self.bounds = Rect::new(cx.origin, size);
        if let Some(page) = self.pages.get_mut(&self.active) {
            let mut ccx = cx.child(cx.origin);
            let _ = page.layout(&mut ccx, Constraints::tight(size));
        }
        size
    }

    fn paint(&self, cx: &PaintCx<'_>, painter: &mut Painter) {
        if let Some(page) = self.pages.get(&self.active) {
            page.paint(cx, painter);
        }
    }

    fn event(&mut self, cx: &mut EventCx<'_>, event: &Event) -> EventResult {
        if let Some(page) = self.pages.get_mut(&self.active) {
            let result = page.event(cx, event);
            if result == EventResult::Handled {
                return result;
            }
        }
        if matches!(event, Event::Back) && self.pop(cx) {
            return EventResult::Handled;
        }
        EventResult::Ignored
    }

    fn bounds(&self) -> Rect {
        self.bounds
    }

    fn child_widgets(&self) -> Vec<&dyn Widget> {
        self.pages
            .get(&self.active)
            .map(|p| vec![p.as_ref()])
            .unwrap_or_default()
    }
}
