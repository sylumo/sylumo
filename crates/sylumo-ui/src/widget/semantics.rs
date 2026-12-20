//! Accessibility semantics attached to widgets: role, name, value, and states.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Role {
    Generic,
    Button,
    Checkbox,
    TextField,
    Slider,
    Label,
    Image,
    ScrollView,
    Dialog,
    Menu,
    List,
    Radio,
    Tab,
    MenuItem,
    Navigation,
    Status,
    Alert,
    Table,
    Switch,
    Heading,
    Tooltip,
    Link,
    Progress,
}

/// Semantic node attached to a widget.
#[derive(Debug, Clone, PartialEq)]
pub struct Semantics {
    pub role: Role,
    pub label: String,
    /// Current value as a string.
    pub value: String,
    pub disabled: bool,
    pub focused: bool,
    /// Checked or on state for checkboxes, radios, and switches. `None` means not applicable.
    pub checked: Option<bool>,
    /// Additional named states (`"expanded"`, `"selected"`, `"busy"`, ...).
    pub states: Vec<String>,
}

impl Semantics {
    pub fn new(role: Role, label: impl Into<String>) -> Self {
        Self {
            role,
            label: label.into(),
            value: String::new(),
            disabled: false,
            focused: false,
            checked: None,
            states: Vec::new(),
        }
    }

    pub fn with_value(mut self, value: impl Into<String>) -> Self {
        self.value = value.into();
        self
    }

    pub fn disabled(mut self, on: bool) -> Self {
        self.disabled = on;
        self
    }

    pub fn focused(mut self, on: bool) -> Self {
        self.focused = on;
        self
    }

    pub fn checked(mut self, on: bool) -> Self {
        self.checked = Some(on);
        self
    }

    /// Add a named state, skipping duplicates.
    pub fn with_state(mut self, state: impl Into<String>) -> Self {
        let state = state.into();
        if !self.states.contains(&state) {
            self.states.push(state);
        }
        self
    }

    pub fn has_state(&self, state: &str) -> bool {
        self.states.iter().any(|s| s == state)
    }
}
