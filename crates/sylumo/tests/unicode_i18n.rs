//! Unicode / i18n smoke tests.

use sylumo::text::{
    LayoutOptions, Script, TextAlign, grapheme_count, layout_text, script_of_str, visual_order,
};

#[test]
fn scripts_detected() {
    assert_eq!(script_of_str("Hello"), Script::Latin);
    assert_eq!(script_of_str("Привет"), Script::Cyrillic);
    assert_eq!(script_of_str("مرحبا"), Script::Arabic);
    assert_eq!(script_of_str("你好"), Script::Han);
    assert_eq!(script_of_str("こんにちは"), Script::Hiragana);
    assert_eq!(script_of_str("안녕하세요"), Script::Hangul);
    assert_eq!(script_of_str("שלום"), Script::Hebrew);
}

#[test]
fn fixtures_layout_without_panic() {
    let samples = [
        "Hello",
        "Привет",
        "مرحبا",
        "你好",
        "こんにちは",
        "안녕하세요",
        "שלום",
        "👨‍👩‍👧‍👦",
        "∑∫√",
        "✅",
    ];
    for s in samples {
        let _ = visual_order(s);
        let layout = layout_text(
            s,
            LayoutOptions {
                max_width: 200.0,
                px_size: 14.0,
                align: TextAlign::Left,
                max_lines: 0,
                ellipsis: false,
            },
        );
        assert!(!layout.lines.is_empty() || s.is_empty());
    }
}

#[test]
fn grapheme_keeps_family_emoji() {
    let s = "👨‍👩‍👧‍👦";
    assert_eq!(grapheme_count(s), 1);
}

#[test]
fn cjk_wraps_to_multiple_lines() {
    let s = "你好世界你好世界你好世界你好世界";
    let layout = layout_text(
        s,
        LayoutOptions {
            max_width: 40.0,
            px_size: 16.0,
            align: TextAlign::Left,
            max_lines: 0,
            ellipsis: false,
        },
    );
    assert!(layout.lines.len() > 1);
}
