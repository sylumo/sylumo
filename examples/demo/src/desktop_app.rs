//! Reference desktop app: MenuBar + Router (settings / table) + Dialog + Form.

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::atomic::{AtomicU64, Ordering};
use sylumo::event::{Event, EventCx, EventResult};
use sylumo::geometry::{Point, Rect, Size};
use sylumo::layout::{Constraints, LayoutCx};
use sylumo::paint::{PaintCx, Painter};
use sylumo::prelude::*;
use sylumo::util::WidgetId;
use sylumo::widget::{
    Checkbox, DialogAction, FormField, MenuBarItem, Notification, Select, StatusBar, TextInput,
};

static NEXT_ID: AtomicU64 = AtomicU64::new(20_000);

const ACTION_SETTINGS: u32 = 1;
const ACTION_TABLE: u32 = 2;
const ACTION_ABOUT: u32 = 3;
const ACTION_QUIT: u32 = 4;
const ACTION_SAVE: u32 = 5;

const MENU_H: f32 = 28.0;
const STATUS_H: f32 = 24.0;

#[derive(Default)]
struct Intents {
    action: Option<u32>,
    status: Option<String>,
    notify: Option<(String, String)>,
}

type Shared = Rc<RefCell<Intents>>;

struct DesktopApp {
    id: WidgetId,
    menubar: MenuBar,
    router: Router,
    status: StatusBar,
    about: Dialog,
    notifications: NotificationCenter,
    intents: Shared,
    bounds: Rect,
}

fn settings_page(intents: &Shared) -> Form {
    let submit = intents.clone();
    let save = intents.clone();
    Form::new()
        .child(Heading::new("Settings").scale(TypeScale::Title))
        .child(FormField::new("Display name").child(TextInput::new().with_text("Operator")))
        .child(FormField::new("Language").child(Select::new(["English", "Русский", "العربية"])))
        .child(Checkbox::new("Launch at login"))
        .child(
            Button::new("Save")
                .variant(Variant::Primary)
                .on_click(move |_cx| {
                    save.borrow_mut().action = Some(ACTION_SAVE);
                }),
        )
        .on_submit(move |_cx| {
            submit.borrow_mut().action = Some(ACTION_SAVE);
        })
}

fn table_page() -> Table {
    let rows = (1..=200)
        .map(|i| {
            vec![
                format!("package-{i:03}"),
                format!("1.{}.{}", i % 7, i % 13),
                if i % 5 == 0 { "outdated" } else { "ok" }.to_string(),
            ]
        })
        .collect();
    Table::new(["Package", "Version", "Status"]).rows(rows)
}

impl DesktopApp {
    fn new() -> Self {
        let intents: Shared = Rc::default();

        let menu_intents = intents.clone();
        let menubar = MenuBar::new()
            .menu(
                "File",
                vec![
                    MenuBarItem::new("Save").accel("Ctrl+S").action(ACTION_SAVE),
                    MenuBarItem::new("Quit").accel("Ctrl+Q").action(ACTION_QUIT),
                ],
            )
            .menu(
                "View",
                vec![
                    MenuBarItem::new("Settings").action(ACTION_SETTINGS),
                    MenuBarItem::new("Packages").action(ACTION_TABLE),
                ],
            )
            .menu(
                "Help",
                vec![MenuBarItem::new("About sylumo").action(ACTION_ABOUT)],
            )
            .on_action(move |id, _cx| {
                menu_intents.borrow_mut().action = Some(id);
            });

        let router = Router::new("settings")
            .page("settings", settings_page(&intents))
            .page("table", table_page());

        let about = Dialog::new("About sylumo")
            .body(Label::new("sylumo - utilitarian GUI."))
            .actions(vec![DialogAction::new("Close").primary(true)]);

        Self {
            id: WidgetId(NEXT_ID.fetch_add(1, Ordering::Relaxed)),
            menubar,
            router,
            status: StatusBar::new("Ready"),
            about,
            notifications: NotificationCenter::new(),
            intents,
            bounds: Rect::ZERO,
        }
    }

    fn apply_intents(&mut self, cx: &mut EventCx<'_>) {
        let (action, status, notify) = {
            let mut i = self.intents.borrow_mut();
            (i.action.take(), i.status.take(), i.notify.take())
        };
        if let Some(action) = action {
            match action {
                ACTION_SETTINGS => {
                    self.router.navigate("settings", cx);
                    self.status.set_message("Settings");
                }
                ACTION_TABLE => {
                    self.router.navigate("table", cx);
                    self.status
                        .set_message("Packages - ↑/↓ select, Ctrl+C copies row");
                }
                ACTION_ABOUT => {
                    self.about.set_open(true);
                    cx.request_redraw();
                }
                ACTION_SAVE => {
                    self.status.set_message("Saved");
                    self.status.set_progress(Some(1.0));
                    self.notifications
                        .push(Notification::new("Settings saved", "All changes applied."));
                }
                ACTION_QUIT => cx.quit_app(),
                _ => {}
            }
            cx.request_redraw();
        }
        if let Some(s) = status {
            self.status.set_message(s);
            cx.request_redraw();
        }
        if let Some((title, body)) = notify {
            self.notifications.push(Notification::new(title, body));
            cx.request_redraw();
        }
    }
}

impl Widget for DesktopApp {
    fn id(&self) -> WidgetId {
        self.id
    }

    fn layout(&mut self, cx: &mut LayoutCx<'_>, constraints: Constraints) -> Size {
        let size = constraints.constrain(Size::new(constraints.max_width, constraints.max_height));
        self.bounds = Rect::new(cx.origin, size);

        let mut mcx = cx.child(cx.origin);
        self.menubar
            .layout(&mut mcx, Constraints::loose(Size::new(size.width, MENU_H)));

        let body_h = (size.height - MENU_H - STATUS_H).max(0.0);
        let mut rcx = cx.child(Point::new(cx.origin.x, cx.origin.y + MENU_H));
        self.router
            .layout(&mut rcx, Constraints::tight(Size::new(size.width, body_h)));

        let mut scx = cx.child(Point::new(
            cx.origin.x,
            cx.origin.y + size.height - STATUS_H,
        ));
        self.status.layout(
            &mut scx,
            Constraints::tight(Size::new(size.width, STATUS_H)),
        );

        let mut ncx = cx.child(cx.origin);
        self.notifications
            .layout(&mut ncx, Constraints::tight(size));
        let mut dcx = cx.child(cx.origin);
        self.about.layout(&mut dcx, Constraints::tight(size));
        size
    }

    fn paint(&self, cx: &PaintCx<'_>, painter: &mut Painter) {
        self.router.paint(cx, painter);
        self.status.paint(cx, painter);
        self.notifications.paint(cx, painter);
        self.menubar.paint(cx, painter);
        self.about.paint(cx, painter);
    }

    fn event(&mut self, cx: &mut EventCx<'_>, event: &Event) -> EventResult {
        let mut result = self.about.event(cx, event);
        if result == EventResult::Ignored {
            result = self.menubar.event(cx, event);
        }
        if result == EventResult::Ignored {
            result = self.notifications.event(cx, event);
        }
        if result == EventResult::Ignored {
            result = self.router.event(cx, event);
        }
        if result == EventResult::Ignored {
            result = self.status.event(cx, event);
        }
        self.apply_intents(cx);
        result
    }

    fn bounds(&self) -> Rect {
        self.bounds
    }

    fn child_widgets(&self) -> Vec<&dyn Widget> {
        vec![
            &self.menubar,
            &self.router,
            &self.status,
            &self.notifications,
            &self.about,
        ]
    }
}

pub fn run() -> sylumo::Result<()> {
    Application::new()?
        .theme(Theme::util_dark())
        .window(WindowOptions::new("sylumo - desktop app").size(Size::new(900.0, 600.0)))
        .run(DesktopApp::new())
}
