//! Translated from `std.BinaryHeap`.
pub use crate::made::types::*;
use crate::*;
use std::sync::{Arc, Mutex};

// std/heap/binary_heap.blood
impl<T> BinaryHeap<T> {
    /// Borrows the greatest item in place as `view T` without copying, or `None` when empty.
    #[inline(always)]
    pub fn peek_view(&self) -> Option<&T> {
        self.data.get(0)
    }
}

// std/heap/binary_heap.blood
impl<T> BinaryHeap<T> {
    /// Removes and returns the greatest item in `O(log n)` time, or `None` when empty, with zero
    /// element clones.
    #[inline]
    pub fn pop(&mut self) -> Option<T>
    where
        T: Ord,
    {
        let n: u64 = self.data.len() as u64;
        if n == 0 {
            return None;
        }
        let last: T = self.data.pop().expect("pop of an empty buffer");
        if n == 1 {
            return Some(last);
        }
        let s = &mut self.data[..n.wrapping_sub(1) as usize];
        Some(rt::BinaryHeap::sift_down_floyd4(s, 0, last))
    }
}

// std/heap/binary_heap.blood
impl<T> BinaryHeap<T> {
    /// Inserts `x` into the heap in `O(log n)` time using hole-sifting (one store per promoted
    /// ancestor along the root-to-leaf path, avoiding redundant swaps and element clones).
    #[inline]
    pub fn push(&mut self, x: T)
    where
        T: Ord,
    {
        let end: u64 = self.data.len() as u64;
        if end >= self.cap {
            rt::BinaryHeap::grow_push_cap(self, end);
        }
        if end > 0 {
            let p: u64 = end.wrapping_sub(1) >> 2;
            if p < end && rt::BinaryHeap::lt(&self.data[p as usize], &x) {
                rt::BinaryHeap::push_sift_up4(self, end, p, x);
                return;
            }
        }
        self.data.push(x);
    }
}

// std/heap/binary_heap.blood
impl<T> BinaryHeap<T> {
    /// An empty heap with room for at least `n` items (rounded up with `std.rt.buf_cap`). Passing
    /// `0` allocates nothing, matching [[std.BinaryHeap.new]].
    #[inline]
    pub fn with_capacity(n: u64) -> BinaryHeap<T> {
        if n == 0 {
            return rt::BinaryHeap::new();
        }
        let cap: u64 = rt::rt::buf_cap(n);
        BinaryHeap::<T> {
            data: Vec::with_capacity(cap as usize),
            cap,
        }
    }
}

// std/heap/binary_heap.blood
impl<T: Ord> BinaryHeap<T> {
    /// Replaces `s[0]` by sifting `x` down from `start` (either `0` or the already-selected greatest
    /// child of `0` with `x < s[start]`) using Floyd's bottom-up descent, a short upward scan, and a
    /// one-store-per-level shift back to `0`. Returns the displaced `s[0]`. Caller ensures `start < s.len`.
    #[inline(always)]
    pub(crate) fn sift_down_floyd4(s: &mut [T], start: u64, x: T) -> T {
        let n: u64 = s.len() as u64;
        let mut pos: u64 = rt::BinaryHeap::descend_leaf4(s, start);
        while pos > start && pos < n && rt::BinaryHeap::lt(&s[pos as usize], &x) {
            pos = pos.wrapping_sub(1) >> 2;
        }
        let mut carry: T = x;
        while pos > 0 && pos < n {
            carry = rt::BinaryHeap::replace_slot(&mut s[pos as usize], carry);
            pos = pos.wrapping_sub(1) >> 2;
        }
        rt::BinaryHeap::replace_slot(&mut s[0], carry)
    }
}

// std/heap/binary_heap.blood
impl<T> BinaryHeap<T> {
    /// Cold growth path when `n >= h.cap`.
    #[cold]
    pub(crate) fn grow_push_cap(&mut self, n: u64) {
        let next: u64 = rt::rt::buf_cap(n.wrapping_add(1));
        if next > n {
            buf_reserve(&mut self.data, next.wrapping_sub(n));
        }
        self.cap = next;
    }
}

// std/heap/binary_heap.blood
impl<T: Ord> BinaryHeap<T> {
    /// Strict less-than helper over [[std.Ord]].
    #[inline(always)]
    pub(crate) fn lt(a: &T, b: &T) -> bool {
        matches!(a.cmp(b), Ordering::Less)
    }
}

// std/heap/binary_heap.blood
impl<T> BinaryHeap<T> {
    /// Sift-up path for [[std.BinaryHeap.push]] when `x` strictly exceeds `h.data[parent]`.
    /// Packs the 2-bit child offsets along the upward scan (up to 32 levels = 4^32 items) into a
    /// single `u64`, then shifts ancestors down in one pass with one store per level.
    #[inline]
    pub(crate) fn push_sift_up4(&mut self, end: u64, parent: u64, x: T)
    where
        T: Ord,
    {
        let s = &mut self.data[..end as usize];
        let mut landed: u64 = parent;
        let mut bits: u64 = end.wrapping_sub(1) & 3;
        let mut depth: u64 = 1;
        while landed > 0 {
            let p: u64 = landed.wrapping_sub(1) >> 2;
            if p >= end || !rt::BinaryHeap::lt(&s[p as usize], &x) {
                break;
            }
            bits = (bits << 2) | (landed.wrapping_sub(1) & 3);
            depth = depth.wrapping_add(1);
            landed = p;
        }
        let mut cur: u64 = landed;
        let mut carry: T = x;
        while depth > 0 {
            if cur >= end {
                break;
            }
            carry = rt::BinaryHeap::replace_slot(&mut s[cur as usize], carry);
            cur = (cur << 2).wrapping_add(1).wrapping_add((bits & 3));
            bits = bits >> 2;
            depth = depth.wrapping_sub(1);
        }
        self.data.push(carry);
    }
}

// std/heap/binary_heap.blood
impl<T> BinaryHeap<T> {
    /// An empty heap with zero capacity; allocates nothing until the first push.
    #[inline(always)]
    pub fn new() -> BinaryHeap<T> {
        BinaryHeap::<T> {
            data: Vec::new(),
            cap: 0,
        }
    }
}

// std/heap/binary_heap.blood
impl<T: Ord> BinaryHeap<T> {
    /// Descends from `start` within `s` unconditionally along the greatest child until reaching a leaf.
    /// Caller ensures `start < s.len`.
    #[inline(always)]
    pub(crate) fn descend_leaf4(s: &[T], start: u64) -> u64 {
        let n: u64 = s.len() as u64;
        let mut i: u64 = start;
        if n >= 5 {
            let full: u64 = n.wrapping_sub(1) >> 2;
            while i < full {
                let c0: u64 = (i << 2).wrapping_add(1);
                if c0.wrapping_add(3) >= n {
                    break;
                }
                i = rt::BinaryHeap::max4_idx(s, c0);
            }
        }
        if n >= 2 && i < (n.wrapping_sub(2) >> 2).wrapping_add(1) {
            let c0: u64 = (i << 2).wrapping_add(1);
            if c0 < n {
                let mut best: u64 = c0;
                if c0.wrapping_add(1) < n
                    && rt::BinaryHeap::lt(&s[best as usize], &s[c0.wrapping_add(1) as usize])
                {
                    best = c0.wrapping_add(1);
                }
                if c0.wrapping_add(2) < n
                    && best < n
                    && rt::BinaryHeap::lt(&s[best as usize], &s[c0.wrapping_add(2) as usize])
                {
                    best = c0.wrapping_add(2);
                }
                i = best;
            }
        }
        i
    }
}

// std/heap/binary_heap.blood
impl<T> BinaryHeap<T> {
    /// Moves `value` into `place` and returns the prior contents without copying or dropping either.
    #[inline(always)]
    pub(crate) fn replace_slot(place: &mut T, value: T) -> T {
        let old = std::mem::replace(place, value);
        old
    }
}

// std/heap/binary_heap.blood
impl<T: Ord> BinaryHeap<T> {
    /// Returns the index in `c0..c0 + 4` of the greatest of four contiguous siblings (preferring the
    /// leftmost on ties) using index-only tournament selects so scalar comparators lower branchlessly.
    /// Caller ensures `c0 + 3 < s.len`.
    #[inline(always)]
    pub(crate) fn max4_idx(s: &[T], c0: u64) -> u64 {
        let a: u64 = c0.wrapping_add(
            if rt::BinaryHeap::lt(&s[c0 as usize], &s[c0.wrapping_add(1) as usize]) {
                1
            } else {
                0
            },
        );
        let b: u64 = c0.wrapping_add(2).wrapping_add(
            if rt::BinaryHeap::lt(
                &s[c0.wrapping_add(2) as usize],
                &s[c0.wrapping_add(3) as usize],
            ) {
                1
            } else {
                0
            },
        );
        if rt::BinaryHeap::lt(&s[a as usize], &s[b as usize]) {
            b
        } else {
            a
        }
    }
}
