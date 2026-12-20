//! Virtualized list + context menu.

use sylumo::prelude::*;

pub fn run() -> sylumo::Result<()> {
    let items: Vec<String> = (1..=200).map(|i| format!("Item #{i}")).collect();
    let list = List::new(items).row_height(22.0);

    let root = Padding::all(12.0).child(
        Column::new()
            .gap(8.0)
            .child(Label::new("Right-click the list for a menu").scale(1.5))
            .child(
                SizedBox::exact(420.0, 320.0).child(
                    ContextMenu::new(
                        list,
                        vec![
                            MenuItem::action("Open"),
                            MenuItem::action("Rename"),
                            MenuItem::sep(),
                            MenuItem::action("Delete").disabled(),
                        ],
                    )
                    .on_select(|idx, cx| {
                        let _ = idx;
                        cx.request_redraw();
                    }),
                ),
            ),
    );

    Application::new()?
        .window(WindowOptions::new("sylumo - list + menu").size(Size::new(460.0, 420.0)))
        .run(root)
}
