//! `apps/blood-sd/literal_tests.blood`.
use crate::*;
#[allow(unused_imports)]
use crate::tests_class::*;
#[allow(unused_imports)]
use crate::tests_cli_path_fidelity::*;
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
fn fixed_simd_literal_replace_preserves_and_0_1_verbatim() {
rt::testing::check(|| {
let (s1, c1) = run_str("foo", "$$bar$0$1", "foo and foo!", true, Flags { ignore_case: false, whole_word: false, multiline: true, dot_all: false }, 0)?;
assert!(c1 == 2 && s1 == "$$bar$0$1 and $$bar$0$1!");
let (s2, c2) = run_str("a", "Z", "banana", true, Flags { ignore_case: false, whole_word: false, multiline: true, dot_all: false }, 0)?;
assert!(c2 == 3 && s2 == "bZnZnZ");
let (s3, c3) = run_str("a.b+c", "X", "a.b+c axb+c a.b+c", true, Flags { ignore_case: false, whole_word: false, multiline: true, dot_all: false }, 0)?;
assert!(c3 == 2 && s3 == "X axb+c X");
Ok(())
});
}

#[test]
fn overlapping_matches_are_replaced_non_overlapping_left_to_right() {
rt::testing::check(|| {
let (s1, c1) = run_str("aa", "X", "aaaaa", true, Flags { ignore_case: false, whole_word: false, multiline: true, dot_all: false }, 0)?;
assert!(c1 == 2 && s1 == "XXa");
let (s2, c2) = run_str("aba", "Z", "abababa", true, Flags { ignore_case: false, whole_word: false, multiline: true, dot_all: false }, 0)?;
assert!(c2 == 2 && s2 == "ZbZ");
let (s3, c3) = run_str("aa", "X", "aaaaa", false, Flags { ignore_case: false, whole_word: false, multiline: true, dot_all: false }, 0)?;
assert!(c3 == 2 && s3 == "XXa");
Ok(())
});
}

#[test]
fn empty_input_and_empty_pattern_behave_cleanly_without_looping() {
rt::testing::check(|| {
let (s1, c1) = run_str("foo", "bar", "", true, Flags { ignore_case: false, whole_word: false, multiline: true, dot_all: false }, 0)?;
assert!(c1 == 0 && s1 == "");
let (s2, c2) = run_str("[0-9]+", "N", "", false, Flags { ignore_case: false, whole_word: false, multiline: true, dot_all: false }, 0)?;
assert!(c2 == 0 && s2 == "");
let (s3, c3) = run_str("", "-", "ab", true, Flags { ignore_case: false, whole_word: false, multiline: true, dot_all: false }, 0)?;
assert!(c3 == 3 && s3 == "-a-b-");
let (s4, c4) = run_str("", "-", "ab", true, Flags { ignore_case: false, whole_word: false, multiline: true, dot_all: false }, 2)?;
assert!(c4 == 2 && s4 == "-a-b");
let (s5, c5) = run_str("", "X", "", true, Flags { ignore_case: false, whole_word: false, multiline: true, dot_all: false }, 0)?;
assert!(c5 == 1 && s5 == "X");
Ok(())
});
}

#[test]
fn whole_word_simd_path_matches_unicode_word_boundaries_and_invalid_utf_8_exactly() {
rt::testing::check(|| {
// é (U+00E9) is a Unicode word char, — (U+2014) is non-word punctuation
let (s1, c1) = run_str("\\bcat\\b", "DOG", "cat écat caté —cat— _cat cat_", false, Flags { ignore_case: false, whole_word: false, multiline: true, dot_all: false }, 0)?;
assert!(c1 == 2 && s1 == "DOG écat caté —DOG— _cat cat_");
let fw = parse_flags(&vec![Str::lit("w")])?;
let (s2, c2) = run_str("cat", "DOG", "cat écat caté cat!", true, fw, 0)?;
assert!(c2 == 2 && s2 == "DOG écat caté DOG!");
// Adjacent invalid UTF-8 bytes are non-word boundaries (matches pkg/regex 7d233fa63)
let raw: Bytes = vec![255, 99, 97, 116, 254, 97, 99, 97, 116];
let eng: Engine = compile_engine("\\bcat\\b", "X", false, Flags { ignore_case: false, whole_word: false, multiline: true, dot_all: false })?;
let r: ReplaceOut = replace_bytes(&eng, &raw, 0, WorkMode::Apply);
let want: Bytes = vec![255, 88, 254, 97, 99, 97, 116];
assert!(r.count == 1 && &r.bytes == &want);
Ok(())
});
}

#[test]
fn continuous_128_byte_simd_fixed_search_and_same_length_in_place_file_patch_match_boundaries() {
rt::testing::check(|| {
let mut buf: Str = Str::with_capacity(512);
for i in 0u64..420 {
if i == 0 || i == 30 || i == 62 || i == 126 || i == 128 || i == 254 || i == 390 {
buf.push_str("KEY=1");
} else {
buf.push_str(".");
}
}
let (s1, c1) = run_str("KEY=1", "VAL=9", &buf, true, Flags { ignore_case: false, whole_word: false, multiline: true, dot_all: false }, 0)?;
assert!(c1 == 7 && !s1.contains("KEY=1"));
let (s2, c2) = run_str("aba", "X", "abababa", true, Flags { ignore_case: false, whole_word: false, multiline: true, dot_all: false }, 0)?;
assert!(c2 == 2 && s2 == "XbX");
{
let _layer_2 = rt::sys::SystemEnv::provide();
let _layer_3 = rt::sys::SystemFs::provide();
let _layer_4 = rt::sys::SystemStdio::provide();

let dir: Str = make_scratch("inplace")?;
let fp: Str = rt::text(&[&dir, &"/same_len.txt"]);
write_raw(&fp, buf.as_bytes())?;
let (code, _, err) = run_cap(&vec![Str::lit("-F"), Str::lit("KEY=1"), Str::lit("VAL=9"), fp.clone()], b"");
assert!(code == 0 && err == "");
let mut after: Bytes = Bytes::new();
rt::sys::fs::read_into(&fp, &mut after)?;
assert_eq!(&*bytes_str(&after), &*s1);
rt::sys::fs::remove_tree(&dir)?;
Ok(())
}
});
}

#[test]
fn replace_fixed_chunk_into_handles_match_extending_past_starts_limit_near_128b_and_32b_boundaries() {
rt::testing::check(|| {
let needle: Str = Str::lit("NEEDLE_SPAN");
let (k1, k2) = rt::bytes::find_pair_offsets(needle.as_bytes());
let c1: u8 = needle.as_bytes()[k1 as usize];
let c2: u8 = needle.as_bytes()[k2 as usize];
let mut hits: Vec<u64> = Vec::new();
let mut out: Bytes = Bytes::new();
for &pad in [28u64, 30u64, 124u64, 126u64, 155u64, 252u64].iter() {
let mut s: Str = Str::with_capacity((pad + 32) as usize);
for _i in 0u64..pad {
s.push_str("x");
}
s.push_str(&needle);
s.push_str("tail");
let starts: u64 = pad + 4;
let st: ChunkStep = replace_fixed_chunk_into(s.as_bytes(), starts, starts, &needle, k1, k2, c1, c2, "R", WordEdge::Any, 0, &mut hits, &mut out);
assert!(st.count == 1 && st.emitted_to == pad + needle.len() as u64);
}
Ok(())
});
}

#[test]
fn patch_fixed_in_place_handles_1_byte_same_byte_short_long_needles_and_whole_word_spaces() {
rt::testing::check(|| {
let mut b1: Bytes = Bytes::new();
rt::push_bytes(&mut b1, "banana bandana".as_bytes());
let eng1: Engine = compile_engine("a", "A", true, Flags { ignore_case: false, whole_word: false, multiline: true, dot_all: false })?;
if let Engine::Fixed { needle, repl, whole_word, k1, k2, c1, c2 } = &eng1 {
assert_eq!(patch_fixed_in_place(&mut b1, needle, *k1, *k2, *c1, *c2, repl, *whole_word, 0), 6);
assert_eq!(&*bytes_str(&b1), "bAnAnA bAndAnA");
assert_eq!(patch_fixed_in_place(&mut b1, "A", 0, 0, b'A', b'A', "A", false, 0), 6);
} else {
assert!(false);
}
let mut b2: Bytes = Bytes::new();
rt::push_bytes(&mut b2, "foo foo foofoo foo".as_bytes());
let eng2: Engine = compile_engine("foo", "   ", true, Flags { whole_word: true, ignore_case: false, multiline: true, dot_all: false })?;
if let Engine::Fixed { needle, repl, whole_word, k1, k2, c1, c2 } = &eng2 {
assert_eq!(patch_fixed_in_place(&mut b2, needle, *k1, *k2, *c1, *c2, repl, *whole_word, 0), 3);
assert_eq!(&*bytes_str(&b2), "        foofoo    ");
} else {
assert!(false);
}
let mut b3: Bytes = Bytes::new();
rt::push_bytes(&mut b3, "x oldvalue y oldvalue z".as_bytes());
let eng3: Engine = compile_engine("oldvalue", "NEWVALUE", true, Flags { ignore_case: false, whole_word: false, multiline: true, dot_all: false })?;
if let Engine::Fixed { needle, repl, whole_word, k1, k2, c1, c2 } = &eng3 {
assert_eq!(patch_fixed_in_place(&mut b3, needle, *k1, *k2, *c1, *c2, repl, *whole_word, 0), 2);
assert_eq!(&*bytes_str(&b3), "x NEWVALUE y NEWVALUE z");
Ok(())
} else {
assert!(false);
Ok(())
}
});
}

pub(crate) fn ref_replace_fixed(src: &[u8], needle: &[u8], repl: &[u8], starts: u64, flush_min: u64) -> (Bytes, u64, u64) {
let mut out: Bytes = Bytes::new();
let m: u64 = needle.len() as u64;
let mut pos: u64 = 0;
let mut i: u64 = 0;
let mut cnt: u64 = 0;
while i < starts && i + m <= src.len() as u64 {
let mut ok: bool = true;
for j in 0u64..m {
if src[(i + j) as usize] != needle[j as usize] {
ok = false;
break;
}
}
if ok {
rt::push_bytes(&mut out, &src[pos as usize..i as usize]);
rt::push_bytes(&mut out, repl);
cnt = cnt + 1;
i = i + m;
pos = i;
} else {
i = i + 1;
}
}
let emit_end: u64 = if pos > flush_min {
pos
} else {
flush_min
};
if emit_end > pos {
rt::push_bytes(&mut out, &src[pos as usize..emit_end as usize]);
}
(out, cnt, emit_end)
}

pub(crate) fn check_fixed_inplace(src: &[u8], needle: &str, repl: &str) {
let m: u64 = needle.len() as u64;
let starts: u64 = if src.len() as u64 >= m {
src.len() as u64 - m + 1
} else {
0
};
let (want, want_cnt, _) = ref_replace_fixed(src, needle.as_bytes(), repl.as_bytes(), starts, src.len() as u64);
let mut work: Bytes = copy_bytes(src);
let (k1, k2) = if m >= 2 {
rt::bytes::find_pair_offsets(needle.as_bytes())
} else {
(0, 0)
};
let c1: u8 = if m >= 1 {
needle.as_bytes()[k1 as usize]
} else {
0
};
let c2: u8 = if m >= 1 {
needle.as_bytes()[k2 as usize]
} else {
0
};
let got_cnt: u64 = patch_fixed_in_place(&mut work, needle, k1, k2, c1, c2, repl, false, 0);
assert_eq!(got_cnt, want_cnt);
assert!(&work == &want);
}

pub(crate) fn check_fixed_out(src: &[u8], needle: &str, repl: &str) {
let m: u64 = needle.len() as u64;
let starts: u64 = if src.len() as u64 >= m {
src.len() as u64 - m + 1
} else {
0
};
let (want, want_cnt, _) = ref_replace_fixed(src, needle.as_bytes(), repl.as_bytes(), starts, src.len() as u64);
let eng: Engine = make_fixed(rt::owned(&needle), rt::owned(&repl), false);
let ReplaceOut { bytes, count, .. } = replace_bytes(&eng, src, 0, WorkMode::Apply);
assert_eq!(count, want_cnt);
if want_cnt == 0 {
assert!(src == &want);
} else {
assert!(&bytes == &want);
}
}

#[test]
fn fast_byte_replace_inplace_and_1_byte_simd_replace_match_scalar_oracle_across_boundaries() {
rt::testing::check(|| {
let lens: [u64; 14] = [0, 1, 31, 32, 33, 63, 64, 65, 127, 128, 129, 255, 256, 257];
let repl32: Str = Str::lit("0123456789abcdef0123456789abcdef");
let repl33: Str = Str::lit("0123456789abcdef0123456789abcdef!");
for &n in lens.iter() {
// No hits, all hits, and alternating hits.
let none: Bytes = fill_bytes(n, b'.');
check_fixed_inplace(&none, "a", "Z");
check_fixed_out(&none, "a", "XY");
let all: Bytes = fill_bytes(n, b'a');
check_fixed_inplace(&all, "a", "Z");
check_fixed_inplace(&all, "a", "a");
check_fixed_out(&all, "a", "");
check_fixed_out(&all, "a", "XY");
let mut alt: Bytes = Bytes::with_capacity(n as usize);
for i in 0u64..n {
if (i & 1) == 0 {
rt::push_byte(&mut alt, b'a');
} else {
rt::push_byte(&mut alt, if (i & 2) == 0 {
0xff
} else {
0
});
}
}
check_fixed_inplace(&alt, "a", "Z");
check_fixed_out(&alt, "a", "");
check_fixed_out(&alt, "a", &repl32);
check_fixed_out(&alt, "a", &repl33);
// Single hit at 0, 1, 63, 64, 65, 128, last byte.
if n > 0 {
let spots: [u64; 7] = [0, 1, 63, 64, 65, 128, n - 1];
for &pos in spots.iter() {
if pos < n {
let mut b: Bytes = fill_bytes(n, b'.');
put_bytes_at(&mut b, pos, b"a");
check_fixed_inplace(&b, "a", "Q");
check_fixed_out(&b, "a", "123");
}
}
}
}
Ok(())
});
}

#[test]
fn merged_fast_lit_replace_inplace_simd_path_matches_scalar_oracle_across_32b_128b_256b_and_sparse_skips() {
rt::testing::check(|| {
let lens: [u64; 14] = [0, 3, 31, 32, 33, 63, 64, 65, 127, 128, 129, 255, 256, 257];
for &n in lens.iter() {
// Distinct 3B needle ("abc"), overlapping ("aba"), all-same ("aaa"), and self-creating repl ("aba" -> "aab").
let b_none: Bytes = fill_bytes(n, b'.');
check_fixed_inplace(&b_none, "abc", "XYZ");
let b_aaa: Bytes = fill_bytes(n, b'a');
check_fixed_inplace(&b_aaa, "aaa", "aba");
let mut b_aba: Bytes = Bytes::with_capacity(n as usize);
for i in 0u64..n {
rt::push_byte(&mut b_aba, if (i & 1) == 0 {
b'a'
} else {
b'b'
});
}
check_fixed_inplace(&b_aba, "aba", "aab");
check_fixed_inplace(&b_aba, "aba", "aba");
let mut b_rep: Bytes = Bytes::with_capacity(n as usize);
for i in 0u64..n {
let r: u64 = i % 3;
rt::push_byte(&mut b_rep, if r == 0 {
b'a'
} else if r == 1 {
b'b'
} else {
b'c'
});
}
check_fixed_inplace(&b_rep, "abc", "cab");
// General lengths: 2B, 4B, 8B, 9B.
if n >= 16 {
let mut bg: Bytes = fill_bytes(n, b'.');
put_bytes_at(&mut bg, 0, b"ab");
put_bytes_at(&mut bg, n - 2, b"ab");
check_fixed_inplace(&bg, "ab", "ba");
let mut b4: Bytes = fill_bytes(n, b'.');
put_bytes_at(&mut b4, 0, b"ABCD");
put_bytes_at(&mut b4, n / 2, b"ABCD");
put_bytes_at(&mut b4, n - 4, b"ABCD");
check_fixed_inplace(&b4, "ABCD", "1234");
let mut b8: Bytes = fill_bytes(n, b'.');
put_bytes_at(&mut b8, 0, b"ABCDEFGH");
put_bytes_at(&mut b8, n - 8, b"ABCDEFGH");
check_fixed_inplace(&b8, "ABCDEFGH", "87654321");
let mut b9: Bytes = fill_bytes(n, b'.');
put_bytes_at(&mut b9, 0, b"123456789");
put_bytes_at(&mut b9, n - 9, b"123456789");
check_fixed_inplace(&b9, "123456789", "abcdefghi");
}
}
// Exercise fast_lit_replace_inplace (3B): lo-only, hi-only, both halves, false k3 candidates,
// boundary-straddling hits (30/31/32, 62/63/64, 126/127/128, 254/255/256), and sparse 128B skip.
let mut sparse: Bytes = fill_bytes(420, b'.');
put_bytes_at(&mut sparse, 0, b"abc"); // hit 0 -> enters 128B loop at pos=3
put_bytes_at(&mut sparse, 10, b"abx"); // false candidate (c3 mismatch)
put_bytes_at(&mut sparse, 15, b"xbc"); // false candidate
put_bytes_at(&mut sparse, 20, b"axc"); // false candidate
put_bytes_at(&mut sparse, 70, b"abc"); // hi-only half of first 128B block (3..131)
put_bytes_at(&mut sparse, 130, b"abc"); // starts at bit 127 of 3..131 -> pos=133 > at=131
// 133..261 is an empty 128B run -> triggers fast_lit_find_sparse to hit at 300.
put_bytes_at(&mut sparse, 300, b"abc");
put_bytes_at(&mut sparse, 332, b"abc"); // inside 32B/128B transition
put_bytes_at(&mut sparse, 417, b"abc"); // exact last 3 bytes
check_fixed_inplace(&sparse, "abc", "XYZ");
// Sparse skip with NO subsequent hit (early return inside fast_lit_replace_inplace for 3B and 5B).
let mut early3: Bytes = fill_bytes(300, b'.');
put_bytes_at(&mut early3, 2, b"abc");
check_fixed_inplace(&early3, "abc", "XYZ");
let mut early5: Bytes = fill_bytes(300, b'.');
put_bytes_at(&mut early5, 2, b"abcde");
check_fixed_inplace(&early5, "abcde", "VWXYZ");
// Boundary-crossing hits for "zqz" (rare bytes) across 32/64/128/256.
let mut cross: Bytes = fill_bytes(300, b'.');
for &pos in [0u64, 30u64, 62u64, 126u64, 128u64, 254u64, 297u64].iter() {
put_bytes_at(&mut cross, pos, b"zqz");
}
check_fixed_inplace(&cross, "zqz", "9Q9");
// Both lo and hi hits in the same 128B block plus 32B tail and scalar tail.
let mut dense: Bytes = fill_bytes(175, b'.');
put_bytes_at(&mut dense, 0, b"abc");
put_bytes_at(&mut dense, 10, b"abc"); // lo
put_bytes_at(&mut dense, 80, b"abc"); // hi
put_bytes_at(&mut dense, 140, b"abc"); // 32B loop
put_bytes_at(&mut dense, 171, b"abc"); // scalar tail
check_fixed_inplace(&dense, "abc", "123");
// UTF-8 multi-byte bytes immediately surrounding 3B needle.
let mut ubuf: Bytes = fill_bytes(160, b'.');
put_bytes_at(&mut ubuf, 60, "éabcé".as_bytes());
put_bytes_at(&mut ubuf, 125, "—abc—".as_bytes());
check_fixed_inplace(&ubuf, "abc", "XYZ");
// Mismatched replacement length guard in patch_fixed_in_place leaves buffer untouched.
let mut guard_b: Bytes = make_bytes("abc");
let (gk1, gk2) = rt::bytes::find_pair_offsets(b"abc");
assert_eq!(patch_fixed_in_place(&mut guard_b, "abc", gk1, gk2, "abc".as_bytes()[gk1 as usize], "abc".as_bytes()[gk2 as usize], "XY", false, 0), 0);
assert_eq!(&*bytes_str(&guard_b), "abc");
// Chunk boundary: match starts at starts - 1 and extends past flush_min without corrupting tail beyond match.
let mut cb: Bytes = fill_bytes(140, b'.');
put_bytes_at(&mut cb, 0, b"abc");
put_bytes_at(&mut cb, 130, b"abc");
put_bytes_at(&mut cb, 135, b"abc");
let (ck1, ck2) = rt::bytes::find_pair_offsets(b"abc");
let (step, last_end) = patch_fixed_chunk_in_place(&mut cb, 131, 131, "abc", ck1, ck2, "abc".as_bytes()[ck1 as usize], "abc".as_bytes()[ck2 as usize], "XYZ", WordEdge::Any, 0);
assert!(step.count == 2 && step.emitted_to == 133 && last_end == 133);
assert!(&(&cb)[130..133] == b"XYZ");
assert!(&(&cb)[135..138] == b"abc");
Ok(())
});
}

#[test]
fn fast_lit_replace_dst_shrinking_and_growing_32b_and_33b_fallback_matches_scalar_oracle() {
rt::testing::check(|| {
let repl32: Str = Str::lit("0123456789abcdef0123456789abcdef");
let repl33: Str = Str::lit("0123456789abcdef0123456789abcdef!");
let lens: [u64; 10] = [0, 31, 32, 33, 64, 127, 128, 129, 255, 257];
for &n in lens.iter() {
let mut b: Bytes = fill_bytes(n, b'.');
if n >= 3 {
put_bytes_at(&mut b, 0, b"abc");
}
if n >= 35 {
put_bytes_at(&mut b, 30, b"abc");
}
if n >= 132 {
put_bytes_at(&mut b, 126, b"abc");
}
if n >= 200 {
put_bytes_at(&mut b, 190, b"abx");
}
if n >= 6 {
put_bytes_at(&mut b, n - 3, b"abc");
}
check_fixed_out(&b, "abc", "");
check_fixed_out(&b, "abc", "X");
check_fixed_out(&b, "abc", "WXYZ99");
check_fixed_out(&b, "abc", &repl32);
check_fixed_out(&b, "abc", &repl33);
}
Ok(())
});
}

#[test]
fn merged_in_place_literal_path_covers_lengths_limits_overlap_crlf_tails_and_chunk_boundaries() {
rt::testing::check(|| {
// 1. Same-length in-place patch across lengths 1, 2, 3, 4, 5, 8, 9, 16 (short and >256B).
let pairs: [(Str, Str); 8] = [(Str::lit("a"), Str::lit("Z")), (Str::lit("ab"), Str::lit("XY")), (Str::lit("abc"), Str::lit("123")), (Str::lit("abcd"), Str::lit("WXYZ")), (Str::lit("abcde"), Str::lit("12345")), (Str::lit("abcdefgh"), Str::lit("HGFEDCBA")), (Str::lit("abcdefghi"), Str::lit("987654321")), (Str::lit("0123456789abcdef"), Str::lit("FEDCBA9876543210"))];
for (needle, repl) in pairs.iter() {
let m: u64 = needle.len() as u64;
let mut buf: Bytes = fill_bytes(320, b'.');
let mid_spot: u64 = if m <= 15 {
31
} else {
63
};
put_bytes_at(&mut buf, 0, needle.as_bytes());
put_bytes_at(&mut buf, m, needle.as_bytes()); // adjacent at start
put_bytes_at(&mut buf, mid_spot, needle.as_bytes()); // straddles 32B / 64B
put_bytes_at(&mut buf, 127, needle.as_bytes()); // straddles 128B
put_bytes_at(&mut buf, 280, needle.as_bytes()); // after sparse gap
put_bytes_at(&mut buf, 320 - m, needle.as_bytes()); // exact trailing bytes
check_fixed_inplace(&buf, needle, repl);
// Exact limit = 1 and limit = 2 via try_patch_in_place.
let eng: Engine = make_fixed(rt::owned(&needle), rt::owned(&repl), false);
let mut lim1: Bytes = copy_bytes(&buf);
let Some(c1) = try_patch_in_place(&eng, &mut lim1, 1) else {
assert!(false);
return Ok(());
};
assert_eq!(c1, 1);
assert!(&(&lim1)[..m as usize] == repl.as_bytes());
assert!(&(&lim1)[m as usize..320] == &(&buf)[m as usize..320]);
let mut lim2: Bytes = copy_bytes(&buf);
let Some(c2) = try_patch_in_place(&eng, &mut lim2, 2) else {
assert!(false);
return Ok(());
};
assert_eq!(c2, 2);
assert!(&(&lim2)[..m as usize] == repl.as_bytes());
assert!(&(&lim2)[m as usize..(m * 2) as usize] == repl.as_bytes());
assert!(&(&lim2)[(m * 2) as usize..320] == &(&buf)[(m * 2) as usize..320]);
// No-match leaves buffer untouched and returns 0.
let dots: Bytes = fill_bytes(320, b'.');
let mut clean: Bytes = fill_bytes(320, b'.');
let Some(c0) = try_patch_in_place(&eng, &mut clean, 0) else {
assert!(false);
return Ok(());
};
assert!(c0 == 0 && &clean == &dots);
}
// 2. Shorter and longer replacements: in-place refuses (returns 0 / .None, untouched);
//    replace_bytes routes to the out-of-place literal emitter.
let (k1, k2) = rt::bytes::find_pair_offsets(b"abc");
let c1: u8 = "abc".as_bytes()[k1 as usize];
let c2: u8 = "abc".as_bytes()[k2 as usize];
let mut short_b: Bytes = make_bytes("abc-abc");
assert_eq!(patch_fixed_in_place(&mut short_b, "abc", k1, k2, c1, c2, "X", false, 0), 0);
assert_eq!(&*bytes_str(&short_b), "abc-abc");
let e_short: Engine = make_fixed(Str::lit("abc"), Str::lit("X"), false);
assert!(matches!(try_patch_in_place(&e_short, &mut short_b, 0), None));
let (s_short, n_short) = run_str("abc", "X", "abc-abc", true, Flags { ignore_case: false, whole_word: false, multiline: true, dot_all: false }, 0)?;
assert!(n_short == 2 && s_short == "X-X");
let (s_short1, n_short1) = run_str("abc", "X", "abc-abc", true, Flags { ignore_case: false, whole_word: false, multiline: true, dot_all: false }, 1)?;
assert!(n_short1 == 1 && s_short1 == "X-abc");
let mut long_b: Bytes = make_bytes("abc-abc");
assert_eq!(patch_fixed_in_place(&mut long_b, "abc", k1, k2, c1, c2, "VWXYZ", false, 0), 0);
assert_eq!(&*bytes_str(&long_b), "abc-abc");
let e_long: Engine = make_fixed(Str::lit("abc"), Str::lit("VWXYZ"), false);
assert!(matches!(try_patch_in_place(&e_long, &mut long_b, 0), None));
let (s_long, n_long) = run_str("abc", "VWXYZ", "abc-abc", true, Flags { ignore_case: false, whole_word: false, multiline: true, dot_all: false }, 0)?;
assert!(n_long == 2 && s_long == "VWXYZ-VWXYZ");
// 3. Empty needle: in-place returns 0 / .None; replace_bytes inserts cleanly (including limit = 1).
let mut emp_b: Bytes = make_bytes("ab");
assert_eq!(patch_fixed_in_place(&mut emp_b, "", 0, 0, 0, 0, "", false, 0), 0);
assert_eq!(&*bytes_str(&emp_b), "ab");
let e_emp: Engine = make_fixed(Str::new(), Str::lit("!"), false);
assert!(matches!(try_patch_in_place(&e_emp, &mut emp_b, 0), None));
let (s_emp, n_emp) = run_str("", "!", "ab", true, Flags { ignore_case: false, whole_word: false, multiline: true, dot_all: false }, 0)?;
assert!(n_emp == 3 && s_emp == "!a!b!");
let (s_emp1, n_emp1) = run_str("", "!", "ab", true, Flags { ignore_case: false, whole_word: false, multiline: true, dot_all: false }, 1)?;
assert!(n_emp1 == 1 && s_emp1 == "!ab");
// 4. Overlapping and adjacent matches (2B/3B/4B/5B), including self-creating replacements.
check_fixed_inplace(b"ababa", "aba", "XYZ");
check_fixed_inplace(b"ababa", "aba", "aab");
check_fixed_inplace(b"aaaaa", "aaa", "aba");
check_fixed_inplace(b"aaaaaaaaa", "aaaa", "aaba");
check_fixed_inplace(b"ababababa", "ababa", "12345");
check_fixed_inplace(b"abcabcabc", "abc", "XYZ");
let (k1a, k2a) = rt::bytes::find_pair_offsets(b"aba");
let mut ov_b: Bytes = make_bytes("ababa");
assert_eq!(patch_fixed_in_place(&mut ov_b, "aba", k1a, k2a, "aba".as_bytes()[k1a as usize], "aba".as_bytes()[k2a as usize], "XYZ", false, 0), 1);
assert_eq!(&*bytes_str(&ov_b), "XYZba");
// 5. CRLF sequences, NUL, 0xFF, and incomplete trailing UTF-8 byte around boundaries.
let crlf: Bytes = make_bytes("foo\r\nbar\r\nfoo\r\n");
check_fixed_inplace(&crlf, "\r\n", "\n\n");
check_fixed_inplace(&crlf, "foo\r\n", "BAZ\r\n");
let mut tail_b: Bytes = fill_bytes(160, b'.');
put_bytes_at(&mut tail_b, 155, b"abc");
rt::push_byte(&mut tail_b, 0);
rt::push_byte(&mut tail_b, 0xff);
rt::push_byte(&mut tail_b, 0xc3);
check_fixed_inplace(&tail_b, "abc", "XYZ");
let mut tail_end: Bytes = copy_bytes(&tail_b);
rt::push_bytes(&mut tail_end, "abc".as_bytes());
check_fixed_inplace(&tail_end, "abc", "XYZ");
// 6. Multi-chunk streaming via step_stream_chunk for equal-length needles (2B, 3B, 4B, 9B)
//    across small and boundary chunk sizes, plus whole-word boundary carry-over.
let stream_pairs: [(Str, Str); 4] = [(Str::lit("ab"), Str::lit("XY")), (Str::lit("abc"), Str::lit("123")), (Str::lit("abcd"), Str::lit("WXYZ")), (Str::lit("abcdefghi"), Str::lit("987654321"))];
let chunk_sizes: [u64; 5] = [1, 5, 13, 64, 129];
for (needle, repl) in stream_pairs.iter() {
let m: u64 = needle.len() as u64;
let mut src: Bytes = fill_bytes(280, b'.');
put_bytes_at(&mut src, 0, needle.as_bytes());
put_bytes_at(&mut src, m, needle.as_bytes());
put_bytes_at(&mut src, 63, needle.as_bytes());
put_bytes_at(&mut src, 128, needle.as_bytes());
put_bytes_at(&mut src, 280 - m, needle.as_bytes());
let (want, want_cnt, _) = ref_replace_fixed(&src, needle.as_bytes(), repl.as_bytes(), 280 - m + 1, 280);
let eng: Engine = make_fixed(rt::owned(&needle), rt::owned(&repl), false);
for &csz in chunk_sizes.iter() {
let mut in_buf: Bytes = Bytes::new();
let mut out_buf: Bytes = Bytes::new();
let mut got: Bytes = Bytes::new();
let mut hits: Vec<u64> = Vec::new();
let mut pw: Option<heme_regex::PikeWork> = None;
let mut sc: ReplaceScratch = ReplaceScratch::for_engine(&eng);
let mut prev_word: bool = false;
let mut off: u64 = 0;
let mut tot: u64 = 0;
while off < src.len() as u64 {
let end: u64 = if off + csz <= src.len() as u64 {
off + csz
} else {
src.len() as u64
};
rt::push_bytes(&mut in_buf, &(&src)[off as usize..end as usize]);
off = end;
let r: StreamRes = step_stream_chunk(&eng, &mut in_buf, false, 0, 0, &mut prev_word, &mut hits, &mut pw, &mut sc, &mut out_buf);
assert!(!r.used_out);
if r.consumed > 0 {
rt::push_bytes(&mut got, &(&in_buf)[..r.consumed as usize]);
in_buf.drain(..r.consumed as usize);
}
tot += r.count;
}
let rf: StreamRes = step_stream_chunk(&eng, &mut in_buf, true, 0, 0, &mut prev_word, &mut hits, &mut pw, &mut sc, &mut out_buf);
assert!(!rf.used_out);
if rf.consumed > 0 {
rt::push_bytes(&mut got, &(&in_buf)[..rf.consumed as usize]);
}
tot += rf.count;
assert!(tot == want_cnt && &got == &want);
}
}
// Whole-word equal-length chunk carry-over across flush boundary (including incoming prev_word).
let ww_eng: Engine = make_fixed(Str::lit("foo"), Str::lit("BAR"), true);
let mut ww_in: Bytes = make_bytes("foo    ");
let mut ww_out: Bytes = Bytes::new();
let mut ww_got: Bytes = Bytes::new();
let mut ww_hits: Vec<u64> = Vec::new();
let mut ww_pw: Option<heme_regex::PikeWork> = None;
let mut ww_sc: ReplaceScratch = ReplaceScratch::for_engine(&ww_eng);
let mut ww_prev: bool = false;
let r1: StreamRes = step_stream_chunk(&ww_eng, &mut ww_in, false, 0, 0, &mut ww_prev, &mut ww_hits, &mut ww_pw, &mut ww_sc, &mut ww_out);
assert!(r1.consumed == 3 && ww_prev);
rt::push_bytes(&mut ww_got, &(&ww_in)[..r1.consumed as usize]);
ww_in.drain(..r1.consumed as usize);
rt::push_bytes(&mut ww_in, "foobar foo".as_bytes());
let r2: StreamRes = step_stream_chunk(&ww_eng, &mut ww_in, true, 0, 0, &mut ww_prev, &mut ww_hits, &mut ww_pw, &mut ww_sc, &mut ww_out);
rt::push_bytes(&mut ww_got, &(&ww_in)[..r2.consumed as usize]);
assert!(r1.count + r2.count == 2 && bytes_str(&ww_got) == "BAR    foobar BAR");
let mut ww_carry: Bytes = make_bytes("foo foo");
let mut carry_prev: bool = true;
let rc: StreamRes = step_stream_chunk(&ww_eng, &mut ww_carry, true, 0, 0, &mut carry_prev, &mut ww_hits, &mut ww_pw, &mut ww_sc, &mut ww_out);
assert!(rc.count == 1 && bytes_str(&ww_carry) == "foo BAR");
// 7. try_patch_in_place dispatch for PivotPair (swap vs non-swap) and ClassRange.
let e_piv: Engine = compile_engine("([a-z]+)=([0-9]+)", "$1:$2", false, Flags { ignore_case: false, whole_word: false, multiline: true, dot_all: false })?;
let mut pb: Bytes = make_bytes("k=42 m=7");
let Some(pc) = try_patch_in_place(&e_piv, &mut pb, 0) else {
assert!(false);
return Ok(());
};
assert!(pc == 2 && bytes_str(&pb) == "k:42 m:7");
let e_piv_grow: Engine = compile_engine("([a-z]+)=([0-9]+)", "$1==$2", false, Flags { ignore_case: false, whole_word: false, multiline: true, dot_all: false })?;
assert!(matches!(try_patch_in_place(&e_piv_grow, &mut pb, 0), None));
let e_cls: Engine = compile_engine("[0-9]+", "N", false, Flags { ignore_case: false, whole_word: false, multiline: true, dot_all: false })?;
assert!(matches!(try_patch_in_place(&e_cls, &mut pb, 0), None));
Ok(())
});
}

/// `engine` over `input` arriving as two reads split at `cut`: the output and the replacement count.
pub(crate) fn replace_in_two_reads(engine: &Engine, input: &[u8], cut: u64) -> (Bytes, u64) {
let mut scratch = ReplaceScratch::for_engine(engine);
let mut hits: Vec<u64> = Vec::new();
let mut pike: Option<heme_regex::PikeWork> = None;
let mut prev_word = false;
let mut pending = copy_bytes(&input[..cut as usize]);
let mut step_out = Bytes::new();
let mut out = Bytes::new();
let mut count: u64 = 0;
for &eof in [false, true].iter() {
if eof {
rt::push_bytes(&mut pending, &input[cut as usize..input.len()]);
}
let step = step_stream_chunk(engine, &mut pending, eof, 0, 0, &mut prev_word, &mut hits, &mut pike, &mut scratch, &mut step_out);
rt::push_bytes(&mut out, if step.used_out {
&(&step_out)[..step.out_len as usize]
} else {
&(&pending)[..step.consumed as usize]
});
count += step.count;
pending.drain(..step.consumed as usize);
}
(out, count)
}

#[test]
fn whole_word_literals_match_the_regex_engine_on_every_short_byte_string_whole_or_in_two_reads() {
rt::testing::check(|| {
// Up to four pieces, with or without an earlier match, put a letter, a space or a broken UTF-8
// character next to each word. The stray bytes end a two-byte letter after `\xc3` and a four-byte
// one after `\xf0\x9d\x90`, and four of them in a row are more than `\b` looks back over.
// A one-letter word has a search of its own. Longer ones use a wider scan while there are 128
// places left to look, and three pieces are plenty to check that.
let padding: Str = rt::text::repeat(" ", 128);
let words: Vec<(Str, Str, bool)> = vec![(Str::lit("f-o"), Str::lit("f-o"), false), (Str::lit("f-o"), Str::lit("F-o"), true), (Str::lit("f"), Str::lit("f"), false), (Str::lit("f"), Str::lit("F"), true)];
for (word, typed, ignore_case) in words.iter() {
let pieces: [&[u8]; 7] = [typed.as_bytes(), &b"a"[..], &b" "[..], &b"\xc3"[..], &b"\xf0\x9d\x90"[..], &b"\x80"[..], &b"\xbf\xbf"[..]];
for &repl in ["...", "."].iter() {
let truth = compile_engine(&rt::text(&[&"\\b(?:", &word, &")\\b"]), repl, false, Flags { ignore_case: *ignore_case, whole_word: false, multiline: true, dot_all: false })?;
let fast = compile_engine(word, repl, true, Flags { whole_word: true, ignore_case: *ignore_case, multiline: true, dot_all: false })?;
assert!(matches!(truth, Engine::Regex { .. }));
assert!((if *ignore_case {
matches!(fast, Engine::FixedCi { .. })
} else {
matches!(fast, Engine::Fixed { .. })
}));
for earlier in [Str::new(), rt::text(&[&word, &" "])].iter() {
let mut of_length: u64 = 1;
for n in 0..5u64 {
for code in 0..of_length {
let mut input = make_bytes(earlier);
let mut rest = code;
for _ in 0..n {
rt::push_bytes(&mut input, pieces[(rest % 7) as usize]);
rest /= 7;
}
let want = replace_bytes(&truth, &input, 0, WorkMode::Apply);
let text = if want.count == 0 {
&input[..]
} else {
&want.bytes[..]
};
let got = replace_bytes(&fast, &input, 0, WorkMode::Apply);
assert!(got.count == want.count && &got.bytes == &want.bytes);
assert!((got.count > 0 || got.bytes.is_empty()));
for cut in 0..input.len() as u64 + 1 {
let (out, count) = replace_in_two_reads(&fast, &input, cut);
assert!(count == want.count && &out == text);
}
if n == 4 {
continue;
}
rt::push_bytes(&mut input, padding.as_bytes());
let want_padded = replace_bytes(&truth, &input, 0, WorkMode::Apply);
let padded = replace_bytes(&fast, &input, 0, WorkMode::Apply);
assert!(padded.count == want_padded.count && &padded.bytes == &want_padded.bytes);
}
of_length *= 7;
}
}
}
}
// The other ways to ask for a whole word reach the same engine.
assert!(matches!(compile_engine("foo", "X", false, Flags { whole_word: true, ignore_case: false, multiline: true, dot_all: false })?, Engine::Fixed { whole_word: true, .. }));
assert!(matches!(compile_engine("foo", "X", false, Flags { whole_word: true, ignore_case: true, multiline: true, dot_all: false })?, Engine::FixedCi { whole_word: true, .. }));
assert!(matches!(compile_engine("\\bfoo\\b", "X", false, Flags { ignore_case: false, whole_word: false, multiline: true, dot_all: false })?, Engine::Fixed { whole_word: true, .. }));
assert!(matches!(compile_engine("\\bfoo\\b", "X", false, Flags { ignore_case: true, whole_word: false, multiline: true, dot_all: false })?, Engine::FixedCi { whole_word: true, .. }));
Ok(())
});
}
