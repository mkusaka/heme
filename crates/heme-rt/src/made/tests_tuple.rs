//! Translated from `std.tests.tuple`.
pub use crate::made::types::*;
use crate::*;
use std::sync::{Arc, Mutex};

// std/tuple_tests.blood
#[test]
#[cfg(test)]
fn t_2_3_and_4_tuples_fold_element_hashes_with_wy_fold_avalanche_high_bits_and_work_as_map_and_set_keys()
 {
    rt::testing::check(|| {
        assert!(rt::Hash::hash(&(0u64, 1u64)) != rt::Hash::hash(&(3u64, 2u64)));
        assert!(rt::Hash::hash(&(1u64, 2u64)) != rt::Hash::hash(&(2u64, 1u64)));
        assert!(rt::Hash::hash(&(1u64, 2u64, 3u64)) != rt::Hash::hash(&(1u64, 3u64, 2u64)));
        assert!(
            rt::Hash::hash(&(1u64, 2u64, 3u64, 4u64)) != rt::Hash::hash(&(1u64, 2u64, 4u64, 3u64))
        );
        let nan1: f64 = f64::NAN;
        let nan2: f64 = -f64::NAN;
        assert_eq!(
            rt::Hash::hash(&(-0.0f64, nan1)),
            rt::Hash::hash(&(0.0f64, nan2))
        );
        let mut m2: Map<(Str, u64), Str> = rt::Map::new();
        m2.insert((Str::lit("host"), 80), Str::lit("http"));
        m2.insert((Str::lit("host"), 443), Str::lit("https"));
        assert!(m2.lookup(&(Str::lit("host"), 443)) == Some(Str::lit("https")));
        assert!(m2.lookup(&(Str::lit("host"), 22)) == None);
        let mut m3: Map<(u64, Str, bool), u64> = rt::Map::new();
        m3.insert((1, Str::lit("read"), true), 100);
        m3.insert((1, Str::lit("read"), false), 200);
        assert!(m3.lookup(&(1, Str::lit("read"), true)) == Some(100));
        assert!(m3.lookup(&(1, Str::lit("read"), false)) == Some(200));
        let mut s4: Set<(u8, Str, u64, bool)> = rt::Set::new();
        s4.insert((7, Str::lit("lane"), 41, true));
        assert!(s4.contains(&(7, Str::lit("lane"), 41, true)));
        assert!(!s4.contains(&(7, Str::lit("lane"), 41, false)));
        // High-bit (u64, u64) and IEEE-754 (f64, f64) keys must avalanche into low SwissTable bits.
        // High-bit (u64, u64) and IEEE-754 (f64, f64) keys must avalanche into low SwissTable bits.
        let mut low_hi_u64: Set<u64> = rt::Set::new();
        let mut low_f64: Set<u64> = rt::Set::new();
        let mut f64_map: Map<(f64, f64), u64> = rt::Map::new();
        for i in 0u64..8 {
            for j in 0u64..8 {
                let _ = low_hi_u64.insert(rt::Hash::hash(&(i << 52, j << 52)) & 0xffff_ffff);
                let pt: (f64, f64) = ((i + 1) as f64, (j + 1) as f64);
                let _ = low_f64.insert(rt::Hash::hash(&pt) & 0xffff_ffff);
                f64_map.insert(pt, i * 8 + j);
            }
        }
        assert!(low_hi_u64.len() == 64 && low_f64.len() == 64 && f64_map.len() == 64);
        assert!(f64_map.lookup(&(5.0, 7.0)) == Some(38));
        Ok(())
    });
}

// std/tuple_tests.blood
#[test]
#[cfg(test)]
fn t_2_3_and_4_tuples_implement_show_and_default_including_nested_containers() {
    rt::testing::check(|| {
        let p: (u64, Str) = (42, Str::lit("ok"));
        let t: (bool, i64, Str) = (true, -7, Str::lit("three"));
        let q: (u64, Str, Vec<u64>, Option<u64>) = (1, Str::lit("two"), vec![3, 4], Some(5));
        assert_eq!(&*rt::text(&[&p]), "(42, ok)");
        assert_eq!(&*rt::text(&[&t]), "(true, -7, three)");
        assert_eq!(
            &*rt::text(&[&q]),
            "(1, two, [3, 4], Option.Some { value: 5 })"
        );
        let nested: ((u64, u64), (u64, u64, u64)) = ((1, 2), (3, 4, 5));
        assert_eq!(&*rt::text(&[&nested]), "((1, 2), (3, 4, 5))");
        let d2: (u64, Str) = Default::default();
        let d3: (bool, i64, Vec<u64>) = Default::default();
        let d4: (u8, Str, Option<u64>, (bool, u32)) = Default::default();
        assert!(d2 == (0, Str::new()));
        assert!(d3 == (false, 0, Vec::new()));
        assert!(d4 == (0, Str::new(), None, (false, 0)));
        Ok(())
    });
}
