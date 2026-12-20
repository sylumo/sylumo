//! Desktop integration shared by the Linux backends (X11 / Wayland): native file dialogs via `zenity` / `kdialog` and dark-mode detection.
//!
//! Dialogs run as child processes and their stdout is parsed. This does not add Cargo dependencies; the crate keeps an empty `[dependencies]` table.

use std::io::ErrorKind;
use std::path::PathBuf;
use std::process::{Command, Stdio};

/// One dialog helper invocation: program name plus arguments.
pub type DialogCandidate = (String, Vec<String>);

/// Command lines to try, in order, for an open-file dialog.
pub fn open_dialog_candidates() -> Vec<DialogCandidate> {
    vec![
        (
            "zenity".into(),
            vec!["--file-selection".into(), "--title=Open".into()],
        ),
        ("kdialog".into(), vec!["--getopenfilename".into()]),
    ]
}

/// Command lines to try, in order, for a folder-picker dialog.
pub fn folder_dialog_candidates() -> Vec<DialogCandidate> {
    vec![
        (
            "zenity".into(),
            vec![
                "--file-selection".into(),
                "--directory".into(),
                "--title=Select Folder".into(),
            ],
        ),
        ("kdialog".into(), vec!["--getexistingdirectory".into()]),
    ]
}

/// Command lines to try, in order, for a save-file dialog.
pub fn save_dialog_candidates(suggested: &str) -> Vec<DialogCandidate> {
    let mut zenity = vec![
        "--file-selection".to_string(),
        "--save".to_string(),
        "--confirm-overwrite".to_string(),
        "--title=Save".to_string(),
    ];
    let mut kdialog = vec!["--getsavefilename".to_string()];
    if !suggested.is_empty() {
        zenity.push(format!("--filename={suggested}"));
        kdialog.push(suggested.to_string());
    }
    vec![("zenity".into(), zenity), ("kdialog".into(), kdialog)]
}

/// Parses file-dialog helper stdout (first line, trailing newline stripped).
pub fn parse_dialog_output(stdout: &[u8]) -> Option<PathBuf> {
    let text = String::from_utf8_lossy(stdout);
    let line = text.lines().next()?.trim_end_matches('\r');
    if line.is_empty() {
        None
    } else {
        Some(PathBuf::from(line))
    }
}

/// Runs the first helper that exists on this system.
///
/// * Helper missing (`NotFound`) -> try the next candidate.
/// * Helper started but exited non-zero (user cancelled) -> `None`, with no fallback.
/// * Helper succeeded -> parsed path.
pub fn run_dialog_candidates(candidates: &[DialogCandidate]) -> Option<PathBuf> {
    for (program, args) in candidates {
        let out = Command::new(program)
            .args(args)
            .stdin(Stdio::null())
            .stderr(Stdio::null())
            .output();
        match out {
            Ok(o) if o.status.success() => return parse_dialog_output(&o.stdout),
            Ok(_) => return None,
            Err(e) if e.kind() == ErrorKind::NotFound => continue,
            Err(_) => continue,
        }
    }
    None
}

/// OS open-file dialog (`zenity`, then `kdialog`).
pub fn open_file_dialog() -> Option<PathBuf> {
    run_dialog_candidates(&open_dialog_candidates())
}

/// OS folder-picker dialog (`zenity --directory`, then `kdialog`).
pub fn open_folder_dialog() -> Option<PathBuf> {
    run_dialog_candidates(&folder_dialog_candidates())
}

/// OS save-file dialog (`zenity`, then `kdialog`).
pub fn save_file_dialog(suggested: &str) -> Option<PathBuf> {
    run_dialog_candidates(&save_dialog_candidates(suggested))
}

// ---------------------------------------------------------------------------
// Dark-mode detection.
// ---------------------------------------------------------------------------

/// Interprets an arbitrary theme / color-scheme string: `Some(true)` if it names a dark variant, `Some(false)` if light.
pub fn scheme_is_dark(value: &str) -> Option<bool> {
    let v = value.trim().trim_matches('\'').to_ascii_lowercase();
    if v.is_empty() {
        return None;
    }
    if v.contains("dark") {
        Some(true)
    } else if v.contains("light") || v == "default" || v == "no-preference" {
        Some(false)
    } else {
        None
    }
}

/// Environment hints: `COLOR_SCHEME`, `GTK_THEME` (for example `Adwaita:dark`).
pub fn env_prefers_dark() -> Option<bool> {
    for var in ["COLOR_SCHEME", "GTK_THEME"] {
        if let Ok(v) = std::env::var(var)
            && let Some(d) = scheme_is_dark(&v)
        {
            return Some(d);
        }
    }
    None
}

/// `gsettings get org.gnome.desktop.interface color-scheme` (spawns a process).
pub fn gsettings_prefers_dark() -> Option<bool> {
    let out = Command::new("gsettings")
        .args(["get", "org.gnome.desktop.interface", "color-scheme"])
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
        .ok()?;
    if !out.status.success() {
        return None;
    }
    let s = String::from_utf8_lossy(&out.stdout).to_string();
    if s.contains("prefer-dark") {
        return Some(true);
    }
    if s.contains("prefer-light") || s.contains("default") {
        return Some(false);
    }
    None
}

/// Values extracted from an XSETTINGS blob.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct XSettingsHints {
    /// `Net/ThemeName`.
    pub theme_name: Option<String>,
    /// `Gtk/ApplicationPreferDarkTheme`.
    pub prefer_dark: Option<bool>,
    /// `Xft/DPI` (the protocol value is 1024 * dpi; stored as dpi).
    pub xft_dpi: Option<f32>,
}

impl XSettingsHints {
    /// Dark-mode verdict derived from the theme name / prefer-dark setting.
    pub fn dark(&self) -> Option<bool> {
        if let Some(true) = self.prefer_dark {
            return Some(true);
        }
        if let Some(name) = &self.theme_name
            && let Some(d) = scheme_is_dark(name)
        {
            return Some(d);
        }
        self.prefer_dark
    }
}

/// Parses a `_XSETTINGS_SETTINGS` property payload.
pub fn parse_xsettings(data: &[u8]) -> XSettingsHints {
    let mut hints = XSettingsHints::default();
    if data.len() < 12 {
        return hints;
    }
    let big = data[0] == 1; // MSBFirst (byte order of the XSETTINGS blob).
    let u16_at = |o: usize| -> Option<u16> {
        let b: [u8; 2] = data.get(o..o + 2)?.try_into().ok()?;
        Some(if big {
            u16::from_be_bytes(b)
        } else {
            u16::from_le_bytes(b)
        })
    };
    let u32_at = |o: usize| -> Option<u32> {
        let b: [u8; 4] = data.get(o..o + 4)?.try_into().ok()?;
        Some(if big {
            u32::from_be_bytes(b)
        } else {
            u32::from_le_bytes(b)
        })
    };
    let pad4 = |n: usize| (n + 3) & !3;

    let Some(count) = u32_at(8) else { return hints };
    let mut o = 12usize;
    for _ in 0..count {
        let Some(&ty) = data.get(o) else { break };
        let Some(name_len) = u16_at(o + 2) else { break };
        let name_len = name_len as usize;
        let name_start = o + 4;
        let Some(name_bytes) = data.get(name_start..name_start + name_len) else {
            break;
        };
        let name = String::from_utf8_lossy(name_bytes).into_owned();
        o = name_start + pad4(name_len) + 4; // Skip the last-change serial.
        match ty {
            0 => {
                let Some(v) = u32_at(o) else { break };
                match name.as_str() {
                    "Gtk/ApplicationPreferDarkTheme" => hints.prefer_dark = Some(v != 0),
                    "Xft/DPI" => hints.xft_dpi = Some(v as f32 / 1024.0),
                    _ => {}
                }
                o += 4;
            }
            1 => {
                let Some(len) = u32_at(o) else { break };
                let len = len as usize;
                let Some(bytes) = data.get(o + 4..o + 4 + len) else {
                    break;
                };
                if name == "Net/ThemeName" {
                    hints.theme_name = Some(String::from_utf8_lossy(bytes).into_owned());
                }
                o += 4 + pad4(len);
            }
            2 => o += 8, // COLOR: 4 * CARD16.
            _ => break,
        }
    }
    hints
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dialog_output_parsing() {
        assert_eq!(
            parse_dialog_output(b"/home/u/a b.txt\n"),
            Some(PathBuf::from("/home/u/a b.txt"))
        );
        assert_eq!(parse_dialog_output(b"\n"), None);
        assert_eq!(parse_dialog_output(b""), None);
    }

    #[test]
    fn dialog_command_lines() {
        let open = open_dialog_candidates();
        assert_eq!(open[0].0, "zenity");
        assert!(open[0].1.contains(&"--file-selection".to_string()));
        assert_eq!(open[1].0, "kdialog");
        assert_eq!(open[1].1, vec!["--getopenfilename"]);
        let save = save_dialog_candidates("note.txt");
        assert!(save[0].1.contains(&"--save".to_string()));
        assert!(save[0].1.contains(&"--filename=note.txt".to_string()));
        assert_eq!(save[1].1, vec!["--getsavefilename", "note.txt"]);
    }

    #[test]
    fn folder_dialog_command_lines() {
        let f = folder_dialog_candidates();
        assert_eq!(f[0].0, "zenity");
        assert!(f[0].1.contains(&"--file-selection".to_string()));
        assert!(f[0].1.contains(&"--directory".to_string()));
        assert_eq!(
            f[1],
            (
                "kdialog".to_string(),
                vec!["--getexistingdirectory".to_string()]
            )
        );
    }

    #[test]
    fn dialog_fallback_and_cancel() {
        let ok = vec![
            ("definitely-not-a-real-binary-sylumo".to_string(), vec![]),
            (
                "sh".to_string(),
                vec!["-c".to_string(), "echo /tmp/picked".to_string()],
            ),
        ];
        assert_eq!(
            run_dialog_candidates(&ok),
            Some(PathBuf::from("/tmp/picked"))
        );
        let cancel = vec![
            (
                "sh".to_string(),
                vec!["-c".to_string(), "exit 1".to_string()],
            ),
            (
                "sh".to_string(),
                vec!["-c".to_string(), "echo /tmp/never".to_string()],
            ),
        ];
        assert_eq!(run_dialog_candidates(&cancel), None);
        assert_eq!(run_dialog_candidates(&[]), None);
    }

    #[test]
    fn scheme_strings() {
        assert_eq!(scheme_is_dark("Adwaita:dark"), Some(true));
        assert_eq!(scheme_is_dark("'prefer-dark'"), Some(true));
        assert_eq!(scheme_is_dark("Yaru-light"), Some(false));
        assert_eq!(scheme_is_dark("'default'"), Some(false));
        assert_eq!(scheme_is_dark("Breeze"), None);
        assert_eq!(scheme_is_dark(""), None);
    }

    fn setting_int(buf: &mut Vec<u8>, name: &str, v: u32) {
        buf.push(0);
        buf.push(0);
        buf.extend((name.len() as u16).to_le_bytes());
        buf.extend(name.as_bytes());
        while !buf.len().is_multiple_of(4) {
            buf.push(0);
        }
        buf.extend(0u32.to_le_bytes());
        buf.extend(v.to_le_bytes());
    }

    fn setting_str(buf: &mut Vec<u8>, name: &str, v: &str) {
        buf.push(1);
        buf.push(0);
        buf.extend((name.len() as u16).to_le_bytes());
        buf.extend(name.as_bytes());
        while !buf.len().is_multiple_of(4) {
            buf.push(0);
        }
        buf.extend(0u32.to_le_bytes());
        buf.extend((v.len() as u32).to_le_bytes());
        buf.extend(v.as_bytes());
        while !buf.len().is_multiple_of(4) {
            buf.push(0);
        }
    }

    #[test]
    fn xsettings_parse() {
        let mut blob = vec![0u8, 0, 0, 0]; // LSBFirst plus padding.
        blob.extend(1u32.to_le_bytes()); // Serial.
        blob.extend(3u32.to_le_bytes()); // Setting count.
        setting_int(&mut blob, "Xft/DPI", 144 * 1024);
        setting_str(&mut blob, "Net/ThemeName", "Adwaita-dark");
        setting_int(&mut blob, "Gtk/ApplicationPreferDarkTheme", 0);
        let h = parse_xsettings(&blob);
        assert_eq!(h.xft_dpi, Some(144.0));
        assert_eq!(h.theme_name.as_deref(), Some("Adwaita-dark"));
        assert_eq!(h.prefer_dark, Some(false));
        assert_eq!(h.dark(), Some(true));
        assert_eq!(parse_xsettings(&[1, 2, 3]), XSettingsHints::default());
    }
}
