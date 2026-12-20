//! App chrome: Breadcrumbs, Stepper, Pagination, Toolbar, AppBar, StatusBar, Sidebar.

use sylumo::prelude::*;
use sylumo::style::TypeScale;
use sylumo::widget::{
    AppBar, Breadcrumbs, IconButton, IconName, NavItem, NavList, Pagination, Sidebar, StatusBar,
    Stepper, Toolbar,
};

pub fn run() -> sylumo::Result<()> {
    let content = Padding::all(12.0).child(
        Column::new()
            .gap(12.0)
            .child(Heading::new("Chrome").scale(TypeScale::Title))
            .child(Breadcrumbs::new(["App", "Projects", "sylumo", "examples"]))
            .child(Stepper::new(["Account", "Plan", "Confirm"]).current(1))
            .child(Pagination::new(2, 8).on_change(|_page, cx| cx.request_redraw()))
            .child(Separator::horizontal())
            .child(Label::new("Main content area - sidebar on the left.")),
    );

    let root = Column::new()
        .child(AppBar::new("sylumo chrome").action(IconButton::new(IconName::Settings)))
        .child(
            Toolbar::new()
                .gap(8.0)
                .child(Button::new("New"))
                .child(Button::new("Open"))
                .child(Button::new("Save").variant(Variant::Primary)),
        )
        .child(
            Row::new()
                .gap(0.0)
                .child(
                    Sidebar::new(180.0).child(
                        NavList::new()
                            .item(NavItem::new("Overview"))
                            .item(NavItem::new("Files"))
                            .item(NavItem::new("Settings")),
                    ),
                )
                .child(content),
        )
        .child(StatusBar::new("Ready").progress(0.4));

    Application::new()?
        .theme(Theme::util_dark())
        .window(WindowOptions::new("sylumo - chrome").size(Size::new(720.0, 480.0)))
        .run(root)
}
