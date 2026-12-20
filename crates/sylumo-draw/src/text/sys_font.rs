//! FreeType-based fonts (`feature = "sys-fonts"`).
//!
//! The default typefaces are **embedded IBM Plex** (OFL); system fonts are not required for UI text.
//! This module links `libfreetype` through FFI and still has zero Cargo dependencies.
//! OS fallback fonts may still be used for CJK and emoji.

#![allow(non_camel_case_types, non_snake_case, dead_code)]

use crate::gfx::Framebuffer;
use std::cell::RefCell;
use std::collections::HashMap;
use std::ffi::CString;
use std::os::raw::{c_char, c_int, c_long, c_uchar, c_ulong, c_void};
use std::path::PathBuf;
use std::ptr;
use sylumo_core::color::Color;
use sylumo_core::error::{Result, SylumoError};
use sylumo_core::geometry::{Point, Rect};

/// Embedded IBM Plex Sans Regular (OFL).
pub const EMBEDDED_SANS: &[u8] = include_bytes!("../../assets/fonts/IBMPlexSans-Regular.ttf");
/// Embedded IBM Plex Mono Regular (OFL).
pub const EMBEDDED_MONO: &[u8] = include_bytes!("../../assets/fonts/IBMPlexMono-Regular.ttf");

type FT_Error = c_int;
type FT_Long = c_long;
type FT_UInt = u32;
type FT_Pos = c_long;
type FT_Fixed = c_long;

#[repr(C)]
struct FT_Generic {
    data: *mut c_void,
    finalizer: *mut c_void,
}

#[repr(C)]
struct FT_BBox {
    x_min: FT_Pos,
    y_min: FT_Pos,
    x_max: FT_Pos,
    y_max: FT_Pos,
}

#[repr(C)]
struct FT_Vector {
    x: FT_Pos,
    y: FT_Pos,
}

#[repr(C)]
struct FT_Glyph_Metrics {
    width: FT_Pos,
    height: FT_Pos,
    hori_bearing_x: FT_Pos,
    hori_bearing_y: FT_Pos,
    hori_advance: FT_Pos,
    vert_bearing_x: FT_Pos,
    vert_bearing_y: FT_Pos,
    vert_advance: FT_Pos,
}

#[repr(C)]
struct FT_Bitmap {
    rows: u32,
    width: u32,
    pitch: c_int,
    buffer: *mut c_uchar,
    num_grays: u16,
    pixel_mode: u8,
    palette_mode: u8,
    palette: *mut c_void,
}

/// `FT_Bitmap_Size` (one fixed bitmap strike).
#[repr(C)]
struct FT_Bitmap_Size {
    height: i16,
    width: i16,
    size: FT_Pos,
    x_ppem: FT_Pos,
    y_ppem: FT_Pos,
}

/// Prefix of `FT_FaceRec` up to `glyph` (public fields only).
#[repr(C)]
struct FaceHead {
    num_faces: FT_Long,
    face_index: FT_Long,
    face_flags: FT_Long,
    style_flags: FT_Long,
    num_glyphs: FT_Long,
    family_name: *mut i8,
    style_name: *mut i8,
    num_fixed_sizes: c_int,
    available_sizes: *mut c_void,
    num_charmaps: c_int,
    charmaps: *mut c_void,
    generic: FT_Generic,
    bbox: FT_BBox,
    units_per_em: u16,
    ascender: i16,
    descender: i16,
    height: i16,
    max_advance_width: i16,
    max_advance_height: i16,
    underline_position: i16,
    underline_thickness: i16,
    glyph: *mut GlyphSlotHead,
}

/// Prefix of `FT_GlyphSlotRec` up to `bitmap_top`.
#[repr(C)]
struct GlyphSlotHead {
    library: *mut c_void,
    face: *mut c_void,
    next: *mut c_void,
    glyph_index: FT_UInt,
    generic: FT_Generic,
    metrics: FT_Glyph_Metrics,
    linear_hori_advance: FT_Fixed,
    linear_vert_advance: FT_Fixed,
    advance: FT_Vector,
    format: u32,
    bitmap: FT_Bitmap,
    bitmap_left: c_int,
    bitmap_top: c_int,
}

const FT_LOAD_RENDER: i32 = 1 << 2;
/// Request color layers / glyph bitmaps (CBDT, sbix, COLR) as BGRA bitmaps.
const FT_LOAD_COLOR: i32 = 1 << 20;
/// `FT_Bitmap.pixel_mode` for premultiplied BGRA color glyphs.
const FT_PIXEL_MODE_BGRA: u8 = 7;
const FT_FACE_FLAG_SCALABLE: FT_Long = 1 << 0;
const FT_FACE_FLAG_FIXED_SIZES: FT_Long = 1 << 1;
const FT_LOAD_DEFAULT: i32 = 0;

#[cfg_attr(
    not(any(target_os = "android", target_os = "ios")),
    link(name = "freetype")
)]
#[cfg_attr(
    any(target_os = "android", target_os = "ios"),
    link(name = "freetype", kind = "static")
)]
unsafe extern "C" {
    fn FT_Init_FreeType(alibrary: *mut *mut c_void) -> FT_Error;
    fn FT_Done_FreeType(library: *mut c_void) -> FT_Error;
    fn FT_New_Face(
        library: *mut c_void,
        filepathname: *const c_char,
        face_index: FT_Long,
        aface: *mut *mut c_void,
    ) -> FT_Error;
    fn FT_New_Memory_Face(
        library: *mut c_void,
        file_base: *const c_uchar,
        file_size: FT_Long,
        face_index: FT_Long,
        aface: *mut *mut c_void,
    ) -> FT_Error;
    fn FT_Done_Face(face: *mut c_void) -> FT_Error;
    fn FT_Set_Pixel_Sizes(
        face: *mut c_void,
        pixel_width: FT_UInt,
        pixel_height: FT_UInt,
    ) -> FT_Error;
    fn FT_Select_Size(face: *mut c_void, strike_index: c_int) -> FT_Error;
    fn FT_Get_Char_Index(face: *mut c_void, charcode: c_ulong) -> FT_UInt;
    fn FT_Load_Char(face: *mut c_void, char_code: u64, load_flags: i32) -> FT_Error;
    fn FT_Load_Glyph(face: *mut c_void, glyph_index: FT_UInt, load_flags: i32) -> FT_Error;
}

/// Opaque FreeType library plus typeface.
pub struct SysFont {
    library: *mut c_void,
    face: *mut c_void,
    pixel_size: u32,
    /// Pixel height of the single fixed bitmap strike (CBDT / sbix emoji faces cannot be scaled); `0.0` for scalable faces.
    /// Glyph bitmaps are downscaled with a box filter from this size to `pixel_size`.
    strike_ppem: f32,
}

// FreeType objects are used only from the UI thread.
unsafe impl Send for SysFont {}

thread_local! {
    static SANS_CACHE: RefCell<Option<(u32, SysFont)>> = const { RefCell::new(None) };
    static MONO_CACHE: RefCell<Option<(u32, SysFont)>> = const { RefCell::new(None) };
    static FALLBACKS: RefCell<Option<FallbackSet>> = const { RefCell::new(None) };
    static EMOJI: RefCell<EmojiState> = const { RefCell::new(EmojiState::Unset) };
}

/// Lazily opened color-emoji face (per thread).
enum EmojiState {
    /// Not yet probed; the OS path from [`FontChain::discover`] is used.
    Unset,
    /// Explicitly disabled, or opening failed.
    Missing,
    Open(SysFont),
}

/// Runs `f` with the color-emoji face (resized to `px`) if it contains `ch`.
fn with_emoji_face<R>(ch: char, px: u32, f: impl FnOnce(&SysFont) -> R) -> Option<R> {
    EMOJI.with(|cell| {
        let mut st = cell.borrow_mut();
        if matches!(*st, EmojiState::Unset) {
            *st = match crate::text::FontChain::discover()
                .emoji
                .path
                .and_then(|p| SysFont::from_path_color(p.to_str()?, px.max(1)).ok())
            {
                Some(face) => EmojiState::Open(face),
                None => EmojiState::Missing,
            };
        }
        match &mut *st {
            EmojiState::Open(face) if face.has_glyph(ch) => {
                face.ensure_pixel_size(px);
                Some(f(&*face))
            }
            _ => None,
        }
    })
}

/// Box-filters premultiplied BGRA (`src_w * src_h`, row pitch of `pitch` bytes) down to `dst_w * dst_h`, returning straight (unpremultiplied) RGBA pixels.
fn downscale_bgra(
    src: &[u8],
    pitch: usize,
    src_w: usize,
    src_h: usize,
    dst_w: usize,
    dst_h: usize,
) -> Vec<[u8; 4]> {
    let mut out = Vec::with_capacity(dst_w * dst_h);
    for dy in 0..dst_h {
        let y0 = dy * src_h / dst_h;
        let y1 = ((dy + 1) * src_h / dst_h).max(y0 + 1).min(src_h);
        for dx in 0..dst_w {
            let x0 = dx * src_w / dst_w;
            let x1 = ((dx + 1) * src_w / dst_w).max(x0 + 1).min(src_w);
            let (mut b, mut g, mut r, mut a, mut n) = (0u32, 0u32, 0u32, 0u32, 0u32);
            for y in y0..y1 {
                for x in x0..x1 {
                    let i = y * pitch + x * 4;
                    b += u32::from(src[i]);
                    g += u32::from(src[i + 1]);
                    r += u32::from(src[i + 2]);
                    a += u32::from(src[i + 3]);
                    n += 1;
                }
            }
            let (b, g, r, a) = (b / n, g / n, r / n, a / n);
            // Unpremultiply for `put_pixel` blending with straight alpha.
            let un = |c: u32| {
                (c * 255)
                    .checked_div(a)
                    .map(|v| v.min(255) as u8)
                    .unwrap_or(0)
            };
            out.push([un(r), un(g), un(b), a as u8]);
        }
    }
    out
}

/// Secondary OS faces (CJK / Noto) tried when the primary face lacks a glyph.
///
/// Faces are opened lazily, once per thread, from paths in [`FontChain::fallbacks`](crate::text::FontChain); the pixel size follows the primary face that requested it.
struct FallbackSet {
    paths: Vec<PathBuf>,
    /// `None` = not yet opened; `Some(None)` = failed to open.
    faces: Vec<Option<Option<SysFont>>>,
    /// Maps a character to an index in `faces` (or `None` if no fallback has it).
    hits: HashMap<char, Option<usize>>,
}

impl FallbackSet {
    fn new(paths: Vec<PathBuf>) -> Self {
        let faces = paths.iter().map(|_| None).collect();
        Self {
            paths,
            faces,
            hits: HashMap::new(),
        }
    }

    /// Fallback face (sized to `px`) that has a glyph for `ch`.
    fn find(&mut self, ch: char, px: u32) -> Option<&SysFont> {
        let idx = match self.hits.get(&ch) {
            Some(r) => *r,
            None => {
                let mut found = None;
                for i in 0..self.paths.len() {
                    if self.faces[i].is_none() {
                        let loaded = self.paths[i]
                            .to_str()
                            .and_then(|p| SysFont::from_path(p, px.max(1)).ok());
                        self.faces[i] = Some(loaded);
                    }
                    if let Some(Some(face)) = &self.faces[i]
                        && face.has_glyph(ch)
                    {
                        found = Some(i);
                        break;
                    }
                }
                self.hits.insert(ch, found);
                found
            }
        }?;
        let face = self.faces[idx].as_mut()?.as_mut()?;
        face.ensure_pixel_size(px);
        Some(&*face)
    }
}

/// Whether a missing glyph for `ch` should be looked up in fallback faces (not for controls, zero-width / formatting characters, or variation selectors).
fn wants_fallback(ch: char) -> bool {
    if ch.is_control() || ch.is_whitespace() {
        return false;
    }
    let c = ch as u32;
    !matches!(c, 0x200B..=0x200F | 0x2028..=0x202E | 0x2060..=0x2064 | 0xFEFF)
        && !crate::text::unicode::is_variation_selector(ch)
}

/// ZWJ and variation selectors occupy no space of their own.
fn is_zero_width_joiner_or_selector(ch: char) -> bool {
    ch == '\u{200D}' || matches!(ch as u32, 0xFE00..=0xFE0F)
}

/// Characters drawn from the color-emoji face when one is available.
fn is_color_emoji_candidate(ch: char) -> bool {
    crate::text::unicode::is_emoji_presentation(ch)
}

/// Runs `f` with a fallback face that covers `ch` at `px`.
fn with_fallback_face<R>(ch: char, px: u32, f: impl FnOnce(&SysFont) -> R) -> Option<R> {
    FALLBACKS.with(|cell| {
        let mut slot = cell.borrow_mut();
        let set = slot
            .get_or_insert_with(|| FallbackSet::new(crate::text::FontChain::discover().fallbacks));
        set.find(ch, px).map(f)
    })
}

impl SysFont {
    /// Loads a TTF/OTF buffer from memory (must outlive this face; `'static` is preferred).
    pub fn from_bytes(data: &'static [u8], pixel_size: u32) -> Result<Self> {
        let mut library = ptr::null_mut();
        let err = unsafe { FT_Init_FreeType(&mut library) };
        if err != 0 || library.is_null() {
            return Err(SylumoError::Platform(format!(
                "FT_Init_FreeType failed: {err}"
            )));
        }
        let mut face = ptr::null_mut();
        let err = unsafe {
            FT_New_Memory_Face(library, data.as_ptr(), data.len() as FT_Long, 0, &mut face)
        };
        if err != 0 || face.is_null() {
            unsafe {
                FT_Done_FreeType(library);
            }
            return Err(SylumoError::Platform(format!(
                "FT_New_Memory_Face failed: {err}"
            )));
        }
        finish_face(library, face, pixel_size)
    }

    /// Loads a font file at the given pixel size.
    pub fn from_path(path: &str, pixel_size: u32) -> Result<Self> {
        let mut library = ptr::null_mut();
        let err = unsafe { FT_Init_FreeType(&mut library) };
        if err != 0 || library.is_null() {
            return Err(SylumoError::Platform(format!(
                "FT_Init_FreeType failed: {err}"
            )));
        }
        let c_path = CString::new(path).map_err(|e| SylumoError::Invalid(e.to_string()))?;
        let mut face = ptr::null_mut();
        let err = unsafe { FT_New_Face(library, c_path.as_ptr(), 0, &mut face) };
        if err != 0 || face.is_null() {
            unsafe {
                FT_Done_FreeType(library);
            }
            return Err(SylumoError::Platform(format!(
                "FT_New_Face({path}) failed: {err}"
            )));
        }
        finish_face(library, face, pixel_size)
    }

    /// Loads a (possibly color-bitmap) emoji face. Fixed-strike faces such as Noto Color Emoji (CBDT) reject `FT_Set_Pixel_Sizes`; for those, a strike is selected and downscaled at draw time.
    pub fn from_path_color(path: &str, pixel_size: u32) -> Result<Self> {
        let mut library = ptr::null_mut();
        let err = unsafe { FT_Init_FreeType(&mut library) };
        if err != 0 || library.is_null() {
            return Err(SylumoError::Platform(format!(
                "FT_Init_FreeType failed: {err}"
            )));
        }
        let c_path = CString::new(path).map_err(|e| SylumoError::Invalid(e.to_string()))?;
        let mut face = ptr::null_mut();
        let err = unsafe { FT_New_Face(library, c_path.as_ptr(), 0, &mut face) };
        if err != 0 || face.is_null() {
            unsafe { FT_Done_FreeType(library) };
            return Err(SylumoError::Platform(format!(
                "FT_New_Face({path}) failed: {err}"
            )));
        }
        let head = unsafe { &*(face as *const FaceHead) };
        let fixed_only = head.face_flags & FT_FACE_FLAG_FIXED_SIZES != 0
            && head.face_flags & FT_FACE_FLAG_SCALABLE == 0
            && head.num_fixed_sizes > 0
            && !head.available_sizes.is_null();
        if !fixed_only {
            return finish_face(library, face, pixel_size);
        }
        let strike = unsafe { &*(head.available_sizes as *const FT_Bitmap_Size) };
        let ppem = (strike.y_ppem >> 6) as f32;
        if ppem < 1.0 || unsafe { FT_Select_Size(face, 0) } != 0 {
            unsafe {
                FT_Done_Face(face);
                FT_Done_FreeType(library);
            }
            return Err(SylumoError::Platform(
                "emoji strike selection failed".into(),
            ));
        }
        Ok(SysFont {
            library,
            face,
            pixel_size,
            strike_ppem: ppem,
        })
    }

    /// Uses `path` as the color-emoji face (`None` disables color emoji; glyphs then fall back to monochrome faces / `.notdef`).
    /// Per thread. Default: an OS face via [`FontChain::discover`] (Noto Color Emoji / Apple Color Emoji / Segoe UI Emoji).
    pub fn set_emoji_path(path: Option<PathBuf>) {
        let st = match path.and_then(|p| SysFont::from_path_color(p.to_str()?, 16).ok()) {
            Some(face) => EmojiState::Open(face),
            None => EmojiState::Missing,
        };
        EMOJI.with(|cell| *cell.borrow_mut() = st);
    }

    /// Whether a color-emoji face has a glyph for `ch`.
    pub fn has_color_emoji(ch: char) -> bool {
        crate::text::unicode::is_emoji_presentation(ch) && with_emoji_face(ch, 16, |_| ()).is_some()
    }

    pub fn embedded_sans(pixel_size: u32) -> Result<Self> {
        Self::from_bytes(EMBEDDED_SANS, pixel_size)
    }

    pub fn embedded_mono(pixel_size: u32) -> Result<Self> {
        Self::from_bytes(EMBEDDED_MONO, pixel_size)
    }

    /// Runs `f` with the cached embedded sans face at `pixel_size`.
    pub fn with_embedded_sans<R>(pixel_size: u32, f: impl FnOnce(&SysFont) -> R) -> Result<R> {
        with_cache(&SANS_CACHE, EMBEDDED_SANS, pixel_size, f)
    }

    /// Runs `f` with the cached embedded mono face at `pixel_size`.
    pub fn with_embedded_mono<R>(pixel_size: u32, f: impl FnOnce(&SysFont) -> R) -> Result<R> {
        with_cache(&MONO_CACHE, EMBEDDED_MONO, pixel_size, f)
    }

    pub fn pixel_size(&self) -> u32 {
        self.pixel_size
    }

    /// Replaces the OS fallback face list (default: [`FontChain::discover`] candidates, for example Noto Sans CJK). Per thread; clears the lookup cache.
    pub fn set_fallback_paths(paths: Vec<PathBuf>) {
        FALLBACKS.with(|cell| *cell.borrow_mut() = Some(FallbackSet::new(paths)));
    }

    /// Whether this face has a glyph for `ch` (`FT_Get_Char_Index != 0`).
    pub fn has_glyph(&self, ch: char) -> bool {
        unsafe { FT_Get_Char_Index(self.face, c_ulong::from(ch as u32)) != 0 }
    }

    /// Whether `ch` can be drawn by this face or any fallback.
    pub fn covers(&self, ch: char) -> bool {
        self.has_glyph(ch)
            || (wants_fallback(ch) && with_fallback_face(ch, self.pixel_size, |_| ()).is_some())
    }

    fn ensure_pixel_size(&mut self, px: u32) {
        if self.strike_ppem > 0.0 {
            // Fixed strike: nothing to scale; bitmaps are scaled at blit time.
            self.pixel_size = px;
        } else if self.pixel_size != px && unsafe { FT_Set_Pixel_Sizes(self.face, 0, px) } == 0 {
            self.pixel_size = px;
        }
    }

    /// Like [`SysFont::char_advance`], but a character missing from this face is measured with the OS fallback that draws it.
    pub fn char_advance_fb(&self, ch: char) -> Option<f32> {
        if is_zero_width_joiner_or_selector(ch) {
            return Some(0.0);
        }
        if !self.has_glyph(ch)
            && is_color_emoji_candidate(ch)
            && let Some(Some(adv)) = with_emoji_face(ch, self.pixel_size, |f| f.emoji_advance(ch))
        {
            return Some(adv as f32);
        }
        if !self.has_glyph(ch)
            && wants_fallback(ch)
            && let Some(Some(adv)) = with_fallback_face(ch, self.pixel_size, |f| f.char_advance(ch))
        {
            return Some(adv);
        }
        self.char_advance(ch)
    }

    /// Draws `ch` with a fallback face at `(pen_x, pen_y)` (baseline). Returns the advance.
    fn draw_fallback_char(
        &self,
        fb: &mut Framebuffer,
        pen_x: i32,
        pen_y: i32,
        ch: char,
        color: Color,
        clip: Rect,
    ) -> Option<i32> {
        if self.has_glyph(ch) {
            return None;
        }
        // Try color emoji first (BGRA bitmap); monochrome faces remain the fallback.
        if is_color_emoji_candidate(ch)
            && let Some(Some(adv)) = with_emoji_face(ch, self.pixel_size, |f| {
                f.draw_emoji_glyph(fb, pen_x, pen_y, ch, color, clip)
            })
        {
            return Some(adv);
        }
        if !wants_fallback(ch) {
            return None;
        }
        with_fallback_face(ch, self.pixel_size, |f| {
            let err = unsafe { FT_Load_Char(f.face, u64::from(ch as u32), FT_LOAD_RENDER) };
            if err != 0 {
                return None;
            }
            Some(f.blit_current_glyph(fb, pen_x, pen_y, color, clip))
        })
        .flatten()
    }

    /// Scale from this face's fixed strike to `pixel_size` (`1.0` if scalable).
    fn strike_scale(&self) -> f32 {
        if self.strike_ppem > 0.0 {
            self.pixel_size as f32 / self.strike_ppem
        } else {
            1.0
        }
    }

    /// Advance of an emoji glyph at `pixel_size` (strike advance, scaled).
    fn emoji_advance(&self, ch: char) -> Option<i32> {
        let flags = if self.strike_ppem > 0.0 {
            FT_LOAD_COLOR
        } else {
            FT_LOAD_DEFAULT
        };
        if unsafe { FT_Load_Char(self.face, u64::from(ch as u32), flags) } != 0 {
            return None;
        }
        let face = unsafe { &*(self.face as *const FaceHead) };
        if face.glyph.is_null() {
            return None;
        }
        let adv = (unsafe { &*face.glyph }.advance.x >> 6) as f32;
        Some((adv * self.strike_scale()).round() as i32)
    }

    /// Draws `ch` from this face (emoji): BGRA bitmaps are box-filtered down to text size and alpha-blended in their own colors (`color` is ignored); grayscale glyphs are tinted with `color` like ordinary glyphs.
    fn draw_emoji_glyph(
        &self,
        fb: &mut Framebuffer,
        pen_x: i32,
        pen_y: i32,
        ch: char,
        color: Color,
        clip: Rect,
    ) -> Option<i32> {
        let err = unsafe {
            FT_Load_Char(
                self.face,
                u64::from(ch as u32),
                FT_LOAD_RENDER | FT_LOAD_COLOR,
            )
        };
        if err != 0 {
            return None;
        }
        let face = unsafe { &*(self.face as *const FaceHead) };
        if face.glyph.is_null() {
            return None;
        }
        let slot = unsafe { &*face.glyph };
        let bmp = &slot.bitmap;
        if bmp.pixel_mode != FT_PIXEL_MODE_BGRA {
            // Monochrome emoji outline: ordinary tinted blit.
            return Some(self.blit_current_glyph(fb, pen_x, pen_y, color, clip));
        }
        let k = self.strike_scale();
        let advance = ((slot.advance.x >> 6) as f32 * k).round() as i32;
        if bmp.buffer.is_null() || bmp.width == 0 || bmp.rows == 0 || bmp.pitch <= 0 {
            return Some(advance);
        }
        let (sw, sh, pitch) = (bmp.width as usize, bmp.rows as usize, bmp.pitch as usize);
        // Safety: FreeType owns `rows * pitch` bytes in `buffer` until the next load.
        let src = unsafe { std::slice::from_raw_parts(bmp.buffer, sh * pitch) };
        let (dw, dh) = if k < 1.0 {
            (
                ((sw as f32 * k).round() as usize).max(1),
                ((sh as f32 * k).round() as usize).max(1),
            )
        } else {
            (sw, sh)
        };
        let pixels = downscale_bgra(src, pitch, sw, sh, dw, dh);
        let ox = pen_x + (slot.bitmap_left as f32 * k).round() as i32;
        let oy = pen_y - (slot.bitmap_top as f32 * k).round() as i32;
        for (i, p) in pixels.iter().enumerate() {
            if p[3] == 0 {
                continue;
            }
            let (px, py) = (ox + (i % dw) as i32, oy + (i / dw) as i32);
            if clip.contains(Point::new(px as f32, py as f32)) {
                fb.put_pixel(px, py, Color::from_rgba(p[0], p[1], p[2], p[3]));
            }
        }
        Some(advance)
    }

    /// Horizontal advance for `ch` at the current pixel size (without rendering a bitmap).
    pub fn char_advance(&self, ch: char) -> Option<f32> {
        let err = unsafe { FT_Load_Char(self.face, u64::from(ch as u32), FT_LOAD_DEFAULT) };
        if err != 0 {
            return None;
        }
        let face = unsafe { &*(self.face as *const FaceHead) };
        if face.glyph.is_null() {
            return None;
        }
        let slot = unsafe { &*face.glyph };
        Some((slot.advance.x >> 6) as f32)
    }

    /// Measures the width of a UTF-8 string.
    pub fn measure_width(&self, text: &str) -> f32 {
        text.chars()
            .map(|ch| {
                if ch == '\n' {
                    0.0
                } else {
                    self.char_advance_fb(ch)
                        .unwrap_or(self.pixel_size as f32 * 0.5)
                }
            })
            .sum()
    }

    /// Draws UTF-8 text through FreeType (gray-alpha blit).
    pub fn draw_text(
        &self,
        fb: &mut Framebuffer,
        pos: Point,
        text: &str,
        color: Color,
        clip: Rect,
    ) {
        let mut pen_x = pos.x.round() as i32;
        let pen_y = pos.y.round() as i32 + self.pixel_size as i32;
        for ch in text.chars() {
            if ch == '\n' || is_zero_width_joiner_or_selector(ch) {
                continue;
            }
            if let Some(adv) = self.draw_fallback_char(fb, pen_x, pen_y, ch, color, clip) {
                pen_x += adv;
                continue;
            }
            let err = unsafe { FT_Load_Char(self.face, u64::from(ch as u32), FT_LOAD_RENDER) };
            if err != 0 {
                pen_x += (self.pixel_size / 2) as i32;
                continue;
            }
            pen_x += self.blit_current_glyph(fb, pen_x, pen_y, color, clip);
        }
    }

    /// Draws a sequence of font glyph indices (HarfBuzz output) with pixel x-advances and offsets.
    ///
    /// The source text is unknown, so `.notdef` glyphs are drawn as-is; for per-character fallback use [`SysFont::draw_glyphs_with_text`].
    pub fn draw_glyphs(
        &self,
        fb: &mut Framebuffer,
        pos: Point,
        glyphs: &[(u32, f32, f32)],
        color: Color,
        clip: Rect,
    ) {
        let with_cluster: Vec<(u32, f32, f32, usize)> = glyphs
            .iter()
            .map(|&(i, a, o)| (i, a, o, usize::MAX))
            .collect();
        self.draw_glyphs_with_text(fb, pos, "", &with_cluster, color, clip);
    }

    /// Like [`SysFont::draw_glyphs`] with `(index, advance, offset, cluster)` tuples, where `cluster` is a byte index in `text`: a `.notdef` glyph (index 0) whose character exists in an OS fallback (CJK / Noto) is drawn from that face with the fallback glyph's advance.
    pub fn draw_glyphs_with_text(
        &self,
        fb: &mut Framebuffer,
        pos: Point,
        text: &str,
        glyphs: &[(u32, f32, f32, usize)],
        color: Color,
        clip: Rect,
    ) {
        let mut pen_x = pos.x;
        let pen_y = pos.y.round() as i32 + self.pixel_size as i32;
        for &(index, x_advance, x_offset, cluster) in glyphs {
            if index == 0
                && let Some(ch) = text.get(cluster..).and_then(|t| t.chars().next())
            {
                let ox = (pen_x + x_offset).round() as i32;
                if let Some(adv) = self.draw_fallback_char(fb, ox, pen_y, ch, color, clip) {
                    pen_x += adv as f32;
                    continue;
                }
            }
            let err = unsafe { FT_Load_Glyph(self.face, index, FT_LOAD_RENDER) };
            if err == 0 {
                let ox = (pen_x + x_offset).round() as i32;
                let _ = self.blit_current_glyph(fb, ox, pen_y, color, clip);
            }
            pen_x += x_advance;
        }
    }

    fn blit_current_glyph(
        &self,
        fb: &mut Framebuffer,
        pen_x: i32,
        pen_y: i32,
        color: Color,
        clip: Rect,
    ) -> i32 {
        let (bitmap, left, top, advance) = unsafe { glyph_bitmap(self.face) };
        if let Some((w, h, pitch, buffer)) = bitmap {
            let ox = pen_x + left;
            let oy = pen_y - top;
            for row in 0..h {
                for col in 0..w {
                    let idx = row as isize * pitch as isize + col as isize;
                    let coverage = unsafe { *buffer.offset(idx) };
                    if coverage == 0 {
                        continue;
                    }
                    let px = ox + col as i32;
                    let py = oy + row as i32;
                    if !clip.contains(Point::new(px as f32, py as f32)) {
                        continue;
                    }
                    let a = (u32::from(color.a) * u32::from(coverage) / 255) as u8;
                    fb.put_pixel(px, py, color.with_alpha(a));
                }
            }
        }
        advance
    }
}

fn finish_face(library: *mut c_void, face: *mut c_void, pixel_size: u32) -> Result<SysFont> {
    let err = unsafe { FT_Set_Pixel_Sizes(face, 0, pixel_size) };
    if err != 0 {
        unsafe {
            FT_Done_Face(face);
            FT_Done_FreeType(library);
        }
        return Err(SylumoError::Platform(format!(
            "FT_Set_Pixel_Sizes failed: {err}"
        )));
    }
    Ok(SysFont {
        library,
        face,
        pixel_size,
        strike_ppem: 0.0,
    })
}

fn with_cache<R>(
    cache: &'static std::thread::LocalKey<RefCell<Option<(u32, SysFont)>>>,
    bytes: &'static [u8],
    pixel_size: u32,
    f: impl FnOnce(&SysFont) -> R,
) -> Result<R> {
    cache.with(|cell| {
        let mut slot = cell.borrow_mut();
        let refresh = !matches!(slot.as_ref(), Some((sz, _)) if *sz == pixel_size);
        if refresh {
            *slot = Some((pixel_size, SysFont::from_bytes(bytes, pixel_size)?));
        }
        Ok(f(&slot.as_ref().expect("cache just filled").1))
    })
}

impl Drop for SysFont {
    fn drop(&mut self) {
        unsafe {
            if !self.face.is_null() {
                FT_Done_Face(self.face);
            }
            if !self.library.is_null() {
                FT_Done_FreeType(self.library);
            }
        }
    }
}

/// Reads a glyph bitmap from an FT_Face after FT_Load_Char(+RENDER).
///
/// # Safety
/// `face` must be a valid `FT_Face` with a rendered glyph slot.
unsafe fn glyph_bitmap(
    face: *mut c_void,
) -> (Option<(u32, u32, i32, *mut c_uchar)>, i32, i32, i32) {
    let face = unsafe { &*(face as *const FaceHead) };
    if face.glyph.is_null() {
        return (None, 0, 0, 0);
    }
    let slot = unsafe { &*face.glyph };
    let bmp = &slot.bitmap;
    let advance = (slot.advance.x >> 6) as i32;
    if bmp.buffer.is_null() || bmp.width == 0 || bmp.rows == 0 {
        return (None, slot.bitmap_left, slot.bitmap_top, advance);
    }
    (
        Some((bmp.width, bmp.rows, bmp.pitch, bmp.buffer)),
        slot.bitmap_left,
        slot.bitmap_top,
        advance,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::text::fallback::FALLBACK_CANDIDATES;

    fn cjk_path() -> Option<PathBuf> {
        FALLBACK_CANDIDATES
            .iter()
            .map(PathBuf::from)
            .find(|p| p.is_file() && p.to_string_lossy().to_lowercase().contains("cjk"))
    }

    fn ink(fb: &Framebuffer) -> usize {
        fb.pixels()
            .chunks(4)
            .filter(|p| p[0] != 255 || p[1] != 255 || p[2] != 255)
            .count()
    }

    #[test]
    fn plex_lacks_cjk_and_fallback_covers_it() {
        let sf = SysFont::embedded_sans(16).unwrap();
        assert!(sf.has_glyph('A'));
        assert!(!sf.has_glyph('字'));
        let Some(p) = cjk_path() else { return };
        SysFont::set_fallback_paths(vec![p]);
        assert!(sf.covers('字'));
        assert!(sf.char_advance_fb('字').unwrap() >= 12.0);
        assert!(sf.measure_width("A字") > sf.measure_width("A"));
        SysFont::set_fallback_paths(Vec::new());
        assert!(!sf.covers('字'));
    }

    #[test]
    fn draw_text_falls_back_per_char() {
        let Some(p) = cjk_path() else { return };
        let sf = SysFont::embedded_sans(16).unwrap();
        let clip = Rect::from_xywh(0.0, 0.0, 64.0, 32.0);
        let draw = |text: &str| {
            let mut fb = Framebuffer::new(64, 32);
            fb.clear(Color::from_rgb(255, 255, 255));
            sf.draw_text(
                &mut fb,
                Point::new(2.0, 2.0),
                text,
                Color::from_rgb(0, 0, 0),
                clip,
            );
            fb
        };
        SysFont::set_fallback_paths(Vec::new());
        let boxed = draw("字");
        SysFont::set_fallback_paths(vec![p]);
        let real = draw("字");
        assert!(ink(&real) > 0);
        assert_ne!(
            boxed.pixel_hash(),
            real.pixel_hash(),
            "fallback glyph differs from .notdef"
        );
        let mixed = draw("A字");
        assert!(ink(&mixed) > ink(&draw("A")));
        let mut fb = Framebuffer::new(64, 32);
        fb.clear(Color::from_rgb(255, 255, 255));
        sf.draw_glyphs_with_text(
            &mut fb,
            Point::new(2.0, 2.0),
            "字",
            &[(0, 8.0, 0.0, 0)],
            Color::from_rgb(0, 0, 0),
            clip,
        );
        assert_eq!(fb.pixel_hash(), real.pixel_hash());
        SysFont::set_fallback_paths(Vec::new());
    }

    fn emoji_path() -> Option<PathBuf> {
        crate::text::FontChain::discover().emoji.path
    }

    /// Pixels whose channels differ noticeably (that is, true color rather than gray text).
    fn colored(fb: &Framebuffer) -> usize {
        fb.pixels()
            .chunks(4)
            .filter(|p| p[0].abs_diff(p[1]) > 24 || p[1].abs_diff(p[2]) > 24)
            .count()
    }

    #[test]
    fn downscale_bgra_averages_and_unpremultiplies() {
        let red = [0u8, 0, 255, 255];
        let blue_half = [128u8, 0, 0, 128]; // Premultiplied.
        let src: Vec<u8> = [red, red, blue_half, blue_half].concat();
        let one = downscale_bgra(&src, 8, 2, 2, 1, 1);
        assert_eq!(one.len(), 1);
        assert_eq!(one[0][3], 191);
        assert!(one[0][0] > one[0][2], "red dominates: {:?}", one[0]);
        let same = downscale_bgra(&src, 8, 2, 2, 2, 2);
        assert_eq!(same[0], [255, 0, 0, 255]);
        let clear = downscale_bgra(&[0; 16], 8, 2, 2, 1, 1);
        assert_eq!(clear[0], [0, 0, 0, 0]);
    }

    #[test]
    fn emoji_presentation_is_selective() {
        assert!(crate::text::unicode::is_emoji_presentation('😀'));
        assert!(crate::text::unicode::is_emoji_presentation('✅'));
        assert!(!crate::text::unicode::is_emoji_presentation('✓'));
        assert!(!crate::text::unicode::is_emoji_presentation('A'));
        assert!(is_zero_width_joiner_or_selector('\u{fe0f}'));
    }

    #[test]
    fn color_emoji_blits_bgra_when_a_color_face_exists() {
        let Some(path) = emoji_path() else {
            eprintln!("skipping: no color emoji font installed");
            return;
        };
        let sf = SysFont::embedded_sans(16).unwrap();
        let clip = Rect::from_xywh(0.0, 0.0, 48.0, 32.0);
        let draw = |text: &str| {
            let mut fb = Framebuffer::new(48, 32);
            fb.clear(Color::from_rgb(255, 255, 255));
            sf.draw_text(
                &mut fb,
                Point::new(2.0, 2.0),
                text,
                Color::from_rgb(0, 0, 0),
                clip,
            );
            fb
        };
        SysFont::set_emoji_path(Some(path));
        if !SysFont::has_color_emoji('😀') {
            eprintln!("skipping: emoji face has no U+1F600 / cannot load");
            SysFont::set_emoji_path(None);
            return;
        }
        let color = draw("😀");
        assert!(ink(&color) > 20, "emoji has ink");
        assert!(colored(&color) > 10, "BGRA pixels keep their own color");
        assert!(sf.char_advance_fb('😀').unwrap() >= 12.0);
        assert_eq!(sf.char_advance_fb('\u{fe0f}'), Some(0.0));
        SysFont::set_emoji_path(None);
        let mono = draw("😀");
        assert_eq!(colored(&mono), 0, "monochrome fallback is text-colored");
        assert_ne!(color.pixel_hash(), mono.pixel_hash());
        EMOJI.with(|c| *c.borrow_mut() = EmojiState::Unset);
    }

    #[test]
    fn controls_never_use_fallback() {
        assert!(!wants_fallback('\t'));
        assert!(!wants_fallback('\u{200d}'));
        assert!(!wants_fallback('\u{fe0f}'));
        assert!(wants_fallback('字'));
    }
}
