//! Controls: Button, Checkbox, Toggle, Radio, Slider, RangeSlider, NumberInput, Select, SearchField.

use sylumo::prelude::*;
use sylumo::style::{ControlSize, TypeScale, Variant};
use sylumo::widget::{
    Checkbox, IconButton, IconName, NumberInput, RadioGroup, RangeSlider, SearchField, Toggle,
};

pub fn run() -> sylumo::Result<()> {
    let root = ScrollView::new(
        Padding::all(16.0).child(
            Column::new()
                .gap(12.0)
                .child(Heading::new("Controls").scale(TypeScale::Display))
                .child(Label::new("Interactive form controls in one place."))
                .child(Separator::horizontal())
                .child(Heading::new("Buttons").scale(TypeScale::Title))
                .child(
                    Row::new()
                        .gap(8.0)
                        .child(
                            Button::new("Primary")
                                .variant(Variant::Primary)
                                .size(ControlSize::Md),
                        )
                        .child(Button::new("Secondary").variant(Variant::Secondary))
                        .child(Button::new("Ghost").variant(Variant::Ghost))
                        .child(Button::new("Danger").variant(Variant::Danger))
                        .child(IconButton::new(IconName::Settings)),
                )
                .child(Heading::new("Binary").scale(TypeScale::Title))
                .child(
                    Row::new()
                        .gap(16.0)
                        .align(Align::Center)
                        .child(Checkbox::new("Enable feature").checked(true))
                        .child(Toggle::new(true))
                        .child(Toggle::new(false)),
                )
                .child(
                    RadioGroup::new()
                        .option("Daily", "daily")
                        .option("Weekly", "weekly")
                        .option("Monthly", "monthly")
                        .selected(1),
                )
                .child(Heading::new("Numeric").scale(TypeScale::Title))
                .child(Slider::new(0.45).range(0.0, 1.0))
                .child(RangeSlider::new(0.2, 0.75).range(0.0, 1.0))
                .child(NumberInput::new(13.0).range(8.0, 32.0))
                .child(ProgressBar::new(0.62))
                .child(Heading::new("Text & select").scale(TypeScale::Title))
                .child(TextInput::new().placeholder("Type here..."))
                .child(SearchField::new())
                .child(Select::new(["Alpha", "Beta", "Gamma", "Delta"])),
        ),
    );

    Application::new()?
        .theme(Theme::util_dark())
        .window(WindowOptions::new("sylumo - controls").size(Size::new(520.0, 640.0)))
        .run(root)
}
