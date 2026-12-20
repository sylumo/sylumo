//! FreeType smoke test (feature `sys-fonts`).

#![cfg(feature = "sys-fonts")]

use sylumo::color::Color;
use sylumo::geometry::{Point, Rect};
use sylumo::gfx::Framebuffer;
use sylumo::text::SysFont;

#[test]
fn load_and_draw_embedded_plex() {
    let font = SysFont::embedded_sans(18).expect("embedded IBM Plex Sans");
    let mut fb = Framebuffer::new(128, 48);
    fb.clear(Color::WHITE);
    let before = fb.pixel_hash();
    font.draw_text(
        &mut fb,
        Point::new(4.0, 4.0),
        "Hello / Привет",
        Color::BLACK,
        Rect::from_xywh(0.0, 0.0, 128.0, 48.0),
    );
    assert_ne!(before, fb.pixel_hash());
}

#[test]
fn embedded_mono_loads() {
    let font = SysFont::embedded_mono(14).expect("embedded IBM Plex Mono");
    assert_eq!(font.pixel_size(), 14);
    assert!(font.measure_width("code") > 0.0);
}
