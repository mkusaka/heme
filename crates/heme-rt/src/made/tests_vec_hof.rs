//! Translated from `std.tests.vec_hof`.
pub use crate::made::types::*;
use crate::*;
use std::sync::{Arc, Mutex};

// std/vec_hof_tests.blood
#[test]
#[cfg(test)]
fn filled_gives_each_slot_an_independent_value_and_accepts_zero_slots() {
    rt::testing::check(|| {
        let empty: Vec<Str> = vec![Str::lit("unused"); 0];
        assert!(empty.is_empty());
        let mut rows: Vec<Vec<u64>> = vec![vec![42; 2]; 3];
        rows[1][0] = 7;
        assert_eq!(rows[0][0], 42);
        assert_eq!(rows[1][0], 7);
        assert_eq!(rows[2][0], 42);
        Ok(())
    });
}

// std/vec_hof_tests.blood
#[test]
#[cfg(test)]
fn from_fn_visits_exactly_the_requested_indices_in_order_and_owns_the_results() {
    rt::testing::check(|| {
        let mut calls: u64 = 0;
        let empty: Vec<u64> = rt::sure(rt::vec_::from_fn(
            0,
            |i| -> Result<_, std::convert::Infallible> {
                calls += 1;
                Ok(i)
            },
        ));
        assert!(empty.is_empty());
        assert_eq!(calls, 0);
        let rows: Vec<Str> = rt::sure(rt::vec_::from_fn(
            33,
            |i| -> Result<_, std::convert::Infallible> {
                calls += 1;
                Ok(rt::text(&[
                    &"worker table slot ",
                    &i,
                    &" initialized on call ",
                    &calls,
                ]))
            },
        ));
        assert_eq!(calls, 33);
        assert_eq!(rows.len() as u64, 33);
        for i in 0..rows.len() as u64 {
            assert_eq!(
                &*rows[i as usize],
                &*rt::text(&[
                    &"worker table slot ",
                    &i,
                    &" initialized on call ",
                    &(i + 1)
                ])
            );
        }
        Ok(())
    });
}

// std/vec_hof_tests.blood
#[test]
#[cfg(test)]
fn from_fn_stops_on_the_first_failure_after_constructing_owned_values() {
    rt::testing::check(|| {
        let ids: Vec<u64> = vec![2, 5, 7];
        let mut calls: u64 = 0;
        let failed = match 'try_1: {
            let _ = match rt::vec_hof_tests::worker_labels(&ids, &mut calls) {
                Ok(v) => v,
                Err(e) => break 'try_1 Err(e),
            };
            Ok(false)
        } {
            Ok(v) => v,
            Err(NotFound {}) => true,
        };
        assert!(failed);
        assert_eq!(calls, 4);
        Ok(())
    });
}

// std/vec_hof_tests.blood
#[test]
#[cfg(test)]
fn for_each_borrows_owned_items_with_mut_capturing_closure_and_zero_heap_allocs() {
    rt::testing::check(|| {
        let items: Vec<ScoredItem> = rt::vec_hof_tests::make_items(5, 10);
        let (sum_score, sum_bytes, seen) =
            rt::vec_hof_tests::vhof_for_each_items_zero_alloc(&items);
        assert!(seen == 5 && sum_score == 100 && sum_bytes == 25);
        let empty: Vec<ScoredItem> = Vec::new();
        let touched: u64 = rt::vec_hof_tests::vhof_for_each_count_zero_alloc(&empty);
        assert_eq!(touched, 0);
        Ok(())
    });
}

// std/vec_hof_tests.blood
#[test]
#[cfg(test)]
fn for_each_trailing_block_mut_captures_caller_state_with_zero_heap_allocs() {
    rt::testing::check(|| {
        let items: Vec<ScoredItem> = rt::vec_hof_tests::make_items(5, 10);
        let (id_sum, score_sum) = rt::vec_hof_tests::vhof_for_each_trailing_zero_alloc(&items);
        assert!(id_sum == 10 && score_sum == 100);
        Ok(())
    });
}

// std/vec_hof_tests.blood
#[test]
#[cfg(test)]
fn fold_accumulates_scalars_and_structs_with_mut_capture_and_zero_heap_allocs() {
    rt::testing::check(|| {
        let nums: Vec<u64> = vec![2, 3, 5, 7, 11];
        let (total, steps) = rt::vec_hof_tests::vhof_fold_u64_zero_alloc(&nums);
        assert!(steps == 5 && total == 100 + 2 * 1 + 3 * 2 + 5 * 3 + 7 * 4 + 11 * 5);
        let empty: Vec<u64> = Vec::new();
        assert_eq!(rt::vec_::fold(&empty, 42u64, |&acc, &x| acc + x), 42);
        let items: Vec<ScoredItem> = rt::vec_hof_tests::make_items(4, 15);
        let init: FoldSummary = FoldSummary {
            count: 0,
            total_score: 0,
            total_bytes: 0,
        };
        let summary: FoldSummary = rt::vec_hof_tests::vhof_fold_items_zero_alloc(&items, init);
        assert!(summary.count == 4 && summary.total_score == 90 && summary.total_bytes == 20);
        Ok(())
    });
}

// std/vec_hof_tests.blood
#[test]
#[cfg(test)]
fn map_transforms_owned_items_and_scalars_with_mut_capturing_index_counter() {
    rt::testing::check(|| {
        let items: Vec<ScoredItem> = rt::vec_hof_tests::make_items(4, 10);
        let mut ordinal: u64 = 0;
        let weighted: Vec<u64> = rt::vec_::map(&items, |it: &ScoredItem| {
            ordinal = ordinal + 1;
            it.score + ordinal
        });
        assert!(ordinal == 4 && weighted.len() == 4);
        assert!(weighted[0] == 1 && weighted[1] == 12 && weighted[2] == 23 && weighted[3] == 34);
        assert!(items.len() == 4 && items[0].label == "row-0" && items[3].label == "row-3");
        let nums: Vec<u64> = vec![10, 20, 30];
        let tags: Vec<Str> = rt::vec_::map(&nums, |&n| rt::text(&[&"tag-", &n]));
        assert!(
            tags.len() == 3 && tags[0] == "tag-10" && tags[1] == "tag-20" && tags[2] == "tag-30"
        );
        let empty: Vec<u64> = Vec::new();
        let mapped_empty: Vec<u64> = rt::vec_hof_tests::vhof_map_empty_zero_alloc(&empty);
        assert_eq!(mapped_empty.len() as u64, 0);
        Ok(())
    });
}

// std/vec_hof_tests.blood
#[test]
#[cfg(test)]
fn filter_builds_filtered_copy_for_copy_types_with_mut_capturing_predicate() {
    rt::testing::check(|| {
        let nums: Vec<u64> = vec![1, 2, 3, 4, 5, 6, 7, 8];
        let mut checked: u64 = 0;
        let evens: Vec<u64> = rt::vec_::filter(&nums, |&x| {
            checked = checked + 1;
            x % 2 == 0
        });
        assert!(checked == 8 && evens.len() == 4);
        assert!(evens[0] == 2 && evens[1] == 4 && evens[2] == 6 && evens[3] == 8);
        assert_eq!(nums.len() as u64, 8);
        let words: Vec<Str> = vec![
            Str::lit("cat"),
            Str::lit("apple"),
            Str::lit("dog"),
            Str::lit("apricot"),
        ];
        let short: Vec<Str> = rt::vec_::filter(&words, |w: &Str| w.len() == 3);
        assert!(short.len() == 2 && short[0] == "cat" && short[1] == "dog");
        let none: Vec<u64> = rt::vec_::filter(&nums, |&x| x > 100);
        assert_eq!(none.len() as u64, 0);
        let empty: Vec<u64> = Vec::new();
        let fempty: Vec<u64> = rt::vec_hof_tests::vhof_filter_empty_zero_alloc(&empty);
        assert_eq!(fempty.len() as u64, 0);
        Ok(())
    });
}

// std/vec_hof_tests.blood
#[test]
#[cfg(test)]
fn retain_compacts_owned_str_and_struct_vecs_in_place_with_mut_capture_and_zero_heap_allocs() {
    rt::testing::check(|| {
        let mut words: Vec<Str> = rt::vec_hof_tests::make_words(6);
        let (inspected, dropped) = rt::vec_hof_tests::vhof_retain_words_zero_alloc(&mut words);
        assert!(inspected == 6 && dropped == 3);
        assert!(
            words.len() == 3
                && words[0] == "word-1"
                && words[1] == "word-3"
                && words[2] == "word-5"
        );
        let mut rows: Vec<ScoredItem> = rt::vec_hof_tests::make_items(5, 10);
        let kept_sum: u64 = rt::vec_hof_tests::vhof_retain_rows_zero_alloc(&mut rows);
        assert!(kept_sum == 90 && rows.len() == 3);
        assert!(rows[0].label == "row-2" && rows[1].label == "row-3" && rows[2].label == "row-4");
        let snap: Vec<ScoredItem> = rt::clone_vec(&rows);
        rows.retain(|r: &ScoredItem| r.id == 3);
        assert!(rows.len() == 1 && rows[0].label == "row-3");
        assert!(snap.len() == 3 && snap[0].label == "row-2" && snap[2].label == "row-4");
        Ok(())
    });
}

// std/vec_hof_tests.blood
#[test]
#[cfg(test)]
fn find_index_any_and_all_short_circuit_with_mut_capturing_predicates_and_zero_heap_allocs() {
    rt::testing::check(|| {
        let items: Vec<ScoredItem> = rt::vec_hof_tests::make_items(6, 10);
        let (hit, probes) = rt::vec_hof_tests::vhof_find_ge_zero_alloc(&items, 20);
        assert_eq!(probes, 3);
        assert!(matches!(hit, Some(2)));
        let (miss, miss_probes) = rt::vec_hof_tests::vhof_find_eq_zero_alloc(&items, 999);
        assert!(miss_probes == 6 && matches!(miss, None));
        let (has_big, any_probes) = rt::vec_hof_tests::vhof_any_ge30_zero_alloc(&items);
        assert!(has_big && any_probes == 4);
        let (all_small, all_probes) = rt::vec_hof_tests::vhof_all_lt20_zero_alloc(&items);
        assert!(!all_small && all_probes == 3);
        let empty: Vec<ScoredItem> = Vec::new();
        assert!(matches!(
            rt::vec_::find_index(&empty, |_it: &ScoredItem| true),
            None
        ));
        assert!(!rt::vec_::any(&empty, |_it: &ScoredItem| true));
        assert!(rt::vec_::all(&empty, |_it: &ScoredItem| false));
        Ok(())
    });
}

// std/vec_hof_tests.blood
#[test]
#[cfg(test)]
fn insert_top_k_maintains_bounded_top_k_owned_items_with_2_site_mut_capture_and_zero_heap_allocs() {
    rt::testing::check(|| {
        let mut cands: Vec<ScoredItem> = vec![
            ScoredItem {
                score: 20,
                id: 1,
                label: Str::lit("c-1"),
            },
            ScoredItem {
                score: 50,
                id: 2,
                label: Str::lit("c-2"),
            },
            ScoredItem {
                score: 10,
                id: 3,
                label: Str::lit("c-3"),
            },
            ScoredItem {
                score: 50,
                id: 4,
                label: Str::lit("c-4"),
            },
            ScoredItem {
                score: 35,
                id: 5,
                label: Str::lit("c-5"),
            },
            ScoredItem {
                score: 80,
                id: 6,
                label: Str::lit("c-6"),
            },
            ScoredItem {
                score: 35,
                id: 7,
                label: Str::lit("c-7"),
            },
            ScoredItem {
                score: 5,
                id: 8,
                label: Str::lit("c-8"),
            },
        ];
        let mut top: Vec<ScoredItem> = Vec::with_capacity(4);
        let bonus_id: u64 = 5;
        let comps: u64 =
            rt::vec_hof_tests::vhof_insert_top4_zero_alloc(&mut cands, &mut top, bonus_id);
        assert!(comps > 0);
        assert_eq!(top.len() as u64, 4);
        assert!(top[0].id == 5 && top[0].label == "c-5");
        assert!(top[1].id == 6 && top[1].label == "c-6");
        assert!(top[2].id == 2 && top[2].label == "c-2");
        assert!(top[3].id == 4 && top[3].label == "c-4");
        let mut zero_top: Vec<u64> = Vec::new();
        let mut z_comps: u64 = 0;
        rt::vec_::insert_top_k(&mut zero_top, 99, 0, |&a, &b| {
            z_comps = z_comps + 1;
            a > b
        });
        assert!(zero_top.is_empty() && z_comps == 0);
        let mut one_top: Vec<u64> = Vec::with_capacity(1);
        rt::vec_hof_tests::vhof_insert_top1_u64_zero_alloc(&mut one_top);
        assert!(one_top.len() == 1 && one_top[0] == 30);
        let mut oversized: Vec<u64> = vec![90, 70, 50, 30, 10];
        rt::vec_::insert_top_k(&mut oversized, 80, 3, |&a, &b| a > b);
        assert!(
            oversized.len() == 3 && oversized[0] == 90 && oversized[1] == 80 && oversized[2] == 70
        );
        Ok(())
    });
}

// std/vec_hof_tests.blood
#[test]
#[cfg(test)]
fn find_find_index_count_retain_edges_and_insert_top_k_limit_0_truncate() {
    rt::testing::check(|| {
        let items: Vec<ScoredItem> = rt::vec_hof_tests::make_items(5, 10);
        let mut f_probes: u64 = 0;
        let found: Option<ScoredItem> = rt::vec_::find(&items, |it: &ScoredItem| {
            f_probes = f_probes + 1;
            it.score == 30
        });
        assert_eq!(f_probes, 4);
        assert!(
            (match found {
                Some(value) => value.id == 3,
                None => false,
            })
        );
        let (pos, p_probes, cnt, miss) = rt::vec_hof_tests::vhof_find_count_zero_alloc(&items);
        assert!(p_probes == 5 && matches!(miss, None));
        assert!(
            (match pos {
                Some(value) => value == 4,
                None => false,
            })
        );
        assert_eq!(cnt, 3);
        let mut all_keep: Vec<u64> = vec![2, 4, 6, 8];
        let (mid_len, end_len) =
            rt::vec_hof_tests::vhof_retain_even_then_none_zero_alloc(&mut all_keep);
        assert!(mid_len == 4 && end_len == 0 && all_keep.is_empty());
        let mut non_empty: Vec<ScoredItem> = rt::vec_hof_tests::make_items(3, 10);
        let extra: ScoredItem = ScoredItem {
            score: 99,
            id: 9,
            label: Str::lit("owned-drop-extra-label-0123456789"),
        };
        let comps: u64 = rt::vec_hof_tests::vhof_insert_top0_zero_alloc(&mut non_empty, extra);
        assert!(non_empty.is_empty() && comps == 0);
        Ok(())
    });
}
