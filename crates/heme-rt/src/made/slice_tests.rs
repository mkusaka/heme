//! Translated from `std.slice_tests`.
pub use crate::made::types::*;
use crate::*;
use std::sync::{Arc, Mutex};

// std/slice_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn fill_0<T: Clone>(xs: &mut [T], x: &T) {
    let _budget = AllocBudget::new(0);
    xs.fill(x.clone());
}

// std/slice_tests.blood
#[cfg(test)]
// ── Budget wrappers ──────────────────────────────────────────────────────────────────────────────
#[cfg(test)]
pub(crate) fn swap_0<T>(xs: &mut [T], i: u64, j: u64) {
    let _budget = AllocBudget::new(0);
    assert!(i < xs.len() as u64 && j < xs.len() as u64);
    xs.swap(i as usize, j as usize);
}

// std/slice_tests.blood
#[cfg(test)]
// ── Shared helpers and independent reference oracle ──────────────────────────────────────────────
#[cfg(test)]
pub(crate) fn word(t: &mut Tape) -> u64 {
    t.uint_span(0, u64::MAX)
}

// std/slice_tests.blood
#[cfg(test)]
/// Unaligned `copy_bytes` cases `(dst_len, dst_lo, dst_hi, src_lo, src_hi, want, sentinel)`,
/// `copy_within` no-op/self `(at, from, count)` cases, `sort_by`/`run`/`non-transitive` case
/// tables, plus invalid `(len, a, m, b)` `rotate` and `(len, at, from, count)` `copy_within` traps.
#[cfg(test)]
pub const COPY_SUB_CASES: [(u64, u64, u64, u64, u64, u64, u8); 3] = [
    (96, 5, 50, 3, 40, 37, 0xAA),
    (72, 7, 40, 1, 100, 33, 0x5C),
    (80, 3, 70, 5, 69, 64, 0x33),
];

// std/slice_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn copy_bytes_0(dst: &mut [u8], src: &[u8]) -> u64 {
    let _budget = AllocBudget::new(0);
    copy_into(dst, src)
}

// std/slice_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn copy_from_0<T: Copy>(dst: &mut [T], src: &[T]) -> u64 {
    let _budget = AllocBudget::new(0);
    rt::slice::copy_from(dst, src)
}

// std/slice_tests.blood
#[cfg(test)]
#[cfg(test)]
pub const COPY_WITHIN_NOOP_CASES: [(u64, u64, u64); 5] =
    [(1, 1, 4), (0, 0, 0), (5, 0, 0), (0, 5, 0), (5, 5, 0)];

// std/slice_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn check_cw_u64(n: u64, at: u64, from: u64, cnt: u64) {
    let o = (0..n).map(|i| (i + 10) * 100).collect::<Vec<_>>();
    let mut g = rt::clone_vec(&o);
    {
        let s = &mut g[..n as usize];
        rt::slice_tests::copy_within_0(s, at, from, cnt);
    }
    for i in 0..n {
        let want = if i >= at && i < at + cnt {
            o[(from + (i - at)) as usize]
        } else {
            o[i as usize]
        };
        if g[i as usize] != want {
            panic!(
                "{}",
                rt::text(&[
                    &"cw(", &n, &",", &at, &",", &from, &",", &cnt, &")[", &i, &"]"
                ])
            );
        }
    }
}

// std/slice_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn copy_within_0<T: Copy>(xs: &mut [T], at: u64, from: u64, count: u64) {
    let _budget = AllocBudget::new(0);
    assert!(
        at <= xs.len() as u64
            && count <= xs.len() as u64 - at
            && from <= xs.len() as u64
            && count <= xs.len() as u64 - from
    );
    copy_within(xs, at, from, count);
}

// std/slice_tests.blood
#[cfg(test)]
#[cfg(test)]
pub const ROTATE_CASES: [(u64, u64, u64, u64); 8] = [
    (0, 0, 0, 0),
    (1, 0, 1, 1),
    (8, 2, 5, 7),
    (8, 8, 8, 8),
    (40, 0, 13, 40),
    (64, 0, 32, 64),
    (64, 0, 33, 64),
    (4096, 0, 1365, 4096),
];

// std/slice_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn check_rot_u64(n: u64, a: u64, m: u64, b: u64) {
    let mut got = (0..n).map(|i| i).collect::<Vec<_>>();
    {
        let s = &mut got[..n as usize];
        rt::slice_tests::rotate_0(s, a, m, b);
    }
    for i in 0..n {
        let want = if i >= a && i < b {
            a + ((i - a) + (m - a)) % (b - a)
        } else {
            i
        };
        if got[i as usize] != want {
            panic!(
                "{}",
                rt::text(&[
                    &"rot(",
                    &n,
                    &",",
                    &a,
                    &",",
                    &m,
                    &",",
                    &b,
                    &")[",
                    &i,
                    &"]=",
                    &got[i as usize],
                    &" != ",
                    &want
                ])
            );
        }
    }
}

// std/slice_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn rotate_0<T>(xs: &mut [T], a: u64, m: u64, b: u64) {
    let _budget = AllocBudget::new(0);
    assert!(a <= m && m <= b && b <= xs.len() as u64);
    rt::slice::rotate(xs, a, m, b);
}

// std/slice_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn chunks_mut_0(xs: &mut [u64], k: u64, want_chunks: u64, want_last: u64) -> ChunkProbe {
    let _budget = AllocBudget::new(0);
    assert!(k > 0);
    let mut seen = 0u64;
    let mut order_ok = true;
    let mut len_ok = true;
    rt::slice::chunks_mut_each(xs, k, |idx, ch| {
        if idx != seen {
            order_ok = false;
        }
        let want = if idx + 1 == want_chunks { want_last } else { k };
        if ch.len() as u64 != want {
            len_ok = false;
        }
        seen += 1;
        for j in 0..ch.len() as u64 {
            ch[j as usize] = ch[j as usize] + idx * 100 + j;
        }
    });
    ChunkProbe {
        order_ok,
        len_ok,
        seen,
    }
}

// std/slice_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn found_str(xs: &[Str], w: &str) -> Option<u64> {
    rt::slice::binary_search_by(xs, |x| -> Result<_, std::convert::Infallible> {
        Ok(x.as_str().cmp(w))
    })
    .ok()
}

// std/slice_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn found_u64(xs: &[u64], x: u64) -> Option<u64> {
    rt::slice::binary_search_by(xs, |&y| -> Result<_, std::convert::Infallible> {
        Ok(y.cmp(&x))
    })
    .ok()
}

// std/slice_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn wrap_search_probe() -> SearchProbe {
    let xs: [u64; 5] = [1, 2, 4, 8, 16];
    let p1 = rt::sure(rt::slice::partition_point(
        &xs,
        |&x| -> Result<_, std::convert::Infallible> { Ok(x < 3) },
    ));
    let p2 = rt::sure(rt::slice::partition_point(
        &xs,
        |&x| -> Result<_, std::convert::Infallible> { Ok(x < 99) },
    ));
    let hit = rt::slice::binary_search_by(&xs, |&x| -> Result<_, std::convert::Infallible> {
        Ok(x.cmp(&8))
    })
    .ok();
    let miss = rt::slice::binary_search_by(&xs, |&x| -> Result<_, std::convert::Infallible> {
        Ok(x.cmp(&5))
    })
    .ok();
    SearchProbe { p1, p2, hit, miss }
}

// std/slice_tests.blood
#[cfg(test)]
/// Independent bottom-up stable merge sort sharing no code with `std.slice`.
#[cfg(test)]
pub(crate) fn ref_sort<T: Ord + Clone>(xs: &[T]) -> Vec<T> {
    let n = xs.len() as u64;
    let mut cur = (0..n).map(|i| xs[i as usize].clone()).collect::<Vec<_>>();
    if n < 2 {
        return cur;
    }
    let mut aux = (0..n).map(|i| cur[i as usize].clone()).collect::<Vec<_>>();
    let mut w = 1u64;
    while w < n {
        let mut lo = 0u64;
        while lo < n {
            let mid = (lo + w).min(n);
            let hi = (lo + w * 2).min(n);
            let mut i = lo;
            let mut j = mid;
            let mut k = lo;
            while i < mid && j < hi {
                if !matches!(cur[j as usize].cmp(&cur[i as usize]), Ordering::Less) {
                    aux[k as usize] = cur[i as usize].clone();
                    i += 1;
                } else {
                    aux[k as usize] = cur[j as usize].clone();
                    j += 1;
                }
                k += 1;
            }
            while i < mid {
                aux[k as usize] = cur[i as usize].clone();
                i += 1;
                k += 1;
            }
            while j < hi {
                aux[k as usize] = cur[j as usize].clone();
                j += 1;
                k += 1;
            }
            lo = hi;
        }
        std::mem::swap(&mut cur, &mut aux);
        w *= 2;
    }
    cur
}

// std/slice_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn find_by_str_hash(m: &Map<Vec<u8>, u64>, s: &str, b: &[u8]) -> Result<u64, NotFound> {
    m.find(rt::Hash::hash(s), |v| v == b)
}

// std/slice_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn hash_via_trait<K: rt::Hash + ?Sized>(k: &K) -> u64 {
    rt::Hash::hash(k)
}

// std/slice_tests.blood
#[cfg(test)]
#[cfg(test)]
pub const HASH_WORD_LENS: [u64; 19] = [
    0, 1, 2, 3, 4, 7, 8, 15, 16, 17, 23, 24, 25, 31, 32, 33, 63, 64, 65,
];

// std/slice_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn lin_drop(tok: LinTok) -> u64 {
    let LinTok { id } = tok;
    id
}

// std/slice_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn lin_swap_rotate(s: &mut [LinTok]) {
    s.swap(0, 3);
    assert_eq!(s[0].id, 40);
    assert_eq!(s[3].id, 10);
    s.swap(0, 3);
    rt::slice::rotate(s, 0, 1, 4);
    assert_eq!(s[0].id, 20);
    assert_eq!(s[1].id, 30);
    assert_eq!(s[2].id, 40);
    assert_eq!(s[3].id, 10);
}

// std/slice_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn lin_vec(a: u64, b: u64, c: u64, d: u64) -> Vec<LinTok> {
    let mut v: Vec<LinTok> = Vec::with_capacity(4);
    v.push(LinTok { id: a });
    v.push(LinTok { id: b });
    v.push(LinTok { id: c });
    v.push(LinTok { id: d });
    v
}

// std/slice_tests.blood
#[cfg(test)]
#[cfg(test)]
pub const RAND_WIDE: [RandShape; 3] = [RandShape::Bits, RandShape::Pick3, RandShape::Word];

// std/slice_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn check_stable_pair64_rand(n: u64, shape: RandShape, t: &mut Tape) {
    let mut st = rt::slice_tests::sub_tape(t);
    let mut v = (0..n)
        .map(|i| Pair64 {
            key: rt::slice_tests::gen_rand_key(shape, &mut st),
            tag: i,
        })
        .collect::<Vec<_>>();
    rt::slice_tests::sort_vec(
        &mut v,
        (if n <= 256 {
            AllocMode::ZeroAlloc
        } else {
            AllocMode::AtMostOne
        }),
    );
    rt::slice_tests::assert_pairs_stable(&v, &rt::text(&[&"pair64 n=", &n, &" s=", &shape]));
}

// std/slice_tests.blood
#[cfg(test)]
#[cfg(test)]
pub const PAIR_BOUNDARY_SIZES: [u64; 4] = [16383, 16384, 16385, 16896];

// std/slice_tests.blood
#[cfg(test)]
#[cfg(test)]
pub const PAIR_LARGE_SIZES: [u64; 2] = [4096, 65536];

// std/slice_tests.blood
#[cfg(test)]
#[cfg(test)]
pub const WIDE64_RAND_MODES: [Wide64RandMode; 2] = [Wide64RandMode::Pick128, Wide64RandMode::Pick4];

// std/slice_tests.blood
#[cfg(test)]
#[cfg(test)]
pub const WIDE64_STABLE_SIZES: [u64; 7] = [257, 258, 259, 511, 512, 513, 1025];

// std/slice_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn check_wide64_stable(ws: &mut Vec<Wide64>, label: &str) {
    rt::slice_tests::sort_vec(ws, AllocMode::ExactOne);
    let n = ws.len() as u64;
    let ks = (0..n).map(|i| ws[i as usize].key).collect::<Vec<_>>();
    let ts = (0..n).map(|i| ws[i as usize].tag).collect::<Vec<_>>();
    rt::slice_tests::assert_stable_kt(&ks, &ts, label);
    for i in 0..n {
        let g = ws[i as usize].tag;
        for p in 0u64..6 {
            assert_eq!(ws[i as usize].pad[p as usize], g + p);
        }
    }
}

// std/slice_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn sub_tape(t: &mut Tape) -> Tape {
    Tape::fresh(rt::slice_tests::word(t))
}

// std/slice_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn wide64_pad(i: u64) -> [u64; 6] {
    [i, i + 1, i + 2, i + 3, i + 4, i + 5]
}

// std/slice_tests.blood
#[cfg(test)]
#[cfg(test)]
pub const ADV_SHAPES: [AdvShape; 6] = [
    AdvShape::Asc,
    AdvShape::Desc,
    AdvShape::Const,
    AdvShape::OrganPipe,
    AdvShape::AntiQsort,
    AdvShape::TwoExtremes,
];

// std/slice_tests.blood
#[cfg(test)]
#[cfg(test)]
pub const DET_1K: [DetShape; 4] = [
    DetShape::Asc,
    DetShape::Desc,
    DetShape::Const,
    DetShape::OrganPipe,
];

// std/slice_tests.blood
#[cfg(test)]
#[cfg(test)]
pub const DET_UNSTABLE: [DetShape; 2] = [DetShape::Mod7, DetShape::OrganPipe];

// std/slice_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn assert_eq_vec<T: PartialEq>(got: &[T], want: &Vec<T>, label: &str) {
    if got.len() != want.len() {
        panic!(
            "{}",
            rt::text(&[
                &label,
                &": len ",
                &(got.len() as u64),
                &" != ",
                &(want.len() as u64)
            ])
        );
    }
    for i in 0..got.len() as u64 {
        if !(got[i as usize] == want[i as usize]) {
            panic!("{}", rt::text(&[&label, &": mismatch at ", &i]));
        }
    }
}

// std/slice_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn check_u_matches<T: Ord + PartialEq + Clone>(v: &mut Vec<T>, label: &str) {
    let want = rt::slice_tests::ref_sort(v);
    rt::slice_tests::sort_unstable_vec(v);
    rt::slice_tests::assert_eq_vec(v, &want, label);
}

// std/slice_tests.blood
#[cfg(test)]
/// Generates one key at index `i` of `n` for deterministic distribution shapes.
#[cfg(test)]
pub(crate) fn gen_det_key(shape: DetShape, n: u64, i: u64) -> u64 {
    assert!(i < n);
    match shape {
        DetShape::Asc => i,
        DetShape::Desc => n - 1 - i,
        DetShape::Const => 7,
        DetShape::OrganPipe => {
            if i < n / 2 {
                i
            } else {
                n - i
            }
        }
        DetShape::Sawtooth => i % (if n >= 16 { n >> 3 } else { 4 }),
        DetShape::DescQuads => (n - 1 - i) >> 2,
        DetShape::ZipEnds => {
            if (i & 1) == 0 {
                i >> 1
            } else {
                (n - 1) - (i >> 1)
            }
        }
        DetShape::SwappedBlocks => (((i >> 3) ^ 1) << 3) + (i & 7),
        DetShape::Mod7 => i % 7,
    }
}

// std/slice_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn run_vec<T>(v: &mut Vec<T>, mode: AllocMode, mut f: impl FnMut(&mut [T])) {
    let n = v.len() as u64;
    let s = &mut v[..n as usize];
    rt::slice_tests::run_slice(s, mode, &mut f);
}

// std/slice_tests.blood
#[cfg(test)]
#[cfg(test)]
pub const RAND_UNSTABLE: [RandShape; 2] = [RandShape::Word, RandShape::Pick5];

// std/slice_tests.blood
#[cfg(test)]
/// Draws one key from `t` for randomized distribution shapes.
#[cfg(test)]
pub(crate) fn gen_rand_key(shape: RandShape, t: &mut Tape) -> u64 {
    match shape {
        RandShape::Bits => {
            if t.bool() {
                1
            } else {
                0
            }
        }
        RandShape::Pick3 => t.pick(3),
        RandShape::Pick4 => t.pick(4),
        RandShape::Pick5 => t.pick(5),
        RandShape::Pick64K => t.pick(0x1_0000),
        RandShape::Word => rt::slice_tests::word(t),
    }
}

// std/slice_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn assert_perm(tags: &[u64], n: u64, label: &str) {
    if tags.len() as u64 != n {
        panic!(
            "{}",
            rt::text(&[&label, &": tag len ", &(tags.len() as u64), &" != ", &n])
        );
    }
    let mut seen: Vec<u8> = vec![0; n as usize];
    for i in 0..n {
        let g = tags[i as usize];
        if g >= n || seen[g as usize] != 0 {
            panic!("{}", rt::text(&[&label, &": bad tag ", &g, &" at ", &i]));
        }
        seen[g as usize] = 1;
    }
}

// std/slice_tests.blood
#[cfg(test)]
#[cfg(test)]
pub const STR_DOMAINS: [KeyDomain; 4] = [
    KeyDomain::Pick2,
    KeyDomain::Pick8,
    KeyDomain::Pick64,
    KeyDomain::Full,
];

// std/slice_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn draw_key(domain: KeyDomain, t: &mut Tape) -> u64 {
    match domain {
        KeyDomain::Pick2 => t.pick(2),
        KeyDomain::Pick3 => t.pick(3),
        KeyDomain::Pick8 => t.pick(8),
        KeyDomain::Pick16 => t.pick(16),
        KeyDomain::Pick64 => t.pick(64),
        KeyDomain::Full => rt::slice_tests::word(t),
    }
}

// std/slice_tests.blood
#[cfg(test)]
#[cfg(test)]
pub const BULK_SHAPES: [BulkShape; 2] = [BulkShape::Full, BulkShape::Mod1000];

// std/slice_tests.blood
#[cfg(test)]
#[cfg(test)]
pub const SMALL_NET_SIZES: [u64; 26] = [
    0, 1, 2, 3, 4, 8, 9, 16, 17, 24, 25, 32, 33, 40, 41, 48, 49, 56, 57, 63, 64, 65, 128, 255, 256,
    257,
];

// std/slice_tests.blood
#[cfg(test)]
#[cfg(test)]
pub const U64_DET_MODES: [U64DetMode; 8] = [
    U64DetMode::Asc,
    U64DetMode::Desc,
    U64DetMode::DescTriples,
    U64DetMode::Const,
    U64DetMode::AltExtremes,
    U64DetMode::DescHighPairs,
    U64DetMode::ClusteredHigh,
    U64DetMode::MidMaxOutlier,
];

// std/slice_tests.blood
#[cfg(test)]
#[cfg(test)]
pub const U64_RADIX_SIZES: [u64; 26] = [
    0, 1, 2, 3, 4, 7, 15, 31, 63, 64, 65, 128, 255, 256, 257, 512, 1023, 1024, 1025, 2048, 4095,
    4096, 4097, 8192, 16384, 16385,
];

// std/slice_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn run_slice<T>(xs: &mut [T], mode: AllocMode, mut f: impl FnMut(&mut [T])) {
    match mode {
        AllocMode::ZeroAlloc => rt::slice_tests::budget_slice_0(xs, &mut f),
        AllocMode::AtMostOne => rt::slice_tests::budget_slice_1(xs, &mut f),
        AllocMode::ExactOne => {
            let h0 = heap_allocs();
            rt::slice_tests::budget_slice_1(xs, &mut f);
            assert_eq!(heap_allocs(), h0 + 1);
        }
    }
}

// std/slice_tests.blood
#[cfg(test)]
#[cfg(test)]
pub const U64_RAND_MODES: [U64RandMode; 4] = [
    U64RandMode::Pick17,
    U64RandMode::HiPrefix8,
    U64RandMode::HiPrefix32,
    U64RandMode::Full,
];

// std/slice_tests.blood
#[cfg(test)]
#[cfg(test)]
pub const TO_VEC_CONST_BYTES: [u8; 7] = [11, 22, 33, 44, 55, 66, 77];

// std/slice_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn assert_pairs_stable(xs: &[Pair64], label: &str) {
    let n = xs.len() as u64;
    let mut seen: Vec<u8> = vec![0; n as usize];
    for i in 0..n {
        let g = xs[i as usize].tag;
        if g >= n || seen[g as usize] != 0 {
            panic!("{}", rt::text(&[&label, &": bad tag ", &g, &" at ", &i]));
        }
        seen[g as usize] = 1;
        if i > 0
            && !(xs[(i - 1) as usize].key < xs[i as usize].key
                || (xs[(i - 1) as usize].key == xs[i as usize].key && xs[(i - 1) as usize].tag < g))
        {
            panic!("{}", rt::text(&[&label, &": stability broken at ", &i]));
        }
    }
}

// std/slice_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn sort_vec<T: Ord>(v: &mut Vec<T>, mode: AllocMode) {
    rt::slice_tests::run_vec(v, mode, |s| s.sort());
}

// std/slice_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn assert_stable_kt(keys: &[u64], tags: &[u64], label: &str) {
    rt::slice_tests::assert_perm(tags, keys.len() as u64, label);
    for i in 1..keys.len() as u64 {
        if !(keys[(i - 1) as usize] < keys[i as usize]
            || (keys[(i - 1) as usize] == keys[i as usize]
                && tags[(i - 1) as usize] < tags[i as usize]))
        {
            panic!("{}", rt::text(&[&label, &": stability broken at ", &i]));
        }
    }
}

// std/slice_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn sort_unstable_vec<T: Ord>(v: &mut Vec<T>) {
    rt::slice_tests::run_vec(v, AllocMode::ZeroAlloc, |s| s.sort_unstable());
}

// std/slice_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn budget_slice_0<T>(xs: &mut [T], mut f: impl FnMut(&mut [T])) {
    let _budget = AllocBudget::new(0);
    f(xs);
}

// std/slice_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn budget_slice_1<T>(xs: &mut [T], mut f: impl FnMut(&mut [T])) {
    let _budget = AllocBudget::new(1);
    f(xs);
}
