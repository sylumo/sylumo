//! Extended WCAG AA contrast audit: danger / success / warning on util themes.

use sylumo::Color;
use sylumo::prelude::*;

fn themes() -> Vec<(&'static str, Theme)> {
    vec![
        ("util_light", Theme::util_light()),
        ("util_dark", Theme::util_dark()),
        ("util_light_compact", Theme::util_light_compact()),
    ]
}

#[test]
fn danger_meets_aa_on_all_util_themes() {
    for (name, t) in themes() {
        assert!(
            Theme::contrast_ratio(t.danger, t.background) >= 4.5,
            "{name}: danger/background = {:.2}",
            Theme::contrast_ratio(t.danger, t.background)
        );
        assert!(
            Theme::contrast_ratio(t.danger, t.bg_elevated) >= 4.5,
            "{name}: danger/bg_elevated = {:.2}",
            Theme::contrast_ratio(t.danger, t.bg_elevated)
        );
        assert!(
            Theme::contrast_ratio(t.danger_fg, t.danger) >= 4.5,
            "{name}: danger_fg/danger = {:.2}",
            Theme::contrast_ratio(t.danger_fg, t.danger)
        );
        assert!(t.meets_aa_danger(), "{name}");
    }
}

#[test]
fn success_meets_aa_on_all_util_themes() {
    for (name, t) in themes() {
        assert!(
            Theme::contrast_ratio(t.success, t.background) >= 4.5,
            "{name}: success/background = {:.2}",
            Theme::contrast_ratio(t.success, t.background)
        );
        assert!(
            Theme::contrast_ratio(t.success, t.bg_elevated) >= 4.5,
            "{name}: success/bg_elevated = {:.2}",
            Theme::contrast_ratio(t.success, t.bg_elevated)
        );
        assert!(t.meets_aa_success(), "{name}");
    }
}

#[test]
fn warning_meets_aa_on_all_util_themes() {
    for (name, t) in themes() {
        assert!(t.meets_aa_warning(), "{name}: warning below AA");
    }
}

#[test]
fn full_audit_passes() {
    for (name, t) in themes() {
        let failures: Vec<_> = t
            .audit_contrast()
            .into_iter()
            .filter(|c| !c.pass)
            .map(|c| format!("{} = {:.2} (< {:.1})", c.name, c.ratio, c.required))
            .collect();
        assert!(failures.is_empty(), "{name}: {failures:?}");
        assert!(t.meets_aa_semantic(), "{name}");
    }
}

#[test]
fn audit_reports_known_ratios() {
    let r = Theme::contrast_ratio(Color::BLACK, Color::WHITE);
    assert!((r - 21.0).abs() < 0.01, "{r}");
    let r = Theme::contrast_ratio(Color::WHITE, Color::WHITE);
    assert!((r - 1.0).abs() < 1e-3);
}

#[test]
fn ensure_contrast_repairs_weak_status_colors() {
    let t = Theme::util_light();
    let weak = Color::from_rgb(240, 120, 120);
    assert!(!Theme::meets_aa(weak, t.bg_elevated));
    let fixed = Theme::ensure_contrast(weak, t.bg_elevated, Theme::AA_TEXT);
    assert!(Theme::meets_aa(fixed, t.bg_elevated));

    let d = Theme::util_dark();
    let weak = Color::from_rgb(90, 20, 20);
    let fixed = Theme::ensure_contrast(weak, d.background, Theme::AA_TEXT);
    assert!(Theme::meets_aa(fixed, d.background));
}
