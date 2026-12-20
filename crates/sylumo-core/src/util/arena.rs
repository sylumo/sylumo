//! Bump arena for per-frame temporary data.

/// Simple typed bump arena backed by `Vec<T>`.
///
/// In v1, typed per-frame arenas are provided instead of a full untyped bump.
#[derive(Debug, Default)]
pub struct Arena<T> {
    items: Vec<T>,
}

impl<T> Arena<T> {
    pub fn new() -> Self {
        Self { items: Vec::new() }
    }

    /// Clears without freeing capacity.
    pub fn clear(&mut self) {
        self.items.clear();
    }

    /// Allocates (push) and returns the index.
    pub fn alloc(&mut self, value: T) -> usize {
        let idx = self.items.len();
        self.items.push(value);
        idx
    }

    pub fn get(&self, index: usize) -> Option<&T> {
        self.items.get(index)
    }

    pub fn get_mut(&mut self, index: usize) -> Option<&mut T> {
        self.items.get_mut(index)
    }

    pub fn as_slice(&self) -> &[T] {
        &self.items
    }

    pub fn len(&self) -> usize {
        self.items.len()
    }

    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }
}
