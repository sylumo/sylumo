use std::fs;
use std::path::PathBuf;
use std::process::Command;
use std::time::{SystemTime, UNIX_EPOCH};

fn temp_dir(label: &str) -> PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let dir = std::env::temp_dir().join(format!("sylumo-{label}-{}-{nanos}", std::process::id()));
    fs::create_dir_all(&dir).unwrap();
    dir
}

fn sylumo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .unwrap()
}

fn sylumo_bin() -> &'static str {
    env!("CARGO_BIN_EXE_sylumo")
}

fn run_new(cwd: &PathBuf, name: &str, path: Option<&PathBuf>) -> std::process::Output {
    let mut cmd = Command::new(sylumo_bin());
    cmd.arg("new").arg(name).current_dir(cwd);
    if let Some(path) = path {
        cmd.arg("--path").arg(path);
    }
    cmd.output().unwrap()
}

#[test]
fn creates_platform_skeleton_with_path() {
    let root = temp_dir("create");
    let dest = root.join("demo-app");
    let output = run_new(&root, "demo-app", Some(&sylumo_root()));
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );

    for rel in [
        "Cargo.toml",
        "src/lib.rs",
        "src/main.rs",
        "src/state.rs",
        "src/shell.rs",
        "src/screens/home.rs",
        "src/screens/settings.rs",
        "linux/README.md",
        "windows/README.md",
        "macos/README.md",
        "android/build.sh",
        "android/AndroidManifest.xml",
        "ios/demo-app.xcodeproj/project.pbxproj",
    ] {
        assert!(dest.join(rel).is_file(), "missing {rel}");
    }

    let lib = fs::read_to_string(dest.join("src/lib.rs")).unwrap();
    assert!(lib.contains("sylumo::app!(desktop_root, mobile_root)"));
    let desktop = fs::read_to_string(dest.join("src/main.rs")).unwrap();
    assert!(desktop.contains("demo_app::run()"));
    assert!(!dest.join("src/desktop.rs").exists());
    assert!(!dest.join("src/android.rs").exists());
    assert!(!dest.join("src/ios.rs").exists());
    assert!(!dest.join("linux/Cargo.toml").exists());
    assert!(!dest.join("windows/Cargo.toml").exists());
    assert!(!dest.join("macos/Cargo.toml").exists());
    assert!(!dest.join("android/Cargo.toml").exists());
    assert!(!dest.join("ios/Cargo.toml").exists());
    assert!(!dest.join("android/src").exists());
    assert!(!dest.join("ios/src").exists());
    assert!(!dest.join("demo_app").exists());
    let root_manifest = fs::read_to_string(dest.join("Cargo.toml")).unwrap();
    assert!(root_manifest.contains("[lib]"));
    assert!(root_manifest.contains("crates/sylumo"));
    assert!(root_manifest.contains("src/main.rs"));
    assert!(root_manifest.contains("target_os = \"linux\""));
    assert!(!dest.join("android/java").exists());
    let manifest = fs::read_to_string(dest.join("android/AndroidManifest.xml")).unwrap();
    assert!(manifest.contains("android:name=\"dev.sylumo.SylumoActivity\""));
    assert!(manifest.contains("android:value=\"demo_app\""));
    let pack = fs::read_to_string(dest.join("android/build.sh")).unwrap();
    assert!(pack.contains("sylumo-android"));
    let pbx = fs::read_to_string(dest.join("ios/demo-app.xcodeproj/project.pbxproj")).unwrap();
    assert!(pbx.contains("-ldemo_app"));
    assert!(!pbx.contains("{{"));

    let again = run_new(&root, "demo-app", Some(&sylumo_root()));
    assert!(!again.status.success());
    let err = String::from_utf8_lossy(&again.stderr);
    assert!(err.contains("already exists"));

    let _ = fs::remove_dir_all(&root);
}

#[test]
fn rejects_bad_names() {
    let root = temp_dir("names");
    let err = run_new(&root, "1bad", None);
    assert!(!err.status.success());
    assert!(String::from_utf8_lossy(&err.stderr).contains("start with a letter"));
    let err = run_new(&root, "bad name", None);
    assert!(!err.status.success());
    assert!(String::from_utf8_lossy(&err.stderr).contains("letters, digits"));
    let err = run_new(&root, "linux", None);
    assert!(!err.status.success());
    assert!(String::from_utf8_lossy(&err.stderr).contains("platform folder"));
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn cli_help_and_unknown_command() {
    let help = Command::new(sylumo_bin()).arg("--help").output().unwrap();
    assert!(help.status.success());
    let stdout = String::from_utf8_lossy(&help.stdout);
    assert!(stdout.contains("sylumo new"));

    let unknown = Command::new(sylumo_bin()).arg("explode").output().unwrap();
    assert!(!unknown.status.success());
    let out = format!(
        "{}{}",
        String::from_utf8_lossy(&unknown.stdout),
        String::from_utf8_lossy(&unknown.stderr)
    );
    assert!(out.contains("unknown command"));
}

#[test]
fn generated_project_checks_on_host() {
    let root = temp_dir("check");
    let dest = root.join("check-app");
    let output = run_new(&root, "check-app", Some(&sylumo_root()));
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );

    let status = Command::new("cargo")
        .args(["check", "--bins", "--lib"])
        .current_dir(&dest)
        .env("CARGO_TARGET_DIR", dest.join("target"))
        .status()
        .unwrap();
    assert!(status.success(), "generated workspace failed cargo check");

    let _ = fs::remove_dir_all(&root);
}
