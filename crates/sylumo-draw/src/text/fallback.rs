//! Font roles and optional OS lookup (supplemental CJK / emoji).
//!
//! Primary UI typefaces are **embedded** IBM Plex (`sys_font::EMBEDDED_*`).
//! This module only asks the OS for optional fonts that cover characters missing from Plex. OS fallback fonts may still be used for CJK and emoji.

use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FontRole {
    /// Primary sans-serif font for UI text.
    Sans,
    Mono,
    Emoji,
    /// CJK / wide-coverage fallback (Noto Sans CJK, Droid Fallback, ...).
    Cjk,
}

/// Found or candidate font file for a role.
#[derive(Debug, Clone)]
pub struct FontFamily {
    pub role: FontRole,
    /// Filesystem path if found (optional extras only).
    pub path: Option<PathBuf>,
}

impl FontFamily {
    pub fn missing(role: FontRole) -> Self {
        Self { role, path: None }
    }
}

/// Fallback extras beyond the embedded Plex typefaces.
#[derive(Debug, Clone)]
pub struct FontChain {
    /// Sans-serif font (usually `None`; embedded Plex is used).
    pub sans: FontFamily,
    /// Monospace font (usually `None`; embedded Plex Mono is used).
    pub mono: FontFamily,
    /// OS emoji font, if present.
    pub emoji: FontFamily,
    /// First CJK / Noto font found on the OS (for [`FontChain::path_for`]).
    pub cjk: FontFamily,
    /// All existing OS fonts tried in order when the primary font lacks a glyph for a character (see per-character fallback in `SysFont::draw_text`).
    pub fallbacks: Vec<PathBuf>,
}

impl Default for FontChain {
    fn default() -> Self {
        Self::discover()
    }
}

impl FontChain {
    /// Embedded-first chain: sans/mono are unset; emoji may be discovered from the OS.
    pub fn discover() -> Self {
        let fallbacks: Vec<PathBuf> = FALLBACK_CANDIDATES
            .iter()
            .map(Path::new)
            .filter(|p| p.is_file())
            .map(Path::to_path_buf)
            .collect();
        Self {
            cjk: FontFamily {
                role: FontRole::Cjk,
                path: fallbacks.first().cloned(),
            },
            fallbacks,
            sans: FontFamily::missing(FontRole::Sans),
            mono: FontFamily::missing(FontRole::Mono),
            emoji: FontFamily {
                role: FontRole::Emoji,
                path: first_existing(EMOJI_CANDIDATES),
            },
        }
    }

    /// Path for `role` if known (currently only emoji extras).
    pub fn path_for(&self, role: FontRole) -> Option<&Path> {
        match role {
            FontRole::Sans => self.sans.path.as_deref(),
            FontRole::Mono => self.mono.path.as_deref(),
            FontRole::Emoji => self.emoji.path.as_deref(),
            FontRole::Cjk => self.cjk.path.as_deref(),
        }
    }
}

fn first_existing(candidates: &[&str]) -> Option<PathBuf> {
    candidates
        .iter()
        .map(Path::new)
        .find(|p| p.is_file())
        .map(Path::to_path_buf)
}

/// OS fonts tried for characters missing from embedded Plex (CJK first, then wide-coverage Noto / Unicode).
/// Only existing files are used.
pub const FALLBACK_CANDIDATES: &[&str] = &[
    // Noto Sans CJK (Debian/Ubuntu, Fedora, Arch, Homebrew on macOS).
    "/usr/share/fonts/opentype/noto/NotoSansCJK-Regular.ttc",
    "/usr/share/fonts/opentype/noto/NotoSansCJKsc-Regular.otf",
    "/usr/share/fonts/noto-cjk/NotoSansCJK-Regular.ttc",
    "/usr/share/fonts/noto-cjk/NotoSansCJKsc-Regular.otf",
    "/usr/share/fonts/google-noto-cjk/NotoSansCJK-Regular.ttc",
    "/usr/share/fonts/google-noto-sans-cjk-fonts/NotoSansCJK-Regular.ttc",
    "/usr/share/fonts/truetype/noto/NotoSansCJK-Regular.ttc",
    "/usr/share/fonts/OTF/NotoSansCJK-Regular.ttc",
    // Other fonts with CJK support.
    "/usr/share/fonts/truetype/droid/DroidSansFallbackFull.ttf",
    "/usr/share/fonts/truetype/wqy/wqy-microhei.ttc",
    "/usr/share/fonts/wenquanyi/wqy-microhei/wqy-microhei.ttc",
    "/usr/share/fonts/truetype/unifont/unifont.ttf",
    // Noto scripts: Latin/Cyrillic/Greek extras, Hebrew, Arabic, symbols.
    "/usr/share/fonts/truetype/noto/NotoSans-Regular.ttf",
    "/usr/share/fonts/noto/NotoSans-Regular.ttf",
    "/usr/share/fonts/truetype/noto/NotoSansHebrew-Regular.ttf",
    "/usr/share/fonts/truetype/noto/NotoSansArabic-Regular.ttf",
    "/usr/share/fonts/truetype/noto/NotoSansSymbols-Regular.ttf",
    "/usr/share/fonts/truetype/noto/NotoSansSymbols2-Regular.ttf",
    "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf",
    "/usr/share/fonts/dejavu/DejaVuSans.ttf",
    // macOS paths.
    "/System/Library/Fonts/PingFang.ttc",
    "/System/Library/Fonts/Hiragino Sans GB.ttc",
    "/System/Library/Fonts/Supplemental/Arial Unicode.ttf",
    "/Library/Fonts/Arial Unicode.ttf",
    // Windows paths.
    "C:\\Windows\\Fonts\\msyh.ttc",
    "C:\\Windows\\Fonts\\YuGothR.ttc",
    "C:\\Windows\\Fonts\\malgun.ttf",
    "C:\\Windows\\Fonts\\segoeui.ttf",
    // Android system fonts (API 26+ names vary by OEM).
    "/system/fonts/NotoSansCJK-Regular.ttc",
    "/system/fonts/NotoSansCJKsc-Regular.otf",
    "/system/fonts/NotoSansSC-Regular.otf",
    "/system/fonts/NotoSans-Regular.ttf",
    "/system/fonts/DroidSansFallback.ttf",
    "/system/fonts/NotoNaskhArabic-Regular.ttf",
    // iOS
    "/System/Library/Fonts/Core/PingFang.ttc",
    "/System/Library/Fonts/LanguageSupport/PingFang.ttc",
];

const EMOJI_CANDIDATES: &[&str] = &[
    "/usr/share/fonts/truetype/noto/NotoColorEmoji.ttf",
    "/usr/share/fonts/google-noto-emoji/NotoColorEmoji.ttf",
    "/usr/share/fonts/noto/NotoColorEmoji.ttf",
    "/System/Library/Fonts/Apple Color Emoji.ttc",
    "C:\\Windows\\Fonts\\seguiemj.ttf",
    "/system/fonts/NotoColorEmoji.ttf",
    "/system/fonts/NotoColorEmojiFlags.ttf",
    "/System/Library/Fonts/Apple Color Emoji.ttc",
    "/System/Library/Fonts/Core/Apple Color Emoji.ttc",
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn discover_does_not_panic() {
        let chain = FontChain::discover();
        assert_eq!(
            chain.path_for(FontRole::Cjk),
            chain.fallbacks.first().map(|p| p.as_path())
        );
    }
}
