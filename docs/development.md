# Development

Build the `sylumo` tool from this checkout. The binary creates application skeletons with `sylumo new`. Download and install from GitHub Releases is in the [README](../README.md#install). Sylumo requires Rust 1.100.

## Install from source

From the Sylumo workspace:

```bash
cargo install --path crates/sylumo --no-default-features
```

`--no-default-features` is enough for the scaffolder. The installed command is `sylumo`.

```bash
sylumo --help
sylumo new my_app --path .
```

## Release build

```bash
cargo build --release -p sylumo --bin sylumo --no-default-features
```

The binary is `target/release/sylumo` (`sylumo.exe` on Windows).

GitHub Actions builds the `sylumo` binary on Linux, Windows, and macOS: [`.github/workflows/sylumo.yml`](../.github/workflows/sylumo.yml). A push to `main` makes a debug build. A tag makes a release build. Artifacts and GitHub Release files are archives: `sylumo-linux.tar.gz`, `sylumo-windows.zip`, and `sylumo-macos.tar.gz`. Each archive contains the binary.

Until the facade crate is published on crates.io, a local app can depend on this checkout:

```toml
[dependencies]
sylumo = { path = "../sylumo/crates/sylumo" }
```

Library and backend builds still need the native packages in [`dev-packages.md`](dev-packages.md).
