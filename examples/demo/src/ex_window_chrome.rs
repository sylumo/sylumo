//! WindowChrome - client-side title bar with close.

use sylumo::prelude::*;
use sylumo::style::TypeScale;

pub fn run() -> sylumo::Result<()> {
    let chrome = WindowChrome::new("Document - untitled")
        .closable(true)
        .on_close(|cx| cx.quit_app())
        .action(Button::new("Share").variant(Variant::Secondary))
        .content(
            Padding::all(16.0).child(
                Column::new()
                    .gap(8.0)
                    .child(Heading::new("WindowChrome").scale(TypeScale::Title))
                    .child(Label::new("Client-side title bar. Click * to quit.")),
            ),
        );

    Application::new()?
        .theme(Theme::util_dark())
        .window(WindowOptions::new("sylumo - window chrome").size(Size::new(520.0, 320.0)))
        .run(chrome)
}
