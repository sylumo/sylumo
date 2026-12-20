//! MenuBar - menus, accelerators, nested items.

use sylumo::prelude::*;
use sylumo::style::TypeScale;
use sylumo::widget::MenuBarItem;

pub fn run() -> sylumo::Result<()> {
    let bar = MenuBar::new()
        .menu(
            "File",
            vec![
                MenuBarItem::new("New").accel("Ctrl+N").action(1),
                MenuBarItem::new("Open...").accel("Ctrl+O").action(2),
                MenuBarItem::new("Recent").submenu(vec![
                    MenuBarItem::new("notes.txt").action(10),
                    MenuBarItem::new("todo.md").action(11),
                ]),
                MenuBarItem::new("Quit").accel("Ctrl+Q").action(3),
            ],
        )
        .menu(
            "Edit",
            vec![
                MenuBarItem::new("Undo").accel("Ctrl+Z").action(20),
                MenuBarItem::new("Redo").accel("Ctrl+Shift+Z").action(21),
            ],
        )
        .menu(
            "View",
            vec![MenuBarItem::new("Word wrap").checked(true).action(30)],
        )
        .on_action(|id, cx| {
            if id == 3 {
                cx.quit_app();
            }
            cx.request_redraw();
        });

    let root = Column::new().child(bar).child(
        Padding::all(16.0).child(
            Column::new()
                .gap(8.0)
                .child(Heading::new("MenuBar").scale(TypeScale::Title))
                .child(Label::new(
                    "Open File -> Quit to exit. Nested Recent submenu works.",
                )),
        ),
    );

    Application::new()?
        .theme(Theme::util_dark())
        .window(WindowOptions::new("sylumo - menubar").size(Size::new(520.0, 280.0)))
        .run(root)
}
