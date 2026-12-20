# Typography & Unicode

## Goals

Render **any** Unicode text: Latin, Cyrillic, CJK, Arabic/Hebrew (RTL), emoji, math symbols - without Cargo font crates.

## Stack

| Layer   | Module                             | Role                                      |
| ------- | ---------------------------------- | ----------------------------------------- |
| Unicode | `text::unicode`                    | Script detection, grapheme clusters       |
| BiDi    | `text::bidi`                       | Visual run order (`visual_order`)         |
| Shaping | `text::shaper`                     | Glyph advances (`shape` / `shape_simple`) |
| Layout  | `text::layout`                     | Wrap, align, ellipsis                     |
| Fonts   | `text::fallback`, `text::sys_font` | Font chain + FreeType                     |
| Cache   | `text::cache`                      | Shaped-run cache                          |
| Bitmap  | `text::font`                       | ASCII 8\*8 fallback / debug               |

## Features

| Feature     | Default       | Links                                         | Notes                                                         |
| ----------- | ------------- | --------------------------------------------- | ------------------------------------------------------------- |
| `sys-fonts` | **yes**       | desktop `libfreetype`; mobile static FreeType | Embedded IBM Plex rasterized via FreeType FFI                 |
| `harfbuzz`  | no (optional) | `libharfbuzz`                                 | Complex-script shaping; falls back to `shape_simple`          |
| `bidi`      | no (optional) | `libfribidi`                                  | FriBidi embedding levels; pure-Rust fallback always available |

`harfbuzz` and `bidi` are deliberately **not** default features: they need `libharfbuzz-dev` / `libfribidi-dev` at link time (see [`dev-packages.md`](dev-packages.md) and [`features.md`](features.md)), and the framework must build and run with only X11 + FreeType installed.
Enable them explicitly: `cargo build -p sylumo --features bidi,harfbuzz`.
With `sys-fonts` + `harfbuzz`, LTR paint can draw HarfBuzz glyph indices. RTL still goes through the BiDi path. Without `harfbuzz`, shaping stays on `shape_simple`.

The pure-Rust BiDi fallback implements the common subset of UAX #9: paragraph direction from the first strong character, neutral resolution between strong runs (N1/N2), digits treated as LTR islands, and rule L2 run reordering with correct levels in both LTR and RTL paragraphs.
It does **not** implement explicit embeddings/isolates (LRE/RLO/LRI/...), bracket-pair resolution (N0) or numeric W-rules beyond the digit simplification.

## Emoji policy

**Color emoji are drawn when an OS color face exists; otherwise monochrome.**
`FontChain::discover().emoji` probes Noto Color Emoji (Linux and Android `/system/fonts/NotoColorEmoji.ttf`), Apple Color Emoji (macOS / iOS) and Segoe UI Emoji (Windows).
Characters with the Unicode `Emoji_Presentation` default (`text::unicode::is_emoji_presentation`: the astral emoji blocks plus BMP symbols such as `✅ ⭐ ⌚`) that Plex lacks are drawn from that face:

1. `SysFont::from_path_color` opens the face. Fixed-strike bitmap fonts (CBDT _Noto Color Emoji_, sbix) refuse `FT_Set_Pixel_Sizes`, so the strike is selected with `FT_Select_Size` and remembered (`strike_ppem`); scalable color fonts (COLR/CPAL) are sized normally.
2. Glyphs load with `FT_LOAD_RENDER | FT_LOAD_COLOR`. If `FT_Bitmap.pixel_mode == FT_PIXEL_MODE_BGRA` the premultiplied bitmap is box-filtered from the strike (e.g. 136\*128) down to the text size, then alpha-blended in its own colors - the text color is ignored.
3. A gray (coverage) bitmap from a monochrome emoji font is tinted like any glyph. With no color face installed, or after `SysFont::set_emoji_path(None)`, emoji go through the normal fallback chain (monochrome outlines, else `.notdef`).

Text-default symbols (`✓ ★ ☀ ✔`) stay monochrome on purpose. ZWJ (`U+200D`) and variation selectors (`U+FE00..FE0F`) take no width and are not drawn.
Grapheme segmentation keeps ZWJ sequences and flags together so selection and caret movement stay correct; the _composed_ glyph of a ZWJ sequence (e.g. a family) needs shaping (HarfBuzz + a COLR/GSUB font) and is still drawn as its component emoji.
Advances for emoji come from the scaled strike, so measuring and painting agree. `FontFamilyPref::emoji` is still only a probe hint.
Test: `color_emoji_blits_bgra_when_a_color_face_exists` (skips without the font).

## HiDPI

Widgets lay out and paint in **logical** pixels. `Application` allocates the framebuffer in **physical** pixels (`round(logical * dpi)`, `dpi` from `Platform::scale`) and `Painter::rasterize_scaled` multiplies every coordinate, stroke width, radius and clip by `dpi`. Desktop `dpi` is `1.0` at 96 DPI. Android uses `density / 160`. iOS uses `UIScreen.scale`.
Text is _re-rasterized_, not stretched: glyphs use `px_for_scale(run.scale) * dpi` pixels (`text::px_for_scale_dpi`).
`PaintCx::scale` / `LayoutCx::scale` / `EventCx::scale` expose the factor to widgets.
Measurement (`Font::measure_line`) stays logical; because FreeType rounds advances per glyph, physical text width is only _approximately_ `logical * dpi` (a few percent at fractional scales).

## Font discovery

UI text uses **embedded IBM Plex Sans / Mono** (`crates/sylumo-draw/assets/fonts/`, SIL OFL) via FreeType - **no system font install**.
Theme defaults: `FontFamilyPref { sans: "IBM Plex Sans", mono: "IBM Plex Mono", emoji: "Noto Color Emoji" }`.
`FontChain` probes the OS for optional coverage: emoji, and **fallback faces** (Noto Sans CJK, Droid Sans Fallback, Noto Sans/Hebrew/Arabic, DejaVu Sans, PingFang, Microsoft YaHei, Android `/system/fonts/NotoSansCJK-Regular.ttc` and nearby names, iOS PingFang, ...).
A character without a glyph in Plex (`FT_Get_Char_Index == 0`) is drawn and measured per character from the first fallback face that has it (lazily opened, cached per thread; override with `SysFont::set_fallback_paths`).
Without such fonts installed the `.notdef` box is drawn as before; Noto CJK is never bundled.
Color emoji use their own lazily opened face (see _Emoji policy_).

## Ellipsis and caret metrics

**BiDi caret.** Text is drawn in visual order, but editing works on logical char indices.
`Font::caret_x(text, i, scale)`, `Font::index_at_x(text, x, scale)` and `Font::selection_spans(text, a, b, scale)` convert between the two using the same BiDi runs as `draw_run` (RTL runs reversed): the caret for logical position _i_ sits under the glyph it follows, moving through an RTL run moves it _left_, and one logical selection can be several visual rectangles.
At a direction boundary the logical position has two visual homes; the caret uses the trailing edge of the previous character (hit-testing considers both edges).
`TextInput` and `TextArea` use these for caret, mouse hit-testing, drag selection, vertical movement and the selection / preedit underline. Pure LTR text keeps the shaped `measure_prefix` path.
Arrow keys still move _logically_ (not visually) - a known simplification.

`Font::ellipsize(text, max_width, scale)` / `text::ellipsize` truncate on grapheme boundaries and append `...`; `Label::ellipsis(true)` uses it per line. `Font::measure_prefix` is what `TextInput` / `TextArea` use for caret and selection x: with `--features harfbuzz` it sums the shaped advances that `draw_run` paints.

## IME

`Event::ImePreedit` / `Event::ImeCommit` + `EventCx::ime_preedit`. Platform backends should emit these when composition is active. Desktop uses XIM / text-input / IMM32 / `NSTextInputClient`. Android and iOS use a hidden native text field and commit composing spans into the focused `TextInput` / `TextArea`.

## Non-goals (v0.1)

- Composed ZWJ-sequence emoji glyphs (family, skin tones) - drawn as component emoji; see _Emoji policy_
- Visual (left/right-follows-glyph) arrow-key caret movement in BiDi text
- Rich text spans (bold/italic runs)
- Pulling `cosmic-text` / `fontdue` into deps
