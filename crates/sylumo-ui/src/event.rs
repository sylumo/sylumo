//! Input events, modifiers, and event-routing helpers.

use sylumo_core::geometry::{Insets, Point, Rect, Size};
use sylumo_core::style::Cursor;
use sylumo_core::util::WidgetId;

/// Stable identifier for a finger or stylus contact.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct TouchId(pub u64);

/// Application visibility reported by a mobile OS.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AppLifecycle {
    Active,
    Inactive,
    Background,
    Foreground,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum MouseButton {
    Left,
    Middle,
    Right,
    Other(u8),
}

/// Logical keyboard codes mapped from the OS in `sys/`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum KeyCode {
    /// Character key. Lowercase Latin letters are used when available.
    Char(char),
    Escape,
    Enter,
    Tab,
    Backspace,
    Delete,
    Left,
    Right,
    Up,
    Down,
    Home,
    End,
    PageUp,
    PageDown,
    Space,
    /// Function key F1-F24.
    F(u8),
    Unknown,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Modifiers {
    pub shift: bool,
    pub ctrl: bool,
    pub alt: bool,
    /// Meta, Super, or Cmd (the Win or Command key).
    pub meta: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Event {
    WindowClose,
    /// The window size changed. `size` is logical.
    WindowResize {
        size: Size,
    },
    WindowFocus {
        focused: bool,
    },
    PointerMove {
        pos: Point,
        modifiers: Modifiers,
    },
    PointerDown {
        pos: Point,
        button: MouseButton,
        modifiers: Modifiers,
    },
    PointerUp {
        pos: Point,
        button: MouseButton,
        modifiers: Modifiers,
    },
    PointerScroll {
        pos: Point,
        delta_x: f32,
        delta_y: f32,
        modifiers: Modifiers,
    },
    KeyDown {
        key: KeyCode,
        modifiers: Modifiers,
        repeat: bool,
    },
    KeyUp {
        key: KeyCode,
        modifiers: Modifiers,
    },
    /// Committed text input as a UTF-8 character.
    TextInput {
        ch: char,
    },
    RedrawRequested,
    /// Timer or animation tick. `dt` is seconds since the previous tick.
    Tick {
        dt: f32,
    },
    /// IME composition (preedit) update.
    ImePreedit {
        text: String,
    },
    ImeCommit {
        text: String,
    },
    DragEnter {
        pos: Point,
        /// File paths. May be empty.
        paths: Vec<String>,
        /// Text payload. May be empty.
        text: String,
    },
    DragOver {
        pos: Point,
    },
    DragLeave,
    Drop {
        pos: Point,
        paths: Vec<String>,
        text: String,
    },
    /// Path chosen in a native file or folder dialog.
    FileDialog {
        widget: WidgetId,
        path: String,
    },
    TouchStart {
        id: TouchId,
        pos: Point,
        pressure: f32,
    },
    TouchMove {
        id: TouchId,
        pos: Point,
        pressure: f32,
    },
    TouchEnd {
        id: TouchId,
        pos: Point,
    },
    /// The system cancelled the gesture (incoming call, notification shade, ...).
    TouchCancel {
        id: TouchId,
    },
    /// Android back / predictive back. iOS has no hardware back key.
    Back,
    AppLifecycle {
        state: AppLifecycle,
    },
    /// Safe-area and on-screen keyboard insets in logical pixels.
    InsetsChanged {
        safe: Insets,
        ime: Insets,
    },
    Orientation {
        portrait: bool,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FileDialogKind {
    OpenFile,
    OpenFolder,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FileDialogRequest {
    /// Widget that should receive [`Event::FileDialog`].
    pub widget: WidgetId,
    pub kind: FileDialogKind,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EventResult {
    /// Not handled. Continue bubbling.
    Ignored,
    /// Handled. Stop bubbling.
    Handled,
}

impl EventResult {
    /// Combines two results. `Handled` wins.
    pub fn or(self, other: EventResult) -> EventResult {
        match (self, other) {
            (EventResult::Handled, _) | (_, EventResult::Handled) => EventResult::Handled,
            _ => EventResult::Ignored,
        }
    }
}

/// Mutable context used while dispatching events.
pub struct EventCx<'a> {
    pub pointer: Point,
    pub focus: Option<WidgetId>,
    pub capture: Option<WidgetId>,
    pub hover: Option<WidgetId>,
    pub needs_redraw: bool,
    pub quit: bool,
    pub cursor: Cursor,
    /// Text to place on the clipboard, if any.
    pub clipboard_set: Option<String>,
    /// Clipboard text available for paste. The application fills this from the platform.
    pub clipboard_get: Option<String>,
    /// IME preedit or compose string. Empty when the IME is inactive.
    pub ime_preedit: String,
    /// Logical caret position in window coordinates for the IME candidate window.
    /// Passed to `Platform::set_ime_position`.
    pub ime_position: Option<Point>,
    /// Frame delta in seconds since the last `Tick`.
    pub dt: f32,
    pub scale: f32,
    /// Widget id for which to push a modal focus trap.
    pub push_focus_trap: Option<WidgetId>,
    /// Widget id for which to pop a modal focus trap.
    pub pop_focus_trap: Option<WidgetId>,
    /// Theme-driven focus-ring id that wants focus next.
    pub focus_next: Option<WidgetId>,
    /// Windows to open after this event. See [`EventCx::open_window`].
    pub new_windows: Vec<(
        sylumo_core::window::WindowOptions,
        crate::widget::BoxedWidget,
    )>,
    pub close_window: bool,
    /// Union of regions reported through [`EventCx::invalidate_rect`], in logical pixels.
    pub damage: Option<Rect>,
    /// Native file or folder dialog requested by a widget.
    pub file_dialog: Option<FileDialogRequest>,
    /// Internal builder for the next set of focus candidates.
    pub focusables: &'a mut Vec<WidgetId>,
    /// Safe-area insets of the current window, in logical pixels.
    pub safe_insets: Insets,
    /// On-screen keyboard insets of the current window, in logical pixels.
    pub ime_insets: Insets,
    /// `true` when the current pointer sequence originated from a touch contact.
    pub from_touch: bool,
}

impl<'a> EventCx<'a> {
    /// Creates a context with defaults. The caller fills pointer and focus state.
    pub fn new(focusables: &'a mut Vec<WidgetId>) -> Self {
        Self {
            pointer: Point::ZERO,
            focus: None,
            capture: None,
            hover: None,
            needs_redraw: false,
            quit: false,
            cursor: Cursor::Default,
            clipboard_set: None,
            clipboard_get: None,
            ime_preedit: String::new(),
            ime_position: None,
            dt: 0.0,
            scale: 1.0,
            push_focus_trap: None,
            pop_focus_trap: None,
            focus_next: None,
            new_windows: Vec::new(),
            close_window: false,
            damage: None,
            file_dialog: None,
            focusables,
            safe_insets: Insets::ZERO,
            ime_insets: Insets::ZERO,
            from_touch: false,
        }
    }
}

impl EventCx<'_> {
    pub fn request_redraw(&mut self) {
        self.needs_redraw = true;
    }

    /// Requests a repaint without layout and reports that only `rect` changed.
    /// The frame is still painted in full for correctness, but backends may present only this dirty region.
    /// Any [`request_redraw`](EventCx::request_redraw) in the same frame expands damage to the whole window.
    pub fn invalidate_rect(&mut self, rect: Rect) {
        self.damage = Some(match self.damage {
            Some(d) => d.union(rect),
            None => rect,
        });
    }

    /// Opens an additional top-level window.
    pub fn open_window(
        &mut self,
        opts: sylumo_core::window::WindowOptions,
        root: impl crate::widget::Widget + 'static,
    ) {
        self.new_windows.push((opts, Box::new(root)));
        self.needs_redraw = true;
    }

    /// Closes the window that received this event.
    pub fn close_window(&mut self) {
        self.close_window = true;
    }

    /// Reports the text caret position to the IME in window coordinates.
    pub fn set_ime_position(&mut self, pos: Point) {
        self.ime_position = Some(pos);
    }

    pub fn quit_app(&mut self) {
        self.quit = true;
    }

    pub fn set_focus(&mut self, id: WidgetId) {
        self.focus = Some(id);
        self.needs_redraw = true;
    }

    pub fn clear_focus(&mut self) {
        self.focus = None;
        self.needs_redraw = true;
    }

    pub fn set_capture(&mut self, id: WidgetId) {
        self.capture = Some(id);
    }

    pub fn clear_capture(&mut self) {
        self.capture = None;
    }

    /// Registers `id` as focusable in Tab order.
    pub fn register_focusable(&mut self, id: WidgetId) {
        self.focusables.push(id);
    }

    /// Returns whether `id` currently has focus.
    pub fn is_focused(&self, id: WidgetId) -> bool {
        self.focus == Some(id)
    }

    /// Requests a modal focus trap, typically when opening a dialog.
    pub fn push_trap(&mut self, owner: WidgetId) {
        self.push_focus_trap = Some(owner);
    }

    /// Releases a modal focus trap, typically when closing a dialog.
    pub fn pop_trap(&mut self, owner: WidgetId) {
        self.pop_focus_trap = Some(owner);
    }

    /// Asks the application to open a native file dialog.
    pub fn request_file_dialog(&mut self, widget: WidgetId) {
        self.file_dialog = Some(FileDialogRequest {
            widget,
            kind: FileDialogKind::OpenFile,
        });
    }

    /// Asks the application to open a native folder dialog.
    pub fn request_folder_dialog(&mut self, widget: WidgetId) {
        self.file_dialog = Some(FileDialogRequest {
            widget,
            kind: FileDialogKind::OpenFolder,
        });
    }
}
