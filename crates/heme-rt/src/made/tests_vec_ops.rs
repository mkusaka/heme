//! Translated from `std.tests.vec_ops`.
pub use crate::made::types::*;
use crate::*;
use std::sync::{Arc, Mutex};

// std/vec/ops_tests.blood
#[test]
#[cfg(test)]
fn sort_u64_agrees_with_the_comparison_sort_on_every_shape_of_key() {
    rt::testing::check(|| {
        let mut equal: Vec<u64> = Vec::new();
        let mut zeros: Vec<u64> = Vec::new();
        let mut low_byte: Vec<u64> = Vec::new();
        let mut high_byte: Vec<u64> = Vec::new();
        let mut full: Vec<u64> = Vec::new();
        let mut descending: Vec<u64> = Vec::new();
        let mut ascending: Vec<u64> = Vec::new();
        let mut repeats: Vec<u64> = Vec::new();
        let mut top: Vec<u64> = Vec::new();
        let mut seed: u64 = 0x9e3779b97f4a7c15;
        for i in 0u64..1000 {
            equal.push(77);
            zeros.push(0);
            low_byte.push(0xAA00 + (1000 - i) % 251);
            high_byte.push(0x0100000000000000 + (i * 7919) % 1009);
            seed = seed
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            full.push(seed ^ (seed >> 29));
            descending.push(1000 - i);
            ascending.push(i);
            repeats.push((i * 2654435761) % 17);
            if i < 64 {
                top.push(18446744073709551615 - i);
            }
        }
        assert!(
            rt::vec_ops_tests::agrees(&mut equal)
                && rt::vec_ops_tests::agrees(&mut zeros)
                && rt::vec_ops_tests::agrees(&mut low_byte)
                && rt::vec_ops_tests::agrees(&mut high_byte)
        );
        assert!(
            rt::vec_ops_tests::agrees(&mut full)
                && rt::vec_ops_tests::agrees(&mut descending)
                && rt::vec_ops_tests::agrees(&mut ascending)
                && rt::vec_ops_tests::agrees(&mut repeats)
        );
        assert!(rt::vec_ops_tests::agrees(&mut top));
        Ok(())
    });
}

// std/vec/ops_tests.blood
#[test]
#[cfg(test)]
fn sort_u64_sorts_a_list_of_64_items_the_first_radix_length() {
    rt::testing::check(|| {
        let mut v: Vec<u64> = Vec::new();
        for i in 0u64..64 {
            v.push((64 - i) << 40);
        }
        v.sort_unstable();
        assert!(v[0] == 1u64 << 40 && v[63] == 64u64 << 40);
        Ok(())
    });
}

// std/vec/ops_tests.blood
#[test]
#[cfg(test)]
fn sort_u64_leaves_a_one_item_and_an_empty_list_alone() {
    rt::testing::check(|| {
        let mut one: Vec<u64> = vec![18446744073709551615];
        let mut empty: Vec<u64> = Vec::new();
        one.sort_unstable();
        empty.sort_unstable();
        assert!(one.len() == 1 && one[0] == 18446744073709551615 && empty.is_empty());
        Ok(())
    });
}

// std/vec/ops_tests.blood
#[test]
#[cfg(test)]
fn sort_u64_keeps_a_wide_key_list_when_the_comparison_sort_wins_and_a_narrow_one_on_radix() {
    rt::testing::check(|| {
        let mut wide: Vec<u64> = Vec::new();
        let mut seed: u64 = 0x2545f4914f6cdd1d;
        let mut mixed: u64 = 0;
        for i in 0u64..2000 {
            seed = seed
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            wide.push(seed);
            mixed = mixed ^ seed;
        }
        wide.sort_unstable();
        let mut after: u64 = 0;
        for i in 0u64..2000 {
            if i > 0 {
                assert!(wide[(i - 1) as usize] <= wide[i as usize]);
            }
            after = after ^ wide[i as usize];
        }
        assert_eq!(after, mixed);
        let mut narrow: Vec<u64> = Vec::new();
        for i in 0u64..2000 {
            narrow.push((1999 - i) * 3);
        }
        narrow.sort_unstable();
        assert!(narrow[0] == 0 && narrow[1999] == 5997);
        for i in 1u64..2000 {
            assert!(narrow[(i - 1) as usize] < narrow[i as usize]);
        }
        Ok(())
    });
}

// std/vec/ops_tests.blood
#[test]
#[cfg(test)]
fn sort_u64_adversarial_2_64_almost_sorted_spot_probe_traps_max_b_2_pairs_organ_pipe_sawtooth_2_value_high_bit_u64_max_and()
 {
    rt::testing::check(|| {
        // Every length 0..=66 reversed and pseudo-random.
        // Every length 0..=66 reversed and pseudo-random.
        for n in 0u64..67 {
            let mut rev: Vec<u64> = Vec::with_capacity(n as usize);
            let mut rnd: Vec<u64> = Vec::with_capacity(n as usize);
            let mut seed: u64 = 0x517cc1b727220a95u64.wrapping_add(n * 97);
            for i in 0..n {
                rev.push(u64::MAX - i);
                seed = seed
                    .wrapping_mul(6364136223846793005)
                    .wrapping_add(1442695040888963407);
                rnd.push(seed);
            }
            assert!(rt::vec_ops_tests::agrees(&mut rev) && rt::vec_ops_tests::agrees(&mut rnd));
        }
        // Almost-sorted inputs where xs[0..=3] and xs[n-2..=n-1] ARE sorted (forces full scan in is_sorted_u64_fast).
        // Almost-sorted inputs where xs[0..=3] and xs[n-2..=n-1] ARE sorted (forces full scan in is_sorted_u64_fast).
        let trap_ns: Vec<u64> = vec![64, 256, 512, 1024, 2048, 4096];
        for ti in 0..trap_ns.len() as u64 {
            let n: u64 = trap_ns[ti as usize];
            let spots: Vec<u64> = vec![4, n / 4, n / 2, n - 3];
            for si in 0..spots.len() as u64 {
                let mut v: Vec<u64> = Vec::with_capacity(n as usize);
                for i in 0..n {
                    v.push(i * 17 + 5);
                }
                let at: u64 = spots[si as usize];
                v.swap(at as usize, (at + 1) as usize);
                assert!(rt::vec_ops_tests::agrees(&mut v));
            }
        }
        // Exact max_b == 2 across every bucket (including quarter boundaries q, 2q, 3q, and high-bit u64.MAX).
        // Exact max_b == 2 across every bucket (including quarter boundaries q, 2q, 3q, and high-bit u64.MAX).
        let pair_ns: Vec<u64> = vec![128, 256, 512, 1024];
        for pi in 0..pair_ns.len() as u64 {
            let n: u64 = pair_ns[pi as usize];
            let mut v: Vec<u64> = Vec::with_capacity(n as usize);
            let half: u64 = n / 2;
            for b in 0..half {
                let hi: u64 = (half - 1 - b) << 54;
                v.push(hi | 0x3fffffffffffff);
                v.push(hi | 1);
            }
            // Mix in equal-pair buckets as well.
            // Mix in equal-pair buckets as well.
            v[0] = v[1];
            let h0: u64 = heap_allocs();
            assert!(rt::vec_ops_tests::agrees(&mut v));
            let _ = h0;
            let mut v2: Vec<u64> = Vec::with_capacity(n as usize);
            for b in 0..half {
                let hi: u64 = (half - 1 - b) << 54;
                v2.push(hi | 99);
                v2.push(hi | 7);
            }
            let a0: u64 = heap_allocs();
            v2.sort_unstable();
            assert_eq!(heap_allocs(), a0);
            for i in 1..n {
                assert!(v2[(i - 1) as usize] <= v2[i as usize]);
            }
        }
        // Odd/even boundaries across 8/9/10/11-bit MSD and LSD tiers: sawtooth, organ-pipe, 2-value, high_bit==8.
        // Odd/even boundaries across 8/9/10/11-bit MSD and LSD tiers: sawtooth, organ-pipe, 2-value, high_bit==8.
        let edge_ns: Vec<u64> = vec![
            127, 255, 257, 511, 513, 1023, 1025, 2047, 2048, 2049, 4095, 4096,
        ];
        for ei in 0..edge_ns.len() as u64 {
            let n: u64 = edge_ns[ei as usize];
            let mut saw: Vec<u64> = Vec::with_capacity(n as usize);
            let mut pipe: Vec<u64> = Vec::with_capacity(n as usize);
            let mut two: Vec<u64> = Vec::with_capacity(n as usize);
            let mut hb8: Vec<u64> = Vec::with_capacity(n as usize);
            for i in 0..n {
                saw.push((i % 37) << 20 | (n - i));
                pipe.push(if i < n / 2 { i * 5 } else { (n - i) * 5 });
                two.push(if (i & 1) == 0 { u64::MAX } else { 0 });
                hb8.push((n - 1 - i) & 511);
            }
            assert!(
                rt::vec_ops_tests::agrees(&mut saw)
                    && rt::vec_ops_tests::agrees(&mut pipe)
                    && rt::vec_ops_tests::agrees(&mut two)
                    && rt::vec_ops_tests::agrees(&mut hb8)
            );
        }
        Ok(())
    });
}

// std/vec/ops_tests.blood
#[test]
#[cfg(test)]
fn sort_u64_handles_shared_high_bit_constant_prefixes_when_high_bit_bits_and_all_equal_ranges() {
    rt::testing::check(|| {
        let ns: [u64; 5] = [64, 512, 1024, 2048, 4096];
        for ni in 0..5u64 {
            let n: u64 = ns[ni as usize];
            let mut pref: Vec<u64> = Vec::with_capacity(n as usize);
            let mut same: Vec<u64> = Vec::with_capacity(n as usize);
            for i in 0..n {
                pref.push(0xFFFF_FFFF_FFFF_FF00 | ((n - 1 - i) & 255));
                same.push(0xDEAD_BEEF_CAFE_BABE);
            }
            assert!(rt::vec_ops_tests::agrees(&mut pref) && rt::vec_ops_tests::agrees(&mut same));
            let want_hi: u64 = 0xFFFF_FFFF_FFFF_FF00 | (if n < 256 { n - 1 } else { 255 });
            assert!(pref[0] == 0xFFFF_FFFF_FFFF_FF00 && pref[(n - 1) as usize] == want_hi);
            assert!(
                same[0] == 0xDEAD_BEEF_CAFE_BABE && same[(n - 1) as usize] == 0xDEAD_BEEF_CAFE_BABE
            );
        }
        Ok(())
    });
}

// std/vec/ops_tests.blood
#[test]
#[cfg(test)]
fn append_move_moves_owned_strings_in_order_into_an_empty_pre_sized_or_non_empty_vec() {
    rt::testing::check(|| {
        let mut a: Vec<Str> = Vec::new();
        rt::append_move(&mut a, rt::vec_ops_tests::long_strs("x", 0, 40));
        assert!(rt::vec_ops_tests::holds_long(&a, "x", 40));
        let mut b: Vec<Str> = Vec::with_capacity(40);
        rt::append_move(&mut b, rt::vec_ops_tests::long_strs("x", 0, 10));
        rt::append_move(&mut b, rt::vec_ops_tests::long_strs("x", 10, 25));
        rt::append_move(&mut b, rt::vec_ops_tests::long_strs("x", 35, 5));
        assert!(rt::vec_ops_tests::holds_long(&b, "x", 40));
        let mut c: Vec<Str> = rt::vec_ops_tests::long_strs("x", 0, 3);
        rt::append_move(&mut c, rt::vec_ops_tests::long_strs("x", 3, 37));
        assert!(rt::vec_ops_tests::holds_long(&c, "x", 40));
        rt::append_move(&mut c, Vec::new());
        assert!(rt::vec_ops_tests::holds_long(&c, "x", 40));
        let mut d: Vec<Str> = Vec::new();
        rt::append_move(&mut d, Vec::new());
        assert!(d.is_empty());
        let mut e: Vec<Str> = rt::vec_ops_tests::long_strs("y", 0, 1);
        let parts: Vec<Vec<Str>> = vec![
            rt::vec_ops_tests::long_strs("y", 1, 1),
            rt::vec_ops_tests::long_strs("y", 2, 30),
            Vec::new(),
            rt::vec_ops_tests::long_strs("y", 32, 8),
        ];
        for part in parts {
            rt::append_move(&mut e, part);
        }
        assert!(rt::vec_ops_tests::holds_long(&e, "y", 40));
        Ok(())
    });
}

// std/vec/ops_tests.blood
#[test]
#[cfg(test)]
fn append_move_into_an_empty_vec_steals_more_without_allocating_at_zero_or_equal_capacity() {
    rt::testing::check(|| {
        let native: bool = 0u64 == 0;
        let src: Vec<Str> = rt::vec_ops_tests::long_strs("z", 0, 64);
        let mut v: Vec<Str> = Vec::new();
        let a0: u64 = heap_allocs();
        rt::append_move(&mut v, src);
        if native {
            assert_eq!(heap_allocs(), a0);
        }
        assert!(rt::vec_ops_tests::holds_long(&v, "z", 64));
        let same: Vec<Str> = rt::vec_ops_tests::long_strs("z", 0, 64);
        let mut w: Vec<Str> = Vec::with_capacity(64);
        let a1: u64 = heap_allocs();
        rt::append_move(&mut w, same);
        if native {
            assert_eq!(heap_allocs(), a1);
        }
        assert!(rt::vec_ops_tests::holds_long(&w, "z", 64));
        Ok(())
    });
}

// std/vec/ops_tests.blood
#[test]
#[cfg(test)]
fn append_move_onto_a_non_empty_vec_reserves_at_most_once_and_keeps_both_halves_in_order() {
    rt::testing::check(|| {
        let native: bool = 0u64 == 0;
        let mut v: Vec<Str> = rt::vec_ops_tests::long_strs("g", 0, 2);
        let more: Vec<Str> = rt::vec_ops_tests::long_strs("g", 2, 62);
        let a0: u64 = heap_allocs();
        rt::append_move(&mut v, more);
        if native {
            assert!(heap_allocs() - a0 <= 1);
        }
        assert!(rt::vec_ops_tests::holds_long(&v, "g", 64));
        let mut roomy: Vec<u64> = Vec::with_capacity(100);
        roomy.push(0);
        let mut tail: Vec<u64> = Vec::with_capacity(3);
        for i in 1..4u64 {
            tail.push(i);
        }
        let a1: u64 = heap_allocs();
        rt::append_move(&mut roomy, tail);
        if native {
            assert_eq!(heap_allocs(), a1);
        }
        assert_eq!(roomy.len() as u64, 4);
        for i in 0..4u64 {
            assert_eq!(roomy[i as usize], i);
        }
        Ok(())
    });
}
