//! Translated from `std.vec_hof_tests`.
pub use crate::made::types::*;
use crate::sys::*;
use crate::*;
use std::sync::{Arc, Mutex};

// std/vec_hof_tests.blood
#[cfg(test)]
#[cfg(test)]
pub fn worker_labels(ids: &Vec<u64>, calls: &mut u64) -> Result<Vec<Str>, NotFound> {
    Ok(rt::vec_::from_fn(10, |i| -> Result<_, NotFound> {
        *calls += 1;
        let id = ids.get(i as usize).copied().ok_or(NotFound {})?;
        Ok(rt::text(&[&"worker table slot with identifier ", &id]))
    })?)
}

// std/vec_hof_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn make_items(n: u64, step: u64) -> Vec<ScoredItem> {
    rt::sure(rt::vec_::from_fn(
        n,
        |i| -> Result<_, std::convert::Infallible> {
            Ok(ScoredItem {
                score: i * step,
                id: i,
                label: rt::text(&[&"row-", &i]),
            })
        },
    ))
}

// std/vec_hof_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn vhof_for_each_count_zero_alloc(empty: &Vec<ScoredItem>) -> u64 {
    let _budget = AllocBudget::new(0);
    let mut touched: u64 = 0;
    rt::vec_::for_each(empty, |_it: &ScoredItem| {
        touched = touched + 1;
    });
    touched
}

// std/vec_hof_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn vhof_for_each_items_zero_alloc(items: &Vec<ScoredItem>) -> (u64, u64, u64) {
    let _budget = AllocBudget::new(0);
    let mut sum_score: u64 = 0;
    let mut sum_bytes: u64 = 0;
    let mut seen: u64 = 0;
    rt::vec_::for_each(items, |it: &ScoredItem| {
        sum_score = sum_score + it.score;
        sum_bytes = sum_bytes + it.label.len() as u64;
        seen = seen + 1;
    });
    (sum_score, sum_bytes, seen)
}

// std/vec_hof_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn vhof_for_each_trailing_zero_alloc(items: &Vec<ScoredItem>) -> (u64, u64) {
    let _budget = AllocBudget::new(0);
    let mut id_sum: u64 = 0;
    let mut score_sum: u64 = 0;
    rt::vec_::for_each(items, |it| {
        id_sum = id_sum + it.id;
        score_sum = score_sum + it.score;
    });
    (id_sum, score_sum)
}

// std/vec_hof_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn vhof_fold_items_zero_alloc(
    items: &Vec<ScoredItem>,
    init: FoldSummary,
) -> FoldSummary {
    let _budget = AllocBudget::new(0);
    rt::vec_::fold(items, init, |&acc, it: &ScoredItem| FoldSummary {
        count: acc.count + 1,
        total_score: acc.total_score + it.score,
        total_bytes: acc.total_bytes + it.label.len() as u64,
    })
}

// std/vec_hof_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn vhof_fold_u64_zero_alloc(nums: &Vec<u64>) -> (u64, u64) {
    let _budget = AllocBudget::new(0);
    let mut steps: u64 = 0;
    let total: u64 = rt::vec_::fold(nums, 100u64, |&acc, &x| {
        steps = steps + 1;
        acc + x * steps
    });
    (total, steps)
}

// std/vec_hof_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn vhof_map_empty_zero_alloc(empty: &Vec<u64>) -> Vec<u64> {
    let _budget = AllocBudget::new(0);
    rt::vec_::map(empty, |&x| x * 2)
}

// std/vec_hof_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn vhof_filter_empty_zero_alloc(empty: &Vec<u64>) -> Vec<u64> {
    let _budget = AllocBudget::new(0);
    rt::vec_::filter(empty, |&x| x > 0)
}

// std/vec_hof_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn make_words(n: u64) -> Vec<Str> {
    rt::sure(rt::vec_::from_fn(
        n,
        |i| -> Result<_, std::convert::Infallible> { Ok(rt::text(&[&"word-", &i])) },
    ))
}

// std/vec_hof_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn vhof_retain_rows_zero_alloc(rows: &mut Vec<ScoredItem>) -> u64 {
    let _budget = AllocBudget::new(0);
    let mut kept_sum: u64 = 0;
    rows.retain(|r: &ScoredItem| {
        if r.score >= 20 {
            kept_sum = kept_sum + r.score;
            true
        } else {
            false
        }
    });
    kept_sum
}

// std/vec_hof_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn vhof_retain_words_zero_alloc(words: &mut Vec<Str>) -> (u64, u64) {
    let _budget = AllocBudget::new(0);
    let mut inspected: u64 = 0;
    let mut dropped: u64 = 0;
    words.retain(|w: &Str| {
        inspected = inspected + 1;
        let ok: bool = w == "word-1" || w == "word-3" || w == "word-5";
        if !ok {
            dropped = dropped + 1;
        }
        ok
    });
    (inspected, dropped)
}

// std/vec_hof_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn vhof_all_lt20_zero_alloc(items: &Vec<ScoredItem>) -> (bool, u64) {
    let _budget = AllocBudget::new(0);
    let mut probes: u64 = 0;
    let all_small: bool = rt::vec_::all(items, |it: &ScoredItem| {
        probes = probes + 1;
        it.score < 20
    });
    (all_small, probes)
}

// std/vec_hof_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn vhof_any_ge30_zero_alloc(items: &Vec<ScoredItem>) -> (bool, u64) {
    let _budget = AllocBudget::new(0);
    let mut probes: u64 = 0;
    let has_big: bool = rt::vec_::any(items, |it: &ScoredItem| {
        probes = probes + 1;
        it.score >= 30
    });
    (has_big, probes)
}

// std/vec_hof_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn vhof_find_eq_zero_alloc(items: &Vec<ScoredItem>, target: u64) -> (Option<u64>, u64) {
    let _budget = AllocBudget::new(0);
    let mut probes: u64 = 0;
    let hit: Option<u64> = rt::vec_::find_index(items, |it: &ScoredItem| {
        probes = probes + 1;
        it.score == target
    });
    (hit, probes)
}

// std/vec_hof_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn vhof_find_ge_zero_alloc(
    items: &Vec<ScoredItem>,
    min_score: u64,
) -> (Option<u64>, u64) {
    let _budget = AllocBudget::new(0);
    let mut probes: u64 = 0;
    let hit: Option<u64> = rt::vec_::find_index(items, |it: &ScoredItem| {
        probes = probes + 1;
        it.score >= min_score
    });
    (hit, probes)
}

// std/vec_hof_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn vhof_insert_top1_u64_zero_alloc(one_top: &mut Vec<u64>) {
    let _budget = AllocBudget::new(0);
    rt::vec_::insert_top_k(one_top, 10, 1, |&a, &b| a > b);
    rt::vec_::insert_top_k(one_top, 30, 1, |&a, &b| a > b);
    rt::vec_::insert_top_k(one_top, 20, 1, |&a, &b| a > b);
}

// std/vec_hof_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn vhof_insert_top4_zero_alloc(
    cands: &mut Vec<ScoredItem>,
    top: &mut Vec<ScoredItem>,
    bonus_id: u64,
) -> u64 {
    let _budget = AllocBudget::new(0);
    let mut comps: u64 = 0;
    while !cands.is_empty() {
        let cand: ScoredItem = remove_at(cands, 0).unwrap_or_else(|_| ScoredItem {
            score: 0,
            id: 0,
            label: Str::new(),
        });
        rt::vec_::insert_top_k(top, cand, 4, |a: &ScoredItem, b: &ScoredItem| {
            comps = comps + 1;
            let sa: u64 = if a.id == bonus_id {
                a.score + 100
            } else {
                a.score
            };
            let sb: u64 = if b.id == bonus_id {
                b.score + 100
            } else {
                b.score
            };
            sa > sb
        });
    }
    comps
}

// std/vec_hof_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn vhof_find_count_zero_alloc(
    items: &Vec<ScoredItem>,
) -> (Option<u64>, u64, u64, Option<u64>) {
    let _budget = AllocBudget::new(0);
    let mut p_probes: u64 = 0;
    let pos: Option<u64> = rt::vec_::find_index(items, |it: &ScoredItem| {
        p_probes = p_probes + 1;
        it.score == 40
    });
    let cnt: u64 = rt::vec_::count(items, |it: &ScoredItem| it.score >= 20);
    let miss: Option<u64> = rt::vec_::find_index(items, |it: &ScoredItem| it.score == 999);
    (pos, p_probes, cnt, miss)
}

// std/vec_hof_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn vhof_insert_top0_zero_alloc(
    non_empty: &mut Vec<ScoredItem>,
    extra: ScoredItem,
) -> u64 {
    let _budget = AllocBudget::new(0);
    let mut comps: u64 = 0;
    rt::vec_::insert_top_k(non_empty, extra, 0, |a: &ScoredItem, b: &ScoredItem| {
        comps = comps + 1;
        a.score > b.score
    });
    comps
}

// std/vec_hof_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn vhof_retain_even_then_none_zero_alloc(all_keep: &mut Vec<u64>) -> (u64, u64) {
    let _budget = AllocBudget::new(0);
    all_keep.retain(|&x| (x & 1) == 0);
    let mid: u64 = all_keep.len() as u64;
    all_keep.retain(|&_x| false);
    (mid, all_keep.len() as u64)
}
