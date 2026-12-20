//! Focus manager for Tab order, modal traps, and restore-on-close.

use std::collections::HashMap;
use sylumo_core::util::WidgetId;

/// Modal focus trap stacked above the normal Tab order.
#[derive(Debug, Clone)]
pub struct FocusTrap {
    /// Widget that owns the trap, for example a dialog id.
    pub owner: WidgetId,
    /// Focus to restore when the trap is popped.
    pub restore: Option<WidgetId>,
    /// Focusable ids allowed inside the trap. Empty means any id registered under the owner.
    pub allow: Vec<WidgetId>,
}

#[derive(Debug, Default)]
pub struct FocusManager {
    pub focus: Option<WidgetId>,
    /// Stack of modal traps. The top entry is active.
    traps: Vec<FocusTrap>,
    /// Last focus for each window in multi-window applications.
    per_window: HashMap<u64, Option<WidgetId>>,
}

impl FocusManager {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn trap_owner(&self) -> Option<WidgetId> {
        self.traps.last().map(|t| t.owner)
    }

    /// Pushes a modal trap and saves the current focus for later restore.
    pub fn push_trap(&mut self, owner: WidgetId) {
        let restore = self.focus;
        self.traps.push(FocusTrap {
            owner,
            restore,
            allow: Vec::new(),
        });
    }

    pub fn set_trap_allow(&mut self, allow: Vec<WidgetId>) {
        if let Some(t) = self.traps.last_mut() {
            t.allow = allow;
        }
    }

    /// Pops the trap for `owner` if it is on top and restores the saved focus.
    pub fn pop_trap(&mut self, owner: WidgetId) -> Option<WidgetId> {
        if self.traps.last().is_some_and(|t| t.owner == owner) {
            let t = self.traps.pop().unwrap();
            self.focus = t.restore;
            t.restore
        } else {
            None
        }
    }

    /// Returns whether `id` may take focus under the current trap.
    pub fn allows(&self, id: WidgetId) -> bool {
        match self.traps.last() {
            None => true,
            Some(t) if t.allow.is_empty() => true,
            Some(t) => t.allow.contains(&id) || id == t.owner,
        }
    }

    /// Keeps only the focusable ids allowed by the current trap.
    pub fn filter_focusables(&self, ids: &[WidgetId]) -> Vec<WidgetId> {
        ids.iter().copied().filter(|id| self.allows(*id)).collect()
    }

    pub fn tab_next(&mut self, focusables: &[WidgetId], reverse: bool) -> Option<WidgetId> {
        let list = self.filter_focusables(focusables);
        if list.is_empty() {
            return None;
        }
        let current = self.focus.and_then(|id| list.iter().position(|x| *x == id));
        let next = if reverse {
            match current {
                Some(0) | None => list.len() - 1,
                Some(i) => i - 1,
            }
        } else {
            match current {
                Some(i) if i + 1 < list.len() => i + 1,
                _ => 0,
            }
        };
        self.focus = Some(list[next]);
        self.focus
    }

    /// Sets focus if the current trap allows it.
    pub fn set_focus(&mut self, id: WidgetId) -> bool {
        if self.allows(id) {
            self.focus = Some(id);
            true
        } else {
            false
        }
    }

    pub fn clear_focus(&mut self) {
        self.focus = None;
    }

    /// Remembers the current focus for a window handle id.
    pub fn store_window(&mut self, window: u64) {
        self.per_window.insert(window, self.focus);
    }

    pub fn restore_window(&mut self, window: u64) {
        if let Some(f) = self.per_window.get(&window).copied() {
            self.focus = f;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sylumo_core::util::WidgetId;

    #[test]
    fn trap_restores_focus() {
        let mut fm = FocusManager::new();
        let a = WidgetId(1);
        let b = WidgetId(2);
        fm.focus = Some(a);
        fm.push_trap(b);
        fm.focus = Some(b);
        fm.pop_trap(b);
        assert_eq!(fm.focus, Some(a));
    }

    #[test]
    fn tab_cycles() {
        let mut fm = FocusManager::new();
        let ids = [WidgetId(1), WidgetId(2), WidgetId(3)];
        assert_eq!(fm.tab_next(&ids, false), Some(WidgetId(1)));
        assert_eq!(fm.tab_next(&ids, false), Some(WidgetId(2)));
        assert_eq!(fm.tab_next(&ids, true), Some(WidgetId(1)));
    }
}
