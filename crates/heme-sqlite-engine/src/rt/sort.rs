//! Blood's radix sorts of `u64` and `i64`. Translated from `std/slice.blood`.
//!
//! Only these two types are sorted here. Sorts that call a comparison are Rust's: they need 0.09 to
//! 0.40 times the instructions of Blood's (see `docs/tools/hsqlite.md`).

/// An integer as a word whose order is that of the integers.
trait RadixWord: Sized {
    fn zero_word() -> Self;
    fn to_raw(x: Self) -> u64;
    fn from_raw(w: u64) -> Self;
    fn to_radix(x: Self) -> u64;
    fn from_radix(k: u64) -> Self;
    fn ordered_from_radix(k: u64) -> Self;
    fn ordered_to_radix(o: Self) -> u64;
}

impl RadixWord for u64 {
    #[inline(always)]
    fn zero_word() -> Self {
        0
    }
    #[inline(always)]
    fn to_raw(x: Self) -> u64 {
        x
    }
    #[inline(always)]
    fn from_raw(w: u64) -> Self {
        w
    }
    #[inline(always)]
    fn to_radix(x: Self) -> u64 {
        x
    }
    #[inline(always)]
    fn from_radix(k: u64) -> Self {
        k
    }
    #[inline(always)]
    fn ordered_from_radix(k: u64) -> Self {
        k
    }
    #[inline(always)]
    fn ordered_to_radix(o: Self) -> u64 {
        o
    }
}

impl RadixWord for i64 {
    #[inline(always)]
    fn zero_word() -> Self {
        0
    }
    #[inline(always)]
    fn to_raw(x: Self) -> u64 {
        x as u64
    }
    #[inline(always)]
    fn from_raw(w: u64) -> Self {
        w as i64
    }
    #[inline(always)]
    fn to_radix(x: Self) -> u64 {
        x as u64 ^ 0x8000_0000_0000_0000
    }
    #[inline(always)]
    fn from_radix(k: u64) -> Self {
        (k ^ 0x8000_0000_0000_0000) as i64
    }
    #[inline(always)]
    fn ordered_from_radix(k: u64) -> Self {
        k as i64
    }
    #[inline(always)]
    fn ordered_to_radix(o: Self) -> u64 {
        o as u64
    }
}

#[inline(always)]
fn zero_word<T: RadixWord>() -> T {
    T::zero_word()
}
#[inline(always)]
fn to_raw<T: RadixWord>(x: T) -> u64 {
    T::to_raw(x)
}
#[inline(always)]
fn from_raw<T: RadixWord>(w: u64) -> T {
    T::from_raw(w)
}
#[inline(always)]
fn to_radix<T: RadixWord>(x: T) -> u64 {
    T::to_radix(x)
}
#[inline(always)]
fn from_radix<T: RadixWord>(k: u64) -> T {
    T::from_radix(k)
}
#[inline(always)]
fn ordered_from_radix<T: RadixWord>(k: u64) -> T {
    T::ordered_from_radix(k)
}
#[inline(always)]
fn ordered_to_radix<T: RadixWord>(o: T) -> u64 {
    T::ordered_to_radix(o)
}

/// `std.slice.sort_i64`.
pub fn sort_i64(xs: &mut [i64]) {
    radix_sort::<i64>(xs);
}

/// `std.slice.sort_unstable` for `u64`: it needs no memory beyond the stack.
pub fn sort_unstable_u64(xs: &mut [u64]) {
    let n = xs.len() as u64;
    if n < 2 {
        return;
    }
    if n > u64::from(u32::MAX) {
        xs.sort_unstable();
        return;
    }
    if n > RADIX_INSERT_LEN && finish_ordered(xs) {
        return;
    }
    if n <= RADIX_STACK_MAX && radix_try_stack::<u64>(xs) {
        return;
    }
    if n >= 512 {
        sort_u64_msd_inplace(xs, 0, n, 64, &mut [0; 4096]);
        return;
    }
    // Blood goes on with a sort by comparison, and so does Rust.
    xs.sort_unstable();
}

const SORT_STRAY_LIMIT: u64 = 32;
const SORT_STRAY_SHIFT: u64 = 16;

/// Ends early on what is in order, in the opposite order, or in order but for a few items.
fn finish_ordered(xs: &mut [u64]) -> bool {
    if xs.is_sorted() {
        return true;
    }
    if xs.is_sorted_by(|a, b| a >= b) {
        reverse_items::<u64>(xs);
        return true;
    }
    let n = xs.len() as u64;
    let limit = (n >> 3).min(SORT_STRAY_LIMIT);
    if limit == 0 {
        return false;
    }
    let mut moved = 0;
    for i in 1..n {
        if xs[i as usize] >= xs[i as usize - 1] {
            continue;
        }
        if moved >= limit || (i <= 32 && moved >= 6) {
            return false;
        }
        let mut j = i;
        while j > 0 {
            if i - j >= SORT_STRAY_SHIFT {
                return false;
            }
            if xs[j as usize] >= xs[j as usize - 1] {
                break;
            }
            xs.swap(j as usize, j as usize - 1);
            j -= 1;
        }
        moved += 1;
    }
    true
}

/// The word at byte `off`, and its place: Blood reads and writes the array by address here.
#[inline(always)]
fn at(b: &[u64], off: u64) -> u64 {
    b[(off >> 3) as usize]
}
#[inline(always)]
fn put(b: &mut [u64], off: u64, v: u64) {
    b[(off >> 3) as usize] = v;
}

/// Sorts `xs` smallest first in place: register-carried insertion below 64 items; O(n) fast exit
/// on already-sorted, reverse-sorted, or all-equal inputs; zero-allocation top-differing-bits MSD
/// scatter + branchless register-window finish up to 4096 items (and 1-buffer heap MSD up to 16384
/// items) when keys distribute within `<= 32` items/bucket; otherwise single-histogram skipped-lane
/// LSD radix sort (`<= u32.MAX` items) or [[std.slice.sort_unstable]].
pub fn sort_u64(xs: &mut [u64]) {
    radix_sort::<u64>(xs);
}

/// Attempts a zero-allocation stack MSD sort for `len <= RADIX_STACK_MAX` (`4096`), returning
/// `true` when `xs` is now sorted and `false` without mutating `xs` when a bucket exceeds
/// [[RADIX_BUCKET_CAP]].
fn radix_try_stack<T: RadixWord + Copy>(xs: &mut [T]) -> bool {
    let n: u64 = xs.len() as u64;
    if n < 2 {
        return true;
    }
    if radix_is_small(n) {
        radix_insertion::<T>(xs);
        return true;
    }
    let varies: u64 = radix_differing_bits::<T>(xs);
    if varies == 0 {
        return true;
    }
    if n <= 256 {
        radix_msd_try_256::<T>(xs, varies)
    } else if n <= RADIX_STACK_SMALL_MAX {
        radix_msd_try_1024::<T>(xs, varies)
    } else if n <= RADIX_STACK_MAX {
        radix_msd_try_4096::<T>(xs, varies)
    } else {
        false
    }
}

fn radix_sort<T: RadixWord + Copy + Ord>(xs: &mut [T]) {
    let n: u64 = xs.len() as u64;
    if n < 2 {
        return;
    }
    if radix_is_small(n) {
        radix_insertion::<T>(xs);
        return;
    }
    if radix_finish_ordered::<T>(xs) {
        return;
    }
    let varies: u64 = radix_differing_bits::<T>(xs);
    if varies == 0 {
        return;
    }
    if n <= 256 {
        if radix_msd_try_256::<T>(xs, varies) {
            return;
        }
    } else if n <= RADIX_STACK_SMALL_MAX {
        if radix_msd_try_1024::<T>(xs, varies) {
            return;
        }
    } else if n <= RADIX_STACK_MAX {
        if radix_msd_try_4096::<T>(xs, varies) {
            return;
        }
    } else if n <= RADIX_HEAP_MSD_MAX && radix_msd_try_16384::<T>(xs, varies) {
        return;
    }
    if n <= u32::MAX as u64 {
        let mut scratch: Vec<T> = vec![zero_word(); n as usize];
        let sc = &mut scratch[..n as usize];
        if (varies >> 32) == 0 {
            radix_lsd4_run_u32::<T>(xs, sc, n);
        } else {
            radix_lsd8_run_u32::<T>(xs, sc, n);
        }
    } else {
        xs.sort_unstable();
    }
}

#[inline]
fn radix_is_small(n: u64) -> bool {
    n < RADIX_INSERT_LEN
}

/// Pure zero-allocation sorting-network + bidirectional branchless merge for `n <= 64` scalar
/// radix words; projects each element through `RadixWord.to_radix` once and writes back via
/// `RadixWord.from_radix` once (preserving exact float bits including `-0.0` and NaN payloads).
fn radix_insertion<T: RadixWord + Copy>(xs: &mut [T]) {
    let n: u64 = xs.len() as u64;
    if n < 2 {
        return;
    }
    if n == 2 {
        let a: u64 = to_radix(xs[0]);
        let b: u64 = to_radix(xs[1]);
        if b < a {
            xs[0] = from_radix(b);
            xs[1] = from_radix(a);
        }
        return;
    }
    if n <= 4 {
        let mut v0: u64 = to_radix(xs[0]);
        let mut v1: u64 = to_radix(xs[1]);
        let mut v2: u64 = to_radix(xs[2]);
        let mut v3: u64 = if n == 4 {
            to_radix(xs[3])
        } else {
            0xffff_ffff_ffff_ffff
        };
        cswap_u64(&mut v0, &mut v2);
        cswap_u64(&mut v1, &mut v3);
        cswap_u64(&mut v0, &mut v1);
        cswap_u64(&mut v2, &mut v3);
        cswap_u64(&mut v1, &mut v2);
        xs[0] = from_radix(v0);
        xs[1] = from_radix(v1);
        xs[2] = from_radix(v2);
        if n == 4 {
            xs[3] = from_radix(v3);
        }
        return;
    }
    if n <= 8 {
        let mut k: [u64; 8] = [0xffff_ffff_ffff_ffff; 8];
        for i in 0..n {
            k[i as usize] = to_radix(xs[i as usize]);
        }
        snet8_u64(&mut k[..8]);
        for i in 0..n {
            xs[i as usize] = from_radix(k[i as usize]);
        }
        return;
    }
    if n <= 16 {
        let mut k: [u64; 16] = [0xffff_ffff_ffff_ffff; 16];
        for i in 0..n {
            k[i as usize] = to_radix(xs[i as usize]);
        }
        snet16_u64(&mut k[..16]);
        for i in 0..n {
            xs[i as usize] = from_radix(k[i as usize]);
        }
        return;
    }
    if n <= 32 {
        if radix_finish_ordered::<T>(xs) {
            return;
        }
        let mut k: [u64; 32] = [0xffff_ffff_ffff_ffff; 32];
        let mut m: [u64; 32] = [0u64; 32];
        for i in 0..n {
            k[i as usize] = to_radix(xs[i as usize]);
        }
        snet16_u64(&mut k[..16]);
        if n <= 24 {
            snet8_u64(&mut k[16..24]);
        } else {
            snet16_u64(&mut k[16..32]);
        }
        merge_u64_into(&k[..16], &k[16..n as usize], &mut m[..n as usize]);
        for i in 0..n {
            xs[i as usize] = from_radix(m[(i & 31) as usize]);
        }
        return;
    }
    radix_sort_small_64::<T>(xs);
}

/// Bitmask of every radix bit position on which elements of `xs` differ (`0` iff all equal).
#[inline]
fn radix_differing_bits<T: RadixWord + Copy>(xs: &[T]) -> u64 {
    let n: u64 = xs.len() as u64;
    let first: u64 = to_radix(xs[0]);
    let mut acc: u64 = 0;
    for i in 1..n {
        acc |= to_radix(xs[i as usize]) ^ first;
    }
    acc
}

/// Zero-alloc `8`-bit top-differing-bits MSD scatter + window finish for `64 < n <= 256`
/// (2.5 KiB stack footprint instead of 10 KiB in [[radix_msd_try_1024]]).
fn radix_msd_try_256<T: RadixWord + Copy>(xs: &mut [T], varies: u64) -> bool {
    let n: u64 = xs.len() as u64;
    let high_bit: u64 = 63u64.wrapping_sub(varies.leading_zeros() as u64);
    let low_bit: u64 = varies.trailing_zeros() as u64;
    let exact: bool = high_bit.wrapping_add(1).wrapping_sub(low_bit) <= 8;
    let sh: u64 = (if exact {
        low_bit
    } else {
        high_bit.wrapping_sub(7)
    }) & 63;
    let mut c: [u16; 256] = [0u16; 256];
    for i in 0..n {
        let d: u64 = to_radix(xs[i as usize]).wrapping_shr(sh as u32) & 255;
        c[d as usize] = c[d as usize].wrapping_add(1);
    }
    let mut max_b: u16 = 0;
    let mut sum: u16 = 0;
    for d in 0u64..256 {
        let v: u16 = c[d as usize];
        if v > max_b {
            max_b = v;
        }
        c[d as usize] = sum;
        sum = sum.wrapping_add(v);
    }
    if !exact && max_b > RADIX_BUCKET_CAP {
        return false;
    }
    let mut tmp: [T; 256] = [zero_word(); 256];
    for i in 0..n {
        let k: u64 = to_radix(xs[i as usize]);
        let b: u64 = k.wrapping_shr(sh as u32) & 255;
        let a: u64 = c[b as usize] as u64;
        c[b as usize] = a.wrapping_add(1) as u16;
        tmp[(a & 255) as usize] = ordered_from_radix(k);
    }
    radix_finish_slice::<T>(&tmp[..n as usize], xs, if exact { 1 } else { max_b });
    true
}

/// Zero-allocation stack MSD tiers: `8/10`-bit up to `1024`, `12`-bit up to `4096`.
const RADIX_STACK_SMALL_MAX: u64 = 1024;

/// Zero-alloc `10`-bit top-differing-bits MSD scatter + window finish for `256 < n <= 1024`.
fn radix_msd_try_1024<T: RadixWord + Copy>(xs: &mut [T], varies: u64) -> bool {
    if xs.len() > 1024 {
        return false;
    }
    let (sh, exact): (u64, bool) = radix_msd_shift(varies, 10);
    let mut c: [u16; 1024] = [0u16; 1024];
    let Some(unsorted_b) = radix_msd_count_scan::<T>(xs, sh, exact, 1024, &mut c) else {
        return false;
    };
    let mut tmp: [T; 1024] = [zero_word(); 1024];
    radix_msd_scatter_finish::<T>(xs, sh, 1024, &mut c, &mut tmp, unsorted_b, true);
    true
}

const RADIX_STACK_MAX: u64 = 4096;

/// Zero-alloc `12`-bit top-differing-bits MSD scatter + window finish for `1024 < n <= 4096`.
fn radix_msd_try_4096<T: RadixWord + Copy>(xs: &mut [T], varies: u64) -> bool {
    if xs.len() > 4096 {
        return false;
    }
    let (sh, exact): (u64, bool) = radix_msd_shift(varies, 12);
    let mut c: [u16; 4096] = [0u16; 4096];
    let Some(unsorted_b) = radix_msd_count_scan::<T>(xs, sh, exact, 4096, &mut c) else {
        return false;
    };
    let mut tmp: [T; 4096] = [zero_word(); 4096];
    radix_msd_scatter_finish::<T>(xs, sh, 4096, &mut c, &mut tmp, unsorted_b, true);
    true
}

/// O(n) monotonic detector: exits in 3 loads on unordered data, does nothing if already ascending,
/// and reverses in place with zero allocations if non-increasing.
#[inline]
fn radix_finish_ordered<T: RadixWord + Copy>(xs: &mut [T]) -> bool {
    let n: u64 = xs.len() as u64;
    let k0: u64 = to_radix(xs[0]);
    let k1: u64 = to_radix(xs[1]);
    let k2: u64 = to_radix(xs[2]);
    if (k0 < k1 && k1 > k2) || (k0 > k1 && k1 < k2) {
        return false;
    }
    let mut up: bool = k0 <= k1 && k1 <= k2;
    let mut down: bool = k0 >= k1 && k1 >= k2;
    let mut prev: u64 = k2;
    let mut i: u64 = 3;
    while i < n && (up || down) {
        let cur: u64 = to_radix(xs[i as usize]);
        if cur < prev {
            up = false;
        } else if cur > prev {
            down = false;
        }
        prev = cur;
        i = i.wrapping_add(1);
    }
    if up {
        return true;
    }
    if down {
        reverse_items::<T>(xs);
        return true;
    }
    false
}

/// Heap-backed `13`-bit MSD tier (`16 KiB` stack histogram + `1` `buf<T>` scatter buffer).
const RADIX_HEAP_MSD_MAX: u64 = 16384;

/// Heap-backed `13`-bit top-differing-bits MSD scatter + window finish for `4096 < n <= 16384`.
fn radix_msd_try_16384<T: RadixWord + Copy>(xs: &mut [T], varies: u64) -> bool {
    let (sh, exact): (u64, bool) = radix_msd_shift(varies, 13);
    let mut c: [u16; 8192] = [0u16; 8192];
    let Some(unsorted_b) = radix_msd_count_scan::<T>(xs, sh, exact, 8192, &mut c) else {
        return false;
    };
    let mut tmp_buf: Vec<T> = vec![zero_word(); xs.len()];
    let tmp = &mut tmp_buf[..xs.len()];
    radix_msd_scatter_finish::<T>(xs, sh, 8192, &mut c, tmp, unsorted_b, false);
    true
}

/// Single-pass 4-byte histogram + skipped-lane LSD scatter (used for all `u32`/`i32`/`f32` slices
/// and any 64-bit unstable slice whose upper 32 bits are constant).
fn radix_lsd4_run_u32<T: RadixWord + Copy>(xs: &mut [T], sc: &mut [T], n: u64) {
    let mut c0: [u32; 256] = [0u32; 256];
    let mut c1: [u32; 256] = [0u32; 256];
    let mut c2: [u32; 256] = [0u32; 256];
    let mut c3: [u32; 256] = [0u32; 256];
    let blocks: u64 = n >> 2;
    for blk in 0..blocks {
        let base: u64 = blk << 2;
        let w = &xs[base as usize..base.wrapping_add(4) as usize];
        let k0: u64 = to_radix(w[0]);
        c0[(k0 & 255) as usize] = c0[(k0 & 255) as usize].wrapping_add(1);
        c1[((k0 >> 8) & 255) as usize] = c1[((k0 >> 8) & 255) as usize].wrapping_add(1);
        c2[((k0 >> 16) & 255) as usize] = c2[((k0 >> 16) & 255) as usize].wrapping_add(1);
        c3[((k0 >> 24) & 255) as usize] = c3[((k0 >> 24) & 255) as usize].wrapping_add(1);
        let k1: u64 = to_radix(w[1]);
        c0[(k1 & 255) as usize] = c0[(k1 & 255) as usize].wrapping_add(1);
        c1[((k1 >> 8) & 255) as usize] = c1[((k1 >> 8) & 255) as usize].wrapping_add(1);
        c2[((k1 >> 16) & 255) as usize] = c2[((k1 >> 16) & 255) as usize].wrapping_add(1);
        c3[((k1 >> 24) & 255) as usize] = c3[((k1 >> 24) & 255) as usize].wrapping_add(1);
        let k2: u64 = to_radix(w[2]);
        c0[(k2 & 255) as usize] = c0[(k2 & 255) as usize].wrapping_add(1);
        c1[((k2 >> 8) & 255) as usize] = c1[((k2 >> 8) & 255) as usize].wrapping_add(1);
        c2[((k2 >> 16) & 255) as usize] = c2[((k2 >> 16) & 255) as usize].wrapping_add(1);
        c3[((k2 >> 24) & 255) as usize] = c3[((k2 >> 24) & 255) as usize].wrapping_add(1);
        let k3: u64 = to_radix(w[3]);
        c0[(k3 & 255) as usize] = c0[(k3 & 255) as usize].wrapping_add(1);
        c1[((k3 >> 8) & 255) as usize] = c1[((k3 >> 8) & 255) as usize].wrapping_add(1);
        c2[((k3 >> 16) & 255) as usize] = c2[((k3 >> 16) & 255) as usize].wrapping_add(1);
        c3[((k3 >> 24) & 255) as usize] = c3[((k3 >> 24) & 255) as usize].wrapping_add(1);
    }
    for i in (blocks << 2)..n {
        let k: u64 = to_radix(xs[i as usize]);
        c0[(k & 255) as usize] = c0[(k & 255) as usize].wrapping_add(1);
        c1[((k >> 8) & 255) as usize] = c1[((k >> 8) & 255) as usize].wrapping_add(1);
        c2[((k >> 16) & 255) as usize] = c2[((k >> 16) & 255) as usize].wrapping_add(1);
        c3[((k >> 24) & 255) as usize] = c3[((k >> 24) & 255) as usize].wrapping_add(1);
    }
    let first_k: u64 = to_radix(xs[0]);
    if radix_scatter4_u32::<T>(
        xs, sc, &mut c0, &mut c1, &mut c2, &mut c3, first_k, 0, false, n, n as u32,
    ) {
        for i in 0..n {
            xs[i as usize] = from_raw(to_raw(sc[i as usize]));
        }
    }
}

/// Single-pass 8-byte histogram + skipped-lane LSD scatter for 64-bit distributions. Starts with
/// only the lower 4 histograms so small-range and shared-prefix keys (constant upper 32 bits) avoid
/// zeroing or updating `c4..c7`; on the first differing upper 32-bit word it backfills `c4..c7` in
/// O(1) and finishes the same single scan across all 8 lanes.
fn radix_lsd8_run_u32<T: RadixWord + Copy>(xs: &mut [T], sc: &mut [T], n: u64) {
    let mut c0: [u32; 256] = [0u32; 256];
    let mut c1: [u32; 256] = [0u32; 256];
    let mut c2: [u32; 256] = [0u32; 256];
    let mut c3: [u32; 256] = [0u32; 256];
    let first_k: u64 = to_radix(xs[0]);
    let first_hi: u64 = first_k >> 32;
    let blocks: u64 = n >> 2;
    let mut blk: u64 = 0;
    while blk < blocks {
        let base: u64 = blk << 2;
        let w = &xs[base as usize..base.wrapping_add(4) as usize];
        let k0: u64 = to_radix(w[0]);
        let k1: u64 = to_radix(w[1]);
        let k2: u64 = to_radix(w[2]);
        let k3: u64 = to_radix(w[3]);
        if (((k0 ^ first_k) | (k1 ^ first_k) | (k2 ^ first_k) | (k3 ^ first_k)) >> 32) != 0 {
            break;
        }
        c0[(k0 & 255) as usize] = c0[(k0 & 255) as usize].wrapping_add(1);
        c1[((k0 >> 8) & 255) as usize] = c1[((k0 >> 8) & 255) as usize].wrapping_add(1);
        c2[((k0 >> 16) & 255) as usize] = c2[((k0 >> 16) & 255) as usize].wrapping_add(1);
        c3[((k0 >> 24) & 255) as usize] = c3[((k0 >> 24) & 255) as usize].wrapping_add(1);
        c0[(k1 & 255) as usize] = c0[(k1 & 255) as usize].wrapping_add(1);
        c1[((k1 >> 8) & 255) as usize] = c1[((k1 >> 8) & 255) as usize].wrapping_add(1);
        c2[((k1 >> 16) & 255) as usize] = c2[((k1 >> 16) & 255) as usize].wrapping_add(1);
        c3[((k1 >> 24) & 255) as usize] = c3[((k1 >> 24) & 255) as usize].wrapping_add(1);
        c0[(k2 & 255) as usize] = c0[(k2 & 255) as usize].wrapping_add(1);
        c1[((k2 >> 8) & 255) as usize] = c1[((k2 >> 8) & 255) as usize].wrapping_add(1);
        c2[((k2 >> 16) & 255) as usize] = c2[((k2 >> 16) & 255) as usize].wrapping_add(1);
        c3[((k2 >> 24) & 255) as usize] = c3[((k2 >> 24) & 255) as usize].wrapping_add(1);
        c0[(k3 & 255) as usize] = c0[(k3 & 255) as usize].wrapping_add(1);
        c1[((k3 >> 8) & 255) as usize] = c1[((k3 >> 8) & 255) as usize].wrapping_add(1);
        c2[((k3 >> 16) & 255) as usize] = c2[((k3 >> 16) & 255) as usize].wrapping_add(1);
        c3[((k3 >> 24) & 255) as usize] = c3[((k3 >> 24) & 255) as usize].wrapping_add(1);
        blk = blk.wrapping_add(1);
    }
    let mut tail_start: u64 = blocks << 2;
    let mut has_hi: bool = blk < blocks;
    if !has_hi {
        let mut i: u64 = tail_start;
        while i < n {
            let k: u64 = to_radix(xs[i as usize]);
            if (k >> 32) != first_hi {
                has_hi = true;
                break;
            }
            c0[(k & 255) as usize] = c0[(k & 255) as usize].wrapping_add(1);
            c1[((k >> 8) & 255) as usize] = c1[((k >> 8) & 255) as usize].wrapping_add(1);
            c2[((k >> 16) & 255) as usize] = c2[((k >> 16) & 255) as usize].wrapping_add(1);
            c3[((k >> 24) & 255) as usize] = c3[((k >> 24) & 255) as usize].wrapping_add(1);
            i = i.wrapping_add(1);
        }
        if has_hi {
            tail_start = i;
        }
    }
    let n32: u32 = n as u32;
    let in_sc: bool;
    if has_hi {
        let mut c4: [u32; 256] = [0u32; 256];
        let mut c5: [u32; 256] = [0u32; 256];
        let mut c6: [u32; 256] = [0u32; 256];
        let mut c7: [u32; 256] = [0u32; 256];
        let done: u32 = if blk < blocks {
            (blk << 2) as u32
        } else {
            tail_start as u32
        };
        c4[(first_hi & 255) as usize] = done;
        c5[((first_hi >> 8) & 255) as usize] = done;
        c6[((first_hi >> 16) & 255) as usize] = done;
        c7[((first_hi >> 24) & 255) as usize] = done;
        for b in blk..blocks {
            let base: u64 = b << 2;
            let w = &xs[base as usize..base.wrapping_add(4) as usize];
            let k0: u64 = to_radix(w[0]);
            c0[(k0 & 255) as usize] = c0[(k0 & 255) as usize].wrapping_add(1);
            c1[((k0 >> 8) & 255) as usize] = c1[((k0 >> 8) & 255) as usize].wrapping_add(1);
            c2[((k0 >> 16) & 255) as usize] = c2[((k0 >> 16) & 255) as usize].wrapping_add(1);
            c3[((k0 >> 24) & 255) as usize] = c3[((k0 >> 24) & 255) as usize].wrapping_add(1);
            c4[((k0 >> 32) & 255) as usize] = c4[((k0 >> 32) & 255) as usize].wrapping_add(1);
            c5[((k0 >> 40) & 255) as usize] = c5[((k0 >> 40) & 255) as usize].wrapping_add(1);
            c6[((k0 >> 48) & 255) as usize] = c6[((k0 >> 48) & 255) as usize].wrapping_add(1);
            c7[((k0 >> 56) & 255) as usize] = c7[((k0 >> 56) & 255) as usize].wrapping_add(1);
            let k1: u64 = to_radix(w[1]);
            c0[(k1 & 255) as usize] = c0[(k1 & 255) as usize].wrapping_add(1);
            c1[((k1 >> 8) & 255) as usize] = c1[((k1 >> 8) & 255) as usize].wrapping_add(1);
            c2[((k1 >> 16) & 255) as usize] = c2[((k1 >> 16) & 255) as usize].wrapping_add(1);
            c3[((k1 >> 24) & 255) as usize] = c3[((k1 >> 24) & 255) as usize].wrapping_add(1);
            c4[((k1 >> 32) & 255) as usize] = c4[((k1 >> 32) & 255) as usize].wrapping_add(1);
            c5[((k1 >> 40) & 255) as usize] = c5[((k1 >> 40) & 255) as usize].wrapping_add(1);
            c6[((k1 >> 48) & 255) as usize] = c6[((k1 >> 48) & 255) as usize].wrapping_add(1);
            c7[((k1 >> 56) & 255) as usize] = c7[((k1 >> 56) & 255) as usize].wrapping_add(1);
            let k2: u64 = to_radix(w[2]);
            c0[(k2 & 255) as usize] = c0[(k2 & 255) as usize].wrapping_add(1);
            c1[((k2 >> 8) & 255) as usize] = c1[((k2 >> 8) & 255) as usize].wrapping_add(1);
            c2[((k2 >> 16) & 255) as usize] = c2[((k2 >> 16) & 255) as usize].wrapping_add(1);
            c3[((k2 >> 24) & 255) as usize] = c3[((k2 >> 24) & 255) as usize].wrapping_add(1);
            c4[((k2 >> 32) & 255) as usize] = c4[((k2 >> 32) & 255) as usize].wrapping_add(1);
            c5[((k2 >> 40) & 255) as usize] = c5[((k2 >> 40) & 255) as usize].wrapping_add(1);
            c6[((k2 >> 48) & 255) as usize] = c6[((k2 >> 48) & 255) as usize].wrapping_add(1);
            c7[((k2 >> 56) & 255) as usize] = c7[((k2 >> 56) & 255) as usize].wrapping_add(1);
            let k3: u64 = to_radix(w[3]);
            c0[(k3 & 255) as usize] = c0[(k3 & 255) as usize].wrapping_add(1);
            c1[((k3 >> 8) & 255) as usize] = c1[((k3 >> 8) & 255) as usize].wrapping_add(1);
            c2[((k3 >> 16) & 255) as usize] = c2[((k3 >> 16) & 255) as usize].wrapping_add(1);
            c3[((k3 >> 24) & 255) as usize] = c3[((k3 >> 24) & 255) as usize].wrapping_add(1);
            c4[((k3 >> 32) & 255) as usize] = c4[((k3 >> 32) & 255) as usize].wrapping_add(1);
            c5[((k3 >> 40) & 255) as usize] = c5[((k3 >> 40) & 255) as usize].wrapping_add(1);
            c6[((k3 >> 48) & 255) as usize] = c6[((k3 >> 48) & 255) as usize].wrapping_add(1);
            c7[((k3 >> 56) & 255) as usize] = c7[((k3 >> 56) & 255) as usize].wrapping_add(1);
        }
        for i in tail_start..n {
            let k: u64 = to_radix(xs[i as usize]);
            c0[(k & 255) as usize] = c0[(k & 255) as usize].wrapping_add(1);
            c1[((k >> 8) & 255) as usize] = c1[((k >> 8) & 255) as usize].wrapping_add(1);
            c2[((k >> 16) & 255) as usize] = c2[((k >> 16) & 255) as usize].wrapping_add(1);
            c3[((k >> 24) & 255) as usize] = c3[((k >> 24) & 255) as usize].wrapping_add(1);
            c4[((k >> 32) & 255) as usize] = c4[((k >> 32) & 255) as usize].wrapping_add(1);
            c5[((k >> 40) & 255) as usize] = c5[((k >> 40) & 255) as usize].wrapping_add(1);
            c6[((k >> 48) & 255) as usize] = c6[((k >> 48) & 255) as usize].wrapping_add(1);
            c7[((k >> 56) & 255) as usize] = c7[((k >> 56) & 255) as usize].wrapping_add(1);
        }
        let mid_sc: bool = radix_scatter4_u32::<T>(
            xs, sc, &mut c0, &mut c1, &mut c2, &mut c3, first_k, 0, false, n, n32,
        );
        in_sc = radix_scatter4_u32::<T>(
            xs, sc, &mut c4, &mut c5, &mut c6, &mut c7, first_hi, 32, mid_sc, n, n32,
        );
    } else {
        in_sc = radix_scatter4_u32::<T>(
            xs, sc, &mut c0, &mut c1, &mut c2, &mut c3, first_k, 0, false, n, n32,
        );
    }
    if in_sc {
        for i in 0..n {
            xs[i as usize] = from_raw(to_raw(sc[i as usize]));
        }
    }
}

/// Below this length, scalar radix sorts run direct register-carried shift-insertion (`0` allocs).
const RADIX_INSERT_LEN: u64 = 64;

#[inline]
fn cswap_u64(a: &mut u64, b: &mut u64) {
    let lo: u64 = if *a < *b { *a } else { *b };
    let hi: u64 = if *a < *b { *b } else { *a };
    *a = lo;
    *b = hi;
}

#[inline]
fn snet8_u64(s: &mut [u64]) {
    if s.len() != 8 {
        return;
    }
    let mut v0: u64 = s[0];
    let mut v1: u64 = s[1];
    let mut v2: u64 = s[2];
    let mut v3: u64 = s[3];
    let mut v4: u64 = s[4];
    let mut v5: u64 = s[5];
    let mut v6: u64 = s[6];
    let mut v7: u64 = s[7];
    cswap_u64(&mut v0, &mut v2);
    cswap_u64(&mut v1, &mut v3);
    cswap_u64(&mut v4, &mut v6);
    cswap_u64(&mut v5, &mut v7);
    cswap_u64(&mut v0, &mut v4);
    cswap_u64(&mut v1, &mut v5);
    cswap_u64(&mut v2, &mut v6);
    cswap_u64(&mut v3, &mut v7);
    cswap_u64(&mut v0, &mut v1);
    cswap_u64(&mut v2, &mut v3);
    cswap_u64(&mut v4, &mut v5);
    cswap_u64(&mut v6, &mut v7);
    cswap_u64(&mut v2, &mut v4);
    cswap_u64(&mut v3, &mut v5);
    cswap_u64(&mut v1, &mut v4);
    cswap_u64(&mut v3, &mut v6);
    cswap_u64(&mut v1, &mut v2);
    cswap_u64(&mut v3, &mut v4);
    cswap_u64(&mut v5, &mut v6);
    s[0] = v0;
    s[1] = v1;
    s[2] = v2;
    s[3] = v3;
    s[4] = v4;
    s[5] = v5;
    s[6] = v6;
    s[7] = v7;
}

fn snet16_u64(s: &mut [u64]) {
    if s.len() != 16 {
        return;
    }
    let mut v0: u64 = s[0];
    let mut v1: u64 = s[1];
    let mut v2: u64 = s[2];
    let mut v3: u64 = s[3];
    let mut v4: u64 = s[4];
    let mut v5: u64 = s[5];
    let mut v6: u64 = s[6];
    let mut v7: u64 = s[7];
    let mut v8: u64 = s[8];
    let mut v9: u64 = s[9];
    let mut v10: u64 = s[10];
    let mut v11: u64 = s[11];
    let mut v12: u64 = s[12];
    let mut v13: u64 = s[13];
    let mut v14: u64 = s[14];
    let mut v15: u64 = s[15];
    cswap_u64(&mut v0, &mut v13);
    cswap_u64(&mut v1, &mut v12);
    cswap_u64(&mut v2, &mut v15);
    cswap_u64(&mut v3, &mut v14);
    cswap_u64(&mut v4, &mut v8);
    cswap_u64(&mut v5, &mut v6);
    cswap_u64(&mut v7, &mut v11);
    cswap_u64(&mut v9, &mut v10);
    cswap_u64(&mut v0, &mut v5);
    cswap_u64(&mut v1, &mut v7);
    cswap_u64(&mut v2, &mut v9);
    cswap_u64(&mut v3, &mut v4);
    cswap_u64(&mut v6, &mut v13);
    cswap_u64(&mut v8, &mut v14);
    cswap_u64(&mut v10, &mut v15);
    cswap_u64(&mut v11, &mut v12);
    cswap_u64(&mut v0, &mut v1);
    cswap_u64(&mut v2, &mut v3);
    cswap_u64(&mut v4, &mut v5);
    cswap_u64(&mut v6, &mut v8);
    cswap_u64(&mut v7, &mut v9);
    cswap_u64(&mut v10, &mut v11);
    cswap_u64(&mut v12, &mut v13);
    cswap_u64(&mut v14, &mut v15);
    cswap_u64(&mut v0, &mut v2);
    cswap_u64(&mut v1, &mut v3);
    cswap_u64(&mut v4, &mut v10);
    cswap_u64(&mut v5, &mut v11);
    cswap_u64(&mut v6, &mut v7);
    cswap_u64(&mut v8, &mut v9);
    cswap_u64(&mut v12, &mut v14);
    cswap_u64(&mut v13, &mut v15);
    cswap_u64(&mut v1, &mut v2);
    cswap_u64(&mut v3, &mut v12);
    cswap_u64(&mut v4, &mut v6);
    cswap_u64(&mut v5, &mut v7);
    cswap_u64(&mut v8, &mut v10);
    cswap_u64(&mut v9, &mut v11);
    cswap_u64(&mut v13, &mut v14);
    cswap_u64(&mut v1, &mut v4);
    cswap_u64(&mut v2, &mut v6);
    cswap_u64(&mut v5, &mut v8);
    cswap_u64(&mut v7, &mut v10);
    cswap_u64(&mut v9, &mut v13);
    cswap_u64(&mut v11, &mut v14);
    cswap_u64(&mut v2, &mut v4);
    cswap_u64(&mut v3, &mut v6);
    cswap_u64(&mut v9, &mut v12);
    cswap_u64(&mut v11, &mut v13);
    cswap_u64(&mut v3, &mut v5);
    cswap_u64(&mut v6, &mut v8);
    cswap_u64(&mut v7, &mut v9);
    cswap_u64(&mut v10, &mut v12);
    cswap_u64(&mut v3, &mut v4);
    cswap_u64(&mut v5, &mut v6);
    cswap_u64(&mut v7, &mut v8);
    cswap_u64(&mut v9, &mut v10);
    cswap_u64(&mut v11, &mut v12);
    cswap_u64(&mut v6, &mut v7);
    cswap_u64(&mut v8, &mut v9);
    s[0] = v0;
    s[1] = v1;
    s[2] = v2;
    s[3] = v3;
    s[4] = v4;
    s[5] = v5;
    s[6] = v6;
    s[7] = v7;
    s[8] = v8;
    s[9] = v9;
    s[10] = v10;
    s[11] = v11;
    s[12] = v12;
    s[13] = v13;
    s[14] = v14;
    s[15] = v15;
}

fn merge_u64_into(a: &[u64], b: &[u64], dst: &mut [u64]) {
    let an: u64 = a.len() as u64;
    let bn: u64 = b.len() as u64;
    if an == 0 || bn == 0 || dst.len() as u64 != an.wrapping_add(bn) {
        return;
    }
    let mut i: u64 = 0;
    let mut j: u64 = 0;
    let mut k: u64 = 0;
    let mut il: u64 = an.wrapping_sub(1);
    let mut jr: u64 = bn.wrapping_sub(1);
    let mut kr: u64 = an.wrapping_add(bn).wrapping_sub(1);
    while i < il && j < jr {
        let ai: u64 = a[i as usize];
        let bj: u64 = b[j as usize];
        let tr: u64 = if bj < ai { 1 } else { 0 };
        dst[k as usize] = if tr != 0 { bj } else { ai };
        j = j.wrapping_add(tr);
        i = i.wrapping_add(tr ^ 1);
        k = k.wrapping_add(1);
        let ail: u64 = a[il as usize];
        let bjr: u64 = b[jr as usize];
        let tl: u64 = if bjr < ail { 1 } else { 0 };
        dst[kr as usize] = if tl != 0 { ail } else { bjr };
        il = il.wrapping_sub(tl);
        jr = jr.wrapping_sub(tl ^ 1);
        kr = kr.wrapping_sub(1);
    }
    while i <= il && j <= jr {
        let ai: u64 = a[i as usize];
        let bj: u64 = b[j as usize];
        let tr: u64 = if bj < ai { 1 } else { 0 };
        dst[k as usize] = if tr != 0 { bj } else { ai };
        j = j.wrapping_add(tr);
        i = i.wrapping_add(tr ^ 1);
        k = k.wrapping_add(1);
    }
    while i <= il && k <= kr {
        dst[k as usize] = a[i as usize];
        i = i.wrapping_add(1);
        k = k.wrapping_add(1);
    }
    while j <= jr && k <= kr {
        dst[k as usize] = b[j as usize];
        j = j.wrapping_add(1);
        k = k.wrapping_add(1);
    }
}

fn radix_sort_small_64<T: RadixWord + Copy>(xs: &mut [T]) {
    let n: u64 = xs.len() as u64;
    if n < 33 || n > 64 {
        return;
    }
    if radix_finish_ordered::<T>(xs) {
        return;
    }
    let mut k: [u64; 64] = [0xffff_ffff_ffff_ffff; 64];
    let mut m: [u64; 64] = [0u64; 64];
    for i in 0..n {
        k[i as usize] = to_radix(xs[i as usize]);
    }
    snet16_u64(&mut k[..16]);
    snet16_u64(&mut k[16..32]);
    if n <= 40 {
        snet8_u64(&mut k[32..40]);
    } else {
        snet16_u64(&mut k[32..48]);
    }
    if n > 48 {
        if n <= 56 {
            snet8_u64(&mut k[48..56]);
        } else {
            snet16_u64(&mut k[48..64]);
        }
    }
    merge_u64_into(&k[..16], &k[16..32], &mut m[..32]);
    if n <= 48 {
        for i in 32..n {
            m[(i & 63) as usize] = k[(i & 63) as usize];
        }
    } else {
        merge_u64_into(&k[32..48], &k[48..n as usize], &mut m[32..n as usize]);
    }
    merge_u64_into(&m[..32], &m[32..n as usize], &mut k[..n as usize]);
    for i in 0..n {
        xs[i as usize] = from_radix(k[(i & 63) as usize]);
    }
}

/// Maximum bucket occupancy accepted by the single-pass MSD + sliding-window finish tiers;
/// skewed distributions exceeding this fall back without mutating `xs` to single-histogram LSD.
const RADIX_BUCKET_CAP: u16 = 32;

/// Branchless register-window finish from MSD-scattered `src` (`src.len == xs.len >= 3`) into `xs`.
/// `unsorted_b <= 1` copies directly (`memcpy` / SIMD XOR); `unsorted_b == 2` resolves all pairs
/// in a 1-register CMOV window; `unsorted_b > 2` streams a 2-register CMOV sorting window `[b, a]`
/// guarded by `prev3`, falling back to linear shift-back only on displacements `>= 3` (`< 0.4%`).
#[inline]
fn radix_finish_slice<T: RadixWord + Copy>(src: &[T], xs: &mut [T], unsorted_b: u16) {
    let n: u64 = xs.len() as u64;
    if (src.len() as u64) < n || n < 3 {
        return;
    }
    if unsorted_b <= 1 {
        for i in 0..n {
            xs[i as usize] = from_radix(ordered_to_radix(src[i as usize]));
        }
        return;
    }
    if unsorted_b == 2 {
        let mut a: u64 = ordered_to_radix(src[0]);
        for i in 1..n {
            let key: u64 = ordered_to_radix(src[i as usize]);
            let lo: u64 = if key < a { key } else { a };
            let hi: u64 = if key < a { a } else { key };
            xs[(i - 1) as usize] = from_radix(lo);
            a = hi;
        }
        xs[(n - 1) as usize] = from_radix(a);
        return;
    }
    let t0: u64 = ordered_to_radix(src[0]);
    let t1: u64 = ordered_to_radix(src[1]);
    let mut b: u64 = if t1 < t0 { t1 } else { t0 };
    let mut a: u64 = if t1 < t0 { t0 } else { t1 };
    let t2: u64 = ordered_to_radix(src[2]);
    let h1_2: u64 = if t2 < a { a } else { t2 };
    let l1_2: u64 = if t2 < a { t2 } else { a };
    let h2_2: u64 = if l1_2 < b { b } else { l1_2 };
    let mut prev3: u64 = if l1_2 < b { l1_2 } else { b };
    xs[0] = from_radix(prev3);
    b = h2_2;
    a = h1_2;
    for i in 3..n {
        let key: u64 = ordered_to_radix(src[i as usize]);
        let hi1: u64 = if key < a { a } else { key };
        let lo1: u64 = if key < a { key } else { a };
        let hi2: u64 = if lo1 < b { b } else { lo1 };
        let lo2: u64 = if lo1 < b { lo1 } else { b };
        if lo2 >= prev3 {
            xs[(i - 2) as usize] = from_radix(lo2);
            prev3 = lo2;
        } else {
            xs[(i - 2) as usize] = from_radix(prev3);
            let mut j: u64 = i - 3;
            while j > 0 && to_radix(xs[(j - 1) as usize]) > lo2 {
                xs[j as usize] = from_raw(to_raw(xs[(j - 1) as usize]));
                j -= 1;
            }
            xs[j as usize] = from_radix(lo2);
        }
        b = hi2;
        a = hi1;
    }
    xs[(n - 2) as usize] = from_radix(b);
    xs[(n - 1) as usize] = from_radix(a);
}

#[inline(always)]
fn radix_msd_shift(varies: u64, bits: u64) -> (u64, bool) {
    let high_bit: u64 = 63u64.wrapping_sub(varies.leading_zeros() as u64);
    let low_bit: u64 = varies.trailing_zeros() as u64;
    let exact: bool = high_bit.wrapping_add(1).wrapping_sub(low_bit) <= bits;
    (
        (if exact {
            low_bit
        } else {
            high_bit.wrapping_sub(bits.wrapping_sub(1))
        }) & 63,
        exact,
    )
}

#[inline(always)]
fn radix_msd_count_scan<T: RadixWord + Copy>(
    xs: &[T],
    sh: u64,
    exact: bool,
    nb: u64,
    c: &mut [u16],
) -> Option<u16> {
    if (c.len() as u64) < nb || nb < 4 {
        return None;
    }
    let n: u64 = xs.len() as u64;
    let mask: u64 = nb.wrapping_sub(1);
    let blocks: u64 = n >> 3;
    for blk in 0..blocks {
        let base: u64 = blk << 3;
        let w = &xs[base as usize..base.wrapping_add(8) as usize];
        let d0: u64 = to_radix(w[0]).wrapping_shr(sh as u32) & mask;
        c[d0 as usize] = c[d0 as usize].wrapping_add(1);
        let d1: u64 = to_radix(w[1]).wrapping_shr(sh as u32) & mask;
        c[d1 as usize] = c[d1 as usize].wrapping_add(1);
        let d2: u64 = to_radix(w[2]).wrapping_shr(sh as u32) & mask;
        c[d2 as usize] = c[d2 as usize].wrapping_add(1);
        let d3: u64 = to_radix(w[3]).wrapping_shr(sh as u32) & mask;
        c[d3 as usize] = c[d3 as usize].wrapping_add(1);
        let d4: u64 = to_radix(w[4]).wrapping_shr(sh as u32) & mask;
        c[d4 as usize] = c[d4 as usize].wrapping_add(1);
        let d5: u64 = to_radix(w[5]).wrapping_shr(sh as u32) & mask;
        c[d5 as usize] = c[d5 as usize].wrapping_add(1);
        let d6: u64 = to_radix(w[6]).wrapping_shr(sh as u32) & mask;
        c[d6 as usize] = c[d6 as usize].wrapping_add(1);
        let d7: u64 = to_radix(w[7]).wrapping_shr(sh as u32) & mask;
        c[d7 as usize] = c[d7 as usize].wrapping_add(1);
    }
    for i in (blocks << 3)..n {
        let d: u64 = to_radix(xs[i as usize]).wrapping_shr(sh as u32) & mask;
        c[d as usize] = c[d as usize].wrapping_add(1);
    }
    let q: u64 = nb >> 2;
    let q2: u64 = q << 1;
    let q3: u64 = q2.wrapping_add(q);
    let mut max0: u16 = 0;
    let mut max1: u16 = 0;
    let mut max2: u16 = 0;
    let mut max3: u16 = 0;
    let mut s0: u16 = 0;
    let mut s1: u16 = 0;
    let mut s2: u16 = 0;
    let mut s3: u16 = 0;
    for d in 0..q {
        let v0: u16 = c[(d & mask) as usize];
        let v1: u16 = c[(d.wrapping_add(q) & mask) as usize];
        let v2: u16 = c[(d.wrapping_add(q2) & mask) as usize];
        let v3: u16 = c[(d.wrapping_add(q3) & mask) as usize];
        if v0 > max0 {
            max0 = v0;
        }
        if v1 > max1 {
            max1 = v1;
        }
        if v2 > max2 {
            max2 = v2;
        }
        if v3 > max3 {
            max3 = v3;
        }
        c[(d & mask) as usize] = s0;
        c[(d.wrapping_add(q) & mask) as usize] = s1;
        c[(d.wrapping_add(q2) & mask) as usize] = s2;
        c[(d.wrapping_add(q3) & mask) as usize] = s3;
        s0 = s0.wrapping_add(v0);
        s1 = s1.wrapping_add(v1);
        s2 = s2.wrapping_add(v2);
        s3 = s3.wrapping_add(v3);
    }
    let m01: u16 = if max0 > max1 { max0 } else { max1 };
    let m23: u16 = if max2 > max3 { max2 } else { max3 };
    let max_b: u16 = if m01 > m23 { m01 } else { m23 };
    if !exact && max_b > RADIX_BUCKET_CAP {
        return None;
    }
    let o1: u16 = s0;
    let o2: u16 = s0.wrapping_add(s1);
    let o3: u16 = o2.wrapping_add(s2);
    for d in q..q2 {
        c[(d & mask) as usize] = c[(d & mask) as usize].wrapping_add(o1);
    }
    for d in q2..q3 {
        c[(d & mask) as usize] = c[(d & mask) as usize].wrapping_add(o2);
    }
    for d in q3..nb {
        c[(d & mask) as usize] = c[(d & mask) as usize].wrapping_add(o3);
    }
    Some(if exact { 1 } else { max_b })
}

/// `mask_tmp` is set by callers whose fixed `tmp` is a power-of-two bucket array with `n <= nb <= tmp.len`.
/// Then every exclusive-prefix scatter offset satisfies `a < n <= nb`, so `a & mask == a` proves `a < tmp.len` and skips the bounds check; any precondition violation falls back to `tmp[a]`.
#[inline(always)]
fn radix_msd_scatter_finish<T: RadixWord + Copy>(
    xs: &mut [T],
    sh: u64,
    nb: u64,
    c: &mut [u16],
    tmp: &mut [T],
    unsorted_b: u16,
    mask_tmp: bool,
) {
    let n: u64 = xs.len() as u64;
    if (c.len() as u64) < nb || (tmp.len() as u64) < n {
        return;
    }
    let mask: u64 = nb.wrapping_sub(1);
    let use_mask: bool =
        mask_tmp && nb != 0 && (nb & mask) == 0 && n <= nb && tmp.len() as u64 >= nb;
    let blocks: u64 = n >> 3;
    for blk in 0..blocks {
        let base: u64 = blk << 3;
        let w = &xs[base as usize..base.wrapping_add(8) as usize];
        let k0: u64 = to_radix(w[0]);
        let b0: u64 = k0.wrapping_shr(sh as u32) & mask;
        let a0: u64 = c[b0 as usize] as u64;
        c[b0 as usize] = a0.wrapping_add(1) as u16;
        tmp[(if use_mask { a0 & mask } else { a0 }) as usize] = ordered_from_radix(k0);
        let k1: u64 = to_radix(w[1]);
        let b1: u64 = k1.wrapping_shr(sh as u32) & mask;
        let a1: u64 = c[b1 as usize] as u64;
        c[b1 as usize] = a1.wrapping_add(1) as u16;
        tmp[(if use_mask { a1 & mask } else { a1 }) as usize] = ordered_from_radix(k1);
        let k2: u64 = to_radix(w[2]);
        let b2: u64 = k2.wrapping_shr(sh as u32) & mask;
        let a2: u64 = c[b2 as usize] as u64;
        c[b2 as usize] = a2.wrapping_add(1) as u16;
        tmp[(if use_mask { a2 & mask } else { a2 }) as usize] = ordered_from_radix(k2);
        let k3: u64 = to_radix(w[3]);
        let b3: u64 = k3.wrapping_shr(sh as u32) & mask;
        let a3: u64 = c[b3 as usize] as u64;
        c[b3 as usize] = a3.wrapping_add(1) as u16;
        tmp[(if use_mask { a3 & mask } else { a3 }) as usize] = ordered_from_radix(k3);
        let k4: u64 = to_radix(w[4]);
        let b4: u64 = k4.wrapping_shr(sh as u32) & mask;
        let a4: u64 = c[b4 as usize] as u64;
        c[b4 as usize] = a4.wrapping_add(1) as u16;
        tmp[(if use_mask { a4 & mask } else { a4 }) as usize] = ordered_from_radix(k4);
        let k5: u64 = to_radix(w[5]);
        let b5: u64 = k5.wrapping_shr(sh as u32) & mask;
        let a5: u64 = c[b5 as usize] as u64;
        c[b5 as usize] = a5.wrapping_add(1) as u16;
        tmp[(if use_mask { a5 & mask } else { a5 }) as usize] = ordered_from_radix(k5);
        let k6: u64 = to_radix(w[6]);
        let b6: u64 = k6.wrapping_shr(sh as u32) & mask;
        let a6: u64 = c[b6 as usize] as u64;
        c[b6 as usize] = a6.wrapping_add(1) as u16;
        tmp[(if use_mask { a6 & mask } else { a6 }) as usize] = ordered_from_radix(k6);
        let k7: u64 = to_radix(w[7]);
        let b7: u64 = k7.wrapping_shr(sh as u32) & mask;
        let a7: u64 = c[b7 as usize] as u64;
        c[b7 as usize] = a7.wrapping_add(1) as u16;
        tmp[(if use_mask { a7 & mask } else { a7 }) as usize] = ordered_from_radix(k7);
    }
    for i in (blocks << 3)..n {
        let k: u64 = to_radix(xs[i as usize]);
        let b: u64 = k.wrapping_shr(sh as u32) & mask;
        let a: u64 = c[b as usize] as u64;
        c[b as usize] = a.wrapping_add(1) as u16;
        tmp[(if use_mask { a & mask } else { a }) as usize] = ordered_from_radix(k);
    }
    radix_finish_slice::<T>(&tmp[..n as usize], xs, unsorted_b);
}

/// Reverses `xs` by swapping its ends inward, one pass and no allocation.
fn reverse_items<T>(xs: &mut [T]) {
    let last: u64 = xs.len() as u64;
    for i in 0..last / 2 {
        xs.swap(i as usize, (last.wrapping_sub(1).wrapping_sub(i)) as usize);
    }
}

/// Runs up to four consecutive 8-bit LSD scatter passes starting at `base_shift`, skipping any lane
/// whose entire slice shares `first_word`'s byte. Returns `true` when the active output sits in `sc`.
fn radix_scatter4_u32<T: RadixWord + Copy>(
    xs: &mut [T],
    sc: &mut [T],
    c0: &mut [u32; 256],
    c1: &mut [u32; 256],
    c2: &mut [u32; 256],
    c3: &mut [u32; 256],
    first_word: u64,
    base_shift: u64,
    start_in_sc: bool,
    n: u64,
    n32: u32,
) -> bool {
    let mut in_sc: bool = start_in_sc;
    if radix_prepare_256_u32(c0, first_word, n32) {
        if in_sc {
            radix_scatter8_u32::<T>(sc, xs, c0, base_shift, n);
        } else {
            radix_scatter8_u32::<T>(xs, sc, c0, base_shift, n);
        }
        in_sc = !in_sc;
    }
    if radix_prepare_256_u32(c1, first_word >> 8, n32) {
        if in_sc {
            radix_scatter8_u32::<T>(sc, xs, c1, base_shift.wrapping_add(8), n);
        } else {
            radix_scatter8_u32::<T>(xs, sc, c1, base_shift.wrapping_add(8), n);
        }
        in_sc = !in_sc;
    }
    if radix_prepare_256_u32(c2, first_word >> 16, n32) {
        if in_sc {
            radix_scatter8_u32::<T>(sc, xs, c2, base_shift.wrapping_add(16), n);
        } else {
            radix_scatter8_u32::<T>(xs, sc, c2, base_shift.wrapping_add(16), n);
        }
        in_sc = !in_sc;
    }
    if radix_prepare_256_u32(c3, first_word >> 24, n32) {
        if in_sc {
            radix_scatter8_u32::<T>(sc, xs, c3, base_shift.wrapping_add(24), n);
        } else {
            radix_scatter8_u32::<T>(xs, sc, c3, base_shift.wrapping_add(24), n);
        }
        in_sc = !in_sc;
    }
    in_sc
}

fn radix_prepare_256_u32(c: &mut [u32; 256], first_b: u64, n32: u32) -> bool {
    if c[(first_b & 255) as usize] == n32 {
        return false;
    }
    let mut sum: u32 = 0;
    for d in 0u64..256 {
        let v: u32 = c[(d & 255) as usize];
        c[(d & 255) as usize] = sum;
        sum = sum.wrapping_add(v);
    }
    true
}

fn radix_scatter8_u32<T: RadixWord + Copy>(
    src: &[T],
    dst: &mut [T],
    c: &mut [u32; 256],
    shift: u64,
    n: u64,
) {
    let sh: u64 = shift & 63;
    let blocks: u64 = n >> 2;
    for blk in 0..blocks {
        let base: u64 = blk << 2;
        let w = &src[base as usize..base.wrapping_add(4) as usize];
        let r0: u64 = to_raw(w[0]);
        let b0: u64 = to_radix(w[0]).wrapping_shr(sh as u32) & 255;
        let a0: u64 = c[b0 as usize] as u64;
        c[b0 as usize] = a0.wrapping_add(1) as u32;
        dst[a0 as usize] = from_raw(r0);
        let r1: u64 = to_raw(w[1]);
        let b1: u64 = to_radix(w[1]).wrapping_shr(sh as u32) & 255;
        let a1: u64 = c[b1 as usize] as u64;
        c[b1 as usize] = a1.wrapping_add(1) as u32;
        dst[a1 as usize] = from_raw(r1);
        let r2: u64 = to_raw(w[2]);
        let b2: u64 = to_radix(w[2]).wrapping_shr(sh as u32) & 255;
        let a2: u64 = c[b2 as usize] as u64;
        c[b2 as usize] = a2.wrapping_add(1) as u32;
        dst[a2 as usize] = from_raw(r2);
        let r3: u64 = to_raw(w[3]);
        let b3: u64 = to_radix(w[3]).wrapping_shr(sh as u32) & 255;
        let a3: u64 = c[b3 as usize] as u64;
        c[b3 as usize] = a3.wrapping_add(1) as u32;
        dst[a3 as usize] = from_raw(r3);
    }
    for i in (blocks << 2)..n {
        let r: u64 = to_raw(src[i as usize]);
        let b: u64 = to_radix(src[i as usize]).wrapping_shr(sh as u32) & 255;
        let a: u64 = c[b as usize] as u64;
        c[b as usize] = a.wrapping_add(1) as u32;
        dst[a as usize] = from_raw(r);
    }
}

/// Zero-allocation in-place 6-bit (64-bucket) buffered block-wise MSD radix sort over
/// `base[lo..hi]` (`hi <= u32.MAX`). 64 buckets fit in a 64-entry L1 dTLB and keep only
/// `end: [u32; 64]` (256 B) live across recursion (<= 11 levels); once a bucket drops to
/// `<= 4096` items, the same shared 32 KiB stack buffer finishes via 8-bit MSD ([[sort_u64_msd_buf]]).
fn sort_u64_msd_inplace(base: &mut [u64], lo: u64, hi: u64, rem_bits: u64, tmp: &mut [u64; 4096]) {
    let n: u64 = hi.wrapping_sub(lo);
    if n <= 32 {
        sort_u64_ins_raw(base, lo, hi);
        return;
    }
    if n <= 4096 {
        sort_u64_msd_buf(base, lo, hi, rem_bits, &mut tmp[..]);
        return;
    }
    let mut rb: u64 = rem_bits;
    let mut end: [u32; 64] = [0u32; 64];
    loop {
        if rb == 0 {
            return;
        }
        let s: u64 = if rb >= 6 { rb.wrapping_sub(6) } else { 0 };
        let rc: u64 = sort_u64_ips64_step(base, lo, hi, s, tmp, &mut end);
        if rc == 0 {
            return;
        }
        if rc <= 64 && rc < rb {
            rb = rc;
            continue;
        }
        if s == 0 {
            return;
        }
        let mut b_lo: u64 = lo;
        for b in 0u64..64 {
            let b_hi: u64 = end[b as usize] as u64;
            if b_hi.wrapping_sub(b_lo) > 1 {
                sort_u64_msd_inplace(base, b_lo, b_hi, s, tmp);
            }
            b_lo = b_hi;
        }
        return;
    }
}

#[inline]
fn sort_u64_ins_raw(base: &mut [u64], lo: u64, hi: u64) {
    let run = &mut base[lo as usize..hi as usize];
    for i in 1..run.len() {
        let v = run[i];
        let prev = run[i - 1];
        if v < prev {
            run[i] = prev;
            let mut j = i - 1;
            while j > 0 {
                let p = run[j - 1];
                if v < p {
                    run[j] = p;
                    j -= 1;
                } else {
                    break;
                }
            }
            run[j] = v;
        }
    }
}

/// 8-bit MSD radix scatter over `base[lo..hi]` (`hi - lo <= 4096`) reusing caller's single stack
/// buffer starting at `tbase` (at least `hi - lo` writable `u64` slots; caller keeps it live).
/// `rem_bits` (`1..=64`) is the count of unsorted low bits.
fn sort_u64_msd_buf(base: &mut [u64], lo: u64, hi: u64, rem_bits: u64, tbase: &mut [u64]) {
    let n: u64 = hi.wrapping_sub(lo);
    if n <= 32 {
        sort_u64_ins_raw(base, lo, hi);
        return;
    }
    let mut rb: u64 = rem_bits;
    let mut cnt: [u16; 256] = [0u16; 256];
    let mut zeroed: bool = true;
    let mut s: u64;
    loop {
        if rb == 0 {
            return;
        }
        s = if rb >= 8 { rb.wrapping_sub(8) } else { 0 };
        if !zeroed {
            for b in 0u64..256 {
                cnt[b as usize] = 0;
            }
        }
        zeroed = false;
        let v0: u64 = at(base, lo << 3u64);
        let d0: u64 = v0.wrapping_shr(s as u32) & 255;
        for &v in &base[lo as usize..hi as usize] {
            let d: u64 = v.wrapping_shr(s as u32) & 255;
            cnt[d as usize] = cnt[d as usize].wrapping_add(1);
        }
        if cnt[d0 as usize] as u64 != n {
            break;
        }
        let mut diff: u64 = 0;
        for &v in &base[lo as usize..hi as usize] {
            diff |= v ^ v0;
        }
        if diff == 0 {
            return;
        }
        // Bits >= rb are already equal and cur/cnt[d0] == n cleared bits s..rb, so the top differing bit is < s.
        rb = 64u64.wrapping_sub(diff.leading_zeros() as u64);
    }
    let mut pos: [u16; 256] = [0u16; 256];
    let mut sum: u16 = 0;
    for b in 0u64..256 {
        pos[b as usize] = sum;
        sum = sum.wrapping_add(cnt[b as usize]);
    }
    for &v in &base[lo as usize..hi as usize] {
        let d: u64 = v.wrapping_shr(s as u32) & 255;
        let p: u16 = pos[d as usize];
        pos[d as usize] = p.wrapping_add(1);
        put(tbase, (p as u64) << 3u64, v);
    }
    base[lo as usize..hi as usize].copy_from_slice(&tbase[..n as usize]);
    if s == 0 {
        return;
    }
    let mut off: u64 = 0;
    for b in 0u64..256 {
        let c: u64 = cnt[b as usize] as u64;
        if c > 1 {
            if c <= 32 {
                sort_u64_ins_raw(
                    base,
                    lo.wrapping_add(off),
                    lo.wrapping_add(off).wrapping_add(c),
                );
            } else {
                sort_u64_msd_buf(
                    base,
                    lo.wrapping_add(off),
                    lo.wrapping_add(off).wrapping_add(c),
                    s,
                    tbase,
                );
            }
        }
        off = off.wrapping_add(c);
    }
}

/// Single 6-bit (64-bucket), 64-item-block buffered in-place MSD radix partition over
/// `base[lo..hi]` (`hi - lo > 4096`, `hi <= u32.MAX`), reusing the caller's 32 KiB `tmp` buffer
/// (zero heap allocations). Returns `0` when all items are equal, `1..=64` as the next `rem_bits`
/// when all items share digit `s`, or `65` once partitioned with exclusive ends in `out_end`.
fn sort_u64_ips64_step(
    base: &mut [u64],
    lo: u64,
    hi: u64,
    s: u64,
    tmp: &mut [u64; 4096],
    out_end: &mut [u32; 64],
) -> u64 {
    let n: u64 = hi.wrapping_sub(lo);
    let v0: u64 = at(base, lo << 3u64);
    let d0: u64 = v0.wrapping_shr(s as u32) & 63;
    let mut all_same: bool = true;
    let slim: u64 = lo.wrapping_add(64);
    for i in lo.wrapping_add(1)..slim {
        if (at(base, i << 3u64).wrapping_shr(s as u32) & 63) != d0 {
            all_same = false;
            break;
        }
    }
    if all_same {
        let mut diff: u64 = 0;
        for i in lo..hi {
            diff |= at(base, i << 3u64) ^ v0;
        }
        if diff == 0 {
            return 0;
        }
        // Caller guarantees bits >= rem_bits are equal, so next_rb <= s skips all constant high bits.
        let next_rb: u64 = 64u64.wrapping_sub(diff.leading_zeros() as u64);
        if next_rb <= s {
            return next_rb;
        }
    }
    let tbase: &mut [u64; 4096] = tmp;
    let mut fill: [u8; 64] = [0u8; 64];
    let mut cur: [u32; 64] = [0u32; 64];
    let mut wblk: u64 = 0;
    // 1. Classify into 64-item (512 B) buffers in `tmp`; flush full blocks linearly behind `i`.
    // Invariant on flush: (wblk + 1) * 64 <= (i - lo) + 1, so only already-read slots are written.
    // 1. Classify into 64-item (512 B) buffers in `tmp`; flush full blocks linearly behind `i`.
    // Invariant on flush: (wblk + 1) * 64 <= (i - lo) + 1, so only already-read slots are written.
    for i in lo..hi {
        let v: u64 = base[i as usize];
        let b: u64 = v.wrapping_shr(s as u32) & 63;
        let f: u64 = fill[b as usize] as u64;
        let boff: u64 = b << 9u64;
        tbase[((b << 6 | f) & 4095) as usize] = v;
        let nf: u64 = f.wrapping_add(1);
        if nf == 64 {
            let dst: u64 = lo.wrapping_add(wblk << 6u64) << 3u64;
            let (to, from) = ((dst >> 3) as usize, (boff >> 3) as usize);
            base[to..to + 64].copy_from_slice(&tbase[from..from + 64]);
            wblk = wblk.wrapping_add(1);
            cur[b as usize] = cur[b as usize].wrapping_add(1);
            fill[b as usize] = 0;
        } else {
            fill[b as usize] = nf as u8;
        }
    }
    let mut bend: [u32; 64] = [0u32; 64];
    let mut bsum: u32 = 0;
    for b in 0u64..64 {
        let c: u32 = cur[b as usize];
        cur[b as usize] = bsum;
        bsum = bsum.wrapping_add(c);
        bend[b as usize] = bsum;
    }
    // 2. Permute whole 64-item blocks into contiguous bucket ranges via in-place cycle walks.
    let mut swap: [u64; 64] = [0u64; 64];
    for b in 0u64..64 {
        let lim: u32 = bend[b as usize];
        while cur[b as usize] < lim {
            let poff: u64 = lo.wrapping_add((cur[b as usize] as u64) << 6u64) << 3u64;
            let mut dst_b: u64 = at(base, poff).wrapping_shr(s as u32) & 63;
            if dst_b != b {
                let block = (poff >> 3) as usize;
                swap.copy_from_slice(&base[block..block + 64]);
                loop {
                    let dblk: u64 = cur[dst_b as usize] as u64;
                    cur[dst_b as usize] = cur[dst_b as usize].wrapping_add(1);
                    let doff: u64 = lo.wrapping_add(dblk << 6u64) << 3u64;
                    let nxt_b: u64 = at(base, doff).wrapping_shr(s as u32) & 63;
                    let d = (doff >> 3) as usize;
                    base[d..d + 64].swap_with_slice(&mut swap);
                    dst_b = nxt_b;
                    if dst_b == b {
                        break;
                    }
                }
                base[block..block + 64].copy_from_slice(&swap);
            }
            cur[b as usize] = cur[b as usize].wrapping_add(1);
        }
    }
    // 3. Sweep buckets right-to-left: emit each bucket's partial tail from `tmp` and move only
    // `min(blen, shift)` leading items into the trailing gap (disjoint, order-preserving not needed).
    // 3. Sweep buckets right-to-left: emit each bucket's partial tail from `tmp` and move only
    // `min(blen, shift)` leading items into the trailing gap (disjoint, order-preserving not needed).
    let mut rem_fill: u64 = n.wrapping_sub(wblk << 6u64);
    let mut bb: u64 = 64;
    while bb > 0 {
        bb = bb.wrapping_sub(1);
        let f: u64 = fill[bb as usize] as u64;
        let shift: u64 = rem_fill.wrapping_sub(f);
        let e_idx: u64 = (bend[bb as usize] as u64) << 6u64;
        let s_idx: u64 = if bb == 0 {
            0
        } else {
            (bend[bb.wrapping_sub(1) as usize] as u64) << 6u64
        };
        let blen: u64 = e_idx.wrapping_sub(s_idx);
        out_end[bb as usize] = lo.wrapping_add(e_idx).wrapping_add(shift).wrapping_add(f) as u32;
        let boff: u64 = bb << 9u64;
        let fdst: u64 = lo.wrapping_add(e_idx).wrapping_add(shift) << 3u64;
        let (to, from, len) = ((fdst >> 3) as usize, (boff >> 3) as usize, f as usize);
        base[to..to + len].copy_from_slice(&tbase[from..from + len]);
        let m: u64 = if blen < shift { blen } else { shift };
        let msrc: u64 = lo.wrapping_add(s_idx) << 3u64;
        let mdst: u64 = lo.wrapping_add(e_idx).wrapping_add(shift).wrapping_sub(m) << 3u64;
        let (from, to) = ((msrc >> 3) as usize, (mdst >> 3) as usize);
        base.copy_within(from..from + m as usize, to);
        rem_fill = shift;
    }
    65
}

#[cfg(test)]
mod tests {
    use super::*;

    fn check(v: &[u64]) {
        let mut want = v.to_vec();
        want.sort_unstable();
        let mut got = v.to_vec();
        sort_u64(&mut got);
        assert!(got == want, "sort_u64 of {}", v.len());
        let mut got = v.to_vec();
        sort_unstable_u64(&mut got);
        assert!(got == want, "sort_unstable_u64 of {}", v.len());
        let signed: Vec<i64> = v.iter().map(|&x| x as i64).collect();
        let mut want = signed.clone();
        want.sort_unstable();
        let mut got = signed;
        sort_i64(&mut got);
        assert!(got == want, "sort_i64 of {}", v.len());
    }

    #[test]
    fn all_lengths_and_shapes_are_sorted_as_rust_sorts_them() {
        let mut x = 7u64;
        let mut next = || {
            x = x
                .wrapping_mul(6_364_136_223_846_793_005)
                .wrapping_add(1_442_695_040_888_963_407);
            x ^ (x >> 29)
        };
        let lengths = (0..=130).chain([
            255, 256, 257, 511, 512, 513, 1023, 1024, 1025, 4095, 4096, 4097, 9000, 16384, 16385,
            40_000,
        ]);
        for n in lengths {
            let random: Vec<u64> = (0..n).map(|_| next()).collect();
            check(&random);
            for shift in [1, 20, 33, 48, 56, 60, 63] {
                check(&random.iter().map(|v| v >> shift).collect::<Vec<_>>());
                check(&random.iter().map(|v| v << shift).collect::<Vec<_>>());
            }
            // Many equal keys, keys that differ only at one end, and one crowded bucket.
            check(&random.iter().map(|v| (v & 3) << 40 | 5).collect::<Vec<_>>());
            check(
                &random
                    .iter()
                    .map(|v| if v & 7 == 0 { *v } else { v & 0xffff })
                    .collect::<Vec<_>>(),
            );
            let mut sorted = random.clone();
            sorted.sort_unstable();
            check(&sorted);
            for _ in 0..3 {
                if n > 1 {
                    let (i, j) = (next() as usize % n, next() as usize % n);
                    sorted.swap(i, j);
                    check(&sorted);
                }
            }
            sorted.reverse();
            check(&sorted);
        }
    }
}
