//! Home screen.

use crate::state::{Route, Shared};
use sylumo::prelude::*;

pub fn view(state: Shared) -> impl Widget {
    Center::new(
        Column::new()
            .gap(12.0)
            .align(Align::Center)
            .child(Label::new("Hello, {{name}}!").scale(2.0))
            .child(Label::new("Sylumo application skeleton"))
            .child(Button::new("Settings").on_click(move |_| {
                state.borrow_mut().request(Route::Settings);
            })),
    )
}
