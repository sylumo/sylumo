//! Tabs - including closable editor-style tabs.

use sylumo::prelude::*;
use sylumo::style::TypeScale;

pub fn run() -> sylumo::Result<()> {
    let simple = Tabs::new()
        .tab("Overview", Label::new("Overview content"))
        .tab("Metrics", Label::new("Metrics content"))
        .tab("Logs", Label::new("Logs content"));

    let closable = Tabs::new()
        .closable(true)
        .tab("main.rs", Label::new("fn main() {}"))
        .tab("lib.rs", Label::new("pub mod widget;"))
        .tab("Cargo.toml", Label::new("[package]"))
        .on_close(|_index, _cx| true);

    let root = Padding::all(16.0).child(
        Column::new()
            .gap(16.0)
            .child(Heading::new("Tabs").scale(TypeScale::Title))
            .child(Label::new("Standard"))
            .child(simple)
            .child(Separator::horizontal())
            .child(Label::new("Closable"))
            .child(closable),
    );

    Application::new()?
        .theme(Theme::util_dark())
        .window(WindowOptions::new("sylumo - tabs").size(Size::new(560.0, 360.0)))
        .run(root)
}
