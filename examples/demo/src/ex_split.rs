//! SplitPane - resizable horizontal / vertical panes.

use sylumo::prelude::*;
use sylumo::style::TypeScale;
use sylumo::widget::Panel;

pub fn run() -> sylumo::Result<()> {
    let left = Panel::new().child(
        Padding::all(12.0).child(
            Column::new()
                .gap(8.0)
                .child(Heading::new("Left").scale(TypeScale::Title))
                .child(Label::new("Drag the divider.")),
        ),
    );
    let right = Panel::new().child(
        Padding::all(12.0).child(
            Column::new()
                .gap(8.0)
                .child(Heading::new("Right").scale(TypeScale::Title))
                .child(Label::new("Second pane content.")),
        ),
    );

    let top = SplitPane::horizontal(left, right).ratio(0.4);

    let bottom = Panel::new()
        .child(Padding::all(12.0).child(Label::new("Bottom pane (vertical split below).")));

    let root = Padding::all(8.0).child(
        Column::new()
            .gap(8.0)
            .child(Heading::new("SplitPane").scale(TypeScale::Title))
            .child(
                SizedBox::exact(640.0, 360.0).child(SplitPane::vertical(top, bottom).ratio(0.7)),
            ),
    );

    Application::new()?
        .theme(Theme::util_dark())
        .window(WindowOptions::new("sylumo - split").size(Size::new(700.0, 480.0)))
        .run(root)
}
