//! Internal utilities: IDs, generational arenas.

mod arena;
mod id;
mod slotmap;

pub use arena::Arena;
pub use id::{IdGenerator, NodeId, WidgetId};
pub use slotmap::{Key, SlotMap};
