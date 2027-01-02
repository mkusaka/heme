//! Translated from `std/map/table.blood`.
use super::*;

/// The table slot whose entry index is `entry`, probed from `mixed` (that entry's cached
/// `hash_lo` word, so no key is hashed): removal and `retain` find a slot from the word they
/// already hold. Triangular probing visits every group within `groups` steps, so a table that
/// does not hold the entry is corrupt and traps instead of probing forever.
#[inline]
pub(super) fn locate_slot<K, V>(m: &Map<K, V>, mixed: u32, entry: u32) -> u64 {
    let nw: u64 = m.ctrl.len() as u64;
    if nw < 2 {
        return located(NO_ENTRY);
    }
    let ilen: u64 = m.idx.len() as u64;
    assert!(ilen >= (nw << 3));
    let smask: u64 = ilen.wrapping_sub(1);
    let nmask: u64 = nw.wrapping_sub(2);
    let m32: u64 = mixed as u64;
    let h2: u8 = swar_h2(m32) as u8;
    let found: u64 = {
        let (mut g2, mut step2): (u64, u64) = (m32 & nmask, 0);
        loop {
            if step2 >= nw {
                break NO_ENTRY;
            }
            let base: u64 = g2 << 3;
            let mut ms: u32 = ctrl_match16(ctrl_load16(&m.ctrl, g2), h2);
            while ms != 0 {
                let s: u64 = base.wrapping_add(ms.trailing_zeros() as u32 as u64) & smask;
                if m.idx[s as usize] == entry {
                    return s;
                }
                ms = ms & ms.wrapping_sub(1);
            }
            let ns2: u64 = step2.wrapping_add(2);
            {
                (g2, step2) = (g2.wrapping_add(ns2) & nmask, ns2);
                continue;
            };
        }
    };
    located(found)
}

/// A slot [[locate_slot]] found: the contract traps on its not-found sentinel.
#[inline]
pub(super) fn located(s: u64) -> u64 {
    assert!(s != NO_ENTRY, "std.located");
    s
}

/// Points the table slot holding entry `old` (whose cached hash is `mixed`) at `to` instead, so
/// swap-remove keeps the moved tail entry findable.
pub(super) fn reseat<K, V>(m: &mut Map<K, V>, mixed: u32, old: u32, to: u32) {
    let slot = locate_slot::<K, V>(m, mixed, old);
    m.idx[slot as usize] = to;
}

/// Pre-probed emptiness state of a removed slot's aligned 16-slot SIMD group so [[std.Map.remove]]
/// skips reloading `ctrl` on home-group hits while overflow/shift/retain callers query on demand.
#[derive(Clone, Copy, Debug)]
pub(super) enum EraseGroup {
    HasEmpty,
    Full,
    Unknown,
}

/// Marks table slot `s` as empty (`0x80`) when its aligned 16-slot group already contains an
/// empty byte (refunding `growth_left` only while `TOMB_BIT` is clear, so tombstones cannot stay
/// pinned forever under churn), or deleted (`0xFE`) otherwise.
pub(super) fn erase_slot_in<K, V>(m: &mut Map<K, V>, s: u64, grp: EraseGroup) {
    let has_empty: bool = match grp {
        EraseGroup::HasEmpty => true,
        EraseGroup::Full => false,
        EraseGroup::Unknown => ctrl_empty16(ctrl_load16(&m.ctrl, (s >> 4) << 1)) != 0,
    };
    let tag: u64 = if has_empty {
        if (m.growth_left & TOMB_BIT) == 0 {
            m.growth_left = m.growth_left.wrapping_add(1);
        }
        0x80
    } else {
        m.growth_left = m.growth_left | TOMB_BIT;
        0xFE
    };
    let wi: u64 = s >> 3;
    if wi < m.ctrl.len() as u64 {
        let w: u64 = m.ctrl[wi as usize];
        let sh: u64 = (s & 7) << 3;
        m.ctrl[wi as usize] = (w & !0xFFu64.wrapping_shl(sh as u32)) | tag.wrapping_shl(sh as u32);
    }
}

#[inline]
pub(super) fn erase_slot<K, V>(m: &mut Map<K, V>, s: u64) {
    erase_slot_in::<K, V>(m, s, EraseGroup::Unknown);
}

/// Drops the entry at `(slot, i)`, moving every later entry up one in place and renumbering every
/// live slot above `i`, so each remaining entry keeps its place with zero copies.
pub(super) fn shift_at<K: PartialEq + Hash, V>(m: &mut Map<K, V>, slot: u64, i: u64) -> V {
    erase_slot::<K, V>(m, slot);
    let n: u64 = m.keys.len() as u64;
    for j in (i + 1)..n {
        m.keys.swap((j - 1) as usize, j as usize);
        m.values.swap((j - 1) as usize, j as usize);
        m.hash_lo.swap((j - 1) as usize, j as usize);
    }
    let _ = m.keys.pop().expect("pop of an empty buffer");
    let _ = m.hash_lo.pop().expect("pop of an empty buffer");
    let v: V = m.values.pop().expect("pop of an empty buffer");
    let moved: u64 = n - 1 - i;
    if moved == 1 {
        {
            let mixed = m.hash_lo[i as usize];
            reseat::<K, V>(m, mixed, (i + 1) as u32, i as u32)
        };
    } else if moved > 1 {
        let groups: u64 = m.ctrl.len() as u64 >> 1;
        let cut: u32 = i as u32;
        for g in 0..groups {
            let mut occ: u32 = ctrl_occ16(ctrl_load16(&m.ctrl, g << 1));
            let base: u64 = g << 4;
            while occ != 0 {
                let s: u64 = base + occ.trailing_zeros() as u32 as u64;
                let e: u32 = m.idx[s as usize];
                if e > cut {
                    m.idx[s as usize] = e - 1;
                }
                occ = occ & (occ - 1);
            }
        }
    }
    map_maybe_clear_graveyard::<K, V>(m);
    v
}

/// Rebuilds the SwissTable index at [[map_max_load]] for its capacity (16 slots at least, or
/// empty when `m` is empty), clearing every tombstone and bucketing each entry from its cached
/// `hash_lo` word, so no key is hashed again. A tombstone rebuild that stays at or below the
/// current capacity grows to the next [[capacity_for]] step when fewer than `cap / 8` slots of
/// headroom would remain, so churn near max load does not rebuild on every few inserts. It
/// reserves `keys`, `values` and `hash_lo` to `max_load + 1`, so no `place_vacant` push grows a
/// row before the next rebuild and `replace` keeps a scratch slot, [[reindex_index]].
#[cold]
pub(super) fn reindex<K: PartialEq + Hash, V>(m: &mut Map<K, V>) {
    let n: u64 = m.keys.len() as u64;
    if n == 0 {
        m.ctrl = Vec::new();
        m.idx = Vec::new();
        m.hash_lo = Vec::new();
        m.growth_left = 0;
        return;
    }
    let old_cap: u64 = (m.ctrl.len() as u64) << 3;
    let mut cap: u64 = capacity_for(n);
    let max_load: u64 = map_max_load(cap);
    let tomb_rebuild: bool = cap > 16 && cap <= old_cap && (m.growth_left & TOMB_BIT) != 0;
    if tomb_rebuild && max_load < MAP_MAX_LOAD && max_load.wrapping_sub(n) < (cap >> 3) {
        cap = capacity_for(max_load);
    }
    let target: u64 = map_max_load(cap).wrapping_add(1);
    buf_reserve(&mut m.keys, target.wrapping_sub(n));
    buf_reserve(&mut m.values, target.wrapping_sub(n));
    buf_reserve(&mut m.hash_lo, target.wrapping_sub(n));
    let max_load: u64 = map_max_load(cap);
    reindex_index(
        &mut m.ctrl,
        &mut m.idx,
        &mut m.growth_left,
        &m.hash_lo,
        cap,
        max_load,
    );
}

/// The slot capacity that holds `n` entries under [[map_max_load]] (75% below [[MAP_LARGE_SLOTS]],
/// 87.5% at and above): starts at one 16-slot SIMD group, then 32 and 4x steps below 65,536 slots
/// and 2x from there. Traps on `n >= MAP_MAX_LOAD` (`0xE000_0000`, 87.5% of `2^32` slots) so
/// `MapSlot.slot: u32` and `idx: buf<u32>` can never truncate and impossible `reserve` /
/// `with_capacity` requests fail before any allocation.
pub(super) fn capacity_for(n: u64) -> u64 {
    assert!(n < MAP_MAX_LOAD, "std.capacity_for");
    let mut c: u64 = 16;
    if c - (c >> 2) <= n {
        c = 32;
        while map_max_load(c) <= n {
            c = if c < 65536 { c * 4 } else { c * 2 };
        }
    }
    c
}

/// Rebuilds the `cap`-slot `ctrl` and `idx` rows in place from the `n = hash_lo.len()` cached
/// hashes and sets `growth_left = max_load - n` (requiring `n <= max_load < slots`); same-sized
/// rows are reused without allocating (`idx` entries under empty or tombstone control bytes are
/// never read, so they keep stale indices until overwritten); `reindex_index` never grows the
/// entry rows, so callers reserve `keys`, `values`, and `hash_lo` separately (`reindex` before,
/// `std.Map.reserve` after). It reads no key and no value, so every `Map<K, V>` and
/// `std.OrderedMap<K, V>` shares this one body instead of a copy per instantiation.
#[cold]
pub(super) fn reindex_index(
    ctrl: &mut Vec<u64>,
    idx: &mut Vec<u32>,
    growth_left: &mut u64,
    hash_lo: &Vec<u32>,
    cap: u64,
    max_load: u64,
) {
    let hs = hash_lo;
    let n: u64 = hs.len() as u64;
    let groups: u64 = cap >> 4;
    if groups == 0 {
        *ctrl = Vec::new();
        *idx = Vec::new();
        *growth_left = 0;
        return;
    }
    let nw: u64 = groups << 1;
    let slots: u64 = groups << 4;
    assert!(n <= max_load && max_load < slots);
    let reused: bool = ctrl.len() as u64 == nw;
    if !reused {
        *ctrl = vec![SWAR_HI; nw as usize];
    }
    if idx.len() as u64 != slots {
        *idx = vec![0; slots as usize];
    }
    let fnw: u64 = ctrl.len() as u64;
    let ilen: u64 = idx.len() as u64;
    // Reload scale-1 length roots so `prove` keeps `slice_mut` and `cw`/`ix` `Bounds.Proved`
    // (`groups >= 1` guarantees `nw >= 2` and `slots >= 16`). Trap instead of returning after
    // mutating `ctrl`/`idx` without updating `growth_left`, and wipe a reused `ctrl` only after.
    assert!(fnw >= 2 && ilen > 0);
    let nmask: u64 = fnw.wrapping_sub(2);
    let wmask: u64 = fnw.wrapping_sub(1);
    let smask: u64 = ilen.wrapping_sub(1);
    let cw = &mut ctrl[..fnw as usize];
    if reused {
        for item in cw.iter_mut() {
            *item = SWAR_HI;
        }
    }
    let ix = &mut idx[..ilen as usize];
    for i in 0..n {
        let mixed: u64 = hs[i as usize] as u64;
        let h2: u64 = swar_h2(mixed);
        let wi0: u64 = mixed & wmask;
        let w0: u64 = cw[wi0 as usize];
        let f0: u64 = w0 & SWAR_HI;
        if f0 != 0 {
            let lane: u64 = f0.trailing_zeros() as u64 >> 3;
            cw[wi0 as usize] = w0 ^ (0x80 | h2).wrapping_shl((lane << 3) as u32);
            ix[((wi0 << 3).wrapping_add(lane) & smask) as usize] = i as u32;
        } else {
            let sib0: u64 = (wi0 ^ 1) & wmask;
            let ws: u64 = cw[sib0 as usize];
            let fs: u64 = ws & SWAR_HI;
            if fs != 0 {
                let lane: u64 = fs.trailing_zeros() as u64 >> 3;
                cw[sib0 as usize] = ws ^ (0x80 | h2).wrapping_shl((lane << 3) as u32);
                ix[((sib0 << 3).wrapping_add(lane) & smask) as usize] = i as u32;
            } else {
                {
                    let (mut raw, mut step2): (u64, u64) =
                        ((mixed & nmask).wrapping_add(2) & nmask, 2);
                    loop {
                        let g2: u64 = raw & nmask;
                        let wa: u64 = cw[g2 as usize];
                        let fa: u64 = wa & SWAR_HI;
                        if fa != 0 {
                            let lane: u64 = fa.trailing_zeros() as u64 >> 3;
                            cw[g2 as usize] = wa ^ (0x80 | h2).wrapping_shl((lane << 3) as u32);
                            ix[((g2 << 3).wrapping_add(lane) & smask) as usize] = i as u32;
                            break;
                        }
                        let g2_hi: u64 = g2.wrapping_add(1) & wmask;
                        let wb: u64 = cw[g2_hi as usize];
                        let fb: u64 = wb & SWAR_HI;
                        if fb != 0 {
                            let lane: u64 = fb.trailing_zeros() as u64 >> 3;
                            cw[g2_hi as usize] = wb ^ (0x80 | h2).wrapping_shl((lane << 3) as u32);
                            ix[((g2_hi << 3).wrapping_add(lane) & smask) as usize] = i as u32;
                            break;
                        }
                        let ns2: u64 = step2.wrapping_add(2);
                        {
                            (raw, step2) = (g2.wrapping_add(ns2) & nmask, ns2);
                            continue;
                        };
                    }
                }
            }
        }
    }
    *growth_left = max_load.wrapping_sub(n);
}

impl<K, V> Map<K, V> {
    /// Runs `f` on every `(key, value)` entry of `m` in entry order, borrowing each without copying.
    #[inline]
    pub fn for_each<E>(&self, mut f: impl FnMut(&K, &V) -> Result<(), E>) -> Result<(), E> {
        let n: u64 = self.keys.len() as u64;
        assert!(self.values.len() as u64 >= n);
        for i in 0..n {
            f(&self.keys[i as usize], &self.values[i as usize])?;
        }
        Ok(())
    }
}

/// Passes disjoint `keys` and `mut values` buffers so `keys.get(i)` stays an in-place place
/// borrow instead of staging a temporary `buf_get` across `f`.
pub(super) fn map_for_each_mut_buf<E, K, V>(
    keys: &Vec<K>,
    values: &mut Vec<V>,
    mut f: impl FnMut(&K, &mut V) -> Result<(), E>,
) -> Result<(), E> {
    let n: u64 = keys.len() as u64;
    for i in 0..n {
        f(&keys[i as usize], &mut values[i as usize])?;
    }
    Ok(())
}

impl<K, V> Map<K, V> {
    /// Runs `f` on every `(key, mut value)` entry of `m` in entry order, borrowing each key and
    /// lending each value in place, so no key or value is cloned and no cached hash goes stale.
    pub fn for_each_mut<E>(&mut self, f: impl FnMut(&K, &mut V) -> Result<(), E>) -> Result<(), E> {
        map_for_each_mut_buf::<_, K, V>(&self.keys, &mut self.values, f)
    }
}

impl<K, V> Map<K, V> {
    /// The values in entry order as a mutable borrowed slice: no copy and no allocation. The keys
    /// stay sealed to `std`, so an entry's cached `hash_lo` word cannot go stale through this view.
    pub fn values_view_mut(&mut self) -> &mut [V] {
        &mut self.values
    }
}

impl<K, V> Map<K, V> {
    /// An owned copy of the entries as `(key, value)` pairs in entry order, cloning each one;
    /// [[std.Map.into_entries]] moves them out instead and asks nothing of `K` or `V`.
    pub fn entries(&self) -> Vec<(K, V)>
    where
        K: Clone,
        V: Clone,
    {
        let n: u64 = self.keys.len() as u64;
        let mut out: Vec<(K, V)> = Vec::with_capacity(n as usize);
        for i in 0..n {
            out.push((
                self.keys[i as usize].clone(),
                self.values[i as usize].clone(),
            ));
        }
        out
    }
}

impl<K, V> Map<K, V> {
    /// Consumes `m` and moves every `(key, value)` pair out in entry order, so neither `K` nor `V`
    /// needs `Clone`: the pops come off the tail and one `reverse` restores entry order.
    pub fn into_entries(mut self) -> Vec<(K, V)> {
        let n: u64 = self.keys.len() as u64;
        let mut out: Vec<(K, V)> = Vec::with_capacity(n as usize);
        while !self.keys.is_empty() {
            let k: K = self.keys.pop().expect("pop of an empty buffer");
            let v: V = self.values.pop().expect("pop of an empty buffer");
            out.push((k, v));
        }
        out.reverse();
        out
    }
}

/// Compacts `m` in place according to `kept` (`1` = keep, `0` = drop) using cached `hash_lo`.
pub(super) fn map_apply_kept<K, V>(m: &mut Map<K, V>, kept: &Vec<u8>) {
    let n: u64 = m.keys.len() as u64;
    for i in 0..n {
        if kept[i as usize] == 0 {
            let s: u64 = {
                let mixed = m.hash_lo[i as usize];
                locate_slot::<K, V>(m, mixed, i as u32)
            };
            erase_slot::<K, V>(m, s);
        }
    }
    let mut w: u64 = 0;
    for i in 0..n {
        if kept[i as usize] != 0 {
            if i != w {
                m.keys.swap(w as usize, i as usize);
                m.values.swap(w as usize, i as usize);
                m.hash_lo.swap(w as usize, i as usize);
                let mixed: u32 = m.hash_lo[w as usize];
                reseat::<K, V>(m, mixed, i as u32, w as u32);
            }
            w += 1;
        }
    }
    for _drop in w..n {
        let _ = m.keys.pop().expect("pop of an empty buffer");
        let _ = m.values.pop().expect("pop of an empty buffer");
        let _ = m.hash_lo.pop().expect("pop of an empty buffer");
    }
    map_maybe_clear_graveyard::<K, V>(m);
}

impl<K, V> Map<K, V> {
    /// Keeps the entries `keep` accepts and drops the rest, in place. Every verdict is recorded
    /// before anything moves, so a `keep` that fails leaves `m` exactly as it was: no survivor can
    /// overwrite an entry the loop never visited, and no key is ever stored twice. A rejected entry's
    /// slot is erased from its cached `hash_lo` word and a survivor that moves is reseated the same
    /// way, so the table is repaired in place with one small allocation and no rebuild.
    #[inline]
    pub fn retain<E>(&mut self, mut keep: impl FnMut(&K, &V) -> Result<bool, E>) -> Result<(), E>
    where
        K: PartialEq + Hash,
    {
        let n: u64 = self.keys.len() as u64;
        if n == 0 {
            return Ok(());
        }
        let mut kept: Vec<u8> = vec![0; n as usize];
        for i in 0..n {
            if keep(&self.keys[i as usize], &self.values[i as usize])? {
                kept[i as usize] = 1;
            }
        }
        map_apply_kept::<K, V>(self, &kept);
        Ok(())
    }
}

impl<K, V> Map<K, V> {
    /// The value at `k`, first inserting `make()` there when `k` has none (`make` runs only then):
    /// `std.Map.get_or_insert_with<str, u64>(mut counts, w, || -> u64 { 0 })`.
    pub fn get_or_insert_with<E>(
        &mut self,
        k: K,
        mut make: impl FnMut() -> Result<V, E>,
    ) -> Result<V, E>
    where
        K: PartialEq + Hash,
        V: Clone,
    {
        match map_probe_slot::<K, V, _>(self, &k) {
            MapSlot::Occupied { index, .. } => Ok(self.values[index as u64 as usize].clone()),
            MapSlot::Vacant {
                slot,
                tag,
                group,
                rehash,
            } => {
                let v: V = make()?;
                let _ = map_place_vacant::<K, V>(self, slot, tag, group, rehash, k, v.clone());
                Ok(v)
            }
        }
    }
}

impl<K, V> Map<K, V> {
    /// Updates the value at `k` in place with `update` when present, or inserts `make()` when
    /// absent, in a single probe with no key rehash and no `Clone` requirement on `V`.
    /// Returns the entry index of `k` so callers can keep reading or mutating without probing again.
    pub fn update_or_insert<E>(
        &mut self,
        k: K,
        mut make: impl FnMut() -> Result<V, E>,
        mut update: impl FnMut(&mut V) -> Result<(), E>,
    ) -> Result<u64, E>
    where
        K: PartialEq + Hash,
    {
        match map_probe_slot::<K, V, _>(self, &k) {
            MapSlot::Occupied { index, .. } => {
                let i: u64 = index as u64;
                update(&mut self.values[i as usize])?;
                Ok(i)
            }
            MapSlot::Vacant {
                slot,
                tag,
                group,
                rehash,
            } => {
                let v: V = make()?;
                Ok(map_place_vacant::<K, V>(
                    self, slot, tag, group, rehash, k, v,
                ))
            }
        }
    }
}

impl<V> Map<Str, V> {
    /// Updates the value at borrowed `key` in a `Map<str, V>` in place with `update` when present,
    /// or inserts `make()` (cloning `key` into an owned `str` only on a miss) when absent, in a
    /// single probe with zero heap allocations on hit and no `Clone` requirement on `V`.
    /// Returns the entry index of `key`.
    pub fn update_or_insert_str<E>(
        &mut self,
        key: &str,
        mut make: impl FnMut() -> Result<V, E>,
        mut update: impl FnMut(&mut V) -> Result<(), E>,
    ) -> Result<u64, E> {
        match probe_str_home(&self.ctrl, &self.idx, &self.keys, key) {
            SeekStrHome::Hit(index) => {
                update(&mut self.values[index as usize])?;
                Ok(index)
            }
            SeekStrHome::EmptyGroup { slot, mixed } => {
                if self.growth_left as i64 > 0 {
                    let v: V = make()?;
                    let owned: Str = rt::owned(&key);
                    return Ok(map_commit_home::<Str, V>(self, slot, mixed, owned, v));
                }
                update_or_insert_str_slow::<_, V>(self, key, mixed, make, &mut update)
            }
            SeekStrHome::Slow(mixed) => {
                update_or_insert_str_slow::<_, V>(self, key, mixed, make, &mut update)
            }
            SeekStrHome::Cold => update_or_insert_str_cold::<_, V>(self, key, make, &mut update),
        }
    }
}

#[cold]
pub(super) fn update_or_insert_str_slow<E, V>(
    m: &mut Map<Str, V>,
    key: &str,
    mixed: u64,
    mut make: impl FnMut() -> Result<V, E>,
    mut update: impl FnMut(&mut V) -> Result<(), E>,
) -> Result<u64, E> {
    match map_probe_slot_str::<V>(m, key, mixed) {
        MapSlot::Occupied { index, .. } => {
            let i: u64 = index as u64;
            update(&mut m.values[i as usize])?;
            Ok(i)
        }
        MapSlot::Vacant {
            slot,
            tag,
            group,
            rehash,
        } => {
            let v: V = make()?;
            let owned: Str = rt::owned(&key);
            Ok(map_place_vacant::<Str, V>(
                m, slot, tag, group, rehash, owned, v,
            ))
        }
    }
}

#[cold]
pub(super) fn update_or_insert_str_cold<E, V>(
    m: &mut Map<Str, V>,
    key: &str,
    mut make: impl FnMut() -> Result<V, E>,
    mut update: impl FnMut(&mut V) -> Result<(), E>,
) -> Result<u64, E> {
    match probe_str_cold_home(
        &m.ctrl,
        &m.idx,
        &m.keys,
        m.growth_left,
        m.keys.len() as u64,
        key,
    ) {
        ColdStrHome::Init(mixed) => {
            let v: V = make()?;
            let owned: Str = rt::owned(&key);
            map_init_first::<Str, V>(m, owned, v, mixed);
            Ok(0)
        }
        ColdStrHome::Empty { slot, mixed } => {
            let v: V = make()?;
            let owned: Str = rt::owned(&key);
            Ok(map_commit_home::<Str, V>(m, slot, mixed, owned, v))
        }
        ColdStrHome::Hit(index) => {
            update(&mut m.values[index as usize])?;
            Ok(index)
        }
        ColdStrHome::Slow(mixed) => {
            update_or_insert_str_slow::<_, V>(m, key, mixed, make, &mut update)
        }
    }
}

impl<K, V> Map<K, V> {
    /// Runs `f` on the value at `k` lent as `mut` in place when `k` is present, without cloning
    /// the key or value or rehashing. Returns `true` when `k` was found and updated, or `false`
    /// when `k` is absent.
    pub fn modify<E, Q: ?Sized + PartialEq + Hash>(
        &mut self,
        k: &Q,
        mut f: impl FnMut(&mut V) -> Result<(), E>,
    ) -> Result<bool, E>
    where
        K: PartialEq + Hash + Borrow<Q>,
    {
        let i: u64 = seek::<K, V, _>(self, k);
        if i == NO_ENTRY {
            return Ok(false);
        }
        f(&mut self.values[i as usize])?;
        Ok(true)
    }
}

/// Order-independent key-value equality: two maps are equal when they hold the same keys with
/// equal values, regardless of insertion order, in zero heap allocations.
impl<K: PartialEq + Hash, V: PartialEq> PartialEq for Map<K, V> {
    #[inline]
    fn eq(&self, other: &Self) -> bool {
        let n: u64 = self.keys.len() as u64;
        if n != other.keys.len() as u64 {
            return false;
        }
        for i in 0..n {
            if self.keys[i as usize] == other.keys[i as usize] {
                if !(self.values[i as usize] == other.values[i as usize]) {
                    return false;
                }
            } else {
                let bi: u64 = seek::<K, V, _>(other, &self.keys[i as usize]);
                if bi == NO_ENTRY || !(self.values[i as usize] == other.values[bi as usize]) {
                    return false;
                }
            }
        }
        true
    }
}
impl<K: PartialEq + Hash, V: PartialEq> Eq for Map<K, V> {}

/// Prints the entries in entry order as a Blood map literal (`[k: v, ...]`, or `[]` when empty),
/// each key and value through its own `Show`, so `@derive(std.Show)` takes a `Map` field.
impl<K: std::fmt::Display + Piece, V: std::fmt::Display + Piece> std::fmt::Display for Map<K, V> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let mut s = Str::new();
        s.push_str("[");
        let n: u64 = self.keys.len() as u64;
        for i in 0..n {
            if i > 0 {
                s.push_str(", ");
            }
            Piece::put(&self.keys[i as usize], &mut s);
            s.push_str(": ");
            Piece::put(&self.values[i as usize], &mut s);
        }
        s.push_str("]");
        f.write_str(&s)
    }
}
impl<K: std::fmt::Display + Piece, V: std::fmt::Display + Piece> rt::Piece for Map<K, V> {
    fn size(&self) -> usize {
        0
    }
    fn put(&self, s: &mut Str) {
        s.push_str(&self.to_string());
    }
}

/// A set of items: a `Map` with no values.
#[derive(Clone, Debug)]
pub struct Set<T> {
    pub(crate) map: Map<T, ()>,
}

impl<T> Set<T> {
    pub fn new() -> Set<T> {
        Set {
            map: Map::<T, ()>::new(),
        }
    }
}

impl<T> Set<T> {
    /// A set with room for `n` items in one allocation, by the same rule as
    /// [[std.Map.with_capacity]].
    pub fn with_capacity(n: u64) -> Set<T> {
        Set {
            map: Map::<T, ()>::with_capacity(n),
        }
    }
}

impl<T> Set<T> {
    /// The slots the underlying table holds, matching [[std.Map.capacity]].
    pub fn capacity(&self) -> u64 {
        self.map.capacity()
    }
}

impl<T> Set<T> {
    /// Makes room for `additional` more items in one allocation, as [[std.Map.reserve]] does.
    pub fn reserve(&mut self, additional: u64) {
        self.map.reserve(additional);
    }
}

/// A set literal: `[a, b]` where a `Set` is wanted.
impl<T: PartialEq + Hash> FromIterator<T> for Set<T> {
    fn from_iter<I: IntoIterator<Item = T>>(items: I) -> Set<T> {
        let mut s = Set::new();
        for x in items {
            s.insert(x);
        }
        s
    }
}

/// The empty set, by the same rule as `Default for Map`.
impl<T> Default for Set<T> {
    fn default() -> Set<T> {
        Set::<T>::new()
    }
}

impl<T> Set<T> {
    pub fn len(&self) -> u64 {
        self.map.len()
    }
}

impl<T> Set<T> {
    #[inline]
    pub fn is_empty(&self) -> bool {
        self.map.is_empty()
    }
}

impl<T> Set<T> {
    /// Removes every item while keeping the allocated table capacity.
    pub fn clear(&mut self) {
        self.map.clear();
    }
}

impl<T> Set<T> {
    pub fn contains<Q: ?Sized + PartialEq + Hash>(&self, x: &Q) -> bool
    where
        T: PartialEq + Hash + Borrow<Q>,
    {
        self.map.contains(x)
    }
}

impl Set<Str> {
    /// Whether `s` contains `key`, probed by borrowed `view str` with zero allocations.
    #[inline]
    pub fn contains_str(&self, key: &str) -> bool {
        self.map.contains_str(key)
    }
}

impl Set<Str> {
    /// Whether `s` contains `key`, probed by borrowed `[u8]` with zero allocations; non-UTF-8 byte
    /// slices safely return `false`.
    #[inline]
    pub fn contains_bytes(&self, key: &[u8]) -> bool {
        self.map.contains_bytes(key)
    }
}

impl<T> Set<T> {
    /// Adds `x` last; whether it was new (an item already there keeps its place):
    /// `if std.Set.insert<str>(mut seen, name) { .. first time .. }`.
    pub fn insert(&mut self, x: T) -> bool
    where
        T: PartialEq + Hash,
    {
        let before: u64 = self.map.keys.len() as u64;
        self.map.insert(x, ());
        self.map.keys.len() as u64 > before
    }

    /// Adds a borrowed key only if it is absent, without materializing it on a hit.
    pub fn insert_borrowed<Q>(&mut self, key: &Q) -> bool
    where
        T: Borrow<Q> + PartialEq + Hash,
        Q: ?Sized + PartialEq + Hash + ToOwned<Owned = T>,
    {
        self.map.insert_borrowed(key, ())
    }
}

impl Set<Str> {
    /// Adds `key` last using a borrowed `view str`; whether it was new (an item already there keeps
    /// its place). Single probe: zero string clone and zero heap allocations on hit; allocates an
    /// owned `str` key only on a miss, matching [[std.Map.insert_str_view]].
    #[inline]
    pub fn insert_str_view(&mut self, key: &str) -> bool {
        let before: u64 = self.map.keys.len() as u64;
        self.map.ensure_str(key, ()) == before
    }
}

impl<T> Set<T> {
    /// Removes `x` and reports whether it was there. The last item moves into the hole, which
    /// can change iteration order. Use [[std.Set.shift_remove]] to preserve it.
    pub fn remove<Q: ?Sized + PartialEq + Hash>(&mut self, x: &Q) -> bool
    where
        T: PartialEq + Hash + Borrow<Q>,
    {
        self.map.remove(x).is_some()
    }
}

impl<T> Set<T> {
    /// Removes `x` and reports whether it was there, keeping every item in order: the later items
    /// move up one, so this costs the set's size.
    pub fn shift_remove<Q: ?Sized + PartialEq + Hash>(&mut self, x: &Q) -> bool
    where
        T: PartialEq + Hash + Borrow<Q>,
    {
        self.map.shift_remove(x).is_some()
    }
}

impl<T> Set<T> {
    /// A copy of the set's items.
    pub fn items(&self) -> Vec<T>
    where
        T: Clone,
    {
        self.map.keys()
    }
}

impl<T> Set<T> {
    /// The set's items in entry order as a borrowed slice, without copying or allocating.
    pub fn items_view(&self) -> &[T] {
        self.map.keys_view()
    }
}

impl<T> Set<T> {
    /// Runs `f` on every item of `s` in entry order, borrowing each without copying.
    #[inline]
    pub fn for_each<E>(&self, mut f: impl FnMut(&T) -> Result<(), E>) -> Result<(), E> {
        let n: u64 = self.map.keys.len() as u64;
        for i in 0..n {
            f(&self.map.keys[i as usize])?;
        }
        Ok(())
    }
}

impl<T> Set<T> {
    /// Keeps the items `keep` accepts and drops the rest in place; if `keep` fails, `s` is untouched.
    #[inline]
    pub fn retain<E>(&mut self, mut keep: impl FnMut(&T) -> Result<bool, E>) -> Result<(), E>
    where
        T: PartialEq + Hash,
    {
        let n: u64 = self.map.keys.len() as u64;
        if n == 0 {
            return Ok(());
        }
        let mut kept: Vec<u8> = vec![0; n as usize];
        for i in 0..n {
            if keep(&self.map.keys[i as usize])? {
                kept[i as usize] = 1;
            }
        }
        map_apply_kept::<T, ()>(&mut self.map, &kept);
        Ok(())
    }
}

/// Order-independent set equality: two sets are equal when they hold the same items,
/// regardless of insertion order, in zero heap allocations.
impl<T: PartialEq + Hash> PartialEq for Set<T> {
    #[inline]
    fn eq(&self, other: &Self) -> bool {
        let n: u64 = self.map.keys.len() as u64;
        if n != other.map.keys.len() as u64 {
            return false;
        }
        for i in 0..n {
            if !(self.map.keys[i as usize] == other.map.keys[i as usize])
                && seek::<T, (), _>(&other.map, &self.map.keys[i as usize]) == NO_ENTRY
            {
                return false;
            }
        }
        true
    }
}
impl<T: PartialEq + Hash> Eq for Set<T> {}

/// Prints the items in entry order as a Blood set literal (`[a, b]`, or `[]` when empty),
/// each through its own `Show`, so `@derive(std.Show)` takes a `Set` field.
impl<T: std::fmt::Display + Piece> std::fmt::Display for Set<T> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let mut s = Str::new();
        s.push_str("[");
        let n: u64 = self.map.keys.len() as u64;
        for i in 0..n {
            if i > 0 {
                s.push_str(", ");
            }
            Piece::put(&self.map.keys[i as usize], &mut s);
        }
        s.push_str("]");
        f.write_str(&s)
    }
}
