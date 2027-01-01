//! Translated from `std/map/writes.blood`.
use super::*;

/// Outcome of an inline `0..=16` byte borrowed-`str` home-group probe:
/// - `Hit`: matched at dense entry `index`.
/// - `EmptyGroup`: zero lanes in the home group equal `key`, and `slot` is the first `0x80` lane
///   in the 16-slot home group (proving absence for lookups, and ready for direct home placement
///   when `TOMB_BIT` is clear and `growth_left > 0`).
/// - `Slow`: multi-match `h2` collision or full/tombstoned home group (`mixed` already computed,
///   first `h2` lane already rejected).
/// - `Cold`: empty table (`ctrl.len() < 2`) or key longer than 16 bytes.
#[derive(Clone, Copy, Debug)]
pub(super) enum SeekStrHome {
    Hit(u64),
    EmptyGroup { slot: u64, mixed: u64 },
    Slow(u64),
    Cold,
}

/// Finishes a home-group probe when `ms == 0`, the first matching lane did not equal `key`, or
/// (defensively) `s >= idx.len()` or `e0 >= keys.len()`. Callers pass an even aligned `g2` so
/// `(g2 << 3) | (free.trailing_zeros() & 15)` indexes into the 16-lane group: returns
/// [[SeekStrHome.EmptyGroup]] when at most one lane matched `h2` (`(ms & (ms - 1)) == 0`) and an
/// empty (`0x80`) lane exists in `v`, otherwise [[SeekStrHome.Slow]].
#[inline(always)]
pub(super) fn probe_str_finish(v: U8x16, g2: u64, ms: u32, mixed: u64) -> SeekStrHome {
    if (ms & ms.wrapping_sub(1)) != 0 {
        return SeekStrHome::Slow(mixed);
    }
    let free: u32 = ctrl_empty16(v);
    if free != 0 {
        SeekStrHome::EmptyGroup {
            slot: (g2 << 3) | (free.trailing_zeros() as u32 & 15) as u64,
            mixed,
        }
    } else {
        SeekStrHome::Slow(mixed)
    }
}

/// Monomorphic loopless home-group probe for all `0..=16` byte borrowed `str` keys, called by
/// [[seek_str]], [[std.Map.ensure_str]], [[std.Map.insert_str_view]], and
/// [[std.Map.update_or_insert_str]]. Returns [[SeekStrHome.Cold]] with zero SIMD control loads
/// when `ctrl.len() < 2` or `key.len > 16`; otherwise it performs one SIMD control load per call
/// across `0`, `1..=3`, `4..=7`, and `8..=16` byte keys with zero `memcmp` calls and zero
/// out-parameter stack stores.
#[inline(always)]
pub(super) fn probe_str_home(
    ctrl: &Vec<u64>,
    idx: &Vec<u32>,
    keys: &Vec<Str>,
    key: &str,
) -> SeekStrHome {
    let nw: u64 = ctrl.len() as u64;
    let kb = key.as_bytes();
    let n: u64 = kb.len() as u64;
    if nw < 2 || n > 16 {
        return SeekStrHome::Cold;
    }
    if n >= 8 {
        let k0: u64 = bytes::load_u64_le(kb, 0);
        let k1: u64 = bytes::load_u64_le(kb, n.wrapping_sub(8));
        let mixed: u64 = swar_mix(hash_short8(k0, k1, n));
        let g2: u64 = mixed & nw.wrapping_sub(2);
        let v: U8x16 = ctrl_load16(ctrl, g2);
        let ms: u32 = ctrl_match16(v, swar_h2(mixed) as u8);
        if ms != 0 {
            let s: u64 = (g2 << 3) | (ms.trailing_zeros() as u32 & 15) as u64;
            if s < idx.len() as u64 {
                let e0: u64 = idx[s as usize] as u64;
                if e0 < keys.len() as u64 {
                    let cand = &keys[e0 as usize];
                    let cb = cand.as_bytes();
                    if cb.len() as u64 == n
                        && ((bytes::load_u64_le(cb, 0) ^ k0)
                            | (bytes::load_u64_le(cb, n.wrapping_sub(8)) ^ k1))
                            == 0
                    {
                        return SeekStrHome::Hit(e0);
                    }
                }
            }
        }
        return probe_str_finish(v, g2, ms, mixed);
    }
    if n >= 4 {
        let w0: u32 = bytes::load_u32_le(kb, 0);
        let w1: u32 = bytes::load_u32_le(kb, n.wrapping_sub(4));
        let mixed: u64 = swar_mix(hash_short4(w0, w1, n));
        let g2: u64 = mixed & nw.wrapping_sub(2);
        let v: U8x16 = ctrl_load16(ctrl, g2);
        let ms: u32 = ctrl_match16(v, swar_h2(mixed) as u8);
        if ms != 0 {
            let s: u64 = (g2 << 3) | (ms.trailing_zeros() as u32 & 15) as u64;
            if s < idx.len() as u64 {
                let e0: u64 = idx[s as usize] as u64;
                if e0 < keys.len() as u64 {
                    let cand = &keys[e0 as usize];
                    let cb = cand.as_bytes();
                    if cb.len() as u64 == n
                        && ((bytes::load_u32_le(cb, 0) ^ w0)
                            | (bytes::load_u32_le(cb, n.wrapping_sub(4)) ^ w1))
                            == 0
                    {
                        return SeekStrHome::Hit(e0);
                    }
                }
            }
        }
        return probe_str_finish(v, g2, ms, mixed);
    }
    if n > 0 {
        let packed: u64 = hash_short1_3(
            kb[0],
            kb[(n >> 1) as usize],
            kb[n.wrapping_sub(1) as usize],
            n,
        );
        let mixed: u64 = swar_mix(packed);
        let g2: u64 = mixed & nw.wrapping_sub(2);
        let v: U8x16 = ctrl_load16(ctrl, g2);
        let ms: u32 = ctrl_match16(v, swar_h2(mixed) as u8);
        if ms != 0 {
            let s: u64 = (g2 << 3) | (ms.trailing_zeros() as u32 & 15) as u64;
            if s < idx.len() as u64 {
                let e0: u64 = idx[s as usize] as u64;
                if e0 < keys.len() as u64 {
                    let cand = &keys[e0 as usize];
                    let cb = cand.as_bytes();
                    if cb.len() as u64 == n
                        && hash_short1_3(
                            cb[0],
                            cb[(n >> 1) as usize],
                            cb[n.wrapping_sub(1) as usize],
                            n,
                        ) == packed
                    {
                        return SeekStrHome::Hit(e0);
                    }
                }
            }
        }
        return probe_str_finish(v, g2, ms, mixed);
    }
    let v0: U8x16 = ctrl_load16(ctrl, 0);
    let ms0: u32 = ctrl_match16(v0, 0);
    if ms0 != 0 {
        let s0: u64 = (ms0.trailing_zeros() as u32 & 15) as u64;
        if s0 < idx.len() as u64 {
            let e0: u64 = idx[s0 as usize] as u64;
            if e0 < keys.len() as u64 && keys[e0 as usize].is_empty() {
                return SeekStrHome::Hit(e0);
            }
        }
    }
    probe_str_finish(v0, 0, ms0, 0)
}

/// Returns the entry index at the home group's first `h2`-matching lane, or [[NO_ENTRY]].
#[inline]
pub(super) fn home_first_entry(ctrl: &Vec<u64>, idx: &Vec<u32>, nw: u64, mixed: u64) -> u64 {
    let g2: u64 = mixed & nw.wrapping_sub(2);
    let ms: u32 = ctrl_match16(ctrl_load16(ctrl, g2), swar_h2(mixed) as u8);
    if ms != 0 {
        let s: u64 = (g2 << 3).wrapping_add(ms.trailing_zeros() as u32 as u64);
        if s < idx.len() as u64 {
            idx[s as usize] as u64
        } else {
            NO_ENTRY
        }
    } else {
        NO_ENTRY
    }
}

/// Out-of-line equality for borrowed `str` keys in cold probe loops: compares 0..=24 bytes via
/// overlapping word loads before falling back to `memcmp`, keeping `memcmp` spills out of
/// hot probe loops.
pub(super) fn map_str_eq_slow(a: &str, b: &str) -> bool {
    let ab = a.as_bytes();
    let bb = b.as_bytes();
    let n: u64 = ab.len() as u64;
    if n != bb.len() as u64 {
        false
    } else if n >= 8 {
        if n <= 16 {
            ((bytes::load_u64_le(ab, 0) ^ bytes::load_u64_le(bb, 0))
                | (bytes::load_u64_le(ab, n.wrapping_sub(8))
                    ^ bytes::load_u64_le(bb, n.wrapping_sub(8))))
                == 0
        } else if n <= 24 {
            ((bytes::load_u64_le(ab, 0) ^ bytes::load_u64_le(bb, 0))
                | (bytes::load_u64_le(ab, 8) ^ bytes::load_u64_le(bb, 8))
                | (bytes::load_u64_le(ab, n.wrapping_sub(16))
                    ^ bytes::load_u64_le(bb, n.wrapping_sub(16)))
                | (bytes::load_u64_le(ab, n.wrapping_sub(8))
                    ^ bytes::load_u64_le(bb, n.wrapping_sub(8))))
                == 0
        } else {
            bytes::eq(ab, bb)
        }
    } else if n >= 4 {
        ((bytes::load_u32_le(ab, 0) ^ bytes::load_u32_le(bb, 0))
            | (bytes::load_u32_le(ab, n.wrapping_sub(4))
                ^ bytes::load_u32_le(bb, n.wrapping_sub(4))))
            == 0
    } else if n == 0 {
        true
    } else {
        ab[0] == bb[0]
            && ab[(n >> 1) as usize] == bb[(n >> 1) as usize]
            && ab[n.wrapping_sub(1) as usize] == bb[n.wrapping_sub(1) as usize]
    }
}

#[derive(Clone, Copy, Debug)]
pub(super) struct StrKeyMatch {}

impl MapKeyMatch<Str, str> for StrKeyMatch {
    #[inline]
    fn skip_first(&self) -> bool {
        true
    }
    #[inline]
    fn check_hash_lo(&self) -> bool {
        false
    }
    #[inline]
    fn eq_key(&self, a: &Str, b: &str) -> bool {
        map_str_eq_slow(a, b)
    }
}

/// Out-of-line continuation probing a `Map<str, V>` by borrowed `view str` with precomputed
/// `mixed`, zero string clones, and zero heap allocations. Direct callers
/// ([[ensure_str_slow_v]], [[std.Map.insert_str_view_slow]], and [[update_or_insert_str_slow]])
/// are reached after an upstream home-group probe ([[probe_str_home]] or
/// [[probe_str_cold_home]]) already checked and rejected the home group's first `h2` match when
/// present, so `step2 == 0` clears the lowest set match bit.
pub(super) fn map_probe_slot_str<V>(m: &Map<Str, V>, key: &str, mixed: u64) -> MapSlot {
    map_probe_with::<Str, V, str, StrKeyMatch>(m, key, mixed, &StrKeyMatch {})
}

/// The first free (`0x80`) table slot across all 16 lanes of `key`'s home SIMD group when
/// `nw >= 2`, `TOMB_BIT` is clear, and load headroom remains (`growth_left.to_i64() > 0`), or [[NO_ENTRY]].
#[inline]
pub(super) fn map_str_home_slot(ctrl: &Vec<u64>, growth_left: u64, mixed: u64, nw: u64) -> u64 {
    if nw < 2 || (growth_left as i64) <= 0 {
        return NO_ENTRY;
    }
    let g2: u64 = mixed & nw.wrapping_sub(2);
    let free: u32 = ctrl_empty16(ctrl_load16(ctrl, g2));
    if free != 0 {
        (g2 << 3).wrapping_add(free.trailing_zeros() as u32 as u64)
    } else {
        NO_ENTRY
    }
}

/// Out-of-line fast miss insertion for [[std.Map.ensure_str]] when [[probe_str_home]] already
/// proved `key` is absent from its home group and located a free `0x80` lane `slot`.
#[cold]
pub(super) fn ensure_str_miss_v<V>(
    m: &mut Map<Str, V>,
    key: &str,
    val: V,
    slot: u64,
    mixed: u64,
) -> u64 {
    if m.growth_left as i64 > 0 {
        let owned: Str = rt::owned(&key);
        return map_commit_home::<Str, V>(m, slot, mixed, owned, val);
    }
    ensure_str_slow_v::<V>(m, key, val, mixed)
}

/// Outcome of the monomorphic `@cold` home-group probe used by [[ensure_str_cold_v]],
/// [[std.Map.insert_str_view_cold]], and [[update_or_insert_str_cold]]:
/// - `Init`: table is empty (`ctrl.len() < 2`); caller inserts the first entry with `mixed`.
/// - `Hit`: `index` (`< keys.len()` and `< key_limit`) is the home group's first `h2` match and
///   equals `key`.
/// - `Empty`: [[home_first_entry]] returned [[NO_ENTRY]] (`ms == 0` or the first `h2` match lane
///   is outside `idx`) and `slot` is a free `0x80` lane in the home group with `TOMB_BIT` clear
///   and `growth_left > 0`.
/// - `Slow`: non-matching or out-of-bounds/out-of-limit first `h2` match (`e0 >= keys.len()` or
///   `e0 >= key_limit`), full 16-lane home group, exhausted load headroom (`growth_left == 0`), or
///   table-wide `TOMB_BIT` set on `Map.growth_left`; caller continues into its overflow probe
///   using `mixed`.
#[derive(Clone, Copy, Debug)]
pub(super) enum ColdStrHome {
    Init(u64),
    Hit(u64),
    Empty { slot: u64, mixed: u64 },
    Slow(u64),
}

/// Monomorphic `@cold` hash and home-group probe for empty tables or keys longer than 16 bytes,
/// consolidating the cold dispatch skeleton for [[ensure_str_cold_v]],
/// [[std.Map.insert_str_view_cold]], and [[update_or_insert_str_cold]].
#[cold]
pub(super) fn probe_str_cold_home(
    ctrl: &Vec<u64>,
    idx: &Vec<u32>,
    keys: &Vec<Str>,
    growth_left: u64,
    key_limit: u64,
    key: &str,
) -> ColdStrHome {
    let mixed: u64 = swar_mix(hash_bytes(key));
    let nw: u64 = ctrl.len() as u64;
    if nw < 2 {
        return ColdStrHome::Init(mixed);
    }
    let e0: u64 = home_first_entry(ctrl, idx, nw, mixed);
    if e0 == NO_ENTRY {
        let slot: u64 = map_str_home_slot(ctrl, growth_left, mixed, nw);
        if slot != NO_ENTRY {
            return ColdStrHome::Empty { slot, mixed };
        }
        return ColdStrHome::Slow(mixed);
    }
    if e0 < keys.len() as u64 && e0 < key_limit && map_str_eq_slow(&keys[e0 as usize], key) {
        return ColdStrHome::Hit(e0);
    }
    ColdStrHome::Slow(mixed)
}

/// Out-of-line cold path for [[std.Map.ensure_str]] on empty tables or keys longer than 16 bytes:
/// delegates the home-group probe to [[probe_str_cold_home]], returning on hit or inserting
/// straight into a free 16-lane home slot, and continues into [[ensure_str_slow_v]] when
/// [[probe_str_cold_home]] returns [[ColdStrHome.Slow]] (collision, out-of-bounds or out-of-limit
/// index, full 16-lane home group, exhausted `growth_left`, or table-wide `TOMB_BIT`).
#[cold]
pub(super) fn ensure_str_cold_v<V>(m: &mut Map<Str, V>, key: &str, val: V) -> u64 {
    match probe_str_cold_home(
        &m.ctrl,
        &m.idx,
        &m.keys,
        m.growth_left,
        m.keys.len() as u64,
        key,
    ) {
        ColdStrHome::Init(mixed) => {
            let owned: Str = rt::owned(&key);
            map_init_first::<Str, V>(m, owned, val, mixed);
            0
        }
        ColdStrHome::Empty { slot, mixed } => {
            let owned: Str = rt::owned(&key);
            map_commit_home::<Str, V>(m, slot, mixed, owned, val)
        }
        ColdStrHome::Hit(index) => index,
        ColdStrHome::Slow(mixed) => ensure_str_slow_v::<V>(m, key, val, mixed),
    }
}

/// Entry index of borrowed `key` in `m`, or [[NO_ENTRY]]: resolves `0..=16`B home-group hits and
/// proven misses inline via [[probe_str_home]], falling back to `@cold` [[seek_str_slow]] only on
/// >16B keys, multi-match `h2` collisions, or full/tombstoned home groups.
#[inline(always)]
pub(super) fn seek_str<V>(m: &Map<Str, V>, key: &str) -> u64 {
    match probe_str_home(&m.ctrl, &m.idx, &m.keys, key) {
        SeekStrHome::Hit(index) => index,
        SeekStrHome::EmptyGroup { .. } => NO_ENTRY,
        SeekStrHome::Slow(mixed) => seek_str_slow(&m.ctrl, &m.idx, &m.keys, key, mixed),
        SeekStrHome::Cold => {
            if m.ctrl.len() < 2 {
                NO_ENTRY
            } else {
                seek_str_slow(&m.ctrl, &m.idx, &m.keys, key, 0)
            }
        }
    }
}

/// Out-of-line monomorphic continuation after [[probe_str_home]] encounters a >16B key or a
/// full/multi-match home group: clears the already-rejected first home-group match bit on
/// `step2 == 0` for `0..=16`B keys and reuses `mixed_in`; >16B keys hash once here.
#[cold]
pub(super) fn seek_str_slow(
    ctrl: &Vec<u64>,
    idx: &Vec<u32>,
    keys: &Vec<Str>,
    key: &str,
    mixed_in: u64,
) -> u64 {
    let nw: u64 = ctrl.len() as u64;
    if nw < 2 {
        return NO_ENTRY;
    }
    let idx_len: u64 = idx.len() as u64;
    let keys_len: u64 = keys.len() as u64;
    if idx_len == 0 || keys_len == 0 {
        return NO_ENTRY;
    }
    let skip0: bool = key.len() <= 16;
    let mixed: u64 = if skip0 {
        mixed_in
    } else {
        swar_mix(hash_bytes(key))
    };
    let nmask: u64 = nw.wrapping_sub(2);
    let h2: u8 = swar_h2(mixed) as u8;
    {
        let (mut g2, mut step2): (u64, u64) = (mixed & nmask, 0);
        loop {
            let v: U8x16 = ctrl_load16(ctrl, g2);
            let raw_ms: u32 = ctrl_match16(v, h2);
            let mut ms: u32 = if step2 == 0 && skip0 {
                raw_ms & raw_ms.wrapping_sub(1)
            } else {
                raw_ms
            };
            while ms != 0 {
                let s: u64 = (g2 << 3).wrapping_add(ms.trailing_zeros() as u32 as u64);
                if s >= idx_len {
                    return NO_ENTRY;
                }
                let e: u64 = idx[s as usize] as u64;
                if e < keys_len && map_str_eq_slow(&keys[e as usize], key) {
                    return e;
                }
                ms = ms & ms.wrapping_sub(1);
            }
            if ctrl_empty16(v) != 0 {
                return NO_ENTRY;
            }
            let ns2: u64 = step2.wrapping_add(2);
            {
                (g2, step2) = (g2.wrapping_add(ns2) & nmask, ns2);
                continue;
            };
        }
    }
}

/// Out-of-line slow path for [[std.Map.ensure_str]] (called with precomputed `mixed` after the
/// inline home-group check misses): probes and places in one call through [[map_probe_slot_str]]
/// and [[map_place_vacant]], so a hit returns with zero key clone and zero allocation.
#[cold]
pub(super) fn ensure_str_slow_v<V>(m: &mut Map<Str, V>, key: &str, val: V, mixed: u64) -> u64 {
    let nw: u64 = m.ctrl.len() as u64;
    if nw < 2 {
        let owned: Str = rt::owned(&key);
        map_init_first::<Str, V>(m, owned, val, mixed);
        return 0;
    }
    match map_probe_slot_str::<V>(m, key, mixed) {
        MapSlot::Occupied { index, .. } => index as u64,
        MapSlot::Vacant {
            slot,
            tag,
            group,
            rehash,
        } => map_place_vacant::<Str, V>(m, slot, tag, group, rehash, rt::owned(&key), val),
    }
}

impl<K, V> Map<K, V> {
    /// Sets the value at `k`: a new key goes last, an existing one keeps its place.
    #[inline]
    pub fn insert(&mut self, k: K, v: V)
    where
        K: PartialEq + Hash,
    {
        let _ = Map::<K, V>::put(self, k, v);
    }

    /// Replace in place by a borrowed key, materializing an owned key only on
    /// a miss. Returns whether a new entry was inserted.
    pub fn insert_borrowed<Q>(&mut self, key: &Q, value: V) -> bool
    where
        K: Borrow<Q> + PartialEq + Hash,
        Q: ?Sized + PartialEq + Hash + ToOwned<Owned = K>,
    {
        if let Some(index) = self.index_of_opt(key) {
            self.values[index as usize] = value;
            false
        } else {
            self.insert(key.to_owned(), value);
            true
        }
    }
}

impl<V> Map<Str, V> {
    /// Sets the value at `key` using a borrowed `view str`: zero string clone on hit, allocates an
    /// owned `str` key only on a miss. Kept unannotated so `index_of_str_opt` + `insert_str_view`
    /// caller loops do not inline a second `probe_str_home` copy onto their hot hit path.
    pub fn insert_str_view(&mut self, key: &str, val: V) {
        match probe_str_home(&self.ctrl, &self.idx, &self.keys, key) {
            SeekStrHome::Hit(index) => {
                if index < self.values.len() as u64 {
                    self.values[index as usize] = val;
                } else {
                    Map::insert_str_view_cold(self, key, val);
                }
            }
            SeekStrHome::EmptyGroup { slot, mixed } => {
                Map::insert_str_view_miss(self, key, val, slot, mixed)
            }
            SeekStrHome::Slow(mixed) => Map::insert_str_view_slow(self, key, val, mixed),
            SeekStrHome::Cold => Map::insert_str_view_cold(self, key, val),
        }
    }
}

impl<V> Map<Str, V> {
    #[cold]
    pub(super) fn insert_str_view_cold(&mut self, key: &str, val: V) {
        match probe_str_cold_home(
            &self.ctrl,
            &self.idx,
            &self.keys,
            self.growth_left,
            self.values.len() as u64,
            key,
        ) {
            ColdStrHome::Init(mixed) => {
                let owned: Str = rt::owned(&key);
                map_init_first::<Str, V>(self, owned, val, mixed);
            }
            ColdStrHome::Empty { slot, mixed } => {
                let owned: Str = rt::owned(&key);
                let _ = map_commit_home::<Str, V>(self, slot, mixed, owned, val);
            }
            ColdStrHome::Hit(index) => self.values[index as usize] = val,
            ColdStrHome::Slow(mixed) => Map::insert_str_view_slow(self, key, val, mixed),
        }
    }
}

impl<V> Map<Str, V> {
    /// [[std.Map.insert_str_view]] once [[probe_str_home]] proved `key` is absent from its home group
    /// and located a free `0x80` lane `slot`: places straight into `slot` when `TOMB_BIT` is clear and
    /// `growth_left > 0`, and otherwise probes overflow groups in [[std.Map.insert_str_view_slow]] so
    /// a key stored past a tombstoned group is overwritten in place and never inserted twice.
    #[cold]
    pub(super) fn insert_str_view_miss(&mut self, key: &str, val: V, slot: u64, mixed: u64) {
        if self.growth_left as i64 > 0 {
            let owned: Str = rt::owned(&key);
            let _ = map_commit_home::<Str, V>(self, slot, mixed, owned, val);
            return;
        }
        Map::insert_str_view_slow(self, key, val, mixed);
    }
}

impl<V> Map<Str, V> {
    #[cold]
    pub(super) fn insert_str_view_slow(&mut self, key: &str, val: V, mixed: u64) {
        match map_probe_slot_str::<V>(self, key, mixed) {
            MapSlot::Occupied { index, .. } => self.values[index as u64 as usize] = val,
            MapSlot::Vacant {
                slot,
                tag,
                group,
                rehash,
            } => {
                let owned: Str = rt::owned(&key);
                let _ = map_place_vacant::<Str, V>(self, slot, tag, group, rehash, owned, val);
            }
        }
    }
}

impl<K, V> Map<K, V> {
    /// Removes the entry at `k` and returns its value, or `None` when `k` has none: the last entry
    /// moves into the hole, so its cached hash finds its slot and no key is hashed again. Iteration
    /// order is insertion order until a remove; `shift_remove` keeps it. Checks empty tables and a
    /// home group with no `h2` match and an empty (`0x80`) lane inline so misses avoid calling
    /// [[std.Map.remove_slow]] and constructing a wide `Option<V>` over `sret`.
    #[inline]
    pub fn remove<Q: ?Sized + PartialEq + Hash>(&mut self, k: &Q) -> Option<V>
    where
        K: PartialEq + Hash + Borrow<Q>,
    {
        if self.keys.is_empty() {
            return None;
        }
        let nw: u64 = self.ctrl.len() as u64;
        if nw < 2 {
            return None;
        }
        let mixed: u64 = swar_mix(Hash::hash(k));
        let g2: u64 = mixed & nw.wrapping_sub(2);
        let v0: U8x16 = ctrl_load16(&self.ctrl, g2);
        let ms: u32 = ctrl_match16(v0, swar_h2(mixed) as u8);
        let home_grp: EraseGroup = if ctrl_empty16(v0) != 0 {
            EraseGroup::HasEmpty
        } else {
            EraseGroup::Full
        };
        if ms == 0 && matches!(home_grp, EraseGroup::HasEmpty) {
            return None;
        }
        Map::<K, V>::remove_slow(self, k, mixed, ms, home_grp)
    }
}

impl<K, V> Map<K, V> {
    /// Out-of-line continuation for [[std.Map.remove]] once the home group holds an `h2` match or no
    /// empty (`0x80`) lane. Unannotated (not `@cold`, so hit-heavy removal loops stay out of line in
    /// hot `.text` with clean branch prediction) while keeping miss fast paths straight-line; reuses
    /// `mixed`, `ms`, and `home_grp` so home-group hits skip both re-probing and [[erase_slot]]'s
    /// control reload.
    pub(super) fn remove_slow<Q: ?Sized + PartialEq + Hash>(
        &mut self,
        k: &Q,
        mixed: u64,
        ms: u32,
        home_grp: EraseGroup,
    ) -> Option<V>
    where
        K: PartialEq + Hash + Borrow<Q>,
    {
        let nw: u64 = self.ctrl.len() as u64;
        let mut erase_grp: EraseGroup = EraseGroup::Unknown;
        let hit: MapSlot = if ms != 0 && nw >= 2 {
            let s: u64 =
                ((mixed & nw.wrapping_sub(2)) << 3).wrapping_add(ms.trailing_zeros() as u32 as u64);
            if s < self.idx.len() as u64 {
                let index: u32 = self.idx[s as usize];
                let iu: u64 = index as u64;
                if iu < self.keys.len() as u64 && Hash::same(self.keys[iu as usize].borrow(), k) {
                    erase_grp = home_grp;
                    MapSlot::Occupied {
                        slot: s as u32,
                        index,
                    }
                } else if (ms & ms.wrapping_sub(1)) == 0 && matches!(home_grp, EraseGroup::HasEmpty)
                {
                    return None;
                } else {
                    map_probe_hashed::<K, V, _>(self, k, mixed)
                }
            } else {
                map_probe_hashed::<K, V, _>(self, k, mixed)
            }
        } else {
            map_probe_hashed::<K, V, _>(self, k, mixed)
        };
        match hit {
            MapSlot::Vacant { .. } => None,
            MapSlot::Occupied { slot, index } => {
                let i: u64 = index as u64;
                erase_slot_in::<K, V>(self, slot as u64, erase_grp);
                let last: u64 = (self.keys.len() as u64).wrapping_sub(1);
                let out: V = if i < last {
                    let moved_hash: u32 = self.hash_lo[last as usize];
                    reseat::<K, V>(self, moved_hash, last as u32, index);
                    let tail_k: K = self.keys.pop().expect("pop of an empty buffer");
                    self.keys[i as usize] = tail_k;
                    let _ = self.hash_lo.pop().expect("pop of an empty buffer");
                    self.hash_lo[i as usize] = moved_hash;
                    self.values.swap(i as usize, last as usize);
                    self.values.pop().expect("pop of an empty buffer")
                } else {
                    let _ = self.keys.pop().expect("pop of an empty buffer");
                    let _ = self.hash_lo.pop().expect("pop of an empty buffer");
                    self.values.pop().expect("pop of an empty buffer")
                };
                map_maybe_clear_graveyard::<K, V>(self);
                Some(out)
            }
        }
    }
}

impl<K, V> Map<K, V> {
    /// Removes the entry at `k` and returns its value, or `None` when `k` has none. The later
    /// entries move up one in place, so each remaining entry keeps its place with zero copies and
    /// one pass over the slot table, and no key is hashed again.
    pub fn shift_remove<Q: ?Sized + PartialEq + Hash>(&mut self, k: &Q) -> Option<V>
    where
        K: PartialEq + Hash + Borrow<Q>,
    {
        match map_probe_slot::<K, V, _>(self, k) {
            MapSlot::Vacant { .. } => None,
            MapSlot::Occupied { slot, index } => {
                Some(shift_at::<K, V>(self, slot as u64, index as u64))
            }
        }
    }
}
