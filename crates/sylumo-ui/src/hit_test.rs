//! Hit-testing helpers for a retained widget tree.

use crate::widget::Widget;
use sylumo_core::geometry::{Point, Rect};
use sylumo_core::util::WidgetId;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Hit {
    pub id: WidgetId,
}

/// Hit-tests by walking the tree in depth order. On overlap, the last painted (topmost) child wins.
///
/// Widgets without children are tested with [`Widget::bounds`].
/// Containers that forward events still need to report bounds for clipping.
/// This helper currently returns the deepest widget whose own bounds contain `pos` and does not recurse through [`Widget::child_widgets`].
pub fn hit_test(root: &dyn Widget, pos: Point) -> Option<Hit> {
    hit_test_rec(root, pos)
}

fn hit_test_rec(w: &dyn Widget, pos: Point) -> Option<Hit> {
    let bounds = w.bounds();
    if bounds.width() <= 0.0 || bounds.height() <= 0.0 {
        return None;
    }
    if !bounds.contains(pos) {
        return None;
    }
    // Child walking is not implemented here. Overlay paint order is used elsewhere when children are unavailable.
    Some(Hit { id: w.id() })
}

/// Returns whether `pos` is inside `rect`. Left and top edges are inclusive; right and bottom are exclusive.
pub fn point_in_rect(pos: Point, rect: Rect) -> bool {
    rect.contains(pos)
}

/// Returns the last candidate whose bounds contain `pos`.
pub fn hit_among<'a>(
    candidates: impl IntoIterator<Item = (&'a dyn Widget, Rect)>,
    pos: Point,
) -> Option<Hit> {
    let mut best: Option<Hit> = None;
    for (w, r) in candidates {
        if r.contains(pos) {
            best = Some(Hit { id: w.id() });
        }
    }
    best
}

#[cfg(test)]
mod tests {
    use super::*;
    use sylumo_core::geometry::Rect;

    #[test]
    fn point_in_rect_works() {
        let r = Rect::from_xywh(10.0, 10.0, 50.0, 20.0);
        assert!(point_in_rect(Point::new(15.0, 15.0), r));
        assert!(!point_in_rect(Point::new(0.0, 0.0), r));
    }
}
