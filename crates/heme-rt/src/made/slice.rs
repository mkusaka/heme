//! Translated from `std.slice`.
pub use crate::made::types::*;
use crate::*;
use std::sync::{Arc, Mutex};

// std/slice.blood
/// Whether every item passes `pred`. Stops at the first that does not.
pub fn all<T>(s: &[T], mut pred: impl FnMut(&T) -> bool) -> bool {
    'find_1: {
        for i in 0..s.len() as u64 {
            if !pred(&s[i as usize]) {
                break 'find_1 false;
            }
        }
        true
    }
}

// std/slice.blood
/// Whether any item passes `pred`. Stops at the first that does.
pub fn any<T>(s: &[T], mut pred: impl FnMut(&T) -> bool) -> bool {
    'find_1: {
        for i in 0..s.len() as u64 {
            if pred(&s[i as usize]) {
                break 'find_1 true;
            }
        }
        false
    }
}

// std/slice.blood
/// The index of the item `cmp` calls equal in `xs`, which is sorted by `cmp`, or `NotFound`:
/// `[0, 10, 20].binary_search_by(|x: u64| -> std.Ordering { x.cmp(20) })` is 2. A sorted `Vec<T>`
/// searches through `v.view_of().binary_search_by(..)`, and `Vec.binary_search` is the same
/// bisection over `std.Ord.cmp`. With repeated items the index returned is any one of them.
pub fn binary_search_by<E, T>(
    xs: &[T],
    mut cmp: impl FnMut(&T) -> Result<Ordering, E>,
) -> Result<u64, rt::OneOf2<E, NotFound>> {
    let mut base: u64 = 0;
    let mut size: u64 = xs.len() as u64;
    while size > 0 {
        let half: u64 = size >> 1u64;
        let mid: u64 = base.wrapping_add(half);
        let go: u64 = if matches!(
            cmp(&xs[mid as usize]).map_err(rt::OneOf2::A)?,
            Ordering::Less
        ) {
            1
        } else {
            0
        };
        let mask: u64 = 0u64.wrapping_sub(go);
        base = base.wrapping_add((half.wrapping_add(1) & mask));
        size = half.wrapping_sub((go & ((size ^ 1) & 1)));
    }
    if base < xs.len() as u64
        && matches!(
            cmp(&xs[base as usize]).map_err(rt::OneOf2::A)?,
            Ordering::Equal
        )
    {
        Ok(base)
    } else {
        Err(rt::OneOf2::B(NotFound {}))
    }
}

// std/slice.blood
/// Runs `f(chunk_idx, mut chunk)` on consecutive disjoint mutable sub-slices of `items`, each
/// of length `chunk_len` (the last chunk shorter when `items.len` is not a multiple).
/// Traps `requires_violation` when `chunk_len == 0`; does nothing when `items.len == 0`.
pub fn chunks_mut_each<T>(items: &mut [T], chunk_len: u64, mut f: impl FnMut(u64, &mut [T])) {
    rt::check_chunk_len(chunk_len > 0);
    let n: u64 = items.len() as u64;
    if n == 0 {
        return;
    }
    let mut lo: u64 = 0;
    let mut idx: u64 = 0;
    while lo < n {
        let rem: u64 = n - lo;
        let step: u64 = if rem < chunk_len { rem } else { chunk_len };
        let hi: u64 = lo + step;
        f(idx, &mut items[lo as usize..hi as usize]);
        lo = hi;
        idx = idx + 1;
    }
}

// std/slice.blood
/// Copies `n = min(dst.len, src.len)` items from `src[0..n]` into `dst[0..n]` and returns `n`,
/// leaving `dst[n..]` as it was. Takes `mut dst` first so UFCS `dst.copy_from(src)` reads
/// naturally alongside `Bytes.copy_from_slice`. The two slices must not overlap, which borrowing
/// already states; a range that does is [[std.slice.copy_within]], [[std.Vec.copy_within]],
/// `std.bytes.Bytes.copy_within` or `std.buf.copy_within`.
/// Four items per step and one item for the tail, so LLVM sees a bulk copy loop and lowers it to a
/// word move for `Copy` elements; there is no allocation and nothing to fail.
pub fn copy_from<T: Copy>(dst: &mut [T], src: &[T]) -> u64 {
    let n: u64 = if dst.len() < src.len() {
        dst.len() as u64
    } else {
        src.len() as u64
    };
    let mut i: u64 = 0;
    if n >= 4 {
        let end4: u64 = n.wrapping_sub(4);
        while i <= end4 {
            dst[i as usize] = src[i as usize];
            dst[i.wrapping_add(1) as usize] = src[i.wrapping_add(1) as usize];
            dst[i.wrapping_add(2) as usize] = src[i.wrapping_add(2) as usize];
            dst[i.wrapping_add(3) as usize] = src[i.wrapping_add(3) as usize];
            i = i.wrapping_add(4);
        }
    }
    while i < n {
        dst[i as usize] = src[i as usize];
        i = i.wrapping_add(1);
    }
    n
}

// std/slice.blood
/// Sets every element of `xs` to a clone of `x` without allocating a new backing buffer, matching
/// [[std.buf.fill]]. Works on `mut [T]` slices and fixed `[T; N]` arrays (auto-borrowed).
pub fn fill<T: Clone>(xs: &mut [T], x: &T) {
    for i in 0u64..xs.len() as u64 {
        xs[i as usize] = x.clone();
    }
}

// std/slice.blood
/// The index of the first item that passes `pred`, if any. Stops at the first match.
pub fn find_index<T>(s: &[T], mut pred: impl FnMut(&T) -> bool) -> Option<u64> {
    'find_1: {
        for i in 0..s.len() as u64 {
            if pred(&s[i as usize]) {
                break 'find_1 Some(i);
            }
        }
        None
    }
}

// std/slice.blood
/// Runs `f` on every item of `s` in order, borrowing each item without copying.
#[inline]
pub fn for_each<T>(s: &[T], mut f: impl FnMut(&T)) {
    for i in 0..s.len() as u64 {
        f(&s[i as usize]);
    }
}

// std/slice.blood
/// Whether the slice holds no elements, at the same one header read.
pub fn is_empty<T>(xs: &[T]) -> bool {
    xs.is_empty()
}

// std/slice.blood
/// How many leading items `pred` accepts in `xs`, where `pred` is true for a prefix and false for
/// the rest (the shape a sorted list has): `[1, 2, 3, 4].partition_point(|x: u64| -> bool { x < 3 })`
/// is 2, and it is where an insertion belongs to keep the list sorted. Zero and the length are
/// both answers, so an empty list, an all-passing list and an all-failing one need no special case.
pub fn partition_point<E, T>(
    xs: &[T],
    mut pred: impl FnMut(&T) -> Result<bool, E>,
) -> Result<u64, E> {
    let mut base: u64 = 0;
    let mut size: u64 = xs.len() as u64;
    while size > 0 {
        let half: u64 = size >> 1;
        let mid: u64 = base.wrapping_add(half);
        let go: u64 = if pred(&xs[mid as usize])? { 1 } else { 0 };
        let mask: u64 = 0u64.wrapping_sub(go);
        base = base.wrapping_add((half.wrapping_add(1) & mask));
        size = half.wrapping_sub((go & ((size ^ 1) & 1)));
    }
    Ok(base)
}

// std/slice.blood
/// Lexicographic order: the first item that differs decides, and a prefix comes first. For
/// `[u8]` this is byte order, the order `std.text.cmp` gives `str`.
#[cfg(test)]
pub fn cmp<T: Ord>(a: &[T], b: &[T]) -> Ordering {
    let n: u64 = if a.len() < b.len() {
        a.len() as u64
    } else {
        b.len() as u64
    };
    if n == 0 {
        return (a.len() as u64).cmp(&(b.len() as u64));
    }
    let o0: Ordering = a[0].cmp(&b[0]);
    if !matches!(o0, Ordering::Equal) {
        return o0;
    }
    let mut pos: u64 = 1;
    if rt::sl_is_eq_int::<T>() {
        if std::mem::size_of::<T>() as u64 == 1 {
            let blocks64: u64 = n.wrapping_sub(1) >> 6;
            for blk in 0..blocks64 {
                let base: u64 = 1u64.wrapping_add((blk << 6));
                let sa = &a[base as usize..base.wrapping_add(64) as usize];
                let sb = &b[base as usize..base.wrapping_add(64) as usize];
                let mut diff: u8 = 0;
                for k in 0u64..64 {
                    diff = diff
                        | (if matches!(sa[k as usize].cmp(&sb[k as usize]), Ordering::Equal) {
                            0
                        } else {
                            1
                        });
                }
                if diff != 0 {
                    for k in 0u64..64 {
                        let o: Ordering = sa[k as usize].cmp(&sb[k as usize]);
                        if !matches!(o, Ordering::Equal) {
                            return o;
                        }
                    }
                }
            }
            pos = 1u64.wrapping_add((blocks64 << 6));
        }
        let blocks16: u64 = n.wrapping_sub(pos) >> 4;
        for blk in 0..blocks16 {
            let base: u64 = pos.wrapping_add((blk << 4));
            let sa = &a[base as usize..base.wrapping_add(16) as usize];
            let sb = &b[base as usize..base.wrapping_add(16) as usize];
            let mut diff: u64 = 0;
            for k in 0u64..16 {
                diff = diff
                    | (if matches!(sa[k as usize].cmp(&sb[k as usize]), Ordering::Equal) {
                        0
                    } else {
                        1
                    });
            }
            if diff != 0 {
                for k in 0u64..16 {
                    let o: Ordering = sa[k as usize].cmp(&sb[k as usize]);
                    if !matches!(o, Ordering::Equal) {
                        return o;
                    }
                }
            }
        }
        pos = pos.wrapping_add((blocks16 << 4));
    } else if (std::mem::size_of::<T>() as u64) <= 8 {
        let blocks: u64 = n.wrapping_sub(1) >> 4;
        for blk in 0..blocks {
            let base: u64 = 1u64.wrapping_add((blk << 4));
            let sa = &a[base as usize..base.wrapping_add(16) as usize];
            let sb = &b[base as usize..base.wrapping_add(16) as usize];
            let mut first: Ordering = Ordering::Equal;
            for k in 0u64..16 {
                let o: Ordering = sa[k as usize].cmp(&sb[k as usize]);
                if matches!(first, Ordering::Equal) {
                    first = o;
                }
            }
            if !matches!(first, Ordering::Equal) {
                return first;
            }
        }
        pos = 1u64.wrapping_add((blocks << 4));
    }
    for i in pos..n {
        let o: Ordering = a[i as usize].cmp(&b[i as usize]);
        if !matches!(o, Ordering::Equal) {
            return o;
        }
    }
    (a.len() as u64).cmp(&(b.len() as u64))
}

// std/slice.blood
#[cfg(test)]
pub fn rotate<T>(xs: &mut [T], a: u64, m: u64, b: u64) {
    rt::check_rotate_bounds(a <= m && m <= b && b <= xs.len() as u64);
    if m == a || m == b {
        return;
    }
    let left: u64 = {
        let (mut i, mut j): (u64, u64) = (m.wrapping_sub(a), b.wrapping_sub(m));
        loop {
            if i == j {
                break i;
            } else if i < 16 || j < 16 {
                if i > 1 {
                    rt::reverse_items::<T>(&mut xs[m.wrapping_sub(i) as usize..m as usize]);
                }
                if j > 1 {
                    rt::reverse_items::<T>(&mut xs[m as usize..m.wrapping_add(j) as usize]);
                }
                rt::reverse_items::<T>(
                    &mut xs[m.wrapping_sub(i) as usize..m.wrapping_add(j) as usize],
                );
                return;
            } else if i > j {
                rt::swap_range::<T>(xs, m.wrapping_sub(i), m, j);
                {
                    i = i.wrapping_sub(j);
                    continue;
                };
            } else {
                rt::swap_range::<T>(xs, m.wrapping_sub(i), m.wrapping_add(j).wrapping_sub(i), i);
                {
                    j = j.wrapping_sub(i);
                    continue;
                };
            }
        }
    };
    rt::swap_range::<T>(xs, m.wrapping_sub(left), m, left);
}
