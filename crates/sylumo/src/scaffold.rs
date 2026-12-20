//! Create a Sylumo application skeleton for every supported platform.

use std::env;
use std::fs;
use std::path::{Path, PathBuf};

const HELP: &str = "\
Create a Sylumo application skeleton.

Usage:
  sylumo new <name> [--path <sylumo-dir>]
  sylumo --help

The generated project keeps the UI in src/ and packaging in linux/, windows/, macos/, android/, and ios/.
Until sylumo is published, pass --path to a local Sylumo checkout.
";

struct FileSpec {
    path: &'static str,
    body: &'static str,
    executable: bool,
}

const FILES: &[FileSpec] = &[
    FileSpec {
        path: "Cargo.toml",
        body: include_str!("../templates/Cargo.toml.in"),
        executable: false,
    },
    FileSpec {
        path: "README.md",
        body: include_str!("../templates/README.md"),
        executable: false,
    },
    FileSpec {
        path: ".gitignore",
        body: include_str!("../templates/gitignore"),
        executable: false,
    },
    FileSpec {
        path: "src/lib.rs",
        body: include_str!("../templates/src/lib.rs"),
        executable: false,
    },
    FileSpec {
        path: "src/main.rs",
        body: include_str!("../templates/src/main.rs"),
        executable: false,
    },
    FileSpec {
        path: "src/state.rs",
        body: include_str!("../templates/src/state.rs"),
        executable: false,
    },
    FileSpec {
        path: "src/shell.rs",
        body: include_str!("../templates/src/shell.rs"),
        executable: false,
    },
    FileSpec {
        path: "src/screens/mod.rs",
        body: include_str!("../templates/src/screens/mod.rs"),
        executable: false,
    },
    FileSpec {
        path: "src/screens/home.rs",
        body: include_str!("../templates/src/screens/home.rs"),
        executable: false,
    },
    FileSpec {
        path: "src/screens/settings.rs",
        body: include_str!("../templates/src/screens/settings.rs"),
        executable: false,
    },
    FileSpec {
        path: "linux/README.md",
        body: include_str!("../templates/linux/README.md"),
        executable: false,
    },
    FileSpec {
        path: "windows/README.md",
        body: include_str!("../templates/windows/README.md"),
        executable: false,
    },
    FileSpec {
        path: "macos/README.md",
        body: include_str!("../templates/macos/README.md"),
        executable: false,
    },
    FileSpec {
        path: "android/AndroidManifest.xml",
        body: include_str!("../templates/android/AndroidManifest.xml"),
        executable: false,
    },
    FileSpec {
        path: "android/build.sh",
        body: include_str!("../templates/android/build.sh"),
        executable: true,
    },
    FileSpec {
        path: "ios/build.sh",
        body: include_str!("../templates/ios/build.sh"),
        executable: true,
    },
    FileSpec {
        path: "ios/main.m",
        body: include_str!("../templates/ios/main.m"),
        executable: false,
    },
    FileSpec {
        path: "ios/Info.plist",
        body: include_str!("../templates/ios/Info.plist"),
        executable: false,
    },
    FileSpec {
        path: "ios/README.md",
        body: include_str!("../templates/ios/README.md"),
        executable: false,
    },
    FileSpec {
        path: "ios/{{name}}.xcodeproj/project.pbxproj",
        body: include_str!("../templates/ios/app.xcodeproj/project.pbxproj"),
        executable: false,
    },
];

/// CLI entry. `args` excludes the program name.
pub fn run(args: &[String]) -> Result<(), String> {
    if args.is_empty() || args.iter().any(|a| a == "--help" || a == "-h") {
        print!("{HELP}");
        if args.is_empty() {
            return Err("missing command".into());
        }
        return Ok(());
    }
    if args[0] != "new" {
        print!("{HELP}");
        return Err(format!("unknown command `{}`", args[0]));
    }
    let (name, sylumo_path) = parse_new(&args[1..])?;
    let dest = env::current_dir()
        .map_err(|e| format!("cannot read current directory: {e}"))?
        .join(&name);
    create_project(&dest, &name, sylumo_path.as_deref())?;
    print_next_steps(&name, sylumo_path.is_some());
    Ok(())
}

fn parse_new(args: &[String]) -> Result<(String, Option<PathBuf>), String> {
    let mut name = None;
    let mut sylumo_path = None;
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--path" => {
                let Some(value) = args.get(i + 1) else {
                    return Err("--path needs a directory".into());
                };
                sylumo_path = Some(PathBuf::from(value));
                i += 2;
            }
            flag if flag.starts_with('-') => {
                return Err(format!("unknown flag `{flag}`"));
            }
            value => {
                if name.is_some() {
                    return Err("sylumo new takes one project name".into());
                }
                name = Some(value.to_string());
                i += 1;
            }
        }
    }
    let Some(name) = name else {
        return Err("sylumo new needs a project name".into());
    };
    validate_name(&name)?;
    let sylumo_path = match sylumo_path {
        Some(path) => Some(resolve_sylumo_crate(&path)?),
        None => None,
    };
    Ok((name, sylumo_path))
}

fn resolve_sylumo_crate(path: &Path) -> Result<PathBuf, String> {
    let nested = path.join("crates/sylumo");
    if is_sylumo_package(&nested) {
        return Ok(nested);
    }
    if is_sylumo_package(path) {
        return Ok(path.to_path_buf());
    }
    Err(format!(
        "--path {} is not a Sylumo checkout",
        path.display()
    ))
}

fn is_sylumo_package(path: &Path) -> bool {
    let Ok(text) = fs::read_to_string(path.join("Cargo.toml")) else {
        return false;
    };
    text.contains("name = \"sylumo\"") && text.contains("[package]")
}

fn validate_name(name: &str) -> Result<(), String> {
    let mut chars = name.chars();
    let Some(first) = chars.next() else {
        return Err("project name is empty".into());
    };
    if !first.is_ascii_alphabetic() {
        return Err("project name must start with a letter".into());
    }
    if !chars.all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_') {
        return Err("project name may contain only letters, digits, `-`, and `_`".into());
    }
    let crate_name = name.replace('-', "_");
    if matches!(
        crate_name.as_str(),
        "linux" | "windows" | "macos" | "android" | "ios"
    ) {
        return Err("project name collides with a platform folder".into());
    }
    Ok(())
}

/// Writes the skeleton into `dest`. `dest` must not already exist.
pub fn create_project(dest: &Path, name: &str, sylumo_path: Option<&Path>) -> Result<(), String> {
    validate_name(name)?;
    if dest.exists() {
        return Err(format!("{} already exists", dest.display()));
    }
    let resolved = match sylumo_path {
        Some(path) => Some(resolve_sylumo_crate(path)?),
        None => None,
    };
    let vars = Vars::new(name, resolved.as_deref())?;
    fs::create_dir_all(dest).map_err(|e| format!("cannot create {}: {e}", dest.display()))?;
    for file in FILES {
        let rel = subst(file.path, &vars);
        let path = dest.join(&rel);
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)
                .map_err(|e| format!("cannot create {}: {e}", parent.display()))?;
        }
        fs::write(&path, subst(file.body, &vars))
            .map_err(|e| format!("cannot write {}: {e}", path.display()))?;
        if file.executable {
            set_executable(&path)?;
        }
    }
    Ok(())
}

struct Vars {
    name: String,
    crate_name: String,
    lib_name: String,
    sylumo_dep: String,
    android_package: String,
}

impl Vars {
    fn new(name: &str, sylumo_path: Option<&Path>) -> Result<Self, String> {
        let crate_name = name.replace('-', "_");
        let sylumo_dep = match sylumo_path {
            Some(path) => {
                let abs =
                    fs::canonicalize(path).map_err(|e| format!("cannot resolve --path: {e}"))?;
                format!("path = \"{}\"", escape_toml(&abs))
            }
            None => format!("version = \"{}\"", env!("CARGO_PKG_VERSION")),
        };
        Ok(Self {
            name: name.to_string(),
            lib_name: crate_name.clone(),
            android_package: format!("dev.sylumo.{crate_name}"),
            crate_name,
            sylumo_dep,
        })
    }
}

fn subst(input: &str, vars: &Vars) -> String {
    input
        .replace("{{name}}", &vars.name)
        .replace("{{crate_name}}", &vars.crate_name)
        .replace("{{lib_name}}", &vars.lib_name)
        .replace("{{sylumo_dep}}", &vars.sylumo_dep)
        .replace("{{android_package}}", &vars.android_package)
}

fn escape_toml(path: &Path) -> String {
    path.to_string_lossy()
        .replace('\\', "\\\\")
        .replace('"', "\\\"")
}

fn set_executable(path: &Path) -> Result<(), String> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mut perms = fs::metadata(path)
            .map_err(|e| format!("cannot stat {}: {e}", path.display()))?
            .permissions();
        perms.set_mode(0o755);
        fs::set_permissions(path, perms)
            .map_err(|e| format!("cannot chmod {}: {e}", path.display()))?;
    }
    let _ = path;
    Ok(())
}

fn print_next_steps(name: &str, has_path: bool) {
    println!("Created {name}/");
    if !has_path {
        println!("sylumo is not published yet. Recreate with --path <sylumo-dir> before building.");
    }
    println!("Desktop:");
    println!("  cd {name} && cargo run");
    println!("Android:");
    println!("  bash {name}/android/build.sh");
    println!("iOS on Linux:");
    println!(
        "  cargo check --manifest-path {name}/Cargo.toml --lib --target aarch64-apple-ios-sim"
    );
}
