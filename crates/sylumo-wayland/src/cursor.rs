//! Built-in cursor images for `wl_pointer.set_cursor` (no libwayland-cursor, no theme files).
//!
//! Each cursor is described by an "inside" predicate on a 24*24 logical grid and rasterized to premultiplied ARGB8888 at the requested integer scale.
//! The outline is obtained by testing the predicate one logical pixel around each pixel, so shapes stay crisp at any scale.

use sylumo_core::style::Cursor;

/// Logical side length of each cursor image.
pub const CURSOR_SIZE: u32 = 24;

/// Every cursor we can draw, in buffer-slot order.
pub const ALL: [Cursor; 6] = [
    Cursor::Default,
    Cursor::Text,
    Cursor::Pointer,
    Cursor::ResizeEw,
    Cursor::ResizeNs,
    Cursor::NotAllowed,
];

/// Slot of `c` in [`ALL`].
pub fn slot(c: Cursor) -> usize {
    ALL.iter().position(|a| *a == c).unwrap_or(0)
}

pub fn hotspot(c: Cursor) -> (i32, i32) {
    match c {
        Cursor::Default => (1, 1),
        Cursor::Pointer => (8, 2),
        _ => (12, 12),
    }
}

const BLACK: u32 = 0xFF00_0000;
const WHITE: u32 = 0xFFFF_FFFF;
const RED: u32 = 0xFFD0_3030;

fn rect(x: f32, y: f32, x0: f32, y0: f32, x1: f32, y1: f32) -> bool {
    x >= x0 && x < x1 && y >= y0 && y < y1
}

/// Even-odd point-in-polygon test.
fn poly(x: f32, y: f32, pts: &[(f32, f32)]) -> bool {
    let mut inside = false;
    let mut j = pts.len() - 1;
    for i in 0..pts.len() {
        let (xi, yi) = pts[i];
        let (xj, yj) = pts[j];
        if (yi > y) != (yj > y) && x < (xj - xi) * (y - yi) / (yj - yi) + xi {
            inside = !inside;
        }
        j = i;
    }
    inside
}

/// Triangle (arrowheads of the resize cursors).
fn tri(x: f32, y: f32, a: (f32, f32), b: (f32, f32), c: (f32, f32)) -> bool {
    poly(x, y, &[a, b, c])
}

/// Whether logical point `(x, y)` lies inside the shape of `c`.
fn shape(c: Cursor, x: f32, y: f32) -> bool {
    match c {
        Cursor::Default => poly(
            x,
            y,
            &[
                (1.0, 1.0),
                (1.0, 17.0),
                (5.0, 13.0),
                (8.0, 19.5),
                (10.5, 18.5),
                (7.5, 12.5),
                (13.0, 12.5),
            ],
        ),
        Cursor::Text => {
            rect(x, y, 11.0, 4.0, 13.0, 20.0)
                || rect(x, y, 8.0, 4.0, 16.0, 6.0)
                || rect(x, y, 8.0, 18.0, 16.0, 20.0)
        }
        Cursor::Pointer => {
            rect(x, y, 7.0, 2.0, 10.0, 12.0) // index finger
                || rect(x, y, 4.0, 11.0, 19.0, 20.0) // palm
                || rect(x, y, 10.0, 8.0, 13.0, 12.0) // middle-finger joint
                || rect(x, y, 13.0, 9.0, 16.0, 12.0) // ring-finger joint
                || rect(x, y, 16.0, 10.0, 19.0, 12.0) // little-finger joint
        }
        Cursor::ResizeEw => ew(x, y),
        Cursor::ResizeNs => ew(y, x),
        Cursor::NotAllowed => {
            let (dx, dy) = (x - 12.0, y - 12.0);
            let r2 = dx * dx + dy * dy;
            let ring = (7.0 * 7.0..=10.0 * 10.0).contains(&r2);
            let bar = (dx + dy).abs() <= 1.6 && r2 <= 10.0 * 10.0;
            ring || bar
        }
    }
}

/// Horizontal double arrow (the vertical one swaps the axes).
fn ew(x: f32, y: f32) -> bool {
    rect(x, y, 6.0, 11.0, 18.0, 13.0)
        || tri(x, y, (2.0, 12.0), (7.0, 7.0), (7.0, 17.0))
        || tri(x, y, (22.0, 12.0), (17.0, 7.0), (17.0, 17.0))
}

fn colors(c: Cursor) -> (u32, u32) {
    match c {
        Cursor::Text => (BLACK, WHITE),
        Cursor::NotAllowed => (RED, WHITE),
        _ => (WHITE, BLACK),
    }
}

/// Rasterizes `c` at integer `scale`: `(24·scale)²` pixels, premultiplied
/// ARGB8888 (little-endian words), row-major.
pub fn render(c: Cursor, scale: u32) -> Vec<u8> {
    let scale = scale.max(1);
    let n = (CURSOR_SIZE * scale) as usize;
    let (fill, outline) = colors(c);
    let mut out = Vec::with_capacity(n * n * 4);
    const PROBES: [(f32, f32); 8] = [
        (-1.0, 0.0),
        (1.0, 0.0),
        (0.0, -1.0),
        (0.0, 1.0),
        (-0.7, -0.7),
        (0.7, -0.7),
        (-0.7, 0.7),
        (0.7, 0.7),
    ];
    for py in 0..n {
        for px in 0..n {
            let x = (px as f32 + 0.5) / scale as f32;
            let y = (py as f32 + 0.5) / scale as f32;
            let argb = if shape(c, x, y) {
                fill
            } else if PROBES.iter().any(|(dx, dy)| shape(c, x + dx, y + dy)) {
                outline
            } else {
                0
            };
            out.extend_from_slice(&argb.to_le_bytes());
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn px(buf: &[u8], n: usize, x: usize, y: usize) -> u32 {
        let i = (y * n + x) * 4;
        u32::from_le_bytes([buf[i], buf[i + 1], buf[i + 2], buf[i + 3]])
    }

    #[test]
    fn every_cursor_renders_visible_pixels_at_hotspot_area() {
        for (scale, c) in [1u32, 2]
            .into_iter()
            .flat_map(|s| ALL.iter().map(move |c| (s, *c)))
        {
            let buf = render(c, scale);
            let n = (CURSOR_SIZE * scale) as usize;
            assert_eq!(buf.len(), n * n * 4);
            let opaque = buf.chunks(4).filter(|p| p[3] == 255).count();
            assert!(opaque > 20, "{c:?}@{scale} drew only {opaque} pixels");
            assert!(slot(c) < ALL.len());
        }
    }

    #[test]
    fn arrow_tip_is_filled_and_corner_transparent() {
        let buf = render(Cursor::Default, 1);
        let n = CURSOR_SIZE as usize;
        assert_eq!(px(&buf, n, 2, 4), WHITE);
        assert_eq!(px(&buf, n, 23, 23), 0);
        assert_eq!(px(&buf, n, 0, 5), BLACK);
    }

    #[test]
    fn hotspots_stay_inside_the_image() {
        for c in ALL {
            let (x, y) = hotspot(c);
            assert!((0..CURSOR_SIZE as i32).contains(&x) && (0..CURSOR_SIZE as i32).contains(&y));
        }
    }
}
