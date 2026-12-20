//! Accessibility semantics tree and platform bridges.
//!
//! An in-process semantics tree and JSON dump are published after each presented frame.
//! Phone backends publish those nodes to TalkBack and VoiceOver. Desktop
//! AT-SPI, UI Automation, and NSAccessibility IPC are not connected yet.
//! [`A11yTree::from_root`] walks the retained tree through [`Widget::child_widgets`].

use crate::widget::Widget;
use crate::widget::{Role, Semantics};
use sylumo_core::geometry::Rect;
use sylumo_core::util::WidgetId;

#[derive(Debug, Clone)]
pub struct A11yNode {
    pub id: WidgetId,
    pub semantics: Semantics,
    pub bounds: Rect,
    /// Depth in the accessibility tree. The root is 0. Widgets without semantics do not add a level.
    pub depth: usize,
    pub parent: Option<WidgetId>,
}

/// Collects semantics from one widget without recursion.
///
/// Use [`A11yTree::from_root`] to walk containers through [`Widget::child_widgets`].
pub fn collect_node(widget: &dyn Widget) -> Option<A11yNode> {
    widget.semantics().map(|semantics| A11yNode {
        id: widget.id(),
        semantics,
        bounds: widget.bounds(),
        depth: 0,
        parent: None,
    })
}

#[derive(Debug, Clone, Default)]
pub struct A11yTree {
    pub nodes: Vec<A11yNode>,
}

impl A11yTree {
    pub fn new() -> Self {
        Self { nodes: Vec::new() }
    }

    pub fn push(&mut self, node: A11yNode) {
        self.nodes.push(node);
    }

    /// Collects semantics from one widget. Containers are not walked.
    pub fn from_widget(widget: &dyn Widget) -> Self {
        let mut tree = Self::new();
        if let Some(n) = collect_node(widget) {
            tree.push(n);
        }
        tree
    }

    /// Walks the widget tree after layout and collects every node that reports [`Widget::semantics`], recursing through [`Widget::child_widgets`].
    pub fn from_root(widget: &dyn Widget) -> Self {
        Self::from_root_with_focus(widget, None)
    }

    /// Like [`A11yTree::from_root`], but marks the node with `focus` as focused.
    pub fn from_root_with_focus(widget: &dyn Widget, focus: Option<WidgetId>) -> Self {
        let mut tree = Self::new();
        walk(widget, 0, None, focus, &mut tree);
        tree
    }

    pub fn len(&self) -> usize {
        self.nodes.len()
    }

    /// Returns whether the tree has no nodes.
    pub fn is_empty(&self) -> bool {
        self.nodes.is_empty()
    }

    pub fn find_id(&self, id: WidgetId) -> Option<&A11yNode> {
        self.nodes.iter().find(|n| n.id == id)
    }

    pub fn find_all_role(&self, role: Role) -> Vec<&A11yNode> {
        self.nodes
            .iter()
            .filter(|n| n.semantics.role == role)
            .collect()
    }

    /// Human-readable dump indented by depth.
    pub fn dump(&self) -> String {
        let mut out = String::new();
        for n in &self.nodes {
            for _ in 0..n.depth {
                out.push_str("  ");
            }
            let mut flags = String::new();
            if n.semantics.disabled {
                flags.push_str(" disabled");
            }
            if n.semantics.focused {
                flags.push_str(" focused");
            }
            match n.semantics.checked {
                Some(true) => flags.push_str(" checked"),
                Some(false) => flags.push_str(" unchecked"),
                None => {}
            }
            for st in &n.semantics.states {
                flags.push(' ');
                flags.push_str(st);
            }
            out.push_str(&format!(
                "{:?} id={} \"{}\" value=\"{}\"{} bounds=({:.0},{:.0},{:.0}x{:.0})\n",
                n.semantics.role,
                n.id.0,
                n.semantics.label,
                n.semantics.value,
                flags,
                n.bounds.left(),
                n.bounds.top(),
                n.bounds.width(),
                n.bounds.height()
            ));
        }
        out
    }

    pub fn find_role(&self, role: Role) -> Option<&A11yNode> {
        self.nodes.iter().find(|n| n.semantics.role == role)
    }

    /// Serializes the tree to JSON for external tools such as screen-reader shims and test harnesses.
    /// `focus` is the focused widget id, or `null`. Nodes keep walk order and include `depth` and `parent` so hierarchy can be reconstructed.
    pub fn to_json(&self, focus: Option<WidgetId>) -> String {
        let mut out = String::with_capacity(64 + self.nodes.len() * 160);
        out.push_str("{\"version\":1,\"focus\":");
        match focus {
            Some(id) => out.push_str(&id.0.to_string()),
            None => out.push_str("null"),
        }
        out.push_str(",\"nodes\":[");
        for (i, n) in self.nodes.iter().enumerate() {
            if i > 0 {
                out.push(',');
            }
            out.push_str(&format!("{{\"id\":{},\"role\":", n.id.0));
            json_str(&mut out, &format!("{:?}", n.semantics.role));
            out.push_str(",\"label\":");
            json_str(&mut out, &n.semantics.label);
            out.push_str(",\"value\":");
            json_str(&mut out, &n.semantics.value);
            out.push_str(&format!(
                ",\"disabled\":{},\"focused\":{},\"checked\":{}",
                n.semantics.disabled,
                n.semantics.focused,
                match n.semantics.checked {
                    Some(true) => "true",
                    Some(false) => "false",
                    None => "null",
                }
            ));
            out.push_str(",\"states\":[");
            for (j, st) in n.semantics.states.iter().enumerate() {
                if j > 0 {
                    out.push(',');
                }
                json_str(&mut out, st);
            }
            out.push_str(&format!(
                "],\"bounds\":[{},{},{},{}],\"depth\":{},\"parent\":{}}}",
                json_f32(n.bounds.left()),
                json_f32(n.bounds.top()),
                json_f32(n.bounds.width()),
                json_f32(n.bounds.height()),
                n.depth,
                match n.parent {
                    Some(p) => p.0.to_string(),
                    None => "null".into(),
                }
            ));
        }
        out.push_str("]}");
        out
    }
}

fn json_f32(v: f32) -> String {
    if v.is_finite() {
        format!("{v}")
    } else {
        "0".into()
    }
}

fn json_str(out: &mut String, s: &str) {
    out.push('"');
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
}

/// Destination for the external JSON snapshot. Uses `SYLUMO_A11Y_DUMP` when it is set and non-empty, otherwise `$XDG_RUNTIME_DIR/sylumo-a11y-<pid>.json`.
/// Returns `None` when neither destination is available.
pub fn snapshot_path() -> Option<std::path::PathBuf> {
    snapshot_path_from(
        std::env::var("SYLUMO_A11Y_DUMP").ok().as_deref(),
        std::env::var("XDG_RUNTIME_DIR").ok().as_deref(),
        std::process::id(),
    )
}

/// Pure form of [`snapshot_path`] that can be tested without reading the environment.
pub fn snapshot_path_from(
    dump: Option<&str>,
    xdg_runtime_dir: Option<&str>,
    pid: u32,
) -> Option<std::path::PathBuf> {
    if let Some(p) = dump.filter(|p| !p.is_empty()) {
        return Some(p.into());
    }
    let dir = xdg_runtime_dir.filter(|d| !d.is_empty())?;
    Some(std::path::Path::new(dir).join(format!("sylumo-a11y-{pid}.json")))
}

/// Atomically writes `tree.to_json(focus)` to `path` by writing a temporary file and renaming it.
pub fn write_snapshot_to(
    path: &std::path::Path,
    tree: &A11yTree,
    focus: Option<WidgetId>,
) -> std::io::Result<()> {
    let mut tmp = path.as_os_str().to_owned();
    tmp.push(".tmp");
    let tmp = std::path::PathBuf::from(tmp);
    std::fs::write(&tmp, tree.to_json(focus))?;
    std::fs::rename(&tmp, path)
}

/// Writes a snapshot to [`snapshot_path`]. Returns the written path, or `Ok(None)` if no destination is configured.
pub fn write_snapshot(
    tree: &A11yTree,
    focus: Option<WidgetId>,
) -> std::io::Result<Option<std::path::PathBuf>> {
    match snapshot_path() {
        Some(p) => write_snapshot_to(&p, tree, focus).map(|()| Some(p)),
        None => Ok(None),
    }
}

fn walk(
    widget: &dyn Widget,
    depth: usize,
    parent: Option<WidgetId>,
    focus: Option<WidgetId>,
    tree: &mut A11yTree,
) {
    let (child_depth, child_parent) = match widget.semantics() {
        Some(mut semantics) => {
            if focus == Some(widget.id()) {
                semantics.focused = true;
            }
            tree.push(A11yNode {
                id: widget.id(),
                semantics,
                bounds: widget.bounds(),
                depth,
                parent,
            });
            (depth + 1, Some(widget.id()))
        }
        None => (depth, parent),
    };
    for child in widget.child_widgets() {
        walk(child, child_depth, child_parent, focus, tree);
    }
}

pub trait A11yBridge {
    fn update(&mut self, tree: &A11yTree);
    fn shutdown(&mut self);
    /// Keyboard focus moved to `focus`. `None` means no widget is focused.
    /// The application runtime calls this on every focus change in addition to the usual [`A11yBridge::update`]. The default implementation ignores the event.
    fn focus_changed(&mut self, _focus: Option<WidgetId>) {}
}

/// Null bridge used by default.
#[derive(Debug, Default)]
pub struct NullA11yBridge;

impl A11yBridge for NullA11yBridge {
    fn update(&mut self, _tree: &A11yTree) {}
    fn shutdown(&mut self) {}
}

#[derive(Debug, Default)]
pub struct LogA11yBridge {
    pub last: String,
    /// Last focus reported through [`A11yBridge::focus_changed`].
    pub focus: Option<WidgetId>,
}

impl A11yBridge for LogA11yBridge {
    fn update(&mut self, tree: &A11yTree) {
        self.last = tree.dump();
    }

    fn focus_changed(&mut self, focus: Option<WidgetId>) {
        self.focus = focus;
    }

    fn shutdown(&mut self) {
        self.last.clear();
    }
}

#[cfg(all(feature = "a11y", target_os = "linux"))]
mod atspi {
    //! Minimal AT-SPI-oriented in-process bridge.
    //!
    //! A full AT-SPI D-Bus server without `zbus` is outside this crate's zero-Cargo-dependency core. This bridge keeps an in-process tree that tools can inspect through the public `tree` field. Platform AT-SPI IPC is not connected yet.

    use super::{A11yBridge, A11yTree};

    /// In-process bridge aimed at AT-SPI. Platform IPC is not connected yet.
    #[derive(Debug, Default)]
    pub struct AtspiBridge {
        pub tree: A11yTree,
        /// Generation counter that observers can poll.
        pub generation: u64,
        /// Focused widget as last reported by the application.
        pub focus: Option<sylumo_core::util::WidgetId>,
    }

    impl A11yBridge for AtspiBridge {
        fn focus_changed(&mut self, focus: Option<sylumo_core::util::WidgetId>) {
            self.focus = focus;
            self.generation = self.generation.wrapping_add(1);
        }

        fn update(&mut self, tree: &A11yTree) {
            self.tree = tree.clone();
            self.generation = self.generation.wrapping_add(1);
        }

        fn shutdown(&mut self) {
            self.tree = A11yTree::new();
        }
    }
}

#[cfg(all(feature = "a11y", target_os = "windows"))]
mod uia {
    //! UI Automation scaffolding that stores an in-process tree. Platform UI Automation IPC is not connected yet.

    use super::{A11yBridge, A11yTree};

    /// In-process bridge aimed at UIA. Platform IPC is not connected yet.
    #[derive(Debug, Default)]
    pub struct UiaBridge {
        pub tree: A11yTree,
        pub generation: u64,
        /// Focused widget as last reported by the application.
        pub focus: Option<sylumo_core::util::WidgetId>,
    }

    impl A11yBridge for UiaBridge {
        fn focus_changed(&mut self, focus: Option<sylumo_core::util::WidgetId>) {
            self.focus = focus;
            self.generation = self.generation.wrapping_add(1);
        }

        fn update(&mut self, tree: &A11yTree) {
            self.tree = tree.clone();
            self.generation = self.generation.wrapping_add(1);
        }

        fn shutdown(&mut self) {
            self.tree = A11yTree::new();
        }
    }
}

#[cfg(all(feature = "a11y", target_os = "macos"))]
mod ax {
    //! NSAccessibility (AX) scaffolding that stores an in-process tree.
    //!
    //! A real bridge would expose `NSAccessibilityElement` objects through the Objective-C runtime (`objc_msgSend`) in `sylumo-macos`. Until then this module keeps an in-process tree that tools and tests can inspect through [`AxBridge::tree`]. Platform NSAccessibility IPC is not connected yet.

    use super::{A11yBridge, A11yTree};

    /// In-process bridge aimed at NSAccessibility. Platform IPC is not connected yet.
    #[derive(Debug, Default)]
    pub struct AxBridge {
        pub tree: A11yTree,
        /// Generation counter that observers can poll.
        pub generation: u64,
        /// Focused widget as last reported by the application.
        pub focus: Option<sylumo_core::util::WidgetId>,
    }

    impl AxBridge {
        pub fn tree(&self) -> &A11yTree {
            &self.tree
        }
    }

    impl A11yBridge for AxBridge {
        fn focus_changed(&mut self, focus: Option<sylumo_core::util::WidgetId>) {
            self.focus = focus;
            self.generation = self.generation.wrapping_add(1);
        }

        fn update(&mut self, tree: &A11yTree) {
            self.tree = tree.clone();
            self.generation = self.generation.wrapping_add(1);
        }

        fn shutdown(&mut self) {
            self.tree = A11yTree::new();
        }
    }
}

/// Creates the default bridge for this build target and feature set.
pub fn default_bridge() -> Box<dyn A11yBridge> {
    #[cfg(all(feature = "a11y", target_os = "linux"))]
    {
        return Box::new(atspi::AtspiBridge::default());
    }
    #[cfg(all(feature = "a11y", target_os = "windows"))]
    {
        return Box::new(uia::UiaBridge::default());
    }
    #[cfg(all(feature = "a11y", target_os = "macos"))]
    {
        return Box::new(ax::AxBridge::default());
    }
    #[allow(unreachable_code)]
    Box::new(NullA11yBridge)
}

#[cfg(all(feature = "a11y", target_os = "linux"))]
pub use atspi::AtspiBridge;

#[cfg(all(feature = "a11y", target_os = "windows"))]
pub use uia::UiaBridge;

#[cfg(all(feature = "a11y", target_os = "macos"))]
pub use ax::AxBridge;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::widget::Button;
    use sylumo_core::geometry::Size;
    use sylumo_core::style::Theme;

    #[test]
    fn collect_button_semantics() {
        let mut btn = Button::new("Save");
        let theme = Theme::util_light();
        let mut lcx = sylumo_draw::layout::LayoutCx {
            origin: sylumo_core::geometry::Point::ZERO,
            theme: &theme,
            scale: 1.0,
            safe_insets: sylumo_core::geometry::Insets::ZERO,
            ime_insets: sylumo_core::geometry::Insets::ZERO,
        };
        let _ = btn.layout(
            &mut lcx,
            sylumo_draw::layout::Constraints::loose(Size::new(200.0, 40.0)),
        );
        let tree = A11yTree::from_widget(&btn);
        assert!(tree.find_role(Role::Button).is_some());
        assert!(tree.dump().contains("Save"));
    }

    #[test]
    fn json_snapshot_includes_focus_and_escapes() {
        use crate::widget::{Checkbox, Column};
        let mut root = Column::new()
            .child(Button::new("Say \"hi\"\n"))
            .child(Checkbox::new("Remember"));
        let theme = Theme::util_light();
        let mut lcx = sylumo_draw::layout::LayoutCx {
            origin: sylumo_core::geometry::Point::ZERO,
            theme: &theme,
            scale: 1.0,
            safe_insets: sylumo_core::geometry::Insets::ZERO,
            ime_insets: sylumo_core::geometry::Insets::ZERO,
        };
        let _ = root.layout(
            &mut lcx,
            sylumo_draw::layout::Constraints::loose(Size::new(300.0, 200.0)),
        );
        let probe = A11yTree::from_root(&root);
        let btn = probe.find_role(Role::Button).unwrap().id;
        let tree = A11yTree::from_root_with_focus(&root, Some(btn));
        let json = tree.to_json(Some(btn));
        assert!(json.starts_with("{\"version\":1,\"focus\":"));
        assert!(json.contains(&format!("\"focus\":{}", btn.0)));
        assert!(json.contains("\"role\":\"Button\""));
        assert!(json.contains("Say \\\"hi\\\"\\n"));
        assert!(json.contains("\"focused\":true"));
        assert!(tree.to_json(None).contains("\"focus\":null"));
        let open = json.matches(['{', '[']).count();
        let close = json.matches(['}', ']']).count();
        assert_eq!(open, close);
    }

    #[test]
    fn snapshot_path_prefers_env_dump_then_xdg() {
        let p = snapshot_path_from(Some("/tmp/x.json"), Some("/run/user/1"), 7).unwrap();
        assert_eq!(p, std::path::PathBuf::from("/tmp/x.json"));
        let p = snapshot_path_from(None, Some("/run/user/1"), 7).unwrap();
        assert_eq!(
            p,
            std::path::PathBuf::from("/run/user/1/sylumo-a11y-7.json")
        );
        let p = snapshot_path_from(Some(""), Some("/run/user/1"), 7).unwrap();
        assert!(p.ends_with("sylumo-a11y-7.json"));
        assert!(snapshot_path_from(None, None, 7).is_none());
    }

    #[test]
    fn write_snapshot_to_file_roundtrip() {
        let tree = A11yTree::new();
        let path =
            std::env::temp_dir().join(format!("sylumo-a11y-test-{}.json", std::process::id()));
        write_snapshot_to(&path, &tree, Some(WidgetId(42))).unwrap();
        let s = std::fs::read_to_string(&path).unwrap();
        assert!(s.contains("\"focus\":42"));
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn log_bridge_records_focus_changes() {
        let mut b = LogA11yBridge::default();
        b.focus_changed(Some(WidgetId(3)));
        assert_eq!(b.focus, Some(WidgetId(3)));
        b.focus_changed(None);
        assert_eq!(b.focus, None);
    }

    #[test]
    fn from_root_walks_containers() {
        use crate::widget::{Checkbox, Column, Padding};
        let mut root = Padding::all(4.0).child(
            Column::new()
                .child(Button::new("Save"))
                .child(Checkbox::new("Remember")),
        );
        let theme = Theme::util_light();
        let mut lcx = sylumo_draw::layout::LayoutCx {
            origin: sylumo_core::geometry::Point::ZERO,
            theme: &theme,
            scale: 1.0,
            safe_insets: sylumo_core::geometry::Insets::ZERO,
            ime_insets: sylumo_core::geometry::Insets::ZERO,
        };
        let _ = root.layout(
            &mut lcx,
            sylumo_draw::layout::Constraints::loose(Size::new(300.0, 200.0)),
        );
        let tree = A11yTree::from_root(&root);
        assert!(tree.find_role(Role::Button).is_some());
        assert!(tree.find_role(Role::Checkbox).is_some());
        assert_eq!(tree.len(), 2);
        let focused = tree.find_role(Role::Button).unwrap().id;
        let tree = A11yTree::from_root_with_focus(&root, Some(focused));
        assert!(tree.find_id(focused).unwrap().semantics.focused);
        assert!(tree.dump().contains("focused"));
    }
}
