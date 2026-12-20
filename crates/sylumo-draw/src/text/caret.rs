//! Caret and selection geometry with BiDi awareness.
//!
//! Text is *drawn* in visual order ([`Font::draw_run`]): the logical line is split into BiDi runs ([`crate::text::visual_order`]), laid out left to right, and RTL runs have their glyphs reversed. The editing model, however, works with the logical line.
//! The helpers here map one to the other so the caret or selection sits under the visual glyph it belongs to in mixed RTL + LTR text.
//! Pure left-to-right text takes the shaped fast path of [`Font::measure_prefix`] and is unchanged.
//!
//! Positions are offsets in logical pixels from the start of the drawn text.
//! Indices are **character** (`char`) indices in the logical text.

use super::Font;
use super::font::{bidi_run_visual_string, needs_bidi};
use crate::text::bidi::{BidiRun, visual_order};

/// BiDi run placed on the visual line.
struct VisRun {
    run: BidiRun,
    x: f32,
    width: f32,
}

fn byte_of_char(text: &str, char_index: usize) -> usize {
    text.char_indices()
        .nth(char_index)
        .map(|(b, _)| b)
        .unwrap_or(text.len())
}

impl Font {
    fn visual_runs(&self, text: &str, scale: f32) -> Vec<VisRun> {
        let mut x = 0.0;
        visual_order(text)
            .into_iter()
            .map(|run| {
                let s = bidi_run_visual_string(&text[run.start..run.end], run.rtl);
                let width = self.measure_line(&s, scale).width;
                let v = VisRun { run, x, width };
                x += width;
                v
            })
            .collect()
    }

    /// x offset inside `vr` for logical byte offset `p` (`start <= p <= end`).
    fn offset_in_run(&self, text: &str, vr: &VisRun, p: usize, scale: f32) -> f32 {
        let r = vr.run;
        if r.rtl {
            let tail = bidi_run_visual_string(&text[p..r.end], true);
            self.measure_line(&tail, scale).width
        } else {
            self.measure_line(&text[r.start..p], scale).width
        }
    }

    /// Visual x of the *trailing* edge of the character before byte `p` (`p == 0`: leading edge of the first character).
    fn trailing_x(&self, text: &str, runs: &[VisRun], p: usize, scale: f32) -> f32 {
        let vr = if p == 0 {
            runs.iter().find(|r| r.run.start == 0)
        } else {
            runs.iter().find(|r| r.run.start < p && p <= r.run.end)
        };
        match vr {
            Some(vr) => vr.x + self.offset_in_run(text, vr, p, scale),
            None => runs.last().map_or(0.0, |r| r.x + r.width),
        }
    }

    /// Visual x of the *leading* edge of the character at byte `p` (`p == len`: trailing edge of the last character).
    fn leading_x(&self, text: &str, runs: &[VisRun], p: usize, scale: f32) -> f32 {
        match runs.iter().find(|r| r.run.start <= p && p < r.run.end) {
            Some(vr) => vr.x + self.offset_in_run(text, vr, p, scale),
            None => self.trailing_x(text, runs, p, scale),
        }
    }

    /// x of the caret placed before character `char_index` of `text`, in *visual* order.
    /// At a direction boundary (where a logical position has two visual sites) the caret sits on the trailing edge of the previous character, as most editors do while typing.
    pub fn caret_x(&self, text: &str, char_index: usize, scale: f32) -> f32 {
        let p = byte_of_char(text, char_index);
        if !needs_bidi(text) {
            return self.measure_prefix(&text[..p], scale);
        }
        let runs = self.visual_runs(text, scale);
        self.trailing_x(text, &runs, p, scale)
    }

    /// Character index whose caret position is closest to visual `x`; inverse of [`Font::caret_x`] (clicks / drag selection / vertical movement).
    pub fn index_at_x(&self, text: &str, x: f32, scale: f32) -> usize {
        if !needs_bidi(text) {
            let mut prev = 0.0;
            let mut end = 0;
            for (i, (b, ch)) in text.char_indices().enumerate() {
                end = b + ch.len_utf8();
                let next = self.measure_prefix(&text[..end], scale);
                if (prev + next) / 2.0 >= x {
                    return i;
                }
                prev = next;
            }
            let _ = end;
            return text.chars().count();
        }
        let runs = self.visual_runs(text, scale);
        let mut best = (0usize, f32::INFINITY);
        let mut consider = |idx: usize, cx: f32| {
            let d = (cx - x).abs();
            if d < best.1 {
                best = (idx, d);
            }
        };
        let n = text.chars().count();
        for i in 0..=n {
            let p = byte_of_char(text, i);
            if i > 0 || n == 0 {
                consider(i, self.trailing_x(text, &runs, p, scale));
            }
            if i < n {
                consider(i, self.leading_x(text, &runs, p, scale));
            }
        }
        best.0
    }

    /// Visual spans `(x0, x1)` covering the logical character range `a..b` of `text`.
    /// In mixed-direction text one logical selection can split into several visual spans; neighbors are merged.
    /// Sorted left to right.
    pub fn selection_spans(&self, text: &str, a: usize, b: usize, scale: f32) -> Vec<(f32, f32)> {
        let (a, b) = (a.min(b), a.max(b));
        if a == b {
            return Vec::new();
        }
        let (pa, pb) = (byte_of_char(text, a), byte_of_char(text, b));
        if !needs_bidi(text) {
            let x0 = self.measure_prefix(&text[..pa], scale);
            let x1 = self.measure_prefix(&text[..pb], scale);
            return vec![(x0, x1)];
        }
        let runs = self.visual_runs(text, scale);
        let mut spans: Vec<(f32, f32)> = Vec::new();
        for vr in &runs {
            let s = pa.max(vr.run.start);
            let e = pb.min(vr.run.end);
            if s >= e {
                continue;
            }
            let (o0, o1) = (
                self.offset_in_run(text, vr, s, scale),
                self.offset_in_run(text, vr, e, scale),
            );
            let (lo, hi) = if o0 <= o1 { (o0, o1) } else { (o1, o0) };
            let (x0, x1) = (vr.x + lo, vr.x + hi);
            match spans.last_mut() {
                Some(last) if (x0 - last.1).abs() < 0.5 => last.1 = x1,
                _ => spans.push((x0, x1)),
            }
        }
        spans
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const MIXED: &str = "abc שלום";

    fn w(f: &Font, s: &str) -> f32 {
        f.measure_line(s, 1.0).width
    }

    #[test]
    fn ltr_matches_measure_prefix() {
        let f = Font::new();
        let t = "Hello, world";
        for i in 0..=t.chars().count() {
            let pre: String = t.chars().take(i).collect();
            assert!((f.caret_x(t, i, 1.0) - f.measure_prefix(&pre, 1.0)).abs() < 0.01);
        }
        assert_eq!(f.index_at_x(t, 0.0, 1.0), 0);
        assert_eq!(f.index_at_x(t, 10_000.0, 1.0), t.chars().count());
    }

    #[test]
    fn mixed_caret_lands_under_visual_glyph() {
        let f = Font::new();
        let lead = w(&f, "abc ");
        assert!((f.caret_x(MIXED, 2, 1.0) - w(&f, "ab")).abs() < 0.01);
        let full = w(&f, "שלום");
        let after_shin = f.caret_x(MIXED, 5, 1.0);
        assert!(
            (after_shin - (lead + full - w(&f, "ש"))).abs() < 0.01,
            "{after_shin}"
        );
        let after_lamed = f.caret_x(MIXED, 6, 1.0);
        assert!(after_lamed < after_shin, "{after_lamed} < {after_shin}");
        assert!((f.caret_x(MIXED, 8, 1.0) - lead).abs() < 0.01);
        let naive = f.measure_prefix("abc ש", 1.0);
        assert!((after_shin - naive).abs() > 0.5 || w(&f, "שלום") - 2.0 * w(&f, "ש") < 0.5);
    }

    #[test]
    fn mixed_hit_test_inverts_caret() {
        let f = Font::new();
        let n = MIXED.chars().count();
        for i in 0..=n {
            if i == 4 || i == n {
                continue; // RTL-run boundary: two logical sites, one x.
            }
            let x = f.caret_x(MIXED, i, 1.0);
            assert_eq!(f.index_at_x(MIXED, x, 1.0), i, "round trip at {i}");
        }
        let right = w(&f, MIXED) + 20.0;
        assert_eq!(f.index_at_x(MIXED, right, 1.0), 4);
        assert_eq!(f.index_at_x(MIXED, -5.0, 1.0), 0);
    }

    #[test]
    fn mixed_selection_spans_follow_visual_order() {
        let f = Font::new();
        let lead = w(&f, "abc ");
        let spans = f.selection_spans(MIXED, 4, 6, 1.0);
        assert_eq!(spans.len(), 1);
        let right = lead + w(&f, "שלום");
        assert!((spans[0].1 - right).abs() < 0.01, "{spans:?}");
        assert!(
            (spans[0].0 - (right - w(&f, "של"))).abs() < 0.01,
            "{spans:?}"
        );
        let all = f.selection_spans(MIXED, 0, 8, 1.0);
        assert_eq!(all.len(), 1);
        assert!((all[0].0).abs() < 0.01 && (all[0].1 - w(&f, "abc שלום")).abs() < 0.5);
        let t = "אב cd גד";
        let spans = f.selection_spans(t, 0, 2, 1.0);
        assert_eq!(spans.len(), 1);
        assert!(
            spans[0].0 > 0.0,
            "RTL start is drawn at the right: {spans:?}"
        );
    }
}
