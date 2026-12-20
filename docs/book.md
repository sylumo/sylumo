# The Sylumo Book

Sylumo (`sylumo`) is a utilitarian, retained-mode GUI toolkit for Rust.
This book is the contract for the public API: if the code and the book disagree, that is a bug in one of them.

## Chapters

1. [Architecture](#1-architecture) - frame loop, widget tree, core services
2. [Platform](#2-platform) - backends, features, system packages
3. [Widgets](#3-widgets) - building blocks, the shell pattern, data widgets
4. [Accessibility](#4-accessibility) - semantics, the tree walk, bridges
5. [FAQ](#5-faq)

Related reference documents:

| Topic                             | Document                                 |
| --------------------------------- | ---------------------------------------- |
| Module overview and frame diagram | [`architecture.md`](architecture.md)     |
| Design tokens, density, contrast  | [`design.md`](design.md)                 |
| Fonts, shaping, BiDi              | [`typography.md`](typography.md)         |
| Component API reference           | [`components.md`](components.md)         |
| Writing a widget                  | [`adding-widget.md`](adding-widget.md)   |
| Writing a platform backend        | [`adding-backend.md`](adding-backend.md) |
| Examples                          | [`examples.md`](examples.md)             |
| System `-dev` packages            | [`dev-packages.md`](dev-packages.md)     |

---

## 1. Architecture

Each frame is deterministic: **layout (when needed) -> events -> layout -> paint -> present**.

```text
 Platform ──events──► Application ──► root Widget
    ▲                     │  focus / capture / hover / traps
    │ present             ▼
 Framebuffer ◄─rasterize─ Painter (display list)
```

- **`Widget`** (`widget::Widget`) is the only abstraction the runtime knows: `layout`, `paint`, `event`, `bounds`, plus optional `semantics`, `child_widgets`, and `flex_factor`.
- **`Application::run`** owns the window on desktop, converts platform input into `Event`s, drives `Event::Tick { dt }` once per loop turn unless the app is backgrounded, and runs layout and paint only when something requested a redraw. **`Application::pump`** is one frame. Mobile hosts call `start` + `pump`, or `run` on a worker thread (Android example).
- Before events, a dirty slot is laid out so the first tap sees valid bounds. `Background` / `Inactive` skip Tick, paint, and present.
- **`Event::Back`**: hide the software keyboard if it is shown; otherwise let the tree handle it (`Dialog`, `OverlayHost`, `Router`); if nothing handles it, quit.
- **`EventCx`** is the per-event context: pointer position, focus, capture, hover, cursor hint, clipboard (`clipboard_set` / `clipboard_get`), `dt`, `scale`, `safe_insets`, `ime_insets`, `from_touch`, and focus-trap requests.
- **Core services** (re-exported at the crate root):
  - `focus::FocusManager` - Tab order, modal focus traps, restore-on-close.
  - `hit_test` - point -> widget helpers.
  - `overlay::OverlayHost` - popups / menus / toasts layered above the root. Unhandled `Back` pops the top overlay.
  - `gesture` - tap / long-press / pan with a 10 px slop.
  - `locale::Locale` - language tag, RTL hint, locale-neutral formatting.
- **Headless**: `Application::render_once` / `render_once_scaled` lay out and paint one frame into a `Framebuffer`; `Application::dispatch_event` and `dispatch_event_outcome` feed synthetic events to a widget tree. `NullPlatform::push_touch_*` synthesizes the same `Pointer*` events as the phone backends.

The implementation lives in workspace crates. Applications still write `use sylumo::prelude::*`.

### Focus model

Widgets that can take focus call `cx.register_focusable(self.id)` from their `event` handler.
The application collects those ids on `Tab` / `Shift+Tab` and asks `FocusManager::tab_next`.
A modal widget (`Dialog`) calls `cx.push_trap(id)` when it opens and `cx.pop_trap(id)` when it closes; the manager remembers the previously focused widget and restores it on pop.

### Frame clock

`Event::Tick { dt }` carries seconds since the previous turn (clamped to 250 ms).
Animated widgets must integrate with `dt`, never wall-clock reads, and must honor `Theme::reduce_motion`.

---

## 2. Platform

All backends implement `sys::platform::Platform`: window lifecycle, event polling, `present`, size/scale, cursor, clipboard, IME position, optional file dialogs, and phone defaults (`safe_insets`, software keyboard, `open_url`, a11y dump path).

| Cargo feature         | Backend / capability                             | System dependency                |
| --------------------- | ------------------------------------------------ | -------------------------------- |
| `x11` (default)       | Xlib window + `XPutImage` present                | `libX11`                         |
| `wayland`             | Hand-rolled Wayland wire protocol                | none at link time                |
| `win32`               | Win32 + GDI present. Enable explicitly           | system DLLs                      |
| `macos`               | AppKit through `objc_msgSend`. Enable explicitly | system frameworks                |
| `android`             | NativeActivity + JNI. `--no-default-features`    | NDK                              |
| `ios`                 | UIKit + `CADisplayLink`. `--no-default-features` | Apple SDK                        |
| `sys-fonts` (default) | FreeType rasterizer for embedded IBM Plex        | `libfreetype` (static on mobile) |
| `harfbuzz`            | Real `hb_shape` shaping                          | `libharfbuzz`                    |
| `bidi`                | FriBidi visual ordering                          | `libfribidi`                     |
| `a11y`                | In-process accessibility bridge                  | none                             |
| `debug-layout`        | Draw layout bounds                               | none                             |

Default features do not follow `target_os`. A Windows or macOS app must enable `win32` / `macos`. A phone build must disable defaults and enable `android` or `ios`.

crates.io dependencies stay empty; workspace members use `path`. Native libraries are FFI.
See [`dev-packages.md`](dev-packages.md) for the exact `-dev` packages per distribution.

`NullPlatform` (`Application::null()`) is a fully headless backend for tests and CI.

A phone window uses one fullscreen surface. `Application::start_with` with more than one root returns a platform error on Android / iOS. Scale is `density / 160` on Android and `UIScreen.scale` on iOS.

The live Android example is `examples/demo/android`. Linux can `cargo check --lib` the iOS target from `examples/demo`; running the Simulator needs a Mac.

---

## 3. Widgets

Everything lives under `sylumo::widget` (the common ones are in `sylumo::prelude`). Full constructors / builders / callbacks for every widget: [`components.md`](components.md).
The pieces below are the ones that make a desktop or phone app.

| Widget                                         | Purpose                                                              |
| ---------------------------------------------- | -------------------------------------------------------------------- |
| `MenuBar`, `MenuBarItem`                       | Top-level menus, accelerators (`Ctrl+S`), checked items              |
| `Router`                                       | Named pages, history, `Event::Back` pops, `on_navigate`              |
| `Form`                                         | Vertical fields, submit on Enter, error summary, disabled fieldset   |
| `Dialog`                                       | Modal by default; traps focus; Escape / Back cancels, Enter confirms |
| `NotificationCenter`                           | Persistent, dismissible notifications (vs. ephemeral `Toast`)        |
| `StatusBar`                                    | Message, trailing controls, optional thin progress bar               |
| `Table`                                        | Sort, drag-to-resize columns, selection, keyboard, Ctrl+C as TSV     |
| `List`                                         | Virtualized; sections with sticky headers; keyboard selection        |
| `ScrollView`, `Tabs`, `SplitPane`              | Layout chrome                                                        |
| `SafeArea`, `KeyboardAvoiding`                 | Phone insets                                                         |
| `AppBar`, `BottomNav`, `Drawer`, `RefreshView` | Phone chrome, side menu, pull-to-refresh                             |

Primary-finger touch is also delivered as `Pointer*` with `MouseButton::Left`, so click handlers work on a phone. `Density::Touch` raises control height to at least 44.

### The shell pattern

Callbacks cannot borrow the widget that owns them, so an app is one root widget that owns the chrome and drains a shared intent queue after every event. `examples/demo/src/desktop_app.rs` is the desktop reference; `examples/demo/src/mobile.rs` is the phone reference:

```rust,ignore
let intents: Rc<RefCell<Intents>> = Rc::default();
let menubar = MenuBar::new()
    .menu("View", vec![MenuBarItem::new("Packages").action(ACTION_TABLE)])
    .on_action(move |id, _cx| intents.borrow_mut().action = Some(id));
// In DesktopApp::event: forward to children front-to-back,
// then apply_intents(cx): router.navigate(..), dialog.set_open(true), ...
```

### Data widgets

- **Table** - `selected()`, `select(Some(i))`, `selected_tsv()`, `column_widths()`, `on_select`, `on_activate`. Only visible rows paint, so 10 000 rows cost the same as 30. Selection follows its row across sorts.
- **List** - `List::new(items)` or `List::sections([("Title", vec![..])])`. Selection indices always refer to items. `sticky_headers(true)` (default) pins the current section title.
- Keys (when focused): `Up`/`Down`, `Home`/`End`, `PageUp`/`PageDown`, `Enter` activates.

---

## 4. Accessibility

### Semantics

A widget describes itself with `Widget::semantics() -> Option<Semantics>`:

| Field                 | Meaning                                                         |
| --------------------- | --------------------------------------------------------------- |
| `role`                | `Role::Button`, `Table`, `Dialog`, `Navigation`, `Heading`, ... |
| `label`               | Accessible name                                                 |
| `value`               | Stringified value (`"3 items"`, `"on"`)                         |
| `disabled`, `focused` | Interaction state                                               |
| `checked`             | `Some(bool)` for checkboxes / switches                          |
| `states`              | Free-form flags (`"selected=2"`, `"expanded"`)                  |

Build with `Semantics::new(role, label).with_value(..).disabled(..).checked(..).with_state(..)`.

### The tree

`Widget::child_widgets()` exposes a container's children (default: none).
Built-in containers implement it: `Column`, `Row`, `Stack`, `Padding`, `Center`, `SizedBox`, `ScrollView`, `Tabs` (selected tab), `Router` (active page), `Dialog` (body, only while open), `Form`, `OverlayHost`, toolbars, panels, `SafeArea`, and more. Custom containers should implement it too.

```rust,ignore
let tree = A11yTree::from_root(&root);            // after layout
let tree = A11yTree::from_root_with_focus(&root, focus);
println!("{}", tree.dump());                      // indented by depth
```

Widgets without semantics are transparent: their children attach to the nearest ancestor that has them (`A11yNode::parent`, `depth`).

### Dump and bridges

After a presented frame, `Application` writes a JSON snapshot. The process path is `SYLUMO_A11Y_DUMP`, otherwise `$XDG_RUNTIME_DIR/sylumo-a11y-<pid>.json`. Android also writes `files/sylumo-a11y.json`; iOS writes a file in the temp directory. TalkBack walks those nodes through `AccessibilityNodeProvider`. VoiceOver walks `UIAccessibilityElement` children built from the same dump. The first tree node's label remains the root fallback. This dump does **not** require the `a11y` feature.

With the `a11y` feature `Application` also publishes a fresh `A11yTree` to an `A11yBridge` after every paint and shuts it down on exit.
Replace the bridge with `Application::a11y_bridge(..)`.

| Target              | Bridge           | Status                                                     |
| ------------------- | ---------------- | ---------------------------------------------------------- |
| Linux               | `AtspiBridge`    | In-process tree + generation counter (no D-Bus server yet) |
| Windows             | `UiaBridge`      | In-process tree scaffold                                   |
| macOS               | `AxBridge`       | In-process tree stub (NSAccessibility vending TBD)         |
| other / feature off | `NullA11yBridge` | no-op                                                      |
| tooling             | `LogA11yBridge`  | stores the last `dump()`                                   |

Desktop AT-SPI / UI Automation / NSAccessibility IPC is still in-process. On a phone, TalkBack and VoiceOver can walk the JSON node list.

### Contrast

`Theme::audit_contrast()` checks body, muted, accent, danger, success and warning pairs against WCAG AA (4.5:1 text, 3:1 large/graphics).
The util themes pass; `crates/sylumo/tests/contrast_extended.rs` keeps it that way.
Custom themes can repair colors with `Theme::ensure_contrast`.

---

## 5. FAQ

**Does sylumo have Cargo dependencies?**
No crates.io dependencies. The facade depends on workspace crates through `path`. Native libraries are linked through FFI only.

**My callback needs to change another widget.**
Push an intent into shared state (`Rc<RefCell<..>>`) and apply it in the owning widget's `event`. See [the shell pattern](#the-shell-pattern).

**A widget does not receive keyboard input.**
It must call `cx.register_focusable(id)` in `event` _and_ check `cx.is_focused(id)` before handling keys. Focus is granted by clicking (`cx.set_focus(id)`) or Tab.

**The menu dropdown is painted under other widgets.**
Paint order is child order. Paint `MenuBar` last (or put it last in a `Stack`) so its panel overlays the content.

**How do I test UI without a display?**
`Application::render_once` for pixels, `dispatch_event_outcome` for input, `A11yTree::from_root` for structure. Phone contracts: `crates/sylumo/tests/mobile_runtime.rs`, `crates/sylumo/tests/mobile_gestures.rs`, `crates/sylumo/tests/mobile_nav.rs`. Run `cargo test --workspace --all-targets`.

**How do I keep animations smooth and testable?**
Use `Event::Tick { dt }`; never read the clock inside a widget.

**Is 10 000 rows OK?**
Yes for `List`, `Table`: they paint only visible rows (`crates/sylumo/tests/stress_virtual_list.rs`). `Column` does _not_ virtualize.

**Text looks different without FreeType.**
Without `sys-fonts` the 8\*8 bitmap font is used. Keep `sys-fonts` on for shipping apps. On Android / iOS that feature links static FreeType; set `SYLUMO_FREETYPE_ANDROID` / `SYLUMO_FREETYPE_IOS`.

**Does sylumo support screen readers today?**
On Android and iOS, TalkBack and VoiceOver receive the dumped nodes. Desktop screen-reader IPC is still in-process. See [Accessibility](#4-accessibility).

**How do I run the phone example?**
See [`examples.md`](examples.md#mobile). Android packaging is `examples/demo/android/build.sh`. iOS Simulator needs a Mac.
