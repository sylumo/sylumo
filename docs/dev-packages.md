# Development packages

sylumo has **zero crates.io dependencies**, but its backends link native libraries through FFI.
Linking needs the _development_ packages (the unversioned `lib*.so` symlinks and headers); running only needs the runtime libraries.

## What links what

| Cargo feature         | Library                                                                                                                                  | Needed for                                                                      |
| --------------------- | ---------------------------------------------------------------------------------------------------------------------------------------- | ------------------------------------------------------------------------------- |
| `x11` (default)       | `libX11`                                                                                                                                 | X11 window, input, present, clipboard, XIM (IME), Xdnd                          |
| `png`                 | `libpng` (≥ 1.6)                                                                                                                         | `gfx::decode_png`, `Image::png`; PNG _encoding_ needs nothing                   |
| `jpeg`                | `libjpeg` / `libjpeg-turbo` (`-ljpeg`; ABI 6.2 / 7 / 8, `jpeg_mem_src` required)                                                         | `gfx::decode_jpeg`, `Image::jpeg`                                               |
| `sys-fonts` (default) | desktop `libfreetype`; Android / iOS static `libfreetype` from `SYLUMO_FREETYPE_ANDROID` / `SYLUMO_FREETYPE_IOS`                         | Rasterizing the embedded IBM Plex fonts and system fonts                        |
| `harfbuzz`            | `libharfbuzz`                                                                                                                            | Complex-script shaping (`hb_shape`)                                             |
| `bidi`                | `libfribidi`                                                                                                                             | Visual ordering for RTL text                                                    |
| `wayland`             | -                                                                                                                                        | Hand-written wire protocol over a Unix socket; no library                       |
| `win32`               | `kernel32`, `user32`, `gdi32`, `comdlg32`, `imm32`, `advapi32`, `shell32` (folder picker, `DragQueryFileW`), `ole32` (OLE drag-and-drop) | Ships with Windows                                                              |
| `macos`               | `libobjc` and AppKit frameworks                                                                                                          | Ships with macOS (Xcode Command Line Tools)                                     |
| `a11y`                | -                                                                                                                                        | In-process bridge. JSON dump after a presented frame does not need this feature |
| `android`             | NDK (`android`, `log`) plus a static FreeType when `sys-fonts` is on                                                                     | NativeActivity surface, input, JNI                                              |
| `ios`                 | UIKit, CoreGraphics, QuartzCore plus a static FreeType when `sys-fonts` is on                                                            | UIKit window, `CADisplayLink`, present                                          |

A default Linux build (`cargo build`) therefore needs **libX11** and **libfreetype**. Windows and macOS need `-p sylumo --features win32` / `--features macos`. Mobile builds use `-p sylumo --no-default-features`. Full feature list: [`features.md`](features.md).

## Debian / Ubuntu

```sh
sudo apt-get update
sudo apt-get install -y build-essential pkg-config libx11-dev libfreetype-dev
# optional features
sudo apt-get install -y libharfbuzz-dev libfribidi-dev libpng-dev libjpeg-dev
# color emoji runtime font (no -dev package): fonts-noto-color-emoji
# headless GUI tests / examples in CI: xvfb, libx11, libfreetype
sudo apt-get install -y xvfb
```

On releases older than Debian 12 / Ubuntu 22.04 the FreeType package is named `libfreetype6-dev`.

## Fedora / RHEL

```sh
sudo dnf install -y gcc pkgconf-pkg-config libX11-devel freetype-devel
sudo dnf install -y harfbuzz-devel fribidi-devel libpng-devel libjpeg-turbo-devel   # optional
```

## Arch Linux

```sh
sudo pacman -S --needed base-devel libx11 freetype2
sudo pacman -S --needed harfbuzz fribidi libpng libjpeg-turbo   # optional
```

## openSUSE

```sh
sudo zypper install -y gcc pkg-config libX11-devel freetype2-devel
sudo zypper install -y harfbuzz-devel fribidi-devel libpng16-devel libjpeg8-devel   # optional
```

## Alpine

```sh
apk add build-base pkgconf libx11-dev freetype-dev
apk add harfbuzz-dev fribidi-dev libpng-dev libjpeg-turbo-dev   # optional
```

## macOS

```sh
xcode-select --install
```

No further packages are required for the `macos` backend. Enable `-p sylumo --features macos`. iOS Simulator builds additionally need the Apple SDK and, for `sys-fonts`, a static FreeType via `SYLUMO_FREETYPE_IOS`.

## Windows

Install the MSVC build tools (Visual Studio Build Tools, "Desktop development with C++") or the GNU toolchain; the Win32 libraries ship with the OS. Enable `-p sylumo --features win32`.

## Verifying

```sh
cargo build --workspace           # x11 + sys-fonts on Linux
cargo test --workspace --all-targets   # headless: NullPlatform, no display needed
cargo build -p sylumo --features "harfbuzz bidi"
cargo test -p sylumo --features "png jpeg"   # needs libpng-dev + libjpeg-dev
```

The test suite uses `NullPlatform` / `Application::render_once`, so it needs the **link-time** libraries above but **no running X server**.
Opening a real window (`cd examples/demo && cargo run --bin desktop_app`) needs a display; in CI use `xvfb-run`.

## Troubleshooting

- `unable to find library -lX11` / `-lfreetype` - the `-dev` package is missing (only the runtime `libX11.so.6` is installed).
- `cannot open display` - no X server; set `DISPLAY` or use `xvfb-run`.
- `unable to find library -ljpeg` - `libjpeg-dev` (or `libjpeg-turbo-dev`) is missing; build without `--features jpeg`.
- Emoji show as boxes / monochrome - no color emoji font (`NotoColorEmoji.ttf`, Apple Color Emoji, Segoe UI Emoji) is installed.
- Fonts render with the bitmap fallback - the crate was built without the `sys-fonts` feature.
- Android / iOS `unable to find library -lfreetype` - `sys-fonts` needs a static FreeType. Set `SYLUMO_FREETYPE_ANDROID` or `SYLUMO_FREETYPE_IOS` to the directory that contains `libfreetype.a`.
