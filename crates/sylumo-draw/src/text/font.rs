//! UI typeface: embedded IBM Plex through FreeType when `sys-fonts` is enabled, otherwise an 8x8 bitmap.
//! Bitmap glyph data is inspired by the public-domain font8x8_basic.

use crate::gfx::Framebuffer;
use crate::text::TextRun;
use sylumo_core::color::Color;
use sylumo_core::geometry::{Point, Rect};

/// Logical pixel size for text `scale` (`1.0` ≈ body text / 13px with Plex).
pub fn px_for_scale(scale: f32) -> u32 {
    (13.0 * scale.max(0.5)).round().max(8.0) as u32
}

/// Physical glyph size in pixels for text `scale` on a display with `dpi` physical pixels per logical pixel: `px_for_scale(scale) * dpi`, rounded.
pub fn px_for_scale_dpi(scale: f32, dpi: f32) -> u32 {
    let dpi = if dpi.is_finite() && dpi > 0.0 {
        dpi
    } else {
        1.0
    };
    (px_for_scale(scale) as f32 * dpi).round().max(1.0) as u32
}

/// Typeface used for measurement and drawing.
#[derive(Debug, Clone)]
pub struct Font {
    /// Logical bitmap cell width in pixels (fallback).
    cell_w: u32,
    /// Logical bitmap cell height in pixels (fallback).
    cell_h: u32,
}

impl Default for Font {
    fn default() -> Self {
        Self::new()
    }
}

impl Font {
    pub fn new() -> Self {
        Self {
            cell_w: 8,
            cell_h: 8,
        }
    }
    /// Cell width (bitmap fallback).
    pub fn cell_width(&self) -> u32 {
        self.cell_w
    }
    /// Cell height (bitmap fallback).
    pub fn cell_height(&self) -> u32 {
        self.cell_h
    }

    fn glyph_rows(ch: char) -> [u8; 8] {
        let c = ch as u32;
        if (32..=126).contains(&c) {
            GLYPHS[(c - 32) as usize]
        } else {
            [0xFF, 0x81, 0x81, 0x81, 0x81, 0x81, 0x81, 0xFF]
        }
    }

    /// Draws a text run into the framebuffer.
    ///
    /// Runs that contain right-to-left scripts (Hebrew, Arabic) are reordered through [`crate::text::visual_order`]: segments are laid out left to right in visual order, and RTL segments are drawn with reversed glyphs (and mirrored brackets).
    /// Pure LTR text takes the previous fast path, so existing golden hashes are unaffected.
    pub fn draw_run(
        &self,
        fb: &mut Framebuffer,
        pos: Point,
        run: &TextRun,
        color: Color,
        clip: Rect,
    ) {
        self.draw_run_scaled(fb, pos, run, color, clip, 1.0);
    }

    /// Like [`Font::draw_run`] for a physical-pixel framebuffer: `pos` and `clip` are already physical, and glyphs are rasterized at `px_for_scale(run.scale) * dpi` pixels.
    /// Measurement stays logical ([`Font::measure_line`]); multiply by `dpi` to compare with this output.
    pub fn draw_run_scaled(
        &self,
        fb: &mut Framebuffer,
        pos: Point,
        run: &TextRun,
        color: Color,
        clip: Rect,
        dpi: f32,
    ) {
        if needs_bidi(&run.text) {
            let mut x = pos.x;
            for seg in bidi_display_segments(&run.text) {
                if seg.is_empty() {
                    continue;
                }
                let sub = TextRun {
                    text: seg,
                    scale: run.scale,
                    mono: run.mono,
                };
                self.draw_run_ltr(fb, Point::new(x, pos.y), &sub, color, clip, dpi);
                x += self.measure_line(&sub.text, run.scale).width * dpi;
            }
            return;
        }
        self.draw_run_ltr(fb, pos, run, color, clip, dpi);
    }

    /// Draws glyphs strictly left to right in the given string order.
    fn draw_run_ltr(
        &self,
        fb: &mut Framebuffer,
        pos: Point,
        run: &TextRun,
        color: Color,
        clip: Rect,
        dpi: f32,
    ) {
        #[cfg(all(feature = "sys-fonts", feature = "harfbuzz"))]
        if !run.mono {
            let px = px_for_scale_dpi(run.scale, dpi);
            let shaped = crate::text::harfbuzz::shape(&run.text, px as f32);
            let glyph_ids: Vec<(u32, f32, f32, usize)> = shaped
                .glyphs
                .iter()
                .filter_map(|g| match g.source {
                    crate::text::GlyphSource::GlyphIndex(i) => {
                        Some((i, g.x_advance, g.x_offset, g.cluster))
                    }
                    crate::text::GlyphSource::Character(_) => None,
                })
                .collect();
            if !glyph_ids.is_empty()
                && crate::text::SysFont::with_embedded_sans(px, |sf| {
                    sf.draw_glyphs_with_text(fb, pos, &run.text, &glyph_ids, color, clip);
                })
                .is_ok()
            {
                return;
            }
        }
        #[cfg(feature = "sys-fonts")]
        {
            let px = px_for_scale_dpi(run.scale, dpi);
            let drawn = if run.mono {
                crate::text::SysFont::with_embedded_mono(px, |sf| {
                    sf.draw_text(fb, pos, &run.text, color, clip);
                })
            } else {
                crate::text::SysFont::with_embedded_sans(px, |sf| {
                    sf.draw_text(fb, pos, &run.text, color, clip);
                })
            };
            if drawn.is_ok() {
                return;
            }
        }
        if dpi != 1.0 {
            let scaled = TextRun {
                text: run.text.clone(),
                scale: run.scale * dpi,
                mono: run.mono,
            };
            self.draw_run_bitmap(fb, pos, &scaled, color, clip);
        } else {
            self.draw_run_bitmap(fb, pos, run, color, clip);
        }
    }

    fn draw_run_bitmap(
        &self,
        fb: &mut Framebuffer,
        pos: Point,
        run: &TextRun,
        color: Color,
        clip: Rect,
    ) {
        let scale = run.scale.max(0.5);
        let mut x = pos.x;
        let y = pos.y;
        let step = self.cell_w as f32 * scale;
        for ch in run.text.chars() {
            if ch == '\n' {
                continue;
            }
            let rows = Self::glyph_rows(ch);
            if (scale - 1.0).abs() < f32::EPSILON {
                fb.blit_glyph_mask(
                    x.round() as i32,
                    y.round() as i32,
                    self.cell_w,
                    self.cell_h,
                    &rows,
                    color,
                    clip,
                );
            } else {
                let dw = (self.cell_w as f32 * scale).round().max(1.0) as i32;
                let dh = (self.cell_h as f32 * scale).round().max(1.0) as i32;
                for py in 0..dh {
                    for px in 0..dw {
                        let sx = (px as f32 / scale) as usize;
                        let sy = (py as f32 / scale) as usize;
                        if sy < 8 && sx < 8 && rows[sy] & (0x80 >> sx) != 0 {
                            let gx = x.round() as i32 + px;
                            let gy = y.round() as i32 + py;
                            if clip.contains(Point::new(gx as f32, gy as f32)) {
                                fb.put_pixel(gx, gy, color);
                            }
                        }
                    }
                }
            }
            x += step;
        }
    }
}

/// Whether `text` contains a right-to-left script (BiDi reordering is required).
pub fn needs_bidi(text: &str) -> bool {
    text.chars().any(crate::text::unicode::is_rtl_script)
}

fn mirror_char(c: char) -> char {
    match c {
        '(' => ')',
        ')' => '(',
        '[' => ']',
        ']' => '[',
        '{' => '}',
        '}' => '{',
        '<' => '>',
        '>' => '<',
        '«' => '»',
        '»' => '«',
        other => other,
    }
}

/// Splits `text` into strings in *visual* left-to-right order, ready to paint in sequence.
/// RTL runs are reversed by grapheme cluster (so combining marks stay with their base) with mirrored paired brackets.
pub fn bidi_display_segments(text: &str) -> Vec<String> {
    crate::text::bidi::visual_order(text)
        .into_iter()
        .map(|run| bidi_run_visual_string(&text[run.start..run.end], run.rtl))
        .collect()
}

/// Visual form (drawn left to right) of the logical `slice` of one BiDi run: RTL runs are reversed by grapheme cluster with mirrored brackets.
pub fn bidi_run_visual_string(slice: &str, rtl: bool) -> String {
    use crate::text::unicode::Graphemes;
    if rtl {
        let clusters: Vec<&str> = Graphemes::new(slice).collect();
        clusters
            .iter()
            .rev()
            .flat_map(|g| g.chars().map(mirror_char).collect::<Vec<_>>())
            .collect()
    } else {
        slice.to_string()
    }
}

const GLYPHS: [[u8; 8]; 95] = [
    [0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00], // ' '
    [0x18, 0x3C, 0x3C, 0x18, 0x18, 0x00, 0x18, 0x00], // '!'
    [0x36, 0x36, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00], // '"'
    [0x36, 0x36, 0x7F, 0x36, 0x7F, 0x36, 0x36, 0x00], // '#'
    [0x0C, 0x3E, 0x03, 0x1E, 0x30, 0x1F, 0x0C, 0x00], // '$'
    [0x00, 0x63, 0x33, 0x18, 0x0C, 0x66, 0x63, 0x00], // '%'
    [0x1C, 0x36, 0x1C, 0x6E, 0x3B, 0x33, 0x6E, 0x00], // '&'
    [0x06, 0x06, 0x03, 0x00, 0x00, 0x00, 0x00, 0x00], // "'"
    [0x18, 0x0C, 0x06, 0x06, 0x06, 0x0C, 0x18, 0x00], // '('
    [0x06, 0x0C, 0x18, 0x18, 0x18, 0x0C, 0x06, 0x00], // ')'
    [0x00, 0x66, 0x3C, 0xFF, 0x3C, 0x66, 0x00, 0x00], // '*'
    [0x00, 0x0C, 0x0C, 0x3F, 0x0C, 0x0C, 0x00, 0x00], // '+'
    [0x00, 0x00, 0x00, 0x00, 0x00, 0x0C, 0x0C, 0x06], // ','
    [0x00, 0x00, 0x00, 0x3F, 0x00, 0x00, 0x00, 0x00], // '-'
    [0x00, 0x00, 0x00, 0x00, 0x00, 0x0C, 0x0C, 0x00], // '.'
    [0x60, 0x30, 0x18, 0x0C, 0x06, 0x03, 0x01, 0x00], // '/'
    [0x3E, 0x63, 0x73, 0x7B, 0x6F, 0x67, 0x3E, 0x00], // '0'
    [0x0C, 0x0E, 0x0C, 0x0C, 0x0C, 0x0C, 0x3F, 0x00], // '1'
    [0x1E, 0x33, 0x30, 0x1C, 0x06, 0x33, 0x3F, 0x00], // '2'
    [0x1E, 0x33, 0x30, 0x1C, 0x30, 0x33, 0x1E, 0x00], // '3'
    [0x38, 0x3C, 0x36, 0x33, 0x7F, 0x30, 0x78, 0x00], // '4'
    [0x3F, 0x03, 0x1F, 0x30, 0x30, 0x33, 0x1E, 0x00], // '5'
    [0x1C, 0x06, 0x03, 0x1F, 0x33, 0x33, 0x1E, 0x00], // '6'
    [0x3F, 0x33, 0x30, 0x18, 0x0C, 0x0C, 0x0C, 0x00], // '7'
    [0x1E, 0x33, 0x33, 0x1E, 0x33, 0x33, 0x1E, 0x00], // '8'
    [0x1E, 0x33, 0x33, 0x3E, 0x30, 0x18, 0x0E, 0x00], // '9'
    [0x00, 0x0C, 0x0C, 0x00, 0x00, 0x0C, 0x0C, 0x00], // ':'
    [0x00, 0x0C, 0x0C, 0x00, 0x00, 0x0C, 0x0C, 0x06], // ';'
    [0x18, 0x0C, 0x06, 0x03, 0x06, 0x0C, 0x18, 0x00], // '<'
    [0x00, 0x00, 0x3F, 0x00, 0x00, 0x3F, 0x00, 0x00], // '='
    [0x06, 0x0C, 0x18, 0x30, 0x18, 0x0C, 0x06, 0x00], // '>'
    [0x1E, 0x33, 0x30, 0x18, 0x0C, 0x00, 0x0C, 0x00], // '?'
    [0x3E, 0x63, 0x7B, 0x7B, 0x7B, 0x03, 0x1E, 0x00], // '@'
    [0x0C, 0x1E, 0x33, 0x33, 0x3F, 0x33, 0x33, 0x00], // 'A'
    [0x3F, 0x66, 0x66, 0x3E, 0x66, 0x66, 0x3F, 0x00], // 'B'
    [0x3C, 0x66, 0x03, 0x03, 0x03, 0x66, 0x3C, 0x00], // 'C'
    [0x1F, 0x36, 0x66, 0x66, 0x66, 0x36, 0x1F, 0x00], // 'D'
    [0x7F, 0x46, 0x16, 0x1E, 0x16, 0x46, 0x7F, 0x00], // 'E'
    [0x7F, 0x46, 0x16, 0x1E, 0x16, 0x06, 0x0F, 0x00], // 'F'
    [0x3C, 0x66, 0x03, 0x03, 0x73, 0x66, 0x7C, 0x00], // 'G'
    [0x33, 0x33, 0x33, 0x3F, 0x33, 0x33, 0x33, 0x00], // 'H'
    [0x1E, 0x0C, 0x0C, 0x0C, 0x0C, 0x0C, 0x1E, 0x00], // 'I'
    [0x78, 0x30, 0x30, 0x30, 0x33, 0x33, 0x1E, 0x00], // 'J'
    [0x67, 0x66, 0x36, 0x1E, 0x36, 0x66, 0x67, 0x00], // 'K'
    [0x0F, 0x06, 0x06, 0x06, 0x46, 0x66, 0x7F, 0x00], // 'L'
    [0x63, 0x77, 0x7F, 0x6B, 0x63, 0x63, 0x63, 0x00], // 'M'
    [0x63, 0x67, 0x6F, 0x7B, 0x73, 0x63, 0x63, 0x00], // 'N'
    [0x1C, 0x36, 0x63, 0x63, 0x63, 0x36, 0x1C, 0x00], // 'O'
    [0x3F, 0x66, 0x66, 0x3E, 0x06, 0x06, 0x0F, 0x00], // 'P'
    [0x1E, 0x33, 0x33, 0x33, 0x3B, 0x1E, 0x38, 0x00], // 'Q'
    [0x3F, 0x66, 0x66, 0x3E, 0x36, 0x66, 0x67, 0x00], // 'R'
    [0x1E, 0x33, 0x07, 0x0E, 0x38, 0x33, 0x1E, 0x00], // 'S'
    [0x3F, 0x2D, 0x0C, 0x0C, 0x0C, 0x0C, 0x1E, 0x00], // 'T'
    [0x33, 0x33, 0x33, 0x33, 0x33, 0x33, 0x3F, 0x00], // 'U'
    [0x33, 0x33, 0x33, 0x33, 0x33, 0x1E, 0x0C, 0x00], // 'V'
    [0x63, 0x63, 0x63, 0x6B, 0x7F, 0x77, 0x63, 0x00], // 'W'
    [0x63, 0x63, 0x36, 0x1C, 0x1C, 0x36, 0x63, 0x00], // 'X'
    [0x33, 0x33, 0x33, 0x1E, 0x0C, 0x0C, 0x1E, 0x00], // 'Y'
    [0x3F, 0x31, 0x18, 0x0C, 0x06, 0x23, 0x3F, 0x00], // 'Z'
    [0x1E, 0x06, 0x06, 0x06, 0x06, 0x06, 0x1E, 0x00], // '['
    [0x03, 0x06, 0x0C, 0x18, 0x30, 0x60, 0x40, 0x00], // '\\'
    [0x1E, 0x18, 0x18, 0x18, 0x18, 0x18, 0x1E, 0x00], // ']'
    [0x08, 0x1C, 0x36, 0x63, 0x00, 0x00, 0x00, 0x00], // '^'
    [0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0xFF], // '_'
    [0x0C, 0x0C, 0x18, 0x00, 0x00, 0x00, 0x00, 0x00], // '`'
    [0x00, 0x00, 0x1E, 0x30, 0x3E, 0x33, 0x6E, 0x00], // 'a'
    [0x07, 0x06, 0x06, 0x3E, 0x66, 0x66, 0x3B, 0x00], // 'b'
    [0x00, 0x00, 0x1E, 0x33, 0x03, 0x33, 0x1E, 0x00], // 'c'
    [0x38, 0x30, 0x30, 0x3E, 0x33, 0x33, 0x6E, 0x00], // 'd'
    [0x00, 0x00, 0x1E, 0x33, 0x3F, 0x03, 0x1E, 0x00], // 'e'
    [0x1C, 0x36, 0x06, 0x0F, 0x06, 0x06, 0x0F, 0x00], // 'f'
    [0x00, 0x00, 0x6E, 0x33, 0x33, 0x3E, 0x30, 0x1F], // 'g'
    [0x07, 0x06, 0x36, 0x6E, 0x66, 0x66, 0x67, 0x00], // 'h'
    [0x0C, 0x00, 0x0E, 0x0C, 0x0C, 0x0C, 0x1E, 0x00], // 'i'
    [0x30, 0x00, 0x30, 0x30, 0x30, 0x33, 0x33, 0x1E], // 'j'
    [0x07, 0x06, 0x66, 0x36, 0x1E, 0x36, 0x67, 0x00], // 'k'
    [0x0E, 0x0C, 0x0C, 0x0C, 0x0C, 0x0C, 0x1E, 0x00], // 'l'
    [0x00, 0x00, 0x33, 0x7F, 0x7F, 0x6B, 0x63, 0x00], // 'm'
    [0x00, 0x00, 0x1F, 0x33, 0x33, 0x33, 0x33, 0x00], // 'n'
    [0x00, 0x00, 0x1E, 0x33, 0x33, 0x33, 0x1E, 0x00], // 'o'
    [0x00, 0x00, 0x3B, 0x66, 0x66, 0x3E, 0x06, 0x0F], // 'p'
    [0x00, 0x00, 0x6E, 0x33, 0x33, 0x3E, 0x30, 0x78], // 'q'
    [0x00, 0x00, 0x3B, 0x6E, 0x66, 0x06, 0x0F, 0x00], // 'r'
    [0x00, 0x00, 0x3E, 0x03, 0x1E, 0x30, 0x1F, 0x00], // 's'
    [0x08, 0x0C, 0x3E, 0x0C, 0x0C, 0x2C, 0x18, 0x00], // 't'
    [0x00, 0x00, 0x33, 0x33, 0x33, 0x33, 0x6E, 0x00], // 'u'
    [0x00, 0x00, 0x33, 0x33, 0x33, 0x1E, 0x0C, 0x00], // 'v'
    [0x00, 0x00, 0x63, 0x6B, 0x7F, 0x7F, 0x36, 0x00], // 'w'
    [0x00, 0x00, 0x63, 0x36, 0x1C, 0x36, 0x63, 0x00], // 'x'
    [0x00, 0x00, 0x33, 0x33, 0x33, 0x3E, 0x30, 0x1F], // 'y'
    [0x00, 0x00, 0x3F, 0x19, 0x0C, 0x26, 0x3F, 0x00], // 'z'
    [0x38, 0x0C, 0x0C, 0x07, 0x0C, 0x0C, 0x38, 0x00], // '{'
    [0x18, 0x18, 0x18, 0x00, 0x18, 0x18, 0x18, 0x00], // '|'
    [0x07, 0x0C, 0x0C, 0x38, 0x0C, 0x0C, 0x07, 0x00], // '}'
    [0x6E, 0x3B, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00], // '~'
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ltr_text_does_not_need_bidi() {
        assert!(!needs_bidi("Hello, мир 漢字"));
        assert!(needs_bidi("abc שלום"));
        assert!(needs_bidi("مرحبا"));
    }

    #[test]
    fn rtl_segments_are_reversed_in_visual_order() {
        assert_eq!(bidi_display_segments("שלום"), vec!["םולש".to_string()]);
        let segs = bidi_display_segments("Hi שלום");
        assert_eq!(segs.concat().chars().count(), "Hi שלום".chars().count());
        assert!(segs[0].starts_with("Hi"));
        assert!(segs.iter().any(|s| s.contains('ם')));
        assert_eq!(
            bidi_display_segments("(שלום)").concat(),
            "(םולש)".to_string()
        );
    }

    #[test]
    fn rtl_paragraph_latin_first_in_visual_segments() {
        let logical = "שלום Hi";
        let segs = bidi_display_segments(logical);
        assert!(
            segs.first()
                .is_some_and(|s| s.contains('H') || s.contains("Hi")),
            "Latin first in visual order: {segs:?}"
        );
        #[cfg(not(feature = "harfbuzz"))]
        {
            use sylumo_core::geometry::Rect;
            let font = Font::new();
            let clip = Rect::from_xywh(0.0, 0.0, 200.0, 40.0);
            let mut a = Framebuffer::new(200, 40);
            a.clear(Color::WHITE);
            font.draw_run(
                &mut a,
                Point::new(4.0, 4.0),
                &TextRun::new(logical, 1.0),
                Color::BLACK,
                clip,
            );
            let visual: String = segs.concat();
            let mut b = Framebuffer::new(200, 40);
            b.clear(Color::WHITE);
            font.draw_run_ltr(
                &mut b,
                Point::new(4.0, 4.0),
                &TextRun::new(visual, 1.0),
                Color::BLACK,
                clip,
                1.0,
            );
            assert_eq!(a.pixel_hash(), b.pixel_hash());
            let mut c = Framebuffer::new(200, 40);
            c.clear(Color::WHITE);
            font.draw_run_ltr(
                &mut c,
                Point::new(4.0, 4.0),
                &TextRun::new(logical, 1.0),
                Color::BLACK,
                clip,
                1.0,
            );
            assert_ne!(a.pixel_hash(), c.pixel_hash());
        }
    }
}
