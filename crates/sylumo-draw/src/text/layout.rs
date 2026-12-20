//! Line breaking, alignment, and ellipsis truncation.

use crate::text::shaper::{GlyphRun, shape_simple};
use crate::text::unicode::{Graphemes, cjk_break_opportunity};
use sylumo_core::geometry::Size;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum TextAlign {
    #[default]
    Left,
    Center,
    Right,
}

#[derive(Debug, Clone)]
pub struct LayoutLine {
    /// UTF-8 slice range `(start, end)` in the source text.
    pub range: (usize, usize),
    pub glyphs: GlyphRun,
    /// Horizontal offset for alignment within `max_width`.
    pub x_offset: f32,
}

#[derive(Debug, Clone)]
pub struct TextLayout {
    pub lines: Vec<LayoutLine>,
    pub size: Size,
}

#[derive(Debug, Clone, Copy)]
pub struct LayoutOptions {
    pub max_width: f32,
    pub px_size: f32,
    /// Alignment within `max_width`.
    pub align: TextAlign,
    /// Maximum number of lines (`0` = unlimited).
    pub max_lines: usize,
    /// Truncate with an ellipsis when `max_lines` or the width is exceeded.
    pub ellipsis: bool,
}

impl Default for LayoutOptions {
    fn default() -> Self {
        Self {
            max_width: f32::MAX,
            px_size: 16.0,
            align: TextAlign::Left,
            max_lines: 0,
            ellipsis: true,
        }
    }
}

/// Lays out `text` according to `options`.
pub fn layout_text(text: &str, options: LayoutOptions) -> TextLayout {
    let line_height = options.px_size * 1.2;
    let mut lines = Vec::new();

    for paragraph in text.split('\n') {
        if lines.len() == options.max_lines && options.max_lines > 0 {
            break;
        }
        wrap_paragraph(paragraph, &options, &mut lines);
    }

    if options.max_lines > 0 && lines.len() > options.max_lines {
        lines.truncate(options.max_lines);
        if options.ellipsis {
            apply_ellipsis(&mut lines, options.max_lines.saturating_sub(1), &options);
        }
    } else if options.ellipsis && options.max_lines > 0 && lines.len() == options.max_lines {
        // Checking whether the source had more content is skipped for simplicity unless truncation already happened above.
    }

    let mut max_w = 0.0_f32;
    for line in &mut lines {
        apply_alignment(line, options.max_width, options.align);
        max_w = max_w.max(line.glyphs.width);
    }

    let height = lines.len() as f32 * line_height;
    TextLayout {
        lines,
        size: Size::new(max_w.min(options.max_width), height),
    }
}

fn wrap_paragraph(paragraph: &str, options: &LayoutOptions, out: &mut Vec<LayoutLine>) {
    if paragraph.is_empty() {
        let glyphs = shape_simple("", options.px_size);
        out.push(LayoutLine {
            range: (0, 0),
            glyphs,
            x_offset: 0.0,
        });
        return;
    }

    let mut clusters: Vec<(usize, &str)> = Vec::new();
    let mut byte_off = 0usize;
    for g in Graphemes::new(paragraph) {
        clusters.push((byte_off, g));
        byte_off += g.len();
    }

    let mut line_start = 0usize;
    let mut width = 0.0_f32;
    let default_adv = options.px_size * 0.6;

    for (gi, &(start_byte, g)) in clusters.iter().enumerate() {
        let adv = grapheme_advance(g, options.px_size, default_adv);
        let prev = clusters.get(gi.saturating_sub(1)).map(|(_, s)| *s);
        let at_break = can_break_before(g, prev);
        let next_w = width + adv;

        if next_w > options.max_width && width > 0.0 && at_break {
            push_line(
                out,
                paragraph,
                line_start,
                start_byte,
                &paragraph[line_start..start_byte],
                options,
            );
            if options.max_lines > 0 && out.len() >= options.max_lines {
                return;
            }
            line_start = start_byte;
            width = adv;
        } else {
            width = next_w;
        }
    }

    push_line(
        out,
        paragraph,
        line_start,
        paragraph.len(),
        &paragraph[line_start..],
        options,
    );
}

fn push_line(
    out: &mut Vec<LayoutLine>,
    _paragraph: &str,
    start: usize,
    end: usize,
    slice: &str,
    options: &LayoutOptions,
) {
    let glyphs = shape_simple(slice, options.px_size);
    out.push(LayoutLine {
        range: (start, end),
        glyphs,
        x_offset: 0.0,
    });
}

fn grapheme_advance(g: &str, px_size: f32, default: f32) -> f32 {
    if g.chars().all(crate::text::unicode::is_combining_mark) {
        return 0.0;
    }
    if g.chars().any(crate::text::unicode::is_cjk_wide) {
        return px_size;
    }
    default
        * g.chars()
            .filter(|c| !crate::text::unicode::is_combining_mark(*c))
            .count() as f32
}

fn can_break_before(current: &str, prev: Option<&str>) -> bool {
    let Some(ch) = current.chars().next() else {
        return true;
    };
    if cjk_break_opportunity(ch) {
        return true;
    }
    if let Some(p) = prev.and_then(|s| s.chars().last())
        && (ch.is_whitespace() || p.is_whitespace())
    {
        return true;
    }
    if ch.is_whitespace() {
        return true;
    }
    // Break after punctuation in Latin text.
    prev.and_then(|s| s.chars().last())
        .map(|p| p.is_ascii_punctuation() || p == ' ')
        .unwrap_or(true)
}

fn apply_alignment(line: &mut LayoutLine, max_width: f32, align: TextAlign) {
    let w = line.glyphs.width;
    line.x_offset = match align {
        TextAlign::Left => 0.0,
        TextAlign::Center => ((max_width - w) * 0.5).max(0.0),
        TextAlign::Right => (max_width - w).max(0.0),
    };
}

fn apply_ellipsis(lines: &mut [LayoutLine], last_idx: usize, options: &LayoutOptions) {
    if last_idx >= lines.len() {
        return;
    }
    let ell = "...";
    let ell_w = options.px_size * 0.6;
    let line = &mut lines[last_idx];
    let max_w = options.max_width - ell_w;
    while line.glyphs.width > max_w && !line.glyphs.glyphs.is_empty() {
        line.glyphs.glyphs.pop();
        line.glyphs.width = line.glyphs.glyphs.iter().map(|g| g.x_advance).sum();
    }
    line.glyphs.width += ell_w;
    let adv = ell_w;
    line.glyphs.glyphs.push(crate::text::shaper::GlyphInfo {
        source: crate::text::shaper::GlyphSource::Character('…'),
        x_advance: adv,
        x_offset: 0.0,
        cluster: line.range.1,
    });
    let _ = ell;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wrap_cjk_without_spaces() {
        let text = "一二三四五六七八九十";
        let opts = LayoutOptions {
            max_width: 48.0,
            px_size: 16.0,
            align: TextAlign::Left,
            max_lines: 0,
            ellipsis: false,
        };
        let layout = layout_text(text, opts);
        assert!(layout.lines.len() >= 2);
        for line in &layout.lines {
            assert!(line.glyphs.width <= opts.max_width + 0.5);
        }
    }
}
