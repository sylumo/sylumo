//! DataTable - typed rows with column accessors.

use sylumo::prelude::*;
use sylumo::style::TypeScale;

#[derive(Clone)]
struct Host {
    name: String,
    requests: u64,
    load: f32,
}

pub fn run() -> sylumo::Result<()> {
    let items: Vec<Host> = (1..=24)
        .map(|i| Host {
            name: format!("host-{i:02}"),
            requests: i as u64 * 12_345,
            load: (i as f32) * 0.031,
        })
        .collect();

    let table = DataTable::new()
        .column("Host", |h: &Host| h.name.clone())
        .numeric_column("Requests", |h: &Host| h.requests.to_string())
        .numeric_column("Load", |h: &Host| format!("{:.2}", h.load))
        .items(items)
        .multi_select(true);

    let root = Padding::all(16.0).child(
        Column::new()
            .gap(12.0)
            .child(Heading::new("DataTable").scale(TypeScale::Title))
            .child(Label::new(
                "Typed rows · click headers to sort · multi-select.",
            ))
            .child(table),
    );

    Application::new()?
        .theme(Theme::util_dark())
        .window(WindowOptions::new("sylumo - data table").size(Size::new(640.0, 480.0)))
        .run(root)
}
