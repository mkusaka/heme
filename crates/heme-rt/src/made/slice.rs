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
    let n = dst.len().min(src.len());
    dst[..n].copy_from_slice(&src[..n]);
    n as u64
}

// std/slice.blood
/// Copies `count` items from `xs[from..from + count]` to `xs[at..at + count]` in place, including
/// overlapping ranges (`at < from` copies forward; `at > from` copies backward). Parameter order
/// `(mut xs, at, from, count)` matches [[std.buf.copy_within]] and [[std.Vec.copy_within]]. Traps
/// `requires_violation` when `at`, `from`, or either end passes `xs.len`. Allocates nothing and
/// cannot fail.
pub fn copy_within<T: Copy>(xs: &mut [T], at: u64, from: u64, count: u64) {
    assert!(
        at <= xs.len() as u64
            && count <= (xs.len() as u64).wrapping_sub(at)
            && from <= xs.len() as u64
            && count <= (xs.len() as u64).wrapping_sub(from)
    );
    if count == 0 || at == from {
        return;
    }
    if at < from {
        let mut i: u64 = 0;
        if count >= 4 {
            let end4: u64 = count.wrapping_sub(4);
            while i <= end4 {
                xs[at.wrapping_add(i) as usize] = xs[from.wrapping_add(i) as usize];
                xs[at.wrapping_add(i).wrapping_add(1) as usize] =
                    xs[from.wrapping_add(i).wrapping_add(1) as usize];
                xs[at.wrapping_add(i).wrapping_add(2) as usize] =
                    xs[from.wrapping_add(i).wrapping_add(2) as usize];
                xs[at.wrapping_add(i).wrapping_add(3) as usize] =
                    xs[from.wrapping_add(i).wrapping_add(3) as usize];
                i = i.wrapping_add(4);
            }
        }
        while i < count {
            xs[at.wrapping_add(i) as usize] = xs[from.wrapping_add(i) as usize];
            i = i.wrapping_add(1);
        }
    } else {
        let mut i: u64 = count;
        while i >= 4 {
            i = i.wrapping_sub(4);
            xs[at.wrapping_add(i).wrapping_add(3) as usize] =
                xs[from.wrapping_add(i).wrapping_add(3) as usize];
            xs[at.wrapping_add(i).wrapping_add(2) as usize] =
                xs[from.wrapping_add(i).wrapping_add(2) as usize];
            xs[at.wrapping_add(i).wrapping_add(1) as usize] =
                xs[from.wrapping_add(i).wrapping_add(1) as usize];
            xs[at.wrapping_add(i) as usize] = xs[from.wrapping_add(i) as usize];
        }
        while i > 0 {
            i = i.wrapping_sub(1);
            xs[at.wrapping_add(i) as usize] = xs[from.wrapping_add(i) as usize];
        }
    }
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
/// Sorts `xs` in place by `std.Ord.cmp`, keeping equal items in order, with zero element copies.
/// Shares the single sort core with [[std.slice.sort_by]], specialized to direct `std.Ord.cmp`
/// (zero indirect closure calls, zero heap allocations up to [[SORT_STACK_MAX]] items or on
/// already-sorted / strictly-descending slices).
pub fn sort<T: Ord>(xs: &mut [T]) {
    if xs.len() < 2 {
        return;
    }
    rt::sure(rt::sort_core::<_, T, UseOrd<T>>(
        xs,
        &UseOrd::<T> {
            marker: std::marker::PhantomData,
        },
        |_a: &T, _b: &T| -> Result<_, std::convert::Infallible> { Ok(Ordering::Equal) },
    ));
}

// std/slice.blood
/// Sorts `xs` in place by `cmp`, keeping equal items in their order. At or below
/// [[SORT_STACK_MAX]] items it allocates nothing, merging `u8` indices in two 256-byte stack
/// arrays (`O(n log n)` comparisons and `O(n)` moves). Above it, one pair of `n`-index `u32`
/// planes is allocated via [[std.slice.sort_indexed_by]] (falling back stably to
/// [[slice_insertion_sort_by]] above `std.u32.MAX`). A `cmp` that fails stops the sort with
/// `xs` untouched for `xs.len <= std.u32.MAX`.
pub fn sort_by<E, T>(
    xs: &mut [T],
    mut cmp: impl FnMut(&T, &T) -> Result<Ordering, E>,
) -> Result<(), E> {
    rt::sort_core::<_, T, UseClosure<T>>(
        xs,
        &UseClosure::<T> {
            marker: std::marker::PhantomData,
        },
        &mut cmp,
    )
}

// std/sort.blood
/// Stably sorts `xs` in place by keys returned from `key`; see [[std.sort.sort_by_key]].
pub fn sort_by_key<E, T, K: Ord>(
    xs: &mut [T],
    mut key: impl FnMut(&T) -> Result<K, E>,
) -> Result<(), E> {
    rt::sort::sort_by_key::<_, T, K>(xs, &mut key)
}

// std/slice.blood
/// Sorts IEEE-754 `f32` `xs` smallest first in place under the same total order and exact-bit
/// contract as [[std.slice.sort_f64]].
pub fn sort_f32(xs: &mut [f32]) {
    rt::radix_sort::<rt::F32Ord>(rt::f32_keys(xs));
}

// std/slice.blood
/// Stably sorts `f32` `xs` in ascending `std.Ord.cmp` order; same contract as
/// [[std.slice.sort_f64_stable]].
pub fn sort_f32_stable(xs: &mut [f32]) {
    rt::stable_radix_run::<rt::F32Ord>(rt::f32_keys(xs));
}

// std/slice.blood
/// Sorts IEEE-754 `f64` `xs` smallest first in place, matching `std.Ord.cmp` exactly: finite
/// values and infinities ascend by value (`-0.0` and `+0.0` are equal), every NaN sorts after
/// every number and compares equal to every other NaN, and each element's exact bits (including
/// NaN payloads and signed zeros) are preserved.
pub fn sort_f64(xs: &mut [f64]) {
    rt::radix_sort::<rt::F64Ord>(rt::f64_keys(xs));
}

// std/slice.blood
/// Stably sorts `f64` `xs` in ascending `std.Ord.cmp` order: `-0.0`/`+0.0` and all NaNs keep
/// input order relative to each other, and every element's exact bits are preserved.
pub fn sort_f64_stable(xs: &mut [f64]) {
    rt::stable_radix_run::<rt::F64Ord>(rt::f64_keys(xs));
}

// std/slice.blood
/// Sorts signed 64-bit `xs` smallest first (`i64.MIN ..= i64.MAX`) in place via sign-bit-flipped
/// radix projection over the shared scalar radix pipeline (zero extra passes, zero heap allocations
/// on uniform distributions up to 4096 items).
pub fn sort_i64(xs: &mut [i64]) {
    rt::radix_sort::<i64>(xs);
}

// std/slice.blood
/// Sorts `xs` smallest first in place: register-carried insertion below 64 items; O(n) fast exit
/// on already-sorted, reverse-sorted, or all-equal inputs; zero-allocation top-differing-bits MSD
/// scatter + branchless register-window finish up to 4096 items (and 1-buffer heap MSD up to 16384
/// items) when keys distribute within `<= 32` items/bucket; otherwise single-histogram skipped-lane
/// LSD radix sort (`<= u32.MAX` items) or [[std.slice.sort_unstable]].
pub fn sort_u64(xs: &mut [u64]) {
    rt::radix_sort::<u64>(xs);
}

// std/slice.blood
/// Sorts `xs` in place by `std.Ord.cmp`, allocating nothing on the heap and copying no item.
/// Equal items may change order. Sorted, reversed, all-equal or nearly sorted slices finish in one
/// direct `std.Ord.cmp` pass; native `u64`/`i64`/`f64` slices (`len <= u32.MAX`) run register
/// sorting networks plus branchless merge below `64` (`<= 64` for `f64`), try a zero-allocation stack
/// MSD pass up to `4096` items (`8`-bit `<= 256`, `10`-bit `<= 1024`, `12`-bit `<= 4096`), and
/// otherwise (for `len >= 512`) run a zero-allocation 6-bit buffered block-wise in-place MSD radix sort
/// reusing a single 32 KiB stack buffer; native `u32`/`i32`/`f32` slices (`len <= u32.MAX`) share the
/// same small/stack tiers and use a zero-allocation 6-bit buffered block-wise in-place MSD radix sort
/// above `4096`, and native out-of-order 24-byte `str` slices (`len >= 512`) run an iterative zero-allocation 257-bucket MSD
/// radix sort;
/// all other slices run [[sort_unstable_core_by]] specialized to `UseOrd`, with O(n log n) worst case.
pub fn sort_unstable<T: Ord>(xs: &mut [T]) {
    let n: u64 = xs.len() as u64;
    if n < 2 {
        return;
    }
    if n <= u32::MAX as u64 {
        let kind: u8 = rt::sl_u64_radix_kind::<T>();
        if kind != 0 && rt::perf::steps() == 0 {
            if n > rt::RADIX_INSERT_LEN && rt::finish_ordered_ord::<T>(xs) {
                return;
            }
            if n <= rt::RADIX_STACK_MAX && rt::try_radix_stack_any::<T>(xs) {
                return;
            }
            if n >= 512 {
                rt::sort_unstable_u64_kind::<T>(xs, kind);
                return;
            }
            rt::sure(rt::sort_unstable_core_by::<_, T, UseOrd<T>>(
                xs,
                &UseOrd::<T> {
                    marker: std::marker::PhantomData,
                },
                |_a: &T, _b: &T| -> Result<_, std::convert::Infallible> { Ok(Ordering::Equal) },
            ));
            return;
        }
        if rt::sl_u32_radix_kind::<T>() != 0 && rt::perf::steps() == 0 {
            if n > rt::RADIX_INSERT_LEN && rt::finish_ordered_ord::<T>(xs) {
                return;
            }
            rt::sort_unstable_radix32_any::<T>(xs);
            return;
        }
        if n > rt::SORT_UNSTABLE_INSERTION && rt::finish_ordered_ord::<T>(xs) {
            return;
        }
        // Exclude freestanding wasm32 (target_os == 3, matching std/rt/str.blood) so rt_memcmp is 64-bit.
        // Exclude freestanding wasm32 (target_os == 3, matching std/rt/str.blood) so rt_memcmp is 64-bit.
        if n >= 512
            && rt::sl_is_type::<T, Str>()
            && std::mem::size_of::<Str>() as u64 == 24
            && rt::rt::STR_DATA == 0
            && rt::rt::STR_LEN == 1
            && rt::rt::STR_CAP == 2
            && rt::perf::steps() == 0
        {
            rt::sort_unstable_str_msd::<T>(xs);
            return;
        }
    } else if rt::finish_ordered_ord::<T>(xs) {
        return;
    }
    rt::sure(rt::sort_unstable_core_by::<_, T, UseOrd<T>>(
        xs,
        &UseOrd::<T> {
            marker: std::marker::PhantomData,
        },
        |_a: &T, _b: &T| -> Result<_, std::convert::Infallible> { Ok(Ordering::Equal) },
    ));
}

// std/slice.blood
/// Sorts `xs` in place by `cmp`, allocating nothing and copying no item. Equal items may change
/// order. Same pattern-defeating quicksort as `sort_unstable`: O(n log n) worst case, recursing
/// only on the shorter partition so call depth stays `<= floor(log2(n))`. Items that
/// already run up or down are left alone (one reversal for down), and a run of one value is one
/// pass rather than `log n`, so sorted, reversed and all-equal slices sort in O(n).
pub fn sort_unstable_by<E, T>(
    xs: &mut [T],
    mut cmp: impl FnMut(&T, &T) -> Result<Ordering, E>,
) -> Result<(), E> {
    if xs.len() < 2 {
        return Ok(());
    }
    let ord: UseClosure<T> = UseClosure::<T> {
        marker: std::marker::PhantomData,
    };
    if xs.len() as u64 > rt::SORT_UNSTABLE_INSERTION {
        let run: SliceRun = rt::run_of::<_, T, UseClosure<T>>(xs, &ord, &mut cmp)?;
        if matches!(run, SliceRun::Up) {
            return Ok(());
        }
        if matches!(run, SliceRun::Down) {
            rt::reverse_items::<T>(xs);
            return Ok(());
        }
    }
    rt::sort_unstable_core_by::<_, T, UseClosure<T>>(xs, &ord, &mut cmp)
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
