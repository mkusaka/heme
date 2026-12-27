//! `std.SlotMap`: values under keys that stay valid until the value is removed.
//!
//! Translated from `std/slot_map.blood`.
use crate::*;
/// Ends the free list, and is never a slot: a map holds at most `NO_SLOT` slots.
pub(crate) const NO_SLOT: u32 = u32::MAX;

/// Names one value of one [[SlotMap]] for as long as that value stays in it. The element type only
/// stops keys of different maps from mixing by accident: two `SlotMap<T>` of the same `T` hand out
/// equal keys, so keep each key with its map.
pub struct Key<T> {
    /// Generation in the high half, slot in the low half. Every key's generation is odd.
    pub(crate) word: u64,
    marker: std::marker::PhantomData<(T,)>,
}
impl<T> Clone for Key<T> {
    fn clone(&self) -> Self {
        *self
    }
}
impl<T> Copy for Key<T> {}
impl<T> std::fmt::Debug for Key<T> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Key").field("word", &self.word).finish()
    }
}

// Written out because the derives would ask `T: Discard`, and a key of a `linear` value is still a
// plain word.
impl<T> PartialEq for Key<T> {
    #[inline]
    fn eq(&self, other: &Self) -> bool {
        self.word == other.word
    }
}
impl<T> Eq for Key<T> {}

impl<T> rt::Hash for Key<T> {
    #[inline]
    fn hash(&self) -> u64 {
        rt::Hash::hash(&self.word)
    }
}

/// Prints the [[SlotMap.Key.raw]] word.
impl<T> std::fmt::Display for Key<T> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let mut s = Str::new();
        Piece::put(&self.word, &mut s);
        f.write_str(&s)
    }
}
impl<T> rt::Piece for Key<T> {
    fn size(&self) -> usize {
        0
    }
    fn put(&self, s: &mut Str) {
        s.push_str(&self.to_string());
    }
}

impl<T> Key<T> {
    /// This key as one word, for a poll token or a timer payload. Never zero.
    #[inline]
    pub fn raw(self) -> u64 {
        self.word
    }
}

impl<T> Key<T> {
    /// The key [[SlotMap.Key.raw]] came from, or `None` for a word no map ever hands out. Words are easy
    /// to guess and a guessed one can name a live value, so a word from a peer is input, not permission.
    #[inline]
    pub fn from_raw(raw: u64) -> Option<Key<T>> {
        if (raw >> 32) & 1 == 1 && raw & 0xffff_ffff != NO_SLOT as u64 {
            Some(Key {
                word: raw,
                marker: std::marker::PhantomData,
            })
        } else {
            None
        }
    }
}

impl<T> Key<T> {
    #[inline]
    pub(crate) fn slot(self) -> u64 {
        self.word & 0xffff_ffff
    }
}

/// Odd `gen`: occupied, and `at` indexes the dense columns. Even `gen`: free, and `at` is the next
/// free slot. Each insertion and each removal adds one, so a key matches its own occupancy only.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Slot {
    pub(crate) gen_: u32,
    pub(crate) at: u32,
}

/// Values of type `T` under keys the map assigns. Every operation but [[SlotMap.clear]] and
/// [[SlotMap.retain]] is O(1) (insertion amortized), and a map that shrinks and refills allocates
/// nothing.
#[derive(Debug)]
pub struct SlotMap<T> {
    pub(crate) values: Vec<T>,
    /// The key of each value, in the same order.
    pub(crate) keys: Vec<Key<T>>,
    pub(crate) slots: Vec<Slot>,
    pub(crate) free: u32,
}

impl<T> SlotMap<T> {
    /// Creates an empty map without allocating.
    pub fn new() -> SlotMap<T> {
        SlotMap {
            values: Vec::new(),
            keys: Vec::new(),
            slots: Vec::new(),
            free: NO_SLOT,
        }
    }
}

impl<T> SlotMap<T> {
    /// Creates an empty map with room for `cap` values.
    pub fn with_capacity(cap: u64) -> SlotMap<T> {
        let mut values = Vec::new();
        buf_reserve(&mut values, cap);
        SlotMap {
            values,
            keys: Vec::with_capacity(cap as usize),
            slots: Vec::with_capacity(cap as usize),
            free: NO_SLOT,
        }
    }
}

impl<T> SlotMap<T> {
    /// Number of values stored in `m`.
    #[inline]
    pub fn len(&self) -> u64 {
        self.keys.len() as u64
    }
}

impl<T> SlotMap<T> {
    /// Whether `m` holds no values.
    #[inline]
    pub fn is_empty(&self) -> bool {
        self.keys.is_empty()
    }
}

impl<T> SlotMap<T> {
    /// Opens a slot for the value about to land at the end of the dense columns, and records its key.
    #[inline]
    pub(crate) fn claim(&mut self) -> Key<T> {
        let at = self.keys.len() as u64 as u32;
        let mut slot = self.free;
        let mut gen_: u32 = 1;
        if slot == NO_SLOT {
            assert!((self.slots.len() as u64) < NO_SLOT as u64);
            slot = self.slots.len() as u64 as u32;
            self.slots.push(Slot { gen_, at });
        } else {
            let s = self.slots[slot as u64 as usize];
            gen_ = s.gen_ + 1;
            self.free = s.at;
            self.slots[slot as u64 as usize] = Slot { gen_, at };
        }
        let key = Key {
            word: (gen_ as u64) << 32 | slot as u64,
            marker: std::marker::PhantomData,
        };
        self.keys.push(key);
        key
    }
}

impl<T> SlotMap<T> {
    /// Stores `value` and returns the key that finds it until it is removed.
    ///
    /// Traps past `u32.MAX` slots.
    #[inline]
    pub fn insert(&mut self, value: T) -> Key<T> {
        let key = self.claim();
        self.values.push(value);
        key
    }
}

impl<T> SlotMap<T> {
    /// Where `key`'s value sits in [[SlotMap.values_view]], or `None` when `key` is stale. The position
    /// holds until the next removal, which is long enough to read a column kept beside the map.
    #[inline]
    pub fn index_of(&self, key: Key<T>) -> Option<u64> {
        let i = key.slot();
        if i >= self.slots.len() as u64 {
            return None;
        }
        let s = self.slots[i as usize];
        if s.gen_ as u64 == key.word >> 32 {
            Some(s.at as u64)
        } else {
            None
        }
    }
}

impl<T> SlotMap<T> {
    /// Whether `key` still names a value in `m`.
    #[inline]
    pub fn contains(&self, key: Key<T>) -> bool {
        matches!(self.index_of(key), Some(_))
    }
}

impl<T> SlotMap<T> {
    /// Borrows `key`'s value in place, or `None` when `key` is stale.
    #[inline]
    pub fn get_view(&self, key: Key<T>) -> Option<&T> {
        match self.index_of(key) {
            Some(at) => Some(&self.values[at as usize]),
            None => None,
        }
    }
}

impl<T> SlotMap<T> {
    /// Updates `key`'s value in place; fails `NotFound` when `key` is stale. Pairs with
    /// [[SlotMap.get_view]], as [[std.arena.Arena.update]].
    pub fn update<E>(
        &mut self,
        key: Key<T>,
        mut f: impl FnMut(&mut T) -> Result<(), E>,
    ) -> Result<(), rt::OneOf2<E, NotFound>> {
        let Some(at) = self.index_of(key) else {
            return Err(rt::OneOf2::B(NotFound {}));
        };
        f(&mut self.values[at as usize]).map_err(rt::OneOf2::A)?;
        Ok(())
    }
}

impl<T> SlotMap<T> {
    /// Closes the slot of the value at `at` and moves the last key into the gap; the caller moves the
    /// last value the same way. A slot whose generation wraps stays out of the free list for good.
    #[inline]
    pub(crate) fn release(&mut self, at: u64) {
        let slot = self.keys[at as usize].slot();
        let gen_ = self.slots[slot as usize].gen_.wrapping_add(1);
        let next = self.free;
        if gen_ != 0 {
            self.free = slot as u32;
        }
        self.slots[slot as usize] = Slot { gen_, at: next };
        let last = self.keys.len() as u64 - 1;
        if at != last {
            let moved = self.keys[last as usize];
            self.keys[at as usize] = moved;
            self.slots[moved.slot() as usize].at = at as u32;
        }
        self.keys.truncate(last as usize);
    }
}

impl<T> SlotMap<T> {
    /// Takes the value at `at` out and moves the last value into the gap, as [[SlotMap.release]] did to
    /// the keys.
    #[inline]
    pub(crate) fn take_last_into(&mut self, at: u64) -> T {
        let last = self.values.len() as u64 - 1;
        if at != last {
            self.values.swap(at as usize, last as usize);
        }
        self.values.pop().expect("pop of an empty buffer")
    }
}

impl<T> SlotMap<T> {
    /// Takes `key`'s value out, or answers `None` when `key` is stale. The last value moves into the
    /// gap.
    #[inline]
    pub fn remove(&mut self, key: Key<T>) -> Option<T> {
        match self.index_of(key) {
            Some(at) => {
                self.release(at);
                Some(self.take_last_into(at))
            }
            None => None,
        }
    }
}

impl<T> SlotMap<T> {
    /// Every value, contiguous, in no promised order.
    #[inline]
    pub fn values_view(&self) -> &[T] {
        &self.values[..self.values.len()]
    }
}

impl<T> SlotMap<T> {
    /// Every value for changing in place, in the order of [[SlotMap.values_view]].
    #[inline]
    pub fn values_mut(&mut self) -> &mut [T] {
        let n = self.values.len() as u64;
        &mut self.values[..n as usize]
    }
}

impl<T> SlotMap<T> {
    /// The key of each value in [[SlotMap.values_view]], in the same order.
    #[inline]
    pub fn keys_view(&self) -> &[Key<T>] {
        &self.keys
    }
}

impl<T> SlotMap<T> {
    /// Removes every value `keep` answers `false` for. Each value is asked once; when `keep` fails, the
    /// values already refused are gone and the rest stay.
    pub fn retain<E>(&mut self, mut keep: impl FnMut(&T) -> Result<bool, E>) -> Result<(), E> {
        let mut at: u64 = 0;
        while at < self.values.len() as u64 {
            if keep(&self.values[at as usize])? {
                at += 1;
            } else {
                self.release(at);
                let _ = self.take_last_into(at);
            }
        }
        Ok(())
    }
}

impl<T> SlotMap<T> {
    /// Removes every value and keeps the memory. Keys handed out before stay stale.
    pub fn clear(&mut self) {
        while !self.keys.is_empty() {
            {
                let at = self.keys.len() as u64 - 1;
                self.release(at)
            };
        }
        self.values.clear();
    }
}

impl<T> SlotMap<T> {
    /// Ends the map and hands over its values, in the order of [[SlotMap.values_view]]. This is how a map
    /// of `linear` values ends.
    pub fn into_values(self) -> Vec<T> {
        let SlotMap { values, .. } = self;
        values
    }
}

#[cfg(test)]
mod tests;
