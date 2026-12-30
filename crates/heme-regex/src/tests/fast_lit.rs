//! `pkg/regex/fast_lit_tests.blood`.
use crate::*;
#[allow(unused_imports)]
use crate::tests_aho::*;
#[allow(unused_imports)]
use crate::tests_aho_word_list::*;
#[allow(unused_imports)]
use crate::tests_bitstate::*;
#[allow(unused_imports)]
use crate::tests_compile_options::*;
#[allow(unused_imports)]
use crate::tests_l2_regex_fast::*;
#[allow(unused_imports)]
use crate::tests_parse_bounds::*;
#[allow(unused_imports)]
use crate::tests_pcre_parse::*;
#[allow(unused_imports)]
use crate::tests_pcre_prefilter::*;
#[allow(unused_imports)]
use crate::tests_pike_perf::*;
#[allow(unused_imports)]
use crate::tests_posix_dialect::*;
#[allow(unused_imports)]
use crate::tests_re2_vectors::*;
#[allow(unused_imports)]
use crate::tests_regex_literal::*;
#[allow(unused_imports)]
use crate::tests_regex_offset_sink::*;
#[allow(unused_imports)]
use crate::tests_regex_pcre::*;
#[allow(unused_imports)]
use crate::tests_regex_pike::*;
#[allow(unused_imports)]
use crate::tests_regex_prefilter::*;
#[allow(unused_imports)]
use crate::tests_regex_run::*;
#[allow(unused_imports)]
use crate::tests_regex_teddy::*;
#[allow(unused_imports)]
use crate::tests_regex::*;
#[allow(unused_imports)]
use crate::tests_ucd_scripts::*;
#[allow(unused_imports)]
use crate::tests_unicode16_props::*;
#[allow(unused_imports)]
use crate::tests_v014_parity::*;
#[allow(unused_imports)]
use crate::tests_v015_regex_parity::*;
#[allow(unused_imports)]
use crate::tests_v016_bytes::*;
#[allow(unused_imports)]
use crate::tests_v016_pcre_regex::*;
#[allow(unused_imports)]
use crate::tests_v017_issue250::*;
#[allow(unused_imports)]
use crate::tests_v018_regex_fix::*;
#[allow(unused_imports)]
use crate::tests_word_boundary::*;

pub(crate) fn fl_filled(n: u64, b: u8) -> Vec<u8> {
let mut out: Vec<u8> = Vec::with_capacity(n as usize);
rt::vec_::resize_u8(&mut out, n, b);
out
}

pub(crate) fn fl_put(buf: &mut Vec<u8>, at: u64, data: &[u8]) {
let s = &mut buf[..];
for i in 0..data.len() as u64 {
s[(at + i) as usize] = data[i as usize];
}
}

pub(crate) fn fl_oracle_find(src: &[u8], from: u64, starts: u64, needle: &[u8]) -> u64 {
let m: u64 = needle.len() as u64;
if from >= starts || m == 0 || starts > src.len() as u64 || m - 1 > src.len() as u64 - starts {
return starts;
}
for i in from..starts {
if &src[i as usize..(i + m) as usize] == needle {
return i;
}
}
starts
}

#[test]
fn fast_lit_structs_stay_within_64_byte_copy_budget() {
rt::testing::check(|| {
assert!((std::mem::size_of::<FastLitPair>() as u64) <= 64);
assert!((std::mem::size_of::<FastLitRepl>() as u64) <= 64);
assert!((std::mem::size_of::<FastIcasePair>() as u64) <= 64);
Ok(())
});
}

#[test]
fn fast_lit_find_from_covers_lengths_0_40_starts_caps_and_256b_skip_loop() {
rt::testing::check(|| {
let needles: [Str; 12] = [Str::new(), Str::lit("q"), Str::lit("ab"), Str::lit("zqz"), Str::lit("abcd"), Str::lit("abcde"), Str::lit("abcdefgh"), Str::lit("123456789"), Str::lit("0123456789ab"), Str::lit("0123456789abcdef"), Str::lit("0123456789abcdefG"), Str::lit("0123456789abcdefGHIJKLMNOPQRSTUV")];
let lens: [u64; 11] = [0, 1, 3, 32, 33, 128, 129, 256, 300, 420, 640];
for needle in needles.iter() {
let lp: FastLitPair = fast_lit_pair_new(needle.as_bytes());
let m: u64 = needle.len() as u64;
for &n in lens.iter() {
let empty_hay: Vec<u8> = fl_filled(n, b'.');
let starts: u64 = if m > 0 && n >= m {
n - m + 1
} else {
0
};
assert_eq!(fast_lit_find_from(&empty_hay, 0, starts, needle.as_bytes(), lp), starts);
if m > 0 && n >= m {
// Place hit at start, middle, and exact last start position.
let positions: [u64; 3] = [0, (n - m) / 2, n - m];
for &pos in positions.iter() {
let mut hay: Vec<u8> = fl_filled(n, b'.');
fl_put(&mut hay, pos, needle.as_bytes());
assert_eq!(fast_lit_find_from(&hay, 0, starts, needle.as_bytes(), lp), pos);
assert_eq!(fast_lit_find_from(&hay, pos, starts, needle.as_bytes(), lp), pos);
assert_eq!(fast_lit_find_from(&hay, pos + 1, starts, needle.as_bytes(), lp), starts);
// Capping starts at pos hides the hit; pos + 1 reveals it.
assert_eq!(fast_lit_find_from(&hay, 0, pos, needle.as_bytes(), lp), pos);
assert_eq!(fast_lit_find_from(&hay, 0, pos + 1, needle.as_bytes(), lp), pos);
}
}
}
}
// Exercise 256B skip loop: hit in lo128, hit in hi128, hit after two 256B skips, and false c1/c2/c3.
let n3: Str = Str::lit("zqz");
let lp3: FastLitPair = fast_lit_pair_new(n3.as_bytes());
let hit_offsets: [u64; 7] = [140, 260, 300, 383, 384, 520, 637];
for &ho in hit_offsets.iter() {
let mut hay: Vec<u8> = fl_filled(640, b'.');
if ho > 50 {
fl_put(&mut hay, 10, b"z.z");
fl_put(&mut hay, 20, b".qz");
fl_put(&mut hay, 30, b"z..");
}
fl_put(&mut hay, ho, n3.as_bytes());
let starts: u64 = 640 - 3 + 1;
assert_eq!(fast_lit_find_from(&hay, 0, starts, n3.as_bytes(), lp3), fl_oracle_find(&hay, 0, starts, n3.as_bytes()));
}
// Invalid bounds and duplicate filter offsets return starts without trapping.
let hay: Vec<u8> = fl_filled(16, b'a');
let bad_lp: FastLitPair = fast_lit_pair_from(b"aa", 0, 0, b'a', b'a');
assert_eq!(fast_lit_find_from(&hay, 0, 15, b"aa", bad_lp), 15);
let good_lp: FastLitPair = fast_lit_pair_new(b"aa");
assert_eq!(fast_lit_find_from(&hay, 0, u64::MAX, b"aa", good_lp), u64::MAX);
assert_eq!(fast_lit_find_from(&hay, 0, 16, b"aa", good_lp), 16);
Ok(())
});
}

#[test]
fn fast_lit_replace_inplace_covers_u16_u32_u64_8b_slow_stores_overlaps_and_guards() {
rt::testing::check(|| {
let pairs: [(Str, Str); 8] = [(Str::lit("ab"), Str::lit("XY")), (Str::lit("aba"), Str::lit("aab")), (Str::lit("ABCD"), Str::lit("1234")), (Str::lit("abcdefgh"), Str::lit("87654321")), (Str::lit("123456789"), Str::lit("abcdefghi")), (Str::lit("0123456789abcdef"), Str::lit("FEDCBA9876543210")), (Str::lit("0123456789abcdefG"), Str::lit("FEDCBA9876543210x")), (Str::lit("0123456789abcdef0123456789abcde"), Str::lit("zyxwvutsrqponmlkzyxwvutsrqponml"))];
for (needle, repl) in pairs.iter() {
let m: u64 = needle.len() as u64;
let lp: FastLitPair = fast_lit_pair_new(needle.as_bytes());
let n: u64 = 360;
let mut hay: Vec<u8> = fl_filled(n, b'.');
fl_put(&mut hay, 0, needle.as_bytes());
fl_put(&mut hay, 63, needle.as_bytes());
fl_put(&mut hay, 128, needle.as_bytes());
fl_put(&mut hay, 200, needle.as_bytes());
let tail_pos: u64 = n - m;
fl_put(&mut hay, tail_pos, needle.as_bytes());
// Stop before tail_pos so the final occurrence remains untouched.
let starts: u64 = tail_pos;
let dst = &mut hay[..n as usize];
let (cnt, last_end) = fast_lit_replace_inplace(dst, starts, 0, needle.as_bytes(), repl.as_bytes(), lp);
assert_eq!(cnt, 4);
assert_eq!(last_end, 200 + m);
assert!(&hay[..m as usize] == repl.as_bytes());
assert!(&hay[63..(63 + m) as usize] == repl.as_bytes());
assert!(&hay[128..(128 + m) as usize] == repl.as_bytes());
assert!(&hay[200..(200 + m) as usize] == repl.as_bytes());
assert!(&hay[tail_pos as usize..(tail_pos + m) as usize] == needle.as_bytes());
}
// Overlapping all-same needle stays leftmost-first non-overlapping.
let mut aaa: Vec<u8> = fl_filled(7, b'a');
let lp_a: FastLitPair = fast_lit_pair_new(b"aaa");
let dst_a = &mut aaa[..7];
let (cnt_a, end_a) = fast_lit_replace_inplace(dst_a, 5, 0, b"aaa", b"aba", lp_a);
assert!(cnt_a == 2 && end_a == 6);
assert!(&aaa == b"abaabaa");
// Precondition failures return (0, 0) without mutating dst.
let mut guard_buf: Vec<u8> = fl_filled(8, b'x');
let bad3: FastLitPair = fast_lit_pair_from(b"xxx", 1, 1, b'x', b'x');
let lp_x: FastLitPair = fast_lit_pair_new(b"xxx");
let gdst = &mut guard_buf[..8];
assert!(fast_lit_replace_inplace(gdst, 6, 0, b"xxx", b"yyy", bad3) == (0, 0));
assert!(fast_lit_replace_inplace(gdst, 6, 0, b"xxx", b"yy", lp_x) == (0, 0));
assert!(fast_lit_replace_inplace(gdst, 6, 6, b"xxx", b"yyy", lp_x) == (0, 0));
assert!(&guard_buf == b"xxxxxxxx");
Ok(())
});
}

#[test]
fn fast_pair_mask128_m_reports_exact_and_masked_128_byte_hits() {
rt::testing::check(|| {
let mut a: Vec<u8> = fl_filled(128, b'.');
let mut b: Vec<u8> = fl_filled(128, b'.');
let v1: U8x32 = U8x32::splat(b'a');
let v2: U8x32 = U8x32::splat(b'!');
let vm1: U8x32 = U8x32::splat(32);
let z: U8x32 = U8x32::splat(0);
assert!(fast_pair_mask128(&a, &b, 0, v1, v2) == (false, 0, 0));
fl_put(&mut a, 5, b"A");
assert!(fast_pair_mask128_m(&a, &b, 0, v1, vm1, v2, z) == (false, 0, 0));
fl_put(&mut b, 5, b"!");
fl_put(&mut a, 127, b"a");
fl_put(&mut b, 127, b"!");
let (ok, lo, hi) = fast_pair_mask128_m(&a, &b, 0, v1, vm1, v2, z);
assert!(ok && lo == (1u64 << 5u64) && hi == (1u64 << 63u64));
let (ok_ex, lo_ex, hi_ex) = fast_pair_mask128(&a, &b, 0, v1, v2);
assert!(ok_ex && lo_ex == 0 && hi_ex == (1u64 << 63u64));
Ok(())
});
}

#[test]
fn fast_lit_repl_from_accepts_exact_and_longer_repl_across_all_store_widths() {
rt::testing::check(|| {
// pkg/regex declares caps: [] (no .Ffi), so std.test.TrapChild cannot fork here;
// short slices (`repl.len < m`) are rejected by `requires repl.len >= m` on `fast_lit_repl_from`.
let z0: FastLitRepl = fast_lit_repl_from(b"", 0);
assert!(z0.rq0 == 0 && z0.rq1 == 0 && z0.tail == 0 && z0.r01 == 0 && z0.r2 == 0);
let z1: FastLitRepl = fast_lit_repl_from(b"X", 1);
assert!(z1.rq0 == 0 && z1.rq1 == 0 && z1.tail == 0 && z1.r01 == 0 && z1.r2 == 0);
let full: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZ012345";
let widths: [u64; 8] = [2, 3, 4, 8, 9, 16, 17, 25];
for &m in widths.iter() {
let exact = &full[..m as usize];
let mut buf: Vec<u8> = fl_filled(m + 2, b'.');
let dst = &mut buf[..(m + 2) as usize];
let lr: FastLitRepl = fast_lit_repl_from(exact, m);
fast_lit_store_repl(dst, 1, exact, m, lr);
assert_eq!((&buf)[0], b'.');
assert!(&buf[1..(1 + m) as usize] == exact);
assert_eq!((&buf)[(1 + m) as usize], b'.');
let mut buf2: Vec<u8> = fl_filled(m + 2, b'#');
let dst2 = &mut buf2[..(m + 2) as usize];
let lr2: FastLitRepl = fast_lit_repl_from(full, m);
fast_lit_store_repl(dst2, 1, full, m, lr2);
assert_eq!((&buf2)[0], b'#');
assert!(&buf2[1..(1 + m) as usize] == exact);
assert_eq!((&buf2)[(1 + m) as usize], b'#');
}
Ok(())
});
}

#[test]
fn fast_lit_spare_cap_lim_scales_8x_64_kib_and_clamps_at_fast_spare_limit() {
rt::testing::check(|| {
let knee: u64 = (FAST_SPARE_LIMIT - 65_536) / 8;
assert_eq!(knee, 516_096);
assert_eq!(fast_lit_spare_cap_lim(0), 65_536);
assert_eq!(fast_lit_spare_cap_lim(1), 65_544);
assert_eq!(fast_lit_spare_cap_lim(knee - 1), FAST_SPARE_LIMIT - 8);
assert_eq!(fast_lit_spare_cap_lim(knee), FAST_SPARE_LIMIT);
assert_eq!(fast_lit_spare_cap_lim(knee + 1), FAST_SPARE_LIMIT);
assert_eq!(fast_lit_spare_cap_lim(FAST_SPARE_LIMIT / 8 - 1), FAST_SPARE_LIMIT);
assert_eq!(fast_lit_spare_cap_lim(FAST_SPARE_LIMIT / 8), FAST_SPARE_LIMIT);
assert_eq!(fast_lit_spare_cap_lim(FAST_SPARE_LIMIT), FAST_SPARE_LIMIT);
assert_eq!(fast_lit_spare_cap_lim(FAST_SPARE_LIMIT + 1), FAST_SPARE_LIMIT);
assert_eq!(fast_lit_spare_cap_lim(u64::MAX), FAST_SPARE_LIMIT);
Ok(())
});
}

#[test]
fn fast_lit_spare_max_bounds_expansion_and_never_overflows() {
rt::testing::check(|| {
assert!(fast_lit_spare_max(0, 0, 0, 3, 10) == Some(0));
assert!(fast_lit_spare_max(100, 98, 0, 3, 2) == Some(100));
assert!(fast_lit_spare_max(FAST_SPARE_LIMIT, 1, 0, 1, 1) == Some(FAST_SPARE_LIMIT));
assert!(matches!(fast_lit_spare_max(FAST_SPARE_LIMIT + 1, 1, 0, 1, 1), None));
assert!(fast_lit_spare_max(10, 9, 0, 2, 4) == Some(20));
assert!(matches!(fast_lit_spare_max(10, 9, 9, 2, 4), None));
assert!(matches!(fast_lit_spare_max(10, 11, 0, 2, 4), None));
assert!(matches!(fast_lit_spare_max(10, 9, 0, 0, 4), None));
assert!(matches!(fast_lit_spare_max(u64::MAX, u64::MAX, 0, 1, 2), None));
assert!(matches!(fast_lit_spare_max(16, 16, 0, 1, u64::MAX), None));
assert!(fast_lit_spare_max(10, 10, 0, 1, 6_561) == Some(65_610));
assert!(matches!(fast_lit_spare_max(10, 10, 0, 1, 6_562), None));
assert!(fast_lit_spare_max(516_095, 1, 0, 1, 3_678_202) == Some(FAST_SPARE_LIMIT - 8));
assert!(matches!(fast_lit_spare_max(516_095, 1, 0, 1, 3_678_203), None));
assert!(fast_lit_spare_max(FAST_SPARE_LIMIT - 1, 1, 0, 1, 2) == Some(FAST_SPARE_LIMIT));
assert!(matches!(fast_lit_spare_max(FAST_SPARE_LIMIT - 1, 1, 0, 1, 3), None));
assert!(matches!(fast_lit_spare_max(FAST_SPARE_LIMIT, 1, 0, 1, 2), None));
Ok(())
});
}

#[test]
fn fast_icase_handles_lengths_1_70_mixed_case_and_never_folds_non_letters() {
rt::testing::check(|| {
let needle_long: Str = Str::lit("AbCdEfGhIjKlMnOpQrStUvWxYz0123456789_AbCdEfGhIjKlMnOpQrStUvWxYz012345");
let cases: [Str; 8] = [Str::lit("a"), Str::lit("Ab"), Str::lit("FoO"), Str::lit("AbCd"), Str::lit("AbCdEfGh"), Str::lit("AbCdEfGhI"), Str::lit("AbCdEfGhIjKlMnOp"), needle_long];
for needle in cases.iter() {
let m: u64 = needle.len() as u64;
let ip: FastIcasePair = fast_icase_pair_new(needle.as_bytes());
let mut hay: Vec<u8> = fl_filled(240, b'.');
let mut toggled: Vec<u8> = fl_filled(m, b'.');
let ts = &mut toggled[..m as usize];
let nb = needle.as_bytes();
for i in 0..m {
let b: u8 = nb[i as usize];
ts[i as usize] = if b >= b'A' && b <= b'Z' {
b + 32
} else if b >= b'a' && b <= b'z' {
b - 32
} else {
b
};
}
fl_put(&mut hay, 135, &toggled);
let starts: u64 = 240 - m + 1;
assert_eq!(fast_icase_find_from(&hay, 0, starts, needle.as_bytes(), ip), 135);
assert_eq!(fast_icase_find_from(&hay, 136, starts, needle.as_bytes(), ip), starts);
assert_eq!(fast_icase_find_from(&hay, 0, 135, needle.as_bytes(), ip), 135);
}
// Non-ASCII and ASCII non-letter bytes separated by 0x20 must never fold.
let ip_sym: FastIcasePair = fast_icase_pair_new(b"_[A@");
assert_eq!(fast_icase_find_from(b"_{A@ _{a@ \x7f[A@ _[a` _[a@", 0, 21, b"_[A@", ip_sym), 20);
let ip_hi: FastIcasePair = fast_icase_pair_new(b"a\xe0z");
assert_eq!(fast_icase_find_from(b"A\xc0Z a\xe0Z", 0, 5, b"a\xe0z", ip_hi), 4);
let ip_hi20: FastIcasePair = fast_icase_pair_new(b"0123456789abcdef\xe0xyz");
assert_eq!(fast_icase_find_from(b"0123456789ABCDEF\xc0XYZ", 0, 1, b"0123456789abcdef\xe0xyz", ip_hi20), 1);
assert_eq!(fast_icase_find_from(b"0123456789ABCDEF\xe0XYZ", 0, 1, b"0123456789abcdef\xe0xyz", ip_hi20), 0);
let ip_hi1: FastIcasePair = fast_icase_pair_new(b"\xe0");
assert_eq!(fast_icase_find_from(b"\xc0\xe0", 0, 2, b"\xe0", ip_hi1), 1);
// Precomputed fast_icase_pair_from matches mixed-case haystacks via fast_icase_verify.
let (k1, k2) = rt::bytes::find_pair_offsets(b"abcdefghij");
let cp: FastIcasePair = fast_icase_pair_from(b"abcdefghij", k1, k2, "abcdefghij".as_bytes()[k1 as usize], 32, "abcdefghij".as_bytes()[k2 as usize], 32);
assert_eq!(fast_icase_find_from(b"...AbCdEfGhIj...", 0, 7, b"abcdefghij", cp), 3);
Ok(())
});
}
