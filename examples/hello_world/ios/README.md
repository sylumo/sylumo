# hello_world on iOS

A Linux host can type-check this package. Running the Simulator needs a Mac with Xcode.

```bash
rustup target add aarch64-apple-ios aarch64-apple-ios-sim
cargo check --lib --target aarch64-apple-ios-sim
```

`sys-fonts` needs `SYLUMO_FREETYPE_IOS` pointing at a directory that contains `libfreetype.a`. Without that library, linking with `sys-fonts` fails.

On a Mac:

```bash
bash ios/build.sh
```

Or open `ios/hello_world.xcodeproj` after:

```bash
cargo build --lib --release --target aarch64-apple-ios-sim
```

The Simulator was not launched from a Linux host. `cargo check` is not a live frame.
