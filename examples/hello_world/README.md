# hello_world

Simple Sylumo application for Linux, Windows, macOS, Android, and iOS.

Shared UI and the platform entry live in [`src/lib.rs`](src/lib.rs). Desktop `cargo run` starts [`src/main.rs`](src/main.rs), which calls that library. Project dependencies live in [`Cargo.toml`](Cargo.toml). Platform folders hold packaging and OS settings.

```text
hello_world/
  src/lib.rs       UI and sylumo::app! for every platform
  src/main.rs      desktop cargo run
  linux/           Linux packaging
  windows/         Windows packaging
  macos/           macOS packaging
  android/         NativeActivity APK packaging
  ios/             Xcode project
```

## Desktop

```bash
cargo run
```

Wayland: `cargo run --features wayland`

## Android

```bash
export ANDROID_HOME=/path/to/android-sdk
bash android/build.sh
adb install -r android/build/apk/hello_world-debug.apk
```

`android/build.sh` compiles the shared Java bridge from `sylumo-android`. `sys-fonts` needs a static FreeType. Set `SYLUMO_FREETYPE_ANDROID` to the directory that contains `libfreetype.a`.

## iOS

Linux can type-check:

```bash
cargo check --lib --target aarch64-apple-ios-sim
```

Running the Simulator needs macOS and Xcode. See [`ios/README.md`](ios/README.md).
