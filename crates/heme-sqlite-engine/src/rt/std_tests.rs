//! Tests of Blood's std (`std/bytes/ops_tests.blood`, `std/bytes_tests.blood`,
//! `std/text/fmt_tests.blood`, `std/text_tests.blood`) for the functions translated in `find.rs`
//! and `decimal.rs`.
use super::bytes::*;
use super::decimal::*;
use super::find::*;
use std::cmp::Ordering;

type Str = String;
type TestResult = Result<(), String>;

fn check(test: impl FnOnce() -> TestResult) {
    test().unwrap();
}

/// `n` equal bytes. Blood's arena keeps them until the test ends.
fn filled(n: u64, byte: u8) -> &'static mut [u8] {
    vec![byte; n as usize].leak()
}

/// Appends a number in decimal, to say what is expected.
fn put(x: &impl ToString, out: &mut Str) {
    out.push_str(&x.to_string());
}

fn bytes_ops_const_edges() -> bool {
    let a: [u8; 132] = [0x80u8; 132];
    let b: [u8; 132] = [0x80u8; 132];
    let mut c: [u8; 132] = [0x80u8; 132];
    c[131] = 0x81u8;
    let mut d: [u8; 132] = [0x80u8; 132];
    d[96] = 0xffu8;
    let a2: [u8; 260] = [0x80u8; 260];
    let b2: [u8; 260] = [0x80u8; 260];
    let mut c2: [u8; 260] = [0x80u8; 260];
    c2[224] = 0x81u8;
    let mut d2: [u8; 260] = [0x80u8; 260];
    d2[259] = 0xffu8;
    common_prefix_len(&a[0..132], &b[0..132]) == 132u64
        && (a[0..132] == b[0..132])
        && common_prefix_len(&a[0..132], &c[0..132]) == 131u64
        && !(a[0..132] == c[0..132])
        && common_prefix_len(&a[0..132], &d[0..132]) == 96u64
        && find(&a[0..132], 0u64, 132u64, &[0x80u8, 0x80u8, 0x80u8, 0x81u8]) == 132u64
        && find(&c[0..132], 0u64, 132u64, &[0x80u8, 0x80u8, 0x80u8, 0x81u8]) == 128u64
        && common_prefix_len(&a2[0..260], &b2[0..260]) == 260u64
        && (a2[0..260] == b2[0..260])
        && common_prefix_len(&a2[0..260], &c2[0..260]) == 224u64
        && !(a2[0..260] == c2[0..260])
        && common_prefix_len(&a2[0..260], &d2[0..260]) == 259u64
}

fn find_byte_scalar_ref(buf: &[u8], from: u64, to: u64, a: u8, b: u8, c: u8) -> u64 {
    let mut i: u64 = from;
    while i < to {
        let ch: u8 = buf[i as usize];
        if ch == a || ch == b || ch == c {
            return i;
        }
        i += 1u64
    }
    to
}

fn find_byte_xorshift(x0: u64) -> u64 {
    let x: u64 = x0 ^ (x0 << 13u64);
    let y: u64 = x ^ (x >> 7u64);
    y ^ (y << 17u64)
}

fn find_byte_non_needle(a: u8, b: u8, c: u8) -> u8 {
    let mut fill: u8 = a ^ 0x55u8;
    while fill == a || fill == b || fill == c {
        fill += 1u8
    }
    fill
}

fn find_byte_const_probe() -> bool {
    let small: [u8; 15] = [1u8, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15];
    let mut big: [u8; 900] = [0x41u8; 900];
    big[29] = 0x22u8;
    big[35] = 0x09u8;
    big[271] = 0x5cu8;
    big[272] = 0x0au8;
    big[310] = 0x11u8;
    big[311] = 0x12u8;
    big[550] = 0xfeu8;
    big[600] = 0xffu8;
    big[800] = 0x00u8;
    big[78] = 0x31u8;
    big[92] = 0x32u8;
    big[93] = 0x33u8;
    big[94] = 0x39u8;
    big[108] = 0x34u8;
    big[109] = 0x35u8;
    big[110] = 0x3au8;
    big[124] = 0x36u8;
    big[125] = 0x37u8;
    big[126] = 0x38u8;
    big[45] = 0x42u8;
    big[49] = 0x43u8;
    big[60] = 0x44u8;
    big[156] = 0x45u8;
    big[157] = 0x46u8;
    big[158] = 0x47u8;
    big[286] = 0x48u8;
    big[287] = 0x49u8;
    big[288] = 0x4au8;
    find_byte(b"", 0u64, 0u64, 0u8) == 0u64
        && find_byte(&small[0..15], 0u64, 15u64, 15u8) == 14u64
        && find_byte2(&small[0..15], 0u64, 15u64, 16u8, 12u8) == 11u64
        && find_byte3(&small[0..15], 0u64, 7u64, 8u8, 9u8, 10u8) == 7u64
        && find_byte2(&big[0..900], 0u64, 303u64, 0x09u8, 0x5cu8) == 35u64
        && find_byte(&big[0..900], 0u64, 303u64, 0x0au8) == 272u64
        && find_byte(&big[0..900], 0u64, 304u64, 0x0au8) == 272u64
        && find_byte(&big[0..900], 0u64, 303u64, 0x11u8) == 303u64
        && find_byte2(&big[0..900], 0u64, 336u64, 0x12u8, 0x11u8) == 310u64
        && find_byte(&big[0..900], 0u64, 336u64, 0xfeu8) == 336u64
        && find_byte2(&big[0..900], 0u64, 337u64, 0x12u8, 0x11u8) == 310u64
        && find_byte(&big[0..900], 0u64, 600u64, 0xfeu8) == 550u64
        && find_byte(&big[0..900], 0u64, 900u64, 0xfeu8) == 550u64
        && find_byte3(&big[0..900], 30u64, 801u64, 0x22u8, 0x00u8, 0x7fu8) == 800u64
        && find_byte3(&big[0..900], 30u64, 800u64, 0x22u8, 0x00u8, 0x7fu8) == 800u64
        && find_byte(&big[0..900], 30u64, 79u64, 0x31u8) == 78u64
        && find_byte(&big[0..900], 30u64, 78u64, 0x31u8) == 78u64
        && find_byte(&big[0..900], 30u64, 79u64, 0x22u8) == 79u64
        && find_byte(&big[0..900], 30u64, 93u64, 0x32u8) == 92u64
        && find_byte(&big[0..900], 30u64, 92u64, 0x32u8) == 92u64
        && find_byte(&big[0..900], 30u64, 94u64, 0x33u8) == 93u64
        && find_byte(&big[0..900], 30u64, 94u64, 0x22u8) == 94u64
        && find_byte(&big[0..900], 30u64, 95u64, 0x39u8) == 94u64
        && find_byte(&big[0..900], 30u64, 109u64, 0x34u8) == 108u64
        && find_byte(&big[0..900], 30u64, 110u64, 0x35u8) == 109u64
        && find_byte(&big[0..900], 30u64, 110u64, 0x22u8) == 110u64
        && find_byte(&big[0..900], 30u64, 111u64, 0x3au8) == 110u64
        && find_byte(&big[0..900], 30u64, 125u64, 0x36u8) == 124u64
        && find_byte(&big[0..900], 30u64, 126u64, 0x37u8) == 125u64
        && find_byte(&big[0..900], 30u64, 126u64, 0x22u8) == 126u64
        && find_byte(&big[0..900], 30u64, 127u64, 0x38u8) == 126u64
        && find_byte(&big[0..900], 30u64, 126u64, 0x38u8) == 126u64
        && find_byte(&big[0..900], 30u64, 127u64, 0x22u8) == 127u64
        && find_byte(&big[0..900], 30u64, 46u64, 0x42u8) == 45u64
        && find_byte(&big[0..900], 30u64, 45u64, 0x42u8) == 45u64
        && find_byte(&big[0..900], 30u64, 46u64, 0x22u8) == 46u64
        && find_byte(&big[0..900], 30u64, 50u64, 0x43u8) == 49u64
        && find_byte(&big[0..900], 30u64, 49u64, 0x43u8) == 49u64
        && find_byte(&big[0..900], 30u64, 50u64, 0x22u8) == 50u64
        && find_byte(&big[0..900], 30u64, 61u64, 0x44u8) == 60u64
        && find_byte(&big[0..900], 30u64, 60u64, 0x44u8) == 60u64
        && find_byte(&big[0..900], 30u64, 61u64, 0x22u8) == 61u64
        && find_byte(&big[0..900], 30u64, 157u64, 0x45u8) == 156u64
        && find_byte(&big[0..900], 30u64, 156u64, 0x45u8) == 156u64
        && find_byte(&big[0..900], 30u64, 157u64, 0x22u8) == 157u64
        && find_byte(&big[0..900], 30u64, 158u64, 0x46u8) == 157u64
        && find_byte(&big[0..900], 30u64, 157u64, 0x46u8) == 157u64
        && find_byte(&big[0..900], 30u64, 158u64, 0x22u8) == 158u64
        && find_byte(&big[0..900], 30u64, 159u64, 0x47u8) == 158u64
        && find_byte(&big[0..900], 30u64, 158u64, 0x47u8) == 158u64
        && find_byte(&big[0..900], 30u64, 159u64, 0x22u8) == 159u64
        && find_byte(&big[0..900], 0u64, 287u64, 0x48u8) == 286u64
        && find_byte(&big[0..900], 0u64, 286u64, 0x48u8) == 286u64
        && find_byte(&big[0..900], 0u64, 288u64, 0x49u8) == 287u64
        && find_byte(&big[0..900], 0u64, 287u64, 0x49u8) == 287u64
        && find_byte(&big[0..900], 0u64, 289u64, 0x4au8) == 288u64
        && find_byte(&big[0..900], 0u64, 288u64, 0x4au8) == 288u64
}

fn check_find_pos(
    buf: &mut Vec<u8>,
    from: u64,
    to: u64,
    slack: u64,
    pos: u64,
    a: u8,
    b: u8,
    c: u8,
) {
    buf[pos as usize] = c;
    let v = &buf[..(to + slack) as usize];
    assert!(find_byte(v, from, to, c) == pos);
    assert!(find_byte2(v, from, to, a, c) == pos);
    assert!(find_byte3(v, from, to, a, b, c) == pos);
    buf[pos as usize] = 0x41u8;
}

#[test]
fn byte_comparison_stops_at_the_first_unequal_unsigned_lane_or_the_shorter_length() {
    check(|| {
        let left = [0x7fu8; 66];
        let mut right = [0x7fu8; 68];
        let a = &left[1..66];
        for i in 0u64..65 {
            let prefix = &right[3..(3 + i) as usize];
            assert_eq!(common_prefix_len(a, prefix), i);
            assert!(matches!(a.cmp(prefix), Ordering::Greater));
            assert!(matches!(prefix.cmp(a), Ordering::Less));
            right[(3 + i) as usize] = 0x80;
            if i + 1 < 65 {
                right[(4 + i) as usize] = 0;
            }
            let b = &right[3..68];
            assert_eq!(common_prefix_len(a, b), i);
            assert!(matches!(cmp_bytes(a, b), Ordering::Less));
            assert!(matches!(b.cmp(a), Ordering::Greater));
            right[(3 + i) as usize] = 0x7f;
            if i + 1 < 65 {
                right[(4 + i) as usize] = 0x7f;
            }
        }
        assert!(matches!(a.cmp(&right[3..68]), Ordering::Equal));
        Ok(())
    });
}

#[test]
fn common_prefix_len_and_eq_cover_0_64_128b_page_boundaries_unaligned_offsets_and_non_ascii() {
    check(|| {
        assert!(bytes_ops_const_edges());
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
                common_prefix_len(&la[3..(3 + n) as usize], &lb[11..(11 + n) as usize]),
                n
            );
            assert!((&la)[3..(3 + n) as usize] == (&lb)[11..(11 + n) as usize]);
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
                        lb[(11 + p) as usize] ^= 0x01;
                        assert_eq!(
                            common_prefix_len(&la[3..(3 + n) as usize], &lb[11..(11 + n) as usize]),
                            p
                        );
                        assert!(!((&la)[3..(3 + n) as usize] == (&lb)[11..(11 + n) as usize]));
                        lb[(11 + p) as usize] = la[(3 + p) as usize];
                    }
                }
            }
        }
        assert!(!(b""[..] == b"\x80"[..]) && common_prefix_len(b"", b"\x80") == 0);
        assert_eq!(common_prefix_len(b"\x80\xff", b"\x80\xff\x00"), 2);
        Ok(())
    });
}

#[test]
fn find_covers_adaptive_pair_swaps_mismatch_in_high_word_0_64b_lengths_offsets_0_33_and_non_ascii()
{
    check(|| {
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
                    assert_eq!(find(&hay, 0, hlen, &ndl), 0);
                    assert_eq!(find(&hay, hlen, hlen, &ndl), hlen);
                } else if m > hlen {
                    assert_eq!(find(&hay, 0, hlen, &ndl), hlen);
                } else {
                    assert_eq!(find(&hay, 0, hlen, &ndl), hlen);
                    let last: u64 = hlen - m;
                    let max_off: u64 = if last < 33 { last } else { 33 };
                    for pos in 0..max_off + 1 {
                        for k in 0..m {
                            hay[(pos + k) as usize] = ndl[k as usize];
                        }
                        assert_eq!(find(&hay, 0, hlen, &ndl), pos);
                        assert_eq!(find(&hay, pos + 1, hlen, &ndl), hlen);
                        for k in 0..m {
                            hay[(pos + k) as usize] = 0x80;
                        }
                    }
                    if last > 33 {
                        for k in 0..m {
                            hay[(last + k) as usize] = ndl[k as usize];
                        }
                        assert_eq!(find(&hay, 0, hlen, &ndl), last);
                    }
                }
            }
        }
        // Adaptive pair swaps for m = 4..=8: mismatch in low word (d0) and high word only (d1),
        // multiple swaps past PAIR_SWAP_MAX, match at cand + 1, and decoy at last valid start (starts - 1).
        let kw: Vec<Str> = vec![
            Str::from("impl"),
            Str::from("trait"),
            Str::from("struct"),
            Str::from("service"),
            Str::from("continue"),
        ];
        for ki in 0..kw.len() as u64 {
            let s = &kw[ki as usize];
            let m: u64 = s.len() as u64;
            let ndl: Vec<u8> = s.as_bytes().to_vec();
            let (k1, k2) = find_pair_offsets(&ndl);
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
            assert_eq!(find(&h_hi, 0, 512, &ndl), 512);
            // True match immediately after swap at cand + 1 = 21 (overlapping decoy at 20).
            for k in 0..m {
                h_hi[(21 + k) as usize] = ndl[k as usize];
            }
            assert_eq!(find(&h_hi, 0, 512, &ndl), 21);
            // Match in the final tail (< 32B) and at page boundary 4096 after repeated pair collisions.
            let mut h_pg: Vec<u8> = vec![0x2e; 4120];
            let mut j: u64 = 0;
            while j + m <= 4090 {
                h_pg[(j + k1) as usize] = ndl[k1 as usize];
                h_pg[(j + k2) as usize] = ndl[k2 as usize];
                j += 16;
            }
            assert_eq!(find(&h_pg, 0, 4120, &ndl), 4120);
            for k in 0..m {
                h_pg[(4096 + k) as usize] = ndl[k as usize];
            }
            assert_eq!(find(&h_pg, 0, 4120, &ndl), 4096);
            // Swap triggered at cand == starts - 1 (exact end of 128B block, cur == starts).
            let sz_end: u64 = 128 + m - 1;
            let mut h_end: Vec<u8> = vec![0x2e; sz_end as usize];
            let last_s: u64 = 127;
            h_end[(last_s + k1) as usize] = ndl[k1 as usize];
            h_end[(last_s + k2) as usize] = ndl[k2 as usize];
            assert_eq!(find(&h_end, 0, sz_end, &ndl), sz_end);
        }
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
        assert_eq!(find(&h_late, 0, 1600, b"impl"), 1300);
        let h_rep: Vec<u8> = vec![0xff; 260];
        let mut hits: u64 = 0;
        let mut cur: u64 = 0;
        while cur + 4 <= h_rep.len() as u64 {
            let p: u64 = find(&h_rep, cur, h_rep.len() as u64, b"\xff\xff\xff\xff");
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
        assert_eq!(find(&h_ee, 0, 2048, b"e   e"), 2048);
        for k in 0u64..5 {
            h_ee[(1800 + k) as usize] = b"e   e"[k as usize];
        }
        assert_eq!(find(&h_ee, 0, 2048, b"e   e"), 1800);
        for k in 0u64..5 {
            h_ee[(60 + k) as usize] = b"e   e"[k as usize];
        }
        assert_eq!(find(&h_ee, 0, 2048, b"e   e"), 60);
        let mut h_e1: Vec<u8> = vec![0x2e; 2048];
        for k in 0u64..5 {
            h_e1[(10 + k) as usize] = b"e   x"[k as usize];
        }
        for k in 0u64..5 {
            h_e1[(40 + k) as usize] = b"x   e"[k as usize];
        }
        assert_eq!(find(&h_e1, 0, 2048, b"e   e"), 2048);
        for k in 0u64..5 {
            h_e1[(1800 + k) as usize] = b"e   e"[k as usize];
        }
        assert_eq!(find(&h_e1, 0, 2048, b"e   e"), 1800);
        for k in 0u64..5 {
            h_e1[(60 + k) as usize] = b"e   e"[k as usize];
        }
        assert_eq!(find(&h_e1, 0, 2048, b"e   e"), 60);
        let mut h_eq: Vec<u8> = vec![0x2e; 256];
        for k in 0u64..4 {
            h_eq[(10 + k) as usize] = b"axxa"[k as usize];
        }
        for k in 0u64..4 {
            h_eq[(30 + k) as usize] = b"aaxa"[k as usize];
        }
        assert_eq!(find(&h_eq, 0, 256, b"aaaa"), 256);
        for k in 0u64..4 {
            h_eq[(200 + k) as usize] = b"aaaa"[k as usize];
        }
        assert_eq!(find(&h_eq, 0, 256, b"aaaa"), 200);
        let mut h_aa: Vec<u8> = vec![0; 1200];
        let mut ai: u64 = 0;
        while ai + 6 <= 1200 {
            for k in 0u64..6 {
                h_aa[(ai + k) as usize] = b"aaabxx"[k as usize];
            }
            ai += 6;
        }
        assert_eq!(find(&h_aa, 0, 1200, b"aaabaa"), 1200);
        for k in 0u64..6 {
            h_aa[(1020 + k) as usize] = b"aaabaa"[k as usize];
        }
        assert_eq!(find(&h_aa, 0, 1200, b"aaabaa"), 1020);
        let mut h_tr: Vec<u8> = vec![0x2e; 1600];
        for k in 0u64..5 {
            h_tr[(10 + k) as usize] = b"xrxix"[k as usize];
        }
        for k in 0u64..5 {
            h_tr[(40 + k) as usize] = b"trxit"[k as usize];
        }
        assert_eq!(find(&h_tr, 0, 1600, b"trait"), 1600);
        for k in 0u64..5 {
            h_tr[(1400 + k) as usize] = b"trait"[k as usize];
        }
        assert_eq!(find(&h_tr, 0, 1600, b"trait"), 1400);
        Ok(())
    });
}

#[test]
fn find_byte_find_byte2_and_find_byte3_match_scalar_reference_across_boundaries_tails_and_272b_handoff()
 {
    check(|| {
        assert!(find_byte_const_probe());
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
            let v = &buf[..(len + 2) as usize];
            assert_eq!(find_byte(v, 0, len, 0x00), len);
            assert_eq!(find_byte2(v, 0, len, 0x00, 0xff), len);
            assert_eq!(find_byte3(v, 0, len, 0x00, 0x80, 0xff), len);
            for off in 0u64..len {
                let h: u8 = if off == 0 {
                    0x00
                } else if off + 1 == len {
                    0xff
                } else {
                    0x80
                };
                buf[off as usize] = h;
                let v1 = &buf[..(len + 2) as usize];
                assert_eq!(find_byte(v1, 0, len, h), off);
                assert_eq!(find_byte2(v1, 0, len, 0x01, h), off);
                assert_eq!(find_byte2(v1, 0, len, h, h), off);
                assert_eq!(find_byte3(v1, 0, len, 0x01, 0x02, h), off);
                if off + 1 < len {
                    buf[(off + 1) as usize] = 0x10;
                    let va = &buf[..(len + 2) as usize];
                    assert_eq!(find_byte2(va, 0, len, 0x10, h), off);
                    buf[(off + 1) as usize] = 0x41;
                }
                if off + 33 < len {
                    buf[(off + 33) as usize] = 0xf0;
                    let v2 = &buf[..(len + 2) as usize];
                    assert_eq!(find_byte2(v2, 0, len, 0xf0, h), off);
                    assert_eq!(find_byte3(v2, 0, len, 0x01, 0xf0, h), off);
                    buf[(off + 33) as usize] = 0x41;
                }
                buf[off as usize] = 0x41;
            }
            len += 1;
        }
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
                let vm = &buf[..(to + 2) as usize];
                assert_eq!(find_byte(vm, from, to, 0x22), to);
                assert_eq!(find_byte2(vm, from, to, 0x22, 0x5c), to);
                assert_eq!(find_byte3(vm, from, to, 0x22, 0x5c, 0x0a), to);
                assert_eq!(find_byte2(vm, from, from, 0x22, 0x5c), from);
                assert_eq!(find_byte2(vm, to, to, 0x22, 0x5c), to);
                if rem == 240 || rem == 303 || rem == 304 || rem == 336 {
                    for pos in from..to {
                        check_find_pos(&mut buf, from, to, 2, pos, 0x22, 0x5c, 0x0a);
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
                            check_find_pos(&mut buf, from, to, 2, from + rel, 0x22, 0x5c, 0x0a);
                        }
                    }
                }
            }
        }
        // Tight slice ends (to == buf.len), inline-ladder cutoffs 49..=98, and odd lengths 33 / 161.
        let tight: Vec<u64> = vec![
            16, 17, 31, 32, 33, 47, 48, 49, 63, 64, 65, 79, 80, 81, 95, 96, 97, 98, 127, 128, 129,
            161, 271, 272, 273, 287, 288, 289, 303, 304, 305, 336, 528, 543, 544, 545,
        ];
        for ti in 0u64..tight.len() as u64 {
            let n: u64 = tight[ti as usize];
            let mut tb: Vec<u8> = vec![0x41; n as usize];
            assert_eq!(find_byte(&tb, 0, n, 0x10), n);
            assert_eq!(find_byte2(&tb, 1, n, 0x10, 0x20), n);
            tb[0] = 0x01;
            tb[(n - 1) as usize] = 0x10;
            assert_eq!(find_byte(&tb, 0, n, 0x01), 0);
            assert_eq!(find_byte(&tb, 1, n, 0x01), n);
            assert_eq!(find_byte(&tb, 0, n, 0x10), n - 1);
            assert_eq!(find_byte(&tb, 1, n, 0x10), n - 1);
            assert_eq!(find_byte2(&tb, 1, n, 0x01, 0x10), n - 1);
        }
        // Simultaneous hits across m0/m1 of find_first32 (31 & 32), m1/m2 of find_far 64B (303 & 304),
        // and all duplicate-needle patterns for find_byte3.
        for i in 0u64..400 {
            buf[i as usize] = 0x41;
        }
        buf[31] = 0x00;
        buf[32] = 0xff;
        buf[303] = 0x5c;
        buf[304] = 0x22;
        let vs = &buf[..400];
        assert_eq!(find_byte2(vs, 0, 400, 0xff, 0x00), 31);
        assert_eq!(find_byte2(vs, 32, 400, 0x00, 0xff), 32);
        assert_eq!(find_byte2(vs, 33, 400, 0x22, 0x5c), 303);
        assert_eq!(find_byte3(vs, 33, 400, 0x22, 0x22, 0x5c), 303);
        assert_eq!(find_byte3(vs, 33, 400, 0x22, 0x5c, 0x22), 303);
        assert_eq!(find_byte3(vs, 33, 400, 0x5c, 0x22, 0x22), 303);
        assert_eq!(find_byte3(vs, 33, 400, 0x22, 0x22, 0x22), 304);
        assert_eq!(find_byte3(vs, 304, 400, 0x5c, 0x22, 0x22), 304);
        // Deterministic biased PRNG differential check against find_byte_scalar_ref across 0..=1024.
        let mut rbuf: Vec<u8> = vec![0; 1024];
        let mut reach: Vec<u64> = vec![0; 9];
        let mut rng: u64 = 0x9e3779b97f4a7c15;
        for _t in 0u64..4000 {
            rng = find_byte_xorshift(rng);
            let n: u64 = rng % 1025;
            rng = find_byte_xorshift(rng);
            let from: u64 = rng % (n + 1);
            rng = find_byte_xorshift(rng);
            let to: u64 = from + (rng % (n - from + 1));
            rng = find_byte_xorshift(rng);
            let a: u8 = (rng & 0xff) as u8;
            let b: u8 = ((rng >> 8u64) & 0xff) as u8;
            let c: u8 = ((rng >> 16u64) & 0xff) as u8;
            let fill: u8 = find_byte_non_needle(a, b, c);
            for i in 0u64..n {
                rbuf[i as usize] = fill;
            }
            rng = find_byte_xorshift(rng);
            let count: u64 = rng % 5;
            for _k in 0u64..count {
                if n > 0 {
                    rng = find_byte_xorshift(rng);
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
            let rv = &rbuf[..n as usize];
            let w1: u64 = find_byte_scalar_ref(rv, from, to, a, a, a);
            let w2: u64 = find_byte_scalar_ref(rv, from, to, a, b, b);
            let w3: u64 = find_byte_scalar_ref(rv, from, to, a, b, c);
            assert_eq!(find_byte(rv, from, to, a), w1);
            assert_eq!(find_byte2(rv, from, to, a, b), w2);
            assert_eq!(find_byte3(rv, from, to, a, b, c), w3);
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
        for _lt in 0u64..500 {
            rng = find_byte_xorshift(rng);
            let from: u64 = rng % 64;
            rng = find_byte_xorshift(rng);
            let to: u64 = 960 + (rng % 65);
            rng = find_byte_xorshift(rng);
            let a: u8 = (rng & 0xff) as u8;
            let b: u8 = ((rng >> 8u64) & 0xff) as u8;
            let c: u8 = ((rng >> 16u64) & 0xff) as u8;
            let fill: u8 = find_byte_non_needle(a, b, c);
            for i in 0u64..1024 {
                rbuf[i as usize] = fill;
            }
            rng = find_byte_xorshift(rng);
            let p: u64 = from + 528 + (rng % (to - from - 528));
            let sel: u64 = (rng >> 12u64) % 3;
            rbuf[p as usize] = if sel == 0 {
                a
            } else if sel == 1 {
                b
            } else {
                c
            };
            let rv = &rbuf[..1024];
            let w1: u64 = find_byte_scalar_ref(rv, from, to, a, a, a);
            let w2: u64 = find_byte_scalar_ref(rv, from, to, a, b, b);
            assert_eq!(find_byte(rv, from, to, a), w1);
            assert_eq!(find_byte2(rv, from, to, a, b), w2);
            assert_eq!(find_byte3(rv, from, to, a, b, c), p);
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

#[test]
fn write_decimal_emits_independent_expected_digits_for_5_16_digits_in_exact_sized_buffers() {
    check(|| {
        let vals: [u64; 12] = [
            12345,
            123456,
            1234567,
            100000000,
            1234567890,
            12345678901,
            123456789012,
            1234567890123,
            12345678901234,
            123456789012345,
            1234567890123456,
            9999999999999999,
        ];
        let wants: [Str; 12] = [
            Str::from("12345"),
            Str::from("123456"),
            Str::from("1234567"),
            Str::from("100000000"),
            Str::from("1234567890"),
            Str::from("12345678901"),
            Str::from("123456789012"),
            Str::from("1234567890123"),
            Str::from("12345678901234"),
            Str::from("123456789012345"),
            Str::from("1234567890123456"),
            Str::from("9999999999999999"),
        ];
        {
            for i in 0..12u64 {
                let x: u64 = vals[i as usize];
                let want = &wants[i as usize];
                let dlen: u64 = decimal_len(x);
                assert_eq!(dlen, want.len() as u64);
                let mut pushed: Str = Str::new();
                put(&x, &mut pushed);
                assert_eq!(&*pushed, want);
                for at in 0u64..3 {
                    let buf = filled(at + dlen, 170);
                    let end: u64 = write_decimal(buf, at, x);
                    assert_eq!(end, at + dlen);
                    for j in 0..at {
                        assert_eq!(buf[j as usize], 170);
                    }
                    for j in 0..dlen {
                        assert_eq!(buf[(at + j) as usize], want.as_bytes()[j as usize]);
                    }
                }
            }
            // Exact-sized 9-byte stack buffer, read back directly as bytes and as a string.
            let mut exact: [u8; 9] = [170, 170, 170, 170, 170, 170, 170, 170, 170];
            assert_eq!(write_decimal(&mut exact, 0, 100000000), 9);
            assert_eq!(exact[0], 49);
            assert_eq!(exact[1], 48);
            assert_eq!(exact[2], 48);
            assert_eq!(exact[3], 48);
            assert_eq!(exact[4], 48);
            assert_eq!(exact[5], 48);
            assert_eq!(exact[6], 48);
            assert_eq!(exact[7], 48);
            assert_eq!(exact[8], 48);
            let s_exact: Str =
                bytes_to_str(&exact[..9]).unwrap_or_else(|_| Str::from("unexpected-non-utf8"));
            assert_eq!(&*s_exact, "100000000");
            assert_eq!(s_exact.len() as u64, 9);
            // Exact-sized 9-byte write at offset 1: leading sentinel stays untouched.
            let tail = filled(10, 170);
            assert_eq!(write_decimal(tail, 1, 100000000), 10);
            assert_eq!(tail[0], 170);
            assert_eq!(tail[1], 49);
            assert_eq!(tail[2], 48);
            assert_eq!(tail[3], 48);
            assert_eq!(tail[4], 48);
            assert_eq!(tail[5], 48);
            assert_eq!(tail[6], 48);
            assert_eq!(tail[7], 48);
            assert_eq!(tail[8], 48);
            assert_eq!(tail[9], 48);
            Ok(())
        }
    });
}

#[test]
fn write_decimal_preserves_non_zero_sentinels_at_rem_19_and_20_across_1_20_digit_values_b1940() {
    check(|| {
        let vals: [u64; 19] = [
            7,
            42,
            123,
            1234,
            12345,
            123456,
            1234567,
            12345678,
            123456789,
            1234567890,
            12345678901,
            123456789012,
            1234567890123,
            12345678901234,
            123456789012345,
            1234567890123456,
            12345678901234567,
            123456789012345678,
            1234567890123456789,
        ];
        let wants: [Str; 19] = [
            Str::from("7"),
            Str::from("42"),
            Str::from("123"),
            Str::from("1234"),
            Str::from("12345"),
            Str::from("123456"),
            Str::from("1234567"),
            Str::from("12345678"),
            Str::from("123456789"),
            Str::from("1234567890"),
            Str::from("12345678901"),
            Str::from("123456789012"),
            Str::from("1234567890123"),
            Str::from("12345678901234"),
            Str::from("123456789012345"),
            Str::from("1234567890123456"),
            Str::from("12345678901234567"),
            Str::from("123456789012345678"),
            Str::from("1234567890123456789"),
        ];
        {
            for rem in 19u64..21 {
                for at in 0u64..3 {
                    for i in 0u64..19 {
                        let want = &wants[i as usize];
                        let dlen: u64 = want.len() as u64;
                        assert_eq!(dlen, i + 1);
                        let buf = filled(at + rem, 0xaa);
                        let end: u64 = write_decimal(buf, at, vals[i as usize]);
                        assert_eq!(end, at + dlen);
                        for j in 0u64..at {
                            assert_eq!(buf[j as usize], 0xaa);
                        }
                        for j in 0u64..dlen {
                            assert_eq!(buf[(at + j) as usize], want.as_bytes()[j as usize]);
                        }
                        for j in (at + dlen)..(at + rem) {
                            assert_eq!(buf[j as usize], 0xaa);
                        }
                    }
                    // 20-digit u64.MAX: exact at rem == 20, truncated at rem == 19 with logical end at + 20.
                    let max_want: Str = Str::from("18446744073709551615");
                    let mbuf = filled(at + rem, 0xaa);
                    let mend: u64 = write_decimal(mbuf, at, u64::MAX);
                    assert_eq!(mend, at + 20);
                    for j in 0u64..at {
                        assert_eq!(mbuf[j as usize], 0xaa);
                    }
                    let fit: u64 = if rem < 20 { rem } else { 20 };
                    for j in 0u64..fit {
                        assert_eq!(mbuf[(at + j) as usize], max_want.as_bytes()[j as usize]);
                    }
                }
            }
            Ok(())
        }
    });
}

#[test]
fn write_decimal_and_write_i64_truncation_keeps_literal_prefixes_and_logical_end() {
    check(|| {
        let at: u64 = 2;
        let wants16: [Str; 9] = [
            Str::new(),
            Str::from("1"),
            Str::from("12"),
            Str::from("123"),
            Str::from("1234"),
            Str::from("12345"),
            Str::from("123456"),
            Str::from("1234567"),
            Str::from("12345678"),
        ];
        for rem in 0u64..9 {
            let buf = filled(at + rem, 170);
            let end: u64 = write_decimal(buf, at, 1234567890123456);
            assert_eq!(end, at + 16);
            assert!(buf[0] == 170 && buf[1] == 170);
            let want = &wants16[rem as usize];
            for j in 0..want.len() as u64 {
                assert_eq!(buf[(at + j) as usize], want.as_bytes()[j as usize]);
            }
        }
        let rems20: [u64; 5] = [1, 3, 5, 7, 8];
        let wants20: [Str; 5] = [
            Str::from("1"),
            Str::from("184"),
            Str::from("18446"),
            Str::from("1844674"),
            Str::from("18446744"),
        ];
        for i in 0..5u64 {
            let buf = filled(at + rems20[i as usize], 170);
            let end: u64 = write_decimal(buf, at, 18446744073709551615);
            assert_eq!(end, at + 20);
            assert!(buf[0] == 170 && buf[1] == 170);
            let want = &wants20[i as usize];
            assert_eq!(want.len() as u64, rems20[i as usize]);
            for j in 0..want.len() as u64 {
                assert_eq!(buf[(at + j) as usize], want.as_bytes()[j as usize]);
            }
        }
        let ibuf = filled(at + 4, 170);
        let iend: u64 = write_i64(ibuf, at, -123456789);
        assert_eq!(iend, at + 10);
        assert!(ibuf[0] == 170 && ibuf[1] == 170);
        assert_eq!(ibuf[at as usize], 45);
        assert_eq!(ibuf[(at + 1) as usize], 49);
        assert_eq!(ibuf[(at + 2) as usize], 50);
        assert_eq!(ibuf[(at + 3) as usize], 51);
        Ok(())
    });
}

#[test]
fn write_decimal_and_write_i64_guard_u64_max_offsets_and_short_measuring_buffers() {
    check(|| {
        let buf = filled(8, 0x5a);
        let umax: u64 = 18446744073709551615;
        assert_eq!(write_decimal(buf, umax, 42), 1);
        assert_eq!(write_decimal(buf, umax, 12345), 4);
        assert_eq!(write_decimal(buf, umax - 1, 999), 1);
        assert_eq!(write_i64(buf, umax, -99), 2);
        assert_eq!(write_i64(buf, umax, -9223372036854775807 - 1), 19);
        for i in 0u64..8 {
            assert_eq!(buf[i as usize], 0x5a);
        }
        let empty = filled(0, 0);
        assert_eq!(write_decimal(empty, 0, 0), 1);
        assert_eq!(write_decimal(empty, 0, umax), 20);
        assert_eq!(write_i64(empty, 0, -9223372036854775807 - 1), 20);
        Ok(())
    });
}

#[test]
fn swar_write_decimal_and_write_i64_match_every_digit_band_preserve_sentinels_and_truncate_cleanly()
{
    check(|| {
        let u_cases: [u64; 22] = [
            0,
            1,
            9,
            10,
            99,
            100,
            999,
            1000,
            9999,
            10000,
            9999999,
            10000000,
            99999999,
            100000000,
            4294967295,
            9999999999999999,
            10000000000000000,
            99999999999999999,
            100000000000000000,
            1000000000000000000,
            10000000000000000000,
            18446744073709551615,
        ];
        let u_want: [Str; 22] = [
            Str::from("0"),
            Str::from("1"),
            Str::from("9"),
            Str::from("10"),
            Str::from("99"),
            Str::from("100"),
            Str::from("999"),
            Str::from("1000"),
            Str::from("9999"),
            Str::from("10000"),
            Str::from("9999999"),
            Str::from("10000000"),
            Str::from("99999999"),
            Str::from("100000000"),
            Str::from("4294967295"),
            Str::from("9999999999999999"),
            Str::from("10000000000000000"),
            Str::from("99999999999999999"),
            Str::from("100000000000000000"),
            Str::from("1000000000000000000"),
            Str::from("10000000000000000000"),
            Str::from("18446744073709551615"),
        ];
        for i in 0u64..22 {
            let v: u64 = u_cases[i as usize];
            let want = &u_want[i as usize];
            let mut buf: [u8; 28] = [0x5a; 28];
            let end: u64 = write_decimal(&mut buf, 3, v);
            assert_eq!(end, 3 + want.len() as u64);
            for pre in 0u64..3 {
                assert_eq!(buf[pre as usize], 0x5a);
            }
            for k in 0u64..want.len() as u64 {
                assert_eq!(buf[(3 + k) as usize], want.as_bytes()[k as usize]);
            }
            for post in end..28 {
                assert_eq!(buf[post as usize], 0x5a);
            }
            // Short buffer truncation preserves exact prefix and returns logical end.
            let cap: u64 = if want.len() > 1 {
                want.len() as u64 - 1
            } else {
                0
            };
            {
                let trunc = filled(cap, 0x5a);
                let tend: u64 = write_decimal(trunc, 0, v);
                assert_eq!(tend, want.len() as u64);
                for k in 0u64..cap {
                    assert_eq!(trunc[k as usize], want.as_bytes()[k as usize]);
                }
            }
        }
        let imin: i64 = 0 - 9223372036854775807 - 1;
        let i_cases: [i64; 10] = [
            imin,
            0 - 10000000000000000,
            0 - 100000000,
            0 - 10000,
            0 - 100,
            0 - 99,
            0 - 1,
            0,
            42,
            9223372036854775807,
        ];
        let i_want: [Str; 10] = [
            Str::from("-9223372036854775808"),
            Str::from("-10000000000000000"),
            Str::from("-100000000"),
            Str::from("-10000"),
            Str::from("-100"),
            Str::from("-99"),
            Str::from("-1"),
            Str::from("0"),
            Str::from("42"),
            Str::from("9223372036854775807"),
        ];
        for i in 0u64..10 {
            let mut buf: [u8; 28] = [0x5a; 28];
            let end: u64 = write_i64(&mut buf, 2, i_cases[i as usize]);
            let want = &i_want[i as usize];
            assert_eq!(end, 2 + want.len() as u64);
            assert!(buf[0] == 0x5a && buf[1] == 0x5a);
            for k in 0u64..want.len() as u64 {
                assert_eq!(buf[(2 + k) as usize], want.as_bytes()[k as usize]);
            }
            for post in end..28 {
                assert_eq!(buf[post as usize], 0x5a);
            }
        }
        Ok(())
    });
}
