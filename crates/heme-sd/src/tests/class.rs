//! `apps/blood-sd/class_tests.blood`.
use crate::*;
#[allow(unused_imports)]
use crate::tests_cli_path_fidelity::*;
#[allow(unused_imports)]
use crate::tests_literal::*;
#[allow(unused_imports)]
use crate::tests_pivot::*;
#[allow(unused_imports)]
use crate::tests_preview::*;
#[allow(unused_imports)]
use crate::tests_regex::*;
#[allow(unused_imports)]
use crate::tests_sd::*;
#[allow(unused_imports)]
use crate::tests_stream::*;

#[test]
fn classascii_fast_path_matches_multi_range_ascii_classes_and_rejects_edge_syntax() {
rt::testing::check(|| {
assert!(matches!(compile_engine("[a-z0-9]+", "W", false, Flags { ignore_case: false, whole_word: false, multiline: true, dot_all: false })?, Engine::ClassAscii { .. }));
assert!(matches!(compile_engine("[-a-z]+", "", false, Flags { ignore_case: false, whole_word: false, multiline: true, dot_all: false })?, Engine::ClassAscii { .. }));
assert!(matches!(compile_engine("[^0-9]+", "X", false, Flags { ignore_case: false, whole_word: false, multiline: true, dot_all: false })?, Engine::Regex { .. }));
assert!(matches!(compile_engine("[a-z0-9]+?", "X", false, Flags { ignore_case: false, whole_word: false, multiline: true, dot_all: false })?, Engine::Regex { .. }));
assert!(matches!(compile_engine("[a-z0-9]+", "[$0]", false, Flags { ignore_case: false, whole_word: false, multiline: true, dot_all: false })?, Engine::Regex { .. }));
assert!(matches!(compile_engine("[a-z0-9]+", "W", false, Flags { ignore_case: true, whole_word: false, multiline: true, dot_all: false })?, Engine::Regex { .. }));
let (s1, c1) = run_str("[a-z0-9]+", "W", "foo123 BAR baz_9 0a!", false, Flags { ignore_case: false, whole_word: false, multiline: true, dot_all: false }, 0)?;
assert!(c1 == 4 && s1 == "W BAR W_W W!");
let (s2, c2) = run_str("[a-z0-9]+", "W", "NO MATCHES HERE!", false, Flags { ignore_case: false, whole_word: false, multiline: true, dot_all: false }, 0)?;
assert!(c2 == 0 && s2 == "NO MATCHES HERE!");
let (s3, c3) = run_str("[a-z0-9]+", "W", "a1 b2 c3", false, Flags { ignore_case: false, whole_word: false, multiline: true, dot_all: false }, 2)?;
assert!(c3 == 2 && s3 == "W W c3");
// Multi-block UTF-8 preservation (> 64 bytes).
let inp: Str = Str::lit("................................................................café a1b2 z9!");
let (s4, c4) = run_str("[a-z0-9]+", "X", &inp, false, Flags { ignore_case: false, whole_word: false, multiline: true, dot_all: false }, 0)?;
assert!(c4 == 3 && s4 == "................................................................Xé X X!");
// Preview mode works on ClassAscii.
let eng: Engine = compile_engine("[a-z0-9]+", "X", false, Flags { ignore_case: false, whole_word: false, multiline: true, dot_all: false })?;
let ReplaceOut { spans, caps, count, .. } = replace_bytes(&eng, b"ab1 CD\n", 0, WorkMode::Preview);
assert_eq!(count, 1);
let mut diff_b: Bytes = Bytes::new();
append_preview(&mut diff_b, "f.txt", b"ab1 CD\n", &spans, &caps, &eng);
assert!(bytes_str(&diff_b).contains("-ab1 CD\n+X CD\n"));
Ok(())
});
}

pub(crate) fn ref_replace_class_range(src: &[u8], lo: u8, hi: u8, repl: &[u8]) -> (Bytes, u64) {
let mut out: Bytes = Bytes::new();
let mut i: u64 = 0;
let mut cnt: u64 = 0;
while i < src.len() as u64 {
if src[i as usize] >= lo && src[i as usize] <= hi {
rt::push_bytes(&mut out, repl);
cnt = cnt + 1;
i = i + 1;
while i < src.len() as u64 && src[i as usize] >= lo && src[i as usize] <= hi {
i = i + 1;
}
} else {
rt::push_byte(&mut out, src[i as usize]);
i = i + 1;
}
}
(out, cnt)
}

pub(crate) fn ref_replace_class_ascii(src: &[u8], bits_lo: u64, bits_hi: u64, repl: &[u8]) -> (Bytes, u64) {
let mut out: Bytes = Bytes::new();
let mut i: u64 = 0;
let mut cnt: u64 = 0;
while i < src.len() as u64 {
if ascii_bits_has(bits_lo, bits_hi, src[i as usize]) {
rt::push_bytes(&mut out, repl);
cnt = cnt + 1;
i = i + 1;
while i < src.len() as u64 && ascii_bits_has(bits_lo, bits_hi, src[i as usize]) {
i = i + 1;
}
} else {
rt::push_byte(&mut out, src[i as usize]);
i = i + 1;
}
}
(out, cnt)
}

pub(crate) fn check_class_range(src: &[u8], lo: u8, hi: u8, repl: &str) {
let (want, want_cnt) = ref_replace_class_range(src, lo, hi, repl.as_bytes());
let mut out: Bytes = make_bytes("SENTINEL");
let cnt: u64 = replace_class_range_into(src, lo, hi, repl, 0, &mut out);
assert_eq!(cnt, want_cnt);
if want_cnt == 0 {
assert_eq!(&*bytes_str(&out), "SENTINEL");
} else {
assert!(&out == &want);
}
}

pub(crate) fn check_class_ascii(src: &[u8], bits_lo: u64, bits_hi: u64, repl: &str) {
let (want, want_cnt) = ref_replace_class_ascii(src, bits_lo, bits_hi, repl.as_bytes());
let mut out: Bytes = make_bytes("SENTINEL");
let cnt: u64 = replace_class_ascii_into(src, bits_lo, bits_hi, repl, 0, &mut out);
assert_eq!(cnt, want_cnt);
if want_cnt == 0 {
assert_eq!(&*bytes_str(&out), "SENTINEL");
} else {
assert!(&out == &want);
}
}

#[test]
fn fast_class_walk_dst_and_64b_classrange_classascii_loops_match_scalar_oracle_across_all_bytes_and_boundaries() {
rt::testing::check(|| {
let repl32: Str = Str::lit("0123456789abcdef0123456789abcdef");
let repl33: Str = Str::lit("0123456789abcdef0123456789abcdef!");
let (_, a_lo, a_hi, _) = parse_ascii_class_ex("[a-z0-9_-]", 0, false).unwrap_or_else(|| (0, 0, 0, false));
assert!(a_lo != 0 && a_hi != 0);
// All 256 byte values (exercises lo-1, lo, hi, hi+1, 0x7f, 0x80, 0xff inside 64B SIMD blocks).
let mut all256: Bytes = Bytes::with_capacity(256);
for v in 0u64..256 {
rt::push_byte(&mut all256, v as u8);
}
for r in [Str::new(), Str::lit("X"), Str::lit("NUM"), repl32, repl33].iter() {
check_class_range(&all256, b'0', b'9', r);
check_class_ascii(&all256, a_lo, a_hi, r);
}
// Full-block m == all while in_run, boundary crossing at bit 63 -> bit 0/1/63, rest != 0, tail ending in run and out of run.
let lens: [u64; 14] = [0, 1, 31, 32, 33, 63, 64, 65, 127, 128, 129, 193, 255, 257];
for &n in lens.iter() {
let none: Bytes = fill_bytes(n, b'!');
check_class_range(&none, b'0', b'9', "N");
check_class_ascii(&none, a_lo, a_hi, "W");
let all_match: Bytes = fill_bytes(n, b'5');
check_class_range(&all_match, b'0', b'9', "N");
check_class_ascii(&all_match, a_lo, a_hi, "W");
// Worst-case alternating runs (hits (n + 1) / 2 in fast_class_spare_max).
let mut alt: Bytes = Bytes::with_capacity(n as usize);
for i in 0u64..n {
rt::push_byte(&mut alt, if (i & 1) == 0 {
b'7'
} else {
b'.'
});
}
check_class_range(&alt, b'0', b'9', "");
check_class_range(&alt, b'0', b'9', "AB");
check_class_ascii(&alt, a_lo, a_hi, "CD");
// Late first match past 128B scan + cross-64B run + rest != 0.
if n > 0 {
let mut late: Bytes = fill_bytes(n, b'.');
put_bytes_at(&mut late, n - 1, b"9");
check_class_range(&late, b'0', b'9', "Z");
check_class_ascii(&late, a_lo, a_hi, "Z");
}
}
// Specific in_run transitions: starts at 63, ends at 64, then another run at 66; starts at 120, spans all of 128..192, ends at 195.
let mut tr: Bytes = fill_bytes(220, b'.');
put_bytes_at(&mut tr, 0, b"0");
put_bytes_at(&mut tr, 63, b"1"); // bit 63 -> in_run = true, next block bit 0 is '.' (rel_end = 0)
put_bytes_at(&mut tr, 66, b"23"); // rest != 0 inside block 1
put_bytes_at(&mut tr, 120, b"44444444");
for i in 128u64..195 {
put_bytes_at(&mut tr, i, b"5");
}
put_bytes_at(&mut tr, 200, b"6");
put_bytes_at(&mut tr, 210, "é".as_bytes()); // UTF-8 non-match
put_bytes_at(&mut tr, 218, b"89"); // ends in scalar tail with in_run = true
check_class_range(&tr, b'0', b'9', "R");
check_class_ascii(&tr, a_lo, a_hi, "R");
// Cross-check against Engine.Regex (bypassing ClassRange/ClassAscii via `(?:)`).
let er_r: Engine = compile_engine("(?:)[0-9]+", "R", false, Flags { ignore_case: false, whole_word: false, multiline: true, dot_all: false })?;
assert!(matches!(er_r, Engine::Regex { .. }));
let rr: ReplaceOut = replace_bytes(&er_r, &tr, 0, WorkMode::Apply);
let ec_r: Engine = compile_engine("[0-9]+", "R", false, Flags { ignore_case: false, whole_word: false, multiline: true, dot_all: false })?;
assert!(matches!(ec_r, Engine::ClassRange { .. }));
let rc: ReplaceOut = replace_bytes(&ec_r, &tr, 0, WorkMode::Apply);
assert!(rc.count == rr.count && &rc.bytes == &rr.bytes);
Ok(())
});
}
