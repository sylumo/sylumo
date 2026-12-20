//! Image - procedural RGBA checkerboard.

use sylumo::prelude::*;
use sylumo::style::TypeScale;
use sylumo::widget::Image;

fn checkerboard(w: u32, h: u32, cell: u32) -> Image {
    let mut pixels = vec![0u8; (w * h * 4) as usize];
    for y in 0..h {
        for x in 0..w {
            let on = ((x / cell) + (y / cell)).is_multiple_of(2);
            let i = ((y * w + x) * 4) as usize;
            let v = if on { 40 } else { 200 };
            pixels[i] = v;
            pixels[i + 1] = v;
            pixels[i + 2] = if on { 80 } else { 210 };
            pixels[i + 3] = 255;
        }
    }
    Image::rgba(w, h, pixels)
}

pub fn run() -> sylumo::Result<()> {
    let root = Padding::all(16.0).child(
        Column::new()
            .gap(12.0)
            .child(Heading::new("Image").scale(TypeScale::Title))
            .child(Label::new(
                "Raw RGBA buffer (PNG/JPEG via features png/jpeg).",
            ))
            .child(checkerboard(240, 160, 16)),
    );

    Application::new()?
        .theme(Theme::util_dark())
        .window(WindowOptions::new("sylumo - image").size(Size::new(420.0, 320.0)))
        .run(root)
}
