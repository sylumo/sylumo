#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct WidgetId(pub u64);

/// Opaque layout/paint node identifier.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct NodeId(pub u64);

#[derive(Debug, Default)]
pub struct IdGenerator {
    next: u64,
}

impl IdGenerator {
    pub fn new() -> Self {
        Self { next: 1 }
    }

    pub fn widget(&mut self) -> WidgetId {
        let id = WidgetId(self.next);
        self.next = self.next.wrapping_add(1).max(1);
        id
    }

    pub fn node(&mut self) -> NodeId {
        let id = NodeId(self.next);
        self.next = self.next.wrapping_add(1).max(1);
        id
    }
}
