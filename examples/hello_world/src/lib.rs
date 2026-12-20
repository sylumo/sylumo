//! Shared UI for the hello_world application.

use sylumo::prelude::*;

/// Desktop window content.
pub fn desktop_root() -> impl Widget {
    Center::new(
        Column::new()
            .gap(12.0)
            .align(Align::Center)
            .child(Label::new("Hello, hello_world!").scale(2.0))
            .child(Label::new("Simple Sylumo application")),
    )
}

/// Phone surface content.
pub fn mobile_root() -> impl Widget {
    SafeArea::new(KeyboardAvoiding::new(Center::new(
        Label::new("Hello, hello_world!").scale(2.0),
    )))
}

sylumo::app!(desktop_root, mobile_root);
