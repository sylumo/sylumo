# Cargo features

Default features are `x11` + `sys-fonts`. They do not depend on `target_os`.

| Feature             | Default       | Notes                                                                                               |
| ------------------- | ------------- | --------------------------------------------------------------------------------------------------- |
| `x11`               | yes           | Linux Xlib                                                                                          |
| `sys-fonts`         | yes           | FreeType + embedded IBM Plex (OFL). OS fonts may still be used as CJK and emoji fallbacks           |
| `wayland`           | no            | Linux Wayland client                                                                                |
| `win32`             | no            | Windows backend. Enable it explicitly                                                               |
| `macos`             | no            | AppKit backend. Enable it explicitly                                                                |
| `android` / `ios`   | no            | Mobile backends. Build with `--no-default-features --features android,sys-fonts` or `ios,sys-fonts` |
| `harfbuzz` / `bidi` | no (optional) | Complex scripts / FriBidi. Need `-dev` libraries, see [`typography.md`](typography.md)              |
| `a11y`              | no            | In-process a11y bridges. JSON dump after a presented frame runs without this feature                |
| `debug-layout`      | no            | Outline every widget's bounds after paint                                                           |
| `png`               | no            | PNG decode via libpng FFI                                                                           |
| `jpeg`              | no            | JPEG decode via libjpeg FFI                                                                         |

On Windows and macOS enable the matching backend feature (`win32` / `macos`). Default features select X11, which is a no-op on those targets.

Generated applications and the examples enable the matching backend from the root `Cargo.toml` with `target.'cfg(target_os = "...")'`. Mobile builds of those packages compile `--lib` so desktop bins stay off the phone target.

Mobile builds of the facade crate must pass `--no-default-features` so X11 stays off.

Native `-dev` packages: [`dev-packages.md`](dev-packages.md).

## Dependency policy

crates.io dependencies stay **empty**. Workspace members use `path` dependencies. System libs are reached through FFI only.
