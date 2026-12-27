//! Translated from `std.hof_extra_tests`.
pub use crate::made::types::*;
use crate::sys::*;
use crate::*;
use std::sync::{Arc, Mutex};

// std/hof_extra_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn budget_map_empty_for_each(empty: &Map<MapKey, MapVal>) -> u64 {
    let _budget = AllocBudget::new(0);
    let mut visited: u64 = 0;
    rt::sure(empty.for_each(
        |_k: &MapKey, _v: &MapVal| -> Result<_, std::convert::Infallible> {
            visited = visited + 1;
            Ok(())
        },
    ));
    visited
}

// std/hof_extra_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn budget_map_for_each(m: &Map<MapKey, MapVal>) -> (bool, u64, u64, u64) {
    let _budget = AllocBudget::new(0);
    let mut id_sum: u64 = 0;
    let mut score_sum: u64 = 0;
    let mut text_bytes: u64 = 0;
    let mut prev_id: u64 = 0;
    let mut ordered: bool = true;
    rt::sure(m.for_each(
        |k: &MapKey, v: &MapVal| -> Result<_, std::convert::Infallible> {
            if k.id <= prev_id {
                ordered = false;
            }
            prev_id = k.id;
            id_sum = id_sum + k.id;
            score_sum = score_sum + v.score;
            text_bytes = text_bytes + k.tag.len() as u64 + v.note.len() as u64;
            Ok(())
        },
    ));
    (ordered, id_sum, score_sum, text_bytes)
}

// std/hof_extra_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn budget_map_str_for_each(ms: &Map<Str, u64>) -> (u64, u64) {
    let _budget = AllocBudget::new(0);
    let mut sum: u64 = 0;
    let mut chars: u64 = 0;
    rt::sure(
        ms.for_each(|k: &Str, &v| -> Result<_, std::convert::Infallible> {
            chars = chars + k.len() as u64;
            sum = sum + v;
            Ok(())
        }),
    );
    (sum, chars)
}

// std/hof_extra_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn make_map(n: u64) -> Map<MapKey, MapVal> {
    let mut m: Map<MapKey, MapVal> = rt::Map::new();
    for i in 1..(n + 1) {
        m.insert(
            MapKey {
                id: i,
                tag: rt::text(&[&"k-", &i]),
            },
            MapVal {
                score: i * 10,
                note: rt::text(&[&"v-", &i]),
            },
        );
    }
    m
}

// std/hof_extra_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn budget_map_retain_empty(m: &mut Map<MapKey, MapVal>) -> u64 {
    let _budget = AllocBudget::new(0);
    let mut seen: u64 = 0;
    rt::sure(m.retain(
        |_k: &MapKey, _v: &MapVal| -> Result<_, std::convert::Infallible> {
            seen = seen + 1;
            Ok(true)
        },
    ));
    seen
}

// std/hof_extra_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn budget_map_retain_filter(m: &mut Map<MapKey, MapVal>) -> (u64, u64) {
    let _budget = AllocBudget::new(2);
    let mut inspected: u64 = 0;
    let mut dropped: u64 = 0;
    rt::sure(m.retain(
        |k: &MapKey, v: &MapVal| -> Result<_, std::convert::Infallible> {
            inspected = inspected + 1;
            let keep: bool = k.id == 2 || k.id == 5 || v.score == 80;
            if !keep {
                dropped = dropped + 1;
            }
            Ok(keep)
        },
    ));
    (inspected, dropped)
}

// std/hof_extra_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn budget_slice_all_nonempty(s: &[Item]) -> (bool, u64) {
    let _budget = AllocBudget::new(0);
    let mut all_ok_probes: u64 = 0;
    let all_nonempty: bool = rt::slice::all(s, |it: &Item| {
        all_ok_probes = all_ok_probes + 1;
        it.label.len() == 6
    });
    (all_nonempty, all_ok_probes)
}

// std/hof_extra_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn budget_slice_any_huge(s: &[Item]) -> (bool, u64) {
    let _budget = AllocBudget::new(0);
    let mut any_miss_probes: u64 = 0;
    let has_huge: bool = rt::slice::any(s, |it: &Item| {
        any_miss_probes = any_miss_probes + 1;
        it.score > 100
    });
    (has_huge, any_miss_probes)
}

// std/hof_extra_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn budget_slice_empty_hofs(empty: &[Item]) -> u64 {
    let _budget = AllocBudget::new(0);
    let mut touched: u64 = 0;
    rt::slice::for_each(empty, |_it: &Item| {
        touched = touched + 1;
    });
    assert!(matches!(
        rt::slice::find_index(empty, |_it: &Item| {
            touched = touched + 1;
            true
        }),
        None
    ));
    assert!(!rt::slice::any(empty, |_it: &Item| {
        touched = touched + 1;
        true
    }));
    assert!(rt::slice::all(empty, |_it: &Item| {
        touched = touched + 1;
        false
    }));
    touched
}

// std/hof_extra_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn budget_slice_find_miss(s: &[Item]) -> (Option<u64>, u64) {
    let _budget = AllocBudget::new(0);
    let mut miss_probes: u64 = 0;
    let miss: Option<u64> = rt::slice::find_index(s, |it: &Item| {
        miss_probes = miss_probes + 1;
        it.score == 999
    });
    (miss, miss_probes)
}

// std/hof_extra_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn budget_slice_hofs(s: &[Item]) -> (bool, u64, u64, u64, u64) {
    let _budget = AllocBudget::new(0);
    let mut sum_score: u64 = 0;
    let mut sum_bytes: u64 = 0;
    rt::slice::for_each(s, |it: &Item| {
        sum_score = sum_score + it.score;
        sum_bytes = sum_bytes + it.label.len() as u64;
    });
    let mut find_probes: u64 = 0;
    let found: Option<u64> = rt::slice::find_index(s, |it: &Item| {
        find_probes = find_probes + 1;
        it.score >= 30
    });
    let mut any_probes: u64 = 0;
    let has_hit: bool = rt::slice::any(s, |it: &Item| {
        any_probes = any_probes + 1;
        it.score == 20
    });
    let mut all_probes: u64 = 0;
    let all_small: bool = rt::slice::all(s, |it: &Item| {
        all_probes = all_probes + 1;
        it.score < 20
    });
    let ok: bool = matches!(found, Some(3)) && has_hit && !all_small;
    (
        ok,
        sum_score + sum_bytes,
        find_probes,
        any_probes,
        all_probes,
    )
}

// std/hof_extra_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn make_items(n: u64) -> Vec<Item> {
    let mut out: Vec<Item> = Vec::with_capacity(n as usize);
    for i in 0..n {
        out.push(Item {
            id: i,
            score: i * 10,
            label: rt::text(&[&"item-", &i]),
        });
    }
    out
}
