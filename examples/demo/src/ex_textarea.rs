//! TextArea - multiline editing with a placeholder.

use sylumo::prelude::*;
use sylumo::style::TypeScale;
use sylumo::widget::TextArea;

pub fn run() -> sylumo::Result<()> {
    let area = TextArea::new()
        .rows(12)
        .placeholder("Write a note...")
        .with_text("Hello from TextArea.\n\nSupports multi-line editing.");

    let root = Padding::all(16.0).child(
        Column::new()
            .gap(12.0)
            .child(Heading::new("TextArea").scale(TypeScale::Title))
            .child(Label::new("Multi-line editor (caret, selection, undo)."))
            .child(SizedBox::exact(480.0, 280.0).child(area)),
    );

    Application::new()?
        .theme(Theme::util_dark())
        .window(WindowOptions::new("sylumo - textarea").size(Size::new(540.0, 420.0)))
        .run(root)
}
