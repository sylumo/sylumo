//! Glyph shaping: simple per-character advances and optional HarfBuzz.

use crate::text::unicode::{is_cjk_wide, is_combining_mark, is_emoji_base, is_regional_indicator};

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum GlyphSource {
    Character(char),
    /// Font glyph index (system font / HarfBuzz).
    GlyphIndex(u32),
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GlyphInfo {
    pub source: GlyphSource,
    pub x_advance: f32,
    pub x_offset: f32,
    /// UTF-8 byte index of the grapheme cluster in the source string.
    pub cluster: usize,
}

#[derive(Debug, Clone, Default)]
pub struct GlyphRun {
    pub glyphs: Vec<GlyphInfo>,
    pub width: f32,
    /// Line height used while shaping.
    pub line_height: f32,
}

/// Shapes `text` with heuristic advances (font files are not required).
pub fn shape_simple(text: &str, px_size: f32) -> GlyphRun {
    shape_with_measurer(text, px_size, &|ch, cluster| {
        estimate_advance(ch, px_size, cluster, text)
    })
}

/// Shapes with a custom advance measurer.
pub fn shape_with_measurer(
    text: &str,
    px_size: f32,
    measure: &dyn Fn(char, usize) -> (GlyphSource, f32),
) -> GlyphRun {
    let mut glyphs = Vec::new();
    let mut width = 0.0_f32;
    let mut byte_idx = 0usize;

    for ch in text.chars() {
        if ch == '\n' {
            byte_idx += ch.len_utf8();
            continue;
        }
        let (source, advance) = measure(ch, byte_idx);
        let offset = 0.0_f32;
        width += advance;
        glyphs.push(GlyphInfo {
            source,
            x_advance: advance,
            x_offset: offset,
            cluster: byte_idx,
        });
        byte_idx += ch.len_utf8();
    }

    GlyphRun {
        glyphs,
        width,
        line_height: px_size * 1.2,
    }
}

fn estimate_advance(ch: char, px_size: f32, _cluster: usize, _text: &str) -> (GlyphSource, f32) {
    let adv = if is_combining_mark(ch) {
        0.0
    } else if is_cjk_wide(ch) || is_emoji_base(ch) || is_regional_indicator(ch) {
        px_size
    } else {
        px_size * 0.6
    };
    (GlyphSource::Character(ch), adv)
}

/// Shapes with system-font metrics when `feature = "sys-fonts"` and `font` is given.
#[cfg(feature = "sys-fonts")]
pub fn shape_with_sys_font(text: &str, px_size: f32, font: &crate::text::SysFont) -> GlyphRun {
    shape_with_measurer(text, px_size, &|ch, cluster| {
        let adv = font
            .char_advance(ch)
            .unwrap_or_else(|| estimate_advance(ch, px_size, cluster, text).1);
        (GlyphSource::Character(ch), adv)
    })
}

/// Entry point: prefers HarfBuzz when it is enabled, otherwise simple shaping.
pub fn shape(text: &str, px_size: f32) -> GlyphRun {
    #[cfg(feature = "harfbuzz")]
    {
        return crate::text::harfbuzz::shape(text, px_size);
    }
    #[cfg(not(feature = "harfbuzz"))]
    {
        shape_simple(text, px_size)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn combining_zero_width() {
        let text = "e\u{0301}";
        let run = shape_simple(text, 16.0);
        let marks: f32 = run
            .glyphs
            .iter()
            .filter(|g| matches!(g.source, GlyphSource::Character(c) if c == '\u{0301}'))
            .map(|g| g.x_advance)
            .sum();
        assert_eq!(marks, 0.0);
    }

    #[test]
    fn cjk_wide_advance() {
        let run = shape_simple("字", 20.0);
        assert!((run.width - 20.0).abs() < 0.01);
    }
}
