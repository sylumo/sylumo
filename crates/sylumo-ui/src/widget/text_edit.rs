//! Shared editing core for [`TextInput`](super::TextInput) and [`TextArea`](super::TextArea): text buffer, caret and selection (character indices),
//! undo/redo, and soft-wrapped line mapping.
//!
//! Pure data and logic, with no painting or events, so it can be tested directly.

const UNDO_LIMIT: usize = 64;

/// Text buffer with caret, selection anchor, and undo history.
#[derive(Debug, Clone, Default)]
pub struct TextEdit {
    pub text: String,
    pub caret: usize,
    /// Selection anchor (character index). Equal to `caret` when the selection is collapsed.
    pub anchor: usize,
    undo: Vec<String>,
    redo: Vec<String>,
}

impl TextEdit {
    pub fn new() -> Self {
        Self::default()
    }

    /// Replace the text, move the caret to the end, and clear history.
    pub fn set_text(&mut self, text: impl Into<String>) {
        self.text = text.into();
        self.caret = self.len();
        self.anchor = self.caret;
        self.undo.clear();
        self.redo.clear();
    }

    pub fn len(&self) -> usize {
        self.text.chars().count()
    }

    pub fn is_empty(&self) -> bool {
        self.text.is_empty()
    }

    /// Selection as ordered character indices `(start, end)`.
    pub fn sel_range(&self) -> (usize, usize) {
        if self.anchor <= self.caret {
            (self.anchor, self.caret)
        } else {
            (self.caret, self.anchor)
        }
    }

    pub fn has_selection(&self) -> bool {
        self.anchor != self.caret
    }

    pub fn collapse(&mut self) {
        self.anchor = self.caret;
    }

    /// Selected text, empty when the selection is collapsed.
    pub fn selected_text(&self) -> String {
        let (a, b) = self.sel_range();
        self.text.chars().skip(a).take(b - a).collect()
    }

    pub fn select_all(&mut self) {
        self.anchor = 0;
        self.caret = self.len();
    }

    /// Move the caret, clamping to the buffer. The anchor is kept when `extend` is set.
    pub fn move_to(&mut self, to: usize, extend: bool) {
        self.caret = to.min(self.len());
        if !extend {
            self.anchor = self.caret;
        }
    }

    /// Snapshot for undo, which also clears redo.
    pub fn push_undo(&mut self) {
        self.undo.push(self.text.clone());
        if self.undo.len() > UNDO_LIMIT {
            self.undo.remove(0);
        }
        self.redo.clear();
    }

    /// Delete the selected range without recording history.
    pub fn delete_selection(&mut self) {
        if !self.has_selection() {
            return;
        }
        let (a, b) = self.sel_range();
        let chars: Vec<char> = self.text.chars().collect();
        self.text = chars[..a].iter().chain(chars[b..].iter()).collect();
        self.caret = a;
        self.anchor = a;
    }

    /// Insert `s` at the caret, replacing the selection.
    /// Control characters are dropped; newlines are kept only when `multiline` is set.
    /// Returns whether the text changed.
    pub fn insert_str(&mut self, s: &str, multiline: bool) -> bool {
        let filtered: Vec<char> = s
            .chars()
            .map(|c| if c == '\r' { '\n' } else { c })
            .filter(|c| !c.is_control() || (multiline && (*c == '\n' || *c == '\t')))
            .collect();
        if filtered.is_empty() && !self.has_selection() {
            return false;
        }
        self.push_undo();
        self.delete_selection();
        let mut chars: Vec<char> = self.text.chars().collect();
        let idx = self.caret.min(chars.len());
        for (i, ch) in filtered.iter().enumerate() {
            chars.insert(idx + i, *ch);
        }
        self.caret = idx + filtered.len();
        self.anchor = self.caret;
        self.text = chars.into_iter().collect();
        true
    }

    /// Backspace, deleting the selection first.
    /// Returns whether the text changed.
    pub fn backspace(&mut self) -> bool {
        if self.has_selection() {
            self.push_undo();
            self.delete_selection();
            return true;
        }
        if self.caret == 0 {
            return false;
        }
        self.push_undo();
        let mut chars: Vec<char> = self.text.chars().collect();
        chars.remove(self.caret - 1);
        self.caret -= 1;
        self.anchor = self.caret;
        self.text = chars.into_iter().collect();
        true
    }

    /// Delete forward, deleting the selection first.
    /// Returns whether the text changed.
    pub fn delete(&mut self) -> bool {
        if self.has_selection() {
            self.push_undo();
            self.delete_selection();
            return true;
        }
        let mut chars: Vec<char> = self.text.chars().collect();
        if self.caret >= chars.len() {
            return false;
        }
        self.push_undo();
        chars.remove(self.caret);
        self.text = chars.into_iter().collect();
        self.anchor = self.caret;
        true
    }

    /// Undo. Returns whether the text changed.
    pub fn undo(&mut self) -> bool {
        match self.undo.pop() {
            Some(prev) => {
                self.redo.push(std::mem::replace(&mut self.text, prev));
                self.caret = self.len();
                self.anchor = self.caret;
                true
            }
            None => false,
        }
    }

    /// Redo. Returns whether the text changed.
    pub fn redo(&mut self) -> bool {
        match self.redo.pop() {
            Some(next) => {
                self.undo.push(std::mem::replace(&mut self.text, next));
                self.caret = self.len();
                self.anchor = self.caret;
                true
            }
            None => false,
        }
    }
}

/// One visual (soft-wrapped) line: character range `[start, end)` of the buffer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct VisualLine {
    pub start: usize,
    /// One past the last character, excluding a hard newline if present.
    pub end: usize,
}

/// Split `text` into visual lines no wider than `max_width`, using `width_of` for each character.
/// A hard `\n` always breaks; the newline itself belongs to no line (`next.start == prev.end + 1`).
/// Always returns at least one line.
pub fn wrap_ranges(text: &str, max_width: f32, width_of: impl Fn(char) -> f32) -> Vec<VisualLine> {
    let mut lines = Vec::new();
    let mut start = 0usize;
    let mut width = 0.0f32;
    let mut idx = 0usize;
    for ch in text.chars() {
        if ch == '\n' {
            lines.push(VisualLine { start, end: idx });
            start = idx + 1;
            width = 0.0;
        } else {
            let w = width_of(ch);
            if width + w > max_width && idx > start {
                lines.push(VisualLine { start, end: idx });
                start = idx;
                width = 0.0;
            }
            width += w;
        }
        idx += 1;
    }
    lines.push(VisualLine { start, end: idx });
    lines
}

/// Visual-line index containing `caret`. A caret on a soft-wrap boundary belongs to the *next* line, as in most editors.
pub fn line_of_caret(lines: &[VisualLine], caret: usize) -> usize {
    for (i, l) in lines.iter().enumerate() {
        let is_last = i + 1 == lines.len();
        if caret < l.end || (caret == l.end && (is_last || lines[i + 1].start > l.end)) {
            return i;
        }
    }
    lines.len().saturating_sub(1)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn insert_select_delete_undo() {
        let mut e = TextEdit::new();
        assert!(e.insert_str("hello", false));
        assert_eq!((e.caret, e.anchor), (5, 5));
        e.move_to(0, false);
        e.move_to(2, true);
        assert_eq!(e.selected_text(), "he");
        assert!(e.insert_str("J", false));
        assert_eq!(e.text, "Jllo");
        assert!(e.backspace());
        assert_eq!(e.text, "llo");
        assert!(e.delete());
        assert_eq!(e.text, "lo");
        assert!(e.undo());
        assert_eq!(e.text, "llo");
        assert!(e.redo());
        assert_eq!(e.text, "lo");
        e.select_all();
        assert_eq!(e.selected_text(), "lo");
        assert!(e.backspace());
        assert!(e.is_empty());
        assert!(!e.backspace());
        assert!(!e.delete());
    }

    #[test]
    fn newlines_only_when_multiline() {
        let mut one = TextEdit::new();
        one.insert_str("a\nb\tc", false);
        assert_eq!(one.text, "abc");
        let mut multi = TextEdit::new();
        multi.insert_str("a\r\nb", true);
        assert_eq!(multi.text, "a\n\nb"); // `\r` becomes `\n`, then the original `\n`.
    }

    #[test]
    fn unicode_is_char_indexed() {
        let mut e = TextEdit::new();
        e.insert_str("añ漢", false);
        assert_eq!(e.len(), 3);
        e.move_to(1, false);
        e.delete();
        assert_eq!(e.text, "a漢");
    }

    #[test]
    fn wrap_hard_and_soft() {
        let w = |_c: char| 10.0;
        let l = wrap_ranges("abcde", 25.0, w);
        assert_eq!(
            l,
            [
                VisualLine { start: 0, end: 2 },
                VisualLine { start: 2, end: 4 },
                VisualLine { start: 4, end: 5 }
            ]
        );
        let l = wrap_ranges("ab\n\ncd", 100.0, w);
        assert_eq!(
            l,
            [
                VisualLine { start: 0, end: 2 },
                VisualLine { start: 3, end: 3 },
                VisualLine { start: 4, end: 6 }
            ]
        );
        assert_eq!(wrap_ranges("", 10.0, w), [VisualLine { start: 0, end: 0 }]);
        assert_eq!(wrap_ranges("ab", 5.0, w).len(), 2);
    }

    #[test]
    fn caret_line_lookup() {
        let w = |_c: char| 10.0;
        let lines = wrap_ranges("abcde\nfg", 25.0, w);
        assert_eq!(line_of_caret(&lines, 0), 0);
        assert_eq!(line_of_caret(&lines, 2), 1); // Soft wrap boundary maps to the next line.
        assert_eq!(line_of_caret(&lines, 5), 2); // End of the line before `\n`.
        assert_eq!(line_of_caret(&lines, 6), 3);
        assert_eq!(line_of_caret(&lines, 8), 3);
    }
}
