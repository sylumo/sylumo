//! Utilitarian component gallery (v2): a live style guide.

use sylumo::locale::{Locale, format_float, format_number};
use sylumo::prelude::*;
use sylumo::style::{ControlSize, Intent, TypeScale, Variant};
use sylumo::widget::{
    Accordion, Badge, Banner, Breadcrumbs, Button, Card, Checkbox, Column, FormField, Heading,
    Icon, IconButton, IconName, InlineAlert, Label, ListTile, Padding, ProgressBar, RadioGroup,
    Row, SearchField, Select, Separator, Skeleton, Slider, Spacer, Spinner, Stat, Table, Tabs,
    TextInput, Toggle,
};
use sylumo::widget::{DatePicker, MenuBarItem, ScrollView, TimePicker};

fn menu_bar() -> MenuBar {
    MenuBar::new()
        .menu(
            "File",
            vec![
                MenuBarItem::new("New").accel("Ctrl+N").action(1),
                MenuBarItem::new("Open...").accel("Ctrl+O").action(2),
                MenuBarItem::new("Recent").submenu(vec![
                    MenuBarItem::new("notes.txt").action(10),
                    MenuBarItem::new("todo.md").action(11),
                ]),
                MenuBarItem::new("Quit").accel("Ctrl+Q").action(3),
            ],
        )
        .menu(
            "View",
            vec![
                MenuBarItem::new("Word wrap").checked(true).action(20),
                MenuBarItem::new("Debug layout")
                    .accel("Ctrl+Shift+D")
                    .action(21),
            ],
        )
        .on_action(|id, cx| {
            if id == 3 {
                cx.quit_app();
            }
            cx.request_redraw();
        })
}

fn form_section() -> Form {
    Form::new()
        .errors(["Email is required"])
        .child(FormField::new("Name").child(TextInput::new().placeholder("Ada Lovelace")))
        .child(FormField::new("Email").child(TextInput::new().placeholder("ada@example.org")))
        .child(Checkbox::new("Subscribe to updates"))
        .child(Button::new("Submit").variant(Variant::Primary))
        .on_submit(|cx| cx.request_redraw())
}

fn data_section() -> Table {
    let rows: Vec<Vec<String>> = (1..=8)
        .map(|i| {
            vec![
                format!("host-{i:02}"),
                format_number(i * 1_234_567, &Locale::new("en")),
                format_float(i as f64 * 0.731, 2, &Locale::new("en")),
            ]
        })
        .collect();
    Table::new(["Host", "Requests", "Load"])
        .rows(rows)
        .multi_select(true)
}

fn closable_tabs() -> Tabs {
    Tabs::new()
        .closable(true)
        .tab("main.rs", Label::new("fn main() {}"))
        .tab("lib.rs", Label::new("pub mod text;"))
        .tab("Cargo.toml", Label::new("[package]"))
        .tab("README.md", Label::new("# sylumo"))
        .on_close(|_index, _cx| true)
}

fn locale_section() -> Column {
    let ru = Locale::new("ru");
    Column::new()
        .gap(6.0)
        .child(Heading::new("Locale (ru)").scale(TypeScale::Title))
        .child(Label::new(format!(
            "{} · {}",
            format_number(1_234_567, &ru),
            format_float(std::f64::consts::PI, 3, &ru)
        )))
        .child(
            Row::new()
                .gap(12.0)
                .child(DatePicker::new(2026, 11, 15).locale(ru.clone()))
                .child(TimePicker::new(9, 30).locale(ru)),
        )
}

pub fn run() -> sylumo::Result<()> {
    let content = Padding::all(16.0).child(
        Column::new()
            .gap(12.0)
            .child(Heading::new("sylumo utilitarian gallery").scale(TypeScale::Display))
            .child(Label::new(
                "Function over ornament. Flat controls. Clear states.",
            ))
            .child(Separator::horizontal())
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
            .child(
                Row::new()
                    .gap(12.0)
                    .child(Checkbox::new("Enable"))
                    .child(Toggle::new(true))
                    .child(Badge::new("12"))
                    .child(Spinner::new(16.0)),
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
            .child(Skeleton::new(240.0, 12.0))
            .child(Banner::new("Heads up - utilitarian chrome only.").intent(Intent::Warning))
            .child(InlineAlert::new("Saved").intent(Intent::Success))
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
            .child(Heading::new("Closable tabs").scale(TypeScale::Title))
            .child(closable_tabs())
            .child(Heading::new("Form").scale(TypeScale::Title))
            .child(form_section())
            .child(Heading::new("Table (multi-select)").scale(TypeScale::Title))
            .child(Table::new(["Name", "Role"]).rows(vec![
                vec!["Ada".into(), "Engineer".into()],
                vec!["Grace".into(), "Admiral".into()],
            ]))
            .child(data_section())
            .child(Heading::new("Ellipsis").scale(TypeScale::Title))
            .child(SizedBox::new().width(220.0).child(
                Label::new("A very long label that gets truncated with an ellipsis").ellipsis(true),
            ))
            .child(locale_section())
            .child(Accordion::new().section("Details", Label::new("Hidden until expanded")))
            .child(Spacer::h(8.0))
            .child(Icon::new(IconName::Check, 20.0))
            .child(Stat::new("Uptime", "99.9%")),
    );

    let root = Column::new()
        .child(menu_bar())
        .child(ScrollView::new(content));

    Application::new()?
        .theme(Theme::util_dark())
        .window(WindowOptions::new("sylumo - util gallery").size(Size::new(640.0, 800.0)))
        .run(root)
}
