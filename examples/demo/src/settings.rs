//! Settings-style form with sidebar navigation.

use sylumo::prelude::*;
use sylumo::style::TypeScale;
use sylumo::widget::{
    Button, Card, Checkbox, Column, FormField, Heading, Label, NavItem, NavList, NumberInput,
    Padding, Row, Select, Separator, Sidebar, TextInput, Toggle, Variant,
};

pub fn run() -> sylumo::Result<()> {
    let nav = NavList::new()
        .item(NavItem::new("General"))
        .item(NavItem::new("Appearance"))
        .item(NavItem::new("Privacy"));

    let form = Card::new().child(
        Column::new()
            .gap(12.0)
            .child(Heading::new("General").scale(TypeScale::Title))
            .child(FormField::new("Display name").child(TextInput::new().with_text("Operator")))
            .child(FormField::new("Language").child(Select::new(["English", "Русский", "العربية"])))
            .child(FormField::new("Font size").child(NumberInput::new(13.0).range(10.0, 24.0)))
            .child(Checkbox::new("Launch at login"))
            .child(
                Row::new()
                    .gap(8.0)
                    .child(Label::new("Compact density"))
                    .child(Toggle::new(false)),
            )
            .child(Separator::horizontal())
            .child(Button::new("Save").variant(Variant::Primary)),
    );

    let root = Padding::all(12.0).child(
        Row::new()
            .gap(16.0)
            .child(Sidebar::new(200.0).child(nav))
            .child(form),
    );

    Application::new()?
        .theme(Theme::util_dark())
        .window(WindowOptions::new("sylumo - settings").size(Size::new(720.0, 480.0)))
        .run(root)
}
