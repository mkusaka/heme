//! Translated from `std.tests.map_secure`.
pub use crate::made::types::*;
use crate::*;
use std::sync::{Arc, Mutex};

// std/map/secure_tests.blood
#[test]
#[cfg(test)]
fn securemap_promoted_hash_table_scalar_lookups_perform_zero_heap_allocations() {
    rt::testing::check(|| {
        let mut mu: SecureMap<u64, u64> = rt::SecureMap::with_key(rt::sm_key_a());
        for i in 0u64..32 {
            mu.insert(rt::sm_churn_mix(i), i * 3);
        }
        let sum: u64 = rt::sm_promoted_lookups_zero_alloc(&mu);
        assert_eq!(sum, 3 * (31 * 32 / 2));
        Ok(())
    });
}

// std/map/secure_tests.blood
#[cfg(test)]
impl SipHash for ZstSmKey {
    fn sip_hash(&self, key: SipKey) -> u64 {
        key.hash13_le(0, 0)
    }
}

// std/map/secure_tests.blood
#[test]
#[cfg(test)]
fn securemap_put_returns_the_entry_index_and_get_view_borrows_the_value_in_place() {
    rt::testing::check(|| {
        let mut m: SecureMap<Str, Vec<u64>> = rt::SecureMap::with_key(rt::sm_key_a());
        m.insert(Str::lit("a"), vec![1]);
        m.insert(Str::lit("b"), vec![2]);
        assert_eq!(m.put(Str::lit("c"), vec![3]), 2);
        // Overwriting keeps the entry's place and reports the same index.
        // Overwriting keeps the entry's place and reports the same index.
        assert_eq!(m.put(Str::lit("a"), vec![4]), 0);
        assert_eq!(m.len(), 3);
        match m.get_view(&Str::lit("a")) {
            Some(value) => {
                assert!(value.len() == 1 && value[0] == 4);
            }
            None => {
                assert!(false);
            }
        }
        assert!(matches!(m.get_view(&Str::lit("missing")), None));
        Ok(())
    });
}

// std/map/secure_tests.blood
#[test]
#[cfg(test)]
fn securemap_get_cloned_answers_an_owned_clone_on_a_hit_and_none_on_a_miss() {
    rt::testing::check(|| {
        let mut m: SecureMap<Str, Vec<u64>> = rt::SecureMap::with_key(rt::sm_key_a());
        m.insert(Str::lit("a"), vec![1]);
        m.insert(Str::lit("b"), vec![2]);
        assert!(rt::sm_get_cloned_missing_zero_alloc(&m));
        // The copy's own buffer is proven below: replacing the stored value leaves it intact.
        // The copy's own buffer is proven below: replacing the stored value leaves it intact.
        let copy: Option<Vec<u64>> = m.get_cloned(&Str::lit("b"));
        match &copy {
            Some(value) => {
                assert!(value.len() == 1 && value[0] == 2);
            }
            None => {
                assert!(false);
            }
        }
        // The clone owns its buffer: replacing the stored value leaves the copy intact.
        // The clone owns its buffer: replacing the stored value leaves the copy intact.
        m.insert(Str::lit("b"), vec![9]);
        match copy {
            Some(value) => {
                {
                    assert!(value.len() == 1 && value[0] == 2);
                };
                Ok(())
            }
            None => {
                {
                    assert!(false);
                };
                Ok(())
            }
        }
    });
}
