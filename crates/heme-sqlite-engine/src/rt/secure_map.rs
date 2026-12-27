//! A keyed SipHash-1-3 map with dense, insertion-ordered entries (`std.SecureMap`).
//!
//! Up to four entries are scanned linearly. Beyond that, a power-of-two table
//! probes eight control bytes at a time. Removal swaps the last entry in.

use super::bytes::{load_u32_le, load_u64_le};

const IDX_MASK: u64 = 0x0000_00ff_ffff_ffff;
const TAG_MASK: u64 = 0xffff_ff00_0000_0000;
const SMALL_MAX: usize = 4;
const EMPTY: u8 = 0x80;
const GROUP: usize = 8;
const LO: u64 = 0x0101_0101_0101_0101;
const HI: u64 = 0x8080_8080_8080_8080;
/// Bit 7 of lane 0, which `matches` sets when the window's own first slot may hold the key.
const HOME: u64 = 0x80;

/// A 128-bit hash key.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SipKey {
    k0: u64,
    k1: u64,
}

struct Sip {
    v0: u64,
    v1: u64,
    v2: u64,
    v3: u64,
}

impl Sip {
    #[inline(always)]
    fn round(&mut self) {
        self.v0 = self.v0.wrapping_add(self.v1);
        self.v1 = self.v1.rotate_left(13) ^ self.v0;
        self.v0 = self.v0.rotate_left(32);
        self.v2 = self.v2.wrapping_add(self.v3);
        self.v3 = self.v3.rotate_left(16) ^ self.v2;
        self.v0 = self.v0.wrapping_add(self.v3);
        self.v3 = self.v3.rotate_left(21) ^ self.v0;
        self.v2 = self.v2.wrapping_add(self.v1);
        self.v1 = self.v1.rotate_left(17) ^ self.v2;
        self.v2 = self.v2.rotate_left(32);
    }
    #[inline(always)]
    fn absorb(&mut self, m: u64) {
        self.v3 ^= m;
        self.round();
        self.v0 ^= m;
    }
    /// The SipHash-2-4 form of `absorb` and `finish`.
    fn finish_24(mut self, words: &[u64], last: u64) -> u64 {
        for &m in words.iter().chain([&last]) {
            self.v3 ^= m;
            self.round();
            self.round();
            self.v0 ^= m;
        }
        self.v2 ^= 0xff;
        for _ in 0..4 {
            self.round();
        }
        self.v0 ^ self.v1 ^ self.v2 ^ self.v3
    }
    #[inline(always)]
    fn finish(mut self, last: u64) -> u64 {
        self.absorb(last);
        self.v2 ^= 0xff;
        self.round();
        self.round();
        self.round();
        self.v0 ^ self.v1 ^ self.v2 ^ self.v3
    }
}

impl SipKey {
    pub fn from_bytes(key: &[u8; 16]) -> Self {
        Self {
            k0: load_u64_le(key, 0),
            k1: load_u64_le(key, 8),
        }
    }

    #[inline(always)]
    fn start(self) -> Sip {
        Sip {
            v0: 0x736f_6d65_7073_6575 ^ self.k0,
            v1: 0x646f_7261_6e64_6f6d ^ self.k1,
            v2: 0x6c79_6765_6e65_7261 ^ self.k0,
            v3: 0x7465_6462_7974_6573 ^ self.k1,
        }
    }

    /// SipHash-1-3 of `data`.
    #[inline]
    pub fn hash13(self, data: &[u8]) -> u64 {
        let mut s = self.start();
        let (words, tail) = data.as_chunks::<8>();
        for w in words {
            s.absorb(u64::from_le_bytes(*w));
        }
        let mut last = [0u8; 8];
        last[..tail.len()].copy_from_slice(tail);
        s.finish((data.len() as u64) << 56 | u64::from_le_bytes(last))
    }

    /// SipHash-2-4 of `data`.
    pub fn hash24(self, data: &[u8]) -> u64 {
        let (words, tail) = data.as_chunks::<8>();
        let words: Vec<u64> = words.iter().map(|w| u64::from_le_bytes(*w)).collect();
        let mut last = [0u8; 8];
        last[..tail.len()].copy_from_slice(tail);
        self.start()
            .finish_24(&words, (data.len() as u64) << 56 | u64::from_le_bytes(last))
    }

    /// `hash13` of the low `n` little-endian bytes of `v`, for `n <= 8`.
    #[inline(always)]
    pub fn hash13_le(self, v: u64, n: u64) -> u64 {
        let mut s = self.start();
        if n == 8 {
            s.absorb(v);
            s.finish(8 << 56)
        } else {
            s.finish(n << 56 | v & ((1 << (n << 3)) - 1))
        }
    }
}

/// A key that hashes under a [`SipKey`]. Borrowed and owned forms agree.
pub trait SipHash {
    fn sip_hash(&self, key: SipKey) -> u64;
}

impl SipHash for [u8] {
    #[inline]
    fn sip_hash(&self, key: SipKey) -> u64 {
        let n = self.len() as u64;
        if n > 8 {
            return key.hash13(self);
        }
        let w = if n == 8 {
            load_u64_le(self, 0)
        } else if n >= 4 {
            u64::from(load_u32_le(self, 0)) | u64::from(load_u32_le(self, n - 4)) << ((n - 4) << 3)
        } else {
            self.iter().rev().fold(0, |w, &b| w << 8 | u64::from(b))
        };
        key.hash13_le(w, n)
    }
}
impl SipHash for Vec<u8> {
    #[inline]
    fn sip_hash(&self, key: SipKey) -> u64 {
        self.as_slice().sip_hash(key)
    }
}
impl SipHash for str {
    #[inline]
    fn sip_hash(&self, key: SipKey) -> u64 {
        self.as_bytes().sip_hash(key)
    }
}
impl SipHash for String {
    #[inline]
    fn sip_hash(&self, key: SipKey) -> u64 {
        self.as_bytes().sip_hash(key)
    }
}
macro_rules! sip_ints {
    ($($t:ty => $u:ty),*) => {$(
        impl SipHash for $t {
            #[inline]
            fn sip_hash(&self, key: SipKey) -> u64 {
                key.hash13_le(u64::from(*self as $u), size_of::<$t>() as u64)
            }
        }
    )*};
}
sip_ints!(bool => u8, u8 => u8, u16 => u16, u32 => u32, u64 => u64, i32 => u32, i64 => u64);

#[derive(Clone, Debug)]
pub struct SecureMap<K, V> {
    key: SipKey,
    keys: Vec<K>,
    values: Vec<V>,
    hashes: Vec<u64>,
    /// Linear probes: zero, or the hash's top 24 bits over the entry number plus one.
    slots: Vec<u64>,
    /// One byte per slot, `EMPTY` or seven hash bits. The first group repeats at the end.
    ctrl: Vec<u8>,
}

#[inline(always)]
fn h2(h: u64) -> u64 {
    h >> 57
}

/// Slots of an eight-byte window that may hold `h2`, before its first empty slot.
#[inline(always)]
fn matches(w: u64, h2: u64) -> u64 {
    let x = w ^ h2.wrapping_mul(LO);
    let free = w & HI;
    x.wrapping_sub(LO) & !x & HI & free.wrapping_sub(1) & !free
}

#[inline(always)]
fn lane(s: usize, bits: u64, mask: usize) -> usize {
    (s + (bits.trailing_zeros() >> 3) as usize) & mask
}

#[inline(always)]
fn set_ctrl(ctrl: &mut [u8], s: usize, b: u8) {
    let mask = ctrl.len() - GROUP - 1;
    ctrl[s] = b;
    ctrl[(s.wrapping_sub(GROUP) & mask) + GROUP] = b;
}

#[inline(always)]
fn fill_slot(slots: &mut [u64], ctrl: &mut [u8], s: usize, h: u64, entry: usize) {
    slots[s] = h & TAG_MASK | (entry as u64 + 1);
    set_ctrl(ctrl, s, h2(h) as u8);
}

#[inline]
fn find_empty(ctrl: &[u8], h: u64) -> usize {
    let mask = ctrl.len() - GROUP - 1;
    let mut s = h as usize & mask;
    loop {
        let free = load_u64_le(ctrl, s as u64) & HI;
        if free != 0 {
            return lane(s, free, mask);
        }
        s = (s + GROUP) & mask;
    }
}

impl<K, V> SecureMap<K, V> {
    #[inline]
    pub fn with_key(key: SipKey) -> Self {
        Self {
            key,
            keys: Vec::new(),
            values: Vec::new(),
            hashes: Vec::new(),
            slots: Vec::new(),
            ctrl: Vec::new(),
        }
    }

    pub fn with_key_and_capacity(key: SipKey, cap: u64) -> Self {
        if cap == 0 {
            return Self::with_key(key);
        }
        let cap = cap as usize;
        let mut slots = 8;
        while slots - (slots >> 2) < cap {
            slots *= 2;
        }
        Self {
            key,
            keys: Vec::with_capacity(cap),
            values: Vec::with_capacity(cap),
            hashes: Vec::with_capacity(cap),
            slots: vec![0; slots],
            ctrl: vec![EMPTY; slots + GROUP],
        }
    }

    #[inline]
    pub fn len(&self) -> u64 {
        self.keys.len() as u64
    }
    #[inline]
    pub fn is_empty(&self) -> bool {
        self.keys.is_empty()
    }
    /// Keys in entry order.
    #[inline]
    pub fn keys_view(&self) -> &[K] {
        &self.keys
    }
    #[inline]
    pub fn values_view(&self) -> &[V] {
        &self.values
    }
    #[inline]
    pub fn values_view_mut(&mut self) -> &mut [V] {
        &mut self.values
    }

    pub fn clear(&mut self) {
        if self.keys.is_empty() {
            return;
        }
        self.keys.clear();
        self.values.clear();
        self.hashes.clear();
        self.slots.fill(0);
        self.ctrl.fill(EMPTY);
    }

    /// The entry in slot `s` when its key is `k`, whose hash is `h`.
    #[inline(always)]
    fn slot_entry<Q>(&self, s: usize, h: u64, k: &Q) -> Option<u64>
    where
        K: std::borrow::Borrow<Q>,
        Q: ?Sized + Eq,
    {
        let e = (self.slots[s] ^ (h & TAG_MASK)).wrapping_sub(1);
        (e < self.keys.len() as u64 && self.keys[e as usize].borrow() == k).then_some(e)
    }

    /// The slot of `k`: linear probing from the home slot, one control window per step, up to the
    /// first window with an empty lane.
    #[inline]
    fn slot_of<Q>(&self, k: &Q, h: u64) -> Option<usize>
    where
        K: std::borrow::Borrow<Q>,
        Q: ?Sized + Eq,
    {
        let mask = self.slots.len() - 1;
        let tag = h & TAG_MASK;
        let mut s = h as usize & mask;
        loop {
            let w = load_u64_le(&self.ctrl, s as u64);
            let mut ms = matches(w, h2(h));
            while ms != 0 {
                let c = lane(s, ms, mask);
                let e = (self.slots[c] ^ tag).wrapping_sub(1);
                if e < self.keys.len() as u64 && self.keys[e as usize].borrow() == k {
                    return Some(c);
                }
                ms &= ms - 1;
            }
            if w & HI != 0 {
                return None;
            }
            s = (s + GROUP) & mask;
        }
    }

    /// The entry number of `k`. One control window at the home slot answers a hit on its first match
    /// and a miss with no match before an empty slot; anything else goes on in `slot_of`. A match in
    /// the home lane is a branch of its own, because the address of that slot is known before the
    /// control word arrives: the two cache misses overlap.
    #[inline(always)]
    pub fn index_of<Q>(&self, k: &Q) -> Option<u64>
    where
        K: std::borrow::Borrow<Q>,
        Q: ?Sized + Eq + SipHash,
    {
        if self.slots.is_empty() {
            return self
                .keys
                .iter()
                .position(|e| e.borrow() == k)
                .map(|e| e as u64);
        }
        let h = k.sip_hash(self.key);
        let mask = self.slots.len() - 1;
        let home = h as usize & mask;
        let w = load_u64_le(&self.ctrl, home as u64);
        let ms = matches(w, h2(h));
        if ms == 0 {
            if w & HI != 0 {
                return None;
            }
        } else if ms & HOME != 0 {
            if let Some(e) = self.slot_entry(home, h, k) {
                return Some(e);
            }
        } else if let Some(e) = self.slot_entry(lane(home, ms, mask), h, k) {
            return Some(e);
        }
        let c = self.slot_of(k, h)?;
        Some((self.slots[c] & IDX_MASK) - 1)
    }

    #[inline]
    pub fn contains<Q>(&self, k: &Q) -> bool
    where
        K: std::borrow::Borrow<Q>,
        Q: ?Sized + Eq + SipHash,
    {
        self.index_of(k).is_some()
    }

    #[inline]
    pub fn get_view<Q>(&self, k: &Q) -> Option<&V>
    where
        K: std::borrow::Borrow<Q>,
        Q: ?Sized + Eq + SipHash,
    {
        self.index_of(k).map(|e| &self.values[e as usize])
    }

    #[inline]
    pub fn get_cloned<Q>(&self, k: &Q) -> Option<V>
    where
        K: std::borrow::Borrow<Q>,
        Q: ?Sized + Eq + SipHash,
        V: Clone,
    {
        self.get_view(k).cloned()
    }

    fn rehash(&mut self, cap: usize) {
        let mut slots = vec![0; cap];
        let mut ctrl = vec![EMPTY; cap + GROUP];
        for (e, &h) in self.hashes.iter().enumerate() {
            let s = find_empty(&ctrl, h);
            fill_slot(&mut slots, &mut ctrl, s, h, e);
        }
        self.slots = slots;
        self.ctrl = ctrl;
    }
}

impl<K: Eq + SipHash, V> SecureMap<K, V> {
    #[inline]
    pub fn insert(&mut self, k: K, v: V) {
        self.put(k, v);
    }

    /// Insert or overwrite, answering the entry number. One control window at the home slot settles
    /// an overwrite of its first match and a new key with a free slot in reach; collisions, longer
    /// runs and growth go out of line.
    #[inline(always)]
    pub fn put(&mut self, k: K, v: V) -> u64 {
        let cap = self.slots.len();
        if cap == 0 {
            return self.insert_small(k, v);
        }
        let h = k.sip_hash(self.key);
        let mask = cap - 1;
        let home = h as usize & mask;
        let n = self.keys.len();
        let w = load_u64_le(&self.ctrl, home as u64);
        let ms = matches(w, h2(h));
        if ms == 0 {
            let free = w & HI;
            if free != 0 && n < cap - (cap >> 2) {
                self.keys.push(k);
                self.values.push(v);
                self.hashes.push(h);
                let s = lane(home, free, mask);
                fill_slot(&mut self.slots, &mut self.ctrl, s, h, n);
                return n as u64;
            }
        } else if ms & HOME != 0 {
            if let Some(e) = self.slot_entry(home, h, &k) {
                self.values[e as usize] = v;
                return e;
            }
        } else if let Some(e) = self.slot_entry(lane(home, ms, mask), h, &k) {
            self.values[e as usize] = v;
            return e;
        }
        self.insert_slow(k, v, h)
    }

    /// Goes on for `put`: a full probe for `k`, then growth and placement.
    #[cold]
    fn insert_slow(&mut self, k: K, v: V, h: u64) -> u64 {
        if let Some(c) = self.slot_of(&k, h) {
            let e = (self.slots[c] & IDX_MASK) - 1;
            self.values[e as usize] = v;
            return e;
        }
        let n = self.keys.len();
        let cap = self.slots.len();
        if n >= cap - (cap >> 2) {
            self.rehash(if cap < 65536 { cap * 4 } else { cap * 2 });
        }
        let s = find_empty(&self.ctrl, h);
        self.keys.push(k);
        self.values.push(v);
        self.hashes.push(h);
        fill_slot(&mut self.slots, &mut self.ctrl, s, h, n);
        n as u64
    }

    fn insert_small(&mut self, k: K, v: V) -> u64 {
        let n = self.keys.len();
        if let Some(e) = self.keys.iter().position(|e| *e == k) {
            self.values[e] = v;
            return e as u64;
        }
        if n < SMALL_MAX {
            self.keys.push(k);
            self.values.push(v);
            return n as u64;
        }
        // From here on with a table of eight slots.
        self.keys.push(k);
        self.values.push(v);
        let mut hashes = Vec::with_capacity(8);
        hashes.extend(self.keys.iter().map(|k| k.sip_hash(self.key)));
        self.hashes = hashes;
        self.rehash(8);
        n as u64
    }

    /// Remove `k`; the last entry takes its number.
    pub fn remove<Q>(&mut self, k: &Q) -> Option<V>
    where
        K: std::borrow::Borrow<Q>,
        Q: ?Sized + Eq + SipHash,
    {
        if self.slots.is_empty() {
            let e = self.keys.iter().position(|e| e.borrow() == k)?;
            self.keys.swap_remove(e);
            return Some(self.values.swap_remove(e));
        }
        let mut hole = self.slot_of(k, k.sip_hash(self.key))?;
        let entry = ((self.slots[hole] & IDX_MASK) - 1) as usize;
        let mask = self.slots.len() - 1;
        // Shift later probes back so that no lookup crosses the hole.
        let mut cur = (hole + 1) & mask;
        while self.slots[cur] != 0 {
            let raw = self.slots[cur];
            let ch = self.hashes[((raw & IDX_MASK) - 1) as usize];
            let home = ch as usize;
            if hole.wrapping_sub(home) & mask < cur.wrapping_sub(home) & mask {
                self.slots[hole] = raw;
                set_ctrl(&mut self.ctrl, hole, h2(ch) as u8);
                hole = cur;
            }
            cur = (cur + 1) & mask;
        }
        self.slots[hole] = 0;
        set_ctrl(&mut self.ctrl, hole, EMPTY);
        let last = self.keys.len() - 1;
        if entry < last {
            let h = self.hashes[last];
            let mut p = h as usize & mask;
            while self.slots[p] & IDX_MASK != last as u64 + 1 {
                p = (p + 1) & mask;
            }
            self.slots[p] = h & TAG_MASK | (entry as u64 + 1);
        }
        self.keys.swap_remove(entry);
        self.hashes.swap_remove(entry);
        Some(self.values.swap_remove(entry))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    /// The reference vectors' key, and the first bytes 0, 1, 2, ...
    fn key() -> SipKey {
        SipKey::from_bytes(&std::array::from_fn(|i| i as u8))
    }

    #[test]
    fn short_words_hash_like_their_bytes() {
        for n in 0..=8u64 {
            let b: Vec<u8> = (0..n as u8).map(|i| i.wrapping_mul(37) ^ 0xa5).collect();
            assert_eq!(b.sip_hash(key()), key().hash13(&b), "length {n}");
        }
        assert_eq!(7u64.sip_hash(key()), key().hash13(&7u64.to_le_bytes()));
        assert_eq!(
            (-2i32).sip_hash(key()),
            key().hash13(&(-2i32).to_le_bytes())
        );
    }

    #[test]
    fn random_edits_match_a_model() {
        let mut m = SecureMap::with_key(key());
        let mut model = HashMap::new();
        let mut x = 0x1234_5678_9abc_def0u64;
        for step in 0..60_000u64 {
            x ^= x << 13;
            x ^= x >> 7;
            x ^= x << 17;
            // The key range breathes, so tables grow, drain and refill.
            let k = (x >> 20) % if step % 20_000 < 10_000 { 3000 } else { 40 };
            if x % 5 < 3 {
                m.insert(k, step);
                model.insert(k, step);
            } else {
                assert_eq!(m.remove(&k), model.remove(&k));
            }
            assert_eq!(m.len(), model.len() as u64);
            assert_eq!(m.get_view(&k), model.get(&k));
        }
        for (k, v) in m.keys_view().iter().zip(m.values_view()) {
            assert_eq!(model.get(k), Some(v));
        }
    }

    #[test]
    fn owned_keys_answer_borrowed_lookups() {
        let mut m = SecureMap::with_key(SipKey::default());
        for i in 0..50u64 {
            m.insert(format!("name{i}"), i);
        }
        assert_eq!(m.get_cloned("name31"), Some(31));
        assert!(!m.contains("name50"));
        assert_eq!(m.keys_view()[7], "name7");
    }
}
