//! Immediate-mode helper demo (headless PPM + optional overlay widget window).

use std::path::PathBuf;
use sylumo::geometry::{Point, Rect, Size};
use sylumo::immediate::render_immediate_frame;
use sylumo::prelude::*;
use sylumo::style::Theme;

pub fn run() -> sylumo::Result<()> {
    let theme = Theme::util_dark();
    let mut hot = None;
    let mut active = None;
    let mut value = 0.35_f32;
    let mut clicks = 0_u32;

    for frame in 0..3 {
        let mouse = Point::new(50.0, 50.0);
        let clicked = frame == 1;
        let down = frame == 1;
        let fb = render_immediate_frame(
            &theme,
            Size::new(320.0, 180.0),
            mouse,
            down,
            clicked,
            &mut hot,
            &mut active,
            |im| {
                im.label(
                    Point::new(16.0, 16.0),
                    &format!("Immediate mode - clicks={clicks}"),
                    theme.foreground,
                );
                if im.button(Rect::from_xywh(16.0, 40.0, 100.0, 28.0), "Click") {
                    clicks += 1;
                }
                value = im.slider(Rect::from_xywh(16.0, 90.0, 200.0, 24.0), value, "vol");
                im.label(
                    Point::new(16.0, 130.0),
                    &format!("slider={value:.2}"),
                    theme.fg_muted,
                );
            },
        );
        if frame == 2 {
            let path = PathBuf::from("target/immediate_demo.ppm");
            if let Some(parent) = path.parent() {
                let _ = std::fs::create_dir_all(parent);
            }
            fb.write_ppm(&path)?;
            println!("wrote {} (clicks={clicks})", path.display());
        }
    }

    Application::new()?
        .window(WindowOptions::new("sylumo - immediate").size(Size::new(360.0, 160.0)))
        .run(Center::new(
            Column::new()
                .gap(8.0)
                .align(Align::Center)
                .child(Label::new("Immediate demo").scale(2.0))
                .child(Label::new(format!("clicks={clicks}, slider={value:.2}")))
                .child(
                    Label::new("See target/immediate_demo.ppm")
                        .color(Color::from_rgb(120, 128, 140)),
                ),
        ))
}
