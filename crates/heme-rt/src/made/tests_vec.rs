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
impl PartialEq for Nil {
    #[inline]
    fn eq(&self, other: &Self) -> bool {
        true
    }
}
#[cfg(test)]
impl Eq for Nil {}

// std/vec_tests.blood
#[cfg(test)]
impl PartialOrd for Nil {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}
#[cfg(test)]
impl Ord for Nil {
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
    rt::testing::check(|| (0..4).try_for_each(run));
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
fn vec_index_of_contains_and_binary_search_match_across_block_and_length_boundaries() {
    rt::testing::check(|| {
        for &n in rt::vec_tests::BLOCK_LENS.iter() {
            let v = (0..n).map(|i| i * 7 + 3).collect::<Vec<_>>();
            assert!(!v.contains(&999999));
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
                assert!(v.contains(&(i * 7 + 3)));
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
        let has_n = v.contains(&needle);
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
