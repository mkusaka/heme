//! Translated from `std/map.blood`.
use super::*;

/// Iteration follows insertion order until [[std.Map.remove]] moves the last entry into the
/// hole. Use [[std.Map.shift_remove]] to preserve order on removal.
///
/// The map uses a fast deterministic unseeded hash (`std.Hash` + `swar_mix`), well suited to
/// trusted compiler/CLI keys and `const` VM evaluation. Not
/// HashDoS-safe: use `std.SecureMap` for untrusted keys. The same goes for `std.Set<T>`, which
/// wraps `Map<T, ()>`.
#[derive(Clone, Debug)]
pub struct Map<K, V> {
    pub(crate) keys: Vec<K>,
    pub(crate) values: Vec<V>,
    pub(crate) ctrl: Vec<u64>,
    pub(crate) idx: Vec<u32>,
    /// The low 32 bits of each entry's `swar_mix`ed hash, in entry order beside `idx`, so
    /// `reindex` buckets from here instead of calling `Hash.hash` on every key again. A map never
    /// hands out a mutable key view, so an entry's hash cannot go stale; a future `keys_mut` has to
    /// refresh this row. `MapSlot.slot` and `idx` are `u32`, capping tables at 2^32 slots
    /// (`MAP_MAX_LOAD` entries, 2^29 ctrl words), well within these 32 bits.
    pub(crate) hash_lo: Vec<u32>,
    pub(crate) growth_left: u64,
}

/// Result of one SwissTable probe: either a live `(slot, index)` or a vacant `(slot, tag)` ready
/// for [[map_place_vacant]]. `tag` is the probe's mixed 32-bit hash, which `map_place_vacant`
/// splits into the `h2` control byte and the entry's cached `hash_lo` word; `group` is the 8-byte
/// ctrl half-word the probe already loaded for `slot >> 3`, so `map_place_vacant` sets the byte
/// without reloading it.
#[derive(Clone, Copy, Debug)]
pub(super) enum MapSlot {
    Occupied {
        slot: u32,
        index: u32,
    },
    Vacant {
        slot: u32,
        tag: u32,
        group: u64,
        rehash: bool,
    },
}

/// The high bit of each byte of a word (`std/bits.blood`).
pub(super) const SWAR_HI: u64 = 0x8080_8080_8080_8080;

/// Steele & Vigna (2021) spectral-optimal 64-bit LCG multiplier; rotating the high 32 bits down
/// gives Knuth multiplicative low-discrepancy bucketing in one `rorx` (vs `shr`+`xor`), feeds
/// the product's bits 57..63 into bits 25..31 for [[swar_h2]], and preserves a 64-bit mask width
/// for clean `lea`/`and` codegen.
pub(crate) const SWAR_MIX_MULT: u64 = 0xd134_2543_de82_ef95;

/// The entry index [[seek]] reports for a key the map does not hold.
pub(super) const NO_ENTRY: u64 = 0xffff_ffff_ffff_ffff;

/// High bit of `growth_left` set when [[erase_slot]] writes a `0xFE` tombstone and cleared by
/// [[reindex_index]]. While clear (`growth_left.to_i64() > 0`), every non-occupied control byte
/// is `0x80` and no group with a free `0x80` lane has ever overflowed, so [[std.Map.insert]] and
/// [[std.Map.put]] place directly into any `0x80` lane of the 16-slot home group.
pub(super) const TOMB_BIT: u64 = 0x8000_0000_0000_0000;

pub(super) const GROWTH_MASK: u64 = 0x7fff_ffff_ffff_ffff;

/// Initial low 8-slot control word with lane 0 cleared for `h2` and lanes 1..7 empty (`0x80`).
pub(super) const FIRST_CTRL_EMPTY: u64 = 0x8080_8080_8080_8000;

/// Entry-row reservation for the initial 16-slot group (`max_load = 12`, plus 1 `replace` scratch).
pub(super) const FIRST_RESERVE: u64 = 13;

/// Slot threshold where [[map_max_load]] switches from 75% (`12/16`, keeping 16..131,072-slot tables
/// low-collision) to 87.5% (`14/16`, fitting 200k entries into 262,144 slots instead of 524,288).
pub(super) const MAP_LARGE_SLOTS: u64 = 262144;

/// Strict upper bound on entry count: 87.5% of 2^32 slots, the largest table whose slot indices fit in `u32`.
pub(super) const MAP_MAX_LOAD: u64 = 0xE000_0000;

#[inline(always)]
pub(super) fn map_max_load(slots: u64) -> u64 {
    if slots >= MAP_LARGE_SLOTS {
        slots.wrapping_sub((slots >> 3))
    } else {
        slots.wrapping_sub((slots >> 2))
    }
}

#[inline(always)]
pub(crate) fn swar_mix(h: u64) -> u64 {
    h.wrapping_mul(SWAR_MIX_MULT).rotate_right(32 as u32)
}

/// The 7 bits a slot's control byte holds: bits 25..31 of the mixed hash. The cached `hash_lo`
/// word carries the same bits, so a probe and a `reindex` choose the same ones from one word.
#[inline(always)]
pub(super) fn swar_h2(mixed: u64) -> u64 {
    (mixed >> 25) & 0x7F
}

/// Loads one aligned 16-byte SIMD control group (`ctrl[g2..g2+2]`) under a single span check.
/// Storing both adjacent `u64` words into a 16-byte stack array with `std.bytes.store_u64_le_slice`
/// and loading via `std.simd.u8x16.load` lets LLVM fold the load into a single `vmovdqu` (or
/// memory-operand `vpcmpeqb`) in both non-LTO and LTO builds instead of 16 byte-wise `vpinsrb`
/// inserts, while keeping `priv ctrl: buf<u64>` and BIR VM evaluation portable and safe.
#[inline(always)]
pub(super) fn ctrl_load16(ctrl: &Vec<u64>, g2_in: u64) -> U8x16 {
    let nw: u64 = ctrl.len() as u64;
    if nw < 2 {
        return U8x16::splat(0x80);
    }
    let g2: u64 = g2_in & nw.wrapping_sub(2);
    let w0: u64 = ctrl[g2 as usize];
    let w1: u64 = ctrl[g2.wrapping_add(1) as usize];
    let mut b: [u8; 16] = [0u8; 16];
    bytes::store_u64_le_slice(&mut b, 0, w0);
    bytes::store_u64_le_slice(&mut b, 8, w1);
    U8x16::load(&b, 0)
}

/// 16-bit bitmask of lanes equal to `h2` (`0x00..0x7F`); lowers to `vpbroadcastb`+`vpcmpeqb`+`vpmovmskb`.
#[inline(always)]
pub(super) fn ctrl_match16(v: U8x16, h2: u8) -> u32 {
    v.eq(U8x16::splat(h2)).bitmask()
}

/// 16-bit bitmask of true `EMPTY` (`0x80`) lanes, excluding `DELETED` (`0xFE`) tombstones.
#[inline(always)]
pub(super) fn ctrl_empty16(v: U8x16) -> u32 {
    v.eq(U8x16::splat(0x80)).bitmask()
}

/// 16-bit bitmask of `DELETED` (`0xFE`) tombstone lanes (called only when a group has no `0x80` lane).
#[inline(always)]
pub(super) fn ctrl_deleted16(v: U8x16) -> u32 {
    v.eq(U8x16::splat(0xfe)).bitmask()
}

/// 16-bit bitmask of occupied lanes (`0x00..0x7F`, high bit clear).
#[inline(always)]
pub(super) fn ctrl_occ16(v: U8x16) -> u32 {
    v.lt(U8x16::splat(0x80)).bitmask()
}

/// Initializes an empty map's 16-slot control table and entry rows with its first entry.
#[cold]
pub(super) fn map_init_first<K, V>(m: &mut Map<K, V>, k: K, v: V, mixed: u64) {
    buf_reserve(&mut m.keys, FIRST_RESERVE);
    m.keys.truncate(0);
    buf_reserve(&mut m.values, FIRST_RESERVE);
    m.values.truncate(0);
    buf_reserve(&mut m.hash_lo, FIRST_RESERVE);
    m.hash_lo.truncate(0);
    buf_push(&mut m.keys, k);
    buf_push(&mut m.values, v);
    buf_push(&mut m.hash_lo, mixed as u32);
    let mut ctrl: Vec<u64> = vec![SWAR_HI; 2];
    ctrl[0] = FIRST_CTRL_EMPTY | swar_h2(mixed);
    m.ctrl = ctrl;
    m.idx = vec![0; 16];
    m.growth_left = 11;
}

/// Whether placing a new entry should rebuild the index: either `growth_left` is exhausted, or the
/// probe crossed >= 8 full groups containing tombstones with >= `slots / 8` dead budget consumed
/// (strictly O(1) amortized over prior removals).
#[inline]
pub(super) fn map_need_reindex_on_tomb(
    nw: u64,
    gl: u64,
    n: u64,
    has_tomb: bool,
    step2: u64,
) -> bool {
    let rem: u64 = gl & GROWTH_MASK;
    if rem == 0 {
        return true;
    }
    if !has_tomb || step2 < 16 {
        return false;
    }
    let slots: u64 = nw << 3;
    let max_load: u64 = map_max_load(slots);
    let consumed: u64 = max_load.wrapping_sub(rem);
    consumed > n && consumed.wrapping_sub(n) >= nw
}

/// Wipes control words in place (zero allocations) when a map becomes empty after consuming at
/// least `slots / 4` slots into tombstones (<= 0.5 word stores amortized per insert).
#[inline]
pub(super) fn map_maybe_clear_graveyard<K, V>(m: &mut Map<K, V>) {
    if m.keys.is_empty() && (m.growth_left & TOMB_BIT) != 0 {
        let nw: u64 = m.ctrl.len() as u64;
        if map_max_load(nw << 3).wrapping_sub((m.growth_left & GROWTH_MASK)) >= (nw << 1) {
            m.clear();
        }
    }
}

impl<K, V> Map<K, V> {
    /// An empty map. There's no map literal, so fill it with `insert`.
    pub fn new() -> Map<K, V> {
        Map {
            keys: Vec::new(),
            values: Vec::new(),
            ctrl: Vec::new(),
            idx: Vec::new(),
            hash_lo: Vec::new(),
            growth_left: 0,
        }
    }
}

impl<K, V> Map<K, V> {
    /// A map with room for `n` entries up front (when `n > 0`, at most one allocation per backing
    /// buffer: `ctrl`, `idx`, `keys`, `values`, and `hash_lo`): the table is sized for `n` at 75% max
    /// load (87.5% from 262,144 slots up) and the entry rows are reserved, so `n` inserts rebuild no
    /// table and grow no row.
    /// It needs no `K: std.Eq + std.Hash` because it looks nothing up:
    /// `std.Map.with_capacity<str, u64>(64)`.
    pub fn with_capacity(n: u64) -> Map<K, V> {
        let mut m: Map<K, V> = Map::<K, V>::new();
        m.reserve(n);
        m
    }
}

impl<K, V> Map<K, V> {
    /// The slots the table holds, so a caller can tell a pre-sized map from a grown one.
    pub fn capacity(&self) -> u64 {
        (self.ctrl.len() as u64) << 3
    }
}

impl<K, V> Map<K, V> {
    /// Makes room for `additional` more entries with at most one allocation per backing buffer: the
    /// table is rebuilt once at the capacity those entries need, `keys` and `hash_lo` reserve
    /// `additional` slots, and `values` reserves `additional + 1` slots (leaving one scratch slot for
    /// `replace` without over-allocating to the full slot count), so the inserts that follow neither
    /// rebuild the table nor grow a row.
    /// A table that already has the slots, `additional` empty ones, and tombstones below the
    /// early-rebuild threshold ([[map_need_reindex_on_tomb]]) keeps its index; anything else is rebuilt
    /// at `max(cur_cap, need_cap)` so tombstones are reclaimed without shrinking. `n + additional`
    /// saturates rather than wrapping: a request past what any table can hold traps in
    /// [[capacity_for]].
    pub fn reserve(&mut self, additional: u64) {
        if additional == 0 {
            return;
        }
        let n: u64 = self.keys.len() as u64;
        let want: u64 = if n > u64::wrapping_sub(u64::MAX, additional) {
            u64::MAX
        } else {
            u64::wrapping_add(n, additional)
        };
        let nw: u64 = self.ctrl.len() as u64;
        let cur_cap: u64 = nw << 3u64;
        let need_cap: u64 = capacity_for(want);
        let target_cap: u64 = if cur_cap > need_cap {
            cur_cap
        } else {
            need_cap
        };
        let gl: u64 = self.growth_left;
        let need_reindex: bool = cur_cap < need_cap || (gl & GROWTH_MASK) < additional;
        // cur_cap >= need_cap >= 16 implies nw >= 2; nw - 2 is the deepest probe step2 possible.
        if need_reindex
            || map_need_reindex_on_tomb(nw, gl, n, (gl & TOMB_BIT) != 0, nw.wrapping_sub(2))
        {
            reindex_index(
                &mut self.ctrl,
                &mut self.idx,
                &mut self.growth_left,
                &self.hash_lo,
                target_cap,
                map_max_load(target_cap),
            );
        }
        let extra: u64 = if additional == u64::MAX {
            additional
        } else {
            additional.wrapping_add(1)
        };
        buf_reserve(&mut self.keys, additional);
        buf_reserve(&mut self.values, extra);
        buf_reserve(&mut self.hash_lo, additional);
    }
}

/// The empty map, so `@derive(std.Default)` takes a `Map` field without asking for `K: std.Eq +
/// std.Hash`: an empty map needs neither to look anything up.
impl<K, V> Default for Map<K, V> {
    fn default() -> Map<K, V> {
        Map::<K, V>::new()
    }
}

impl<K, V> Map<K, V> {
    pub fn len(&self) -> u64 {
        self.keys.len() as u64
    }
}

impl<K, V> Map<K, V> {
    #[inline]
    pub fn is_empty(&self) -> bool {
        self.keys.is_empty()
    }
}

impl<K, V> Map<K, V> {
    /// Removes every entry while keeping the allocated buffers and slot table capacity, so a map
    /// cleared and refilled across rounds allocates once.
    pub fn clear(&mut self) {
        if self.keys.is_empty() && (self.growth_left & TOMB_BIT) == 0 {
            return;
        }
        self.keys.truncate(0);
        self.values.truncate(0);
        self.hash_lo.truncate(0);
        let nw: u64 = self.ctrl.len() as u64;
        if nw >= 2 {
            let cw = &mut self.ctrl[..nw as usize];
            for item in cw.iter_mut() {
                *item = SWAR_HI;
            }
            self.growth_left = map_max_load(nw << 3);
        } else {
            self.growth_left = 0;
        }
    }
}

impl<K, V> Map<K, V> {
    /// The keys in insertion order as a borrowed slice: no copy and no allocation, for a reader that
    /// only walks them. A later write to `m` that moves an entry ends the view's life.
    pub fn keys_view(&self) -> &[K] {
        &self.keys
    }
}

impl<K, V> Map<K, V> {
    /// The values in insertion order as a borrowed slice: no copy and no allocation.
    pub fn values_view(&self) -> &[V] {
        &self.values
    }
}

/// Statically monomorphized key-matching policy for [[map_probe_with]] (zero closure dispatch).
pub(super) trait MapKeyMatch<K, Q: ?Sized> {
    fn skip_first(&self) -> bool;
    fn check_hash_lo(&self) -> bool;
    fn eq_key(&self, a: &K, b: &Q) -> bool;
}

pub(super) struct EqKeyMatch<K> {
    marker: std::marker::PhantomData<(K,)>,
}
impl<K> Clone for EqKeyMatch<K> {
    fn clone(&self) -> Self {
        *self
    }
}
impl<K> Copy for EqKeyMatch<K> {}
impl<K> std::fmt::Debug for EqKeyMatch<K> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("EqKeyMatch").finish()
    }
}

impl<K: PartialEq + Hash + Borrow<Q>, Q: ?Sized + PartialEq + Hash> MapKeyMatch<K, Q>
    for EqKeyMatch<K>
{
    #[inline]
    fn skip_first(&self) -> bool {
        false
    }
    #[inline]
    fn check_hash_lo(&self) -> bool {
        true
    }
    #[inline]
    fn eq_key(&self, a: &K, b: &Q) -> bool {
        Hash::same(a.borrow(), b)
    }
}

/// Probes the aligned 16-way SIMD SwissTable for `k` in one pass using 16-byte group compares and
/// triangular probing, returning either its live `(slot, index)` or the first vacant `(slot, tag)`
/// with the key's mixed hash, which an empty table's first probe also computes so its entry can be
/// cached. `h2` is in `0x00..0x7F` while `EMPTY` (`0x80`) and `DELETED` (`0xFE`) have bit 7 set,
/// so [[ctrl_match16]] flags only occupied slots and [[ctrl_empty16]] stops on the first group
/// holding a true `0x80` lane.
#[inline]
pub(super) fn map_probe_with<K, V, Q: ?Sized, M: MapKeyMatch<K, Q>>(
    m: &Map<K, V>,
    k: &Q,
    mixed: u64,
    matcher: &M,
) -> MapSlot {
    let nw: u64 = m.ctrl.len() as u64;
    if nw < 2 {
        return MapSlot::Vacant {
            slot: 0,
            tag: mixed as u32,
            group: 0,
            rehash: true,
        };
    }
    let nmask: u64 = nw.wrapping_sub(2);
    let h2: u8 = swar_h2(mixed) as u8;
    let mixed_lo: u32 = mixed as u32;
    {
        let (mut g2, mut step2, mut tomb): (u64, u64, u64) = (mixed & nmask, 0, NO_ENTRY);
        loop {
            let base: u64 = g2 << 3;
            let v: U8x16 = ctrl_load16(&m.ctrl, g2);
            let raw_ms: u32 = ctrl_match16(v, h2);
            let mut ms: u32 = if matcher.skip_first() && step2 == 0 {
                raw_ms & raw_ms.wrapping_sub(1)
            } else {
                raw_ms
            };
            while ms != 0 {
                let s: u64 = base.wrapping_add(ms.trailing_zeros() as u32 as u64);
                let e: u64 = m.idx[s as usize] as u64;
                if (!matcher.check_hash_lo() || m.hash_lo[e as usize] == mixed_lo)
                    && matcher.eq_key(&m.keys[e as usize], k)
                {
                    return MapSlot::Occupied {
                        slot: s as u32,
                        index: e as u32,
                    };
                }
                ms = ms & ms.wrapping_sub(1);
            }
            let free: u32 = ctrl_empty16(v);
            if free != 0 {
                let has_tomb: bool = tomb != NO_ENTRY;
                let place: u64 = if has_tomb {
                    tomb
                } else {
                    base.wrapping_add(free.trailing_zeros() as u32 as u64)
                };
                let rehash: bool = map_need_reindex_on_tomb(
                    nw,
                    m.growth_left,
                    m.keys.len() as u64,
                    has_tomb,
                    step2,
                );
                break MapSlot::Vacant {
                    slot: place as u32,
                    tag: mixed_lo,
                    group: m.ctrl[(place >> 3) as usize],
                    rehash,
                };
            }
            let next_tomb: u64 = if tomb == NO_ENTRY {
                let del: u32 = ctrl_deleted16(v);
                if del != 0 {
                    base.wrapping_add(del.trailing_zeros() as u32 as u64)
                } else {
                    NO_ENTRY
                }
            } else {
                tomb
            };
            let ns2: u64 = step2.wrapping_add(2);
            {
                (g2, step2, tomb) = (g2.wrapping_add(ns2) & nmask, ns2, next_tomb);
                continue;
            };
        }
    }
}

#[inline]
pub(super) fn map_probe_slot<K: PartialEq + Hash + Borrow<Q>, V, Q: ?Sized + PartialEq + Hash>(
    m: &Map<K, V>,
    k: &Q,
) -> MapSlot {
    map_probe_hashed::<K, V, _>(m, k, swar_mix(Hash::hash(k)))
}

pub(super) fn map_probe_hashed<K: PartialEq + Hash + Borrow<Q>, V, Q: ?Sized + PartialEq + Hash>(
    m: &Map<K, V>,
    k: &Q,
    mixed: u64,
) -> MapSlot {
    map_probe_with::<K, V, Q, EqKeyMatch<K>>(
        m,
        k,
        mixed,
        &EqKeyMatch {
            marker: std::marker::PhantomData,
        },
    )
}

/// Places a new `(k, v)` pair into the empty slot [[map_probe_slot]] returned, rebuilding the
/// table when `growth_left` is exhausted. `tag` is the probe's mixed 32-bit hash: its `h2` bits go
/// in the control byte and the whole word is kept in `hash_lo`. `group` is the 8-byte ctrl
/// half-word the probe already read for `slot >> 3`, so the byte is set without reloading it.
pub(super) fn map_place_vacant<K: PartialEq + Hash, V>(
    m: &mut Map<K, V>,
    slot: u32,
    tag: u32,
    group: u64,
    rehash: bool,
    k: K,
    v: V,
) -> u64 {
    let n: u64 = m.keys.len() as u64;
    buf_push(&mut m.keys, k);
    buf_push(&mut m.values, v);
    buf_push(&mut m.hash_lo, tag);
    let gl: u64 = m.growth_left;
    if rehash || (gl & GROWTH_MASK) == 0 {
        reindex::<K, V>(m);
    } else {
        m.growth_left = gl.wrapping_sub(1);
        let s: u64 = slot as u64;
        let wi: u64 = s >> 3;
        let sh: u64 = (s & 7) << 3;
        m.ctrl[wi as usize] = (group & !0xFFu64.wrapping_shl(sh as u32))
            | swar_h2(tag as u64).wrapping_shl(sh as u32);
        m.idx[s as usize] = n as u32;
    }
    n
}

/// The entry index of `k`, or [[NO_ENTRY]]: checks the first matching lane (or empty-lane miss)
/// in the key's home group inline with zero loops; `h2` collisions and full-group overflows
/// continue in out-of-line [[seek_slow]] so `seek` and [[std.Map.get]] stay small enough for LLVM
/// to inline their home-group probe automatically (including under ThinLTO) without duplicating
/// the cold probe loop or forcing `@inline(always)`.
#[inline]
pub(super) fn seek<K: PartialEq + Hash + Borrow<Q>, V, Q: ?Sized + PartialEq + Hash>(
    m: &Map<K, V>,
    k: &Q,
) -> u64 {
    if m.keys.is_empty() {
        return NO_ENTRY;
    }
    let nw: u64 = m.ctrl.len() as u64;
    if nw < 2 {
        return NO_ENTRY;
    }
    // For compact keys, prove `idx.len != 0` up front so LLVM can hoist it out of lookup loops
    // (dropping this guard regresses compact-key `--release` lookups even with `seek_slow` out of
    // line). Wide keys defer `m.idx` past `Hash` and `ms != 0`.
    if (std::mem::size_of::<K>() as u64) <= 8 {
        if m.idx.is_empty() {
            return NO_ENTRY;
        }
    }
    let mixed: u64 = swar_mix(Hash::hash(k));
    let g2: u64 = mixed & nw.wrapping_sub(2);
    let v0: U8x16 = ctrl_load16(&m.ctrl, g2);
    let ms: u32 = ctrl_match16(v0, swar_h2(mixed) as u8);
    if ms != 0 {
        let s: u64 = (g2 << 3).wrapping_add(ms.trailing_zeros() as u32 as u64);
        if s >= m.idx.len() as u64 {
            return NO_ENTRY;
        }
        let e0: u64 = m.idx[s as usize] as u64;
        if e0 < m.keys.len() as u64 && Hash::same(m.keys[e0 as usize].borrow(), k) {
            return e0;
        }
    } else if ctrl_empty16(v0) != 0 {
        return NO_ENTRY;
    }
    seek_slow::<K, V, _>(m, k, mixed)
}

/// Out-of-line multi-match / multi-group continuation for [[seek]] and [[std.Map.get]]
/// (expects `m.ctrl.len() >= 2`, re-checked defensively). Marked `@cold` so the emitter attaches
/// `cold noinline` and keeps it out of cross-shard leaf pools, preventing `seek` and `get` from
/// absorbing the probe loop (raising inlining cost and inflating `Map.get` or callers that inline
/// `seek`). On `step2 == 0` the lowest set bit of `raw_ms` was already rejected by the caller
/// (and `0 & (0 - 1) == 0`), so clearing it skips re-comparing that entry with zero extra args.
#[cold]
pub(super) fn seek_slow<K: PartialEq + Hash + Borrow<Q>, V, Q: ?Sized + PartialEq + Hash>(
    m: &Map<K, V>,
    k: &Q,
    mixed: u64,
) -> u64 {
    let nw: u64 = m.ctrl.len() as u64;
    if nw < 2 {
        return NO_ENTRY;
    }
    let idx_len: u64 = m.idx.len() as u64;
    if idx_len == 0 {
        return NO_ENTRY;
    }
    let keys_len: u64 = m.keys.len() as u64;
    if keys_len == 0 {
        return NO_ENTRY;
    }
    let nmask: u64 = nw.wrapping_sub(2);
    let h2: u8 = swar_h2(mixed) as u8;
    {
        let (mut g2, mut step2): (u64, u64) = (mixed & nmask, 0);
        loop {
            let base: u64 = g2 << 3;
            let v: U8x16 = ctrl_load16(&m.ctrl, g2);
            let raw_ms: u32 = ctrl_match16(v, h2);
            let mut ms: u32 = if step2 == 0 {
                raw_ms & raw_ms.wrapping_sub(1)
            } else {
                raw_ms
            };
            while ms != 0 {
                let s: u64 = base.wrapping_add(ms.trailing_zeros() as u32 as u64);
                if s >= idx_len {
                    return NO_ENTRY;
                }
                let e: u64 = m.idx[s as usize] as u64;
                if e < keys_len && Hash::same(m.keys[e as usize].borrow(), k) {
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

impl<K, V> Map<K, V> {
    /// Returns a clone of the value at `k`, or `NotFound`. Checks the home group inline instead of
    /// forwarding through [[seek]], avoiding the `NO_ENTRY` merge jump on hit and saving one generic
    /// `available_externally` leaf slot per `Map<K, V>` instantiation in caller shards.
    #[inline]
    pub fn get<Q: ?Sized + PartialEq + Hash>(&self, k: &Q) -> Result<V, NotFound>
    where
        K: PartialEq + Hash + Borrow<Q>,
        V: Clone,
    {
        let keys_len: u64 = self.keys.len() as u64;
        if keys_len == 0 {
            return Err(NotFound {});
        }
        let nw: u64 = self.ctrl.len() as u64;
        if nw < 2 {
            return Err(NotFound {});
        }
        let vals_len: u64 = self.values.len() as u64;
        if vals_len < keys_len {
            return Err(NotFound {});
        }
        if (std::mem::size_of::<K>() as u64) <= 8 {
            if self.idx.is_empty() {
                return Err(NotFound {});
            }
        }
        let mixed: u64 = swar_mix(Hash::hash(k));
        let g2: u64 = mixed & nw.wrapping_sub(2);
        let v0: U8x16 = ctrl_load16(&self.ctrl, g2);
        let ms: u32 = ctrl_match16(v0, swar_h2(mixed) as u8);
        if ms != 0 {
            let s: u64 = (g2 << 3).wrapping_add(ms.trailing_zeros() as u32 as u64);
            if s >= self.idx.len() as u64 {
                return Err(NotFound {});
            }
            let e0: u64 = self.idx[s as usize] as u64;
            if e0 < keys_len && Hash::same(self.keys[e0 as usize].borrow(), k) {
                return Ok(self.values[e0 as usize].clone());
            }
        } else if ctrl_empty16(v0) != 0 {
            return Err(NotFound {});
        }
        let i: u64 = seek_slow::<K, V, _>(self, k, mixed);
        if i != NO_ENTRY && i < vals_len {
            return Ok(self.values[i as usize].clone());
        }
        Err(NotFound {})
    }
}

impl<V> Map<Str, V> {
    /// Looks up `key` in a `Map<str, V>` by borrowed `view str` without cloning `key`.
    #[inline]
    pub fn get_str(&self, key: &str) -> Result<V, NotFound>
    where
        V: Clone,
    {
        let i: u64 = seek_str::<V>(self, key);
        if i < self.values.len() as u64 {
            Ok(self.values[i as usize].clone())
        } else {
            Err(NotFound {})
        }
    }
}

impl<K, V> Map<K, V> {
    /// An owned clone of the value at `k`, or `None` when the map does not hold it.
    /// Delegates to [[std.Map.get_cloned]]; prefer [[std.Map.get_cloned]] to name the clone or
    /// [[std.Map.get_view]] to borrow the value instead without copying.
    #[inline]
    pub fn lookup<Q: ?Sized + PartialEq + Hash>(&self, k: &Q) -> Option<V>
    where
        K: PartialEq + Hash + Borrow<Q>,
        V: Clone,
    {
        Map::<K, V>::get_cloned(self, k)
    }
}

/// Entry index of the `str` key matching borrowed `key` bytes, or [[NO_ENTRY]]. Reuses
/// [[std.Map.find]], `std.slice.hash<u8>` (bit-exact with `str`'s [[std.Hash]]), and
/// [[std.bytes.eq]], so probes allocate nothing and non-UTF-8 slices safely miss.
#[inline]
pub(super) fn seek_bytes<V>(m: &Map<Str, V>, key: &[u8]) -> u64 {
    if m.keys.is_empty() {
        return NO_ENTRY;
    }
    if m.ctrl.len() < 2 {
        return NO_ENTRY;
    }
    m.find(Hash::hash(key), |k: &Str| bytes::eq(k.as_bytes(), key))
        .unwrap_or(NO_ENTRY)
}

impl<V> Map<Str, V> {
    /// An owned clone of the value at `key` in a `Map<str, V>`, probed by borrowed `view str` without
    /// cloning `key`, or `None` when absent. Delegates to [[std.Map.get_cloned_str]]; prefer
    /// [[std.Map.get_cloned_str]] to name the clone or [[std.Map.get_view_str]] to borrow the value
    /// instead without copying.
    #[inline]
    pub fn lookup_str(&self, key: &str) -> Option<V>
    where
        V: Clone,
    {
        Map::get_cloned_str(self, key)
    }
}

impl<V> Map<Str, V> {
    /// An owned clone of the value at `key` in a `Map<str, V>`, probed by borrowed `[u8]` without
    /// allocating or copying the key, or `None` when absent (including for non-UTF-8 byte slices).
    #[inline]
    pub fn lookup_bytes(&self, key: &[u8]) -> Option<V>
    where
        V: Clone,
    {
        let i: u64 = seek_bytes::<V>(self, key);
        if i < self.values.len() as u64 {
            Some(self.values[i as usize].clone())
        } else {
            None
        }
    }
}

impl<K, V> Map<K, V> {
    /// An owned clone of the value at `k`, or `None` when the map does not hold it. The clone is
    /// explicit and names its cost; [[std.Map.get_view]] borrows the value instead and copies nothing.
    #[inline]
    pub fn get_cloned<Q: ?Sized + PartialEq + Hash>(&self, k: &Q) -> Option<V>
    where
        K: PartialEq + Hash + Borrow<Q>,
        V: Clone,
    {
        let i: u64 = seek::<K, V, _>(self, k);
        if i < self.values.len() as u64 {
            Some(self.values[i as usize].clone())
        } else {
            None
        }
    }
}

impl<V> Map<Str, V> {
    /// An owned clone of the value at `key` in a `Map<str, V>`, probed by borrowed `view str` so the
    /// key costs no clone; [[std.Map.get_view_str]] borrows the value instead.
    #[inline]
    pub fn get_cloned_str(&self, key: &str) -> Option<V>
    where
        V: Clone,
    {
        let i: u64 = seek_str::<V>(self, key);
        if i < self.values.len() as u64 {
            Some(self.values[i as usize].clone())
        } else {
            None
        }
    }
}

impl<K, V> Map<K, V> {
    /// Borrows the value at `k` in place as `view V` without copying, or `None` when absent.
    #[inline]
    pub fn get_view<Q: ?Sized + PartialEq + Hash>(&self, k: &Q) -> Option<&V>
    where
        K: PartialEq + Hash + Borrow<Q>,
    {
        let i: u64 = seek::<K, V, _>(self, k);
        if i < self.values.len() as u64 {
            Some(&self.values[i as usize])
        } else {
            None
        }
    }
}

impl<V> Map<Str, V> {
    /// Borrows the value at `key` in a `Map<str, V>` as `view V` by borrowed `view str` with zero copies.
    #[inline]
    pub fn get_view_str<'a>(&'a self, key: &'a str) -> Option<&'a V> {
        let i: u64 = seek_str::<V>(self, key);
        if i < self.values.len() as u64 {
            Some(&self.values[i as usize])
        } else {
            None
        }
    }
}

impl<K, V> Map<K, V> {
    #[inline]
    pub fn contains<Q: ?Sized + PartialEq + Hash>(&self, k: &Q) -> bool
    where
        K: PartialEq + Hash + Borrow<Q>,
    {
        seek::<K, V, _>(self, k) != NO_ENTRY
    }
}

impl<V> Map<Str, V> {
    /// Whether `m` contains `key`, probed by borrowed `view str` with zero allocations.
    #[inline]
    pub fn contains_str(&self, key: &str) -> bool {
        seek_str::<V>(self, key) != NO_ENTRY
    }
}

impl<V> Map<Str, V> {
    /// Whether `m` contains `key`, probed by borrowed `[u8]` with zero allocations; non-UTF-8 byte
    /// slices safely return `false`.
    #[inline]
    pub fn contains_bytes(&self, key: &[u8]) -> bool {
        seek_bytes::<V>(self, key) != NO_ENTRY
    }
}

impl<K, V> Map<K, V> {
    /// An owned copy of the map's keys, for a caller that keeps them; [[std.Map.keys_view]] borrows
    /// the same entries without allocating.
    pub fn keys(&self) -> Vec<K>
    where
        K: Clone,
    {
        rt::clone_vec(&self.keys)
    }
}

impl<K, V> Map<K, V> {
    /// An owned copy of the map's values; [[std.Map.values_view]] borrows them instead.
    pub fn values(&self) -> Vec<V>
    where
        V: Clone,
    {
        rt::clone_vec(&self.values)
    }
}

impl<K, V> Map<K, V> {
    /// The entry index of `k`, or `NotFound`.
    #[inline]
    pub fn index_of<Q: ?Sized + PartialEq + Hash>(&self, k: &Q) -> Result<u64, NotFound>
    where
        K: PartialEq + Hash + Borrow<Q>,
    {
        let i: u64 = seek::<K, V, _>(self, k);
        if i == NO_ENTRY {
            Err(NotFound {})
        } else {
            Ok(i)
        }
    }
}

impl<V> Map<Str, V> {
    /// The entry index of `key` in a `Map<str, V>` by borrowed `view str`, or `NotFound`.
    #[inline]
    pub fn index_of_str(&self, key: &str) -> Result<u64, NotFound> {
        let i: u64 = seek_str::<V>(self, key);
        if i == NO_ENTRY {
            Err(NotFound {})
        } else {
            Ok(i)
        }
    }
}

impl<T, V> Map<Vec<T>, V> {
    /// The entry index of the key that equals the borrowed `k`, or `NotFound`, without copying
    /// `k`: `std.Map.index_of_slice<u8, u64>(counts, line[a..b])` looks up raw bytes.
    pub fn index_of_slice(&self, k: &[T]) -> Result<u64, NotFound>
    where
        T: PartialEq + Hash,
    {
        self.find(Hash::hash(k), |key: &Vec<T>| key == k)
    }
}

impl<K, V> Map<K, V> {
    /// The entry index of the key `is` accepts, probing from `h`, or `NotFound`. `h` must be the
    /// `std.Hash.hash` the wanted key has, so anything that hashes and compares like the key can
    /// look it up.
    #[inline]
    pub fn find(&self, h: u64, mut is: impl FnMut(&K) -> bool) -> Result<u64, NotFound> {
        if self.keys.is_empty() {
            return Err(NotFound {});
        }
        let nw: u64 = self.ctrl.len() as u64;
        if nw < 2 {
            return Err(NotFound {});
        }
        let nmask: u64 = nw.wrapping_sub(2);
        let mixed: u64 = swar_mix(h);
        let h2: u8 = swar_h2(mixed) as u8;
        {
            let (mut g2, mut step2): (u64, u64) = (mixed & nmask, 0);
            loop {
                let base: u64 = g2 << 3;
                let v: U8x16 = ctrl_load16(&self.ctrl, g2);
                let mut ms: u32 = ctrl_match16(v, h2);
                while ms != 0 {
                    let e: u64 = self.idx
                        [base.wrapping_add(ms.trailing_zeros() as u32 as u64) as usize]
                        as u64;
                    if is(&self.keys[e as usize]) {
                        return Ok(e);
                    }
                    ms = ms & ms.wrapping_sub(1);
                }
                if ctrl_empty16(v) != 0 {
                    return Err(NotFound {});
                }
                let ns2: u64 = step2.wrapping_add(2);
                {
                    (g2, step2) = (g2.wrapping_add(ns2) & nmask, ns2);
                    continue;
                };
            }
        }
    }
}
