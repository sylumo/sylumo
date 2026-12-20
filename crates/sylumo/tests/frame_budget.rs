//! Soft frame-budget check on a util-gallery-style tree.

use std::time::{Duration, Instant};
use sylumo::geometry::Size;
use sylumo::locale::Locale;
use sylumo::prelude::*;
use sylumo::style::{ControlSize, TypeScale, Variant};
use sylumo::widget::{
    Badge, Banner, Breadcrumbs, Button, Card, Checkbox, DatePicker, FormField, Heading, ListTile,
    MenuBarItem, ProgressBar, ScrollView, Slider, Stat, TextInput, TimePicker, Toggle,
};

fn tree() -> impl Widget {
    let body = Padding::all(16.0).child(
        Column::new()
            .gap(12.0)
            .child(Heading::new("sylumo utilitarian gallery").scale(TypeScale::Display))
            .child(Label::new(
                "Function over ornament. Flat controls. Clear states.",
            ))
            .child(
                Row::new()
                    .gap(8.0)
                    .child(
                        Button::new("Primary")
                            .variant(Variant::Primary)
                            .size(ControlSize::Md),
                    )
                    .child(Button::new("Secondary").variant(Variant::Secondary))
                    .child(Button::new("Danger").variant(Variant::Danger)),
            )
            .child(
                Row::new()
                    .gap(12.0)
                    .child(Checkbox::new("Enable"))
                    .child(Toggle::new(true))
                    .child(Badge::new("12")),
            )
            .child(
                RadioGroup::new()
                    .option("A", "a")
                    .option("B", "b")
                    .selected(0),
            )
            .child(FormField::new("Name").child(TextInput::new().placeholder("Ada Lovelace")))
            .child(SearchField::new())
            .child(Slider::new(0.4))
            .child(ProgressBar::new(0.55))
            .child(Banner::new("Heads up").intent(Intent::Warning))
            .child(
                Card::new().child(
                    Column::new()
                        .gap(8.0)
                        .child(ListTile::new("Row title", "Subtitle detail"))
                        .child(Stat::new("Requests", "1,024")),
                ),
            )
            .child(Select::new(["Alpha", "Beta", "Gamma"]))
            .child(Breadcrumbs::new(["App", "Settings", "Profile"]))
            .child(
                Tabs::new()
                    .tab("One", Label::new("Tab one"))
                    .tab("Two", Label::new("Tab two")),
            )
            .child(
                Table::new(["Name", "Role"]).rows(
                    (0..20)
                        .map(|i| vec![format!("User {i}"), "Engineer".into()])
                        .collect(),
                ),
            )
            .child(Label::new("Привет, мир - 你好 - שלום"))
            .child(
                Tabs::new()
                    .closable(true)
                    .tab("a.rs", Label::new("a"))
                    .tab("b.rs", Label::new("b")),
            )
            .child(
                Form::new()
                    .errors(["Email is required"])
                    .child(FormField::new("Email").child(TextInput::new()))
                    .child(Button::new("Submit")),
            )
            .child(
                Table::new(["Host", "Load"])
                    .rows(
                        (0..8)
                            .map(|i| vec![format!("h{i}"), format!("{i}.5")])
                            .collect(),
                    )
                    .multi_select(true),
            )
            .child(Label::new("A long label that is cut off with an ellipsis").ellipsis(true))
            .child(
                Row::new()
                    .gap(12.0)
                    .child(DatePicker::new(2026, 11, 15).locale(Locale::new("ru")))
                    .child(TimePicker::new(9, 30).locale(Locale::new("de"))),
            ),
    );
    Column::new()
        .child(
            MenuBar::new()
                .menu(
                    "File",
                    vec![MenuBarItem::new("New").accel("Ctrl+N").action(1)],
                )
                .menu(
                    "View",
                    vec![MenuBarItem::new("Wrap").checked(true).action(2)],
                ),
        )
        .child(ScrollView::new(body))
}

#[test]
fn render_once_of_util_like_tree_is_within_budget() {
    let theme = Theme::util_light();
    let budget_ms: u64 = std::env::var("SYLUMO_FRAME_BUDGET_MS")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(500);
    let size = Size::new(640.0, 800.0);

    let mut warm = tree();
    Application::render_once(&theme, size, &mut warm).unwrap();

    let mut best = Duration::MAX;
    for _ in 0..3 {
        let mut root = tree();
        let start = Instant::now();
        let fb = Application::render_once(&theme, size, &mut root).unwrap();
        best = best.min(start.elapsed());
        assert_eq!((fb.width(), fb.height()), (640, 800));
    }
    eprintln!("frame_budget: best render_once = {best:?} (budget {budget_ms} ms)");
    assert!(
        best < Duration::from_millis(budget_ms),
        "render_once took {best:?}, budget {budget_ms} ms"
    );
}

#[test]
fn render_once_phone_framebuffer_is_within_budget() {
    let theme = Theme::util_light_touch();
    let budget_ms: u64 = std::env::var("SYLUMO_MOBILE_FRAME_BUDGET_MS")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(2000);
    let dpi = 2.75;
    let size = Size::new(1080.0 / dpi, 2400.0 / dpi);

    let mut warm = tree();
    Application::render_once_scaled(&theme, size, dpi, &mut warm).unwrap();

    let mut best = Duration::MAX;
    for _ in 0..3 {
        let mut root = tree();
        let start = Instant::now();
        let fb = Application::render_once_scaled(&theme, size, dpi, &mut root).unwrap();
        best = best.min(start.elapsed());
        assert!(fb.width() >= 1070 && fb.height() >= 2390);
    }
    eprintln!("mobile frame_budget: best render_once = {best:?} (budget {budget_ms} ms)");
    assert!(
        best < Duration::from_millis(budget_ms),
        "phone render_once took {best:?}, budget {budget_ms} ms"
    );
}
