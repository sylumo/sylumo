mod accordion;
mod avatar;
mod badge;
mod banner;
mod basics;
mod bottom_nav;
mod breadcrumbs;
mod button;
mod card;
mod checkbox;
mod code;
mod code_editor;
mod color_picker;
mod command_palette;
mod containers;
mod control;
mod data_table;
mod date_picker;
mod description;
mod dialog;
mod drawer;
mod editable_label;
mod empty_state;
mod expand;
mod file_picker;
mod form;
mod form_field;
mod grid;
mod heading;
mod icon;
mod image;
mod input;
mod link;
mod list;
mod list_tile;
mod menu;
mod menubar;
mod metric;
mod notification;
mod number_input;
mod pagination;
mod panel;
mod progress;
mod radio;
mod range_slider;
mod refresh;
mod router;
mod safe_area;
mod scroll;
mod search_field;
mod select;
mod selection;
mod semantics;
mod separator;
mod sidebar;
mod skeleton;
mod slider;
mod spacer;
mod spinner;
mod split;
mod stepper;
mod table;
mod tabs;
mod text_edit;
mod textarea;
mod time_picker;
mod toast;
mod toggle;
mod toolbar;
mod tooltip;
mod tree;
mod window_chrome;

pub use accordion::Accordion;
pub use avatar::Avatar;
pub use badge::{Badge, Chip, Tag};
pub use banner::{Banner, Callout, InlineAlert};
pub(crate) use basics::next_id;
pub use basics::{ColoredBox, Empty, Label, Text};
pub use bottom_nav::{BottomNav, BottomNavItem};
pub use breadcrumbs::Breadcrumbs;
pub use button::Button;
pub use card::Card;
pub use checkbox::Checkbox;
pub use code::{CodeBlock, InlineCode, Kbd};
pub use code_editor::{CodeBuffer, CodeEditor};
pub use color_picker::{ColorPicker, ColorSwatch};
pub use command_palette::CommandPalette;
pub use containers::{AlignBox, Center, Column, Padding, Row, SizedBox, Stack};
pub use control::{Intent, focus_ring};
pub use data_table::{DataColumn, DataTable};
pub use date_picker::DatePicker;
pub use description::DescriptionList;
pub use dialog::{Dialog, DialogAction};
pub use drawer::Drawer;
pub use editable_label::EditableLabel;
pub use empty_state::EmptyState;
pub use expand::{Expand, Flexible};
pub use file_picker::{DropZone, FilePicker};
pub use form::Form;
pub use form_field::FormField;
pub use grid::Grid;
pub use heading::Heading;
pub use icon::{Icon, IconButton, IconName, paint_icon};
pub use image::Image;
pub use input::TextInput;
pub use link::Link;
pub use list::List;
pub use list_tile::ListTile;
pub use menu::{ContextMenu, Menu, MenuItem};
pub use menubar::{MenuBar, MenuBarItem};
pub use metric::Stat;
pub use notification::{Notification, NotificationCenter};
pub use number_input::NumberInput;
pub use pagination::Pagination;
pub use panel::{Panel, Section};
pub use progress::ProgressBar;
pub use radio::{Radio, RadioGroup};
pub use range_slider::RangeSlider;
pub use refresh::RefreshView;
pub use router::Router;
pub use safe_area::{KeyboardAvoiding, SafeArea};
pub use scroll::ScrollView;
pub use search_field::SearchField;
pub use select::{ComboBox, Select};
pub use selection::Selection;
pub use semantics::{Role, Semantics};
pub use separator::Separator;
pub use sidebar::{NavItem, NavList, Sidebar};
pub use skeleton::Skeleton;
pub use slider::Slider;
pub use spacer::Spacer;
pub use spinner::Spinner;
pub use split::SplitPane;
pub use stepper::Stepper;
pub use sylumo_core::style::{ControlSize, Density, TypeScale, Variant};
pub use table::Table;
pub use tabs::Tabs;
pub use text_edit::{TextEdit, VisualLine, wrap_ranges};
pub use textarea::TextArea;
pub use time_picker::{TimeField, TimePicker};
pub use toast::{Toast, ToastQueue};
pub use toggle::Toggle;
pub use toolbar::{AppBar, StatusBar, Toolbar};
pub use tooltip::Tooltip;
pub use tree::{TreeNode, TreeView};
pub use window_chrome::WindowChrome;

use crate::event::{Event, EventCx, EventResult};
use crate::paint::{PaintCx, Painter};
use sylumo_core::geometry::{Rect, Size};
use sylumo_core::util::WidgetId;
use sylumo_draw::layout::{Constraints, LayoutCx};

/// Object-safe retained widget trait.
pub trait Widget {
    fn id(&self) -> WidgetId;

    /// Lay out against constraints, store absolute bounds, and return the size.
    fn layout(&mut self, cx: &mut LayoutCx<'_>, constraints: Constraints) -> Size;

    fn paint(&self, cx: &PaintCx<'_>, painter: &mut Painter);

    /// Handle an event in the bubble phase; widgets perform their own hit tests.
    fn event(&mut self, cx: &mut EventCx<'_>, event: &Event) -> EventResult;

    fn bounds(&self) -> Rect;

    /// Optional semantics for the accessibility stub.
    fn semantics(&self) -> Option<Semantics> {
        None
    }

    /// Child widgets for tree walking (accessibility, tooling, and hit tests).
    ///
    /// Containers override this; leaves keep the empty default.
    fn child_widgets(&self) -> Vec<&dyn Widget> {
        Vec::new()
    }

    /// Flex weight used by [`Column`] and [`Row`] to share leftover main-axis space.
    ///
    /// `None` keeps the child's intrinsic size. [`Expand`] and [`Flexible`] return a weight.
    fn flex_factor(&self) -> Option<f32> {
        None
    }
}

pub type BoxedWidget = Box<dyn Widget>;

/// Return whether a pointer event should be delivered: inside `bounds`, or captured by `id`.
pub fn hit(
    bounds: Rect,
    cx: &EventCx<'_>,
    id: WidgetId,
    pos: sylumo_core::geometry::Point,
) -> bool {
    if cx.capture == Some(id) {
        return true;
    }
    bounds.contains(pos)
}
