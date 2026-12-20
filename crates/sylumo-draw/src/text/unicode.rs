//! Unicode script detection, grapheme clusters, and code-point helpers.

/// Simplified Unicode script classification.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Script {
    Latin,
    Cyrillic,
    Greek,
    Arabic,
    Hebrew,
    Devanagari,
    Thai,
    Hangul,
    /// Han (CJK ideographs).
    Han,
    Hiragana,
    Katakana,
    /// Common (punctuation, digits, symbols).
    Common,
    /// Inherited (combining marks, formatting characters).
    Inherited,
    Unknown,
}

/// Detects the predominant script of `text` (by code-point count).
pub fn script_of_str(text: &str) -> Script {
    let mut counts = [0u32; 12];
    for ch in text.chars() {
        let s = script_of(ch);
        let idx = script_index(s);
        counts[idx] += 1;
    }
    let mut best = Script::Unknown;
    let mut max = 0u32;
    for (i, &c) in counts.iter().enumerate() {
        if c > max {
            max = c;
            best = script_from_index(i);
        }
    }
    if max == 0 { Script::Common } else { best }
}

fn script_index(s: Script) -> usize {
    match s {
        Script::Latin => 0,
        Script::Cyrillic => 1,
        Script::Greek => 2,
        Script::Arabic => 3,
        Script::Hebrew => 4,
        Script::Devanagari => 5,
        Script::Thai => 6,
        Script::Hangul => 7,
        Script::Han => 8,
        Script::Hiragana => 9,
        Script::Katakana => 10,
        Script::Common => 11,
        Script::Inherited | Script::Unknown => 11,
    }
}

fn script_from_index(i: usize) -> Script {
    match i {
        0 => Script::Latin,
        1 => Script::Cyrillic,
        2 => Script::Greek,
        3 => Script::Arabic,
        4 => Script::Hebrew,
        5 => Script::Devanagari,
        6 => Script::Thai,
        7 => Script::Hangul,
        8 => Script::Han,
        9 => Script::Hiragana,
        10 => Script::Katakana,
        _ => Script::Common,
    }
}

pub fn script_of(ch: char) -> Script {
    let c = ch as u32;
    if in_range(c, 0x0000, 0x024F)
        || in_range(c, 0x1E00, 0x1EFF)
        || in_range(c, 0x2C60, 0x2C7F)
        || in_range(c, 0xA720, 0xA7FF)
        || in_range(c, 0xAB30, 0xAB6F)
    {
        return Script::Latin;
    }
    if in_range(c, 0x0400, 0x052F) || in_range(c, 0x2DE0, 0x2DFF) || in_range(c, 0xA640, 0xA69F) {
        return Script::Cyrillic;
    }
    if in_range(c, 0x0370, 0x03FF) || in_range(c, 0x1F00, 0x1FFF) {
        return Script::Greek;
    }
    if in_range(c, 0x0600, 0x06FF)
        || in_range(c, 0x0750, 0x077F)
        || in_range(c, 0x08A0, 0x08FF)
        || in_range(c, 0xFB50, 0xFDFF)
        || in_range(c, 0xFE70, 0xFEFF)
    {
        return Script::Arabic;
    }
    if in_range(c, 0x0590, 0x05FF) || in_range(c, 0xFB1D, 0xFB4F) {
        return Script::Hebrew;
    }
    if in_range(c, 0x0900, 0x097F) {
        return Script::Devanagari;
    }
    if in_range(c, 0x0E00, 0x0E7F) {
        return Script::Thai;
    }
    if in_range(c, 0xAC00, 0xD7AF) || in_range(c, 0x1100, 0x11FF) || in_range(c, 0x3130, 0x318F) {
        return Script::Hangul;
    }
    if in_range(c, 0x4E00, 0x9FFF)
        || in_range(c, 0x3400, 0x4DBF)
        || in_range(c, 0x20000, 0x2A6DF)
        || in_range(c, 0xF900, 0xFAFF)
    {
        return Script::Han;
    }
    if in_range(c, 0x3040, 0x309F) {
        return Script::Hiragana;
    }
    if in_range(c, 0x30A0, 0x30FF) || in_range(c, 0x31F0, 0x31FF) {
        return Script::Katakana;
    }
    if is_combining_mark(ch) || c == 0x200C || c == 0x200D || in_range(c, 0xFE00, 0xFE0F) {
        return Script::Inherited;
    }
    if ch.is_ascii_punctuation() || ch.is_ascii_digit() || ch.is_ascii_whitespace() {
        return Script::Common;
    }
    Script::Unknown
}

#[inline]
fn in_range(c: u32, lo: u32, hi: u32) -> bool {
    (lo..=hi).contains(&c)
}

/// Whether `ch` is a nonspacing or enclosing combining mark (best effort).
pub fn is_combining_mark(ch: char) -> bool {
    let c = ch as u32;
    in_range(c, 0x0300, 0x036F)
        || in_range(c, 0x1AB0, 0x1AFF)
        || in_range(c, 0x1DC0, 0x1DFF)
        || in_range(c, 0x20D0, 0x20FF)
        || in_range(c, 0xFE20, 0xFE2F)
        || matches!(c, 0x0903 | 0x093E..=0x094C)
}

pub fn is_variation_selector(ch: char) -> bool {
    matches!(ch as u32, 0xFE00..=0xFE0F | 0xE0100..=0xE01EF)
}

/// Regional indicator (flag building block).
pub fn is_regional_indicator(ch: char) -> bool {
    in_range(ch as u32, 0x1F1E6, 0x1F1FF)
}

/// Extended pictographic or emoji scalar (simplified).
pub fn is_emoji_base(ch: char) -> bool {
    let c = ch as u32;
    in_range(c, 0x1F300, 0x1FAFF) || in_range(c, 0x2600, 0x26FF) || in_range(c, 0x2700, 0x27BF)
}

/// Characters with Unicode `Emoji_Presentation` by default (drawn as color pictographs without U+FE0F): astral emoji blocks plus BMP characters that default to emoji.
/// Text characters such as `✓` / `★` / `☀` stay monochrome.
pub fn is_emoji_presentation(ch: char) -> bool {
    let c = ch as u32;
    if in_range(c, 0x1F300, 0x1FAFF) {
        // Overestimation is acceptable: the emoji font's own cmap decides whether a glyph actually exists, and text-default characters without one fall through to the monochrome fallback chain.
        return true;
    }
    matches!(
        c,
        0x231A..=0x231B
            | 0x23E9..=0x23EC
            | 0x23F0
            | 0x23F3
            | 0x25FD..=0x25FE
            | 0x2614..=0x2615
            | 0x2648..=0x2653
            | 0x267F
            | 0x2693
            | 0x26A1
            | 0x26AA..=0x26AB
            | 0x26BD..=0x26BE
            | 0x26C4..=0x26C5
            | 0x26CE
            | 0x26D4
            | 0x26EA
            | 0x26F2..=0x26F3
            | 0x26F5
            | 0x26FA
            | 0x26FD
            | 0x2705
            | 0x270A..=0x270B
            | 0x2728
            | 0x274C
            | 0x274E
            | 0x2753..=0x2755
            | 0x2757
            | 0x2795..=0x2797
            | 0x27B0
            | 0x27BF
            | 0x2B1B..=0x2B1C
            | 0x2B50
            | 0x2B55
    )
}

/// Wide CJK character (fullwidth).
pub fn is_cjk_wide(ch: char) -> bool {
    matches!(
        script_of(ch),
        Script::Han | Script::Hangul | Script::Hiragana | Script::Katakana
    )
}

pub fn is_rtl_script(ch: char) -> bool {
    matches!(script_of(ch), Script::Arabic | Script::Hebrew)
}

/// A line break is possible before this grapheme in CJK (each ideograph, and so on).
pub fn cjk_break_opportunity(ch: char) -> bool {
    is_cjk_wide(ch) || script_of(ch) == Script::Thai
}

/// Iterator over extended grapheme clusters (best-effort UAX #29).
#[derive(Debug, Clone)]
pub struct Graphemes<'a> {
    text: &'a str,
    byte_off: usize,
}

impl<'a> Graphemes<'a> {
    pub fn new(text: &'a str) -> Self {
        Self { text, byte_off: 0 }
    }

    fn at_end(&self) -> bool {
        self.byte_off >= self.text.len()
    }

    fn peek_char(&self) -> Option<(usize, char)> {
        self.text[self.byte_off..].char_indices().next()
    }
}

impl<'a> Iterator for Graphemes<'a> {
    type Item = &'a str;

    fn next(&mut self) -> Option<Self::Item> {
        if self.at_end() {
            return None;
        }
        let start = self.byte_off;
        let (_, first) = self.peek_char()?;
        self.byte_off += first.len_utf8();
        let mut prev = first;

        loop {
            if self.at_end() {
                break;
            }
            let (rel, ch) = self.text[self.byte_off..].char_indices().next()?;
            let abs = self.byte_off + rel;

            if should_extend(prev, ch) {
                self.byte_off = abs + ch.len_utf8();
                prev = ch;
                continue;
            }
            break;
        }

        Some(&self.text[start..self.byte_off])
    }
}

fn should_extend(prev: char, next: char) -> bool {
    if is_combining_mark(next) || is_variation_selector(next) {
        return true;
    }
    if next == '\u{200d}' {
        return true;
    }
    if prev == '\u{200d}' && (is_emoji_base(next) || is_regional_indicator(next)) {
        return true;
    }
    if is_regional_indicator(prev) && is_regional_indicator(next) {
        return true;
    }
    if is_emoji_base(prev) && is_variation_selector(next) {
        return true;
    }
    false
}

pub fn grapheme_offsets(text: &str) -> Vec<usize> {
    let mut off = 0usize;
    let mut out = Vec::new();
    for g in Graphemes::new(text) {
        out.push(off);
        off += g.len();
    }
    out
}

pub fn grapheme_count(text: &str) -> usize {
    Graphemes::new(text).count()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn script_detection_samples() {
        assert_eq!(script_of('A'), Script::Latin);
        assert_eq!(script_of('Я'), Script::Cyrillic);
        assert_eq!(script_of('Ω'), Script::Greek);
        assert_eq!(script_of('ا'), Script::Arabic);
        assert_eq!(script_of('א'), Script::Hebrew);
        assert_eq!(script_of('अ'), Script::Devanagari);
        assert_eq!(script_of('ก'), Script::Thai);
        assert_eq!(script_of('한'), Script::Hangul);
        assert_eq!(script_of('字'), Script::Han);
        assert_eq!(script_of('あ'), Script::Hiragana);
        assert_eq!(script_of('ア'), Script::Katakana);
        assert_eq!(script_of_str("Hello"), Script::Latin);
        assert_eq!(script_of_str("Привет"), Script::Cyrillic);
    }

    #[test]
    fn grapheme_preserves_composed_accent() {
        let composed = "é";
        let decomposed = "e\u{0301}";
        assert_eq!(grapheme_count(composed), 1);
        assert_eq!(grapheme_count(decomposed), 1);
        let g: Vec<_> = Graphemes::new(decomposed).collect();
        assert_eq!(g.len(), 1);
        assert_eq!(g[0], decomposed);
    }

    #[test]
    fn grapheme_regional_pair() {
        let flag = "\u{1F1FA}\u{1F1F8}";
        assert_eq!(grapheme_count(flag), 1);
    }
}
