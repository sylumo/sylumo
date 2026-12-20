//! Multilingual / Unicode kitchen sink.

use sylumo::prelude::*;
use sylumo::text::{LayoutOptions, Script, TextAlign, layout_text, script_of_str, visual_order};
use sylumo::widget::{Card, Column, Heading, Label, Padding, Separator};

pub fn run() -> sylumo::Result<()> {
    let samples = [
        ("Latin", "Hello, sylumo!"),
        ("Cyrillic", "Привет, мир!"),
        ("Arabic", "مرحبا بالعالم"),
        ("Hebrew", "שלום עולם"),
        ("Chinese", "你好，世界"),
        ("Japanese", "こんにちは世界"),
        ("Korean", "안녕하세요"),
        ("Greek", "Γειά σου κόσμε"),
        ("Math", "∑ ∫ √ ∞ ≈ ≠"),
        ("Emoji", "✅"),
    ];

    let mut col = Column::new()
        .gap(10.0)
        .child(Heading::new("i18n kitchen sink").scale(sylumo::style::TypeScale::Title));
    col = col.child(Label::new(
        "Scripts detected + BiDi visual order + layout wrap (sys-fonts when available).",
    ));
    col = col.child(Separator::horizontal());

    for (name, text) in samples {
        let script = script_of_str(text);
        let runs = visual_order(text);
        let layout = layout_text(
            text,
            LayoutOptions {
                max_width: 480.0,
                px_size: 14.0,
                align: TextAlign::Left,
                max_lines: 0,
                ellipsis: false,
            },
        );
        let rtl = matches!(script, Script::Arabic | Script::Hebrew) || runs.iter().any(|r| r.rtl);
        let meta = format!(
            "{name} · script={script:?} · rtl={rtl} · lines={} · w={:.0}",
            layout.lines.len(),
            layout.size.width
        );
        col = col.child(
            Card::new().child(
                Column::new()
                    .gap(4.0)
                    .child(Label::new(meta).color(Color::from_rgb(115, 115, 115)))
                    .child(Label::new(text).scale(1.5)),
            ),
        );
    }

    Application::new()?
        .theme(Theme::util_dark())
        .window(WindowOptions::new("sylumo - i18n").size(Size::new(560.0, 720.0)))
        .run(Padding::all(16.0).child(col))
}
