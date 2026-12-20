# mobile_hello on iOS

This directory packages the iOS example. Shared phone UI lives in [`../src/mobile.rs`](../src/mobile.rs). The iOS entry is `sylumo_main` from [`../src/lib.rs`](../src/lib.rs). A Linux host can type-check the iOS targets. Running the Simulator needs a Mac with Xcode.

## Status on this Linux workspace

- `cargo check -p sylumo-ios --target aarch64-apple-ios` and `aarch64-apple-ios-sim` succeed, as does the facade with `-p sylumo --no-default-features --features ios`.
- The Simulator was **not** launched here. Treat a live frame as a Mac follow-up, not as completed by `cargo check`.

## Mac / Simulator

1. Install the Rust targets:

```bash
rustup target add aarch64-apple-ios aarch64-apple-ios-sim
```

2. Optional FreeType static library. Without `SYLUMO_FREETYPE_IOS`, linking with `sys-fonts` fails. The 8\*8 bitmap font is used only when `sys-fonts` is off.

```bash
export SYLUMO_FREETYPE_IOS=/path/to/ios/lib   # directory that contains libfreetype.a
```

3. Build the static library for the Simulator:

```bash
cd sylumo/examples/demo
cargo build --lib --release --target aarch64-apple-ios-sim
```

4. Open `ios/mobile_hello.xcodeproj` in Xcode, select an iPhone Simulator, and run. The project links `libdemo.a` from `target/aarch64-apple-ios-sim/release` (or `CARGO_TARGET_DIR`).

5. Or use the helper script on a Mac:

```bash
bash sylumo/examples/demo/ios/build.sh
```

Deployment target is iOS 15. Signing is local and is not stored in git.

## What the example exercises

Safe area, AppBar, Drawer, BottomNav icons, pull-to-refresh, tap counter, text input with the software keyboard, list pan, and system appearance. `CADisplayLink` calls `Application::pump` on the main thread. A live Simulator frame is a Mac step. Store archive notes are in [`../../../docs/stores.md`](../../../docs/stores.md).
