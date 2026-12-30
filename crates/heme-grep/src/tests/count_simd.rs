//! `apps/bgrep/count_simd_tests.blood`.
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

pub(crate) fn t_raw_b(s: &str) -> Bytes {
let mut b: Bytes = Bytes::new();
rt::push_bytes(&mut b, s.as_bytes());
b
}

pub(crate) fn t_find_sub(hay: &[u8], needle: &[u8]) -> u64 {
if needle.is_empty() || hay.len() < needle.len() {
return hay.len() as u64;
}
for i in 0u64..=hay.len() as u64 - needle.len() as u64 {
if &hay[i as usize..(i + needle.len() as u64) as usize] == needle {
return i;
}
}
hay.len() as u64
}

pub(crate) fn ref_count_lines_naive(data: &[u8], needle: &[u8]) -> u64 {
let n: u64 = data.len() as u64;
let m: u64 = needle.len() as u64;
if m == 0 || n < m {
return 0;
}
let starts: u64 = n - m + 1;
let mut count: u64 = 0;
let mut matched: bool = false;
for i in 0u64..starts {
if data[i as usize] == NL {
matched = false;
} else if !matched && &data[i as usize..(i + m) as usize] == needle {
count += 1;
matched = true;
}
}
count
}

#[test]
fn count_literal_lines_simd_matches_naive_across_lengths_start_offsets_overlaps_and_multi_chunk_borrows() {
rt::testing::check(|| {
let needles: Vec<&[u8]> = vec![&b"x"[..], &b"fn"[..], &b"fn "[..], &b"hot,"[..], &b"hot,2"[..], &b"aaaaaa"[..], &b"0123456789abcdefX"[..]];
let mut sample: Bytes = Bytes::new();
for rep in 0u64..4 {
rt::push_bytes(&mut sample, b"redhot,21\nhot,hot,hot,2\naaaaaaaaaa\n");
rt::push_bytes(&mut sample, b"no match here at all on this reasonably long padding line 1234567890\n");
rt::push_bytes(&mut sample, b"fn compute(x) fn two()\n0123456789abcdefX-mid-0123456789abcdefX");
if rep % 2 == 0 {
rt::push_byte(&mut sample, NL);
} else {
rt::push_bytes(&mut sample, b"xxx\n");
}
}
// Single line > 200 bytes with match at byte 0 and second match at byte 204 (borrow across 3+ chunks).
rt::push_bytes(&mut sample, b"hot,");
for _ in 0u64..200 {
rt::push_byte(&mut sample, b"z"[0]);
}
rt::push_bytes(&mut sample, b"hot,2\nend-hot,2");
let data = &sample[..];
for ni in 0u64..needles.len() as u64 {
let nd = needles[ni as usize];
let pr: LitScanProbe = make_lit_probe(nd, false);
assert_eq!(count_literal_lines_simd(data, nd, pr), ref_count_lines_naive(data, nd));
for len in 0u64..=140 {
assert_eq!(count_literal_lines_simd(&data[..len as usize], nd, pr), ref_count_lines_naive(&data[..len as usize], nd));
}
for off in 0u64..=64 {
assert_eq!(count_literal_lines_simd(&data[off as usize..data.len()], nd, pr), ref_count_lines_naive(&data[off as usize..data.len()], nd));
}
}
Ok(())
});
}

#[test]
fn par_search_explicit_roots_matches_j1_lines_preserves_mixed_deferred_order_and_excludes_amplifying_modes() {
rt::testing::check(|| {
{
let _layer_13 = rt::sys::SystemFs::provide();
let _layer_14 = rt::sys::SystemEnv::provide();
let _layer_15 = rt::sys::SystemStdio::provide();
let _layer_16 = rt::sys::SystemProcess::provide();
let _layer_17 = rt::sys::clock::Live::provide();

let dir: Str = rt::os::temp_dir("/tmp", "b2_bgrep_par_exp")?;
let end_8__ = 'defer_8: {
let d1: Str = rt::text(&[&dir, &"/d1"]);
let d2: Str = rt::text(&[&dir, &"/d2"]);
match rt::sys::fs::create_dir(&d1) { Ok(v) => v, Err(e) => break 'defer_8 Err(e.into()) };
match rt::sys::fs::create_dir(&d2) { Ok(v) => v, Err(e) => break 'defer_8 Err(e.into()) };
match rt::sys::write_text(&rt::text(&[&d1, &"/n1.txt"]), "needle D1_MARK\n") { Ok(v) => v, Err(e) => break 'defer_8 Err(e.into()) };
match rt::sys::write_text(&rt::text(&[&d2, &"/n2.txt"]), "needle D2_MARK\n") { Ok(v) => v, Err(e) => break 'defer_8 Err(e.into()) };
// Huge (> 128 KiB) files must be deferred in Mode.Lines.
let big1_p: Str = rt::text(&[&dir, &"/big1.txt"]);
let big2_p: Str = rt::text(&[&dir, &"/big2.txt"]);
let mut b1: Bytes = Bytes::with_capacity(140_000);
rt::push_bytes(&mut b1, b"needle B1_MARK\n");
for _ in 0u64..14_000 {
rt::push_bytes(&mut b1, b"padding12\n");
}
match rt::sys::write_text(&big1_p.clone(), &(match bytes_to_str(&b1) { Ok(v) => v, Err(e) => break 'defer_8 Err(e.into()) })) { Ok(v) => v, Err(e) => break 'defer_8 Err(e.into()) };
let mut b2: Bytes = Bytes::with_capacity(140_000);
rt::push_bytes(&mut b2, b"needle B2_MARK\n");
for _ in 0u64..14_000 {
rt::push_bytes(&mut b2, b"padding12\n");
}
match rt::sys::write_text(&big2_p.clone(), &(match bytes_to_str(&b2) { Ok(v) => v, Err(e) => break 'defer_8 Err(e.into()) })) { Ok(v) => v, Err(e) => break 'defer_8 Err(e.into()) };
// Interleave dirs and deferred files: d1, big1, f0..f19, f0, d2, big2, missing.
let mut roots: Vec<Bytes> = Vec::new();
roots.push(t_raw_b(&d1));
roots.push(t_raw_b(&big1_p));
for i in 0u64..20 {
let p: Str = rt::text(&[&dir, &"/f", &i, &".txt"]);
match rt::sys::write_text(&p.clone(), &(if i % 2 == 0 {
rt::text(&[&"alpha\nneedle ", &i, &"\n"])
} else {
Str::lit("alpha\nbeta\n")
})) { Ok(v) => v, Err(e) => break 'defer_8 Err(e.into()) };
roots.push(t_raw_b(&p));
}
roots.push(t_raw_b(&rt::text(&[&dir, &"/f0.txt"])));
roots.push(t_raw_b(&d2));
roots.push(t_raw_b(&big2_p));
roots.push(t_raw_b(&rt::text(&[&dir, &"/missing.txt"])));
let mut opts: Options = Options::new();
opts.fixed = true;
opts.query = Str::lit("needle");
opts.patterns = vec![Str::lit("needle")];
opts.mode = Mode::Lines;
opts.with_filename = true;
opts.no_messages = true;
opts.no_ignore = true;
opts.roots = rt::clone_vec(&roots);
assert!(can_par_explicit_roots(&opts, false, 4, SinkMode::Buffer));
let mut ok_l: Options = copy_options(&opts);
ok_l.mode = Mode::List;
assert!(can_par_explicit_roots(&ok_l, false, 4, SinkMode::Buffer));
let mut ok_c: Options = copy_options(&opts);
ok_c.mode = Mode::Count;
assert!(can_par_explicit_roots(&ok_c, false, 4, SinkMode::Buffer));
let mut bad_vg: Options = copy_options(&opts);
bad_vg.vimgrep = true;
assert!(!can_par_explicit_roots(&bad_vg, false, 4, SinkMode::Buffer));
let mut bad_z: Options = copy_options(&opts);
bad_z.search_zip = true;
assert!(!can_par_explicit_roots(&bad_z, false, 4, SinkMode::Buffer));
let mut bad_h: Options = copy_options(&opts);
bad_h.heading = true;
assert!(!can_par_explicit_roots(&bad_h, false, 4, SinkMode::Buffer));
let mut bad_o: Options = copy_options(&opts);
bad_o.only_matching = true;
assert!(!can_par_explicit_roots(&bad_o, false, 4, SinkMode::Buffer));
let mut bad_cm: Options = copy_options(&opts);
bad_cm.mode = Mode::CountMatches;
assert!(!can_par_explicit_roots(&bad_cm, false, 4, SinkMode::Buffer));
let mut bad_cs: Options = copy_options(&opts);
bad_cs.mode = Mode::Count;
bad_cs.stats = true;
assert!(!can_par_explicit_roots(&bad_cs, false, 4, SinkMode::Buffer));
let mut bad_sep: Options = copy_options(&opts);
bad_sep.field_sep = FieldSep { custom: true, bytes: path_bytes(b"123456789") };
assert!(!can_par_explicit_roots(&bad_sep, false, 4, SinkMode::Buffer));
let mut bad_hl: Options = copy_options(&opts);
bad_hl.hyperlink = HyperlinkFormat::Default;
assert!(!can_par_explicit_roots(&bad_hl, false, 4, SinkMode::Buffer));
let mut bad_nc: Options = copy_options(&opts);
bad_nc.mode = Mode::Count;
bad_nc.null_data = true;
assert!(!can_par_explicit_roots(&bad_nc, false, 4, SinkMode::Buffer));
let mut bad_nl: Options = copy_options(&opts);
bad_nl.mode = Mode::List;
bad_nl.null_data = true;
assert!(!can_par_explicit_roots(&bad_nl, false, 4, SinkMode::Buffer));
let w_opts: Options = make_explicit_worker_opts(&opts);
assert!(w_opts.threads == 1 && w_opts.roots.is_empty());
let e: Engine = match Engine::new(&opts) { Ok(v) => v, Err(e) => break 'defer_8 Err(e.into()) };
let mut totals: Totals = Totals { searches: 0, matched_files: 0, bytes: 0, lines: 0, matches: 0, bytes_printed: 0, elapsed_ns: 0 };
let mut status: RunResult = RunResult { quiet: false, matched: false, had_error: false };
let mut sink: Bytes = Bytes::new();
let (dir_idxs, serial_idxs) = match par_search_explicit_roots(&roots, &w_opts, &e, false, 4, SinkMode::Buffer, &mut totals, &mut status, &mut sink) { Ok(v) => v, Err(e) => break 'defer_8 Err(e.into()) };
assert!(status.matched && status.had_error);
assert!(dir_idxs.len() == 2 && dir_idxs[0] == 0 && dir_idxs[1] == 23);
assert!(serial_idxs.len() == 2 && serial_idxs[0] == 1 && serial_idxs[1] == 24);
assert!(totals.lines == 11 && totals.searches == 21);
// Compare sorted output lines from parallel buffer against -j1 sequential on the 21 regular small files.
let mut par_lines: Vec<Str> = rt::text::split(&(match bytes_to_str(&sink) { Ok(v) => v, Err(e) => break 'defer_8 Err(e.into()) }), "\n");
let mut seq_sink: Bytes = Bytes::new();
let mut seq_totals: Totals = Totals { searches: 0, matched_files: 0, bytes: 0, lines: 0, matches: 0, bytes_printed: 0, elapsed_ns: 0 };
let mut seq_status: RunResult = RunResult { quiet: false, matched: false, had_error: false };
let mut sc: Bytes = Bytes::new();
let mut cx: Ctx = Ctx::new(0, 0);
for ri in 2u64..23 {
let _ = match search_one_seq(&roots[ri as usize], &opts, &e, false, PathOrigin::Explicit, &mut seq_totals, &mut seq_status, &mut sc, &mut seq_sink, &mut cx, SinkMode::Buffer) { Ok(v) => v, Err(e) => break 'defer_8 Err(e.into()) };
}
let mut seq_lines: Vec<Str> = rt::text::split(&(match bytes_to_str(&seq_sink) { Ok(v) => v, Err(e) => break 'defer_8 Err(e.into()) }), "\n");
rt::vec_::sort(&mut par_lines);
rt::vec_::sort(&mut seq_lines);
assert!(par_lines == seq_lines);
// Drain deferred operands: d1 must flush before big1, big1 before d2, d2 before big2.
let mut def_sink: Bytes = Bytes::new();
match drain_explicit_deferred(&roots, &dir_idxs, &serial_idxs, &opts, &e, false, 4, SinkMode::Buffer, &mut totals, &mut status, &mut sc, &mut def_sink, &mut cx) { Ok(v) => v, Err(e) => break 'defer_8 Err(e.into()) };
let dv = &def_sink[..];
let o_d1: u64 = t_find_sub(dv, b"D1_MARK");
let o_b1: u64 = t_find_sub(dv, b"B1_MARK");
let o_d2: u64 = t_find_sub(dv, b"D2_MARK");
let o_b2: u64 = t_find_sub(dv, b"B2_MARK");
assert!(o_d1 < o_b1 && o_b1 < o_d2 && o_d2 < o_b2 && o_b2 < dv.len() as u64);
Ok(())
};
{
let _ = rt::os::remove_all(&dir);

}
end_8__
}
});
}

#[test]
fn par_search_explicit_roots_preserves_earlier_matches_on_pcre_match_limit_whole_file_and_m1_streaming() {
rt::testing::check(|| {
{
let _layer_23 = rt::sys::SystemFs::provide();
let _layer_24 = rt::sys::SystemEnv::provide();
let _layer_25 = rt::sys::SystemStdio::provide();
let _layer_26 = rt::sys::SystemProcess::provide();

let dir: Str = rt::os::temp_dir("/tmp", "b2_bgrep_par_pcre")?;
let end_18__ = 'defer_18: {
let mut evil_b: Bytes = Bytes::with_capacity(43);
for _ in 0u64..40 {
rt::push_byte(&mut evil_b, b'a');
}
rt::push_bytes(&mut evil_b, b"!b\n");
let mut roots: Vec<Bytes> = Vec::new();
for i in 0u64..16 {
let p: Str = rt::text(&[&dir, &"/f", &i, &".txt"]);
if i == 7 || i == 15 {
match rt::sys::write_text(&p.clone(), &(match bytes_to_str(&evil_b) { Ok(v) => v, Err(e) => break 'defer_18 Err(e.into()) })) { Ok(v) => v, Err(e) => break 'defer_18 Err(e.into()) };
} else {
match rt::sys::write_text(&p, &rt::text(&[&"aabaa ", &i, &"\n"])) { Ok(v) => v, Err(e) => break 'defer_18 Err(e.into()) };
}
roots.push(t_raw_b(&p));
}
for &use_m1 in [false, true].iter() {
let mut opts: Options = if use_m1 {
match argv_opts(&[Str::lit("-H"), Str::lit("-N"), Str::lit("-m1"), Str::lit("-P"), Str::lit("--no-messages"), Str::lit("((a+)+)b\\1")]) { Ok(v) => v, Err(e) => break 'defer_18 Err(e.into()) }
} else {
match argv_opts(&[Str::lit("-H"), Str::lit("-N"), Str::lit("-P"), Str::lit("--no-messages"), Str::lit("((a+)+)b\\1")]) { Ok(v) => v, Err(e) => break 'defer_18 Err(e.into()) }
};
opts.mode = Mode::Lines;
let e: Engine = match Engine::new(&opts) { Ok(v) => v, Err(e) => break 'defer_18 Err(e.into()) };
assert!(is_direct_human(&opts, false, file_shape(&opts)));
if use_m1 {
assert!(is_early_stream(&opts, file_shape(&opts)));
}
let w_opts: Options = make_explicit_worker_opts(&opts);
let mut totals: Totals = Totals { searches: 0, matched_files: 0, bytes: 0, lines: 0, matches: 0, bytes_printed: 0, elapsed_ns: 0 };
let mut status: RunResult = RunResult { quiet: false, matched: false, had_error: false };
let mut sink: Bytes = Bytes::new();
let _ = match par_search_explicit_roots(&roots, &w_opts, &e, false, 2, SinkMode::Buffer, &mut totals, &mut status, &mut sink) { Ok(v) => v, Err(e) => break 'defer_18 Err(e.into()) };
assert!(status.matched && status.had_error);
let sv = &sink[..];
for i in 0u64..16 {
if i != 7 && i != 15 {
let tag: Str = rt::text(&[&"aabaa ", &i, &"\n"]);
assert!(t_find_sub(sv, tag.as_bytes()) < sv.len() as u64);
}
}
}
// Verify run_explicit_worker buffers non-EPIPE diagnostics into errs when no_messages is false.
let mut e_opts: Options = match argv_opts(&[Str::lit("-H"), Str::lit("-N"), Str::lit("-P"), Str::lit("((a+)+)b\\1")]) { Ok(v) => v, Err(e) => break 'defer_18 Err(e.into()) };
e_opts.mode = Mode::Lines;
let ew_opts: Options = make_explicit_worker_opts(&e_opts);
let e_eng: Engine = match Engine::new(&e_opts) { Ok(v) => v, Err(e) => break 'defer_18 Err(e.into()) };
let ni: Atomic<u64> = rt::Atomic::<u64>::new(0);
let sf: Atomic<u64> = rt::Atomic::<u64>::new(0);
let mx: Mutex<i32> = rt::Mutex::new(0);
let wout: ExplicitWorkerOut = run_explicit_worker(&roots, &ew_opts, &e_eng, false, SinkMode::Buffer, 16, &ni, &sf, &mx);
let _ = rt::Atomic::<u64>::into_inner(ni);
let _ = rt::Atomic::<u64>::into_inner(sf);
let first_err: i32 = rt::Mutex::<i32>::into_inner(mx);
assert!(first_err == 0 && wout.had_error && wout.matched && wout.errs.len() == 2);
assert!(wout.errs[0].code == ERR_PCRE_MATCH_LIMIT && wout.errs[1].code == ERR_PCRE_MATCH_LIMIT);
Ok(())
};
{
let _ = rt::os::remove_all(&dir);

}
end_18__
}
});
}

#[test]
fn try_par_pread_count_fast_counts_2_mib_file_falls_back_on_long_line_and_lets_pcre_error_override_earlier_fallback() {
rt::testing::check(|| {
{
let _layer_39 = rt::sys::SystemFs::provide();

let dir: Str = rt::os::temp_dir("/tmp", "b2_bgrep_pfast")?;
let end_27__ = 'defer_27: {
let p_ok: Str = rt::text(&[&dir, &"/ok.txt"]);
let mut buf: Bytes = Bytes::with_capacity(2_200_000);
for _ in 0u64..220_000 {
rt::push_bytes(&mut buf, b"redhot,21\n");
}
match rt::sys::write_text(&p_ok.clone(), &(match bytes_to_str(&buf) { Ok(v) => v, Err(e) => break 'defer_27 Err(e.into()) })) { Ok(v) => v, Err(e) => break 'defer_27 Err(e.into()) };
let mut opts: Options = Options::new();
opts.fixed = true;
opts.query = Str::lit("hot,");
opts.patterns = vec![Str::lit("hot,")];
opts.mode = Mode::Count;
let e: Engine = match Engine::new(&opts) { Ok(v) => v, Err(e) => break 'defer_27 Err(e.into()) };
let fd: Fd = match rt::os::open(&p_ok, rt::os::O_RDONLY, 0) { Ok(v) => v, Err(e) => break 'defer_27 Err(e.into()) };
let end_29__ = 'defer_29: {
let got: Option<u64> = match try_par_pread_count_fast(fd.raw, buf.len() as u64, 4, &opts, &e) { Ok(v) => v, Err(e) => break 'defer_29 Err(e.into()) };
assert!(got == Some(220_000));
// Single 2.2 MiB line with no newline forces None fallback cleanly.
let p_long: Str = rt::text(&[&dir, &"/long.txt"]);
let mut lbuf: Bytes = Bytes::with_capacity(2_200_000);
for _ in 0u64..2_200_000 {
rt::push_byte(&mut lbuf, b'a');
}
match rt::sys::write_text(&p_long.clone(), &(match bytes_to_str(&lbuf) { Ok(v) => v, Err(e) => break 'defer_29 Err(e.into()) })) { Ok(v) => v, Err(e) => break 'defer_29 Err(e.into()) };
let lfd: Fd = match rt::os::open(&p_long, rt::os::O_RDONLY, 0) { Ok(v) => v, Err(e) => break 'defer_29 Err(e.into()) };
let end_31__ = 'defer_31: {
assert!(matches!(match try_par_pread_count_fast(lfd.raw, lbuf.len() as u64, 4, &opts, &e) { Ok(v) => v, Err(e) => break 'defer_31 Err(e.into()) }, None));
// Range 0 has an interior > PAR_WINDOW line (COUNT_RANGE_FALLBACK) with short boundary lines;
// range 3 has a PCRE match-limit line (ERR_PCRE_MATCH_LIMIT). Real error must win.
let p_mix: Str = rt::text(&[&dir, &"/mix.txt"]);
let mut mbuf: Bytes = Bytes::with_capacity(2_200_000);
for _ in 0u64..500 {
rt::push_bytes(&mut mbuf, b"x\n");
}
for _ in 0u64..(PAR_WINDOW + 1024) {
rt::push_byte(&mut mbuf, b'x');
}
rt::push_byte(&mut mbuf, NL);
while mbuf.len() < 2_100_000 {
rt::push_bytes(&mut mbuf, b"x\n");
}
for _ in 0u64..40 {
rt::push_byte(&mut mbuf, b'a');
}
rt::push_bytes(&mut mbuf, b"!b\n");
while mbuf.len() < 2_200_000 {
rt::push_bytes(&mut mbuf, b"x\n");
}
match rt::sys::write_text(&p_mix.clone(), &(match bytes_to_str(&mbuf) { Ok(v) => v, Err(e) => break 'defer_31 Err(e.into()) })) { Ok(v) => v, Err(e) => break 'defer_31 Err(e.into()) };
let p_opts: Options = match argv_opts(&[Str::lit("-c"), Str::lit("-P"), Str::lit("((a+)+)b\\1")]) { Ok(v) => v, Err(e) => break 'defer_31 Err(e.into()) };
let p_eng: Engine = match Engine::new(&p_opts) { Ok(v) => v, Err(e) => break 'defer_31 Err(e.into()) };
let mfd: Fd = match rt::os::open(&p_mix, rt::os::O_RDONLY, 0) { Ok(v) => v, Err(e) => break 'defer_31 Err(e.into()) };
let end_37__ = {
let err_code: i32 = match 'try_38: {
let _ = match try_par_pread_count_fast(mfd.raw, mbuf.len() as u64, 4, &p_opts, &p_eng) { Ok(v) => v, Err(e) => break 'try_38 Err(e) };
Ok(0)
} { Ok(v) => v, Err(Errno { code }) => code, };
assert_eq!(err_code, ERR_PCRE_MATCH_LIMIT);
Ok(())
};
rt::os::close_quiet(mfd);
end_37__
};
rt::os::close_quiet(lfd);
end_31__
};
rt::os::close_quiet(fd);
end_29__
};
{
let _ = rt::os::remove_all(&dir);

}
end_27__
}
});
}

pub(crate) fn t_flip_byte(src: &[u8], idx: u64, ch: u8) -> Bytes {
let mut out: Bytes = Bytes::with_capacity(src.len());
rt::push_bytes(&mut out, &src[..idx as usize]);
rt::push_byte(&mut out, ch);
rt::push_bytes(&mut out, &src[(idx + 1) as usize..src.len()]);
out
}

#[test]
fn count_literal_lines_simd_exhaustively_covers_offsets_lengths_0_130_needle_tiers_1_65_cross_lane_newlines_and_false_posit() {
rt::testing::check(|| {
let n1: &[u8] = b"q";
let n2: &[u8] = b"qr";
let n3: &[u8] = b"qrs";
let n4: &[u8] = b"qrst";
let n5: &[u8] = b"qrstu";
let n8: &[u8] = b"qrstuvwx";
let n9: &[u8] = b"qrstuvwxy";
let n16: &[u8] = b"qrstuvwxyz012345";
let n17: &[u8] = b"qrstuvwxyz0123456";
let n32: &[u8] = b"qrstuvwxyz0123456789abcdefghijkl";
let n64: &[u8] = b"qrstuvwxyz0123456789abcdefghijklmnopqrstuvwxyz0123456789abcdefgh";
let n65: &[u8] = b"qrstuvwxyz0123456789abcdefghijklmnopqrstuvwxyz0123456789abcdefghi";
let needles: Vec<&[u8]> = vec![n1, n2, n3, n4, n5, n8, n9, n16, n17, n32, n64, n65];
let pad: u64 = 200;
let boundary_starts: Vec<u64> = vec![31, 32, 33, 63, 64, 65, 95, 96, 127, 128, 129, 130, 191, 192];
let nls: Vec<u64> = vec![31, 32, 63, 64, 95, 96, 127, 128];
let mut empty: Bytes = Bytes::with_capacity(260);
for _ in 0u64..260 {
rt::push_byte(&mut empty, b'Z');
}
let ev = &empty[..];
for ni in 0u64..needles.len() as u64 {
let nd = needles[ni as usize];
let pr: LitScanProbe = make_lit_probe(nd, false);
// Reusable padded buffer: 'A'*200 + nd + 'B'*200 (neither 'A' nor 'B' occurs in any needle).
let mut big: Bytes = Bytes::with_capacity((pad + nd.len() as u64 + pad) as usize);
for _ in 0u64..pad {
rt::push_byte(&mut big, b'A');
}
rt::push_bytes(&mut big, nd);
for _ in 0u64..pad {
rt::push_byte(&mut big, b'B');
}
let bv = &big[..];
// Exhaustive match offsets 0..=130 across tight (starts = off + 1), +1-byte, and fixed (starts = 201) slices.
for off in 0u64..=130 {
assert_eq!(count_literal_lines_simd(&bv[(pad - off) as usize..(pad + nd.len() as u64) as usize], nd, pr), 1);
assert_eq!(count_literal_lines_simd(&bv[(pad - off) as usize..(pad + nd.len() as u64 + 1) as usize], nd, pr), 1);
assert_eq!(count_literal_lines_simd(&bv[(pad - off) as usize..(pad + nd.len() as u64 + (pad - off)) as usize], nd, pr), 1);
}
// Extra offsets past 128B loop boundary.
for &off in [191u64, 192u64].iter() {
assert_eq!(count_literal_lines_simd(&bv[(pad - off) as usize..(pad + nd.len() as u64) as usize], nd, pr), 1);
assert_eq!(count_literal_lines_simd(&bv[(pad - off) as usize..(pad + nd.len() as u64 + 1) as usize], nd, pr), 1);
assert_eq!(count_literal_lines_simd(&bv[(pad - off) as usize..(pad + nd.len() as u64 + (pad - off)) as usize], nd, pr), 1);
}
// Exhaustive buffer lengths 0..=130 starting on nd (and strict suffixes shorter than nd).
for tlen in 0u64..=130 {
let want: u64 = if tlen >= nd.len() as u64 {
1
} else {
0
};
assert_eq!(count_literal_lines_simd(&bv[pad as usize..(pad + tlen) as usize], nd, pr), want);
if tlen < nd.len() as u64 {
assert_eq!(count_literal_lines_simd(&bv[(pad + nd.len() as u64 - tlen) as usize..(pad + nd.len() as u64) as usize], nd, pr), 0);
}
}
// Exact boundary `starts` values with hit at start, middle, and final valid start position.
for si in 0u64..boundary_starts.len() as u64 {
let st: u64 = boundary_starts[si as usize];
let mid: u64 = st / 2;
let last: u64 = st - 1;
let blen: u64 = st + nd.len() as u64 - 1;
assert_eq!(count_literal_lines_simd(&bv[pad as usize..(pad + blen) as usize], nd, pr), 1);
assert_eq!(count_literal_lines_simd(&bv[(pad - mid) as usize..(pad - mid + blen) as usize], nd, pr), 1);
assert_eq!(count_literal_lines_simd(&bv[(pad - last) as usize..(pad - last + blen) as usize], nd, pr), 1);
}
// Two hits separated by a single newline right on a 32/64/128B boundary vs no newline.
for li in 0u64..nls.len() as u64 {
let nl_at: u64 = nls[li as usize];
if nl_at > nd.len() as u64 {
let mut with_nl: Bytes = Bytes::with_capacity(340);
let mut no_nl: Bytes = Bytes::with_capacity(340);
rt::push_bytes(&mut with_nl, nd);
rt::push_bytes(&mut no_nl, nd);
while (with_nl.len() as u64) < nl_at {
rt::push_byte(&mut with_nl, b'X');
rt::push_byte(&mut no_nl, b'X');
}
rt::push_byte(&mut with_nl, NL);
rt::push_byte(&mut no_nl, b'X');
rt::push_bytes(&mut with_nl, nd);
rt::push_bytes(&mut no_nl, nd);
while with_nl.len() < 260 + nd.len() {
rt::push_byte(&mut with_nl, b'Y');
rt::push_byte(&mut no_nl, b'Y');
}
assert_eq!(count_literal_lines_simd(&with_nl, nd, pr), 2);
assert_eq!(count_literal_lines_simd(&no_nl, nd, pr), 1);
}
}
// Exhaustive zero-match buffer lengths 0..=260.
for zlen in 0u64..=260 {
assert_eq!(count_literal_lines_simd(&ev[..zlen as usize], nd, pr), 0);
}
}
// False-positive pair-probe candidates in m = 5..=17 (accum_cand64_u32, u64, long).
let fp_needles: Vec<&[u8]> = vec![n5, n8, n9, n16, n17];
let fp_offs: Vec<u64> = vec![0, 31, 32, 63, 64, 127, 128];
for fi in 0u64..fp_needles.len() as u64 {
let nd = fp_needles[fi as usize];
let pr: LitScanProbe = make_lit_probe(nd, false);
for k in 0u64..nd.len() as u64 {
let decoy: Bytes = t_flip_byte(nd, k, b'*');
let dv = &decoy[..];
let total: u64 = 200 + nd.len() as u64;
for oi in 0u64..fp_offs.len() as u64 {
let off: u64 = fp_offs[oi as usize];
let mut b: Bytes = Bytes::with_capacity(total as usize);
for _ in 0u64..off {
rt::push_byte(&mut b, b'A');
}
rt::push_bytes(&mut b, dv);
while (b.len() as u64) < total {
rt::push_byte(&mut b, b'B');
}
assert_eq!(count_literal_lines_simd(&b, nd, pr), 0);
}
// Multiple decoys before a real match inside the same 64B chunk and across a newline.
let mut same_line: Bytes = Bytes::with_capacity(260);
rt::push_bytes(&mut same_line, dv);
while same_line.len() < 31 {
rt::push_byte(&mut same_line, b'A');
}
rt::push_bytes(&mut same_line, dv);
while same_line.len() < 63 {
rt::push_byte(&mut same_line, b'A');
}
rt::push_bytes(&mut same_line, nd);
while same_line.len() < 260 {
rt::push_byte(&mut same_line, b'B');
}
assert_eq!(count_literal_lines_simd(&same_line, nd, pr), 1);
let mut next_line: Bytes = Bytes::with_capacity(260);
rt::push_bytes(&mut next_line, dv);
while next_line.len() < 31 {
rt::push_byte(&mut next_line, b'A');
}
rt::push_byte(&mut next_line, NL);
rt::push_bytes(&mut next_line, nd);
rt::push_byte(&mut next_line, NL);
rt::push_bytes(&mut next_line, dv);
while next_line.len() < 260 {
rt::push_byte(&mut next_line, b'B');
}
assert_eq!(count_literal_lines_simd(&next_line, nd, pr), 1);
}
}
Ok(())
});
}

#[test]
fn pair_prefilter_and_2_3_way_alternation_match_across_0_130_256_320b_boundaries_short_tails_and_false_positives() {
rt::testing::check(|| {
let o_pair: Options = argv_opts(&[Str::lit("-c"), Str::lit("k..z")])?;
let e_pair: Engine = Engine::new(&o_pair)?;
let o_pair_i: Options = argv_opts(&[Str::lit("-c"), Str::lit("-i"), Str::lit("k..z")])?;
let e_pair_i: Engine = Engine::new(&o_pair_i)?;
let o_alt3: Options = argv_opts(&[Str::lit("-c"), Str::lit("foo|bar|baz")])?;
let e_alt3: Engine = Engine::new(&o_alt3)?;
let o_pair2: Options = argv_opts(&[Str::lit("-c"), Str::lit("foobar|bazqux")])?;
let e_pair2: Engine = Engine::new(&o_pair2)?;
let o_trip3: Options = argv_opts(&[Str::lit("-c"), Str::lit("foobar|barbaz|bazqux")])?;
let e_trip3: Engine = Engine::new(&o_trip3)?;
let extra_offs: Vec<u64> = vec![255, 256, 257, 319, 320];
for step in 0u64..136 {
let off: u64 = if step <= 130 {
step
} else {
extra_offs[(step - 131) as usize]
};
let br3: &[u8] = if step % 3 == 0 {
&b"foo"[..]
} else if step % 3 == 1 {
&b"bar"[..]
} else {
&b"baz"[..]
};
let br6: &[u8] = if step % 3 == 0 {
&b"foobar"[..]
} else if step % 3 == 1 {
&b"barbaz"[..]
} else {
&b"bazqux"[..]
};
let br2: &[u8] = if step % 2 == 0 {
&b"foobar"[..]
} else {
&b"bazqux"[..]
};
for &trail in [0u64, 40u64].iter() {
let mut bp: Bytes = Bytes::with_capacity((off + 4 + trail) as usize);
for _ in 0u64..off {
rt::push_byte(&mut bp, b'a');
}
rt::push_bytes(&mut bp, b"k12z");
for _ in 0u64..trail {
rt::push_byte(&mut bp, b'a');
}
assert_eq!(count_block(&bp, &o_pair, &e_pair, None)?, 1);
let mut bi: Bytes = Bytes::with_capacity((off + 4 + trail) as usize);
for _ in 0u64..off {
rt::push_byte(&mut bi, b'a');
}
rt::push_bytes(&mut bi, b"K99Z");
for _ in 0u64..trail {
rt::push_byte(&mut bi, b'a');
}
assert_eq!(count_block(&bi, &o_pair_i, &e_pair_i, None)?, 1);
let mut ba: Bytes = Bytes::with_capacity((off + 3 + trail) as usize);
for _ in 0u64..off {
rt::push_byte(&mut ba, b'm');
}
rt::push_bytes(&mut ba, br3);
for _ in 0u64..trail {
rt::push_byte(&mut ba, b'm');
}
assert_eq!(count_block(&ba, &o_alt3, &e_alt3, None)?, 1);
let mut bt: Bytes = Bytes::with_capacity((off + 6 + trail) as usize);
for _ in 0u64..off {
rt::push_byte(&mut bt, b'm');
}
rt::push_bytes(&mut bt, br6);
for _ in 0u64..trail {
rt::push_byte(&mut bt, b'm');
}
assert_eq!(count_block(&bt, &o_trip3, &e_trip3, None)?, 1);
let mut b2: Bytes = Bytes::with_capacity((off + 6 + trail) as usize);
for _ in 0u64..off {
rt::push_byte(&mut b2, b'm');
}
rt::push_bytes(&mut b2, br2);
for _ in 0u64..trail {
rt::push_byte(&mut b2, b'm');
}
assert_eq!(count_block(&b2, &o_pair2, &e_pair2, None)?, 1);
}
}
// Zero-match short buffers covering 0..=40 (all < 32-byte tails and exact 32B boundary).
let mut fill: Bytes = Bytes::with_capacity(40);
for _ in 0u64..40 {
rt::push_byte(&mut fill, b'm');
}
let fv = &fill[..];
for zlen in 0u64..=40 {
assert_eq!(count_block(&fv[..zlen as usize], &o_pair, &e_pair, None)?, 0);
assert_eq!(count_block(&fv[..zlen as usize], &o_pair_i, &e_pair_i, None)?, 0);
assert_eq!(count_block(&fv[..zlen as usize], &o_alt3, &e_alt3, None)?, 0);
assert_eq!(count_block(&fv[..zlen as usize], &o_pair2, &e_pair2, None)?, 0);
assert_eq!(count_block(&fv[..zlen as usize], &o_trip3, &e_trip3, None)?, 0);
}
// False-positive candidates for alt_next_trip3_exact and alt_next_pair2_exact:
// both starts - hit < 32 (scalar tail handoff) and starts - hit >= 32 (continue loop), alone and before a real tail hit.
let branches: Vec<&[u8]> = vec![&b"foobar"[..], &b"barbaz"[..], &b"bazqux"[..]];
let fp_offs: Vec<u64> = vec![0, 31, 32, 63, 64, 96, 127, 128];
for bi in 0u64..branches.len() as u64 {
let br = branches[bi as usize];
for k in 0u64..br.len() as u64 {
let decoy: Bytes = t_flip_byte(br, k, b'X');
let dv = &decoy[..];
for oi in 0u64..fp_offs.len() as u64 {
let off: u64 = fp_offs[oi as usize];
for &trail in [0u64, 10u64, 40u64].iter() {
let mut b: Bytes = Bytes::with_capacity((off + 6 + trail) as usize);
for _ in 0u64..off {
rt::push_byte(&mut b, b'm');
}
rt::push_bytes(&mut b, dv);
for _ in 0u64..trail {
rt::push_byte(&mut b, b'm');
}
assert_eq!(count_block(&b, &o_trip3, &e_trip3, None)?, 0);
if bi != 1 {
assert_eq!(count_block(&b, &o_pair2, &e_pair2, None)?, 0);
}
}
}
// False positive in SIMD region with real match inside the < 32B tail (starts - hit < 32 and >= 32).
for &tail_gap in [4u64, 20u64, 36u64].iter() {
let mut b: Bytes = Bytes::with_capacity(120);
for _ in 0u64..48 {
rt::push_byte(&mut b, b'm');
}
rt::push_bytes(&mut b, dv);
for _ in 0u64..tail_gap {
rt::push_byte(&mut b, b'm');
}
rt::push_bytes(&mut b, br);
assert_eq!(count_block(&b, &o_trip3, &e_trip3, None)?, 1);
if bi != 1 {
assert_eq!(count_block(&b, &o_pair2, &e_pair2, None)?, 1);
}
}
}
}
Ok(())
});
}

#[test]
fn dotpair_extraction_rejects_unsupported_patterns_and_picks_rarer_non_sk_anchor() {
rt::testing::check(|| {
assert!(matches!(try_build_dot_pair("k..z", false), Some(DotPair { b1: 107, b2: 122, dots: 2, anchor_second: true, b1_sk: false, b2_sk: false, .. })));
assert!(matches!(try_build_dot_pair("z..k", false), Some(DotPair { b1: 122, b2: 107, dots: 2, anchor_second: false, b1_sk: false, b2_sk: false, .. })));
assert!(matches!(try_build_dot_pair("k..z", true), Some(DotPair { b1: 107, m1: 32, b2: 122, m2: 32, dots: 2, anchor_second: true, b1_sk: true, b2_sk: false, whole: true })));
assert!(matches!(try_build_dot_pair("z..k", true), Some(DotPair { b1: 122, m1: 32, b2: 107, m2: 32, dots: 2, anchor_second: false, b1_sk: false, b2_sk: true, whole: true })));
assert!(matches!(try_build_dot_pair("s..z", true), Some(DotPair { anchor_second: true, b1_sk: true, b2_sk: false, whole: true, .. })));
assert!(matches!(try_build_dot_pair("s..k", true), None));
assert!(matches!(try_build_dot_pair("a..z", true), Some(DotPair { b1: 97, m1: 32, b2: 122, m2: 32, dots: 2, anchor_second: true, b1_sk: false, b2_sk: false, whole: true })));
assert!(matches!(try_build_dot_pair("a.k..z", false), Some(DotPair { b1: 107, b2: 122, dots: 2, .. })));
assert!(matches!(try_build_dot_pair("k..z+", false), Some(DotPair { b1: 107, b2: 122, dots: 2, .. })));
assert!(matches!(try_build_dot_pair("k..z[a|b]", false), Some(DotPair { b1: 107, b2: 122, dots: 2, .. })));
assert!(matches!(try_build_dot_pair("k..z[]a]", false), Some(DotPair { b1: 107, b2: 122, dots: 2, .. })));
assert!(matches!(try_build_dot_pair("k..z[^]a]", false), Some(DotPair { b1: 107, b2: 122, dots: 2, .. })));
assert!(matches!(try_build_dot_pair("k.z", false), Some(DotPair { dots: 1, .. })));
assert!(matches!(try_build_dot_pair("k........z", false), Some(DotPair { dots: 8, .. })));
assert!(matches!(try_build_dot_pair("1..2", true), Some(DotPair { b1: 49, m1: 0, b2: 50, m2: 0, dots: 2, .. })));
let reject: &[Str] = &[Str::lit("kz"), Str::lit("k|z"), Str::lit("k..z|x"), Str::lit("x|k..z"), Str::lit("k..?z"), Str::lit("k..z?"), Str::lit("k..z*"), Str::lit("k..z{0,1}"), Str::lit("k.{2}z"), Str::lit("k.+z"), Str::lit("k.*z"), Str::lit("k+..z"), Str::lit("(?s)k..z"), Str::lit("k..z(?i)"), Str::lit("(?-u)k..z"), Str::lit("k\\..z"), Str::lit("k..z[[:alpha:]]"), Str::lit("(k..z)"), Str::lit("k.........z"), Str::lit("k[a]z"), Str::lit("k..z+*"), Str::lit("k..z+{0}"), Str::lit("k..z+{0,1}"), Str::lit("k..z+??"), Str::lit("k..z+?{0}"), Str::lit("k..z++*"), Str::lit("k..z+?*")];
for i in 0u64..reject.len() as u64 {
assert!(matches!(try_build_dot_pair(&reject[i as usize], false), None));
}
let e_kz: Engine = Engine::new(&argv_opts(&[Str::lit("k..z")])?)?;
assert!(matches!(e_kz, Engine::Regex { dot_pair: Some(_), .. }));
let chained: &[Str] = &[Str::lit("k..z+*"), Str::lit("k..z+{0}"), Str::lit("k..z+{0,1}"), Str::lit("k..z+??"), Str::lit("k..z+?{0}"), Str::lit("k..z++*"), Str::lit("k..z+?*")];
for i in 0u64..chained.len() as u64 {
let opts_c: Options = argv_opts(&[Str::lit("-a"), Str::lit("-c"), chained[i as usize].clone()])?;
let eng_c: Engine = Engine::new(&opts_c)?;
assert!(matches!(eng_c, Engine::Regex { dot_pair: None, .. }));
assert_eq!(count_block(b"kab\n", &opts_c, &eng_c, None)?, 1);
}
Ok(())
});
}

#[test]
fn dotpair_and_3_4_byte_pair_skip_simd_handle_utf_8_boundaries_fold_twins_and_repeated_needles() {
rt::testing::check(|| {
let o_kz: Options = argv_opts(&[Str::lit("-a"), Str::lit("-c"), Str::lit("k..z")])?;
let e_kz: Engine = Engine::new(&o_kz)?;
let o_kzi: Options = argv_opts(&[Str::lit("-a"), Str::lit("-c"), Str::lit("-i"), Str::lit("k..z")])?;
let e_kzi: Engine = Engine::new(&o_kzi)?;
let o_zk: Options = argv_opts(&[Str::lit("-a"), Str::lit("-c"), Str::lit("z..k")])?;
let e_zk: Engine = Engine::new(&o_zk)?;
let o_zki: Options = argv_opts(&[Str::lit("-a"), Str::lit("-c"), Str::lit("-i"), Str::lit("z..k")])?;
let e_zki: Engine = Engine::new(&o_zki)?;
let o_szi: Options = argv_opts(&[Str::lit("-a"), Str::lit("-c"), Str::lit("-i"), Str::lit("s..z")])?;
let e_szi: Engine = Engine::new(&o_szi)?;
let o_rare: Options = argv_opts(&[Str::lit("-a"), Str::lit("-c"), Str::lit("k[a-z]+z")])?;
let e_rare: Engine = Engine::new(&o_rare)?;
let pads: &[u64] = &[0, 1, 2, 30, 31, 32, 60, 61, 62, 63, 64, 65, 124, 125, 126, 127, 128, 129, 253, 255, 256];
for pi in 0u64..pads.len() as u64 {
let pad: u64 = pads[pi as usize];
let mut buf: Bytes = Bytes::with_capacity((pad + 64) as usize);
for _ in 0u64..pad {
rt::push_byte(&mut buf, b'm');
}
rt::push_byte(&mut buf, b'k');
rt::push_byte(&mut buf, 0xC3);
rt::push_byte(&mut buf, 0xA9);
rt::push_bytes(&mut buf, b"az\n");
for _ in 0u64..40 {
rt::push_byte(&mut buf, b'm');
}
assert_eq!(count_block(&buf, &o_kz, &e_kz, None)?, 1);
buf.clear();
for _ in 0u64..pad {
rt::push_byte(&mut buf, b'm');
}
rt::push_bytes(&mut buf, b"k");
rt::push_byte(&mut buf, 0xF0);
rt::push_byte(&mut buf, 0x9F);
rt::push_byte(&mut buf, 0x98);
rt::push_byte(&mut buf, 0x80);
rt::push_byte(&mut buf, 0xF0);
rt::push_byte(&mut buf, 0x9F);
rt::push_byte(&mut buf, 0x98);
rt::push_byte(&mut buf, 0x81);
rt::push_byte(&mut buf, b'z');
for _ in 0u64..40 {
rt::push_byte(&mut buf, b'm');
}
assert_eq!(count_block(&buf, &o_kz, &e_kz, None)?, 1);
// 3 UTF-8 scalars (2 emoji + ASCII) between k and z must not match.
buf.clear();
for _ in 0u64..pad {
rt::push_byte(&mut buf, b'm');
}
rt::push_bytes(&mut buf, b"k");
rt::push_byte(&mut buf, 0xF0);
rt::push_byte(&mut buf, 0x9F);
rt::push_byte(&mut buf, 0x98);
rt::push_byte(&mut buf, 0x80);
rt::push_byte(&mut buf, 0xF0);
rt::push_byte(&mut buf, 0x9F);
rt::push_byte(&mut buf, 0x98);
rt::push_byte(&mut buf, 0x81);
rt::push_bytes(&mut buf, b"az");
assert_eq!(count_block(&buf, &o_kz, &e_kz, None)?, 0);
// Invalid UTF-8 bytes between k and z must not match.
buf.clear();
for _ in 0u64..pad {
rt::push_byte(&mut buf, b'm');
}
rt::push_byte(&mut buf, b'k');
rt::push_byte(&mut buf, 0xFF);
rt::push_byte(&mut buf, 0xFF);
rt::push_byte(&mut buf, b'z');
assert_eq!(count_block(&buf, &o_kz, &e_kz, None)?, 0);
// Cross-newline must not match.
buf.clear();
for _ in 0u64..pad {
rt::push_byte(&mut buf, b'm');
}
rt::push_bytes(&mut buf, b"ka\nbz");
assert_eq!(count_block(&buf, &o_kz, &e_kz, None)?, 0);
// Kelvin sign (U+212A) + 2 emoji + z and z + 2 emoji + Kelvin sign.
buf.clear();
for _ in 0u64..pad {
rt::push_byte(&mut buf, b'm');
}
rt::push_byte(&mut buf, 0xE2);
rt::push_byte(&mut buf, 0x84);
rt::push_byte(&mut buf, 0xAA);
rt::push_byte(&mut buf, 0xF0);
rt::push_byte(&mut buf, 0x9F);
rt::push_byte(&mut buf, 0x98);
rt::push_byte(&mut buf, 0x80);
rt::push_byte(&mut buf, 0xF0);
rt::push_byte(&mut buf, 0x9F);
rt::push_byte(&mut buf, 0x98);
rt::push_byte(&mut buf, 0x81);
rt::push_byte(&mut buf, b'Z');
assert_eq!(count_block(&buf, &o_kzi, &e_kzi, None)?, 1);
assert_eq!(count_block(&buf, &o_kz, &e_kz, None)?, 0);
buf.clear();
for _ in 0u64..pad {
rt::push_byte(&mut buf, b'm');
}
rt::push_byte(&mut buf, b'Z');
rt::push_byte(&mut buf, 0xF0);
rt::push_byte(&mut buf, 0x9F);
rt::push_byte(&mut buf, 0x98);
rt::push_byte(&mut buf, 0x80);
rt::push_byte(&mut buf, 0xF0);
rt::push_byte(&mut buf, 0x9F);
rt::push_byte(&mut buf, 0x98);
rt::push_byte(&mut buf, 0x81);
rt::push_byte(&mut buf, 0xE2);
rt::push_byte(&mut buf, 0x84);
rt::push_byte(&mut buf, 0xAA);
assert_eq!(count_block(&buf, &o_zki, &e_zki, None)?, 1);
assert_eq!(count_block(&buf, &o_zk, &e_zk, None)?, 0);
// Forward z..k with 2-byte scalar and long s (U+017F) fold twin.
buf.clear();
for _ in 0u64..pad {
rt::push_byte(&mut buf, b'm');
}
rt::push_byte(&mut buf, b'z');
rt::push_byte(&mut buf, 0xC3);
rt::push_byte(&mut buf, 0xA9);
rt::push_byte(&mut buf, b'a');
rt::push_byte(&mut buf, b'k');
assert_eq!(count_block(&buf, &o_zk, &e_zk, None)?, 1);
buf.clear();
for _ in 0u64..pad {
rt::push_byte(&mut buf, b'm');
}
rt::push_byte(&mut buf, 0xC5);
rt::push_byte(&mut buf, 0xBF);
rt::push_bytes(&mut buf, b"abz");
assert_eq!(count_block(&buf, &o_szi, &e_szi, None)?, 1);
// Rarer Prefilter.Byte path (k[a-z]+z).
buf.clear();
for _ in 0u64..pad {
rt::push_byte(&mut buf, b'm');
}
rt::push_bytes(&mut buf, b"kabcz");
assert_eq!(count_block(&buf, &o_rare, &e_rare, None)?, 1);
// Repeated 3- and 4-byte literals under pair-skip + SIMD confirm.
for &rep3 in [*b"aaa", *b"aba", *b"ok!"].iter() {
let pr: LitScanProbe = make_lit_probe(&rep3, false);
buf.clear();
for _ in 0u64..pad {
rt::push_byte(&mut buf, b'x');
}
rt::push_bytes(&mut buf, &rep3);
rt::push_byte(&mut buf, NL);
assert_eq!(count_literal_lines_simd(&buf, &rep3, pr), 1);
}
for &rep4 in [*b"aaaa", *b"abba", *b"WARN"].iter() {
let pr: LitScanProbe = make_lit_probe(&rep4, false);
buf.clear();
for _ in 0u64..pad {
rt::push_byte(&mut buf, b'x');
}
rt::push_bytes(&mut buf, &rep4);
rt::push_byte(&mut buf, NL);
assert_eq!(count_literal_lines_simd(&buf, &rep4, pr), 1);
}
}
Ok(())
});
}

#[test]
fn classpair_extraction_contiguous_ranges_and_dotpair_whole_flags() {
rt::testing::check(|| {
assert!(is_plain_ascii_regex_byte(b'a'));
assert!(!is_plain_ascii_regex_byte(0));
assert!(!is_plain_ascii_regex_byte(NL));
assert!(!is_plain_ascii_regex_byte(13));
assert!(!is_plain_ascii_regex_byte(128));
assert!(!is_plain_ascii_regex_byte(b'['));
assert!(!is_plain_ascii_regex_byte(92));
assert!(byteset_contiguous_range(ByteSet256::empty()) == (false, 0, 0));
assert!(byteset_contiguous_range(ByteSet256 { w0: 1, w1: 0, wide: true }) == (false, 0, 0));
assert!(matches!(try_build_class_pair("", false), None));
assert!(matches!(try_build_class_pair("k[a-z]", false), None));
assert!(matches!(try_build_class_pair("k[]z", false), None));
assert!(matches!(try_build_class_pair("^k[a-z]+z", false), None));
assert!(matches!(try_build_class_pair("k[a-z]+z$", false), None));
assert!(matches!(try_build_class_pair("k[a-z]?z", false), None));
assert!(matches!(try_build_class_pair("k[a-z]+z", true), None));
assert!(matches!(try_build_class_pair("s[0-9]+k", true), None));
assert!(matches!(try_build_class_pair("k[\\n]+z", false), None));
assert!(matches!(try_build_class_pair("k[\\r]+z", false), None));
assert!(matches!(try_build_class_pair("k[\\x00]+z", false), None));
let cp_az: ClassPair = match try_build_class_pair("k[a-z]+z", false) {
Some(c) => c,
None => {
assert!(false);
return Ok(());
},
};
assert!(cp_az.min_rep == 1 && cp_az.has_range && cp_az.cls_lo == b'a' && cp_az.cls_span == 25 && cp_az.whole && cp_az.anchor_second);
assert!(cp_allows_byte(cp_az, b'a') && cp_allows_byte(cp_az, b'z') && !cp_allows_byte(cp_az, b'A') && !cp_allows_byte(cp_az, 0x80));
let cp_star: ClassPair = match try_build_class_pair("k[0-9]*?z", false) {
Some(c) => c,
None => {
assert!(false);
return Ok(());
},
};
assert!(cp_star.min_rep == 0 && cp_star.has_range && cp_star.cls_lo == b'0' && cp_star.cls_span == 9);
let cp_fold: ClassPair = match try_build_class_pair("k[a-f]+z", true) {
Some(c) => c,
None => {
assert!(false);
return Ok(());
},
};
assert!(!cp_fold.has_range && cp_fold.b1_sk && !cp_fold.b2_sk && cp_fold.anchor_second);
assert!(cp_allows_byte(cp_fold, b'A') && cp_allows_byte(cp_fold, b'f') && !cp_allows_byte(cp_fold, b'g'));
let cp_fwd: ClassPair = match try_build_class_pair("z[0-9]+k", true) {
Some(c) => c,
None => {
assert!(false);
return Ok(());
},
};
assert!(!cp_fwd.anchor_second && !cp_fwd.b1_sk && cp_fwd.b2_sk);
assert!(matches!(try_build_dot_pair("a..e", false), Some(DotPair { whole: true, .. })));
assert!(matches!(try_build_dot_pair("xa..e", false), Some(DotPair { whole: false, .. })));
assert!(matches!(try_build_dot_pair("a..e+", false), Some(DotPair { whole: false, .. })));
assert!(matches!(try_build_dot_pair("^a..e$", false), Some(DotPair { whole: false, .. })));
Ok(())
});
}

#[test]
fn dotpair_and_classpair_bare_helpers_guard_empty_undersized_oob_and_u64_max_inputs() {
rt::testing::check(|| {
let empty: &[u8] = b"";
let tiny: &[u8] = b"ab";
let big: [u8; 80] = [65u8; 80];
let big_sl = &big[..80];
let short_sl = &big[..63];
let umax: u64 = u64::MAX;
assert!(!sk_twin_ends_at(empty, 0, 107));
assert!(!sk_twin_ends_at(tiny, 2, 107));
assert!(!sk_twin_ends_at(tiny, umax, 115));
assert!(!sk_twin_ends_at(tiny, 1, 97));
assert!(!sk_twin_starts_at(empty, 0, 107));
assert!(!sk_twin_starts_at(tiny, 0, 107));
assert!(!sk_twin_starts_at(tiny, umax, 115));
assert!(!sk_twin_starts_at(tiny, 0, 97));
let dp_ok: DotPair = match try_build_dot_pair("a..e", false) {
Some(d) => d,
None => {
assert!(false);
return Ok(());
},
};
let dp_bad0: DotPair = DotPair { dots: 0, ..dp_ok };
let dp_bad9: DotPair = DotPair { dots: 9, ..dp_ok };
assert!(!dot_pair_ok_back(empty, 0, dp_ok));
assert!(!dot_pair_ok_back(tiny, 1, dp_ok));
assert!(!dot_pair_ok_back(big_sl, umax, dp_ok));
assert!(!dot_pair_ok_back(big_sl, 5, dp_bad0));
assert!(!dot_pair_ok_back(big_sl, 20, dp_bad9));
assert!(!dot_pair_ok_fwd(empty, 0, dp_ok));
assert!(!dot_pair_ok_fwd(tiny, 0, dp_ok));
assert!(!dot_pair_ok_fwd(big_sl, umax, dp_ok));
assert!(!dot_pair_ok_fwd(big_sl, 0, dp_bad0));
assert!(!dot_pair_ok_fwd(big_sl, 0, dp_bad9));
assert_eq!(drain_dot_blk64(empty, empty, empty, 0, dp_ok, false), 0);
assert_eq!(drain_dot_blk64(big_sl, short_sl, short_sl, 0, dp_ok, false), 80);
assert_eq!(drain_dot_blk64(big_sl, &big_sl[..70], &big_sl[..69], 0, dp_ok, false), 80);
assert_eq!(drain_dot_blk64(big_sl, &big_sl[..70], &big_sl[..70], umax, dp_ok, false), 80);
assert_eq!(drain_dot_blk64(big_sl, &big_sl[..78], &big_sl[..78], 0, dp_ok, false), 80);
assert_eq!(drain_dot_blk64(big_sl, &big_sl[..70], &big_sl[..70], 0, dp_bad0, false), 80);
assert_eq!(scan_dot_pair_hit(empty, 0, dp_ok), 0);
assert_eq!(scan_dot_pair_hit(big_sl, umax, dp_ok), 80);
assert_eq!(scan_dot_pair_hit(big_sl, 0, dp_bad9), 80);
let cp_ok: ClassPair = match try_build_class_pair("k[a-z]+z", false) {
Some(c) => c,
None => {
assert!(false);
return Ok(());
},
};
let cp_wide: ClassPair = ClassPair { cls: ByteSet256 { w0: 1, w1: 0, wide: true }, ..cp_ok };
let cp_rep2: ClassPair = ClassPair { min_rep: 2, ..cp_ok };
assert!(matches!(try_build_class_pair("k[a-z]++z", false), None));
assert!(matches!(try_build_class_pair("k[a-z]*+z", false), None));
assert!(!class_pair_ok_back(empty, 0, 0, cp_ok));
assert!(!class_pair_ok_back(tiny, 1, 0, cp_ok));
assert!(!class_pair_ok_back(big_sl, umax, 0, cp_ok));
assert!(!class_pair_ok_back(big_sl, 10, umax, cp_ok));
assert!(!class_pair_ok_back(big_sl, 10, 0, cp_wide));
assert!(!class_pair_ok_fwd(empty, 0, cp_ok).0);
assert!(!class_pair_ok_fwd(tiny, 0, cp_ok).0);
assert!(!class_pair_ok_fwd(big_sl, umax, cp_ok).0);
assert!(!class_pair_ok_fwd(big_sl, 0, cp_wide).0);
assert_eq!(next_cp_blk_range(empty, empty, 0, b'z', 0, b'a', 25), 0);
assert_eq!(next_cp_blk_range(short_sl, short_sl, 0, b'z', 0, b'a', 25), 0);
assert_eq!(next_cp_blk_range(big_sl, short_sl, 3, b'z', 0, b'a', 25), 3);
assert_eq!(next_cp_blk_range(big_sl, big_sl, umax, b'z', 0, b'a', 25), umax);
assert_eq!(drain_cp_blk64_range(empty, empty, empty, 0, 0, 0, cp_ok).0, 0);
assert_eq!(drain_cp_blk64_range(big_sl, short_sl, short_sl, 0, 0, 0, cp_ok).0, 80);
assert_eq!(drain_cp_blk64_range(big_sl, big_sl, big_sl, 0, 1, 0, cp_ok).0, 80);
assert_eq!(drain_cp_blk64_range(big_sl, big_sl, big_sl, umax, 0, 0, cp_ok).0, 80);
assert_eq!(drain_cp_blk64_range(big_sl, big_sl, big_sl, 0, umax, umax, cp_ok).0, 80);
assert_eq!(scan_class_pair_hit(empty, 0, cp_ok), 0);
assert_eq!(scan_class_pair_hit(tiny, 0, cp_ok), 2);
assert_eq!(scan_class_pair_hit(big_sl, umax, cp_ok), 80);
assert_eq!(scan_class_pair_hit(big_sl, 0, cp_wide), 80);
assert_eq!(scan_class_pair_hit(big_sl, 0, cp_rep2), 80);
let o_cp: Options = argv_opts(&[Str::lit("-a"), Str::lit("-c"), Str::lit("k[a-z]+z")])?;
let e_cp: Engine = Engine::new(&o_cp)?;
assert_eq!(count_block(b"", &o_cp, &e_cp, None)?, 0);
assert_eq!(count_block(b"k", &o_cp, &e_cp, None)?, 0);
assert_eq!(count_block(b"kz", &o_cp, &e_cp, None)?, 0);
assert_eq!(count_block(b"kkaz", &o_cp, &e_cp, None)?, 1);
assert_eq!(count_block(b"kazaz\r\n", &o_cp, &e_cp, None)?, 1);
assert_eq!(count_block(b"ka\x00z\nk\x80z\n", &o_cp, &e_cp, None)?, 0);
let o_cps: Options = argv_opts(&[Str::lit("-a"), Str::lit("-c"), Str::lit("k[0-9]*z")])?;
let e_cps: Engine = Engine::new(&o_cps)?;
assert_eq!(count_block(b"kz\nk9z\nk012z", &o_cps, &e_cps, None)?, 3);
let o_cpf: Options = argv_opts(&[Str::lit("-a"), Str::lit("-c"), Str::lit("-i"), Str::lit("k[0-9]+z")])?;
let e_cpf: Engine = Engine::new(&o_cpf)?;
assert_eq!(count_block(b"\xE2\x84\xAA42Z\nK7z", &o_cpf, &e_cpf, None)?, 2);
let o_cp_fwd: Options = argv_opts(&[Str::lit("-a"), Str::lit("-c"), Str::lit("-i"), Str::lit("z[0-9]+k")])?;
let e_cp_fwd: Engine = Engine::new(&o_cp_fwd)?;
assert_eq!(count_block(b"Z42\xE2\x84\xAA\nz7K", &o_cp_fwd, &e_cp_fwd, None)?, 2);
let o_ae: Options = argv_opts(&[Str::lit("-a"), Str::lit("-c"), Str::lit("a..e")])?;
let e_ae: Engine = Engine::new(&o_ae)?;
// Invalid UTF-8 bytes between a and e must never match a Unicode `..`.
assert_eq!(count_block(b"a\x80xe\na\xFFxe\na\xC3xe\na\xC0\xAFe\n", &o_ae, &e_ae, None)?, 0);
// Valid 2-, 3-, and 4-byte UTF-8 scalars.
assert_eq!(count_block(b"a\xC3\xA9xe\na\xE2\x82\xAC\xF0\x9F\x98\x80e\na\xC3\xA9e\n", &o_ae, &e_ae, None)?, 2);
// Exercise lengths 1..=66 with and without trailing newline plus -i, -v, -w, -o, -n.
let mut buf: Bytes = Bytes::with_capacity(128);
let o_inv: Options = argv_opts(&[Str::lit("-a"), Str::lit("-c"), Str::lit("-v"), Str::lit("a..e")])?;
let e_inv: Engine = Engine::new(&o_inv)?;
let o_w: Options = argv_opts(&[Str::lit("-a"), Str::lit("-c"), Str::lit("-w"), Str::lit("k[a-z]+z")])?;
let e_w: Engine = Engine::new(&o_w)?;
let o_o: Options = argv_opts(&[Str::lit("-a"), Str::lit("-o"), Str::lit("k[a-z]+z")])?;
let e_o: Engine = Engine::new(&o_o)?;
for pad in 0u64..66 {
buf.clear();
for _ in 0u64..pad {
rt::push_byte(&mut buf, b'm');
}
rt::push_bytes(&mut buf, b"kabz");
assert_eq!(count_block(&buf, &o_cp, &e_cp, None)?, 1);
rt::push_byte(&mut buf, NL);
assert_eq!(count_block(&buf, &o_cp, &e_cp, None)?, 1);
}
assert_eq!(count_block(b"abce\nnope\n", &o_inv, &e_inv, None)?, 1);
assert_eq!(count_block(b"xkazx\nkaz\n", &o_w, &e_w, None)?, 1);
let sc_o: Scan = scan_block(b"kaz kbz\n", &o_o, &e_o, None, true)?;
assert!(sc_o.lines.len() == 1 && sc_o.lines[0].matches.len() == 2);
let o_l: Options = argv_opts(&[Str::lit("-a"), Str::lit("-l"), Str::lit("k[a-z]+z")])?;
let e_l: Engine = Engine::new(&o_l)?;
assert_eq!(count_block(b"kaz\nkbz\n", &o_l, &e_l, Some(1))?, 1);
let o_n: Options = argv_opts(&[Str::lit("-a"), Str::lit("-n"), Str::lit("a..e")])?;
let e_n: Engine = Engine::new(&o_n)?;
let sc_n: Scan = scan_block(b"miss\nabce\nmiss\na12e\n", &o_n, &e_n, None, false)?;
assert!(sc_n.lines.len() == 2 && sc_n.lines[0].number == 2 && sc_n.lines[1].number == 4);
let o_f: Options = argv_opts(&[Str::lit("-a"), Str::lit("-c"), Str::lit("-F"), Str::lit("a..e")])?;
let e_f: Engine = Engine::new(&o_f)?;
assert_eq!(count_block(b"abce\na..e\n", &o_f, &e_f, None)?, 1);
let o_ik: Options = argv_opts(&[Str::lit("-a"), Str::lit("-c"), Str::lit("-i"), Str::lit("i[0-9]+k")])?;
let e_ik: Engine = Engine::new(&o_ik)?;
assert_eq!(count_block(b"I7K\ni7\xE2\x84\xAA\nI7\n", &o_ik, &e_ik, None)?, 2);
assert_eq!(count_block(b"aaee\n", &o_ae, &e_ae, None)?, 1);
Ok(())
});
}

pub(crate) fn oracle_cp_first_hit(data: &[u8], cp: ClassPair) -> u64 {
let n: u64 = data.len() as u64;
let min_r: u64 = cp.min_rep as u64;
if n <= min_r + 1 {
return n;
}
if cp.anchor_second {
for p2 in (min_r + 1)..n {
if (data[p2 as usize] | cp.m2) != cp.b2 {
continue;
}
let mut ok_cls: bool = true;
let mut j: u64 = p2;
while j > 0 && ok_cls {
j -= 1;
let steps: u64 = p2 - 1 - j;
let ch: u8 = data[j as usize];
if steps >= min_r {
if (ch | cp.m1) == cp.b1 {
return p2;
}
if cp.b1_sk && ch >= 128 && sk_twin_ends_at(data, j, cp.b1) {
return p2;
}
}
if !cp_allows_byte(cp, ch) {
ok_cls = false;
}
}
}
return n;
}
let end_ex: u64 = n - min_r - 1;
for p1 in 0u64..end_ex {
if (data[p1 as usize] | cp.m1) != cp.b1 {
continue;
}
let mut ok_cls: bool = true;
let mut j: u64 = p1 + 1;
while j < n && ok_cls {
let steps: u64 = j - p1 - 1;
let ch: u8 = data[j as usize];
if steps >= min_r {
if (ch | cp.m2) == cp.b2 {
return p1;
}
if cp.b2_sk && ch >= 128 && sk_twin_starts_at(data, j, cp.b2) {
return p1;
}
}
if !cp_allows_byte(cp, ch) {
ok_cls = false;
}
j += 1;
}
}
n
}

pub(crate) fn cp_oracle_matches_buf(s: &[u8], cp: ClassPair, scratch: &mut Bytes) -> bool {
if scan_class_pair_hit(s, 0, cp) != oracle_cp_first_hit(s, cp) {
return false;
}
// Straddle the 64-byte SIMD block boundary and follow with a full tail block.
scratch.clear();
for _ in 0u64..61 {
rt::push_byte(scratch, b'!');
}
rt::push_bytes(scratch, s);
for _ in 0u64..64 {
rt::push_byte(scratch, b'!');
}
scan_class_pair_hit(scratch, 0, cp) == oracle_cp_first_hit(scratch, cp)
}

pub(crate) fn check_cp_oracle_buf(s: &[u8], cp: ClassPair, scratch: &mut Bytes) {
assert!(cp_oracle_matches_buf(s, cp, scratch));
}

#[test]
fn classpair_monotonic_rejection_matches_brute_force_oracle_and_stays_linear_on_1_mib_all_z() {
rt::testing::check(|| {
let mut scratch: Bytes = Bytes::with_capacity(192);
let mut raw: Bytes = Bytes::with_capacity(32);
let pats_ascii: &[Str] = &[Str::lit("k[a-z]+z"), Str::lit("k[a-z]*z"), Str::lit("z[a-z]+a"), Str::lit("z[a-z]*a"), Str::lit("z[a-z]+z"), Str::lit("z[a-z]*z"), Str::lit("z[a-y]+a"), Str::lit("z[a-y]*a")];
let alph4: [u8; 4] = [b'k', b'z', b'a', b'!'];
for pi in 0u64..pats_ascii.len() as u64 {
let cp: ClassPair = match try_build_class_pair(&pats_ascii[pi as usize], false) {
Some(c) => c,
None => {
assert!(false);
return Ok(());
},
};
let mut total: u64 = 1;
for slen in 0u64..7 {
for code in 0u64..total {
raw.clear();
let mut v: u64 = code;
for _ in 0u64..slen {
rt::push_byte(&mut raw, alph4[(v & 3) as usize]);
v = v >> 2u64;
}
check_cp_oracle_buf(&raw, cp, &mut scratch);
}
total = total * 4;
}
// Long anchor run preceding a boundary suffix to hit floor/fail_j skipping across 64B blocks.
scratch.clear();
for _ in 0u64..200 {
rt::push_byte(&mut scratch, b'z');
}
rt::push_bytes(&mut scratch, b"ka!zzka!kzz!z!zza!k!z");
assert_eq!(scan_class_pair_hit(&scratch, 0, cp), oracle_cp_first_hit(&scratch, cp));
}
// Folded patterns whose anchor lies inside `cls` with U+212A (K) / U+017F (s) fold twins.
let pats_fold: &[Str] = &[Str::lit("k[a-f]+f"), Str::lit("k[a-f]*f"), Str::lit("f[a-f]+k"), Str::lit("f[a-f]*k"), Str::lit("s[a-f]+f"), Str::lit("f[a-f]+s")];
let alph_k: [u8; 9] = [b'k', b'f', b'a', b'!', 0xC5, 0xBF, 0xE2, 0x84, 0xAA];
let alph_s: [u8; 9] = [b's', b'f', b'a', b'!', 0xC5, 0xBF, 0xE2, 0x84, 0xAA];
for pi in 0u64..pats_fold.len() as u64 {
let cp: ClassPair = match try_build_class_pair(&pats_fold[pi as usize], true) {
Some(c) => c,
None => {
assert!(false);
return Ok(());
},
};
let use_s: bool = pi >= 4;
for slen in 0u64..5 {
let mut total: u64 = 1;
for _ in 0u64..slen {
total = total * 9;
}
for code in 0u64..total {
raw.clear();
let mut v: u64 = code;
for _ in 0u64..slen {
let idx: u64 = v % 9;
v = v / 9;
rt::push_byte(&mut raw, if use_s {
alph_s[idx as usize]
} else {
alph_k[idx as usize]
});
}
assert_eq!(scan_class_pair_hit(&raw, 0, cp), oracle_cp_first_hit(&raw, cp));
}
}
// Deterministic pseudo-random strings of lengths 5..=20 including valid/broken UTF-8 twins.
let pat = &pats_fold[pi as usize];
rt::testing::property("bgrep_class_pair_fold", 0x9E37_79B9_7F4A_7C15 ^ pi, 2048, |t: &mut Tape| {
let slen: u64 = t.uint_span(5, 20);
raw.clear();
for _ in 0u64..slen {
let idx: u64 = t.pick(9);
rt::push_byte(&mut raw, if use_s {
alph_s[idx as usize]
} else {
alph_k[idx as usize]
});
}
t.show("pat", pat);
t.show("len", slen);
cp_oracle_matches_buf(&raw, cp, &mut scratch)
});
}
// Direct 1 MiB all-'z' non-matching scans must return `n` in linear time (no O(N^2) hang).
let mut meg: Bytes = Bytes::with_capacity(1_048_576);
for _ in 0u64..1_048_576 {
rt::push_byte(&mut meg, b'z');
}
let meg_sl = &meg[..];
let lin_pats: &[Str] = &[Str::lit("k[a-z]+z"), Str::lit("k[a-z]*z"), Str::lit("z[a-z]+a"), Str::lit("z[a-z]*a")];
for pi in 0u64..lin_pats.len() as u64 {
let cp: ClassPair = match try_build_class_pair(&lin_pats[pi as usize], false) {
Some(c) => c,
None => {
assert!(false);
return Ok(());
},
};
assert_eq!(scan_class_pair_hit(meg_sl, 0, cp), 1_048_576);
}
let cp_fa: ClassPair = match try_build_class_pair("z[a-z]+a", false) {
Some(c) => c,
None => {
assert!(false);
return Ok(());
},
};
assert!(!cp_fa.anchor_second);
Ok(())
});
}

pub(crate) fn count_lit_matches_needles(sl: &[u8], needles: &[Str], bad_pr: LitScanProbe) -> bool {
for ni in 0u64..needles.len() as u64 {
let nd_v: Vec<u8> = needles[ni as usize].as_bytes().to_vec();
let nd = &nd_v[..];
let want: u64 = ref_count_lines_naive(sl, nd);
let got: u64 = count_literal_lines_simd(sl, nd, make_lit_probe(nd, false));
let got_bad: u64 = count_literal_lines_simd(sl, nd, bad_pr);
if got != want || got_bad != want {
rt::testing::Gen::show("needle", &needles[ni as usize]);
rt::testing::Gen::show("want", &want);
rt::testing::Gen::show("got", &got);
rt::testing::Gen::show("got_bad", &got_bad);
return false;
}
}
true
}

pub(crate) fn count_lit_fold_matches_needles(rsl: &[u8], lsl: &[u8], needles: &[Str], bad_pr: LitScanProbe) -> bool {
for ni in 0u64..needles.len() as u64 {
let nd_v: Vec<u8> = needles[ni as usize].as_bytes().to_vec();
let nd = &nd_v[..];
let want: u64 = ref_count_lines_naive(lsl, nd);
let got: u64 = count_lit_fold_lines_simd(rsl, nd, make_lit_probe(nd, true));
let got_bad: u64 = count_lit_fold_lines_simd(rsl, nd, bad_pr);
if got != want || got_bad != want {
rt::testing::Gen::show("needle", &needles[ni as usize]);
rt::testing::Gen::show("want", &want);
rt::testing::Gen::show("got", &got);
rt::testing::Gen::show("got_bad", &got_bad);
return false;
}
}
true
}

#[test]
fn w4_count_literal_lines_simd_tiers_rare_byte_prefix_bailout_and_direct_guards() {
rt::testing::check(|| {
let empty: &[u8] = b"";
let bad_pr: LitScanProbe = LitScanProbe { has_pair: true, k1: 99, k2: 99, c1: 0, m1: 0, c2: 0, m2: 0 };
let umax: u64 = u64::MAX;
// Direct upfront guards on every tier helper.
assert_eq!(count_literal_lines_simd(empty, empty, bad_pr), 0);
assert_eq!(count_literal_lines_simd(b"abc", empty, bad_pr), 0);
assert_eq!(count_literal_lines_simd(b"ab", b"abcd", bad_pr), 0);
assert_eq!(count_lit_tail(empty, b"a", 0, 0, 0), 0);
assert_eq!(count_lit_tail(b"abc", empty, 0, 3, 0), 0);
assert_eq!(count_lit_tail(b"ab", b"abcd", 0, umax, 1), 0);
assert_eq!(count_lit_tail(b"aaa", b"a", 99, umax, 0), 0);
let (rc0, ra0) = count_lit_rare_prefix(empty, b"!", 0, b'!');
assert!(rc0 == 0 && ra0 == 0);
let (rc1, ra1) = count_lit_rare_prefix(b"short!", b"!", 0, b'!');
assert!(rc1 == 0 && ra1 == 0);
let (rc2, ra2) = count_lit_rare_prefix(b"abc", b"abc", 3, b'c');
assert!(rc2 == 0 && ra2 == 0);
let (rc3, ra3) = count_lit_rare_prefix(b"abc", b"abc", 0, b'x');
assert!(rc3 == 0 && ra3 == 0);
let (rc4, ra4) = count_lit_rare_prefix(b"a\nb", b"a\nb", 1, b'\n');
assert!(rc4 == 0 && ra4 == 0);
assert_eq!(count_lit_m1(empty, b"a", b'a'), 0);
assert_eq!(count_lit_m1(b"ab", b"ab", b'a'), 0);
assert_eq!(count_lit_m1(b"aaaa", b"a", b'b'), 0);
assert_eq!(count_lit_m2(b"a", b"ab"), 0);
assert_eq!(count_lit_m2(b"abc", b"abc"), 0);
assert_eq!(count_lit_m3(b"ab", b"abc", 0, 1), 0);
assert_eq!(count_lit_m3(b"abc", b"abc", 1, 1), 0);
assert_eq!(count_lit_m3(b"abc", b"abc", 3, 0), 0);
assert_eq!(count_lit_m4(b"abc", b"abcd", 0, 1), 0);
assert_eq!(count_lit_m4(b"abcd", b"abcd", 2, 2), 0);
assert_eq!(count_lit_m4(b"abcd", b"abcd", 0, 4), 0);
assert_eq!(count_lit_pair_u32(b"abc", b"abc", 0, 1), 0);
assert_eq!(count_lit_pair_u32(b"123456789", b"123456789", 0, 1), 0);
assert_eq!(count_lit_pair_u32(b"abcde", b"abcde", 5, 0), 0);
assert_eq!(count_lit_pair_u64(b"1234567", b"1234567", 0, 1), 0);
assert_eq!(count_lit_pair_u64(b"0123456789abcdefg", b"0123456789abcdefg", 0, 1), 0);
assert_eq!(count_lit_pair_u64(b"0123456789", b"0123456789", 0, 10), 0);
assert_eq!(count_lit_pair_long(b"a", b"a", 0, 0), 0);
assert_eq!(count_lit_pair_long(b"ab", b"abcd", 0, 1), 0);
assert_eq!(count_lit_pair_long(b"abcd", b"abcd", 4, 0), 0);
// Direct-call short-needle guard on count_lit_pair_long (m = 2, 3, 7) with starts >= 64 and
// >= 128 and matching candidates inside the SIMD blocks, plus positive control m = 8.
let mut lhay: Bytes = Bytes::with_capacity(200);
for _ in 0u64..16 {
rt::push_byte(&mut lhay, b'.');
}
rt::push_bytes(&mut lhay, b"abcdefgh");
for _ in 0u64..20 {
rt::push_byte(&mut lhay, b'.');
}
rt::push_bytes(&mut lhay, b"abcdefgh\n");
for _ in 0u64..80 {
rt::push_byte(&mut lhay, b'.');
}
rt::push_bytes(&mut lhay, b"abcdefgh\n");
for _ in 0u64..64 {
rt::push_byte(&mut lhay, b'.');
}
let lsl = &lhay[..];
let lsl64 = &lsl[..76];
assert_eq!(count_lit_pair_long(lsl64, b"ab", 0, 1), 0);
assert_eq!(count_lit_pair_long(lsl64, b"abc", 0, 2), 0);
assert_eq!(count_lit_pair_long(lsl64, b"abcdefg", 0, 6), 0);
assert_eq!(count_lit_pair_long(lsl, b"ab", 0, 1), 0);
assert_eq!(count_lit_pair_long(lsl, b"abc", 0, 2), 0);
assert_eq!(count_lit_pair_long(lsl, b"abcdefg", 0, 6), 0);
assert_eq!(count_lit_pair_long(lsl64, b"abcdefgh", 0, 7), 1);
assert_eq!(count_lit_pair_long(lsl, b"abcdefgh", 0, 7), 2);
// Sparse rare-byte prefix completes entire 4096-byte buffer (no bailout).
let mut sparse: Bytes = Bytes::with_capacity(4096);
for i in 0u64..4096 {
if i == 500 || i == 2500 {
rt::push_byte(&mut sparse, b'!');
} else if i % 97 == 96 {
rt::push_byte(&mut sparse, b'\n');
} else {
rt::push_byte(&mut sparse, b'a');
}
}
let (sc, sa) = count_lit_rare_prefix(&sparse, b"!", 0, b'!');
assert!(sc == 2 && sa == 4096);
assert_eq!(count_literal_lines_simd(&sparse, b"!", make_lit_probe(b"!", false)), 2);
// Dense rare-byte prefix bails out early (done_at < starts) and matches oracle with SIMD tail.
let mut dense: Bytes = Bytes::with_capacity(4096);
for i in 0u64..4096 {
if i % 64 == 10 || i % 64 == 20 {
rt::push_bytes(&mut dense, b"ok!");
} else if i % 64 == 30 {
rt::push_bytes(&mut dense, b"no!");
} else if i % 64 == 63 {
rt::push_byte(&mut dense, b'\n');
} else {
rt::push_byte(&mut dense, b'e');
}
}
let (dc, da) = count_lit_rare_prefix(&dense, b"ok!", 2, b'!');
assert!(da < dense.len() as u64 - 2 && dc > 0);
let d_sl = &dense[..];
assert_eq!(count_literal_lines_simd(d_sl, b"ok!", make_lit_probe(b"ok!", false)), ref_count_lines_naive(d_sl, b"ok!"));
// Multiple matches spanning 64B and 128B boundaries on a single line count once; no trailing NL works.
let mut one: Bytes = Bytes::new();
for _ in 0u64..40 {
rt::push_bytes(&mut one, b"WARN....");
}
assert_eq!(count_literal_lines_simd(&one, b"WARN", make_lit_probe(b"WARN", false)), 1);
let no_nl: &[u8] = b"xxxxWARN";
assert_eq!(count_literal_lines_simd(no_nl, b"WARN", make_lit_probe(b"WARN", false)), 1);
Ok(())
});
}

#[test]
fn count_literal_lines_simd_matches_naive_oracle_across_length_tiers_and_boundary_sizes() {
rt::testing::prop("bgrep.count_literal_lines_simd matches naive oracle across length tiers and boundary sizes", Some(11400714819323198485), 5, || {
let bad_pr: LitScanProbe = LitScanProbe { has_pair: true, k1: 99, k2: 99, c1: 0, m1: 0, c2: 0, m2: 0 };
let needles: &[Str] = &[Str::lit("!"), Str::lit("z"), Str::lit("ok"), Str::lit("ok!"), Str::lit("WARN"), Str::lit("this"), Str::lit("alpha"), Str::lit("01234567"), Str::lit("dictionary"), Str::lit("0123456789abcdef"), Str::lit("abcdefghijklmnopqrst")];
let sizes: &[u64] = &[0, 1, 2, 3, 4, 16, 31, 32, 33, 63, 64, 65, 127, 128, 129, 255, 256, 257, 513, 1025];
let mut buf: Bytes = Bytes::new();
for si in 0u64..sizes.len() as u64 {
let target: u64 = sizes[si as usize];
buf.clear();
while (buf.len() as u64) < target {
let r: u64 = rt::testing::Gen::below(16);
if r == 0 {
rt::push_byte(&mut buf, b'\n');
} else if r == 1 && target >= 4 {
rt::push_bytes(&mut buf, b"ok!WARNthis!z");
} else if r == 2 && target >= 16 {
rt::push_bytes(&mut buf, b"dictionary0123456789abcdefghijklmnopqrst");
} else if r == 3 {
rt::push_bytes(&mut buf, b"alpha01234567");
} else {
rt::push_byte(&mut buf, b'a' + rt::testing::Gen::below(26) as u8);
}
}
rt::testing::Gen::show("target", &target);
assert!(count_lit_matches_needles(&(&buf)[..target as usize], needles, bad_pr));
}
Ok(())
});
}

#[test]
fn w5_count_byte_avx2_find_fold_with_probe_bound_and_count_lit_fold_lines_simd_parity() {
rt::testing::check(|| {
// count_byte_avx2 across 8192B threshold and 255*256=65280B accumulator flush boundary.
let cb_sizes: &[u64] = &[0, 1, 255, 256, 8191, 8192, 8193, 65279, 65280, 65281, 131072];
let mut all_nl: Bytes = Bytes::with_capacity(131072);
let mut mix: Bytes = Bytes::with_capacity(131072);
for i in 0u64..131072 {
rt::push_byte(&mut all_nl, b'\n');
rt::push_byte(&mut mix, if i % 37 == 11 || i % 256 == 255 {
b'\n'
} else {
b'a'
});
}
let av = &all_nl[..];
let mv = &mix[..];
for si in 0u64..cb_sizes.len() as u64 {
let k: u64 = cb_sizes[si as usize];
assert_eq!(count_byte_avx2(&av[..k as usize], b'\n'), k);
assert_eq!(count_byte_avx2(&mv[..k as usize], b'\n'), rt::bytes::count_byte(&mv[..k as usize], b'\n'));
}
// find_fold_with_probe (!has_pair) must never scan or return past `to`.
let bounded: &[u8] = b"aaaaaaaXbbbb";
let single_pr: LitScanProbe = make_lit_probe(b"x", true);
assert_eq!(find_fold_with_probe(bounded, 0, 7, b"x", single_pr), 7);
assert_eq!(find_fold_with_probe(bounded, 0, 8, b"x", single_pr), 7);
// Multiple folded matches spanning 64B/128B boundaries on one line count once; no trailing NL.
let mut one: Bytes = Bytes::new();
for _ in 0u64..40 {
rt::push_bytes(&mut one, b"hAnDlEd.");
}
assert_eq!(count_lit_fold_lines_simd(&one, b"handled", make_lit_probe(b"handled", true)), 1);
assert_eq!(count_lit_fold_lines_simd(b"xxxxWaRn", b"warn", make_lit_probe(b"warn", true)), 1);
// Sparse and dense rare-byte fold prefix both match exact oracle.
let mut dense: Bytes = Bytes::with_capacity(4096);
let mut dlow: Bytes = Bytes::with_capacity(4096);
for i in 0u64..4096 {
let ch: &[u8] = if i % 64 == 10 {
&b"wArN"[..]
} else if i % 64 == 24 {
&b"WaRn"[..]
} else if i % 64 == 40 {
&b"ward"[..]
} else if i % 64 == 63 {
&b"\n"[..]
} else {
&b"a"[..]
};
for ci in 0u64..ch.len() as u64 {
rt::push_byte(&mut dense, ch[ci as usize]);
rt::push_byte(&mut dlow, ch[ci as usize].to_ascii_lowercase());
}
}
let (dc, da) = count_lit_fold_rare_prefix(&dense, b"warn", 0, b'w', 32);
assert!(da < dense.len() as u64 - 3 && dc > 0);
assert_eq!(count_lit_fold_lines_simd(&dense, b"warn", make_lit_probe(b"warn", true)), ref_count_lines_naive(&dlow, b"warn"));
// Mapped-line speculative scan must not leak wrong line numbers or raw binary on PCRE2 error.
{
let _layer_148 = rt::sys::SystemFs::provide();

let dir: Str = rt::os::temp_dir("/tmp", "b2_bgrep_w5_pcre")?;
let end_141__ = 'defer_141: {
let o_ln: Options = match argv_opts(&[Str::lit("--mmap"), Str::lit("-j1"), Str::lit("-I"), Str::lit("-n"), Str::lit("-P"), Str::lit("((a+)+)b\\1")]) { Ok(v) => v, Err(e) => break 'defer_141 Err(e.into()) };
let o_tx: Options = match argv_opts(&[Str::lit("--mmap"), Str::lit("-j1"), Str::lit("-I"), Str::lit("-a"), Str::lit("-n"), Str::lit("-P"), Str::lit("((a+)+)b\\1")]) { Ok(v) => v, Err(e) => break 'defer_141 Err(e.into()) };
let e_ln: Engine = match Engine::new(&o_ln) { Ok(v) => v, Err(e) => break 'defer_141 Err(e.into()) };
let e_tx: Engine = match Engine::new(&o_tx) { Ok(v) => v, Err(e) => break 'defer_141 Err(e.into()) };
let mut evil: Bytes = Bytes::with_capacity(43);
for _ in 0u64..40 {
rt::push_byte(&mut evil, b'a');
}
rt::push_bytes(&mut evil, b"!b\n");
let ev = &evil[..];
// 0: match before error -> relined 131073:aabaa; 1: NUL on matching line -> dropped (kept under -a);
// 2: NUL after error line in same chunk -> dropped; 3: NUL with no match before error -> dropped.
for kind in 0u64..4 {
let p: Str = rt::text(&[&dir, &"/c", &kind, &".bin"]);
let mut buf: Bytes = Bytes::with_capacity((HUGE + 64) as usize);
for _ in 0u64..131_072 {
rt::push_bytes(&mut buf, b"x\n");
}
if kind == 1 {
rt::push_bytes(&mut buf, b"aabaa\x00\n");
} else if kind == 3 {
rt::push_bytes(&mut buf, b"z\x00\n");
} else {
rt::push_bytes(&mut buf, b"aabaa\n");
}
rt::push_bytes(&mut buf, ev);
if kind == 2 {
rt::push_bytes(&mut buf, b"z\x00\n");
}
while (buf.len() as u64) < HUGE {
rt::push_bytes(&mut buf, b"x\n");
}
{
let wf: Fd = match rt::sys::fs::open(&p, OpenHow::Truncate) { Ok(v) => v, Err(e) => break 'defer_141 Err(e.into()) };
let _wf_guard = Scoped::new(wf, rt::os::close_quiet);
match rt::sys::fs::write_all(wf, &buf) { Ok(v) => v, Err(e) => break 'defer_141 Err(e.into()) };
}
let fd: Fd = match rt::os::open(&p, rt::os::O_RDONLY, 0) { Ok(v) => v, Err(e) => break 'defer_141 Err(e.into()) };
let _fd_guard = Scoped::new(fd, rt::os::close_quiet);
let mut carry: Bytes = Bytes::new();
let mut sink: Bytes = Bytes::new();
rt::push_bytes(&mut sink, b"pre\n");
let mut ctx: Ctx = Ctx::new(0, 0);
let pv: Vec<u8> = p.as_bytes().to_vec();
let code: i32 = match 'try_146: {
let _ = match try_search_huge_mapped_lines(&pv, &o_ln, &e_ln, fd, buf.len() as u64, PathOrigin::Explicit, &mut carry, &mut sink, &mut ctx, &make_paint(&pv, &o_ln, false, file_shape(&o_ln)), file_shape(&o_ln), SinkMode::Buffer) { Ok(v) => v, Err(e) => break 'try_146 Err(e) };
Ok(0)
} { Ok(v) => v, Err(rt::OneOf2::A(Errno { code: c })) => c, Err(e) => break 'defer_141 Err(e.into()), };
assert_eq!(code, ERR_PCRE_MATCH_LIMIT);
let want: &[u8] = if kind == 0 {
&b"pre\n131073:aabaa\n"[..]
} else {
&b"pre\n"[..]
};
assert!(&sink == want);
if kind == 1 {
carry.clear();
sink.clear();
rt::push_bytes(&mut sink, b"pre\n");
let tcode: i32 = match 'try_147: {
let _ = match try_search_huge_mapped_lines(&pv, &o_tx, &e_tx, fd, buf.len() as u64, PathOrigin::Explicit, &mut carry, &mut sink, &mut ctx, &make_paint(&pv, &o_tx, false, file_shape(&o_tx)), file_shape(&o_tx), SinkMode::Buffer) { Ok(v) => v, Err(e) => break 'try_147 Err(e) };
Ok(0)
} { Ok(v) => v, Err(rt::OneOf2::A(Errno { code: c })) => c, Err(e) => break 'defer_141 Err(e.into()), };
assert_eq!(tcode, ERR_PCRE_MATCH_LIMIT);
assert!(&sink == b"pre\n131073:aabaa\x00\n");
}
}
Ok(())
};
{
let _ = rt::os::remove_all(&dir);

}
end_141__
}
});
}

#[test]
fn count_lit_fold_lines_simd_matches_naive_oracle_across_length_tiers_and_boundary_sizes() {
rt::testing::prop("bgrep.count_lit_fold_lines_simd matches naive oracle across length tiers and boundary sizes", Some(5871781006564002453), 5, || {
let bad_pr: LitScanProbe = LitScanProbe { has_pair: true, k1: 99, k2: 99, c1: 0, m1: 0, c2: 0, m2: 0 };
let needles: &[Str] = &[Str::lit("!"), Str::lit("z"), Str::lit("x"), Str::lit("ok"), Str::lit("ok!"), Str::lit("warn"), Str::lit("this"), Str::lit("alpha"), Str::lit("handled"), Str::lit("01234567"), Str::lit("dictionary"), Str::lit("0123456789abcdef")];
let sizes: &[u64] = &[0, 1, 2, 3, 4, 31, 32, 63, 64, 65, 127, 128, 129, 255, 256, 257, 513, 1025];
let mut raw: Bytes = Bytes::new();
let mut low: Bytes = Bytes::new();
for si in 0u64..sizes.len() as u64 {
let target: u64 = sizes[si as usize];
raw.clear();
low.clear();
while (raw.len() as u64) < target {
let r: u64 = rt::testing::Gen::below(16);
let chunk: &[u8] = if r == 0 {
&b"\n"[..]
} else if r == 1 && target >= 4 {
&b"Ok!wArNThIs!Z"[..]
} else if r == 2 && target >= 16 {
&b"DiCtIoNaRy0123456789AbCdEf"[..]
} else if r == 3 {
&b"AlPhA HaNdLeD"[..]
} else if rt::testing::Gen::bool() {
&b"X"[..]
} else {
&b"e"[..]
};
for ci in 0u64..chunk.len() as u64 {
if (raw.len() as u64) < target {
let b: u8 = chunk[ci as usize];
rt::push_byte(&mut raw, b);
rt::push_byte(&mut low, b.to_ascii_lowercase());
}
}
}
rt::testing::Gen::show("target", &target);
assert!(count_lit_fold_matches_needles(&(&raw)[..target as usize], &(&low)[..target as usize], needles, bad_pr));
}
Ok(())
});
}
