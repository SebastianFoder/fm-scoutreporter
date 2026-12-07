//! Small shared helpers: a sharded concurrent cache, an insertion-ordered set and the step timer.

use std::hash::Hash;
use std::sync::Mutex;
use std::time::Instant;

use rustc_hash::{FxHashMap, FxHashSet};

use crate::date::fmt::n0;

const SHARDS: usize = 64;

/// A concurrent "get or add" cache (as .NET's ConcurrentDictionary.GetOrAdd): the value is made
/// outside the lock, and when two threads make one for the same key, the first stored wins.
pub struct ShardedMap<K, V> {
    shards: Box<[Mutex<FxHashMap<K, V>>]>,
}

impl<K: Hash + Eq + Copy + Into<u64>, V: Clone> ShardedMap<K, V> {
    pub fn new() -> Self {
        ShardedMap { shards: (0..SHARDS).map(|_| Mutex::new(FxHashMap::default())).collect() }
    }

    #[inline]
    fn shard(&self, k: K) -> &Mutex<FxHashMap<K, V>> {
        let h = k.into().wrapping_mul(0x9E37_79B9_7F4A_7C15);
        &self.shards[(h >> 58) as usize % SHARDS]
    }

    pub fn get_or_add(&self, k: K, make: impl FnOnce(K) -> V) -> V {
        let shard = self.shard(k);
        if let Some(v) = shard.lock().unwrap().get(&k) {
            return v.clone();
        }
        let v = make(k);
        shard.lock().unwrap().entry(k).or_insert(v).clone()
    }

    pub fn clear(&self) {
        for s in self.shards.iter() {
            s.lock().unwrap().clear();
        }
    }
}

impl<K: Hash + Eq + Copy + Into<u64>, V: Clone> Default for ShardedMap<K, V> {
    fn default() -> Self {
        Self::new()
    }
}

/// A set that remembers the order things were first added in (as .NET's HashSet without removals).
#[derive(Default)]
pub struct OrderedSet<T> {
    seen: FxHashSet<T>,
    pub items: Vec<T>,
}

impl<T: Hash + Eq + Copy> OrderedSet<T> {
    pub fn new() -> Self {
        OrderedSet { seen: FxHashSet::default(), items: Vec::new() }
    }
    pub fn add(&mut self, v: T) -> bool {
        if self.seen.insert(v) {
            self.items.push(v);
            true
        } else {
            false
        }
    }
    pub fn contains(&self, v: &T) -> bool {
        self.seen.contains(v)
    }
    pub fn len(&self) -> usize {
        self.items.len()
    }
    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }
}

/// Times the steps of a scan: each lap records the time since the previous one.
pub struct StepTimer {
    clock: Instant,
    last: i64,
}

impl Default for StepTimer {
    fn default() -> Self {
        Self::new()
    }
}

impl StepTimer {
    pub fn new() -> StepTimer {
        StepTimer { clock: Instant::now(), last: 0 }
    }

    pub fn lap(&mut self, into: &mut Vec<(String, i64)>, step: &str) {
        let now = self.clock.elapsed().as_millis() as i64;
        into.push((step.to_string(), now - self.last));
        self.last = now;
    }

    /// "open 120 ms, find 830 ms, ..." for logs.
    pub fn format(timings: &[(String, i64)]) -> String {
        timings.iter().map(|(s, ms)| format!("{s} {} ms", n0(*ms))).collect::<Vec<_>>().join(", ")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn step_timings_are_listed_in_order() {
        let mut timings = Vec::new();
        let mut steps = StepTimer::new();
        steps.lap(&mut timings, "find");
        steps.lap(&mut timings, "read people");
        assert_eq!(timings.iter().map(|t| t.0.as_str()).collect::<Vec<_>>(), ["find", "read people"]);
        assert!(timings.iter().all(|t| t.1 >= 0));
        assert_eq!(
            StepTimer::format(&[("find".to_string(), 1250), ("write".to_string(), 30)]),
            "find 1,250 ms, write 30 ms"
        );
    }

    #[test]
    fn sharded_map_keeps_the_first_value() {
        let m: ShardedMap<u64, u32> = ShardedMap::new();
        assert_eq!(m.get_or_add(5, |_| 1), 1);
        assert_eq!(m.get_or_add(5, |_| 2), 1);
    }
}
