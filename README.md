# Sylumo

Create cross-platform apps in Rust.

Build applications for Linux, Windows, macOS, Android, and iOS from a single Rust API.

> [!WARNING]
> Sylumo is currently an alpha project in testing.

Sylumo is a lightweight framework with a minimal dependency set.

Current platform libraries:

| Platform | Libraries                                 |
| -------- | ----------------------------------------- |
| Linux    | `libX11`, FreeType                        |
| Windows  | Win32 APIs                                |
| macOS    | AppKit                                    |
| Android  | NDK, FreeType                             |
| iOS      | UIKit, CoreGraphics, QuartzCore, FreeType |

Optional features can also link `libpng`, `libjpeg`, HarfBuzz, and FriBidi.
See [`docs/dev-packages.md`](docs/dev-packages.md).

## New project

```bash
sylumo new my_app --path .
cd my_app
cargo run
```

`sylumo --help` prints the tool usage. The skeleton keeps the UI in `src/`, project dependencies in the root `Cargo.toml`, and packaging in `linux/`, `windows/`, `macos/`, `android/`, and `ios/`. See [`docs/new-project.md`](docs/new-project.md).

Examples: [`docs/examples.md`](docs/examples.md).

## Library

```toml
[dependencies]
sylumo = "0.1.0-alpha"
```

```rust
use sylumo::prelude::*;
```

On Windows and macOS enable the matching backend feature (`win32` / `macos`). Default features select X11, which is a no-op on those targets. See [`docs/features.md`](docs/features.md).

## Docs

| Document                                           | Contents                                           |
| -------------------------------------------------- | -------------------------------------------------- |
| [`docs/book.md`](docs/book.md)                     | Architecture, shell pattern, a11y, mobile          |
| [`docs/components.md`](docs/components.md)         | Widget constructors, builders, callbacks, keyboard |
| [`docs/examples.md`](docs/examples.md)             | Example applications                               |
| [`docs/new-project.md`](docs/new-project.md)       | `sylumo new` application skeleton                  |
| [`docs/development.md`](docs/development.md)       | Build and install the `sylumo` binary              |
| [`docs/architecture.md`](docs/architecture.md)     | Workspace modules, frame loop, unsafe boundaries   |
| [`docs/design.md`](docs/design.md)                 | Theme, density, contrast                           |
| [`docs/typography.md`](docs/typography.md)         | Fonts, BiDi, shaping                               |
| [`docs/features.md`](docs/features.md)             | Cargo features and dependency policy               |
| [`docs/dev-packages.md`](docs/dev-packages.md)     | Native `-dev` packages                             |
| [`docs/adding-widget.md`](docs/adding-widget.md)   | Custom widget skeleton                             |
| [`docs/adding-backend.md`](docs/adding-backend.md) | Platform backend skeleton                          |
| [`docs/stores.md`](docs/stores.md)                 | Android / iOS store packaging                      |

## License

MIT. See [`LICENSE`](LICENSE).
