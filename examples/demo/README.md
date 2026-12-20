# demo

Widget gallery and phone shell for Linux, Windows, macOS, Android, and iOS.

Shared UI and the phone entry live in [`src/`](src/). Desktop launchers stay in `src/launch/`. Project dependencies and `[[bin]]` entries live in [`Cargo.toml`](Cargo.toml). Platform folders hold packaging and OS settings.

| Folder                 | Role                             | How to run                            |
| ---------------------- | -------------------------------- | ------------------------------------- |
| [`src/`](src/)         | Gallery UI and launchers         | `cargo run --bin hello`               |
| [`linux/`](linux/)     | Linux packaging                  | packaging only                        |
| [`windows/`](windows/) | Windows packaging                | packaging only                        |
| [`macos/`](macos/)     | macOS packaging                  | packaging only                        |
| [`android/`](android/) | Manifest and pack wrapper        | `bash android/build.sh`               |
| [`ios/`](ios/)         | UIKit / Xcode                    | see [`ios/README.md`](ios/README.md)  |

Desktop sources: `src/<name>.rs`. Launchers: `src/launch/<name>.rs`. Phone root: `demo::mobile_root()`, started by `sylumo::app!` in `src/lib.rs`.

From the Sylumo workspace, Linux:

```bash
cargo run --manifest-path examples/demo/Cargo.toml --bin hello
```

Wayland:

```bash
cargo run --manifest-path examples/demo/Cargo.toml --bin hello --features wayland
```

Full bin list: [`../../docs/examples.md`](../../docs/examples.md).
