use crate::event::{Event, EventCx, EventResult};
use crate::paint::{ImageData, PaintCx, Painter};
use crate::widget::Widget;
use crate::widget::basics::next_id;
use crate::widget::semantics::{Role, Semantics};
use sylumo_core::geometry::{Rect, Size};
use sylumo_core::util::WidgetId;
use sylumo_draw::layout::{Constraints, LayoutCx};

pub struct Image {
    id: WidgetId,
    data: ImageData,
    bounds: Rect,
}

impl Image {
    pub fn rgba(width: u32, height: u32, pixels: Vec<u8>) -> Self {
        Self {
            id: next_id(),
            data: ImageData {
                width,
                height,
                pixels,
            },
            bounds: Rect::ZERO,
        }
    }
}

impl Image {
    /// Decode a PNG. Requires `feature = "png"` and links the system libpng.
    pub fn png(bytes: &[u8]) -> sylumo_core::error::Result<Self> {
        let (w, h, px) = sylumo_draw::gfx::decode_png(bytes)?;
        Ok(Self::rgba(w, h, px))
    }

    /// Decode a JPEG. Requires `feature = "jpeg"` and links the system libjpeg / libjpeg-turbo.
    /// Grayscale is expanded; CMYK is rejected.
    pub fn jpeg(bytes: &[u8]) -> sylumo_core::error::Result<Self> {
        let (w, h, px) = sylumo_draw::gfx::decode_jpeg(bytes)?;
        Ok(Self::rgba(w, h, px))
    }

    /// Decode PNG or JPEG, choosing by file signature.
    pub fn decode(bytes: &[u8]) -> sylumo_core::error::Result<Self> {
        if sylumo_draw::gfx::is_jpeg(bytes) {
            Self::jpeg(bytes)
        } else {
            Self::png(bytes)
        }
    }
}

impl Widget for Image {
    fn id(&self) -> WidgetId {
        self.id
    }

    fn layout(&mut self, cx: &mut LayoutCx<'_>, constraints: Constraints) -> Size {
        let size =
            constraints.constrain(Size::new(self.data.width as f32, self.data.height as f32));
        self.bounds = Rect::new(cx.origin, size);
        size
    }

    fn paint(&self, _cx: &PaintCx<'_>, painter: &mut Painter) {
        painter.image(self.bounds, self.data.clone());
    }

    fn event(&mut self, _cx: &mut EventCx<'_>, _event: &Event) -> EventResult {
        EventResult::Ignored
    }

    fn bounds(&self) -> Rect {
        self.bounds
    }

    fn semantics(&self) -> Option<Semantics> {
        Some(Semantics::new(Role::Image, "image"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn jpeg_and_decode_reject_garbage() {
        assert!(Image::jpeg(b"nope").is_err());
        assert!(Image::decode(b"nope").is_err());
    }
}
