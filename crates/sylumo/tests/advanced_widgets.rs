//! Tests for dialog, list, menu, anim, and a11y.

use std::cell::Cell;
use std::rc::Rc;
use std::time::Duration;
use sylumo::a11y::A11yTree;
use sylumo::anim::{Easing, Tween};
use sylumo::event::{Event, MouseButton};
use sylumo::geometry::{Point, Size};
use sylumo::prelude::*;
use sylumo::widget::{Dialog, List, Menu, MenuItem, Role};

#[test]
fn list_selects_on_click() {
    let selected = Rc::new(Cell::new(None));
    let flag = selected.clone();
    let mut list = List::new(["a", "b", "c"]).on_select(move |i, _| flag.set(Some(i)));
    let theme = Theme::util_light();
    let mut lcx = sylumo::layout::LayoutCx {
        origin: Point::ZERO,
        theme: &theme,
        scale: 1.0,
        safe_insets: sylumo::geometry::Insets::ZERO,
        ime_insets: sylumo::geometry::Insets::ZERO,
    };
    list.layout(
        &mut lcx,
        sylumo::layout::Constraints::tight(Size::new(200.0, 100.0)),
    );
    let mut focus = None;
    let mut capture = None;
    let pos = Point::new(10.0, 30.0);
    Application::dispatch_event(
        &mut list,
        &Event::PointerDown {
            pos,
            button: MouseButton::Left,
            modifiers: Default::default(),
        },
        &mut focus,
        &mut capture,
        pos,
    );
    assert_eq!(selected.get(), Some(1));
}

#[test]
fn dialog_escape_closes() {
    let mut dlg = Dialog::new("T").body(Label::new("hi")).open(true);
    let theme = Theme::util_light();
    let mut lcx = sylumo::layout::LayoutCx {
        origin: Point::ZERO,
        theme: &theme,
        scale: 1.0,
        safe_insets: sylumo::geometry::Insets::ZERO,
        ime_insets: sylumo::geometry::Insets::ZERO,
    };
    dlg.layout(
        &mut lcx,
        sylumo::layout::Constraints::tight(Size::new(400.0, 300.0)),
    );
    assert!(dlg.is_open());
    let mut focus = None;
    let mut capture = None;
    Application::dispatch_event(
        &mut dlg,
        &Event::KeyDown {
            key: KeyCode::Escape,
            modifiers: Default::default(),
            repeat: false,
        },
        &mut focus,
        &mut capture,
        Point::ZERO,
    );
    assert!(!dlg.is_open());
}

#[test]
fn menu_selects_item() {
    let selected = Rc::new(Cell::new(None));
    let flag = selected.clone();
    let mut menu = Menu::new(vec![MenuItem::action("One"), MenuItem::action("Two")])
        .on_select(move |i, _| flag.set(Some(i)));
    menu.open_at(Point::new(0.0, 0.0));
    let theme = Theme::util_light();
    let mut lcx = sylumo::layout::LayoutCx {
        origin: Point::ZERO,
        theme: &theme,
        scale: 1.0,
        safe_insets: sylumo::geometry::Insets::ZERO,
        ime_insets: sylumo::geometry::Insets::ZERO,
    };
    menu.layout(
        &mut lcx,
        sylumo::layout::Constraints::tight(Size::new(400.0, 400.0)),
    );
    let mut focus = None;
    let mut capture = None;
    let pos = Point::new(20.0, 30.0);
    Application::dispatch_event(
        &mut menu,
        &Event::PointerDown {
            pos,
            button: MouseButton::Left,
            modifiers: Default::default(),
        },
        &mut focus,
        &mut capture,
        pos,
    );
    assert_eq!(selected.get(), Some(1));
    assert!(!menu.is_open());
}

#[test]
fn tween_easing_bounds() {
    let mut tw = Tween::new(0.0, 1.0, Duration::from_millis(10)).easing(Easing::EaseOut);
    let v = tw.tick(Duration::from_millis(5));
    assert!(v > 0.0 && v < 1.0);
}

#[test]
fn a11y_list_role() {
    let mut list = List::new(["x"]);
    let theme = Theme::util_light();
    let mut lcx = sylumo::layout::LayoutCx {
        origin: Point::ZERO,
        theme: &theme,
        scale: 1.0,
        safe_insets: sylumo::geometry::Insets::ZERO,
        ime_insets: sylumo::geometry::Insets::ZERO,
    };
    list.layout(
        &mut lcx,
        sylumo::layout::Constraints::loose(Size::new(100.0, 100.0)),
    );
    let tree = A11yTree::from_widget(&list);
    assert!(tree.find_role(Role::List).is_some());
}
