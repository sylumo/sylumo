//! JPEG decoding.
//!
//! Behind `feature = "jpeg"`: links the system **libjpeg / libjpeg-turbo** through FFI (no Cargo dependencies).
//! Without that feature, [`decode_jpeg`] returns an error; [`is_jpeg`] always works.
//!
//! The C layout of `jpeg_decompress_struct` depends on the library build (`JPEG_LIB_VERSION` 62 / 70 / 80 - for example `libjpeg.so.62` versus `libjpeg.so.8`).
//! Instead of hard-coding one layout, the binding declares only the structure *prefix* that is identical across versions (everything up to `output_scanline`), allocates the rest with extra space, and asks the library itself for its version and structure size by provoking (and catching) `jpeg_CreateDecompress` size-mismatch errors.
//! Library errors surface as Rust panics unwound through C frames (`extern "C-unwind"`) and are converted into [`SylumoError`]; the default `exit()` handler is never used.
//!
//! Output is always RGBA8 (grayscale is expanded, alpha = 255).
//! CMYK / YCCK files are rejected.

use sylumo_core::error::Result;
#[cfg(not(feature = "jpeg"))]
use sylumo_core::error::SylumoError;

/// `true` if the bytes start with the JPEG SOI marker (`FF D8 FF`).
pub fn is_jpeg(bytes: &[u8]) -> bool {
    bytes.len() >= 3 && bytes[..3] == [0xFF, 0xD8, 0xFF]
}

/// Decodes a JPEG into `(width, height, rgba8)`.
///
/// Requires `feature = "jpeg"` (system libjpeg / libjpeg-turbo); otherwise returns [`SylumoError::Invalid`].
pub fn decode_jpeg(bytes: &[u8]) -> Result<(u32, u32, Vec<u8>)> {
    #[cfg(feature = "jpeg")]
    {
        libjpeg::decode(bytes)
    }
    #[cfg(not(feature = "jpeg"))]
    {
        let _ = bytes;
        Err(SylumoError::Invalid(
            "JPEG decoding needs `--features jpeg` (links system libjpeg)".into(),
        ))
    }
}

#[cfg(feature = "jpeg")]
mod libjpeg {
    //! Minimal libjpeg bindings: scanline decompression to RGB.

    #![allow(non_camel_case_types)]

    use std::os::raw::{c_char, c_int, c_long, c_uchar, c_uint, c_ulong, c_void};
    use std::panic::{AssertUnwindSafe, catch_unwind, resume_unwind};
    use sylumo_core::error::{Result, SylumoError};

    const JCS_RGB: c_int = 2;
    const JCS_CMYK: c_int = 4;
    const JCS_YCCK: c_int = 5;

    type j_decompress_ptr = *mut jpeg_decompress_head;

    /// `struct jpeg_error_mgr` (identical across libjpeg versions).
    #[repr(C)]
    struct jpeg_error_mgr {
        error_exit: unsafe extern "C-unwind" fn(j_decompress_ptr),
        emit_message: unsafe extern "C-unwind" fn(j_decompress_ptr, c_int),
        output_message: unsafe extern "C-unwind" fn(j_decompress_ptr),
        format_message: unsafe extern "C-unwind" fn(j_decompress_ptr, *mut c_char),
        reset_error_mgr: unsafe extern "C-unwind" fn(j_decompress_ptr),
        msg_code: c_int,
        msg_parm: [c_int; 20], // union { int i[8]; char s[80]; }.
        trace_level: c_int,
        num_warnings: c_long,
        jpeg_message_table: *const *const c_char,
        last_jpeg_message: c_int,
        addon_message_table: *const *const c_char,
        first_addon_message: c_int,
        last_addon_message: c_int,
    }

    /// Prefix of `struct jpeg_decompress_struct` up to `output_scanline`; the layout is stable for `JPEG_LIB_VERSION` 62 / 70 / 80.
    #[repr(C)]
    struct jpeg_decompress_head {
        err: *mut jpeg_error_mgr,
        mem: *mut c_void,
        progress: *mut c_void,
        client_data: *mut c_void,
        is_decompressor: c_int,
        global_state: c_int,
        src: *mut c_void,
        image_width: c_uint,
        image_height: c_uint,
        num_components: c_int,
        jpeg_color_space: c_int,
        out_color_space: c_int,
        scale_num: c_uint,
        scale_denom: c_uint,
        output_gamma: f64,
        buffered_image: c_int,
        raw_data_out: c_int,
        dct_method: c_int,
        do_fancy_upsampling: c_int,
        do_block_smoothing: c_int,
        quantize_colors: c_int,
        dither_mode: c_int,
        two_pass_quantize: c_int,
        desired_number_of_colors: c_int,
        enable_1pass_quant: c_int,
        enable_external_quant: c_int,
        enable_2pass_quant: c_int,
        output_width: c_uint,
        output_height: c_uint,
        out_color_components: c_int,
        output_components: c_int,
        rec_outbuf_height: c_int,
        actual_number_of_colors: c_int,
        colormap: *mut c_void,
        output_scanline: c_uint,
    }

    /// Space for the real structure (≈ 650-700 bytes on LP64) plus a generous margin.
    const STRUCT_SPACE: usize = 2048;

    #[repr(C, align(16))]
    struct Decompress {
        head: jpeg_decompress_head,
        _tail: [u8; STRUCT_SPACE],
    }

    #[link(name = "jpeg")]
    unsafe extern "C-unwind" {
        fn jpeg_std_error(err: *mut jpeg_error_mgr) -> *mut jpeg_error_mgr;
        fn jpeg_CreateDecompress(cinfo: j_decompress_ptr, version: c_int, structsize: usize);
        fn jpeg_destroy_decompress(cinfo: j_decompress_ptr);
        fn jpeg_mem_src(cinfo: j_decompress_ptr, buffer: *const c_uchar, size: c_ulong);
        fn jpeg_read_header(cinfo: j_decompress_ptr, require_image: c_int) -> c_int;
        fn jpeg_start_decompress(cinfo: j_decompress_ptr) -> c_int;
        fn jpeg_read_scanlines(
            cinfo: j_decompress_ptr,
            scanlines: *mut *mut c_uchar,
            max_lines: c_uint,
        ) -> c_uint;
        fn jpeg_finish_decompress(cinfo: j_decompress_ptr) -> c_int;
    }

    /// Payload carried by the unwinding `error_exit`.
    struct LibjpegError {
        message: String,
        /// First two `msg_parm.i` entries (version / structure-size probes).
        parm: [c_int; 2],
    }

    unsafe extern "C-unwind" fn error_exit(cinfo: j_decompress_ptr) {
        // Safety: libjpeg passes a live `cinfo` on which we installed `err`.
        let (message, parm) = unsafe {
            let err = &*(*cinfo).err;
            let mut buf = [0 as c_char; 200];
            (err.format_message)(cinfo, buf.as_mut_ptr());
            let bytes: Vec<u8> = buf
                .iter()
                .take_while(|&&c| c != 0)
                .map(|&c| c as u8)
                .collect();
            (
                String::from_utf8_lossy(&bytes).into_owned(),
                [err.msg_parm[0], err.msg_parm[1]],
            )
        };
        // `resume_unwind` skips the panic hook: no stderr noise for a handled error.
        resume_unwind(Box::new(LibjpegError { message, parm }));
    }

    unsafe extern "C-unwind" fn emit_message(_cinfo: j_decompress_ptr, _level: c_int) {
        // Warnings (corrupt but recoverable data) are ignored, not printed.
    }

    unsafe extern "C-unwind" fn output_message(_cinfo: j_decompress_ptr) {}

    /// Runs `f`, converting an unwound [`LibjpegError`] into `Err`.
    fn guarded<T>(f: impl FnOnce() -> T) -> std::result::Result<T, LibjpegError> {
        match catch_unwind(AssertUnwindSafe(f)) {
            Ok(v) => Ok(v),
            Err(p) => match p.downcast::<LibjpegError>() {
                Ok(e) => Err(*e),
                Err(other) => std::panic::resume_unwind(other),
            },
        }
    }

    /// Asks the library for `(JPEG_LIB_VERSION, sizeof(decompress struct))`.
    fn probe(cinfo: *mut Decompress) -> Option<(c_int, usize)> {
        let head = cinfo as j_decompress_ptr;
        // jpeg_CreateDecompress first checks the version, then the size; both mismatches report the *library* value in `msg_parm.i[0]`.
        let version = guarded(|| unsafe { jpeg_CreateDecompress(head, 0, 0) })
            .err()?
            .parm[0];
        let size = guarded(|| unsafe { jpeg_CreateDecompress(head, version, 0) })
            .err()?
            .parm[0];
        let size = usize::try_from(size).ok()?;
        (size >= std::mem::size_of::<jpeg_decompress_head>() && size <= STRUCT_SPACE)
            .then_some((version, size))
    }

    pub fn decode(bytes: &[u8]) -> Result<(u32, u32, Vec<u8>)> {
        if !super::is_jpeg(bytes) {
            return Err(SylumoError::Invalid("not a JPEG (bad signature)".into()));
        }
        // Safety: `cinfo` is zeroed, oversized, and aligned to 16; `err` is set before any call that can fail; the decompressor is always released through `jpeg_destroy_decompress`; `bytes` outlives decoding.
        unsafe {
            // Function-pointer fields must not be observed while zeroed: keep them as `MaybeUninit` until `jpeg_std_error` fills them.
            let mut jerr = std::mem::MaybeUninit::<jpeg_error_mgr>::zeroed();
            let mut cinfo: Box<Decompress> = Box::new(std::mem::zeroed());
            let head = &mut cinfo.head as j_decompress_ptr;
            let errp = jpeg_std_error(jerr.as_mut_ptr());
            (*errp).error_exit = error_exit;
            (*errp).emit_message = emit_message;
            (*errp).output_message = output_message;
            (*head).err = errp;

            let Some((version, size)) = probe(&mut *cinfo) else {
                return Err(SylumoError::Invalid("jpeg: unsupported libjpeg ABI".into()));
            };
            if let Err(e) = guarded(|| jpeg_CreateDecompress(head, version, size)) {
                return Err(SylumoError::Invalid(format!("jpeg: {}", e.message)));
            }

            let result = guarded(|| decode_inner(head, bytes));
            jpeg_destroy_decompress(head);
            match result {
                Ok(r) => r,
                Err(e) => Err(SylumoError::Invalid(format!("jpeg: {}", e.message))),
            }
        }
    }

    unsafe fn decode_inner(head: j_decompress_ptr, bytes: &[u8]) -> Result<(u32, u32, Vec<u8>)> {
        unsafe {
            jpeg_mem_src(head, bytes.as_ptr(), bytes.len() as c_ulong);
            jpeg_read_header(head, 1);
            let cs = (*head).jpeg_color_space;
            if cs == JCS_CMYK || cs == JCS_YCCK {
                return Err(SylumoError::Invalid(
                    "jpeg: CMYK/YCCK is not supported".into(),
                ));
            }
            // Gray / YCbCr / RGB sources are all converted to RGB inside libjpeg.
            (*head).out_color_space = JCS_RGB;
            jpeg_start_decompress(head);

            let (w, h) = ((*head).output_width, (*head).output_height);
            if (*head).output_components != 3 || w == 0 || h == 0 {
                return Err(SylumoError::Invalid(
                    "jpeg: unexpected output format".into(),
                ));
            }
            let rgb_len = (w as usize)
                .checked_mul(h as usize)
                .and_then(|n| n.checked_mul(4))
                .filter(|&n| n <= isize::MAX as usize / 2)
                .ok_or_else(|| SylumoError::Invalid("jpeg: image too large".into()))?;
            let mut rgba = vec![0u8; rgb_len];
            let mut row = vec![0u8; w as usize * 3];
            loop {
                if (*head).output_scanline >= (*head).output_height {
                    break;
                }
                let y = (*head).output_scanline as usize;
                let mut ptr = row.as_mut_ptr();
                if jpeg_read_scanlines(head, &mut ptr, 1) != 1 {
                    return Err(SylumoError::Invalid("jpeg: truncated scanline data".into()));
                }
                let dst = &mut rgba[y * w as usize * 4..(y + 1) * w as usize * 4];
                for (d, s) in dst
                    .as_chunks_mut::<4>()
                    .0
                    .iter_mut()
                    .zip(row.as_chunks::<3>().0)
                {
                    d[..3].copy_from_slice(s);
                    d[3] = 255;
                }
            }
            jpeg_finish_decompress(head);
            Ok((w, h, rgba))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[cfg(feature = "jpeg")]
    use sylumo_core::error::SylumoError;

    /// 16x16, red / green / blue / white quadrants, 4:4:4, q95.
    const TINY_JPEG: &[u8] = &[
        0xFF, 0xD8, 0xFF, 0xE0, 0x00, 0x10, 0x4A, 0x46, 0x49, 0x46, 0x00, 0x01, 0x01, 0x00, 0x00,
        0x01, 0x00, 0x01, 0x00, 0x00, 0xFF, 0xDB, 0x00, 0x43, 0x00, 0x02, 0x01, 0x01, 0x01, 0x01,
        0x01, 0x02, 0x01, 0x01, 0x01, 0x02, 0x02, 0x02, 0x02, 0x02, 0x04, 0x03, 0x02, 0x02, 0x02,
        0x02, 0x05, 0x04, 0x04, 0x03, 0x04, 0x06, 0x05, 0x06, 0x06, 0x06, 0x05, 0x06, 0x06, 0x06,
        0x07, 0x09, 0x08, 0x06, 0x07, 0x09, 0x07, 0x06, 0x06, 0x08, 0x0B, 0x08, 0x09, 0x0A, 0x0A,
        0x0A, 0x0A, 0x0A, 0x06, 0x08, 0x0B, 0x0C, 0x0B, 0x0A, 0x0C, 0x09, 0x0A, 0x0A, 0x0A, 0xFF,
        0xDB, 0x00, 0x43, 0x01, 0x02, 0x02, 0x02, 0x02, 0x02, 0x02, 0x05, 0x03, 0x03, 0x05, 0x0A,
        0x07, 0x06, 0x07, 0x0A, 0x0A, 0x0A, 0x0A, 0x0A, 0x0A, 0x0A, 0x0A, 0x0A, 0x0A, 0x0A, 0x0A,
        0x0A, 0x0A, 0x0A, 0x0A, 0x0A, 0x0A, 0x0A, 0x0A, 0x0A, 0x0A, 0x0A, 0x0A, 0x0A, 0x0A, 0x0A,
        0x0A, 0x0A, 0x0A, 0x0A, 0x0A, 0x0A, 0x0A, 0x0A, 0x0A, 0x0A, 0x0A, 0x0A, 0x0A, 0x0A, 0x0A,
        0x0A, 0x0A, 0x0A, 0x0A, 0x0A, 0x0A, 0x0A, 0x0A, 0xFF, 0xC0, 0x00, 0x11, 0x08, 0x00, 0x10,
        0x00, 0x10, 0x03, 0x01, 0x11, 0x00, 0x02, 0x11, 0x01, 0x03, 0x11, 0x01, 0xFF, 0xC4, 0x00,
        0x1F, 0x00, 0x00, 0x01, 0x05, 0x01, 0x01, 0x01, 0x01, 0x01, 0x01, 0x00, 0x00, 0x00, 0x00,
        0x00, 0x00, 0x00, 0x00, 0x01, 0x02, 0x03, 0x04, 0x05, 0x06, 0x07, 0x08, 0x09, 0x0A, 0x0B,
        0xFF, 0xC4, 0x00, 0xB5, 0x10, 0x00, 0x02, 0x01, 0x03, 0x03, 0x02, 0x04, 0x03, 0x05, 0x05,
        0x04, 0x04, 0x00, 0x00, 0x01, 0x7D, 0x01, 0x02, 0x03, 0x00, 0x04, 0x11, 0x05, 0x12, 0x21,
        0x31, 0x41, 0x06, 0x13, 0x51, 0x61, 0x07, 0x22, 0x71, 0x14, 0x32, 0x81, 0x91, 0xA1, 0x08,
        0x23, 0x42, 0xB1, 0xC1, 0x15, 0x52, 0xD1, 0xF0, 0x24, 0x33, 0x62, 0x72, 0x82, 0x09, 0x0A,
        0x16, 0x17, 0x18, 0x19, 0x1A, 0x25, 0x26, 0x27, 0x28, 0x29, 0x2A, 0x34, 0x35, 0x36, 0x37,
        0x38, 0x39, 0x3A, 0x43, 0x44, 0x45, 0x46, 0x47, 0x48, 0x49, 0x4A, 0x53, 0x54, 0x55, 0x56,
        0x57, 0x58, 0x59, 0x5A, 0x63, 0x64, 0x65, 0x66, 0x67, 0x68, 0x69, 0x6A, 0x73, 0x74, 0x75,
        0x76, 0x77, 0x78, 0x79, 0x7A, 0x83, 0x84, 0x85, 0x86, 0x87, 0x88, 0x89, 0x8A, 0x92, 0x93,
        0x94, 0x95, 0x96, 0x97, 0x98, 0x99, 0x9A, 0xA2, 0xA3, 0xA4, 0xA5, 0xA6, 0xA7, 0xA8, 0xA9,
        0xAA, 0xB2, 0xB3, 0xB4, 0xB5, 0xB6, 0xB7, 0xB8, 0xB9, 0xBA, 0xC2, 0xC3, 0xC4, 0xC5, 0xC6,
        0xC7, 0xC8, 0xC9, 0xCA, 0xD2, 0xD3, 0xD4, 0xD5, 0xD6, 0xD7, 0xD8, 0xD9, 0xDA, 0xE1, 0xE2,
        0xE3, 0xE4, 0xE5, 0xE6, 0xE7, 0xE8, 0xE9, 0xEA, 0xF1, 0xF2, 0xF3, 0xF4, 0xF5, 0xF6, 0xF7,
        0xF8, 0xF9, 0xFA, 0xFF, 0xC4, 0x00, 0x1F, 0x01, 0x00, 0x03, 0x01, 0x01, 0x01, 0x01, 0x01,
        0x01, 0x01, 0x01, 0x01, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x01, 0x02, 0x03, 0x04, 0x05,
        0x06, 0x07, 0x08, 0x09, 0x0A, 0x0B, 0xFF, 0xC4, 0x00, 0xB5, 0x11, 0x00, 0x02, 0x01, 0x02,
        0x04, 0x04, 0x03, 0x04, 0x07, 0x05, 0x04, 0x04, 0x00, 0x01, 0x02, 0x77, 0x00, 0x01, 0x02,
        0x03, 0x11, 0x04, 0x05, 0x21, 0x31, 0x06, 0x12, 0x41, 0x51, 0x07, 0x61, 0x71, 0x13, 0x22,
        0x32, 0x81, 0x08, 0x14, 0x42, 0x91, 0xA1, 0xB1, 0xC1, 0x09, 0x23, 0x33, 0x52, 0xF0, 0x15,
        0x62, 0x72, 0xD1, 0x0A, 0x16, 0x24, 0x34, 0xE1, 0x25, 0xF1, 0x17, 0x18, 0x19, 0x1A, 0x26,
        0x27, 0x28, 0x29, 0x2A, 0x35, 0x36, 0x37, 0x38, 0x39, 0x3A, 0x43, 0x44, 0x45, 0x46, 0x47,
        0x48, 0x49, 0x4A, 0x53, 0x54, 0x55, 0x56, 0x57, 0x58, 0x59, 0x5A, 0x63, 0x64, 0x65, 0x66,
        0x67, 0x68, 0x69, 0x6A, 0x73, 0x74, 0x75, 0x76, 0x77, 0x78, 0x79, 0x7A, 0x82, 0x83, 0x84,
        0x85, 0x86, 0x87, 0x88, 0x89, 0x8A, 0x92, 0x93, 0x94, 0x95, 0x96, 0x97, 0x98, 0x99, 0x9A,
        0xA2, 0xA3, 0xA4, 0xA5, 0xA6, 0xA7, 0xA8, 0xA9, 0xAA, 0xB2, 0xB3, 0xB4, 0xB5, 0xB6, 0xB7,
        0xB8, 0xB9, 0xBA, 0xC2, 0xC3, 0xC4, 0xC5, 0xC6, 0xC7, 0xC8, 0xC9, 0xCA, 0xD2, 0xD3, 0xD4,
        0xD5, 0xD6, 0xD7, 0xD8, 0xD9, 0xDA, 0xE2, 0xE3, 0xE4, 0xE5, 0xE6, 0xE7, 0xE8, 0xE9, 0xEA,
        0xF2, 0xF3, 0xF4, 0xF5, 0xF6, 0xF7, 0xF8, 0xF9, 0xFA, 0xFF, 0xDA, 0x00, 0x0C, 0x03, 0x01,
        0x00, 0x02, 0x11, 0x03, 0x11, 0x00, 0x3F, 0x00, 0xF8, 0xBE, 0xBF, 0x94, 0xCF, 0xF7, 0xF0,
        0xFD, 0x28, 0xAF, 0xE5, 0xB3, 0xFE, 0x15, 0xCF, 0xC1, 0xBA, 0xFF, 0x00, 0xB4, 0xC3, 0xFD,
        0x58, 0x3F, 0xB8, 0x8A, 0xFF, 0x00, 0x00, 0xCF, 0xD5, 0x0F, 0xFF, 0xD9,
    ];

    /// 8x8 mid-gray, one component.
    #[cfg(feature = "jpeg")]
    const GRAY_JPEG: &[u8] = &[
        0xFF, 0xD8, 0xFF, 0xE0, 0x00, 0x10, 0x4A, 0x46, 0x49, 0x46, 0x00, 0x01, 0x01, 0x00, 0x00,
        0x01, 0x00, 0x01, 0x00, 0x00, 0xFF, 0xDB, 0x00, 0x43, 0x00, 0x02, 0x01, 0x01, 0x01, 0x01,
        0x01, 0x02, 0x01, 0x01, 0x01, 0x02, 0x02, 0x02, 0x02, 0x02, 0x04, 0x03, 0x02, 0x02, 0x02,
        0x02, 0x05, 0x04, 0x04, 0x03, 0x04, 0x06, 0x05, 0x06, 0x06, 0x06, 0x05, 0x06, 0x06, 0x06,
        0x07, 0x09, 0x08, 0x06, 0x07, 0x09, 0x07, 0x06, 0x06, 0x08, 0x0B, 0x08, 0x09, 0x0A, 0x0A,
        0x0A, 0x0A, 0x0A, 0x06, 0x08, 0x0B, 0x0C, 0x0B, 0x0A, 0x0C, 0x09, 0x0A, 0x0A, 0x0A, 0xFF,
        0xC0, 0x00, 0x0B, 0x08, 0x00, 0x08, 0x00, 0x08, 0x01, 0x01, 0x11, 0x00, 0xFF, 0xC4, 0x00,
        0x1F, 0x00, 0x00, 0x01, 0x05, 0x01, 0x01, 0x01, 0x01, 0x01, 0x01, 0x00, 0x00, 0x00, 0x00,
        0x00, 0x00, 0x00, 0x00, 0x01, 0x02, 0x03, 0x04, 0x05, 0x06, 0x07, 0x08, 0x09, 0x0A, 0x0B,
        0xFF, 0xC4, 0x00, 0xB5, 0x10, 0x00, 0x02, 0x01, 0x03, 0x03, 0x02, 0x04, 0x03, 0x05, 0x05,
        0x04, 0x04, 0x00, 0x00, 0x01, 0x7D, 0x01, 0x02, 0x03, 0x00, 0x04, 0x11, 0x05, 0x12, 0x21,
        0x31, 0x41, 0x06, 0x13, 0x51, 0x61, 0x07, 0x22, 0x71, 0x14, 0x32, 0x81, 0x91, 0xA1, 0x08,
        0x23, 0x42, 0xB1, 0xC1, 0x15, 0x52, 0xD1, 0xF0, 0x24, 0x33, 0x62, 0x72, 0x82, 0x09, 0x0A,
        0x16, 0x17, 0x18, 0x19, 0x1A, 0x25, 0x26, 0x27, 0x28, 0x29, 0x2A, 0x34, 0x35, 0x36, 0x37,
        0x38, 0x39, 0x3A, 0x43, 0x44, 0x45, 0x46, 0x47, 0x48, 0x49, 0x4A, 0x53, 0x54, 0x55, 0x56,
        0x57, 0x58, 0x59, 0x5A, 0x63, 0x64, 0x65, 0x66, 0x67, 0x68, 0x69, 0x6A, 0x73, 0x74, 0x75,
        0x76, 0x77, 0x78, 0x79, 0x7A, 0x83, 0x84, 0x85, 0x86, 0x87, 0x88, 0x89, 0x8A, 0x92, 0x93,
        0x94, 0x95, 0x96, 0x97, 0x98, 0x99, 0x9A, 0xA2, 0xA3, 0xA4, 0xA5, 0xA6, 0xA7, 0xA8, 0xA9,
        0xAA, 0xB2, 0xB3, 0xB4, 0xB5, 0xB6, 0xB7, 0xB8, 0xB9, 0xBA, 0xC2, 0xC3, 0xC4, 0xC5, 0xC6,
        0xC7, 0xC8, 0xC9, 0xCA, 0xD2, 0xD3, 0xD4, 0xD5, 0xD6, 0xD7, 0xD8, 0xD9, 0xDA, 0xE1, 0xE2,
        0xE3, 0xE4, 0xE5, 0xE6, 0xE7, 0xE8, 0xE9, 0xEA, 0xF1, 0xF2, 0xF3, 0xF4, 0xF5, 0xF6, 0xF7,
        0xF8, 0xF9, 0xFA, 0xFF, 0xDA, 0x00, 0x08, 0x01, 0x01, 0x00, 0x00, 0x3F, 0x00, 0x2B, 0xFF,
        0xD9,
    ];

    #[test]
    fn signature_detection() {
        assert!(is_jpeg(TINY_JPEG));
        assert!(!is_jpeg(b"\x89PNG\r\n\x1a\n"));
        assert!(!is_jpeg(&[0xFF, 0xD8]));
    }

    #[cfg(not(feature = "jpeg"))]
    #[test]
    fn decode_without_feature_is_an_error() {
        assert!(decode_jpeg(TINY_JPEG).is_err());
    }

    /// `true` (and a note on stderr) if the linked libjpeg has an ABI we could not recognize - such environments are skipped instead of failing.
    #[cfg(feature = "jpeg")]
    fn skip_unsupported<T>(r: &Result<T>) -> bool {
        if let Err(SylumoError::Invalid(m)) = r
            && m.contains("unsupported libjpeg ABI")
        {
            eprintln!("skipping: {m}");
            return true;
        }
        false
    }

    #[cfg(feature = "jpeg")]
    #[test]
    fn libjpeg_decodes_quadrants() {
        let r = decode_jpeg(TINY_JPEG);
        if skip_unsupported(&r) {
            return;
        }
        let (w, h, px) = r.unwrap();
        assert_eq!((w, h), (16, 16));
        assert_eq!(px.len(), 16 * 16 * 4);
        let at = |x: usize, y: usize| {
            [
                px[(y * 16 + x) * 4],
                px[(y * 16 + x) * 4 + 1],
                px[(y * 16 + x) * 4 + 2],
                px[(y * 16 + x) * 4 + 3],
            ]
        };
        let near = |p: [u8; 4], want: [u8; 3]| {
            (0..3).all(|i| (p[i] as i32 - want[i] as i32).abs() <= 24) && p[3] == 255
        };
        assert!(near(at(2, 2), [255, 0, 0]), "{:?}", at(2, 2));
        assert!(near(at(12, 2), [0, 255, 0]), "{:?}", at(12, 2));
        assert!(near(at(2, 12), [0, 0, 255]), "{:?}", at(2, 12));
        assert!(near(at(12, 12), [255, 255, 255]), "{:?}", at(12, 12));
    }

    #[cfg(feature = "jpeg")]
    #[test]
    fn libjpeg_expands_grayscale() {
        let r = decode_jpeg(GRAY_JPEG);
        if skip_unsupported(&r) {
            return;
        }
        let (w, h, px) = r.unwrap();
        assert_eq!((w, h), (8, 8));
        for p in px.as_chunks::<4>().0 {
            assert!((p[0] as i32 - 128).abs() <= 3 && p[0] == p[1] && p[1] == p[2] && p[3] == 255);
        }
    }

    #[cfg(feature = "jpeg")]
    #[test]
    fn libjpeg_rejects_garbage_without_exiting() {
        let r = decode_jpeg(b"definitely not a jpeg");
        assert!(r.is_err());
        let mut bad = vec![0xFF, 0xD8, 0xFF, 0xE0];
        bad.extend((0..64u8).map(|i| i.wrapping_mul(37)));
        let r = decode_jpeg(&bad);
        if skip_unsupported(&r) {
            return;
        }
        assert!(r.is_err());
        assert!(decode_jpeg(&TINY_JPEG[..20]).is_err());
    }

    #[cfg(feature = "jpeg")]
    #[test]
    fn libjpeg_is_repeatable() {
        for _ in 0..3 {
            let r = decode_jpeg(TINY_JPEG);
            if skip_unsupported(&r) {
                return;
            }
            assert_eq!(r.unwrap().0, 16);
        }
    }
}
