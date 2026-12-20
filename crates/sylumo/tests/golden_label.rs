//! Golden snapshot: paint a `Label` headlessly and check that pixel and PPM hashes stay stable.

use sylumo::Application;
use sylumo::geometry::Size;
use sylumo::style::Theme;
use sylumo::widget::Label;

fn fnv(bytes: &[u8]) -> u64 {
    let mut h: u64 = 0xcbf29ce484222325;
    for b in bytes {
        h ^= u64::from(*b);
        h = h.wrapping_mul(0x100000001b3);
    }
    h
}

fn render(dpi: f32) -> sylumo::gfx::Framebuffer {
    let theme = Theme::util_light();
    let mut label = Label::new("Hello, sylumo - Привет");
    Application::render_once_scaled(&theme, Size::new(240.0, 32.0), dpi, &mut label)
        .expect("render_once_scaled")
}

#[test]
fn label_render_is_deterministic_and_ppm_roundtrips() {
    let a = render(1.0);
    let b = render(1.0);
    assert_eq!((a.width(), a.height()), (240, 32));
    assert_eq!(a.pixel_hash(), b.pixel_hash(), "same input => same pixels");

    let theme = Theme::util_light();
    let mut blank = sylumo::gfx::Framebuffer::new(240, 32);
    blank.clear(theme.background);
    assert_ne!(a.pixel_hash(), blank.pixel_hash(), "label painted glyphs");

    let dir = std::env::temp_dir().join(format!("sylumo-golden-label-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let p1 = dir.join("a.ppm");
    let p2 = dir.join("b.ppm");
    a.write_ppm(&p1).unwrap();
    b.write_ppm(&p2).unwrap();
    let (b1, b2) = (std::fs::read(&p1).unwrap(), std::fs::read(&p2).unwrap());
    let header = b"P6\n240 32\n255\n";
    assert!(b1.starts_with(header));
    assert_eq!(b1.len(), header.len() + 240 * 32 * 3);
    assert_eq!(fnv(&b1), fnv(&b2), "PPM hash is stable");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn label_hidpi_framebuffer_is_physical_and_deterministic() {
    let x1 = render(1.0);
    let x2a = render(2.0);
    let x2b = render(2.0);
    assert_eq!((x2a.width(), x2a.height()), (480, 64), "fb = logical * dpi");
    assert_eq!(x2a.pixel_hash(), x2b.pixel_hash());
    assert_ne!(x1.pixel_hash(), x2a.pixel_hash());

    let ink = |fb: &sylumo::gfx::Framebuffer| {
        let bg = [fb.pixels()[0], fb.pixels()[1], fb.pixels()[2]];
        let w = fb.width() as usize;
        let (mut maxx, mut maxy) = (0usize, 0usize);
        for (i, px) in fb.pixels().as_chunks::<4>().0.iter().enumerate() {
            if px[..3] != bg {
                maxx = maxx.max(i % w);
                maxy = maxy.max(i / w);
            }
        }
        (maxx, maxy)
    };
    let (ax, ay) = ink(&x1);
    let (bx, by) = ink(&x2a);
    assert!(bx as f32 > ax as f32 * 1.6, "ink width {ax} -> {bx}");
    assert!(by as f32 > ay as f32 * 1.6, "ink height {ay} -> {by}");
}
