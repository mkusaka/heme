//! Translated from `std/sort_tests.blood`.
#![allow(unused_imports)]
use crate::*;
use std::cmp::Ordering;

#[test]
fn tape_sorts_use_the_portable_key_and_unstable_paths() {
    fn run(seed: u64, t: &mut rt::Tape) -> TestResult {
        let mut v: Vec<u64> = (0u64..40).map(|_| t.pick(100)).collect::<Vec<_>>();
        rt::sure(rt::vec_::sort_by_key(
            &mut v,
            |&x| -> Result<_, std::convert::Infallible> { Ok(100 - x) },
        ));
        for i in 1..v.len() as u64 {
            assert!(v[(i - 1) as usize] >= v[i as usize]);
        }
        rt::vec_::sort_unstable(&mut v);
        for i in 1..v.len() as u64 {
            assert!(v[(i - 1) as usize] <= v[i as usize]);
        }
        Ok(())
    }
    rt::testing::check(|| {
        (0..8).try_for_each(|seed| {
            let (w, mut t) = rt::testing::case_words(seed, &[]);
            run(seed, &mut t)
        })
    });
}

#[derive(Debug)]
pub struct SortRow {
    pub key: u64,
    pub orig: u64,
    pub label: Str,
}

/// Intentionally derives neither `Copy` nor `Clone` to prove `sort_by_key` never clones items.
#[derive(Debug)]
pub struct OwnedItem {
    pub rank: i64,
    pub tag: u64,
    pub payload: Vec<u64>,
}

pub fn sort_step(x: u64) -> u64 {
    let z0: u64 = x.wrapping_add(11400714819323198485);
    let z1: u64 = (z0 ^ (z0 >> 30)).wrapping_mul(13787848793156543929);
    let z2: u64 = (z1 ^ (z1 >> 27)).wrapping_mul(10723151780598845931);
    z2 ^ (z2 >> 31)
}

#[test]
fn vec_sort_by_key_handles_empty_singleton_pair_already_sorted_and_reversed_inputs() {
    rt::testing::check(|| {
        let mut empty: Vec<u64> = Vec::new();
        let mut calls0: u64 = 0;
        rt::sure(rt::vec_::sort_by_key(
            &mut empty,
            |&x| -> Result<_, std::convert::Infallible> {
                calls0 += 1;
                Ok(x)
            },
        ));
        assert!(empty.is_empty() && calls0 == 0);
        let mut one: Vec<u64> = vec![42];
        let mut calls1: u64 = 0;
        rt::sure(rt::vec_::sort_by_key(
            &mut one,
            |&x| -> Result<_, std::convert::Infallible> {
                calls1 += 1;
                Ok(x)
            },
        ));
        assert!(one == vec![42] && calls1 == 0);
        let mut pair_ok: Vec<u64> = vec![1, 9];
        let mut calls2a: u64 = 0;
        rt::sure(rt::vec_::sort_by_key(
            &mut pair_ok,
            |&x| -> Result<_, std::convert::Infallible> {
                calls2a += 1;
                Ok(x)
            },
        ));
        assert!(pair_ok == vec![1, 9] && calls2a == 2);
        let mut pair_swap: Vec<u64> = vec![9, 1];
        let mut calls2b: u64 = 0;
        rt::sure(rt::vec_::sort_by_key(
            &mut pair_swap,
            |&x| -> Result<_, std::convert::Infallible> {
                calls2b += 1;
                Ok(x)
            },
        ));
        assert!(pair_swap == vec![1, 9] && calls2b == 2);
        let mut pair_eq: Vec<SortRow> = vec![
            SortRow {
                key: 5,
                orig: 0,
                label: Str::lit("first"),
            },
            SortRow {
                key: 5,
                orig: 1,
                label: Str::lit("second"),
            },
        ];
        rt::sure(rt::vec_::sort_by_key(
            &mut pair_eq,
            |r: &SortRow| -> Result<_, std::convert::Infallible> { Ok(r.key) },
        ));
        assert!(pair_eq[0].orig == 0 && pair_eq[1].orig == 1);
        let mut sorted: Vec<u64> = vec![10, 20, 20, 30, 40];
        let mut calls_sorted: u64 = 0;
        rt::sure(rt::vec_::sort_by_key(
            &mut sorted,
            |&x| -> Result<_, std::convert::Infallible> {
                calls_sorted += 1;
                Ok(x)
            },
        ));
        assert!(sorted == vec![10, 20, 20, 30, 40] && calls_sorted == 5);
        let mut rev: Vec<u64> = vec![50, 40, 30, 20, 10];
        let mut calls_rev: u64 = 0;
        rt::sure(rt::vec_::sort_by_key(
            &mut rev,
            |&x| -> Result<_, std::convert::Infallible> {
                calls_rev += 1;
                Ok(x)
            },
        ));
        assert!(rev == vec![10, 20, 30, 40, 50] && calls_rev == 5);
        Ok(())
    });
}

#[test]
fn vec_sort_by_key_is_stable_across_heavy_ties_and_past_256_items_with_o_n_key_calls() {
    rt::testing::check(|| {
        let n: u64 = 512;
        let mut rows: Vec<SortRow> = Vec::with_capacity(n as usize);
        for i in 0..n {
            let bucket: u64 = sort_step(i + 1) % 17;
            rows.push(SortRow {
                key: bucket,
                orig: i,
                label: rt::text(&[&"row-", &i]),
            });
        }
        let mut calls: u64 = 0;
        rt::sure(rt::vec_::sort_by_key(
            &mut rows,
            |r: &SortRow| -> Result<_, std::convert::Infallible> {
                calls += 1;
                Ok(r.key)
            },
        ));
        assert!(calls == n && rows.len() as u64 == n);
        for i in 1..n {
            assert!(rows[(i - 1) as usize].key <= rows[i as usize].key);
            if rows[(i - 1) as usize].key == rows[i as usize].key {
                assert!(rows[(i - 1) as usize].orig < rows[i as usize].orig);
            }
        }
        for i in 0..n {
            let o: u64 = rows[i as usize].orig;
            assert_eq!(&*rows[i as usize].label, &*rt::text(&[&"row-", &o]));
        }
        Ok(())
    });
}

#[test]
fn vec_sort_by_key_works_with_owned_str_keys_negative_i64_keys_and_descending_ties() {
    rt::testing::check(|| {
        let mut rows: Vec<SortRow> = vec![
            SortRow {
                key: 3,
                orig: 0,
                label: Str::lit("charlie"),
            },
            SortRow {
                key: 2,
                orig: 1,
                label: Str::lit("alpha"),
            },
            SortRow {
                key: 2,
                orig: 2,
                label: Str::lit("bravo"),
            },
            SortRow {
                key: 1,
                orig: 3,
                label: Str::lit("alpha"),
            },
            SortRow {
                key: 1,
                orig: 4,
                label: Str::lit("charlie"),
            },
        ];
        rt::sure(rt::vec_::sort_by_key(
            &mut rows,
            |r: &SortRow| -> Result<_, std::convert::Infallible> { Ok(r.label.clone()) },
        ));
        assert!(rows[0].label == "alpha" && rows[0].orig == 1);
        assert!(rows[1].label == "alpha" && rows[1].orig == 3);
        assert!(rows[2].label == "bravo" && rows[2].orig == 2);
        assert!(rows[3].label == "charlie" && rows[3].orig == 0);
        assert!(rows[4].label == "charlie" && rows[4].orig == 4);
        let mut signed: Vec<i64> = vec![5, -10, 0, -3, 7, -10];
        rt::sure(rt::vec_::sort_by_key(
            &mut signed,
            |&x| -> Result<_, std::convert::Infallible> { Ok(x) },
        ));
        assert!(signed == vec![-10, -10, -3, 0, 5, 7]);
        // Descending ties of length 64: equal buckets must keep ascending original indices.
        let mut desc_ties: Vec<SortRow> = Vec::with_capacity(64);
        for i in 0u64..64 {
            let k: u64 = (63 - i) / 4;
            desc_ties.push(SortRow {
                key: k,
                orig: i,
                label: rt::text(&[&"t-", &i]),
            });
        }
        rt::sure(rt::vec_::sort_by_key(
            &mut desc_ties,
            |r: &SortRow| -> Result<_, std::convert::Infallible> { Ok(r.key) },
        ));
        for i in 1u64..64 {
            assert!(desc_ties[(i - 1) as usize].key <= desc_ties[i as usize].key);
            if desc_ties[(i - 1) as usize].key == desc_ties[i as usize].key {
                assert!(desc_ties[(i - 1) as usize].orig < desc_ties[i as usize].orig);
            }
        }
        Ok(())
    });
}

#[test]
fn std_sort_sort_by_key_and_slice_sort_by_key_sort_slices_directly_and_stably() {
    rt::testing::check(|| {
        let mut xs: Vec<SortRow> = vec![
            SortRow {
                key: 4,
                orig: 0,
                label: Str::lit("d0"),
            },
            SortRow {
                key: 1,
                orig: 1,
                label: Str::lit("a0"),
            },
            SortRow {
                key: 4,
                orig: 2,
                label: Str::lit("d1"),
            },
            SortRow {
                key: 2,
                orig: 3,
                label: Str::lit("b0"),
            },
            SortRow {
                key: 1,
                orig: 4,
                label: Str::lit("a1"),
            },
        ];
        {
            let s = &mut xs[..];
            rt::sure(rt::sort::sort_by_key::<_, SortRow, u64>(
                s,
                |r: &SortRow| -> Result<_, std::convert::Infallible> { Ok(r.key) },
            ));
        }
        assert!(
            xs[0].orig == 1
                && xs[1].orig == 4
                && xs[2].orig == 3
                && xs[3].orig == 0
                && xs[4].orig == 2
        );
        // Sort again via slice UFCS by inverted key.
        {
            let s = &mut xs[..];
            rt::sure(rt::slice::sort_by_key(
                s,
                |r: &SortRow| -> Result<_, std::convert::Infallible> { Ok(10 - r.key) },
            ));
        }
        assert!(
            xs[0].orig == 0
                && xs[1].orig == 2
                && xs[2].orig == 3
                && xs[3].orig == 1
                && xs[4].orig == 4
        );
        Ok(())
    });
}

#[test]
fn sort_by_key_permutes_non_clone_owned_containers_without_copies_or_leaks() {
    rt::testing::check(|| {
        let mut items: Vec<OwnedItem> = vec![
            OwnedItem {
                rank: 3,
                tag: 0,
                payload: vec![10, 20, 30],
            },
            OwnedItem {
                rank: -2,
                tag: 1,
                payload: vec![40],
            },
            OwnedItem {
                rank: 0,
                tag: 2,
                payload: vec![50, 60],
            },
            OwnedItem {
                rank: -2,
                tag: 3,
                payload: vec![70, 80, 90, 100],
            },
            OwnedItem {
                rank: 3,
                tag: 4,
                payload: Vec::new(),
            },
            OwnedItem {
                rank: 1,
                tag: 5,
                payload: vec![110],
            },
        ];
        rt::sure(rt::vec_::sort_by_key(
            &mut items,
            |it: &OwnedItem| -> Result<_, std::convert::Infallible> { Ok(it.rank) },
        ));
        assert!(items[0].tag == 1 && items[0].payload == vec![40]);
        assert!(items[1].tag == 3 && items[1].payload == vec![70, 80, 90, 100]);
        assert!(items[2].tag == 2 && items[2].payload == vec![50, 60]);
        assert!(items[3].tag == 5 && items[3].payload == vec![110]);
        assert!(items[4].tag == 0 && items[4].payload == vec![10, 20, 30]);
        assert!(items[5].tag == 4 && items[5].payload.is_empty());
        Ok(())
    });
}

/// Intentionally derives none of `Copy`, `Clone`, or `Eq` to prove `sort_by_key` only needs `Ord`.
#[derive(Debug)]
pub struct OwnedOrdKey {
    pub rank: i64,
    pub note: Vec<u64>,
}

impl PartialEq for OwnedOrdKey {
    #[inline]
    fn eq(&self, other: &Self) -> bool {
        self.cmp(other).is_eq()
    }
}
impl Eq for OwnedOrdKey {}
impl PartialOrd for OwnedOrdKey {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}
impl Ord for OwnedOrdKey {
    fn cmp(&self, other: &Self) -> Ordering {
        self.rank.cmp(&other.rank)
    }
}

#[test]
fn sort_by_key_accepts_non_copy_non_clone_non_eq_keys_stably() {
    rt::testing::check(|| {
        let mut items: Vec<OwnedItem> = vec![
            OwnedItem {
                rank: 2,
                tag: 0,
                payload: vec![1],
            },
            OwnedItem {
                rank: -1,
                tag: 1,
                payload: vec![2, 3],
            },
            OwnedItem {
                rank: 2,
                tag: 2,
                payload: vec![4],
            },
            OwnedItem {
                rank: -1,
                tag: 3,
                payload: Vec::new(),
            },
        ];
        rt::sure(rt::vec_::sort_by_key(
            &mut items,
            |it: &OwnedItem| -> Result<_, std::convert::Infallible> {
                Ok(OwnedOrdKey {
                    rank: it.rank,
                    note: vec![it.tag, it.tag + 1],
                })
            },
        ));
        assert!(items[0].tag == 1 && items[1].tag == 3 && items[2].tag == 0 && items[3].tag == 2);
        Ok(())
    });
}

#[test]
fn sort_by_key_keeps_exact_stability_across_blockquicksort_sizes_and_heavy_ties() {
    rt::testing::check(|| {
        let sizes: [u64; 9] = [16, 17, 25, 63, 127, 128, 129, 257, 3072];
        for si in 0u64..9 {
            let n: u64 = sizes[si as usize];
            let mut rows: Vec<SortRow> = Vec::with_capacity(n as usize);
            for i in 0..n {
                rows.push(SortRow {
                    key: sort_step(i + n) & 15,
                    orig: i,
                    label: Str::new(),
                });
            }
            rt::sure(rt::vec_::sort_by_key(
                &mut rows,
                |r: &SortRow| -> Result<_, std::convert::Infallible> { Ok(r.key) },
            ));
            for i in 1..n {
                assert!(rows[(i - 1) as usize].key <= rows[i as usize].key);
                if rows[(i - 1) as usize].key == rows[i as usize].key {
                    assert!(rows[(i - 1) as usize].orig < rows[i as usize].orig);
                }
            }
            let mut eq: Vec<SortRow> = Vec::with_capacity(n as usize);
            for i in 0..n {
                eq.push(SortRow {
                    key: 7,
                    orig: i,
                    label: Str::new(),
                });
            }
            rt::sure(rt::vec_::sort_by_key(
                &mut eq,
                |r: &SortRow| -> Result<_, std::convert::Infallible> { Ok(r.key) },
            ));
            for i in 0..n {
                assert_eq!(eq[i as usize].orig, i);
            }
            let mut desc: Vec<SortRow> = Vec::with_capacity(n as usize);
            for i in 0..n {
                desc.push(SortRow {
                    key: (n - 1 - i) >> 3,
                    orig: i,
                    label: Str::new(),
                });
            }
            rt::sure(rt::vec_::sort_by_key(
                &mut desc,
                |r: &SortRow| -> Result<_, std::convert::Infallible> { Ok(r.key) },
            ));
            for i in 1..n {
                assert!(desc[(i - 1) as usize].key <= desc[i as usize].key);
                if desc[(i - 1) as usize].key == desc[i as usize].key {
                    assert!(desc[(i - 1) as usize].orig < desc[i as usize].orig);
                }
            }
        }
        Ok(())
    });
}

pub fn sort_by_key_small_zero_alloc_check(
    empty: &mut [u64],
    one: &mut [u64],
    pair_ok: &mut [u64],
    pair_swap: &mut [u64],
    pair_rows: &mut [SortRow],
    vec_pair: &mut Vec<u64>,
) -> bool {
    let _budget = AllocBudget::new(0);
    rt::sure(rt::sort::sort_by_key::<_, u64, u64>(
        empty,
        |&x| -> Result<_, std::convert::Infallible> { Ok(x) },
    ));
    rt::sure(rt::sort::sort_by_key::<_, u64, u64>(
        one,
        |&x| -> Result<_, std::convert::Infallible> { Ok(x) },
    ));
    rt::sure(rt::sort::sort_by_key::<_, u64, u64>(
        pair_ok,
        |&x| -> Result<_, std::convert::Infallible> { Ok(x) },
    ));
    rt::sure(rt::slice::sort_by_key::<_, u64, u64>(
        pair_swap,
        |&x| -> Result<_, std::convert::Infallible> { Ok(x) },
    ));
    rt::sure(rt::slice::sort_by_key::<_, SortRow, u64>(
        pair_rows,
        |r: &SortRow| -> Result<_, std::convert::Infallible> { Ok(r.key) },
    ));
    rt::sure(rt::vec_::sort_by_key::<_, u64, u64>(
        vec_pair,
        |&x| -> Result<_, std::convert::Infallible> { Ok(x) },
    ));
    empty.is_empty()
        && one[0] == 42
        && pair_ok[0] == 1
        && pair_ok[1] == 9
        && pair_swap[0] == 1
        && pair_swap[1] == 9
        && pair_rows[0].orig == 0
        && pair_rows[1].orig == 1
        && vec_pair[0] == 2
        && vec_pair[1] == 7
}

#[test]
fn sort_by_key_performs_zero_heap_allocations_for_slices_and_vecs_of_length_2() {
    rt::testing::check(|| {
        let mut empty_v: Vec<u64> = Vec::new();
        let mut one_arr: [u64; 1] = [42];
        let mut pair_ok: [u64; 2] = [1, 9];
        let mut pair_swap: [u64; 2] = [9, 1];
        let l0: Str = rt::str_concat("first-owned-label-past-inline-24", "-a");
        let l1: Str = rt::str_concat("second-owned-label-past-inline-24", "-b");
        let mut pair_rows: Vec<SortRow> = vec![
            SortRow {
                key: 5,
                orig: 0,
                label: l0,
            },
            SortRow {
                key: 5,
                orig: 1,
                label: l1,
            },
        ];
        let mut vec_pair: Vec<u64> = vec![7, 2];
        let ok: bool = {
            let empty_s = &mut empty_v[..0];
            let rows_s = &mut pair_rows[..2];
            sort_by_key_small_zero_alloc_check(
                empty_s,
                &mut one_arr,
                &mut pair_ok,
                &mut pair_swap,
                rows_s,
                &mut vec_pair,
            )
        };
        assert!(ok);
        Ok(())
    });
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Pair16 {
    pub k: u64,
    pub seq: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rec12 {
    pub g: u16,
    pub score: u32,
    pub id: u32,
}

#[test]
fn sort_by_key_gather_permutation_preserves_stability_and_live_scratch_for_16_byte_structs() {
    rt::testing::check(|| {
        for &n in [100u64, 1000u64].iter() {
            for &mask in [0xFFu64, 0xFFFFu64, 0xFFFFFu64].iter() {
                let mut v: Vec<Pair16> = Vec::with_capacity(n as usize);
                let mut s: u64 = 0xdeadbeefcafebabe ^ n ^ mask;
                for i in 0..n {
                    s = sort_step(s);
                    v.push(Pair16 {
                        k: s & mask,
                        seq: i,
                    });
                }
                rt::sure(rt::vec_::sort_by_key(
                    &mut v,
                    |&p| -> Result<_, std::convert::Infallible> { Ok(p.k) },
                ));
                for i in 1..n {
                    assert!(v[(i - 1) as usize].k <= v[i as usize].k);
                    if v[(i - 1) as usize].k == v[i as usize].k {
                        assert!(v[(i - 1) as usize].seq < v[i as usize].seq);
                    }
                }
            }
            let mut r: Vec<Rec12> = Vec::with_capacity(n as usize);
            let mut s2: u64 = 0x13579bdf ^ n;
            for i in 0..n {
                s2 = sort_step(s2);
                r.push(Rec12 {
                    g: (s2 & 63) as u16,
                    score: (s2 >> 16) as u32,
                    id: i as u32,
                });
            }
            rt::sure(rt::vec_::sort_by_key(
                &mut r,
                |&x| -> Result<_, std::convert::Infallible> { Ok(x.g as u32) },
            ));
            for i in 1..n {
                assert!(r[(i - 1) as usize].g <= r[i as usize].g);
                if r[(i - 1) as usize].g == r[i as usize].g {
                    assert!(r[(i - 1) as usize].id < r[i as usize].id);
                }
            }
        }
        Ok(())
    });
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Pair8 {
    pub k: u32,
    pub seq: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Row40 {
    pub k: u64,
    pub seq: u64,
    pub a: u64,
    pub b: u64,
    pub c: u64,
}

#[derive(Debug, PartialEq, Eq)]
pub struct Big72 {
    pub k: u64,
    pub seq: u64,
    pub a: u64,
    pub b: u64,
    pub c: u64,
    pub d: u64,
    pub e: u64,
    pub f: u64,
    pub g: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ZstItem {}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WrapU64 {
    pub v: u64,
}

impl PartialOrd for WrapU64 {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}
impl Ord for WrapU64 {
    fn cmp(&self, other: &Self) -> Ordering {
        self.v.cmp(&other.v)
    }
}

pub fn forward_sort_by_key_u64<E>(
    s: &mut [u64],
    mut key: impl FnMut(u64) -> Result<u64, E>,
) -> Result<(), E> {
    rt::slice::sort_by_key(s, |&a| key(a))
}

#[test]
fn sort_by_key_preserves_stability_across_radix_lanes_cutoffs_floats_and_owned_strings() {
    rt::testing::check(|| {
        for &n in [
            0u64, 1u64, 2u64, 3u64, 8u64, 24u64, 25u64, 32u64, 33u64, 63u64, 64u64, 65u64, 128u64,
            129u64, 255u64, 256u64, 257u64, 513u64, 2049u64,
        ]
        .iter()
        {
            // p64 stability with high-bit-constant prefix and wide 4-key skew
            let mut p16: Vec<Pair16> = Vec::with_capacity(n as usize);
            let mut p8: Vec<Pair8> = Vec::with_capacity(n as usize);
            let mut r12: Vec<Rec12> = Vec::with_capacity(n as usize);
            let mut vu64: Vec<u64> = Vec::with_capacity(n as usize);
            let mut vu32: Vec<u32> = Vec::with_capacity(n as usize);
            let mut r40: Vec<Row40> = Vec::with_capacity(n as usize);
            let mut b72: Vec<Big72> = Vec::with_capacity(n as usize);
            let mut zs: Vec<ZstItem> = Vec::with_capacity(n as usize);
            let mut st: u64 = 0x9E37 ^ n;
            for i in 0..n {
                st = sort_step(st);
                let k: u64 = 0x8080_8080_8080_8080 | (st & 3);
                p16.push(Pair16 { k, seq: i });
                p8.push(Pair8 {
                    k: (st & 0xFFFF) as u32,
                    seq: i as u32,
                });
                r12.push(Rec12 {
                    g: (st & 7) as u16,
                    score: (st & 0xFFFF_FFFF) as u32,
                    id: i as u32,
                });
                vu64.push((i << 8u64) | (st & 7));
                vu32.push(((i << 8u64) | (st & 7)) as u32);
                r40.push(Row40 {
                    k: st & 15,
                    seq: i,
                    a: i,
                    b: i,
                    c: i,
                });
                b72.push(Big72 {
                    k: st & 7,
                    seq: i,
                    a: i,
                    b: i,
                    c: i,
                    d: i,
                    e: i,
                    f: i,
                    g: i,
                });
                zs.push(ZstItem {});
            }
            rt::sure(rt::vec_::sort_by_key(
                &mut p16,
                |&p| -> Result<_, std::convert::Infallible> { Ok(p.k) },
            ));
            rt::sure(rt::vec_::sort_by_key(
                &mut p8,
                |&p| -> Result<_, std::convert::Infallible> { Ok(p.k) },
            ));
            rt::sure(rt::vec_::sort_by_key(
                &mut r12,
                |&r| -> Result<_, std::convert::Infallible> { Ok(r.score) },
            ));
            rt::sure(rt::vec_::sort_by_key(
                &mut vu64,
                |&x| -> Result<_, std::convert::Infallible> { Ok((x & 7) as u8) },
            ));
            rt::sure(rt::vec_::sort_by_key(
                &mut vu32,
                |&x| -> Result<_, std::convert::Infallible> { Ok((x & 7) as u8) },
            ));
            rt::sure(rt::vec_::sort_by_key(
                &mut r40,
                |&r| -> Result<_, std::convert::Infallible> { Ok(r.k) },
            ));
            rt::sure(rt::vec_::sort_by_key(
                &mut b72,
                |r: &Big72| -> Result<_, std::convert::Infallible> { Ok(r.k) },
            ));
            let mut zc: u64 = 0;
            rt::sure(rt::vec_::sort_by_key(
                &mut zs,
                |&_z| -> Result<_, std::convert::Infallible> {
                    zc += 1;
                    Ok(zc)
                },
            ));
            assert_eq!(zc, (if n < 2 { 0 } else { n }));
            for i in 1..n {
                assert!(
                    (p16[(i - 1) as usize].k < p16[i as usize].k
                        || (p16[(i - 1) as usize].k == p16[i as usize].k
                            && p16[(i - 1) as usize].seq < p16[i as usize].seq))
                );
                assert!(
                    (p8[(i - 1) as usize].k < p8[i as usize].k
                        || (p8[(i - 1) as usize].k == p8[i as usize].k
                            && p8[(i - 1) as usize].seq < p8[i as usize].seq))
                );
                assert!(
                    (r12[(i - 1) as usize].score < r12[i as usize].score
                        || (r12[(i - 1) as usize].score == r12[i as usize].score
                            && r12[(i - 1) as usize].id < r12[i as usize].id))
                );
                assert!(
                    ((vu64[(i - 1) as usize] & 7) < (vu64[i as usize] & 7)
                        || ((vu64[(i - 1) as usize] & 7) == (vu64[i as usize] & 7)
                            && (vu64[(i - 1) as usize] >> 8u64) < (vu64[i as usize] >> 8u64)))
                );
                assert!(
                    ((vu32[(i - 1) as usize] & 7) < (vu32[i as usize] & 7)
                        || ((vu32[(i - 1) as usize] & 7) == (vu32[i as usize] & 7)
                            && (vu32[(i - 1) as usize] >> 8u32) < (vu32[i as usize] >> 8u32)))
                );
                assert!(
                    (r40[(i - 1) as usize].k < r40[i as usize].k
                        || (r40[(i - 1) as usize].k == r40[i as usize].k
                            && r40[(i - 1) as usize].seq < r40[i as usize].seq))
                );
                assert!(
                    (b72[(i - 1) as usize].k < b72[i as usize].k
                        || (b72[(i - 1) as usize].k == b72[i as usize].k
                            && b72[(i - 1) as usize].seq < b72[i as usize].seq))
                );
            }
        }
        // Descending strictly and with ties, plus all-equal, on scalar and custom-Ord keys, plus heap strings.
        for &n in [1u64, 17u64, 65u64, 300u64].iter() {
            let mut desc: Vec<Pair16> = Vec::with_capacity(n as usize);
            let mut wrap: Vec<Pair16> = Vec::with_capacity(n as usize);
            let mut eqs: Vec<Pair16> = Vec::with_capacity(n as usize);
            let mut strs: Vec<SortRow> = Vec::with_capacity(n as usize);
            for i in 0..n {
                eqs.push(Pair16 { k: 42, seq: i });
                let k: u64 = (n - 1 - i) >> 2u64;
                desc.push(Pair16 { k, seq: i });
                wrap.push(Pair16 { k, seq: i });
                strs.push(SortRow {
                    key: k,
                    orig: i,
                    label: rt::text(&[&"owned-heap-label-past-inline-24-", &i]),
                });
            }
            let mut calls: u64 = 0;
            rt::sure(rt::vec_::sort_by_key(
                &mut desc,
                |&p| -> Result<_, std::convert::Infallible> {
                    calls += 1;
                    Ok(p.k)
                },
            ));
            rt::sure(rt::vec_::sort_by_key(
                &mut wrap,
                |&p| -> Result<_, std::convert::Infallible> { Ok(WrapU64 { v: p.k }) },
            ));
            rt::sure(rt::vec_::sort_by_key(
                &mut eqs,
                |&p| -> Result<_, std::convert::Infallible> { Ok(p.k) },
            ));
            rt::sure(rt::vec_::sort_by_key(
                &mut strs,
                |r: &SortRow| -> Result<_, std::convert::Infallible> { Ok(r.key) },
            ));
            assert_eq!(calls, (if n < 2 { 0 } else { n }));
            for i in 1..n {
                assert!(
                    (desc[(i - 1) as usize].k < desc[i as usize].k
                        || (desc[(i - 1) as usize].k == desc[i as usize].k
                            && desc[(i - 1) as usize].seq < desc[i as usize].seq))
                );
                assert!(
                    (wrap[(i - 1) as usize].k < wrap[i as usize].k
                        || (wrap[(i - 1) as usize].k == wrap[i as usize].k
                            && wrap[(i - 1) as usize].seq < wrap[i as usize].seq))
                );
                assert!(eqs[(i - 1) as usize].seq < eqs[i as usize].seq);
                assert!(
                    (strs[(i - 1) as usize].key < strs[i as usize].key
                        || (strs[(i - 1) as usize].key == strs[i as usize].key
                            && strs[(i - 1) as usize].orig < strs[i as usize].orig))
                );
            }
            for i in 0..n {
                let o: u64 = strs[i as usize].orig;
                assert_eq!(
                    &*strs[i as usize].label,
                    &*rt::text(&[&"owned-heap-label-past-inline-24-", &o])
                );
            }
        }
        // f64 +0.0 before -0.0 and distinct NaN payloads retain input order; fails E forwards cleanly.
        let mut fs: Vec<f64> = vec![
            f64::from_bits(0x7FF8_0000_0000_0001),
            f64::from_bits(0x0000_0000_0000_0000),
            f64::from_bits(0x8000_0000_0000_0000),
            f64::from_bits(0xFFF8_0000_0000_0002),
        ];
        rt::sure(rt::vec_::sort_by_key(
            &mut fs,
            rt::by_f64(|&x| -> Result<_, std::convert::Infallible> { Ok(x) }),
        ));
        assert_eq!(fs[0].to_bits(), 0x0000_0000_0000_0000);
        assert_eq!(fs[1].to_bits(), 0x8000_0000_0000_0000);
        assert_eq!(fs[2].to_bits(), 0x7FF8_0000_0000_0001);
        assert_eq!(fs[3].to_bits(), 0xFFF8_0000_0000_0002);
        let mut f32s: Vec<f32> = vec![
            f32::from_bits(0x7FC0_0001),
            f32::from_bits(0x0000_0000),
            f32::from_bits(0x8000_0000),
            f32::from_bits(0xFFC0_0002),
        ];
        rt::sure(rt::vec_::sort_by_key(
            &mut f32s,
            rt::by_f32(|&x| -> Result<_, std::convert::Infallible> { Ok(x) }),
        ));
        assert!(f32s[0].to_bits() == 0x0000_0000 && f32s[1].to_bits() == 0x8000_0000);
        assert!(f32s[2].to_bits() == 0x7FC0_0001 && f32s[3].to_bits() == 0xFFC0_0002);
        let mut fwd: Vec<u64> = vec![9];
        let mut fc: u64 = 0;
        {
            let sl0 = &mut fwd[..0];
            rt::sure(forward_sort_by_key_u64(
                sl0,
                |x| -> Result<_, std::convert::Infallible> {
                    fc += 1;
                    Ok(x)
                },
            ));
        }
        {
            let sl1 = &mut fwd[..1];
            rt::sure(forward_sort_by_key_u64(
                sl1,
                |x| -> Result<_, std::convert::Infallible> {
                    fc += 1;
                    Ok(x)
                },
            ));
        }
        assert!(fc == 0 && fwd[0] == 9);
        Ok(())
    });
}

/// A runtime-built ASCII run of `n` copies of `b` (stays inline SSO when `n <= 23`).
pub fn sort_dut_fill(b: u8, n: u64) -> Str {
    assert!(b < 128);
    let mut s: Str = Str::new();
    for _ in 0..n {
        rt::text::push_scalar(&mut s, b as u32);
    }
    s
}

/// A runtime-built `na * a`, `nb * b`, `nc * c` byte run for embedded-NUL and boundary cases.
pub fn sort_dut_parts(a: u8, na: u64, b: u8, nb: u64, c: u8, nc: u64) -> Str {
    assert!(a < 128 && b < 128 && c < 128);
    let mut s: Str = Str::new();
    for _ in 0..na {
        rt::text::push_scalar(&mut s, a as u32);
    }
    for _ in 0..nb {
        rt::text::push_scalar(&mut s, b as u32);
    }
    for _ in 0..nc {
        rt::text::push_scalar(&mut s, c as u32);
    }
    s
}

/// A runtime-built SSO string `ascii + scalar(cp) + tail`.
pub fn sort_dut_utf8(ascii: u8, cp: u32, tail: u8) -> Str {
    assert!(ascii < 128 && tail < 128);
    let mut s: Str = Str::new();
    rt::text::push_scalar(&mut s, ascii as u32);
    rt::text::push_scalar(&mut s, cp);
    rt::text::push_scalar(&mut s, tail as u32);
    s
}

/// A runtime-built SSO copy of `prefix` followed by `n` copies of `tail`.
pub fn sort_dut_prefixed(prefix: &str, tail: u8, n: u64) -> Str {
    assert!(tail < 128);
    let mut s: Str = Str::new();
    s.push_str(prefix);
    for _ in 0..n {
        rt::text::push_scalar(&mut s, tail as u32);
    }
    s
}

#[test]
fn sort_unstable_str_msd_radix_matches_cmp_across_sso_boundaries_nuls_utf_8_and_mixed_representations()
 {
    rt::testing::check(|| {
        let mut got: Vec<Str> = Vec::with_capacity(720);
        got.push(Str::new());
        let no_bytes: Vec<u8> = Vec::new();
        let empty_owned: Str = rt::text::from_utf8(&no_bytes)?;
        got.push(empty_owned);
        for &len in [
            1u64, 2u64, 7u64, 8u64, 9u64, 15u64, 16u64, 17u64, 22u64, 23u64,
        ]
        .iter()
        {
            got.push(sort_dut_fill(97, len));
        }
        // Embedded NULs at word 0 and the byte-8 word boundary.
        got.push(sort_dut_parts(97, 1, 0, 0, 0, 0));
        got.push(sort_dut_parts(97, 1, 0, 1, 0, 0));
        got.push(sort_dut_parts(97, 1, 0, 2, 0, 0));
        got.push(sort_dut_parts(97, 1, 0, 1, 98, 1));
        got.push(sort_dut_parts(97, 1, 1, 1, 0, 0));
        got.push(sort_dut_fill(97, 7));
        got.push(sort_dut_parts(97, 7, 0, 1, 0, 0));
        got.push(sort_dut_parts(97, 7, 0, 1, 97, 1));
        got.push(sort_dut_fill(97, 8));
        got.push(sort_dut_parts(97, 7, 1, 1, 0, 0));
        got.push(sort_dut_parts(97, 8, 0, 1, 97, 1));
        got.push(sort_dut_parts(97, 9, 0, 1, 0, 0));
        // Byte-16 word boundary and 15/16/17-byte SSO edges.
        got.push(sort_dut_parts(97, 15, 0, 0, 0, 0));
        got.push(sort_dut_parts(97, 16, 0, 0, 0, 0));
        got.push(sort_dut_parts(97, 16, 0, 1, 0, 0));
        got.push(sort_dut_parts(97, 16, 0, 1, 122, 1));
        got.push(sort_dut_parts(97, 16, 1, 1, 0, 0));
        got.push(sort_dut_parts(97, 16, 0, 2, 0, 0));
        got.push(sort_dut_parts(97, 17, 0, 1, 0, 0));
        // 22/23/24-byte SSO/heap boundaries.
        got.push(sort_dut_parts(97, 22, 0, 0, 0, 0));
        got.push(sort_dut_parts(97, 22, 0, 1, 0, 0));
        got.push(sort_dut_parts(97, 22, 1, 1, 0, 0));
        got.push(sort_dut_fill(97, 23));
        got.push(sort_dut_fill(97, 24));
        got.push(sort_dut_parts(97, 24, 0, 1, 0, 0));
        // Valid multi-byte UTF-8 and ASCII neighbors, all runtime-built SSO.
        got.push(sort_dut_fill(126, 1));
        got.push(sort_dut_fill(127, 1));
        got.push(sort_dut_parts(97, 1, 127, 1, 0, 0));
        got.push(sort_dut_utf8(97, 0xE9, 122));
        got.push(sort_dut_utf8(97, 0xE8, 122));
        got.push(sort_dut_utf8(97, 0x20AC, 33));
        got.push(sort_dut_utf8(97, 0x20A0, 33));
        got.push(sort_dut_utf8(97, 0x1F600, 122));
        got.push(sort_dut_utf8(97, 0x1F601, 122));
        let mut utf_mix: Str = Str::new();
        rt::text::push_byte(&mut utf_mix, 97);
        rt::text::push_scalar(&mut utf_mix, 0xE9);
        rt::text::push_scalar(&mut utf_mix, 0x20AC);
        rt::text::push_scalar(&mut utf_mix, 0x1F600);
        got.push(utf_mix);
        // Shared 10-byte and 17-byte prefixes pushing `depth` into words 1 and 2.
        for &tl in [8u64, 9u64, 10u64, 11u64, 12u64, 13u64].iter() {
            got.push(sort_dut_prefixed("0123456789", 97, tl));
            got.push(sort_dut_prefixed("0123456789", 98, tl));
            got.push(sort_dut_prefixed("0123456789", 0, tl));
        }
        for &tl in [1u64, 2u64, 3u64, 4u64, 5u64, 6u64].iter() {
            got.push(sort_dut_prefixed("0123456789abcdefg", 97, tl));
            got.push(sort_dut_prefixed("0123456789abcdefg", 0, tl));
            got.push(sort_dut_prefixed("0123456789abcdefg", 1, tl));
        }
        // Mixed static (cap 0), SSO copies, and heap strings with the same first bytes.
        got.push(Str::lit("mix_key"));
        got.push(Str::lit("mix_key"));
        got.push(Str::lit("mix_alpha"));
        got.push(Str::lit("mix_zzzzzzzzzzzzzzzzzzzzzzzz"));
        let mut mix_sso: Str = Str::new();
        mix_sso.push_str("mix_");
        mix_sso.push_str("key");
        got.push(mix_sso.clone());
        got.push(mix_sso);
        let mut mix_heap: Str = Str::lit("mix_");
        mix_heap.push_str("key_long_heap_suffix_0123456789");
        got.push(mix_heap);
        got.push(Str::lit("mix_key_long_heap_suffix_0123456789"));
        // Pad past 640 with SSO, static-literal, and heap entries, then shuffle deterministically.
        while got.len() < 680 {
            let k: u64 = got.len() as u64;
            if k % 3 == 0 {
                let mut s: Str = Str::lit("k_");
                rt::text::push_u64(&mut s, k);
                got.push(s);
            } else if k % 3 == 1 {
                if (k / 3) % 3 == 0 {
                    got.push(Str::lit("pad_static_alpha"));
                } else if (k / 3) % 3 == 1 {
                    got.push(Str::lit("pad_static_beta"));
                } else {
                    got.push(Str::lit("pad_static_gamma"));
                }
            } else {
                let mut s: Str = Str::lit("long_heap_prefix_0123456789_");
                rt::text::push_u64(&mut s, k);
                got.push(s);
            }
        }
        let mut state: u64 = 0x1234_5678_9ABC_DEF0;
        let mut i: u64 = got.len() as u64;
        while i > 1 {
            state = state
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            i -= 1;
            let j: u64 = (state >> 33u64) % (i + 1);
            got.swap(i as usize, j as usize);
        }
        let mut want: Vec<Str> = rt::clone_vec(&got);
        rt::sure(rt::vec_::sort_by(
            &mut want,
            |a: &Str, b: &Str| -> Result<_, std::convert::Infallible> { Ok(a.cmp(b)) },
        ));
        rt::vec_::sort_unstable(&mut got);
        assert_eq!(got.len() as u64, want.len() as u64);
        for i in 0..got.len() as u64 {
            assert_eq!(&*got[i as usize], &*want[i as usize]);
        }
        Ok(())
    });
}

#[test]
fn sort_unstable_u64_i64_radix_handles_leaf_and_recursive_msd_buckets_past_4096() {
    rt::testing::check(|| {
        for &n in [4097u64, 5000u64, 8192u64, 16384u64].iter() {
            let mut v: Vec<u64> = Vec::with_capacity(n as usize);
            let mut st: u64 = 0x9E37_79B9_7F4A_7C15 ^ n;
            let mut pre_sum: u64 = 0;
            let mut pre_xor: u64 = 0;
            for i in 0..n {
                st = st
                    .wrapping_mul(6364136223846793005)
                    .wrapping_add(1442695040888963407);
                let mixed: u64 = sort_step(st ^ (st >> 29u64));
                let val: u64 = if i < 96 {
                    0x5A5A_0000_0000_0000 | (((i / 2) & 0xFF) << 8u64) | (i % 2)
                } else if i % 37 == 0 && i > 96 {
                    mixed & 0xFFFF_FFFF_FFFF_FF00
                } else {
                    mixed
                };
                v.push(val);
                pre_sum = pre_sum.wrapping_add(val);
                pre_xor = pre_xor ^ val;
            }
            let mut ref_v: Vec<u64> = rt::clone_vec(&v);
            rt::sure(rt::vec_::sort_by(
                &mut ref_v,
                |&a, &b| -> Result<_, std::convert::Infallible> { Ok(a.cmp(&b)) },
            ));
            rt::vec_::sort_unstable(&mut v);
            let mut got_sum: u64 = 0;
            let mut got_xor: u64 = 0;
            for i in 0..n {
                if i > 0 {
                    assert!(v[(i - 1) as usize] <= v[i as usize]);
                }
                got_sum = got_sum.wrapping_add(v[i as usize]);
                got_xor = got_xor ^ v[i as usize];
                assert_eq!(v[i as usize], ref_v[i as usize]);
            }
            assert!(got_sum == pre_sum && got_xor == pre_xor);
        }
        let mut skew: Vec<u64> = Vec::with_capacity(8192);
        let mut s_sum: u64 = 0;
        let mut s_xor: u64 = 0;
        for i in 0..4000u64 {
            let val: u64 = 0xABCD_0000_0000_0000 | ((i % 8) << 8u64) | (i & 0xFF);
            skew.push(val);
            s_sum = s_sum.wrapping_add(val);
            s_xor = s_xor ^ val;
        }
        for i in 0..4192u64 {
            let x: u64 = sort_step(0x0F1E_2D3C_4B5A_6978u64.wrapping_add(i));
            let val: u64 = if i < 64 {
                (i << 58u64) | (x & 0x03FF_FFFF_FFFF_FFFF)
            } else if i % 97 == 0 {
                0x0F0F_0F0F_0F0F_0F0F
            } else {
                x
            };
            skew.push(val);
            s_sum = s_sum.wrapping_add(val);
            s_xor = s_xor ^ val;
        }
        let mut skew_ref: Vec<u64> = rt::clone_vec(&skew);
        rt::sure(rt::vec_::sort_by(
            &mut skew_ref,
            |&a, &b| -> Result<_, std::convert::Infallible> { Ok(a.cmp(&b)) },
        ));
        rt::vec_::sort_unstable(&mut skew);
        let mut g_sum: u64 = 0;
        let mut g_xor: u64 = 0;
        for i in 0..skew.len() as u64 {
            if i > 0 {
                assert!(skew[(i - 1) as usize] <= skew[i as usize]);
            }
            g_sum = g_sum.wrapping_add(skew[i as usize]);
            g_xor = g_xor ^ skew[i as usize];
            assert_eq!(skew[i as usize], skew_ref[i as usize]);
        }
        assert!(g_sum == s_sum && g_xor == s_xor);
        let mut signed: Vec<i64> = Vec::with_capacity(5000);
        let edges: [i64; 5] = [i64::MIN, -1, 0, 1, i64::MAX];
        let mut i_sum: u64 = 0;
        let mut i_xor: u64 = 0;
        for i in 0..5000u64 {
            let val: i64 = if i < 5 {
                edges[i as usize]
            } else if i < 11 {
                edges[((i - 5) % 5) as usize]
            } else {
                sort_step(0xCAFE_BABE_1234_5678u64.wrapping_add(i)) as i64
            };
            signed.push(val);
            let bits: u64 = val as u64;
            i_sum = i_sum.wrapping_add(bits);
            i_xor = i_xor ^ bits;
        }
        rt::vec_::sort_unstable(&mut signed);
        let mut si_sum: u64 = 0;
        let mut si_xor: u64 = 0;
        for i in 0..5000u64 {
            if i > 0 {
                assert!(signed[(i - 1) as usize] <= signed[i as usize]);
            }
            let bits: u64 = signed[i as usize] as u64;
            si_sum = si_sum.wrapping_add(bits);
            si_xor = si_xor ^ bits;
        }
        assert!(si_sum == i_sum && si_xor == i_xor);
        assert!(signed[0] == i64::MIN && signed[4999] == i64::MAX);
        Ok(())
    });
}

#[derive(Clone, Copy, Debug)]
pub struct Padded8 {
    pub tag: u8,
    pub val: u32,
}

#[derive(Clone, Copy, Debug)]
pub struct Padded16 {
    pub tag: u8,
    pub val: u64,
}

#[derive(Debug)]
pub struct Boxed16 {
    pub tag: u8,
    pub item: Box<u64>,
}

#[test]
fn sort_by_key_preserves_8_and_16_byte_padded_structs_across_reverse_and_gather_paths() {
    rt::testing::check(|| {
        assert_eq!(std::mem::size_of::<Padded8>() as u64, 8);
        assert_eq!(std::mem::size_of::<Padded16>() as u64, 16);
        // Strictly reversed small input (sort_small_raw -> sort_rev_raw, strict).
        let mut rev8: Vec<Padded8> = (0..8u64)
            .map(|i| Padded8 {
                tag: (8 - i) as u8,
                val: (i * 10 + 7) as u32,
            })
            .collect::<Vec<_>>();
        rt::sure(rt::vec_::sort_by_key(
            &mut rev8,
            |&it| -> Result<_, std::convert::Infallible> { Ok(it.tag) },
        ));
        for i in 0..8u64 {
            assert_eq!(rev8[i as usize].tag, (i + 1) as u8);
            assert_eq!(rev8[i as usize].val, ((7 - i) * 10 + 7) as u32);
        }
        // Non-increasing input with ties (sort_big_raw -> sort_rev_raw, non-strict stability).
        let mut rev16: Vec<Padded16> = (0..64u64)
            .map(|i| Padded16 {
                tag: ((63 - i) / 4) as u8,
                val: i,
            })
            .collect::<Vec<_>>();
        rt::sure(rt::vec_::sort_by_key(
            &mut rev16,
            |&it| -> Result<_, std::convert::Infallible> { Ok(it.tag) },
        ));
        for i in 1..rev16.len() as u64 {
            let prev = rev16[(i - 1) as usize];
            let cur = rev16[i as usize];
            assert!((prev.tag < cur.tag || (prev.tag == cur.tag && prev.val < cur.val)));
        }
        // 8-byte gather reusing the dead radix buffer (n > 32, total == dead_bytes for p32).
        let mut g8: Vec<Padded8> = (0..96u64)
            .map(|i| Padded8 {
                tag: (sort_step(i + 11) & 31) as u8,
                val: i as u32,
            })
            .collect::<Vec<_>>();
        rt::sure(rt::vec_::sort_by_key(
            &mut g8,
            |&it| -> Result<_, std::convert::Infallible> { Ok(it.tag) },
        ));
        let mut sum8: u64 = 0;
        for i in 0..g8.len() as u64 {
            sum8 += g8[i as usize].val as u64;
            if i > 0 {
                let prev = g8[(i - 1) as usize];
                let cur = g8[i as usize];
                assert!((prev.tag < cur.tag || (prev.tag == cur.tag && prev.val < cur.val)));
            }
        }
        assert_eq!(sum8, 96 * 95 / 2);
        // 16-byte gather reusing the dead p64 buffer (u64 key, n = 96).
        let mut g16_p64: Vec<Padded16> = (0..96u64)
            .map(|i| Padded16 {
                tag: (sort_step(i + 29) & 15) as u8,
                val: i,
            })
            .collect::<Vec<_>>();
        rt::sure(rt::vec_::sort_by_key(
            &mut g16_p64,
            |&it| -> Result<_, std::convert::Infallible> { Ok(it.tag as u64) },
        ));
        for i in 1..g16_p64.len() as u64 {
            let prev = g16_p64[(i - 1) as usize];
            let cur = g16_p64[i as usize];
            assert!((prev.tag < cur.tag || (prev.tag == cur.tag && prev.val < cur.val)));
        }
        // 16-byte gather allocating its own scratch buffer (p32 key, n >= 256, total > dead_bytes).
        let mut g16_p32: Vec<Padded16> = (0..300u64)
            .map(|i| Padded16 {
                tag: (sort_step(i + 73) & 63) as u8,
                val: i,
            })
            .collect::<Vec<_>>();
        rt::sure(rt::vec_::sort_by_key(
            &mut g16_p32,
            |&it| -> Result<_, std::convert::Infallible> { Ok(it.tag) },
        ));
        let mut sum16: u64 = 0;
        for i in 0..g16_p32.len() as u64 {
            sum16 += g16_p32[i as usize].val;
            if i > 0 {
                let prev = g16_p32[(i - 1) as usize];
                let cur = g16_p32[i as usize];
                assert!((prev.tag < cur.tag || (prev.tag == cur.tag && prev.val < cur.val)));
            }
        }
        assert_eq!(sum16, 300 * 299 / 2);
        Ok(())
    });
}

#[test]
fn sort_by_key_preserves_8_and_16_byte_pointer_bearing_items_across_reverse_and_gather_paths() {
    rt::testing::check(|| {
        // 8-byte owned Box<u64> (on 64-bit native): reversed with ties and gathered.
        let mut rev_b: Vec<Box<u64>> = (0..48u64)
            .map(|i| Box::new(((47 - i) / 3) * 1000 + i))
            .collect::<Vec<_>>();
        rt::sure(rt::vec_::sort_by_key(
            &mut rev_b,
            |b| -> Result<_, std::convert::Infallible> { Ok(*&**b / 1000) },
        ));
        for i in 1..rev_b.len() as u64 {
            let pv: u64 = *&*rev_b[(i - 1) as usize];
            let cv: u64 = *&*rev_b[i as usize];
            assert!((pv / 1000 < cv / 1000 || (pv / 1000 == cv / 1000 && pv % 1000 < cv % 1000)));
        }
        let mut g_b: Vec<Box<u64>> = (0..96u64)
            .map(|i| Box::new((sort_step(i + 5) & 31) * 1000 + i))
            .collect::<Vec<_>>();
        rt::sure(rt::vec_::sort_by_key(
            &mut g_b,
            |b| -> Result<_, std::convert::Infallible> { Ok((*&**b / 1000) as u32) },
        ));
        let mut sum_b: u64 = 0;
        for i in 0..g_b.len() as u64 {
            let cv: u64 = *&*g_b[i as usize];
            sum_b += cv % 1000;
            if i > 0 {
                let pv: u64 = *&*g_b[(i - 1) as usize];
                assert!(
                    (pv / 1000 < cv / 1000 || (pv / 1000 == cv / 1000 && pv % 1000 < cv % 1000))
                );
            }
        }
        assert_eq!(sum_b, 96 * 95 / 2);
        // 16-byte padded + pointer-bearing Boxed16: reversed and gathered (p64 and p32 paths).
        let mut rev_p: Vec<Boxed16> = (0..10u64)
            .map(|i| Boxed16 {
                tag: (10 - i) as u8,
                item: Box::new(i),
            })
            .collect::<Vec<_>>();
        rt::sure(rt::vec_::sort_by_key(
            &mut rev_p,
            |x| -> Result<_, std::convert::Infallible> { Ok(x.tag) },
        ));
        for i in 0..10u64 {
            assert_eq!(rev_p[i as usize].tag, (i + 1) as u8);
            assert_eq!(*&*rev_p[i as usize].item, 9 - i);
        }
        let mut g_p: Vec<Boxed16> = (0..280u64)
            .map(|i| Boxed16 {
                tag: (sort_step(i + 101) & 31) as u8,
                item: Box::new(i),
            })
            .collect::<Vec<_>>();
        rt::sure(rt::vec_::sort_by_key(
            &mut g_p,
            |x| -> Result<_, std::convert::Infallible> { Ok(x.tag) },
        ));
        let mut sum_p: u64 = 0;
        for i in 0..g_p.len() as u64 {
            let cv: u64 = *&*g_p[i as usize].item;
            sum_p += cv;
            if i > 0 {
                let pt: u8 = g_p[(i - 1) as usize].tag;
                let ct: u8 = g_p[i as usize].tag;
                let pv: u64 = *&*g_p[(i - 1) as usize].item;
                assert!((pt < ct || (pt == ct && pv < cv)));
            }
        }
        assert_eq!(sum_p, 280 * 279 / 2);
        let mut g_p64: Vec<Boxed16> = (0..64u64)
            .map(|i| Boxed16 {
                tag: (sort_step(i + 131) & 15) as u8,
                item: Box::new(i),
            })
            .collect::<Vec<_>>();
        rt::sure(rt::vec_::sort_by_key(
            &mut g_p64,
            |x| -> Result<_, std::convert::Infallible> { Ok(x.tag as u64) },
        ));
        for i in 1..g_p64.len() as u64 {
            let pt: u8 = g_p64[(i - 1) as usize].tag;
            let ct: u8 = g_p64[i as usize].tag;
            let pv: u64 = *&*g_p64[(i - 1) as usize].item;
            let cv: u64 = *&*g_p64[i as usize].item;
            assert!((pt < ct || (pt == ct && pv < cv)));
        }
        // Nullable pointer-bearing Option<Box<u64>> across gather.
        let mut opts: Vec<Option<Box<u64>>> = (0..64u64)
            .map(|i| if i % 5 == 0 { None } else { Some(Box::new(i)) })
            .collect::<Vec<_>>();
        rt::sure(rt::vec_::sort_by_key(
            &mut opts,
            |o| -> Result<_, std::convert::Infallible> {
                match o {
                    None => Ok(0u64),
                    Some(b) => Ok((*&**b % 7) + 1),
                }
            },
        ));
        for i in 1..opts.len() as u64 {
            let pk: u64 = match &opts[(i - 1) as usize] {
                None => 0,
                Some(b) => (*&**b % 7) + 1,
            };
            let ck: u64 = match &opts[i as usize] {
                None => 0,
                Some(b) => (*&**b % 7) + 1,
            };
            assert!(pk <= ck);
        }
        Ok(())
    });
}
