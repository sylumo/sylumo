//! Settings screen.

use crate::state::{Route, Shared};
use sylumo::prelude::*;

pub fn view(state: Shared) -> impl Widget {
    Center::new(
        Column::new()
            .gap(12.0)
            .align(Align::Center)
            .child(Heading::new("Settings").scale(TypeScale::Title))
            .child(Label::new("Add application options here."))
            .child(Button::new("Home").on_click(move |_| {
                state.borrow_mut().request(Route::Home);
            })),
    )
}
