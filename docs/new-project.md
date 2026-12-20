# Create a project

The `sylumo` binary writes an application skeleton for Linux, Windows, macOS, Android, and iOS.

## Generate a project

```bash
sylumo new my_app --path .
```

`sylumo --help` prints the tool usage. Download and install steps are in the [README](../README.md#install). Building the binary from a checkout is in [`development.md`](development.md).

Until the crate is published, `--path` must point at a local Sylumo checkout: the workspace root or `crates/sylumo`. Without `--path`, the skeleton depends on `sylumo = "0.1.0-alpha.1"` and will not build yet.

## Layout

```text
my_app/
  Cargo.toml    package my_app, desktop bin, and target-specific sylumo features
  src/
    lib.rs      desktop_root(), mobile_root(), and sylumo::app!
    main.rs     desktop cargo run
    state.rs    AppState and Route
    shell.rs    desktop and mobile chrome
    screens/    home and settings
  linux/        Linux packaging
  windows/      Windows packaging
  macos/        macOS packaging
  android/      APK script and manifest
  ios/          Xcode project and Info.plist
```

The root crate uses the project name with `-` turned into `_`. `src/lib.rs` is the shared entry for every platform: `sylumo::app!` provides `run`, Android `ANativeActivity_onCreate`, and iOS `sylumo_main`. Desktop `src/main.rs` calls `run`. The root `Cargo.toml` enables the matching `sylumo` backend for the current `target_os`. Mobile builds compile `--lib` from that same package. Platform folders keep packaging files. The Android Java bridge lives in `crates/sylumo-android/java` and is compiled by `android/build.sh`. An app update picks up a newer bridge from the framework crate.

A new screen is a module in `src/screens/`. Domain logic without widgets can move into a later crate.

## Run

```bash
cd my_app
cargo run
```

Android, with `ANDROID_HOME` set:

```bash
bash my_app/android/build.sh
```

iOS on Linux is a type check only:

```bash
cargo check --manifest-path my_app/Cargo.toml --lib --target aarch64-apple-ios-sim
```

A live Simulator needs macOS and Xcode. See `my_app/ios/README.md`.

## Quick start

```rust
use sylumo::prelude::*;

fn desktop_root() -> impl Widget {
    Center::new(Label::new("Hello / Привет / 你好"))
}

fn mobile_root() -> impl Widget {
    SafeArea::new(KeyboardAvoiding::new(Center::new(
        Label::new("Hello / Привет / 你好"),
    )))
}

sylumo::app!(desktop_root, mobile_root);
```

A phone surface uses `WindowOptions::mobile`, `Theme::util_dark_touch()`, `SafeArea`, and `KeyboardAvoiding`. Simple app: [`../examples/hello_world`](../examples/hello_world/). Gallery and phone shell: [`../examples/demo`](../examples/demo/).
