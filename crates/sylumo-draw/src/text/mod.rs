//! Text stack: Unicode analysis, BiDi, shaping, and layout.
//! With `sys-fonts`, UI text uses FreeType FFI and embedded IBM Plex. OS fallback fonts may still be used for CJK and emoji. Without `sys-fonts`, drawing uses an 8x8 bitmap.

mod caret;
mod font;

pub mod bidi;
pub mod cache;
pub mod fallback;
pub mod layout;
pub mod rich;
pub mod shaper;
pub mod unicode;

#[cfg(feature = "harfbuzz")]
pub mod harfbuzz;

#[cfg(feature = "sys-fonts")]
pub mod sys_font;

pub use font::{
    Font, bidi_display_segments, bidi_run_visual_string, needs_bidi, px_for_scale, px_for_scale_dpi,
};

pub use bidi::{BidiRun, visual_order, visual_order_fallback};
pub use cache::{ShapeCache, ShapeCacheStats, ShapeKey};
pub use fallback::{FontChain, FontFamily, FontRole};
pub use layout::{LayoutLine, LayoutOptions, TextAlign, TextLayout, layout_text};
pub use rich::{RichText, SpanStyle, TextSpan};
#[cfg(feature = "sys-fonts")]
pub use shaper::shape_with_sys_font;
pub use shaper::{GlyphInfo, GlyphRun, GlyphSource, shape, shape_simple, shape_with_measurer};
pub use unicode::{
    Graphemes, Script, cjk_break_opportunity, grapheme_count, grapheme_offsets, is_cjk_wide,
    is_combining_mark, is_emoji_base, is_regional_indicator, is_rtl_script, is_variation_selector,
    script_of, script_of_str,
};

#[cfg(feature = "sys-fonts")]
pub use sys_font::SysFont;

use sylumo_core::geometry::Size;

/// Ellipsizes `text` with the default UI font. See [`Font::ellipsize`].
pub fn ellipsize(text: &str, max_width: f32, scale: f32) -> String {
    Font::new().ellipsize(text, max_width, scale)
}

/// Minimally shaped text run.
#[derive(Debug, Clone)]
pub struct TextRun {
    pub text: String,
    /// Scale relative to body text size (`1.0` ≈ 13px with embedded Plex, or an 8px bitmap cell).
    pub scale: f32,
    /// Draw with the embedded monospace font (IBM Plex Mono when `sys-fonts` is enabled).
    pub mono: bool,
}

impl TextRun {
    pub fn new(text: impl Into<String>, scale: f32) -> Self {
        Self {
            text: text.into(),
            scale: scale.max(0.5),
            mono: false,
        }
    }

    pub fn mono(text: impl Into<String>, scale: f32) -> Self {
        Self {
            text: text.into(),
            scale: scale.max(0.5),
            mono: true,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TextMetrics {
    pub width: f32,
    pub height: f32,
    /// Ascent measured from the top.
    pub ascent: f32,
}

/// Measurement and wrapping helpers on top of [`Font`].
impl Font {
    /// Soft-wraps `text` to `max_width`.
    pub fn wrap(&self, text: &str, scale: f32, max_width: f32) -> Vec<String> {
        let mut lines = Vec::new();
        for paragraph in text.split('\n') {
            if paragraph.is_empty() {
                lines.push(String::new());
                continue;
            }
            let mut current = String::new();
            let mut width = 0.0_f32;
            for ch in paragraph.chars() {
                let w = self.char_width(ch, scale);
                if width + w > max_width && !current.is_empty() {
                    lines.push(std::mem::take(&mut current));
                    width = 0.0;
                }
                current.push(ch);
                width += w;
            }
            lines.push(current);
        }
        lines
    }

    fn char_width(&self, ch: char, scale: f32) -> f32 {
        #[cfg(feature = "sys-fonts")]
        {
            let px = px_for_scale(scale);
            if let Ok(w) = crate::text::SysFont::with_embedded_sans(px, |sf| {
                sf.char_advance_fb(ch).unwrap_or(px as f32 * 0.5)
            }) {
                return w;
            }
        }
        #[cfg(not(feature = "sys-fonts"))]
        let _ = ch;
        self.cell_width() as f32 * scale.max(0.5)
    }

    /// UI text line height at the given scale.
    pub fn line_height(&self, scale: f32) -> f32 {
        #[cfg(feature = "sys-fonts")]
        {
            px_for_scale(scale) as f32 * 1.25
        }
        #[cfg(not(feature = "sys-fonts"))]
        {
            self.cell_height() as f32 * scale.max(0.5)
        }
    }

    /// Measures the size of a wrapped text block.
    pub fn measure_wrapped(&self, text: &str, scale: f32, max_width: f32) -> TextMetrics {
        let lines = self.wrap(text, scale, max_width);
        let cell_h = self.line_height(scale);
        let width = lines
            .iter()
            .map(|l| self.measure_line(l, scale).width)
            .fold(0.0_f32, f32::max)
            .min(max_width);
        let height = lines.len() as f32 * cell_h;
        TextMetrics {
            width,
            height,
            ascent: cell_h,
        }
    }

    pub fn measure_line(&self, text: &str, scale: f32) -> TextMetrics {
        #[cfg(feature = "sys-fonts")]
        {
            let px = px_for_scale(scale);
            if let Ok(m) = crate::text::SysFont::with_embedded_sans(px, |sf| TextMetrics {
                width: sf.measure_width(text),
                height: self.line_height(scale),
                ascent: self.line_height(scale),
            }) {
                return m;
            }
        }
        let cell_w = self.cell_width() as f32 * scale.max(0.5);
        let cell_h = self.line_height(scale);
        TextMetrics {
            width: text.chars().count() as f32 * cell_w,
            height: cell_h,
            ascent: cell_h,
        }
    }

    /// Width of `text` for **caret / selection positioning**.
    /// With the `harfbuzz` feature, this is the sum of HarfBuzz-shaped advances (what [`Font::draw_run`] paints, including kerning and ligatures), using OS fallback advances for characters missing from Plex.
    /// Without that feature, or for right-to-left text, this equals [`Font::measure_line`]`.width`.
    pub fn measure_prefix(&self, text: &str, scale: f32) -> f32 {
        #[cfg(all(feature = "sys-fonts", feature = "harfbuzz"))]
        {
            if !text.is_empty() && !font::needs_bidi(text) {
                let px = px_for_scale(scale);
                let shaped = crate::text::harfbuzz::shape(text, px as f32);
                let mut width = 0.0_f32;
                let mut ok = !shaped.glyphs.is_empty();
                for g in &shaped.glyphs {
                    match g.source {
                        GlyphSource::GlyphIndex(0) => {
                            let ch = text.get(g.cluster..).and_then(|t| t.chars().next());
                            let adv = ch.and_then(|c| {
                                SysFont::with_embedded_sans(px, |sf| sf.char_advance_fb(c))
                                    .ok()
                                    .flatten()
                            });
                            width += adv.unwrap_or(g.x_advance);
                        }
                        GlyphSource::GlyphIndex(_) => width += g.x_advance,
                        GlyphSource::Character(_) => {
                            ok = false;
                            break;
                        }
                    }
                }
                if ok {
                    return width;
                }
            }
        }
        self.measure_line(text, scale).width
    }

    /// Truncates `text` (a single line) so it fits `max_width` logical px at `scale`, appending `...` when anything was cut.
    /// Cuts on grapheme boundaries and trims trailing whitespace before the ellipsis.
    /// Returns `text` unchanged if it already fits, or an empty string if even the ellipsis does not fit.
    pub fn ellipsize(&self, text: &str, max_width: f32, scale: f32) -> String {
        if self.measure_line(text, scale).width <= max_width {
            return text.to_string();
        }
        #[cfg(feature = "sys-fonts")]
        const ELLIPSIS: &str = "...";
        #[cfg(not(feature = "sys-fonts"))]
        const ELLIPSIS: &str = "...";
        let budget = max_width - self.measure_line(ELLIPSIS, scale).width;
        if budget < 0.0 {
            return String::new();
        }
        // Largest grapheme prefix (0..=n) whose width fits in `budget`.
        let mut ends = grapheme_offsets(text);
        ends.push(text.len());
        let (mut lo, mut hi) = (0usize, ends.len() - 1);
        while lo < hi {
            let mid = (lo + hi).div_ceil(2);
            if self.measure_line(&text[..ends[mid]], scale).width <= budget {
                lo = mid;
            } else {
                hi = mid - 1;
            }
        }
        let mut out = text[..ends[lo]].trim_end().to_string();
        out.push_str(ELLIPSIS);
        out
    }

    pub fn size_of(&self, text: &str, scale: f32) -> Size {
        let m = self.measure_line(text, scale);
        Size::new(m.width, m.height)
    }
}
#[cfg(test)]
mod ellipsis_tests {
    use super::*;

    #[test]
    fn fits_unchanged() {
        let f = Font::new();
        assert_eq!(f.ellipsize("Hello", 1000.0, 1.0), "Hello");
    }

    #[test]
    fn truncates_with_ellipsis_within_width() {
        let f = Font::new();
        let text = "The quick brown fox jumps over the lazy dog";
        let full = f.measure_line(text, 1.0).width;
        let max = full / 2.0;
        let out = f.ellipsize(text, max, 1.0);
        assert!(out.ends_with('…') || out.ends_with("..."), "{out}");
        assert!(out.len() < text.len() + 3);
        assert!(f.measure_line(&out, 1.0).width <= max + 0.01, "{out}");
        assert!(text.starts_with(out.trim_end_matches(['…', '.'])));
        assert_eq!(ellipsize(text, max, 1.0), out);
    }

    #[test]
    fn tiny_width_gives_empty() {
        assert_eq!(Font::new().ellipsize("Hello world", 1.0, 1.0), "");
    }

    #[test]
    fn keeps_graphemes_whole() {
        let f = Font::new();
        let text = "e\u{0301}e\u{0301}e\u{0301}e\u{0301}e\u{0301}e\u{0301}";
        let out = f.ellipsize(text, f.measure_line(text, 1.0).width / 2.0, 1.0);
        let body = out.trim_end_matches(['…', '.']);
        assert!(!body.ends_with('\u{0301}') || body.chars().count().is_multiple_of(2));
    }
}

#[cfg(all(test, feature = "sys-fonts"))]
mod prefix_tests {
    use super::*;

    #[test]
    fn measure_prefix_is_monotonic_and_close_to_measure_line() {
        let f = Font::new();
        let text = "Hello, sylumo! Typography";
        let mut prev = 0.0;
        for end in (0..=text.len()).filter(|i| text.is_char_boundary(*i)) {
            let w = f.measure_prefix(&text[..end], 1.0);
            assert!(w + 0.5 >= prev, "prefix {end}: {w} < {prev}");
            prev = w;
        }
        // Shaped (fractional) and integer-fitted advances should stay within about 10%.
        let line = f.measure_line(text, 1.0).width;
        assert!((prev - line).abs() <= line * 0.1 + 2.0, "{prev} vs {line}");
        assert_eq!(f.measure_prefix("", 1.0), 0.0);
    }
}
