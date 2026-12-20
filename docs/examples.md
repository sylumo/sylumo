# sylumo examples

Widget API (without reading sources): [`components.md`](components.md).

Two applications live under `examples/`:

| Folder                                                | Role                                                             |
| ----------------------------------------------------- | ---------------------------------------------------------------- |
| [`../examples/hello_world`](../examples/hello_world/) | Simple app. Shared `src/lib.rs` entry for every platform         |
| [`../examples/demo`](../examples/demo/)               | Widget gallery. UI, launchers, and `[[bin]]` in the root package |

## hello_world

```bash
cd examples/hello_world
cargo run
```

The same `cargo run` command works on Windows and macOS. The root `Cargo.toml` selects the backend for the current OS.

Android: `bash examples/hello_world/android/build.sh`

iOS on Linux:

```bash
cargo check --manifest-path examples/hello_world/Cargo.toml --lib --target aarch64-apple-ios-sim
```

## demo

Bins run from `examples/demo` (Linux default: `x11` + `sys-fonts`). UI: `examples/demo/src/<name>.rs`. Launchers: `examples/demo/src/launch/<name>.rs`. Close the window, then start the next example.

```bash
cd examples/demo

# Intro
cargo run --bin hello
cargo run --bin counter
cargo run --bin form
cargo run --bin scroll
cargo run --bin dialog
cargo run --bin list_menu
cargo run --bin gallery
cargo run --bin anim
cargo run --bin immediate
cargo run --bin util_gallery
cargo run --bin i18n_kitchen_sink
cargo run --bin settings
cargo run --bin table_demo
cargo run --bin desktop_app

# Component groups
cargo run --bin ex_basics
cargo run --bin ex_controls
cargo run --bin ex_feedback
cargo run --bin ex_layout
cargo run --bin ex_text
cargo run --bin ex_chrome

# Larger widgets
cargo run --bin ex_tree
cargo run --bin ex_data_table
cargo run --bin ex_split
cargo run --bin ex_tabs
cargo run --bin ex_menubar
cargo run --bin ex_command_palette
cargo run --bin ex_pickers
cargo run --bin ex_textarea
cargo run --bin ex_window_chrome
cargo run --bin ex_router
cargo run --bin ex_image
cargo run --bin ex_toast
```

All of them in order:

```bash
cd examples/demo
for e in hello counter form scroll dialog list_menu gallery anim immediate util_gallery i18n_kitchen_sink settings table_demo desktop_app ex_basics ex_controls ex_feedback ex_layout ex_text ex_chrome ex_tree ex_data_table ex_split ex_tabs ex_menubar ex_command_palette ex_pickers ex_textarea ex_window_chrome ex_router ex_image ex_toast
do
  cargo run --bin "$e" || break
done
```

Windows and macOS run the same bins from `examples/demo`. The root `Cargo.toml` lists every `[[bin]]` once.

## Map

| Example              | Widgets                                                                                                                         |
| -------------------- | ------------------------------------------------------------------------------------------------------------------------------- |
| `hello`              | Label, Column, Center                                                                                                           |
| `counter`            | custom Widget                                                                                                                   |
| `form`               | TextInput, Checkbox, Button                                                                                                     |
| `scroll`             | ScrollView                                                                                                                      |
| `dialog`             | Dialog                                                                                                                          |
| `list_menu`          | List, ContextMenu, MenuItem                                                                                                     |
| `gallery`            | Button, Toggle, Checkbox, Slider, Progress, List                                                                                |
| `anim`               | Spring, Tween                                                                                                                   |
| `immediate`          | Immediate                                                                                                                       |
| `util_gallery`       | util theme kitchen sink                                                                                                         |
| `i18n_kitchen_sink`  | Unicode / RTL                                                                                                                   |
| `settings`           | Sidebar, NavList, FormField, Select, NumberInput                                                                                |
| `table_demo`         | Table                                                                                                                           |
| `desktop_app`        | MenuBar, Router, Dialog, Form, StatusBar, NotificationCenter                                                                    |
| `ex_basics`          | Label, Heading, Text, Icon, Avatar, Badge, Tag, Chip, Link, Spacer, Separator                                                   |
| `ex_controls`        | Button, IconButton, Checkbox, Toggle, RadioGroup, Slider, RangeSlider, NumberInput, Select, SearchField, TextInput, ProgressBar |
| `ex_feedback`        | Banner, Callout, InlineAlert, Skeleton, Spinner, EmptyState, Tooltip, Stat                                                      |
| `ex_layout`          | Row, Column, Grid, Stack, Card, Panel, Section, Accordion, ListTile, Expand, SizedBox, ColoredBox                               |
| `ex_text`            | CodeBlock, InlineCode, Kbd, EditableLabel, DescriptionList                                                                      |
| `ex_chrome`          | AppBar, Toolbar, StatusBar, Sidebar, NavList, Breadcrumbs, Stepper, Pagination                                                  |
| `ex_tree`            | TreeView, TreeNode                                                                                                              |
| `ex_data_table`      | DataTable                                                                                                                       |
| `ex_split`           | SplitPane                                                                                                                       |
| `ex_tabs`            | Tabs                                                                                                                            |
| `ex_menubar`         | MenuBar, MenuBarItem                                                                                                            |
| `ex_command_palette` | CommandPalette                                                                                                                  |
| `ex_pickers`         | DatePicker, TimePicker, ColorPicker, ColorSwatch, FilePicker, DropZone                                                          |
| `ex_textarea`        | TextArea                                                                                                                        |
| `ex_window_chrome`   | WindowChrome                                                                                                                    |
| `ex_router`          | Router                                                                                                                          |
| `ex_image`           | Image                                                                                                                           |
| `ex_toast`           | Toast, ToastQueue, Notification, NotificationCenter                                                                             |

## Mobile

`examples/demo/android` and `examples/demo/ios` start `demo::mobile_root()`: `SafeArea` + `KeyboardAvoiding` + a shell with `AppBar`, `Drawer`, `Router` (Home / About), and `BottomNav` with icons. Home has a Unicode label, Increment, `TextInput`, and an `Expand(RefreshView(ScrollView))`.

`examples/hello_world` uses a smaller phone root: `SafeArea` + `KeyboardAvoiding` + `Label`.

Android emulator (`x86_64`), from the workspace root:

```bash
rustup target add x86_64-linux-android
bash examples/demo/android/build.sh
adb install -r examples/demo/android/build/apk/demo-debug.apk
```

The packaging script supports `ABI=x86_64`, `ABI=arm64-v8a`, `ABI=armeabi-v7a`, and `ABI=all`. `minSdk` is 26. Shared Android Java lives in `crates/sylumo-android/java`; the app keeps `android/AndroidManifest.xml` and `android/build.sh`. Store packaging is in [`stores.md`](stores.md).

`sys-fonts` on Android links static `libfreetype`. Set `SYLUMO_FREETYPE_ANDROID` to the directory that contains `libfreetype.a`. The script also picks up `/tmp/sylumo-freetype/android-<abi>/lib` when that file exists. Linking with `sys-fonts` fails if the static library is missing. The 8\*8 bitmap font is used only when `sys-fonts` is off.

iOS: type-check on Linux with

```bash
rustup target add aarch64-apple-ios aarch64-apple-ios-sim
cargo check --manifest-path examples/demo/Cargo.toml --lib --target aarch64-apple-ios-sim
```

`sys-fonts` on iOS likewise needs `SYLUMO_FREETYPE_IOS`. Running the Simulator needs macOS and Xcode. See `examples/demo/ios/README.md`. Linux `cargo check` is not a Simulator launch.

## Other backends

```bash
cd examples/demo
cargo run --bin hello --features wayland
cargo run --bin hello
```

Windows and macOS use the same commands from `examples/demo`.
