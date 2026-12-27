//! Translated from `std/slot_map_tests.blood`.
use super::*;
use crate::*;
/// Every key in the dense column finds the value beside it.
pub(crate) fn slot_map_assert_columns(m: &SlotMap<u64>) {
    assert!(m.keys_view().len() as u64 == m.len() && m.values_view().len() as u64 == m.len());
    for i in 0..m.len() {
        assert!(
            matches!(m.get_view(m.keys_view()[i as usize]), Some(v) if *v == m.values_view()[i as usize])
        );
    }
}

#[test]
fn slotmap_finds_updates_and_removes_by_key() {
    rt::testing::check(|| {
        let mut m = SlotMap::<Str>::new();
        let a = m.insert(Str::from("a"));
        let b = m.insert(Str::from("b"));
        let c = m.insert(Str::from("c"));
        assert!(m.len() == 3 && a != b && b != c);
        m.update(b, |s: &mut Str| -> Result<_, std::convert::Infallible> {
            {
                s.push_str("!");
                Ok(())
            }
        })?;
        assert!(matches!(m.get_view(b), Some(v) if v == "b!"));
        assert!(matches!(m.remove(a), Some(v) if v == "a"));
        // The last value moved into the gap; its key and the untouched one still find their values.
        assert!(
            m.values_view()[0] == "c" && m.keys_view()[0] == c && matches!(m.index_of(c), Some(0))
        );
        assert!(matches!(m.get_view(b), Some(v) if v == "b!"));
        assert!(
            matches!(m.remove(a), None)
                && matches!(m.get_view(a), None)
                && !m.contains(a)
                && m.len() == 2
        );
        let failed = match 'try_2: {
            match m.update(a, |s: &mut Str| -> Result<_, std::convert::Infallible> {
                {
                    s.push_str("?");
                    Ok(())
                }
            }) {
                Ok(v) => v,
                Err(e) => {
                    break 'try_2 Err(match e {
                        rt::OneOf2::A(e) => match e {},
                        rt::OneOf2::B(e) => e,
                    });
                }
            };
            Ok(false)
        } {
            Ok(v) => v,
            Err(NotFound {}) => true,
        };
        assert!(failed);
        Ok(())
    });
}

#[test]
fn slotmap_reuses_a_slot_under_a_new_key_and_never_revives_the_old_one() {
    rt::testing::check(|| {
        let mut m = SlotMap::<u64>::new();
        let mut old: Vec<Key<u64>> = Vec::new();
        for i in 0..100u64 {
            let k = m.insert(i);
            for &o in old.iter() {
                assert!(o != k && !m.contains(o));
            }
            old.push(k);
            assert_eq!(k.raw() & 0xffff_ffff, 0);
            assert!(matches!(m.remove(k), Some(v) if v == i));
        }
        assert!(m.is_empty());
        Ok(())
    });
}

#[test]
fn slotmap_keys_survive_a_trip_through_one_word_and_foreign_words_find_nothing() {
    rt::testing::check(|| {
        let mut m = SlotMap::<u64>::new();
        assert!(matches!(Key::<u64>::from_raw(0), None));
        let k = m.insert(7);
        assert!(k.raw() != 0 && matches!(Key::<u64>::from_raw(k.raw()), Some(same) if same == k));
        let _ = m.remove(k);
        // The free slot's own generation is even, so no key can be built that names it.
        assert!(matches!(Key::<u64>::from_raw(k.raw() + (1u64 << 32)), None));
        // The key the next insertion will hand out finds nothing before then.
        let next_word = k.raw() + (2u64 << 32);
        assert!(matches!(Key::<u64>::from_raw(next_word), Some(next) if !m.contains(next)));
        // A slot past the map's end is a possible key; the slot number no map reaches is not.
        assert!(
            matches!(Key::<u64>::from_raw(k.raw() | 0xffff_fffe), Some(far) if !m.contains(far))
        );
        assert!(matches!(Key::<u64>::from_raw(k.raw() | 0xffff_ffff), None));
        assert_eq!(m.insert(8).raw(), next_word);
        Ok(())
    });
}

#[test]
fn slotmap_retires_a_slot_whose_generation_runs_out() {
    rt::testing::check(|| {
        let mut m = SlotMap::<u64>::new();
        let first = m.insert(1);
        let _ = m.remove(first);
        m.slots[0].gen_ = u32::MAX - 1;
        let last = m.insert(2);
        assert!(
            last.raw() == (u32::MAX as u64) << 32 && matches!(m.get_view(last), Some(v) if *v == 2)
        );
        assert!(matches!(m.remove(last), Some(_)) && !m.contains(last));
        let next = m.insert(3);
        assert!(
            next.raw() == (1u64 << 32 | 1)
                && m.slots.len() == 2
                && !m.contains(first)
                && !m.contains(last)
        );
        Ok(())
    });
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct SlotMapStop {}

pub(crate) fn slot_map_stop_at(v: u64, at: u64) -> Result<bool, SlotMapStop> {
    if v == at {
        return Err(SlotMapStop {});
    }
    Ok(false)
}

#[test]
fn slotmap_retain_asks_each_value_once_and_stays_whole_when_the_test_fails() {
    rt::testing::check(|| {
        let mut m = SlotMap::<u64>::new();
        let keys = (0..50u64).map(|i| m.insert(i)).collect::<Vec<_>>();
        let mut asked: u64 = 0;
        rt::sure(m.retain(|&v| -> Result<_, std::convert::Infallible> {
            asked += 1;
            Ok(v % 3 == 0)
        }));
        assert!(asked == 50 && m.len() == 17);
        for i in 0..50u64 {
            assert!(m.contains(keys[i as usize]) == (i % 3 == 0));
        }
        let stopped = match 'try_6: {
            match m.retain(|&v| -> Result<_, SlotMapStop> { Ok(slot_map_stop_at(v, 48)?) }) {
                Ok(v) => v,
                Err(e) => break 'try_6 Err(e),
            };
            Ok(false)
        } {
            Ok(v) => v,
            Err(SlotMapStop {}) => true,
        };
        assert!(stopped && m.contains(keys[48]));
        slot_map_assert_columns(&m);
        m.clear();
        assert!(m.is_empty() && !m.contains(keys[48]));
        Ok(())
    });
}

#[test]
fn slotmap_agrees_with_a_map_over_a_long_random_run() {
    rt::testing::check(|| {
        let mut r = rt::rand::seeded(11);
        let mut m = SlotMap::<u64>::new();
        let mut model = rt::Map::<u64, u64>::new();
        let mut seen: Vec<Key<u64>> = Vec::new();
        for step in 0..4000u64 {
            let pick = r.below(10);
            if pick < 5 || seen.is_empty() {
                let k = m.insert(step);
                assert!(!model.contains(&k.raw()));
                model.insert(k.raw(), step);
                seen.push(k);
            } else {
                let k = seen[r.below(seen.len() as u64) as usize];
                if pick < 8 {
                    assert!(m.remove(k) == model.remove(&k.raw()));
                } else {
                    assert!(m.get_view(k).is_some() == model.contains(&k.raw()));
                    let _ = m
                        .update(k, |v| -> Result<_, std::convert::Infallible> {
                            *v += 1;
                            Ok(())
                        })
                        .unwrap_or_else(|_| ());
                    if let Some(i) = model.index_of_opt(&k.raw()) {
                        model.with_value_mut(i, |v| {
                            *v += 1;
                        });
                    }
                }
            }
            assert_eq!(m.len(), model.len());
        }
        for &k in seen.iter() {
            assert!(m.get_view(k).is_some() == model.contains(&k.raw()));
        }
        slot_map_assert_columns(&m);
        Ok(())
    });
}

pub(crate) fn slot_map_churn(m: &mut SlotMap<u64>) {
    let _budget = AllocBudget::new(0);
    for round in 0..10u64 {
        m.clear();
        for i in 0..64u64 {
            let _ = m.insert(i + round);
        }
        let all = m.values_mut();
        for v in all.iter_mut() {
            *v += 1;
        }
        while m.len() > 8 {
            let first = m.keys_view()[0];
            let _ = m.remove(first);
        }
        for i in 0..56u64 {
            let _ = m.insert(i);
        }
    }
}

#[test]
fn slotmap_shrinks_and_refills_without_allocating() {
    rt::testing::check(|| {
        let mut m = SlotMap::<u64>::new();
        for i in 0..64u64 {
            let _ = m.insert(i);
        }
        slot_map_churn(&mut m);
        assert_eq!(m.len(), 64);
        Ok(())
    });
}

#[derive(Debug)]
pub(crate) struct SlotMapTicket {
    pub n: u64,
}

pub(crate) fn slot_map_punch(t: SlotMapTicket) -> u64 {
    let SlotMapTicket { n } = t;
    n
}

#[test]
fn slotmap_holds_linear_values_and_hands_every_one_back() {
    rt::testing::check(|| {
        let mut m = SlotMap::<SlotMapTicket>::new();
        let a = m.insert(SlotMapTicket { n: 1 });
        let b = m.insert(SlotMapTicket { n: 2 });
        let _ = m.insert(SlotMapTicket { n: 4 });
        let got: u64 = match m.remove(a) {
            Some(t) => slot_map_punch(t),
            None => 0,
        };
        assert!(got == 1 && !m.contains(a) && m.contains(b) && m.len() == 2);
        let mut rest: u64 = 0;
        for t in m.into_values() {
            rest += slot_map_punch(t);
        }
        assert_eq!(rest, 6);
        Ok(())
    });
}

/// Longer than the 23 bytes a `str` keeps inline, so each value owns heap memory.
pub(crate) fn slot_map_long(i: u64) -> Str {
    rt::text(&[&"value ", &i, &", long enough to live on the heap"])
}

#[test]
fn slotmap_moves_replaces_and_drops_values_that_own_heap_memory() {
    rt::testing::check(|| {
        let mut m = SlotMap::<Str>::new();
        let keys = (0..20u64)
            .map(|i| m.insert(slot_map_long(i)))
            .collect::<Vec<_>>();
        for i in 0..20u64 {
            if i % 3 == 0 {
                assert!(matches!(m.remove(keys[i as usize]), Some(v) if v == slot_map_long(i)));
            }
        }
        m.update(
            keys[1],
            |s: &mut Str| -> Result<_, std::convert::Infallible> {
                *s = slot_map_long(100);
                Ok(())
            },
        )?;
        rt::sure(m.retain(|v: &Str| -> Result<_, std::convert::Infallible> {
            Ok(*v != slot_map_long(2))
        }));
        let again = m.insert(slot_map_long(200));
        assert!(m.len() == 13 && !m.contains(keys[2]) && !m.contains(keys[0]));
        assert!(matches!(m.get_view(keys[1]), Some(v) if *v == slot_map_long(100)));
        assert!(matches!(m.get_view(keys[19]), Some(v) if *v == slot_map_long(19)));
        assert!(matches!(m.get_view(again), Some(v) if *v == slot_map_long(200)));
        m.clear();
        let last = m.insert(slot_map_long(300));
        assert!(!m.contains(again) && m.contains(last));
        let rest = m.into_values();
        assert!(rest.len() == 1 && rest[0] == slot_map_long(300));
        Ok(())
    });
}

#[test]
fn slotmap_keeps_keys_apart_when_its_values_have_no_size() {
    rt::testing::check(|| {
        let mut m = SlotMap::<()>::new();
        let a = m.insert(());
        let b = m.insert(());
        assert!(a != b && m.len() == 2 && m.values_view().len() == 2);
        assert!(matches!(m.remove(a), Some(_)) && matches!(m.remove(a), None));
        assert!(!m.contains(a) && matches!(m.index_of(b), Some(0)));
        m.clear();
        assert!(m.is_empty() && !m.contains(b));
        Ok(())
    });
}

/// No `Eq`, `Hash`, `Show` or `Clone`, and heap memory of its own.
#[derive(Debug)]
pub(crate) struct SlotMapPlain {
    pub bytes: Vec<u8>,
}

#[test]
fn slotmap_asks_nothing_of_its_values_and_their_keys_still_compare_hash_and_print() {
    rt::testing::check(|| {
        let mut m = SlotMap::<SlotMapPlain>::new();
        let a = m.insert(SlotMapPlain {
            bytes: vec![1; 100],
        });
        let b = m.insert(SlotMapPlain {
            bytes: vec![2; 200],
        });
        let mut names = rt::Map::<Key<SlotMapPlain>, u64>::new();
        names.insert(a, 1);
        names.insert(b, 2);
        assert!(a != b && names.get(&b)? == 2 && rt::text(&[&a]) == rt::text(&[&a.raw()]));
        assert!(matches!(m.remove(a), Some(v) if v.bytes.len() == 100));
        assert!(matches!(m.get_view(b), Some(v) if v.bytes[199] == 2));
        Ok(())
    });
}

#[test]
fn slotmap_keys_of_linear_values_compare_hash_and_print_and_their_values_update_in_place() {
    rt::testing::check(|| {
        let mut m = SlotMap::<SlotMapTicket>::new();
        let a = m.insert(SlotMapTicket { n: 1 });
        let b = m.insert(SlotMapTicket { n: 2 });
        let mut names = rt::Map::<Key<SlotMapTicket>, u64>::new();
        names.insert(a, 1);
        names.insert(b, 2);
        assert!(
            a == m.keys_view()[0]
                && a != b
                && names.get(&a).unwrap_or(0) == 1
                && names.get(&b).unwrap_or(0) == 2
        );
        assert!(
            rt::Hash::hash(&a) != rt::Hash::hash(&b) && rt::text(&[&a]) == rt::text(&[&a.raw()])
        );
        m.update(
            a,
            |t: &mut SlotMapTicket| -> Result<_, std::convert::Infallible> {
                t.n += 10;
                Ok(())
            },
        )
        .unwrap_or_else(|_| ());
        assert!(matches!(m.get_view(a), Some(t) if t.n == 11));
        let mut sum: u64 = 0;
        for t in m.into_values() {
            sum += slot_map_punch(t);
        }
        assert_eq!(sum, 13);
        Ok(())
    });
}
