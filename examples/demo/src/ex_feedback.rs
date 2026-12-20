//! Feedback: Banner, Callout, InlineAlert, Skeleton, Spinner, EmptyState, Tooltip, Stat.

use sylumo::prelude::*;
use sylumo::style::{Intent, TypeScale};
use sylumo::widget::{Callout, EmptyState, InlineAlert, Skeleton, Spinner, Stat, Tooltip};

pub fn run() -> sylumo::Result<()> {
    let root = ScrollView::new(
        Padding::all(16.0).child(
            Column::new()
                .gap(12.0)
                .child(Heading::new("Feedback").scale(TypeScale::Display))
                .child(Label::new("Status, loading, and empty surfaces."))
                .child(Separator::horizontal())
                .child(
                    Banner::new("Heads up - deploy window opens at 09:00.").intent(Intent::Warning),
                )
                .child(
                    Callout::new("Tip", "Use Ctrl+K for the command palette.")
                        .intent(Intent::Accent),
                )
                .child(InlineAlert::new("Saved successfully").intent(Intent::Success))
                .child(InlineAlert::new("Permission denied").intent(Intent::Danger))
                .child(Heading::new("Loading").scale(TypeScale::Title))
                .child(
                    Row::new()
                        .gap(12.0)
                        .align(Align::Center)
                        .child(Spinner::new(18.0))
                        .child(Skeleton::new(220.0, 14.0))
                        .child(Skeleton::new(120.0, 14.0)),
                )
                .child(ProgressBar::new(0.35))
                .child(Heading::new("Empty & tooltip").scale(TypeScale::Title))
                .child(
                    EmptyState::new("No results", "Try a different filter or clear search.")
                        .action(Button::new("Clear filters").variant(Variant::Secondary)),
                )
                .child(Tooltip::new("Save changes", Button::new("Hover me")))
                .child(
                    Row::new()
                        .gap(16.0)
                        .child(Stat::new("Requests", "12.4k"))
                        .child(Stat::new("Errors", "0.2%"))
                        .child(Stat::new("p99", "48 ms")),
                ),
        ),
    );

    Application::new()?
        .theme(Theme::util_dark())
        .window(WindowOptions::new("sylumo - feedback").size(Size::new(520.0, 640.0)))
        .run(root)
}
