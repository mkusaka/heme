//! Translated from `std.slice_tests`.
pub use crate::made::types::*;
use crate::sys::*;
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
            assert!(
                false,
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
            assert!(
                false,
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
pub const CMP_BOUND_LENS: [u64; 11] = [0, 1, 15, 16, 17, 31, 32, 33, 64, 65, 66];

// std/slice_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn json_eq_linear(a: &Value, b: &Value) -> bool {
    let _steps = rt::steps::StepBudget::new(1_000_000);
    a == b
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
pub const COPY_WITHIN_TRAPS: [(u64, u64, u64, u64); 9] = [
    (5, 6, 0, 0),
    (5, 0, 6, 0),
    (5, 3, 0, 3),
    (5, 0, 3, 3),
    (5, u64::MAX, 0, 1),
    (5, 0, u64::MAX, 1),
    (5, 1, 0, u64::MAX),
    (0, 0, 0, 1),
    (0, 1, 0, 0),
];

// std/slice_tests.blood
#[cfg(test)]
#[cfg(test)]
pub const ROTATE_TRAPS: [(u64, u64, u64, u64); 6] = [
    (10, 5, 2, 5),
    (10, 1, 5, 3),
    (10, 0, 2, 11),
    (10, 100, 100, 200),
    (10, 5, 5, 2),
    (0, 0, 0, 1),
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
// ── Constant boundary and vector tables ──────────────────────────────────────────────────────────
#[cfg(test)]
pub const DET_TAGGED: [DetShape; 6] = [
    DetShape::Const,
    DetShape::Desc,
    DetShape::Asc,
    DetShape::ZipEnds,
    DetShape::DescQuads,
    DetShape::SwappedBlocks,
];

// std/slice_tests.blood
#[cfg(test)]
#[cfg(test)]
pub const I64_SORT_POOL: [i64; 7] = [i64::MIN, i64::MIN + 1, -1, 0, 1, i64::MAX - 1, i64::MAX];

// std/slice_tests.blood
#[cfg(test)]
#[cfg(test)]
pub const TAGGED_LARGE_SIZES: [u64; 7] = [100, 128, 200, 255, 256, 257, 512];

// std/slice_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn check_tagged_str_vec(vs: &mut Vec<TaggedStr>) {
    rt::slice_tests::sort_vec(vs, AllocMode::ZeroAlloc);
    for i in 0..vs.len() as u64 {
        assert!(
            (i == 0
                || vs[(i - 1) as usize].key < vs[i as usize].key
                || (vs[(i - 1) as usize].key == vs[i as usize].key
                    && vs[(i - 1) as usize].tag < vs[i as usize].tag))
        );
        assert_eq!(
            &*vs[i as usize].payload,
            &*rt::text(&[&"owned_payload_prefix_exceeds_sso_", &vs[i as usize].tag])
        );
    }
}

// std/slice_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn check_tagged_u32_det(n: u64, shape: DetShape) {
    let mut v = (0..n)
        .map(|i| TaggedU32 {
            key: rt::slice_tests::gen_det_key(shape, n, i) as u32,
            tag: i as u32,
        })
        .collect::<Vec<_>>();
    rt::slice_tests::check_tagged_u32_vec(
        &mut v,
        rt::slice_tests::det_shape_alloc(n, shape),
        &rt::text(&[&"u32 n=", &n, &" s=", &shape]),
    );
}

// std/slice_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn sort_vec<T: Ord>(v: &mut Vec<T>, mode: AllocMode) {
    rt::slice_tests::run_vec(v, mode, |s| rt::slice::sort(s));
}

// std/slice_tests.blood
#[cfg(test)]
#[cfg(test)]
pub const RAND_TAGGED: [RandShape; 2] = [RandShape::Pick4, RandShape::Pick64K];

// std/slice_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn assert_eq_vec<T: PartialEq>(got: &[T], want: &Vec<T>, label: &str) {
    if got.len() != want.len() {
        assert!(
            false,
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
            assert!(false, "{}", rt::text(&[&label, &": mismatch at ", &i]));
        }
    }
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
            assert!(
                false,
                "{}",
                rt::text(&[&label, &": stability broken at ", &i])
            );
        }
    }
}

// std/slice_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn check_tagged_u32_rand(n: u64, shape: RandShape, t: &mut Tape) {
    let mut st = rt::slice_tests::sub_tape(t);
    let mut v = (0..n)
        .map(|i| TaggedU32 {
            key: rt::slice_tests::gen_rand_key(shape, &mut st) as u32,
            tag: i as u32,
        })
        .collect::<Vec<_>>();
    rt::slice_tests::check_tagged_u32_vec(
        &mut v,
        (if n <= 256 {
            AllocMode::ZeroAlloc
        } else {
            AllocMode::AtMostOne
        }),
        &rt::text(&[&"u32 n=", &n, &" s=", &shape]),
    );
}

// std/slice_tests.blood
#[cfg(test)]
#[cfg(test)]
pub const DET_WIDE: [DetShape; 5] = [
    DetShape::Asc,
    DetShape::Desc,
    DetShape::Const,
    DetShape::OrganPipe,
    DetShape::Sawtooth,
];

// std/slice_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn check_stable_pair64_det(n: u64, shape: DetShape) {
    let mut v = (0..n)
        .map(|i| Pair64 {
            key: rt::slice_tests::gen_det_key(shape, n, i),
            tag: i,
        })
        .collect::<Vec<_>>();
    rt::slice_tests::sort_vec(&mut v, rt::slice_tests::det_shape_alloc(n, shape));
    rt::slice_tests::assert_pairs_stable(&v, &rt::text(&[&"pair64 n=", &n, &" s=", &shape]));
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
pub const DET_ASC_DESC: [DetShape; 2] = [DetShape::Asc, DetShape::Desc];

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
pub const WIDE64_STABLE_SIZES: [u64; 7] = [257, 258, 259, 511, 512, 513, 1025];

// std/slice_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn check_wide64_stable(ws: &mut Vec<rt::slice_tests::Wide64>, label: &str) {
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
pub(crate) fn wide64_pad(i: u64) -> [u64; 6] {
    [i, i + 1, i + 2, i + 3, i + 4, i + 5]
}

// std/slice_tests.blood
#[cfg(test)]
#[cfg(test)]
pub const WIDE64_RAND_MODES: [Wide64RandMode; 2] = [Wide64RandMode::Pick128, Wide64RandMode::Pick4];

// std/slice_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn sub_tape(t: &mut Tape) -> Tape {
    Tape::fresh(rt::slice_tests::word(t))
}

// std/slice_tests.blood
#[cfg(test)]
#[cfg(test)]
pub const FWD_U32_SIZES: [u64; 7] = [2, 16, 33, 64, 100, 255, 256];

// std/slice_tests.blood
#[cfg(test)]
#[cfg(test)]
pub const PAIR_RAND_MODES: [PairRandMode; 2] = [PairRandMode::Pick64, PairRandMode::Pick5];

// std/slice_tests.blood
#[cfg(test)]
#[cfg(test)]
pub const PAIR_SORT_BY_SIZES: [u64; 16] = [
    1, 2, 7, 8, 9, 15, 16, 17, 31, 32, 36, 64, 255, 256, 257, 512,
];

// std/slice_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn assert_pairs_stable(xs: &[Pair64], label: &str) {
    let n = xs.len() as u64;
    let mut seen: Vec<u8> = vec![0; n as usize];
    for i in 0..n {
        let g = xs[i as usize].tag;
        if g >= n || seen[g as usize] != 0 {
            assert!(
                false,
                "{}",
                rt::text(&[&label, &": bad tag ", &g, &" at ", &i])
            );
        }
        seen[g as usize] = 1;
        if i > 0
            && !(xs[(i - 1) as usize].key < xs[i as usize].key
                || (xs[(i - 1) as usize].key == xs[i as usize].key && xs[(i - 1) as usize].tag < g))
        {
            assert!(
                false,
                "{}",
                rt::text(&[&label, &": stability broken at ", &i])
            );
        }
    }
}

// std/slice_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn fwd_sort_by<E, T>(
    s: &mut [T],
    mut cmp: impl FnMut(&T, &T) -> Result<Ordering, E>,
) -> Result<(), E> {
    rt::slice::sort_by(s, &mut cmp)
}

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
pub(crate) fn run_vec<T>(v: &mut Vec<T>, mode: AllocMode, mut f: impl FnMut(&mut [T])) {
    let n = v.len() as u64;
    let s = &mut v[..n as usize];
    rt::slice_tests::run_slice(s, mode, &mut f);
}

// std/slice_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn assert_perm(tags: &[u64], n: u64, label: &str) {
    if tags.len() as u64 != n {
        assert!(
            false,
            "{}",
            rt::text(&[&label, &": tag len ", &(tags.len() as u64), &" != ", &n])
        );
    }
    let mut seen: Vec<u8> = vec![0; n as usize];
    for i in 0..n {
        let g = tags[i as usize];
        if g >= n || seen[g as usize] != 0 {
            assert!(
                false,
                "{}",
                rt::text(&[&label, &": bad tag ", &g, &" at ", &i])
            );
        }
        seen[g as usize] = 1;
    }
}

// std/slice_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn assert_wide144_fields(w: &Wide144, want_key: u64) {
    assert_eq!(w.key, want_key);
    for p in 0..w.pad.len() as u64 {
        assert_eq!(w.pad[p as usize], w.tag);
    }
}

// std/slice_tests.blood
#[cfg(test)]
#[cfg(test)]
pub const RUN_CMP_CASES: [(u64, RunKind); 4] = [
    (1000, RunKind::Asc),
    (1000, RunKind::Desc),
    (1000, RunKind::Const),
    (10_000, RunKind::Asc),
];

// std/slice_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn sort_cmps_0<T: Ord>(xs: &mut [T]) -> u64 {
    let _budget = AllocBudget::new(0);
    let mut c = 0u64;
    rt::sure(rt::slice::sort_unstable_by(
        xs,
        |a, b| -> Result<_, std::convert::Infallible> {
            c += 1;
            Ok(a.cmp(b))
        },
    ));
    c
}

// std/slice_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn to_vec_u64_1(xs: &[u64]) -> Vec<u64> {
    let _budget = AllocBudget::new(1);
    xs.to_vec()
}

// std/slice_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn to_vec_empty_u64_zero_alloc(xs: &[u64]) -> Vec<u64> {
    let _budget = AllocBudget::new(0);
    xs.to_vec()
}

// std/slice_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn to_vec_empty_u8_zero_alloc(xs: &[u8]) -> Vec<u8> {
    let _budget = AllocBudget::new(0);
    xs.to_vec()
}

// std/slice_tests.blood
#[cfg(test)]
#[cfg(test)]
pub const TO_VEC_CONST_BYTES: [u8; 7] = [11, 22, 33, 44, 55, 66, 77];

// std/slice_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn to_vec_generic_copy<T: Copy>(xs: &[T]) -> Vec<T> {
    xs.to_vec()
}

// std/slice_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn to_vec_generic_clone<T: Clone>(xs: &[T]) -> Vec<T> {
    xs.to_vec()
}

// std/slice_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn check_tagged_u32_vec(v: &mut Vec<TaggedU32>, alloc: AllocMode, label: &str) {
    rt::slice_tests::sort_vec(v, alloc);
    let n = v.len() as u64;
    let ks = (0..n).map(|i| v[i as usize].key as u64).collect::<Vec<_>>();
    let ts = (0..n).map(|i| v[i as usize].tag as u64).collect::<Vec<_>>();
    rt::slice_tests::assert_stable_kt(&ks, &ts, label);
}

// std/slice_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn det_shape_alloc(n: u64, shape: DetShape) -> AllocMode {
    if n <= 256 || matches!(shape, DetShape::Asc | DetShape::Desc | DetShape::Const) {
        AllocMode::ZeroAlloc
    } else {
        AllocMode::AtMostOne
    }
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
pub(crate) fn budget_slice_0<T>(xs: &mut [T], f: impl FnOnce(&mut [T])) {
    let _budget = AllocBudget::new(0);
    f(xs);
}

// std/slice_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn budget_slice_1<T>(xs: &mut [T], f: impl FnOnce(&mut [T])) {
    let _budget = AllocBudget::new(1);
    f(xs);
}

// std/slice_tests.blood
#[derive(Clone, Copy, Debug)]
#[cfg(test)]
pub struct Wide64 {
    pub key: u64,
    pub tag: u64,
    pub pad: [u64; 6],
}
