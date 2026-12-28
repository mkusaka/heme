//! `apps/blood-sd/pivot_tests.blood`.
use crate::*;
#[allow(unused_imports)]
use crate::tests_class::*;
#[allow(unused_imports)]
use crate::tests_cli_path_fidelity::*;
#[allow(unused_imports)]
use crate::tests_literal::*;
#[allow(unused_imports)]
use crate::tests_preview::*;
#[allow(unused_imports)]
use crate::tests_regex::*;
#[allow(unused_imports)]
use crate::tests_sd::*;
#[allow(unused_imports)]
use crate::tests_stream::*;

#[test]
fn pivotpair_fast_path_handles_disjoint_overlapping_swap_preview_limits_and_fallbacks() {
rt::testing::check(|| {
assert!(matches!(compile_engine("([a-z]+)=([0-9]+)", "$1:$2", false, Flags { ignore_case: false, whole_word: false, multiline: true, dot_all: false })?, Engine::PivotPair { .. }));
assert!(matches!(compile_engine("([a-z]+)=([0-9]+)", "$2=$1", false, Flags { ignore_case: false, whole_word: false, multiline: true, dot_all: false })?, Engine::PivotPair { .. }));
assert!(matches!(compile_engine("([a-z=]+)=([0-9]+)", "$1:$2", false, Flags { ignore_case: false, whole_word: false, multiline: true, dot_all: false })?, Engine::RegexCap { .. }));
assert!(matches!(compile_engine("([a-z]+)=([0-9]+)", "$1:$2", false, Flags { ignore_case: true, whole_word: false, multiline: true, dot_all: false })?, Engine::RegexCap { .. }));
assert!(matches!(compile_engine("([a-z]+)=([0-9]+)", "$1:$2", false, Flags { whole_word: true, ignore_case: false, multiline: true, dot_all: false })?, Engine::RegexCap { .. }));
assert!(rejects_template("([a-z]+)=([0-9]+)", "$3"));
assert!(matches!(compile_engine("([a-z]+)=([0-9]+)", "$01", false, Flags { ignore_case: false, whole_word: false, multiline: true, dot_all: false })?, Engine::RegexCap { .. }));
// Disjoint swap_byte & non-matching pivots.
let (s1, c1) = run_str("([a-z]+)=([0-9]+)", "$1:$2", "=1 a= a=1 ab=12 == a==1 a=1=b=2", false, Flags { ignore_case: false, whole_word: false, multiline: true, dot_all: false }, 0)?;
assert!(c1 == 4 && s1 == "=1 a= a:1 ab:12 == a==1 a:1=b:2");
let (s_no, c_no) = run_str("([a-z]+)=([0-9]+)", "$1:$2", "= == a= =1 A=1", false, Flags { ignore_case: false, whole_word: false, multiline: true, dot_all: false }, 0)?;
assert!(c_no == 0 && s_no == "= == a= =1 A=1");
// Overlapping classes respect leftmost-first greedy floor.
let (s2, c2) = run_str("([a-z]+)=([a-z]+)", "$1:$2", "a=b=c=d x=y", false, Flags { ignore_case: false, whole_word: false, multiline: true, dot_all: false }, 0)?;
assert!(c2 == 3 && s2 == "a:b=c:d x:y");
let (s3, c3) = run_str("([a-z]+)=([a-z0-9]+)", "$1:$2", "a=1b=2 c=d3", false, Flags { ignore_case: false, whole_word: false, multiline: true, dot_all: false }, 0)?;
assert!(c3 == 2 && s3 == "a:1b=2 c:d3");
// General template expansion, cap, and preview.
let (s4, c4) = run_str("([a-z]+)=([0-9]+)", "$2=${1}:$$:[$0]", "k=9", false, Flags { ignore_case: false, whole_word: false, multiline: true, dot_all: false }, 0)?;
assert!(c4 == 1 && s4 == "9=k:$:[k=9]");
let (s5, c5) = run_str("([a-z]+)=([0-9]+)", "$1:$2", "a=1 b=2 c=3", false, Flags { ignore_case: false, whole_word: false, multiline: true, dot_all: false }, 2)?;
assert!(c5 == 2 && s5 == "a:1 b:2 c=3");
let eng: Engine = compile_engine("([a-z]+)=([0-9]+)", "$2=$1", false, Flags { ignore_case: false, whole_word: false, multiline: true, dot_all: false })?;
let ReplaceOut { spans, caps, count, .. } = replace_bytes(&eng, b"k=42\n", 0, WorkMode::Preview);
assert_eq!(count, 1);
let mut diff_b: Bytes = Bytes::new();
append_preview(&mut diff_b, "p.txt", b"k=42\n", &spans, &caps, &eng);
assert!(bytes_str(&diff_b).contains("-k=42\n+42=k\n"));
Ok(())
});
}

pub(crate) fn ref_replace_pivot(src: &[u8], l_lo: u64, l_hi: u64, pivot: u8, r_lo: u64, r_hi: u64, parts: &Vec<CapPart>, max_repl: u64) -> (Bytes, u64) {
let mut out: Bytes = Bytes::new();
let n: u64 = src.len() as u64;
if n < 3 {
rt::push_bytes(&mut out, src);
return (out, 0);
}
let mut emit_pos: u64 = 0;
let mut floor: u64 = 0;
let mut cnt: u64 = 0;
let mut p: u64 = 1;
while p + 1 < n && (max_repl == 0 || cnt < max_repl) {
if src[p as usize] == pivot && p > floor && ascii_bits_has(l_lo, l_hi, src[(p - 1) as usize]) && ascii_bits_has(r_lo, r_hi, src[(p + 1) as usize]) {
let mut lo: u64 = p - 1;
while lo > floor && ascii_bits_has(l_lo, l_hi, src[(lo - 1) as usize]) {
lo = lo - 1;
}
let mut hi: u64 = p + 2;
while hi < n && ascii_bits_has(r_lo, r_hi, src[hi as usize]) {
hi = hi + 1;
}
rt::push_bytes(&mut out, &src[emit_pos as usize..lo as usize]);
push_pivot_parts(&mut out, parts, src, lo, p, hi);
emit_pos = hi;
floor = hi;
cnt = cnt + 1;
p = hi;
} else {
p = p + 1;
}
}
rt::push_bytes(&mut out, &src[emit_pos as usize..n as usize]);
(out, cnt)
}

pub(crate) fn check_pivot_swap(src: &[u8], pat: &str, rb: u8, max_repl: u64) -> Result<(), SdError> {
let rb_s: Str = bytes_str(&vec![rb]);
let repl_str: Str = rt::text(&[&"${1}", &rb_s, &"${2}"]);
let eng: Engine = compile_engine(pat, &repl_str, false, Flags { ignore_case: false, whole_word: false, multiline: true, dot_all: false })?;
if let Engine::PivotPair { l_lo, l_hi, r_lo, r_hi, pivot, swap_byte: Some(got_rb), parts } = &eng {
assert_eq!(*got_rb, rb);
let (want, want_cnt) = ref_replace_pivot(src, *l_lo, *l_hi, *pivot, *r_lo, *r_hi, parts, max_repl);
let mut work: Bytes = copy_bytes(src);
let cnt: u64 = { let limit = work.len() as u64; patch_pivot_byte_in_place(&mut work, limit, *l_lo, *l_hi, *pivot, *r_lo, *r_hi, rb, max_repl) };
assert_eq!(cnt, want_cnt);
assert!(&work == &want);
// Also cross-check against full Engine.RegexCap via `(?:)` prefix.
let ref_eng: Engine = compile_engine(&rt::text(&[&"(?:)", &pat]), &repl_str, false, Flags { ignore_case: false, whole_word: false, multiline: true, dot_all: false })?;
assert!(matches!(ref_eng, Engine::RegexCap { .. }));
let ref_out: ReplaceOut = replace_bytes(&ref_eng, src, max_repl, WorkMode::Apply);
assert_eq!(cnt, ref_out.count);
if cnt > 0 {
assert!(&work == &ref_out.bytes);
};
Ok(())
} else {
assert!(false);
Ok(())
}
}

#[test]
fn patch_pivot_byte_in_place_matches_scalar_and_regex_oracles_across_boundaries_overlaps_limits_and_utf_8() {
rt::testing::check(|| {
let lens: [u64; 15] = [0, 1, 2, 3, 63, 64, 65, 66, 127, 128, 129, 192, 255, 256, 257];
for &n in lens.iter() {
let mut b: Bytes = fill_bytes(n, b' ');
if n >= 3 {
put_bytes_at(&mut b, 0, b"a=1");
}
if n >= 67 {
put_bytes_at(&mut b, 62, b"x=9");
}
if n >= 68 {
put_bytes_at(&mut b, 65, b"a=b=c");
}
if n >= 132 {
put_bytes_at(&mut b, 126, b"k=7");
}
if n >= 200 {
put_bytes_at(&mut b, 190, b"a=1b=2");
}
if n >= 6 {
put_bytes_at(&mut b, n - 3, b"z=0");
}
check_pivot_swap(&b, "([a-z]+)=([0-9]+)", b':', 0)?;
check_pivot_swap(&b, "([a-z]+)=([0-9]+)", b'=', 0)?;
check_pivot_swap(&b, "([a-z]+)=([0-9]+)", b'a', 0)?;
check_pivot_swap(&b, "([a-z]+)=([0-9]+)", b'0', 0)?;
check_pivot_swap(&b, "([a-z]+)=([0-9]+)", b':', 2)?;
check_pivot_swap(&b, "([a-z]+)=([a-z]+)", b':', 0)?;
check_pivot_swap(&b, "([a-z]+)=([a-z]+)", b':', 1)?;
check_pivot_swap(&b, "([a-z]+)=([a-z0-9]+)", b':', 0)?;
check_pivot_swap(&b, "([a-z0-9]+)=([0-9]+)", b':', 0)?;
}
// Pivot at 0, pivot at limit-1, UTF-8/invalid UTF-8 neighbors, and overlapping greedy run crossing 64B boundary.
let mut ov: Bytes = fill_bytes(140, b' ');
put_bytes_at(&mut ov, 0, b"=1 a= == a==1 ");
put_bytes_at(&mut ov, 59, b"a=");
for i in 61u64..70 {
put_bytes_at(&mut ov, i, b"b");
}
put_bytes_at(&mut ov, 70, b"=c"); // must be skipped: floor == 70 from p=60
put_bytes_at(&mut ov, 74, "é=1 a=é".as_bytes()); // UTF-8 non-ASCII around pivot
put_bytes_at(&mut ov, 100, &[0xff, b'=', b'1', b' ', b'a', b'=', 0x80]);
put_bytes_at(&mut ov, 139, b"=");
check_pivot_swap(&ov, "([a-z]+)=([a-z]+)", b':', 0)?;
check_pivot_swap(&ov, "([a-z]+)=([0-9]+)", b':', 0)?;
check_pivot_swap(&ov, "([a-z]+)=([a-z]+)", b':', 3)?;
// limit < len must leave bytes >= limit untouched; limit > len returns 0 safely.
let eng: Engine = compile_engine("([a-z]+)=([0-9]+)", "$1:$2", false, Flags { ignore_case: false, whole_word: false, multiline: true, dot_all: false })?;
if let Engine::PivotPair { l_lo, l_hi, r_lo, r_hi, pivot, swap_byte: Some(rb), .. } = &eng {
let mut sub: Bytes = make_bytes("a=1 b=2 c=3");
assert_eq!(patch_pivot_byte_in_place(&mut sub, 4, *l_lo, *l_hi, *pivot, *r_lo, *r_hi, *rb, 0), 1);
assert_eq!(&*bytes_str(&sub), "a:1 b=2 c=3");
assert_eq!(patch_pivot_byte_in_place(&mut sub, 99, *l_lo, *l_hi, *pivot, *r_lo, *r_hi, *rb, 0), 0);
assert_eq!(&*bytes_str(&sub), "a:1 b=2 c=3");
} else {
assert!(false);
}
// Small file CLI path hits process_target's in-place PivotPair branch.
{
let _layer_7 = rt::sys::SystemEnv::provide();
let _layer_8 = rt::sys::SystemFs::provide();
let _layer_9 = rt::sys::stdio::Null::provide();

let dir: Str = make_scratch("pivot_ip")?;
let end_6__ = 'defer_6: {
let fp: Str = rt::text(&[&dir, &"/kv.txt"]);
match write_raw(&fp, b"a=1 b=2 c=3\n") { Ok(v) => v, Err(e) => break 'defer_6 Err(e.into()) };
let (code, _, err) = run_cap(&vec![Str::lit("([a-z]+)=([0-9]+)"), Str::lit("$1:$2"), fp.clone()], b"");
assert!(code == 0 && err == "");
assert_eq!(&*bytes_str(&(match read_raw(&fp) { Ok(v) => v, Err(e) => break 'defer_6 Err(e.into()) })), "a:1 b:2 c:3\n");
Ok(())
};
let _ = rt::sys::fs::remove_tree(&dir);
end_6__
}
});
}

#[test]
fn fast_pivot_replace_dst_64b_loop_matches_scalar_and_regex_oracles_for_swap_shrink_expand_and_long_spans() {
rt::testing::check(|| {
let long_lit: Str = Str::lit("----0123456789abcdef0123456789abcdef----");
let repls: [Str; 6] = [Str::lit("$2=$1"), Str::lit("$1$2"), Str::lit("$1"), Str::lit("[$0:$1]"), Str::lit("$1$1:$2$2"), rt::text(&[&"$1", &long_lit, &"$2"])];
let lens: [u64; 10] = [0, 3, 63, 64, 65, 127, 128, 129, 255, 257];
for &n in lens.iter() {
let mut b: Bytes = fill_bytes(n, b' ');
if n >= 3 {
put_bytes_at(&mut b, 0, b"a=1");
}
if n >= 68 {
put_bytes_at(&mut b, 63, b"k=9");
}
if n >= 132 {
put_bytes_at(&mut b, 126, b"ab=12");
}
if n >= 160 {
put_bytes_at(&mut b, 140, &[0xc3, 0xa9, b'=', b'5', b' ', b'x', b'=', 0xff]);
}
if n >= 6 {
put_bytes_at(&mut b, n - 3, b"z=0");
}
for repl in repls.iter() {
let eng: Engine = compile_engine("([a-z]+)=([0-9]+)", repl, false, Flags { ignore_case: false, whole_word: false, multiline: true, dot_all: false })?;
if let Engine::PivotPair { l_lo, l_hi, r_lo, r_hi, pivot, parts, .. } = &eng {
let (want, want_cnt) = ref_replace_pivot(&b, *l_lo, *l_hi, *pivot, *r_lo, *r_hi, parts, 0);
let mut out: Bytes = make_bytes("KEEP");
let cnt: u64 = replace_pivot_into(&b, *l_lo, *l_hi, *pivot, *r_lo, *r_hi, parts, 0, &mut out);
assert_eq!(cnt, want_cnt);
if want_cnt == 0 {
assert_eq!(&*bytes_str(&out), "KEEP");
} else {
assert!(&out == &want);
}
} else {
assert!(false);
}
}
}
// Also test empty parts vector directly on replace_pivot_into (deleting matches across 64B boundary).
let e_base: Engine = compile_engine("([a-z]+)=([0-9]+)", "$1:$2", false, Flags { ignore_case: false, whole_word: false, multiline: true, dot_all: false })?;
if let Engine::PivotPair { l_lo, l_hi, r_lo, r_hi, pivot, .. } = &e_base {
let mut del_in: Bytes = fill_bytes(140, b' ');
put_bytes_at(&mut del_in, 0, b"a=1");
put_bytes_at(&mut del_in, 63, b"b=2");
put_bytes_at(&mut del_in, 130, b"c=3");
let empty_parts: Vec<CapPart> = Vec::new();
let mut del_out: Bytes = Bytes::new();
let (want_del, want_dc) = ref_replace_pivot(&del_in, *l_lo, *l_hi, *pivot, *r_lo, *r_hi, &empty_parts, 0);
let dc: u64 = replace_pivot_into(&del_in, *l_lo, *l_hi, *pivot, *r_lo, *r_hi, &empty_parts, 0, &mut del_out);
assert!(dc == 3 && dc == want_dc && &del_out == &want_del);
} else {
assert!(false);
}
// Long (>32B) capture spans and overlapping classes across 64B boundary.
let mut big: Bytes = Bytes::with_capacity(200);
for _i in 0u64..40 {
rt::push_byte(&mut big, b'a');
}
rt::push_byte(&mut big, b'=');
for _i in 0u64..40 {
rt::push_byte(&mut big, b'b');
}
rt::push_bytes(&mut big, "=tail x=y=z".as_bytes());
let e_ov: Engine = compile_engine("([a-z]+)=([a-z]+)", "$2:$1", false, Flags { ignore_case: false, whole_word: false, multiline: true, dot_all: false })?;
let e_ref: Engine = compile_engine("(?:)([a-z]+)=([a-z]+)", "$2:$1", false, Flags { ignore_case: false, whole_word: false, multiline: true, dot_all: false })?;
let r_ov: ReplaceOut = replace_bytes(&e_ov, &big, 0, WorkMode::Apply);
let r_ref: ReplaceOut = replace_bytes(&e_ref, &big, 0, WorkMode::Apply);
assert!(r_ov.count == r_ref.count && &r_ov.bytes == &r_ref.bytes);
Ok(())
});
}
