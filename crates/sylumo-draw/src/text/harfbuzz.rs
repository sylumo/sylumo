//! HarfBuzz shaping (`feature = "harfbuzz"`).
//!
//! Links `libharfbuzz` through FFI and uses embedded IBM Plex via `hb_blob` / `hb_face` / `hb_font`.
//! OS fallback fonts may still be used for CJK and emoji. There are no Cargo dependencies.

#![allow(non_camel_case_types, dead_code)]

use crate::text::shaper::{GlyphInfo, GlyphRun, GlyphSource, shape_simple};
use std::os::raw::{c_char, c_uint, c_void};
use std::ptr;

/// Shapes `text` through HarfBuzz if it is linked, otherwise uses simple shaping.
pub fn shape(text: &str, px_size: f32) -> GlyphRun {
    #[cfg(feature = "harfbuzz")]
    {
        if let Some(run) = try_harfbuzz_shape(text, px_size) {
            return run;
        }
    }
    shape_simple(text, px_size)
}

#[cfg(feature = "harfbuzz")]
mod ffi {
    use super::*;

    pub type hb_bool_t = c_uint;
    pub type hb_codepoint_t = u32;
    pub type hb_position_t = i32;
    pub type hb_mask_t = u32;

    #[repr(C)]
    pub struct hb_glyph_info_t {
        pub codepoint: hb_codepoint_t,
        pub mask: hb_mask_t,
        pub cluster: u32,
        pub var1: u32,
        pub var2: u32,
    }

    #[repr(C)]
    pub struct hb_glyph_position_t {
        pub x_advance: hb_position_t,
        pub y_advance: hb_position_t,
        pub x_offset: hb_position_t,
        pub y_offset: hb_position_t,
        pub var: u32,
    }

    #[repr(C)]
    pub struct hb_feature_t {
        pub tag: u32,
        pub value: u32,
        pub start: u32,
        pub end: u32,
    }

    #[link(name = "harfbuzz")]
    unsafe extern "C" {
        pub fn hb_version_string() -> *const c_char;
        pub fn hb_blob_create(
            data: *const c_char,
            length: c_uint,
            mode: c_uint,
            user_data: *mut c_void,
            destroy: *mut c_void,
        ) -> *mut c_void;
        pub fn hb_blob_destroy(blob: *mut c_void);
        pub fn hb_face_create(blob: *mut c_void, index: c_uint) -> *mut c_void;
        pub fn hb_face_destroy(face: *mut c_void);
        pub fn hb_font_create(face: *mut c_void) -> *mut c_void;
        pub fn hb_font_destroy(font: *mut c_void);
        pub fn hb_font_set_scale(font: *mut c_void, x_scale: i32, y_scale: i32);
        pub fn hb_buffer_create() -> *mut c_void;
        pub fn hb_buffer_destroy(buffer: *mut c_void);
        pub fn hb_buffer_add_utf8(
            buffer: *mut c_void,
            text: *const c_char,
            text_length: i32,
            item_offset: c_uint,
            item_length: i32,
        );
        pub fn hb_buffer_guess_segment_properties(buffer: *mut c_void);
        pub fn hb_shape(
            font: *mut c_void,
            buffer: *mut c_void,
            features: *const hb_feature_t,
            num_features: c_uint,
        );
        pub fn hb_buffer_get_length(buffer: *mut c_void) -> c_uint;
        pub fn hb_buffer_get_glyph_infos(
            buffer: *mut c_void,
            length: *mut c_uint,
        ) -> *mut hb_glyph_info_t;
        pub fn hb_buffer_get_glyph_positions(
            buffer: *mut c_void,
            length: *mut c_uint,
        ) -> *mut hb_glyph_position_t;
    }

    pub const HB_MEMORY_MODE_READONLY: c_uint = 0;
}

#[cfg(feature = "harfbuzz")]
fn try_harfbuzz_shape(text: &str, px_size: f32) -> Option<GlyphRun> {
    use ffi::*;
    if text.is_empty() {
        return Some(GlyphRun {
            glyphs: Vec::new(),
            width: 0.0,
            line_height: px_size * 1.2,
        });
    }
    // Safety: checks that libharfbuzz is linked.
    if unsafe { hb_version_string().is_null() } {
        return None;
    }

    let font_bytes: &'static [u8] = {
        #[cfg(feature = "sys-fonts")]
        {
            crate::text::sys_font::EMBEDDED_SANS
        }
        #[cfg(not(feature = "sys-fonts"))]
        {
            return None;
        }
    };

    unsafe {
        let blob = hb_blob_create(
            font_bytes.as_ptr() as *const c_char,
            font_bytes.len() as c_uint,
            HB_MEMORY_MODE_READONLY,
            ptr::null_mut(),
            ptr::null_mut(),
        );
        if blob.is_null() {
            return None;
        }
        let face = hb_face_create(blob, 0);
        hb_blob_destroy(blob);
        if face.is_null() {
            return None;
        }
        let font = hb_font_create(face);
        hb_face_destroy(face);
        if font.is_null() {
            return None;
        }
        // HarfBuzz scale is 26.6 fixed-point or font units; set pixel size * 64.
        let scale = (px_size * 64.0).round() as i32;
        hb_font_set_scale(font, scale, scale);

        let buffer = hb_buffer_create();
        if buffer.is_null() {
            hb_font_destroy(font);
            return None;
        }
        hb_buffer_add_utf8(
            buffer,
            text.as_ptr() as *const c_char,
            text.len() as i32,
            0,
            text.len() as i32,
        );
        hb_buffer_guess_segment_properties(buffer);
        hb_shape(font, buffer, ptr::null(), 0);

        let mut len = 0u32;
        let infos = hb_buffer_get_glyph_infos(buffer, &mut len);
        let mut len2 = 0u32;
        let positions = hb_buffer_get_glyph_positions(buffer, &mut len2);
        if infos.is_null() || positions.is_null() || len == 0 {
            hb_buffer_destroy(buffer);
            hb_font_destroy(font);
            return None;
        }
        let n = len.min(len2) as usize;
        let mut glyphs = Vec::with_capacity(n);
        let mut width = 0.0_f32;
        for i in 0..n {
            let info = &*infos.add(i);
            let pos = &*positions.add(i);
            let adv = pos.x_advance as f32 / 64.0;
            let off = pos.x_offset as f32 / 64.0;
            width += adv;
            glyphs.push(GlyphInfo {
                source: GlyphSource::GlyphIndex(info.codepoint),
                x_advance: adv,
                x_offset: off,
                cluster: info.cluster as usize,
            });
        }
        hb_buffer_destroy(buffer);
        hb_font_destroy(font);
        Some(GlyphRun {
            glyphs,
            width,
            line_height: px_size * 1.2,
        })
    }
}

#[cfg(not(feature = "harfbuzz"))]
#[allow(dead_code)]
fn try_harfbuzz_shape(_text: &str, _px_size: f32) -> Option<GlyphRun> {
    None
}

#[cfg(all(test, feature = "harfbuzz", feature = "sys-fonts"))]
mod tests {
    use super::*;

    #[test]
    fn shapes_latin() {
        let run = shape("Hello", 16.0);
        assert!(!run.glyphs.is_empty());
        assert!(run.width > 0.0);
    }
}
