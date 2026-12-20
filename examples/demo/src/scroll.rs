//! ScrollView example.

use sylumo::prelude::*;

pub fn run() -> sylumo::Result<()> {
    let mut col = Column::new().gap(8.0);
    for i in 1..=40 {
        col.add(Label::new(format!("Row {i} - scroll me")));
    }

    let root = Padding::all(12.0).child(
        Column::new()
            .gap(8.0)
            .child(Label::new("ScrollView").scale(2.0))
            .child(SizedBox::exact(400.0, 320.0).child(ScrollView::new(col))),
    );

    Application::new()?
        .window(WindowOptions::new("sylumo - scroll").size(Size::new(440.0, 400.0)))
        .run(root)
}
