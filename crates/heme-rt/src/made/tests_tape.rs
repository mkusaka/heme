//! Translated from `std.tests.tape`.
pub use crate::made::types::*;
use crate::*;
use std::sync::{Arc, Mutex};

// std/tape_tests.blood
#[test]
#[cfg(test)]
fn tape_property_drives_a_simulated_disk_crash() {
    fn run(seed: u64, t: &mut rt::Tape) -> TestResult {
        let recovered = {
            let _layer_1 = rt::sim::SimDisk::provide();
            let _layer_2 = rt::sys::SimFs::provide();

            rt::tape_tests::dirty_crash(t)?
        };
        assert!((recovered == vec![1] || recovered == vec![2]));
        // Guided mutations can include out-of-range or unused draws.
        // Guided mutations can include out-of-range or unused draws.
        let mut replay = Tape::replaying(&t.draws);
        assert!(
            {
                let _layer_5 = rt::sim::SimDisk::provide();
                let _layer_6 = rt::sys::SimFs::provide();

                rt::tape_tests::dirty_crash(&mut replay)?
            } == recovered
        );
        assert_eq!(replay.at, t.at);
        // Reduced witness: skip both directory syncs, land the dirty byte.
        // Reduced witness: skip both directory syncs, land the dirty byte.
        let mut shrunk = Tape::replaying_strict(&[0, 0, 1]);
        assert!(
            {
                let _layer_9 = rt::sim::SimDisk::provide();
                let _layer_10 = rt::sys::SimFs::provide();

                rt::tape_tests::dirty_crash(&mut shrunk)?
            } == vec![2]
        );
        assert!(matches!(rt::tape::check_exact(&shrunk), None));
        Ok(())
    }
    rt::testing::check(|| {
        (0..8).try_for_each(|seed| {
            let (w, mut t) = rt::testing::case_words(seed, &[]);
            run(seed, &mut t)
        })
    });
}

// std/tape_tests.blood
#[test]
#[cfg(test)]
fn uint_span_handles_full_u64_range_and_upper_bound_spans_without_overflow() {
    rt::testing::check(|| {
        let mut r0: Tape = Tape::replaying(&[0, u64::MAX, 42]);
        assert_eq!(r0.uint_span(0, u64::MAX), 0);
        assert_eq!(r0.uint_span(0, u64::MAX), u64::MAX);
        assert_eq!(r0.uint_span(0, u64::MAX), 42);
        assert_eq!(r0.at, 3);
        let mut f: Tape = Tape::fresh(99);
        let full: u64 = f.uint_span(0, u64::MAX);
        let hi_minus1: u64 = f.uint_span(0, u64::MAX - 1);
        let lo_plus1: u64 = f.uint_span(1, u64::MAX);
        let single_max: u64 = f.uint_span(u64::MAX, u64::MAX);
        let single_zero: u64 = f.uint_span(0, 0);
        assert!(hi_minus1 <= u64::MAX - 1);
        assert!(lo_plus1 >= 1);
        assert!(single_max == u64::MAX && single_zero == 0);
        let mut rep: Tape = Tape::replaying_strict(&rt::clone_vec(&f.draws));
        assert_eq!(rep.uint_span(0, u64::MAX), full);
        assert_eq!(rep.uint_span(0, u64::MAX - 1), hi_minus1);
        assert_eq!(rep.uint_span(1, u64::MAX), lo_plus1);
        assert_eq!(rep.uint_span(u64::MAX, u64::MAX), u64::MAX);
        assert_eq!(rep.uint_span(0, 0), 0);
        assert!(matches!(rt::tape::check_exact(&rep), None));
        let mut empty_strict: Tape = Tape::replaying_strict(&[]);
        assert_eq!(empty_strict.uint_span(0, u64::MAX), 0);
        assert!(
            (match rt::tape::check_exact(&empty_strict) {
                Some(value) => value == "witness ended before draw 0",
                None => false,
            })
        );
        let mut short_strict: Tape = Tape::replaying_strict(&[7]);
        assert_eq!(short_strict.uint_span(0, u64::MAX), 7);
        assert_eq!(short_strict.int_span(i64::MIN, i64::MAX), 0);
        assert!(
            (match rt::tape::check_exact(&short_strict) {
                Some(value) => value == "witness ended before draw 1",
                None => false,
            })
        );
        Ok(())
    });
}

// std/tape_tests.blood
#[test]
#[cfg(test)]
fn int_span_handles_full_i64_range_and_spans_wider_than_i64_max_without_overflow() {
    rt::testing::check(|| {
        let mid: u64 = 0x8000_0000_0000_0000;
        let mut r: Tape = Tape::replaying(&[
            0,
            1,
            2,
            0xFFFF_FFFF_FFFF_FFFD,
            0xFFFF_FFFF_FFFF_FFFE,
            u64::MAX,
        ]);
        assert_eq!(r.int_span(i64::MIN, i64::MAX), 0);
        assert_eq!(r.int_span(i64::MIN, i64::MAX), 1);
        assert_eq!(r.int_span(i64::MIN, i64::MAX), -1);
        assert_eq!(r.int_span(i64::MIN, i64::MAX), i64::MAX);
        assert_eq!(r.int_span(i64::MIN, i64::MAX), i64::MIN + 1);
        assert_eq!(r.int_span(i64::MIN, i64::MAX), i64::MIN);
        let mut r_min: Tape = Tape::replaying(&[0, 1, mid]);
        assert_eq!(r_min.int_span(i64::MIN, 0), 0);
        assert_eq!(r_min.int_span(i64::MIN, 0), -1);
        assert_eq!(r_min.int_span(i64::MIN, 0), i64::MIN);
        let mut r_cross: Tape = Tape::replaying(&[0, 1, 2, 3, mid]);
        assert_eq!(r_cross.int_span(-1, i64::MAX), 0);
        assert_eq!(r_cross.int_span(-1, i64::MAX), 1);
        assert_eq!(r_cross.int_span(-1, i64::MAX), -1);
        assert_eq!(r_cross.int_span(-1, i64::MAX), 2);
        assert_eq!(r_cross.int_span(-1, i64::MAX), i64::MAX);
        let mut r_pos: Tape = Tape::replaying(&[0, 5]);
        assert_eq!(r_pos.int_span(5, 10), 5);
        assert_eq!(r_pos.int_span(5, 10), 10);
        let mut r_neg: Tape = Tape::replaying(&[0, 8]);
        assert_eq!(r_neg.int_span(-10, -2), -2);
        assert_eq!(r_neg.int_span(-10, -2), -10);
        // Every offset in each small range maps to a distinct value in range and never lowers |x|.
        // Every offset in each small range maps to a distinct value in range and never lowers |x|.
        let los: [i64; 3] = [-5, -3, -4];
        let his: [i64; 3] = [3, 5, 4];
        for ri in 0..3u64 {
            let lo: i64 = los[ri as usize];
            let hi: i64 = his[ri as usize];
            let count: u64 = (hi as u64).wrapping_sub(lo as u64) + 1;
            let mut seen: [i64; 9] = [0i64; 9];
            let mut prev_mag: u64 = 0;
            for off in 0..count {
                let mut t: Tape = Tape::replaying(&[off]);
                let x: i64 = t.int_span(lo, hi);
                assert!(x >= lo && x <= hi);
                let mag: u64 = if x < 0 {
                    0u64.wrapping_sub(x as u64)
                } else {
                    x as u64
                };
                assert!(mag >= prev_mag);
                prev_mag = mag;
                for j in 0..off {
                    assert!(seen[j as usize] != x);
                }
                seen[off as usize] = x;
            }
        }
        let mut f: Tape = Tape::fresh(12345);
        let v_full: i64 = f.int_span(i64::MIN, i64::MAX);
        let v_neg: i64 = f.int_span(i64::MIN, 0);
        let v_pos: i64 = f.int_span(-10, i64::MAX);
        let v_min: i64 = f.int_span(i64::MIN, i64::MIN);
        let v_max: i64 = f.int_span(i64::MAX, i64::MAX);
        assert!(v_neg <= 0 && v_pos >= -10);
        assert!(v_min == i64::MIN && v_max == i64::MAX);
        let mut rep: Tape = Tape::replaying_strict(&rt::clone_vec(&f.draws));
        assert_eq!(rep.int_span(i64::MIN, i64::MAX), v_full);
        assert_eq!(rep.int_span(i64::MIN, 0), v_neg);
        assert_eq!(rep.int_span(-10, i64::MAX), v_pos);
        assert_eq!(rep.int_span(i64::MIN, i64::MIN), i64::MIN);
        assert_eq!(rep.int_span(i64::MAX, i64::MAX), i64::MAX);
        assert!(matches!(rt::tape::check_exact(&rep), None));
        Ok(())
    });
}

// std/tape_tests.blood
#[test]
#[cfg(test)]
fn check_exact_distinguishes_exact_trailing_unread_and_drifted_strict_replays() {
    rt::testing::check(|| {
        let mut exact = Tape::replaying_strict(&[1]);
        assert_eq!(exact.pick(4), 1);
        assert!(matches!(rt::tape::check_exact(&exact), None));
        let mut trailing = Tape::replaying_strict(&[1, 2]);
        assert_eq!(trailing.pick(4), 1);
        assert!(matches!(rt::tape::check_exact(&trailing), Some(_)));
        let mut drifted = Tape::replaying_strict(&[9]);
        assert_eq!(drifted.pick(4), 0);
        assert!(matches!(rt::tape::check_exact(&drifted), Some(_)));
        Ok(())
    });
}

// std/tape_tests.blood
#[test]
#[cfg(test)]
fn strict_pick_past_eof_reports_witness_ended_before_draw_not_width_mismatch() {
    rt::testing::check(|| {
        let mut empty: Tape = Tape::replaying_strict(&[]);
        assert_eq!(empty.pick(9), 0);
        assert!(
            (match rt::tape::check_exact(&empty) {
                Some(value) => value == "witness ended before draw 0",
                None => false,
            })
        );
        let mut short: Tape = Tape::replaying_strict(&[2]);
        assert_eq!(short.pick(4), 2);
        assert_eq!(short.pick(9), 0);
        assert!(
            (match rt::tape::check_exact(&short) {
                Some(value) => value == "witness ended before draw 1",
                None => false,
            })
        );
        // Actual width mismatch on a present draw still reports width.
        // Actual width mismatch on a present draw still reports width.
        let mut wide: Tape = Tape::replaying_strict(&[9]);
        assert_eq!(wide.pick(4), 0);
        assert!(
            (match rt::tape::check_exact(&wide) {
                Some(value) => value == "witness draw 0 does not fit width 4",
                None => false,
            })
        );
        Ok(())
    });
}

// std/tape_tests.blood
#[cfg(test)]
rt::shown_piece!(MustNotShow);
#[cfg(test)]
impl std::fmt::Display for MustNotShow {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let mut s = Str::new();
        let _ = s.as_bytes()[s.len() + 1];
        f.write_str(&s)
    }
}

// std/tape_tests.blood
#[test]
#[cfg(test)]
fn bool_companion_matches_pick_2_0_on_replayed_and_fresh_tapes() {
    rt::testing::check(|| {
        let mut rep_b: Tape = Tape::replaying_strict(&[0, 1, 0, 1]);
        let mut rep_p: Tape = Tape::replaying_strict(&[0, 1, 0, 1]);
        for _ in 0u64..4 {
            assert!(rep_b.bool() == (rep_p.pick(2) != 0));
        }
        assert!(matches!(rt::tape::check_exact(&rep_b), None));
        let mut clamp_b: Tape = Tape::replaying(&[9, 1, 0]);
        let mut clamp_p: Tape = Tape::replaying(&[9, 1, 0]);
        for _ in 0u64..3 {
            assert!(clamp_b.bool() == (clamp_p.pick(2) != 0));
        }
        let mut fresh_b: Tape = Tape::fresh(42);
        let mut fresh_p: Tape = Tape::fresh(42);
        let mut saw_false: bool = false;
        let mut saw_true: bool = false;
        for _ in 0u64..32 {
            let got: bool = fresh_b.bool();
            let want: bool = fresh_p.pick(2) != 0;
            assert!(got == want);
            if got {
                saw_true = true;
            } else {
                saw_false = true;
            }
        }
        assert!(saw_false && saw_true && fresh_b.draws == fresh_p.draws);
        Ok(())
    });
}

// std/tape_tests.blood
#[test]
#[cfg(test)]
fn explore_boundary_bias_hits_extreme_edges_and_round_trips_strict_replay() {
    rt::testing::check(|| {
        let mut t: Tape = Tape::fresh_biased(2026);
        let mut vals: Vec<u64> = Vec::new();
        let mut seen_edges: u64 = 0;
        // Mirrors EXPLORE_EDGES_U64 in std/tape.blood (20 sorted boundary edges).
        // Mirrors EXPLORE_EDGES_U64 in std/tape.blood (20 sorted boundary edges).
        let edges: [u64; 20] = [
            0,
            1,
            2,
            127,
            128,
            255,
            256,
            32767,
            32768,
            65535,
            65536,
            0x7FFF_FFFF,
            0x8000_0000,
            0xFFFF_FFFF,
            0x7FFF_FFFF_FFFF_FFFE,
            0x7FFF_FFFF_FFFF_FFFF,
            0x8000_0000_0000_0000,
            0xFFFF_FFFF_FFFF_FFFD,
            0xFFFF_FFFF_FFFF_FFFE,
            u64::MAX,
        ];
        for _ in 0u64..4096 {
            let v: u64 = t.uint_span(0, u64::MAX);
            vals.push(v);
            for ei in 0..20u64 {
                if v == edges[ei as usize] {
                    seen_edges = seen_edges | (1u64 << ei);
                }
            }
        }
        assert_eq!(seen_edges, 0xF_FFFF);
        let mut rep: Tape = Tape::replaying_strict(&rt::clone_vec(&t.draws));
        for i in 0..4096u64 {
            assert_eq!(rep.uint_span(0, u64::MAX), vals[i as usize]);
        }
        assert!(matches!(rt::tape::check_exact(&rep), None));
        // uint_span on fresh_biased stays in bounds and hits both the zero and last edges for every width.
        // uint_span on fresh_biased stays in bounds and hits both the zero and last edges for every width.
        let widths: [u64; 5] = [1, 2, 3, 17, 1000];
        for wi in 0..5u64 {
            let n: u64 = widths[wi as usize];
            let mut bound: Tape = Tape::fresh_biased(77 + wi);
            let mut hit_first: bool = false;
            let mut hit_last: bool = false;
            for _ in 0u64..4096 {
                let v: u64 = bound.uint_span(0, n - 1);
                assert!(v < n);
                if v == 0 {
                    hit_first = true;
                }
                if v == n - 1 {
                    hit_last = true;
                }
            }
            assert!(hit_first && hit_last);
        }
        Ok(())
    });
}

// std/tape_tests.blood
#[test]
#[cfg(test)]
fn fresh_biased_hits_span_edges_while_fresh_and_pick_stay_uniform() {
    rt::testing::check(|| {
        let mut t_mid: Tape = Tape::fresh_biased(31415);
        let mut hit_half: bool = false;
        let mut hit_n3: bool = false;
        let mut hit_n2: bool = false;
        let mut hit_n1: bool = false;
        for _ in 0u64..4096 {
            let v: u64 = t_mid.uint_span(0, 999);
            if v == 500 {
                hit_half = true;
            }
            if v == 997 {
                hit_n3 = true;
            }
            if v == 998 {
                hit_n2 = true;
            }
            if v == 999 {
                hit_n1 = true;
            }
        }
        assert!(hit_half && hit_n3 && hit_n2 && hit_n1);
        let mut t_u: Tape = Tape::fresh_biased(2026);
        let mut hit_u64_max: bool = false;
        for _ in 0u64..4096 {
            if t_u.uint_span(0, u64::MAX) == u64::MAX {
                hit_u64_max = true;
            }
        }
        assert!(hit_u64_max);
        let mut t_i64: Tape = Tape::fresh_biased(4242);
        let mut hit_i64_min: bool = false;
        let mut hit_i64_max: bool = false;
        for _ in 0u64..4096 {
            let v: i64 = t_i64.int_span(i64::MIN, i64::MAX);
            if v == i64::MIN {
                hit_i64_min = true;
            }
            if v == i64::MAX {
                hit_i64_max = true;
            }
        }
        assert!(hit_i64_min && hit_i64_max);
        let mut t_i32: Tape = Tape::fresh_biased(5151);
        let mut hit_i32_max: bool = false;
        for _ in 0u64..4096 {
            let v: i64 = t_i32.int_span(i32::MIN as i64, i32::MAX as i64);
            if v == i32::MAX as i64 {
                hit_i32_max = true;
            }
        }
        assert!(hit_i32_max);
        // fresh stays 100% uniform: exactly one rng.below(n) call per draw.
        // fresh stays 100% uniform: exactly one rng.below(n) call per draw.
        let mut fresh_pick: Tape = Tape::fresh(2026);
        let mut fresh_raw: Rng = rt::rand::seeded(2026);
        for _ in 0u64..64 {
            assert_eq!(fresh_pick.pick(1000), fresh_raw.below(1000));
        }
        let mut fresh_span: Tape = Tape::fresh(2026);
        let mut fresh_span_raw: Rng = rt::rand::seeded(2026);
        for _ in 0u64..64 {
            assert_eq!(fresh_span.uint_span(0, 999), fresh_span_raw.below(1000));
        }
        let mut fresh_full: Tape = Tape::fresh(77);
        let mut fresh_full_raw: Rng = rt::rand::seeded(77);
        for _ in 0u64..64 {
            assert_eq!(fresh_full.uint_span(0, u64::MAX), fresh_full_raw.next());
        }
        // fresh_biased's pick stays uniform too: bias never enters pick.
        // fresh_biased's pick stays uniform too: bias never enters pick.
        let mut biased_pick: Tape = Tape::fresh_biased(2026);
        let mut biased_pick_raw: Rng = rt::rand::seeded(2026);
        for _ in 0u64..64 {
            assert_eq!(biased_pick.pick(1000), biased_pick_raw.below(1000));
        }
        Ok(())
    });
}

// std/tape_tests.blood
#[test]
#[cfg(test)]
fn fresh_biased_asymmetric_zero_crossing_int_span_hits_both_endpoints_and_nearer_edge() {
    rt::testing::check(|| {
        let mut a: Tape = Tape::fresh_biased(101);
        let mut a_lo: bool = false;
        let mut a_hi: bool = false;
        for _ in 0u64..4096 {
            let v: i64 = a.int_span(-1000, i64::MAX);
            if v == -1000 {
                a_lo = true;
            }
            if v == i64::MAX {
                a_hi = true;
            }
        }
        assert!(a_lo && a_hi);
        let mut b: Tape = Tape::fresh_biased(202);
        let mut b_lo: bool = false;
        let mut b_hi: bool = false;
        for _ in 0u64..4096 {
            let v: i64 = b.int_span(i64::MIN, 1000);
            if v == i64::MIN {
                b_lo = true;
            }
            if v == 1000 {
                b_hi = true;
            }
        }
        assert!(b_lo && b_hi);
        let mut c: Tape = Tape::fresh_biased(303);
        let mut c_lo: bool = false;
        let mut c_hi: bool = false;
        for _ in 0u64..4096 {
            let v: i64 = c.int_span(-300, 50000);
            if v == -300 {
                c_lo = true;
            }
            if v == 50000 {
                c_hi = true;
            }
        }
        assert!(c_lo && c_hi);
        Ok(())
    });
}

// std/tape_tests.blood
#[test]
#[cfg(test)]
fn fresh_biased_replay_reads_recorded_draws_verbatim_without_biasing() {
    rt::testing::check(|| {
        let mut t: Tape = Tape::fresh_biased(2026);
        t.draws.push(333);
        t.draws.push(2001);
        t.draws.push(999);
        assert_eq!(t.uint_span(0, 999), 333);
        assert_eq!(t.int_span(-1000, i64::MAX), 1001);
        assert_eq!(t.uint_span(0, 999), 999);
        // The three replay reads did not touch rng: the next fresh draws match a fresh tape.
        // The three replay reads did not touch rng: the next fresh draws match a fresh tape.
        let mut control: Tape = Tape::fresh_biased(2026);
        assert_eq!(t.uint_span(0, 999), control.uint_span(0, 999));
        assert_eq!(
            t.int_span(-1000, i64::MAX),
            control.int_span(-1000, i64::MAX)
        );
        assert_eq!(t.uint_span(0, u64::MAX), control.uint_span(0, u64::MAX));
        Ok(())
    });
}
