//! Retained widgets, events, painting, focus, and accessibility.

#![allow(missing_docs)]
#![allow(
    clippy::too_many_arguments,
    clippy::type_complexity,
    clippy::upper_case_acronyms
)]

pub mod a11y;
pub mod anim;
pub mod event;
pub mod focus;
pub mod gesture;
pub mod hit_test;
pub mod immediate;
pub mod overlay;
pub mod widget;

pub use sylumo_draw::paint;

/// Adds outline strokes around every widget in `root` for the layout debug overlay.
/// This is always compiled so `Ctrl+Shift+D` works without the `debug-layout` feature. Colors cycle with tree depth.
pub fn debug_outlines(
    painter: &mut paint::Painter,
    root: &dyn widget::Widget,
    theme: &sylumo_core::style::Theme,
) {
    fn walk(
        p: &mut paint::Painter,
        w: &dyn widget::Widget,
        depth: usize,
        theme: &sylumo_core::style::Theme,
    ) {
        let palette = [theme.danger, theme.accent, theme.success, theme.warning];
        let b = w.bounds();
        if b.width() > 0.0 && b.height() > 0.0 {
            p.stroke_rect(b, palette[depth % palette.len()].with_alpha(150), 1.0);
        }
        for c in w.child_widgets() {
            walk(p, c, depth + 1, theme);
        }
    }
    let saved = painter.translation();
    painter.set_translation(sylumo_core::geometry::Point::ZERO);
    walk(painter, root, 0, theme);
    painter.set_translation(saved);
}
