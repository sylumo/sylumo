use crate::geometry::{Point, Size};

#[derive(Debug, Clone)]
pub struct WindowOptions {
    pub title: String,
    pub size: Size,
    /// Minimum logical size hint.
    pub min_size: Option<Size>,
    /// Maximum logical size hint.
    pub max_size: Option<Size>,
    pub resizable: bool,
    /// Show window decorations, including the title bar.
    pub decorated: bool,
    /// Keep the window above others. This is a platform hint.
    pub always_on_top: bool,
    /// Initial position in logical screen coordinates. `None` uses the OS default.
    pub position: Option<Point>,
    pub visible: bool,
    /// Optional RGBA8 icon as width, height, and pixels.
    pub icon_rgba: Option<(u32, u32, Vec<u8>)>,
    /// Fullscreen surface. Mobile builders default this to `true`; desktop ignores it.
    pub fullscreen: bool,
}

impl Default for WindowOptions {
    fn default() -> Self {
        Self {
            title: "sylumo".into(),
            size: Size::new(800.0, 600.0),
            min_size: Some(Size::new(200.0, 120.0)),
            max_size: None,
            resizable: true,
            decorated: true,
            always_on_top: false,
            position: None,
            visible: true,
            icon_rgba: None,
            fullscreen: false,
        }
    }
}

impl WindowOptions {
    /// Mobile window: fullscreen, no decorations, no minimum size.
    pub fn mobile(title: impl Into<String>) -> Self {
        Self {
            title: title.into(),
            decorated: false,
            min_size: None,
            fullscreen: true,
            ..Self::default()
        }
    }
}

impl WindowOptions {
    pub fn new(title: impl Into<String>) -> Self {
        Self {
            title: title.into(),
            ..Self::default()
        }
    }

    pub fn size(mut self, size: Size) -> Self {
        self.size = size;
        self
    }

    pub fn min_size(mut self, size: Size) -> Self {
        self.min_size = Some(size);
        self
    }

    pub fn max_size(mut self, size: Size) -> Self {
        self.max_size = Some(size);
        self
    }

    pub fn resizable(mut self, resizable: bool) -> Self {
        self.resizable = resizable;
        self
    }

    /// Sets whether the window shows decorations.
    pub fn decorated(mut self, decorated: bool) -> Self {
        self.decorated = decorated;
        self
    }

    pub fn always_on_top(mut self, on_top: bool) -> Self {
        self.always_on_top = on_top;
        self
    }

    pub fn position(mut self, pos: Point) -> Self {
        self.position = Some(pos);
        self
    }

    pub fn visible(mut self, visible: bool) -> Self {
        self.visible = visible;
        self
    }

    /// Sets the window icon from an RGBA8 buffer.
    pub fn icon_rgba(mut self, width: u32, height: u32, pixels: Vec<u8>) -> Self {
        self.icon_rgba = Some((width, height, pixels));
        self
    }

    pub fn fullscreen(mut self, fullscreen: bool) -> Self {
        self.fullscreen = fullscreen;
        self
    }
}
