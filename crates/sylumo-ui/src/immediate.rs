//! Immediate-mode drawing helper on top of retained painting.
//!
//! Useful for tools, debug overlays, and prototypes that do not build a full widget tree.

use crate::paint::Painter;
use sylumo_core::color::Color;
use sylumo_core::geometry::{Point, Rect, Size};
use sylumo_core::style::Theme;
use sylumo_draw::gfx::Framebuffer;
use sylumo_draw::text::{Font, TextRun};

/// Immediate-mode drawing context for one frame.
pub struct Immediate<'a> {
    painter: &'a mut Painter,
    theme: &'a Theme,
    mouse: Point,
    mouse_down: bool,
    mouse_clicked: bool,
    /// Cursor-id stack used to keep `#id` values unique within a frame.
    id_stack: Vec<u64>,
    hot: Option<u64>,
    active: Option<u64>,
}

impl<'a> Immediate<'a> {
    pub fn begin(
        painter: &'a mut Painter,
        theme: &'a Theme,
        mouse: Point,
        mouse_down: bool,
        mouse_clicked: bool,
        hot: Option<u64>,
        active: Option<u64>,
    ) -> Self {
        Self {
            painter,
            theme,
            mouse,
            mouse_down,
            mouse_clicked,
            id_stack: Vec::new(),
            hot,
            active,
        }
    }

    pub fn id(label: &str) -> u64 {
        let mut h: u64 = 0xcbf29ce484222325;
        for b in label.as_bytes() {
            h ^= u64::from(*b);
            h = h.wrapping_mul(0x100000001b3);
        }
        h
    }

    fn region_id(&self, base: u64) -> u64 {
        self.id_stack.last().copied().unwrap_or(0) ^ base
    }

    pub fn push_id(&mut self, label: &str) {
        self.id_stack.push(Self::id(label));
    }

    pub fn pop_id(&mut self) {
        self.id_stack.pop();
    }

    pub fn fill_rect(&mut self, rect: Rect, color: Color) {
        self.painter.fill_rect(rect, color);
    }

    pub fn label(&mut self, pos: Point, text: &str, color: Color) {
        self.painter.text(pos, TextRun::new(text, 1.0), color);
    }

    /// Immediate button. Returns true if it was clicked on this frame.
    pub fn button(&mut self, rect: Rect, label: &str) -> bool {
        let id = self.region_id(Self::id(label));
        let hovered = rect.contains(self.mouse);
        if hovered {
            self.hot = Some(id);
        }
        let mut clicked = false;
        if hovered && self.mouse_clicked {
            self.active = Some(id);
            clicked = true;
        }
        let mut bg = self.theme.accent;
        if self.active == Some(id) {
            bg = Color::from_rgb(
                bg.r.saturating_sub(30),
                bg.g.saturating_sub(30),
                bg.b.saturating_sub(30),
            );
        } else if hovered {
            bg = Color::from_rgb(
                bg.r.saturating_add(20),
                bg.g.saturating_add(20),
                bg.b.saturating_add(20),
            );
        }
        self.painter.fill_rounded_rect(rect, 4.0, bg);
        let font = Font::new();
        let m = font.measure_line(label, 1.0);
        self.painter.text(
            Point::new(
                rect.left() + (rect.width() - m.width) / 2.0,
                rect.top() + (rect.height() - m.height) / 2.0,
            ),
            TextRun::new(label, 1.0),
            Color::WHITE,
        );
        clicked
    }

    /// Slider over the range `[0, 1]`. Returns the updated value.
    pub fn slider(&mut self, rect: Rect, value: f32, id_label: &str) -> f32 {
        let id = self.region_id(Self::id(id_label));
        let mut v = value.clamp(0.0, 1.0);
        let hovered = rect.contains(self.mouse);
        if hovered {
            self.hot = Some(id);
        }
        if (hovered && self.mouse_down) || self.active == Some(id) {
            self.active = Some(id);
            v = ((self.mouse.x - rect.left()) / rect.width().max(1.0)).clamp(0.0, 1.0);
        }
        if !self.mouse_down && self.active == Some(id) {
            self.active = None;
        }
        let mid_y = rect.top() + rect.height() / 2.0;
        self.painter.fill_rounded_rect(
            Rect::from_xywh(rect.left(), mid_y - 2.0, rect.width(), 4.0),
            2.0,
            self.theme.fg_muted,
        );
        self.painter.fill_rounded_rect(
            Rect::from_xywh(rect.left(), mid_y - 2.0, rect.width() * v, 4.0),
            2.0,
            self.theme.accent,
        );
        let kx = rect.left() + rect.width() * v - 6.0;
        self.painter.fill_rounded_rect(
            Rect::from_xywh(kx, mid_y - 6.0, 12.0, 12.0),
            6.0,
            self.theme.bg_elevated,
        );
        v
    }

    /// Finishes the frame and returns hot and active ids for the next frame.
    pub fn end(self) -> (Option<u64>, Option<u64>) {
        let active = if self.mouse_down { self.active } else { None };
        (self.hot, active)
    }
}

/// Headless helper that paints one immediate frame into a framebuffer.
pub fn render_immediate_frame(
    theme: &Theme,
    size: Size,
    mouse: Point,
    mouse_down: bool,
    mouse_clicked: bool,
    hot: &mut Option<u64>,
    active: &mut Option<u64>,
    mut build: impl FnMut(&mut Immediate<'_>),
) -> Framebuffer {
    let mut fb = Framebuffer::new(size.width.max(1.0) as u32, size.height.max(1.0) as u32);
    fb.clear(theme.background);
    let mut painter = Painter::new();
    {
        let mut im = Immediate::begin(
            &mut painter,
            theme,
            mouse,
            mouse_down,
            mouse_clicked,
            *hot,
            *active,
        );
        build(&mut im);
        let (h, a) = im.end();
        *hot = h;
        *active = a;
    }
    painter.rasterize(&mut fb, &Font::new());
    fb
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn button_click() {
        let theme = Theme::util_light();
        let mut hot = None;
        let mut active = None;
        let mut clicked = false;
        let _fb = render_immediate_frame(
            &theme,
            Size::new(200.0, 100.0),
            Point::new(50.0, 30.0),
            true,
            true,
            &mut hot,
            &mut active,
            |im| {
                clicked = im.button(Rect::from_xywh(10.0, 10.0, 80.0, 28.0), "OK");
            },
        );
        assert!(clicked);
    }
}
