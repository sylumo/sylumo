//! Lightweight locale helpers without ICU crates.

/// Simple locale tag (`en`, `ru`, `ar`, and similar).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Locale {
    /// Language tag similar to BCP 47.
    pub tag: String,
}

impl Locale {
    pub fn new(tag: impl Into<String>) -> Self {
        Self { tag: tag.into() }
    }

    /// Reads `LC_ALL` or `LANG` from the environment and defaults to `en`.
    pub fn from_env() -> Self {
        let raw = std::env::var("LC_ALL")
            .or_else(|_| std::env::var("LANG"))
            .unwrap_or_else(|_| "en".into());
        let tag = raw
            .split(['.', '_', '-'])
            .next()
            .unwrap_or("en")
            .to_ascii_lowercase();
        Self { tag }
    }

    pub fn is_rtl(&self) -> bool {
        matches!(
            self.tag.as_str(),
            "ar" | "he" | "fa" | "ur" | "yi" | "ps" | "sd"
        )
    }
}

/// Number-formatting convention for a locale.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NumberSeparators {
    pub decimal: char,
    /// Thousands grouping separator. `None` means no grouping.
    pub group: Option<char>,
}

impl Locale {
    /// Language subtag, for example `"ru"` from `ru`, `ru-RU`, or `ru_RU.UTF-8`.
    pub fn language(&self) -> String {
        self.tag
            .split(['.', '_', '-', '@'])
            .next()
            .unwrap_or("en")
            .to_ascii_lowercase()
    }

    /// Decimal and grouping separators from a hand-written table with no ICU.
    /// `en` uses `1,234.5`; `ru`/`uk`/`pl`/`cs` use `1 234,5` with NBSP; `fr` uses a narrow NBSP; `de`/`es`/`it`/`nl`/`pt`/`tr` use `1.234,5`. Unknown languages follow `en`.
    pub fn separators(&self) -> NumberSeparators {
        match self.language().as_str() {
            "ru" | "uk" | "pl" | "cs" | "sk" | "bg" | "sv" | "fi" | "nb" | "no" => {
                NumberSeparators {
                    decimal: ',',
                    group: Some('\u{00A0}'),
                }
            }
            "fr" => NumberSeparators {
                decimal: ',',
                group: Some('\u{202F}'),
            },
            "de" | "es" | "it" | "nl" | "pt" | "tr" | "id" | "da" => NumberSeparators {
                decimal: ',',
                group: Some('.'),
            },
            _ => NumberSeparators {
                decimal: '.',
                group: Some(','),
            },
        }
    }

    pub fn decimal_separator(&self) -> char {
        self.separators().decimal
    }

    /// Full month name for `month` 1-12 in this locale. `en`, `ru`, and `de` are supported; other languages fall back to English.
    pub fn month_name(&self, month: u32) -> &'static str {
        let i = (month.clamp(1, 12) - 1) as usize;
        match self.language().as_str() {
            "ru" => [
                "Январь",
                "Февраль",
                "Март",
                "Апрель",
                "Май",
                "Июнь",
                "Июль",
                "Август",
                "Сентябрь",
                "Октябрь",
                "Ноябрь",
                "Декабрь",
            ][i],
            "de" => [
                "Januar",
                "Februar",
                "März",
                "April",
                "Mai",
                "Juni",
                "Juli",
                "August",
                "September",
                "Oktober",
                "November",
                "Dezember",
            ][i],
            _ => [
                "January",
                "February",
                "March",
                "April",
                "May",
                "June",
                "July",
                "August",
                "September",
                "October",
                "November",
                "December",
            ][i],
        }
    }

    pub fn time_name(&self) -> &'static str {
        match self.language().as_str() {
            "ru" => "Время",
            "de" => "Uhrzeit",
            _ => "Time",
        }
    }

    /// Labels for the hour and minute fields in a time picker.
    pub fn time_unit_names(&self) -> (&'static str, &'static str) {
        match self.language().as_str() {
            "ru" => ("Часы", "Минуты"),
            "de" => ("Stunde", "Minute"),
            _ => ("Hour", "Minute"),
        }
    }
}

/// Formats an integer with ASCII digits, independent of locale.
pub fn format_int(n: i64) -> String {
    n.to_string()
}

fn group_digits(digits: &str, sep: Option<char>) -> String {
    let Some(sep) = sep else {
        return digits.to_string();
    };
    let n = digits.len();
    let mut out = String::with_capacity(n + n / 3);
    for (i, ch) in digits.chars().enumerate() {
        if i > 0 && (n - i).is_multiple_of(3) {
            out.push(sep);
        }
        out.push(ch);
    }
    out
}

/// Formats an integer with locale-specific grouping, such as `1,234,567`, `1 234 567`, or `1.234.567`.
pub fn format_number(n: i64, locale: &Locale) -> String {
    let sep = locale.separators();
    let digits = n.unsigned_abs().to_string();
    let body = group_digits(&digits, sep.group);
    if n < 0 { format!("-{body}") } else { body }
}

/// Formats a float with exactly `decimals` fractional digits, grouped integer part, and the locale decimal separator.
/// Non-finite values print as `NaN`, `∞`, or `-∞`.
pub fn format_float(x: f64, decimals: usize, locale: &Locale) -> String {
    if x.is_nan() {
        return "NaN".into();
    }
    if x.is_infinite() {
        return if x > 0.0 { "∞".into() } else { "-∞".into() };
    }
    let sep = locale.separators();
    let raw = format!("{:.*}", decimals, x.abs());
    let (int_part, frac) = match raw.split_once('.') {
        Some((i, f)) => (i, Some(f)),
        None => (raw.as_str(), None),
    };
    let mut out = group_digits(int_part, sep.group);
    if let Some(f) = frac {
        out.push(sep.decimal);
        out.push_str(f);
    }
    // Do not emit a signed zero for values that round to zero.
    let negative = x.is_sign_negative() && out.chars().any(|c| c.is_ascii_digit() && c != '0');
    if negative { format!("-{out}") } else { out }
}

/// Formats a date for the locale. `en` uses ISO `2026-11-15`. `ru`, `de`, and similar locales use `15.11.2026`.
pub fn format_date_for(locale: &Locale, year: i32, month: u32, day: u32) -> String {
    match locale.language().as_str() {
        "ru" | "de" | "uk" | "pl" | "cs" | "tr" | "fi" | "nb" | "no" => {
            format!("{day:02}.{month:02}.{year:04}")
        }
        _ => format_date(year, month, day),
    }
}

/// Formats a locale time label as 24-hour `HH:MM` for every supported locale.
pub fn format_time_for(_locale: &Locale, hour: u32, minute: u32) -> String {
    format_time(hour, minute)
}

/// Formats `yyyy-mm-dd` (ISO). Applications may replace this default.
pub fn format_date(year: i32, month: u32, day: u32) -> String {
    format!("{year:04}-{month:02}-{day:02}")
}

/// Formats 24-hour `HH:MM`.
pub fn format_time(hour: u32, minute: u32) -> String {
    format!("{hour:02}:{minute:02}")
}

/// Mirrors start and end for RTL layout.
pub fn mirror_start_end(rtl: bool, start: f32, end: f32) -> (f32, f32) {
    if rtl { (end, start) } else { (start, end) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rtl_tags() {
        assert!(Locale::new("ar").is_rtl());
        assert!(!Locale::new("en").is_rtl());
    }

    #[test]
    fn number_grouping_per_locale() {
        let (en, ru, de) = (Locale::new("en"), Locale::new("ru"), Locale::new("de"));
        assert_eq!(format_number(1_234_567, &en), "1,234,567");
        assert_eq!(format_number(1_234_567, &ru), "1\u{a0}234\u{a0}567");
        assert_eq!(format_number(-1_234_567, &de), "-1.234.567");
        assert_eq!(format_number(0, &en), "0");
        assert_eq!(format_number(999, &en), "999");
        assert_eq!(format_number(1000, &en), "1,000");
        assert_eq!(format_number(i64::MIN, &en), "-9,223,372,036,854,775,808");
        assert_eq!(Locale::new("ru_RU.UTF-8").decimal_separator(), ',');
    }

    #[test]
    fn float_decimal_separators() {
        assert_eq!(format_float(1234.5, 2, &Locale::new("en")), "1,234.50");
        assert_eq!(format_float(1234.5, 2, &Locale::new("de")), "1.234,50");
        assert_eq!(format_float(1234.5, 1, &Locale::new("ru")), "1\u{a0}234,5");
        assert_eq!(format_float(-0.004, 2, &Locale::new("en")), "0.00");
        assert_eq!(
            format_float(-std::f64::consts::PI, 3, &Locale::new("de")),
            "-3,142"
        );
        assert_eq!(format_float(42.0, 0, &Locale::new("en")), "42");
        assert_eq!(format_float(f64::NAN, 2, &Locale::new("en")), "NaN");
    }

    #[test]
    fn month_names_and_dates() {
        assert_eq!(Locale::new("ru").month_name(11), "Ноябрь");
        assert_eq!(Locale::new("de").month_name(3), "März");
        assert_eq!(Locale::new("en").month_name(13), "December");
        assert_eq!(
            format_date_for(&Locale::new("de"), 2026, 11, 5),
            "05.11.2026"
        );
        assert_eq!(
            format_date_for(&Locale::new("en"), 2026, 11, 5),
            "2026-11-05"
        );
        assert_eq!(format_time_for(&Locale::new("ru"), 7, 5), "07:05");
    }

    #[test]
    fn date_format() {
        assert_eq!(format_date(2026, 11, 15), "2026-11-15");
    }
}
