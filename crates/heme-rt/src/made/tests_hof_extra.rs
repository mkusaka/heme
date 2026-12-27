//! Translated from `std.tests.hof_extra`.
pub use crate::made::types::*;
use crate::*;
use std::sync::{Arc, Mutex};

// std/hof_extra_tests.blood
#[cfg(test)]
impl PartialEq for MapKey {
    #[inline]
    fn eq(&self, other: &Self) -> bool {
        self.id == other.id && self.tag == other.tag
    }
}
#[cfg(test)]
impl Eq for MapKey {}

// std/hof_extra_tests.blood
#[cfg(test)]
impl rt::Hash for MapKey {
    fn hash(&self) -> u64 {
        rt::Hash::hash(&self.id)
    }
}

// std/hof_extra_tests.blood
#[test]
#[cfg(test)]
fn map_for_each_borrows_owned_keys_and_values_in_order_with_mut_capture_and_zero_heap_allocs() {
    rt::testing::check(|| {
        let m: Map<MapKey, MapVal> = rt::hof_extra_tests::make_map(5);
        let (ordered, id_sum, score_sum, text_bytes) = rt::hof_extra_tests::budget_map_for_each(&m);
        assert!(ordered && id_sum == 15 && score_sum == 150 && text_bytes == 30);
        assert_eq!(m.len(), 5);
        let mut ms: Map<Str, u64> = rt::Map::new();
        ms.insert(Str::lit("one"), 1);
        ms.insert(Str::lit("two"), 2);
        ms.insert(Str::lit("three"), 3);
        let (sum, chars) = rt::hof_extra_tests::budget_map_str_for_each(&ms);
        assert!(sum == 6 && chars == 11);
        let empty: Map<MapKey, MapVal> = rt::Map::new();
        let visited: u64 = rt::hof_extra_tests::budget_map_empty_for_each(&empty);
        assert_eq!(visited, 0);
        Ok(())
    });
}

// std/hof_extra_tests.blood
#[test]
#[cfg(test)]
fn map_retain_compacts_owned_entries_in_place_with_mut_capture_and_zero_key_value_clones() {
    rt::testing::check(|| {
        let mut empty: Map<MapKey, MapVal> = rt::Map::new();
        assert_eq!(rt::hof_extra_tests::budget_map_retain_empty(&mut empty), 0);
        let mut m: Map<MapKey, MapVal> = rt::hof_extra_tests::make_map(8);
        let (inspected, dropped) = rt::hof_extra_tests::budget_map_retain_filter(&mut m);
        assert!(inspected == 8 && dropped == 5 && m.len() == 3);
        assert!(m.contains(&MapKey {
            id: 2,
            tag: Str::lit("k-2")
        }));
        assert!(m.contains(&MapKey {
            id: 5,
            tag: Str::lit("k-5")
        }));
        assert!(m.contains(&MapKey {
            id: 8,
            tag: Str::lit("k-8")
        }));
        assert!(
            !m.contains(&MapKey {
                id: 1,
                tag: Str::lit("k-1")
            }) && !m.contains(&MapKey {
                id: 4,
                tag: Str::lit("k-4")
            })
        );
        let mut order_sum: u64 = 0;
        let mut prev: u64 = 0;
        rt::sure(m.for_each(
            |k: &MapKey, v: &MapVal| -> Result<_, std::convert::Infallible> {
                assert!(k.id > prev);
                prev = k.id;
                order_sum = order_sum + v.score;
                Ok(())
            },
        ));
        assert_eq!(order_sum, 150);
        m.insert(
            MapKey {
                id: 1,
                tag: Str::lit("k-1"),
            },
            MapVal {
                score: 111,
                note: Str::lit("readded"),
            },
        );
        assert_eq!(m.len(), 4);
        let removed: Option<MapVal> = m.remove(&MapKey {
            id: 1,
            tag: Str::lit("k-1"),
        });
        assert!(
            (match removed {
                Some(value) => value.score == 111 && value.note == "readded",
                None => false,
            })
        );
        rt::sure(m.retain(
            |_k: &MapKey, _v: &MapVal| -> Result<_, std::convert::Infallible> { Ok(false) },
        ));
        assert!(
            m.len() == 0
                && !m.contains(&MapKey {
                    id: 2,
                    tag: Str::lit("k-2")
                })
        );
        Ok(())
    });
}

// std/hof_extra_tests.blood
#[test]
#[cfg(test)]
fn slice_for_each_find_index_any_and_all_borrow_owned_items_with_short_circuit_and_zero_allocs() {
    rt::testing::check(|| {
        let items: Vec<Item> = rt::hof_extra_tests::make_items(6);
        let s = &items[..items.len()];
        let (ok, total, find_probes, any_probes, all_probes) =
            rt::hof_extra_tests::budget_slice_hofs(s);
        assert!(ok && total == 150 + 36);
        assert!(find_probes == 4 && any_probes == 3 && all_probes == 3);
        assert!(items.len() == 6 && items[0].label == "item-0" && items[5].label == "item-5");
        let (miss, miss_probes) = rt::hof_extra_tests::budget_slice_find_miss(s);
        assert!(miss_probes == 6 && matches!(miss, None));
        let (all_nonempty, all_ok_probes) = rt::hof_extra_tests::budget_slice_all_nonempty(s);
        assert!(all_nonempty && all_ok_probes == 6);
        let (has_huge, any_miss_probes) = rt::hof_extra_tests::budget_slice_any_huge(s);
        assert!(!has_huge && any_miss_probes == 6);
        let empty_vec: Vec<Item> = Vec::new();
        let empty = &empty_vec[..0];
        let touched: u64 = rt::hof_extra_tests::budget_slice_empty_hofs(empty);
        assert_eq!(touched, 0);
        Ok(())
    });
}
