//! Text surfaces: Heading, Label, CodeBlock, InlineCode, Kbd, EditableLabel, DescriptionList.

use sylumo::prelude::*;
use sylumo::style::TypeScale;
use sylumo::widget::{CodeBlock, DescriptionList, EditableLabel, InlineCode, Kbd};

pub fn run() -> sylumo::Result<()> {
    let root = ScrollView::new(
        Padding::all(16.0).child(
            Column::new()
                .gap(12.0)
                .child(Heading::new("Text").scale(TypeScale::Display))
                .child(Label::new(
                    "Code, keys, editable labels, description lists.",
                ))
                .child(Separator::horizontal())
                .child(Heading::new("Inline").scale(TypeScale::Title))
                .child(
                    Row::new()
                        .gap(8.0)
                        .align(Align::Center)
                        .child(Label::new("Run"))
                        .child(InlineCode::new("cargo run --example hello"))
                        .child(Label::new("or press"))
                        .child(Kbd::new("Ctrl"))
                        .child(Kbd::new("K")),
                )
                .child(Heading::new("Code block").scale(TypeScale::Title))
                .child(CodeBlock::new(
                    "fn main() {\n    println!(\"hello, sylumo\");\n}",
                ))
                .child(Heading::new("Editable label").scale(TypeScale::Title))
                .child(
                    EditableLabel::new("Double-click to edit").on_commit(|_text, cx| {
                        cx.request_redraw();
                    }),
                )
                .child(Heading::new("Description list").scale(TypeScale::Title))
                .child(DescriptionList::new([
                    ("Name", "sylumo"),
                    ("Version", "0.1.0-alpha"),
                    ("License", "MIT"),
                ])),
        ),
    );

    Application::new()?
        .theme(Theme::util_dark())
        .window(WindowOptions::new("sylumo - text").size(Size::new(520.0, 560.0)))
        .run(root)
}
