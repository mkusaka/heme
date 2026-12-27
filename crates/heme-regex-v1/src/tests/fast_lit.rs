use super::*;
use crate::*;

pub(crate) fn fl_filled(n: usize, b: u8) -> Vec<u8> {
    let mut out = Vec::with_capacity(n);
    out.resize(n, b);
    out
}

pub(crate) fn fl_put(buf: &mut Vec<u8>, at: usize, data: &[u8]) {
    let mut s = &mut buf[..];
    for i in 0..data.len() {
        s[at + i] = data[i];
    }
}

pub(crate) fn fl_oracle_find(src: &[u8], from: usize, starts: usize, needle: &[u8]) -> usize {
    let m = needle.len();
    if from >= starts || m == 0 || starts > src.len() || m - 1 > src.len() - starts {
        return starts;
    }
    for i in from..starts {
        if &src[i..i + m] == needle {
            return i;
        }
    }
    starts
}

#[test]
fn fast_lit_structs_stay_within_64_byte_copy_budget() {
    assert!(std::mem::size_of::<FastLitPair>() <= 64);
    assert!(std::mem::size_of::<FastLitRepl>() <= 64);
    assert!(std::mem::size_of::<FastIcasePair>() <= 64);
}

#[test]
fn fast_lit_find_from_covers_lengths_0_40_starts_caps_and_256b_skip_loop() {
    let needles: [String; 12] = [
        String::new(),
        "q".to_string(),
        "ab".to_string(),
        "zqz".to_string(),
        "abcd".to_string(),
        "abcde".to_string(),
        "abcdefgh".to_string(),
        "123456789".to_string(),
        "0123456789ab".to_string(),
        "0123456789abcdef".to_string(),
        "0123456789abcdefG".to_string(),
        "0123456789abcdefGHIJKLMNOPQRSTUV".to_string(),
    ];
    let lens: [usize; 11] = [0, 1, 3, 32, 33, 128, 129, 256, 300, 420, 640];
    for needle in &needles {
        let lp = fast_lit_pair_new(needle.as_bytes());
        let m = needle.len();
        for n in &lens {
            let empty_hay = fl_filled(*n, b'.');
            let starts: usize = if m > 0 && *n >= m { *n - m + 1 } else { 0 };
            assert_eq!(
                fast_lit_find_from(&empty_hay[..], 0, starts, needle.as_bytes(), lp),
                starts
            );
            if m > 0 && *n >= m {
                // Place hit at start, middle, and exact last start position.
                let positions: [usize; 3] = [0, (*n - m) / 2, *n - m];
                for pos in &positions {
                    let mut hay = fl_filled(*n, b'.');
                    fl_put(&mut hay, *pos, needle.as_bytes());
                    assert_eq!(
                        fast_lit_find_from(&hay[..], 0, starts, needle.as_bytes(), lp),
                        *pos
                    );
                    assert_eq!(
                        fast_lit_find_from(&hay[..], *pos, starts, needle.as_bytes(), lp),
                        *pos
                    );
                    assert_eq!(
                        fast_lit_find_from(&hay[..], *pos + 1, starts, needle.as_bytes(), lp),
                        starts
                    );
                    // Capping starts at pos hides the hit; pos + 1 reveals it.
                    assert_eq!(
                        fast_lit_find_from(&hay[..], 0, *pos, needle.as_bytes(), lp),
                        *pos
                    );
                    assert_eq!(
                        fast_lit_find_from(&hay[..], 0, *pos + 1, needle.as_bytes(), lp),
                        *pos
                    );
                }
            }
        }
    }
    // Exercise 256B skip loop: hit in lo128, hit in hi128, hit after two 256B skips, and false c1/c2/c3.
    let n3 = "zqz".to_string();
    let lp3 = fast_lit_pair_new(n3.as_bytes());
    let hit_offsets: [usize; 7] = [140, 260, 300, 383, 384, 520, 637];
    for ho in &hit_offsets {
        let mut hay = fl_filled(640, b'.');
        if *ho > 50 {
            fl_put(&mut hay, 10, "z.z".as_bytes());
            fl_put(&mut hay, 20, ".qz".as_bytes());
            fl_put(&mut hay, 30, "z..".as_bytes());
        }
        fl_put(&mut hay, *ho, n3.as_bytes());
        let starts = 640 - 3 + 1;
        assert_eq!(
            fast_lit_find_from(&hay[..], 0, starts, n3.as_bytes(), lp3),
            fl_oracle_find(&hay[..], 0, starts, n3.as_bytes())
        );
    }
    // Invalid bounds and duplicate filter offsets return starts without trapping.
    let mut hay = fl_filled(16, b'a');
    let bad_lp = fast_lit_pair_from("aa".as_bytes(), 0, 0, b'a', b'a');
    assert_eq!(
        fast_lit_find_from(&hay[..], 0, 15, "aa".as_bytes(), bad_lp),
        15
    );
    let good_lp = fast_lit_pair_new("aa".as_bytes());
    assert_eq!(
        fast_lit_find_from(&hay[..], 0, usize::MAX, "aa".as_bytes(), good_lp),
        usize::MAX
    );
    assert_eq!(
        fast_lit_find_from(&hay[..], 0, 16, "aa".as_bytes(), good_lp),
        16
    );
}

#[test]
fn fast_lit_replace_inplace_covers_u16_u32_u64_8b_slow_stores_overlaps_and_guards() {
    let pairs: [(String, String); 8] = [
        ("ab".to_string(), "XY".to_string()),
        ("aba".to_string(), "aab".to_string()),
        ("ABCD".to_string(), "1234".to_string()),
        ("abcdefgh".to_string(), "87654321".to_string()),
        ("123456789".to_string(), "abcdefghi".to_string()),
        (
            "0123456789abcdef".to_string(),
            "FEDCBA9876543210".to_string(),
        ),
        (
            "0123456789abcdefG".to_string(),
            "FEDCBA9876543210x".to_string(),
        ),
        (
            "0123456789abcdef0123456789abcde".to_string(),
            "zyxwvutsrqponmlkzyxwvutsrqponml".to_string(),
        ),
    ];
    for (needle, repl) in &pairs {
        let m = needle.len();
        let lp = fast_lit_pair_new(needle.as_bytes());
        let n: usize = 360;
        let mut hay = fl_filled(n, b'.');
        fl_put(&mut hay, 0, needle.as_bytes());
        fl_put(&mut hay, 63, needle.as_bytes());
        fl_put(&mut hay, 128, needle.as_bytes());
        fl_put(&mut hay, 200, needle.as_bytes());
        let tail_pos = n - m;
        fl_put(&mut hay, tail_pos, needle.as_bytes());
        // Stop before tail_pos so the final occurrence remains untouched.
        let starts = tail_pos;
        let mut dst = &mut hay[..n];
        let (cnt, last_end) =
            fast_lit_replace_inplace(&mut dst, starts, 0, needle.as_bytes(), repl.as_bytes(), lp);
        assert_eq!(cnt, 4);
        assert_eq!(last_end, 200 + m);
        assert!(&hay[0..m] == repl.as_bytes());
        assert!(&hay[63..63 + m] == repl.as_bytes());
        assert!(&hay[128..128 + m] == repl.as_bytes());
        assert!(&hay[200..200 + m] == repl.as_bytes());
        assert!(&hay[tail_pos..tail_pos + m] == needle.as_bytes());
    }
    // Overlapping all-same needle stays leftmost-first non-overlapping.
    let mut aaa = fl_filled(7, b'a');
    let lp_a = fast_lit_pair_new("aaa".as_bytes());
    let mut dst_a = &mut aaa[..7];
    let (cnt_a, end_a) =
        fast_lit_replace_inplace(&mut dst_a, 5, 0, "aaa".as_bytes(), "aba".as_bytes(), lp_a);
    assert!(cnt_a == 2 && end_a == 6);
    assert!(&aaa[..] == b"abaabaa");
    // Precondition failures return (0, 0) without mutating dst.
    let mut guard_buf = fl_filled(8, b'x');
    let bad3 = fast_lit_pair_from("xxx".as_bytes(), 1, 1, b'x', b'x');
    let lp_x = fast_lit_pair_new("xxx".as_bytes());
    let mut gdst = &mut guard_buf[..8];
    assert_eq!(
        fast_lit_replace_inplace(&mut gdst, 6, 0, "xxx".as_bytes(), "yyy".as_bytes(), bad3),
        (0, 0)
    );
    assert_eq!(
        fast_lit_replace_inplace(&mut gdst, 6, 0, "xxx".as_bytes(), "yy".as_bytes(), lp_x),
        (0, 0)
    );
    assert_eq!(
        fast_lit_replace_inplace(&mut gdst, 6, 6, "xxx".as_bytes(), "yyy".as_bytes(), lp_x),
        (0, 0)
    );
    assert!(&guard_buf[..] == b"xxxxxxxx");
}

#[test]
fn fast_pair_mask128_m_reports_exact_and_masked_128_byte_hits() {
    let mut a = fl_filled(128, b'.');
    let mut b = fl_filled(128, b'.');
    let v1 = U8x32::splat(b'a');
    let v2 = U8x32::splat(b'!');
    let vm1 = U8x32::splat(32);
    let z = U8x32::splat(0);
    assert_eq!(fast_pair_mask128(&a[..], &b[..], 0, v1, v2), (false, 0, 0));
    fl_put(&mut a, 5, b"A");
    assert_eq!(
        fast_pair_mask128_m(&a[..], &b[..], 0, v1, vm1, v2, z),
        (false, 0, 0)
    );
    fl_put(&mut b, 5, b"!");
    fl_put(&mut a, 127, b"a");
    fl_put(&mut b, 127, b"!");
    let (ok, lo, hi) = fast_pair_mask128_m(&a[..], &b[..], 0, v1, vm1, v2, z);
    assert!(ok && lo == (1 << 5) && hi == (1 << 63));
    let (ok_ex, lo_ex, hi_ex) = fast_pair_mask128(&a[..], &b[..], 0, v1, v2);
    assert!(ok_ex && lo_ex == 0 && hi_ex == (1 << 63));
}

#[test]
fn fast_lit_repl_from_accepts_exact_and_longer_repl_across_all_store_widths() {
    // pkg/regex declares caps: [] (no .Ffi), so std.test.TrapChild cannot fork here;
    // short slices (`repl.len < m`) are rejected by `requires repl.len >= m` on `fast_lit_repl_from`.
    let z0 = fast_lit_repl_from(b"", 0);
    assert!(z0.rq0 == 0 && z0.rq1 == 0 && z0.tail == 0 && z0.r01 == 0 && z0.r2 == 0);
    let z1 = fast_lit_repl_from(b"X", 1);
    assert!(z1.rq0 == 0 && z1.rq1 == 0 && z1.tail == 0 && z1.r01 == 0 && z1.r2 == 0);
    let full = b"ABCDEFGHIJKLMNOPQRSTUVWXYZ012345";
    let widths: [usize; 8] = [2, 3, 4, 8, 9, 16, 17, 25];
    for m in &widths {
        let exact = &full[..*m];
        let mut buf = fl_filled(*m + 2, b'.');
        let mut dst = &mut buf[..*m + 2];
        let lr = fast_lit_repl_from(exact, *m);
        fast_lit_store_repl(&mut dst, 1, exact, *m, lr);
        assert_eq!((&buf[..])[0], b'.');
        assert!(&buf[1..1 + *m] == exact);
        assert_eq!((&buf[..])[1 + *m], b'.');
        let mut buf2 = fl_filled(*m + 2, b'#');
        let mut dst2 = &mut buf2[..*m + 2];
        let lr2 = fast_lit_repl_from(full, *m);
        fast_lit_store_repl(&mut dst2, 1, full, *m, lr2);
        assert_eq!((&buf2[..])[0], b'#');
        assert!(&buf2[1..1 + *m] == exact);
        assert_eq!((&buf2[..])[1 + *m], b'#');
    }
}

#[test]
fn fast_lit_spare_cap_lim_scales_8x_64_kib_and_clamps_at_fast_spare_limit() {
    let knee = (FAST_SPARE_LIMIT - 65_536) / 8;
    assert_eq!(knee, 516_096);
    assert_eq!(fast_lit_spare_cap_lim(0), 65_536);
    assert_eq!(fast_lit_spare_cap_lim(1), 65_544);
    assert_eq!(fast_lit_spare_cap_lim(knee - 1), FAST_SPARE_LIMIT - 8);
    assert_eq!(fast_lit_spare_cap_lim(knee), FAST_SPARE_LIMIT);
    assert_eq!(fast_lit_spare_cap_lim(knee + 1), FAST_SPARE_LIMIT);
    assert_eq!(
        fast_lit_spare_cap_lim(FAST_SPARE_LIMIT / 8 - 1),
        FAST_SPARE_LIMIT
    );
    assert_eq!(
        fast_lit_spare_cap_lim(FAST_SPARE_LIMIT / 8),
        FAST_SPARE_LIMIT
    );
    assert_eq!(fast_lit_spare_cap_lim(FAST_SPARE_LIMIT), FAST_SPARE_LIMIT);
    assert_eq!(
        fast_lit_spare_cap_lim(FAST_SPARE_LIMIT + 1),
        FAST_SPARE_LIMIT
    );
    assert_eq!(fast_lit_spare_cap_lim(usize::MAX), FAST_SPARE_LIMIT);
}

#[test]
fn fast_lit_spare_max_bounds_expansion_and_never_overflows() {
    assert_eq!(fast_lit_spare_max(0, 0, 0, 3, 10), Some(0));
    assert_eq!(fast_lit_spare_max(100, 98, 0, 3, 2), Some(100));
    assert_eq!(
        fast_lit_spare_max(FAST_SPARE_LIMIT, 1, 0, 1, 1),
        Some(FAST_SPARE_LIMIT)
    );
    assert!(fast_lit_spare_max(FAST_SPARE_LIMIT + 1, 1, 0, 1, 1).is_none());
    assert_eq!(fast_lit_spare_max(10, 9, 0, 2, 4), Some(20));
    assert!(fast_lit_spare_max(10, 9, 9, 2, 4).is_none());
    assert!(fast_lit_spare_max(10, 11, 0, 2, 4).is_none());
    assert!(fast_lit_spare_max(10, 9, 0, 0, 4).is_none());
    assert!(fast_lit_spare_max(usize::MAX, usize::MAX, 0, 1, 2).is_none());
    assert!(fast_lit_spare_max(16, 16, 0, 1, usize::MAX).is_none());
    assert_eq!(fast_lit_spare_max(10, 10, 0, 1, 6_561), Some(65_610));
    assert!(fast_lit_spare_max(10, 10, 0, 1, 6_562).is_none());
    assert_eq!(
        fast_lit_spare_max(516_095, 1, 0, 1, 3_678_202),
        Some(FAST_SPARE_LIMIT - 8)
    );
    assert!(fast_lit_spare_max(516_095, 1, 0, 1, 3_678_203).is_none());
    assert_eq!(
        fast_lit_spare_max(FAST_SPARE_LIMIT - 1, 1, 0, 1, 2),
        Some(FAST_SPARE_LIMIT)
    );
    assert!(fast_lit_spare_max(FAST_SPARE_LIMIT - 1, 1, 0, 1, 3).is_none());
    assert!(fast_lit_spare_max(FAST_SPARE_LIMIT, 1, 0, 1, 2).is_none());
}

#[test]
fn fast_icase_handles_lengths_1_70_mixed_case_and_never_folds_non_letters() {
    let needle_long =
        "AbCdEfGhIjKlMnOpQrStUvWxYz0123456789_AbCdEfGhIjKlMnOpQrStUvWxYz012345".to_string();
    let cases: [String; 8] = [
        "a".to_string(),
        "Ab".to_string(),
        "FoO".to_string(),
        "AbCd".to_string(),
        "AbCdEfGh".to_string(),
        "AbCdEfGhI".to_string(),
        "AbCdEfGhIjKlMnOp".to_string(),
        needle_long,
    ];
    for needle in &cases {
        let m = needle.len();
        let ip = fast_icase_pair_new(needle.as_bytes());
        let mut hay = fl_filled(240, b'.');
        let mut toggled = fl_filled(m, b'.');
        let mut ts = &mut toggled[..m];
        let nb = needle.as_bytes();
        for i in 0..m {
            let b = nb[i];
            ts[i] = if b >= b'A' && b <= b'Z' {
                b + 32
            } else if b >= b'a' && b <= b'z' {
                b - 32
            } else {
                b
            };
        }
        fl_put(&mut hay, 135, &toggled[..]);
        let starts = 240 - m + 1;
        assert_eq!(
            fast_icase_find_from(&hay[..], 0, starts, needle.as_bytes(), ip),
            135
        );
        assert_eq!(
            fast_icase_find_from(&hay[..], 136, starts, needle.as_bytes(), ip),
            starts
        );
        assert_eq!(
            fast_icase_find_from(&hay[..], 0, 135, needle.as_bytes(), ip),
            135
        );
    }
    // Non-ASCII and ASCII non-letter bytes separated by 0x20 must never fold.
    let ip_sym = fast_icase_pair_new("_[A@".as_bytes());
    assert_eq!(
        fast_icase_find_from(
            b"_{A@ _{a@ \x7f[A@ _[a` _[a@",
            0,
            21,
            "_[A@".as_bytes(),
            ip_sym
        ),
        20
    );
    let ip_hi = fast_icase_pair_new(b"a\xe0z");
    assert_eq!(
        fast_icase_find_from(b"A\xc0Z a\xe0Z", 0, 5, b"a\xe0z", ip_hi),
        4
    );
    let ip_hi20 = fast_icase_pair_new(b"0123456789abcdef\xe0xyz");
    assert_eq!(
        fast_icase_find_from(
            b"0123456789ABCDEF\xc0XYZ",
            0,
            1,
            b"0123456789abcdef\xe0xyz",
            ip_hi20
        ),
        1
    );
    assert_eq!(
        fast_icase_find_from(
            b"0123456789ABCDEF\xe0XYZ",
            0,
            1,
            b"0123456789abcdef\xe0xyz",
            ip_hi20
        ),
        0
    );
    let ip_hi1 = fast_icase_pair_new(b"\xe0");
    assert_eq!(fast_icase_find_from(b"\xc0\xe0", 0, 2, b"\xe0", ip_hi1), 1);
    // Precomputed fast_icase_pair_from matches mixed-case haystacks via fast_icase_verify.
    let (k1, k2) = find_pair_offsets("abcdefghij".as_bytes());
    let cp = fast_icase_pair_from(
        "abcdefghij".as_bytes(),
        k1,
        k2,
        "abcdefghij".as_bytes()[k1],
        32,
        "abcdefghij".as_bytes()[k2],
        32,
    );
    assert_eq!(
        fast_icase_find_from(b"...AbCdEfGhIj...", 0, 7, "abcdefghij".as_bytes(), cp),
        3
    );
}
