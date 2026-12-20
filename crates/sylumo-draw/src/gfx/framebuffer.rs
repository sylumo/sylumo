//! Software RGBA8 framebuffer with clipped primitives.

use std::fs::File;
use std::io::Write;
use std::path::Path;
use sylumo_core::color::Color;
use sylumo_core::error::Result;
use sylumo_core::geometry::Rect;

/// Software framebuffer (RGBA8, row-major).
#[derive(Clone)]
pub struct Framebuffer {
    width: u32,
    height: u32,
    pixels: Vec<u8>,
    /// Optional union of dirty regions for partial present.
    dirty: Option<Rect>,
}

impl Framebuffer {
    pub fn new(width: u32, height: u32) -> Self {
        let len = (width as usize)
            .saturating_mul(height as usize)
            .saturating_mul(4);
        Self {
            width,
            height,
            pixels: vec![0; len],
            dirty: None,
        }
    }

    pub fn width(&self) -> u32 {
        self.width
    }

    pub fn height(&self) -> u32 {
        self.height
    }

    pub fn stride(&self) -> usize {
        self.width as usize * 4
    }

    pub fn pixels(&self) -> &[u8] {
        &self.pixels
    }

    pub fn pixels_mut(&mut self) -> &mut [u8] {
        &mut self.pixels
    }

    pub fn resize(&mut self, width: u32, height: u32) {
        self.width = width;
        self.height = height;
        let len = (width as usize)
            .saturating_mul(height as usize)
            .saturating_mul(4);
        self.pixels.resize(len, 0);
        self.mark_full_dirty();
    }

    /// Current dirty rectangle (union of everything drawn since the last
    /// [`take_dirty`](Framebuffer::take_dirty)); does not clear it.
    pub fn dirty(&self) -> Option<Rect> {
        self.dirty
    }

    /// Replaces the dirty rectangle (clipped to the buffer).
    /// `Application` uses this to narrow a full repaint down to reported damage before `present`.
    pub fn set_dirty(&mut self, rect: Option<Rect>) {
        let full = Rect::from_xywh(0.0, 0.0, self.width as f32, self.height as f32);
        self.dirty = rect.map(|r| r.intersect(full));
    }

    /// Takes the dirty rectangle and clears it.
    pub fn take_dirty(&mut self) -> Option<Rect> {
        self.dirty.take()
    }

    pub fn mark_full_dirty(&mut self) {
        self.dirty = Some(Rect::from_xywh(
            0.0,
            0.0,
            self.width as f32,
            self.height as f32,
        ));
    }

    fn mark_dirty_rect(&mut self, r: Rect) {
        self.dirty = Some(match self.dirty {
            Some(d) => d.union(r),
            None => r,
        });
    }

    pub fn clear(&mut self, color: Color) {
        for chunk in self.pixels.as_chunks_mut::<4>().0 {
            chunk[0] = color.r;
            chunk[1] = color.g;
            chunk[2] = color.b;
            chunk[3] = color.a;
        }
        self.mark_full_dirty();
    }

    /// Blends a pixel (unchecked coordinates must be in range).
    fn put_pixel_unchecked(&mut self, x: i32, y: i32, color: Color) {
        let idx = ((y as u32 * self.width + x as u32) * 4) as usize;
        let dst = Color {
            r: self.pixels[idx],
            g: self.pixels[idx + 1],
            b: self.pixels[idx + 2],
            a: self.pixels[idx + 3],
        };
        let out = color.blend_over(dst);
        self.pixels[idx] = out.r;
        self.pixels[idx + 1] = out.g;
        self.pixels[idx + 2] = out.b;
        self.pixels[idx + 3] = out.a;
    }

    pub fn put_pixel(&mut self, x: i32, y: i32, color: Color) {
        if x < 0 || y < 0 || x >= self.width as i32 || y >= self.height as i32 {
            return;
        }
        self.put_pixel_unchecked(x, y, color);
        self.mark_dirty_rect(Rect::from_xywh(x as f32, y as f32, 1.0, 1.0));
    }

    /// Fills an axis-aligned rectangle, clipped to `clip` and the buffer.
    pub fn fill_rect(&mut self, rect: Rect, color: Color, clip: Rect) {
        let r = rect.intersect(clip).intersect(Rect::from_xywh(
            0.0,
            0.0,
            self.width as f32,
            self.height as f32,
        ));
        if r.width() <= 0.0 || r.height() <= 0.0 {
            return;
        }
        let x0 = r.left().floor() as i32;
        let y0 = r.top().floor() as i32;
        let x1 = r.right().ceil() as i32;
        let y1 = r.bottom().ceil() as i32;
        for y in y0..y1 {
            for x in x0..x1 {
                self.put_pixel_unchecked(x, y, color);
            }
        }
        self.mark_dirty_rect(r);
    }

    /// Strokes the rectangle border with width `width` pixels.
    pub fn stroke_rect(&mut self, rect: Rect, color: Color, width: f32, clip: Rect) {
        if width <= 0.0 {
            return;
        }
        let w = width;
        self.fill_rect(
            Rect::from_xywh(rect.left(), rect.top(), rect.width(), w),
            color,
            clip,
        );
        self.fill_rect(
            Rect::from_xywh(rect.left(), rect.bottom() - w, rect.width(), w),
            color,
            clip,
        );
        self.fill_rect(
            Rect::from_xywh(rect.left(), rect.top(), w, rect.height()),
            color,
            clip,
        );
        self.fill_rect(
            Rect::from_xywh(rect.right() - w, rect.top(), w, rect.height()),
            color,
            clip,
        );
    }

    /// Filled rounded rectangle (simple coverage test).
    pub fn fill_rounded_rect(&mut self, rect: Rect, radius: f32, color: Color, clip: Rect) {
        let r = radius.max(0.0).min(rect.width().min(rect.height()) / 2.0);
        if r <= 0.5 {
            self.fill_rect(rect, color, clip);
            return;
        }
        let area = rect.intersect(clip).intersect(Rect::from_xywh(
            0.0,
            0.0,
            self.width as f32,
            self.height as f32,
        ));
        if area.width() <= 0.0 || area.height() <= 0.0 {
            return;
        }
        let x0 = area.left().floor() as i32;
        let y0 = area.top().floor() as i32;
        let x1 = area.right().ceil() as i32;
        let y1 = area.bottom().ceil() as i32;
        let left = rect.left();
        let top = rect.top();
        let right = rect.right();
        let bottom = rect.bottom();
        let rr = r * r;
        for y in y0..y1 {
            for x in x0..x1 {
                let cx = x as f32 + 0.5;
                let cy = y as f32 + 0.5;
                let inside =
                    if cx >= left + r && cx <= right - r && cy >= top + r && cy <= bottom - r {
                        true
                    } else if cx < left + r && cy < top + r {
                        let dx = cx - (left + r);
                        let dy = cy - (top + r);
                        dx * dx + dy * dy <= rr
                    } else if cx > right - r && cy < top + r {
                        let dx = cx - (right - r);
                        let dy = cy - (top + r);
                        dx * dx + dy * dy <= rr
                    } else if cx < left + r && cy > bottom - r {
                        let dx = cx - (left + r);
                        let dy = cy - (bottom - r);
                        dx * dx + dy * dy <= rr
                    } else if cx > right - r && cy > bottom - r {
                        let dx = cx - (right - r);
                        let dy = cy - (bottom - r);
                        dx * dx + dy * dy <= rr
                    } else {
                        cx >= left && cx < right && cy >= top && cy < bottom
                    };
                if inside {
                    self.put_pixel_unchecked(x, y, color);
                }
            }
        }
        self.mark_dirty_rect(area);
    }

    /// Draws a 1-pixel line (Bresenham's algorithm).
    pub fn line(&mut self, x0: i32, y0: i32, x1: i32, y1: i32, color: Color, clip: Rect) {
        let mut x0 = x0;
        let mut y0 = y0;
        let dx = (x1 - x0).abs();
        let sx = if x0 < x1 { 1 } else { -1 };
        let dy = -(y1 - y0).abs();
        let sy = if y0 < y1 { 1 } else { -1 };
        let mut err = dx + dy;
        loop {
            if clip.contains(sylumo_core::geometry::Point::new(x0 as f32, y0 as f32)) {
                self.put_pixel(x0, y0, color);
            }
            if x0 == x1 && y0 == y1 {
                break;
            }
            let e2 = 2 * err;
            if e2 >= dy {
                err += dy;
                x0 += sx;
            }
            if e2 <= dx {
                err += dx;
                y0 += sy;
            }
        }
    }

    /// Blits a 1-bit glyph-row mask into the buffer.
    pub fn blit_glyph_mask(
        &mut self,
        x: i32,
        y: i32,
        width: u32,
        height: u32,
        rows: &[u8],
        color: Color,
        clip: Rect,
    ) {
        for row in 0..height {
            let bits = rows.get(row as usize).copied().unwrap_or(0);
            for col in 0..width {
                if bits & (0x80 >> col) != 0 {
                    let px = x + col as i32;
                    let py = y + row as i32;
                    if clip.contains(sylumo_core::geometry::Point::new(px as f32, py as f32)) {
                        self.put_pixel(px, py, color);
                    }
                }
            }
        }
    }

    /// Creates a fully transparent offscreen layer (for overlays / popups).
    ///
    /// Draw into it, then composite through [`Framebuffer::blit_from`].
    pub fn offscreen(width: u32, height: u32) -> Self {
        Self::new(width, height)
    }

    /// Composites `src` onto `self` with the top-left at `(dx, dy)` (source-over blending, clipped to `clip` and to this buffer).
    ///
    /// Typical use: rasterize an overlay (menu, tooltip, toast) once into an [`offscreen`](Framebuffer::offscreen) layer, then blit it each frame without re-rasterizing.
    pub fn blit_from(&mut self, src: &Framebuffer, dx: i32, dy: i32, clip: Rect) {
        let full = Rect::from_xywh(0.0, 0.0, src.width as f32, src.height as f32);
        self.blit_region_from(src, full, dx, dy, clip, 255);
    }

    /// Like [`Framebuffer::blit_from`], but copies only `src_rect` (in `src` pixel coordinates) and scales its alpha by `opacity` (0-255).
    pub fn blit_region_from(
        &mut self,
        src: &Framebuffer,
        src_rect: Rect,
        dx: i32,
        dy: i32,
        clip: Rect,
        opacity: u8,
    ) {
        if opacity == 0 {
            return;
        }
        let sx0 = (src_rect.left().floor().max(0.0)) as i32;
        let sy0 = (src_rect.top().floor().max(0.0)) as i32;
        let sx1 = (src_rect.right().ceil() as i32).min(src.width as i32);
        let sy1 = (src_rect.bottom().ceil() as i32).min(src.height as i32);
        if sx1 <= sx0 || sy1 <= sy0 {
            return;
        }
        let dst_box = Rect::from_xywh(dx as f32, dy as f32, (sx1 - sx0) as f32, (sy1 - sy0) as f32)
            .intersect(clip)
            .intersect(Rect::from_xywh(
                0.0,
                0.0,
                self.width as f32,
                self.height as f32,
            ));
        if dst_box.width() <= 0.0 || dst_box.height() <= 0.0 {
            return;
        }
        let x0 = dst_box.left().floor() as i32;
        let y0 = dst_box.top().floor() as i32;
        let x1 = dst_box.right().ceil() as i32;
        let y1 = dst_box.bottom().ceil() as i32;
        for y in y0..y1 {
            let sy = sy0 + (y - dy);
            if sy < sy0 || sy >= sy1 {
                continue;
            }
            for x in x0..x1 {
                let sx = sx0 + (x - dx);
                if sx < sx0 || sx >= sx1 {
                    continue;
                }
                let si = ((sy as u32 * src.width + sx as u32) * 4) as usize;
                let a = src.pixels[si + 3];
                if a == 0 {
                    continue;
                }
                let a = if opacity == 255 {
                    a
                } else {
                    ((a as u32 * opacity as u32 + 127) / 255) as u8
                };
                let c = Color {
                    r: src.pixels[si],
                    g: src.pixels[si + 1],
                    b: src.pixels[si + 2],
                    a,
                };
                self.put_pixel_unchecked(x, y, c);
            }
        }
        self.mark_dirty_rect(dst_box);
    }

    /// Encodes as PNG (pure Rust, uncompressed deflate) and writes to `path`.
    pub fn write_png(&self, path: impl AsRef<Path>) -> Result<()> {
        let bytes = crate::gfx::png::encode_png(self.width, self.height, &self.pixels)?;
        std::fs::write(path, bytes)?;
        Ok(())
    }

    /// Builds a framebuffer from PNG bytes (requires `feature = "png"`).
    pub fn from_png(bytes: &[u8]) -> Result<Self> {
        let (w, h, pixels) = crate::gfx::png::decode_png(bytes)?;
        let mut fb = Self::new(w, h);
        fb.pixels.copy_from_slice(&pixels);
        Ok(fb)
    }

    /// Writes binary PPM (P6) without an external image crate.
    pub fn write_ppm(&self, path: impl AsRef<Path>) -> Result<()> {
        let mut f = File::create(path)?;
        writeln!(f, "P6\n{} {}\n255", self.width, self.height)?;
        for chunk in self.pixels.as_chunks::<4>().0 {
            f.write_all(&[chunk[0], chunk[1], chunk[2]])?;
        }
        Ok(())
    }

    /// Simple FNV-1a hash of the pixels for golden tests.
    pub fn pixel_hash(&self) -> u64 {
        let mut hash: u64 = 0xcbf29ce484222325;
        for b in &self.pixels {
            hash ^= u64::from(*b);
            hash = hash.wrapping_mul(0x100000001b3);
        }
        hash
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn blit_from_composites_overlay_with_clip() {
        let full = Rect::from_xywh(0.0, 0.0, 32.0, 32.0);
        let mut base = Framebuffer::new(32, 32);
        base.clear(Color::WHITE);
        let mut layer = Framebuffer::offscreen(8, 8);
        layer.fill_rect(
            Rect::from_xywh(0.0, 0.0, 4.0, 8.0),
            Color::from_rgb(255, 0, 0),
            Rect::from_xywh(0.0, 0.0, 8.0, 8.0),
        );
        base.blit_from(&layer, 10, 10, full);
        let px = |fb: &Framebuffer, x: usize, y: usize| {
            let i = (y * fb.width() as usize + x) * 4;
            [fb.pixels()[i], fb.pixels()[i + 1], fb.pixels()[i + 2]]
        };
        assert_eq!(px(&base, 11, 11), [255, 0, 0]); // Opaque region.
        assert_eq!(px(&base, 16, 11), [255, 255, 255]); // Transparent region is untouched.
        assert_eq!(px(&base, 9, 9), [255, 255, 255]); // Outside the layer.

        let mut clipped = Framebuffer::new(32, 32);
        clipped.clear(Color::WHITE);
        clipped.blit_from(&layer, 10, 10, Rect::from_xywh(12.0, 0.0, 32.0, 32.0));
        assert_eq!(px(&clipped, 11, 11), [255, 255, 255]);
        assert_eq!(px(&clipped, 12, 11), [255, 0, 0]);

        base.blit_from(&layer, -2, -2, full);
        base.blit_from(&layer, 30, 30, full);
        assert_eq!(px(&base, 0, 0), [255, 0, 0]);
        assert_eq!(px(&base, 31, 31), [255, 0, 0]);
    }

    #[test]
    fn blit_region_and_opacity() {
        let full = Rect::from_xywh(0.0, 0.0, 16.0, 16.0);
        let mut base = Framebuffer::new(16, 16);
        base.clear(Color::WHITE);
        let mut layer = Framebuffer::offscreen(4, 4);
        layer.fill_rect(full, Color::from_rgb(0, 0, 0), full);
        base.blit_region_from(&layer, Rect::from_xywh(1.0, 1.0, 2.0, 2.0), 5, 5, full, 128);
        let i = (5 * 16 + 5) * 4;
        let v = base.pixels()[i];
        assert!(v > 100 && v < 160, "half-blended black on white, got {v}");
        let j = (7 * 16 + 7) * 4;
        assert_eq!(base.pixels()[j], 255);
    }

    #[test]
    fn fill_and_hash_stable() {
        let mut fb = Framebuffer::new(16, 16);
        fb.clear(Color::WHITE);
        fb.fill_rect(
            Rect::from_xywh(2.0, 2.0, 4.0, 4.0),
            Color::from_rgb(255, 0, 0),
            Rect::from_xywh(0.0, 0.0, 16.0, 16.0),
        );
        let h1 = fb.pixel_hash();
        let h2 = fb.pixel_hash();
        assert_eq!(h1, h2);
    }
}
