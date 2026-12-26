//! Associative arrays that iterate in insertion order.
//!
//! Entries live in pages of a fixed size, so growing never copies them, and the text of
//! the keys is packed into large chunks instead of one allocation each. A hash table maps
//! keys to positions. Arrays whose keys are the consecutive integers from 0 or 1, in order,
//! need neither keys nor a table: the position is the key. `split` results and counted
//! loops stay in that form.

use std::hash::BuildHasher;

use hashbrown::hash_table::Entry;
use hashbrown::{DefaultHashBuilder, HashTable};

use crate::bstr::Str;
use crate::num;
use crate::scan::same;
use crate::value::Value;

#[cfg(test)]
#[path = "tests/array.rs"]
mod ported;

const PAGE_BITS: usize = 16;
const PAGE: usize = 1 << PAGE_BITS;
const CHUNK: usize = 1 << 20;
/// Key text starts at multiples of this, so that 32 bits can address 16 GiB of it.
const UNIT: usize = 4;
/// Tables up to this size are kept when an array is emptied.
const KEEP_SLOTS: usize = 65_536;

/// A growable list in pages. The first page grows on demand, later ones are allocated whole.
struct Pages<T> {
    pages: Vec<Vec<T>>,
    len: usize,
}

impl<T> Pages<T> {
    const NEW: Pages<T> = Pages {
        pages: vec![],
        len: 0,
    };

    fn get(&self, i: usize) -> &T {
        &self.pages[i >> PAGE_BITS][i & (PAGE - 1)]
    }

    fn get_mut(&mut self, i: usize) -> &mut T {
        &mut self.pages[i >> PAGE_BITS][i & (PAGE - 1)]
    }

    fn push(&mut self, v: T) {
        if self.len >> PAGE_BITS == self.pages.len() {
            let size = if self.pages.is_empty() { 0 } else { PAGE };
            self.pages.push(Vec::with_capacity(size));
        }
        self.pages[self.len >> PAGE_BITS].push(v);
        self.len += 1;
    }

    /// Keeps the first `n` items, and the allocation of the first page.
    fn truncate(&mut self, n: usize) {
        if n >= self.len {
            return;
        }
        self.pages.truncate((n >> PAGE_BITS) + 1);
        if let Some(p) = self.pages.last_mut() {
            p.truncate(n & (PAGE - 1));
        }
        self.len = n;
    }

    fn iter(&self) -> impl Iterator<Item = &T> {
        self.pages.iter().flatten()
    }
}

/// Marks a removed entry.
const DEAD: u32 = u32::MAX;

/// Where the text of a key is.
#[derive(Clone, Copy)]
struct KeyRef {
    len: u32,
    /// Chunk number times the units in a chunk, plus the unit within it.
    at: u32,
}

/// Key text, packed into chunks that never move.
struct Texts(Vec<Vec<u8>>);

impl Texts {
    fn push(&mut self, s: &[u8]) -> KeyRef {
        let start = |c: &Vec<u8>| c.len().next_multiple_of(UNIT);
        let fits = self
            .0
            .last()
            .is_some_and(|c| start(c) + s.len() <= CHUNK && start(c) < CHUNK);
        if !fits {
            // The first chunk grows on demand because most arrays are small.
            let size = if self.0.is_empty() { s.len() } else { CHUNK };
            self.0.push(Vec::with_capacity(size.max(s.len())));
        }
        let id = self.0.len() - 1;
        let chunk = &mut self.0[id];
        let off = start(chunk);
        chunk.resize(off, 0);
        chunk.extend_from_slice(s);
        let at = id * (CHUNK / UNIT) + off / UNIT;
        KeyRef {
            len: u32::try_from(s.len()).expect("key length"),
            at: u32::try_from(at).expect("array size"),
        }
    }

    #[inline(always)]
    fn get(&self, k: &KeyRef) -> &[u8] {
        const PER_CHUNK: usize = CHUNK / UNIT;
        let at = k.at as usize;
        &self.0[at / PER_CHUNK][at % PER_CHUNK * UNIT..][..k.len as usize]
    }
}

#[derive(Clone, Copy, PartialEq)]
pub enum Role {
    Open,
    Array,
    Scalar,
}

pub struct Array {
    vals: Pages<Value>,
    /// One for each value, unless the array is dense.
    keys: Pages<KeyRef>,
    texts: Texts,
    live: usize,
    /// First key of a dense array; `None` once a table is needed.
    dense: Option<u32>,
    table: HashTable<u32>,
    hasher: DefaultHashBuilder,
    iters: u32,
    /// What an open name turned out to be.
    pub role: Role,
    /// Changes when everything is removed, which ends open iterations.
    epoch: u64,
}

/// A `for (k in a)` in progress. Later insertions are not visited.
pub struct Iter {
    at: usize,
    limit: usize,
    epoch: u64,
}

/// A subscript: small integers avoid text where possible.
#[derive(Clone, Copy)]
pub enum Key<'a> {
    Int(i64),
    Text(&'a [u8]),
}

/// Reads a canonical non-negative decimal integer.
fn canonical(s: &[u8]) -> Option<i64> {
    if s.is_empty() || s.len() > 9 || (s[0] == b'0' && s.len() > 1) {
        return None;
    }
    s.iter().try_fold(0i64, |v, b| {
        b.is_ascii_digit().then(|| v * 10 + i64::from(b - b'0'))
    })
}

impl Default for Array {
    fn default() -> Array {
        Array {
            vals: Pages::NEW,
            keys: Pages::NEW,
            texts: Texts(vec![]),
            live: 0,
            dense: Some(1),
            table: HashTable::new(),
            hasher: DefaultHashBuilder::default(),
            iters: 0,
            role: Role::Open,
            epoch: 0,
        }
    }
}

impl Array {
    /// Length, open iterations and number of clears.
    #[cfg(test)]
    pub fn state(&self) -> (usize, u32, u64) {
        (self.live, self.iters, self.epoch)
    }

    #[cfg(test)]
    pub fn values(&self) -> impl Iterator<Item = &Value> {
        self.vals.iter()
    }

    pub fn len(&self) -> usize {
        self.live
    }

    #[inline(always)]
    fn hash(&self, s: &[u8]) -> u64 {
        self.hasher.hash_one(s)
    }

    /// Position of a key in a dense array.
    fn dense_at(&self, base: u32, key: Key) -> Option<usize> {
        let k = match key {
            Key::Int(i) => i,
            Key::Text(s) => canonical(s)?,
        };
        usize::try_from(k - i64::from(base))
            .ok()
            .filter(|i| *i < self.vals.len)
    }

    #[inline]
    fn hashed_at(&self, s: &[u8]) -> Option<usize> {
        self.table
            .find(self.hash(s), |i| self.is_key(*i, s))
            .map(|i| *i as usize)
    }

    #[inline(always)]
    fn is_key(&self, i: u32, s: &[u8]) -> bool {
        same(self.texts.get(self.keys.get(i as usize)), s)
    }

    fn find(&self, key: Key) -> Option<usize> {
        if let Some(base) = self.dense {
            return self.dense_at(base, key);
        }
        let mut buf = [0; 24];
        let s = match key {
            Key::Int(i) => num::fmt_i64(i, &mut buf),
            Key::Text(s) => s,
        };
        self.hashed_at(s)
    }

    pub fn get(&self, key: Key) -> Option<&Value> {
        self.find(key).map(|i| self.vals.get(i))
    }

    pub fn contains(&self, key: Key) -> bool {
        self.find(key).is_some()
    }

    /// Switches to hashed form.
    fn build_table(&mut self) {
        let Some(base) = self.dense.take() else {
            return;
        };
        let mut buf = [0; 24];
        for i in 0..self.vals.len as u64 {
            let s = num::fmt_u64(i + u64::from(base), &mut buf);
            self.keys.push(self.texts.push(s));
        }
        self.rehash(self.live);
    }

    /// Builds the table for `room` entries. Going through the keys in order is much faster
    /// than what a table does to grow, which is to look them up in the order of the hashes.
    fn rehash(&mut self, room: usize) {
        self.table = HashTable::new();
        let (keys, texts, hasher) = (&self.keys, &self.texts, &self.hasher);
        let full = |i: &u32| hasher.hash_one(texts.get(keys.get(*i as usize)));
        self.table.reserve(room, full);
        for (i, k) in keys.iter().enumerate().filter(|k| k.1.len != DEAD) {
            let h = hasher.hash_one(texts.get(k));
            self.table.insert_unique(h, i as u32, full);
        }
    }

    /// Whether every position holds an entry with its own key text, so that positions can
    /// be remembered while nothing is removed.
    pub fn is_solid(&self) -> bool {
        self.dense.is_none() && self.live == self.vals.len
    }

    /// The value at position `i` if it belongs to `key`. The array must be `is_solid`.
    pub fn at(&mut self, i: usize, key: &[u8]) -> Option<&mut Value> {
        let found = i < self.keys.len && same(self.texts.get(self.keys.get(i)), key);
        found.then(|| self.vals.get_mut(i))
    }

    pub fn value_at(&mut self, i: usize) -> &mut Value {
        self.vals.get_mut(i)
    }

    /// The value at `key`, created empty if missing.
    #[inline]
    pub fn entry(&mut self, key: Key) -> &mut Value {
        let i = self.position(key);
        self.vals.get_mut(i)
    }

    /// Position of `key`, which is added if missing.
    pub fn position(&mut self, key: Key) -> usize {
        if let Some(base) = self.dense {
            if let Some(i) = self.dense_at(base, key) {
                return i;
            }
            let k = match key {
                Key::Int(i) => Some(i),
                Key::Text(s) => canonical(s),
            };
            let n = self.vals.len;
            let fits = match k {
                Some(k @ (0 | 1)) if n == 0 => {
                    self.dense = Some(k as u32);
                    true
                }
                Some(k) => n > 0 && k == n as i64 + i64::from(base),
                None => false,
            };
            if fits {
                return self.push();
            }
            self.build_table();
        }
        let mut buf = [0; 24];
        let s = match key {
            Key::Int(i) => num::fmt_i64(i, &mut buf),
            Key::Text(s) => s,
        };
        if self.table.len() == self.table.capacity() {
            if let Some(i) = self.hashed_at(s) {
                return i;
            }
            // Leaves some room even if removed entries, not growth, filled the table.
            self.rehash(self.live + self.live / 8 + 1);
        }
        let i = u32::try_from(self.vals.len).expect("array size");
        let (keys, texts, hasher) = (&self.keys, &self.texts, &self.hasher);
        let slot = self.table.entry(
            hasher.hash_one(s),
            |i| same(texts.get(keys.get(*i as usize)), s),
            |i| hasher.hash_one(texts.get(keys.get(*i as usize))),
        );
        match slot {
            Entry::Occupied(e) => return *e.get() as usize,
            Entry::Vacant(e) => e.insert(i),
        };
        self.keys.push(self.texts.push(s));
        self.push()
    }

    fn push(&mut self) -> usize {
        self.live += 1;
        self.vals.push(Value::Uninit);
        self.vals.len - 1
    }

    pub fn remove(&mut self, key: Key) {
        let Some(i) = self.find(key) else { return };
        if self.live == 1 && self.iters == 0 {
            self.clear();
            return;
        }
        if self.dense.is_some() {
            if i + 1 == self.vals.len && self.iters == 0 {
                self.vals.truncate(i);
                self.live -= 1;
                return;
            }
            self.build_table();
        }
        let h = self.hash(self.texts.get(self.keys.get(i)));
        if let Ok(slot) = self.table.find_entry(h, |j| *j as usize == i) {
            slot.remove();
        }
        // The position stays reserved so that open iterations keep their place.
        self.keys.get_mut(i).len = DEAD;
        *self.vals.get_mut(i) = Value::Uninit;
        self.live -= 1;
        self.compact();
    }

    fn compact(&mut self) {
        if self.iters > 0 || self.vals.len <= self.live * 2 + 64 {
            return;
        }
        let (keys, vals) = (&mut self.keys, &mut self.vals);
        let (old_keys, old_vals) = (
            std::mem::replace(keys, Pages::NEW),
            std::mem::replace(vals, Pages::NEW),
        );
        let old_texts = std::mem::replace(&mut self.texts, Texts(vec![]));
        let old_vals = old_vals.pages.into_iter().flatten();
        for (k, v) in old_keys.iter().zip(old_vals).filter(|e| e.0.len != DEAD) {
            keys.push(self.texts.push(old_texts.get(k)));
            vals.push(v);
        }
        self.rehash(self.live);
    }

    pub fn clear(&mut self) {
        self.epoch += 1;
        self.vals.truncate(0);
        self.keys.truncate(0);
        // A chunk made for one long key is not worth keeping.
        let first = self.texts.0.first();
        self.texts
            .0
            .truncate(first.is_some_and(|c| c.len() <= CHUNK).into());
        if let Some(c) = self.texts.0.first_mut() {
            c.clear();
        }
        if self.table.capacity() > KEEP_SLOTS {
            self.table = HashTable::new();
        } else {
            self.table.clear();
        }
        self.live = 0;
        self.dense = Some(1);
    }

    /// Replaces the contents with `items` under the keys 1, 2, ...
    pub fn fill<'a>(&mut self, items: impl Iterator<Item = &'a [u8]>) -> usize {
        // Reuse the strings of an earlier split.
        let reuse = self.dense == Some(1) && self.iters == 0;
        if !reuse {
            self.clear();
        }
        let mut n = 0;
        for s in items {
            if n < self.vals.len {
                match self.vals.get_mut(n) {
                    Value::Input(old) => old.assign(s),
                    v => *v = Value::input(s),
                }
            } else {
                self.vals.push(Value::input(s));
            }
            n += 1;
        }
        self.vals.truncate(n);
        self.live = n;
        n
    }

    pub fn iter_start(&mut self) -> Iter {
        self.iters += 1;
        Iter {
            at: 0,
            limit: self.vals.len,
            epoch: self.epoch,
        }
    }

    pub fn iter_next(&self, it: &mut Iter) -> Option<Str> {
        if it.epoch != self.epoch {
            return None;
        }
        while it.at < it.limit.min(self.vals.len) {
            let i = it.at;
            it.at += 1;
            if let Some(b) = self.dense {
                let n = i as u64 + u64::from(b);
                return Some(Str::new(num::fmt_u64(n, &mut [0; 24])));
            }
            let k = self.keys.get(i);
            if k.len != DEAD {
                return Some(Str::new(self.texts.get(k)));
            }
        }
        None
    }

    pub fn iter_end(&mut self) {
        self.iters -= 1;
        if self.iters == 0 && self.live == 0 && self.vals.len > 0 {
            self.clear();
        }
        self.compact();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn keys(a: &mut Array) -> Vec<String> {
        let mut it = a.iter_start();
        let mut v = vec![];
        while let Some(k) = a.iter_next(&mut it) {
            v.push(String::from_utf8(k.as_bytes().to_vec()).unwrap());
        }
        a.iter_end();
        v
    }

    /// Random operations must behave like an insertion-ordered map, whatever the
    /// internal representation.
    #[test]
    fn behaves_like_an_ordered_map() {
        let mut s = 12345u64;
        let mut rnd = |n: u64| {
            s = s.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1);
            (s >> 33) % n
        };
        for round in 0..300 {
            let mut a = Array::default();
            let mut model: Vec<(String, f64)> = vec![];
            for _ in 0..rnd(200) {
                let text = match (round % 3, rnd(12)) {
                    (0, 0) => format!("k{}", rnd(9)),
                    (1, _) => (model.len() as u64 + rnd(2)).to_string(),
                    _ => rnd(40).to_string(),
                };
                let as_int = text.parse().ok().filter(|_| rnd(2) == 0);
                let key = as_int.map_or(Key::Text(text.as_bytes()), Key::Int);
                let at = model.iter().position(|e| e.0 == text);
                assert_eq!(a.contains(key), at.is_some());
                if rnd(4) == 0 {
                    a.remove(key);
                    at.map(|i| model.remove(i));
                } else {
                    let v = rnd(100) as f64;
                    *a.entry(key) = Value::Num(v);
                    match at {
                        Some(i) => model[i].1 = v,
                        None => model.push((text.clone(), v)),
                    }
                }
                assert_eq!(a.len(), model.len());
            }
            assert_eq!(
                keys(&mut a),
                model.iter().map(|e| e.0.clone()).collect::<Vec<_>>()
            );
            for (k, v) in &model {
                assert_eq!(a.entry(Key::Text(k.as_bytes())).num(), *v);
            }
        }
    }

    #[test]
    fn iteration_ignores_later_changes() {
        let mut a = Array::default();
        for i in 1..=4 {
            a.entry(Key::Int(i));
        }
        let mut it = a.iter_start();
        assert_eq!(a.iter_next(&mut it).unwrap().as_bytes(), b"1");
        a.remove(Key::Int(2));
        a.remove(Key::Int(4));
        a.entry(Key::Int(4));
        a.entry(Key::Text(b"new"));
        assert_eq!(a.iter_next(&mut it).unwrap().as_bytes(), b"3");
        assert!(a.iter_next(&mut it).is_none());
        a.iter_end();
        assert_eq!(keys(&mut a), ["1", "3", "4", "new"]);
        let mut it = a.iter_start();
        a.iter_next(&mut it);
        a.fill([&b"x"[..], b"y"].into_iter());
        assert!(a.iter_next(&mut it).is_none());
        a.iter_end();
        assert_eq!(keys(&mut a), ["1", "2"]);
    }

    #[test]
    fn large_arrays_span_pages_and_chunks() {
        let mut a = Array::default();
        let key = |i: usize| format!("{i:0>20}");
        let long = vec![b'x'; CHUNK + 5];
        for i in 0..PAGE + 9 {
            *a.entry(Key::Text(key(i).as_bytes())) = Value::Num(i as f64);
        }
        *a.entry(Key::Text(&long)) = Value::Num(-1.0);
        a.entry(Key::Text(b""));
        assert!(a.texts.0.len() > 1);
        for i in (0..PAGE + 9).filter(|i| i % 3 != 0) {
            a.remove(Key::Text(key(i).as_bytes()));
        }
        for i in 0..PAGE + 9 {
            let v = a.get(Key::Text(key(i).as_bytes())).map(Value::num);
            assert_eq!(v, (i % 3 == 0).then_some(i as f64));
        }
        assert_eq!(a.get(Key::Text(&long)).map(Value::num), Some(-1.0));
        assert!(a.contains(Key::Text(b"")));
        assert_eq!(
            {
                let mut it = a.iter_start();
                a.iter_next(&mut it)
            }
            .unwrap()
            .len(),
            20
        );
    }
}
