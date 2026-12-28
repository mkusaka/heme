//! `apps/bgrep/l1_bgrep_fast_tests.blood`.
use crate::*;
#[allow(unused_imports)]
use crate::tests_alt_perf::*;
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

pub(crate) fn l1_naive_span_count(data: &[u8], needle: &[u8], word: bool) -> u64 {
if needle.is_empty() || data.len() < needle.len() {
return 0;
}
let last: u64 = (data.len() as u64).wrapping_sub(needle.len() as u64);
let mut at: u64 = 0;
let mut count: u64 = 0;
while at <= last {
if lit_holds(data, at, needle) && (!word || word_ok(data, at, at.wrapping_add(needle.len() as u64))) {
count = count.wrapping_add(1);
at = at.wrapping_add(needle.len() as u64);
} else {
at = at.wrapping_add(1);
}
}
count
}

pub(crate) fn l1_scan_span_count(data: &[u8], e: &Engine, opts: &Options) -> Result<u64, Errno> {
let found: Scan = scan_block(data, opts, e, None, true)?;
Ok(submatch_total(&found))
}

#[test]
fn l1_exact_literal_active_cursor_matches_naive_across_256b_and_128b_blocks_with_w() {
rt::testing::check(|| {
let mut buf: Bytes = Bytes::with_capacity(4096);
let parts: &[Str] = &[Str::lit("fn "), Str::lit("fn"), Str::lit("xfn"), Str::lit("fn_x"), Str::lit("_fn"), Str::lit(" fnx "), Str::lit("fn "), Str::lit("\n")];
let mut i: u64 = 0;
while i < 520 {
rt::push_bytes(&mut buf, parts[(i % parts.len() as u64) as usize].as_bytes());
i += 1;
}
let data = &buf[..];
let needle: &[u8] = b"fn";
let want: u64 = l1_naive_span_count(data, needle, true);
assert!(want > 100);
let mut s: CollectSink = CollectSink::new();
drive_exact_pair_plan(data, needle, make_lit_probe(needle, false), MatchFlags { fold: false, word: true, spans: true, pike_spans: false, crlf: false, ascii_fold: false, anchor_hit: u64::MAX }, None, &mut s);
assert_eq!(submatch_total(&Scan { lines: s.lines, binary: false }), want);
Ok(())
});
}

#[test]
fn l1_cached_engine_literal_probe_matches_fallback_probe_for_w_and_small_files() {
rt::testing::check(|| {
let opts: Options = t_opts(&[Str::lit("-F"), Str::lit("-w"), Str::lit("fn")])?;
let data = &"fn fnx _fn fn\nfn_x fn\n".as_bytes().to_vec();
let cached: Engine = make_literal_engine("fn".as_bytes().to_vec(), false, false);
let fallback: Engine = Engine::Literal { needle: "fn".as_bytes().to_vec(), fold: false, fold_needle: None, probe: None, has_nl: false };
let want: u64 = l1_naive_span_count(data, b"fn", true);
assert_eq!(want, 3);
assert_eq!(l1_scan_span_count(data, &cached, &opts)?, want);
assert_eq!(l1_scan_span_count(data, &fallback, &opts)?, want);
assert_eq!(count_block(data, &opts, &cached, None)?, 2);
assert_eq!(count_block(data, &opts, &fallback, None)?, 2);
Ok(())
});
}

#[test]
fn l1_regex_whole_buffer_direct_emit_matches_collectsink_line_scan() {
rt::testing::check(|| {
let opts: Options = t_opts(&[Str::lit("ab+c")])?;
let e: Engine = Engine::new(&opts)?;
let data = &"abbbc\nno\nabc\nabbbbbbc\nab\n".as_bytes().to_vec();
let count: u64 = count_block(data, &opts, &e, None)?;
let found: Scan = scan_block(data, &opts, &e, None, false)?;
assert!(count == 3 && found.lines.len() == 3);
assert!(found.lines[0].number == 1 && found.lines[1].number == 3 && found.lines[2].number == 4);
Ok(())
});
}

pub(crate) fn l1_push_u16le(b: &mut Bytes, s: &str) {
for i in 0..s.len() as u64 {
rt::push_byte(b, s.as_bytes()[i as usize]);
rt::push_byte(b, 0);
}
}

#[test]
fn l1_scan_human_block_reuse_restores_path_and_preserves_buffers_on_pcre_error() {
rt::testing::check(|| {
let opts: Options = argv_opts(&[Str::lit("-H"), Str::lit("-F"), Str::lit("hit")])?;
let e: Engine = Engine::new(&opts)?;
let mut path_buf: Bytes = Bytes::with_capacity(32);
rt::push_bytes(&mut path_buf, "dir/file.txt".as_bytes());
let orig_len: u64 = path_buf.len() as u64;
let mut out: Bytes = Bytes::with_capacity(64);
rt::push_bytes(&mut out, "before\n".as_bytes());
let hh: HumanHit = scan_human_block_reuse(b"hit\nmiss\n", &mut path_buf, 1, &opts, &e, None, &mut out)?;
assert_eq!(hh.matched_lines, 1);
assert_eq!(path_buf.len() as u64, orig_len);
assert_eq!(&*rt::text::from_utf8_lossy(&path_buf), "dir/file.txt");
assert_eq!(&*rt::text::from_utf8_lossy(&out), "before\ndir/file.txt:1:hit\n");
let mut evil_b: Vec<u8> = vec![b'a'; 43];
evil_b[40] = b'!';
evil_b[41] = b'b';
evil_b[42] = b'\n';
let o_ev: Options = argv_opts(&[Str::lit("-H"), Str::lit("-P"), Str::lit("((a+)+)b\\1")])?;
let e_ev: Engine = Engine::new(&o_ev)?;
let mut path_ev: Bytes = Bytes::with_capacity(32);
rt::push_bytes(&mut path_ev, "dir/evil.txt".as_bytes());
let ev_len: u64 = path_ev.len() as u64;
let mut out_ev: Bytes = Bytes::with_capacity(32);
rt::push_bytes(&mut out_ev, "kept\n".as_bytes());
let mut code: i32 = 0;
match 'try_4: {
let _ = match scan_human_block_reuse(&evil_b, &mut path_ev, 1, &o_ev, &e_ev, None, &mut out_ev) { Ok(v) => v, Err(e) => break 'try_4 Err(e) };
Ok(())
} { Ok(()) => {}, Err(Errno { code: c }) => {
code = c;
}, };
assert_eq!(code, ERR_PCRE_MATCH_LIMIT);
assert_eq!(path_ev.len() as u64, ev_len);
assert_eq!(&*rt::text::from_utf8_lossy(&path_ev), "dir/evil.txt");
assert_eq!(&*rt::text::from_utf8_lossy(&out_ev), "kept\n");
Ok(())
});
}

#[test]
fn l1_walked_utf_16le_bom_huge_file_keeps_match_before_late_nul() {
rt::testing::check(|| {
{
let _layer_9 = rt::tasks::deterministic();
let _layer_10 = rt::sys::SystemFs::provide();
let _layer_11 = rt::sys::SystemStdio::provide();

let root: Str = rt::os::temp_dir("/tmp", "b2_bgrep_u16_late_nul")?;
let end_5__ = 'defer_5: {
let path: Str = rt::path::join(&root, "u16.txt");
let mut b: Bytes = Bytes::with_capacity(620000);
rt::push_byte(&mut b, 0xFF);
rt::push_byte(&mut b, 0xFE);
let line: Str = Str::lit("0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef\n");
let mut chars: u64 = 0;
while chars < 32800 {
l1_push_u16le(&mut b, &line);
chars += line.len() as u64;
}
l1_push_u16le(&mut b, "needle\n");
chars += 7;
while chars < 40000 {
l1_push_u16le(&mut b, &line);
chars += line.len() as u64;
}
rt::push_byte(&mut b, 0);
rt::push_byte(&mut b, 0);
chars += 1;
while chars < 270000 {
l1_push_u16le(&mut b, &line);
chars += line.len() as u64;
}
assert!(b.len() > 524288);
match rt::sys::fs::write(&path, &b) { Ok(v) => v, Err(e) => break 'defer_5 Err(e.into()) };
let opts: Options = match argv_opts(&[Str::lit("needle")]) { Ok(v) => v, Err(e) => break 'defer_5 Err(e.into()) };
let (m, had_err, _, out) = match run_par_dir(&root, &opts, false, 2) { Ok(v) => v, Err(e) => break 'defer_5 Err(e.into()) };
assert!(m && !had_err);
assert!(out.contains("needle"));
Ok(())
};
t_cleanup(&root);
end_5__
}
});
}

#[test]
fn l1_passthru_v_unterminated_eof_line_advances_by_terminators_only() {
rt::testing::check(|| {
let opts: Options = argv_opts(&[Str::lit("--passthru"), Str::lit("-v"), Str::lit("-n"), Str::lit("-I"), Str::lit("foo")])?;
let e: Engine = Engine::new(&opts)?;
let mut st: StreamState = StreamState { base: 0, line_no: 1, remaining: None, matched_lines: 0, matches: 0, started: false, stopped: None, stop_line: 0, done: false, binary_offset: None, bytes_printed: 0, start_ns: 0, last_match_end: 0, keep_summary_after: false };
let mut sink: Bytes = Bytes::with_capacity(128);
let mut ctx: Ctx = Ctx::new(opts.before, opts.after);
let shape: Shape = file_shape(&opts);
let paint: Paint = make_paint(b"a.txt", &opts, false, shape);
let data: Vec<u8> = text("foo\nbar");
stream_part(b"a.txt", &opts, &e, &mut st, &mut sink, &mut ctx, &paint, shape, &data)?;
assert_eq!(st.line_no, 2);
assert_eq!(&*bytes_to_str(&sink)?, "1-foo\n2:bar\n");
Ok(())
});
}

#[test]
fn l1_lean_read_in_dir_continues_past_full_buffer_bom_and_boundary_nul_without_reopening() {
rt::testing::check(|| {
{
let _layer_17 = rt::sys::SystemFs::provide();

let root: Str = rt::os::temp_dir("/tmp", "b2_bgrep_lean_read")?;
let end_12__ = 'defer_12: {
let dir: DirFd = match rt::DirFd::open_dir(&root) { Ok(v) => v, Err(e) => break 'defer_12 Err(e.into()) };
let mut dir_scope = Scoped::new(dir, rt::DirFd::close_quiet);
let dir = &mut *dir_scope;
let trust: bool = lean_trusts_short_eof(dir, false);
// Exact boundary sizes around 64 KiB and 256 KiB.
let sizes: &[u64] = &[0, 1, 4095, 4096, 65535, 65536, 65537, 131072, 262143, 262144, 262145];
let mut scratch: Bytes = Bytes::with_capacity(READ_BLOCK as usize);
let policy: ReadPolicy = ReadPolicy { binary: BinaryScan::Check, encoding: Encoding::Auto, known_size: None, expect_reg: true };
for si in 0..sizes.len() as u64 {
let sz: u64 = sizes[si as usize];
let nm: Str = rt::text(&[&"f_", &sz, &".txt"]);
let mut raw: Bytes = Bytes::with_capacity(sz as usize);
for k in 0..sz {
rt::push_byte(&mut raw, if k + 1 == sz {
b'Z'
} else {
b'a'
});
}
match rt::sys::fs::write(&rt::path::join(&root, &nm), &raw) { Ok(v) => v, Err(e) => break 'defer_12 Err(e.into()) };
let nb: Bytes = make_cstr_bytes(&nm.as_bytes().to_vec());
let loaded: Load = lean_read_in_dir(dir, &nb, 0, nm.len() as u64, &mut scratch, policy, trust);
match loaded {
Load::Whole => {
assert!(sz < WALKED_WHOLE_MAX);
assert_eq!(scratch.len() as u64, sz);
if sz > 0 {
assert_eq!(scratch[(sz - 1) as usize], b'Z');
}
},
Load::Huge { fd, size } => {
rt::os::close_quiet(fd);
assert!(sz >= WALKED_WHOLE_MAX);
assert_eq!(size, sz);
assert!((scratch.len() as u64) <= sz && scratch.len() as u64 >= READ_BLOCK);
},
Load::HugeBom { fd, .. } => {
rt::os::close_quiet(fd);
assert!(false);
},
Load::Binary { .. } => { assert!(false); },
Load::Failed(..) => { assert!(false); },
}
}
// UTF-8 BOM on small file and > 64 KiB file strips the 3-byte BOM once.
let bom_nm: Str = Str::lit("bom_big.txt");
let mut bom: Bytes = Bytes::with_capacity(70003);
rt::push_byte(&mut bom, 0xEF);
rt::push_byte(&mut bom, 0xBB);
rt::push_byte(&mut bom, 0xBF);
for _k in 0u64..70000 {
rt::push_byte(&mut bom, b'b');
}
match rt::sys::fs::write(&rt::path::join(&root, &bom_nm), &bom) { Ok(v) => v, Err(e) => break 'defer_12 Err(e.into()) };
let mut cold: Bytes = Bytes::with_capacity(READ_BLOCK as usize);
let bom_nb: Bytes = make_cstr_bytes(&bom_nm.as_bytes().to_vec());
let bl: Load = lean_read_in_dir(dir, &bom_nb, 0, bom_nm.len() as u64, &mut cold, policy, trust);
match bl {
Load::Whole => { assert_eq!(cold.len() as u64, 70000); },
Load::Huge { fd, .. } => {
rt::os::close_quiet(fd);
assert!(false);
},
Load::HugeBom { fd, .. } => {
rt::os::close_quiet(fd);
assert!(false);
},
Load::Binary { .. } => { assert!(false); },
Load::Failed(..) => { assert!(false); },
}
// NUL byte past READ_BLOCK on a 300 KiB file reports stream=true.
let bin_nm: Str = Str::lit("bin_late.dat");
let mut bin: Bytes = Bytes::with_capacity(300000);
for k in 0u64..300000 {
rt::push_byte(&mut bin, if k == 100000 {
0
} else {
b'c'
});
}
match rt::sys::fs::write(&rt::path::join(&root, &bin_nm), &bin) { Ok(v) => v, Err(e) => break 'defer_12 Err(e.into()) };
let bin_nb: Bytes = make_cstr_bytes(&bin_nm.as_bytes().to_vec());
let bres: Load = lean_read_in_dir(dir, &bin_nb, 0, bin_nm.len() as u64, &mut scratch, policy, trust);
match bres {
Load::Binary { at, stream, .. } => {
assert!(at == 100000 && stream);
Ok(())
},
Load::Huge { fd, .. } => {
rt::os::close_quiet(fd);
assert!(false);
Ok(())
},
Load::HugeBom { fd, .. } => {
rt::os::close_quiet(fd);
assert!(false);
Ok(())
},
Load::Whole => { { assert!(false); }; Ok(()) },
Load::Failed(..) => { { assert!(false); }; Ok(()) },
}
};
t_cleanup(&root);
end_12__
}
});
}

pub(crate) fn l1_alt_dispatch(data: &[u8], from: u64, plan: &AltPlan, word: bool) -> Option<Submatch> {
let mut mode: u8 = 0;
let mut fp: u64 = 0;
alt_next_dispatch(data, from, plan, word, &mut mode, &mut fp)
}

#[test]
fn l1_altplan_common_pair_matches_leftmost_first_word_limit_suffix_shared_and_fallbacks() {
rt::testing::check(|| {
let n1: Vec<Vec<u8>> = vec![text("kmalloc"), text("kzalloc"), text("kcalloc")];
let p1: AltPlan = AltPlan::build(&n1, false);
match p1.common_pair {
Some(cp) => { assert!(cp.c1_rare); },
None => { assert!(false); },
}
// 1. Dense lone-'k' > 256B input (forces next_byte_hit256 -> next_pair_hit128 fallback at byte 0),
//    plus matches with/without word boundaries and a match ending right at EOF.
let mut hay: Bytes = Bytes::with_capacity(1024);
for _i in 0u64..40 {
rt::push_bytes(&mut hay, "k0 k1 k2 k3 ".as_bytes());
}
// Prefix length is 480 bytes; matches start at 482, 490, 498, 508, and EOF-7.
rt::push_bytes(&mut hay, "\nxkmalloc kmalloc kzalloc_2 kcalloc\n".as_bytes());
for _i in 0u64..40 {
rt::push_bytes(&mut hay, "XXXX YYYY ZZZZ ".as_bytes());
}
rt::push_bytes(&mut hay, "kcalloc".as_bytes());
let data = &hay[..];
let mut s_all: CollectSink = CollectSink::new();
drive_alternation_plan(data, &p1, MatchFlags { fold: false, word: false, spans: true, pike_spans: false, crlf: false, ascii_fold: false, anchor_hit: u64::MAX }, None, &mut s_all);
assert_eq!(submatch_total(&Scan { lines: s_all.lines, binary: false }), 5);
let mut s_word: CollectSink = CollectSink::new();
drive_alternation_plan(data, &p1, MatchFlags { fold: false, word: true, spans: true, pike_spans: false, crlf: false, ascii_fold: false, anchor_hit: u64::MAX }, None, &mut s_word);
assert_eq!(submatch_total(&Scan { lines: s_word.lines, binary: false }), 3);
let mut s_lim: CollectSink = CollectSink::new();
drive_alternation_plan(data, &p1, MatchFlags { fold: false, word: false, spans: false, pike_spans: false, crlf: false, ascii_fold: false, anchor_hit: u64::MAX }, Some(1), &mut s_lim);
assert_eq!(s_lim.lines.len() as u64, 1);
// Same dense fallback input through alt_next_dispatch (exercises alt_next_common_pair + from > 0 + word + EOF).
match l1_alt_dispatch(data, 0, &p1, false) {
Some(m) => {
assert!(m.start == 482 && m.end == 489);
},
_ => { assert!(false); },
}
match l1_alt_dispatch(data, 0, &p1, true) {
Some(m) => {
assert!(m.start == 490 && m.end == 497);
},
_ => { assert!(false); },
}
match l1_alt_dispatch(data, 483, &p1, false) {
Some(m) => {
assert!(m.start == 490 && m.end == 497);
},
_ => { assert!(false); },
}
match l1_alt_dispatch(data, data.len() as u64 - 7, &p1, true) {
Some(m) => {
assert!(m.start == data.len() as u64 - 7 && m.end == data.len() as u64);
},
_ => { assert!(false); },
}
assert!(matches!(l1_alt_dispatch(data, data.len() as u64 - 6, &p1, false), None));
// 2. Sparse starts >= 256 input with zero lone 'k' before each match: hits inside next_byte_hit256
//    without triggering the fallback, for both drive_alternation_plan and alt_next_dispatch.
let mut sp_buf: Bytes = Bytes::with_capacity(800);
for _i in 0u64..40 {
rt::push_bytes(&mut sp_buf, "abcd efgh ".as_bytes());
}
rt::push_bytes(&mut sp_buf, "kmalloc".as_bytes());
for _i in 0u64..30 {
rt::push_bytes(&mut sp_buf, "abcd efgh ".as_bytes());
}
rt::push_bytes(&mut sp_buf, "kzalloc".as_bytes());
let sp_data = &sp_buf[..];
let mut s_sp: CollectSink = CollectSink::new();
drive_alternation_plan(sp_data, &p1, MatchFlags { fold: false, word: false, spans: true, pike_spans: false, crlf: false, ascii_fold: false, anchor_hit: u64::MAX }, None, &mut s_sp);
assert_eq!(submatch_total(&Scan { lines: s_sp.lines, binary: false }), 2);
match l1_alt_dispatch(sp_data, 0, &p1, false) {
Some(m) => {
assert!(m.start == 400 && m.end == 407);
},
_ => { assert!(false); },
}
match l1_alt_dispatch(sp_data, 17, &p1, false) {
Some(m) => {
assert!(m.start == 400 && m.end == 407);
},
_ => { assert!(false); },
}
match l1_alt_dispatch(sp_data, 401, &p1, false) {
Some(m) => {
assert!(m.start == 707 && m.end == 714);
},
_ => { assert!(false); },
}
assert!(matches!(l1_alt_dispatch(sp_data, 708, &p1, false), None));
assert!(matches!(l1_alt_dispatch(&sp_data[..400], 0, &p1, false), None));
let mut s_sp_miss: CollectSink = CollectSink::new();
drive_alternation_plan(&sp_data[..400], &p1, MatchFlags { fold: false, word: false, spans: true, pike_spans: false, crlf: false, ascii_fold: false, anchor_hit: u64::MAX }, None, &mut s_sp_miss);
assert_eq!(s_sp_miss.lines.len() as u64, 0);
// 3. Leftmost-first alternation tie-breaking via alt_next_dispatch (common_pair active).
let p_short: AltPlan = AltPlan::build(&vec![text("kfoo"), text("kfoobar")], false);
let p_long: AltPlan = AltPlan::build(&vec![text("kfoobar"), text("kfoo")], false);
assert!(matches!(p_short.common_pair, Some(_)));
assert!(matches!(p_long.common_pair, Some(_)));
match l1_alt_dispatch(b"xx kfoobar yy", 0, &p_short, false) {
Some(m) => {
assert!(m.start == 3 && m.end == 7);
},
_ => { assert!(false); },
}
match l1_alt_dispatch(b"xx kfoobar yy", 0, &p_long, false) {
Some(m) => {
assert!(m.start == 3 && m.end == 10);
},
_ => { assert!(false); },
}
match l1_alt_dispatch(b"kfoobar xx kfoobar yy", 1, &p_short, false) {
Some(m) => {
assert!(m.start == 11 && m.end == 15);
},
_ => { assert!(false); },
}
match l1_alt_dispatch(b"kfoobar xx kfoobar yy", 1, &p_long, false) {
Some(m) => {
assert!(m.start == 11 && m.end == 18);
},
_ => { assert!(false); },
}
// 4. Suffix-shared (k1 > k2) via alt_next_dispatch and drive_alternation_plan (short, from > 0, and sparse >= 256B).
let p_suf: AltPlan = AltPlan::build(&vec![text("malloc_k"), text("calloc_k")], false);
match p_suf.common_pair {
Some(cp) => { assert!(cp.k1 > cp.k2 && cp.c1_rare); },
None => { assert!(false); },
}
match l1_alt_dispatch(b"zz calloc_k", 0, &p_suf, false) {
Some(m) => {
assert!(m.start == 3 && m.end == 11);
},
_ => { assert!(false); },
}
match l1_alt_dispatch(b"malloc_k zz calloc_k", 1, &p_suf, false) {
Some(m) => {
assert!(m.start == 12 && m.end == 20);
},
_ => { assert!(false); },
}
let mut suf_buf: Bytes = Bytes::with_capacity(420);
for _i in 0u64..40 {
rt::push_bytes(&mut suf_buf, "abcd efgh ".as_bytes());
}
rt::push_bytes(&mut suf_buf, "calloc_k".as_bytes());
let suf_data = &suf_buf[..];
match l1_alt_dispatch(suf_data, 13, &p_suf, false) {
Some(m) => {
assert!(m.start == 400 && m.end == 408);
},
_ => { assert!(false); },
}
let mut s_suf: CollectSink = CollectSink::new();
drive_alternation_plan(suf_data, &p_suf, MatchFlags { fold: false, word: false, spans: true, pike_spans: false, crlf: false, ascii_fold: false, anchor_hit: u64::MAX }, None, &mut s_suf);
assert_eq!(submatch_total(&Scan { lines: s_suf.lines, binary: false }), 1);
// 5. Empty arm and case-fold disable common_pair.
let p_empty: AltPlan = AltPlan::build(&vec![text("kmalloc"), text(""), text("kzalloc")], false);
assert!(matches!(p_empty.common_pair, None));
let p_fold: AltPlan = AltPlan::build(&vec![text("kmalloc"), text("kzalloc")], true);
assert!(matches!(p_fold.common_pair, None));
Ok(())
});
}

#[test]
fn l1_common_pair_next_scans_dense_false_positives_to_eof_without_bailing_when_small_pair_and_teddy_are_absent() {
rt::testing::check(|| {
let needles: Vec<Vec<u8>> = vec![text("kmalloc"), text("kzalloc")];
let mut plan: AltPlan = AltPlan::build(&needles, false);
plan.small_pair = None;
plan.teddy = None;
let cp: AltCommonPair = match plan.common_pair {
Some(c) => c,
None => {
assert!(false);
return Ok(());
},
};
let min_len: u64 = plan.min_len;
let blocks: u64 = 60;
let mut raw: Vec<u8> = vec![113; (blocks * min_len) as usize];
let mut bi: u64 = 0;
while bi < blocks {
raw[(bi * min_len + cp.k1) as usize] = cp.c1;
raw[(bi * min_len + cp.k2) as usize] = cp.c2;
bi += 1;
}
let pad_to: u64 = raw.len() as u64 + 32;
while (raw.len() as u64) < pad_to {
raw.push(b'x');
}
let data = &raw[..];
let starts: u64 = data.len() as u64 - min_len + 1;
assert!((blocks - 1) * min_len < starts - 1);
let slot = &plan.slot[..];
let a = &data[cp.k1 as usize..(cp.k1 + starts) as usize];
let b = &data[cp.k2 as usize..(cp.k2 + starts) as usize];
let mut at: u64 = 0;
let mut rare: bool = cp.c1_rare && starts >= 256;
let mut fp: u64 = 0;
let mut bailed: bool = true;
let res: Option<Submatch> = common_pair_next(data, 0, a, b, starts, cp, &plan, slot, false, &mut at, &mut rare, &mut fp, &mut bailed);
assert!(matches!(res, None));
assert!(!bailed);
assert_eq!(at, starts);
assert!(fp >= 32);
// Padded EOF reaches the pair-loop hit >= starts exit through alt_next_common_pair; with
// small_pair and teddy absent it does not bail, so mode stays unchanged.
let mut cm: u8 = 0;
let mut cfp: u64 = 0;
let cres: Option<Submatch> = alt_next_common_pair(data, 0, cp, &plan, false, &mut cm, &mut cfp);
assert!(matches!(cres, None) && cm != 3);
// Rare-loop EOF exit: 300 non-matching bytes with no c1 byte at all.
let xbuf: Vec<u8> = vec![b'x'; 300];
let xdata = &xbuf[..];
let xstarts: u64 = xdata.len() as u64 - min_len + 1;
let xslot = &plan.slot[..];
let xa = &xdata[cp.k1 as usize..(cp.k1 + xstarts) as usize];
let xb = &xdata[cp.k2 as usize..(cp.k2 + xstarts) as usize];
let mut xat: u64 = 0;
let mut xrare: bool = true;
let mut xfp: u64 = 0;
let mut xbailed: bool = false;
let xres: Option<Submatch> = common_pair_next(xdata, 0, xa, xb, xstarts, cp, &plan, xslot, false, &mut xat, &mut xrare, &mut xfp, &mut xbailed);
assert!(matches!(xres, None) && xat == xstarts && !xbailed);
// A three-needle alternation keeps small_pair present, so dense false positives bail early
// and alt_next_common_pair switches to mode 3.
let bail_needles: Vec<Vec<u8>> = vec![text("kmalloc"), text("kzalloc"), text("kcalloc")];
let bail_plan: AltPlan = AltPlan::build(&bail_needles, false);
assert!(matches!(bail_plan.common_pair, Some(_)));
assert!((matches!(bail_plan.small_pair, Some(_)) || matches!(bail_plan.teddy, Some(_))));
let bcp: AltCommonPair = match bail_plan.common_pair {
Some(c) => c,
None => {
assert!(false);
return Ok(());
},
};
let bmin: u64 = bail_plan.min_len;
let mut braw: Vec<u8> = vec![113; (blocks * bmin) as usize];
let mut bj: u64 = 0;
while bj < blocks {
braw[(bj * bmin + bcp.k1) as usize] = bcp.c1;
braw[(bj * bmin + bcp.k2) as usize] = bcp.c2;
bj += 1;
}
let bpad_to: u64 = braw.len() as u64 + 32;
while (braw.len() as u64) < bpad_to {
braw.push(b'x');
}
let bdata = &braw[..];
let bstarts: u64 = bdata.len() as u64 - bmin + 1;
let bslot = &bail_plan.slot[..];
let ba = &bdata[bcp.k1 as usize..(bcp.k1 + bstarts) as usize];
let bb = &bdata[bcp.k2 as usize..(bcp.k2 + bstarts) as usize];
let mut bat: u64 = 0;
let mut brare: bool = bcp.c1_rare && bstarts >= 256;
let mut bfp: u64 = 0;
let mut bbailed: bool = false;
let bres: Option<Submatch> = common_pair_next(bdata, 0, ba, bb, bstarts, bcp, &bail_plan, bslot, false, &mut bat, &mut brare, &mut bfp, &mut bbailed);
assert!(matches!(bres, None) && bbailed && bat < bstarts && bfp >= 32);
let mut bm: u8 = 0;
let mut bcfp: u64 = 0;
let bcres: Option<Submatch> = alt_next_common_pair(bdata, 0, bcp, &bail_plan, false, &mut bm, &mut bcfp);
assert!(matches!(bcres, None) && bm == 3);
// The 32nd false-positive pair at exactly starts - 1 reaches EOF without tripping the bailout.
let mut e32: Vec<u8> = vec![113; (32 * bmin) as usize];
let mut ej: u64 = 0;
while ej < 32 {
e32[(ej * bmin + bcp.k1) as usize] = bcp.c1;
e32[(ej * bmin + bcp.k2) as usize] = bcp.c2;
ej += 1;
}
let e32d = &e32[..];
let e32s: u64 = e32d.len() as u64 - bmin + 1;
assert_eq!(31 * bmin, e32s - 1);
let e32a = &e32d[bcp.k1 as usize..(bcp.k1 + e32s) as usize];
let e32b = &e32d[bcp.k2 as usize..(bcp.k2 + e32s) as usize];
let mut e32at: u64 = 0;
let mut e32rare: bool = false;
let mut e32fp: u64 = 0;
let mut e32bailed: bool = false;
let e32res: Option<Submatch> = common_pair_next(e32d, 0, e32a, e32b, e32s, bcp, &bail_plan, bslot, false, &mut e32at, &mut e32rare, &mut e32fp, &mut e32bailed);
assert!(matches!(e32res, None) && e32at == e32s && !e32bailed && e32fp == 32);
Ok(())
});
}

#[test]
fn l1_lean_unsorted_walk_donates_huge_file_siblings_and_preserves_rel_off_across_nested_dirs() {
rt::testing::check(|| {
{
let _layer_37 = rt::tasks::deterministic();
let _layer_38 = rt::sys::SystemFs::provide();
let _layer_39 = rt::sys::SystemStdio::provide();

let root: Str = rt::os::temp_dir("/tmp", "b2_bgrep_lean_donate")?;
let end_28__ = 'defer_28: {
let sub: Str = rt::path::join(&root, "sub");
match rt::os::mkdir_all(&sub) { Ok(v) => v, Err(e) => break 'defer_28 Err(e.into()) };
// One > 2 MiB file alongside 12 small sibling files forces huge-file sibling donation.
let mut big: Bytes = Bytes::with_capacity((PAR_HUGE_MIN + 64) as usize);
for _i in 0..(PAR_HUGE_MIN / 8) {
rt::push_bytes(&mut big, "aaaaaaaa".as_bytes());
}
rt::push_bytes(&mut big, "\nkmalloc(1)\n".as_bytes());
match rt::sys::fs::write(&rt::path::join(&sub, "00_big.c"), &big) { Ok(v) => v, Err(e) => break 'defer_28 Err(e.into()) };
for i in 0u64..12 {
let body: Str = if i % 2 == 0 {
rt::text(&[&"kzalloc(", &i, &")\n"])
} else {
Str::lit("nothing\n")
};
match rt::sys::fs::write(&rt::text(&[&sub, &"/s_", &i, &".c"]), &text(&body)) { Ok(v) => v, Err(e) => break 'defer_28 Err(e.into()) };
}
match rt::sys::fs::write(&rt::path::join(&root, "top.c"), &text("kcalloc(1, 2)\n")) { Ok(v) => v, Err(e) => break 'defer_28 Err(e.into()) };
let opts: Options = match argv_opts(&[Str::lit("--no-ignore"), Str::lit("--hidden"), Str::lit("-a"), Str::lit("-H"), Str::lit("-n"), Str::lit("kmalloc|kzalloc|kcalloc")]) { Ok(v) => v, Err(e) => break 'defer_28 Err(e.into()) };
let (m, had_err, _, out) = match run_par_dir(&root, &opts, false, 4) { Ok(v) => v, Err(e) => break 'defer_28 Err(e.into()) };
assert!(m && !had_err);
assert_eq!(rt::bytes::count_byte(&out.as_bytes().to_vec(), NL), 8);
assert!(out.contains("sub/00_big.c"));
assert!(out.contains("top.c"));
// Walked non-`-a` mmap parity: clean >= HUGE, late NUL at 64/256 KiB boundaries, BOM, -c/-n/-l/-L.
let mdir: Str = rt::path::join(&root, "wm");
match rt::os::mkdir_all(&mdir) { Ok(v) => v, Err(e) => break 'defer_28 Err(e.into()) };
let filler: Str = Str::lit("0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcde\n");
let mut clean: Bytes = Bytes::with_capacity((HUGE + 256) as usize);
rt::push_bytes(&mut clean, b"WM_TOP\n");
for _i in 0u64..16_384 {
rt::push_bytes(&mut clean, filler.as_bytes());
}
rt::push_bytes(&mut clean, b"WM_MID\n");
for _i in 0u64..16_384 {
rt::push_bytes(&mut clean, filler.as_bytes());
}
rt::push_bytes(&mut clean, b"WM_TAIL");
match rt::sys::fs::write(&rt::path::join(&mdir, "clean.txt"), &clean) { Ok(v) => v, Err(e) => break 'defer_28 Err(e.into()) };
let mut lnul: Vec<u8> = vec![b'x'; (HUGE + 128) as usize];
lnul[0] = b'W';
lnul[1] = b'M';
lnul[2] = b'_';
lnul[3] = b'\n';
lnul[READ_BLOCK as usize] = 0;
lnul[(CHUNK + 8) as usize] = b'\n';
match rt::sys::fs::write(&rt::path::join(&mdir, "nul64k.txt"), &lnul) { Ok(v) => v, Err(e) => break 'defer_28 Err(e.into()) };
let mut bom: Vec<u8> = vec![b'b'; (HUGE + 64) as usize];
bom[0] = 0xEF;
bom[1] = 0xBB;
bom[2] = 0xBF;
bom[3] = b'W';
bom[4] = b'M';
bom[5] = b'_';
bom[6] = b'\n';
match rt::sys::fs::write(&rt::path::join(&mdir, "bom.txt"), &bom) { Ok(v) => v, Err(e) => break 'defer_28 Err(e.into()) };
let modes: &[&[Str]] = &[&[Str::lit("--no-ignore"), Str::lit("--sort"), Str::lit("path"), Str::lit("-H"), Str::lit("-c"), Str::lit("-F"), Str::lit("WM_")], &[Str::lit("--no-ignore"), Str::lit("--sort"), Str::lit("path"), Str::lit("-H"), Str::lit("-n"), Str::lit("-F"), Str::lit("WM_")], &[Str::lit("--no-ignore"), Str::lit("--sort"), Str::lit("path"), Str::lit("-l"), Str::lit("-F"), Str::lit("WM_")], &[Str::lit("--no-ignore"), Str::lit("--sort"), Str::lit("path"), Str::lit("--files-without-match"), Str::lit("-F"), Str::lit("WM_")], &[Str::lit("--no-ignore"), Str::lit("--sort"), Str::lit("path"), Str::lit("-H"), Str::lit("-c"), Str::lit("-m"), Str::lit("2"), Str::lit("-F"), Str::lit("WM_")]];
for &argv in modes.iter() {
let mut o_on: Options = match argv_opts(argv) { Ok(v) => v, Err(e) => break 'defer_28 Err(e.into()) };
o_on.walk_mmap = true;
let mut o_off: Options = match argv_opts(argv) { Ok(v) => v, Err(e) => break 'defer_28 Err(e.into()) };
o_off.walk_mmap = false;
let (m1, e1, t1, s1) = match run_par_dir(&mdir, &o_on, false, 1) { Ok(v) => v, Err(e) => break 'defer_28 Err(e.into()) };
let (m2, e2, t2, s2) = match run_par_dir(&mdir, &o_off, false, 1) { Ok(v) => v, Err(e) => break 'defer_28 Err(e.into()) };
assert!(m1 == m2 && !e1 && !e2 && t1.lines == t2.lines && s1 == s2);
let (m3, e3, t3, s3) = match run_par_dir(&mdir, &o_on, false, 4) { Ok(v) => v, Err(e) => break 'defer_28 Err(e.into()) };
let (m4, e4, t4, s4) = match run_par_dir(&mdir, &o_off, false, 4) { Ok(v) => v, Err(e) => break 'defer_28 Err(e.into()) };
assert!(m3 == m4 && !e3 && !e4 && t3.lines == t4.lines && s3 == s4);
}
// Flat-striped mapped path (>= FLAT_STRIPE_MIN): clean + late-NUL parity.
let fdir: Str = rt::path::join(&root, "fs");
match rt::os::mkdir_all(&fdir) { Ok(v) => v, Err(e) => break 'defer_28 Err(e.into()) };
let fsz: u64 = FLAT_STRIPE_MIN + 1024;
let mut f1: Vec<u8> = vec![b'a'; fsz as usize];
f1[0] = b'W';
f1[1] = b'M';
f1[2] = b'_';
f1[3] = b'\n';
let mut k: u64 = 1024;
while k < fsz {
f1[k as usize] = b'\n';
k += 1024;
}
match rt::sys::fs::write(&rt::path::join(&fdir, "a.txt"), &f1) { Ok(v) => v, Err(e) => break 'defer_28 Err(e.into()) };
let mut f2: Vec<u8> = vec![b'b'; fsz as usize];
f2[0] = b'W';
f2[1] = b'M';
f2[2] = b'_';
f2[3] = b'\n';
f2[(CHUNK + 5) as usize] = 0;
let mut j: u64 = 1024;
while j < fsz {
f2[j as usize] = b'\n';
j += 1024;
}
match rt::sys::fs::write(&rt::path::join(&fdir, "b.txt"), &f2) { Ok(v) => v, Err(e) => break 'defer_28 Err(e.into()) };
let mut fc_on: Options = match argv_opts(&[Str::lit("--no-ignore"), Str::lit("--sort"), Str::lit("path"), Str::lit("-H"), Str::lit("-c"), Str::lit("-F"), Str::lit("WM_")]) { Ok(v) => v, Err(e) => break 'defer_28 Err(e.into()) };
fc_on.walk_mmap = true;
let mut fc_off: Options = match argv_opts(&[Str::lit("--no-ignore"), Str::lit("--sort"), Str::lit("path"), Str::lit("-H"), Str::lit("-c"), Str::lit("-F"), Str::lit("WM_")]) { Ok(v) => v, Err(e) => break 'defer_28 Err(e.into()) };
fc_off.walk_mmap = false;
let (fm1, fe1, ft1, fs1) = match run_par_dir(&fdir, &fc_on, false, 4) { Ok(v) => v, Err(e) => break 'defer_28 Err(e.into()) };
let (fm2, fe2, ft2, fs2) = match run_par_dir(&fdir, &fc_off, false, 4) { Ok(v) => v, Err(e) => break 'defer_28 Err(e.into()) };
assert!(fm1 && fm1 == fm2 && !fe1 && !fe2 && ft1.lines == 1 && ft2.lines == 1 && fs1 == fs2);
// Late NUL after carry-shifted read (109226 * "xx\n" + "x\0"): Flush mode must abort cleanly (.None) before flushing.
if cfg!(target_os = "linux") {
let lsz: u64 = HUGE;
let mut lbuf: Vec<u8> = vec![b'x'; lsz as usize];
let mut li: u64 = 0;
while li < 109226 {
lbuf[(li * 3 + 2) as usize] = b'\n';
li += 1;
}
lbuf[(109226 * 3 + 1) as usize] = 0;
let lp: Str = rt::path::join(&root, "late_flush.txt");
match rt::sys::fs::write(&lp, &lbuf) { Ok(v) => v, Err(e) => break 'defer_28 Err(e.into()) };
let mut lo: Options = match argv_opts(&[Str::lit("-j1"), Str::lit("--block-buffered"), Str::lit("-I"), Str::lit("-F"), Str::lit("x")]) { Ok(v) => v, Err(e) => break 'defer_28 Err(e.into()) };
lo.walk_mmap = true;
let le: Engine = match Engine::new(&lo) { Ok(v) => v, Err(e) => break 'defer_28 Err(e.into()) };
let lfd: Fd = match rt::os::open(&lp, rt::os::O_RDONLY, 0) { Ok(v) => v, Err(e) => break 'defer_28 Err(e.into()) };
let _lfd_guard = Scoped::new(lfd, rt::os::close_quiet);
let mut lc: Bytes = Bytes::new();
let mut lsink: Bytes = Bytes::new();
let mut lctx: Ctx = Ctx::new(0, 0);
let lshape: Shape = file_shape(&lo);
let lpaint: Paint = make_paint(lp.as_bytes(), &lo, false, lshape);
let lres: Option<FileHit> = match try_search_walked_huge_mapped(lp.as_bytes(), &lo, &le, lfd, lsz, &mut lc, &mut lsink, &mut lctx, &lpaint, lshape, SinkMode::Flush) { Ok(v) => v, Err(e) => break 'defer_28 Err(e.into()) };
assert!(matches!(lres, None) && lsink.is_empty());
};
Ok(())
};
t_cleanup(&root);
end_28__
}
});
}

pub(crate) fn l1_read_fifo_chunks(dir: &DirFd, root: &str, name: &str, script: &str, scratch: &mut Bytes, policy: ReadPolicy) -> Result<Load, IoError> {
let fifo: Str = rt::path::join(root, name);
let mut mk: Command = rt::sys::command("/usr/bin/env");
rt::sys::arg(&mut mk, "sh");
rt::sys::arg(&mut mk, "-c");
rt::sys::arg(&mut mk, &rt::text(&[&"mkfifo '", &fifo, &"' && ( ( (", &script, &") > '", &fifo, &"' ) </dev/null >/dev/null 2>&1 & )"]));
let _ = rt::sys::process::run_status(&mk)?;
let nb: Bytes = make_cstr_bytes(&name.as_bytes().to_vec());
Ok(lean_read_in_dir(dir, &nb, 0, name.len() as u64, scratch, policy, true))
}

pub(crate) fn l1_drain_huge_decoded(load: Load, scratch: &mut Bytes) -> Option<Bytes> {
match load {
Load::Huge { fd, size } => {
let _fd_guard = Scoped::new(fd, rt::os::close_quiet);
if size != 0 {
return None;
}
let ok: bool = match 'try_40: {
loop {
if (match rt::bytes::bytes_::read_from_fd(scratch, fd, READ_BLOCK) { Ok(v) => v, Err(e) => break 'try_40 Err(e) }) == 0 {
break;
}
}
Ok(true)
} { Ok(v) => v, Err(Errno { .. }) => false, };
if !ok {
return None;
}
let (mut tc, bskip) = Transcoder::sniff(Encoding::Auto, scratch);
if !tc.needs_decode() {
return None;
}
let mut out: Bytes = Bytes::new();
let rv = &*scratch;
if rv.len() as u64 > bskip {
tc.decode_chunk(&rv[bskip as usize..rv.len()], true, &mut out);
}
Some(out)
},
other => {
let _ = close_load(other);
None
},
}
}

#[test]
fn l1_lean_read_in_dir_does_not_truncate_short_read_bom_files_or_miss_split_boms() {
rt::testing::check(|| {
{
let _layer_44 = rt::sys::SystemFs::provide();
let _layer_45 = rt::sys::SystemProcess::provide();

let root: Str = rt::os::temp_dir("/tmp", "b2_bgrep_bom_short")?;
let end_42__ = 'defer_42: {
let dir: DirFd = match rt::DirFd::open_dir(&root) { Ok(v) => v, Err(e) => break 'defer_42 Err(e.into()) };
let mut dir_scope = Scoped::new(dir, rt::DirFd::close_quiet);
let dir = &mut *dir_scope;
let policy: ReadPolicy = ReadPolicy { binary: BinaryScan::Check, encoding: Encoding::Auto, known_size: None, expect_reg: true };
let mut scratch: Bytes = Bytes::with_capacity(READ_BLOCK as usize);
// 1. UTF-8 BOM + head, then TAIL, then EOF (trust_short=true must not stop on the short head).
let t1: LoadTag = close_load(match l1_read_fifo_chunks(dir, &root, "utf8_short.fifo", "/usr/bin/env printf '\\357\\273\\277x\\n'; sleep 0.15; /usr/bin/env printf 'TAIL\\n'", &mut scratch, policy) { Ok(v) => v, Err(e) => break 'defer_42 Err(e.into()) });
assert!(matches!(t1, LoadTag::Whole) && &scratch == b"x\nTAIL\n");
// 2. Three chunks (verifies continuation past the first probe read).
let t2: LoadTag = close_load(match l1_read_fifo_chunks(dir, &root, "utf8_3chunk.fifo", "/usr/bin/env printf '\\357\\273\\277x\\n'; sleep 0.15; /usr/bin/env printf 'MID\\n'; sleep 0.15; /usr/bin/env printf 'TAIL\\n'", &mut scratch, policy) { Ok(v) => v, Err(e) => break 'defer_42 Err(e.into()) });
assert!(matches!(t2, LoadTag::Whole) && &scratch == b"x\nMID\nTAIL\n");
// 3. Split UTF-8 BOM: EF | BB BF x\n | TAIL\n.
let t3: LoadTag = close_load(match l1_read_fifo_chunks(dir, &root, "utf8_split1.fifo", "/usr/bin/env printf '\\357'; sleep 0.15; /usr/bin/env printf '\\273\\277x\\n'; sleep 0.15; /usr/bin/env printf 'TAIL\\n'", &mut scratch, policy) { Ok(v) => v, Err(e) => break 'defer_42 Err(e.into()) });
assert!(matches!(t3, LoadTag::Whole) && &scratch == b"x\nTAIL\n");
// 4. Split UTF-8 BOM: EF BB | BF x\n | TAIL\n.
let t4: LoadTag = close_load(match l1_read_fifo_chunks(dir, &root, "utf8_split2.fifo", "/usr/bin/env printf '\\357\\273'; sleep 0.15; /usr/bin/env printf '\\277x\\n'; sleep 0.15; /usr/bin/env printf 'TAIL\\n'", &mut scratch, policy) { Ok(v) => v, Err(e) => break 'defer_42 Err(e.into()) });
assert!(matches!(t4, LoadTag::Whole) && &scratch == b"x\nTAIL\n");
// 5. Split UTF-8 BOM one byte at a time: EF | BB | BF | TAIL\n.
let t5: LoadTag = close_load(match l1_read_fifo_chunks(dir, &root, "utf8_split111.fifo", "/usr/bin/env printf '\\357'; sleep 0.15; /usr/bin/env printf '\\273'; sleep 0.15; /usr/bin/env printf '\\277'; sleep 0.15; /usr/bin/env printf 'TAIL\\n'", &mut scratch, policy) { Ok(v) => v, Err(e) => break 'defer_42 Err(e.into()) });
assert!(matches!(t5, LoadTag::Whole) && &scratch == b"TAIL\n");
// 6. Truncated potential BOMs hit EOF cleanly without stripping.
let t6: LoadTag = close_load(match l1_read_fifo_chunks(dir, &root, "trunc1.fifo", "/usr/bin/env printf '\\357'", &mut scratch, policy) { Ok(v) => v, Err(e) => break 'defer_42 Err(e.into()) });
assert!(matches!(t6, LoadTag::Whole) && scratch.len() == 1 && scratch[0] == 0xEF);
let t7: LoadTag = close_load(match l1_read_fifo_chunks(dir, &root, "trunc2.fifo", "/usr/bin/env printf '\\357'; sleep 0.15; /usr/bin/env printf '\\273'", &mut scratch, policy) { Ok(v) => v, Err(e) => break 'defer_42 Err(e.into()) });
assert!(matches!(t7, LoadTag::Whole) && scratch.len() == 2 && scratch[0] == 0xEF && scratch[1] == 0xBB);
// 7. Split UTF-16LE BOM: FF | FE x\0 \n\0 | TAIL\n (UTF-16LE); transcoded non-regular
// FIFOs now hand off Load.Huge { size: 0 } for streaming decode even when expect_reg: true.
let l8: Load = match l1_read_fifo_chunks(dir, &root, "utf16le_split.fifo", "/usr/bin/env printf '\\377'; sleep 0.15; /usr/bin/env printf '\\376x\\000\\n\\000'; sleep 0.15; /usr/bin/env printf 'T\\000A\\000I\\000L\\000\\n\\000'", &mut scratch, policy) { Ok(v) => v, Err(e) => break 'defer_42 Err(e.into()) };
let d8: Option<Bytes> = l1_drain_huge_decoded(l8, &mut scratch);
let Some(dec8) = &d8 else {
assert!(false);
break 'defer_42 Ok(());
};
assert!(dec8 == b"x\nTAIL\n");
// 8. Split UTF-16BE BOM: FE | FF \0x \0\n | TAIL\n (UTF-16BE).
let l9: Load = match l1_read_fifo_chunks(dir, &root, "utf16be_split.fifo", "/usr/bin/env printf '\\376'; sleep 0.15; /usr/bin/env printf '\\377\\000x\\000\\n'; sleep 0.15; /usr/bin/env printf '\\000T\\000A\\000I\\000L\\000\\n'", &mut scratch, policy) { Ok(v) => v, Err(e) => break 'defer_42 Err(e.into()) };
let d9: Option<Bytes> = l1_drain_huge_decoded(l9, &mut scratch);
let Some(dec9) = &d9 else {
assert!(false);
break 'defer_42 Ok(());
};
assert!(dec9 == b"x\nTAIL\n");
// 8b. Small regular UTF-16LE and UTF-16BE files still finish whole via finish_read_transcoded_fd.
let le_reg: Str = Str::lit("utf16le_reg.txt");
let mut le_b: Bytes = Bytes::with_capacity(32);
rt::push_byte(&mut le_b, 0xFF);
rt::push_byte(&mut le_b, 0xFE);
l1_push_u16le(&mut le_b, "x\nTAIL\n");
match rt::sys::fs::write(&rt::path::join(&root, &le_reg), &le_b) { Ok(v) => v, Err(e) => break 'defer_42 Err(e.into()) };
let le_nb: Bytes = make_cstr_bytes(&le_reg.as_bytes().to_vec());
let le_load: Load = lean_read_in_dir(dir, &le_nb, 0, le_reg.len() as u64, &mut scratch, policy, true);
let le_tag: LoadTag = close_load(le_load);
assert!(matches!(le_tag, LoadTag::Whole) && &scratch == b"x\nTAIL\n");
let be_reg: Str = Str::lit("utf16be_reg.txt");
let mut be_b: Bytes = Bytes::with_capacity(32);
rt::push_byte(&mut be_b, 0xFE);
rt::push_byte(&mut be_b, 0xFF);
let be_text: Str = Str::lit("x\nTAIL\n");
for i in 0..be_text.len() as u64 {
rt::push_byte(&mut be_b, 0);
rt::push_byte(&mut be_b, be_text.as_bytes()[i as usize]);
}
match rt::sys::fs::write(&rt::path::join(&root, &be_reg), &be_b) { Ok(v) => v, Err(e) => break 'defer_42 Err(e.into()) };
let be_nb: Bytes = make_cstr_bytes(&be_reg.as_bytes().to_vec());
let be_load: Load = lean_read_in_dir(dir, &be_nb, 0, be_reg.len() as u64, &mut scratch, policy, true);
let be_tag: LoadTag = close_load(be_load);
assert!(matches!(be_tag, LoadTag::Whole) && &scratch == b"x\nTAIL\n");
// 9. Non-BOM 0xEF prefix is preserved and read to EOF.
let t10: LoadTag = close_load(match l1_read_fifo_chunks(dir, &root, "nonbom.fifo", "/usr/bin/env printf '\\357'; sleep 0.15; /usr/bin/env printf 'AB\\n'", &mut scratch, policy) { Ok(v) => v, Err(e) => break 'defer_42 Err(e.into()) });
assert!(matches!(t10, LoadTag::Whole) && scratch.len() == 4 && scratch[0] == 0xEF && &(&scratch)[1..4] == b"AB\n");
// 10. expect_reg=false also reads past the short UTF-8 BOM head to EOF.
let noreg: ReadPolicy = ReadPolicy { binary: BinaryScan::Check, encoding: Encoding::Auto, known_size: None, expect_reg: false };
let t11: LoadTag = close_load(match l1_read_fifo_chunks(dir, &root, "utf8_short_noreg.fifo", "/usr/bin/env printf '\\357\\273\\277x\\n'; sleep 0.15; /usr/bin/env printf 'TAIL\\n'", &mut scratch, noreg) { Ok(v) => v, Err(e) => break 'defer_42 Err(e.into()) });
assert!(matches!(t11, LoadTag::Whole) && &scratch == b"x\nTAIL\n");
Ok(())
};
t_cleanup(&root);
end_42__
}
});
}

#[test]
fn find_uni_fold_small_2_needle_tail_with_fwd_pad_falls_back_to_scalar() {
rt::testing::check(|| {
let n0_opt: Option<FoldNeedle> = build_fold_needle(b"\xC3\xA9abz");
let n1_opt: Option<FoldNeedle> = build_fold_needle(b"\xC3\xBCcdq");
let Some(n0) = &n0_opt else {
assert!(false);
return Ok(());
};
let Some(n1) = &n1_opt else {
assert!(false);
return Ok(());
};
assert!(n0.has_sec && n0.sec_off > n0.anchor_min_off);
let min_off: u64 = if n0.anchor_min_off < n1.anchor_min_off {
n0.anchor_min_off
} else {
n1.anchor_min_off
};
let fwd0: u64 = n0.sec_off - n0.anchor_min_off;
let fwd1: u64 = if n1.has_sec && n1.sec_off > n1.anchor_min_off {
n1.sec_off - n1.anchor_min_off
} else {
0
};
let fwd_pad: u64 = if fwd0 > fwd1 {
fwd0
} else {
fwd1
};
assert!(fwd_pad > 0);
let fns: [FoldNeedle; 2] = [n0.clone(), n1.clone()];
for rem in 64u64..=(64 + fwd_pad + 2) {
let total: u64 = min_off + rem;
let miss: Vec<u8> = vec![b'.'; total as usize];
assert!(matches!(find_uni_fold_small(&miss, 0, total, &fns, false), None));
let mut hit: Vec<u8> = vec![b'.'; total as usize];
let pos: u64 = total - 5;
// Uppercase "ÉABZ" at tail so scalar fallback must match it.
hit[pos as usize] = 0xC3;
hit[(pos + 1) as usize] = 0x89;
hit[(pos + 2) as usize] = b'A';
hit[(pos + 3) as usize] = b'B';
hit[(pos + 4) as usize] = b'Z';
let got: Option<Submatch> = find_uni_fold_small(&hit, 0, total, &fns, false);
assert!(matches!(got, Some(sm) if sm.start == pos && sm.end == pos + 5));
}
Ok(())
});
}

#[test]
fn align_up_read_block_rounds_up_to_read_block_and_clamps_to_size() {
rt::testing::check(|| {
assert_eq!(align_up_read_block(0, HUGE), 0);
assert_eq!(align_up_read_block(1, HUGE), READ_BLOCK);
assert_eq!(align_up_read_block(READ_BLOCK - 1, HUGE), READ_BLOCK);
assert_eq!(align_up_read_block(READ_BLOCK, HUGE), READ_BLOCK);
assert_eq!(align_up_read_block(READ_BLOCK + 1, HUGE), READ_BLOCK * 2);
assert_eq!(align_up_read_block(HUGE - 1, HUGE), HUGE);
assert_eq!(align_up_read_block(HUGE, HUGE), HUGE);
assert_eq!(align_up_read_block(HUGE + 99, HUGE), HUGE);
assert_eq!(align_up_read_block(READ_BLOCK + 5, READ_BLOCK + 10), READ_BLOCK + 10);
Ok(())
});
}

#[test]
fn smallquad_shared_pair_simd_matches_scalar_scan() {
rt::testing::check(|| {
let sets: &[Vec<Vec<u8>>] = &[vec![text("500"), text("501"), text("502"), text("503")], vec![text("500"), text("501"), text("502"), text("404")], vec![text("500"), text("501"), text("404"), text("302")], vec![text("500"), text("404"), text("302"), text("200")], vec![text("5a"), text("5b"), text("5c"), text("5d")], vec![text("q0x"), text("q1x"), text("q2x"), text("q3x")]];
let offs: &[u64] = &[0, 1, 31, 32, 33, 63, 64, 65, 127, 128, 129];
let decoy: &[u8] = b"504 509 5x 409 309 209 q0y q9x 50 ";
for ns in sets.iter() {
let plan: AltPlan = AltPlan::build(&rt::clone_vec(ns), false);
let Some(sq) = plan.small_quad else {
assert!(false);
return Ok(());
};
let slot = &plan.slot[..];
let mut miss: Bytes = Bytes::with_capacity(512);
while miss.len() < 300 {
rt::push_bytes(&mut miss, decoy);
}
let mv = &miss[..];
assert!(matches!(alt_next_quad_exact(mv, 0, sq, &plan, false), None));
assert!(matches!(alt_next_quad_exact(mv, 0, sq, &plan, true), None));
for needle in ns.iter() {
let nv = needle;
for &off in offs.iter() {
let mut hay: Bytes = Bytes::with_capacity((off + nv.len() as u64 + 200) as usize);
for k in 0u64..off {
rt::push_byte(&mut hay, if k % 3 == 0 {
b'5'
} else {
b'.'
});
}
rt::push_bytes(&mut hay, nv);
for _k in 0u64..160 {
rt::push_byte(&mut hay, b'.');
}
let hv = &hay[..];
let starts: u64 = hv.len() as u64 - plan.min_len + 1;
for &word in [false, true].iter() {
let want: Option<Submatch> = alt_scan_scalar(hv, 0, starts, &plan, slot, word);
let got: Option<Submatch> = alt_next_quad_exact(hv, 0, sq, &plan, word);
match (want, got) {
(None, None) => {},
(Some(w), Some(g)) => {
assert_eq!(g.start, w.start);
assert_eq!(g.end, w.end);
},
_ => { assert!(false); },
}
}
}
}
}
// Pin preconditions on shared-pair sets and cover !has_c2, <32-byte tails, EOF hits, and from > 0.
let p50x: AltPlan = AltPlan::build(&vec![text("500"), text("501"), text("502"), text("503")], false);
let Some(sq50x) = p50x.small_quad else {
assert!(false);
return Ok(());
};
assert!(sq50x.a0 == sq50x.a1 && sq50x.a0 == sq50x.a2 && sq50x.a0 == sq50x.a3);
assert!(sq50x.b0 == sq50x.b1 && sq50x.b0 == sq50x.b2 && sq50x.b0 == sq50x.b3);
assert!(sq50x.rare_c0);
assert!(sq50x.has_c2);
let pqx: AltPlan = AltPlan::build(&vec![text("q0x"), text("q1x"), text("q2x"), text("q3x")], false);
let Some(sqqx) = pqx.small_quad else {
assert!(false);
return Ok(());
};
assert!(sqqx.a0 == sqqx.a1 && sqqx.a0 == sqqx.a2 && sqqx.a0 == sqqx.a3);
assert!(sqqx.b0 == sqqx.b1 && sqqx.b0 == sqqx.b2 && sqqx.b0 == sqqx.b3);
assert!(sqqx.rare_c0);
assert!(sqqx.has_c2);
let p2: AltPlan = AltPlan::build(&vec![text("50"), text("500"), text("501"), text("502")], false);
let Some(sq2) = p2.small_quad else {
assert!(false);
return Ok(());
};
assert!(sq2.a0 == sq2.a1 && sq2.a0 == sq2.a2 && sq2.a0 == sq2.a3);
assert!(sq2.b0 == sq2.b1 && sq2.b0 == sq2.b2 && sq2.b0 == sq2.b3);
assert!(sq2.rare_c0);
assert!(!sq2.has_c2);
let tiny: &[u8] = b"x50 50";
let Some(t_any) = alt_next_quad_exact(tiny, 0, sq2, &p2, false) else {
assert!(false);
return Ok(());
};
assert_eq!(t_any.start, 1);
assert_eq!(t_any.end, 3);
let Some(t_word) = alt_next_quad_exact(tiny, 0, sq2, &p2, true) else {
assert!(false);
return Ok(());
};
assert_eq!(t_word.start, 4);
assert_eq!(t_word.end, 6);
let Some(t_from) = alt_next_quad_exact(tiny, 2, sq2, &p2, false) else {
assert!(false);
return Ok(());
};
assert_eq!(t_from.start, 4);
assert_eq!(t_from.end, 6);
assert!(matches!(alt_next_quad_exact(tiny, 5, sq2, &p2, false), None));
// >64-byte haystack with an earlier match skipped by `from > 0` and a match at exact EOF.
let mut tail_buf: Bytes = Bytes::with_capacity(128);
rt::push_bytes(&mut tail_buf, b"500 ");
for _k in 0u64..70 {
rt::push_byte(&mut tail_buf, b'.');
}
rt::push_bytes(&mut tail_buf, b"509.503");
let tv = &tail_buf[..];
let Some(tail_hit) = alt_next_quad_exact(tv, 3, sq50x, &p50x, true) else {
assert!(false);
return Ok(());
};
assert_eq!(tail_hit.start, tv.len() as u64 - 3);
assert_eq!(tail_hit.end, tv.len() as u64);
assert!(matches!(alt_next_quad_exact(b"509 502", 0, sq50x, &p50x, true), Some(Submatch { start: 4, end: 7 })));
assert!(matches!(alt_next_quad_exact(b"509 502", 5, sq50x, &p50x, false), None));
Ok(())
});
}
