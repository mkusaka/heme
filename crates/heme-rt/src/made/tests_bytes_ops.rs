//! Translated from `std.tests.bytes_ops`.
pub use crate::made::types::*;
use crate::*;
use std::sync::{Arc, Mutex};

// std/bytes/ops_tests.blood
#[test]
#[cfg(test)]
fn whole_slice_searches_and_counts_exclude_matching_bytes_just_outside_unaligned_views() {
    rt::testing::check(|| {
        let lengths: Vec<u64> = vec![
            0, 1, 15, 16, 17, 31, 32, 33, 63, 64, 65, 127, 128, 129, 191, 192, 193, 767, 768, 769,
        ];
        for &n in lengths.iter() {
            let mut buf: Vec<u8> = vec![0xffu8; (n + 2) as usize];
            buf[0] = 0;
            buf[(n + 1) as usize] = 0x80;
            let data = &(&buf)[1..(n + 1) as usize];
            assert!(matches!(rt::bytes::find_byte_opt(data, 0), None));
            assert!(matches!(rt::bytes::find_any2(data, 0, 0x80), None));
            assert_eq!(rt::bytes::count_byte(data, 0x80), 0);
            assert_eq!(rt::bytes::count_byte(data, 0xff), n);
            assert_eq!(rt::bytes::common_prefix_len(data, data), n);
            assert!(matches!(data.cmp(&data), Ordering::Equal));
            if n > 0 {
                assert!(rt::bytes::find_byte_opt(data, 0xff) == Some(0));
                assert!(rt::bytes::find_any2(data, 0xff, 0xff) == Some(0));
            }
        }
        Ok(())
    });
}

// std/bytes/ops_tests.blood
#[test]
#[cfg(test)]
fn the_earliest_hit_wins_across_simd_blocks_and_in_the_tail() {
    rt::testing::check(|| {
        let mut buf: Vec<u8> = vec![0u8; 1027];
        buf[1025] = 0xff;
        let last = &(&buf)[1..1026];
        assert!(rt::bytes::find_byte_opt(last, 0xff) == Some(1024));
        assert!(rt::bytes::find_any2(last, 0x80, 0xff) == Some(1024));
        assert_eq!(rt::bytes::count_byte(last, 0xff), 1);
        buf[64] = 0x80;
        let both = &(&buf)[1..1026];
        assert!(rt::bytes::find_any2(both, 0xff, 0x80) == Some(63));
        assert!(rt::bytes::find_any2(both, 0x80, 0xff) == Some(63));
        assert_eq!(
            rt::bytes::find_byte(both, 64, both.len() as u64, 0x80),
            both.len() as u64
        );
        Ok(())
    });
}

// std/bytes/ops_tests.blood
#[test]
#[cfg(test)]
fn byte_comparison_stops_at_the_first_unequal_unsigned_lane_or_the_shorter_length() {
    rt::testing::check(|| {
        let left: Vec<u8> = vec![0x7fu8; 66];
        let mut right: Vec<u8> = vec![0x7fu8; 68];
        let a = &(&left)[1..66];
        for i in 0u64..65 {
            let prefix = &(&right)[3..(3 + i) as usize];
            assert_eq!(rt::bytes::common_prefix_len(a, prefix), i);
            assert!(matches!(a.cmp(&prefix), Ordering::Greater));
            assert!(matches!(prefix.cmp(&a), Ordering::Less));
            right[(3 + i) as usize] = 0x80;
            if i + 1 < 65 {
                right[(4 + i) as usize] = 0;
            }
            let b = &(&right)[3..68];
            assert_eq!(rt::bytes::common_prefix_len(a, b), i);
            assert!(matches!(rt::bytes::cmp(a, b), Ordering::Less));
            assert!(matches!(b.cmp(&a), Ordering::Greater));
            right[(3 + i) as usize] = 0x7f;
            if i + 1 < 65 {
                right[(4 + i) as usize] = 0x7f;
            }
        }
        assert!(matches!(a.cmp(&&(&right)[3..68]), Ordering::Equal));
        Ok(())
    });
}

// std/bytes/ops_tests.blood
#[test]
#[cfg(test)]
fn common_prefix_len_and_eq_cover_0_64_128b_page_boundaries_unaligned_offsets_and_non_ascii() {
    rt::testing::check(|| {
        assert!((*rt::bytes_ops_tests::BYTES_OPS_CONST_EDGES_OK));
        let extra: Vec<u64> = vec![
            65, 95, 96, 97, 127, 128, 129, 159, 160, 161, 191, 192, 223, 224, 255, 256, 257, 383,
            384, 385, 511, 512, 513, 4095, 4096,
        ];
        let mut lens: Vec<u64> = Vec::new();
        for n in 0..65u64 {
            lens.push(n);
        }
        for ei in 0..extra.len() as u64 {
            lens.push(extra[ei as usize]);
        }
        for li in 0..lens.len() as u64 {
            let n: u64 = lens[li as usize];
            let mut la: Vec<u8> = vec![0; (n + 19) as usize];
            let mut lb: Vec<u8> = vec![0; (n + 19) as usize];
            for i in 0..n {
                let v: u8 = (0x80 + ((i * 37 + 13) & 0x7f)) as u8;
                la[(3 + i) as usize] = v;
                lb[(11 + i) as usize] = v;
            }
            assert_eq!(
                rt::bytes::common_prefix_len(
                    &(&la)[3..(3 + n) as usize],
                    &(&lb)[11..(11 + n) as usize]
                ),
                n
            );
            assert!(rt::bytes::eq(
                &(&la)[3..(3 + n) as usize],
                &(&lb)[11..(11 + n) as usize]
            ));
            if n > 0 {
                let mut probes: Vec<u64> = vec![0, n >> 1u64, n - 1];
                if n > 32 {
                    probes.push(31);
                    probes.push(32);
                }
                if n > 128 {
                    probes.push(63);
                    probes.push(64);
                    probes.push(95);
                    probes.push(96);
                    probes.push(127);
                    probes.push(128);
                }
                if n > 160 {
                    probes.push(159);
                    probes.push(160);
                }
                if n > 192 {
                    probes.push(191);
                    probes.push(192);
                }
                if n > 224 {
                    probes.push(223);
                    probes.push(224);
                }
                if n > 256 {
                    probes.push(255);
                    probes.push(256);
                }
                for pi in 0..probes.len() as u64 {
                    let p: u64 = probes[pi as usize];
                    if p < n {
                        lb[(11 + p) as usize] = lb[(11 + p) as usize] ^ 0x01;
                        assert_eq!(
                            rt::bytes::common_prefix_len(
                                &(&la)[3..(3 + n) as usize],
                                &(&lb)[11..(11 + n) as usize]
                            ),
                            p
                        );
                        assert!(!rt::bytes::eq(
                            &(&la)[3..(3 + n) as usize],
                            &(&lb)[11..(11 + n) as usize]
                        ));
                        lb[(11 + p) as usize] = la[(3 + p) as usize];
                    }
                }
            }
        }
        assert!(!rt::bytes::eq(b"", b"\x80") && rt::bytes::common_prefix_len(b"", b"\x80") == 0);
        assert_eq!(
            rt::bytes::common_prefix_len(b"\x80\xff", b"\x80\xff\x00"),
            2
        );
        Ok(())
    });
}

// std/bytes/ops_tests.blood
#[test]
#[cfg(test)]
fn find_covers_adaptive_pair_swaps_mismatch_in_high_word_0_64b_lengths_offsets_0_33_and_non_ascii()
{
    rt::testing::check(|| {
        // 0..=64B haystacks with empty, single-byte, 4..=8B, and 9B needles at start/end and offsets 0..=33.
        // 0..=64B haystacks with empty, single-byte, 4..=8B, and 9B needles at start/end and offsets 0..=33.
        let nlens: Vec<u64> = vec![0, 1, 2, 3, 4, 5, 6, 7, 8, 9];
        for hlen in 0..65u64 {
            for ni in 0..nlens.len() as u64 {
                let m: u64 = nlens[ni as usize];
                let mut ndl: Vec<u8> = vec![0; m as usize];
                for k in 0..m {
                    ndl[k as usize] = (0xc0 + k * 5) as u8;
                }
                let mut hay: Vec<u8> = vec![0x80; hlen as usize];
                if m == 0 {
                    assert_eq!(rt::bytes::find(&hay, 0, hlen, &ndl), 0);
                    assert_eq!(rt::bytes::find(&hay, hlen, hlen, &ndl), hlen);
                } else if m > hlen {
                    assert_eq!(rt::bytes::find(&hay, 0, hlen, &ndl), hlen);
                } else {
                    assert_eq!(rt::bytes::find(&hay, 0, hlen, &ndl), hlen);
                    let last: u64 = hlen - m;
                    let max_off: u64 = if last < 33 { last } else { 33 };
                    for pos in 0..max_off + 1 {
                        for k in 0..m {
                            hay[(pos + k) as usize] = ndl[k as usize];
                        }
                        assert_eq!(rt::bytes::find(&hay, 0, hlen, &ndl), pos);
                        assert_eq!(rt::bytes::find(&hay, pos + 1, hlen, &ndl), hlen);
                        for k in 0..m {
                            hay[(pos + k) as usize] = 0x80;
                        }
                    }
                    if last > 33 {
                        for k in 0..m {
                            hay[(last + k) as usize] = ndl[k as usize];
                        }
                        assert_eq!(rt::bytes::find(&hay, 0, hlen, &ndl), last);
                    }
                }
            }
        }
        // Adaptive pair swaps for m = 4..=8: mismatch in low word (d0) and high word only (d1),
        // multiple swaps past PAIR_SWAP_MAX, match at cand + 1, and decoy at last valid start (starts - 1).
        // Adaptive pair swaps for m = 4..=8: mismatch in low word (d0) and high word only (d1),
        // multiple swaps past PAIR_SWAP_MAX, match at cand + 1, and decoy at last valid start (starts - 1).
        let kw: Vec<Str> = vec![
            Str::lit("impl"),
            Str::lit("trait"),
            Str::lit("struct"),
            Str::lit("service"),
            Str::lit("continue"),
        ];
        for ki in 0..kw.len() as u64 {
            let s = &kw[ki as usize];
            let m: u64 = s.len() as u64;
            let ndl: Vec<u8> = s.as_bytes().to_vec();
            let (k1, k2) = rt::bytes::find_pair_offsets(&ndl);
            // High-word-only mismatch decoy (matches w0 bytes 0..4 plus k1/k2, differs at m - 1 when m > 4).
            // High-word-only mismatch decoy (matches w0 bytes 0..4 plus k1/k2, differs at m - 1 when m > 4).
            let mut h_hi: Vec<u8> = vec![0x2e; 512];
            let dpos: Vec<u64> = vec![4, 20, 80, 150];
            for di in 0..dpos.len() as u64 {
                let p: u64 = dpos[di as usize];
                for k in 0..4u64 {
                    h_hi[(p + k) as usize] = ndl[k as usize];
                }
                h_hi[(p + k1) as usize] = ndl[k1 as usize];
                h_hi[(p + k2) as usize] = ndl[k2 as usize];
                if m == 4 {
                    h_hi[p as usize] = ndl[0] ^ 1;
                    h_hi[(p + k1) as usize] = ndl[k1 as usize];
                    h_hi[(p + k2) as usize] = ndl[k2 as usize];
                    if k1 == 0 || k2 == 0 {
                        h_hi[(p + 3) as usize] = ndl[3] ^ 1;
                    }
                }
            }
            assert_eq!(rt::bytes::find(&h_hi, 0, 512, &ndl), 512);
            // True match immediately after swap at cand + 1 = 21 (overlapping decoy at 20).
            // True match immediately after swap at cand + 1 = 21 (overlapping decoy at 20).
            for k in 0..m {
                h_hi[(21 + k) as usize] = ndl[k as usize];
            }
            assert_eq!(rt::bytes::find(&h_hi, 0, 512, &ndl), 21);
            // Match in the final tail (< 32B) and at page boundary 4096 after repeated pair collisions.
            // Match in the final tail (< 32B) and at page boundary 4096 after repeated pair collisions.
            let mut h_pg: Vec<u8> = vec![0x2e; 4120];
            let mut j: u64 = 0;
            while j + m <= 4090 {
                h_pg[(j + k1) as usize] = ndl[k1 as usize];
                h_pg[(j + k2) as usize] = ndl[k2 as usize];
                j += 16;
            }
            assert_eq!(rt::bytes::find(&h_pg, 0, 4120, &ndl), 4120);
            for k in 0..m {
                h_pg[(4096 + k) as usize] = ndl[k as usize];
            }
            assert_eq!(rt::bytes::find(&h_pg, 0, 4120, &ndl), 4096);
            // Swap triggered at cand == starts - 1 (exact end of 128B block, cur == starts).
            // Swap triggered at cand == starts - 1 (exact end of 128B block, cur == starts).
            let sz_end: u64 = 128 + m - 1;
            let mut h_end: Vec<u8> = vec![0x2e; sz_end as usize];
            let last_s: u64 = 127;
            h_end[(last_s + k1) as usize] = ndl[k1 as usize];
            h_end[(last_s + k2) as usize] = ndl[k2 as usize];
            assert_eq!(rt::bytes::find(&h_end, 0, sz_end, &ndl), sz_end);
        }
        // Late-starting burst (> 1024B clean prefix) triggering swap on cand - last_fp < 512,
        // plus repeated-byte needle and overlapping hits.
        // Late-starting burst (> 1024B clean prefix) triggering swap on cand - last_fp < 512,
        // plus repeated-byte needle and overlapping hits.
        let mut h_late: Vec<u8> = vec![0x2e; 1600];
        h_late[1101] = 109;
        h_late[1102] = 112; // "mp" decoy
        h_late[1201] = 109;
        h_late[1202] = 112; // "mp" decoy (gap 100 < 512 -> swap)
        h_late[1300] = 105;
        h_late[1301] = 109;
        h_late[1302] = 112;
        h_late[1303] = 108;
        assert_eq!(rt::bytes::find(&h_late, 0, 1600, b"impl"), 1300);
        let h_rep: Vec<u8> = vec![0xff; 260];
        let mut hits: u64 = 0;
        let mut cur: u64 = 0;
        while cur + 4 <= h_rep.len() as u64 {
            let p: u64 = rt::bytes::find(&h_rep, cur, h_rep.len() as u64, b"\xff\xff\xff\xff");
            if p >= h_rep.len() as u64 {
                break;
            }
            hits += 1;
            cur = p + 1;
        }
        assert_eq!(hits, 257);
        // Search-result correctness across all three rotation branches in find_pair_u32
        // (c3 == c2, c3 == c1, and fresh-byte else), rather than asserting non-collapse directly
        // (find_pair_u32 is private to namespace std): repeated-prefix "aaabaa" and decoys that
        // must not collapse ('e', ' ') onto (' ', ' ').
        // Search-result correctness across all three rotation branches in find_pair_u32
        // (c3 == c2, c3 == c1, and fresh-byte else), rather than asserting non-collapse directly
        // (find_pair_u32 is private to namespace std): repeated-prefix "aaabaa" and decoys that
        // must not collapse ('e', ' ') onto (' ', ' ').
        let mut h_ee: Vec<u8> = vec![0x20; 2048];
        for k in 0u64..5 {
            h_ee[(10 + k) as usize] = b"e x y"[k as usize];
        }
        for k in 0u64..5 {
            h_ee[(30 + k) as usize] = b"e  xy"[k as usize];
        }
        for k in 0u64..5 {
            h_ee[(50 + k) as usize] = b"e   x"[k as usize];
        }
        assert_eq!(rt::bytes::find(&h_ee, 0, 2048, b"e   e"), 2048);
        for k in 0u64..5 {
            h_ee[(1800 + k) as usize] = b"e   e"[k as usize];
        }
        assert_eq!(rt::bytes::find(&h_ee, 0, 2048, b"e   e"), 1800);
        for k in 0u64..5 {
            h_ee[(60 + k) as usize] = b"e   e"[k as usize];
        }
        assert_eq!(rt::bytes::find(&h_ee, 0, 2048, b"e   e"), 60);
        let mut h_e1: Vec<u8> = vec![0x2e; 2048];
        for k in 0u64..5 {
            h_e1[(10 + k) as usize] = b"e   x"[k as usize];
        }
        for k in 0u64..5 {
            h_e1[(40 + k) as usize] = b"x   e"[k as usize];
        }
        assert_eq!(rt::bytes::find(&h_e1, 0, 2048, b"e   e"), 2048);
        for k in 0u64..5 {
            h_e1[(1800 + k) as usize] = b"e   e"[k as usize];
        }
        assert_eq!(rt::bytes::find(&h_e1, 0, 2048, b"e   e"), 1800);
        for k in 0u64..5 {
            h_e1[(60 + k) as usize] = b"e   e"[k as usize];
        }
        assert_eq!(rt::bytes::find(&h_e1, 0, 2048, b"e   e"), 60);
        let mut h_eq: Vec<u8> = vec![0x2e; 256];
        for k in 0u64..4 {
            h_eq[(10 + k) as usize] = b"axxa"[k as usize];
        }
        for k in 0u64..4 {
            h_eq[(30 + k) as usize] = b"aaxa"[k as usize];
        }
        assert_eq!(rt::bytes::find(&h_eq, 0, 256, b"aaaa"), 256);
        for k in 0u64..4 {
            h_eq[(200 + k) as usize] = b"aaaa"[k as usize];
        }
        assert_eq!(rt::bytes::find(&h_eq, 0, 256, b"aaaa"), 200);
        let mut h_aa: Vec<u8> = vec![0; 1200];
        let mut ai: u64 = 0;
        while ai + 6 <= 1200 {
            for k in 0u64..6 {
                h_aa[(ai + k) as usize] = b"aaabxx"[k as usize];
            }
            ai += 6;
        }
        assert_eq!(rt::bytes::find(&h_aa, 0, 1200, b"aaabaa"), 1200);
        for k in 0u64..6 {
            h_aa[(1020 + k) as usize] = b"aaabaa"[k as usize];
        }
        assert_eq!(rt::bytes::find(&h_aa, 0, 1200, b"aaabaa"), 1020);
        let mut h_tr: Vec<u8> = vec![0x2e; 1600];
        for k in 0u64..5 {
            h_tr[(10 + k) as usize] = b"xrxix"[k as usize];
        }
        for k in 0u64..5 {
            h_tr[(40 + k) as usize] = b"trxit"[k as usize];
        }
        assert_eq!(rt::bytes::find(&h_tr, 0, 1600, b"trait"), 1600);
        for k in 0u64..5 {
            h_tr[(1400 + k) as usize] = b"trait"[k as usize];
        }
        assert_eq!(rt::bytes::find(&h_tr, 0, 1600, b"trait"), 1400);
        Ok(())
    });
}

// std/bytes/ops_tests.blood
#[test]
#[cfg(test)]
fn find_byte_find_byte2_and_find_byte3_match_scalar_reference_across_boundaries_tails_and_272b_handoff()
 {
    rt::testing::check(|| {
        assert!((*rt::bytes_ops_tests::FIND_BYTE_CONST_PROBE_OK));
        // Exhaustive single-byte and two-hit sweep across 0..=270 (adjacent off+1 and cross-block off+33),
        // including in-range 0x00/0x80/0xff and duplicate needles.
        // Exhaustive single-byte and two-hit sweep across 0..=270 (adjacent off+1 and cross-block off+33),
        // including in-range 0x00/0x80/0xff and duplicate needles.
        let mut buf: Vec<u8> = vec![0x41; 900];
        let mut len: u64 = 0;
        while len <= 270 {
            for i in 0u64..len + 2 {
                buf[i as usize] = 0x41;
            }
            buf[len as usize] = 0x00;
            buf[(len + 1) as usize] = 0xff;
            let v = &(&buf)[..(len + 2) as usize];
            assert_eq!(rt::bytes::find_byte(v, 0, len, 0x00), len);
            assert_eq!(rt::bytes::find_byte2(v, 0, len, 0x00, 0xff), len);
            assert_eq!(rt::bytes::find_byte3(v, 0, len, 0x00, 0x80, 0xff), len);
            for off in 0u64..len {
                let h: u8 = if off == 0 {
                    0x00
                } else if off + 1 == len {
                    0xff
                } else {
                    0x80
                };
                buf[off as usize] = h;
                let v1 = &(&buf)[..(len + 2) as usize];
                assert_eq!(rt::bytes::find_byte(v1, 0, len, h), off);
                assert_eq!(rt::bytes::find_byte2(v1, 0, len, 0x01, h), off);
                assert_eq!(rt::bytes::find_byte2(v1, 0, len, h, h), off);
                assert_eq!(rt::bytes::find_byte3(v1, 0, len, 0x01, 0x02, h), off);
                if off + 1 < len {
                    buf[(off + 1) as usize] = 0x10;
                    let va = &(&buf)[..(len + 2) as usize];
                    assert_eq!(rt::bytes::find_byte2(va, 0, len, 0x10, h), off);
                    buf[(off + 1) as usize] = 0x41;
                }
                if off + 33 < len {
                    buf[(off + 33) as usize] = 0xf0;
                    let v2 = &(&buf)[..(len + 2) as usize];
                    assert_eq!(rt::bytes::find_byte2(v2, 0, len, 0xf0, h), off);
                    assert_eq!(rt::bytes::find_byte3(v2, 0, len, 0x01, 0xf0, h), off);
                    buf[(off + 33) as usize] = 0x41;
                }
                buf[off as usize] = 0x41;
            }
            len += 1;
        }
        // Remainder-tail, 128B/288B dispatch cutoffs, 272B/304B handoff, 64B loop miss/exit, and
        // multi-iteration 256B skip boundaries for both from = 0 and from = 30 (with competing hits at
        // from - 1 and to).
        // Remainder-tail, 128B/288B dispatch cutoffs, 272B/304B handoff, 64B loop miss/exit, and
        // multi-iteration 256B skip boundaries for both from = 0 and from = 30 (with competing hits at
        // from - 1 and to).
        let rems: Vec<u64> = vec![
            49, 63, 64, 65, 79, 80, 81, 95, 96, 97, 127, 128, 129, 240, 271, 272, 273, 287, 288,
            289, 303, 304, 305, 335, 336, 337, 527, 528, 529, 543, 544, 545, 591, 592, 593, 784,
            800,
        ];
        let starts: Vec<u64> = vec![0, 30];
        for fi in 0u64..starts.len() as u64 {
            let from: u64 = starts[fi as usize];
            for ri in 0u64..rems.len() as u64 {
                let rem: u64 = rems[ri as usize];
                let to: u64 = from + rem;
                for i in 0u64..to + 2 {
                    buf[i as usize] = 0x41;
                }
                if from > 0 {
                    buf[(from - 1) as usize] = 0x22;
                }
                buf[to as usize] = 0x5c;
                let vm = &(&buf)[..(to + 2) as usize];
                assert_eq!(rt::bytes::find_byte(vm, from, to, 0x22), to);
                assert_eq!(rt::bytes::find_byte2(vm, from, to, 0x22, 0x5c), to);
                assert_eq!(rt::bytes::find_byte3(vm, from, to, 0x22, 0x5c, 0x0a), to);
                assert_eq!(rt::bytes::find_byte2(vm, from, from, 0x22, 0x5c), from);
                assert_eq!(rt::bytes::find_byte2(vm, to, to, 0x22, 0x5c), to);
                if rem == 240 || rem == 303 || rem == 304 || rem == 336 {
                    for pos in from..to {
                        rt::bytes_ops_tests::check_find_pos(
                            &mut buf, from, to, 2, pos, 0x22, 0x5c, 0x0a,
                        );
                    }
                } else {
                    let edges: Vec<u64> = vec![
                        0,
                        15,
                        16,
                        31,
                        32,
                        47,
                        48,
                        49,
                        63,
                        64,
                        65,
                        79,
                        80,
                        81,
                        95,
                        96,
                        97,
                        127,
                        128,
                        129,
                        270,
                        271,
                        272,
                        273,
                        287,
                        288,
                        289,
                        303,
                        304,
                        335,
                        336,
                        527,
                        528,
                        543,
                        544,
                        545,
                        591,
                        592,
                        783,
                        784,
                        rem - 17,
                        rem - 16,
                        rem - 1,
                    ];
                    for ei in 0u64..edges.len() as u64 {
                        let rel: u64 = edges[ei as usize];
                        if rel < rem {
                            rt::bytes_ops_tests::check_find_pos(
                                &mut buf,
                                from,
                                to,
                                2,
                                from + rel,
                                0x22,
                                0x5c,
                                0x0a,
                            );
                        }
                    }
                }
            }
        }
        // Tight slice ends (to == buf.len()), inline-ladder cutoffs 49..=98, and odd lengths 33 / 161.
        // Tight slice ends (to == buf.len()), inline-ladder cutoffs 49..=98, and odd lengths 33 / 161.
        let tight: Vec<u64> = vec![
            16, 17, 31, 32, 33, 47, 48, 49, 63, 64, 65, 79, 80, 81, 95, 96, 97, 98, 127, 128, 129,
            161, 271, 272, 273, 287, 288, 289, 303, 304, 305, 336, 528, 543, 544, 545,
        ];
        for ti in 0u64..tight.len() as u64 {
            let n: u64 = tight[ti as usize];
            let mut tb: Vec<u8> = vec![0x41; n as usize];
            assert_eq!(rt::bytes::find_byte(&tb, 0, n, 0x10), n);
            assert_eq!(rt::bytes::find_byte2(&tb, 1, n, 0x10, 0x20), n);
            tb[0] = 0x01;
            tb[(n - 1) as usize] = 0x10;
            assert_eq!(rt::bytes::find_byte(&tb, 0, n, 0x01), 0);
            assert_eq!(rt::bytes::find_byte(&tb, 1, n, 0x01), n);
            assert_eq!(rt::bytes::find_byte(&tb, 0, n, 0x10), n - 1);
            assert_eq!(rt::bytes::find_byte(&tb, 1, n, 0x10), n - 1);
            assert_eq!(rt::bytes::find_byte2(&tb, 1, n, 0x01, 0x10), n - 1);
        }
        // Simultaneous hits across m0/m1 of find_first32 (31 & 32), m1/m2 of find_far 64B (303 & 304),
        // and all duplicate-needle patterns for find_byte3.
        // Simultaneous hits across m0/m1 of find_first32 (31 & 32), m1/m2 of find_far 64B (303 & 304),
        // and all duplicate-needle patterns for find_byte3.
        for i in 0u64..400 {
            buf[i as usize] = 0x41;
        }
        buf[31] = 0x00;
        buf[32] = 0xff;
        buf[303] = 0x5c;
        buf[304] = 0x22;
        let vs = &(&buf)[..400];
        assert_eq!(rt::bytes::find_byte2(vs, 0, 400, 0xff, 0x00), 31);
        assert_eq!(rt::bytes::find_byte2(vs, 32, 400, 0x00, 0xff), 32);
        assert_eq!(rt::bytes::find_byte2(vs, 33, 400, 0x22, 0x5c), 303);
        assert_eq!(rt::bytes::find_byte3(vs, 33, 400, 0x22, 0x22, 0x5c), 303);
        assert_eq!(rt::bytes::find_byte3(vs, 33, 400, 0x22, 0x5c, 0x22), 303);
        assert_eq!(rt::bytes::find_byte3(vs, 33, 400, 0x5c, 0x22, 0x22), 303);
        assert_eq!(rt::bytes::find_byte3(vs, 33, 400, 0x22, 0x22, 0x22), 304);
        assert_eq!(rt::bytes::find_byte3(vs, 304, 400, 0x5c, 0x22, 0x22), 304);
        // Deterministic biased PRNG differential check against find_byte_scalar_ref across 0..=1024.
        // Deterministic biased PRNG differential check against find_byte_scalar_ref across 0..=1024.
        let mut rbuf: Vec<u8> = vec![0; 1024];
        let mut reach: Vec<u64> = vec![0; 9];
        let mut rng: u64 = 0x9e3779b97f4a7c15;
        for _t in 0u64..4000 {
            rng = rt::bytes_ops_tests::find_byte_xorshift(rng);
            let n: u64 = rng % 1025;
            rng = rt::bytes_ops_tests::find_byte_xorshift(rng);
            let from: u64 = rng % (n + 1);
            rng = rt::bytes_ops_tests::find_byte_xorshift(rng);
            let to: u64 = from + (rng % (n - from + 1));
            rng = rt::bytes_ops_tests::find_byte_xorshift(rng);
            let a: u8 = (rng & 0xff) as u8;
            let b: u8 = ((rng >> 8u64) & 0xff) as u8;
            let c: u8 = ((rng >> 16u64) & 0xff) as u8;
            let fill: u8 = rt::bytes_ops_tests::find_byte_non_needle(a, b, c);
            for i in 0u64..n {
                rbuf[i as usize] = fill;
            }
            rng = rt::bytes_ops_tests::find_byte_xorshift(rng);
            let count: u64 = rng % 5;
            for _k in 0u64..count {
                if n > 0 {
                    rng = rt::bytes_ops_tests::find_byte_xorshift(rng);
                    let p: u64 = rng % n;
                    let sel: u64 = (rng >> 12u64) % 3;
                    rbuf[p as usize] = if sel == 0 {
                        a
                    } else if sel == 1 {
                        b
                    } else {
                        c
                    };
                }
            }
            let rv = &(&rbuf)[..n as usize];
            let w1: u64 = rt::bytes_ops_tests::find_byte_scalar_ref(rv, from, to, a, a, a);
            let w2: u64 = rt::bytes_ops_tests::find_byte_scalar_ref(rv, from, to, a, b, b);
            let w3: u64 = rt::bytes_ops_tests::find_byte_scalar_ref(rv, from, to, a, b, c);
            assert_eq!(rt::bytes::find_byte(rv, from, to, a), w1);
            assert_eq!(rt::bytes::find_byte2(rv, from, to, a, b), w2);
            assert_eq!(rt::bytes::find_byte3(rv, from, to, a, b, c), w3);
            if w3 == to {
                reach[0] += 1;
            } else {
                let d: u64 = w3 - from;
                if d < 16 {
                    reach[1] += 1;
                } else if d < 32 {
                    reach[2] += 1;
                } else if d < 96 {
                    reach[3] += 1;
                } else if d < 128 {
                    reach[4] += 1;
                } else if d < 272 {
                    reach[5] += 1;
                } else if d < 528 {
                    reach[6] += 1;
                } else if d < 784 {
                    reach[7] += 1;
                } else {
                    reach[8] += 1;
                }
            }
        }
        // Dedicated long-span PRNG trials (n=1024) ensuring multi-block 528..784 and >=784 reachability.
        // Dedicated long-span PRNG trials (n=1024) ensuring multi-block 528..784 and >=784 reachability.
        for _lt in 0u64..500 {
            rng = rt::bytes_ops_tests::find_byte_xorshift(rng);
            let from: u64 = rng % 64;
            rng = rt::bytes_ops_tests::find_byte_xorshift(rng);
            let to: u64 = 960 + (rng % 65);
            rng = rt::bytes_ops_tests::find_byte_xorshift(rng);
            let a: u8 = (rng & 0xff) as u8;
            let b: u8 = ((rng >> 8u64) & 0xff) as u8;
            let c: u8 = ((rng >> 16u64) & 0xff) as u8;
            let fill: u8 = rt::bytes_ops_tests::find_byte_non_needle(a, b, c);
            for i in 0u64..1024 {
                rbuf[i as usize] = fill;
            }
            rng = rt::bytes_ops_tests::find_byte_xorshift(rng);
            let p: u64 = from + 528 + (rng % (to - from - 528));
            let sel: u64 = (rng >> 12u64) % 3;
            rbuf[p as usize] = if sel == 0 {
                a
            } else if sel == 1 {
                b
            } else {
                c
            };
            let rv = &(&rbuf)[..1024];
            let w1: u64 = rt::bytes_ops_tests::find_byte_scalar_ref(rv, from, to, a, a, a);
            let w2: u64 = rt::bytes_ops_tests::find_byte_scalar_ref(rv, from, to, a, b, b);
            assert_eq!(rt::bytes::find_byte(rv, from, to, a), w1);
            assert_eq!(rt::bytes::find_byte2(rv, from, to, a, b), w2);
            assert_eq!(rt::bytes::find_byte3(rv, from, to, a, b, c), p);
            if p - from < 784 {
                reach[7] += 1;
            } else {
                reach[8] += 1;
            }
        }
        for ri in 0u64..9 {
            assert!(reach[ri as usize] > 0);
        }
        Ok(())
    });
}

// std/bytes/ops_tests.blood
#[test]
#[cfg(test)]
fn push_u24_le_and_put_u24_le_round_trip_zero_asymmetric_values_maxima_and_high_byte_truncation() {
    rt::testing::check(|| {
        let values: Vec<u32> = vec![0, 1, 0x0001_0203, 0x0034_5678, 0x0080_0000, 0x00FF_FFFF];
        let mut buf: Bytes = Bytes::with_capacity(3);
        rt::bytes::bytes_::push_u24_le(&mut buf, 0xAB01_0203);
        assert_eq!(buf.len() as u64, 3);
        assert!(rt::bytes::eq(&buf, b"\x03\x02\x01"));
        assert_eq!(rt::bytes::load_u24_le(&buf, 0), 0x0001_0203);
        // Grow past initial capacity and write across aligned and unaligned offsets.
        // Grow past initial capacity and write across aligned and unaligned offsets.
        buf.clear();
        rt::push_byte(&mut buf, 0xAA);
        for i in 0u64..values.len() as u64 {
            rt::bytes::bytes_::push_u24_le(&mut buf, values[i as usize] | 0xDE00_0000);
        }
        rt::push_byte(&mut buf, 0xBB);
        let d = &buf[..];
        assert_eq!(d.len() as u64, 20);
        assert!(d[0] == 0xAA && d[19] == 0xBB);
        for i in 0u64..values.len() as u64 {
            assert_eq!(rt::bytes::load_u24_le(d, 1 + i * 3), values[i as usize]);
        }
        assert!(rt::bytes::eq(&d[7..10], b"\x03\x02\x01"));
        assert!(rt::bytes::eq(&d[10..13], b"\x78\x56\x34"));
        assert!(rt::bytes::eq(&d[13..16], b"\x00\x00\x80"));
        let mut exact: Bytes = Bytes::new();
        rt::bytes::bytes_::push_u24_le(&mut exact, u32::MAX);
        assert!(rt::bytes::eq(&exact, b"\xff\xff\xff"));
        // put_u24_le overwrites only the target three bytes without changing length.
        // put_u24_le overwrites only the target three bytes without changing length.
        let mut dst: Bytes = vec![0; 7];
        dst[0] = 0xAA;
        dst[4] = 0xCC;
        rt::bytes::bytes_::put_u24_le(&mut dst, 1, 0xFF01_0203);
        assert_eq!(dst[4], 0xCC);
        rt::bytes::bytes_::put_u24_le(&mut dst, 4, 0xAB34_5678);
        assert_eq!(dst.len() as u64, 7);
        assert_eq!(dst[0], 0xAA);
        assert!(rt::bytes::eq(&dst[1..4], b"\x03\x02\x01"));
        assert!(rt::bytes::eq(&dst[4..7], b"\x78\x56\x34"));
        rt::bytes::bytes_::put_u24_le(&mut dst, 1, u32::MAX);
        assert_eq!(rt::bytes::load_u24_le(&dst, 1), 0x00FF_FFFF);
        assert!(dst[0] == 0xAA && dst[4] == 0x78);
        rt::bytes::bytes_::put_u24_le(&mut dst, 1, 0xFF00_0000);
        assert_eq!(rt::bytes::load_u24_le(&dst, 1), 0);
        Ok(())
    });
}

// std/bytes/ops_tests.blood
#[test]
#[cfg(test)]
fn put_u24_le_traps_bounds_check_past_len_with_spare_capacity_and_on_overflowing_offsets() {
    rt::testing::check(|| {
        rt::testing::expect_trap_msg("bounds_check", || {
            let mut buf: Bytes = Bytes::new();
            rt::bytes::bytes_::put_u24_le(&mut buf, 0, 1);
        });
        rt::testing::expect_trap_msg("bounds_check", || {
            let mut buf: Bytes = Bytes::with_capacity(8);
            rt::push_bytes(&mut buf, &0u16.to_le_bytes());
            rt::bytes::bytes_::put_u24_le(&mut buf, 0, 1);
        });
        rt::testing::expect_trap_msg("bounds_check", || {
            let mut buf: Bytes = vec![0; 5];
            rt::bytes::bytes_::put_u24_le(&mut buf, 3, 1);
        });
        rt::testing::expect_trap_msg("bounds_check", || {
            let mut buf: Bytes = vec![0; 8];
            rt::bytes::bytes_::put_u24_le(&mut buf, u64::MAX - 2, 1);
        });
        rt::testing::expect_trap_msg("bounds_check", || {
            let mut buf: Bytes = vec![0; 8];
            rt::bytes::bytes_::put_u24_le(&mut buf, u64::MAX, 1);
        });
        Ok(())
    });
}

// std/bytes/ops_tests.blood
#[test]
#[cfg(test)]
fn count_byte_and_rfind_byte_cover_const_eval_simd_tails_u8_wrap_edges_and_borrow_free_swar() {
    rt::testing::check(|| {
        assert!((*rt::bytes_ops_tests::COUNT_AND_RFIND_CONST_OK));
        // Specifically test c followed by c+1 (classic Mycroft borrow-propagation hazard) in 8..15B SWAR.
        // Specifically test c followed by c+1 (classic Mycroft borrow-propagation hazard) in 8..15B SWAR.
        let mut haz: Vec<u8> = vec![0x0b; 20];
        for len in 1u64..20 {
            for i in 0u64..20 {
                haz[i as usize] = 0x0b;
            }
            for p in 0u64..len {
                haz[p as usize] = 0x0a;
                let sl = &(&haz)[..len as usize];
                assert_eq!(rt::bytes::count_byte(sl, 0x0a), 1);
                assert!(rt::bytes::rfind_byte(sl, 0x0a) == Some(p));
                haz[p as usize] = 0x0b;
            }
        }
        let cs: Vec<u8> = vec![0x00, 0x0a, 0x7f, 0x80, 0xff];
        let big: Vec<u8> = vec![0xff; 33000];
        let bs = &big[..];
        let edges: Vec<u64> = vec![
            0, 1, 7, 8, 9, 15, 16, 17, 31, 32, 33, 63, 64, 65, 127, 128, 129, 254, 255, 256, 257,
            319, 320, 321, 510, 511, 512, 513, 575, 576, 577, 1024, 32639, 32640, 32641,
        ];
        for &e in edges.iter() {
            for &off in [0u64, 1u64, 7u64, 15u64, 31u64, 32u64, 63u64].iter() {
                assert_eq!(
                    rt::bytes::count_byte(&bs[off as usize..(off + e) as usize], 0xff),
                    e
                );
                assert_eq!(
                    rt::bytes::count_byte(&bs[off as usize..(off + e) as usize], 0x0a),
                    0
                );
            }
        }
        // Single-match at every offset for len 1..=130 across boundary needle values with sentinels.
        // Single-match at every offset for len 1..=130 across boundary needle values with sentinels.
        let mut buf: Vec<u8> = vec![0; 200];
        for &c in cs.iter() {
            let other: u8 = c ^ 0x5a;
            for i in 0u64..32 {
                buf[i as usize] = c;
            }
            for len in 1u64..131 {
                for i in 32u64..(32 + len) {
                    buf[i as usize] = other;
                }
                for i in (32 + len)..200 {
                    buf[i as usize] = c;
                }
                for p in 0u64..len {
                    buf[(32 + p) as usize] = c;
                    let sl = &(&buf)[32..(32 + len) as usize];
                    assert_eq!(rt::bytes::count_byte(sl, c), 1);
                    assert!(rt::bytes::rfind_byte(sl, c) == Some(p));
                    buf[(32 + p) as usize] = other;
                }
            }
        }
        // 19-digit decimal parse_u64 at exact EOF and followed by non-digit.
        // 19-digit decimal parse_u64 at exact EOF and followed by non-digit.
        let mut at1: u64 = 0;
        let v1: u64 = match rt::bytes::parse_u64(b"9999999999999999999", 10, &mut at1) {
            Ok(v) => v,
            Err(rt::OneOf2::A(Malformed { .. })) => 0,
            Err(rt::OneOf2::B(Overflow {})) => 0,
        };
        assert!(v1 == 9_999_999_999_999_999_999 && at1 == 19);
        let mut at2: u64 = 0;
        let v2: u64 = match rt::bytes::parse_u64(b"9999999999999999999x", 10, &mut at2) {
            Ok(v) => v,
            Err(rt::OneOf2::A(Malformed { .. })) => 0,
            Err(rt::OneOf2::B(Overflow {})) => 0,
        };
        assert!(v2 == 9_999_999_999_999_999_999 && at2 == 19);
        Ok(())
    });
}

// std/bytes/ops_tests.blood
#[test]
#[cfg(test)]
fn find_covers_equal_length_flips_and_short_to_simd_start_boundaries() {
    rt::testing::check(|| {
        assert!((*rt::bytes_ops_tests::FIND_SHORT_EQ_CONST_OK));
        let lens: Vec<u64> = vec![1, 2, 3, 4, 8, 9, 15, 16, 17, 31, 32, 64, 256];
        let starts_list: Vec<u64> = vec![2, 15, 16, 31, 32];
        for &m in lens.iter() {
            let mut ndl: Vec<u8> = vec![0; m as usize];
            for k in 0u64..m {
                ndl[k as usize] = (0x41 + ((k * 7 + 3) % 26)) as u8;
            }
            let pad: u64 = m + 1;
            let mut eqb: Vec<u8> = vec![0x78; (pad + m + pad) as usize];
            for k in 0u64..m {
                eqb[(pad - m + k) as usize] = ndl[k as usize];
                eqb[(pad + k) as usize] = ndl[k as usize];
                eqb[(pad + m + k) as usize] = ndl[k as usize];
            }
            assert_eq!(rt::bytes::find(&eqb, pad, pad + m, &ndl), pad);
            for k in 0u64..m {
                let orig: u8 = eqb[(pad + k) as usize];
                eqb[(pad + k) as usize] = orig ^ 0x01;
                assert_eq!(rt::bytes::find(&eqb, pad, pad + m, &ndl), pad + m);
                eqb[(pad + k) as usize] = orig;
            }
            for &st in starts_list.iter() {
                let n: u64 = m + st - 1;
                let from: u64 = pad;
                let to: u64 = pad + n;
                let mut buf: Vec<u8> = vec![0x78; (pad + n + pad) as usize];
                for k in 0u64..m {
                    buf[(from - m + k) as usize] = ndl[k as usize];
                    buf[(to + k) as usize] = ndl[k as usize];
                }
                assert_eq!(rt::bytes::find(&buf, from, to, &ndl), to);
                for &off in [0u64, st / 2, st - 1].iter() {
                    for k in 0u64..m {
                        buf[(from + off + k) as usize] = ndl[k as usize];
                    }
                    assert_eq!(rt::bytes::find(&buf, from, to, &ndl), from + off);
                    for k in 0u64..m {
                        buf[(from + off + k) as usize] = 0x78;
                    }
                }
            }
            if m >= 3 {
                let mut rep_ndl: Vec<u8> = vec![0x61; m as usize];
                rep_ndl[(m / 2) as usize] = 0x62;
                for &st in [2u64, 31u64, 32u64].iter() {
                    let n: u64 = m + st - 1;
                    let mut hay: Vec<u8> = vec![0x61; (n + 2) as usize];
                    assert_eq!(rt::bytes::find(&hay, 1, 1 + n, &rep_ndl), 1 + n);
                    hay[(1 + (st - 1) + m / 2) as usize] = 0x62;
                    assert_eq!(rt::bytes::find(&hay, 1, 1 + n, &rep_ndl), st);
                }
            }
        }
        assert!("ab\0cd\0ef".contains("ab\0cd\0ef"));
        assert!(!"ab\0cd\0ef".contains("ab\0cd\0eg"));
        let u: Str = Str::lit("a\u{00e9}b\u{20ac}c\u{1f600}d");
        assert!(rt::text::find_sub_in(&u, 2, 5, "b") == Some(3));
        assert!(matches!(rt::text::find_sub_in(&u, 2, 4, "xb"), None));
        Ok(())
    });
}

// std/bytes/ops_tests.blood
#[test]
#[cfg(test)]
fn find_two_way_matches_naive_search_across_periodic_fibonacci_and_random_inputs() {
    rt::testing::check(|| {
        let cases: Vec<(Str, Str)> = vec![
            (Str::new(), Str::new()),
            (Str::lit("a"), Str::new()),
            (Str::new(), Str::lit("a")),
            (Str::lit("a"), Str::lit("a")),
            (Str::lit("a"), Str::lit("b")),
            (Str::lit("aaab"), Str::lit("aab")),
            (Str::lit("bbaa"), Str::lit("baa")),
            (Str::lit("xxcabcab"), Str::lit("abcab")),
            (Str::lit("xbababab"), Str::lit("ababab")),
            (Str::lit("abaababaabaab"), Str::lit("abaabaab")),
            (Str::lit("abaababaabaab"), Str::lit("baabab")),
            (Str::lit("aaaaabaaaa"), Str::lit("aaabaa")),
            (Str::lit("aabaabaab"), Str::lit("aabaab")),
        ];
        for (h, nd) in cases.iter() {
            assert_eq!(
                rt::find_two_way(h.as_bytes(), nd.as_bytes()),
                rt::naive_find_bytes(h.as_bytes(), nd.as_bytes())
            );
        }
        let mut rng: Rng = rt::rand::seeded(0x9e37_79b9_7f4a_7c15);
        for &alpha in [2u64, 3u64].iter() {
            for _ in 0u64..200 {
                let n: u64 = rng.below(48);
                let m: u64 = rng.below(20) + 1;
                let mut h: Vec<u8> = vec![0; n as usize];
                let mut nd: Vec<u8> = vec![0; m as usize];
                for i in 0u64..n {
                    h[i as usize] = (0x61 + rng.below(alpha)) as u8;
                }
                for i in 0u64..m {
                    nd[i as usize] = (0x61 + rng.below(alpha)) as u8;
                }
                let hv = &h[..];
                let nv = &nd[..];
                assert_eq!(rt::find_two_way(hv, nv), rt::naive_find_bytes(hv, nv));
            }
        }
        Ok(())
    });
}

// std/bytes/ops_tests.blood
#[test]
#[cfg(test)]
fn find_falls_back_to_zero_alloc_two_way_on_periodic_needles() {
    rt::testing::check(|| {
        let m: u64 = 4096;
        let n: u64 = 200_000;
        let mut hay: Vec<u8> = rt::make_ab(n);
        let mut nd: Vec<u8> = rt::make_ab(m);
        nd[(m - 9) as usize] = 0x61;
        assert_eq!(rt::budget_find_periodic(&hay, &nd), n);
        for &pos in [0u64, 38u64, 40u64, 100_000u64, n - m].iter() {
            hay[(pos + m - 9) as usize] = 0x61;
            assert_eq!(rt::budget_find_periodic(&hay, &nd), pos);
            hay[(pos + m - 9) as usize] = 0x62;
        }
        // Single-byte periodic needle against ("a"*4095 + "b") blocks, miss then hit at end.
        // Single-byte periodic needle against ("a"*4095 + "b") blocks, miss then hit at end.
        let mut ah: Vec<u8> = vec![0x61; (m * 10) as usize];
        let an: Vec<u8> = vec![0x61; m as usize];
        for k in 0u64..10 {
            ah[(k * m + m - 1) as usize] = 0x62;
        }
        assert_eq!(rt::budget_find_periodic(&ah, &an), m * 10);
        ah[(m * 10 - 1) as usize] = 0x61;
        assert_eq!(rt::budget_find_periodic(&ah, &an), m * 9);
        // 32-byte SIMD tail (match 44, 16th reject at 30) and scalar tail (match 40, 16th at 38).
        // 32-byte SIMD tail (match 44, 16th reject at 30) and scalar tail (match 40, 16th at 38).
        let mut sh: Vec<u8> = rt::make_ab(71);
        let mut snd: Vec<u8> = rt::make_ab(24);
        snd[11] = 0x61;
        sh[55] = 0x61;
        assert_eq!(rt::budget_find_periodic(&sh, &snd), 44);
        sh[55] = 0x62;
        sh[51] = 0x61;
        let hs: Str = rt::bytes_into_str(sh)?;
        let ns: Str = rt::bytes_into_str(snd)?;
        assert_eq!(rt::text::find(&hs, &ns)?, 40);
        assert!(rt::text::contains(&hs, &ns) && rt::text::find_sub_in(&hs, 0, 71, &ns) == Some(40));
        assert!(matches!(rt::text::find_sub_in(&hs, 0, 60, &ns), None));
        // Amortized gate: sparse and back-to-back non-overlapping near-misses stay on SIMD.
        // Amortized gate: sparse and back-to-back non-overlapping near-misses stay on SIMD.
        assert!(!rt::should_use_two_way(15, 4096, 14));
        assert!(!rt::should_use_two_way(16, 35, 15 * 36));
        assert!(!rt::should_use_two_way(100, 35, 100 * 50 * 40));
        assert!(rt::should_use_two_way(16, 17, 30));
        assert!(rt::should_use_two_way(16, 4096, 30));
        let mut log_b: Bytes = Bytes::with_capacity(2000);
        for _ in 0u64..20 {
            rt::push_bytes(
                &mut log_b,
                "GET /api/v1/users/seat HTTP/1.1 200\n".as_bytes(),
            );
        }
        let target: &[u8] = b"GET /api/v1/users/seen HTTP/1.1 200";
        let hit_at: u64 = log_b.len() as u64;
        rt::push_bytes(
            &mut log_b,
            "GET /api/v1/users/seen HTTP/1.1 200\n".as_bytes(),
        );
        let log_v: Vec<u8> = log_b;
        assert_eq!(
            rt::budget_find_periodic(&(&log_v)[..hit_at as usize], target),
            hit_at
        );
        assert_eq!(rt::budget_find_periodic(&log_v, target), hit_at);
        Ok(())
    });
}
