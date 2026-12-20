//! Glyph and shaped-run caches (no extra dependencies).

use crate::text::shaper::GlyphRun;
use std::collections::HashMap;

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct ShapeKey {
    pub text: String,
    /// Pixel size (rounded).
    pub px: u32,
}

/// LRU-style cache of shaped runs (a simple HashMap with a capacity bound).
#[derive(Debug, Default)]
pub struct ShapeCache {
    map: HashMap<ShapeKey, GlyphRun>,
    cap: usize,
    hits: u64,
    misses: u64,
    evictions: u64,
}

/// Snapshot of [`ShapeCache`] counters (see [`ShapeCache::debug_stats`]).
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct ShapeCacheStats {
    pub hits: u64,
    /// Lookups that had to shape text.
    pub misses: u64,
    /// Entries evicted to stay within capacity.
    pub evictions: u64,
    pub len: usize,
    pub capacity: usize,
}

impl ShapeCacheStats {
    /// `hits / (hits + misses)`, or `0.0` if there were no lookups.
    pub fn hit_rate(&self) -> f32 {
        let total = self.hits + self.misses;
        if total == 0 {
            0.0
        } else {
            self.hits as f32 / total as f32
        }
    }
}

impl std::fmt::Display for ShapeCacheStats {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "shape cache: {} hits / {} misses ({:.1}% hit), {} evictions, {}/{} entries",
            self.hits,
            self.misses,
            self.hit_rate() * 100.0,
            self.evictions,
            self.len,
            self.capacity
        )
    }
}

impl ShapeCache {
    pub fn with_capacity(cap: usize) -> Self {
        Self {
            map: HashMap::new(),
            cap: cap.max(16),
            hits: 0,
            misses: 0,
            evictions: 0,
        }
    }

    /// Returns the value, or inserts it through `f`.
    pub fn get_or_insert_with(&mut self, key: ShapeKey, f: impl FnOnce() -> GlyphRun) -> &GlyphRun {
        if self.map.contains_key(&key) {
            self.hits += 1;
        } else {
            self.misses += 1;
            // `Default` leaves `cap == 0`; treat that as the minimum capacity.
            if self.map.len() >= self.cap.max(16) {
                // Evict an arbitrary entry (HashMap iteration order).
                if let Some(k) = self.map.keys().next().cloned() {
                    self.map.remove(&k);
                    self.evictions += 1;
                }
            }
            self.map.insert(key.clone(), f());
        }
        self.map.get(&key).expect("just inserted")
    }

    /// Clears entries (counters are kept; see [`ShapeCache::reset_stats`]).
    pub fn clear(&mut self) {
        self.map.clear();
    }

    /// Hit / miss / eviction counters and occupancy.
    pub fn debug_stats(&self) -> ShapeCacheStats {
        ShapeCacheStats {
            hits: self.hits,
            misses: self.misses,
            evictions: self.evictions,
            len: self.map.len(),
            capacity: self.cap.max(16),
        }
    }

    /// Resets hit / miss / eviction counters.
    pub fn reset_stats(&mut self) {
        self.hits = 0;
        self.misses = 0;
        self.evictions = 0;
    }

    pub fn len(&self) -> usize {
        self.map.len()
    }

    pub fn is_empty(&self) -> bool {
        self.map.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::text::shaper::shape_simple;

    fn key(t: &str) -> ShapeKey {
        ShapeKey {
            text: t.into(),
            px: 13,
        }
    }

    #[test]
    fn counts_hits_and_misses() {
        let mut c = ShapeCache::with_capacity(32);
        c.get_or_insert_with(key("a"), || shape_simple("a", 13.0));
        c.get_or_insert_with(key("a"), || panic!("should be cached"));
        c.get_or_insert_with(key("b"), || shape_simple("b", 13.0));
        c.get_or_insert_with(key("a"), || panic!("should be cached"));
        let st = c.debug_stats();
        assert_eq!((st.hits, st.misses, st.evictions, st.len), (2, 2, 0, 2));
        assert!((st.hit_rate() - 0.5).abs() < 1e-6);
        assert!(st.to_string().contains("2 hits / 2 misses"));
        c.reset_stats();
        assert_eq!(c.debug_stats().hits, 0);
        assert_eq!(c.len(), 2);
    }

    #[test]
    fn evictions_are_counted() {
        let mut c = ShapeCache::with_capacity(16);
        for i in 0..40 {
            let t = format!("k{i}");
            c.get_or_insert_with(key(&t), || shape_simple(&t, 13.0));
        }
        let st = c.debug_stats();
        assert_eq!(st.len, 16);
        assert_eq!(st.evictions, 24);
        assert_eq!(st.misses, 40);
        assert_eq!(ShapeCacheStats::default().hit_rate(), 0.0);
    }
}
