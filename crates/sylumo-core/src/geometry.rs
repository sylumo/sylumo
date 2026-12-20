//! Logical geometry: points, sizes, rectangles, insets, and DPI scale.

/// Two-dimensional point in logical coordinates (`f32`).
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Point {
    pub x: f32,
    pub y: f32,
}

impl Point {
    pub const ZERO: Self = Self { x: 0.0, y: 0.0 };

    pub const fn new(x: f32, y: f32) -> Self {
        Self { x, y }
    }

    pub fn translate(self, dx: f32, dy: f32) -> Self {
        Self {
            x: self.x + dx,
            y: self.y + dy,
        }
    }

    pub fn offset(self, other: Point) -> Self {
        self.translate(other.x, other.y)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Size {
    pub width: f32,
    pub height: f32,
}

impl Size {
    pub const ZERO: Self = Self {
        width: 0.0,
        height: 0.0,
    };

    pub const fn new(width: f32, height: f32) -> Self {
        Self { width, height }
    }

    /// Clamps each axis independently to `[min, max]`.
    pub fn clamp(self, min: Size, max: Size) -> Self {
        Self {
            width: self.width.clamp(min.width, max.width),
            height: self.height.clamp(min.height, max.height),
        }
    }

    pub fn max(self, other: Size) -> Self {
        Self {
            width: self.width.max(other.width),
            height: self.height.max(other.height),
        }
    }

    pub fn min(self, other: Size) -> Self {
        Self {
            width: self.width.min(other.width),
            height: self.height.min(other.height),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Rect {
    /// Origin at the top-left corner in screen space.
    pub origin: Point,
    pub size: Size,
}

impl Rect {
    pub const ZERO: Self = Self {
        origin: Point::ZERO,
        size: Size::ZERO,
    };

    pub const fn new(origin: Point, size: Size) -> Self {
        Self { origin, size }
    }

    pub const fn from_xywh(x: f32, y: f32, width: f32, height: f32) -> Self {
        Self {
            origin: Point::new(x, y),
            size: Size::new(width, height),
        }
    }

    pub fn left(self) -> f32 {
        self.origin.x
    }

    pub fn top(self) -> f32 {
        self.origin.y
    }

    pub fn right(self) -> f32 {
        self.origin.x + self.size.width
    }

    pub fn bottom(self) -> f32 {
        self.origin.y + self.size.height
    }

    pub fn width(self) -> f32 {
        self.size.width
    }

    pub fn height(self) -> f32 {
        self.size.height
    }

    /// Returns whether `p` is inside this rectangle. Left and top edges are inclusive; right and bottom are exclusive.
    pub fn contains(self, p: Point) -> bool {
        p.x >= self.left() && p.y >= self.top() && p.x < self.right() && p.y < self.bottom()
    }

    /// Returns the intersection, or an empty rectangle when there is none.
    pub fn intersect(self, other: Rect) -> Rect {
        let left = self.left().max(other.left());
        let top = self.top().max(other.top());
        let right = self.right().min(other.right());
        let bottom = self.bottom().min(other.bottom());
        if right <= left || bottom <= top {
            Rect::ZERO
        } else {
            Rect::from_xywh(left, top, right - left, bottom - top)
        }
    }

    /// Returns the bounding box that covers both rectangles. Empty rectangles are ignored.
    pub fn union(self, other: Rect) -> Rect {
        if self.size.width <= 0.0 || self.size.height <= 0.0 {
            return other;
        }
        if other.size.width <= 0.0 || other.size.height <= 0.0 {
            return self;
        }
        let left = self.left().min(other.left());
        let top = self.top().min(other.top());
        let right = self.right().max(other.right());
        let bottom = self.bottom().max(other.bottom());
        Rect::from_xywh(left, top, right - left, bottom - top)
    }

    /// Expands the rectangle by `amount` on every side.
    pub fn inflate(self, amount: f32) -> Rect {
        Rect::from_xywh(
            self.origin.x - amount,
            self.origin.y - amount,
            self.size.width + amount * 2.0,
            self.size.height + amount * 2.0,
        )
    }

    pub fn center(self) -> Point {
        Point::new(
            self.origin.x + self.size.width / 2.0,
            self.origin.y + self.size.height / 2.0,
        )
    }

    pub fn translate(self, dx: f32, dy: f32) -> Rect {
        Rect {
            origin: self.origin.translate(dx, dy),
            size: self.size,
        }
    }

    pub fn inset(self, insets: Insets) -> Rect {
        Rect::from_xywh(
            self.origin.x + insets.left,
            self.origin.y + insets.top,
            (self.size.width - insets.horizontal()).max(0.0),
            (self.size.height - insets.vertical()).max(0.0),
        )
    }
}

/// Edge insets used for padding or margin.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Insets {
    pub top: f32,
    pub right: f32,
    pub bottom: f32,
    pub left: f32,
}

impl Insets {
    pub const ZERO: Self = Self {
        top: 0.0,
        right: 0.0,
        bottom: 0.0,
        left: 0.0,
    };

    pub const fn all(v: f32) -> Self {
        Self {
            top: v,
            right: v,
            bottom: v,
            left: v,
        }
    }

    /// Builds symmetric insets with `horizontal` on left and right and `vertical` on top and bottom.
    pub const fn symmetric(horizontal: f32, vertical: f32) -> Self {
        Self {
            top: vertical,
            right: horizontal,
            bottom: vertical,
            left: horizontal,
        }
    }

    pub fn horizontal(self) -> f32 {
        self.left + self.right
    }

    pub fn vertical(self) -> f32 {
        self.top + self.bottom
    }
}

/// DPI scale factor between logical and physical pixels.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Scale {
    /// Physical pixels per logical pixel.
    pub dpi: f32,
}

impl Default for Scale {
    fn default() -> Self {
        Self { dpi: 1.0 }
    }
}

impl Scale {
    pub const fn new(dpi: f32) -> Self {
        Self { dpi }
    }

    /// Converts a logical length to physical pixels, rounded.
    pub fn to_physical(self, logical: f32) -> i32 {
        (logical * self.dpi).round() as i32
    }

    /// Converts a physical pixel length to logical units.
    pub fn to_logical(self, physical: i32) -> f32 {
        physical as f32 / self.dpi
    }

    /// Converts a logical size to physical pixels.
    pub fn size_to_physical(self, size: Size) -> (u32, u32) {
        (
            self.to_physical(size.width).max(0) as u32,
            self.to_physical(size.height).max(0) as u32,
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rect_contains_and_intersect() {
        let a = Rect::from_xywh(0.0, 0.0, 100.0, 50.0);
        assert!(a.contains(Point::new(10.0, 10.0)));
        assert!(!a.contains(Point::new(100.0, 10.0)));
        let b = Rect::from_xywh(80.0, 40.0, 40.0, 40.0);
        let i = a.intersect(b);
        assert_eq!(i, Rect::from_xywh(80.0, 40.0, 20.0, 10.0));
    }

    #[test]
    fn scale_roundtrip() {
        let s = Scale::new(2.0);
        assert_eq!(s.to_physical(10.5), 21);
        assert!((s.to_logical(21) - 10.5).abs() < f32::EPSILON);
    }
}
