//! `apps/bgrep/alt_perf_tests.blood`.
use crate::*;
#[allow(unused_imports)]
use crate::tests_binary::*;
#[allow(unused_imports)]
use crate::tests_cli_path_fidelity::*;
#[allow(unused_imports)]
use crate::tests_compression::*;
#[allow(unused_imports)]
use crate::tests_count_simd::*;
#[allow(unused_imports)]
use crate::tests_fragments::*;
#[allow(unused_imports)]
use crate::tests_glob_not::*;
#[allow(unused_imports)]
use crate::tests_l1_bgrep_fast::*;
#[allow(unused_imports)]
use crate::tests_matching::*;
#[allow(unused_imports)]
use crate::tests_output::*;
#[allow(unused_imports)]
use crate::tests_parallel::*;
#[allow(unused_imports)]
use crate::tests_test_helpers::*;
#[allow(unused_imports)]
use crate::tests_types::*;
#[allow(unused_imports)]
use crate::tests_walk::*;
#[allow(unused_imports)]
use crate::tests_expanded_parallel::*;

pub(crate) fn w7_bytes(xs: &[u8]) -> Vec<u8> {
let mut v: Vec<u8> = Vec::with_capacity(xs.len());
for i in 0u64..xs.len() as u64 {
v.push(xs[i as usize]);
}
v
}

pub(crate) fn w7_naive_alt_all(data: &[u8], needles: &Vec<Vec<u8>>, fold: bool, word: bool) -> Vec<(u64, u64)> {
let mut out: Vec<(u64, u64)> = Vec::new();
let mut p: u64 = 0;
while p < data.len() as u64 {
let mut matched: bool = false;
for i in 0u64..needles.len() as u64 {
let h = &needles[i as usize];
if h.is_empty() || p + h.len() as u64 > data.len() as u64 {
continue;
}
let eq: bool = if fold {
fold_holds(data, p, h)
} else {
lit_holds(data, p, h)
};
if eq && (!word || word_ok(data, p, p + h.len() as u64)) {
out.push((p, p + h.len() as u64));
p += h.len() as u64;
matched = true;
break;
}
}
if !matched {
p += 1;
}
}
out
}

pub(crate) fn w7_plan_alt_all(data: &[u8], plan: &AltPlan, fold: bool, word: bool) -> Vec<(u64, u64)> {
let mut out: Vec<(u64, u64)> = Vec::new();
let mut p: u64 = 0;
let mut mode: u8 = 0;
let mut fp: u64 = 0;
let flags: MatchFlags = MatchFlags { fold, word, spans: true, crlf: false, pike_spans: false, ascii_fold: false, anchor_hit: u64::MAX };
let mut sink: CollectSink = CollectSink::new();
drive_alternation_plan(data, plan, flags, None, &mut sink);
// Verify `alt_next_dispatch` non-overlapping spans against `CollectSink` matched line count and naive.
while p < data.len() as u64 {
let found: Option<Submatch> = if plan.each {
let mut cached: Vec<u64> = vec![NO_POS; plan.needles.len()];
alt_next_each(data, p, &plan.needles, &mut cached, fold, word)
} else {
alt_next_dispatch(data, p, plan, word, &mut mode, &mut fp)
};
match found {
None => break,
Some(sm) => {
out.push((sm.start, sm.end));
p = sm.end;
},
}
}
let mut cs: CountSink = CountSink { count: 0 };
drive_alternation_plan(data, plan, MatchFlags { fold, word, spans: false, crlf: false, pike_spans: false, ascii_fold: false, anchor_hit: u64::MAX }, None, &mut cs);
assert_eq!(cs.count, sink.lines.len() as u64);
w7_assert_spans_eq(&w7_collect_sink_spans(&sink), &out);
out
}

pub(crate) fn w7_collect_sink_spans(sink: &CollectSink) -> Vec<(u64, u64)> {
let mut out: Vec<(u64, u64)> = Vec::new();
for ln in sink.lines.iter() {
for &m in ln.matches.iter() {
out.push((ln.start + m.start, ln.start + m.end));
}
}
out
}

pub(crate) fn w7_assert_spans_eq(got: &Vec<(u64, u64)>, want: &Vec<(u64, u64)>) {
assert_eq!(got.len() as u64, want.len() as u64);
for i in 0u64..want.len() as u64 {
assert!(got[i as usize].0 == want[i as usize].0 && got[i as usize].1 == want[i as usize].1);
}
}

pub(crate) fn w7_check_alt_lines_parity(data: &[u8], needles: &Vec<Vec<u8>>, fold: bool, word: bool) {
let plan: AltPlan = AltPlan::build(needles, fold);
let want: Vec<(u64, u64)> = w7_naive_alt_all(data, needles, fold, word);
let got: Vec<(u64, u64)> = w7_plan_alt_all(data, &plan, fold, word);
w7_assert_spans_eq(&got, &want);
// Count distinct lines holding at least one match in `want`.
let mut want_lines: u64 = 0;
let mut last_nl: u64 = u64::MAX;
for i in 0u64..want.len() as u64 {
let s: u64 = want[i as usize].0;
let lb: u64 = if s == 0 {
0
} else {
line_begin(data, s)
};
if lb != last_nl {
want_lines += 1;
last_nl = lb;
}
}
let mut cs: CountSink = CountSink { count: 0 };
drive_alternation_plan(data, &plan, MatchFlags { fold, word, spans: false, crlf: false, pike_spans: false, ascii_fold: false, anchor_hit: u64::MAX }, None, &mut cs);
assert_eq!(cs.count, want_lines);
}

pub(crate) fn w7_huge_search(path: &str, args: &[Str], threads: u64) -> Result<(FileHit, Bytes), rt::OneOf4<Errno, Fault, NotFound, heme_regex::Refused>> {
let mut opts: Options = t_opts(args).map_err(rt::OneOf4::B)?;
opts.threads = threads;
let e: Engine = Engine::new(&opts).map_err(rt::OneOf4::D)?;
let color: bool = matches!(opts.color, ColorMode::Always);
let shape: Shape = file_shape(&opts);
let mut carry: Bytes = Bytes::new();
let load: Load = read_lean(path.as_bytes(), &mut carry, ReadPolicy { binary: BinaryScan::Check, encoding: Encoding::Auto, known_size: None, expect_reg: false });
let mut sink: Bytes = Bytes::new();
let mut ctx: Ctx = Ctx::new(opts.before, opts.after);
let paint: Paint = make_paint(path.as_bytes(), &opts, color, shape);
match load {
Load::Huge { fd, size } => {
let hit: FileHit = search_huge(path.as_bytes(), &opts, &e, fd, size, PathOrigin::Walked, &mut carry, &mut sink, &mut ctx, &paint, shape, SinkMode::Buffer).map_err(|e| match e { rt::OneOf2::A(e) => rt::OneOf4::A(e), rt::OneOf2::B(e) => rt::OneOf4::C(e) })?;
Ok((hit, sink))
},
Load::HugeBom { fd, .. } => {
rt::os::close_quiet(fd);
Err(rt::OneOf4::C(NotFound {  }))
},
Load::Binary { .. } | Load::Whole | Load::Failed(..) => Err(rt::OneOf4::C(NotFound {  })),
}
}

pub(crate) fn w7_bytes_eq(a: &Bytes, b: &Bytes) -> bool {
a == b
}

#[test]
fn w7_push_u64_sep_direct_and_push_u64_direct_cover_boundaries_prefixes_and_spare_caps() {
rt::testing::check(|| {
let vals: &[u64] = &[0, 1, 9, 10, 99, 100, 9_999_999, 10_000_000, 99_999_999, 100_000_000, 1_234_567_890, u64::MAX];
let seps: &[u8] = &[b":"[0], b"-"[0], 0, b"\t"[0]];
for vi in 0u64..vals.len() as u64 {
let x: u64 = vals[vi as usize];
let mut expected: Bytes = Bytes::new();
rt::bytes::bytes_::push_u64(&mut expected, x);
// Without separator (both helpers), across tiny initial capacities exercising growth and truncate.
for cap in 0u64..=12 {
let mut a: Bytes = Bytes::with_capacity(cap as usize);
rt::push_bytes(&mut a, b"pre|");
push_u64_sep_direct(&mut a, x, b":"[0], false);
let mut b: Bytes = Bytes::with_capacity(cap as usize);
rt::push_bytes(&mut b, b"pre|");
push_u64_direct(&mut b, x);
let mut want: Bytes = Bytes::new();
rt::push_bytes(&mut want, b"pre|");
rt::push_bytes(&mut want, &expected);
assert!(w7_bytes_eq(&a, &want));
assert!(w7_bytes_eq(&b, &want));
}
// With single-byte separator including NUL.
for si in 0u64..seps.len() as u64 {
let sep: u8 = seps[si as usize];
let mut got: Bytes = Bytes::new();
rt::push_byte(&mut got, b"["[0]);
push_u64_sep_direct(&mut got, x, sep, true);
let mut want: Bytes = Bytes::new();
rt::push_byte(&mut want, b"["[0]);
rt::push_bytes(&mut want, &expected);
rt::push_byte(&mut want, sep);
assert!(w7_bytes_eq(&got, &want));
}
}
// Single-file human emission with and without -n and with/without trailing newline.
let opts_n: Options = t_opts(&[Str::lit("-H"), Str::lit("-n"), Str::lit("hit")])?;
let eng_n: Engine = Engine::new(&opts_n)?;
let (hn, on) = scan_human_block(b"no\nhit1\nno\nhit2", b"f", 10, &opts_n, &eng_n, None, Bytes::new())?;
assert!(hn.matched_lines == 2 && &on == b"f:11:hit1\nf:13:hit2\n");
let opts_p: Options = t_opts(&[Str::lit("-I"), Str::lit("-N"), Str::lit("hit")])?;
let eng_p: Engine = Engine::new(&opts_p)?;
let (hp, op) = scan_human_block(b"no\nhit1\nhit2", b"f", 1, &opts_p, &eng_p, Some(1), Bytes::new())?;
assert!(hp.matched_lines == 1 && &op == b"hit1\n");
Ok(())
});
}

#[test]
fn w7_alternation_parity_for_2_3_4_5_8_needles_short_haystacks_simd_seams_i_w_overlaps_non_ascii() {
rt::testing::check(|| {
let sets: Vec<Vec<Vec<u8>>> = vec![vec![w7_bytes(b"fn "), w7_bytes(b"struct ")], vec![w7_bytes(b"fn "), w7_bytes(b"struct "), w7_bytes(b"enum ")], vec![w7_bytes(b"fn "), w7_bytes(b"type "), w7_bytes(b"struct "), w7_bytes(b"enum ")], vec![w7_bytes(b"if "), w7_bytes(b"for "), w7_bytes(b"while "), w7_bytes(b"match ")], vec![w7_bytes(b"const "), w7_bytes(b"static "), w7_bytes(b"pub "), w7_bytes(b"priv ")], vec![w7_bytes(b"if"), w7_bytes(b"fn"), w7_bytes(b"do"), w7_bytes(b"in")], vec![w7_bytes(b"foo"), w7_bytes(b"foobar"), w7_bytes(b"baz"), w7_bytes(b"qux")], vec![w7_bytes(b"fn "), w7_bytes(b"fn "), w7_bytes(b"type "), w7_bytes(b"type ")], vec![w7_bytes(b"std_aaa"), w7_bytes(b"std_bbb"), w7_bytes(b"std_ccc"), w7_bytes(b"std_ddd")], vec![w7_bytes(b""), w7_bytes(b"fn "), w7_bytes(b"type "), w7_bytes(b"struct "), w7_bytes(b"enum ")], vec![w7_bytes(b"fn "), w7_bytes(b"type "), w7_bytes(b"struct "), w7_bytes(b"enum "), w7_bytes(b"trait ")], vec![w7_bytes(b"fn "), w7_bytes(b"type "), w7_bytes(b"struct "), w7_bytes(b"enum "), w7_bytes(b"trait "), w7_bytes(b"impl "), w7_bytes(b"const "), w7_bytes(b"let ")]];
// Shared prefix picks trigram offset > 0.
assert!(best_quad_trigram_col(b"std_aaa", b"std_bbb", b"std_ccc", b"std_ddd", 7) > 0);
// Rich haystack containing near-misses (`str`, `typ`, `enu`, `fn_`), matches, and upper-case.
let base_hay: &[u8] = b"str typ enu fn_ FN type struct enum foobar baz std_ccc xif for while match const pub priv trait impl let do in\n";
let mut rich: Bytes = Bytes::new();
for _ in 0u64..4 {
rt::push_bytes(&mut rich, base_hay);
}
rt::push_bytes(&mut rich, b"end-fn ");
for si in 0u64..sets.len() as u64 {
let ns = &sets[si as usize];
w7_check_alt_lines_parity(b"", ns, false, false);
w7_check_alt_lines_parity(b"zzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzz", ns, false, false);
w7_check_alt_lines_parity(&rich, ns, false, false);
w7_check_alt_lines_parity(&rich, ns, true, false);
w7_check_alt_lines_parity(&rich, ns, false, true);
}
// Short haystacks 0..=65 B plus 32B/64B alignr seam placements for 4-needle exact alternation.
let q4: Vec<Vec<u8>> = vec![w7_bytes(b"fn "), w7_bytes(b"type "), w7_bytes(b"struct "), w7_bytes(b"enum ")];
let mut hay: Bytes = Bytes::new();
for n in 0u64..=65 {
hay.clear();
for j in 0u64..n {
rt::push_byte(&mut hay, if j % 5 == 0 {
b"\n"[0]
} else {
b"."[0]
});
}
w7_check_alt_lines_parity(&hay, &q4, false, false);
if n >= 3 {
hay.clear();
for _ in 0u64..(n - 3) {
rt::push_byte(&mut hay, b"."[0]);
}
rt::push_bytes(&mut hay, b"fn ");
w7_check_alt_lines_parity(&hay, &q4, false, false);
}
}
let seam_offs: &[u64] = &[0, 1, 2, 29, 30, 31, 32, 33, 61, 62, 63, 64, 65, 94, 95, 96];
let tail_lens: &[u64] = &[0, 1, 2, 31, 32, 33, 34];
for oi in 0u64..seam_offs.len() as u64 {
for ti in 0u64..tail_lens.len() as u64 {
hay.clear();
for _ in 0u64..seam_offs[oi as usize] {
rt::push_byte(&mut hay, b"."[0]);
}
rt::push_bytes(&mut hay, b"fn ");
for _ in 0u64..tail_lens[ti as usize] {
rt::push_byte(&mut hay, b"."[0]);
}
w7_check_alt_lines_parity(&hay, &q4, false, false);
}
}
// Raw non-ASCII high-bit bytes (0x80..0xff) exercise swizzle nibble masking (no >=16 index).
let raw_ns: Vec<Vec<u8>> = vec![w7_bytes(&[0x80, 0xff, 0xfe]), w7_bytes(&[0xc3, 0xa9, 0x20]), w7_bytes(&[0xf0, 0x9f, 0x94, 0xa5]), w7_bytes(&[0xa1, 0xb2, 0xc3])];
let mut raw_hay: Bytes = Bytes::new();
for _ in 0u64..31 {
rt::push_byte(&mut raw_hay, 0x7f);
}
rt::push_bytes(&mut raw_hay, &[0x80, 0xff, 0xfe]);
for _ in 0u64..28 {
rt::push_byte(&mut raw_hay, 0xee);
}
rt::push_bytes(&mut raw_hay, &[0xf0, 0x9f, 0x94, 0xa5]);
for _ in 0u64..40 {
rt::push_byte(&mut raw_hay, 0x0a);
}
rt::push_bytes(&mut raw_hay, &[0xa1, 0xb2, 0xc3]);
w7_check_alt_lines_parity(&raw_hay, &raw_ns, false, false);
w7_check_alt_lines_parity("café alpha βγδ\n".as_bytes(), &vec!["café".as_bytes().to_vec(), "βγδ".as_bytes().to_vec(), "εζη".as_bytes().to_vec(), "θικ".as_bytes().to_vec()], false, false);
// Guarded limit = 0 and limit = 2 on drive_small_quad.
let qplan: AltPlan = AltPlan::build(&q4, false);
let Some(sq) = qplan.small_quad else {
assert!(false);
return Ok(());
};
let mut c0: CountSink = CountSink { count: 0 };
drive_small_quad(&rich, sq, &qplan, MatchFlags { fold: false, word: false, spans: false, crlf: false, pike_spans: false, ascii_fold: false, anchor_hit: u64::MAX }, Some(0), &mut c0);
assert_eq!(c0.count, 0);
let mut c2: CountSink = CountSink { count: 0 };
drive_small_quad(&rich, sq, &qplan, MatchFlags { fold: false, word: false, spans: false, crlf: false, pike_spans: false, ascii_fold: false, anchor_hit: u64::MAX }, Some(2), &mut c2);
assert_eq!(c2.count, 2);
Ok(())
});
}

#[test]
fn w7_drive_quad_teddy3_covers_trigram_col_0_mixed_high_bit_bytes_exact_spans_and_o_output() {
rt::testing::check(|| {
// 1. Common ASCII prefixes so `!sq.rare_c0`, `common_pair is .None`, and `trigram_col > 0`.
let ns_col: Vec<Vec<u8>> = vec![w7_bytes(b"etadlp"), w7_bytes(b"taeluc"), w7_bytes(b"oanscm"), w7_bytes(b"inrdpf")];
let plan_col: AltPlan = AltPlan::build(&ns_col, false);
assert!(matches!(plan_col.common_pair, None) && plan_col.min_len == 6);
let Some(sq_col) = plan_col.small_quad else {
assert!(false);
return Ok(());
};
assert!(!sq_col.rare_c0);
assert!(best_quad_trigram_col(b"etadlp", b"taeluc", b"oanscm", b"inrdpf", 6) > 0);
let hay_col_s: Str = Str::lit("etadlp..eta...dlp..taeluc oanscm__xetadlpy__................................inrdpf..taeluc\n..................................oanscm..inrdpf!..........................etadlp");
let hay_col: Vec<u8> = hay_col_s.as_bytes().to_vec();
assert!(hay_col.len() as u64 >= plan_col.min_len + 32);
w7_check_alt_lines_parity(&hay_col, &ns_col, false, false);
w7_check_alt_lines_parity(&hay_col, &ns_col, false, true);
let mut qs_col: CollectSink = CollectSink::new();
assert!(drive_quad_teddy3(&hay_col, &plan_col, MatchFlags { fold: false, word: false, spans: true, crlf: false, pike_spans: false, ascii_fold: false, anchor_hit: u64::MAX }, None, &mut qs_col));
w7_assert_spans_eq(&w7_collect_sink_spans(&qs_col), &w7_naive_alt_all(&hay_col, &ns_col, false, false));
assert_eq!(&*whole_out(&hay_col_s, &t_opts(&[Str::lit("-I"), Str::lit("-o"), Str::lit("etadlp|taeluc|oanscm|inrdpf")])?)?, "etadlp\ntaeluc\noanscm\netadlp\ninrdpf\ntaeluc\noanscm\ninrdpf\netadlp\n");
assert_eq!(&*whole_out(&hay_col_s, &t_opts(&[Str::lit("-I"), Str::lit("-o"), Str::lit("-w"), Str::lit("etadlp|taeluc|oanscm|inrdpf")])?)?, "etadlp\ntaeluc\ninrdpf\ntaeluc\noanscm\ninrdpf\netadlp\n");
// Seam placements around 32B/64B boundaries with `trigram_col > 0` and `len >= min_len + 32`.
let mut seam: Bytes = Bytes::new();
for &off in [0u64, 1u64, 2u64, 3u64, 27u64, 28u64, 29u64, 30u64, 31u64, 32u64, 33u64, 60u64, 61u64, 62u64, 63u64, 64u64].iter() {
for &tail in [0u64, 1u64, 3u64, 31u64, 32u64, 33u64, 40u64].iter() {
seam.clear();
for _ in 0u64..off {
rt::push_byte(&mut seam, b"."[0]);
}
rt::push_bytes(&mut seam, b"oanscm");
for _ in 0u64..tail {
rt::push_byte(&mut seam, b"."[0]);
}
w7_check_alt_lines_parity(&seam, &ns_col, false, false);
}
}
// 2. Mixed raw 0x80..0xff bytes inside the active Teddy trigram while keeping `!sq.rare_c0`.
let ns_mix: Vec<Vec<u8>> = vec![w7_bytes(&[0x80, b"e"[0], b"t"[0], b"a"[0], 0xff]), w7_bytes(&[b"e"[0], 0xfe, b"a"[0], b"t"[0], b"o"[0]]), w7_bytes(&[b"t"[0], b"a"[0], 0xff, b"o"[0], b"i"[0]]), w7_bytes(&[b"a"[0], b"o"[0], b"i"[0], 0xc3, b"n"[0]])];
let plan_mix: AltPlan = AltPlan::build(&ns_mix, false);
assert!(matches!(plan_mix.common_pair, None) && plan_mix.min_len == 5);
let Some(sq_mix) = plan_mix.small_quad else {
assert!(false);
return Ok(());
};
assert!(!sq_mix.rare_c0);
let mut hay_mix: Bytes = Bytes::new();
for _ in 0u64..16 {
rt::push_byte(&mut hay_mix, 0x7f);
}
// High-bit-flipped near-misses (`0x00`, `0x7e`, `0x7f`) must not match.
rt::push_bytes(&mut hay_mix, &[0x00, b"e"[0], b"t"[0], b"a"[0], 0x7f]);
rt::push_bytes(&mut hay_mix, &[b"e"[0], 0x7e, b"a"[0], b"t"[0], b"o"[0]]);
rt::push_bytes(&mut hay_mix, &[0x80, b"e"[0], b"t"[0], b"a"[0], 0xff]);
for _ in 0u64..29 {
rt::push_byte(&mut hay_mix, 0x81);
}
rt::push_bytes(&mut hay_mix, &[b"e"[0], 0xfe, b"a"[0], b"t"[0], b"o"[0]]);
rt::push_byte(&mut hay_mix, b"\n"[0]);
for _ in 0u64..32 {
rt::push_byte(&mut hay_mix, 0x01);
}
rt::push_bytes(&mut hay_mix, &[b"t"[0], b"a"[0], 0xff, b"o"[0], b"i"[0]]);
rt::push_bytes(&mut hay_mix, &[b"a"[0], b"o"[0], b"i"[0], 0xc3, b"n"[0]]);
assert!(hay_mix.len() as u64 >= plan_mix.min_len + 32);
w7_check_alt_lines_parity(&hay_mix, &ns_mix, false, false);
let mut qs_mix: CollectSink = CollectSink::new();
assert!(drive_quad_teddy3(&hay_mix, &plan_mix, MatchFlags { fold: false, word: false, spans: true, crlf: false, pike_spans: false, ascii_fold: false, anchor_hit: u64::MAX }, None, &mut qs_mix));
w7_assert_spans_eq(&w7_collect_sink_spans(&qs_mix), &w7_naive_alt_all(&hay_mix, &ns_mix, false, false));
// 3. Valid UTF-8 mixed high-bit bytes with `!sq.rare_c0` and `trigram_col > 0`, verified via `-o`.
let ns_u8: Vec<Vec<u8>> = vec!["étai".as_bytes().to_vec(), "téoan".as_bytes().to_vec(), "aoéir".as_bytes().to_vec(), "inréa".as_bytes().to_vec()];
let plan_u8: AltPlan = AltPlan::build(&ns_u8, false);
assert!(matches!(plan_u8.common_pair, None) && plan_u8.min_len == 5);
let Some(sq_u8) = plan_u8.small_quad else {
assert!(false);
return Ok(());
};
assert!(!sq_u8.rare_c0);
assert!(best_quad_trigram_col(&ns_u8[0], &ns_u8[1], &ns_u8[2], &ns_u8[3], 5) > 0);
let hay_u8_s: Str = Str::lit("................................étai--etai--téoan................................aoéir\n..................................inréa");
let hay_u8: Vec<u8> = hay_u8_s.as_bytes().to_vec();
assert!(hay_u8.len() as u64 >= plan_u8.min_len + 32);
w7_check_alt_lines_parity(&hay_u8, &ns_u8, false, false);
let mut qs_u8: CollectSink = CollectSink::new();
assert!(drive_quad_teddy3(&hay_u8, &plan_u8, MatchFlags { fold: false, word: false, spans: true, crlf: false, pike_spans: false, ascii_fold: false, anchor_hit: u64::MAX }, None, &mut qs_u8));
w7_assert_spans_eq(&w7_collect_sink_spans(&qs_u8), &w7_naive_alt_all(&hay_u8, &ns_u8, false, false));
assert_eq!(&*whole_out(&hay_u8_s, &t_opts(&[Str::lit("-I"), Str::lit("-o"), Str::lit("étai|téoan|aoéir|inréa")])?)?, "étai\ntéoan\naoéir\ninréa\n");
Ok(())
});
}

#[test]
fn w7_preadbufpool_enforces_single_buffer_and_aggregate_capacity_caps() {
rt::testing::check(|| {
let mut pool: PreadBufPool = PreadBufPool::new();
assert_eq!(pool.len(), 0);
assert_eq!(pool.take().capacity() as u64, 0);
// Zero-capacity buffer is ignored.
pool.give(Bytes::new());
assert_eq!(pool.len(), 0);
// Within-cap buffer is cleared and returned.
let mut ok_buf: Bytes = Bytes::with_capacity(4096);
rt::push_bytes(&mut ok_buf, b"stale data");
pool.give(ok_buf);
assert_eq!(pool.len(), 1);
let reused: Bytes = pool.take();
assert!(reused.is_empty() && reused.capacity() >= 4096);
assert_eq!(pool.len(), 0);
// Oversize buffer (> PREAD_MAX_RECYCLE_CAP) is dropped instead of retained.
let huge_buf: Bytes = Bytes::with_capacity((PREAD_MAX_RECYCLE_CAP + 4096) as usize);
pool.give(huge_buf);
assert_eq!(pool.len(), 0);
// Aggregate cap stops admitting once full, then admits again after take.
let max_items: u64 = PREAD_MAX_POOL_BYTES / PREAD_MAX_RECYCLE_CAP;
for _ in 0u64..(max_items + 3) {
pool.give(Bytes::with_capacity(PREAD_MAX_RECYCLE_CAP as usize));
}
assert_eq!(pool.len(), max_items);
let _popped: Bytes = pool.take();
assert_eq!(pool.len(), max_items - 1);
pool.give(Bytes::with_capacity(PREAD_MAX_RECYCLE_CAP as usize));
assert_eq!(pool.len(), max_items);
// `clear` drops all retained buffers and resets aggregate capacity accounting.
pool.clear();
assert_eq!(pool.len(), 0);
assert_eq!(pool.take().capacity() as u64, 0);
for _ in 0u64..max_items {
pool.give(Bytes::with_capacity(PREAD_MAX_RECYCLE_CAP as usize));
}
assert_eq!(pool.len(), max_items);
Ok(())
});
}

#[test]
fn w7_par_pread_file_multi_stripe_recycling_parity_ordering_dense_empty_n_c_l_m_nul_long_line() {
rt::testing::check(|| {
{
let _layer_41 = rt::tasks::deterministic();
let _layer_42 = rt::sys::SystemFs::provide();

let root: Str = rt::os::temp_dir("/tmp", "b2_bgrep_w7_pread")?;
let end_33__ = 'defer_33: {
// 1. ~3 MiB mixed file: alternating dense matching stripes and completely empty stripes.
let p_mix: Str = rt::path::join(&root, "mix.txt");
let mut mix: Bytes = Bytes::with_capacity(3_400_000);
let pad: Str = Str::lit("............................................................\n");
for blk in 0u64..10 {
let dense: bool = blk == 0 || blk == 2 || blk == 5 || blk == 9;
let target: u64 = mix.len() as u64 + 320_000;
let mut li: u64 = 0;
while (mix.len() as u64) < target {
if dense {
rt::push_bytes(&mut mix, "row ".as_bytes());
rt::bytes::bytes_::push_u64(&mut mix, blk);
rt::push_byte(&mut mix, b":"[0]);
rt::bytes::bytes_::push_u64(&mut mix, li);
rt::push_bytes(&mut mix, " needle_ok\n".as_bytes());
} else {
rt::push_bytes(&mut mix, pad.as_bytes());
}
li += 1;
}
}
rt::push_bytes(&mut mix, "final needle_ok no_nl".as_bytes());
let fm: Fd = match rt::sys::fs::open(&p_mix, OpenHow::Truncate) { Ok(v) => v, Err(e) => break 'defer_33 Err(e.into()) };
let _fm_guard = Scoped::new(fm, rt::sys::close_quiet);
match rt::sys::fs::write_all(fm, &mix) { Ok(v) => v, Err(e) => break 'defer_33 Err(e.into()) };
let cases: Vec<Vec<Str>> = vec![vec![Str::lit("-N"), Str::lit("needle_ok")], vec![Str::lit("-N"), Str::lit("-n"), Str::lit("needle_ok")], vec![Str::lit("-N"), Str::lit("-o"), Str::lit("needle_ok")], vec![Str::lit("-N"), Str::lit("-c"), Str::lit("needle_ok")], vec![Str::lit("-l"), Str::lit("needle_ok")], vec![Str::lit("-N"), Str::lit("-m"), Str::lit("1"), Str::lit("needle_ok")], vec![Str::lit("-N"), Str::lit("-m"), Str::lit("5"), Str::lit("needle_ok")], vec![Str::lit("-N"), Str::lit("ZZZ_NO_MATCH")], vec![Str::lit("-N"), Str::lit("-n"), Str::lit("ZZZ_NO_MATCH")], vec![Str::lit("-N"), Str::lit("-c"), Str::lit("ZZZ_NO_MATCH")]];
for ci in 0u64..cases.len() as u64 {
let av = &cases[ci as usize];
let (h1, o1) = match w7_huge_search(&p_mix, av, 1) { Ok(v) => v, Err(e) => break 'defer_33 Err(e.into()) };
let (h4, o4) = match w7_huge_search(&p_mix, av, 4) { Ok(v) => v, Err(e) => break 'defer_33 Err(e.into()) };
let (h8, o8) = match w7_huge_search(&p_mix, av, 8) { Ok(v) => v, Err(e) => break 'defer_33 Err(e.into()) };
assert!(h4.matched == h1.matched && h4.matched_lines == h1.matched_lines);
assert!(h8.matched == h1.matched && h8.matched_lines == h1.matched_lines);
assert!(w7_bytes_eq(&o4, &o1) && w7_bytes_eq(&o8, &o1));
}
// 2. Late NUL past PAR_HUGE_MIN triggers identical binary handling vs -j1.
let p_nul: Str = rt::path::join(&root, "nul.txt");
let mut nb: Bytes = Bytes::with_capacity((PAR_HUGE_MIN + 262_144) as usize);
for _ in 0u64..4000 {
rt::push_bytes(&mut nb, "alpha line filler for pread wave\n".as_bytes());
}
while (nb.len() as u64) < PAR_HUGE_MIN + 131_072 {
rt::push_bytes(&mut nb, pad.as_bytes());
}
rt::push_bytes(&mut nb, "before_nul alpha\n".as_bytes());
rt::push_byte(&mut nb, 0);
rt::push_bytes(&mut nb, "after_nul alpha\n".as_bytes());
let fnul: Fd = match rt::sys::fs::open(&p_nul, OpenHow::Truncate) { Ok(v) => v, Err(e) => break 'defer_33 Err(e.into()) };
let _fnul_guard = Scoped::new(fnul, rt::sys::close_quiet);
match rt::sys::fs::write_all(fnul, &nb) { Ok(v) => v, Err(e) => break 'defer_33 Err(e.into()) };
let (hn1, on1) = match w7_huge_search(&p_nul, &[Str::lit("-N"), Str::lit("alpha")], 1) { Ok(v) => v, Err(e) => break 'defer_33 Err(e.into()) };
let (hn4, on4) = match w7_huge_search(&p_nul, &[Str::lit("-N"), Str::lit("alpha")], 4) { Ok(v) => v, Err(e) => break 'defer_33 Err(e.into()) };
assert!(hn4.matched == hn1.matched && hn4.matched_lines == hn1.matched_lines && w7_bytes_eq(&on4, &on1));
// 3. Very long line (> PREAD_MAX_RECYCLE_CAP) followed by normal matching stripes.
let p_long: Str = rt::path::join(&root, "long.txt");
let mut lb: Bytes = Bytes::with_capacity((PREAD_MAX_RECYCLE_CAP + 400_000) as usize);
rt::push_bytes(&mut lb, "lead_hit\n".as_bytes());
for _ in 0u64..(PREAD_MAX_RECYCLE_CAP / 64 + 1024) {
rt::push_bytes(&mut lb, "xxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxx".as_bytes());
}
rt::push_bytes(&mut lb, "MID_HIT\n".as_bytes());
while (lb.len() as u64) < PREAD_MAX_RECYCLE_CAP + 350_000 {
rt::push_bytes(&mut lb, pad.as_bytes());
}
rt::push_bytes(&mut lb, "trail_hit\n".as_bytes());
let fl: Fd = match rt::sys::fs::open(&p_long, OpenHow::Truncate) { Ok(v) => v, Err(e) => break 'defer_33 Err(e.into()) };
let _fl_guard = Scoped::new(fl, rt::sys::close_quiet);
match rt::sys::fs::write_all(fl, &lb) { Ok(v) => v, Err(e) => break 'defer_33 Err(e.into()) };
let (hl1, ol1) = match w7_huge_search(&p_long, &[Str::lit("-N"), Str::lit("-n"), Str::lit("lead_hit|MID_HIT|trail_hit|none")], 1) { Ok(v) => v, Err(e) => break 'defer_33 Err(e.into()) };
let (hl4, ol4) = match w7_huge_search(&p_long, &[Str::lit("-N"), Str::lit("-n"), Str::lit("lead_hit|MID_HIT|trail_hit|none")], 4) { Ok(v) => v, Err(e) => break 'defer_33 Err(e.into()) };
assert!(hl4.matched_lines == 3 && hl4.matched_lines == hl1.matched_lines && w7_bytes_eq(&ol4, &ol1));
Ok(())
};
t_cleanup(&root);
end_33__
}
});
}
