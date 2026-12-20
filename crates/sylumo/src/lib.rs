//! # Sylumo
//!
//! Sylumo is a retained-mode, cross-platform UI framework for Rust.
//! The project goal is a framework written in pure Rust with no dependencies.
//! Today crates.io `[dependencies]` is empty; windowing and the default FreeType font path use native FFI.
//! Internal crates depend on each other through `path`.
//!
//! Platforms: X11 (default), Wayland, Win32, macOS, Android, and iOS.
//! The public API stays on the `sylumo` facade; implementation lives in workspace crates.
//!
//! - Design tokens: [`Theme::util_dark`] (default) / [`Theme::util_light`], [`style::ControlSize`], [`style::Variant`].
//! - Unicode text: [`text`] (script, BiDi, shaping, layout). Default `sys-fonts` rasterizes IBM Plex through FreeType.
//! - Widgets: [`widget`].
//!
//! ## Quick start
//!
//! ```rust,no_run
//! use sylumo::prelude::*;
//!
//! fn main() -> sylumo::Result<()> {
//!     Application::new()?
//!         .theme(Theme::util_dark())
//!         .window(WindowOptions::new("Hello").size(Size::new(400.0, 200.0)))
//!         .run(Center::new(Label::new("Hello, sylumo!")))
//! }
//! ```
//!
//! See `docs/design.md`, `docs/typography.md`, and `docs/components.md`.

#![allow(missing_docs)]
#![allow(
    clippy::too_many_arguments,
    clippy::type_complexity,
    clippy::upper_case_acronyms
)]

pub mod app;
pub mod launch;
pub mod sys;

pub use sylumo_core::{color, error, geometry, locale, style, util, window};
pub use sylumo_draw::{gfx, layout, paint, text};
pub use sylumo_ui::{a11y, anim, event, focus, gesture, hit_test, immediate, overlay, widget};

pub use app::Application;
pub use color::Color;
pub use error::{Result, SylumoError};
pub use focus::FocusManager;
pub use geometry::{Insets, Point, Rect, Scale, Size};
pub use locale::{Locale, format_float, format_number};
pub use overlay::OverlayHost;
pub use style::{
    Border, ContrastCheck, ControlSize, Cursor, Density, Intent, Radius, Shadow, Style, Theme,
    TypeScale, Variant,
};
pub use window::WindowOptions;

/// Common imports for applications.
pub mod prelude {
    pub use crate::Result;
    pub use crate::anim::{Easing, Spring, Tween, lerp, motion_duration};
    pub use crate::app::Application;
    pub use crate::color::Color;
    pub use crate::event::{
        AppLifecycle, Event, EventCx, EventResult, KeyCode, MouseButton, TouchId,
    };
    pub use crate::focus::FocusManager;
    pub use crate::geometry::{Insets, Point, Rect, Size};
    pub use crate::immediate::Immediate;
    pub use crate::layout::{Align, Constraints, Justify};
    pub use crate::overlay::OverlayHost;
    pub use crate::style::{ControlSize, Cursor, Density, Intent, Theme, TypeScale, Variant};
    pub use crate::widget::{
        Accordion, AppBar, Badge, Banner, BottomNav, BottomNavItem, Breadcrumbs, Button, Card,
        Center, Checkbox, CodeEditor, ColoredBox, Column, CommandPalette, ContextMenu, DataTable,
        DatePicker, Dialog, Drawer, Empty, Expand, Form, FormField, Heading, Icon, IconButton,
        IconName, KeyboardAvoiding, Label, List, Menu, MenuBar, MenuItem, NavItem, NavList,
        NotificationCenter, Padding, ProgressBar, RadioGroup, RefreshView, Router, Row, SafeArea,
        ScrollView, SearchField, Select, Selection, Separator, Sidebar, SizedBox, Slider,
        SplitPane, Stack, Table, Tabs, Text, TextInput, TimePicker, Toggle, TreeNode, TreeView,
        Widget, WindowChrome,
    };
    pub use crate::window::WindowOptions;
}
