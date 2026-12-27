//! Translated from `std/map/ops.blood`.
use super::*;

impl<K, V> Map<K, V> {
    #[inline]
    pub fn index_of_opt<Q: ?Sized + PartialEq + Hash>(&self, k: &Q) -> Option<u64>
    where
        K: PartialEq + Hash + Borrow<Q>,
    {
        let i: u64 = seek::<K, V, _>(self, k);
        if i == NO_ENTRY { None } else { Some(i) }
    }
}

impl<V> Map<Str, V> {
    /// The entry index of `key` in a `Map<str, V>` by borrowed `view str`, as `Option<u64>`.
    #[inline]
    pub fn index_of_str_opt(&self, key: &str) -> Option<u64> {
        let i: u64 = seek_str::<V>(self, key);
        if i == NO_ENTRY { None } else { Some(i) }
    }
}

impl<T, V> Map<Vec<T>, V> {
    /// The entry index matching the borrowed slice `k`, or `None`, without copying the key.
    #[inline]
    pub fn index_of_slice_opt(&self, k: &[T]) -> Option<u64>
    where
        T: PartialEq + Hash,
    {
        self.index_of_slice(k).ok()
    }
}

/// Outcome of an inline 16-lane home-group check for [[std.Map.ensure]] and [[std.Map.ensure_default]].
#[derive(Clone, Copy, Debug)]
pub(super) enum MapHome {
    Hit(u64),
    Empty(u64),
    Slow,
}

/// Writes `(k, v)` into a proven-free `0x80` lane `slot` (`(wi << 3) | lane8`) of `m.ctrl`,
/// decrementing `growth_left` and returning the new dense entry index.
#[inline(always)]
pub(super) fn map_commit_home<K, V>(m: &mut Map<K, V>, slot: u64, mixed: u64, k: K, v: V) -> u64 {
    let n: u64 = m.keys.len() as u64;
    m.growth_left = m.growth_left.wrapping_sub(1);
    let wi: u64 = slot >> 3;
    let sh: u64 = (slot & 7) << 3;
    m.ctrl[wi as usize] = m.ctrl[wi as usize] ^ (0x80 | swar_h2(mixed)).wrapping_shl(sh as u32);
    m.idx[slot as usize] = n as u32;
    buf_push(&mut m.hash_lo, mixed as u32);
    buf_push(&mut m.keys, k);
    buf_push(&mut m.values, v);
    n
}

/// Single-group inline 16-lane check for [[std.Map.ensure]] and [[std.Map.ensure_default]]: returns
/// `Hit` on a first-lane `h2` + `hash_lo` + `Eq` match (even when `growth_left <= 0`), `Empty` when
/// no lane in the 16-slot home group matches `k`, `TOMB_BIT` is clear (`growth_left > 0`), and a
/// free `0x80` lane exists anywhere in the 16-slot home group, or `Slow` otherwise.
#[inline]
pub(super) fn map_ensure_home<K: PartialEq + Hash + Borrow<Q>, V, Q: ?Sized + PartialEq + Hash>(
    m: &Map<K, V>,
    k: &Q,
    mixed: u64,
) -> MapHome {
    let nw: u64 = m.ctrl.len() as u64;
    if nw >= 2 {
        let g2: u64 = mixed & nw.wrapping_sub(2);
        let v0: U8x16 = ctrl_load16(&m.ctrl, g2);
        let ms: u32 = ctrl_match16(v0, swar_h2(mixed) as u8);
        if ms != 0 {
            let s: u64 = (g2 << 3).wrapping_add(ms.trailing_zeros() as u32 as u64);
            if s >= m.idx.len() as u64 {
                return MapHome::Slow;
            }
            let e0: u64 = m.idx[s as usize] as u64;
            if e0 >= m.keys.len() as u64 || e0 >= m.hash_lo.len() as u64 {
                return MapHome::Slow;
            }
            if m.hash_lo[e0 as usize] == mixed as u32 && Hash::same(m.keys[e0 as usize].borrow(), k)
            {
                return MapHome::Hit(e0);
            }
            if (ms & ms.wrapping_sub(1)) != 0 {
                return MapHome::Slow;
            }
        }
        if m.growth_left as i64 > 0 {
            let free: u32 = ctrl_empty16(v0);
            if free != 0 {
                return MapHome::Empty((g2 << 3).wrapping_add(free.trailing_zeros() as u32 as u64));
            }
        }
    }
    MapHome::Slow
}

impl<K, V> Map<K, V> {
    /// Ensures `k` is present (inserting `init` when absent) in a single probe and returns its entry
    /// index `i`, so callers can change that entry in place with zero COW clone and zero rehash.
    #[inline]
    pub fn ensure(&mut self, k: K, init: V) -> u64
    where
        K: PartialEq + Hash,
    {
        let mixed: u64 = swar_mix(Hash::hash(&k));
        match map_ensure_home::<K, V, _>(self, &k, mixed) {
            MapHome::Hit(index) => index,
            MapHome::Empty(slot) => map_commit_home::<K, V>(self, slot, mixed, k, init),
            MapHome::Slow => Map::<K, V>::ensure_slow(self, k, init, mixed),
        }
    }
}

impl<K, V> Map<K, V> {
    pub(super) fn ensure_slow(&mut self, k: K, init: V, mixed: u64) -> u64
    where
        K: PartialEq + Hash,
    {
        let nw: u64 = self.ctrl.len() as u64;
        if nw < 2 {
            map_init_first::<K, V>(self, k, init, mixed);
            return 0;
        }
        match map_probe_hashed::<K, V, _>(self, &k, mixed) {
            MapSlot::Occupied { index, .. } => index as u64,
            MapSlot::Vacant {
                slot,
                tag,
                group,
                rehash,
            } => map_place_vacant::<K, V>(self, slot, tag, group, rehash, k, init),
        }
    }
}

impl<V> Map<Str, V> {
    /// Ensures `key` is present in a `Map<str, V>` by borrowed `view str` in a single probe: zero
    /// string clone and zero heap allocations on hit; allocates an owned `str` key only on a miss.
    #[inline(always)]
    pub fn ensure_str(&mut self, key: &str, val: V) -> u64 {
        match probe_str_home(&self.ctrl, &self.idx, &self.keys, key) {
            SeekStrHome::Hit(index) => index,
            SeekStrHome::EmptyGroup { slot, mixed } => {
                ensure_str_miss_v::<V>(self, key, val, slot, mixed)
            }
            SeekStrHome::Slow(mixed) => ensure_str_slow_v::<V>(self, key, val, mixed),
            SeekStrHome::Cold => ensure_str_cold_v::<V>(self, key, val),
        }
    }
}

impl<K, V> Map<K, V> {
    /// Ensures `k` is present (inserting `V.default()` on a miss) in a single probe and returns its
    /// entry index `i` for zero-COW in-place mutation of that entry (e.g. `m.push_at(i, x)`).
    #[inline]
    pub fn ensure_default(&mut self, k: K) -> u64
    where
        K: PartialEq + Hash,
        V: Default,
    {
        let mixed: u64 = swar_mix(Hash::hash(&k));
        match map_ensure_home::<K, V, _>(self, &k, mixed) {
            MapHome::Hit(index) => index,
            MapHome::Empty(slot) => {
                let v: V = Default::default();
                map_commit_home::<K, V>(self, slot, mixed, k, v)
            }
            MapHome::Slow => Map::<K, V>::ensure_default_slow(self, k, mixed),
        }
    }
}

impl<K, V> Map<K, V> {
    pub(super) fn ensure_default_slow(&mut self, k: K, mixed: u64) -> u64
    where
        K: PartialEq + Hash,
        V: Default,
    {
        let nw: u64 = self.ctrl.len() as u64;
        if nw < 2 {
            let v: V = Default::default();
            map_init_first::<K, V>(self, k, v, mixed);
            return 0;
        }
        match map_probe_hashed::<K, V, _>(self, &k, mixed) {
            MapSlot::Occupied { index, .. } => index as u64,
            MapSlot::Vacant {
                slot,
                tag,
                group,
                rehash,
            } => {
                let v: V = Default::default();
                map_place_vacant::<K, V>(self, slot, tag, group, rehash, k, v)
            }
        }
    }
}

impl<K, T> Map<K, Vec<T>> {
    /// Appends `item` to the `Vec<T>` stored at `k` in place with zero COW clone, creating an
    /// empty `Vec<T>` first when `k` is absent.
    pub fn push_entry(&mut self, k: K, item: T)
    where
        K: PartialEq + Hash,
    {
        let i: u64 = self.ensure_default(k);
        self.values[i as usize].push(item);
    }
}

impl<K, T> Map<K, Vec<T>> {
    /// Appends `item` to the `Vec<T>` at entry index `i`: the append when the caller already probed.
    /// Traps `bounds_check` past the end.
    #[inline]
    pub fn push_at(&mut self, i: u64, item: T) {
        self.values[i as usize].push(item);
    }
}

impl<K, T> Map<K, Vec<T>> {
    /// Removes and returns the last item of the `Vec<T>` at entry index `i`, or `NotFound` when it is
    /// empty; the whole `Vec` stays where it is. Traps `bounds_check` past the end.
    pub fn pop_at(&mut self, i: u64) -> Result<T, NotFound> {
        self.values[i as usize].pop().ok_or(NotFound {})
    }
}

impl<K, V> Map<K, V> {
    /// Runs `f` on the value at entry index `i` lent as `mut`, in place and without copying the entry:
    /// a nested container or a scalar is changed where the table holds it. Traps `bounds_check` past
    /// the end.
    pub fn with_value_mut(&mut self, i: u64, mut f: impl FnMut(&mut V)) {
        f(&mut self.values[i as usize]);
    }
}

impl<K, V> Map<K, V> {
    /// Sets the value at `k`, replacing an existing entry where it stands and appending a new one last,
    /// and returns its entry index: one probe where `index_of_opt` then `insert` probes twice.
    /// Places proven misses across all 16 lanes of the home SIMD group without reloading `m.ctrl` for
    /// the emptiness check, and defers `h2` + `hash_lo` hits and multi-match collisions to
    /// [[std.Map.put_slow]] so inline `put` and [[std.Map.insert]] stay free of `Eq`/`values.set` spills.
    #[inline]
    pub fn put(&mut self, k: K, v: V) -> u64
    where
        K: PartialEq + Hash,
    {
        let mixed: u64 = swar_mix(Hash::hash(&k));
        let nw: u64 = self.ctrl.len() as u64;
        if nw >= 2 && self.growth_left as i64 > 0 {
            let g2: u64 = mixed & nw.wrapping_sub(2);
            let v0: U8x16 = ctrl_load16(&self.ctrl, g2);
            let ms: u32 = ctrl_match16(v0, swar_h2(mixed) as u8);
            if ms != 0 {
                if (ms & ms.wrapping_sub(1)) != 0 {
                    return Map::<K, V>::put_slow(self, k, v, mixed);
                }
                let e0: u64 = self.idx
                    [((g2 << 3) | (ms.trailing_zeros() as u32 & 15) as u64) as usize]
                    as u64;
                if self.hash_lo[e0 as usize] == mixed as u32 {
                    return Map::<K, V>::put_slow(self, k, v, mixed);
                }
            }
            let free: u32 = ctrl_empty16(v0);
            if free != 0 {
                return map_commit_home::<K, V>(
                    self,
                    (g2 << 3) | (free.trailing_zeros() as u32 & 15) as u64,
                    mixed,
                    k,
                    v,
                );
            }
        }
        Map::<K, V>::put_slow(self, k, v, mixed)
    }
}

impl<K, V> Map<K, V> {
    /// Out-of-line continuation for [[std.Map.put]] and [[std.Map.insert]]: handles empty tables,
    /// `h2` matches (overwrites and tag collisions), full home groups, and growth reindexes.
    pub(super) fn put_slow(&mut self, k: K, v: V, mixed: u64) -> u64
    where
        K: PartialEq + Hash,
    {
        let nw: u64 = self.ctrl.len() as u64;
        if nw < 2 {
            map_init_first::<K, V>(self, k, v, mixed);
            return 0;
        }
        match map_probe_hashed::<K, V, _>(self, &k, mixed) {
            MapSlot::Occupied { index, .. } => {
                let e: u64 = index as u64;
                self.values[e as usize] = v;
                e
            }
            MapSlot::Vacant {
                slot,
                tag,
                group,
                rehash,
            } => map_place_vacant::<K, V>(self, slot, tag, group, rehash, k, v),
        }
    }
}

/// Moves `v` into `values[i]` and returns the previous value without copying it: `reindex` keeps
/// `m.values` reserved to `max_load + 1` at 75% max load (and `reserve` adds +1), so the
/// scratch push at the tail never allocates.
#[inline]
pub(super) fn swap_out_val<V>(values: &mut Vec<V>, i: u64, v: V) -> V {
    let last: u64 = values.len() as u64;
    values.push(v);
    {
        let s = &mut values[..(last + 1) as usize];
        s.swap(i as usize, last as usize);
    }
    values.pop().expect("pop of an empty buffer")
}

impl<K, V> Map<K, V> {
    /// Replaces the value at `k` in place in a single probe (inserting when absent) and returns the
    /// uniquely owned previous value, preserving insertion order with zero rehash or value copy on hit.
    /// On a proven miss (no matching lane in the 16-slot home group, no tombstones, and a free lane in
    /// that group), commits inline via [[map_commit_home]] without calling [[std.Map.replace_slow]].
    #[inline]
    pub fn replace(&mut self, k: K, v: V) -> Option<V>
    where
        K: PartialEq + Hash,
    {
        let mixed: u64 = swar_mix(Hash::hash(&k));
        let nw: u64 = self.ctrl.len() as u64;
        if nw >= 2 {
            let g2: u64 = mixed & nw.wrapping_sub(2);
            let v0: U8x16 = ctrl_load16(&self.ctrl, g2);
            let ms: u32 = ctrl_match16(v0, swar_h2(mixed) as u8);
            let multi: bool = if ms != 0 {
                let s: u64 = (g2 << 3).wrapping_add(ms.trailing_zeros() as u32 as u64);
                if s < self.idx.len() as u64 {
                    let e0: u64 = self.idx[s as usize] as u64;
                    if e0 < self.keys.len() as u64
                        && e0 < self.values.len() as u64
                        && self.keys[e0 as usize] == k
                    {
                        return Some(swap_out_val::<V>(&mut self.values, e0, v));
                    }
                }
                (ms & ms.wrapping_sub(1)) != 0
            } else {
                false
            };
            if !multi && self.growth_left as i64 > 0 {
                let free: u32 = ctrl_empty16(v0);
                if free != 0 {
                    let _ = map_commit_home::<K, V>(
                        self,
                        (g2 << 3).wrapping_add(free.trailing_zeros() as u32 as u64),
                        mixed,
                        k,
                        v,
                    );
                    return None;
                }
            }
        }
        Map::<K, V>::replace_slow(self, k, v, mixed)
    }
}

impl<K, V> Map<K, V> {
    pub(super) fn replace_slow(&mut self, k: K, v: V, mixed: u64) -> Option<V>
    where
        K: PartialEq + Hash,
    {
        let nw: u64 = self.ctrl.len() as u64;
        if nw < 2 {
            map_init_first::<K, V>(self, k, v, mixed);
            return None;
        }
        match map_probe_hashed::<K, V, _>(self, &k, mixed) {
            MapSlot::Occupied { index, .. } => {
                Some(swap_out_val::<V>(&mut self.values, index as u64, v))
            }
            MapSlot::Vacant {
                slot,
                tag,
                group,
                rehash,
            } => {
                let _ = map_place_vacant::<K, V>(self, slot, tag, group, rehash, k, v);
                None
            }
        }
    }
}

impl<K, V> Map<K, V> {
    /// Removes and returns the value at `k` without cloning it, or `fallback` when `k` is absent.
    /// [[std.Map.remove]] moves the last entry into the hole, which can change iteration order.
    /// Reinserting `k` appends it. To update in place, use [[std.Map.with_value_mut]] by index
    /// or [[std.Map.update_or_insert]] or [[std.Map.replace]] by key. To remove while preserving
    /// order, use [[std.Map.shift_remove]].
    pub fn take_or<Q: ?Sized + PartialEq + Hash>(&mut self, k: &Q, fallback: V) -> V
    where
        K: PartialEq + Hash + Borrow<Q>,
    {
        self.remove(k).unwrap_or(fallback)
    }
}

impl<K, V> Map<K, V> {
    /// Like [[std.Map.take_or]], but returns `V.default()` when `k` is absent.
    /// [[std.Map.remove]] moves the last entry into the hole; reinserting `k` appends it.
    /// Use [[std.Map.shift_remove]] to preserve order on removal.
    pub fn take_or_default<Q: ?Sized + PartialEq + Hash>(&mut self, k: &Q) -> V
    where
        K: PartialEq + Hash + Borrow<Q>,
        V: Default,
    {
        self.remove(k).unwrap_or_else(|| Default::default())
    }
}
