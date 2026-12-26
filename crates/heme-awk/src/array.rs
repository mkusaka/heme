//! Associative arrays that iterate in insertion order.
//!
//! Entries live in a vector and a hash table maps keys to their positions. Arrays whose
//! keys are the consecutive integers from 0 or 1, in order, need no table: the position is
//! the key. `split` results and counted loops stay in that form.

use std::hash::BuildHasher;

use hashbrown::{DefaultHashBuilder, HashTable};

use crate::bstr::Str;
use crate::num;
use crate::value::Value;

struct Entry {
    /// Unused while the array is dense.
    key: Str,
    val: Value,
    hash: u32,
    live: bool,
}

pub struct Array {
    entries: Vec<Entry>,
    live: usize,
    /// First key of a dense array; `None` once a table is needed.
    dense: Option<u32>,
    table: HashTable<u32>,
    hasher: DefaultHashBuilder,
    iters: u32,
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
    /// Text that an existing string can provide without copying.
    Shared(&'a Str),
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
            entries: vec![],
            live: 0,
            dense: Some(1),
            table: HashTable::new(),
            hasher: DefaultHashBuilder::default(),
            iters: 0,
            epoch: 0,
        }
    }
}

impl Array {
    pub fn len(&self) -> usize {
        self.live
    }

    fn hash(&self, s: &[u8]) -> u64 {
        self.hasher.hash_one(s)
    }

    fn find(&self, key: Key) -> Option<usize> {
        if let Some(base) = self.dense {
            let k = match key {
                Key::Int(i) => i,
                Key::Text(s) => canonical(s)?,
                Key::Shared(s) => canonical(s.as_bytes())?,
            };
            return usize::try_from(k - i64::from(base))
                .ok()
                .filter(|i| *i < self.entries.len());
        }
        let mut buf = [0; 24];
        let s = match key {
            Key::Int(i) => num::fmt_i64(i, &mut buf),
            Key::Text(s) => s,
            Key::Shared(s) => s.as_bytes(),
        };
        let h = self.hash(s);
        self.table
            .find(h, |i| {
                let e = &self.entries[*i as usize];
                e.hash == h as u32 && e.key.as_bytes() == s
            })
            .map(|i| *i as usize)
    }

    pub fn get(&self, key: Key) -> Option<&Value> {
        self.find(key).map(|i| &self.entries[i].val)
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
        for (i, e) in self.entries.iter_mut().enumerate() {
            e.key = Str::new(num::fmt_u64(i as u64 + u64::from(base), &mut buf));
            e.hash = self.hasher.hash_one(e.key.as_bytes()) as u32;
        }
        self.rehash();
    }

    fn rehash(&mut self) {
        self.table.clear();
        let entries = &self.entries;
        let hasher = &self.hasher;
        let full = |i: &u32| hasher.hash_one(entries[*i as usize].key.as_bytes());
        self.table.reserve(self.live, full);
        for (i, e) in entries.iter().enumerate().filter(|e| e.1.live) {
            let h = hasher.hash_one(e.key.as_bytes());
            self.table.insert_unique(h, i as u32, full);
        }
    }

    /// The value at `key`, created empty if missing.
    pub fn entry(&mut self, key: Key) -> &mut Value {
        if let Some(i) = self.find(key) {
            return &mut self.entries[i].val;
        }
        if let Some(base) = self.dense {
            let k = match key {
                Key::Int(i) => Some(i),
                Key::Text(s) => canonical(s),
                Key::Shared(s) => canonical(s.as_bytes()),
            };
            let n = self.entries.len();
            let fits = match k {
                Some(k @ (0 | 1)) if n == 0 => {
                    self.dense = Some(k as u32);
                    true
                }
                Some(k) => n > 0 && k == n as i64 + i64::from(base),
                None => false,
            };
            if fits {
                return self.push(Str::EMPTY, 0);
            }
            self.build_table();
        }
        let mut buf = [0; 24];
        let key = match key {
            Key::Int(i) => Str::new(num::fmt_i64(i, &mut buf)),
            Key::Text(s) => Str::new(s),
            Key::Shared(s) => s.clone(),
        };
        let h = self.hash(key.as_bytes());
        let i = u32::try_from(self.entries.len()).expect("array size");
        let (entries, hasher) = (&self.entries, &self.hasher);
        self.table.insert_unique(h, i, |i| {
            hasher.hash_one(entries[*i as usize].key.as_bytes())
        });
        self.push(key, h as u32)
    }

    fn push(&mut self, key: Str, hash: u32) -> &mut Value {
        self.live += 1;
        self.entries.push(Entry {
            key,
            val: Value::Uninit,
            hash,
            live: true,
        });
        &mut self.entries.last_mut().expect("just pushed").val
    }

    pub fn remove(&mut self, key: Key) {
        let Some(i) = self.find(key) else { return };
        if self.live == 1 && self.iters == 0 {
            self.clear();
            return;
        }
        if self.dense.is_some() {
            if i + 1 == self.entries.len() && self.iters == 0 {
                self.entries.pop();
                self.live -= 1;
                return;
            }
            self.build_table();
        }
        let h = self.hash(self.entries[i].key.as_bytes());
        if let Ok(slot) = self.table.find_entry(h, |j| *j as usize == i) {
            slot.remove();
        }
        // The position stays reserved so that open iterations keep their place.
        self.entries[i] = Entry {
            key: Str::EMPTY,
            val: Value::Uninit,
            hash: 0,
            live: false,
        };
        self.live -= 1;
        self.compact();
    }

    fn compact(&mut self) {
        if self.iters == 0 && self.entries.len() > 32 && self.live < self.entries.len() / 2 {
            self.entries.retain(|e| e.live);
            self.rehash();
        }
    }

    pub fn clear(&mut self) {
        self.epoch += 1;
        self.entries.clear();
        self.table.clear();
        self.live = 0;
        self.dense = Some(1);
    }

    /// Replaces the contents with `items` under the keys 1, 2, ...
    pub fn fill<'a>(&mut self, items: impl Iterator<Item = &'a [u8]>) -> usize {
        // Reuse the strings of an earlier split.
        if self.dense == Some(1) && self.iters == 0 {
            let mut n = 0;
            for s in items {
                match self.entries.get_mut(n).map(|e| &mut e.val) {
                    Some(Value::Input(old)) => old.assign(s),
                    Some(v) => *v = Value::input(s),
                    None => *self.push(Str::EMPTY, 0) = Value::input(s),
                }
                n += 1;
            }
            self.entries.truncate(n);
            self.live = n;
            return n;
        }
        self.clear();
        for s in items {
            *self.push(Str::EMPTY, 0) = Value::input(s);
        }
        self.live
    }

    pub fn iter_start(&mut self) -> Iter {
        self.iters += 1;
        Iter {
            at: 0,
            limit: self.entries.len(),
            epoch: self.epoch,
        }
    }

    pub fn iter_next(&self, it: &mut Iter) -> Option<Str> {
        if it.epoch != self.epoch {
            return None;
        }
        while it.at < it.limit.min(self.entries.len()) {
            let i = it.at;
            it.at += 1;
            let e = &self.entries[i];
            if e.live {
                return Some(match self.dense {
                    Some(b) => Str::new(num::fmt_u64(i as u64 + u64::from(b), &mut [0; 24])),
                    None => e.key.clone(),
                });
            }
        }
        None
    }

    pub fn iter_end(&mut self) {
        self.iters -= 1;
        if self.iters == 0 && self.live == 0 {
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
                let shared = Str::new(text.as_bytes());
                let key = match as_int {
                    Some(i) => Key::Int(i),
                    None if rnd(2) == 0 => Key::Shared(&shared),
                    None => Key::Text(text.as_bytes()),
                };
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
}
