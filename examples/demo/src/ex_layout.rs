//! Layout: Column/Row/Grid/Stack, Padding, Center, SizedBox, Expand, Card, Panel, Section, Accordion.

use sylumo::prelude::*;
use sylumo::style::TypeScale;
use sylumo::widget::{Accordion, Card, Expand, Grid, ListTile, Panel, Section, Spacer, Stack};

pub fn run() -> sylumo::Result<()> {
    let root = ScrollView::new(
        Padding::all(16.0).child(
            Column::new()
                .gap(12.0)
                .child(Heading::new("Layout").scale(TypeScale::Display))
                .child(Label::new("Containers and composition primitives."))
                .child(Separator::horizontal())
                .child(Heading::new("Row / Column / Spacer").scale(TypeScale::Title))
                .child(
                    Row::new()
                        .gap(8.0)
                        .child(
                            ColoredBox::new(Color::from_rgb(59, 130, 246))
                                .with_size(Size::new(40.0, 40.0)),
                        )
                        .child(Spacer::w(24.0))
                        .child(
                            ColoredBox::new(Color::from_rgb(34, 197, 94))
                                .with_size(Size::new(40.0, 40.0)),
                        )
                        .child(
                            ColoredBox::new(Color::from_rgb(239, 68, 68))
                                .with_size(Size::new(40.0, 40.0)),
                        ),
                )
                .child(Heading::new("Grid (3 cols)").scale(TypeScale::Title))
                .child(
                    Grid::new(3)
                        .gap(8.0)
                        .child(Button::new("A"))
                        .child(Button::new("B"))
                        .child(Button::new("C"))
                        .child(Button::new("D"))
                        .child(Button::new("E"))
                        .child(Button::new("F")),
                )
                .child(Heading::new("Stack").scale(TypeScale::Title))
                .child(
                    SizedBox::exact(200.0, 80.0).child(
                        Stack::new()
                            .child(
                                ColoredBox::new(Color::from_rgb(226, 232, 240))
                                    .with_size(Size::new(200.0, 80.0)),
                            )
                            .child(Center::new(Label::new("stacked"))),
                    ),
                )
                .child(Heading::new("Card / Panel / Section").scale(TypeScale::Title))
                .child(
                    Card::new().child(
                        Column::new()
                            .gap(8.0)
                            .child(ListTile::new("List tile", "Secondary line"))
                            .child(Label::new("Card body")),
                    ),
                )
                .child(Panel::new().child(Label::new("Panel surface")))
                .child(Section::new("Section title").child(Label::new("Section body")))
                .child(Heading::new("Accordion").scale(TypeScale::Title))
                .child(
                    Accordion::new()
                        .section("Details", Label::new("Hidden until expanded."))
                        .section("Advanced", Label::new("More options live here.")),
                )
                .child(Heading::new("Expand").scale(TypeScale::Title))
                .child(
                    SizedBox::exact(400.0, 48.0)
                        .child(Expand::new(ColoredBox::new(Color::from_rgb(148, 163, 184)))),
                ),
        ),
    );

    Application::new()?
        .theme(Theme::util_dark())
        .window(WindowOptions::new("sylumo - layout").size(Size::new(520.0, 720.0)))
        .run(root)
}
