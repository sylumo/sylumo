//! Integration tests on NullPlatform / headless painting.

use std::cell::Cell;
use std::rc::Rc;
use sylumo::event::{Event, MouseButton};
use sylumo::geometry::{Point, Size};
use sylumo::prelude::*;
use sylumo::widget::Button;

#[test]
fn render_label_ppm_hash_stable() {
    let mut root = Center::new(Label::new("hi"));
    let fb =
        Application::render_once(&Theme::util_light(), Size::new(64.0, 32.0), &mut root).unwrap();
    let h1 = fb.pixel_hash();
    let fb2 =
        Application::render_once(&Theme::util_light(), Size::new(64.0, 32.0), &mut root).unwrap();
    assert_eq!(h1, fb2.pixel_hash());
}

#[test]
fn button_click_fires_callback() {
    let fired = Rc::new(Cell::new(false));
    let flag = fired.clone();
    let mut btn = Button::new("Go").on_click(move |_cx| {
        flag.set(true);
    });

    let theme = Theme::util_light();
    let mut lcx = sylumo::layout::LayoutCx {
        origin: Point::ZERO,
        theme: &theme,
        scale: 1.0,
        safe_insets: sylumo::geometry::Insets::ZERO,
        ime_insets: sylumo::geometry::Insets::ZERO,
    };
    let size = btn.layout(
        &mut lcx,
        sylumo::layout::Constraints::loose(Size::new(200.0, 100.0)),
    );
    assert!(size.width > 0.0);

    let center = Point::new(
        btn.bounds().left() + btn.bounds().width() / 2.0,
        btn.bounds().top() + btn.bounds().height() / 2.0,
    );
    let mut focus = None;
    let mut capture = None;
    Application::dispatch_event(
        &mut btn,
        &Event::PointerDown {
            pos: center,
            button: MouseButton::Left,
            modifiers: Default::default(),
        },
        &mut focus,
        &mut capture,
        center,
    );
    Application::dispatch_event(
        &mut btn,
        &Event::PointerUp {
            pos: center,
            button: MouseButton::Left,
            modifiers: Default::default(),
        },
        &mut focus,
        &mut capture,
        center,
    );
    assert!(fired.get());
}

#[test]
fn text_input_accepts_chars() {
    let mut input = TextInput::new();
    let theme = Theme::util_light();
    let mut lcx = sylumo::layout::LayoutCx {
        origin: Point::ZERO,
        theme: &theme,
        scale: 1.0,
        safe_insets: sylumo::geometry::Insets::ZERO,
        ime_insets: sylumo::geometry::Insets::ZERO,
    };
    input.layout(
        &mut lcx,
        sylumo::layout::Constraints::loose(Size::new(200.0, 40.0)),
    );
    let mut focus = Some(input.id());
    let mut capture = None;
    let pos = Point::new(10.0, 10.0);
    Application::dispatch_event(
        &mut input,
        &Event::PointerDown {
            pos,
            button: MouseButton::Left,
            modifiers: Default::default(),
        },
        &mut focus,
        &mut capture,
        pos,
    );
    Application::dispatch_event(
        &mut input,
        &Event::TextInput { ch: 'A' },
        &mut focus,
        &mut capture,
        pos,
    );
    Application::dispatch_event(
        &mut input,
        &Event::TextInput { ch: 'b' },
        &mut focus,
        &mut capture,
        pos,
    );
    assert_eq!(input.text(), "Ab");
}

#[test]
fn column_layout_stacks_vertically() {
    let mut col = Column::new()
        .gap(4.0)
        .child(ColoredBox::new(Color::BLACK).with_size(Size::new(10.0, 10.0)))
        .child(ColoredBox::new(Color::WHITE).with_size(Size::new(10.0, 20.0)));
    let theme = Theme::util_light();
    let mut lcx = sylumo::layout::LayoutCx {
        origin: Point::ZERO,
        theme: &theme,
        scale: 1.0,
        safe_insets: sylumo::geometry::Insets::ZERO,
        ime_insets: sylumo::geometry::Insets::ZERO,
    };
    let size = col.layout(&mut lcx, sylumo::layout::Constraints::unbounded());
    assert_eq!(size, Size::new(10.0, 34.0));
}
