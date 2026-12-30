//! Translated from `std.vec_`.
// std/bytes.blood: Vec<u8> and Bytes both use buf_into_str_lossy.
pub use crate::bytes::bytes_::into_str_lossy;
pub use crate::made::types::*;
use crate::*;
use std::sync::{Arc, Mutex};

// std/vec/find.blood
/// Whether every item passes `pred`. Stops at the first that does not.
#[inline]
pub fn all<T>(v: &Vec<T>, mut pred: impl FnMut(&T) -> bool) -> bool {
    let s = &v[..v.len()];
    'find_1: {
        for i in 0..s.len() as u64 {
            if !pred(&s[i as usize]) {
                break 'find_1 false;
            }
        }
        true
    }
}

// std/vec/find.blood
#[inline]
pub fn any<T>(v: &Vec<T>, mut pred: impl FnMut(&T) -> bool) -> bool {
    let s = &v[..v.len()];
    'find_1: {
        for i in 0..s.len() as u64 {
            if pred(&s[i as usize]) {
                break 'find_1 true;
            }
        }
        false
    }
}

// std/vec.blood
/// Reserves once and appends clones of `more`'s items in order, leaving `more` intact.
pub fn append_cloned<T: Clone>(v: &mut Vec<T>, more: &Vec<T>) {
    let src = &more[..more.len()];
    if !src.is_empty() {
        buf_reserve(v, src.len() as u64);
        for i in 0u64..src.len() as u64 {
            v.push(src[i as usize].clone());
        }
    }
}

// std/vec.blood
/// Appends a copy of every item of `more` in order with one move of `n` items, for a `std.Copy`
/// item: `append_cloned` takes any `std.Clone` item and copies it one at a time.
pub fn append_copy<T: Copy>(v: &mut Vec<T>, more: &Vec<T>) {
    let n: u64 = more.len() as u64;
    if n > 0 {
        let used: u64 = v.len() as u64;
        buf_reserve(v, n);
        rt::bytes::buf_copy(v, used, &more[..n as usize], 0, n);
    }
}

// std/bytes.blood
/// Byte `i`. Traps `bounds_check` at or past `v.len()`.
#[inline]
pub fn byte(v: &Vec<u8>, i: u64) -> u8 {
    let cur: u64 = v.len() as u64;
    if i < cur {
        v[i as usize]
    } else {
        v[cur as usize]
    }
}

// std/vec.blood
/// Removes every item and keeps the block, as `truncate(0)` does, so a list cleared and refilled
/// each round allocates once.
#[inline]
pub fn clear<T>(v: &mut Vec<T>) {
    v.truncate(0);
}

// std/bytes.blood
/// Drops the first `count` bytes and keeps the capacity: in O(1) when `count == v.len()`, else by
/// moving the remaining tail to offset `0`. Traps `bounds_check` past `v.len()`.
pub fn consume(v: &mut Vec<u8>, count: u64) {
    let cur: u64 = v.len() as u64;
    if count > cur {
        let _ = v[cur as usize];
    } else if count == cur {
        v.truncate(0);
    } else if count > 0 {
        let rem: u64 = cur - count;
        rt::bytes::buf_copy_within(v, 0, count, rem);
        v.truncate(rem as usize);
    }
}

// std/vec.blood
#[inline]
pub fn contains<T: PartialEq>(v: &Vec<T>, x: &T) -> bool {
    let s = &v[..v.len()];
    let n: u64 = s.len() as u64;
    let blocks: u64 = n / 16;
    for blk in 0u64..blocks {
        let base: u64 = blk * 16;
        let chunk = &s[base as usize..(base + 16) as usize];
        let mut hit: u8 = 0;
        for k in 0u64..16 {
            hit = hit | (if chunk[k as usize] == *x { 1 } else { 0 });
        }
        if hit != 0 {
            return true;
        }
    }
    for i in blocks * 16..n {
        if s[i as usize] == *x {
            return true;
        }
    }
    false
}

// std/bytes.blood
/// Copies `xs[from..from + count]` over `v[at..at + count]` within `0..v.len()`, trapping `bounds_check` past `v.len()`.
#[inline]
pub fn copy_from_slice(v: &mut Vec<u8>, at: u64, xs: &[u8], from: u64, count: u64) {
    let cur: u64 = v.len() as u64;
    if at <= cur && count <= cur - at {
        if count > 0 {
            rt::bytes::buf_copy(v, at, xs, from, count);
        }
    } else {
        let _ = v[cur as usize];
    }
}

// std/bytes.blood
/// Copies `s[from..from + count]` over `v[at..at + count]` within `0..v.len()`, trapping `bounds_check` past `v.len()`.
#[inline]
pub fn copy_from_str(v: &mut Vec<u8>, at: u64, s: &str, from: u64, count: u64) {
    let cur: u64 = v.len() as u64;
    if at <= cur && count <= cur - at {
        if count > 0 {
            rt::bytes::buf_copy(v, at, s.as_bytes(), from, count);
        }
    } else {
        let _ = v[cur as usize];
    }
}

// std/vec.blood
/// Copies `count` items from `v[from..from + count]` to `v[at..at + count]` within `0..v.len()`
/// in one overlap-safe move, for a `std.Copy` item. Parameter order `(mut v, at, from, count)`
/// matches [[std.buf.copy_within]] and [[std.slice.copy_within]]. Unlike [[std.buf.copy_within]],
/// it never grows `v` into spare capacity; traps `requires_violation` when `at`, `from`, or
/// either end passes `v.len()`.
#[inline]
pub fn copy_within<T: Copy>(v: &mut Vec<T>, at: u64, from: u64, count: u64) {
    assert!(
        at <= v.len() as u64
            && count <= v.len() as u64 - at
            && from <= v.len() as u64
            && count <= v.len() as u64 - from
    );
    if count > 0 && at != from {
        rt::bytes::buf_copy_within(v, at, from, count);
    }
}

// std/vec/find.blood
/// How many items pass `pred`.
#[inline]
pub fn count<T>(v: &Vec<T>, mut pred: impl FnMut(&T) -> bool) -> u64 {
    let s = &v[..v.len()];
    let mut n: u64 = 0;
    for i in 0..s.len() as u64 {
        n = n.wrapping_add(if pred(&s[i as usize]) { 1 } else { 0 });
    }
    n
}

// std/vec.blood
pub fn dedup<T: PartialEq>(v: &mut Vec<T>) {
    let n: u64 = v.len() as u64;
    if n <= 1 {
        return;
    }
    let mut first: u64 = 1;
    {
        let r = &v[..n as usize];
        while first < n && !(r[first as usize] == r[first.wrapping_sub(1) as usize]) {
            first = first.wrapping_add(1);
        }
    }
    if first == n {
        return;
    }
    let s = &mut v[..n as usize];
    let kept: u64 = rt::dedup_compact::<T>(s, first, n);
    v.truncate(kept as usize);
}

// std/vec.blood
/// Drops each item `same` says matches the last item kept, in place. If `same` fails,
/// earlier duplicates are still dropped. The failing item and the untouched tail
/// follow the kept items in their original order.
#[inline]
pub fn dedup_by<E, T>(
    v: &mut Vec<T>,
    mut same: impl FnMut(&T, &T) -> Result<bool, E>,
) -> Result<(), E> {
    let n = v.len() as u64;
    if n < 2 {
        return Ok(());
    }
    let mut kept: u64 = 1;
    for i in 1..n {
        let end_2__: rt::Flow<_, _, std::convert::Infallible, std::convert::Infallible> = 'defer_2: {
            rt::Flow::Value({
                if !(match same(&v[kept.wrapping_sub(1) as usize], &v[i as usize]) {
                    Ok(v) => v,
                    Err(e) => break 'defer_2 rt::Flow::Return(Err(e)),
                }) {
                    if kept < i {
                        v.swap(kept as usize, i as usize);
                    }
                    kept = kept.wrapping_add(1);
                }
            })
        };

        match end_2__ {
            rt::Flow::Value(()) => {}
            rt::Flow::Return(left_2__) => {
                if left_2__.is_err() {
                    rt::vec_::drop_range(v, kept, i);
                }
                return left_2__;
            }
        }
    }
    if kept < n {
        v.truncate(kept as usize);
    };
    Ok(())
}

// std/vec.blood
/// Consumes `v`, passing each item by `move` to `f` in order so linear items are disposed.
#[inline]
pub fn drain_with<T>(v: Vec<T>, mut f: impl FnMut(T)) {
    for item in v {
        f(item);
    }
}

// std/vec.blood
/// Removes the first `n` items (every item when `n` is past the end), unsharing once via
/// `buf.slice_mut` and shifting the rest down in place: a queue's `q.drop_front(1)`.
pub fn drop_front<T>(v: &mut Vec<T>, n: u64) {
    {
        let to = n.min(v.len() as u64);
        rt::vec_::drop_range(v, 0, to)
    }
}

// std/vec.blood
/// Swaps keep every slot initialized. Only the removed items reach the truncated tail.
pub(crate) fn drop_range<T>(v: &mut Vec<T>, from: u64, to: u64) {
    assert!(from <= to && to <= v.len() as u64);
    if from == to {
        return;
    }
    let count = to - from;
    let len = v.len() as u64;
    if to < len {
        let s = &mut v[..len as usize];
        for i in to..len {
            s.swap((i - count) as usize, i as usize);
        }
    }
    v.truncate((len - count) as usize);
}

// std/vec.blood
/// Builds a new `Vec` with copies of the items `keep` accepts, in order, in one buffer the
/// length of `v`: a filter keeps at most that many, and the run of `push`es never regrows it.
/// Use `retain` to filter any `Vec<T>` in place with zero copies.
#[inline]
pub fn filter<T: Clone>(v: &Vec<T>, mut keep: impl FnMut(&T) -> bool) -> Vec<T> {
    let mut out: Vec<T> = Vec::with_capacity(v.len());
    for x in v.iter() {
        if keep(x) {
            out.push(x.clone());
        }
    }
    out
}

// std/vec/find.blood
/// The first item that passes `pred`, if any.
#[inline]
pub fn find<T: Clone>(v: &Vec<T>, mut pred: impl FnMut(&T) -> bool) -> Option<T> {
    let s = &v[..v.len()];
    'find_1: {
        for i in 0..s.len() as u64 {
            if pred(&s[i as usize]) {
                break 'find_1 Some(s[i as usize].clone());
            }
        }
        None
    }
}

// std/vec.blood
/// The index of the first item that passes `pred`, if any. Stops at the first match.
#[inline]
pub fn find_index<T>(v: &Vec<T>, mut pred: impl FnMut(&T) -> bool) -> Option<u64> {
    let s = &v[..v.len()];
    'find_1: {
        for i in 0u64..s.len() as u64 {
            if pred(&s[i as usize]) {
                break 'find_1 Some(i);
            }
        }
        None
    }
}

// std/vec.blood
/// Folds `v` from left to right starting from `init`, passing each item to `f` without copying.
#[inline]
pub fn fold<T, U>(v: &Vec<T>, init: U, mut f: impl FnMut(&U, &T) -> U) -> U {
    let mut acc: U = init;
    for x in v.iter() {
        acc = f(&acc, x);
    }
    acc
}

// std/vec.blood
/// Runs `f` on every item of `v` in order, borrowing each item without copying.
#[inline]
pub fn for_each<T>(v: &Vec<T>, mut f: impl FnMut(&T)) {
    for x in v.iter() {
        f(x);
    }
}

// std/vec.blood
/// Calls `f` once per index in `0..n`, in order, stopping on the first failure.
/// Unlike `Vec.filled`, each slot can own a freshly constructed value.
#[inline]
pub fn from_fn<E, T>(n: u64, mut f: impl FnMut(u64) -> Result<T, E>) -> Result<Vec<T>, E> {
    let mut out: Vec<T> = Vec::with_capacity(n as usize);
    for i in 0..n {
        out.push(f(i)?);
    }
    Ok(out)
}

// std/vec.blood
/// An owned copy of item `i`, or `NotFound` past the end. Indexing borrows instead.
pub fn get<T: Clone>(v: &Vec<T>, i: u64) -> Result<T, NotFound> {
    if i < v.len() as u64 {
        Ok(v[i as usize].clone())
    } else {
        Err(NotFound {})
    }
}

// std/vec.blood
/// An owned clone of item `i`, or `None` past the end. The clone is explicit and names its cost;
/// [[std.Vec.get_view]] borrows the element instead.
pub fn get_cloned<T: Clone>(v: &Vec<T>, i: u64) -> Option<T> {
    if i < v.len() as u64 {
        Some(v[i as usize].clone())
    } else {
        None
    }
}

// std/vec.blood
/// Borrows item `i` in place as `view T` without copying, or `None` past the end. This is the
/// non-failing read the Collection Access Law names.
pub fn get_view<T>(v: &Vec<T>, i: u64) -> Option<&T> {
    if i < v.len() as u64 {
        Some(&v[i as usize])
    } else {
        None
    }
}

// std/bytes.blood
/// Grows `v`'s backing capacity to hold at least `want` total bytes using
/// [[std.bytes.Bytes.grow]]'s 64-byte empty floor and doubling policy, keeping `v.len()` intact.
/// Use [[std.Vec.reserve_u8]] to request additional spare bytes past `v.len()`.
pub fn grow_u8(v: &mut Vec<u8>, want: u64) {
    let used: u64 = v.len() as u64;
    let next_cap: u64 = rt::next_grow_cap(v.capacity() as u64, want);
    rt::vec_grow_u8_raw(v, used, next_cap);
    v.truncate(used as usize);
}

// std/vec.blood
/// The index of the first item equal to `x`, or `NotFound`.
#[inline]
pub fn index_of<T: PartialEq>(v: &Vec<T>, x: &T) -> Result<u64, NotFound> {
    let s = &v[..v.len()];
    let n: u64 = s.len() as u64;
    let blocks: u64 = n / 16;
    let found_base: u64 = {
        let mut blk: u64 = 0;
        loop {
            if blk >= blocks {
                break n;
            }
            let base: u64 = blk * 16;
            let chunk = &s[base as usize..(base + 16) as usize];
            let mut hit: u8 = 0;
            for k in 0u64..16 {
                hit = hit | (if chunk[k as usize] == *x { 1 } else { 0 });
            }
            if hit != 0 {
                break base;
            }
            {
                blk = blk + 1;
                continue;
            };
        }
    };
    let start: u64 = if found_base < n {
        found_base
    } else {
        blocks * 16
    };
    let end: u64 = if found_base < n { found_base + 16 } else { n };
    for i in start..end {
        if s[i as usize] == *x {
            return Ok(i);
        }
    }
    Err(NotFound {})
}

// std/vec.blood
/// Inserts `x` before item `i` (at the end when `i` is the length), unsharing once via
/// `buf.slice_mut` and shifting the tail up in place, or `NotFound` past the end.
pub fn insert<T>(v: &mut Vec<T>, i: u64, x: T) -> Result<(), NotFound> {
    let n: u64 = v.len() as u64;
    if i > n {
        Err(NotFound {})
    } else {
        v.push(x);
        if i < n {
            let s = &mut v[i as usize..(n + 1) as usize];
            {
                let mut k: u64 = n - i;
                loop {
                    if k > 0 {
                        s.swap((k - 1) as usize, k as usize);
                        {
                            k = k - 1;
                            continue;
                        };
                    } else {
                        break;
                    }
                }
            }
        };
        Ok(())
    }
}

// std/vec.blood
/// Inserts `x` before item `i` (at the end when `i` is the length) with one move of the tail and
/// a store into the hole, for a `std.Copy` item: `insert` takes any item and shifts the tail with
/// swaps, and only a bitwise item may be written into the hole it opened.
pub fn insert_copy<T: Copy>(v: &mut Vec<T>, i: u64, x: T) -> Result<(), NotFound> {
    let n: u64 = v.len() as u64;
    if i > n {
        Err(NotFound {})
    } else if i == n {
        v.push(x);
        Ok(())
    } else {
        buf_reserve(v, 1);
        rt::bytes::buf_copy_within(v, i + 1, i, n - i);
        v[i as usize] = x;
        Ok(())
    }
}

// std/vec.blood
/// Inserts `cand` into `v`, keeping at most `limit` best items ordered by `beats` (`a` ahead
/// of `b`), with zero element copies once `v` has capacity `limit`. Equal items keep their arrival
/// order. A `v` already over `limit` is cut to it first.
pub fn insert_top_k<T>(v: &mut Vec<T>, cand: T, limit: u64, mut beats: impl FnMut(&T, &T) -> bool) {
    if v.len() as u64 > limit {
        v.truncate(limit as usize);
    }
    if limit == 0 {
        return;
    }
    let n: u64 = v.len() as u64;
    if n < limit || beats(&cand, &v[(n - 1) as usize]) {
        let start: u64 = if n < limit {
            v.push(cand);
            n
        } else {
            v[(limit - 1) as usize] = cand;
            limit - 1
        };
        {
            let mut pos: u64 = start;
            loop {
                if pos > 0 && beats(&v[pos as usize], &v[(pos - 1) as usize]) {
                    v.swap(pos as usize, (pos - 1) as usize);
                    {
                        pos = pos - 1;
                        continue;
                    };
                } else {
                    break;
                }
            }
        }
    }
}

// std/vec/ops.blood
pub fn is_empty<T>(v: &Vec<T>) -> bool {
    v.is_empty()
}

// std/vec.blood
/// Whether a possibly-linear vector (`<T: ?Discard>`) currently holds zero items.
#[inline]
pub fn is_empty_linear<T>(v: &Vec<T>) -> bool {
    v.is_empty()
}

// std/vec.blood
#[inline]
pub fn len<T>(v: &Vec<T>) -> u64 {
    v.len() as u64
}

// std/vec.blood
/// Number of items in a possibly-linear vector (`<T: ?Discard>`).
#[inline]
pub fn len_linear<T>(v: &Vec<T>) -> u64 {
    v.len() as u64
}

// std/vec.blood
/// Builds a new `Vec` by applying `f` to every item of `v` in order.
#[inline]
pub fn map<T, U>(v: &Vec<T>, mut f: impl FnMut(&T) -> U) -> Vec<U> {
    let mut out: Vec<U> = Vec::with_capacity(v.len());
    for x in v.iter() {
        out.push(f(x));
    }
    out
}

// std/vec.blood
pub fn new<T>() -> Vec<T> {
    Vec::new()
}

// std/vec.blood
/// An empty vector whose items may own linear resources (`<T: ?Discard>`).
#[inline]
pub fn new_linear<T>() -> Vec<T> {
    Vec::new()
}

// std/vec.blood
/// Removes and returns the last item, or `NotFound` when `v` is empty.
#[inline]
pub fn pop<T>(v: &mut Vec<T>) -> Result<T, NotFound> {
    if !v.is_empty() {
        Ok(v.pop().expect("pop of an empty buffer"))
    } else {
        Err(NotFound {})
    }
}

// std/vec.blood
/// Removes and returns the last possibly-linear item of `v`, or `NotFound` when empty.
#[inline]
pub fn pop_linear<T>(v: &mut Vec<T>) -> Result<T, NotFound> {
    v.pop().ok_or(NotFound {})
}

// std/vec.blood
#[inline]
pub fn push<T>(v: &mut Vec<T>, x: T) {
    v.push(x);
}

// std/bytes.blood
/// Appends one byte `x` to `v`.
#[inline]
pub fn push_byte(v: &mut Vec<u8>, x: u8) {
    v.push(x);
}

// std/vec.blood
/// Appends every byte of `bytes`. Copies up to 16 bytes inline and longer slices in bulk.
/// Repeated appends cost amortised O(1) per byte.
#[inline(always)]
pub fn push_bytes(v: &mut Vec<u8>, bytes: &[u8]) {
    let n: u64 = bytes.len() as u64;
    if n <= 16 {
        if n > 0 {
            let used: u64 = v.len() as u64;
            let want: u64 = used + n;
            rt::grow_u8(v, used, want);
            let dst = &mut v[used as usize..want as usize];
            rt::short_copy(dst, bytes, n);
            v.truncate(want as usize);
        }
    } else {
        let used: u64 = v.len() as u64;
        let want: u64 = used + n;
        rt::grow_u8(v, used, want);
        rt::bytes::buf_copy(v, used, bytes, 0, n);
        v.truncate(want as usize);
    }
}

// std/bytes.blood
/// Appends `x` as hex digits in `case`, most significant first, zero-filled to at least
/// `width` (`width = 0` is the shortest spelling, `0` for zero; high digits never truncate),
/// straight into `v`'s spare tail with no temporary allocation.
pub fn push_hex(v: &mut Vec<u8>, x: u64, width: u64, case: Case) {
    let need: u64 = if x == 0 {
        1
    } else {
        (67 - x.leading_zeros() as u64) / 4
    };
    let n: u64 = if width > need { width } else { need };
    let (used, want): (u64, u64) = rt::grow_spare(v, n);
    {
        let dst = &mut v[used as usize..want as usize];
        for i in 0..n {
            let shift: u64 = (n - 1 - i) * 4;
            dst[i as usize] = if shift >= 64 {
                48
            } else {
                rt::enc::hex_digit_in(x >> shift, case)
            };
        }
    }
    v.truncate(want as usize);
}

// std/bytes.blood
/// Appends a signed decimal integer straight into `v`'s spare tail, including the most negative `i64`.
/// Stays free of raw header loads so it remains `const`/VM-evaluable.
#[inline]
pub fn push_i64(v: &mut Vec<u8>, x: i64) {
    if x >= 0 {
        rt::vec_::push_u64(v, x as u64);
        return;
    }
    let digits: u64 = rt::text::i64_len(x);
    let (used, want): (u64, u64) = rt::grow_spare(v, digits);
    {
        let dst = &mut v[used as usize..want as usize];
        let _ = rt::text::write_i64(dst, 0, x);
    }
    v.truncate(want as usize);
}

// std/vec.blood
/// Appends a possibly-linear item `x` to `v` (`<T: ?Discard>`).
#[inline]
pub fn push_linear<T>(v: &mut Vec<T>, x: T) {
    v.push(x);
}

// std/bytes.blood
/// Appends the UTF-8 encoding of scalar `input` (`1` to `4` bytes) and returns how many bytes that
/// took. Invalid scalars append U+FFFD, matching `std.text.from_scalar`.
pub fn push_scalar(v: &mut Vec<u8>, input: u32) -> u64 {
    if input < 0x80 {
        v.push(input as u8);
        return 1;
    }
    if input < 0x800 {
        let (at, want): (u64, u64) = rt::grow_spare(v, 2);
        v[at as usize] = 0xC0 | (input >> 6u32) as u8;
        v[at.wrapping_add(1) as usize] = 0x80 | (input & 0x3F) as u8;
        v.truncate(want as usize);
        2
    } else if input > 0x10FFFF || (input >= 0xD800 && input <= 0xDFFF) {
        let (at, want): (u64, u64) = rt::grow_spare(v, 3);
        v[at as usize] = 0xEF;
        v[at.wrapping_add(1) as usize] = 0xBF;
        v[at.wrapping_add(2) as usize] = 0xBD;
        v.truncate(want as usize);
        3
    } else if input < 0x10000 {
        let (at, want): (u64, u64) = rt::grow_spare(v, 3);
        v[at as usize] = 0xE0 | (input >> 12u32) as u8;
        v[at.wrapping_add(1) as usize] = 0x80 | ((input >> 6u32) & 0x3F) as u8;
        v[at.wrapping_add(2) as usize] = 0x80 | (input & 0x3F) as u8;
        v.truncate(want as usize);
        3
    } else {
        let (at, want): (u64, u64) = rt::grow_spare(v, 4);
        v[at as usize] = 0xF0 | (input >> 18u32) as u8;
        v[at.wrapping_add(1) as usize] = 0x80 | ((input >> 12u32) & 0x3F) as u8;
        v[at.wrapping_add(2) as usize] = 0x80 | ((input >> 6u32) & 0x3F) as u8;
        v[at.wrapping_add(3) as usize] = 0x80 | (input & 0x3F) as u8;
        v.truncate(want as usize);
        4
    }
}

// std/bytes.blood
/// Appends every byte of `s` with one copy, growing once for the whole string.
#[inline]
pub fn push_str(v: &mut Vec<u8>, s: &str) {
    rt::push_bytes(v, s.as_bytes());
}

// std/bytes.blood
/// Appends `s[from..from + count]` directly into `v` without allocating an intermediate slice.
#[inline]
pub fn push_str_range(v: &mut Vec<u8>, s: &str, from: u64, count: u64) {
    if count > 0 {
        let (used, want): (u64, u64) = rt::grow_spare(v, count);
        rt::bytes::buf_copy(v, used, s.as_bytes(), from, count);
        v.truncate(want as usize);
    }
}

// std/bytes.blood
/// Appends `x`'s two big-endian bytes in one unaligned store.
#[inline]
pub fn push_u16_be(v: &mut Vec<u8>, x: u16) {
    rt::push_bytes(v, &x.swap_bytes().to_le_bytes());
}

// std/bytes.blood
/// Appends `x`'s two little-endian bytes: one grow, one unaligned word store.
#[inline]
pub fn push_u16_le(v: &mut Vec<u8>, x: u16) {
    let (used, want): (u64, u64) = rt::grow_spare(v, 2);
    store_u16_le(v, used, x);
    v.truncate(want as usize);
}

// std/bytes.blood
/// Appends the low 24 bits of `x` as three big-endian bytes, ignoring the high byte.
#[inline]
pub fn push_u24_be(v: &mut Vec<u8>, x: u32) {
    let (used, want): (u64, u64) = rt::grow_spare(v, 3);
    rt::store_u24_be(v, used, x);
    v.truncate(want as usize);
}

// std/bytes.blood
/// Appends the low 24 bits of `x` as three little-endian bytes, ignoring the high byte.
#[inline]
pub fn push_u24_le(v: &mut Vec<u8>, x: u32) {
    let (used, want): (u64, u64) = rt::grow_spare(v, 3);
    rt::store_u24_le(v, used, x);
    v.truncate(want as usize);
}

// std/bytes.blood
/// Appends `x`'s four big-endian bytes in one unaligned store.
#[inline]
pub fn push_u32_be(v: &mut Vec<u8>, x: u32) {
    rt::push_bytes(v, &x.swap_bytes().to_le_bytes());
}

// std/bytes.blood
/// Appends `x`'s four little-endian bytes: one grow, one unaligned word store.
#[inline]
pub fn push_u32_le(v: &mut Vec<u8>, x: u32) {
    let (used, want): (u64, u64) = rt::grow_spare(v, 4);
    store_u32_le(v, used, x);
    v.truncate(want as usize);
}

// std/bytes.blood
/// Appends an unsigned decimal integer straight into `v`'s spare tail with zero `Arena` or
/// temporary heap allocation. Stays free of raw header loads so it remains `const`/VM-evaluable.
#[inline]
pub fn push_u64(v: &mut Vec<u8>, x: u64) {
    if x < 10 {
        v.push(48u8.wrapping_add(x as u8));
        return;
    }
    let digits: u64 = rt::text::decimal_len(x);
    let (used, want): (u64, u64) = rt::grow_spare(v, digits);
    {
        let dst = &mut v[used as usize..want as usize];
        let _ = rt::text::write_decimal(dst, 0, x);
    }
    v.truncate(want as usize);
}

// std/bytes.blood
/// Appends `x`'s eight big-endian bytes in one unaligned store.
#[inline]
pub fn push_u64_be(v: &mut Vec<u8>, x: u64) {
    rt::push_bytes(v, &x.swap_bytes().to_le_bytes());
}

// std/bytes.blood
/// Appends `x`'s eight little-endian bytes: one grow, one unaligned word store.
#[inline]
pub fn push_u64_le(v: &mut Vec<u8>, x: u64) {
    let (used, want): (u64, u64) = rt::grow_spare(v, 8);
    store_u64_le(v, used, x);
    v.truncate(want as usize);
}

// std/bytes.blood
/// Overwrites two big-endian bytes at `at..at + 2` within `0..v.len()`, trapping `bounds_check` past `v.len()`.
#[inline]
pub fn put_u16_be(v: &mut Vec<u8>, at: u64, x: u16) {
    store_u16_le(v, at, x.swap_bytes());
}

// std/bytes.blood
/// Overwrites two little-endian bytes at `at..at + 2` within `0..v.len()`, trapping `bounds_check` past `v.len()`.
#[inline]
pub fn put_u16_le(v: &mut Vec<u8>, at: u64, x: u16) {
    let cur: u64 = v.len() as u64;
    if at <= cur && 2 <= cur - at {
        store_u16_le(v, at, x);
    } else {
        let _ = v[cur as usize];
    }
}

// std/bytes.blood
/// Overwrites `at..at + 3` with the low 24 bits of `x` in big-endian order, ignoring the high
/// byte. Traps `bounds_check` past `v.len()` before writing any byte.
#[inline]
pub fn put_u24_be(v: &mut Vec<u8>, at: u64, x: u32) {
    let cur: u64 = v.len() as u64;
    if at <= cur && 3 <= cur - at {
        rt::store_u24_be(v, at, x);
    } else {
        let _ = v[cur as usize];
    }
}

// std/bytes.blood
/// Overwrites `at..at + 3` with the low 24 bits of `x` in little-endian order, ignoring the high
/// byte. Traps `bounds_check` past `v.len()` before writing any byte.
#[inline]
pub fn put_u24_le(v: &mut Vec<u8>, at: u64, x: u32) {
    let cur: u64 = v.len() as u64;
    if at <= cur && 3 <= cur - at {
        rt::store_u24_le(v, at, x);
    } else {
        let _ = v[cur as usize];
    }
}

// std/bytes.blood
/// Overwrites four big-endian bytes at `at..at + 4` within `0..v.len()`, trapping `bounds_check` past `v.len()`.
#[inline]
pub fn put_u32_be(v: &mut Vec<u8>, at: u64, x: u32) {
    store_u32_le(v, at, x.swap_bytes());
}

// std/bytes.blood
/// Overwrites four little-endian bytes at `at..at + 4` within `0..v.len()`, trapping `bounds_check` past `v.len()`.
#[inline]
pub fn put_u32_le(v: &mut Vec<u8>, at: u64, x: u32) {
    let cur: u64 = v.len() as u64;
    if at <= cur && 4 <= cur - at {
        store_u32_le(v, at, x);
    } else {
        let _ = v[cur as usize];
    }
}

// std/bytes.blood
/// Overwrites eight big-endian bytes at `at..at + 8` within `0..v.len()`, trapping `bounds_check` past `v.len()`.
#[inline]
pub fn put_u64_be(v: &mut Vec<u8>, at: u64, x: u64) {
    store_u64_le(v, at, x.swap_bytes());
}

// std/bytes.blood
/// Overwrites eight little-endian bytes at `at..at + 8` within `0..v.len()`, trapping `bounds_check` past `v.len()`.
#[inline]
pub fn put_u64_le(v: &mut Vec<u8>, at: u64, x: u64) {
    let cur: u64 = v.len() as u64;
    if at <= cur && 8 <= cur - at {
        store_u64_le(v, at, x);
    } else {
        let _ = v[cur as usize];
    }
}

// std/vec.blood
/// Removes item `i` and returns it with one move of the tail, for a `std.Copy` item: the bitwise
/// copy of the item costs nothing, and `truncate` drops the duplicate the move left at the end
/// (no drop for a bitwise item). `remove` keeps the order for any item by swapping the tail down
/// one place at a time.
pub fn remove_copy<T: Copy>(v: &mut Vec<T>, i: u64) -> Result<T, NotFound> {
    let n: u64 = v.len() as u64;
    if i >= n {
        Err(NotFound {})
    } else {
        let out: T = rt::read_copy::<T>(v[i as usize]);
        if i + 1 < n {
            rt::bytes::buf_copy_within(v, i, i + 1, n - 1 - i);
        }
        v.truncate((n - 1) as usize);
        Ok(out)
    }
}

// std/vec.blood
/// Replaces item `i` with `x` in place and returns its previous value, in O(1) with zero copies
/// or allocation, or `NotFound` past the end (dropping `x`). Like [[std.mem.replace]], `T` must
/// be `std.Storable`; for `linear` elements (`?Discard`), call `std.mem.replace(mut v[i], move x)`
/// directly (traps `bounds_check` past the end so `x` is never discarded).
#[inline]
pub fn replace<T>(v: &mut Vec<T>, i: u64, x: T) -> Result<T, NotFound> {
    if i < v.len() as u64 {
        Ok(std::mem::replace(&mut v[i as usize], x))
    } else {
        Err(NotFound {})
    }
}

// std/vec.blood
/// Room for `spare` more items without changing the length.
pub fn reserve<T>(v: &mut Vec<T>, spare: u64) {
    buf_reserve(v, spare);
}

// std/vec.blood
pub fn reserve_u8(v: &mut Vec<u8>, spare: u64) {
    buf_reserve(v, spare);
}

// std/bytes.blood
/// Sets `v`'s length to `new_len`, truncating in place when `new_len <= v.len()` and filling
/// `v.len()..new_len` with `fill` when growing so spare capacity is never exposed uninitialized.
pub fn resize_u8(v: &mut Vec<u8>, new_len: u64, fill: u8) {
    let cur: u64 = v.len() as u64;
    if new_len <= cur {
        v.truncate(new_len as usize);
    } else {
        rt::grow_u8(v, cur, new_len);
        {
            let tail = &mut v[cur as usize..new_len as usize];
            {
                let n = tail.len() as u64;
                rt::fill_bytes_upto(tail, fill, n)
            };
        }
        v.truncate(new_len as usize);
    }
}

// std/vec.blood
/// Keeps the items `keep` accepts, in order, and drops the rest. If `keep` fails,
/// earlier rejections still take effect. The failing item and the untouched tail
/// follow the kept items in their original order.
#[inline]
pub fn retain<E, T>(v: &mut Vec<T>, mut keep: impl FnMut(&T) -> Result<bool, E>) -> Result<(), E> {
    let n = v.len() as u64;
    let mut kept: u64 = 0;
    for i in 0..n {
        let end_2__: rt::Flow<_, _, std::convert::Infallible, std::convert::Infallible> = 'defer_2: {
            rt::Flow::Value({
                if match keep(&v[i as usize]) {
                    Ok(v) => v,
                    Err(e) => break 'defer_2 rt::Flow::Return(Err(e)),
                } {
                    if kept < i {
                        v.swap(kept as usize, i as usize);
                    }
                    kept = kept.wrapping_add(1);
                }
            })
        };

        match end_2__ {
            rt::Flow::Value(()) => {}
            rt::Flow::Return(left_2__) => {
                if left_2__.is_err() {
                    rt::vec_::drop_range(v, kept, i);
                }
                return left_2__;
            }
        }
    }
    if kept < n {
        v.truncate(kept as usize);
    };
    Ok(())
}

// std/vec.blood
/// Replaces item `i`, or `NotFound` past the end.
pub fn set<T>(v: &mut Vec<T>, i: u64, x: T) -> Result<(), NotFound> {
    if i < v.len() as u64 {
        v[i as usize] = x;
        Ok(())
    } else {
        Err(NotFound {})
    }
}

// std/vec.blood
/// A new `Vec` holding a copy of items `from..to`: `[a, b, c, d].slice(1, 3)` is `[b, c]`, and
/// `v.slice(k, v.len())` is the tail. Traps `bounds_check` when `from > to` or `to` is past the
/// end, like `xs[from..to]`.
pub fn slice<T: Clone>(v: &Vec<T>, from: u64, to: u64) -> Vec<T> {
    v[from as usize..to as usize].to_vec()
}

// std/vec.blood
/// Borrows `v[from..to]` as a mutable slice, copying first when shared. Traps `bounds_check`
/// when `from > to` or `to` is past the end.
#[inline]
pub fn slice_mut<T>(v: &mut Vec<T>, from: u64, to: u64) -> &mut [T] {
    &mut v[from as usize..to as usize]
}

// std/vec.blood
/// Sorts `v` in place by `std.Ord.cmp`, keeping equal items in order, with zero element copies:
/// delegates to [[std.slice.sort]] (zero-alloc stack `u8` index planes up to 256 items, else `buf<u32>`).
pub fn sort<T: Ord>(v: &mut Vec<T>) {
    let n: u64 = v.len() as u64;
    if n < 2 {
        return;
    }
    let s = &mut v[..n as usize];
    rt::slice::sort(s);
}

// std/vec.blood
/// Sorts `v` in place by `cmp`, keeping equal items in order, with zero element copies:
/// delegates to `std.slice.sort_by` (stack `u8` index planes up to 256 items, else `buf<u32>`).
pub fn sort_by<E, T>(
    v: &mut Vec<T>,
    mut cmp: impl FnMut(&T, &T) -> Result<Ordering, E>,
) -> Result<(), E> {
    let n: u64 = v.len() as u64;
    if n < 2 {
        return Ok(());
    }
    let s = &mut v[..n as usize];
    rt::slice::sort_by(s, &mut cmp)
}

// std/sort.blood
/// Stably sorts `v` in place by keys returned from `key`, calling `key` once per item when
/// `v.len() >= 2` (skipping it on empty and single-element vectors) and keeping equal keys in their
/// original order; see [[std.sort.sort_by_key]].
pub fn sort_by_key<E, T, K: Ord>(
    v: &mut Vec<T>,
    mut key: impl FnMut(&T) -> Result<K, E>,
) -> Result<(), E> {
    let n: u64 = v.len() as u64;
    let xs = &mut v[..n as usize];
    rt::sort::sort_by_key::<_, T, K>(xs, &mut key)
}

// std/vec/ops.blood
/// Sorts `v` smallest first in place via [[std.slice.sort_u64]].
pub fn sort_u64(v: &mut Vec<u64>) {
    let n: u64 = v.len() as u64;
    if n < 2 {
        return;
    }
    let s = &mut v[..n as usize];
    rt::slice::sort_u64(s);
}

// std/vec.blood
/// Sorts `v` in place by `std.Ord.cmp` without keeping equal items in order, allocating nothing
/// and copying no item: `std.slice.sort_unstable` over its items, which leaves a list that
/// already runs up or down (or holds one value) in one pass.
pub fn sort_unstable<T: Ord>(v: &mut Vec<T>) {
    let s = &mut v[..];
    rt::slice::sort_unstable(s);
}

// std/vec.blood
/// Sorts `v` in place by `cmp` without keeping equal items in order, allocating nothing and
/// copying no item: `std.slice.sort_unstable_by` over its items.
pub fn sort_unstable_by<E, T>(
    v: &mut Vec<T>,
    mut cmp: impl FnMut(&T, &T) -> Result<Ordering, E>,
) -> Result<(), E> {
    let s = &mut v[..];
    rt::slice::sort_unstable_by(s, &mut cmp)
}

// std/vec.blood
/// Swaps items `i` and `j` in place with zero copies. Traps `bounds_check` past the end.
pub fn swap<T>(v: &mut Vec<T>, i: u64, j: u64) {
    v.swap(i as usize, j as usize);
}

// std/vec.blood
/// Removes item `i` and returns it, moving the last item into its place so the items behind
/// it are never copied: `[a, b, c].swap_remove(1)` is `[a, c]` and gives `b`. The order of the
/// items after `i` is not kept; `remove` keeps it, and `NotFound` means `i` is past the end.
pub fn swap_remove<T>(v: &mut Vec<T>, i: u64) -> Result<T, NotFound> {
    let n: u64 = v.len() as u64;
    if i < n {
        if i + 1 < n {
            v.swap(i as usize, (n - 1) as usize);
        }
        Ok(v.pop().expect("pop of an empty buffer"))
    } else {
        Err(NotFound {})
    }
}

// std/vec.blood
/// Moves out item `i` and leaves `std.Default.default()` in its place, or `NotFound` past the end
/// without constructing a default. Matches [[std.mem.take]] (`std.Default + std.Storable + ?Discard`),
/// so linear slots with a default (such as `Option<T>`) work too.
#[inline]
pub fn take<T: Default>(v: &mut Vec<T>, i: u64) -> Result<T, NotFound> {
    if i < v.len() as u64 {
        Ok(std::mem::take(&mut v[i as usize]))
    } else {
        Err(NotFound {})
    }
}

// std/bytes.blood
/// Validates `v`'s bytes as UTF-8 and copies them into an owned `str`, failing with
/// `Malformed { at }` on invalid UTF-8. Prefer [[std.Vec.into_str]] when `v` is no longer needed.
#[inline]
pub fn to_str(v: &Vec<u8>) -> Result<Str, Malformed> {
    bytes_to_str(v)
}

// std/bytes.blood
/// [[std.bytes.to_str_ascii]] over `v`'s bytes.
#[inline]
pub fn to_str_ascii(v: &Vec<u8>) -> Result<Str, Malformed> {
    rt::bytes::to_str_ascii(v)
}

// std/bytes.blood
/// Validates `from..to` (`from <= to <= v.len()`) as UTF-8 and copies them into an owned `str`,
/// trapping `bounds_check` past `v.len()` and failing with `Malformed { at }` on invalid UTF-8.
#[inline]
pub fn to_str_range(v: &Vec<u8>, from: u64, to: u64) -> Result<Str, Malformed> {
    bytes_to_str(&v[from as usize..to as usize])
}

// std/vec.blood
/// Keeps the first `len` items and drops the rest, in place and without allocating while `v` is
/// the only copy: `std.buf.truncate` behind the list's own spelling, so a frame refills one
/// list every render.
#[inline]
pub fn truncate<T>(v: &mut Vec<T>, len: u64) {
    v.truncate(len as usize);
}

// std/vec.blood
/// Removes and returns the last item, or `None` when `v` is empty.
/// Non-failing counterpart to [[std.Vec.pop]].
#[inline]
pub fn try_pop<T>(v: &mut Vec<T>) -> Option<T> {
    if !v.is_empty() {
        Some(v.pop().expect("pop of an empty buffer"))
    } else {
        None
    }
}

// std/vec.blood
/// Appends `x` without growing or copying on write `v` itself when it has spare capacity,
/// returning `Ok { value: () }`; otherwise (full, empty with zero capacity, or backed by static
/// storage) leaves `v` unchanged and returns `Err { error: x }` intact without allocating.
/// Obtaining mutable access through an indexed projection into a statically backed outer buffer
/// still copies that outer container on write, even on `Err`. Allocators may round reserved
/// capacity up past the requested count; because spare capacity depends on host allocator state,
/// this call is non-deterministic (staged `const` initializers and native compile-time evaluation reject both direct and indirect calls, and tests reaching it are not cached).
#[inline]
pub fn try_push<T>(v: &mut Vec<T>, x: T) -> Result<(), T> {
    rt::try_push(v, x)
}

// std/vec.blood
/// Borrows `v[0..v.len()]` as a read-only slice for `<T: ?Discard>`.
#[inline]
pub fn view_linear<T>(v: &Vec<T>) -> &[T] {
    v
}

// std/mem/buf_view_of.blood
/// The items as a read-only slice without copying them.
#[inline(always)]
pub fn view_of<T>(v: &Vec<T>) -> &[T] {
    &v[..v.len()]
}

// std/mem/buf_view_of.blood
/// The items as a mutable slice without copying when unique.
#[inline(always)]
pub fn view_of_mut<T>(v: &mut Vec<T>) -> &mut [T] {
    let n: u64 = v.len() as u64;
    &mut v[..n as usize]
}

// std/bytes.blood
/// Subslice `from..to` of `v`, without copying. Traps `bounds_check` past `v.len()`.
#[inline]
pub fn view_range(v: &Vec<u8>, from: u64, to: u64) -> &[u8] {
    let cur: u64 = v.len() as u64;
    if from <= to && to <= cur {
        &v[from as usize..to as usize]
    } else {
        let _ = v[cur as usize];
        &v[..0]
    }
}

// std/bytes.blood
/// The bytes `s` covers, without copying them. Traps `bounds_check` when `s` ends past `v.len()`.
pub fn view_span(v: &Vec<u8>, s: Span) -> &[u8] {
    let start: u64 = s.off as u64;
    let end: u64 = start + s.len as u64;
    &(&v[..v.len()])[start as usize..end as usize]
}

// std/vec.blood
/// Removes item `i` and returns it, shifting the tail down in place, or `None` past the end.
/// Non-failing counterpart to [[std.Vec.remove]].
#[cfg(test)]
pub fn try_remove<T>(v: &mut Vec<T>, i: u64) -> Option<T> {
    let n: u64 = v.len() as u64;
    if i >= n {
        None
    } else {
        Some(rt::remove_in_bounds::<T>(v, i, n))
    }
}

// std/vec.blood
/// The index of an item equal to `x` in `v`, which is sorted, or `NotFound`: `[0, 10, 20]`
/// finds `20` at 2 and fails on `5`.
#[cfg(test)]
pub fn binary_search<T: Ord>(v: &Vec<T>, x: &T) -> Result<u64, NotFound> {
    let s = &v[..v.len()];
    let mut len: u64 = s.len() as u64;
    if len == 0 {
        return Err(NotFound {});
    }
    let mut lo: u64 = 0;
    while len > 1 {
        let half: u64 = len >> 1;
        let mid: u64 = lo.wrapping_add(half);
        if !matches!(s[mid as usize].cmp(x), Ordering::Greater) {
            lo = mid;
        }
        len = len.wrapping_sub(half);
    }
    if matches!(s[lo as usize].cmp(x), Ordering::Equal) {
        Ok(lo)
    } else {
        Err(NotFound {})
    }
}
