use crate::gfx::Framebuffer;
use crate::text::{Font, TextRun};
use sylumo_core::color::Color;
use sylumo_core::geometry::{Point, Rect};

#[derive(Debug, Clone)]
pub enum DrawCmd {
    FillRect {
        rect: Rect,
        color: Color,
    },
    StrokeRect {
        rect: Rect,
        color: Color,
        width: f32,
    },
    FillRoundedRect {
        rect: Rect,
        radius: f32,
        color: Color,
    },
    Line {
        a: Point,
        b: Point,
        color: Color,
    },
    Text {
        /// Position at the top-left of the glyph box, roughly on the baseline.
        pos: Point,
        /// Index of the run in the painter text store.
        run_id: usize,
        color: Color,
    },
    /// Direct RGBA image blit.
    Image {
        rect: Rect,
        image_id: usize,
    },
    /// Pushes a clip rectangle that intersects the current clip.
    ClipPush(Rect),
    ClipPop,
}

/// Raw RGBA image stored for painting.
#[derive(Debug, Clone)]
pub struct ImageData {
    pub width: u32,
    pub height: u32,
    pub pixels: Vec<u8>,
}

pub struct Painter {
    cmds: Vec<DrawCmd>,
    texts: Vec<TextRun>,
    images: Vec<ImageData>,
    clip_stack: Vec<Rect>,
    translate: Point,
}

impl Default for Painter {
    fn default() -> Self {
        Self::new()
    }
}

impl Painter {
    pub fn new() -> Self {
        Self {
            cmds: Vec::new(),
            texts: Vec::new(),
            images: Vec::new(),
            clip_stack: Vec::new(),
            translate: Point::ZERO,
        }
    }

    /// Clears the painter for reuse and keeps allocated capacity.
    pub fn clear(&mut self) {
        self.cmds.clear();
        self.texts.clear();
        self.images.clear();
        self.clip_stack.clear();
        self.translate = Point::ZERO;
    }

    pub fn translation(&self) -> Point {
        self.translate
    }

    pub fn translate(&mut self, dx: f32, dy: f32) {
        self.translate = self.translate.translate(dx, dy);
    }

    pub fn set_translation(&mut self, p: Point) {
        self.translate = p;
    }

    fn map_rect(&self, r: Rect) -> Rect {
        r.translate(self.translate.x, self.translate.y)
    }

    fn map_point(&self, p: Point) -> Point {
        p.offset(self.translate)
    }

    pub fn fill_rect(&mut self, rect: Rect, color: Color) {
        self.cmds.push(DrawCmd::FillRect {
            rect: self.map_rect(rect),
            color,
        });
    }

    pub fn stroke_rect(&mut self, rect: Rect, color: Color, width: f32) {
        self.cmds.push(DrawCmd::StrokeRect {
            rect: self.map_rect(rect),
            color,
            width,
        });
    }

    pub fn fill_rounded_rect(&mut self, rect: Rect, radius: f32, color: Color) {
        self.cmds.push(DrawCmd::FillRoundedRect {
            rect: self.map_rect(rect),
            radius,
            color,
        });
    }

    pub fn line(&mut self, a: Point, b: Point, color: Color) {
        self.cmds.push(DrawCmd::Line {
            a: self.map_point(a),
            b: self.map_point(b),
            color,
        });
    }

    pub fn text(&mut self, pos: Point, run: TextRun, color: Color) {
        let run_id = self.texts.len();
        self.texts.push(run);
        self.cmds.push(DrawCmd::Text {
            pos: self.map_point(pos),
            run_id,
            color,
        });
    }

    pub fn image(&mut self, rect: Rect, data: ImageData) {
        let image_id = self.images.len();
        self.images.push(data);
        self.cmds.push(DrawCmd::Image {
            rect: self.map_rect(rect),
            image_id,
        });
    }

    pub fn clip_push(&mut self, rect: Rect) {
        let mapped = self.map_rect(rect);
        let next = match self.clip_stack.last() {
            Some(top) => top.intersect(mapped),
            None => mapped,
        };
        self.clip_stack.push(next);
        self.cmds.push(DrawCmd::ClipPush(mapped));
    }

    pub fn clip_pop(&mut self) {
        self.clip_stack.pop();
        self.cmds.push(DrawCmd::ClipPop);
    }

    /// Current visible region in painter-local coordinates. This is the intersection of active clips, without the current translation.
    /// When no clip is active, the result is effectively unbounded. Virtualized widgets use it to paint only visible content.
    pub fn visible_rect(&self) -> Rect {
        match self.clip_stack.last() {
            Some(c) => c.translate(-self.translate.x, -self.translate.y),
            None => Rect::from_xywh(-1.0e9, -1.0e9, 2.0e9, 2.0e9),
        }
    }

    pub fn commands(&self) -> &[DrawCmd] {
        &self.cmds
    }

    /// Rasterizes into the framebuffer at one logical pixel per physical pixel.
    pub fn rasterize(&self, fb: &mut Framebuffer, font: &Font) {
        self.rasterize_scaled(fb, font, 1.0);
    }

    /// Rasterizes into a physical-pixel framebuffer.
    ///
    /// Commands are stored in logical coordinates. Each coordinate, stroke width, corner radius, and clip is multiplied by `dpi`.
    /// Text is rasterized at `px_for_scale(run.scale) * dpi` pixels so glyphs stay sharp instead of being bitmap-scaled.
    pub fn rasterize_scaled(&self, fb: &mut Framebuffer, font: &Font, dpi: f32) {
        let dpi = if dpi.is_finite() && dpi > 0.0 {
            dpi
        } else {
            1.0
        };
        let sr = |r: Rect| {
            if dpi == 1.0 {
                r
            } else {
                Rect::from_xywh(
                    r.left() * dpi,
                    r.top() * dpi,
                    r.width() * dpi,
                    r.height() * dpi,
                )
            }
        };
        let full = Rect::from_xywh(0.0, 0.0, fb.width() as f32, fb.height() as f32);
        let mut clips = vec![full];
        for cmd in &self.cmds {
            let clip = *clips.last().unwrap_or(&full);
            match cmd {
                DrawCmd::FillRect { rect, color } => fb.fill_rect(sr(*rect), *color, clip),
                DrawCmd::StrokeRect { rect, color, width } => {
                    let w = if dpi == 1.0 || *width <= 0.0 {
                        *width
                    } else {
                        (*width * dpi).round().max(1.0)
                    };
                    fb.stroke_rect(sr(*rect), *color, w, clip)
                }
                DrawCmd::FillRoundedRect {
                    rect,
                    radius,
                    color,
                } => fb.fill_rounded_rect(sr(*rect), *radius * dpi, *color, clip),
                DrawCmd::Line { a, b, color } => {
                    let (ax, ay) = ((a.x * dpi).round() as i32, (a.y * dpi).round() as i32);
                    let (bx, by) = ((b.x * dpi).round() as i32, (b.y * dpi).round() as i32);
                    // A 1 logical-pixel line is `dpi` physical pixels thick.
                    let thick = dpi.round().max(1.0) as i32;
                    let horizontal = (bx - ax).abs() >= (by - ay).abs();
                    for k in 0..thick {
                        let o = k - (thick - 1) / 2;
                        if horizontal {
                            fb.line(ax, ay + o, bx, by + o, *color, clip);
                        } else {
                            fb.line(ax + o, ay, bx + o, by, *color, clip);
                        }
                    }
                }
                DrawCmd::Text { pos, run_id, color } => {
                    if let Some(run) = self.texts.get(*run_id) {
                        let p = Point::new(pos.x * dpi, pos.y * dpi);
                        font.draw_run_scaled(fb, p, run, *color, clip, dpi);
                    }
                }
                DrawCmd::Image { rect, image_id } => {
                    if let Some(img) = self.images.get(*image_id) {
                        blit_image(fb, sr(*rect), img, clip);
                    }
                }
                DrawCmd::ClipPush(r) => {
                    let next = clip.intersect(sr(*r));
                    clips.push(next);
                }
                DrawCmd::ClipPop => {
                    if clips.len() > 1 {
                        clips.pop();
                    }
                }
            }
        }
    }
}

fn blit_image(fb: &mut Framebuffer, dest: Rect, img: &ImageData, clip: Rect) {
    let area = dest.intersect(clip);
    if area.width() <= 0.0 || area.height() <= 0.0 {
        return;
    }
    let x0 = area.left().floor() as i32;
    let y0 = area.top().floor() as i32;
    let x1 = area.right().ceil() as i32;
    let y1 = area.bottom().ceil() as i32;
    for y in y0..y1 {
        for x in x0..x1 {
            let u = ((x as f32 - dest.left()) / dest.width() * img.width as f32) as i32;
            let v = ((y as f32 - dest.top()) / dest.height() * img.height as f32) as i32;
            if u < 0 || v < 0 || u >= img.width as i32 || v >= img.height as i32 {
                continue;
            }
            let i = ((v as u32 * img.width + u as u32) * 4) as usize;
            if i + 3 >= img.pixels.len() {
                continue;
            }
            let c = Color {
                r: img.pixels[i],
                g: img.pixels[i + 1],
                b: img.pixels[i + 2],
                a: img.pixels[i + 3],
            };
            fb.put_pixel(x, y, c);
        }
    }
}

pub struct PaintCx<'a> {
    pub theme: &'a sylumo_core::style::Theme,
    pub focus: Option<sylumo_core::util::WidgetId>,
    /// Physical pixels per logical pixel. `1.0` is 96 DPI.
    /// Widgets still paint in logical coordinates. [`Painter::rasterize_scaled`] maps them onto the physical framebuffer.
    pub scale: f32,
    /// Safe-area insets of the window, in logical pixels.
    pub safe_insets: sylumo_core::geometry::Insets,
    /// On-screen keyboard insets of the window, in logical pixels.
    pub ime_insets: sylumo_core::geometry::Insets,
}
