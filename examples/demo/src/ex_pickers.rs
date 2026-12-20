//! Pickers: DatePicker, TimePicker, ColorPicker, ColorSwatch, FilePicker, DropZone.

use sylumo::prelude::*;
use sylumo::style::TypeScale;
use sylumo::widget::{ColorPicker, ColorSwatch, DropZone, FilePicker, TimePicker};

pub fn run() -> sylumo::Result<()> {
    let root = ScrollView::new(
        Padding::all(16.0).child(
            Column::new()
                .gap(14.0)
                .child(Heading::new("Pickers").scale(TypeScale::Display))
                .child(Label::new("Date, time, color, and file selection."))
                .child(Separator::horizontal())
                .child(Heading::new("Date & time").scale(TypeScale::Title))
                .child(
                    Row::new()
                        .gap(16.0)
                        .child(DatePicker::new(2026, 11, 15))
                        .child(TimePicker::new(9, 30)),
                )
                .child(Heading::new("Color").scale(TypeScale::Title))
                .child(
                    Row::new()
                        .gap(12.0)
                        .align(Align::Center)
                        .child(ColorSwatch::new(Color::from_rgb(37, 99, 235)))
                        .child(ColorPicker::new("#2563EB")),
                )
                .child(Heading::new("Files").scale(TypeScale::Title))
                .child(FilePicker::new("Choose file...").suggestions([
                    "/tmp/notes.txt",
                    "/home/user/todo.md",
                    "./Cargo.toml",
                ]))
                .child(DropZone::new("Drop a path here")),
        ),
    );

    Application::new()?
        .theme(Theme::util_dark())
        .window(WindowOptions::new("sylumo - pickers").size(Size::new(560.0, 520.0)))
        .run(root)
}
