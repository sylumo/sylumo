//! Stress: virtualized List / Table of 10k rows must lay out and paint cheaply.

use std::time::{Duration, Instant};
use sylumo::event::{Event, KeyCode, Modifiers};
use sylumo::geometry::{Point, Size};
use sylumo::layout::{Constraints, LayoutCx};
use sylumo::paint::{PaintCx, Painter};
use sylumo::prelude::*;
use sylumo::widget::List;

const N: usize = 10_000;

fn items() -> Vec<String> {
    (0..N).map(|i| format!("Row {i}")).collect()
}

fn paint_commands(root: &mut dyn Widget, size: Size, theme: &Theme) -> usize {
    let mut lcx = LayoutCx {
        origin: Point::ZERO,
        theme,
        scale: 1.0,
        safe_insets: sylumo::geometry::Insets::ZERO,
        ime_insets: sylumo::geometry::Insets::ZERO,
    };
    root.layout(&mut lcx, Constraints::tight(size));
    let mut painter = Painter::new();
    root.paint(
        &PaintCx {
            theme,
            focus: None,
            scale: 1.0,
            safe_insets: sylumo::geometry::Insets::ZERO,
            ime_insets: sylumo::geometry::Insets::ZERO,
        },
        &mut painter,
    );
    painter.commands().len()
}

#[test]
fn list_10k_render_once_is_fast() {
    let theme = Theme::util_light();
    let mut list = List::new(items());
    let start = Instant::now();
    let fb = Application::render_once(&theme, Size::new(320.0, 480.0), &mut list).unwrap();
    let elapsed = start.elapsed();
    assert_eq!(fb.width(), 320);
    assert_eq!(fb.height(), 480);
    assert!(
        elapsed < Duration::from_secs(5),
        "render_once took {elapsed:?}"
    );
}

#[test]
fn list_10k_paints_only_visible_rows() {
    let theme = Theme::util_light();
    let mut list = List::new(items());
    let cmds = paint_commands(&mut list, Size::new(320.0, 480.0), &theme);
    assert!(cmds < 400, "painted {cmds} commands for 10k rows");
    assert!(cmds > 0);
}

#[test]
fn list_10k_scroll_and_keyboard_stay_virtualized() {
    let theme = Theme::util_light();
    let mut list = List::new(items());
    let base = paint_commands(&mut list, Size::new(320.0, 480.0), &theme);

    let mut focus = None;
    let mut capture = None;
    let pos = Point::new(10.0, 10.0);
    Application::dispatch_event(
        &mut list,
        &Event::PointerDown {
            pos,
            button: MouseButton::Left,
            modifiers: Modifiers::default(),
        },
        &mut focus,
        &mut capture,
        pos,
    );
    assert_eq!(list.selected(), Some(0));
    assert_eq!(focus, Some(list.id()));

    Application::dispatch_event(
        &mut list,
        &Event::KeyDown {
            key: KeyCode::End,
            modifiers: Modifiers::default(),
            repeat: false,
        },
        &mut focus,
        &mut capture,
        pos,
    );
    assert_eq!(list.selected(), Some(N - 1));

    for (key, expect) in [(KeyCode::Down, N - 1), (KeyCode::Up, N - 2)] {
        Application::dispatch_event(
            &mut list,
            &Event::KeyDown {
                key,
                modifiers: Modifiers::default(),
                repeat: false,
            },
            &mut focus,
            &mut capture,
            pos,
        );
        assert_eq!(list.selected(), Some(expect));
    }

    let after = paint_commands(&mut list, Size::new(320.0, 480.0), &theme);
    assert!(after < 400, "still virtualized after scroll: {after}");
    assert!(after.abs_diff(base) < 40);
}

#[test]
fn table_10k_rows_virtualized() {
    let theme = Theme::util_light();
    let rows: Vec<Vec<String>> = (0..N)
        .map(|i| vec![format!("name {i}"), format!("{}", i * 7 % 101)])
        .collect();
    let mut table = Table::new(["Name", "Score"]).rows(rows);
    let cmds = paint_commands(&mut table, Size::new(400.0, 300.0), &theme);
    assert!(cmds < 600, "table painted {cmds} commands");
}

#[test]
fn list_sections_10k_with_sticky_headers() {
    let theme = Theme::util_light();
    let sections: Vec<(String, Vec<String>)> = (0..100)
        .map(|s| {
            (
                format!("Section {s}"),
                (0..100).map(|i| format!("item {s}.{i}")).collect(),
            )
        })
        .collect();
    let mut list = List::sections(sections);
    assert_eq!(list.len(), N);
    let cmds = paint_commands(&mut list, Size::new(320.0, 480.0), &theme);
    assert!(cmds < 450, "sectioned list painted {cmds} commands");
}
