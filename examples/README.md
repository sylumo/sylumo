# Examples

| Folder                         | Role                                                    |
| ------------------------------ | ------------------------------------------------------- |
| [`hello_world/`](hello_world/) | Simple application: shared `src/` and root `Cargo.toml` |
| [`demo/`](demo/)               | Widget gallery and the phone shell                      |

## hello_world

```bash
cd hello_world
cargo run
```

Android: `bash hello_world/android/build.sh`

iOS on Linux: `cargo check --manifest-path hello_world/Cargo.toml --lib --target aarch64-apple-ios-sim`

## demo

```bash
cd demo
cargo run --bin hello
```

Android: `bash demo/android/build.sh`

Full demo bin list: [`../docs/examples.md`](../docs/examples.md).
