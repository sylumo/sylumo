//! Utilitarian design tokens, borders, and themes.

use crate::color::Color;
use crate::geometry::Insets;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Cursor {
    #[default]
    Default,
    Text,
    Pointer,
    ResizeEw,
    ResizeNs,
    NotAllowed,
}

/// Uniform corner radius. `Radius::UTIL` is 2px; `Theme::util_dark()` uses 6px.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Radius {
    pub value: f32,
}

impl Radius {
    pub const ZERO: Self = Self { value: 0.0 };
    pub const UTIL: Self = Self { value: 2.0 };

    pub const fn new(value: f32) -> Self {
        Self { value }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Border {
    pub width: f32,
    pub color: Color,
}

impl Default for Border {
    fn default() -> Self {
        Self {
            width: 0.0,
            color: Color::TRANSPARENT,
        }
    }
}

impl Border {
    pub const fn new(width: f32, color: Color) -> Self {
        Self { width, color }
    }
}

/// Simple solid drop shadow without blur.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Shadow {
    pub offset_x: f32,
    pub offset_y: f32,
    pub color: Color,
}

impl Default for Shadow {
    fn default() -> Self {
        Self {
            offset_x: 0.0,
            offset_y: 0.0,
            color: Color::TRANSPARENT,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Style {
    pub padding: Insets,
    pub margin: Insets,
    pub background: Color,
    pub border: Border,
    pub radius: Radius,
    pub cursor: Cursor,
}

impl Default for Style {
    fn default() -> Self {
        Self {
            padding: Insets::ZERO,
            margin: Insets::ZERO,
            background: Color::TRANSPARENT,
            border: Border::default(),
            radius: Radius::UTIL,
            cursor: Cursor::Default,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Density {
    Compact,
    #[default]
    Comfortable,
    /// Touch-first metrics: control heights are at least 44 logical pixels.
    Touch,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ControlSize {
    /// 24px.
    Sm,
    /// 32px.
    #[default]
    Md,
    /// 40px.
    Lg,
}

impl ControlSize {
    pub fn height(self) -> f32 {
        self.height_for(Density::Comfortable)
    }

    /// Control height for `density`. [`Density::Touch`] raises every size to at least 44.
    pub fn height_for(self, density: Density) -> f32 {
        let base: f32 = match self {
            Self::Sm => 24.0,
            Self::Md => 32.0,
            Self::Lg => 40.0,
        };
        if density == Density::Touch {
            base.max(44.0)
        } else {
            base
        }
    }

    pub fn pad_x(self, density: Density) -> f32 {
        match (self, density) {
            (Self::Sm, Density::Compact) => 6.0,
            (Self::Sm, Density::Comfortable | Density::Touch) => 8.0,
            (Self::Md, Density::Compact) => 8.0,
            (Self::Md, Density::Comfortable | Density::Touch) => 12.0,
            (Self::Lg, Density::Compact) => 12.0,
            (Self::Lg, Density::Comfortable | Density::Touch) => 16.0,
        }
    }
}

/// Semantic intent of a control.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Intent {
    #[default]
    Neutral,
    Accent,
    Danger,
    Success,
    Warning,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Variant {
    #[default]
    Primary,
    Secondary,
    /// No border, with a light hover highlight.
    Ghost,
    Danger,
    Link,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum TypeScale {
    /// 11/14.
    Caption,
    /// 13/18.
    #[default]
    Body,
    /// 13/16.
    Label,
    /// 16/22.
    Title,
    /// 22/28.
    Display,
}

impl TypeScale {
    pub fn size(self) -> f32 {
        match self {
            Self::Caption => 11.0,
            Self::Body | Self::Label => 13.0,
            Self::Title => 16.0,
            Self::Display => 22.0,
        }
    }

    pub fn line_height(self) -> f32 {
        match self {
            Self::Caption => 14.0,
            Self::Label => 16.0,
            Self::Body => 18.0,
            Self::Title => 22.0,
            Self::Display => 28.0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FontSizes {
    /// Caption size.
    pub caption: f32,
    pub body: f32,
    pub label: f32,
    pub title: f32,
    /// Display or large heading size.
    pub display: f32,
}

impl Default for FontSizes {
    fn default() -> Self {
        Self {
            caption: 11.0,
            body: 13.0,
            label: 13.0,
            title: 16.0,
            display: 22.0,
        }
    }
}

/// Preferred font-family roles for a theme.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct FontFamilyPref {
    /// Sans-serif UI family.
    pub sans: String,
    pub mono: String,
    pub emoji: String,
}

impl FontFamilyPref {
    /// Utilitarian defaults: bundled IBM Plex plus optional OS emoji.
    pub fn util() -> Self {
        Self {
            sans: "IBM Plex Sans".into(),
            mono: "IBM Plex Mono".into(),
            emoji: "Noto Color Emoji".into(),
        }
    }
}

/// Application theme with a utilitarian palette.
#[derive(Debug, Clone, PartialEq)]
pub struct Theme {
    pub background: Color,
    /// Elevated surface for panels and menus.
    pub bg_elevated: Color,
    pub foreground: Color,
    pub fg_muted: Color,
    pub border: Color,
    pub border_strong: Color,
    pub accent: Color,
    pub accent_fg: Color,
    pub danger: Color,
    pub danger_fg: Color,
    pub success: Color,
    pub warning: Color,
    pub control: Color,
    pub control_hover: Color,
    pub control_active: Color,
    pub control_disabled: Color,
    pub fonts: FontSizes,
    /// Base spacing unit. Compact uses 4 and comfortable uses 8.
    pub space: f32,
    pub density: Density,
    pub radius: Radius,
    pub border_width: f32,
    pub focus_ring: f32,
    pub reduce_motion: bool,
    pub font_family: FontFamilyPref,
    /// Right-to-left layout. `Row` reverses children and `Padding` mirrors left and right insets. See [`Theme::with_rtl`] and [`Theme::auto_rtl`].
    pub rtl: bool,
}

impl Theme {
    /// Sets the RTL flag.
    pub fn with_rtl(mut self, rtl: bool) -> Self {
        self.rtl = rtl;
        self
    }

    /// Sets the RTL flag from a [`crate::locale::Locale`].
    pub fn with_locale(self, locale: &crate::locale::Locale) -> Self {
        let rtl = locale.is_rtl();
        self.with_rtl(rtl)
    }

    /// Sets the RTL flag from the process environment (`LC_ALL` / `LANG`).
    pub fn auto_rtl(self) -> Self {
        self.with_locale(&crate::locale::Locale::from_env())
    }

    pub fn util_light() -> Self {
        Self {
            background: Color::from_rgb(250, 250, 250),
            bg_elevated: Color::from_rgb(255, 255, 255),
            foreground: Color::from_rgb(23, 23, 23),
            fg_muted: Color::from_rgb(115, 115, 115),
            border: Color::from_rgb(212, 212, 212),
            border_strong: Color::from_rgb(64, 64, 64),
            accent: Color::from_rgb(23, 23, 23),
            accent_fg: Color::from_rgb(250, 250, 250),
            danger: Color::from_rgb(185, 28, 28),
            danger_fg: Color::WHITE,
            success: Color::from_rgb(21, 128, 61),
            warning: Color::from_rgb(161, 98, 7),
            control: Color::from_rgb(255, 255, 255),
            control_hover: Color::from_rgb(245, 245, 245),
            control_active: Color::from_rgb(229, 229, 229),
            control_disabled: Color::from_rgb(245, 245, 245),
            fonts: FontSizes::default(),
            space: 8.0,
            density: Density::Comfortable,
            radius: Radius::UTIL,
            border_width: 1.0,
            focus_ring: 2.0,
            reduce_motion: false,
            font_family: FontFamilyPref::util(),
            rtl: false,
        }
    }

    pub fn util_dark() -> Self {
        Self {
            background: Color::from_rgb(13, 15, 20),
            bg_elevated: Color::from_rgb(21, 24, 31),
            foreground: Color::from_rgb(236, 238, 243),
            fg_muted: Color::from_rgb(168, 176, 190),
            border: Color::from_rgb(52, 58, 70),
            border_strong: Color::from_rgb(122, 162, 255),
            accent: Color::from_rgb(122, 162, 255),
            accent_fg: Color::from_rgb(13, 15, 20),
            danger: Color::from_rgb(248, 113, 113),
            danger_fg: Color::from_rgb(18, 19, 22),
            success: Color::from_rgb(74, 222, 128),
            warning: Color::from_rgb(250, 204, 21),
            control: Color::from_rgb(21, 24, 31),
            control_hover: Color::from_rgb(32, 36, 46),
            control_active: Color::from_rgb(46, 52, 66),
            control_disabled: Color::from_rgb(28, 31, 38),
            fonts: FontSizes::default(),
            space: 8.0,
            density: Density::Comfortable,
            radius: Radius::new(6.0),
            border_width: 1.0,
            focus_ring: 2.0,
            reduce_motion: false,
            font_family: FontFamilyPref::util(),
            rtl: false,
        }
    }

    pub fn util_light_compact() -> Self {
        let mut t = Self::util_light();
        t.density = Density::Compact;
        t.space = 4.0;
        t
    }

    /// Light theme with [`Density::Touch`] metrics.
    pub fn touch() -> Self {
        Self::util_light_touch()
    }

    pub fn util_light_touch() -> Self {
        let mut t = Self::util_light();
        t.density = Density::Touch;
        t.space = 12.0;
        t
    }

    pub fn util_dark_touch() -> Self {
        let mut t = Self::util_dark();
        t.density = Density::Touch;
        t.space = 12.0;
        t
    }

    /// Height of `size` under this theme's density.
    pub fn control_height(&self, size: ControlSize) -> f32 {
        size.height_for(self.density)
    }

    pub fn spacing(&self, units: f32) -> f32 {
        self.space * units
    }

    /// Snaps an absolute spacing value to the allowed scale 2/4/8/12/16/24/32.
    pub fn space_token(&self, px: f32) -> f32 {
        const SCALE: [f32; 7] = [2.0, 4.0, 8.0, 12.0, 16.0, 24.0, 32.0];
        SCALE
            .iter()
            .copied()
            .min_by(|a, b| {
                (a - px)
                    .abs()
                    .partial_cmp(&(b - px).abs())
                    .unwrap_or(std::cmp::Ordering::Equal)
            })
            .unwrap_or(8.0)
    }

    /// Overlay motion duration in milliseconds. Returns 0 when `reduce_motion` is set.
    pub fn overlay_ms(&self) -> u64 {
        if self.reduce_motion { 0 } else { 160 }
    }

    /// Relative luminance of a color in sRGB.
    pub fn relative_luminance(c: Color) -> f32 {
        let lin = |u: u8| {
            let s = u as f32 / 255.0;
            if s <= 0.03928 {
                s / 12.92
            } else {
                ((s + 0.055) / 1.055).powf(2.4)
            }
        };
        0.2126 * lin(c.r) + 0.7152 * lin(c.g) + 0.0722 * lin(c.b)
    }

    /// Contrast ratio between two colors.
    pub fn contrast_ratio(a: Color, b: Color) -> f32 {
        let (l1, l2) = (Self::relative_luminance(a), Self::relative_luminance(b));
        let (hi, lo) = if l1 > l2 { (l1, l2) } else { (l2, l1) };
        (hi + 0.05) / (lo + 0.05)
    }

    /// Returns whether body text on the background and elevated surfaces meets WCAG AA (4.5:1).
    pub fn meets_aa_body(&self) -> bool {
        Self::contrast_ratio(self.foreground, self.background) >= 4.5
            && Self::contrast_ratio(self.foreground, self.bg_elevated) >= 4.5
    }

    pub const AA_TEXT: f32 = 4.5;
    /// WCAG AA minimum for large text and UI components.
    pub const AA_LARGE: f32 = 3.0;

    /// Returns whether `fg` on `bg` meets AA for body text (4.5:1).
    pub fn meets_aa(fg: Color, bg: Color) -> bool {
        Self::contrast_ratio(fg, bg) >= Self::AA_TEXT
    }

    /// Returns whether `fg` on `bg` meets AA for large text or graphics (3:1).
    pub fn meets_aa_large(fg: Color, bg: Color) -> bool {
        Self::contrast_ratio(fg, bg) >= Self::AA_LARGE
    }

    /// Returns whether `danger` text meets AA on page and elevated surfaces, and whether `danger_fg` is readable on a `danger` fill.
    pub fn meets_aa_danger(&self) -> bool {
        Self::meets_aa(self.danger, self.background)
            && Self::meets_aa(self.danger, self.bg_elevated)
            && Self::meets_aa(self.danger_fg, self.danger)
    }

    /// Returns whether `success` text meets AA on page and elevated surfaces.
    pub fn meets_aa_success(&self) -> bool {
        Self::meets_aa(self.success, self.background)
            && Self::meets_aa(self.success, self.bg_elevated)
    }

    /// Returns whether `warning` text meets AA on page and elevated surfaces.
    pub fn meets_aa_warning(&self) -> bool {
        Self::meets_aa(self.warning, self.background)
            && Self::meets_aa(self.warning, self.bg_elevated)
    }

    /// Returns whether every audited pair meets AA: body, muted, accent, danger, success, and warning.
    pub fn meets_aa_semantic(&self) -> bool {
        self.audit_contrast().iter().all(|c| c.pass)
    }

    /// Shifts `fg` toward black or white until it reaches `min_ratio` on `bg`. Returns `fg` unchanged if it already passes.
    pub fn ensure_contrast(fg: Color, bg: Color, min_ratio: f32) -> Color {
        if Self::contrast_ratio(fg, bg) >= min_ratio {
            return fg;
        }
        // Move toward the extreme that is farther from the background.
        let target = if Self::relative_luminance(bg) > 0.5 {
            Color::BLACK
        } else {
            Color::WHITE
        };
        let mut best = fg;
        for step in 1..=20u32 {
            let t = step as f32 / 20.0;
            let mix = |a: u8, b: u8| (a as f32 + (b as f32 - a as f32) * t).round() as u8;
            best = Color::from_rgb(
                mix(fg.r, target.r),
                mix(fg.g, target.g),
                mix(fg.b, target.b),
            );
            if Self::contrast_ratio(best, bg) >= min_ratio {
                break;
            }
        }
        best
    }

    /// Runs a full contrast audit for this theme. CI tests use this.
    pub fn audit_contrast(&self) -> Vec<ContrastCheck> {
        let mut out = Vec::new();
        let mut check = |name: &'static str, fg: Color, bg: Color, required: f32| {
            let ratio = Self::contrast_ratio(fg, bg);
            out.push(ContrastCheck {
                name,
                ratio,
                required,
                pass: ratio >= required,
            });
        };
        check(
            "foreground/background",
            self.foreground,
            self.background,
            Self::AA_TEXT,
        );
        check(
            "foreground/bg_elevated",
            self.foreground,
            self.bg_elevated,
            Self::AA_TEXT,
        );
        check(
            "fg_muted/background",
            self.fg_muted,
            self.background,
            Self::AA_TEXT,
        );
        check(
            "fg_muted/bg_elevated",
            self.fg_muted,
            self.bg_elevated,
            Self::AA_TEXT,
        );
        check(
            "accent_fg/accent",
            self.accent_fg,
            self.accent,
            Self::AA_TEXT,
        );
        check(
            "danger/background",
            self.danger,
            self.background,
            Self::AA_TEXT,
        );
        check(
            "danger/bg_elevated",
            self.danger,
            self.bg_elevated,
            Self::AA_TEXT,
        );
        check(
            "danger_fg/danger",
            self.danger_fg,
            self.danger,
            Self::AA_TEXT,
        );
        check(
            "success/background",
            self.success,
            self.background,
            Self::AA_TEXT,
        );
        check(
            "success/bg_elevated",
            self.success,
            self.bg_elevated,
            Self::AA_TEXT,
        );
        check(
            "warning/background",
            self.warning,
            self.background,
            Self::AA_TEXT,
        );
        check(
            "warning/bg_elevated",
            self.warning,
            self.bg_elevated,
            Self::AA_TEXT,
        );
        check(
            "border_strong/background",
            self.border_strong,
            self.background,
            Self::AA_LARGE,
        );
        out
    }
}

/// One entry from [`Theme::audit_contrast`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ContrastCheck {
    /// Pair name, for example `"danger/background"`.
    pub name: &'static str,
    pub ratio: f32,
    pub required: f32,
    /// Whether `ratio >= required`.
    pub pass: bool,
}

impl Default for Theme {
    fn default() -> Self {
        Self::util_dark()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn util_themes_meet_aa() {
        assert!(Theme::util_light().meets_aa_body());
        assert!(Theme::util_dark().meets_aa_body());
    }

    #[test]
    fn default_theme_is_dark() {
        assert_eq!(Theme::default().background, Theme::util_dark().background);
        assert_eq!(Theme::default().foreground, Theme::util_dark().foreground);
    }

    #[test]
    fn ensure_contrast_reaches_target() {
        let bg = Color::from_rgb(255, 255, 255);
        let weak = Color::from_rgb(200, 200, 200);
        let fixed = Theme::ensure_contrast(weak, bg, Theme::AA_TEXT);
        assert!(Theme::contrast_ratio(fixed, bg) >= Theme::AA_TEXT);
        assert_eq!(Theme::ensure_contrast(Color::BLACK, bg, 4.5), Color::BLACK);
    }

    #[test]
    fn control_heights() {
        assert_eq!(ControlSize::Sm.height(), 24.0);
        assert_eq!(ControlSize::Md.height(), 32.0);
        assert_eq!(ControlSize::Lg.height(), 40.0);
        assert_eq!(ControlSize::Sm.height_for(Density::Touch), 44.0);
        assert_eq!(ControlSize::Md.height_for(Density::Touch), 44.0);
        assert_eq!(ControlSize::Lg.height_for(Density::Touch), 44.0);
        assert_eq!(Theme::touch().density, Density::Touch);
        assert!(Theme::touch().control_height(ControlSize::Md) >= 44.0);
    }
}
