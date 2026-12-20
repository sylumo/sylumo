use std::path::PathBuf;
use sylumo_core::error::Result;
use sylumo_core::geometry::{Insets, Point, Scale, Size};
use sylumo_core::style::Cursor;
use sylumo_core::util::WidgetId;
use sylumo_core::window::WindowOptions;
use sylumo_draw::gfx::Framebuffer;
use sylumo_ui::event::Event;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct WindowHandle(pub u64);

/// Windowing and present backend for a platform.
pub trait Platform {
    fn create_window(&mut self, opts: &WindowOptions) -> Result<WindowHandle>;

    fn destroy_window(&mut self, window: WindowHandle);

    /// Polls pending events without blocking.
    fn poll_events(&mut self) -> Vec<Event>;

    /// Blocks until an event arrives or `timeout_ms` elapses (`None` waits almost forever).
    fn wait_events(&mut self, timeout_ms: Option<u64>) -> Vec<Event>;

    /// Like [`Platform::poll_events`], but tags each event with the window it belongs to.
    /// `None` means "unknown / primary window".
    /// Multi-window backends override this; the default omits tags.
    fn poll_window_events(&mut self) -> Vec<(Option<WindowHandle>, Event)> {
        self.poll_events().into_iter().map(|e| (None, e)).collect()
    }

    /// Like [`Platform::wait_events`], but tags events with windows (see [`Platform::poll_window_events`]).
    fn wait_window_events(
        &mut self,
        timeout_ms: Option<u64>,
    ) -> Vec<(Option<WindowHandle>, Event)> {
        self.wait_events(timeout_ms)
            .into_iter()
            .map(|e| (None, e))
            .collect()
    }

    fn set_title(&mut self, window: WindowHandle, title: &str);

    /// Sets the window size in logical units.
    fn set_size(&mut self, window: WindowHandle, size: Size);

    fn present(&mut self, window: WindowHandle, fb: &Framebuffer) -> Result<()>;

    fn request_redraw(&mut self, window: WindowHandle);

    /// Logical size of the window content area.
    fn size(&self, window: WindowHandle) -> Size;

    /// DPI scale for the window (1.0 = 96 DPI).
    fn scale(&self, _window: WindowHandle) -> Scale {
        Scale::new(1.0)
    }

    /// Whether this backend speaks **logical** coordinates and expects a **physical-pixel** framebuffer in [`Platform::present`].
    ///
    /// When `true`, `size()`, resize events, and pointer positions are logical (`native / scale`), and `present` receives a framebuffer of `size * scale` (X11 and Win32 blit it 1:1 onto client pixels; Wayland sets `wl_surface.buffer_scale`; macOS draws it into a view-point rectangle so Core Graphics maps it onto the Retina backing).
    /// `Application` then renders at [`Platform::scale`].
    /// When `false` (the default for custom backends), rendering stays 1:1 at scale 1.0 so nothing is clipped or mis-sized.
    fn physical_framebuffer(&self) -> bool {
        false
    }

    fn focus_window(&mut self, _window: WindowHandle) {}

    fn set_cursor(&mut self, _window: WindowHandle, _cursor: Cursor) {}

    /// IME candidate-window position in logical coordinates.
    fn set_ime_position(&mut self, _window: WindowHandle, _pos: Point) {}

    /// Optional clipboard fetch (CLIPBOARD / general pasteboard).
    fn clipboard_get(&mut self) -> Option<String> {
        None
    }

    fn clipboard_set(&mut self, _text: &str) {}

    /// Primary selection fetch (X11/Wayland); defaults to the clipboard.
    fn primary_get(&mut self) -> Option<String> {
        self.clipboard_get()
    }

    fn primary_set(&mut self, text: &str) {
        self.clipboard_set(text);
    }

    /// Remembers the widget that should receive an asynchronous file-dialog result.
    /// Desktop backends can ignore this; mobile pickers complete later.
    fn note_file_widget(&mut self, _widget: WidgetId) {}

    /// OS open-file dialog; `None` if cancelled or unsupported.
    fn open_file_dialog(&mut self, _window: WindowHandle) -> Option<PathBuf> {
        None
    }

    /// OS folder-picker dialog; `None` if cancelled or unsupported (the default).
    ///
    /// Linux backends (X11 / Wayland) implement this via `zenity` / `kdialog`, Win32 via `SHBrowseForFolderW`, and macOS via `NSOpenPanel` (`canChooseDirectories`).
    fn open_folder_dialog(&mut self, _window: WindowHandle) -> Option<PathBuf> {
        None
    }

    fn save_file_dialog(&mut self, _window: WindowHandle, _suggested: &str) -> Option<PathBuf> {
        None
    }

    fn prefers_dark(&self) -> bool {
        false
    }

    /// Safe-area insets in logical pixels (notch, home indicator, system bars). Desktop returns zero.
    fn safe_insets(&self, _window: WindowHandle) -> Insets {
        Insets::ZERO
    }

    /// On-screen keyboard insets in logical pixels. Desktop returns zero.
    fn ime_insets(&self, _window: WindowHandle) -> Insets {
        Insets::ZERO
    }

    /// Shows the software keyboard. Desktop is a no-op.
    fn show_soft_keyboard(&mut self, _window: WindowHandle) {}

    /// Hides the software keyboard. Desktop is a no-op.
    fn hide_soft_keyboard(&mut self, _window: WindowHandle) {}

    /// Keeps the screen awake while `on` is true. Desktop is a no-op.
    fn set_keep_screen_on(&mut self, _window: WindowHandle, _on: bool) {}

    /// Opens `url` in the system browser. Returns `false` when unsupported.
    fn open_url(&mut self, _url: &str) -> bool {
        false
    }

    /// Optional haptic pulse. Desktop is a no-op.
    fn vibrate(&mut self, _ms: u32) {}

    /// Whether the platform asks to reduce animation. Defaults to `false`.
    fn prefers_reduced_motion(&self) -> bool {
        false
    }

    /// Writable path for the JSON accessibility dump. Desktop uses the process snapshot path instead.
    fn a11y_dump_path(&self) -> Option<PathBuf> {
        None
    }

    /// Publishes accessibility after a frame. Desktop is a no-op. Phone backends
    /// also rebuild TalkBack / VoiceOver nodes from the JSON dump written just before.
    fn publish_a11y_label(&mut self, _label: &str) {}
}
