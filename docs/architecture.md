# Sylumo architecture

## Overview

Sylumo (`sylumo`) is a **retained-mode** UI toolkit:

1. You build a tree of `Widget` values.
2. Desktop `Application::run` owns the OS window and calls `Application::pump`. `sylumo::app!` starts that loop from the application library. Desktop `src/main.rs` calls `run`. The Android entry calls `run` on a worker thread. iOS calls `pump` from `CADisplayLink` through `sylumo::sys::run_ios`.
3. Each frame: **layout (when hit-testing needs fresh bounds) -> events -> layout -> paint (display list) -> software rasterize -> present**.

The goal is a framework written in pure Rust with no dependencies. Today crates.io dependencies are empty; windowing and fonts use native FFI. The repo is a workspace. The facade crate `sylumo` lives in `crates/sylumo`. Applications depend only on `sylumo`; the library does not depend on any host app. The public API stays on the `sylumo` facade. Platform code lives in backend crates behind the `Platform` trait. Design tokens live in `style::Theme` (`util_dark` default / `util_light`, plus `util_dark_touch` / `util_light_touch`). Cargo features: [`features.md`](features.md).

```
┌─────────────┐     events      ┌──────────────┐
│  OS backend │ ──────────────► │ Application  │
└─────────────┘                 └──────┬───────┘
       ▲                               │ layout / paint / event
       │ present RGBA                  ▼
┌──────┴──────┐                 ┌──────────────┐
│ Framebuffer │ ◄── rasterize ──│ Widget tree  │
└─────────────┘                 └──────────────┘
```

Workspace layout:

| Crate                                        | Role                                                                      |
| -------------------------------------------- | ------------------------------------------------------------------------- |
| `sylumo` (`crates/sylumo`)                   | Facade and `sylumo` binary: `Application`, prelude, `sylumo new`          |
| `sylumo-core`                                | geometry, color, locale, style, window                                    |
| `sylumo-draw`                                | layout, paint, gfx, text                                                  |
| `sylumo-ui`                                  | widgets, events, focus, overlay, a11y, gestures                           |
| `sylumo-platform`                            | `Platform` trait, `NullPlatform`, desktop helpers                         |
| `sylumo-x11` / `wayland` / `win32` / `macos` | desktop backends                                                          |
| `sylumo-android` / `sylumo-ios`              | mobile backends; Android also ships the shared Java bridge and APK packer |

`crates/sylumo/src/` holds the facade (`lib.rs`, `app.rs`, `launch.rs`, `sys/mod.rs`) and the `sylumo` binary (`main.rs`, `scaffold.rs`).

## Modules

| Module      | Role                                                                                                     |
| ----------- | -------------------------------------------------------------------------------------------------------- |
| `geometry`  | `Point`, `Size`, `Rect`, `Scale`, `Insets`                                                               |
| `window`    | `WindowOptions`, including `WindowOptions::mobile`                                                       |
| `layout`    | Constraint layout, flex helpers                                                                          |
| `paint`     | Display list (`DrawCmd`) + `Painter`                                                                     |
| `gfx`       | Software rasterizer                                                                                      |
| `style`     | Theme tokens, density (`Compact` / `Comfortable` / `Touch`), radius                                      |
| `text`      | Unicode stack: shaping, layout, BiDi, fallback; FreeType via `sys_font`; bitmap font without `sys-fonts` |
| `widget`    | `Widget` trait + full component set, including phone chrome                                              |
| `event`     | Pointer, keyboard, IME, touch, `Back`, lifecycle, insets                                                 |
| `gesture`   | Tap / long-press / pan, 10 px slop                                                                       |
| `sys`       | X11 / Wayland / Win32 / macOS / Android / iOS / NullPlatform                                             |
| `app`       | Frame loop, `pump`, window slots, vsync, JSON a11y dump                                                  |
| `anim`      | Tween / spring / easing                                                                                  |
| `immediate` | Immediate-mode helper over `Painter`                                                                     |
| `a11y`      | Semantics tree + JSON dump; optional in-process bridges                                                  |
| `focus`     | `FocusManager`: tab order, modal traps, restore focus                                                    |
| `hit_test`  | Point -> widget helpers                                                                                  |
| `overlay`   | `OverlayHost`: popups / menus / toasts above the root                                                    |
| `locale`    | `Locale`, RTL hint, locale-neutral formatting                                                            |
| `util`      | `WidgetId`, small helpers                                                                                |

## Theme tokens

- Backgrounds: `background`, `bg_elevated`, `control` / `control_hover` / `control_active` / `control_disabled`
- Foregrounds: `foreground`, `fg_muted`, `accent_fg`, `danger_fg`
- Borders: `border`, `border_strong`, `border_width`, `focus_ring`

## Coordinates

Widgets and pointer events use logical pixels. Desktop `Platform::scale` is `1.0` at 96 DPI. Android scale is `density / 160`. iOS scale is `UIScreen.scale`. Backends that set `physical_framebuffer()` receive a physical RGBA8 buffer. `LayoutCx` / `PaintCx` carry `safe_insets` and `ime_insets`.

## Unsafe boundaries

- `crates/sylumo-x11` - Xlib window, present, clipboard, XIM, Xdnd, XI2
- `crates/sylumo-wayland` - Unix socket, `wl_shm`, xdg-shell
- `crates/sylumo-win32` - HWND, GDI, IMM32, OLE
- `crates/sylumo-macos` - objc / AppKit / CoreGraphics
- `crates/sylumo-android` - NDK / JNI
- `crates/sylumo-ios` - UIKit / CoreGraphics / objc
- `crates/sylumo-draw/src/text/sys_font.rs` - FreeType (feature `sys-fonts`)
- `crates/sylumo-draw/src/text/harfbuzz.rs` - HarfBuzz (feature `harfbuzz`)
- `crates/sylumo-draw/src/text/bidi.rs` - FriBidi (feature `bidi`)
- `crates/sylumo-draw/src/gfx/png.rs`, `jpeg.rs` - libpng / libjpeg when those features are on
- `gfx` raster math is safe

Public API modules do not expose `unsafe` functions.

## Adding a widget

1. Create `crates/sylumo-ui/src/widget/my_widget.rs` implementing `Widget`.
2. Store absolute `bounds` in `layout`.
3. Hit-test in `event` with `bounds.contains(pos)`. Phone backends also synthesize `Pointer*` for the primary finger.
4. Re-export from `widget/mod.rs`.
5. Call `cx.request_redraw()` when state changes.
6. Optionally return `Semantics` for a11y scaffolding, and implement `child_widgets` on containers.

## Adding a platform backend

1. Implement `sys::platform::Platform`.
2. Map OS events -> `sylumo::event::Event`.
3. Implement `present` from `Framebuffer` (RGBA8).
4. Wire into facade `crates/sylumo/src/sys/mod.rs` `default_platform` with `cfg` + features.
5. Keep platform FFI inside the backend crate. Optional native bindings for fonts and image decode stay in their feature modules.

See the backend crates listed above and [`adding-backend.md`](adding-backend.md).
