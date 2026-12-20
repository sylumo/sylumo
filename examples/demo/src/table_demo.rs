//! Sortable table demo.

use sylumo::prelude::*;
use sylumo::style::TypeScale;
use sylumo::widget::{Column, Heading, Label, Padding, Table};

pub fn run() -> sylumo::Result<()> {
    let table = Table::new(["Package", "Version", "Status"]).rows(vec![
        vec!["sylumo".into(), "0.1.0-alpha".into(), "ok".into()],
        vec!["core".into(), "1.2.0".into(), "ok".into()],
        vec!["tools".into(), "0.9.1".into(), "warn".into()],
        vec!["net".into(), "2.0.0".into(), "ok".into()],
        vec!["draw".into(), "0.4.2".into(), "ok".into()],
    ]);

    let root = Padding::all(16.0).child(
        Column::new()
            .gap(12.0)
            .child(Heading::new("Packages").scale(TypeScale::Title))
            .child(Label::new("Click a column header to sort."))
            .child(table),
    );

    Application::new()?
        .theme(Theme::util_dark())
        .window(WindowOptions::new("sylumo - table").size(Size::new(640.0, 400.0)))
        .run(root)
}
