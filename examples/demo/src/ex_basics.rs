//! Basics: Label, Heading, Text, Icon, Avatar, Badge/Chip/Tag, Link, Spacer, Separator.

use sylumo::prelude::*;
use sylumo::style::{Intent, TypeScale};
use sylumo::widget::{Avatar, Chip, Empty, Icon, IconName, Link, Spacer, Tag, Text};

pub fn run() -> sylumo::Result<()> {
    let root = ScrollView::new(
        Padding::all(16.0).child(
            Column::new()
                .gap(12.0)
                .child(Heading::new("Basics").scale(TypeScale::Display))
                .child(Label::new("Typography & small chrome pieces."))
                .child(Separator::horizontal())
                .child(Heading::new("Heading / Label / Text").scale(TypeScale::Title))
                .child(Label::new("Label - primary reading text").scale(1.1))
                .child(Text::new("Text - quieter body copy").color(Color::from_rgb(100, 110, 120)))
                .child(Spacer::h(8.0))
                .child(Heading::new("Icon & Avatar").scale(TypeScale::Title))
                .child(
                    Row::new()
                        .gap(12.0)
                        .align(Align::Center)
                        .child(Icon::new(IconName::Check, 20.0))
                        .child(Icon::new(IconName::Settings, 20.0))
                        .child(Icon::new(IconName::Search, 20.0))
                        .child(Avatar::new("Ada Lovelace", 32.0))
                        .child(Avatar::new("Grace Hopper", 32.0)),
                )
                .child(Heading::new("Badge / Tag / Chip").scale(TypeScale::Title))
                .child(
                    Row::new()
                        .gap(8.0)
                        .child(Badge::new("12").intent(Intent::Accent))
                        .child(Tag::new("beta"))
                        .child(Chip::new("filter: open")),
                )
                .child(Heading::new("Link").scale(TypeScale::Title))
                .child(Link::new("Open documentation").on_click(|cx| cx.request_redraw()))
                .child(Empty::new()),
        ),
    );

    Application::new()?
        .theme(Theme::util_dark())
        .window(WindowOptions::new("sylumo - basics").size(Size::new(480.0, 520.0)))
        .run(root)
}
