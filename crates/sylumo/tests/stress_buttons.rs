//! Stress: 1000 buttons in a Column must lay out and paint headlessly.

use std::time::{Duration, Instant};
use sylumo::geometry::{Point, Size};
use sylumo::layout::{Constraints, LayoutCx};
use sylumo::prelude::*;
use sylumo::widget::Button;

const N: usize = 1000;

fn column() -> Column {
    let mut col = Column::new().gap(4.0);
    for i in 0..N {
        col = col.child(Button::new(format!("Button {i}")));
    }
    col
}

#[test]
fn thousand_buttons_layout_stacks_all_children() {
    let theme = Theme::util_light();
    let mut col = column();
    let mut lcx = LayoutCx {
        origin: Point::ZERO,
        theme: &theme,
        scale: 1.0,
        safe_insets: sylumo::geometry::Insets::ZERO,
        ime_insets: sylumo::geometry::Insets::ZERO,
    };
    let size = col.layout(&mut lcx, Constraints::loose(Size::new(300.0, 1.0e6)));
    let kids = col.child_widgets();
    assert_eq!(kids.len(), N);
    let first = kids[0].bounds();
    let last = kids[N - 1].bounds();
    assert!(last.top() > first.top() + (N as f32 - 1.0) * first.height());
    assert!(size.height >= last.bottom() - 0.5, "{size:?} vs {last:?}");
    for w in kids.windows(2) {
        assert!(w[1].bounds().top() >= w[0].bounds().bottom());
    }
}

#[test]
fn thousand_buttons_render_once() {
    let theme = Theme::util_light();
    let mut col = column();
    let start = Instant::now();
    let fb = Application::render_once(&theme, Size::new(320.0, 600.0), &mut col).unwrap();
    let elapsed = start.elapsed();
    assert_eq!((fb.width(), fb.height()), (320, 600));
    assert!(
        fb.pixels()
            .chunks(4)
            .any(|p| p[..3] != [theme.background.r, theme.background.g, theme.background.b])
    );
    assert!(
        elapsed < Duration::from_secs(30),
        "render_once took {elapsed:?}"
    );
}
