//! PNG support.
//!
//! * **Encoding** is pure Rust and always available. It produces valid PNGs with *stored* (uncompressed) deflate blocks - large, but with no dependencies, which is what golden snapshots and screenshots need.
//! * **Decoding** is behind `feature = "png"` and links the system `libpng` through FFI (simplified `png_image_*` API), still with zero Cargo dependencies. Without that feature, [`decode_png`] returns an error.

use sylumo_core::error::{Result, SylumoError};

const SIGNATURE: [u8; 8] = [0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A];

/// CRC-32 (IEEE), as used by PNG chunks.
pub(crate) fn crc32(data: &[u8]) -> u32 {
    let mut table = [0u32; 256];
    for (n, slot) in table.iter_mut().enumerate() {
        let mut c = n as u32;
        for _ in 0..8 {
            c = if c & 1 != 0 {
                0xEDB8_8320 ^ (c >> 1)
            } else {
                c >> 1
            };
        }
        *slot = c;
    }
    let mut c = 0xFFFF_FFFFu32;
    for &b in data {
        c = table[((c ^ b as u32) & 0xFF) as usize] ^ (c >> 8);
    }
    c ^ 0xFFFF_FFFF
}

fn adler32(data: &[u8]) -> u32 {
    let (mut a, mut b) = (1u32, 0u32);
    for &x in data {
        a = (a + x as u32) % 65521;
        b = (b + a) % 65521;
    }
    (b << 16) | a
}

fn push_chunk(out: &mut Vec<u8>, kind: &[u8; 4], data: &[u8]) {
    out.extend((data.len() as u32).to_be_bytes());
    let start = out.len();
    out.extend(kind);
    out.extend(data);
    let crc = crc32(&out[start..]);
    out.extend(crc.to_be_bytes());
}

/// Encodes RGBA8 pixels (`width * height * 4` bytes) as a PNG file.
pub fn encode_png(width: u32, height: u32, rgba: &[u8]) -> Result<Vec<u8>> {
    let expected = (width as usize)
        .checked_mul(height as usize)
        .and_then(|n| n.checked_mul(4))
        .ok_or_else(|| SylumoError::Invalid("png dimensions overflow".into()))?;
    if width == 0 || height == 0 || rgba.len() != expected {
        return Err(SylumoError::Invalid(
            "png: pixel buffer does not match size".into(),
        ));
    }

    // Raw scanlines with filter type 0.
    let stride = width as usize * 4;
    let mut raw = Vec::with_capacity((stride + 1) * height as usize);
    for row in rgba.chunks_exact(stride) {
        raw.push(0);
        raw.extend_from_slice(row);
    }

    // zlib stream of stored blocks.
    let mut z = vec![0x78, 0x01];
    let mut blocks = raw.chunks(65535).peekable();
    while let Some(block) = blocks.next() {
        let last = blocks.peek().is_none();
        z.push(last as u8);
        z.extend((block.len() as u16).to_le_bytes());
        z.extend((!(block.len() as u16)).to_le_bytes());
        z.extend_from_slice(block);
    }
    z.extend(adler32(&raw).to_be_bytes());

    let mut out = Vec::with_capacity(z.len() + 64);
    out.extend(SIGNATURE);
    let mut ihdr = Vec::with_capacity(13);
    ihdr.extend(width.to_be_bytes());
    ihdr.extend(height.to_be_bytes());
    ihdr.extend([8, 6, 0, 0, 0]); // 8-bit RGBA, deflate, no filter, no interlace.
    push_chunk(&mut out, b"IHDR", &ihdr);
    push_chunk(&mut out, b"IDAT", &z);
    push_chunk(&mut out, b"IEND", &[]);
    Ok(out)
}

/// Decodes a PNG into `(width, height, rgba8)`.
///
/// Requires `feature = "png"` (system `libpng`); otherwise returns [`SylumoError::Invalid`].
pub fn decode_png(bytes: &[u8]) -> Result<(u32, u32, Vec<u8>)> {
    #[cfg(feature = "png")]
    {
        libpng::decode(bytes)
    }
    #[cfg(not(feature = "png"))]
    {
        let _ = bytes;
        Err(SylumoError::Invalid(
            "PNG decoding needs `--features png` (links system libpng)".into(),
        ))
    }
}

/// `true` if the bytes start with the PNG signature.
pub fn is_png(bytes: &[u8]) -> bool {
    bytes.len() >= 8 && bytes[..8] == SIGNATURE
}

#[cfg(feature = "png")]
mod libpng {
    //! Minimal `libpng` bindings: simplified `png_image` read API.

    #![allow(non_camel_case_types)]

    use std::os::raw::{c_char, c_int, c_void};
    use sylumo_core::error::{Result, SylumoError};

    const PNG_IMAGE_VERSION: u32 = 1;
    /// `PNG_FORMAT_FLAG_ALPHA | PNG_FORMAT_FLAG_COLOR`.
    const PNG_FORMAT_RGBA: u32 = 0x01 | 0x02;
    const PNG_IMAGE_ERROR: u32 = 2;

    #[repr(C)]
    struct png_image {
        opaque: *mut c_void,
        version: u32,
        width: u32,
        height: u32,
        format: u32,
        flags: u32,
        colormap_entries: u32,
        warning_or_error: u32,
        message: [c_char; 64],
    }

    #[link(name = "png")]
    unsafe extern "C" {
        fn png_image_begin_read_from_memory(
            image: *mut png_image,
            memory: *const c_void,
            size: usize,
        ) -> c_int;
        fn png_image_finish_read(
            image: *mut png_image,
            background: *const c_void,
            buffer: *mut c_void,
            row_stride: i32,
            colormap: *mut c_void,
        ) -> c_int;
        fn png_image_free(image: *mut png_image);
    }

    fn message(img: &png_image) -> String {
        let bytes: Vec<u8> = img
            .message
            .iter()
            .take_while(|&&c| c != 0)
            .map(|&c| c as u8)
            .collect();
        String::from_utf8_lossy(&bytes).into_owned()
    }

    pub fn decode(bytes: &[u8]) -> Result<(u32, u32, Vec<u8>)> {
        if !super::is_png(bytes) {
            return Err(SylumoError::Invalid("not a PNG (bad signature)".into()));
        }
        // Safety: `image` is zeroed and versioned per the libpng contract; the read buffer is exactly `PNG_IMAGE_SIZE(image)` bytes for RGBA8; the image is always released through `png_image_free`.
        unsafe {
            let mut image: png_image = std::mem::zeroed();
            image.version = PNG_IMAGE_VERSION;
            if png_image_begin_read_from_memory(
                &mut image,
                bytes.as_ptr() as *const c_void,
                bytes.len(),
            ) == 0
            {
                let msg = message(&image);
                png_image_free(&mut image);
                return Err(SylumoError::Invalid(format!("png: {msg}")));
            }
            image.format = PNG_FORMAT_RGBA;
            let (w, h) = (image.width, image.height);
            let len = (w as usize)
                .checked_mul(h as usize)
                .and_then(|n| n.checked_mul(4))
                .filter(|&n| n <= isize::MAX as usize / 2);
            let Some(len) = len else {
                png_image_free(&mut image);
                return Err(SylumoError::Invalid("png: image too large".into()));
            };
            let mut pixels = vec![0u8; len];
            let ok = png_image_finish_read(
                &mut image,
                std::ptr::null(),
                pixels.as_mut_ptr() as *mut c_void,
                0,
                std::ptr::null_mut(),
            );
            let failed = ok == 0 || image.warning_or_error >= PNG_IMAGE_ERROR;
            let msg = message(&image);
            png_image_free(&mut image);
            if failed {
                return Err(SylumoError::Invalid(format!("png: {msg}")));
            }
            Ok((w, h, pixels))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn crc_known_vector() {
        assert_eq!(crc32(b"123456789"), 0xCBF4_3926);
        assert_eq!(adler32(b"Wikipedia"), 0x11E6_0398);
    }

    /// Parses our own output: walks chunks, checks CRC, unpacks stored blocks.
    fn parse_back(png: &[u8]) -> (u32, u32, Vec<u8>) {
        assert!(is_png(png));
        let mut o = 8;
        let (mut w, mut h) = (0, 0);
        let mut idat = Vec::new();
        while o < png.len() {
            let len = u32::from_be_bytes(png[o..o + 4].try_into().unwrap()) as usize;
            let kind = &png[o + 4..o + 8];
            let data = &png[o + 8..o + 8 + len];
            let crc = u32::from_be_bytes(png[o + 8 + len..o + 12 + len].try_into().unwrap());
            assert_eq!(crc, crc32(&png[o + 4..o + 8 + len]), "chunk crc");
            match kind {
                b"IHDR" => {
                    w = u32::from_be_bytes(data[0..4].try_into().unwrap());
                    h = u32::from_be_bytes(data[4..8].try_into().unwrap());
                }
                b"IDAT" => idat.extend_from_slice(data),
                _ => {}
            }
            o += 12 + len;
        }
        // zlib: skip the 2-byte header, read stored blocks, ignore Adler.
        let mut raw = Vec::new();
        let mut p = 2;
        loop {
            let last = idat[p] & 1 == 1;
            let n = u16::from_le_bytes([idat[p + 1], idat[p + 2]]) as usize;
            let nn = u16::from_le_bytes([idat[p + 3], idat[p + 4]]);
            assert_eq!(nn, !(n as u16));
            raw.extend_from_slice(&idat[p + 5..p + 5 + n]);
            p += 5 + n;
            if last {
                break;
            }
        }
        let stride = w as usize * 4;
        let mut px = Vec::new();
        for row in raw.chunks_exact(stride + 1) {
            assert_eq!(row[0], 0);
            px.extend_from_slice(&row[1..]);
        }
        (w, h, px)
    }

    #[test]
    fn encode_roundtrip_structure() {
        let (w, h) = (200u32, 120u32);
        let px: Vec<u8> = (0..w * h * 4).map(|i| (i * 7 % 251) as u8).collect();
        let png = encode_png(w, h, &px).unwrap();
        let (w2, h2, px2) = parse_back(&png);
        assert_eq!((w2, h2), (w, h));
        assert_eq!(px2, px);
    }

    #[test]
    fn encode_rejects_bad_input() {
        assert!(encode_png(0, 1, &[]).is_err());
        assert!(encode_png(2, 2, &[0; 3]).is_err());
    }

    #[cfg(not(feature = "png"))]
    #[test]
    fn decode_without_feature_is_an_error() {
        assert!(decode_png(&[0x89, b'P']).is_err());
    }

    #[cfg(feature = "png")]
    #[test]
    fn libpng_decodes_our_encoder_output() {
        let (w, h) = (37u32, 19u32);
        let px: Vec<u8> = (0..w * h * 4).map(|i| (i * 13 % 256) as u8).collect();
        let png = encode_png(w, h, &px).unwrap();
        let (w2, h2, px2) = decode_png(&png).unwrap();
        assert_eq!((w2, h2), (w, h));
        assert_eq!(px2, px);
    }

    #[cfg(feature = "png")]
    #[test]
    fn libpng_rejects_garbage() {
        assert!(decode_png(b"definitely not a png").is_err());
        let mut png = encode_png(2, 2, &[255; 16]).unwrap();
        png.truncate(png.len() - 20); // Truncated stream.
        assert!(decode_png(&png).is_err());
    }
}
