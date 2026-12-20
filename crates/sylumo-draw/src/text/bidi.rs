//! Simplified BiDi after UAX #9 (visual run order).

use crate::text::unicode::{Script, is_rtl_script, script_of};

/// Contiguous logical substring with an embedding level and direction.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BidiRun {
    /// Starting UTF-8 byte index in the source string.
    pub start: usize,
    /// Ending UTF-8 byte index (exclusive).
    pub end: usize,
    /// Embedding level (0 = base LTR).
    pub level: u8,
    /// `true` if the run goes right to left.
    pub rtl: bool,
}

/// Reorders `text` into visual-order runs for left-to-right display.
pub fn visual_order(text: &str) -> Vec<BidiRun> {
    #[cfg(feature = "bidi")]
    {
        if let Some(runs) = fribidi::try_visual_order(text) {
            return runs;
        }
    }
    visual_order_fallback(text)
}

/// Pure-Rust BiDi fallback (always available).
pub fn visual_order_fallback(text: &str) -> Vec<BidiRun> {
    if text.is_empty() {
        return Vec::new();
    }

    let base_rtl = paragraph_base_rtl(text);
    let base_level: u8 = if base_rtl { 1 } else { 0 };

    let logical = logical_directional_runs(text, base_level);
    reorder_runs_visual(text, &logical, base_level)
}

fn paragraph_base_rtl(text: &str) -> bool {
    for ch in text.chars() {
        if ch.is_whitespace() || ch == '\n' {
            continue;
        }
        if is_rtl_script(ch) {
            return true;
        }
        if script_of(ch) != Script::Inherited && script_of(ch) != Script::Common {
            return false;
        }
    }
    false
}

/// Strong direction class used by the fallback handler.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Strong {
    L,
    R,
    Neutral,
}

fn classify(ch: char) -> Strong {
    if is_rtl_script(ch) {
        Strong::R
    } else if ch.is_ascii_digit() {
        // European numbers behave as LTR islands (UAX #9 W2/W7 outcome).
        Strong::L
    } else if script_of(ch) == Script::Inherited || script_of(ch) == Script::Common {
        Strong::Neutral
    } else {
        Strong::L
    }
}

fn logical_directional_runs(text: &str, base_level: u8) -> Vec<BidiRun> {
    let base_rtl = base_level % 2 == 1;
    let chars: Vec<(usize, char, Strong)> = text
        .char_indices()
        .map(|(i, c)| (i, c, classify(c)))
        .collect();
    // Neutral resolution (N1/N2): between strong characters of the same type that type is used; otherwise (and at paragraph edges) the embedding direction is used.
    let n = chars.len();
    let mut rtl = vec![base_rtl; n];
    let mut i = 0;
    while i < n {
        match chars[i].2 {
            Strong::R => {
                rtl[i] = true;
                i += 1;
            }
            Strong::L => {
                rtl[i] = false;
                i += 1;
            }
            Strong::Neutral => {
                let start = i;
                while i < n && chars[i].2 == Strong::Neutral {
                    i += 1;
                }
                let before = if start == 0 {
                    None
                } else {
                    Some(chars[start - 1].2)
                };
                let after = if i == n { None } else { Some(chars[i].2) };
                let dir = match (before, after) {
                    (Some(Strong::R), Some(Strong::R)) => true,
                    (Some(Strong::L), Some(Strong::L)) => false,
                    _ => base_rtl,
                };
                for r in rtl.iter_mut().take(i).skip(start) {
                    *r = dir;
                }
            }
        }
    }
    let level_of = |r: bool| -> u8 {
        match (base_rtl, r) {
            (false, false) => 0,
            (false, true) => 1,
            (true, true) => 1,
            (true, false) => 2,
        }
    };
    let mut runs: Vec<BidiRun> = Vec::new();
    for (k, (byte_i, ch, _)) in chars.iter().enumerate() {
        let end = byte_i + ch.len_utf8();
        match runs.last_mut() {
            Some(last) if last.rtl == rtl[k] => last.end = end,
            _ => runs.push(BidiRun {
                start: *byte_i,
                end,
                level: level_of(rtl[k]),
                rtl: rtl[k],
            }),
        }
    }
    runs
}

fn reorder_runs_visual(_text: &str, logical: &[BidiRun], base_level: u8) -> Vec<BidiRun> {
    if logical.is_empty() {
        return Vec::new();
    }
    let max_level = logical.iter().map(|r| r.level).max().unwrap_or(base_level);
    let mut order: Vec<BidiRun> = logical.to_vec();
    // UAX #9 L2: from the highest level down to 1, reverse contiguous sequences.
    for level in (1..=max_level).rev() {
        let mut i = 0;
        while i < order.len() {
            if order[i].level >= level {
                let start = i;
                while i < order.len() && order[i].level >= level {
                    i += 1;
                }
                order[start..i].reverse();
            } else {
                i += 1;
            }
        }
    }
    order
}

#[cfg(feature = "bidi")]
mod fribidi {
    //! libfribidi integration through `fribidi_log2vis`.

    use super::BidiRun;
    use std::os::raw::{c_char, c_int};

    type FriBidiChar = u32;
    type FriBidiStrIndex = c_int;
    type FriBidiLevel = i8;
    type FriBidiParType = u32;
    type FriBidiBool = c_int;

    const FRIBIDI_PAR_ON: FriBidiParType = 0x40; // Neutral -> auto-detect.

    #[link(name = "fribidi")]
    unsafe extern "C" {
        fn fribidi_utf8_to_unicode(
            str: *const c_char,
            len: c_int,
            unicode: *mut FriBidiChar,
        ) -> FriBidiStrIndex;
        fn fribidi_log2vis(
            str: *const FriBidiChar,
            len: FriBidiStrIndex,
            pbase_dir: *mut FriBidiParType,
            visual_str: *mut FriBidiChar,
            positions_L_to_V: *mut FriBidiStrIndex,
            positions_V_to_L: *mut FriBidiStrIndex,
            embedding_levels: *mut FriBidiLevel,
        ) -> FriBidiBool;
    }

    /// Builds visual-order runs from FriBidi embedding levels plus L2 reordering.
    pub fn try_visual_order(text: &str) -> Option<Vec<BidiRun>> {
        if text.is_empty() {
            return Some(Vec::new());
        }
        let bytes = text.as_bytes();
        let mut ucs4 = vec![0u32; bytes.len()];
        let char_count = unsafe {
            fribidi_utf8_to_unicode(
                bytes.as_ptr() as *const c_char,
                bytes.len() as c_int,
                ucs4.as_mut_ptr(),
            )
        };
        if char_count <= 0 {
            return None;
        }
        let n = char_count as usize;
        ucs4.truncate(n);

        let mut visual = vec![0u32; n];
        let mut levels = vec![0i8; n];
        let mut base = FRIBIDI_PAR_ON;
        let ok = unsafe {
            fribidi_log2vis(
                ucs4.as_ptr(),
                n as FriBidiStrIndex,
                &mut base,
                visual.as_mut_ptr(),
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                levels.as_mut_ptr(),
            )
        };
        if ok == 0 {
            return None;
        }

        // Maps each Unicode scalar index to a UTF-8 byte range in the logical string.
        let char_byte_ranges: Vec<(usize, usize)> = {
            let mut v = Vec::with_capacity(n);
            for (byte_i, ch) in text.char_indices() {
                v.push((byte_i, byte_i + ch.len_utf8()));
            }
            if v.len() != n {
                // Mismatch - fall back.
                return None;
            }
            v
        };

        // Groups consecutive logical characters of the same direction into runs, then reorders by L2.
        let mut logical_runs = Vec::new();
        let mut run_start_char = 0usize;
        let mut prev_rtl = levels[0] % 2 != 0;
        let mut prev_level = levels[0] as u8;
        for i in 1..n {
            let rtl = levels[i] % 2 != 0;
            let level = levels[i] as u8;
            if rtl != prev_rtl {
                let (start, _) = char_byte_ranges[run_start_char];
                let (_, end) = char_byte_ranges[i - 1];
                logical_runs.push(BidiRun {
                    start,
                    end,
                    level: prev_level,
                    rtl: prev_rtl,
                });
                run_start_char = i;
                prev_rtl = rtl;
                prev_level = level;
            } else {
                prev_level = prev_level.max(level);
            }
        }
        let (start, _) = char_byte_ranges[run_start_char];
        let (_, end) = char_byte_ranges[n - 1];
        logical_runs.push(BidiRun {
            start,
            end,
            level: prev_level,
            rtl: prev_rtl,
        });

        let base_level = if base & 1 != 0 { 1u8 } else { 0u8 };
        Some(super::reorder_runs_visual(text, &logical_runs, base_level))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bidi_ltr_only() {
        let runs = visual_order("Hello");
        assert_eq!(runs.len(), 1);
        assert!(!runs[0].rtl);
    }

    #[test]
    fn bidi_hebrew_word_reversed_as_rtl_run() {
        let runs = visual_order("שלום");
        assert!(!runs.is_empty());
        assert!(runs.iter().all(|r| r.rtl));
    }

    #[test]
    fn mixed_latin_hebrew() {
        let runs = visual_order("Hi שלום");
        assert!(runs.len() >= 2);
        assert!(!runs[0].rtl);
    }
}
