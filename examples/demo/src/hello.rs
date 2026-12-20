//! Hello window with a centered label.

use sylumo::prelude::*;

pub fn run() -> sylumo::Result<()> {
    Application::new()?
        .theme(Theme::util_dark())
        .window(WindowOptions::new("sylumo - hello").size(Size::new(420.0, 240.0)))
        .run(Center::new(
            Column::new()
                .gap(12.0)
                .align(Align::Center)
                .child(Label::new("Hello, sylumo!").scale(2.0))
                .child(
                    Label::new("Zero-dependency UI for Rust").color(Color::from_rgb(100, 110, 120)),
                ),
        ))
}
