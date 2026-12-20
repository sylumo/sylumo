//! Widget gallery.

use sylumo::prelude::*;

pub fn run() -> sylumo::Result<()> {
    let root = Padding::all(16.0).child(
        Column::new()
            .gap(12.0)
            .child(Label::new("sylumo gallery").scale(2.0))
            .child(Separator::horizontal())
            .child(Label::new("Buttons & toggles"))
            .child(
                Row::new()
                    .gap(8.0)
                    .align(Align::Center)
                    .child(Button::new("Primary"))
                    .child(Toggle::new(true))
                    .child(Checkbox::new("Option A").checked(true)),
            )
            .child(Label::new("Slider & progress"))
            .child(Slider::new(0.4).range(0.0, 1.0))
            .child(ProgressBar::new(0.65))
            .child(Label::new("Text input"))
            .child(TextInput::new().placeholder("Type here...").with_text(""))
            .child(Separator::horizontal())
            .child(Label::new("List (virtualized)"))
            .child(
                SizedBox::exact(280.0, 100.0)
                    .child(List::new((1..=50).map(|i| format!("Row {i}")))),
            )
            .child(
                Row::new()
                    .gap(8.0)
                    .child(
                        ColoredBox::new(Color::from_rgb(239, 68, 68))
                            .with_size(Size::new(40.0, 40.0)),
                    )
                    .child(
                        ColoredBox::new(Color::from_rgb(34, 197, 94))
                            .with_size(Size::new(40.0, 40.0)),
                    )
                    .child(
                        ColoredBox::new(Color::from_rgb(59, 130, 246))
                            .with_size(Size::new(40.0, 40.0)),
                    ),
            )
            .child(
                Label::new("Also: dialog / list_menu / anim / immediate examples")
                    .color(Color::from_rgb(120, 128, 140)),
            ),
    );

    Application::new()?
        .window(WindowOptions::new("sylumo - gallery").size(Size::new(480.0, 520.0)))
        .run(root)
}
