//! Translated from `std.tests.vec`.
pub use crate::made::types::*;
use crate::*;
use std::sync::{Arc, Mutex};

// std/vec_tests.blood
#[cfg(test)]
impl PartialEq for rt::vec_tests::Row {
    #[inline]
    fn eq(&self, other: &Self) -> bool {
        self.cmp(other).is_eq()
    }
}
#[cfg(test)]
impl Eq for rt::vec_tests::Row {}
#[cfg(test)]
impl PartialOrd for rt::vec_tests::Row {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}
#[cfg(test)]
impl Ord for rt::vec_tests::Row {
    fn cmp(&self, other: &Self) -> Ordering {
        self.key.cmp(&other.key)
    }
}

// std/vec_tests.blood
#[cfg(test)]
impl PartialEq for SmallOrd {
    #[inline]
    fn eq(&self, other: &Self) -> bool {
        self.cmp(other).is_eq()
    }
}
#[cfg(test)]
impl Eq for SmallOrd {}
#[cfg(test)]
impl PartialOrd for SmallOrd {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}
#[cfg(test)]
impl Ord for SmallOrd {
    fn cmp(&self, other: &Self) -> Ordering {
        self.key.cmp(&other.key)
    }
}

// std/vec_tests.blood
#[cfg(test)]
impl PartialEq for rt::vec_tests::Nil {
    #[inline]
    fn eq(&self, other: &Self) -> bool {
        true
    }
}
#[cfg(test)]
impl Eq for rt::vec_tests::Nil {}

// std/vec_tests.blood
#[cfg(test)]
impl PartialOrd for rt::vec_tests::Nil {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}
#[cfg(test)]
impl Ord for rt::vec_tests::Nil {
    fn cmp(&self, other: &Self) -> Ordering {
        Ordering::Equal
    }
}

// std/vec_tests.blood
#[cfg(test)]
impl PartialEq for LinOrd {
    #[inline]
    fn eq(&self, other: &Self) -> bool {
        self.id == other.id
    }
}
#[cfg(test)]
impl Eq for LinOrd {}

// std/vec_tests.blood
#[cfg(test)]
impl PartialOrd for LinOrd {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}
#[cfg(test)]
impl Ord for LinOrd {
    fn cmp(&self, other: &Self) -> Ordering {
        self.id.cmp(&other.id)
    }
}

// std/vec_tests.blood
#[cfg(test)]
impl rt::Hash for LinOrd {
    fn hash(&self) -> u64 {
        rt::Hash::hash(&self.id)
    }
}

// std/vec_tests.blood
// --- Tests --------------------------------------------------------------------------------------
#[test]
#[cfg(test)]
fn vec_editing_cloning_lookup_and_slice_queries_match_a_naive_list_model() {
    fn run(seed: u64) -> TestResult {
        let mut t = Tape::fresh(seed);
        rt::vec_tests::walk_vec(&mut t, 120, 40, |i| i)?;
        rt::vec_tests::walk_vec(&mut t, 80, 24, |i| rt::vec_tests::mixed_text(i))?;
        rt::vec_tests::walk_vec(&mut t, 30, 12, |i| {
            if i % 3 == 0 {
                Vec::new()
            } else {
                vec![i, i + 1]
            }
        })?;
        Ok(())
    }
    rt::testing::check(|| (0..8).try_for_each(run));
}

// std/vec_tests.blood
#[test]
#[cfg(test)]
fn item_in_place_edits_sort_and_retain_stay_within_zero_allocation_budgets() {
    rt::testing::check(|| {
        let mut v: Vec<rt::vec_tests::Item> = Vec::with_capacity(8);
        for it in [
            rt::vec_tests::Item {
                key: 30,
                name: Str::lit("a"),
                id: 1,
            },
            rt::vec_tests::Item {
                key: 10,
                name: Str::lit("b"),
                id: 2,
            },
            rt::vec_tests::Item {
                key: 20,
                name: Str::lit("c"),
                id: 3,
            },
            rt::vec_tests::Item {
                key: 40,
                name: Str::lit("d"),
                id: 4,
            },
        ]
        .iter()
        {
            v.push(it.clone());
        }
        rt::vec_tests::insert_0(
            &mut v,
            2,
            rt::vec_tests::Item {
                key: 15,
                name: Str::lit("e"),
                id: 5,
            },
        )?;
        assert_eq!(v.len() as u64, 5);
        assert_eq!(v[2].key, 15);
        assert_eq!(rt::vec_tests::remove_0(&mut v, 1)?.id, 2);
        assert_eq!(rt::vec_tests::swap_remove_0(&mut v, 0)?.id, 1);
        rt::vec_tests::reverse_0(&mut v);
        rt::vec_tests::drop_front_0(&mut v, 1);
        assert_eq!(v.len() as u64, 2);
        assert_eq!(v[0].key, 15);
        assert_eq!(v[1].key, 40);
        let mut big = (0..28u64)
            .map(|i| rt::vec_tests::Item {
                key: (27 - i) % 6,
                name: rt::text(&[&"r_", &i]),
                id: i,
            })
            .collect::<Vec<_>>();
        rt::vec_tests::sort_by_item_0(&mut big);
        for i in 1..28u64 {
            assert!(big[(i - 1) as usize].key <= big[i as usize].key);
            assert!(
                (big[(i - 1) as usize].key != big[i as usize].key
                    || big[(i - 1) as usize].id < big[i as usize].id)
            );
        }
        big.reverse();
        rt::vec_tests::sort_0(&mut big);
        for i in 1..28u64 {
            assert!(big[(i - 1) as usize].key <= big[i as usize].key);
        }
        rt::vec_tests::retain_item_lt3_0(&mut big);
        for x in big.iter() {
            assert!(x.key < 3);
        }
        Ok(())
    });
}

// std/vec_tests.blood
#[test]
#[cfg(test)]
fn vec_reverse_slice_and_append_cloned_preserve_contents_and_isolate_copies() {
    rt::testing::check(|| {
        for n in 0..=33u64 {
            let mut rv = (0..n).map(|k| k * 3 + 7).collect::<Vec<_>>();
            rv.reverse();
            assert_eq!(rv.len() as u64, n);
            for k in 0..n {
                assert_eq!(rv[k as usize], (n - 1 - k) * 3 + 7);
            }
            rv.reverse();
            assert_eq!(rv.len() as u64, n);
            for k in 0..n {
                assert_eq!(rv[k as usize], k * 3 + 7);
            }
        }
        let mut solo_r: Vec<u64> = Vec::with_capacity(1);
        solo_r.push(42);
        rt::vec_tests::reverse_0(&mut solo_r);
        assert!(solo_r == vec![42]);
        let sl: Vec<u64> = vec![10, 20, 30, 40];
        assert!(sl[1..3].to_vec() == vec![20, 30]);
        assert!(sl[2..3].to_vec() == vec![30]);
        let m1 = rt::vec_tests::mixed_text(1);
        let more: Vec<Str> = vec![m1.clone(), Str::lit("five")];
        let mut dst: Vec<Str> = Vec::new();
        rt::vec_::append_cloned(&mut dst, &Vec::new());
        assert!(dst.is_empty());
        rt::vec_::append_cloned(&mut dst, &more);
        let cs = rt::clone_vec(&dst);
        rt::vec_::append_cloned(&mut dst, &cs);
        rt::vec_::append_cloned(&mut dst, &more);
        assert!(more == vec![m1.clone(), Str::lit("five")]);
        assert!(cs == vec![m1.clone(), Str::lit("five")]);
        assert!(
            dst == vec![
                m1.clone(),
                Str::lit("five"),
                m1.clone(),
                Str::lit("five"),
                m1,
                Str::lit("five")
            ]
        );
        let mut n1: Vec<Vec<u8>> = vec![vec![1, 2]];
        let n2: Vec<Vec<u8>> = vec![vec![3, 4, 5], Vec::new()];
        rt::vec_::append_cloned(&mut n1, &n2);
        n1[1].push(9);
        assert!(n1 == vec![vec![1, 2], vec![3, 4, 5, 9], Vec::new()]);
        assert!(n2 == vec![vec![3, 4, 5], Vec::new()]);
        Ok(())
    });
}

// std/vec_tests.blood
#[test]
#[cfg(test)]
fn vec_get_view_borrows_without_allocating_and_get_cloned_allocates_on_hit() {
    rt::testing::check(|| {
        let heap_a = rt::vec_tests::owned_text("alpha-0123456789abcdefghij");
        let heap_b = rt::vec_tests::owned_text("ALPHA-0123456789abcdefghij");
        let heap_c = rt::vec_tests::owned_text("gamma-0123456789abcdefghij");
        let want_a = rt::vec_tests::owned_text("alpha-0123456789abcdefghij");
        let want_c = rt::vec_tests::owned_text("gamma-0123456789abcdefghij");
        let mut words: Vec<Str> = vec![heap_a, heap_c];
        let items: Vec<rt::vec_tests::Item> = vec![
            rt::vec_tests::Item {
                key: 100,
                name: Str::lit("first"),
                id: 1,
            },
            rt::vec_tests::Item {
                key: 200,
                name: Str::lit("second"),
                id: 2,
            },
        ];
        rt::vec_tests::check_get_view_0(&vec![10, 20, 30], &words, &want_a, &want_c, &items);
        assert!(matches!(rt::vec_tests::get_cloned_0(&words, 2), None));
        let a0 = heap_allocs();
        let saved = words.get(1).cloned();
        assert!(heap_allocs() > a0);
        assert!(saved == Some(want_c.clone()));
        set_at(&mut words, 1, heap_b)?;
        assert!(saved == Some(want_c));
        assert!(
            (match words.get(1) {
                Some(s) => s == "ALPHA-0123456789abcdefghij",
                None => false,
            })
        );
        Ok(())
    });
}

// std/vec_tests.blood
#[test]
#[cfg(test)]
fn vec_replace_and_take_preserve_owners_and_reject_out_of_bounds_indices() {
    rt::testing::check(|| {
        let mut es: Vec<Str> = Vec::new();
        let mut eu: Vec<u64> = Vec::new();
        assert!(
            (match 'try_1: {
                let _ = match rt::vec_::replace(&mut es, 0, rt::text::repeat("x_", 8)) {
                    Ok(v) => v,
                    Err(e) => break 'try_1 Err(e),
                };
                Ok(false)
            } {
                Ok(v) => v,
                Err(NotFound {}) => true,
            })
        );
        assert!(
            (match 'try_2: {
                let _ = match rt::vec_::take(&mut eu, 0) {
                    Ok(v) => v,
                    Err(e) => break 'try_2 Err(e),
                };
                Ok(false)
            } {
                Ok(v) => v,
                Err(NotFound {}) => true,
            })
        );
        let mut nums: Vec<u64> = Vec::with_capacity(3);
        for &x in [10u64, 20, 30].iter() {
            nums.push(x);
        }
        assert_eq!(rt::vec_tests::replace_0(&mut nums, 0, 11)?, 10);
        assert_eq!(rt::vec_::replace(&mut nums, 2, 33)?, 30);
        assert_eq!(rt::vec_tests::take_0(&mut nums, 0)?, 11);
        assert_eq!(rt::vec_::take(&mut nums, 1)?, 20);
        assert!(nums == vec![0, 0, 33]);
        for &bad in [3u64, 5, u64::MAX].iter() {
            assert!(
                (match 'try_5: {
                    let _ = match rt::vec_::replace(&mut nums, bad, 9) {
                        Ok(v) => v,
                        Err(e) => break 'try_5 Err(e),
                    };
                    Ok(false)
                } {
                    Ok(v) => v,
                    Err(NotFound {}) => true,
                })
            );
            assert!(
                (match 'try_6: {
                    let _ = match rt::vec_::take(&mut nums, bad) {
                        Ok(v) => v,
                        Err(e) => break 'try_6 Err(e),
                    };
                    Ok(false)
                } {
                    Ok(v) => v,
                    Err(NotFound {}) => true,
                })
            );
        }
        let mut owned_words = Vec::with_capacity(1);
        owned_words.push(rt::vec_tests::owned_text(
            "owned_owned_owned_owned_owned_owned_owned_owned_",
        ));
        let old_w = rt::vec_tests::take_0(&mut owned_words, 0)?;
        assert_eq!(&*old_w, "owned_owned_owned_owned_owned_owned_owned_owned_");
        assert_eq!(&*owned_words[0], "");
        let mut rows: Vec<Vec<u64>> = Vec::with_capacity(2);
        rows.push(vec![1, 2]);
        rows.push(vec![3, 4, 5]);
        let mut old_r: Vec<u64> = rt::vec_tests::replace_0(&mut rows, 1, vec![9])?;
        let mut taken_r = rt::vec_tests::take_0(&mut rows, 0)?;
        old_r.push(6);
        taken_r.push(25);
        rows[0].push(1);
        assert!(old_r == vec![3, 4, 5, 6]);
        assert!(taken_r == vec![1, 2, 25]);
        assert!(rows == vec![vec![1], vec![9]]);
        let mut units: Vec<()> = vec![(), ()];
        rt::vec_::replace(&mut units, 1, ())?;
        assert_eq!(units.len() as u64, 2);
        Ok(())
    });
}

// std/vec_tests.blood
#[test]
#[cfg(test)]
fn vec_try_pop_and_try_remove_shift_elements_with_zero_allocations_and_return_none_on_empty() {
    rt::testing::check(|| {
        let mut eu: Vec<u64> = Vec::new();
        assert!(matches!(eu.pop(), None));
        assert!(matches!(rt::vec_::try_remove::<u64>(&mut eu, 0), None));
        let mut tps: Vec<Str> = vec![rt::vec_tests::mixed_text(1), Str::lit("short")];
        assert!(tps.pop() == Some(Str::lit("short")));
        let mut tr: Vec<u64> = vec![10, 20, 30];
        assert!(rt::vec_::try_remove::<u64>(&mut tr, 1) == Some(20));
        assert!(tr == vec![10, 30]);
        let mut words: Vec<Str> = vec![
            rt::vec_tests::owned_text("try-rem-owned-heap-string-zero--0123456789"),
            rt::vec_tests::owned_text("try-rem-owned-heap-string-one---0123456789"),
            rt::vec_tests::owned_text("try-rem-owned-heap-string-two---0123456789"),
            rt::vec_tests::owned_text("try-rem-owned-heap-string-three-0123456789"),
        ];
        assert!(
            rt::vec_tests::try_remove_0(&mut words, 1)
                == Some(Str::lit("try-rem-owned-heap-string-one---0123456789"))
        );
        assert!(
            words
                == vec![
                    Str::lit("try-rem-owned-heap-string-zero--0123456789"),
                    Str::lit("try-rem-owned-heap-string-two---0123456789"),
                    Str::lit("try-rem-owned-heap-string-three-0123456789")
                ]
        );
        assert!(
            rt::vec_tests::try_remove_0(&mut words, 0)
                == Some(Str::lit("try-rem-owned-heap-string-zero--0123456789"))
        );
        assert!(
            rt::vec_tests::try_remove_0(&mut words, 1)
                == Some(Str::lit("try-rem-owned-heap-string-three-0123456789"))
        );
        assert!(
            rt::vec_tests::try_remove_0(&mut words, 0)
                == Some(Str::lit("try-rem-owned-heap-string-two---0123456789"))
        );
        assert!(matches!(rt::vec_tests::try_remove_0(&mut words, 0), None));
        assert!(words.is_empty());
        Ok(())
    });
}

// std/vec_tests.blood
#[test]
#[cfg(test)]
fn vec_dedup_and_dedup_by_collapse_runs_with_zero_heap_allocations() {
    rt::testing::check(|| {
        let mut empty_d: Vec<u64> = Vec::new();
        rt::vec_tests::dedup_0(&mut empty_d);
        assert!(empty_d.is_empty());
        let mut solo_d: Vec<u64> = Vec::with_capacity(1);
        solo_d.push(42);
        rt::vec_tests::dedup_0(&mut solo_d);
        assert!(solo_d == vec![42]);
        let mut uniq_d: Vec<u64> = vec![1, 2, 3, 4, 5];
        rt::vec_tests::dedup_0(&mut uniq_d);
        assert!(uniq_d == vec![1, 2, 3, 4, 5]);
        let mut runs: Vec<Str> = vec![
            rt::vec_tests::owned_text("owned-heap-dup-string-alpha-0123456789abcd"),
            rt::vec_tests::owned_text("owned-heap-dup-string-alpha-0123456789abcd"),
            rt::vec_tests::owned_text("owned-heap-dup-string-beta--0123456789abcd"),
            rt::vec_tests::owned_text("owned-heap-dup-string-alpha-0123456789abcd"),
            rt::vec_tests::owned_text("owned-heap-dup-string-gamma-0123456789abcd"),
            rt::vec_tests::owned_text("owned-heap-dup-string-gamma-0123456789abcd"),
        ];
        rt::vec_tests::dedup_0(&mut runs);
        assert!(
            runs == vec![
                Str::lit("owned-heap-dup-string-alpha-0123456789abcd"),
                Str::lit("owned-heap-dup-string-beta--0123456789abcd"),
                Str::lit("owned-heap-dup-string-alpha-0123456789abcd"),
                Str::lit("owned-heap-dup-string-gamma-0123456789abcd")
            ]
        );
        let mut all_same: Vec<u64> = vec![7, 7, 7, 7];
        rt::vec_tests::dedup_0(&mut all_same);
        assert!(all_same == vec![7]);
        let mut dec: Vec<u64> = vec![10, 12, 21, 29, 30, 35, 11];
        rt::vec_tests::dedup_decade_0(&mut dec);
        assert!(dec == vec![10, 21, 30, 11]);
        Ok(())
    });
}

// std/vec_tests.blood
#[test]
#[cfg(test)]
fn vec_copy_within_matches_a_reference_slice_copy_and_isolates_clones() {
    fn run(seed: u64) -> TestResult {
        let mut t = Tape::fresh(seed);
        for _ in 0u64..80 {
            let n = t.pick(32);
            let mut v: Vec<u64> = Vec::with_capacity((n + t.pick(8)) as usize);
            let mut orig: Vec<u64> = Vec::with_capacity(n as usize);
            let mut want: Vec<u64> = Vec::with_capacity(n as usize);
            for _ in 0..n {
                let x = t.pick(1000);
                v.push(x);
                orig.push(x);
                want.push(x);
            }
            let snap = rt::clone_vec(&v);
            let count = t.pick(n + 1);
            let at = t.pick(n - count + 1);
            let from = t.pick(n - count + 1);
            for k in 0..count {
                set_at(&mut want, at + k, orig[(from + k) as usize])?;
            }
            copy_within(&mut v, at, from, count);
            assert!(v == want);
            assert!(snap == orig);
            rt::vec_tests::copy_within_0(&mut orig, at, from, count);
            assert!(orig == want);
        }
        Ok(())
    }
    rt::testing::check(|| (0..8).try_for_each(run));
}

// std/vec_tests.blood
#[test]
#[cfg(test)]
fn vec_index_of_contains_and_binary_search_match_across_block_and_length_boundaries() {
    rt::testing::check(|| {
        for &n in rt::vec_tests::BLOCK_LENS.iter() {
            let v = (0..n).map(|i| i * 7 + 3).collect::<Vec<_>>();
            assert!(!rt::vec_::contains(&v, &999999));
            assert!(
                (match 'try_2: {
                    let _ = match rt::vec_::index_of(&v, &999999) {
                        Ok(v) => v,
                        Err(e) => break 'try_2 Err(e),
                    };
                    Ok(false)
                } {
                    Ok(v) => v,
                    Err(NotFound {}) => true,
                })
            );
            for i in 0..n {
                assert!(rt::vec_::contains(&v, &(i * 7 + 3)));
                assert_eq!(rt::vec_::index_of(&v, &(i * 7 + 3))?, i);
            }
        }
        let words = (0..35u64)
            .map(|i| rt::vec_tests::row_text(i))
            .collect::<Vec<_>>();
        for &i in [0u64, 15, 16, 34].iter() {
            assert!(
                words
                    .iter()
                    .any(|item__| item__ == &rt::vec_tests::row_text(i))
            );
            assert_eq!(rt::vec_::index_of(&words, &rt::vec_tests::row_text(i))?, i);
        }
        assert!(!words.iter().any(|item__| item__ == "row-35"));
        for n in 0..=65u64 {
            let v = (0..n).map(|i| i * 4 + 10).collect::<Vec<_>>();
            assert!(
                (match 'try_6: {
                    let _ = match rt::vec_tests::bsearch_0(&v, &0) {
                        Ok(v) => v,
                        Err(e) => break 'try_6 Err(e),
                    };
                    Ok(false)
                } {
                    Ok(v) => v,
                    Err(NotFound {}) => true,
                })
            );
            assert!(
                (match 'try_7: {
                    let _ = match rt::vec_tests::bsearch_0(&v, &9) {
                        Ok(v) => v,
                        Err(e) => break 'try_7 Err(e),
                    };
                    Ok(false)
                } {
                    Ok(v) => v,
                    Err(NotFound {}) => true,
                })
            );
            for i in 0..n {
                assert_eq!(rt::vec_tests::bsearch_0(&v, &(i * 4 + 10))?, i);
                assert!(
                    (match 'try_9: {
                        let _ = match rt::vec_tests::bsearch_0(&v, &(i * 4 + 11)) {
                            Ok(v) => v,
                            Err(e) => break 'try_9 Err(e),
                        };
                        Ok(false)
                    } {
                        Ok(v) => v,
                        Err(NotFound {}) => true,
                    })
                );
            }
        }
        let dups: Vec<u64> = vec![1, 5, 5, 5, 5, 9, 9, 12];
        let d5 = rt::vec_::binary_search(&dups, &5)?;
        let d9 = rt::vec_::binary_search(&dups, &9)?;
        assert!(d5 >= 1 && d5 <= 4);
        assert_eq!(dups[d5 as usize], 5);
        assert!(d9 >= 5 && d9 <= 6);
        assert_eq!(dups[d9 as usize], 9);
        let ws: Vec<Str> = vec![
            Str::lit("alpha"),
            Str::lit("beta"),
            Str::lit("gamma"),
            Str::lit("omega"),
        ];
        assert_eq!(rt::vec_::binary_search(&ws, &Str::lit("alpha"))?, 0);
        assert_eq!(rt::vec_::binary_search(&ws, &Str::lit("gamma"))?, 2);
        assert_eq!(rt::vec_::binary_search(&ws, &Str::lit("omega"))?, 3);
        assert!(
            (match 'try_10: {
                let _ = match rt::vec_::binary_search(&ws, &Str::lit("delta")) {
                    Ok(v) => v,
                    Err(e) => break 'try_10 Err(e),
                };
                Ok(false)
            } {
                Ok(v) => v,
                Err(NotFound {}) => true,
            })
        );
        Ok(())
    });
}

// std/vec_tests.blood
#[test]
#[cfg(test)]
fn a_const_baked_in_the_vm_matches_the_same_bulk_moves_run_natively() {
    rt::testing::check(|| {
        assert_eq!((*rt::vec_tests::BULK_ROUND), 231);
        assert_eq!(rt::vec_tests::bulk_round(), 231);
        Ok(())
    });
}

// std/vec_tests.blood
#[test]
#[cfg(test)]
fn push_bytes_matches_byte_by_byte_copies_across_lengths_offsets_and_growth_edges() {
    rt::testing::check(|| {
        let src = (0..300u64).map(|i| (i * 37 + 11) as u8).collect::<Vec<_>>();
        let view = &src[..];
        let pre: Vec<u8> = vec![9, 8, 7, 6, 5, 4, 3];
        for n in 0..=64u64 {
            rt::vec_tests::check_push_case(&Vec::new(), view, 0, n, 0);
            rt::vec_tests::check_push_case(&pre, view, 0, n, pre.len() as u64);
            for d in 0..3u64 {
                rt::vec_tests::check_push_case(&vec![0xAA, 0xBB, 0xCC], view, 0, n, 2 + n + d);
            }
        }
        for &n in rt::vec_tests::PUSH_BULK_LENS.iter() {
            rt::vec_tests::check_push_case(&Vec::new(), view, 0, n, 0);
            rt::vec_tests::check_push_case(&pre, view, 0, n, pre.len() as u64);
        }
        for off in 0..16u64 {
            for n in 0..=20u64 {
                rt::vec_tests::check_push_case(&Vec::new(), view, off, n, 0);
            }
        }
        for start in 0..=33u64 {
            let head = (0..start).map(|i| (i * 3 + 1) as u8).collect::<Vec<_>>();
            for n in 0..=20u64 {
                rt::vec_tests::check_push_case(&head, view, 0, n, start);
            }
        }
        let mut bytes: Vec<u8> = vec![1, 2, 3];
        buf_reserve(&mut bytes, 4);
        bytes.extend_from_slice(&vec![4, 5]);
        let tail_b: Vec<u8> = vec![200, 201];
        bytes.extend_from_slice(&tail_b);
        assert!(bytes == vec![1, 2, 3, 4, 5, 200, 201]);
        Ok(())
    });
}

// std/vec_tests.blood
#[test]
#[cfg(test)]
fn write_spare_u8_and_write_zeroed_u8_handle_poison_warm_reuse_rollback_and_clone_isolation() {
    rt::testing::check(|| {
        let mut empty: Vec<u8> = Vec::new();
        assert_eq!(rt::vec_tests::write_spare_empty_0(&mut empty), 0);
        assert_eq!(rt::vec_tests::write_zeroed_empty_0(&mut empty), 0);
        assert!(empty.is_empty());
        // Free a 24-byte 0xA5 block first to attempt reuse; write_spare_u8 commits nothing on an empty write.
        // Free a 24-byte 0xA5 block first to attempt reuse; write_spare_u8 commits nothing on an empty write.
        for _ in 0..8u64 {
            {
                let victim: Vec<u8> = vec![0xA5; 24];
                assert_eq!(std::hint::black_box::<u8>(victim[0]), 0xA5);
            }
            let mut poc: Vec<u8> = Vec::new();
            assert_eq!(
                write_spare(&mut poc, 24, |w| {
                    assert_eq!(w.capacity(), 24);
                    assert_eq!(w.written_len(), 0);
                    assert_eq!(w.total_len(), 0);
                    assert_eq!(w.written().len() as u64, 0);
                    assert_eq!(w.history().len() as u64, 0);
                }),
                0
            );
            assert!(poc.is_empty());
        }
        // Free a 24-byte 0xA5 block immediately before write_zeroed_u8 to attempt reuse; fresh bytes read as zero.
        // Free a 24-byte 0xA5 block immediately before write_zeroed_u8 to attempt reuse; fresh bytes read as zero.
        for _ in 0..8u64 {
            {
                let victim: Vec<u8> = vec![0xA5; 24];
                assert_eq!(std::hint::black_box::<u8>(victim[0]), 0xA5);
            }
            let mut fresh: Vec<u8> = Vec::new();
            assert_eq!(
                rt::sure(rt::write_zeroed_u8(
                    &mut fresh,
                    24,
                    |dst| -> Result<_, std::convert::Infallible> {
                        assert_eq!(dst.len() as u64, 24);
                        for i in 0..24u64 {
                            assert_eq!(dst[i as usize], 0);
                        }
                        Ok(24)
                    }
                )),
                24
            );
            assert_eq!(fresh.len() as u64, 24);
            for &b in fresh.iter() {
                assert_eq!(b, 0);
            }
        }
        let mut v = Vec::<u8>::with_capacity(4);
        v.extend_from_slice(b"ok");
        assert_eq!(
            write_spare(&mut v, 2, |w| {
                assert_eq!(w.capacity(), 2);
                assert_eq!(w.remaining(), 2);
                w.push(49);
                w.push(50);
                assert_eq!(w.remaining(), 0);
            }),
            2
        );
        assert!(&v == b"ok12");
        assert_eq!(
            write_spare(&mut v, 256, |w| {
                assert_eq!(w.capacity(), 256);
                assert_eq!(w.total_len(), 4);
                w.copy_within(4, 2);
                w.push(90);
            }),
            3
        );
        assert!(&v == b"ok12okZ");
        assert_eq!(
            write_spare(&mut v, 16, |w| {
                assert_eq!(w.remaining(), 16);
            }),
            0
        );
        let err_at = match 'try_5: {
            let _ = match rt::write_spare_or(&mut v, 64, |w| -> Result<_, Malformed> {
                w.push(0xAA);
                let mut tmp: [u8; 4] = [0u8; 4];
                let _ = rt::enc::hex_decode("0g", &mut tmp)?;
                Ok(())
            }) {
                Ok(v) => v,
                Err(e) => break 'try_5 Err(e),
            };
            Ok(999)
        } {
            Ok(v) => v,
            Err(Malformed { at }) => at,
        };
        assert_eq!(err_at, 1);
        assert!(&v == b"ok12okZ");
        assert_eq!(write_spare(&mut v, 2, |w| w.push(33)), 1);
        assert!(&v == b"ok12okZ!");
        let mut warm: Vec<u8> = vec![0x5A; 100];
        warm.truncate(3);
        assert_eq!(rt::vec_tests::write_zeroed_warm_0(&mut warm, 73), 73);
        assert_eq!(warm.len() as u64, 76);
        assert_eq!(warm[2], 0x5A);
        assert_eq!(warm[3], 0x11);
        assert_eq!(warm[4], 0);
        assert_eq!(warm[75], 0x7F);
        assert!(
            (match 'try_6: {
                let _ = match rt::write_zeroed_u8(&mut warm, 16, |dst| -> Result<_, Malformed> {
                    dst[0] = 0xEE;
                    let _ = rt::enc::hex_decode("zz", dst)?;
                    Ok(16)
                }) {
                    Ok(v) => v,
                    Err(e) => break 'try_6 Err(e),
                };
                Ok(false)
            } {
                Ok(v) => v,
                Err(Malformed { .. }) => true,
            })
        );
        assert_eq!(warm.len() as u64, 76);
        let a: Vec<u8> = vec![65, 66, 67, 68];
        let mut c = rt::clone_vec(&a);
        c.truncate(1);
        assert_eq!(
            write_spare(&mut c, 2, |w| {
                w.push(120);
                w.push(121);
            }),
            2
        );
        assert!(&a == b"ABCD");
        assert!(&c == b"Axy");
        let mut lit: Vec<u8> = vec![65, 66, 67, 68];
        lit.truncate(1);
        assert_eq!(
            rt::sure(rt::write_zeroed_u8(
                &mut lit,
                2,
                |dst| -> Result<_, std::convert::Infallible> {
                    assert_eq!(dst[0], 0);
                    assert_eq!(dst[1], 0);
                    dst[1] = 50;
                    Ok(2)
                }
            )),
            2
        );
        assert!(lit == vec![65, 0, 50]);
        Ok(())
    });
}

// std/vec_tests.blood
#[test]
#[cfg(test)]
fn byte_buffer_writes_match_a_plain_byte_oracle_across_random_chunks_and_rollbacks() {
    fn run(seed: u64) -> TestResult {
        let mut t = Tape::fresh(seed);
        let mut v: Vec<u8> = Vec::new();
        let mut r: Vec<u8> = Vec::new();
        for _ in 0u64..60 {
            let snap = rt::clone_vec(&v);
            let prev = rt::clone_vec(&r);
            match t.pick(4) {
                0 => {
                    let cn = t.pick(34);
                    let chunk = (0..cn).map(|_| t.pick(256) as u8).collect::<Vec<_>>();
                    if t.bool() {
                        v.extend_from_slice(&chunk);
                    } else {
                        v.extend_from_slice(&chunk);
                    }
                    for &b in chunk.iter() {
                        r.push(b);
                    }
                }
                1 => {
                    let cap = t.pick(40);
                    let lit_n = t.pick(cap + 1);
                    let base = t.pick(256);
                    let cur = r.len() as u64 + lit_n;
                    let rem = cap - lit_n;
                    let do_copy = cur > 0 && rem > 0 && t.bool();
                    let dist = if cur > 0 { 1 + t.pick(cur) } else { 1 };
                    let cn = if rem > 0 { 1 + t.pick(rem.min(16)) } else { 0 };
                    let fail_now = t.bool();
                    let want_n = lit_n + (if do_copy { cn } else { 0 });
                    let wrote: Option<u64> = match 'try_3: {
                        let n_out = match rt::write_spare_or(&mut v, cap, |w| -> Result<_, Boom> {
                            assert_eq!(w.capacity(), cap);
                            assert_eq!(w.written_len(), 0);
                            assert_eq!(w.remaining(), cap);
                            assert_eq!(w.total_len(), r.len() as u64);
                            assert_eq!(w.history().len() as u64, r.len() as u64);
                            for k in 0..lit_n {
                                w.push((base + k) as u8);
                            }
                            if do_copy {
                                w.copy_within(dist, cn);
                            }
                            assert_eq!(w.written_len(), want_n);
                            assert_eq!(w.remaining(), cap - want_n);
                            assert_eq!(w.total_len(), r.len() as u64 + want_n);
                            assert_eq!(w.written().len() as u64, want_n);
                            assert_eq!(w.history().len() as u64, r.len() as u64 + want_n);
                            if fail_now {
                                rt::vec_tests::trip()?;
                            };
                            Ok(())
                        }) {
                            Ok(v) => v,
                            Err(e) => break 'try_3 Err(e),
                        };
                        Ok(Some(n_out))
                    } {
                        Ok(v) => v,
                        Err(Boom {}) => None,
                    };
                    if fail_now {
                        assert!(matches!(wrote, None));
                    } else {
                        assert!(wrote == Some(want_n));
                        for k in 0..lit_n {
                            r.push((base + k) as u8);
                        }
                        if do_copy {
                            for _ in 0..cn {
                                let b = r[(r.len() as u64 - dist) as usize];
                                r.push(b);
                            }
                        }
                    }
                }
                2 => {
                    let cap = t.pick(32);
                    let take_n = t.pick(cap + 1);
                    let fill = t.pick(256) as u8;
                    let fail_now = t.bool();
                    let wrote: Option<u64> = match 'try_7: {
                        let n_out =
                            match rt::write_zeroed_u8(&mut v, cap, |dst| -> Result<_, Boom> {
                                assert_eq!(dst.len() as u64, cap);
                                for i in 0..cap {
                                    assert_eq!(dst[i as usize], 0);
                                }
                                for i in 0..take_n {
                                    dst[i as usize] = fill;
                                }
                                if fail_now {
                                    rt::vec_tests::trip()?;
                                }
                                Ok(take_n)
                            }) {
                                Ok(v) => v,
                                Err(e) => break 'try_7 Err(e),
                            };
                        Ok(Some(n_out))
                    } {
                        Ok(v) => v,
                        Err(Boom {}) => None,
                    };
                    if fail_now {
                        assert!(matches!(wrote, None));
                    } else {
                        assert!(wrote == Some(take_n));
                        for _ in 0..take_n {
                            r.push(fill);
                        }
                    }
                }
                _ => {
                    if !r.is_empty() {
                        let keep = t.pick(r.len() as u64 + 1);
                        v.truncate(keep as usize);
                        r.truncate(keep as usize);
                    }
                }
            }
            assert!(v == r);
            assert!(snap == prev);
        }
        assert!(v == r);
        Ok(())
    }
    rt::testing::check(|| (0..8).try_for_each(run));
}

// std/vec_tests.blood
#[test]
#[cfg(test)]
fn vec_sort_and_sort_by_stay_stable_across_size_classes_thresholds_and_alloc_tiers() {
    rt::testing::check(|| {
        let _native_route = Str::with_capacity(8);
        for &n in rt::vec_tests::SORT_REF_LENS.iter() {
            for mode in 0..5u64 {
                let mut v = (0..n)
                    .map(|i| {
                        rt::vec_tests::ord_key(
                            mode,
                            i,
                            n,
                            n.wrapping_mul(2654435761).wrapping_add(mode * 1000003 + 7),
                        )
                    })
                    .collect::<Vec<_>>();
                let mut r = rt::clone_vec(&v);
                rt::vec_tests::ref_sort(&mut r)?;
                rt::vec_::sort(&mut v);
                assert!(v == r);
            }
        }
        for &n in rt::vec_tests::SORT_SMALL_LENS.iter() {
            for mode in 0..6u64 {
                let mut sm = rt::vec_tests::build_small_rows(
                    mode,
                    n,
                    1442695040888963407u64.wrapping_add(n * 97),
                );
                rt::vec_tests::sort_by_tier(&mut sm, n, mode);
                rt::vec_tests::check_small_stable(&sm, n);
            }
        }
        for &n in rt::vec_tests::SORT_BIG_LENS.iter() {
            for mode in 0..6u64 {
                let mut bg =
                    rt::vec_tests::build_rows(mode, n, 0x9e3779b97f4a7c15u64.wrapping_add(n * 131));
                rt::vec_tests::sort_by_tier(&mut bg, n, mode);
                rt::vec_tests::check_row_stable(&bg, n);
            }
        }
        for &n in rt::vec_tests::SORT_BY_LENS.iter() {
            for mode in 0..6u64 {
                let mut bg =
                    rt::vec_tests::build_rows(mode, n, 0x517cc1b727220a95u64.wrapping_add(n * 97));
                if n <= 256 {
                    rt::vec_tests::sort_by_row_0(&mut bg);
                } else {
                    rt::sure(rt::vec_::sort_by(
                        &mut bg,
                        |a, b| -> Result<_, std::convert::Infallible> { Ok(a.key.cmp(&b.key)) },
                    ));
                }
                rt::vec_tests::check_row_stable(&bg, n);
            }
        }
        let mut nested: Vec<Vec<u64>> = (0..33u64).map(|i| vec![i % 3, i]).collect::<Vec<_>>();
        rt::vec_::sort(&mut nested);
        assert_eq!(nested.len() as u64, 33);
        for p in 0..33u64 {
            let g = p / 11;
            assert!(nested[p as usize] == vec![g, g + 3 * (p % 11)]);
        }
        let mut tagged = (0..24u64)
            .map(|i| TaggedRow {
                key: rt::vec_tests::row_text((23 - i) % 5),
                tags: vec![rt::vec_tests::row_text(i)],
                n: i,
            })
            .collect::<Vec<_>>();
        rt::sure(rt::vec_::sort_by(
            &mut tagged,
            |a, b| -> Result<_, std::convert::Infallible> {
                Ok(a.key.cmp(&b.key).then(a.n.cmp(&b.n)))
            },
        ));
        assert_eq!(tagged.len() as u64, 24);
        for i in 1..24u64 {
            let o = tagged[(i - 1) as usize].key.cmp(&tagged[i as usize].key);
            assert!(!matches!(o, Ordering::Greater));
            assert!(
                (!matches!(o, Ordering::Equal)
                    || tagged[(i - 1) as usize].n < tagged[i as usize].n)
            );
        }
        rt::sure(rt::vec_::sort_by(
            &mut tagged,
            |a, b| -> Result<_, std::convert::Infallible> { Ok(a.tags.cmp(&b.tags)) },
        ));
        assert_eq!(tagged.len() as u64, 24);
        for i in 1..24u64 {
            assert!(!matches!(
                tagged[(i - 1) as usize].tags.cmp(&tagged[i as usize].tags),
                Ordering::Greater
            ));
        }
        for &n in [16u64, 17, 33, 64, 65, 100, 128, 256, 257, 300].iter() {
            let mut orig = rt::vec_tests::build_rows(3, n, 1);
            let snap = rt::clone_vec(&orig);
            rt::sure(rt::vec_::sort_by(
                &mut orig,
                |a, b| -> Result<_, std::convert::Infallible> { Ok(a.key.cmp(&b.key)) },
            ));
            rt::vec_tests::check_row_stable(&orig, n);
            for i in 0..n {
                assert_eq!(snap[i as usize].tag, i);
                assert_eq!(&*snap[i as usize].text, &*rt::vec_tests::row_text(i));
            }
        }
        for &n in [16u64, 100, 300].iter() {
            let mut orig: Vec<u64> = Vec::with_capacity(n as usize);
            for i in 0..n {
                orig.push(n - i);
            }
            let snap = rt::clone_vec(&orig);
            rt::vec_::sort(&mut orig);
            for i in 0..n {
                assert_eq!(orig[i as usize], i + 1);
                assert_eq!(snap[i as usize], n - i);
            }
        }
        Ok(())
    });
}

// std/vec_tests.blood
#[test]
#[cfg(test)]
fn vec_sort_agrees_across_insertion_stack_and_heap_thresholds_in_vm_evaluation() {
    rt::testing::check(|| {
        for &n in [0u64, 1, 2, 32, 33, 100, 256, 257].iter() {
            for &mode in [0u64, 2, 3, 5].iter() {
                let mut sm = rt::vec_tests::build_small_rows(mode, n, 17 + n * 31);
                rt::vec_::sort(&mut sm);
                rt::vec_tests::check_small_stable(&sm, n);
            }
        }
        let mut bg = rt::vec_tests::build_rows(3, 40, 1);
        rt::vec_::sort(&mut bg);
        rt::vec_tests::check_row_stable(&bg, 40);
        Ok(())
    });
}

// std/vec_tests.blood
#[test]
#[cfg(test)]
fn vec_retain_and_dedup_by_preserve_the_whole_vector_on_failure_before_any_removal() {
    rt::testing::check(|| {
        rt::vec_tests::check_compaction_failure(10, &vec![10, 20, 21, 22, 30, 31, 40]);
        rt::vec_tests::check_compaction_failure(20, &vec![10, 20, 21, 22, 30, 31, 40]);
        rt::vec_tests::check_compaction_failure(21, &vec![10, 20, 21, 22, 30, 31, 40]);
        Ok(())
    });
}

// std/vec_tests.blood
#[test]
#[cfg(test)]
fn vec_retain_and_dedup_by_keep_the_failing_item_and_untouched_tail_after_removals() {
    rt::testing::check(|| {
        rt::vec_tests::check_compaction_failure(30, &vec![10, 20, 30, 31, 40]);
        rt::vec_tests::check_compaction_failure(31, &vec![10, 20, 30, 31, 40]);
        rt::vec_tests::check_compaction_failure(40, &vec![10, 20, 30, 40]);
        Ok(())
    });
}

// std/vec_tests.blood
#[test]
#[cfg(test)]
fn vec_retain_and_dedup_by_preserve_owned_strings_when_a_callback_fails_after_a_swap() {
    rt::testing::check(|| {
        let mut vr: Vec<Str> = vec![
            rt::vec_tests::owned_text("heap_string_alpha_0123456789"),
            rt::vec_tests::owned_text("heap_string_beta_0123456789"),
            rt::vec_tests::owned_text("heap_string_gamma_0123456789"),
            rt::vec_tests::owned_text("heap_string_delta_0123456789"),
        ];
        assert!(
            (match 'try_1: {
                match rt::vec_::retain(&mut vr, |s| -> Result<_, Boom> {
                    if s.contains("gamma") {
                        rt::vec_tests::trip()?;
                    }
                    Ok(s.contains("beta"))
                }) {
                    Ok(v) => v,
                    Err(e) => break 'try_1 Err(e),
                };
                Ok(false)
            } {
                Ok(v) => v,
                Err(Boom {}) => true,
            })
        );
        assert_eq!(vr.len() as u64, 3);
        assert!(
            vr == vec![
                Str::lit("heap_string_beta_0123456789"),
                Str::lit("heap_string_gamma_0123456789"),
                Str::lit("heap_string_delta_0123456789")
            ]
        );
        let mut vd: Vec<Str> = vec![
            rt::vec_tests::owned_text("dup_long_string_aaaa_0123456789"),
            rt::vec_tests::owned_text("dup_long_string_aaaa_0123456789"),
            rt::vec_tests::owned_text("dup_long_string_bbbb_0123456789"),
            rt::vec_tests::owned_text("dup_long_string_cccc_0123456789"),
        ];
        assert!(
            (match 'try_2: {
                match rt::vec_::dedup_by(&mut vd, |a, b| -> Result<_, Boom> {
                    if b.contains("cccc") {
                        rt::vec_tests::trip()?;
                    }
                    Ok(a == b)
                }) {
                    Ok(v) => v,
                    Err(e) => break 'try_2 Err(e),
                };
                Ok(false)
            } {
                Ok(v) => v,
                Err(Boom {}) => true,
            })
        );
        assert_eq!(vd.len() as u64, 3);
        assert!(
            vd == vec![
                Str::lit("dup_long_string_aaaa_0123456789"),
                Str::lit("dup_long_string_bbbb_0123456789"),
                Str::lit("dup_long_string_cccc_0123456789")
            ]
        );
        Ok(())
    });
}

// std/vec_tests.blood
#[test]
#[cfg(test)]
fn vec_retain_and_dedup_by_preserve_nested_buffers_when_a_callback_fails_after_a_swap() {
    rt::testing::check(|| {
        let mut rows: Vec<Vec<u8>> =
            vec![vec![0, 0], vec![0, 1], vec![1, 2], vec![1, 3], vec![2, 4]];
        let mut retained = rt::clone_vec(&rows);
        assert!(
            (match 'try_1: {
                match rt::vec_::retain(&mut retained, |row| -> Result<_, Boom> {
                    if row[1] == 3 {
                        rt::vec_tests::trip()?;
                    }
                    Ok(row[1] % 2 == 0)
                }) {
                    Ok(v) => v,
                    Err(e) => break 'try_1 Err(e),
                };
                Ok(false)
            } {
                Ok(v) => v,
                Err(Boom {}) => true,
            })
        );
        assert!(retained == vec![vec![0, 0], vec![1, 2], vec![1, 3], vec![2, 4]]);
        assert!(
            (match 'try_2: {
                match rt::vec_::dedup_by(&mut rows, |a, b| -> Result<_, Boom> {
                    if b[1] == 3 {
                        rt::vec_tests::trip()?;
                    }
                    Ok(a[0] == b[0])
                }) {
                    Ok(v) => v,
                    Err(e) => break 'try_2 Err(e),
                };
                Ok(false)
            } {
                Ok(v) => v,
                Err(Boom {}) => true,
            })
        );
        assert!(rows == retained);
        Ok(())
    });
}

// std/vec_tests.blood
#[test]
#[cfg(test)]
fn vec_retain_and_dedup_by_skip_empty_inputs_and_only_retain_visits_a_singleton() {
    rt::testing::check(|| {
        let mut words: Vec<Str> = Vec::new();
        rt::vec_::retain(&mut words, |_| -> Result<_, Boom> {
            rt::vec_tests::trip()?;
            Ok(false)
        })?;
        rt::vec_::dedup_by(&mut words, |_, _| -> Result<_, Boom> {
            rt::vec_tests::trip()?;
            Ok(true)
        })?;
        assert_eq!(words.len() as u64, 0);
        words.push(rt::vec_tests::owned_text("heap_string_alpha_0123456789"));
        assert!(
            (match 'try_1: {
                match rt::vec_::retain(&mut words, |_| -> Result<_, Boom> {
                    rt::vec_tests::trip()?;
                    Ok(false)
                }) {
                    Ok(v) => v,
                    Err(e) => break 'try_1 Err(e),
                };
                Ok(false)
            } {
                Ok(v) => v,
                Err(Boom {}) => true,
            })
        );
        assert!(words == vec![Str::lit("heap_string_alpha_0123456789")]);
        rt::vec_::dedup_by(&mut words, |_, _| -> Result<_, Boom> {
            rt::vec_tests::trip()?;
            Ok(true)
        })?;
        assert!(words == vec![Str::lit("heap_string_alpha_0123456789")]);
        Ok(())
    });
}

// std/vec_tests.blood
#[test]
#[cfg(test)]
fn vec_retain_and_dedup_by_preserve_heap_owners_across_a_forwarded_failure() {
    rt::testing::check(|| {
        let mut words: Vec<Str> = Vec::new();
        let mut rows: Vec<Vec<u8>> = Vec::new();
        for i in 0u64..5 {
            words.push(rt::text(&[&"heap_string_0123456789_", &i]));
            let id = i as u8;
            rows.push(vec![id / 2, id]);
        }
        assert!(matches!(
            rt::vec_tests::run_retain_boom(&mut words, "3"),
            Err(_)
        ));
        assert!(
            words
                == vec![
                    Str::lit("heap_string_0123456789_1"),
                    Str::lit("heap_string_0123456789_3"),
                    Str::lit("heap_string_0123456789_4")
                ]
        );
        assert!(matches!(
            rt::vec_tests::run_dedup_by_boom(&mut rows, 3),
            Err(_)
        ));
        assert!(rows == vec![vec![0, 0], vec![1, 2], vec![1, 3], vec![2, 4]]);
        Ok(())
    });
}

// std/vec_tests.blood
#[test]
#[cfg(test)]
fn vec_retain_and_dedup_by_handle_failure_before_the_first_swap() {
    rt::testing::check(|| {
        let mut words: Vec<Str> = vec![Str::lit("0"), Str::lit("1"), Str::lit("2")];
        assert!(matches!(
            rt::vec_tests::run_retain_boom(&mut words, "0"),
            Err(_)
        ));
        assert!(words == vec![Str::lit("0"), Str::lit("1"), Str::lit("2")]);
        let mut owned = rt::clone_vec(&words);
        assert!(matches!(
            rt::vec_tests::run_retain_boom(&mut owned, "1"),
            Err(_)
        ));
        assert!(owned == vec![Str::lit("1"), Str::lit("2")]);
        let mut rows: Vec<Vec<u8>> = vec![vec![1, 0], vec![1, 1], vec![2, 2]];
        assert!(matches!(
            rt::vec_tests::run_dedup_by_boom(&mut rows, 1),
            Err(_)
        ));
        assert!(rows == vec![vec![1, 0], vec![1, 1], vec![2, 2]]);
        let mut copy = rt::clone_vec(&rows);
        assert!(matches!(
            rt::vec_tests::run_dedup_by_boom(&mut copy, 2),
            Err(_)
        ));
        assert!(copy == vec![vec![1, 0], vec![2, 2]]);
        Ok(())
    });
}

// std/vec_tests.blood
#[test]
#[cfg(test)]
fn vec_with_capacity_and_reserve_honor_allocation_budgets() {
    rt::testing::check(|| {
        // Native routing: the BIR VM does not preserve reserved byte capacity on buf<u8>.
        // Native routing: the BIR VM does not preserve reserved byte capacity on buf<u8>.
        let _native_route = Str::with_capacity(8);
        let mut z8 = Vec::<u8>::with_capacity(0);
        z8.push(42);
        let mut bs = Vec::<u8>::with_capacity(1024);
        for i in 0..1024u64 {
            bs.push((i % 251) as u8);
        }
        rt::vec_::reserve_u8(&mut bs, 512);
        for i in 0..512u64 {
            bs.push((i % 199) as u8);
        }
        let mut def_n: Vec<u64> = Vec::with_capacity(512);
        for i in 0..512u64 {
            def_n.push(i * 3);
        }
        let mut def_s: Vec<Str> = Vec::with_capacity(32);
        def_s.push(Str::lit("alpha"));
        def_s.push(Str::lit("beta"));
        assert!(z8 == vec![42]);
        assert_eq!(bs.len() as u64, 1536);
        for i in 0..1024u64 {
            assert_eq!(bs[i as usize], (i % 251) as u8);
        }
        for i in 0..512u64 {
            assert_eq!(bs[(1024 + i) as usize], (i % 199) as u8);
        }
        assert_eq!(def_n.len() as u64, 512);
        assert_eq!(def_n[511], 1533);
        assert!(def_s == vec![Str::lit("alpha"), Str::lit("beta")]);
        let mut b64: Vec<u64> = Vec::new();
        buf_reserve(&mut b64, 1368);
        rt::vec_tests::buf_push_u64_0(&mut b64, 1368, 3, 1);
        let mut ne64: Vec<u64> = Vec::new();
        for i in 0..5u64 {
            ne64.push(i);
        }
        buf_reserve(&mut ne64, 1368);
        rt::vec_tests::buf_push_u64_0(&mut ne64, 1368, 1, 100);
        let mut v64: Vec<u64> = Vec::new();
        buf_reserve(&mut v64, 1368);
        rt::vec_tests::push_u64_0(&mut v64, 1368, 0);
        let mut red: Vec<u64> = Vec::new();
        buf_reserve(&mut red, 64);
        for i in 0..10u64 {
            red.push(i);
        }
        rt::vec_tests::reserve_0(&mut red, 16);
        rt::vec_tests::push_u64_0(&mut red, 16, 10);
        assert_eq!(b64.len() as u64, 1368);
        for i in 0..1368u64 {
            assert_eq!(b64[i as usize], i * 3 + 1);
        }
        assert_eq!(ne64.len() as u64, 1373);
        for i in 0..5u64 {
            assert_eq!(ne64[i as usize], i);
        }
        for i in 0..1368u64 {
            assert_eq!(ne64[(5 + i) as usize], 100 + i);
        }
        assert_eq!(v64.len() as u64, 1368);
        for i in 0..1368u64 {
            assert_eq!(v64[i as usize], i);
        }
        assert_eq!(red.len() as u64, 26);
        for i in 0..26u64 {
            assert_eq!(red[i as usize], i);
        }
        let mut b1: Vec<u8> = Vec::new();
        rt::vec_tests::check_buf_reserve_u8(&mut b1, 1368, 255);
        let mut b2: Vec<u8> = Vec::new();
        for i in 1..=5u64 {
            b2.push(i as u8);
        }
        rt::vec_tests::check_buf_reserve_u8(&mut b2, 1368, 255);
        let mut b3 = rt::vec_tests::RESERVE_SEED.clone();
        rt::vec_tests::check_buf_reserve_u8(&mut b3, 1368, 127);
        let mut b4: Vec<u8> = Vec::new();
        let r4 = heap_allocs();
        rt::vec_tests::buf_reserve_1(&mut b4, 1368);
        assert_eq!(heap_allocs(), r4 + 1);
        rt::vec_tests::buf_reserve_0(&mut b4, 256);
        rt::vec_tests::buf_push_u8_0(&mut b4, 1368, 255, 0);
        let mut b5: Vec<u8> = Vec::new();
        rt::vec_tests::check_buf_reserve_u8(&mut b5, 16384, 255);
        let mut v1: Vec<u8> = Vec::new();
        rt::vec_tests::check_vec_reserve_u8(&mut v1, 1368);
        let mut v2: Vec<u8> = vec![9, 8, 7];
        rt::vec_tests::check_vec_reserve_u8(&mut v2, 1368);
        for i in 0..5u64 {
            assert_eq!(b2[i as usize], (i + 1) as u8);
        }
        for i in 0..3u64 {
            assert_eq!(b3[i as usize], ((i + 1) * 10) as u8);
        }
        assert_eq!((*rt::vec_tests::RESERVE_SEED).len() as u64, 3);
        for i in 0..3u64 {
            assert_eq!(
                (*rt::vec_tests::RESERVE_SEED)[i as usize],
                ((i + 1) * 10) as u8
            );
        }
        assert_eq!(b4.len() as u64, 1368);
        for i in 0..1368u64 {
            assert_eq!(b4[i as usize], (i & 255) as u8);
        }
        assert_eq!(v2[0], 9);
        assert_eq!(v2[1], 8);
        assert_eq!(v2[2], 7);
        Ok(())
    });
}

// std/vec_tests.blood
#[test]
#[cfg(test)]
fn vec_filter_allocates_one_buffer_on_non_empty_input_and_zero_on_empty() {
    rt::testing::check(|| {
        let nums: Vec<u64> = vec![1, 2, 3, 4, 5, 6, 7, 8];
        let a0 = heap_allocs();
        let evens = rt::vec_tests::filter_evens_1(&nums);
        assert_eq!(heap_allocs(), a0 + 1);
        assert!(evens == vec![2, 4, 6, 8]);
        assert!(rt::vec_tests::filter_gt_0(&Vec::new(), 0).is_empty());
        for &case in [(0u64, 8u64), (5, 3), (100, 0)].iter() {
            let (lo, wl) = case;
            assert!(
                rt::vec_tests::filter_gt_1(&nums, lo).len() as u64 == wl,
                "{}",
                rt::text(&[&"filter_gt lo=", &lo])
            );
        }
        Ok(())
    });
}

// std/vec_tests.blood
#[test]
#[cfg(test)]
fn buf_clear_preserves_capacity_with_zero_allocations_and_isolates_clones() {
    rt::testing::check(|| {
        let _native_route = Str::with_capacity(8);
        let mut e64: Vec<u64> = Vec::new();
        let mut e8: Vec<u8> = Vec::new();
        let mut es = Vec::<Str>::new();
        rt::vec_tests::buf_clear_0(&mut e64);
        rt::vec_tests::buf_clear_0(&mut e8);
        rt::vec_tests::buf_clear_0(&mut es);
        assert_eq!(e64.len() as u64, 0);
        assert_eq!(e8.len() as u64, 0);
        assert_eq!(es.len() as u64, 0);
        let mut c64: Vec<u64> = Vec::new();
        for i in 0..64u64 {
            c64.push(i);
        }
        for r in 0..4u64 {
            rt::vec_tests::buf_clear_0(&mut c64);
            assert_eq!(c64.len() as u64, 0);
            rt::vec_tests::buf_clear_0(&mut c64);
            rt::vec_tests::buf_push_u64_0(&mut c64, 64, 1, r * 100);
            assert_eq!(c64.len() as u64, 64);
            assert_eq!(c64[0], r * 100);
            assert_eq!(c64[63], r * 100 + 63);
        }
        let s64 = rt::clone_vec(&c64);
        c64.clear();
        assert_eq!(c64.len() as u64, 0);
        assert_eq!(s64.len() as u64, 64);
        assert_eq!(s64[63], 363);
        let mut c8: Vec<u8> = Vec::new();
        for i in 0..128u64 {
            c8.push(i as u8);
        }
        for r in 0..3u64 {
            let bias = (r + 1) * 37;
            rt::vec_tests::buf_clear_0(&mut c8);
            assert_eq!(c8.len() as u64, 0);
            rt::vec_tests::buf_push_u8_0(&mut c8, 128, 255, bias);
            assert_eq!(c8.len() as u64, 128);
            assert_eq!(c8[0], (bias & 255) as u8);
            assert_eq!(c8[127], ((127 + bias) & 255) as u8);
        }
        let mut cs = Vec::new();
        for i in 0..16u64 {
            cs.push(rt::vec_tests::mixed_text(i * 2 + 1));
        }
        let ss = rt::clone_vec(&cs);
        cs.clear();
        assert_eq!(cs.len() as u64, 0);
        assert_eq!(ss.len() as u64, 16);
        assert_eq!(&*ss[0], &*rt::vec_tests::mixed_text(1));
        for _ in 0..3u64 {
            for _ in 0..16u64 {
                rt::vec_tests::buf_push_0(&mut cs, Str::lit("static-entry"));
            }
            assert_eq!(cs.len() as u64, 16);
            assert_eq!(&*cs[0], "static-entry");
            assert_eq!(&*cs[15], "static-entry");
            rt::vec_tests::buf_clear_0(&mut cs);
            assert_eq!(cs.len() as u64, 0);
        }
        for i in 0..16u64 {
            cs.push(rt::vec_tests::mixed_text(i * 2 + 3));
        }
        assert_eq!(cs.len() as u64, 16);
        assert_eq!(&*cs[15], &*rt::vec_tests::mixed_text(33));
        assert_eq!(&*ss[15], &*rt::vec_tests::mixed_text(31));
        let mut cv: Vec<Vec<u64>> = Vec::new();
        for i in 0..12u64 {
            cv.push(vec![i * 10, i * 10 + 4]);
        }
        let sv = rt::clone_vec(&cv);
        cv.clear();
        assert_eq!(cv.len() as u64, 0);
        assert_eq!(sv.len() as u64, 12);
        assert_eq!(sv[11][1], 114);
        for _ in 0..2u64 {
            for _ in 0..12u64 {
                rt::vec_tests::buf_push_0(&mut cv, Vec::new());
            }
            assert_eq!(cv.len() as u64, 12);
            rt::vec_tests::buf_clear_0(&mut cv);
            assert_eq!(cv.len() as u64, 0);
        }
        for i in 0..12u64 {
            cv.push(vec![i + 500]);
        }
        assert_eq!(cv.len() as u64, 12);
        assert_eq!(cv[11][0], 511);
        assert!(sv[0] == vec![0, 4]);
        let mut fc = rt::vec_tests::RESERVE_SEED.clone();
        fc.clear();
        assert_eq!(fc.len() as u64, 0);
        assert_eq!((*rt::vec_tests::RESERVE_SEED)[2], 30);
        Ok(())
    });
}

// std/vec_tests.blood
#[test]
#[cfg(test)]
fn linear_disposal_and_pre_allocation_cover_tok_linzst_and_atomic() {
    rt::testing::check(|| {
        let ev = Vec::new();
        assert!(ev.is_empty());
        assert_eq!(ev.len() as u64, 0);
        rt::vec_tests::expect_empty_tok(ev);
        let mut pv = Vec::new();
        for &k in [11u64, 22, 33].iter() {
            pv.push(rt::vec_tests::tok(k, &rt::vec_tests::mixed_text(k)));
        }
        assert_eq!(pv.len() as u64, 3);
        assert_eq!((&pv).len() as u64, 3);
        assert_eq!((&pv)[1].id, 22);
        let psum = rt::vec_tests::pop_tok_sum(&mut pv);
        rt::vec_tests::expect_empty_tok(pv);
        assert_eq!(psum, 66);
        let mut nv = Vec::new();
        nv.push(rt::vec_tests::tok(100, &rt::vec_tests::mixed_text(1)));
        nv.push(rt::vec_tests::tok(200, &rt::vec_tests::mixed_text(3)));
        let rsum: u64 = match rt::into_empty(nv) {
            Ok(_) => {
                assert!(false);
                0
            }
            Err(mut rec) => {
                assert_eq!(rec.len() as u64, 2);
                assert!(!rec.is_empty());
                let s = rt::vec_tests::pop_tok_sum(&mut rec);
                rt::vec_tests::expect_empty_tok(rec);
                s
            }
        };
        assert_eq!(rsum, 300);
        let mut dv = Vec::new();
        for &k in [1u64, 2, 3].iter() {
            dv.push(rt::vec_tests::tok(k, &rt::vec_tests::mixed_text(k * 2 + 1)));
        }
        let mut order: u64 = 0;
        dv.into_iter().for_each(|tk| {
            order = order * 10 + rt::vec_tests::drop_tok(tk);
        });
        let de = Vec::new();
        let mut hits: u64 = 0;
        de.into_iter().for_each(|tk| {
            let _ = rt::vec_tests::drop_tok(tk);
            hits += 1;
        });
        assert_eq!(order, 123);
        assert_eq!(hits, 0);
        let mut za = rt::vec_tests::with_capacity_zero_0::<Atomic<u64>>();
        rt::vec_tests::reserve_0(&mut za, 0);
        rt::vec_tests::expect_empty_atom(za);
        let ut = Vec::with_capacity(64);
        assert!(ut.is_empty());
        rt::vec_tests::expect_empty_tok(ut);
        let slab_a0 = heap_allocs();
        let mut slab = rt::vec_tests::with_capacity_1::<Atomic<u64>>(1368);
        assert_eq!(heap_allocs(), slab_a0 + 1);
        assert_eq!(slab.len() as u64, 0);
        rt::vec_tests::push_atom_lin_0(&mut slab, 1368, 5, 3);
        assert_eq!(slab.len() as u64, 1368);
        {
            let view_s = &slab[..];
            assert_eq!(view_s.len() as u64, 1368);
            assert_eq!(view_s[0].load(rt::sync::Ordering::Relaxed), 3);
            assert_eq!(view_s[1367].load(rt::sync::Ordering::Relaxed), 6838);
        }
        assert_eq!(
            rt::vec_tests::drain_atom_sum(slab),
            1368 * 1367 / 2 * 5 + 1368 * 3
        );
        let mut grow: Vec<Atomic<u64>> = Vec::new();
        for i in 0..5u64 {
            grow.push(rt::Atomic::new(i + 10));
        }
        let grow_a0 = heap_allocs();
        rt::vec_tests::reserve_1(&mut grow, 512);
        assert_eq!(heap_allocs(), grow_a0 + 1);
        assert_eq!(grow.len() as u64, 5);
        rt::vec_tests::reserve_0(&mut grow, 256);
        rt::vec_tests::push_atom_lin_0(&mut grow, 512, 1, 100);
        assert_eq!(grow.len() as u64, 517);
        {
            let view_g = &grow[..];
            assert_eq!(view_g[0].load(rt::sync::Ordering::Relaxed), 10);
            assert_eq!(view_g[4].load(rt::sync::Ordering::Relaxed), 14);
            assert_eq!(view_g[5].load(rt::sync::Ordering::Relaxed), 100);
            assert_eq!(view_g[516].load(rt::sync::Ordering::Relaxed), 611);
        }
        assert_eq!(
            rt::vec_tests::drain_atom_sum(grow),
            5 * (10 + 14) / 2 + 512 * (100 + 611) / 2
        );
        let mut toks = Vec::with_capacity(32);
        rt::vec_tests::push_tok_short_0(&mut toks, 32);
        assert_eq!(toks.len() as u64, 32);
        buf_reserve(&mut toks, 16);
        for i in 32..48u64 {
            toks.push(rt::vec_tests::tok(i, &rt::vec_tests::mixed_text(i * 2 + 1)));
        }
        assert_eq!(toks.len() as u64, 48);
        let mut tidx: u64 = 0;
        let mut tsum: u64 = 0;
        toks.into_iter().for_each(|tk| {
            let id = rt::vec_tests::drop_tok(tk);
            assert_eq!(id, tidx);
            tsum += id;
            tidx += 1;
        });
        assert_eq!(tidx, 48);
        assert_eq!(tsum, 47 * 48 / 2);
        let mut ub: Vec<u8> = Vec::with_capacity(64);
        ub.push(7);
        ub.push(9);
        buf_reserve(&mut ub, 64);
        assert!(ub == vec![7, 9]);
        let mut zs = Vec::with_capacity(8);
        for _ in 0..8u64 {
            zs.push(LinZst {});
        }
        let mut zc: u64 = 0;
        zs.into_iter().for_each(|z| {
            rt::vec_tests::drop_zst(z);
            zc += 1;
        });
        assert_eq!(zc, 8);
        Ok(())
    });
}

// std/vec_tests.blood
#[test]
#[cfg(test)]
fn buf_and_vec_discard_apis_work_directly_on_linear_structs() {
    rt::testing::check(|| {
        let mut b = Vec::new();
        let ba0 = heap_allocs();
        rt::vec_tests::buf_reserve_1(&mut b, 4);
        assert_eq!(heap_allocs(), ba0 + 1);
        assert_eq!(b.len() as u64, 0);
        rt::vec_tests::buf_push_0(&mut b, rt::vec_tests::tok(10, "a"));
        {
            let x = rt::vec_tests::tok(20, "b");
            rt::vec_tests::buf_push_0(&mut b, x)
        };
        assert_eq!(b[..2].len() as u64, 2);
        assert_eq!((&b)[1].id, 20);
        b.swap(0, 1);
        let p1 = b.pop().expect("pop of an empty buffer");
        let p0 = b.pop().expect("pop of an empty buffer");
        rt::vec_tests::expect_empty_tok(b);
        let dp1 = rt::vec_tests::drop_tok(p1);
        let dp0 = rt::vec_tests::drop_tok(p0);
        assert_eq!(dp1, 10);
        assert_eq!(dp0, 20);
        let mut ob = vec![LinOrd { id: 77 }];
        let ov = ob.pop().expect("pop of an empty buffer");
        rt::vec_tests::expect_empty_ord(ob);
        assert_eq!(rt::vec_tests::drop_ord(ov), 77);
        let mut lb = Vec::with_capacity(16);
        let lb_e = lb.pop();
        let lb_was_none = match lb_e {
            None => true,
            Some(x) => {
                let _ = rt::vec_tests::drop_byte(x);
                false
            }
        };
        assert!(lb.is_empty());
        assert!(lb_was_none);
        lb.push(LinByte { val: 3 });
        buf_reserve(&mut lb, 32);
        assert_eq!(lb.len() as u64, 1);
        assert_eq!((&lb)[0].val, 3);
        let l0: Option<LinByte> = lb.pop().ok_or(NotFound {}).ok();
        let l0v = match l0 {
            Some(x) => rt::vec_tests::drop_byte(x),
            None => 0,
        };
        lb.push(LinByte { val: 7 });
        let l1 = lb.pop();
        let l1v = match l1 {
            Some(x) => rt::vec_tests::drop_byte(x),
            None => 0,
        };
        rt::vec_tests::expect_empty_byte(lb);
        assert_eq!(l0v, 3);
        assert_eq!(l1v, 7);
        let def_v: Vec<LinOrd> = Default::default();
        assert!(def_v.is_empty());
        rt::vec_tests::expect_empty_ord(def_v);
        let mut v = Vec::with_capacity(4);
        for &id in [30u64, 10, 40, 20].iter() {
            rt::vec_tests::push_0(&mut v, LinOrd { id });
        }
        buf_reserve(&mut v, 2);
        v.push(LinOrd { id: 50 });
        v.swap(0, 1);
        let rm = match remove_at(&mut v, 2) {
            Ok(v) => v,
            Err(NotFound {}) => LinOrd { id: 0 },
        };
        let sr = match swap_remove_at(&mut v, 1) {
            Ok(v) => v,
            Err(NotFound {}) => LinOrd { id: 0 },
        };
        let drm = rt::vec_tests::drop_ord(rm);
        let dsr = rt::vec_tests::drop_ord(sr);
        assert_eq!(drm, 40);
        assert_eq!(dsr, 30);
        v.swap(1, 2);
        v.reverse();
        assert_eq!((&v)[0].id, 50);
        assert_eq!((&v)[2].id, 10);
        v.reverse();
        let mut w = Vec::new();
        for &id in [10u64, 20, 50].iter() {
            w.push(LinOrd { id });
        }
        assert!(v == w);
        assert!(v == w);
        assert!(matches!(v.cmp(&w), Ordering::Equal));
        assert!(
            !({
                let _ = &v;
                false
            })
        );
        assert_eq!(rt::Hash::hash(&v), rt::Hash::hash(&w));
        let needle = LinOrd { id: 20 };
        let io = match rt::vec_::index_of(&v, &needle) {
            Ok(v) => v,
            Err(NotFound {}) => 99,
        };
        let bs = match rt::vec_::binary_search(&v, &needle) {
            Ok(v) => v,
            Err(NotFound {}) => 99,
        };
        let has_n = rt::vec_::contains(&v, &needle);
        let dn = rt::vec_tests::drop_ord(needle);
        assert!(has_n);
        assert_eq!(io, 1);
        assert_eq!(bs, 1);
        assert_eq!(dn, 20);
        let mut seen: u64 = 0;
        rt::vec_::for_each(&v, |t| {
            seen += t.id;
        });
        let folded = rt::vec_::fold(&v, 100u64, |&acc, t| acc + t.id);
        let mu = rt::vec_::map(&v, |t| t.id * 2);
        let ml = rt::vec_::map(&v, |t| LinOrd { id: t.id + 1 });
        assert_eq!(seen, 80);
        assert_eq!(folded, 180);
        assert!(mu == vec![20, 40, 100]);
        assert_eq!(ml.len() as u64, 3);
        assert_eq!((&ml)[0].id, 11);
        assert_eq!((&ml)[1].id, 21);
        assert_eq!((&ml)[2].id, 51);
        assert!(rt::vec_::any(&v, |t| t.id == 50));
        assert!(rt::vec_::all(&v, |t| t.id >= 10));
        assert_eq!(rt::vec_::count(&v, |t| t.id >= 20), 2);
        assert!(matches!(rt::vec_::find_index(&v, |t| t.id == 20), Some(1)));
        let popped = match v.pop().ok_or(NotFound {}) {
            Ok(v) => v,
            Err(NotFound {}) => LinOrd { id: 0 },
        };
        assert_eq!(rt::vec_tests::drop_ord(popped), 50);
        rt::vec_tests::drain_ord(ml);
        rt::vec_tests::drain_ord(v);
        rt::vec_tests::drain_ord(w);
        Ok(())
    });
}

// std/vec_tests.blood
#[test]
#[cfg(test)]
fn vec_discard_apis_preserve_atomic_elements_and_sums() {
    rt::testing::check(|| {
        let mut a: Vec<Atomic<u64>> = Vec::with_capacity(8);
        rt::vec_tests::push_atom_0(&mut a, 8, 3, 0);
        buf_reserve(&mut a, 4);
        a.push(rt::Atomic::new(24));
        {
            let view_a = &a[..];
            assert_eq!(view_a[0].load(rt::sync::Ordering::Relaxed), 0);
            assert_eq!(view_a[7].load(rt::sync::Ordering::Relaxed), 21);
            assert_eq!(view_a[8].load(rt::sync::Ordering::Relaxed), 24);
        }
        let last = match a.pop().ok_or(NotFound {}) {
            Ok(v) => v,
            Err(NotFound {}) => rt::Atomic::new(0),
        };
        assert_eq!(last.into_inner(), 24);
        assert_eq!(a.len() as u64, 8);
        assert_eq!(rt::vec_tests::drain_atom_sum(a), 8 * 7 / 2 * 3);
        let mut ab: Vec<Atomic<u64>> = Vec::new();
        ab.push(rt::Atomic::new(99));
        assert_eq!(rt::vec_tests::drain_atom_sum(ab), 99);
        Ok(())
    });
}

// std/vec_tests.blood
#[test]
#[cfg(test)]
fn linear_option_take_reverse_try_pop_and_try_remove_preserve_labels_with_zero_allocations() {
    rt::testing::check(|| {
        let mut slots = Vec::with_capacity(2);
        slots.push(Some(rt::vec_tests::tok(17, &rt::vec_tests::mixed_text(1))));
        slots.push(None);
        let mut g0_id: u64 = 0;
        let mut g0_lbl: Str = Str::new();
        let g0_ok = match 'try_1: {
            let (id, lbl) =
                rt::vec_tests::unpack_opt_tok(match rt::vec_tests::take_0(&mut slots, 0) {
                    Ok(v) => v,
                    Err(e) => break 'try_1 Err(e),
                });
            g0_id = id;
            g0_lbl = lbl;
            Ok(true)
        } {
            Ok(v) => v,
            Err(NotFound {}) => false,
        };
        let g1_none = match 'try_2: {
            Ok(
                match match rt::vec_tests::take_0(&mut slots, 1) {
                    Ok(v) => v,
                    Err(e) => break 'try_2 Err(e),
                } {
                    None => true,
                    Some(t) => {
                        let _ = rt::vec_tests::drop_tok(t);
                        false
                    }
                },
            )
        } {
            Ok(v) => v,
            Err(NotFound {}) => false,
        };
        let oob = match 'try_3: {
            let ex = match rt::vec_tests::take_0(&mut slots, 2) {
                Ok(v) => v,
                Err(e) => break 'try_3 Err(e),
            };
            let _ = rt::vec_tests::drop_opt_tok(ex);
            Ok(false)
        } {
            Ok(v) => v,
            Err(NotFound {}) => true,
        };
        assert!(g0_ok);
        assert_eq!(g0_id, 17);
        assert_eq!(&*g0_lbl, &*rt::vec_tests::mixed_text(1));
        assert!(g1_none);
        assert!(oob);
        let mut left: u64 = 0;
        slots.into_iter().for_each(|o| {
            left += rt::vec_tests::drop_opt_tok(o);
        });
        assert_eq!(left, 0);
        for &n in [0u64, 1, 2, 5, 8, 9].iter() {
            let mut rv = Vec::new();
            for k in 0..n {
                rv.push(rt::vec_tests::tok(
                    k + 10,
                    &rt::vec_tests::mixed_text(k * 2 + 1),
                ));
            }
            rt::vec_tests::reverse_0(&mut rv);
            let mut idx: u64 = 0;
            rv.into_iter().for_each(|tk| {
                let (id, lbl) = rt::vec_tests::unpack_tok(tk);
                assert_eq!(id, n - 1 - idx + 10);
                assert_eq!(&*lbl, &*rt::vec_tests::mixed_text((n - 1 - idx) * 2 + 1));
                idx += 1;
            });
            assert_eq!(idx, n);
        }
        let mut lv = Vec::new();
        let le = rt::vec_tests::try_pop_0(&mut lv);
        assert_eq!(rt::vec_tests::drop_opt_tok(le), 0);
        lv.push(rt::vec_tests::tok(11, &rt::vec_tests::mixed_text(1)));
        lv.push(rt::vec_tests::tok(22, &rt::vec_tests::mixed_text(3)));
        let pl = rt::vec_tests::try_pop_0(&mut lv);
        let pf = rt::vec_tests::try_pop_0(&mut lv);
        let pn = rt::vec_tests::try_pop_0(&mut lv);
        rt::vec_tests::expect_empty_tok(lv);
        let (ipl, lpl) = rt::vec_tests::unpack_opt_tok(pl);
        let (ipf, lpf) = rt::vec_tests::unpack_opt_tok(pf);
        let dpn = rt::vec_tests::drop_opt_tok(pn);
        assert_eq!(ipl, 22);
        assert_eq!(&*lpl, &*rt::vec_tests::mixed_text(3));
        assert_eq!(ipf, 11);
        assert_eq!(&*lpf, &*rt::vec_tests::mixed_text(1));
        assert_eq!(dpn, 0);
        let mut mv = Vec::new();
        for &k in [1u64, 2, 3].iter() {
            mv.push(rt::vec_tests::tok(k, &rt::vec_tests::mixed_text(k * 2 + 1)));
        }
        let o1 = rt::vec_tests::try_remove_0(&mut mv, 3);
        let o2 = rt::vec_tests::try_remove_0(&mut mv, u64::MAX);
        let rm1 = rt::vec_tests::try_remove_0(&mut mv, 1);
        let rm0 = rt::vec_tests::try_remove_0(&mut mv, 0);
        let rm2 = rt::vec_tests::try_remove_0(&mut mv, 0);
        let rme = rt::vec_tests::try_remove_0(&mut mv, 0);
        rt::vec_tests::expect_empty_tok(mv);
        assert_eq!(rt::vec_tests::drop_opt_tok(o1), 0);
        assert_eq!(rt::vec_tests::drop_opt_tok(o2), 0);
        assert_eq!(rt::vec_tests::drop_opt_tok(rme), 0);
        let (im, lm) = rt::vec_tests::unpack_opt_tok(rm1);
        let (if0, lf0) = rt::vec_tests::unpack_opt_tok(rm0);
        let (il, ll) = rt::vec_tests::unpack_opt_tok(rm2);
        assert_eq!(im, 2);
        assert_eq!(&*lm, &*rt::vec_tests::mixed_text(5));
        assert_eq!(if0, 1);
        assert_eq!(&*lf0, &*rt::vec_tests::mixed_text(3));
        assert_eq!(il, 3);
        assert_eq!(&*ll, &*rt::vec_tests::mixed_text(7));
        Ok(())
    });
}

// std/vec_tests.blood
#[test]
#[cfg(test)]
fn buf_push_le_encodes_widths_0_8_in_little_endian_order() {
    rt::testing::check(|| {
        let mut bb: Vec<u8> = Vec::new();
        assert_eq!((&bb).len() as u64, 0);
        for &case in rt::vec_tests::PUSH_LE_CASES.iter() {
            let (x, w) = case;
            rt::push_le(&mut bb, x, w);
        }
        let bv = &bb[..];
        assert_eq!(bv.len() as u64, 36);
        assert_eq!(bv[0], 0xAA);
        assert_eq!(bv[1], 0xBB);
        assert_eq!(bv[2], 0xCC);
        assert_eq!(bv[3], 0xDD);
        assert_eq!(bv[5], 0xFF);
        assert_eq!(bv[28], 0x11);
        assert_eq!(bv[35], 0x88);
        Ok(())
    });
}

// std/vec_tests.blood
#[test]
#[cfg(test)]
fn buf_view_of_mut_vec_slice_mut_and_vec_view_of_mut_compose_with_par_for_chunks_mut() {
    rt::testing::check(|| {
        let mut b: Vec<u64> = vec![10; 4];
        {
            let bs = &mut b;
            assert_eq!(bs.len() as u64, 4);
            for i in 0..bs.len() as u64 {
                bs[i as usize] += i;
            }
        }
        assert_eq!(b.len() as u64, 4);
        for i in 0..4u64 {
            assert_eq!(b[i as usize], 10 + i);
        }
        let mut sub: Vec<u64> = vec![1, 2, 3, 4, 5];
        {
            let mid = &mut sub[1..4];
            for i in 0..mid.len() as u64 {
                mid[i as usize] *= 10;
            }
        }
        assert!(sub == vec![1, 20, 30, 40, 5]);
        let mut par: Vec<u64> = vec![5; 32];
        {
            let s = &mut par;
            rt::tasks::par_for_chunks_mut::<u64>(s, 8, |ci, chunk| {
                for j in 0..chunk.len() as u64 {
                    chunk[j as usize] += ci * 100 + j;
                }
            });
        }
        for i in 0..32u64 {
            assert_eq!(par[i as usize], 5 + (i / 8) * 100 + (i % 8));
        }
        Ok(())
    });
}

// std/vec_tests.blood
#[test]
#[cfg(test)]
fn vec_try_pop_and_try_remove_stay_testtier_pure() {
    rt::testing::check(|| {
        let mut v: Vec<u64> = vec![1, 2, 3, 4];
        assert!(matches!(rt::vec_::try_remove(&mut v, 4), None));
        assert!(rt::vec_::try_remove(&mut v, 1) == Some(2));
        assert!(v.pop() == Some(4));
        assert!(rt::vec_::try_remove(&mut v, 0) == Some(1));
        assert!(v.pop() == Some(3));
        assert!(matches!(v.pop(), None));
        assert!(matches!(rt::vec_::try_remove(&mut v, 0), None));
        Ok(())
    });
}

// std/vec_tests.blood
#[test]
#[cfg(test)]
fn copy_within_huge_capacities_push_le_and_spare_byte_writers_trap_cleanly() {
    rt::testing::check(|| {
        for &row in rt::vec_tests::COPY_WITHIN_TRAPS.iter() {
            let CopyTrap {
                cap,
                len,
                at,
                from,
                count,
            } = row;
            rt::testing::expect_trap_msg("requires_violation", || {
                let mut v: Vec<u64> = Vec::with_capacity(cap as usize);
                for i in 0..len {
                    v.push(i);
                }
                copy_within(&mut v, at, from, count);
            });
        }
        // Opaque runtime zero prevents compile-time constant folding of trap inputs.
        // Opaque runtime zero prevents compile-time constant folding of trap inputs.
        let z = std::hint::black_box::<u64>(0);
        let cap_max = u64::MAX - z;
        let cap_lim = (1u64 << 48) + z;
        let bad_w = 9 + z;
        rt::testing::expect_trap(|| {
            let _ = Vec::<u64>::with_capacity(cap_max as usize);
        });
        rt::testing::expect_trap(|| {
            let _ = std::hint::black_box(Vec::<u64>::with_capacity(cap_lim as usize));
        });
        rt::testing::expect_trap(|| {
            let _ = Vec::<u64>::with_capacity(cap_max as usize);
        });
        rt::testing::expect_trap(|| {
            let mut v: Vec<u64> = vec![1, 2, 3];
            buf_reserve(&mut v, cap_max);
        });
        rt::testing::expect_trap(|| {
            let mut b: Vec<u8> = Vec::new();
            rt::push_le(&mut b, 0, bad_w);
        });
        rt::testing::expect_trap(|| {
            let v: Vec<Atomic<u64>> = Vec::with_capacity(cap_max as usize);
            let _ = rt::vec_tests::drain_atom_sum(v);
        });
        rt::testing::expect_trap(|| {
            let v: Vec<Atomic<u64>> = Vec::with_capacity(cap_lim as usize);
            let _ = rt::vec_tests::drain_atom_sum(v);
        });
        rt::testing::expect_trap_msg("integer_overflow", || {
            let mut v: Vec<Atomic<u64>> = Vec::new();
            v.push(rt::Atomic::new(1));
            buf_reserve(&mut v, cap_max);
            let _ = rt::vec_tests::drain_atom_sum(v);
        });
        rt::testing::expect_trap_msg("bounds_check", || {
            let mut b: Vec<u8> = Vec::new();
            let _ = write_spare(&mut b, 1, |w| {
                w.push(1);
                w.push(2);
            });
        });
        rt::testing::expect_trap_msg("integer_overflow", || {
            let mut b: Vec<u8> = vec![1];
            let _ = write_spare(&mut b, u64::MAX, |_w| {});
        });
        rt::testing::expect_trap_msg("bounds_check", || {
            let mut b: Vec<u8> = Vec::new();
            let _ = rt::sure(rt::write_zeroed_u8(
                &mut b,
                4,
                |_dst| -> Result<_, std::convert::Infallible> { Ok(5) },
            ));
        });
        rt::testing::expect_trap_msg("bounds_check", || {
            let mut b: Vec<u8> = Vec::new();
            let _ = rt::sure(rt::write_zeroed_u8(
                &mut b,
                0,
                |_dst| -> Result<_, std::convert::Infallible> { Ok(1) },
            ));
        });
        rt::testing::expect_trap_msg("integer_overflow", || {
            let mut b: Vec<u8> = vec![1];
            let _ = rt::sure(rt::write_zeroed_u8(
                &mut b,
                u64::MAX,
                |_dst| -> Result<_, std::convert::Infallible> { Ok(0) },
            ));
        });
        Ok(())
    });
}

// std/vec_tests.blood
#[test]
#[cfg(test)]
fn vec_slice_covers_receivers_clone_generic_fn_ptr_guards_and_budgets() {
    rt::testing::check(|| {
        let w = SliceWrap {
            v: vec![10, 20, 30, 40, 50],
        };
        let rv = &w;
        assert!(w.v[1..4].to_vec() == vec![20, 30, 40]);
        assert!(rv.v[2..5].to_vec() == vec![30, 40, 50]);
        assert!(rt::vec_tests::slice_wrap_clone(&w.v, 1, 4) == vec![20, 30, 40]);
        assert_eq!(rt::vec_tests::slice_wrap_clone(&w.v, 0, 3).len() as u64, 3);
        let mut fp = |xs: &[u8]| xs.to_vec();
        assert!(fp(&(&w.v)[1..4]) == vec![20, 30, 40]);
        assert!(fp(&(&w.v)[2..2]).is_empty());
        let rows: Vec<Vec<u8>> = vec![vec![1, 2, 3, 4], vec![5, 6]];
        assert!(rows[0][1..3].to_vec() == vec![2, 3]);
        let mut calls: u64 = 0;
        let from_cb = rows[0][..rt::vec_tests::slice_run_cb(|| {
            calls += 1;
            3
        }) as usize]
            .to_vec();
        assert!(from_cb == vec![1, 2, 3]);
        assert_eq!(calls, 1);
        let (peek_empty, sub_empty) = rt::vec_tests::slice_borrowed_empty(&w, &rows);
        assert!(peek_empty.is_empty());
        assert!(sub_empty.is_empty());
        assert!(rt::vec_tests::slice_rval_empty(64).is_empty());
        assert!(rt::vec_tests::slice_rval_some(64, 5) == vec![1, 1, 1, 1, 1]);
        let opt: Option<Vec<u8>> = Some(vec![7, 8, 9]);
        let guarded = match opt {
            Some(v) if v[..1].to_vec().len() == 1 => v[1..3].to_vec()[1],
            Some(_) | None => 0,
        };
        assert_eq!(guarded, 9);
        let units: Vec<()> = vec![(), (), ()];
        assert_eq!(units[1..3].to_vec().len() as u64, 2);
        let strs: Vec<Str> = vec![
            Str::lit("a"),
            Str::lit("long-heap-string-past-sso-threshold-1"),
            Str::lit("b"),
        ];
        assert!(
            rt::vec_tests::slice_wrap_clone(&strs, 1, 2)
                == vec![Str::lit("long-heap-string-past-sso-threshold-1")]
        );
        Ok(())
    });
}

// std/vec_tests.blood
#[test]
#[cfg(test)]
fn vec_slice_traps_bounds_check_on_reversed_and_out_of_range_bounds() {
    rt::testing::check(|| {
        for &(lo, hi) in [(2u64, 1u64), (0u64, 4u64), (4u64, 5u64)].iter() {
            rt::testing::expect_trap_msg("bounds_check", || {
                let v: Vec<u8> = vec![1, 2, 3];
                let _ = v[lo as usize..hi as usize].to_vec();
            });
        }
        Ok(())
    });
}
