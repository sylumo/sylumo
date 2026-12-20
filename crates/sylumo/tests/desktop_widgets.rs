//! Table / List / StatusBar / a11y-tree behavior for the desktop widget set.

use sylumo::a11y::A11yTree;
use sylumo::event::{Event, KeyCode, Modifiers, MouseButton};
use sylumo::geometry::{Point, Size};
use sylumo::layout::{Constraints, LayoutCx};
use sylumo::prelude::*;
use sylumo::widget::{
    Checkbox, DialogAction, Form, MenuBar, MenuBarItem, Role, Router, StatusBar, Table,
};

fn layout(w: &mut dyn Widget, size: Size) {
    let theme = Theme::util_light();
    let mut lcx = LayoutCx {
        origin: Point::ZERO,
        theme: &theme,
        scale: 1.0,
        safe_insets: sylumo::geometry::Insets::ZERO,
        ime_insets: sylumo::geometry::Insets::ZERO,
    };
    w.layout(&mut lcx, Constraints::tight(size));
}

fn key(key: KeyCode, ctrl: bool) -> Event {
    Event::KeyDown {
        key,
        modifiers: Modifiers {
            ctrl,
            ..Modifiers::default()
        },
        repeat: false,
    }
}

fn demo_table() -> Table {
    Table::new(["Name", "Role"]).rows(vec![
        vec!["Ada".into(), "Engineer".into()],
        vec!["Linus".into(), "Maintainer".into()],
        vec!["Grace".into(), "Admiral".into()],
    ])
}

#[test]
fn table_keyboard_select_and_copy_tsv() {
    let mut t = demo_table();
    layout(&mut t, Size::new(300.0, 200.0));
    let mut focus = None;
    let mut capture = None;
    let origin = Point::ZERO;

    let click = Point::new(20.0, 28.0 + 5.0);
    for ev in [
        Event::PointerDown {
            pos: click,
            button: MouseButton::Left,
            modifiers: Modifiers::default(),
        },
        Event::PointerUp {
            pos: click,
            button: MouseButton::Left,
            modifiers: Modifiers::default(),
        },
    ] {
        Application::dispatch_event(&mut t, &ev, &mut focus, &mut capture, click);
    }
    assert_eq!(t.selected(), Some(0));
    assert_eq!(focus, Some(t.id()));

    Application::dispatch_event(
        &mut t,
        &key(KeyCode::Down, false),
        &mut focus,
        &mut capture,
        origin,
    );
    assert_eq!(t.selected(), Some(1));
    Application::dispatch_event(
        &mut t,
        &key(KeyCode::Down, false),
        &mut focus,
        &mut capture,
        origin,
    );
    Application::dispatch_event(
        &mut t,
        &key(KeyCode::Down, false),
        &mut focus,
        &mut capture,
        origin,
    );
    assert_eq!(t.selected(), Some(2), "clamped at last row");
    Application::dispatch_event(
        &mut t,
        &key(KeyCode::Up, false),
        &mut focus,
        &mut capture,
        origin,
    );
    assert_eq!(t.selected(), Some(1));

    let out = Application::dispatch_event_outcome(
        &mut t,
        &key(KeyCode::Char('c'), true),
        &mut focus,
        &mut capture,
        origin,
    );
    assert_eq!(out.clipboard_set.as_deref(), Some("Linus\tMaintainer"));
    assert!(
        out.focusables.contains(&t.id()),
        "table registers as focusable"
    );
}

#[test]
fn table_header_edge_drag_resizes_column() {
    let mut t = demo_table();
    layout(&mut t, Size::new(300.0, 200.0));
    assert_eq!(t.column_widths(), &[150.0, 150.0]);
    let mut focus = None;
    let mut capture = None;

    let edge = Point::new(150.0, 10.0);
    Application::dispatch_event(
        &mut t,
        &Event::PointerDown {
            pos: edge,
            button: MouseButton::Left,
            modifiers: Modifiers::default(),
        },
        &mut focus,
        &mut capture,
        edge,
    );
    assert_eq!(t.resize_col(), Some(0));
    assert_eq!(capture, Some(t.id()));

    let to = Point::new(200.0, 10.0);
    Application::dispatch_event(
        &mut t,
        &Event::PointerMove {
            pos: to,
            modifiers: Modifiers::default(),
        },
        &mut focus,
        &mut capture,
        to,
    );
    assert_eq!(t.column_widths()[0], 200.0);

    Application::dispatch_event(
        &mut t,
        &Event::PointerUp {
            pos: to,
            button: MouseButton::Left,
            modifiers: Modifiers::default(),
        },
        &mut focus,
        &mut capture,
        to,
    );
    assert_eq!(t.resize_col(), None);
    assert_eq!(capture, None);
    assert_eq!(t.sort_state(), None, "resize drag must not sort");

    layout(&mut t, Size::new(300.0, 200.0));
    assert_eq!(t.column_widths()[0], 200.0);

    let edge = Point::new(200.0, 10.0);
    Application::dispatch_event(
        &mut t,
        &Event::PointerDown {
            pos: edge,
            button: MouseButton::Left,
            modifiers: Modifiers::default(),
        },
        &mut focus,
        &mut capture,
        edge,
    );
    let far = Point::new(0.0, 10.0);
    Application::dispatch_event(
        &mut t,
        &Event::PointerMove {
            pos: far,
            modifiers: Modifiers::default(),
        },
        &mut focus,
        &mut capture,
        far,
    );
    assert!(t.column_widths()[0] >= 40.0);
}

#[test]
fn table_selection_follows_row_through_sort() {
    let mut t = demo_table();
    layout(&mut t, Size::new(300.0, 200.0));
    t.select(Some(0));
    let mut focus = None;
    let mut capture = None;
    let p = Point::new(30.0, 10.0);
    for _ in 0..2 {
        for ev in [
            Event::PointerDown {
                pos: p,
                button: MouseButton::Left,
                modifiers: Modifiers::default(),
            },
            Event::PointerUp {
                pos: p,
                button: MouseButton::Left,
                modifiers: Modifiers::default(),
            },
        ] {
            Application::dispatch_event(&mut t, &ev, &mut focus, &mut capture, p);
        }
    }
    assert_eq!(t.sort_state(), Some((0, false)));
    assert_eq!(t.selected_row().unwrap()[0], "Ada");
    assert_eq!(t.selected(), Some(2));
}

#[test]
fn status_bar_progress_paints_and_reports() {
    let theme = Theme::util_light();
    let mut idle = StatusBar::new("Ready");
    let mut busy = StatusBar::new("Working").progress(0.5);
    let a = Application::render_once(&theme, Size::new(200.0, 24.0), &mut idle).unwrap();
    let b = Application::render_once(&theme, Size::new(200.0, 24.0), &mut busy).unwrap();
    assert_ne!(a.pixel_hash(), b.pixel_hash());
    assert_eq!(busy.progress_value(), Some(0.5));
    busy.set_progress(Some(7.0));
    assert_eq!(busy.progress_value(), Some(1.0), "clamped");
    let tree = A11yTree::from_root(&busy);
    let node = tree.find_role(Role::Status).unwrap();
    assert_eq!(node.semantics.value, "100%");
}

#[test]
fn list_keyboard_and_sections() {
    let mut list = List::sections([
        ("Fruit", vec!["apple".to_string(), "pear".to_string()]),
        ("Veg", vec!["leek".to_string()]),
    ]);
    layout(&mut list, Size::new(200.0, 120.0));
    let mut focus = Some(list.id());
    let mut capture = None;
    let p = Point::ZERO;
    for expect in [0, 1, 2, 2] {
        Application::dispatch_event(
            &mut list,
            &key(KeyCode::Down, false),
            &mut focus,
            &mut capture,
            p,
        );
        assert_eq!(list.selected(), Some(expect));
    }
    let mut other = Some(sylumo::util::WidgetId(u64::MAX));
    Application::dispatch_event(
        &mut list,
        &key(KeyCode::Up, false),
        &mut other,
        &mut capture,
        p,
    );
    assert_eq!(list.selected(), Some(2));
}

#[test]
fn a11y_tree_walks_router_form_and_dialog() {
    let form = Form::new()
        .child(Button::new("Save"))
        .child(Checkbox::new("Launch at login"));
    let mut router = Router::new("settings")
        .page("settings", form)
        .page("table", demo_table());
    layout(&mut router, Size::new(400.0, 300.0));
    let tree = A11yTree::from_root(&router);
    assert!(tree.find_role(Role::Button).is_some());
    assert!(tree.find_role(Role::Checkbox).is_some());
    assert!(
        tree.find_role(Role::Table).is_none(),
        "inactive page hidden"
    );
    router.set_active("table");
    layout(&mut router, Size::new(400.0, 300.0));
    let tree = A11yTree::from_root(&router);
    assert!(tree.find_role(Role::Table).is_some());

    let mut dlg = Dialog::new("Confirm")
        .body(Label::new("Sure?"))
        .actions(vec![DialogAction::new("OK").primary(true)]);
    layout(&mut dlg, Size::new(400.0, 300.0));
    assert_eq!(
        A11yTree::from_root(&dlg).find_all_role(Role::Label).len(),
        0
    );
    dlg.set_open(true);
    layout(&mut dlg, Size::new(400.0, 300.0));
    let tree = A11yTree::from_root(&dlg);
    assert!(tree.find_role(Role::Dialog).is_some());
    let label = tree.find_role(Role::Label).expect("body label");
    assert_eq!(label.depth, 1);
    assert_eq!(label.parent, Some(dlg.id()));
}

#[test]
fn menubar_in_stack_is_walkable_and_renders() {
    let theme = Theme::util_light();
    let mut root = Stack::new()
        .child(Padding::all(8.0).child(Label::new("body")))
        .child(MenuBar::new().menu("File", vec![MenuBarItem::new("Quit").action(1)]));
    let fb = Application::render_once(&theme, Size::new(240.0, 120.0), &mut root).unwrap();
    assert_eq!(fb.width(), 240);
    let tree = A11yTree::from_root(&root);
    assert!(tree.find_role(Role::Menu).is_some());
    assert!(tree.find_role(Role::Label).is_some());
}
