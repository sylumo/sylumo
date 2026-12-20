//! Headless pan, slop, and fling for scrollable widgets.

use sylumo::event::{Event, MouseButton};
use sylumo::geometry::{Point, Size};
use sylumo::layout::{Constraints, LayoutCx};
use sylumo::prelude::*;
use sylumo::widget::{Column, Label, List, ScrollView, Widget};

fn layout_scroll(view: &mut ScrollView, size: Size) {
    let theme = Theme::util_light();
    let mut lcx = LayoutCx::new(Point::ZERO, &theme, 1.0);
    view.layout(&mut lcx, Constraints::tight(size));
}

fn tall_column() -> Column {
    let mut col = Column::new();
    for i in 0..40 {
        col = col.child(Label::new(format!("row {i}")));
    }
    col
}

#[test]
fn pan_scrolls_scroll_view() {
    let mut view = ScrollView::new(tall_column());
    layout_scroll(&mut view, Size::new(160.0, 80.0));
    assert_eq!(view.offset().y, 0.0);

    let mut focus = None;
    let mut capture = None;
    let start = Point::new(20.0, 60.0);
    Application::dispatch_event(
        &mut view,
        &Event::PointerDown {
            pos: start,
            button: MouseButton::Left,
            modifiers: Default::default(),
        },
        &mut focus,
        &mut capture,
        start,
    );
    let mid = Point::new(20.0, 20.0);
    Application::dispatch_event(
        &mut view,
        &Event::PointerMove {
            pos: mid,
            modifiers: Default::default(),
        },
        &mut focus,
        &mut capture,
        mid,
    );
    Application::dispatch_event(
        &mut view,
        &Event::PointerUp {
            pos: mid,
            button: MouseButton::Left,
            modifiers: Default::default(),
        },
        &mut focus,
        &mut capture,
        mid,
    );
    assert!(view.offset().y > 0.0, "pan should increase scroll offset");
}

#[test]
fn short_tap_after_slop_does_not_scroll() {
    let mut view = ScrollView::new(tall_column());
    layout_scroll(&mut view, Size::new(160.0, 80.0));
    let mut focus = None;
    let mut capture = None;
    let start = Point::new(20.0, 40.0);
    Application::dispatch_event(
        &mut view,
        &Event::PointerDown {
            pos: start,
            button: MouseButton::Left,
            modifiers: Default::default(),
        },
        &mut focus,
        &mut capture,
        start,
    );
    let nudge = Point::new(20.0, 44.0);
    Application::dispatch_event(
        &mut view,
        &Event::PointerMove {
            pos: nudge,
            modifiers: Default::default(),
        },
        &mut focus,
        &mut capture,
        nudge,
    );
    Application::dispatch_event(
        &mut view,
        &Event::PointerUp {
            pos: nudge,
            button: MouseButton::Left,
            modifiers: Default::default(),
        },
        &mut focus,
        &mut capture,
        nudge,
    );
    assert_eq!(view.offset().y, 0.0);
}

#[test]
fn fling_changes_offset_on_tick() {
    let mut view = ScrollView::new(tall_column());
    layout_scroll(&mut view, Size::new(160.0, 80.0));
    let mut focus = None;
    let mut capture = None;
    let start = Point::new(20.0, 70.0);
    Application::dispatch_event(
        &mut view,
        &Event::PointerDown {
            pos: start,
            button: MouseButton::Left,
            modifiers: Default::default(),
        },
        &mut focus,
        &mut capture,
        start,
    );
    let mid = Point::new(20.0, 10.0);
    Application::dispatch_event(
        &mut view,
        &Event::PointerMove {
            pos: mid,
            modifiers: Default::default(),
        },
        &mut focus,
        &mut capture,
        mid,
    );
    Application::dispatch_event(
        &mut view,
        &Event::PointerUp {
            pos: mid,
            button: MouseButton::Left,
            modifiers: Default::default(),
        },
        &mut focus,
        &mut capture,
        mid,
    );
    let after_pan = view.offset().y;
    Application::dispatch_event(
        &mut view,
        &Event::Tick { dt: 0.05 },
        &mut focus,
        &mut capture,
        mid,
    );
    assert!(
        view.offset().y > after_pan,
        "fling should keep scrolling after release, before={after_pan} after={}",
        view.offset().y
    );
}

#[test]
fn list_pan_changes_selection_only_on_down() {
    let mut list = List::new((0..30).map(|i| format!("item {i}")));
    let theme = Theme::util_light();
    let mut lcx = LayoutCx::new(Point::ZERO, &theme, 1.0);
    list.layout(&mut lcx, Constraints::tight(Size::new(180.0, 80.0)));
    let mut focus = None;
    let mut capture = None;
    let start = Point::new(10.0, 50.0);
    Application::dispatch_event(
        &mut list,
        &Event::PointerDown {
            pos: start,
            button: MouseButton::Left,
            modifiers: Default::default(),
        },
        &mut focus,
        &mut capture,
        start,
    );
    let mid = Point::new(10.0, 10.0);
    Application::dispatch_event(
        &mut list,
        &Event::PointerMove {
            pos: mid,
            modifiers: Default::default(),
        },
        &mut focus,
        &mut capture,
        mid,
    );
    assert!(list.selected().is_some());
}

#[test]
fn expand_scroll_offset_survives_column_relayout() {
    let mut col = Column::new()
        .child(Label::new("header"))
        .child(sylumo::widget::Expand::new(ScrollView::new(tall_column())));
    let theme = Theme::util_light();
    let mut lcx = LayoutCx::new(Point::ZERO, &theme, 1.0);
    col.layout(&mut lcx, Constraints::tight(Size::new(160.0, 200.0)));

    let mut focus = None;
    let mut capture = None;
    let start = Point::new(20.0, 160.0);
    Application::dispatch_event(
        &mut col,
        &Event::PointerDown {
            pos: start,
            button: MouseButton::Left,
            modifiers: Default::default(),
        },
        &mut focus,
        &mut capture,
        start,
    );
    let mid = Point::new(20.0, 80.0);
    Application::dispatch_event(
        &mut col,
        &Event::PointerMove {
            pos: mid,
            modifiers: Default::default(),
        },
        &mut focus,
        &mut capture,
        mid,
    );
    col.layout(&mut lcx, Constraints::tight(Size::new(160.0, 200.0)));
    let expand = col.child_widgets()[1];
    let scroll = expand.child_widgets()[0];
    let content = scroll.child_widgets()[0];
    assert!(
        scroll.bounds().height() > 80.0,
        "scroll viewport stays filled after relayout"
    );
    assert!(
        content.bounds().origin.y < scroll.bounds().origin.y - 10.0,
        "column probe must keep the pan offset, content y={} scroll y={}",
        content.bounds().origin.y,
        scroll.bounds().origin.y
    );
}

#[test]
fn column_gives_leftover_height_to_expand() {
    let mut col = Column::new()
        .child(Label::new("header"))
        .child(sylumo::widget::Expand::new(ScrollView::new(tall_column())));
    let theme = Theme::util_light();
    let mut lcx = LayoutCx::new(Point::ZERO, &theme, 1.0);
    col.layout(&mut lcx, Constraints::tight(Size::new(160.0, 200.0)));
    let expand = col.child_widgets()[1];
    assert!(
        expand.bounds().height() > 80.0,
        "Expand should take leftover column height, got {}",
        expand.bounds().height()
    );
    let scroll = expand.child_widgets()[0];
    assert!(scroll.bounds().height() > 80.0);
}

#[test]
fn touch_density_button_is_at_least_44() {
    let mut btn = Button::new("Go");
    let theme = Theme::touch();
    let mut lcx = LayoutCx::new(Point::ZERO, &theme, 1.0);
    let size = btn.layout(&mut lcx, Constraints::loose(Size::new(200.0, 80.0)));
    assert!(size.height >= 44.0);
}
