//! A cache of compiled patterns and formats, bounded in number and size.

use std::borrow::Borrow;
use std::hash::Hash;
use std::rc::Rc;

use hashbrown::HashMap;

pub const MAX_ENTRIES: usize = 256;
pub const MAX_BYTES: usize = 8 << 20;

struct Entry<V> {
    value: Rc<V>,
    cost: usize,
    /// When it was last used.
    stamp: u64,
}

/// Entries that someone else holds stay; of the others, the one unused for the longest
/// time goes first.
pub struct Lru<K, V> {
    map: HashMap<K, Entry<V>>,
    /// Size of all entries.
    bytes: usize,
    clock: u64,
    /// Size of what is kept elsewhere but shares the limit.
    reserved: usize,
}

impl<K: Hash + Eq + Clone, V> Lru<K, V> {
    pub fn new(reserved: usize) -> Lru<K, V> {
        Lru {
            map: HashMap::new(),
            bytes: 0,
            clock: 0,
            reserved,
        }
    }

    pub fn get<Q: Hash + Eq + ?Sized>(&mut self, key: &Q) -> Option<Rc<V>>
    where
        K: Borrow<Q>,
    {
        let e = self.map.get_mut(key)?;
        self.clock += 1;
        e.stamp = self.clock;
        Some(e.value.clone())
    }

    fn oldest_free(&self) -> Option<&K> {
        let free = |e: &&Entry<V>| Rc::strong_count(&e.value) == 1;
        let entries = self.map.iter().filter(|(_, e)| free(e));
        entries.min_by_key(|(_, e)| e.stamp).map(|(k, _)| k)
    }

    /// Returns `None`, having dropped nothing in use, when there is no room.
    pub fn insert(&mut self, key: K, value: V, cost: usize) -> Option<Rc<V>> {
        let limit = MAX_BYTES.checked_sub(self.reserved + cost)?;
        let held = self.map.values().filter(|e| Rc::strong_count(&e.value) > 1);
        if held.map(|e| e.cost).sum::<usize>() > limit {
            return None;
        }
        while self.bytes > limit || self.map.len() >= MAX_ENTRIES {
            let key = self.oldest_free()?.clone();
            self.bytes -= self.map.remove(&key)?.cost;
        }
        self.clock += 1;
        self.bytes += cost;
        let value = Rc::new(value);
        let entry = Entry {
            value: value.clone(),
            cost,
            stamp: self.clock,
        };
        self.map.insert(key, entry);
        Some(value)
    }

    #[cfg(test)]
    pub fn len(&self) -> usize {
        self.map.len()
    }

    #[cfg(test)]
    pub fn bytes(&self) -> usize {
        self.bytes
    }

    /// The entry that would go first.
    #[cfg(test)]
    pub fn next_victim(&self) -> Option<&K> {
        self.oldest_free()
    }
}
