//! Translated from `std.SecureMap`.
pub use crate::made::types::*;
use crate::*;
use std::sync::{Arc, Mutex};

// std/map/secure.blood
impl<K, V> SecureMap<K, V> {
    /// Remove every entry while preserving the map's `SipKey` and allocated slot capacity.
    pub fn clear(&mut self) {
        if self.keys.is_empty() {
            return;
        }
        self.keys.truncate(0);
        self.values.truncate(0);
        self.hashes.truncate(0);
        let cap: u64 = self.slots.len() as u64;
        if cap != 0 {
            rt::sm_clear_tables(self, cap);
        }
    }
}

// std/map/secure.blood
impl<K, V> SecureMap<K, V> {
    #[inline(always)]
    pub fn contains(&self, k: &K) -> bool
    where
        K: PartialEq + SipHash,
    {
        rt::sm_seek(self, k) != rt::SM_NONE
    }
}

// std/map/secure.blood
impl<V> SecureMap<Str, V> {
    /// Whether `m` contains `key`, probed by borrowed `view str` with zero allocations.
    #[inline]
    pub fn contains_str(&self, key: &str) -> bool {
        rt::sm_seek(self, key) != rt::SM_NONE
    }
}

// std/map/secure.blood
impl<K, V> SecureMap<K, V> {
    /// An owned clone of the value for `k`, or `.None` when absent. The clone is explicit and names
    /// its cost; [[SecureMap.get_view]] borrows the value instead and copies nothing.
    #[inline(always)]
    pub fn get_cloned(&self, k: &K) -> Option<V>
    where
        K: PartialEq + SipHash,
        V: Clone,
    {
        let e: u64 = rt::sm_seek(self, k);
        if e < self.values.len() as u64 {
            Some(self.values[e as usize].clone())
        } else {
            None
        }
    }
}

// std/map/secure.blood
impl<V> SecureMap<Str, V> {
    /// An owned clone of the value at `key` in a `SecureMap<str, V>`, probed by borrowed `view str`
    /// without cloning `key`, or `.None` when absent; [[SecureMap.get_view_str]] borrows instead.
    #[inline]
    pub fn get_cloned_str(&self, key: &str) -> Option<V>
    where
        V: Clone,
    {
        let e: u64 = rt::sm_seek(self, key);
        if e < self.values.len() as u64 {
            Some(self.values[e as usize].clone())
        } else {
            None
        }
    }
}

// std/map/secure.blood
impl<K, V> SecureMap<K, V> {
    /// Borrows the value at `k` in place as `view V` without copying, or `.None` when absent.
    #[inline(always)]
    pub fn get_view<'a>(&'a self, k: &'a K) -> Option<&'a V>
    where
        K: PartialEq + SipHash,
    {
        let e: u64 = rt::sm_seek(self, k);
        if e != rt::SM_NONE {
            Some(&self.values[e as usize])
        } else {
            None
        }
    }
}

// std/map/secure.blood
impl<V> SecureMap<Str, V> {
    /// Borrows the value at `key` in a `SecureMap<str, V>` as `view V` by borrowed `view str` with
    /// zero copies, or `.None` when absent.
    #[inline]
    pub fn get_view_str<'a>(&'a self, key: &'a str) -> Option<&'a V> {
        let e: u64 = rt::sm_seek(self, key);
        if e != rt::SM_NONE {
            Some(&self.values[e as usize])
        } else {
            None
        }
    }
}

// std/map/secure.blood
impl<V> SecureMap<Vec<u8>, V> {
    /// The entry index of the `Vec<u8>` key matching borrowed `k`, or `std.NotFound`, hashed with
    /// `m`'s `SipKey` without copying or allocating `k`.
    #[inline]
    pub fn index_of_slice(&self, k: &[u8]) -> Result<u64, NotFound> {
        let e: u64 = rt::sm_seek_slice::<V>(self, k);
        if e != rt::SM_NONE {
            Ok(e)
        } else {
            Err(NotFound {})
        }
    }
}

// std/map/secure.blood
impl<V> SecureMap<Vec<u8>, V> {
    /// The entry index of the `Vec<u8>` key matching borrowed `k`, or `.None`, hashed with `m`'s
    /// `SipKey` without copying or allocating `k`.
    #[inline]
    pub fn index_of_slice_opt(&self, k: &[u8]) -> Option<u64> {
        let e: u64 = rt::sm_seek_slice::<V>(self, k);
        if e != rt::SM_NONE { Some(e) } else { None }
    }
}

// std/map/secure.blood
impl<V> SecureMap<Str, V> {
    /// The entry index of `key` in a `SecureMap<str, V>` by borrowed `view str`, or `.None`.
    #[inline]
    pub fn index_of_str_opt(&self, key: &str) -> Option<u64> {
        let e: u64 = rt::sm_seek(self, key);
        if e != rt::SM_NONE { Some(e) } else { None }
    }
}

// std/map/secure.blood
impl<K, V> SecureMap<K, V> {
    /// Sets `k` to `v`: a new key goes last and an existing one keeps its place, the same split
    /// `std.Map.insert` makes.
    #[inline(always)]
    pub fn insert(&mut self, k: K, v: V)
    where
        K: PartialEq + SipHash,
    {
        let _ = rt::SecureMap::put(self, k, v);
    }
}

// std/map/secure.blood
impl<K, V> SecureMap<K, V> {
    #[inline]
    pub fn len(&self) -> u64 {
        self.keys.len() as u64
    }
}

// std/map/secure.blood
impl<K, V> SecureMap<K, V> {
    /// Sets `k` to `v` and returns its entry index, like `std.Map.put`: a new key goes last, an
    /// existing one keeps its place, so one probe both writes and addresses the entry. One control
    /// window at the home slot settles an overwrite of its first match and a new key with a free slot
    /// in reach; collisions, longer runs and growth go out of line. A match in the home lane reads
    /// slot `home` itself, as [[sm_seek]] does.
    #[inline(always)]
    pub fn put(&mut self, k: K, v: V) -> u64
    where
        K: PartialEq + SipHash,
    {
        let cap: u64 = self.slots.len() as u64;
        if cap == 0 {
            return rt::sm_insert_small(self, k, v);
        }
        let key: SipKey = self.key;
        let h: u64 = rt::SipHash::sip_hash(&k, key);
        let mask: u64 = cap.wrapping_sub(1);
        let home: u64 = h & mask;
        let n: u64 = self.keys.len() as u64;
        let w: u64 = rt::sm_window(&self.ctrl, home);
        let ms: u64 = rt::sm_match(w, rt::sm_h2(h));
        if ms == 0 {
            let free: u64 = w & rt::SM_HI;
            if free != 0 && n < cap.wrapping_sub((cap >> 2)) {
                self.keys.push(k);
                self.values.push(v);
                self.hashes.push(h);
                rt::sm_fill_slot(
                    &mut self.slots,
                    &mut self.ctrl,
                    rt::sm_lane_slot(home, free, mask),
                    h,
                    n,
                );
                return n;
            }
        } else if (ms & rt::SM_HOME) != 0 {
            let e: u64 = rt::sm_slot_entry(self, home, h, &k);
            if e != rt::SM_NONE {
                self.values[e as usize] = v;
                return e;
            }
        } else {
            let e: u64 = rt::sm_slot_entry(self, rt::sm_lane_slot(home, ms, mask), h, &k);
            if e != rt::SM_NONE {
                self.values[e as usize] = v;
                return e;
            }
        }
        rt::sm_insert_slow(self, k, v, h)
    }
}

// std/map/secure.blood
impl<K, V> SecureMap<K, V> {
    /// Remove `k` via backward-shift deletion and return its value, or `.None` when absent. The last
    /// entry moves into the gap, so the order changes.
    pub fn remove(&mut self, k: &K) -> Option<V>
    where
        K: PartialEq + SipHash,
    {
        if self.slots.is_empty() {
            return rt::sm_remove_small(self, k);
        }
        let key: SipKey = self.key;
        let hole: u64 = rt::sm_find_slot(self, k, rt::SipHash::sip_hash(k, key));
        if hole == rt::SM_NONE {
            return None;
        }
        let entry: u64 = (self.slots[hole as usize] & rt::SM_IDX_MASK).wrapping_sub(1);
        Some(rt::sm_delete_at::<K, V>(self, hole, entry))
    }
}

// std/map/secure.blood
impl<K, V> SecureMap<K, V> {
    /// Create an empty `SecureMap` with an explicit `SipKey` (deterministic; `const`-VM safe).
    #[inline]
    pub fn with_key(key: SipKey) -> SecureMap<K, V> {
        SecureMap {
            key,
            keys: Vec::new(),
            values: Vec::new(),
            hashes: Vec::new(),
            slots: Vec::new(),
            ctrl: Vec::new(),
        }
    }
}

// std/map/secure.blood
impl<K, V> SecureMap<K, V> {
    /// Create a `SecureMap` with an explicit `SipKey` and room for at least `cap` entries.
    pub fn with_key_and_capacity(key: SipKey, cap: u64) -> SecureMap<K, V> {
        if cap == 0 {
            return rt::SecureMap::with_key(key);
        }
        let slot_cap: u64 = rt::sm_capacity_for(cap);
        // Reserve one spare slot so overwriting in a full pre-sized map does not reallocate.
        SecureMap {
            key,
            keys: Vec::with_capacity(cap as usize),
            // Reserve one spare slot so overwriting in a full pre-sized map does not reallocate.
            values: Vec::with_capacity((cap + 1) as usize),
            hashes: Vec::with_capacity(cap as usize),
            slots: vec![0; slot_cap as usize],
            ctrl: vec![rt::SM_EMPTY; (slot_cap + rt::SM_GROUP) as usize],
        }
    }
}
