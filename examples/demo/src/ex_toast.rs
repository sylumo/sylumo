//! ToastQueue + NotificationCenter - toasts and a notification center.

use std::sync::atomic::{AtomicU64, Ordering};
use sylumo::event::{Event, EventCx, EventResult, MouseButton};
use sylumo::geometry::{Point, Rect, Size};
use sylumo::layout::{Constraints, LayoutCx};
use sylumo::paint::{PaintCx, Painter};
use sylumo::prelude::*;
use sylumo::style::Intent;
use sylumo::text::TextRun;
use sylumo::util::WidgetId;
use sylumo::widget::{Notification, Toast, ToastQueue, Widget};

static NEXT: AtomicU64 = AtomicU64::new(50_000);

struct App {
    id: WidgetId,
    toast_btn: Rect,
    notify_btn: Rect,
    toasts: ToastQueue,
    notifications: NotificationCenter,
    bounds: Rect,
}

impl App {
    fn new() -> Self {
        let mut notifications = NotificationCenter::new();
        notifications.set_open(true);
        Self {
            id: WidgetId(NEXT.fetch_add(1, Ordering::Relaxed)),
            toast_btn: Rect::ZERO,
            notify_btn: Rect::ZERO,
            toasts: ToastQueue::new(),
            notifications,
            bounds: Rect::ZERO,
        }
    }
}

impl Widget for App {
    fn id(&self) -> WidgetId {
        self.id
    }

    fn layout(&mut self, cx: &mut LayoutCx<'_>, constraints: Constraints) -> Size {
        let size = constraints.constrain(Size::new(constraints.max_width, constraints.max_height));
        self.bounds = Rect::new(cx.origin, size);
        self.toast_btn = Rect::from_xywh(cx.origin.x + 24.0, cx.origin.y + 72.0, 140.0, 32.0);
        self.notify_btn = Rect::from_xywh(cx.origin.x + 180.0, cx.origin.y + 72.0, 160.0, 32.0);

        let toast_origin = Point::new(cx.origin.x + size.width - 300.0, cx.origin.y + 16.0);
        let mut tcx = cx.child(toast_origin);
        let _ = self.toasts.layout(&mut tcx, Constraints::unbounded());

        let notif_origin = Point::new(cx.origin.x + size.width - 300.0, cx.origin.y + 200.0);
        let mut ncx = cx.child(notif_origin);
        let _ = self
            .notifications
            .layout(&mut ncx, Constraints::unbounded());
        size
    }

    fn paint(&self, cx: &PaintCx<'_>, painter: &mut Painter) {
        painter.text(
            Point::new(self.bounds.left() + 24.0, self.bounds.top() + 24.0),
            TextRun::new("Toast & notifications", 1.6),
            cx.theme.foreground,
        );
        for (r, label) in [
            (self.toast_btn, "Push toast"),
            (self.notify_btn, "Push notification"),
        ] {
            painter.fill_rounded_rect(r, 4.0, cx.theme.accent);
            painter.text(
                Point::new(r.left() + 14.0, r.top() + 10.0),
                TextRun::new(label, 1.0),
                Color::WHITE,
            );
        }
        self.toasts.paint(cx, painter);
        self.notifications.paint(cx, painter);
    }

    fn event(&mut self, cx: &mut EventCx<'_>, event: &Event) -> EventResult {
        if let Event::PointerDown {
            pos,
            button: MouseButton::Left,
            ..
        } = event
        {
            if self.toast_btn.contains(*pos) {
                self.toasts
                    .push(Toast::new("Saved").intent(Intent::Success));
                cx.request_redraw();
                return EventResult::Handled;
            }
            if self.notify_btn.contains(*pos) {
                self.notifications
                    .push(Notification::new("Build finished", "exit code 0"));
                self.notifications.set_open(true);
                cx.request_redraw();
                return EventResult::Handled;
            }
        }
        self.toasts
            .event(cx, event)
            .or(self.notifications.event(cx, event))
    }

    fn bounds(&self) -> Rect {
        self.bounds
    }
}

pub fn run() -> sylumo::Result<()> {
    Application::new()?
        .theme(Theme::util_dark())
        .window(WindowOptions::new("sylumo - toast").size(Size::new(640.0, 420.0)))
        .run(App::new())
}
