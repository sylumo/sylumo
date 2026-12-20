//! Minimal generational slot map (no external dependencies).

/// Key in [`SlotMap`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Key {
    index: u32,
    generation: u32,
}

/// Relatively dense map with stable generational keys.
#[derive(Clone)]
pub struct SlotMap<T> {
    values: Vec<Option<T>>,
    generations: Vec<u32>,
    free: Vec<u32>,
    len: usize,
}

impl<T> Default for SlotMap<T> {
    fn default() -> Self {
        Self::new()
    }
}

impl<T> SlotMap<T> {
    pub fn new() -> Self {
        Self {
            values: Vec::new(),
            generations: Vec::new(),
            free: Vec::new(),
            len: 0,
        }
    }

    pub fn len(&self) -> usize {
        self.len
    }

    pub fn is_empty(&self) -> bool {
        self.len == 0
    }

    pub fn insert(&mut self, value: T) -> Key {
        self.len += 1;
        if let Some(index) = self.free.pop() {
            let generation = self.generations[index as usize];
            self.values[index as usize] = Some(value);
            Key { index, generation }
        } else {
            let index = self.values.len() as u32;
            self.values.push(Some(value));
            self.generations.push(0);
            Key {
                index,
                generation: 0,
            }
        }
    }

    pub fn get(&self, key: Key) -> Option<&T> {
        if self.generations.get(key.index as usize).copied() != Some(key.generation) {
            return None;
        }
        self.values.get(key.index as usize)?.as_ref()
    }

    pub fn get_mut(&mut self, key: Key) -> Option<&mut T> {
        if self.generations.get(key.index as usize).copied() != Some(key.generation) {
            return None;
        }
        self.values.get_mut(key.index as usize)?.as_mut()
    }

    pub fn remove(&mut self, key: Key) -> Option<T> {
        if self.generations.get(key.index as usize).copied() != Some(key.generation) {
            return None;
        }
        let value = self.values[key.index as usize].take()?;
        self.generations[key.index as usize] = self.generations[key.index as usize].wrapping_add(1);
        self.free.push(key.index);
        self.len -= 1;
        Some(value)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn insert_get_remove() {
        let mut m = SlotMap::new();
        let a = m.insert(10);
        let b = m.insert(20);
        assert_eq!(m.get(a), Some(&10));
        assert_eq!(m.remove(a), Some(10));
        assert_eq!(m.get(a), None);
        let c = m.insert(30);
        assert_eq!(m.get(c), Some(&30));
        assert_eq!(m.get(b), Some(&20));
    }
}
