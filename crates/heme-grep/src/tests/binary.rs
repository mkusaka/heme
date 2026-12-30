//! `apps/bgrep/binary_tests.blood`.
use crate::*;
#[allow(unused_imports)]
use crate::tests_alt_perf::*;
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

#[test]
fn scan_skips_a_file_with_a_nul_in_its_first_8_kib() {
rt::testing::check(|| {
let data: Vec<u8> = vec![65, 0, 66];
assert!(is_binary(&data));
let needle_a: Vec<u8> = text("A");
let got: Scan = lit_scan(&data, &needle_a, false);
assert!(got.binary);
assert_eq!(got.lines.len() as u64, 0);
Ok(())
});
}

#[test]
fn the_reader_allocates_only_its_8_kib_head_before_the_binary_verdict() {
rt::testing::check(|| {
{
let _layer_1 = rt::tasks::deterministic();
let _layer_2 = rt::sys::SystemFs::provide();

let root: Str = rt::os::temp_dir("/tmp", "b2_bgrep_lean")?;
let path: Str = rt::path::join(&root, "big.bin");
let mut body: Vec<u8> = vec![65; 70000];
body[3] = 0;
rt::sys::fs::write(&path, &body)?;
let mut into: Bytes = Bytes::with_capacity(1024);
let load: Load = read_lean(path.as_bytes(), &mut into, ReadPolicy { binary: BinaryScan::Check, encoding: Encoding::Auto, known_size: None, expect_reg: false });
let binary: bool = matches!(close_load(load), LoadTag::Binary(..));
assert!(binary);
assert_eq!(into.len() as u64, 8192);
rt::os::remove_all(&root)?;
Ok(())
}
});
}

#[test]
fn full_buffer_nul_detection_catches_late_nul_past_8_kib_and_honors_a_text() {
rt::testing::check(|| {
{
let _layer_5 = rt::tasks::deterministic();
let _layer_6 = rt::sys::SystemFs::provide();

let root: Str = rt::os::temp_dir("/tmp", "b2_bgrep_nul")?;
let end_3__ = 'defer_3: {
let path: Str = rt::path::join(&root, "late.bin");
let mut body: Vec<u8> = Vec::with_capacity(110000);
let foo_ln: Vec<u8> = text("foo\n");
let bar_ln: Vec<u8> = text("bar\n");
body.extend_from_slice(&foo_ln);
for _i in 0u64..100000 {
body.push(120);
}
body.push(10);
let nul_off: u64 = body.len() as u64;
body.push(0);
body.extend_from_slice(&bar_ln);
assert!(is_binary(&body));
match rt::sys::fs::write(&path, &body) { Ok(v) => v, Err(e) => break 'defer_3 Err(e.into()) };
let mut into: Bytes = Bytes::new();
let load: Load = read_lean(path.as_bytes(), &mut into, ReadPolicy { binary: BinaryScan::Check, encoding: Encoding::Auto, known_size: None, expect_reg: false });
assert!((match close_load(load) {
LoadTag::Binary(at) => at == nul_off,
_ => false,
}));
let load_a: Load = read_lean(path.as_bytes(), &mut into, ReadPolicy { binary: BinaryScan::Allow, encoding: Encoding::Auto, known_size: None, expect_reg: false });
assert!(matches!(close_load(load_a), LoadTag::Whole));
let opts_bar: Options = match argv_opts(&[Str::lit("bar")]) { Ok(v) => v, Err(e) => break 'defer_3 Err(e.into()) };
let e_bar: Engine = match Engine::new(&opts_bar) { Ok(v) => v, Err(e) => break 'defer_3 Err(e.into()) };
let mut scratch: Bytes = Bytes::new();
let mut sink: Bytes = Bytes::new();
let mut ctx: Ctx = Ctx::new(0, 0);
let w_hit: FileHit = match search_file(path.as_bytes(), &opts_bar, &e_bar, false, PathOrigin::Walked, &mut scratch, &mut sink, &mut ctx, SinkMode::Buffer) { Ok(v) => v, Err(e) => break 'defer_3 Err(e.into()) };
assert!(!w_hit.matched && sink.is_empty());
let x_hit: FileHit = match search_file(path.as_bytes(), &opts_bar, &e_bar, false, PathOrigin::Explicit, &mut scratch, &mut sink, &mut ctx, SinkMode::Buffer) { Ok(v) => v, Err(e) => break 'defer_3 Err(e.into()) };
assert!(x_hit.matched);
let notice: Str = match bytes_to_str(&sink) { Ok(v) => v, Err(e) => break 'defer_3 Err(e.into()) };
assert!(notice.contains(&*rt::text(&[&"binary file matches (found \"\\0\" byte around offset ", &nul_off, &")"])));
sink.clear();
let opts_miss: Options = match argv_opts(&[Str::lit("zzzz_missing")]) { Ok(v) => v, Err(e) => break 'defer_3 Err(e.into()) };
let e_miss: Engine = match Engine::new(&opts_miss) { Ok(v) => v, Err(e) => break 'defer_3 Err(e.into()) };
let m_hit: FileHit = match search_file(path.as_bytes(), &opts_miss, &e_miss, false, PathOrigin::Explicit, &mut scratch, &mut sink, &mut ctx, SinkMode::Buffer) { Ok(v) => v, Err(e) => break 'defer_3 Err(e.into()) };
assert!(!m_hit.matched && sink.is_empty());
sink.clear();
let opts_text: Options = match argv_opts(&[Str::lit("-a"), Str::lit("bar")]) { Ok(v) => v, Err(e) => break 'defer_3 Err(e.into()) };
let e_text: Engine = match Engine::new(&opts_text) { Ok(v) => v, Err(e) => break 'defer_3 Err(e.into()) };
let t_hit: FileHit = match search_file(path.as_bytes(), &opts_text, &e_text, false, PathOrigin::Walked, &mut scratch, &mut sink, &mut ctx, SinkMode::Buffer) { Ok(v) => v, Err(e) => break 'defer_3 Err(e.into()) };
assert!(t_hit.matched && t_hit.matched_lines == 1);
assert!(rt::bytes::find_byte(&sink, 0, sink.len() as u64, 0) < sink.len() as u64);
Ok(())
};
t_cleanup(&root);
end_3__
}
});
}

#[test]
fn streamed_huge_file_aborts_cleanly_on_late_nul_across_j_1_and_j_4_with_json_binary_offset() {
rt::testing::check(|| {
{
let _layer_9 = rt::tasks::deterministic();
let _layer_10 = rt::sys::SystemFs::provide();

let root: Str = rt::os::temp_dir("/tmp", "b2_bgrep_hnul")?;
let end_7__ = 'defer_7: {
let path: Str = rt::path::join(&root, "huge.bin");
let mut filler: Vec<u8> = vec![97; 63];
filler.push(10);
let mut body: Vec<u8> = Vec::with_capacity(9000000);
let ne_ln: Vec<u8> = text("needle_early\n");
let na_ln: Vec<u8> = text("needle_after\n");
body.extend_from_slice(&ne_ln);
while body.len() < 8500000 {
body.extend_from_slice(&filler);
}
let nul_off: u64 = body.len() as u64;
body.push(0);
body.extend_from_slice(&na_ln);
match rt::sys::fs::write(&path, &body) { Ok(v) => v, Err(e) => break 'defer_7 Err(e.into()) };
let opts1: Options = match argv_opts(&[Str::lit("-j1"), Str::lit("needle_early|needle_after")]) { Ok(v) => v, Err(e) => break 'defer_7 Err(e.into()) };
let e1: Engine = match Engine::new(&opts1) { Ok(v) => v, Err(e) => break 'defer_7 Err(e.into()) };
let mut scratch: Bytes = Bytes::new();
let mut sink1: Bytes = Bytes::new();
let mut ctx: Ctx = Ctx::new(0, 0);
let h1: FileHit = match search_file(path.as_bytes(), &opts1, &e1, false, PathOrigin::Walked, &mut scratch, &mut sink1, &mut ctx, SinkMode::Buffer) { Ok(v) => v, Err(e) => break 'defer_7 Err(e.into()) };
assert!(h1.matched && h1.matched_lines == 1);
let out1: Str = match bytes_to_str(&sink1) { Ok(v) => v, Err(e) => break 'defer_7 Err(e.into()) };
assert!(out1.contains("needle_early"));
assert!(!out1.contains("needle_after"));
assert!(out1.contains(&*rt::text(&[&"WARNING: stopped searching binary file after match (found \"\\0\" byte around offset ", &nul_off, &")"])));
let opts_j: Options = match argv_opts(&[Str::lit("-j4"), Str::lit("--json"), Str::lit("needle_early|needle_after")]) { Ok(v) => v, Err(e) => break 'defer_7 Err(e.into()) };
let ej: Engine = match Engine::new(&opts_j) { Ok(v) => v, Err(e) => break 'defer_7 Err(e.into()) };
let mut sinkj: Bytes = Bytes::new();
let hj: FileHit = match search_file(path.as_bytes(), &opts_j, &ej, false, PathOrigin::Walked, &mut scratch, &mut sinkj, &mut ctx, SinkMode::Buffer) { Ok(v) => v, Err(e) => break 'defer_7 Err(e.into()) };
assert!(hj.matched && hj.matched_lines == 1);
let outj: Str = match bytes_to_str(&sinkj) { Ok(v) => v, Err(e) => break 'defer_7 Err(e.into()) };
assert!(outj.contains(&*rt::text(&[&"\"binary_offset\":", &nul_off])));
let opts_a: Options = match argv_opts(&[Str::lit("-j4"), Str::lit("-a"), Str::lit("-c"), Str::lit("needle_early|needle_after")]) { Ok(v) => v, Err(e) => break 'defer_7 Err(e.into()) };
let ea: Engine = match Engine::new(&opts_a) { Ok(v) => v, Err(e) => break 'defer_7 Err(e.into()) };
let mut sinka: Bytes = Bytes::new();
let ha: FileHit = match search_file(path.as_bytes(), &opts_a, &ea, false, PathOrigin::Walked, &mut scratch, &mut sinka, &mut ctx, SinkMode::Buffer) { Ok(v) => v, Err(e) => break 'defer_7 Err(e.into()) };
assert!(ha.matched && ha.matched_lines == 2);
Ok(())
};
t_cleanup(&root);
end_7__
}
});
}

#[test]
fn max_count_0_suppresses_matches_for_l_q_and_explicit_binary_files_explicit_binary_skips_truncated_line() {
rt::testing::check(|| {
{
let _layer_13 = rt::tasks::deterministic();
let _layer_14 = rt::sys::SystemFs::provide();

let dir: Str = rt::os::temp_dir("/tmp", "b2_bgrep_m0_bin")?;
let end_11__ = 'defer_11: {
let txt_path: Str = rt::text(&[&dir, &"/two.txt"]);
match rt::sys::fs::write(&txt_path, &text("foo\nbar\n")) { Ok(v) => v, Err(e) => break 'defer_11 Err(e.into()) };
let bin_path: Str = rt::text(&[&dir, &"/bin.dat"]);
let mut b: Vec<u8> = Vec::new();
b.push(102);
b.push(111);
b.push(111);
b.push(0);
b.push(98);
b.push(10);
match rt::sys::fs::write(&bin_path, &b) { Ok(v) => v, Err(e) => break 'defer_11 Err(e.into()) };
// file_limit preserves Some(0) under -l and -q.
let ol: Options = match argv_opts(&[Str::lit("-m"), Str::lit("0"), Str::lit("-l"), Str::lit("foo")]) { Ok(v) => v, Err(e) => break 'defer_11 Err(e.into()) };
assert!(matches!(file_limit(&ol), Some(0)));
let oq: Options = match argv_opts(&[Str::lit("-m"), Str::lit("0"), Str::lit("-q"), Str::lit("foo")]) { Ok(v) => v, Err(e) => break 'defer_11 Err(e.into()) };
assert!(matches!(file_limit(&oq), Some(0)));
let mut scratch: Bytes = Bytes::new();
let mut sink: Bytes = Bytes::new();
let mut ctx: Ctx = Ctx::new(0, 0);
let el: Engine = match Engine::new(&ol) { Ok(v) => v, Err(e) => break 'defer_11 Err(e.into()) };
let hl: FileHit = match search_file(txt_path.as_bytes(), &ol, &el, false, PathOrigin::Explicit, &mut scratch, &mut sink, &mut ctx, SinkMode::Buffer) { Ok(v) => v, Err(e) => break 'defer_11 Err(e.into()) };
assert!(!hl.matched && sink.is_empty());
// -m 0 on explicit binary returns no_hit and emits nothing.
let om: Options = match argv_opts(&[Str::lit("-m"), Str::lit("0"), Str::lit("foo")]) { Ok(v) => v, Err(e) => break 'defer_11 Err(e.into()) };
let em: Engine = match Engine::new(&om) { Ok(v) => v, Err(e) => break 'defer_11 Err(e.into()) };
let hb: FileHit = match search_file(bin_path.as_bytes(), &om, &em, false, PathOrigin::Explicit, &mut scratch, &mut sink, &mut ctx, SinkMode::Buffer) { Ok(v) => v, Err(e) => break 'defer_11 Err(e.into()) };
assert!(!hb.matched && sink.is_empty());
// Long single-line explicit binary (> 8 KiB) must not false-match -v, $, or -w on truncated head.
let long_path: Str = rt::text(&[&dir, &"/long.bin"]);
let mut lb: Vec<u8> = Vec::with_capacity(9030);
lb.push(102);
lb.push(111);
lb.push(111);
lb.push(98);
lb.push(97);
lb.push(114);
lb.push(0);
for _i in 0..8189u64 {
lb.push(32);
}
lb.push(102);
lb.push(111);
lb.push(111);
lb.push(98);
lb.push(97);
lb.push(114);
lb.push(10);
match rt::sys::fs::write(&long_path, &lb) { Ok(v) => v, Err(e) => break 'defer_11 Err(e.into()) };
let ov: Options = match argv_opts(&[Str::lit("-v"), Str::lit("foobar")]) { Ok(v) => v, Err(e) => break 'defer_11 Err(e.into()) };
let ev: Engine = match Engine::new(&ov) { Ok(v) => v, Err(e) => break 'defer_11 Err(e.into()) };
let hv: FileHit = match search_file(long_path.as_bytes(), &ov, &ev, false, PathOrigin::Explicit, &mut scratch, &mut sink, &mut ctx, SinkMode::Buffer) { Ok(v) => v, Err(e) => break 'defer_11 Err(e.into()) };
assert!(!hv.matched && sink.is_empty());
let ow: Options = match argv_opts(&[Str::lit("-w"), Str::lit("fo")]) { Ok(v) => v, Err(e) => break 'defer_11 Err(e.into()) };
let ew: Engine = match Engine::new(&ow) { Ok(v) => v, Err(e) => break 'defer_11 Err(e.into()) };
let hw: FileHit = match search_file(long_path.as_bytes(), &ow, &ew, false, PathOrigin::Explicit, &mut scratch, &mut sink, &mut ctx, SinkMode::Buffer) { Ok(v) => v, Err(e) => break 'defer_11 Err(e.into()) };
assert!(!hw.matched && sink.is_empty());
let od: Options = match argv_opts(&[Str::lit(" $")]) { Ok(v) => v, Err(e) => break 'defer_11 Err(e.into()) };
let ed: Engine = match Engine::new(&od) { Ok(v) => v, Err(e) => break 'defer_11 Err(e.into()) };
let hd: FileHit = match search_file(long_path.as_bytes(), &od, &ed, false, PathOrigin::Explicit, &mut scratch, &mut sink, &mut ctx, SinkMode::Buffer) { Ok(v) => v, Err(e) => break 'defer_11 Err(e.into()) };
assert!(!hd.matched && sink.is_empty());
Ok(())
};
let _ = rt::sys::fs::remove_tree(&dir);
end_11__
}
});
}

#[test]
fn mode_is_stdin_source_accepts_fifo_regular_file_and_socket_rejects_dev_null_chardev() {
rt::testing::check(|| {
assert!(mode_is_stdin_source(4096 | 384)); // S_IFIFO
assert!(mode_is_stdin_source(32768 | 420)); // S_IFREG
assert!(mode_is_stdin_source(49152 | 493)); // S_IFSOCK
assert!(!mode_is_stdin_source(8192 | 438)); // S_IFCHR (/dev/null, tty)
assert!(!mode_is_stdin_source(16384 | 493)); // S_IFDIR
assert!(!mode_is_stdin_source(24576 | 384)); // S_IFBLK
assert!(!mode_is_stdin_source(0));
Ok(())
});
}

#[test]
fn early_exit_64_kib_streaming_for_q_and_l_matches_rg_binary_cutoff() {
rt::testing::check(|| {
{
let _layer_18 = rt::tasks::deterministic();
let _layer_19 = rt::sys::SystemFs::provide();

let root: Str = rt::os::temp_dir("/tmp", "b2_bgrep_qstream")?;
let end_15__ = 'defer_15: {
// NUL at ~61 KiB (inside first 64 KiB read): skipped as binary.
let p_in: Str = rt::path::join(&root, "in64k.bin");
let mut b_in: Vec<u8> = Vec::with_capacity(63000);
let foo_ln: Vec<u8> = text("foo\n");
b_in.extend_from_slice(&foo_ln);
for _i in 0u64..61440 {
b_in.push(120);
}
b_in.push(0);
b_in.push(10);
match rt::sys::fs::write(&p_in, &b_in) { Ok(v) => v, Err(e) => break 'defer_15 Err(e.into()) };
// NUL at ~68 KiB (past first 64 KiB read): stops early on chunk 1 hit.
let p_past: Str = rt::path::join(&root, "past64k.bin");
let mut b_past: Vec<u8> = Vec::with_capacity(70000);
b_past.extend_from_slice(&foo_ln);
for _i in 0u64..69632 {
b_past.push(120);
}
b_past.push(0);
b_past.push(10);
match rt::sys::fs::write(&p_past, &b_past) { Ok(v) => v, Err(e) => break 'defer_15 Err(e.into()) };
let o_q: Options = match argv_opts(&[Str::lit("-q"), Str::lit("foo")]) { Ok(v) => v, Err(e) => break 'defer_15 Err(e.into()) };
let e: Engine = match Engine::new(&o_q) { Ok(v) => v, Err(e) => break 'defer_15 Err(e.into()) };
let mut scratch: Bytes = Bytes::with_capacity(65536);
let mut sink: Bytes = Bytes::new();
let mut ctx: Ctx = Ctx::new(0, 0);
let h_in: FileHit = match search_file(p_in.as_bytes(), &o_q, &e, false, PathOrigin::Walked, &mut scratch, &mut sink, &mut ctx, SinkMode::Buffer) { Ok(v) => v, Err(e) => break 'defer_15 Err(e.into()) };
assert!(!h_in.matched);
let h_past: FileHit = match search_file(p_past.as_bytes(), &o_q, &e, false, PathOrigin::Walked, &mut scratch, &mut sink, &mut ctx, SinkMode::Buffer) { Ok(v) => v, Err(e) => break 'defer_15 Err(e.into()) };
assert!(h_past.matched);
// Buffer never grew past one 64 KiB chunk.
assert!(scratch.len() <= 65536);
Ok(())
};
t_cleanup(&root);
end_15__
}
});
}

#[test]
fn is_early_stream_preserves_64_kib_early_streaming_on_multi_core_l_files_without_match_and_m1_and_nul_past_64_kib_agrees_a() {
rt::testing::check(|| {
// 1. Multi-core DirFd workers stream 64 KiB chunks directly for -q, -l, --files-without-match, and -m1.
let o_l: Options = argv_opts(&[Str::lit("-l"), Str::lit("(foo|bar)[0-9]+")])?;
assert!(is_early_stream(&o_l, file_shape(&o_l)));
let o_fwm: Options = argv_opts(&[Str::lit("--files-without-match"), Str::lit("-v"), Str::lit("foo")])?;
assert!(is_early_stream(&o_fwm, file_shape(&o_fwm)));
let o_m1: Options = argv_opts(&[Str::lit("-m1"), Str::lit("(foo|bar)[0-9]+")])?;
assert!(is_early_stream(&o_m1, file_shape(&o_m1)));
let o_m2: Options = argv_opts(&[Str::lit("-m2"), Str::lit("(foo|bar)[0-9]+")])?;
assert!(!is_early_stream(&o_m2, file_shape(&o_m2)));
let o_plain: Options = argv_opts(&[Str::lit("(foo|bar)[0-9]+")])?;
assert!(!is_early_stream(&o_plain, file_shape(&o_plain)));
// 2. NUL past 64 KiB with matches in 0..64 KiB agrees across plain, -m2, -m1, -l, -q, -c, and slab ingest.
{
let _layer_22 = rt::tasks::deterministic();
let _layer_23 = rt::sys::SystemFs::provide();
let _layer_24 = rt::sys::SystemStdio::provide();

let root: Str = rt::os::temp_dir("/tmp", "b2_bgrep_nul64k")?;
let end_20__ = 'defer_20: {
let p_past: Str = rt::path::join(&root, "past64k.bin");
let mut b_past: Vec<u8> = Vec::with_capacity(70100);
let hdr: Vec<u8> = text("foo\nbar\nfoo\n");
let tail_foo: Vec<u8> = text("\nfoo\n");
b_past.extend_from_slice(&hdr);
for _i in 0u64..70000 {
b_past.push(b'x');
}
b_past.push(0);
b_past.extend_from_slice(&tail_foo);
match rt::sys::fs::write(&p_past, &b_past) { Ok(v) => v, Err(e) => break 'defer_20 Err(e.into()) };
let mut scratch: Bytes = Bytes::new();
let mut sink: Bytes = Bytes::new();
let mut ctx: Ctx = Ctx::new(0, 0);
// Plain walked search emits matches before NUL + StoppedAfterMatch warning (matched == true).
let o_p: Options = match argv_opts(&[Str::lit("(foo|qux)")]) { Ok(v) => v, Err(e) => break 'defer_20 Err(e.into()) };
let e_p: Engine = match Engine::new(&o_p) { Ok(v) => v, Err(e) => break 'defer_20 Err(e.into()) };
let h_p: FileHit = match search_file(p_past.as_bytes(), &o_p, &e_p, false, PathOrigin::Walked, &mut scratch, &mut sink, &mut ctx, SinkMode::Buffer) { Ok(v) => v, Err(e) => break 'defer_20 Err(e.into()) };
assert!(h_p.matched && h_p.matched_lines == 2);
let out_p: Str = match bytes_to_str(&sink) { Ok(v) => v, Err(e) => break 'defer_20 Err(e.into()) };
assert!(out_p.contains("WARNING: stopped searching binary file after match (found \"\\0\" byte around offset 70012)"));
// -m2 stops cleanly in chunk 1 before reading chunk 2's NUL (no warning, matched == true).
sink.clear();
let o_2: Options = match argv_opts(&[Str::lit("-m2"), Str::lit("(foo|qux)")]) { Ok(v) => v, Err(e) => break 'defer_20 Err(e.into()) };
let h_2: FileHit = match search_file(p_past.as_bytes(), &o_2, &(match Engine::new(&o_2) { Ok(v) => v, Err(e) => break 'defer_20 Err(e.into()) }), false, PathOrigin::Walked, &mut scratch, &mut sink, &mut ctx, SinkMode::Buffer) { Ok(v) => v, Err(e) => break 'defer_20 Err(e.into()) };
assert!(h_2.matched && h_2.matched_lines == 2);
assert!(!rt::text::contains(&(match bytes_to_str(&sink) { Ok(v) => v, Err(e) => break 'defer_20 Err(e.into()) }), "WARNING"));
// -m1, -l, and -q all match via 64 KiB early streaming; walked -c suppresses partial binary count.
sink.clear();
let o_1: Options = match argv_opts(&[Str::lit("-m1"), Str::lit("(foo|qux)")]) { Ok(v) => v, Err(e) => break 'defer_20 Err(e.into()) };
let h_1: FileHit = match search_file(p_past.as_bytes(), &o_1, &(match Engine::new(&o_1) { Ok(v) => v, Err(e) => break 'defer_20 Err(e.into()) }), false, PathOrigin::Walked, &mut scratch, &mut sink, &mut ctx, SinkMode::Buffer) { Ok(v) => v, Err(e) => break 'defer_20 Err(e.into()) };
assert!(h_1.matched && h_1.matched_lines == 1);
sink.clear();
let o_list: Options = match argv_opts(&[Str::lit("-l"), Str::lit("(foo|qux)")]) { Ok(v) => v, Err(e) => break 'defer_20 Err(e.into()) };
let h_list: FileHit = match search_file(p_past.as_bytes(), &o_list, &(match Engine::new(&o_list) { Ok(v) => v, Err(e) => break 'defer_20 Err(e.into()) }), false, PathOrigin::Walked, &mut scratch, &mut sink, &mut ctx, SinkMode::Buffer) { Ok(v) => v, Err(e) => break 'defer_20 Err(e.into()) };
assert!(h_list.matched && (match bytes_to_str(&sink) { Ok(v) => v, Err(e) => break 'defer_20 Err(e.into()) }) == rt::text(&[&p_past, &"\n"]));
sink.clear();
let o_q: Options = match argv_opts(&[Str::lit("-q"), Str::lit("(foo|qux)")]) { Ok(v) => v, Err(e) => break 'defer_20 Err(e.into()) };
let h_q: FileHit = match search_file(p_past.as_bytes(), &o_q, &(match Engine::new(&o_q) { Ok(v) => v, Err(e) => break 'defer_20 Err(e.into()) }), false, PathOrigin::Walked, &mut scratch, &mut sink, &mut ctx, SinkMode::Buffer) { Ok(v) => v, Err(e) => break 'defer_20 Err(e.into()) };
assert!(h_q.matched && sink.is_empty());
sink.clear();
let o_c: Options = match argv_opts(&[Str::lit("-c"), Str::lit("(foo|qux)")]) { Ok(v) => v, Err(e) => break 'defer_20 Err(e.into()) };
let h_c: FileHit = match search_file(p_past.as_bytes(), &o_c, &(match Engine::new(&o_c) { Ok(v) => v, Err(e) => break 'defer_20 Err(e.into()) }), false, PathOrigin::Walked, &mut scratch, &mut sink, &mut ctx, SinkMode::Buffer) { Ok(v) => v, Err(e) => break 'defer_20 Err(e.into()) };
assert!(!h_c.matched && sink.is_empty());
// Multi-core DirFd search_file_at matches sequential search_file byte-for-byte on NUL past 64 KiB.
let root_fd: DirFd = match rt::DirFd::open_dir(&root) { Ok(v) => v, Err(e) => break 'defer_20 Err(e.into()) };
let mut root_fd_scope = Scoped::new(root_fd, rt::DirFd::close_quiet);
let root_fd = &mut *root_fd_scope;
let mut sink_par: Bytes = Bytes::new();
let mut ctx_par: Ctx = Ctx::new(0, 0);
let pf_cstr: Bytes = heme_walk::new_cstr("past64k.bin");
let pf_shape: Shape = file_shape(&o_p);
let pf_cfg: WalkFileCfg = WalkFileCfg { color: false, shape: pf_shape, early_64k: is_early_stream(&o_p, pf_shape), sink_mode: SinkMode::Buffer, expect_reg: false, trust_short: false, allow_mmap: false };
let mut log = FragmentLog { rows: Bytes::new(), dir_rows: Bytes::new(), dirty: false };
let mut shown_past: Bytes = path_bytes(p_past.as_bytes());
let h_at: FileHit = match search_walked_direct_reuse(root_fd, &pf_cstr, 0, 11, &mut shown_past, &o_p, &e_p, pf_cfg, b"", &mut scratch, &mut sink_par, &mut ctx_par, &mut log) {
Ok(h) => h,
Err(code) => break 'defer_20 Err(Errno { code }.into()),
};
assert!(h_at.matched && (match bytes_to_str(&sink_par) { Ok(v) => v, Err(e) => break 'defer_20 Err(e.into()) }) == out_p);
Ok(())
};
t_cleanup(&root);
end_20__
}
});
}

#[test]
fn huge_4_mib_64_kib_binary_nul_parity_12_kib_vs_70_kib_vs_210_kib_and_leftmost_first_o_json_count_matches_a_ab() {
rt::testing::check(|| {
// 1. Leftmost-first spans across -o, --json, --count-matches, and -c -o (matching rg 15.2.0),
//    while metacharacter-free / fixed-length patterns keep the non-pike fast path.
assert_eq!(&*whole_out("ab\n", &argv_opts(&[Str::lit("-I"), Str::lit("-N"), Str::lit("-o"), Str::lit("(a|ab)")])?)?, "a\n");
assert_eq!(&*whole_out("abab\n", &argv_opts(&[Str::lit("-I"), Str::lit("-N"), Str::lit("-o"), Str::lit("(a|ab)")])?)?, "a\na\n");
assert_eq!(&*whole_out("aba\n", &argv_opts(&[Str::lit("-I"), Str::lit("-N"), Str::lit("-o"), Str::lit("(a*|b)")])?)?, "a\na\n");
assert_eq!(&*whole_out("ab\n", &argv_opts(&[Str::lit("-I"), Str::lit("-N"), Str::lit("-o"), Str::lit("a?(ab)?")])?)?, "a\n\n");
assert_eq!(&*whole_out("abab\n", &argv_opts(&[Str::lit("-I"), Str::lit("--count-matches"), Str::lit("(a|aba)")])?)?, "2\n");
assert_eq!(&*whole_out("abab\n", &argv_opts(&[Str::lit("-I"), Str::lit("-c"), Str::lit("-o"), Str::lit("(a|aba)")])?)?, "2\n");
let js_ab: Str = whole_out("ab\n", &argv_opts(&[Str::lit("--json"), Str::lit("(a|ab)")])?)?;
assert!(js_ab.contains("\"match\":{\"text\":\"a\"},\"start\":0,\"end\":1"));
assert!(js_ab.contains("\"matches\":1"));
assert!(!pattern_needs_pike_spans("[0-9]{4}-[0-9]{2}-[0-9]{2}"));
assert!(!pattern_needs_pike_spans("(?i)fo[o0|*?+]"));
assert!(!pattern_needs_pike_spans("a{1,2}"));
assert!(pattern_needs_pike_spans("(a|ab)"));
assert!(pattern_needs_pike_spans("a{1,2}a"));
// 2. >= 4 MiB (HUGE) and >= 8 MiB (PAR_HUGE_MIN) files honor rg's 64 KiB binary NUL cutoff.
{
let _layer_37 = rt::tasks::deterministic();
let _layer_38 = rt::sys::SystemFs::provide();

let root: Str = rt::os::temp_dir("/tmp", "b2_bgrep_huge64k")?;
let end_25__ = 'defer_25: {
let line64: Vec<u8> = text("xxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxx\n");
let hit_ln: Vec<u8> = text("xxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxfoo\n");
// (a) >= 4 MiB with match at ~4 KiB and NUL at ~12 KiB (in 8..64 KiB): skipped when walked, binary notice when explicit.
let p12: Str = rt::path::join(&root, "nul12k.bin");
let mut b12: Vec<u8> = Vec::with_capacity((HUGE + 65536) as usize);
while b12.len() < 4096 {
b12.extend_from_slice(&line64);
}
b12.extend_from_slice(&hit_ln);
while b12.len() < 12288 {
b12.extend_from_slice(&line64);
}
let nul12: u64 = b12.len() as u64;
b12.push(0);
b12.push(NL);
while (b12.len() as u64) < HUGE + 4096 {
b12.extend_from_slice(&line64);
}
match rt::sys::fs::write(&p12, &b12) { Ok(v) => v, Err(e) => break 'defer_25 Err(e.into()) };
let o_seq: Options = match argv_opts(&[Str::lit("-j1"), Str::lit("(foo|qux)[0-9]*")]) { Ok(v) => v, Err(e) => break 'defer_25 Err(e.into()) };
let e_seq: Engine = match Engine::new(&o_seq) { Ok(v) => v, Err(e) => break 'defer_25 Err(e.into()) };
let mut scratch: Bytes = Bytes::new();
let mut sink: Bytes = Bytes::new();
let mut ctx: Ctx = Ctx::new(0, 0);
let h12_w: FileHit = match search_file(p12.as_bytes(), &o_seq, &e_seq, false, PathOrigin::Walked, &mut scratch, &mut sink, &mut ctx, SinkMode::Buffer) { Ok(v) => v, Err(e) => break 'defer_25 Err(e.into()) };
assert!(!h12_w.matched && sink.is_empty());
let h12_x: FileHit = match search_file(p12.as_bytes(), &o_seq, &e_seq, false, PathOrigin::Explicit, &mut scratch, &mut sink, &mut ctx, SinkMode::Buffer) { Ok(v) => v, Err(e) => break 'defer_25 Err(e.into()) };
assert!(h12_x.matched && rt::text::contains(&(match bytes_to_str(&sink) { Ok(v) => v, Err(e) => break 'defer_25 Err(e.into()) }), &rt::text(&[&"binary file matches (found \"\\0\" byte around offset ", &nul12, &")"])));
// (b) >= 8 MiB with match at ~10 KiB (block 0), match at ~66 KiB (block 1), and NUL at ~70 KiB (block 1):
//     both -j1 (huge_search_step) and -j4 (huge_search_par) emit ONLY the 10 KiB match + binary stop notice!
let p70: Str = rt::path::join(&root, "nul70k.bin");
let mut b70: Vec<u8> = Vec::with_capacity((PAR_HUGE_MIN + 65536) as usize);
while b70.len() < 10240 {
b70.extend_from_slice(&line64);
}
b70.extend_from_slice(&hit_ln);
while b70.len() < 67584 {
b70.extend_from_slice(&line64);
}
b70.extend_from_slice(&hit_ln);
while b70.len() < 71680 {
b70.extend_from_slice(&line64);
}
let nul70: u64 = b70.len() as u64;
b70.push(0);
b70.push(NL);
while (b70.len() as u64) < PAR_HUGE_MIN + 4096 {
b70.extend_from_slice(&line64);
}
match rt::sys::fs::write(&p70, &b70) { Ok(v) => v, Err(e) => break 'defer_25 Err(e.into()) };
sink.clear();
let h70_1: FileHit = match search_file(p70.as_bytes(), &o_seq, &e_seq, false, PathOrigin::Walked, &mut scratch, &mut sink, &mut ctx, SinkMode::Buffer) { Ok(v) => v, Err(e) => break 'defer_25 Err(e.into()) };
let out70_1: Str = match bytes_to_str(&sink) { Ok(v) => v, Err(e) => break 'defer_25 Err(e.into()) };
assert!(h70_1.matched && h70_1.matched_lines == 1);
assert!(out70_1.contains(&*rt::text(&[&"WARNING: stopped searching binary file after match (found \"\\0\" byte around offset ", &nul70, &")"])));
let o_par: Options = match argv_opts(&[Str::lit("-j4"), Str::lit("(foo|qux)[0-9]*")]) { Ok(v) => v, Err(e) => break 'defer_25 Err(e.into()) };
let e_par: Engine = match Engine::new(&o_par) { Ok(v) => v, Err(e) => break 'defer_25 Err(e.into()) };
sink.clear();
let h70_4: FileHit = match search_file(p70.as_bytes(), &o_par, &e_par, false, PathOrigin::Walked, &mut scratch, &mut sink, &mut ctx, SinkMode::Buffer) { Ok(v) => v, Err(e) => break 'defer_25 Err(e.into()) };
assert!(h70_4.matched && h70_4.matched_lines == 1 && (match bytes_to_str(&sink) { Ok(v) => v, Err(e) => break 'defer_25 Err(e.into()) }) == out70_1);
// (c) >= 8 MiB with match at ~150 KiB (block 2), match at ~205 KiB (block 3), and NUL at ~210 KiB (block 3):
//     256 KiB CHUNK read in -j1 and 4 MiB PAR_WINDOW read in -j4 both drain block 2 and stop before block 3!
let p210: Str = rt::path::join(&root, "nul210k.bin");
let mut b210: Vec<u8> = Vec::with_capacity((PAR_HUGE_MIN + 65536) as usize);
while b210.len() < 153600 {
b210.extend_from_slice(&line64);
}
b210.extend_from_slice(&hit_ln);
while b210.len() < 209920 {
b210.extend_from_slice(&line64);
}
b210.extend_from_slice(&hit_ln);
while b210.len() < 215040 {
b210.extend_from_slice(&line64);
}
let nul210: u64 = b210.len() as u64;
b210.push(0);
b210.push(NL);
while (b210.len() as u64) < PAR_HUGE_MIN + 4096 {
b210.extend_from_slice(&line64);
}
match rt::sys::fs::write(&p210, &b210) { Ok(v) => v, Err(e) => break 'defer_25 Err(e.into()) };
sink.clear();
let h210_1: FileHit = match search_file(p210.as_bytes(), &o_seq, &e_seq, false, PathOrigin::Walked, &mut scratch, &mut sink, &mut ctx, SinkMode::Buffer) { Ok(v) => v, Err(e) => break 'defer_25 Err(e.into()) };
let out210_1: Str = match bytes_to_str(&sink) { Ok(v) => v, Err(e) => break 'defer_25 Err(e.into()) };
assert!(h210_1.matched && h210_1.matched_lines == 1);
assert!(out210_1.contains(&*rt::text(&[&"WARNING: stopped searching binary file after match (found \"\\0\" byte around offset ", &nul210, &")"])));
sink.clear();
let h210_4: FileHit = match search_file(p210.as_bytes(), &o_par, &e_par, false, PathOrigin::Walked, &mut scratch, &mut sink, &mut ctx, SinkMode::Buffer) { Ok(v) => v, Err(e) => break 'defer_25 Err(e.into()) };
assert!(h210_4.matched && h210_4.matched_lines == 1 && (match bytes_to_str(&sink) { Ok(v) => v, Err(e) => break 'defer_25 Err(e.into()) }) == out210_1);
Ok(())
};
t_cleanup(&root);
end_25__
}
});
}

#[test]
fn torture_test_fixes_binary_c_json_uuu_late_nul_l_v_all_binary_files_without_match_gitignore_bom_p0_3_pipe_p2_18_cap_reuse() {
rt::testing::check(|| {
{
let _layer_43 = rt::tasks::deterministic();
let _layer_44 = rt::sys::SystemFs::provide();
let _layer_45 = rt::sys::SystemProcess::provide();
let _layer_46 = FakePipe::provide();

let root: Str = rt::os::temp_dir("/tmp", "b2_bgrep_torture")?;
let end_39__ = 'defer_39: {
// Explicit binary: -c counts past NUL; --json emits match records + real bytes_printed + binary_offset.
let binp: Str = rt::path::join(&root, "exp.bin");
let mut bd: Vec<u8> = "NEEDLE\naXb\nNEEDLE\n".as_bytes().to_vec();
bd[8] = 0;
match rt::sys::fs::write(&binp, &bd) { Ok(v) => v, Err(e) => break 'defer_39 Err(e.into()) };
let mut scratch: Bytes = Bytes::with_capacity(READ_BLOCK as usize);
let mut sink: Bytes = Bytes::new();
let mut ctx: Ctx = Ctx::new(0, 0);
let oc: Options = match argv_opts(&[Str::lit("-I"), Str::lit("-c"), Str::lit("NEEDLE")]) { Ok(v) => v, Err(e) => break 'defer_39 Err(e.into()) };
let hc: FileHit = match search_file(binp.as_bytes(), &oc, &(match Engine::new(&oc) { Ok(v) => v, Err(e) => break 'defer_39 Err(e.into()) }), false, PathOrigin::Explicit, &mut scratch, &mut sink, &mut ctx, SinkMode::Buffer) { Ok(v) => v, Err(e) => break 'defer_39 Err(e.into()) };
assert!(hc.matched && hc.matched_lines == 2 && (match bytes_to_str(&sink) { Ok(v) => v, Err(e) => break 'defer_39 Err(e.into()) }) == "2\n");
sink.clear();
let oj: Options = match argv_opts(&[Str::lit("--json"), Str::lit("NEEDLE")]) { Ok(v) => v, Err(e) => break 'defer_39 Err(e.into()) };
let hj: FileHit = match search_file(binp.as_bytes(), &oj, &(match Engine::new(&oj) { Ok(v) => v, Err(e) => break 'defer_39 Err(e.into()) }), false, PathOrigin::Explicit, &mut scratch, &mut sink, &mut ctx, SinkMode::Buffer) { Ok(v) => v, Err(e) => break 'defer_39 Err(e.into()) };
let js: Str = match bytes_to_str(&sink) { Ok(v) => v, Err(e) => break 'defer_39 Err(e.into()) };
assert!(hj.matched && hj.matched_lines == 2 && hj.matches == 2 && hj.bytes_printed > 0);
assert!(js.contains("\"binary_offset\":8"));
assert!(js.contains("\"type\":\"match\""));
assert!(js.contains(&*rt::text(&[&"\"bytes_printed\":", &hj.bytes_printed])));
// Walked binary directory: --files-without-match exits 0 with empty stdout; -uuu emits notice (not raw NUL).
let bdir: Str = rt::path::join(&root, "allbin");
match rt::sys::fs::make_dir_all(&bdir) { Ok(v) => v, Err(e) => break 'defer_39 Err(e.into()) };
match rt::sys::fs::write(&rt::path::join(&bdir, "b.bin"), &bd) { Ok(v) => v, Err(e) => break 'defer_39 Err(e.into()) };
let (m_fwm, _, _, o_fwm) = match run_par_dir(&bdir, &(match argv_opts(&[Str::lit("--files-without-match"), Str::lit("NEEDLE")]) { Ok(v) => v, Err(e) => break 'defer_39 Err(e.into()) }), false, 2) { Ok(v) => v, Err(e) => break 'defer_39 Err(e.into()) };
assert!(m_fwm && o_fwm == "");
let (m_u3, _, _, o_u3) = match run_par_dir(&bdir, &(match argv_opts(&[Str::lit("-uuu"), Str::lit("NEEDLE")]) { Ok(v) => v, Err(e) => break 'defer_39 Err(e.into()) }), false, 2) { Ok(v) => v, Err(e) => break 'defer_39 Err(e.into()) };
assert!(m_u3 && o_u3.contains("binary file matches"));
let (m_u3c, _, _, o_u3c) = match run_par_dir(&bdir, &(match argv_opts(&[Str::lit("-uuu"), Str::lit("-c"), Str::lit("NEEDLE")]) { Ok(v) => v, Err(e) => break 'defer_39 Err(e.into()) }), false, 2) { Ok(v) => v, Err(e) => break 'defer_39 Err(e.into()) };
assert!(m_u3c && o_u3c.contains(":2\n"));
// Walked binary with late NUL >= 64 KiB: -l -v matches when first 64 KiB has an inverted match,
// and skips when all pre-NUL chunks match so streaming reaches the NUL at >= 64 KiB (rg 16.0.0 parity).
let ldir: Str = rt::path::join(&root, "late");
match rt::sys::fs::make_dir_all(&ldir) { Ok(v) => v, Err(e) => break 'defer_39 Err(e.into()) };
let mut lb: Vec<u8> = Vec::with_capacity(72016);
let line_v: Vec<u8> = "hello\n".as_bytes().to_vec();
for _i in 0u64..12000 {
for j in 0..line_v.len() as u64 {
lb.push(line_v[j as usize]);
}
}
lb.push(0);
lb.push(10);
match rt::sys::fs::write(&rt::path::join(&ldir, "late.bin"), &lb) { Ok(v) => v, Err(e) => break 'defer_39 Err(e.into()) };
let (m_lv, _, _, o_lv) = match run_par_dir(&ldir, &(match argv_opts(&[Str::lit("-l"), Str::lit("-v"), Str::lit("NEEDLE")]) { Ok(v) => v, Err(e) => break 'defer_39 Err(e.into()) }), false, 2) { Ok(v) => v, Err(e) => break 'defer_39 Err(e.into()) };
assert!(m_lv && o_lv.contains("late.bin\n"));
let (m_lv_all, _, _, o_lv_all) = match run_par_dir(&ldir, &(match argv_opts(&[Str::lit("-l"), Str::lit("-v"), Str::lit("hello")]) { Ok(v) => v, Err(e) => break 'defer_39 Err(e.into()) }), false, 2) { Ok(v) => v, Err(e) => break 'defer_39 Err(e.into()) };
assert!(!m_lv_all && o_lv_all == "");
// UTF-8 BOM stripped from .gitignore.
let gdir: Str = rt::path::join(&root, "bom");
match rt::sys::fs::make_dir_all(&rt::path::join(&gdir, ".git")) { Ok(v) => v, Err(e) => break 'defer_39 Err(e.into()) };
let mut gi: Vec<u8> = vec![239, 187, 191];
let rule_v: Vec<u8> = "secret.txt\n".as_bytes().to_vec();
for j in 0..rule_v.len() as u64 {
gi.push(rule_v[j as usize]);
}
match rt::sys::fs::write(&rt::path::join(&gdir, ".gitignore"), &gi) { Ok(v) => v, Err(e) => break 'defer_39 Err(e.into()) };
match rt::sys::fs::write(&rt::path::join(&gdir, "secret.txt"), &"HIT\n".as_bytes().to_vec()) { Ok(v) => v, Err(e) => break 'defer_39 Err(e.into()) };
match rt::sys::fs::write(&rt::path::join(&gdir, "keep.txt"), &"HIT\n".as_bytes().to_vec()) { Ok(v) => v, Err(e) => break 'defer_39 Err(e.into()) };
let (m_bom, _, _, o_bom) = match run_par_dir(&gdir, &(match argv_opts(&[Str::lit("HIT")]) { Ok(v) => v, Err(e) => break 'defer_39 Err(e.into()) }), false, 2) { Ok(v) => v, Err(e) => break 'defer_39 Err(e.into()) };
assert!(m_bom && o_bom.contains("keep.txt") && !o_bom.contains("secret.txt"));
// read_lean_fd64 preserves warmed buffer capacity (> READ_BLOCK) on later small files.
let bigf: Str = rt::path::join(&root, "med.txt");
let mut med: Vec<u8> = vec![97; 100000];
med[99999] = 10;
match rt::sys::fs::write(&bigf, &med) { Ok(v) => v, Err(e) => break 'defer_39 Err(e.into()) };
let smallf: Str = rt::path::join(&root, "sm.txt");
match rt::sys::fs::write(&smallf, &"hi\n".as_bytes().to_vec()) { Ok(v) => v, Err(e) => break 'defer_39 Err(e.into()) };
let mut reuse_buf: Bytes = Bytes::with_capacity(READ_BLOCK as usize);
let _ = close_load(read_lean(bigf.as_bytes(), &mut reuse_buf, ReadPolicy { binary: BinaryScan::Check, encoding: Encoding::Auto, known_size: None, expect_reg: false }));
let grown_cap: u64 = reuse_buf.capacity() as u64;
assert!(grown_cap >= 100000);
let _ = close_load(read_lean(smallf.as_bytes(), &mut reuse_buf, ReadPolicy { binary: BinaryScan::Check, encoding: Encoding::Auto, known_size: None, expect_reg: false }));
assert!(reuse_buf.capacity() as u64 == grown_cap && reuse_buf.len() == 3);
// read_lean_fd64 never truncates short reads from a FIFO (POSIX mkfifo).
let fifo_ok: bool = {
let fifo: Str = rt::path::join(&root, "stream.fifo");
let mut mk = rt::sys::command("/usr/bin/env");
rt::sys::arg(&mut mk, "sh");
rt::sys::arg(&mut mk, "-c");
rt::sys::arg(&mut mk, &rt::text(&[&"mkfifo '", &fifo, &"' && ( (seq 1 100000 > '", &fifo, &"') </dev/null >/dev/null 2>&1 & )"]));
let _ = match rt::sys::process::run_status(&mk) { Ok(v) => v, Err(e) => break 'defer_39 Err(e.into()) };
let mut fbuf: Bytes = Bytes::with_capacity(READ_BLOCK as usize);
let mut fsink: Bytes = Bytes::new();
let mut fctx: Ctx = Ctx::new(0, 0);
let of: Options = match argv_opts(&[Str::lit("-I"), Str::lit("-N"), Str::lit("99999")]) { Ok(v) => v, Err(e) => break 'defer_39 Err(e.into()) };
let hf: FileHit = match search_file(fifo.as_bytes(), &of, &(match Engine::new(&of) { Ok(v) => v, Err(e) => break 'defer_39 Err(e.into()) }), false, PathOrigin::Explicit, &mut fbuf, &mut fsink, &mut fctx, SinkMode::Buffer) { Ok(v) => v, Err(e) => break 'defer_39 Err(e.into()) };
hf.matched && (match bytes_to_str(&fsink) { Ok(v) => v, Err(e) => break 'defer_39 Err(e.into()) }) == "99999\n"
};
assert!(fifo_ok);
Ok(())
};
t_cleanup(&root);
end_39__
}
});
}

#[test]
fn p2_16_fifo_nul_streams_once_without_reopening_and_reports_its_offset() {
rt::testing::check(|| {
{
let _layer_54 = rt::tasks::deterministic();
let _layer_55 = rt::sys::SystemFs::provide();
let _layer_56 = rt::sys::SystemProcess::provide();

let root: Str = rt::os::temp_dir("/tmp", "b2_bgrep_fifo_nul")?;
let end_47__ = 'defer_47: {
let mut buf: Bytes = Bytes::with_capacity(READ_BLOCK as usize);
// Case 1: NUL past 64 KiB with an early match: streams 64 KiB blocks once (never reopens).
let fifo1: Str = rt::path::join(&root, "early.fifo");
let o1: Options = match argv_opts(&[Str::lit("-I"), Str::lit("-N"), Str::lit("early_hit")]) { Ok(v) => v, Err(e) => break 'defer_47 Err(e.into()) };
let e1: Engine = match Engine::new(&o1) { Ok(v) => v, Err(e) => break 'defer_47 Err(e.into()) };
let mut mk1 = rt::sys::command("/usr/bin/env");
rt::sys::arg(&mut mk1, "sh");
rt::sys::arg(&mut mk1, "-c");
rt::sys::arg(&mut mk1, &rt::text(&[&"mkfifo '", &fifo1, &"' && ( ( { printf 'early_hit\\n'; head -c 70000 /dev/zero | tr '\\000' a; printf '\\nmid\\000nul\\nlate_hit\\n'; } > '", &fifo1, &"' ) </dev/null >/dev/null 2>&1 & )"]));
let _ = match rt::sys::process::run_status(&mk1) { Ok(v) => v, Err(e) => break 'defer_47 Err(e.into()) };
let mut sink1: Bytes = Bytes::new();
let mut ctx1: Ctx = Ctx::new(0, 0);
let h1: FileHit = match search_file(fifo1.as_bytes(), &o1, &e1, false, PathOrigin::Explicit, &mut buf, &mut sink1, &mut ctx1, SinkMode::Buffer) { Ok(v) => v, Err(e) => break 'defer_47 Err(e.into()) };
let out1: Str = match bytes_to_str(&sink1) { Ok(v) => v, Err(e) => break 'defer_47 Err(e.into()) };
assert!(h1.matched && out1 == "early_hit\nbinary file matches (found \"\\0\" byte around offset 70014)\n");
// Case 2: NUL past 64 KiB, only a late match: binary notice without printing late_hit.
let fifo2: Str = rt::path::join(&root, "late.fifo");
let o2: Options = match argv_opts(&[Str::lit("-I"), Str::lit("-N"), Str::lit("late_hit")]) { Ok(v) => v, Err(e) => break 'defer_47 Err(e.into()) };
let e2: Engine = match Engine::new(&o2) { Ok(v) => v, Err(e) => break 'defer_47 Err(e.into()) };
let mut mk2 = rt::sys::command("/usr/bin/env");
rt::sys::arg(&mut mk2, "sh");
rt::sys::arg(&mut mk2, "-c");
rt::sys::arg(&mut mk2, &rt::text(&[&"mkfifo '", &fifo2, &"' && ( ( { printf 'early_hit\\n'; head -c 70000 /dev/zero | tr '\\000' a; printf '\\nmid\\000nul\\nlate_hit\\n'; } > '", &fifo2, &"' ) </dev/null >/dev/null 2>&1 & )"]));
let _ = match rt::sys::process::run_status(&mk2) { Ok(v) => v, Err(e) => break 'defer_47 Err(e.into()) };
let mut sink2: Bytes = Bytes::new();
let mut ctx2: Ctx = Ctx::new(0, 0);
let h2: FileHit = match search_file(fifo2.as_bytes(), &o2, &e2, false, PathOrigin::Explicit, &mut buf, &mut sink2, &mut ctx2, SinkMode::Buffer) { Ok(v) => v, Err(e) => break 'defer_47 Err(e.into()) };
let out2: Str = match bytes_to_str(&sink2) { Ok(v) => v, Err(e) => break 'defer_47 Err(e.into()) };
assert!(h2.matched && out2 == "binary file matches (found \"\\0\" byte around offset 70014)\n");
// Case 3: NUL inside the first 64 KiB, match after it: binary notice, no pre-NUL lines.
let fifo3: Str = rt::path::join(&root, "earlynul.fifo");
let o3: Options = match argv_opts(&[Str::lit("-I"), Str::lit("-N"), Str::lit("early_hit|late_hit")]) { Ok(v) => v, Err(e) => break 'defer_47 Err(e.into()) };
let e3: Engine = match Engine::new(&o3) { Ok(v) => v, Err(e) => break 'defer_47 Err(e.into()) };
let mut mk3 = rt::sys::command("/usr/bin/env");
rt::sys::arg(&mut mk3, "sh");
rt::sys::arg(&mut mk3, "-c");
rt::sys::arg(&mut mk3, &rt::text(&[&"mkfifo '", &fifo3, &"' && ( ( { printf 'early_hit\\n\\000late_hit\\n'; } > '", &fifo3, &"' ) </dev/null >/dev/null 2>&1 & )"]));
let _ = match rt::sys::process::run_status(&mk3) { Ok(v) => v, Err(e) => break 'defer_47 Err(e.into()) };
let mut sink3: Bytes = Bytes::new();
let mut ctx3: Ctx = Ctx::new(0, 0);
let h3: FileHit = match search_file(fifo3.as_bytes(), &o3, &e3, false, PathOrigin::Explicit, &mut buf, &mut sink3, &mut ctx3, SinkMode::Buffer) { Ok(v) => v, Err(e) => break 'defer_47 Err(e.into()) };
let out3: Str = match bytes_to_str(&sink3) { Ok(v) => v, Err(e) => break 'defer_47 Err(e.into()) };
assert!(h3.matched && out3 == "binary file matches (found \"\\0\" byte around offset 10)\n");
assert!(!out3.contains("early_hit"));
// Case 4: NUL inside the first 64 KiB, no match: quiet miss with empty output.
let fifo4: Str = rt::path::join(&root, "earlynul_miss.fifo");
let o4: Options = match argv_opts(&[Str::lit("-I"), Str::lit("-N"), Str::lit("absent_xyz")]) { Ok(v) => v, Err(e) => break 'defer_47 Err(e.into()) };
let e4: Engine = match Engine::new(&o4) { Ok(v) => v, Err(e) => break 'defer_47 Err(e.into()) };
let mut mk4 = rt::sys::command("/usr/bin/env");
rt::sys::arg(&mut mk4, "sh");
rt::sys::arg(&mut mk4, "-c");
rt::sys::arg(&mut mk4, &rt::text(&[&"mkfifo '", &fifo4, &"' && ( ( { printf 'early_hit\\n\\000late_hit\\n'; } > '", &fifo4, &"' ) </dev/null >/dev/null 2>&1 & )"]));
let _ = match rt::sys::process::run_status(&mk4) { Ok(v) => v, Err(e) => break 'defer_47 Err(e.into()) };
let mut sink4: Bytes = Bytes::new();
let mut ctx4: Ctx = Ctx::new(0, 0);
let h4: FileHit = match search_file(fifo4.as_bytes(), &o4, &e4, false, PathOrigin::Explicit, &mut buf, &mut sink4, &mut ctx4, SinkMode::Buffer) { Ok(v) => v, Err(e) => break 'defer_47 Err(e.into()) };
assert!(!h4.matched && sink4.is_empty());
// Case 5: explicit -B/-C/--passthru on a binary FIFO only looks at the pre-NUL prefix.
let fifo5b: Str = rt::path::join(&root, "prefixB.fifo");
let o5b: Options = match argv_opts(&[Str::lit("-I"), Str::lit("-N"), Str::lit("-B"), Str::lit("2"), Str::lit("match")]) { Ok(v) => v, Err(e) => break 'defer_47 Err(e.into()) };
let e5b: Engine = match Engine::new(&o5b) { Ok(v) => v, Err(e) => break 'defer_47 Err(e.into()) };
let mut mk5b = rt::sys::command("/usr/bin/env");
rt::sys::arg(&mut mk5b, "sh");
rt::sys::arg(&mut mk5b, "-c");
rt::sys::arg(&mut mk5b, &rt::text(&[&"mkfifo '", &fifo5b, &"' && ( ( printf 'a\\000match\\n' > '", &fifo5b, &"' ) </dev/null >/dev/null 2>&1 & )"]));
let _ = match rt::sys::process::run_status(&mk5b) { Ok(v) => v, Err(e) => break 'defer_47 Err(e.into()) };
let mut sink5b: Bytes = Bytes::new();
let mut ctx5b: Ctx = Ctx::new(o5b.before, o5b.after);
let h5b: FileHit = match search_file(fifo5b.as_bytes(), &o5b, &e5b, false, PathOrigin::Explicit, &mut buf, &mut sink5b, &mut ctx5b, SinkMode::Buffer) { Ok(v) => v, Err(e) => break 'defer_47 Err(e.into()) };
assert!(!h5b.matched && sink5b.is_empty());
let fifo5c: Str = rt::path::join(&root, "prefixC.fifo");
let o5c: Options = match argv_opts(&[Str::lit("-I"), Str::lit("-N"), Str::lit("-C"), Str::lit("2"), Str::lit("match")]) { Ok(v) => v, Err(e) => break 'defer_47 Err(e.into()) };
let e5c: Engine = match Engine::new(&o5c) { Ok(v) => v, Err(e) => break 'defer_47 Err(e.into()) };
let mut mk5c = rt::sys::command("/usr/bin/env");
rt::sys::arg(&mut mk5c, "sh");
rt::sys::arg(&mut mk5c, "-c");
rt::sys::arg(&mut mk5c, &rt::text(&[&"mkfifo '", &fifo5c, &"' && ( ( printf 'a\\000match\\n' > '", &fifo5c, &"' ) </dev/null >/dev/null 2>&1 & )"]));
let _ = match rt::sys::process::run_status(&mk5c) { Ok(v) => v, Err(e) => break 'defer_47 Err(e.into()) };
let mut sink5c: Bytes = Bytes::new();
let mut ctx5c: Ctx = Ctx::new(o5c.before, o5c.after);
let h5c: FileHit = match search_file(fifo5c.as_bytes(), &o5c, &e5c, false, PathOrigin::Explicit, &mut buf, &mut sink5c, &mut ctx5c, SinkMode::Buffer) { Ok(v) => v, Err(e) => break 'defer_47 Err(e.into()) };
assert!(!h5c.matched && sink5c.is_empty());
let fifo5p: Str = rt::path::join(&root, "prefixP.fifo");
let o5p: Options = match argv_opts(&[Str::lit("-I"), Str::lit("-N"), Str::lit("--passthru"), Str::lit("match")]) { Ok(v) => v, Err(e) => break 'defer_47 Err(e.into()) };
let e5p: Engine = match Engine::new(&o5p) { Ok(v) => v, Err(e) => break 'defer_47 Err(e.into()) };
let mut mk5p = rt::sys::command("/usr/bin/env");
rt::sys::arg(&mut mk5p, "sh");
rt::sys::arg(&mut mk5p, "-c");
rt::sys::arg(&mut mk5p, &rt::text(&[&"mkfifo '", &fifo5p, &"' && ( ( printf 'a\\000match\\n' > '", &fifo5p, &"' ) </dev/null >/dev/null 2>&1 & )"]));
let _ = match rt::sys::process::run_status(&mk5p) { Ok(v) => v, Err(e) => break 'defer_47 Err(e.into()) };
let mut sink5p: Bytes = Bytes::new();
let mut ctx5p: Ctx = Ctx::new(o5p.before, o5p.after);
let h5p: FileHit = match search_file(fifo5p.as_bytes(), &o5p, &e5p, false, PathOrigin::Explicit, &mut buf, &mut sink5p, &mut ctx5p, SinkMode::Buffer) { Ok(v) => v, Err(e) => break 'defer_47 Err(e.into()) };
assert!(!h5p.matched && sink5p.is_empty());
let fifo5q: Str = rt::path::join(&root, "prefixQ.fifo");
let o5q: Options = match argv_opts(&[Str::lit("-q"), Str::lit("-B"), Str::lit("2"), Str::lit("match")]) { Ok(v) => v, Err(e) => break 'defer_47 Err(e.into()) };
let e5q: Engine = match Engine::new(&o5q) { Ok(v) => v, Err(e) => break 'defer_47 Err(e.into()) };
let mut mk5q = rt::sys::command("/usr/bin/env");
rt::sys::arg(&mut mk5q, "sh");
rt::sys::arg(&mut mk5q, "-c");
rt::sys::arg(&mut mk5q, &rt::text(&[&"mkfifo '", &fifo5q, &"' && ( ( printf 'a\\000match\\n' > '", &fifo5q, &"' ) </dev/null >/dev/null 2>&1 & )"]));
let _ = match rt::sys::process::run_status(&mk5q) { Ok(v) => v, Err(e) => break 'defer_47 Err(e.into()) };
let mut sink5q: Bytes = Bytes::new();
let mut ctx5q: Ctx = Ctx::new(o5q.before, o5q.after);
let h5q: FileHit = match search_file(fifo5q.as_bytes(), &o5q, &e5q, false, PathOrigin::Explicit, &mut buf, &mut sink5q, &mut ctx5q, SinkMode::Buffer) { Ok(v) => v, Err(e) => break 'defer_47 Err(e.into()) };
assert!(h5q.matched && sink5q.is_empty());
let fifo5l: Str = rt::path::join(&root, "prefixL.fifo");
let o5l: Options = match argv_opts(&[Str::lit("-I"), Str::lit("-N"), Str::lit("-l"), Str::lit("-B"), Str::lit("2"), Str::lit("match")]) { Ok(v) => v, Err(e) => break 'defer_47 Err(e.into()) };
let e5l: Engine = match Engine::new(&o5l) { Ok(v) => v, Err(e) => break 'defer_47 Err(e.into()) };
let mut mk5l = rt::sys::command("/usr/bin/env");
rt::sys::arg(&mut mk5l, "sh");
rt::sys::arg(&mut mk5l, "-c");
rt::sys::arg(&mut mk5l, &rt::text(&[&"mkfifo '", &fifo5l, &"' && ( ( printf 'a\\000match\\n' > '", &fifo5l, &"' ) </dev/null >/dev/null 2>&1 & )"]));
let _ = match rt::sys::process::run_status(&mk5l) { Ok(v) => v, Err(e) => break 'defer_47 Err(e.into()) };
let mut sink5l: Bytes = Bytes::new();
let mut ctx5l: Ctx = Ctx::new(o5l.before, o5l.after);
let h5l: FileHit = match search_file(fifo5l.as_bytes(), &o5l, &e5l, false, PathOrigin::Explicit, &mut buf, &mut sink5l, &mut ctx5l, SinkMode::Buffer) { Ok(v) => v, Err(e) => break 'defer_47 Err(e.into()) };
let out5l: Str = match bytes_to_str(&sink5l) { Ok(v) => v, Err(e) => break 'defer_47 Err(e.into()) };
assert!(h5l.matched && out5l.contains(&*fifo5l));
let fifo5w: Str = rt::path::join(&root, "prefixW.fifo");
let o5w: Options = match argv_opts(&[Str::lit("-I"), Str::lit("-N"), Str::lit("--files-without-match"), Str::lit("-B"), Str::lit("2"), Str::lit("match")]) { Ok(v) => v, Err(e) => break 'defer_47 Err(e.into()) };
let e5w: Engine = match Engine::new(&o5w) { Ok(v) => v, Err(e) => break 'defer_47 Err(e.into()) };
let mut mk5w = rt::sys::command("/usr/bin/env");
rt::sys::arg(&mut mk5w, "sh");
rt::sys::arg(&mut mk5w, "-c");
rt::sys::arg(&mut mk5w, &rt::text(&[&"mkfifo '", &fifo5w, &"' && ( ( printf 'a\\000match\\n' > '", &fifo5w, &"' ) </dev/null >/dev/null 2>&1 & )"]));
let _ = match rt::sys::process::run_status(&mk5w) { Ok(v) => v, Err(e) => break 'defer_47 Err(e.into()) };
let mut sink5w: Bytes = Bytes::new();
let mut ctx5w: Ctx = Ctx::new(o5w.before, o5w.after);
let h5w: FileHit = match search_file(fifo5w.as_bytes(), &o5w, &e5w, false, PathOrigin::Explicit, &mut buf, &mut sink5w, &mut ctx5w, SinkMode::Buffer) { Ok(v) => v, Err(e) => break 'defer_47 Err(e.into()) };
assert!(!h5w.matched && sink5w.is_empty());
let fifo5m: Str = rt::path::join(&root, "prefixM.fifo");
let o5m: Options = match argv_opts(&[Str::lit("-I"), Str::lit("-N"), Str::lit("-B"), Str::lit("2"), Str::lit("match")]) { Ok(v) => v, Err(e) => break 'defer_47 Err(e.into()) };
let e5m: Engine = match Engine::new(&o5m) { Ok(v) => v, Err(e) => break 'defer_47 Err(e.into()) };
let mut mk5m = rt::sys::command("/usr/bin/env");
rt::sys::arg(&mut mk5m, "sh");
rt::sys::arg(&mut mk5m, "-c");
rt::sys::arg(&mut mk5m, &rt::text(&[&"mkfifo '", &fifo5m, &"' && ( ( printf 'match\\000\\n' > '", &fifo5m, &"' ) </dev/null >/dev/null 2>&1 & )"]));
let _ = match rt::sys::process::run_status(&mk5m) { Ok(v) => v, Err(e) => break 'defer_47 Err(e.into()) };
let mut sink5m: Bytes = Bytes::new();
let mut ctx5m: Ctx = Ctx::new(o5m.before, o5m.after);
let h5m: FileHit = match search_file(fifo5m.as_bytes(), &o5m, &e5m, false, PathOrigin::Explicit, &mut buf, &mut sink5m, &mut ctx5m, SinkMode::Buffer) { Ok(v) => v, Err(e) => break 'defer_47 Err(e.into()) };
assert!(h5m.matched);
// Case 6: UTF-16LE FIFO streams pre-NUL matches and reports the decoded NUL offset.
let src6: Str = rt::path::join(&root, "u16_src.bin");
let mut u16_b: Vec<u8> = vec![0xFF, 0xFE];
for _i in 0u64..4500 {
for &b in "alpha line\n".as_bytes().to_vec().iter() {
u16_b.push(b);
u16_b.push(0);
}
}
u16_b.push(0);
u16_b.push(0);
for &b in "tail\n".as_bytes().to_vec().iter() {
u16_b.push(b);
u16_b.push(0);
}
match rt::sys::fs::write(&src6, &u16_b) { Ok(v) => v, Err(e) => break 'defer_47 Err(e.into()) };
let fifo6: Str = rt::path::join(&root, "u16.fifo");
let o6: Options = match argv_opts(&[Str::lit("-I"), Str::lit("-N"), Str::lit("alpha line")]) { Ok(v) => v, Err(e) => break 'defer_47 Err(e.into()) };
let e6: Engine = match Engine::new(&o6) { Ok(v) => v, Err(e) => break 'defer_47 Err(e.into()) };
let mut mk6 = rt::sys::command("/usr/bin/env");
rt::sys::arg(&mut mk6, "sh");
rt::sys::arg(&mut mk6, "-c");
rt::sys::arg(&mut mk6, &rt::text(&[&"mkfifo '", &fifo6, &"' && ( (cat '", &src6, &"' > '", &fifo6, &"') </dev/null >/dev/null 2>&1 & )"]));
let _ = match rt::sys::process::run_status(&mk6) { Ok(v) => v, Err(e) => break 'defer_47 Err(e.into()) };
let mut sink6: Bytes = Bytes::new();
let mut ctx6: Ctx = Ctx::new(0, 0);
let h6: FileHit = match search_file(fifo6.as_bytes(), &o6, &e6, false, PathOrigin::Explicit, &mut buf, &mut sink6, &mut ctx6, SinkMode::Buffer) { Ok(v) => v, Err(e) => break 'defer_47 Err(e.into()) };
let out6: Str = match bytes_to_str(&sink6) { Ok(v) => v, Err(e) => break 'defer_47 Err(e.into()) };
assert!(h6.matched);
assert!(out6.contains("alpha line\n"));
assert!(out6.contains("binary file matches (found \"\\0\" byte around offset 49500)"));
assert!(!out6.contains("tail"));
// Case 7: a UTF-16LE FIFO bigger than HEAD_MAX still decodes its unread raw tail after
// the decoded NUL stops the prefix pass, so a late match is found.
let src7: Str = rt::path::join(&root, "u16_tail_src.bin");
let mut u16_7: Vec<u8> = vec![0xFF, 0xFE];
u16_7.push(0x61);
u16_7.push(0);
u16_7.push(0);
u16_7.push(0);
for _i in 0u64..5000 {
u16_7.push(0x78);
u16_7.push(0);
}
for &b in "\nmatch\n".as_bytes().to_vec().iter() {
u16_7.push(b);
u16_7.push(0);
}
match rt::sys::fs::write(&src7, &u16_7) { Ok(v) => v, Err(e) => break 'defer_47 Err(e.into()) };
let fifo7: Str = rt::path::join(&root, "u16_tail.fifo");
let o7: Options = match argv_opts(&[Str::lit("-I"), Str::lit("-N"), Str::lit("match")]) { Ok(v) => v, Err(e) => break 'defer_47 Err(e.into()) };
let e7: Engine = match Engine::new(&o7) { Ok(v) => v, Err(e) => break 'defer_47 Err(e.into()) };
let mut mk7 = rt::sys::command("/usr/bin/env");
rt::sys::arg(&mut mk7, "sh");
rt::sys::arg(&mut mk7, "-c");
rt::sys::arg(&mut mk7, &rt::text(&[&"mkfifo '", &fifo7, &"' && ( (cat '", &src7, &"' > '", &fifo7, &"') </dev/null >/dev/null 2>&1 & )"]));
let _ = match rt::sys::process::run_status(&mk7) { Ok(v) => v, Err(e) => break 'defer_47 Err(e.into()) };
let mut sink7: Bytes = Bytes::new();
let mut ctx7: Ctx = Ctx::new(0, 0);
let h7: FileHit = match search_file(fifo7.as_bytes(), &o7, &e7, false, PathOrigin::Explicit, &mut buf, &mut sink7, &mut ctx7, SinkMode::Buffer) { Ok(v) => v, Err(e) => break 'defer_47 Err(e.into()) };
let out7: Str = match bytes_to_str(&sink7) { Ok(v) => v, Err(e) => break 'defer_47 Err(e.into()) };
assert!(h7.matched);
assert_eq!(&*out7, "binary file matches (found \"\\0\" byte around offset 1)\n");
// Case 8: a UTF-8 BOM-stripped FIFO whose carry starts with FF FE is not re-sniffed as
// UTF-16; the NUL offset stays relative to the stripped text.
let src8: Str = rt::path::join(&root, "bom_then_fffe.bin");
let mut b8: Vec<u8> = vec![0xEF, 0xBB, 0xBF, 0xFF, 0xFE];
for &b in "\nmatch\n".as_bytes().to_vec().iter() {
b8.push(b);
}
b8.push(0);
b8.push(0x78);
b8.push(0x0A);
match rt::sys::fs::write(&src8, &b8) { Ok(v) => v, Err(e) => break 'defer_47 Err(e.into()) };
let fifo8: Str = rt::path::join(&root, "bom_then_fffe.fifo");
let o8: Options = match argv_opts(&[Str::lit("-I"), Str::lit("-N"), Str::lit("match")]) { Ok(v) => v, Err(e) => break 'defer_47 Err(e.into()) };
let e8: Engine = match Engine::new(&o8) { Ok(v) => v, Err(e) => break 'defer_47 Err(e.into()) };
let mut mk8 = rt::sys::command("/usr/bin/env");
rt::sys::arg(&mut mk8, "sh");
rt::sys::arg(&mut mk8, "-c");
rt::sys::arg(&mut mk8, &rt::text(&[&"mkfifo '", &fifo8, &"' && ( (cat '", &src8, &"' > '", &fifo8, &"') </dev/null >/dev/null 2>&1 & )"]));
let _ = match rt::sys::process::run_status(&mk8) { Ok(v) => v, Err(e) => break 'defer_47 Err(e.into()) };
let mut sink8: Bytes = Bytes::new();
let mut ctx8: Ctx = Ctx::new(0, 0);
let h8: FileHit = match search_file(fifo8.as_bytes(), &o8, &e8, false, PathOrigin::Explicit, &mut buf, &mut sink8, &mut ctx8, SinkMode::Buffer) { Ok(v) => v, Err(e) => break 'defer_47 Err(e.into()) };
let out8: Str = match bytes_to_str(&sink8) { Ok(v) => v, Err(e) => break 'defer_47 Err(e.into()) };
assert!(h8.matched);
assert_eq!(&*out8, "binary file matches (found \"\\0\" byte around offset 9)\n");
Ok(())
};
t_cleanup(&root);
end_47__
}
});
}

#[test]
fn a_dt_reg_read_whose_first_chunk_is_short_is_never_truncated_proc_seq_file_fuse_nfs() {
rt::testing::check(|| {
{
let _layer_58 = rt::tasks::deterministic();
let _layer_59 = rt::sys::SystemFs::provide();
let _layer_60 = rt::sys::SystemProcess::provide();

let root: Str = rt::os::temp_dir("/tmp", "b2_bgrep_shortreg")?;
let end_57__ = 'defer_57: {
// A FIFO stands in for any descriptor the walker saw as `DT_REG` that still hands out
// short chunks: its first read returns only the 3000 bytes written before the pause.
let fifo: Str = rt::path::join(&root, "short.fifo");
let mut mk = rt::sys::command("/usr/bin/env");
rt::sys::arg(&mut mk, "sh");
rt::sys::arg(&mut mk, "-c");
rt::sys::arg(&mut mk, &rt::text(&[&"mkfifo '", &fifo, &"' && ( (head -c 3000 /dev/zero | tr '\\000' a; sleep 0.3; printf 'TAIL\\n') > '", &fifo, &"' </dev/null 2>/dev/null & )"]));
let _ = match rt::sys::process::run_status(&mk) { Ok(v) => v, Err(e) => break 'defer_57 Err(e.into()) };
let mut buf: Bytes = Bytes::with_capacity(READ_BLOCK as usize);
let tag: LoadTag = close_load(read_lean(fifo.as_bytes(), &mut buf, ReadPolicy { expect_reg: true, binary: BinaryScan::Check, encoding: Encoding::Auto, known_size: None }));
assert!(matches!(tag, LoadTag::Whole));
assert!(buf.len() == 3005 && &(&buf)[3000..3005] == b"TAIL\n");
// Linux `/proc` entries are `DT_REG` with `st_size == 0` and return ~4 KiB per read.
if cfg!(target_os = "linux") {
let mut maps: Bytes = Bytes::with_capacity(READ_BLOCK as usize);
let _ = close_load(read_lean(b"/proc/self/smaps", &mut maps, ReadPolicy { expect_reg: true, binary: BinaryScan::Check, encoding: Encoding::Auto, known_size: None }));
assert!(maps.len() > 8192 && (&maps)[maps.len() - 1] == 10);
};
Ok(())
};
t_cleanup(&root);
end_57__
}
});
}

#[test]
fn regression_parallel_context_seam_late_nul_rewind_binary_offset_and_json_avx2_escapes() {
rt::testing::check(|| {
{
let _layer_67 = rt::tasks::deterministic();
let _layer_68 = rt::sys::SystemFs::provide();

let root: Str = rt::os::temp_dir("/tmp", "b2_bgrep_rc")?;
let end_61__ = 'defer_61: {
// 2.4 MiB file with hits straddling 128K/512K window seams.
let cf: Str = rt::path::join(&root, "ctx.txt");
let mut cb: Bytes = Bytes::with_capacity(2500000);
let mut ln: u64 = 0;
while cb.len() < 2400000 {
ln += 1;
let off: u64 = cb.len() as u64;
if (off >= 524180 && off <= 524400) || (off >= 1048480 && off <= 1048700) {
rt::push_bytes(&mut cb, "SEAM_HIT_".as_bytes());
rt::bytes::bytes_::push_u64(&mut cb, ln);
rt::push_bytes(&mut cb, " payload line\n".as_bytes());
} else {
rt::push_bytes(&mut cb, "pad_line_".as_bytes());
rt::bytes::bytes_::push_u64(&mut cb, ln);
rt::push_bytes(&mut cb, " ordinary filler text here\n".as_bytes());
}
}
match rt::sys::fs::write(&cf, &(&cb).to_vec()) { Ok(v) => v, Err(e) => break 'defer_61 Err(e.into()) };
let mut s1: Bytes = Bytes::new();
let mut s8: Bytes = Bytes::new();
let mut sc: Bytes = Bytes::with_capacity(READ_BLOCK as usize);
let mut c1: Ctx = Ctx::new(3, 3);
let mut c8: Ctx = Ctx::new(3, 3);
let o1: Options = match argv_opts(&[Str::lit("-I"), Str::lit("-j1"), Str::lit("-C3"), Str::lit("-n"), Str::lit("SEAM_HIT")]) { Ok(v) => v, Err(e) => break 'defer_61 Err(e.into()) };
let o8: Options = match argv_opts(&[Str::lit("-I"), Str::lit("-j8"), Str::lit("-C3"), Str::lit("-n"), Str::lit("SEAM_HIT")]) { Ok(v) => v, Err(e) => break 'defer_61 Err(e.into()) };
let _ = match search_file(cf.as_bytes(), &o1, &(match Engine::new(&o1) { Ok(v) => v, Err(e) => break 'defer_61 Err(e.into()) }), false, PathOrigin::Explicit, &mut sc, &mut s1, &mut c1, SinkMode::Buffer) { Ok(v) => v, Err(e) => break 'defer_61 Err(e.into()) };
let _ = match search_file(cf.as_bytes(), &o8, &(match Engine::new(&o8) { Ok(v) => v, Err(e) => break 'defer_61 Err(e.into()) }), false, PathOrigin::Explicit, &mut sc, &mut s8, &mut c8, SinkMode::Buffer) { Ok(v) => v, Err(e) => break 'defer_61 Err(e.into()) };
assert!((match bytes_to_str(&s1) { Ok(v) => v, Err(e) => break 'defer_61 Err(e.into()) }) == (match bytes_to_str(&s8) { Ok(v) => v, Err(e) => break 'defer_61 Err(e.into()) }) && !s1.is_empty());
// Late NUL right past a 64 KiB boundary must report identical `binary_offset` on -j1 and -j8.
let nf: Str = rt::path::join(&root, "nul.bin");
let mut nb: Bytes = Bytes::with_capacity(2700000);
for _ in 0u64..40000 {
rt::push_bytes(&mut nb, "clean line zero hits padding 0123456789abcdef\n".as_bytes());
}
let nul_off: u64 = nb.len() as u64 + 13;
rt::push_bytes(&mut nb, "nul_line_here".as_bytes());
rt::push_byte(&mut nb, 0);
rt::push_bytes(&mut nb, "after\n".as_bytes());
for _ in 0u64..18000 {
rt::push_bytes(&mut nb, "tail line after nul padding 0123456789abcdef!\n".as_bytes());
}
let mut nv: Vec<u8> = (&nb).to_vec();
let tag_v: Vec<u8> = "PRE_HIT".as_bytes().to_vec();
for j in 0..tag_v.len() as u64 {
nv[(100000 + j) as usize] = tag_v[j as usize];
}
match rt::sys::fs::write(&nf, &nv) { Ok(v) => v, Err(e) => break 'defer_61 Err(e.into()) };
let oj1: Options = match argv_opts(&[Str::lit("-j1"), Str::lit("--json"), Str::lit("PRE_HIT")]) { Ok(v) => v, Err(e) => break 'defer_61 Err(e.into()) };
let oj8: Options = match argv_opts(&[Str::lit("-j8"), Str::lit("--json"), Str::lit("PRE_HIT")]) { Ok(v) => v, Err(e) => break 'defer_61 Err(e.into()) };
let mut j1: Bytes = Bytes::new();
let mut j8: Bytes = Bytes::new();
let mut jc1: Ctx = Ctx::new(0, 0);
let mut jc8: Ctx = Ctx::new(0, 0);
let _ = match search_file(nf.as_bytes(), &oj1, &(match Engine::new(&oj1) { Ok(v) => v, Err(e) => break 'defer_61 Err(e.into()) }), false, PathOrigin::Explicit, &mut sc, &mut j1, &mut jc1, SinkMode::Buffer) { Ok(v) => v, Err(e) => break 'defer_61 Err(e.into()) };
let _ = match search_file(nf.as_bytes(), &oj8, &(match Engine::new(&oj8) { Ok(v) => v, Err(e) => break 'defer_61 Err(e.into()) }), false, PathOrigin::Explicit, &mut sc, &mut j8, &mut jc8, SinkMode::Buffer) { Ok(v) => v, Err(e) => break 'defer_61 Err(e.into()) };
let needle_bo: Str = rt::text(&[&"\"binary_offset\":", &nul_off]);
assert!(rt::text::contains(&(match bytes_to_str(&j1) { Ok(v) => v, Err(e) => break 'defer_61 Err(e.into()) }), &needle_bo));
assert!(rt::text::contains(&(match bytes_to_str(&j8) { Ok(v) => v, Err(e) => break 'defer_61 Err(e.into()) }), &needle_bo));
// AVX2 JSON escaping beyond 128-byte lane width.
let mut jb: Bytes = Bytes::new();
let mut raw_j: Bytes = Bytes::new();
for _ in 0u64..140 {
rt::push_byte(&mut raw_j, b'a');
}
rt::push_byte(&mut raw_j, b'"');
rt::push_byte(&mut raw_j, b'\\');
rt::push_byte(&mut raw_j, 9);
rt::push_byte(&mut raw_j, 1);
rt::json::push_str_bytes(&mut jb, &raw_j);
let jtxt: Str = match bytes_to_str(&jb) { Ok(v) => v, Err(e) => break 'defer_61 Err(e.into()) };
assert!(jtxt.contains("aaaa\\\"\\\\\\t\\u0001"));
Ok(())
};
t_cleanup(&root);
end_61__
}
});
}

#[test]
fn regression_utf_16le_utf_16be_and_utf_8_bom_auto_transcoding_and_e_none() {
rt::testing::check(|| {
{
let _layer_72 = rt::tasks::deterministic();
let _layer_73 = rt::sys::SystemFs::provide();
let _layer_74 = FakePipe::provide();

let root: Str = rt::os::temp_dir("/tmp", "b2_bgrep_u16")?;
let end_69__ = 'defer_69: {
let units: Vec<u16> = vec![105, 100, 44, 110, 97, 109, 101, 10, 49, 44, 97, 108, 105, 99, 101, 32, 55357, 56960, 32, 99, 97, 102, 233, 10];
let mut le_b: Vec<u8> = vec![255, 254];
let mut be_b: Vec<u8> = vec![254, 255];
for i in 0..units.len() as u64 {
let u: u16 = units[i as usize];
let lo: u8 = (u & 255) as u8;
let hi: u8 = (u >> 8u16) as u8;
le_b.push(lo);
le_b.push(hi);
be_b.push(hi);
be_b.push(lo);
}
let le_p: Str = rt::path::join(&root, "le.csv");
let be_p: Str = rt::path::join(&root, "be.csv");
let u8_p: Str = rt::path::join(&root, "u8.txt");
let nul_p: Str = rt::path::join(&root, "nul_le.csv");
match rt::sys::fs::write(&le_p, &le_b) { Ok(v) => v, Err(e) => break 'defer_69 Err(e.into()) };
match rt::sys::fs::write(&be_p, &be_b) { Ok(v) => v, Err(e) => break 'defer_69 Err(e.into()) };
let mut u8_b: Vec<u8> = vec![239, 187, 191];
let id_v: Vec<u8> = "id,name\n".as_bytes().to_vec();
for i in 0..id_v.len() as u64 {
u8_b.push(id_v[i as usize]);
}
match rt::sys::fs::write(&u8_p, &u8_b) { Ok(v) => v, Err(e) => break 'defer_69 Err(e.into()) };
let nul_le: Vec<u8> = vec![255, 254, 104, 0, 105, 0, 0, 0, 120, 0, 10, 0];
match rt::sys::fs::write(&nul_p, &nul_le) { Ok(v) => v, Err(e) => break 'defer_69 Err(e.into()) };
let mut sc: Bytes = Bytes::with_capacity(READ_BLOCK as usize);
let mut sink: Bytes = Bytes::new();
let mut ctx: Ctx = Ctx::new(0, 0);
let o_nb: Options = match argv_opts(&[Str::lit("-I"), Str::lit("-n"), Str::lit("-b"), Str::lit("alice")]) { Ok(v) => v, Err(e) => break 'defer_69 Err(e.into()) };
let e_nb: Engine = match Engine::new(&o_nb) { Ok(v) => v, Err(e) => break 'defer_69 Err(e.into()) };
let h_le: FileHit = match search_file(le_p.as_bytes(), &o_nb, &e_nb, false, PathOrigin::Explicit, &mut sc, &mut sink, &mut ctx, SinkMode::Buffer) { Ok(v) => v, Err(e) => break 'defer_69 Err(e.into()) };
assert!(h_le.matched && (match bytes_to_str(&sink) { Ok(v) => v, Err(e) => break 'defer_69 Err(e.into()) }) == "2:8:1,alice 🚀 café\n");
sink.clear();
let h_be: FileHit = match search_file(be_p.as_bytes(), &o_nb, &e_nb, false, PathOrigin::Explicit, &mut sc, &mut sink, &mut ctx, SinkMode::Buffer) { Ok(v) => v, Err(e) => break 'defer_69 Err(e.into()) };
assert!(h_be.matched && (match bytes_to_str(&sink) { Ok(v) => v, Err(e) => break 'defer_69 Err(e.into()) }) == "2:8:1,alice 🚀 café\n");
let o_q: Options = match argv_opts(&[Str::lit("-q"), Str::lit("café")]) { Ok(v) => v, Err(e) => break 'defer_69 Err(e.into()) };
sink.clear();
let h_q: FileHit = match search_file(le_p.as_bytes(), &o_q, &(match Engine::new(&o_q) { Ok(v) => v, Err(e) => break 'defer_69 Err(e.into()) }), false, PathOrigin::Explicit, &mut sc, &mut sink, &mut ctx, SinkMode::Buffer) { Ok(v) => v, Err(e) => break 'defer_69 Err(e.into()) };
assert!(h_q.matched);
let o_none: Options = match argv_opts(&[Str::lit("-I"), Str::lit("-E"), Str::lit("none"), Str::lit("alice")]) { Ok(v) => v, Err(e) => break 'defer_69 Err(e.into()) };
sink.clear();
let h_none: FileHit = match search_file(le_p.as_bytes(), &o_none, &(match Engine::new(&o_none) { Ok(v) => v, Err(e) => break 'defer_69 Err(e.into()) }), false, PathOrigin::Explicit, &mut sc, &mut sink, &mut ctx, SinkMode::Buffer) { Ok(v) => v, Err(e) => break 'defer_69 Err(e.into()) };
assert!(!h_none.matched);
let o_id: Options = match argv_opts(&[Str::lit("-I"), Str::lit("-n"), Str::lit("-b"), Str::lit("^id")]) { Ok(v) => v, Err(e) => break 'defer_69 Err(e.into()) };
sink.clear();
let h_u8: FileHit = match search_file(u8_p.as_bytes(), &o_id, &(match Engine::new(&o_id) { Ok(v) => v, Err(e) => break 'defer_69 Err(e.into()) }), false, PathOrigin::Explicit, &mut sc, &mut sink, &mut ctx, SinkMode::Buffer) { Ok(v) => v, Err(e) => break 'defer_69 Err(e.into()) };
assert!(h_u8.matched && (match bytes_to_str(&sink) { Ok(v) => v, Err(e) => break 'defer_69 Err(e.into()) }) == "1:0:id,name\n");
let (wm, _, _, wout) = match run_par_dir(&root, &(match argv_opts(&[Str::lit("alice")]) { Ok(v) => v, Err(e) => break 'defer_69 Err(e.into()) }), false, 2) { Ok(v) => v, Err(e) => break 'defer_69 Err(e.into()) };
assert!(wm && wout.contains("le.csv") && wout.contains("be.csv"));
let (wn, _, _, _) = match run_par_dir(&root, &(match argv_opts(&[Str::lit("hi")]) { Ok(v) => v, Err(e) => break 'defer_69 Err(e.into()) }), false, 2) { Ok(v) => v, Err(e) => break 'defer_69 Err(e.into()) };
assert!(!wn);
let mut st_u16: Utf16State = Utf16State::new(false);
let mut dec: Bytes = Bytes::new();
let p1: Vec<u8> = vec![61, 216, 128];
let p2: Vec<u8> = vec![222, 65];
transcode_utf16_chunk(&mut st_u16, &p1, false, &mut dec);
transcode_utf16_chunk(&mut st_u16, &p2, true, &mut dec);
let dv = &dec[..];
assert!(dv.len() == 7 && dv[4] == 239 && dv[5] == 191 && dv[6] == 189);
assert!(rt::text::starts_with(&(match bytes_to_str(&dec) { Ok(v) => v, Err(e) => break 'defer_69 Err(e.into()) }), "🚀"));
Ok(())
};
t_cleanup(&root);
end_69__
}
});
}

#[test]
fn final_crush_walk_f_file_pattern_files_empty_f_g_over_t_t_t_hidden_file_q_j4_walked_binary_utf16() {
rt::testing::check(|| {
{
let _layer_81 = rt::tasks::deterministic();
let _layer_82 = rt::sys::SystemProcess::provide();
let _layer_83 = rt::sys::SystemFs::provide();
let _layer_84 = rt::sys::SystemEnv::provide();
let _layer_85 = FakePipe::provide();
let _layer_86 = rt::sys::clock::Live::provide();

let root: Str = rt::os::temp_dir("/tmp", "b2_bgrep_fcrush")?;
let end_75__ = 'defer_75: {
match rt::sys::fs::make_dir_all(&rt::path::join(&root, "sub")) { Ok(v) => v, Err(e) => break 'defer_75 Err(e.into()) };
match rt::sys::fs::make_dir_all(&rt::path::join(&root, ".hdir")) { Ok(v) => v, Err(e) => break 'defer_75 Err(e.into()) };
match rt::sys::fs::write(&rt::path::join(&root, "a.txt"), &"foo 1\nbar 2\nFOO 3\n".as_bytes().to_vec()) { Ok(v) => v, Err(e) => break 'defer_75 Err(e.into()) };
match rt::sys::fs::write(&rt::path::join(&root, ".hidden.txt"), &"foo hidden\n".as_bytes().to_vec()) { Ok(v) => v, Err(e) => break 'defer_75 Err(e.into()) };
match rt::sys::fs::write(&rt::path::join(&root, ".hdir/in.txt"), &"foo hdir\n".as_bytes().to_vec()) { Ok(v) => v, Err(e) => break 'defer_75 Err(e.into()) };
match rt::sys::fs::write(&rt::path::join(&root, "ign.txt"), &"foo ign\n".as_bytes().to_vec()) { Ok(v) => v, Err(e) => break 'defer_75 Err(e.into()) };
match rt::sys::fs::write(&rt::path::join(&root, ".ignore"), &"ign.txt\n".as_bytes().to_vec()) { Ok(v) => v, Err(e) => break 'defer_75 Err(e.into()) };
match rt::sys::fs::write(&rt::path::join(&root, "sub/nested.rs"), &"foo rs\n".as_bytes().to_vec()) { Ok(v) => v, Err(e) => break 'defer_75 Err(e.into()) };
match rt::sys::fs::write(&rt::path::join(&root, "p1.pat"), &"foo\r\nbar\n".as_bytes().to_vec()) { Ok(v) => v, Err(e) => break 'defer_75 Err(e.into()) };
match rt::sys::fs::write(&rt::path::join(&root, "upper.pat"), &"FOO\n".as_bytes().to_vec()) { Ok(v) => v, Err(e) => break 'defer_75 Err(e.into()) };
match rt::sys::fs::write(&rt::path::join(&root, "empty.pat"), &"".as_bytes().to_vec()) { Ok(v) => v, Err(e) => break 'defer_75 Err(e.into()) };
// 1. -f / --file loading, CRLF stripping, -S smart-case re-resolution, and missing file refusal.
let mut o_f: Options = match argv_opts(&[Str::lit("-f"), rt::path::join(&root, "p1.pat"), rt::path::join(&root, "a.txt")]) { Ok(v) => v, Err(e) => break 'defer_75 Err(e.into()) };
let _ = match load_pattern_files(&mut o_f) { Ok(v) => v, Err(e) => break 'defer_75 Err(e.into()) };
assert!(o_f.patterns.len() == 2 && o_f.patterns[0] == "foo" && o_f.patterns[1] == "bar");
let up_path: Str = rt::path::join(&root, "upper.pat");
let mut o_su: Options = match argv_opts(&[Str::lit("-S"), rt::text(&[&"--file=", &up_path]), rt::path::join(&root, "a.txt")]) { Ok(v) => v, Err(e) => break 'defer_75 Err(e.into()) };
let _ = match load_pattern_files(&mut o_su) { Ok(v) => v, Err(e) => break 'defer_75 Err(e.into()) };
assert!(!o_su.ignore_case);
let mut o_sl: Options = match argv_opts(&[Str::lit("-S"), Str::lit("-f"), rt::path::join(&root, "p1.pat"), rt::path::join(&root, "a.txt")]) { Ok(v) => v, Err(e) => break 'defer_75 Err(e.into()) };
let _ = match load_pattern_files(&mut o_sl) { Ok(v) => v, Err(e) => break 'defer_75 Err(e.into()) };
assert!(o_sl.ignore_case);
let mut o_miss: Options = match argv_opts(&[Str::lit("-f"), rt::path::join(&root, "nope.pat"), rt::path::join(&root, "a.txt")]) { Ok(v) => v, Err(e) => break 'defer_75 Err(e.into()) };
let miss_err: bool = match 'try_76: {
let _ = match load_pattern_files(&mut o_miss) { Ok(v) => v, Err(e) => break 'try_76 Err(e) };
Ok(false)
} { Ok(v) => v, Err(Fault::Usage(..)) => true, Err(e) => break 'defer_75 Err(e.into()), };
assert!(miss_err);
// 2. Empty -f short-circuits when !invert (matching rg --files-without-match / --json), matches all under -v.
let r_ef: RunResult = match run_with_args(&[Str::lit("--files-without-match"), Str::lit("-f"), rt::path::join(&root, "empty.pat"), rt::path::join(&root, "a.txt")], &Vec::new()) { Ok(v) => v, Err(e) => break 'defer_75 Err(e.into()) };
assert!(!r_ef.matched);
let r_m0: RunResult = match run_with_args(&[Str::lit("-m"), Str::lit("0"), Str::lit("--json"), Str::lit("foo"), rt::path::join(&root, "a.txt")], &Vec::new()) { Ok(v) => v, Err(e) => break 'defer_75 Err(e.into()) };
assert!(!r_m0.matched);
// 3. -t txt whitelists `.hidden.txt` while still honoring `.ignore` and skipping `.hdir/`, and `-g` overrides `-T`.
let o_t: Options = match argv_opts(&[Str::lit("-l"), Str::lit("-t"), Str::lit("txt"), Str::lit("foo")]) { Ok(v) => v, Err(e) => break 'defer_75 Err(e.into()) };
let mut tt: Totals = Totals { searches: 0, matched_files: 0, bytes: 0, lines: 0, matches: 0, bytes_printed: 0, elapsed_ns: 0 };
let mut st_buf: Bytes = Bytes::new();
let mut ct: Ctx = Ctx::new(0, 0);
let _ = match par_search_dir(root.as_bytes(), RootPrefix::Keep, &None, &[], &o_t, &(match Engine::new(&o_t) { Ok(v) => v, Err(e) => break 'defer_75 Err(e.into()) }), false, 1, SinkMode::Buffer, &mut tt, &mut st_buf, &mut ct) { Ok(v) => v, Err(e) => break 'defer_75 Err(e.into()) };
let out_t: Str = match bytes_to_str(&st_buf) { Ok(v) => v, Err(e) => break 'defer_75 Err(e.into()) };
assert!(out_t.contains(".hidden.txt") && out_t.contains("a.txt"));
assert!(!out_t.contains("ign.txt") && !out_t.contains(".hdir"));
let o_gt: Options = match argv_opts(&[Str::lit("-l"), Str::lit("-T"), Str::lit("txt"), Str::lit("-g"), Str::lit("*.txt"), Str::lit("foo")]) { Ok(v) => v, Err(e) => break 'defer_75 Err(e.into()) };
let mut tgt: Totals = Totals { searches: 0, matched_files: 0, bytes: 0, lines: 0, matches: 0, bytes_printed: 0, elapsed_ns: 0 };
let mut sgt: Bytes = Bytes::new();
let mut cgt: Ctx = Ctx::new(0, 0);
let ex_gt: heme_walk::Options = {
let _layer_77 = EmptyEnv::provide();

walk_opts(&vec![root.clone()], &o_gt, heme_walk::GitIgnorePolicy::RepoOnly)
};
let _ = match par_search_dir(root.as_bytes(), RootPrefix::Keep, &None, &ex_gt.excludes, &o_gt, &(match Engine::new(&o_gt) { Ok(v) => v, Err(e) => break 'defer_75 Err(e.into()) }), false, 1, SinkMode::Buffer, &mut tgt, &mut sgt, &mut cgt) { Ok(v) => v, Err(e) => break 'defer_75 Err(e.into()) };
assert!(rt::text::contains(&(match bytes_to_str(&sgt) { Ok(v) => v, Err(e) => break 'defer_75 Err(e.into()) }), "a.txt"));
let o_gs: Options = match argv_opts(&[Str::lit("-l"), Str::lit("-g"), Str::lit("**/sub/*"), Str::lit("foo")]) { Ok(v) => v, Err(e) => break 'defer_75 Err(e.into()) };
let mut tgs: Totals = Totals { searches: 0, matched_files: 0, bytes: 0, lines: 0, matches: 0, bytes_printed: 0, elapsed_ns: 0 };
let mut sgs: Bytes = Bytes::new();
let mut cgs: Ctx = Ctx::new(0, 0);
let ex_gs: heme_walk::Options = {
let _layer_78 = EmptyEnv::provide();

walk_opts(&vec![root.clone()], &o_gs, heme_walk::GitIgnorePolicy::RepoOnly)
};
let _ = match par_search_dir(root.as_bytes(), RootPrefix::Keep, &None, &ex_gs.excludes, &o_gs, &(match Engine::new(&o_gs) { Ok(v) => v, Err(e) => break 'defer_75 Err(e.into()) }), false, 1, SinkMode::Buffer, &mut tgs, &mut sgs, &mut cgs) { Ok(v) => v, Err(e) => break 'defer_75 Err(e.into()) };
let out_gs: Str = match bytes_to_str(&sgs) { Ok(v) => v, Err(e) => break 'defer_75 Err(e.into()) };
assert!(out_gs.contains(&*t_host_path("sub/nested.rs")) && !out_gs.contains("a.txt"));
// 4. `-q -j4 --sort=path` always records `matched == true` even when a nested subdir cancels workers early.
let o_q: Options = match argv_opts(&[Str::lit("-q"), Str::lit("-t"), Str::lit("rust"), Str::lit("-j"), Str::lit("4"), Str::lit("--sort=path"), Str::lit("(?i)foo")]) { Ok(v) => v, Err(e) => break 'defer_75 Err(e.into()) };
let mut tq: Totals = Totals { searches: 0, matched_files: 0, bytes: 0, lines: 0, matches: 0, bytes_printed: 0, elapsed_ns: 0 };
let mut sq: Bytes = Bytes::new();
let mut cq: Ctx = Ctx::new(0, 0);
let rq: ParDirOutcome = match par_search_dir(root.as_bytes(), RootPrefix::Keep, &None, &[], &o_q, &(match Engine::new(&o_q) { Ok(v) => v, Err(e) => break 'defer_75 Err(e.into()) }), false, 4, SinkMode::Buffer, &mut tq, &mut sq, &mut cq) { Ok(v) => v, Err(e) => break 'defer_75 Err(e.into()) };
assert!(rq.matched && !rq.had_error);
// 5. Walked `--binary` on a UTF-16LE file with embedded NUL reports `binary file matches`.
let mut u16_nul: Vec<u8> = vec![0xFF, 0xFE];
for &b in "hello\n".as_bytes().to_vec().iter() {
u16_nul.push(b);
u16_nul.push(0);
}
u16_nul.push(0);
u16_nul.push(0);
for &b in "tail\n".as_bytes().to_vec().iter() {
u16_nul.push(b);
u16_nul.push(0);
}
match rt::sys::fs::write(&rt::path::join(&root, "u16nul.txt"), &u16_nul) { Ok(v) => v, Err(e) => break 'defer_75 Err(e.into()) };
let o_bin: Options = match argv_opts(&[Str::lit("--binary"), Str::lit("-H"), Str::lit("hello")]) { Ok(v) => v, Err(e) => break 'defer_75 Err(e.into()) };
let mut tb: Totals = Totals { searches: 0, matched_files: 0, bytes: 0, lines: 0, matches: 0, bytes_printed: 0, elapsed_ns: 0 };
let mut sb: Bytes = Bytes::new();
let mut cb: Ctx = Ctx::new(0, 0);
let _ = match par_search_dir(root.as_bytes(), RootPrefix::Keep, &None, &[], &o_bin, &(match Engine::new(&o_bin) { Ok(v) => v, Err(e) => break 'defer_75 Err(e.into()) }), false, 1, SinkMode::Buffer, &mut tb, &mut sb, &mut cb) { Ok(v) => v, Err(e) => break 'defer_75 Err(e.into()) };
assert!(rt::text::contains(&(match bytes_to_str(&sb) { Ok(v) => v, Err(e) => break 'defer_75 Err(e.into()) }), "u16nul.txt: binary file matches"));
Ok(())
};
t_cleanup(&root);
end_75__
}
});
}

#[test]
fn t_40_40_speed_paths_lazy_nul_c_whole_mmap_a_b_context_nul_safety_fused_json_and_adaptive_1b_2b_scanner() {
rt::testing::check(|| {
// 1. Adaptive 1-byte (c1 -> c2) -> 2-byte exact literal scanner across 256B/128B/32B/EOF boundaries.
let mut hay: Bytes = Bytes::with_capacity(6000);
for _i in 0u64..20 {
rt::push_bytes(&mut hay, "O_filler_line_without_match_here_0123456789\n".as_bytes());
}
for _i in 0u64..80 {
rt::push_bytes(&mut hay, "plain_ascii_padding_line_for_256b_simd_loop\n".as_bytes());
}
rt::push_bytes(&mut hay, "hit_O_P: RARE_NOPE at_end\n".as_bytes());
for _i in 0u64..20 {
rt::push_bytes(&mut hay, "f_only_and_n_only_filler_for_pair_fallback\n".as_bytes());
}
rt::push_bytes(&mut hay, "fn real_match()\n".as_bytes());
let hdata = &hay[..];
let o_np: Options = argv_opts(&[Str::lit("-c"), Str::lit("RARE_NOPE")])?;
assert_eq!(count_block(hdata, &o_np, &Engine::new(&o_np)?, None)?, 1);
let o_fn: Options = argv_opts(&[Str::lit("-c"), Str::lit("fn ")])?;
assert_eq!(count_block(hdata, &o_fn, &Engine::new(&o_fn)?, None)?, 1);
let o_fn_s: Options = argv_opts(&[Str::lit("fn ")])?;
let sc_fn: Scan = scan_block(hdata, &o_fn_s, &Engine::new(&o_fn_s)?, None, false)?;
assert!(sc_fn.lines.len() == 1 && sc_fn.lines[0].start < hdata.len() as u64);
{
let _layer_99 = rt::tasks::deterministic();
let _layer_100 = rt::sys::SystemFs::provide();
let _layer_101 = rt::sys::SystemStdio::provide();

let root: Str = rt::os::temp_dir("/tmp", "b2_bgrep_40_40")?;
let end_90__ = 'defer_90: {
// 3. >= 2 MiB explicit file: lazy-NUL -c (clean + late NUL convert(0) + -a + -m + -w) & -l.
let p_cnt: Str = rt::path::join(&root, "huge_cnt.bin");
let mut b_cnt: Vec<u8> = Vec::with_capacity(2200000);
for _i in 0u64..46600 {
push_s(&mut b_cnt, "normal filler line with some words 0123456789\n");
}
push_s(&mut b_cnt, "NEEDLE");
b_cnt.push(0);
push_s(&mut b_cnt, "NEEDLE\n");
push_s(&mut b_cnt, "NEEDLE");
b_cnt.push(0);
push_s(&mut b_cnt, "other\n");
push_s(&mut b_cnt, "other");
b_cnt.push(0);
push_s(&mut b_cnt, "NEEDLE\n");
match rt::sys::fs::write(&p_cnt, &b_cnt) { Ok(v) => v, Err(e) => break 'defer_90 Err(e.into()) };
let mut scratch: Bytes = Bytes::new();
let mut sink: Bytes = Bytes::new();
let mut ctx: Ctx = Ctx::new(0, 0);
// Explicit -c counts raw lines (only `\n` breaks a line, as rg 16 does): 3 lines.
let o_c: Options = match argv_opts(&[Str::lit("-j1"), Str::lit("-I"), Str::lit("-c"), Str::lit("NEEDLE")]) { Ok(v) => v, Err(e) => break 'defer_90 Err(e.into()) };
let h_c: FileHit = match search_file(p_cnt.as_bytes(), &o_c, &(match Engine::new(&o_c) { Ok(v) => v, Err(e) => break 'defer_90 Err(e.into()) }), false, PathOrigin::Explicit, &mut scratch, &mut sink, &mut ctx, SinkMode::Buffer) { Ok(v) => v, Err(e) => break 'defer_90 Err(e.into()) };
assert!(h_c.matched && h_c.matched_lines == 3 && (match bytes_to_str(&sink) { Ok(v) => v, Err(e) => break 'defer_90 Err(e.into()) }) == "3\n");
// `-a -c` keeps raw lines (3 lines).
sink.clear();
let o_ca: Options = match argv_opts(&[Str::lit("-j1"), Str::lit("-I"), Str::lit("-a"), Str::lit("-c"), Str::lit("NEEDLE")]) { Ok(v) => v, Err(e) => break 'defer_90 Err(e.into()) };
let h_ca: FileHit = match search_file(p_cnt.as_bytes(), &o_ca, &(match Engine::new(&o_ca) { Ok(v) => v, Err(e) => break 'defer_90 Err(e.into()) }), false, PathOrigin::Explicit, &mut scratch, &mut sink, &mut ctx, SinkMode::Buffer) { Ok(v) => v, Err(e) => break 'defer_90 Err(e.into()) };
assert!(h_ca.matched && h_ca.matched_lines == 3 && (match bytes_to_str(&sink) { Ok(v) => v, Err(e) => break 'defer_90 Err(e.into()) }) == "3\n");
// `-c -m2 -w` stops at 2 conceptual lines and treats NUL as non-word boundary.
sink.clear();
let o_cm: Options = match argv_opts(&[Str::lit("-j1"), Str::lit("-I"), Str::lit("-c"), Str::lit("-m2"), Str::lit("-w"), Str::lit("NEEDLE")]) { Ok(v) => v, Err(e) => break 'defer_90 Err(e.into()) };
let h_cm: FileHit = match search_file(p_cnt.as_bytes(), &o_cm, &(match Engine::new(&o_cm) { Ok(v) => v, Err(e) => break 'defer_90 Err(e.into()) }), false, PathOrigin::Explicit, &mut scratch, &mut sink, &mut ctx, SinkMode::Buffer) { Ok(v) => v, Err(e) => break 'defer_90 Err(e.into()) };
assert!(h_cm.matched && h_cm.matched_lines == 2 && (match bytes_to_str(&sink) { Ok(v) => v, Err(e) => break 'defer_90 Err(e.into()) }) == "2\n");
// `-l` finds late match via 256 KiB L2-hot read().
sink.clear();
let o_l: Options = match argv_opts(&[Str::lit("-j1"), Str::lit("-l"), Str::lit("NEEDLE")]) { Ok(v) => v, Err(e) => break 'defer_90 Err(e.into()) };
let h_l: FileHit = match search_file(p_cnt.as_bytes(), &o_l, &(match Engine::new(&o_l) { Ok(v) => v, Err(e) => break 'defer_90 Err(e.into()) }), false, PathOrigin::Explicit, &mut scratch, &mut sink, &mut ctx, SinkMode::Buffer) { Ok(v) => v, Err(e) => break 'defer_90 Err(e.into()) };
assert!(h_l.matched && rt::text::contains(&(match bytes_to_str(&sink) { Ok(v) => v, Err(e) => break 'defer_90 Err(e.into()) }), "huge_cnt.bin"));
// 4. >= 2 MiB explicit file: whole-slice -A2 -B2 (wide gap + adjacent merge + zero-hit) AND
//    lazy_context NUL safety when NUL sits on a -A1 or -B1 context line (zero raw NUL bytes leaked!).
let p_ctx: Str = rt::path::join(&root, "huge_ctx.txt");
let mut b_ctx: Vec<u8> = Vec::with_capacity(2200000);
for _i in 0u64..23300 {
push_s(&mut b_ctx, "normal filler line with some words 0123456789\n");
}
push_s(&mut b_ctx, "b2_first\nb1_first\nHIT_ONE\na1_first\na2_first\n");
push_s(&mut b_ctx, "b2_adj\nb1_adj\nHIT_ONE\na1_adj\na2_adj\n");
for _i in 0u64..23300 {
push_s(&mut b_ctx, "normal filler line with some words 0123456789\n");
}
push_s(&mut b_ctx, "b2_far\nb1_far\nHIT_ONE\na1_far\na2_far\n");
match rt::sys::fs::write(&p_ctx, &b_ctx) { Ok(v) => v, Err(e) => break 'defer_90 Err(e.into()) };
sink.clear();
let mut c2: Ctx = Ctx::new(2, 2);
let o_ctx: Options = match argv_opts(&[Str::lit("-j1"), Str::lit("-I"), Str::lit("-N"), Str::lit("-A2"), Str::lit("-B2"), Str::lit("HIT_ONE")]) { Ok(v) => v, Err(e) => break 'defer_90 Err(e.into()) };
let h_ctx: FileHit = match search_file(p_ctx.as_bytes(), &o_ctx, &(match Engine::new(&o_ctx) { Ok(v) => v, Err(e) => break 'defer_90 Err(e.into()) }), false, PathOrigin::Explicit, &mut scratch, &mut sink, &mut c2, SinkMode::Buffer) { Ok(v) => v, Err(e) => break 'defer_90 Err(e.into()) };
let out_ctx: Str = match bytes_to_str(&sink) { Ok(v) => v, Err(e) => break 'defer_90 Err(e.into()) };
assert!(h_ctx.matched && h_ctx.matched_lines == 3);
assert!(out_ctx.contains("b2_first\nb1_first\nHIT_ONE\na1_first\na2_first\nb2_adj\nb1_adj\nHIT_ONE\na1_adj\na2_adj\n--\nb2_far\nb1_far\nHIT_ONE\na1_far\na2_far\n"));
// Zero-hit whole-slice context returns matched == false with empty output.
sink.clear();
let mut c0: Ctx = Ctx::new(2, 2);
let o_ctx0: Options = match argv_opts(&[Str::lit("-j1"), Str::lit("-A2"), Str::lit("-B2"), Str::lit("NO_SUCH_NEEDLE_XYZ")]) { Ok(v) => v, Err(e) => break 'defer_90 Err(e.into()) };
let h_ctx0: FileHit = match search_file(p_ctx.as_bytes(), &o_ctx0, &(match Engine::new(&o_ctx0) { Ok(v) => v, Err(e) => break 'defer_90 Err(e.into()) }), false, PathOrigin::Explicit, &mut scratch, &mut sink, &mut c0, SinkMode::Buffer) { Ok(v) => v, Err(e) => break 'defer_90 Err(e.into()) };
assert!(!h_ctx0.matched && sink.is_empty());
// NUL on -A1 context line (whole-slice context path) must NEVER leak raw \x00 to stdout.
let p_an: Str = rt::path::join(&root, "huge_ctx_after_nul.bin");
let mut b_an: Vec<u8> = Vec::with_capacity(2200000);
for _i in 0u64..46600 {
push_s(&mut b_an, "normal filler line with some words 0123456789\n");
}
push_s(&mut b_an, "before_ok\nCTX_MATCH\nafter_bad");
b_an.push(0);
push_s(&mut b_an, "tail\n");
match rt::sys::fs::write(&p_an, &b_an) { Ok(v) => v, Err(e) => break 'defer_90 Err(e.into()) };
sink.clear();
let mut ca: Ctx = Ctx::new(1, 1);
let mut o_an: Options = match argv_opts(&[Str::lit("-j1"), Str::lit("-A1"), Str::lit("-B1"), Str::lit("CTX_MATCH")]) { Ok(v) => v, Err(e) => break 'defer_90 Err(e.into()) };
let h_an: FileHit = match search_file(p_an.as_bytes(), &o_an, &(match Engine::new(&o_an) { Ok(v) => v, Err(e) => break 'defer_90 Err(e.into()) }), false, PathOrigin::Explicit, &mut scratch, &mut sink, &mut ca, SinkMode::Buffer) { Ok(v) => v, Err(e) => break 'defer_90 Err(e.into()) };
// Without `--mmap` (unsettled `Auto`), `CTX_MATCH` shares the 64 KiB read buffer with the
// NUL on `after_bad`; `-B1` hits `before_ok` first and ripgrep stops with exit 1, no output.
assert!(!h_an.matched && sink.is_empty());
sink.clear();
let mut ca_m: Ctx = Ctx::new(1, 1);
o_an.mmap = MmapMode::Always;
let h_an_m: FileHit = match search_file(p_an.as_bytes(), &o_an, &(match Engine::new(&o_an) { Ok(v) => v, Err(e) => break 'defer_90 Err(e.into()) }), false, PathOrigin::Explicit, &mut scratch, &mut sink, &mut ca_m, SinkMode::Buffer) { Ok(v) => v, Err(e) => break 'defer_90 Err(e.into()) };
assert!(h_an_m.matched);
assert_eq!(find_nul_range(&sink, 0, sink.len() as u64), sink.len() as u64);
assert!(rt::text::contains(&(match bytes_to_str(&sink) { Ok(v) => v, Err(e) => break 'defer_90 Err(e.into()) }), "binary file matches"));
// NUL on -B1 context line (whole-slice context path) must NEVER leak raw \x00 to stdout.
let p_bn: Str = rt::path::join(&root, "huge_ctx_before_nul.bin");
let mut b_bn: Vec<u8> = Vec::with_capacity(2200000);
for _i in 0u64..46600 {
push_s(&mut b_bn, "normal filler line with some words 0123456789\n");
}
push_s(&mut b_bn, "before_bad");
b_bn.push(0);
push_s(&mut b_bn, "line\nCTX_MATCH\nafter_ok\n");
match rt::sys::fs::write(&p_bn, &b_bn) { Ok(v) => v, Err(e) => break 'defer_90 Err(e.into()) };
sink.clear();
let mut cb: Ctx = Ctx::new(1, 1);
let o_bn: Options = match argv_opts(&[Str::lit("-j1"), Str::lit("-A1"), Str::lit("-B1"), Str::lit("CTX_MATCH")]) { Ok(v) => v, Err(e) => break 'defer_90 Err(e.into()) };
let h_bn: FileHit = match search_file(p_bn.as_bytes(), &o_bn, &(match Engine::new(&o_bn) { Ok(v) => v, Err(e) => break 'defer_90 Err(e.into()) }), false, PathOrigin::Explicit, &mut scratch, &mut sink, &mut cb, SinkMode::Buffer) { Ok(v) => v, Err(e) => break 'defer_90 Err(e.into()) };
// The NUL sits on the `-B1` context line before the only match; under non-quiet `-B`/`-C`,
// ripgrep stops without emitting the line or a match (exit 1, empty output).
assert!(!h_bn.matched && sink.is_empty());
// Dense (>4096 hits) chunked lazy_context with NUL on -A1 context line must also never leak raw \x00.
let p_dn: Str = rt::path::join(&root, "huge_ctx_dense_nul.bin");
let mut b_dn: Vec<u8> = Vec::with_capacity(2300000);
for _i in 0u64..46600 {
push_s(&mut b_dn, "normal filler line with some words 0123456789\n");
}
for _i in 0u64..4200 {
push_s(&mut b_dn, "DENSE_CTX_HIT\n");
}
push_s(&mut b_dn, "after_dense_bad");
b_dn.push(0);
push_s(&mut b_dn, "end\n");
match rt::sys::fs::write(&p_dn, &b_dn) { Ok(v) => v, Err(e) => break 'defer_90 Err(e.into()) };
sink.clear();
let mut cd: Ctx = Ctx::new(1, 1);
let o_dn: Options = match argv_opts(&[Str::lit("-j1"), Str::lit("-A1"), Str::lit("-B1"), Str::lit("DENSE_CTX_HIT")]) { Ok(v) => v, Err(e) => break 'defer_90 Err(e.into()) };
let h_dn: FileHit = match search_file(p_dn.as_bytes(), &o_dn, &(match Engine::new(&o_dn) { Ok(v) => v, Err(e) => break 'defer_90 Err(e.into()) }), false, PathOrigin::Explicit, &mut scratch, &mut sink, &mut cd, SinkMode::Buffer) { Ok(v) => v, Err(e) => break 'defer_90 Err(e.into()) };
assert!(h_dn.matched);
assert_eq!(find_nul_range(&sink, 0, sink.len() as u64), sink.len() as u64);
assert!(rt::text::contains(&(match bytes_to_str(&sink) { Ok(v) => v, Err(e) => break 'defer_90 Err(e.into()) }), "binary file matches"));
// 5. >= 2 MiB explicit file: whole-slice fused --json preserves exact line_number & binary_offset.
sink.clear();
let mut cj: Ctx = Ctx::new(0, 0);
let o_js: Options = match argv_opts(&[Str::lit("-j1"), Str::lit("--json"), Str::lit("NEEDLE")]) { Ok(v) => v, Err(e) => break 'defer_90 Err(e.into()) };
let h_js: FileHit = match search_file(p_cnt.as_bytes(), &o_js, &(match Engine::new(&o_js) { Ok(v) => v, Err(e) => break 'defer_90 Err(e.into()) }), false, PathOrigin::Explicit, &mut scratch, &mut sink, &mut cj, SinkMode::Buffer) { Ok(v) => v, Err(e) => break 'defer_90 Err(e.into()) };
let out_js: Str = match bytes_to_str(&sink) { Ok(v) => v, Err(e) => break 'defer_90 Err(e.into()) };
assert!(h_js.matched && h_js.matched_lines == 3);
assert!(out_js.contains("\"line_number\":46601"));
assert!(out_js.contains("\"binary_offset\":"));
assert!(!out_js.contains("\"binary_offset\":null"));
assert!(out_js.contains("\\u0000"));
// 6. Negative-only -g '!...' preserves -t/-T filtering (matching rg 15.2.0).
match rt::sys::fs::write(&rt::path::join(&root, "keep.rs"), &text("pat\n")) { Ok(v) => v, Err(e) => break 'defer_90 Err(e.into()) };
match rt::sys::fs::write(&rt::path::join(&root, "drop.rs"), &text("pat\n")) { Ok(v) => v, Err(e) => break 'defer_90 Err(e.into()) };
match rt::sys::fs::write(&rt::path::join(&root, "other.txt"), &text("pat\n")) { Ok(v) => v, Err(e) => break 'defer_90 Err(e.into()) };
let o_nt: Options = match argv_opts(&[Str::lit("-l"), Str::lit("-t"), Str::lit("rust"), Str::lit("-g"), Str::lit("!drop.rs"), Str::lit("pat")]) { Ok(v) => v, Err(e) => break 'defer_90 Err(e.into()) };
let mut tnt: Totals = Totals { searches: 0, matched_files: 0, bytes: 0, lines: 0, matches: 0, bytes_printed: 0, elapsed_ns: 0 };
let mut snt: Bytes = Bytes::new();
let mut cnt: Ctx = Ctx::new(0, 0);
let ex_nt: heme_walk::Options = {
let _layer_98 = EmptyEnv::provide();

walk_opts(&vec![root.clone()], &o_nt, heme_walk::GitIgnorePolicy::RepoOnly)
};
let _ = match par_search_dir(root.as_bytes(), RootPrefix::Keep, &None, &ex_nt.excludes, &o_nt, &(match Engine::new(&o_nt) { Ok(v) => v, Err(e) => break 'defer_90 Err(e.into()) }), false, 1, SinkMode::Buffer, &mut tnt, &mut snt, &mut cnt) { Ok(v) => v, Err(e) => break 'defer_90 Err(e.into()) };
let out_nt: Str = match bytes_to_str(&snt) { Ok(v) => v, Err(e) => break 'defer_90 Err(e.into()) };
assert!(out_nt.contains("keep.rs") && !out_nt.contains("drop.rs") && !out_nt.contains("other.txt"));
Ok(())
};
t_cleanup(&root);
end_90__
}
});
}

/// On >= 2 MiB explicit files without `-a`, buffered reads (`--no-mmap` / unsettled `Auto`) never
/// emit post-NUL matches as plain text when an earlier NUL sat on a non-matching line past 64 KiB;
/// mapped reads (`--mmap`) treat undelivered NUL-bearing lines past 64 KiB as text.
#[test]
fn audit_3_p1_4_1_huge_explicit_lazy_nul_distinguishes_buffered_and_mapped_non_matching_nul() {
rt::testing::check(|| {
{
let _layer_113 = rt::sys::SystemFs::provide();
let _layer_114 = rt::sys::SystemProcess::provide();

let root: Str = rt::os::temp_dir("/tmp", "b2_p14_1")?;
let end_102__ = 'defer_102: {
// (a) NUL on non-matching line at ~100 KiB, 5 clean matches at ~2.5 MiB: zero post-NUL lines emitted.
let p_post: Str = rt::path::join(&root, "post_nul.bin");
let mut b_post: Vec<u8> = Vec::with_capacity(2700000);
for _i in 0u64..2200 {
push_s(&mut b_post, "normal filler line with some words 0123456789\n");
}
push_s(&mut b_post, "nonmatching_line_with_nul");
let nul_post: u64 = b_post.len() as u64;
b_post.push(0);
push_s(&mut b_post, "here\n");
for _i in 0u64..55000 {
push_s(&mut b_post, "normal filler line with some words 0123456789\n");
}
for i in 0u64..5 {
push_s(&mut b_post, &rt::text(&[&"POST_NUL_MATCH_", &i, &"\n"]));
}
match rt::sys::fs::write(&p_post, &b_post) { Ok(v) => v, Err(e) => break 'defer_102 Err(e.into()) };
let mut scratch: Bytes = Bytes::new();
let mut sink: Bytes = Bytes::new();
let mut ctx: Ctx = Ctx::new(0, 0);
let want_notice: Str = rt::text(&[&"binary file matches (found \"\\0\" byte around offset ", &nul_post, &")\n"]);
// lazy_direct (`-j1 -I -N`)
let o_dir: Options = match argv_opts(&[Str::lit("-j1"), Str::lit("-I"), Str::lit("-N"), Str::lit("POST_NUL_MATCH")]) { Ok(v) => v, Err(e) => break 'defer_102 Err(e.into()) };
let h_dir: FileHit = match search_file(p_post.as_bytes(), &o_dir, &(match Engine::new(&o_dir) { Ok(v) => v, Err(e) => break 'defer_102 Err(e.into()) }), false, PathOrigin::Explicit, &mut scratch, &mut sink, &mut ctx, SinkMode::Buffer) { Ok(v) => v, Err(e) => break 'defer_102 Err(e.into()) };
let out_dir: Str = match bytes_to_str(&sink) { Ok(v) => v, Err(e) => break 'defer_102 Err(e.into()) };
assert!(h_dir.matched && out_dir == want_notice);
// whole-slice lazy_context (`-j1 -I -N -C1`)
sink.clear();
let mut c_ctx: Ctx = Ctx::new(1, 1);
let o_ctx: Options = match argv_opts(&[Str::lit("-j1"), Str::lit("-I"), Str::lit("-N"), Str::lit("-C1"), Str::lit("POST_NUL_MATCH")]) { Ok(v) => v, Err(e) => break 'defer_102 Err(e.into()) };
let h_ctx: FileHit = match search_file(p_post.as_bytes(), &o_ctx, &(match Engine::new(&o_ctx) { Ok(v) => v, Err(e) => break 'defer_102 Err(e.into()) }), false, PathOrigin::Explicit, &mut scratch, &mut sink, &mut c_ctx, SinkMode::Buffer) { Ok(v) => v, Err(e) => break 'defer_102 Err(e.into()) };
let out_ctx: Str = match bytes_to_str(&sink) { Ok(v) => v, Err(e) => break 'defer_102 Err(e.into()) };
// Without `--mmap` (unsettled `Auto`), ripgrep stops at the read-buffer NUL under non-quiet
// `-C` context without scanning past it, returning empty output and exit 1.
assert!(!h_ctx.matched && out_ctx.is_empty());
// (b) Pre-NUL match at ~72 KiB, NUL at ~100 KiB, post-NUL match at ~2.5 MiB: buffered emits
// only the notice (or nothing under `-C1`); mapped prints both matches with no notice.
let p_mix: Str = rt::path::join(&root, "pre_and_post_nul.bin");
let mut b_mix: Vec<u8> = Vec::with_capacity(2700000);
for _i in 0u64..1600 {
push_s(&mut b_mix, "normal filler line with some words 0123456789\n");
}
push_s(&mut b_mix, "PRE_NUL_ONLY_MATCH\n");
for _i in 0u64..600 {
push_s(&mut b_mix, "normal filler line with some words 0123456789\n");
}
push_s(&mut b_mix, "nonmatching_line_with_nul");
let nul_mix: u64 = b_mix.len() as u64;
b_mix.push(0);
push_s(&mut b_mix, "here\n");
for _i in 0u64..55000 {
push_s(&mut b_mix, "normal filler line with some words 0123456789\n");
}
push_s(&mut b_mix, "PRE_NUL_ONLY_MATCH_POST_FORBIDDEN\n");
match rt::sys::fs::write(&p_mix, &b_mix) { Ok(v) => v, Err(e) => break 'defer_102 Err(e.into()) };
sink.clear();
ctx = Ctx::new(0, 0);
let mut o_m: Options = match argv_opts(&[Str::lit("-j1"), Str::lit("-I"), Str::lit("-N"), Str::lit("PRE_NUL_ONLY_MATCH")]) { Ok(v) => v, Err(e) => break 'defer_102 Err(e.into()) };
let h_m: FileHit = match search_file(p_mix.as_bytes(), &o_m, &(match Engine::new(&o_m) { Ok(v) => v, Err(e) => break 'defer_102 Err(e.into()) }), false, PathOrigin::Explicit, &mut scratch, &mut sink, &mut ctx, SinkMode::Buffer) { Ok(v) => v, Err(e) => break 'defer_102 Err(e.into()) };
let out_m: Str = match bytes_to_str(&sink) { Ok(v) => v, Err(e) => break 'defer_102 Err(e.into()) };
// ripgrep's read buffer (`--no-mmap`, macOS, or a run that never settled `Auto`) holds the
// ~72 KiB match in the same 64 KiB read as the NUL, so only the notice prints (rg 14.1.0 and
// 16.0.0). A mapped file (Linux default) is text past 64 KiB: both matching lines print.
assert!(h_m.matched && h_m.matched_lines == 1);
assert_eq!(&*out_m, &*rt::text(&[&"binary file matches (found \"\\0\" byte around offset ", &nul_mix, &")\n"]));
sink.clear();
o_m.mmap = MmapMode::Always;
let h_mm: FileHit = match search_file(p_mix.as_bytes(), &o_m, &(match Engine::new(&o_m) { Ok(v) => v, Err(e) => break 'defer_102 Err(e.into()) }), false, PathOrigin::Explicit, &mut scratch, &mut sink, &mut ctx, SinkMode::Buffer) { Ok(v) => v, Err(e) => break 'defer_102 Err(e.into()) };
let out_mm: Str = match bytes_to_str(&sink) { Ok(v) => v, Err(e) => break 'defer_102 Err(e.into()) };
assert!(h_mm.matched && out_mm == "PRE_NUL_ONLY_MATCH\nPRE_NUL_ONLY_MATCH_POST_FORBIDDEN\n");
sink.clear();
let mut cm: Ctx = Ctx::new(1, 1);
let mut o_mc: Options = match argv_opts(&[Str::lit("-j1"), Str::lit("-I"), Str::lit("-N"), Str::lit("-C1"), Str::lit("PRE_NUL_ONLY_MATCH")]) { Ok(v) => v, Err(e) => break 'defer_102 Err(e.into()) };
let h_mc: FileHit = match search_file(p_mix.as_bytes(), &o_mc, &(match Engine::new(&o_mc) { Ok(v) => v, Err(e) => break 'defer_102 Err(e.into()) }), false, PathOrigin::Explicit, &mut scratch, &mut sink, &mut cm, SinkMode::Buffer) { Ok(v) => v, Err(e) => break 'defer_102 Err(e.into()) };
let out_mc: Str = match bytes_to_str(&sink) { Ok(v) => v, Err(e) => break 'defer_102 Err(e.into()) };
// Buffered (`--no-mmap` / unsettled `Auto`): the ~72 KiB match shares the 64 KiB read with
// the NUL, so `-C1` stops on its preceding context line with empty output (rg 16.0.0).
assert!(!h_mc.matched && out_mc.is_empty());
sink.clear();
let mut cm_m: Ctx = Ctx::new(1, 1);
o_mc.mmap = MmapMode::Always;
let h_mcm: FileHit = match search_file(p_mix.as_bytes(), &o_mc, &(match Engine::new(&o_mc) { Ok(v) => v, Err(e) => break 'defer_102 Err(e.into()) }), false, PathOrigin::Explicit, &mut scratch, &mut sink, &mut cm_m, SinkMode::Buffer) { Ok(v) => v, Err(e) => break 'defer_102 Err(e.into()) };
let out_mcm: Str = match bytes_to_str(&sink) { Ok(v) => v, Err(e) => break 'defer_102 Err(e.into()) };
assert!(h_mcm.matched && h_mcm.matched_lines == 2);
assert_eq!(&*out_mcm, "normal filler line with some words 0123456789\nPRE_NUL_ONLY_MATCH\nnormal filler line with some words 0123456789\n--\nnormal filler line with some words 0123456789\nPRE_NUL_ONLY_MATCH_POST_FORBIDDEN\n");
// (c) Dense (>4096) post-NUL matches in Chunk 1 after a non-matching NUL in Chunk 0 (chunked lazy_context, nul_abs < pos).
let p_dp: Str = rt::path::join(&root, "dense_post_nul.bin");
let mut b_dp: Vec<u8> = Vec::with_capacity(2500000);
for _i in 0u64..2200 {
push_s(&mut b_dp, "normal filler line with some words 0123456789\n");
}
push_s(&mut b_dp, "nonmatching_chunk0_nul");
b_dp.push(0);
push_s(&mut b_dp, "here\n");
for _i in 0u64..46600 {
push_s(&mut b_dp, "normal filler line with some words 0123456789\n");
}
for i in 0u64..4200 {
push_s(&mut b_dp, &rt::text(&[&"DENSE_POST_NUL_", &i, &"\n"]));
}
match rt::sys::fs::write(&p_dp, &b_dp) { Ok(v) => v, Err(e) => break 'defer_102 Err(e.into()) };
sink.clear();
let mut cdp: Ctx = Ctx::new(2, 1);
let o_dp: Options = match argv_opts(&[Str::lit("-j1"), Str::lit("-I"), Str::lit("-N"), Str::lit("-B2"), Str::lit("-A1"), Str::lit("DENSE_POST_NUL")]) { Ok(v) => v, Err(e) => break 'defer_102 Err(e.into()) };
let h_dp: FileHit = match search_file(p_dp.as_bytes(), &o_dp, &(match Engine::new(&o_dp) { Ok(v) => v, Err(e) => break 'defer_102 Err(e.into()) }), false, PathOrigin::Explicit, &mut scratch, &mut sink, &mut cdp, SinkMode::Buffer) { Ok(v) => v, Err(e) => break 'defer_102 Err(e.into()) };
// Same non-quiet `-B`/`-C` rule without `--mmap`: ripgrep stops at the read-buffer NUL
// without scanning past it, returning empty output and exit 1.
assert!(!h_dp.matched && sink.is_empty());
Ok(())
};
let _ = match 'try_112: {
match rt::sys::fs::remove_tree(&root) { Ok(v) => v, Err(e) => break 'try_112 Err(e) };
Ok(true)
} { Ok(v) => v, Err(IoError { .. }) => false, };
end_102__
}
});
}

/// Chunked `lazy_context` (> 4096 hits) must preserve cross-chunk `-B 2` lines
/// buffered at the end of Chunk 0 when Chunk 1 stops on a NUL byte after a clean match.
#[test]
fn audit_3_p1_4_2_huge_explicit_lazy_context_preserves_cross_chunk_b2_lines_on_chunk_nul_stop() {
rt::testing::check(|| {
{
let _layer_119 = rt::sys::SystemFs::provide();
let _layer_120 = rt::sys::SystemProcess::provide();

let root: Str = rt::os::temp_dir("/tmp", "b2_p14_2")?;
let end_115__ = 'defer_115: {
// Build Chunk 0 (~2 MiB = HUGE) with 4200 early hits (forcing chunked lazy_context),
// then clean filler lines ending right past 2 MiB with CTX_B2_CROSS + CTX_B1_CROSS, followed by
// Chunk 1 starting with a clean match BOUNDARY_X_HIT and then a NUL-bearing line.
let p_x: Str = rt::path::join(&root, "cross_chunk_b2_nul.bin");
let mut b_x: Vec<u8> = Vec::with_capacity(2250000);
for i in 0u64..4200 {
push_s(&mut b_x, &rt::text(&[&"BOUNDARY_X_HIT_", &i, &"\n"]));
}
while b_x.len() as u64 + 26 < HUGE {
push_s(&mut b_x, "normal filler line with some words 0123456789\n");
}
push_s(&mut b_x, "CTX_B2_CROSS\n");
// Push CTX_B1_CROSS across the HUGE byte boundary so Chunk 0 ends right after CTX_B1_CROSS\n.
push_s(&mut b_x, "CTX_B1_CROSS_PAD_TO_BOUNDARY_0123456789\n");
assert!(b_x.len() as u64 > HUGE);
push_s(&mut b_x, "BOUNDARY_X_HIT_FINAL\n");
push_s(&mut b_x, "after_boundary_nul");
let nul_x: u64 = b_x.len() as u64;
b_x.push(0);
push_s(&mut b_x, "tail\n");
match rt::sys::fs::write(&p_x, &b_x) { Ok(v) => v, Err(e) => break 'defer_115 Err(e.into()) };
let mut scratch: Bytes = Bytes::new();
let mut sink: Bytes = Bytes::new();
// Buffered (`--no-mmap` / unsettled `Auto`): `BOUNDARY_X_HIT_FINAL` shares the 64 KiB read
// block with the NUL, so only the 4200 earlier matches print before the notice.
let mut ctx_b: Ctx = Ctx::new(2, 1);
let o_xb: Options = match argv_opts(&[Str::lit("-j1"), Str::lit("-I"), Str::lit("-N"), Str::lit("-B2"), Str::lit("-A1"), Str::lit("BOUNDARY_X_HIT")]) { Ok(v) => v, Err(e) => break 'defer_115 Err(e.into()) };
let h_xb: FileHit = match search_file(p_x.as_bytes(), &o_xb, &(match Engine::new(&o_xb) { Ok(v) => v, Err(e) => break 'defer_115 Err(e.into()) }), false, PathOrigin::Explicit, &mut scratch, &mut sink, &mut ctx_b, SinkMode::Buffer) { Ok(v) => v, Err(e) => break 'defer_115 Err(e.into()) };
let out_xb: Str = match bytes_to_str(&sink) { Ok(v) => v, Err(e) => break 'defer_115 Err(e.into()) };
assert!(h_xb.matched && h_xb.matched_lines == 4200);
assert_eq!(find_nul_range(&sink, 0, sink.len() as u64), sink.len() as u64);
assert!(!out_xb.contains("BOUNDARY_X_HIT_FINAL"));
assert!(out_xb.ends_with(&*rt::text(&[&"binary file matches (found \"\\0\" byte around offset ", &nul_x, &")\n"])));
// Mapped (`--mmap`): prints through `BOUNDARY_X_HIT_FINAL` with its cross-chunk `-B2` lines.
sink.clear();
let mut ctx: Ctx = Ctx::new(2, 1);
let o_x: Options = match argv_opts(&[Str::lit("-j1"), Str::lit("-I"), Str::lit("-N"), Str::lit("--mmap"), Str::lit("-B2"), Str::lit("-A1"), Str::lit("BOUNDARY_X_HIT")]) { Ok(v) => v, Err(e) => break 'defer_115 Err(e.into()) };
let h_x: FileHit = match search_file(p_x.as_bytes(), &o_x, &(match Engine::new(&o_x) { Ok(v) => v, Err(e) => break 'defer_115 Err(e.into()) }), false, PathOrigin::Explicit, &mut scratch, &mut sink, &mut ctx, SinkMode::Buffer) { Ok(v) => v, Err(e) => break 'defer_115 Err(e.into()) };
let out_x: Str = match bytes_to_str(&sink) { Ok(v) => v, Err(e) => break 'defer_115 Err(e.into()) };
let want_tail: Str = rt::text(&[&"--\nCTX_B2_CROSS\nCTX_B1_CROSS_PAD_TO_BOUNDARY_0123456789\nBOUNDARY_X_HIT_FINAL\nbinary file matches (found \"\\0\" byte around offset ", &nul_x, &")\n"]);
assert!(h_x.matched && h_x.matched_lines == 4201);
assert_eq!(find_nul_range(&sink, 0, sink.len() as u64), sink.len() as u64);
assert!(out_x.ends_with(&*want_tail));
// Same with `-n` (exact line numbers preserved across chunk boundary).
sink.clear();
let mut ctx_n: Ctx = Ctx::new(2, 1);
let o_xn: Options = match argv_opts(&[Str::lit("-j1"), Str::lit("-I"), Str::lit("-n"), Str::lit("--mmap"), Str::lit("-B2"), Str::lit("-A1"), Str::lit("BOUNDARY_X_HIT")]) { Ok(v) => v, Err(e) => break 'defer_115 Err(e.into()) };
let h_xn: FileHit = match search_file(p_x.as_bytes(), &o_xn, &(match Engine::new(&o_xn) { Ok(v) => v, Err(e) => break 'defer_115 Err(e.into()) }), false, PathOrigin::Explicit, &mut scratch, &mut sink, &mut ctx_n, SinkMode::Buffer) { Ok(v) => v, Err(e) => break 'defer_115 Err(e.into()) };
let out_xn: Str = match bytes_to_str(&sink) { Ok(v) => v, Err(e) => break 'defer_115 Err(e.into()) };
let total_pre_lines: u64 = rt::bytes::count_byte(&(&b_x)[..nul_x as usize], NL);
let want_tail_n: Str = rt::text(&[&"--\n", &(total_pre_lines - 2), &"-CTX_B2_CROSS\n", &(total_pre_lines - 1), &"-CTX_B1_CROSS_PAD_TO_BOUNDARY_0123456789\n", &total_pre_lines, &":BOUNDARY_X_HIT_FINAL\nbinary file matches (found \"\\0\" byte around offset ", &nul_x, &")\n"]);
assert!(h_xn.matched && h_xn.matched_lines == 4201);
assert_eq!(find_nul_range(&sink, 0, sink.len() as u64), sink.len() as u64);
assert!(out_xn.ends_with(&*want_tail_n));
Ok(())
};
let _ = match 'try_118: {
match rt::sys::fs::remove_tree(&root) { Ok(v) => v, Err(e) => break 'try_118 Err(e) };
Ok(true)
} { Ok(v) => v, Err(IoError { .. }) => false, };
end_115__
}
});
}

/// Chunked `lazy_context` (> 4096 hits) must never erase valid pre-NUL matches
/// sitting in `ctx.ring` when the final line of the file contains a NUL byte (`-B2 -A1`).
#[test]
fn audit_3_p1_4_3_huge_explicit_lazy_context_preserves_pre_nul_eof_ring_match_on_nul_stop() {
rt::testing::check(|| {
{
let _layer_125 = rt::sys::SystemFs::provide();
let _layer_126 = rt::sys::SystemProcess::provide();

let root: Str = rt::os::temp_dir("/tmp", "b2_p14_3")?;
let end_121__ = 'defer_121: {
let p_e: Str = rt::path::join(&root, "eof_ring_nul.bin");
let mut b_e: Vec<u8> = Vec::with_capacity(2300000);
for _i in 0u64..46600 {
push_s(&mut b_e, "normal filler line with some words 0123456789\n");
}
for i in 0u64..4200 {
push_s(&mut b_e, &rt::text(&[&"DENSE_EOF_HIT_", &i, &"\n"]));
}
push_s(&mut b_e, "eof_gap_1\neof_gap_2\neof_gap_3\neof_gap_4\n");
push_s(&mut b_e, "DENSE_EOF_HIT_LAST\n");
push_s(&mut b_e, "after_eof_bad");
let nul_e: u64 = b_e.len() as u64;
b_e.push(0);
push_s(&mut b_e, "tail\n");
match rt::sys::fs::write(&p_e, &b_e) { Ok(v) => v, Err(e) => break 'defer_121 Err(e.into()) };
let mut scratch: Bytes = Bytes::new();
let mut sink: Bytes = Bytes::new();
// Buffered (`--no-mmap` / unsettled `Auto`): stops before the 64 KiB block holding the NUL.
let mut ctx_b: Ctx = Ctx::new(2, 1);
let o_eb: Options = match argv_opts(&[Str::lit("-j1"), Str::lit("-I"), Str::lit("-N"), Str::lit("-B2"), Str::lit("-A1"), Str::lit("DENSE_EOF_HIT")]) { Ok(v) => v, Err(e) => break 'defer_121 Err(e.into()) };
let h_eb: FileHit = match search_file(p_e.as_bytes(), &o_eb, &(match Engine::new(&o_eb) { Ok(v) => v, Err(e) => break 'defer_121 Err(e.into()) }), false, PathOrigin::Explicit, &mut scratch, &mut sink, &mut ctx_b, SinkMode::Buffer) { Ok(v) => v, Err(e) => break 'defer_121 Err(e.into()) };
let out_eb: Str = match bytes_to_str(&sink) { Ok(v) => v, Err(e) => break 'defer_121 Err(e.into()) };
assert!(h_eb.matched && h_eb.matched_lines > 0 && h_eb.matched_lines < 4201);
assert_eq!(find_nul_range(&sink, 0, sink.len() as u64), sink.len() as u64);
assert!(!out_eb.contains("DENSE_EOF_HIT_LAST"));
assert!(out_eb.ends_with(&*rt::text(&[&"binary file matches (found \"\\0\" byte around offset ", &nul_e, &")\n"])));
// Mapped (`--mmap`): preserves the pre-NUL EOF ring match before the notice.
sink.clear();
let mut ctx: Ctx = Ctx::new(2, 1);
let o_e: Options = match argv_opts(&[Str::lit("-j1"), Str::lit("-I"), Str::lit("-N"), Str::lit("--mmap"), Str::lit("-B2"), Str::lit("-A1"), Str::lit("DENSE_EOF_HIT")]) { Ok(v) => v, Err(e) => break 'defer_121 Err(e.into()) };
let h_e: FileHit = match search_file(p_e.as_bytes(), &o_e, &(match Engine::new(&o_e) { Ok(v) => v, Err(e) => break 'defer_121 Err(e.into()) }), false, PathOrigin::Explicit, &mut scratch, &mut sink, &mut ctx, SinkMode::Buffer) { Ok(v) => v, Err(e) => break 'defer_121 Err(e.into()) };
let out_e: Str = match bytes_to_str(&sink) { Ok(v) => v, Err(e) => break 'defer_121 Err(e.into()) };
let want_tail: Str = rt::text(&[&"DENSE_EOF_HIT_4199\neof_gap_1\n--\neof_gap_3\neof_gap_4\nDENSE_EOF_HIT_LAST\nbinary file matches (found \"\\0\" byte around offset ", &nul_e, &")\n"]);
assert!(h_e.matched && h_e.matched_lines == 4201);
assert_eq!(find_nul_range(&sink, 0, sink.len() as u64), sink.len() as u64);
assert!(out_e.ends_with(&*want_tail));
Ok(())
};
let _ = match 'try_124: {
match rt::sys::fs::remove_tree(&root) { Ok(v) => v, Err(e) => break 'try_124 Err(e) };
Ok(true)
} { Ok(v) => v, Err(IoError { .. }) => false, };
end_121__
}
});
}

#[test]
fn p0_4_p0_5_binary_v_json_nul_to_nl_j4_sorted_binary_c_and_utf_16_nul() {
rt::testing::check(|| {
{
let _layer_130 = rt::tasks::deterministic();
let _layer_131 = rt::sys::SystemFs::provide();
let _layer_132 = FakePipe::provide();

let root: Str = rt::os::temp_dir("/tmp", "b2_bgrep_p045")?;
let end_127__ = 'defer_127: {
let mut scratch: Bytes = Bytes::new();
let mut sink: Bytes = Bytes::new();
let mut ctx: Ctx = Ctx::new(0, 0);
// binary -v treats NUL as line terminator (BinaryDetection::convert(0)).
let p_fb: Str = rt::path::join(&root, "foobar.bin");
let mut b_fb: Vec<u8> = text("foo");
b_fb.push(0);
push_s(&mut b_fb, "bar\n");
match rt::sys::fs::write(&p_fb, &b_fb) { Ok(v) => v, Err(e) => break 'defer_127 Err(e.into()) };
let ov1: Options = match argv_opts(&[Str::lit("-v"), Str::lit("foo")]) { Ok(v) => v, Err(e) => break 'defer_127 Err(e.into()) };
let hv1: FileHit = match search_file(p_fb.as_bytes(), &ov1, &(match Engine::new(&ov1) { Ok(v) => v, Err(e) => break 'defer_127 Err(e.into()) }), false, PathOrigin::Explicit, &mut scratch, &mut sink, &mut ctx, SinkMode::Buffer) { Ok(v) => v, Err(e) => break 'defer_127 Err(e.into()) };
assert!(hv1.matched && rt::text::contains(&(match bytes_to_str(&sink) { Ok(v) => v, Err(e) => break 'defer_127 Err(e.into()) }), "binary file matches"));
let p_ff: Str = rt::path::join(&root, "foofoo.bin");
let mut b_ff: Vec<u8> = text("foo");
b_ff.push(0);
push_s(&mut b_ff, "foo\n");
match rt::sys::fs::write(&p_ff, &b_ff) { Ok(v) => v, Err(e) => break 'defer_127 Err(e.into()) };
sink.clear();
let ov2: Options = match argv_opts(&[Str::lit("-v"), Str::lit("^foo$")]) { Ok(v) => v, Err(e) => break 'defer_127 Err(e.into()) };
let hv2: FileHit = match search_file(p_ff.as_bytes(), &ov2, &(match Engine::new(&ov2) { Ok(v) => v, Err(e) => break 'defer_127 Err(e.into()) }), false, PathOrigin::Explicit, &mut scratch, &mut sink, &mut ctx, SinkMode::Buffer) { Ok(v) => v, Err(e) => break 'defer_127 Err(e.into()) };
assert!(!hv2.matched && sink.is_empty());
// --json keeps NUL as line content (only `\n` breaks a line, rg 16 parity).
let p_jn: Str = rt::path::join(&root, "json_nul.bin");
let mut b_jn: Vec<u8> = text("before needle");
b_jn.push(0);
push_s(&mut b_jn, "after\n");
match rt::sys::fs::write(&p_jn, &b_jn) { Ok(v) => v, Err(e) => break 'defer_127 Err(e.into()) };
sink.clear();
let oj1: Options = match argv_opts(&[Str::lit("--json"), Str::lit("needle")]) { Ok(v) => v, Err(e) => break 'defer_127 Err(e.into()) };
let hj1: FileHit = match search_file(p_jn.as_bytes(), &oj1, &(match Engine::new(&oj1) { Ok(v) => v, Err(e) => break 'defer_127 Err(e.into()) }), false, PathOrigin::Explicit, &mut scratch, &mut sink, &mut ctx, SinkMode::Buffer) { Ok(v) => v, Err(e) => break 'defer_127 Err(e.into()) };
let out_j1: Str = match bytes_to_str(&sink) { Ok(v) => v, Err(e) => break 'defer_127 Err(e.into()) };
assert!(hj1.matched && hj1.matched_lines == 1 && out_j1.contains("\\u0000"));
assert!(out_j1.contains("\"text\":\"before needle\\u0000after\\n\"") && out_j1.contains("\"binary_offset\":13"));
sink.clear();
let oj2: Options = match argv_opts(&[Str::lit("--json"), Str::lit("^after$")]) { Ok(v) => v, Err(e) => break 'defer_127 Err(e.into()) };
let hj2: FileHit = match search_file(p_jn.as_bytes(), &oj2, &(match Engine::new(&oj2) { Ok(v) => v, Err(e) => break 'defer_127 Err(e.into()) }), false, PathOrigin::Explicit, &mut scratch, &mut sink, &mut ctx, SinkMode::Buffer) { Ok(v) => v, Err(e) => break 'defer_127 Err(e.into()) };
let out_j2: Str = match bytes_to_str(&sink) { Ok(v) => v, Err(e) => break 'defer_127 Err(e.into()) };
assert!(!hj2.matched && out_j2.is_empty());
// -j1 vs -j4 sorted walk on >= 2 MiB walked binary file with --binary -c and
// --binary --json.
let wdir: Str = rt::path::join(&root, "walk_huge_bin");
match rt::sys::fs::make_dir_all(&wdir) { Ok(v) => v, Err(e) => break 'defer_127 Err(e.into()) };
let mut hb: Vec<u8> = Vec::with_capacity(2200000);
for _i in 0u64..46600 {
push_s(&mut hb, "normal filler line with some words 0123456789\n");
}
push_s(&mut hb, "pre");
hb.push(0);
push_s(&mut hb, "AFTER_NUL\n");
match rt::sys::fs::write(&rt::path::join(&wdir, "big.bin"), &hb) { Ok(v) => v, Err(e) => break 'defer_127 Err(e.into()) };
// Only `\n` breaks a line: the NUL stays inside the record, so `^pre$` never matches and
// `AFTER_NUL` matches the whole 46 601st line with exact JSON line number and offset.
let (mc1, ec1, _, oc1) = match run_par_dir(&wdir, &(match argv_opts(&[Str::lit("--binary"), Str::lit("-c"), Str::lit("^pre$")]) { Ok(v) => v, Err(e) => break 'defer_127 Err(e.into()) }), false, 1) { Ok(v) => v, Err(e) => break 'defer_127 Err(e.into()) };
let (mc4, ec4, _, oc4) = match run_par_dir(&wdir, &(match argv_opts(&[Str::lit("--binary"), Str::lit("-c"), Str::lit("^pre$")]) { Ok(v) => v, Err(e) => break 'defer_127 Err(e.into()) }), false, 4) { Ok(v) => v, Err(e) => break 'defer_127 Err(e.into()) };
assert!(!mc1 && !ec1 && !mc4 && !ec4 && oc1 == oc4 && oc1.is_empty());
let (mj1, ej1, _, oj1) = match run_par_dir(&wdir, &(match argv_opts(&[Str::lit("--binary"), Str::lit("--json"), Str::lit("AFTER_NUL")]) { Ok(v) => v, Err(e) => break 'defer_127 Err(e.into()) }), false, 1) { Ok(v) => v, Err(e) => break 'defer_127 Err(e.into()) };
let (mj4, ej4, _, oj4) = match run_par_dir(&wdir, &(match argv_opts(&[Str::lit("--binary"), Str::lit("--json"), Str::lit("AFTER_NUL")]) { Ok(v) => v, Err(e) => break 'defer_127 Err(e.into()) }), false, 4) { Ok(v) => v, Err(e) => break 'defer_127 Err(e.into()) };
assert!(mj1 && !ej1 && mj4 && !ej4 && (match strip_json_elapsed(&oj1) { Ok(v) => v, Err(e) => break 'defer_127 Err(e.into()) }) == (match strip_json_elapsed(&oj4) { Ok(v) => v, Err(e) => break 'defer_127 Err(e.into()) }));
assert!(oj4.contains("\"line_number\":46601"));
assert!(oj4.contains("\"text\":\"pre\\u0000AFTER_NUL\\n\""));
assert!(oj4.contains("\"binary_offset\":2143603"));
// UTF-16LE file containing U+0000 converts NUL to NL under -c and --json.
let p_u16: Str = rt::path::join(&root, "u16_nul.bin");
let mut u16b: Vec<u8> = vec![0xFF, 0xFE];
let u16_s: Str = Str::lit("pre\0AFTER_U16\n");
for i in 0..u16_s.len() as u64 {
u16b.push(u16_s.as_bytes()[i as usize]);
u16b.push(0);
}
match rt::sys::fs::write(&p_u16, &u16b) { Ok(v) => v, Err(e) => break 'defer_127 Err(e.into()) };
sink.clear();
let ou1: Options = match argv_opts(&[Str::lit("--json"), Str::lit("^AFTER_U16$")]) { Ok(v) => v, Err(e) => break 'defer_127 Err(e.into()) };
let hu1: FileHit = match search_file(p_u16.as_bytes(), &ou1, &(match Engine::new(&ou1) { Ok(v) => v, Err(e) => break 'defer_127 Err(e.into()) }), false, PathOrigin::Explicit, &mut scratch, &mut sink, &mut ctx, SinkMode::Buffer) { Ok(v) => v, Err(e) => break 'defer_127 Err(e.into()) };
let out_u1: Str = match bytes_to_str(&sink) { Ok(v) => v, Err(e) => break 'defer_127 Err(e.into()) };
assert!(hu1.matched && hu1.matched_lines == 1 && !out_u1.contains("\\u0000"));
assert!(out_u1.contains("\"text\":\"AFTER_U16\\n\""));
Ok(())
};
t_cleanup(&root);
end_127__
}
});
}

#[test]
fn p1_4_p1_5_huge_j1_lazy_trailing_nul_notice_and_huge_stats_bytes_printed_c_stats_matches() {
rt::testing::check(|| {
{
let _layer_136 = rt::tasks::deterministic();
let _layer_137 = rt::sys::SystemFs::provide();
let _layer_138 = FakePipe::provide();

let root: Str = rt::os::temp_dir("/tmp", "b2_bgrep_p145")?;
let end_133__ = 'defer_133: {
// >= 2 MiB explicit file with early match and trailing NUL at ~2.5 MiB.
let p_tn: Str = rt::path::join(&root, "trailing_nul.bin");
let mut b_tn: Vec<u8> = Vec::with_capacity(2700000);
push_s(&mut b_tn, "before_early\nEARLY_HIT\nafter_early\n");
for _i in 0u64..56000 {
push_s(&mut b_tn, "normal filler line with some words 0123456789\n");
}
let nul_pos: u64 = b_tn.len() as u64;
b_tn.push(0);
push_s(&mut b_tn, "tail_after_nul\n");
match rt::sys::fs::write(&p_tn, &b_tn) { Ok(v) => v, Err(e) => break 'defer_133 Err(e.into()) };
let mut scratch: Bytes = Bytes::new();
let mut sink: Bytes = Bytes::new();
let mut ctx: Ctx = Ctx::new(0, 0);
let od: Options = match argv_opts(&[Str::lit("-j1"), Str::lit("-I"), Str::lit("-N"), Str::lit("EARLY_HIT")]) { Ok(v) => v, Err(e) => break 'defer_133 Err(e.into()) };
let hd: FileHit = match search_file(p_tn.as_bytes(), &od, &(match Engine::new(&od) { Ok(v) => v, Err(e) => break 'defer_133 Err(e.into()) }), false, PathOrigin::Explicit, &mut scratch, &mut sink, &mut ctx, SinkMode::Buffer) { Ok(v) => v, Err(e) => break 'defer_133 Err(e.into()) };
let out_d: Str = match bytes_to_str(&sink) { Ok(v) => v, Err(e) => break 'defer_133 Err(e.into()) };
assert!(hd.matched && out_d.contains("EARLY_HIT\n"));
assert!(out_d.contains(&*rt::text(&[&"binary file matches (found \"\\0\" byte around offset ", &nul_pos, &")"])));
sink.clear();
let mut cc: Ctx = Ctx::new(1, 1);
let oc: Options = match argv_opts(&[Str::lit("-j1"), Str::lit("-I"), Str::lit("-N"), Str::lit("-C"), Str::lit("1"), Str::lit("EARLY_HIT")]) { Ok(v) => v, Err(e) => break 'defer_133 Err(e.into()) };
let hc: FileHit = match search_file(p_tn.as_bytes(), &oc, &(match Engine::new(&oc) { Ok(v) => v, Err(e) => break 'defer_133 Err(e.into()) }), false, PathOrigin::Explicit, &mut scratch, &mut sink, &mut cc, SinkMode::Buffer) { Ok(v) => v, Err(e) => break 'defer_133 Err(e.into()) };
let out_c: Str = match bytes_to_str(&sink) { Ok(v) => v, Err(e) => break 'defer_133 Err(e.into()) };
assert!(hc.matched && out_c.contains("before_early\nEARLY_HIT\nafter_early\n"));
assert!(out_c.contains(&*rt::text(&[&"binary file matches (found \"\\0\" byte around offset ", &nul_pos, &")"])));
// >= 2 MiB text file with -j4 --stats -N (pread_par pre_rendered) reports exact
// bytes_printed, and -j1 -c --stats reports exact submatch count (not 0).
let p_st: Str = rt::path::join(&root, "huge_stats.txt");
let mut b_st: Vec<u8> = Vec::with_capacity(2400000);
for _i in 0u64..50000 {
push_s(&mut b_st, "NEEDLE middle NEEDLE padding 0123456789abcdef\n");
}
match rt::sys::fs::write(&p_st, &b_st) { Ok(v) => v, Err(e) => break 'defer_133 Err(e.into()) };
sink.clear();
ctx = Ctx::new(0, 0);
let os4: Options = match argv_opts(&[Str::lit("-j4"), Str::lit("-I"), Str::lit("-N"), Str::lit("--stats"), Str::lit("NEEDLE")]) { Ok(v) => v, Err(e) => break 'defer_133 Err(e.into()) };
let hs4: FileHit = match search_file(p_st.as_bytes(), &os4, &(match Engine::new(&os4) { Ok(v) => v, Err(e) => break 'defer_133 Err(e.into()) }), false, PathOrigin::Explicit, &mut scratch, &mut sink, &mut ctx, SinkMode::Buffer) { Ok(v) => v, Err(e) => break 'defer_133 Err(e.into()) };
assert!(hs4.matched && hs4.matched_lines == 50000 && hs4.matches == 100000);
assert!(hs4.bytes_printed == sink.len() as u64 && hs4.bytes_printed > 0);
sink.clear();
ctx = Ctx::new(0, 0);
let osc1: Options = match argv_opts(&[Str::lit("-j1"), Str::lit("-I"), Str::lit("-c"), Str::lit("--stats"), Str::lit("NEEDLE")]) { Ok(v) => v, Err(e) => break 'defer_133 Err(e.into()) };
let hsc1: FileHit = match search_file(p_st.as_bytes(), &osc1, &(match Engine::new(&osc1) { Ok(v) => v, Err(e) => break 'defer_133 Err(e.into()) }), false, PathOrigin::Explicit, &mut scratch, &mut sink, &mut ctx, SinkMode::Buffer) { Ok(v) => v, Err(e) => break 'defer_133 Err(e.into()) };
assert!(hsc1.matched && hsc1.matched_lines == 50000 && hsc1.matches == 100000);
assert_eq!(&*(match bytes_to_str(&sink) { Ok(v) => v, Err(e) => break 'defer_133 Err(e.into()) }), "50000\n");
Ok(())
};
t_cleanup(&root);
end_133__
}
});
}

#[test]
fn w1b_parity_literals_p_ucp_escapes_json_order_passthru_m_c_colors_stats_binary_and_u_o_n() {
rt::testing::check(|| {
// 1. Unescaped `}` / `]` literals vs invalid `{...}` refusal, and `\<` / `\>` word boundaries.
assert_eq!(&*whole_out("fn f() { ok }\n", &argv_opts(&[Str::lit("-I"), Str::lit("-N"), Str::lit("}")])?)?, "fn f() { ok }\n");
assert_eq!(&*whole_out("arr[0] = 1\n", &argv_opts(&[Str::lit("-I"), Str::lit("-N"), Str::lit("]")])?)?, "arr[0] = 1\n");
assert!(Engine::new(&argv_opts(&[Str::lit("{a}")])?).is_err());
assert_eq!(&*whole_out("xfoo foo_bar\n", &argv_opts(&[Str::lit("-I"), Str::lit("-N"), Str::lit("-o"), Str::lit("\\<foo")])?)?, "foo\n");
assert_eq!(&*whole_out("foo_bar xfoo!\n", &argv_opts(&[Str::lit("-I"), Str::lit("-N"), Str::lit("-o"), Str::lit("foo\\>")])?)?, "foo\n");
// 2. `-P` Unicode POSIX classes and PCRE2 constructs (`\Q...\E`, `\h`, `\v`, `\R`, `\X`, `\G`, `(?|...)`, `\p{Emoji}`).
assert_eq!(&*whole_out("123 café\n", &argv_opts(&[Str::lit("-I"), Str::lit("-N"), Str::lit("-P"), Str::lit("-o"), Str::lit("[[:alpha:]]+")])?)?, "café\n");
assert_eq!(&*whole_out("a+b\n", &argv_opts(&[Str::lit("-I"), Str::lit("-N"), Str::lit("-P"), Str::lit("\\Qa+b\\E")])?)?, "a+b\n");
assert_eq!(&*whole_out("a\tb\n", &argv_opts(&[Str::lit("-I"), Str::lit("-N"), Str::lit("-P"), Str::lit("-o"), Str::lit("\\h+")])?)?, "\t\n");
assert_eq!(&*whole_out("ab cd\n", &argv_opts(&[Str::lit("-I"), Str::lit("-N"), Str::lit("-P"), Str::lit("-o"), Str::lit("\\G\\w")])?)?, "a\nb\n");
assert_eq!(&*whole_out("a-a\nbc-b\nbc-c\n", &argv_opts(&[Str::lit("-I"), Str::lit("-N"), Str::lit("-P"), Str::lit("(?|(a)|(b)(c))-\\1")])?)?, "a-a\nbc-b\n");
assert_eq!(&*whole_out("hi 😀!\n", &argv_opts(&[Str::lit("-I"), Str::lit("-N"), Str::lit("-P"), Str::lit("-o"), Str::lit("\\p{Emoji}")])?)?, "😀\n");
assert!(Engine::new(&argv_opts(&[Str::lit("-P"), Str::lit("\\p{Letter}")])?).is_err());
// 3. `--json` vs output-mode CLI order precedence.
let o_jl: Options = argv_opts(&[Str::lit("--json"), Str::lit("-l"), Str::lit("foo")])?;
assert!(!o_jl.json && matches!(o_jl.mode, Mode::List));
let o_lj: Options = argv_opts(&[Str::lit("-l"), Str::lit("--json"), Str::lit("foo")])?;
assert!(o_lj.json && matches!(o_lj.mode, Mode::Lines));
let o_jc: Options = argv_opts(&[Str::lit("--json"), Str::lit("-c"), Str::lit("foo")])?;
assert!(!o_jc.json && matches!(o_jc.mode, Mode::Count));
let o_cj: Options = argv_opts(&[Str::lit("-c"), Str::lit("--json"), Str::lit("foo")])?;
assert!(o_cj.json && matches!(o_cj.mode, Mode::Lines));
// 4. `--passthru` vs `-A`/`-B`/`-C` CLI order and `--passthru -m N` context tail.
let o_pt_a: Options = argv_opts(&[Str::lit("-I"), Str::lit("--passthru"), Str::lit("-A"), Str::lit("1"), Str::lit("HIT")])?;
assert!(!o_pt_a.passthru && o_pt_a.after == 1);
let o_a_pt: Options = argv_opts(&[Str::lit("-I"), Str::lit("-A"), Str::lit("1"), Str::lit("--passthru"), Str::lit("HIT")])?;
assert!(o_a_pt.passthru && o_a_pt.after == 0);
assert_eq!(&*whole_out("0\nHIT 1\n2\nHIT 2\n3\nHIT 3\n", &argv_opts(&[Str::lit("-I"), Str::lit("-n"), Str::lit("--passthru"), Str::lit("-m"), Str::lit("2"), Str::lit("HIT")])?)?, "1-0\n2:HIT 1\n3-2\n4:HIT 2\n5-3\n6-HIT 3\n");
// 5. `--colors` validation (even with `--color never`) and custom ANSI SGR rendering.
assert!(parse_argv(&[Str::lit("--colors"), Str::lit("bogus"), Str::lit("foo")]).is_err());
assert!(parse_argv(&[Str::lit("--color"), Str::lit("never"), Str::lit("--colors"), Str::lit("bogus"), Str::lit("foo")]).is_err());
assert!(parse_argv(&[Str::lit("--colors"), Str::lit("foo:bar:baz"), Str::lit("foo")]).is_err());
assert!(parse_argv(&[Str::lit("--colors"), Str::lit("match:fg:notacolor"), Str::lit("foo")]).is_err());
let o_blue: Options = argv_opts(&[Str::lit("--color"), Str::lit("always"), Str::lit("--colors"), Str::lit("path:fg:blue"), Str::lit("--colors"), Str::lit("match:none"), Str::lit("-H"), Str::lit("-N"), Str::lit("foo")])?;
assert_eq!(&*whole_out_color("foo bar\n", &o_blue, true)?, "\x1b[0m\x1b[34ma.txt\x1b[0m:foo bar\n");
// 6. `-U -o '\n'` suppresses empty newline-only segments while preserving non-empty segments.
assert_eq!(&*whole_out("foo\nbar\n", &argv_opts(&[Str::lit("-I"), Str::lit("-N"), Str::lit("-U"), Str::lit("-o"), Str::lit("\\n")])?)?, "");
assert_eq!(&*whole_out("bar\nfoo\n", &argv_opts(&[Str::lit("-I"), Str::lit("-n"), Str::lit("-U"), Str::lit("-o"), Str::lit("\\nfoo")])?)?, "2:foo\n");
Ok(())
});
}

#[test]
fn regression_262145_byte_utf_8_bom_walked_file_keeps_its_tail_no_196_kib_truncation() {
rt::testing::check(|| {
{
let _layer_142 = rt::tasks::deterministic();
let _layer_143 = rt::sys::SystemFs::provide();
let _layer_144 = rt::sys::SystemStdio::provide();

let root: Str = rt::os::temp_dir("/tmp", "b2_bgrep_bom_tail")?;
let end_139__ = 'defer_139: {
let sub: Str = rt::path::join(&root, "sub");
match rt::sys::fs::make_dir_all(&sub) { Ok(v) => v, Err(e) => break 'defer_139 Err(e.into()) };
let path: Str = rt::path::join(&sub, "bom.txt");
let mut b: Bytes = Bytes::with_capacity(280_000);
rt::push_byte(&mut b, 239);
rt::push_byte(&mut b, 187);
rt::push_byte(&mut b, 191);
let pad: Str = Str::lit("0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef\n");
while b.len() < 262_045 {
rt::push_bytes(&mut b, pad.as_bytes());
}
rt::push_bytes(&mut b, "NEEDLE_AT_TAIL".as_bytes());
while b.len() < 262_145 {
rt::push_byte(&mut b, 120);
}
assert_eq!(b.len() as u64, 262_145);
match rt::sys::fs::write(&path, &b) { Ok(v) => v, Err(e) => break 'defer_139 Err(e.into()) };
let opts: Options = match argv_opts(&[Str::lit("NEEDLE_AT_TAIL")]) { Ok(v) => v, Err(e) => break 'defer_139 Err(e.into()) };
let (m, _, _, out) = match run_par_dir(&root, &opts, false, 2) { Ok(v) => v, Err(e) => break 'defer_139 Err(e.into()) };
assert!(m);
assert!(out.contains("bom.txt"));
assert!(out.contains("NEEDLE_AT_TAIL"));
Ok(())
};
t_cleanup(&root);
end_139__
}
});
}

#[test]
fn top8_5_e_encoding_transcoding_latin1_iso_8859_1_iso_8859_1_windows_1252_cp1252_utf_16_le_be_utf_8_none_invalid() {
rt::testing::check(|| {
// Invalid encoding exits with Fault.Usage.
let bad_enc: bool = match 'try_145: {
let _ = match argv_opts(&[Str::lit("-E"), Str::lit("bogus-enc"), Str::lit("hello")]) { Ok(v) => v, Err(e) => break 'try_145 Err(e) };
Ok(false)
} { Ok(v) => v, Err(Fault::Usage(..)) => true, Err(Fault::Help | Fault::Version | Fault::TypeList) => false, };
assert!(bad_enc);
// Verify all accepted aliases parse cleanly (case-insensitive).
assert!(matches!(argv_opts(&[Str::lit("-E"), Str::lit("auto"), Str::lit("a")])?.encoding, Encoding::Auto));
assert!(matches!(argv_opts(&[Str::lit("-E"), Str::lit("none"), Str::lit("a")])?.encoding, Encoding::None));
assert!(matches!(argv_opts(&[Str::lit("-E"), Str::lit("UTF-8"), Str::lit("a")])?.encoding, Encoding::Utf8));
assert!(matches!(argv_opts(&[Str::lit("-E"), Str::lit("utf8"), Str::lit("a")])?.encoding, Encoding::Utf8));
assert!(matches!(argv_opts(&[Str::lit("-E"), Str::lit("utf-16"), Str::lit("a")])?.encoding, Encoding::Utf16));
assert!(matches!(argv_opts(&[Str::lit("-E"), Str::lit("UTF-16LE"), Str::lit("a")])?.encoding, Encoding::Utf16Le));
assert!(matches!(argv_opts(&[Str::lit("-E"), Str::lit("utf-16be"), Str::lit("a")])?.encoding, Encoding::Utf16Be));
assert!(matches!(argv_opts(&[Str::lit("-E"), Str::lit("latin1"), Str::lit("a")])?.encoding, Encoding::Latin1));
assert!(matches!(argv_opts(&[Str::lit("-E"), Str::lit("ISO-8859-1"), Str::lit("a")])?.encoding, Encoding::Latin1));
assert!(matches!(argv_opts(&[Str::lit("-E"), Str::lit("iso_8859_1"), Str::lit("a")])?.encoding, Encoding::Latin1));
assert!(matches!(argv_opts(&[Str::lit("-E"), Str::lit("windows-1252"), Str::lit("a")])?.encoding, Encoding::Windows1252));
assert!(matches!(argv_opts(&[Str::lit("-E"), Str::lit("cp1252"), Str::lit("a")])?.encoding, Encoding::Windows1252));
{
let _layer_147 = rt::tasks::deterministic();
let _layer_148 = rt::sys::SystemFs::provide();
let _layer_149 = FakePipe::provide();

let root: Str = rt::os::temp_dir("/tmp", "b2_bgrep_top8_enc")?;
let end_146__ = 'defer_146: {
// Latin-1: "caf\xe9\n"
let p_lat: Str = rt::path::join(&root, "lat.txt");
let lat_raw: Vec<u8> = vec![99, 97, 102, 0xE9, 10];
match rt::sys::fs::write(&p_lat, &lat_raw) { Ok(v) => v, Err(e) => break 'defer_146 Err(e.into()) };
// CP1252: "\x80 \x93hi\x94 \x96\n" -> "€ “hi” –\n"
let p_cp: Str = rt::path::join(&root, "cp.txt");
let cp_raw: Vec<u8> = vec![0x80, 32, 0x93, 104, 105, 0x94, 32, 0x96, 10];
match rt::sys::fs::write(&p_cp, &cp_raw) { Ok(v) => v, Err(e) => break 'defer_146 Err(e.into()) };
// UTF-16LE without BOM: "hi\n"
let p_u16l: Str = rt::path::join(&root, "u16l.txt");
let u16l_raw: Vec<u8> = vec![104, 0, 105, 0, 10, 0];
match rt::sys::fs::write(&p_u16l, &u16l_raw) { Ok(v) => v, Err(e) => break 'defer_146 Err(e.into()) };
// UTF-16BE without BOM: "hi\n"
let p_u16b: Str = rt::path::join(&root, "u16b.txt");
let u16b_raw: Vec<u8> = vec![0, 104, 0, 105, 0, 10];
match rt::sys::fs::write(&p_u16b, &u16b_raw) { Ok(v) => v, Err(e) => break 'defer_146 Err(e.into()) };
let mut scratch: Bytes = Bytes::new();
let mut sink: Bytes = Bytes::new();
let mut ctx: Ctx = Ctx::new(0, 0);
let mut o_lat: Options = match argv_opts(&[Str::lit("-E"), Str::lit("iso_8859_1"), Str::lit("café"), p_lat.clone()]) { Ok(v) => v, Err(e) => break 'defer_146 Err(e.into()) };
apply_output_defaults(&mut o_lat, OutputEnv { stdout_tty: false, single_file: true, sole_stdin: false });
let h_lat: FileHit = match search_file(p_lat.as_bytes(), &o_lat, &(match Engine::new(&o_lat) { Ok(v) => v, Err(e) => break 'defer_146 Err(e.into()) }), false, PathOrigin::Explicit, &mut scratch, &mut sink, &mut ctx, SinkMode::Buffer) { Ok(v) => v, Err(e) => break 'defer_146 Err(e.into()) };
assert!(h_lat.matched && rt::text::from_utf8_lossy(&sink) == "café\n");
sink.clear();
let mut o_cp: Options = match argv_opts(&[Str::lit("-E"), Str::lit("cp1252"), Str::lit("€ “hi” –"), p_cp.clone()]) { Ok(v) => v, Err(e) => break 'defer_146 Err(e.into()) };
apply_output_defaults(&mut o_cp, OutputEnv { stdout_tty: false, single_file: true, sole_stdin: false });
let h_cp: FileHit = match search_file(p_cp.as_bytes(), &o_cp, &(match Engine::new(&o_cp) { Ok(v) => v, Err(e) => break 'defer_146 Err(e.into()) }), false, PathOrigin::Explicit, &mut scratch, &mut sink, &mut ctx, SinkMode::Buffer) { Ok(v) => v, Err(e) => break 'defer_146 Err(e.into()) };
assert!(h_cp.matched && rt::text::from_utf8_lossy(&sink) == "€ “hi” –\n");
sink.clear();
let mut o_u16: Options = match argv_opts(&[Str::lit("-E"), Str::lit("utf-16"), Str::lit("hi"), p_u16l.clone()]) { Ok(v) => v, Err(e) => break 'defer_146 Err(e.into()) };
apply_output_defaults(&mut o_u16, OutputEnv { stdout_tty: false, single_file: true, sole_stdin: false });
let h_u16: FileHit = match search_file(p_u16l.as_bytes(), &o_u16, &(match Engine::new(&o_u16) { Ok(v) => v, Err(e) => break 'defer_146 Err(e.into()) }), false, PathOrigin::Explicit, &mut scratch, &mut sink, &mut ctx, SinkMode::Buffer) { Ok(v) => v, Err(e) => break 'defer_146 Err(e.into()) };
assert!(h_u16.matched && rt::text::from_utf8_lossy(&sink) == "hi\n");
sink.clear();
let mut o_u16b: Options = match argv_opts(&[Str::lit("-E"), Str::lit("utf-16be"), Str::lit("hi"), p_u16b.clone()]) { Ok(v) => v, Err(e) => break 'defer_146 Err(e.into()) };
apply_output_defaults(&mut o_u16b, OutputEnv { stdout_tty: false, single_file: true, sole_stdin: false });
let h_u16b: FileHit = match search_file(p_u16b.as_bytes(), &o_u16b, &(match Engine::new(&o_u16b) { Ok(v) => v, Err(e) => break 'defer_146 Err(e.into()) }), false, PathOrigin::Explicit, &mut scratch, &mut sink, &mut ctx, SinkMode::Buffer) { Ok(v) => v, Err(e) => break 'defer_146 Err(e.into()) };
assert!(h_u16b.matched && rt::text::from_utf8_lossy(&sink) == "hi\n");
Ok(())
};
t_cleanup(&root);
end_146__
}
});
}

// Two bgrep regression reports, pinned against
// `rg 14.1.0` on Linux x86-64. The EPIPE status is bgrep's own documented contract (the README
// says "2 on usage, regex, or I/O error"); the binary-file split is ripgrep's behaviour.
/// Writes `data` to `root/name` and answers the path.
pub(crate) fn pipe_bytes_file(root: &str, name: &str, data: &Vec<u8>) -> Result<Str, IoError> {
let p: Str = rt::path::join(root, name);
rt::sys::fs::write(&p, data)?;
Ok(p.clone())
}

/// `pre`, then `filler` bytes of `fill`, then one NUL, then `post`.
pub(crate) fn pipe_spread_file(root: &str, name: &str, pre: &str, filler: u64, fill: u8, post: &str) -> Result<Str, IoError> {
let mut v: Vec<u8> = pre.as_bytes().to_vec();
for _i in 0..filler {
v.push(fill);
}
v.push(0);
let tail: Vec<u8> = post.as_bytes().to_vec();
v.extend_from_slice(&tail);
pipe_bytes_file(root, name, &v)
}

#[test]
fn p1_an_explicit_binary_file_with_its_nul_past_the_first_block_reports_matches_and_the_notice() {
rt::testing::check(|| {
{
let _layer_152 = rt::tasks::deterministic();
let _layer_153 = rt::sys::SystemFs::provide();
let _layer_154 = rt::sys::SystemStdio::provide();

let root: Str = rt::os::temp_dir("/tmp", "b2_bgrep_p1_bin")?;
let end_151__ = 'defer_151: {
// The match sits in the first 64 KiB block, the NUL 70 KiB in: the block is searched, the
// scan stops at the NUL, and the notice names where. (rg 15.2 prints both, which is what
// bconform's matrix records; rg 14.1 prints only the match line.)
let late: Str = match pipe_spread_file(&root, "late.bin", "alpha\n", 70000, 121, "zzz\n") { Ok(v) => v, Err(e) => break 'defer_151 Err(e.into()) };
let (h_late, o_late) = match t_search(&late, &[Str::lit("alpha")], PathOrigin::Explicit) { Ok(v) => v, Err(e) => break 'defer_151 Err(e.into()) };
assert!(h_late.matched && h_late.matched_lines == 1);
assert!(o_late.contains("alpha"));
assert!(o_late.contains("binary file matches (found \"\\0\" byte around offset 70006)"));
// A NUL inside the first block is met before anything could be reported: the notice.
let early: Str = match pipe_spread_file(&root, "early.bin", "alpha\n", 0, 121, "zzz\n") { Ok(v) => v, Err(e) => break 'defer_151 Err(e.into()) };
let (h_early, o_early) = match t_search(&early, &[Str::lit("alpha")], PathOrigin::Explicit) { Ok(v) => v, Err(e) => break 'defer_151 Err(e.into()) };
assert!(h_early.matched);
assert!(o_early.contains("binary file matches (found \"\\0\" byte around offset 6)"));
assert!(!o_early.contains(":alpha"));
// A counted match is a count either way (both sides scan the prefix), and -l names the file.
let (h_c, o_c) = match t_search(&late, &[Str::lit("-c"), Str::lit("alpha")], PathOrigin::Explicit) { Ok(v) => v, Err(e) => break 'defer_151 Err(e.into()) };
assert!(h_c.matched && o_c.trim_ascii().ends_with(":1"));
let (h_l, o_l) = match t_search(&late, &[Str::lit("-l"), Str::lit("alpha")], PathOrigin::Explicit) { Ok(v) => v, Err(e) => break 'defer_151 Err(e.into()) };
assert!(h_l.matched && o_l.contains("late.bin"));
// A walked file keeps its pre-NUL match and says why it stopped, and a walked file whose
// only NUL is past the first block is reported the same way.
// A walked file says why it stopped instead of printing the explicit notice.
let (h_walk, o_walk) = match t_search(&late, &[Str::lit("alpha")], PathOrigin::Walked) { Ok(v) => v, Err(e) => break 'defer_151 Err(e.into()) };
assert!(h_walk.matched && o_walk.contains(":alpha"));
assert!(o_walk.contains("WARNING: stopped searching binary file after match"));
assert!(!o_walk.contains("binary file matches"));
Ok(())
};
t_cleanup(&root);
end_151__
}
});
}

#[test]
fn p1_a_nul_only_tail_past_the_first_block_still_stops_a_walked_file_after_its_match() {
rt::testing::check(|| {
{
let _layer_156 = rt::tasks::deterministic();
let _layer_157 = rt::sys::SystemFs::provide();
let _layer_158 = rt::sys::SystemStdio::provide();

let root: Str = rt::os::temp_dir("/tmp", "b2_bgrep_p1_tail")?;
let end_155__ = 'defer_155: {
// A long NUL run starting past the match's block: one scan for the run, a clean stop.
let p: Str = match pipe_spread_file(&root, "run.bin", "needle\n", 200000, 121, "tail\n") { Ok(v) => v, Err(e) => break 'defer_155 Err(e.into()) };
let (h, o) = match t_search(&p, &[Str::lit("needle")], PathOrigin::Walked) { Ok(v) => v, Err(e) => break 'defer_155 Err(e.into()) };
assert!(h.matched && o.contains(":needle"));
assert!(o.contains("byte around offset 200007"));
Ok(())
};
t_cleanup(&root);
end_155__
}
});
}

#[test]
fn v0_1_4_p0_5_walked_binary_files_search_only_lines_within_the_bom_peek_read() {
rt::testing::check(|| {
{
let _layer_160 = rt::tasks::deterministic();
let _layer_161 = rt::sys::SystemFs::provide();
let _layer_162 = rt::sys::SystemStdio::provide();

let root: Str = rt::os::temp_dir("/tmp", "b2_bgrep_v014_bin")?;
let end_159__ = 'defer_159: {
// 1. `BM\n\0xyz\n`: the complete line before the NUL matches (rg: path:BM + warning, rc=0).
let p_pre: Str = match t_binary(&root, "pre_nul.bin", "BM\n", 1, "xyz\n") { Ok(v) => v, Err(e) => break 'defer_159 Err(e.into()) };
let (h_pre, out_pre) = match t_search(&p_pre, &[Str::lit("BM")], PathOrigin::Walked) { Ok(v) => v, Err(e) => break 'defer_159 Err(e.into()) };
assert!(h_pre.matched && h_pre.matched_lines == 1);
assert!(out_pre.contains(":BM\n"));
assert!(out_pre.contains("WARNING: stopped searching binary file after match (found \"\\0\" byte around offset 3)"));
assert!(!out_pre.contains("xyz"));
// 2. `-l` reports the path, `-q` exits matched, and count modes keep skipping walked binaries.
let (h_l, out_l) = match t_search(&p_pre, &[Str::lit("-l"), Str::lit("BM")], PathOrigin::Walked) { Ok(v) => v, Err(e) => break 'defer_159 Err(e.into()) };
assert!(h_l.matched && out_l == rt::text(&[&p_pre, &"\n"]));
let (h_q, out_q) = match t_search(&p_pre, &[Str::lit("-q"), Str::lit("BM")], PathOrigin::Walked) { Ok(v) => v, Err(e) => break 'defer_159 Err(e.into()) };
assert!(h_q.matched && out_q.is_empty());
let (h_c, out_c) = match t_search(&p_pre, &[Str::lit("-c"), Str::lit("BM")], PathOrigin::Walked) { Ok(v) => v, Err(e) => break 'defer_159 Err(e.into()) };
assert!(!h_c.matched && out_c.is_empty());
let (h_cm, out_cm) = match t_search(&p_pre, &[Str::lit("--count-matches"), Str::lit("BM")], PathOrigin::Walked) { Ok(v) => v, Err(e) => break 'defer_159 Err(e.into()) };
assert!(!h_cm.matched && out_cm.is_empty());
// 3. `--json` reports the searched prefix (3 bytes) and the real binary offset.
let (h_j, out_j) = match t_search(&p_pre, &[Str::lit("--json"), Str::lit("BM")], PathOrigin::Walked) { Ok(v) => v, Err(e) => break 'defer_159 Err(e.into()) };
assert!(h_j.matched && h_j.matched_lines == 1 && h_j.matches == 1);
assert!(out_j.contains("\"bytes_searched\":3"));
assert!(out_j.contains("\"binary_offset\":3"));
assert!(out_j.contains("\"type\":\"match\""));
// 4. `BM\0xyz\n`: the NUL sits on the match's own line, so nothing before it is searched.
let p_same: Str = match t_binary(&root, "same_line.bin", "BM", 1, "xyz\n") { Ok(v) => v, Err(e) => break 'defer_159 Err(e.into()) };
let (h_same, out_same) = match t_search(&p_same, &[Str::lit("BM")], PathOrigin::Walked) { Ok(v) => v, Err(e) => break 'defer_159 Err(e.into()) };
assert!(!h_same.matched && out_same.is_empty());
let (h_same_j, out_same_j) = match t_search(&p_same, &[Str::lit("--json"), Str::lit("BM")], PathOrigin::Walked) { Ok(v) => v, Err(e) => break 'defer_159 Err(e.into()) };
assert!(!h_same_j.matched && !out_same_j.contains("\"type\":\"match\""));
// 5. `hello\nworld\n\0tail\n`: no line ends within BOM_PEEK (3 bytes), so ripgrep skips it.
let p_spans: Str = match t_binary(&root, "spans.bin", "hello\nworld\n", 1, "tail\n") { Ok(v) => v, Err(e) => break 'defer_159 Err(e.into()) };
let (h_world, out_world) = match t_search(&p_spans, &[Str::lit("world")], PathOrigin::Walked) { Ok(v) => v, Err(e) => break 'defer_159 Err(e.into()) };
assert!(!h_world.matched && out_world.is_empty());
let (h_tail, out_tail) = match t_search(&p_spans, &[Str::lit("tail")], PathOrigin::Walked) { Ok(v) => v, Err(e) => break 'defer_159 Err(e.into()) };
assert!(!h_tail.matched && out_tail.is_empty());
// 6. The plain.bmp head shape: a non-newline byte shares the NUL's line, so only line 1 counts.
let p_bmp: Str = match t_binary(&root, "plain.bmp", "BM\nx", 1, "yz\n") { Ok(v) => v, Err(e) => break 'defer_159 Err(e.into()) };
let (h_bmp, out_bmp) = match t_search(&p_bmp, &[Str::lit("BM")], PathOrigin::Walked) { Ok(v) => v, Err(e) => break 'defer_159 Err(e.into()) };
assert!(h_bmp.matched && out_bmp.contains(":BM\n"));
assert!(out_bmp.contains("byte around offset 4"));
// 7. Walked binary files stay skipped under `-v` (rg parity).
let (h_v, out_v) = match t_search(&p_pre, &[Str::lit("-v"), Str::lit("BM")], PathOrigin::Walked) { Ok(v) => v, Err(e) => break 'defer_159 Err(e.into()) };
assert!(!h_v.matched && out_v.is_empty());
Ok(())
};
t_cleanup(&root);
end_159__
}
});
}

#[test]
fn walked_binary_prefix_matches_ripgrep_3_byte_bom_peek_within_first_64_kib() {
rt::testing::check(|| {
{
let _layer_163 = rt::tasks::deterministic();
let _layer_164 = rt::sys::SystemEnv::provide();
let _layer_165 = rt::sys::SystemFs::provide();
let _layer_166 = rt::sys::SystemStdio::provide();

let tmp: TempDir = rt::TempDir::with_prefix("bgrep-walk-nul")?;
let mut tmp_scope = Scoped::new(tmp, rt::TempDir::close_quiet);
let tmp = &mut *tmp_scope;
let root: Str = tmp.path();
let pad_4k: Str = rt::text::repeat("filler line\n", 333);
let pad_20k: Str = rt::text::repeat("filler line\n", 1666);
let _a: Str = t_binary(&root, "nul_4k.bin", &rt::text(&[&"needle\n", &pad_4k]), 1, "tail\n")?;
let _b: Str = t_binary(&root, "nul_20k.bin", &rt::text(&[&"needle\n", &pad_20k]), 1, "tail\n")?;
let _c: Str = t_binary(&root, "head_20k.bin", &rt::text(&[&"BM\n", &pad_20k]), 1, "tail\n")?;
let _d: Str = t_binary(&root, "nul_at_2.bin", "q\n", 1, "bar\n")?;
let _e: Str = t_binary(&root, "nul_at_3.bin", "a\nb", 1, "xyz\n")?;
let _f: Str = t_binary(&root, "crlf_4.bin", "BM\r\n", 1, "xyz\n")?;
let _g: Str = t_binary(&root, "crlf_3.bin", "r\r\n", 1, "xyz\n")?;
rt::sys::fs::write(&rt::path::join(&root, "utf8_bom.bin"), &b"\xEF\xBB\xBFZX\n\x00xyz\n".to_vec())?;
let (m_plain, out_plain) = t_walk_hits(&root, &[Str::lit("needle")])?;
assert!(!m_plain && out_plain.is_empty());
let (m_list, out_list) = t_walk_hits(&root, &[Str::lit("-l"), Str::lit("needle")])?;
assert!(!m_list && out_list.is_empty());
// A line ending within the first 3 bytes is still found even when the NUL is past 8 KiB,
// while a 4-byte CRLF line (BM\r\n) and a second line before the NUL are skipped.
let (m_head, out_head) = t_walk_hits(&root, &[Str::lit("-l"), Str::lit("BM")])?;
assert!(m_head && out_head.contains("head_20k.bin") && !out_head.contains("crlf_4.bin"));
let (m_head_p, out_head_p) = t_walk_hits(&root, &[Str::lit("BM")])?;
assert!(m_head_p && out_head_p.contains("head_20k.bin") && !out_head_p.contains("crlf_4.bin"));
let (m_map, out_map) = t_walk_hits(&root, &[Str::lit("--mmap"), Str::lit("-l"), Str::lit("BM")])?;
assert!(!m_map && out_map.is_empty());
// A NUL inside the 3-byte peek (offset 2) skips the file; at offset 3, only line 1 matches.
let (m_n2, out_n2) = t_walk_hits(&root, &[Str::lit("-l"), Str::lit("q")])?;
assert!(!m_n2 && out_n2.is_empty());
let (m_n3a, out_n3a) = t_walk_hits(&root, &[Str::lit("-l"), Str::lit("^a$")])?;
assert!(m_n3a && out_n3a.contains("nul_at_3.bin"));
let (m_n3b, out_n3b) = t_walk_hits(&root, &[Str::lit("-l"), Str::lit("^b$")])?;
assert!(!m_n3b && out_n3b.is_empty());
let (m_cr3, out_cr3) = t_walk_hits(&root, &[Str::lit("--crlf"), Str::lit("-l"), Str::lit("^r$")])?;
assert!(m_cr3 && out_cr3.contains("crlf_3.bin"));
// A stripped UTF-8 BOM consumes the 3-byte peek, so the line after it is not searched.
let (m_bom_p, out_bom_p) = t_walk_hits(&root, &[Str::lit("ZX")])?;
assert!(!m_bom_p && out_bom_p.is_empty());
let (m_bom_l, out_bom_l) = t_walk_hits(&root, &[Str::lit("-l"), Str::lit("ZX")])?;
assert!(!m_bom_l && out_bom_l.is_empty());
Ok(())
}
});
}

#[test]
fn walked_binary_prefix_uses_the_decoded_bom_peek_with_explicit_encodings() {
rt::testing::check(|| {
{
let _layer_168 = rt::tasks::deterministic();
let _layer_169 = rt::sys::SystemEnv::provide();
let _layer_170 = rt::sys::SystemFs::provide();
let _layer_171 = rt::sys::SystemStdio::provide();

let tmp: TempDir = rt::TempDir::with_prefix("bgrep-encoded-peek")?;
let mut tmp_scope = Scoped::new(tmp, rt::TempDir::close_quiet);
let tmp = &mut *tmp_scope;
let root: Str = tmp.path();
rt::sys::fs::write(&rt::path::join(&root, "plain.bin"), &b"BM\n\x00tail\n".to_vec())?;
rt::sys::fs::write(&rt::path::join(&root, "bom.bin"), &b"\xEF\xBB\xBFBM\n\x00tail\n".to_vec())?;
for &enc in ["utf-8", "latin1"].iter() {
let (matched, out) = t_walk_hits(&root, &[Str::lit("-E"), rt::owned(&enc), Str::lit("BM")])?;
assert!(matched && out.contains("plain.bin:BM\n") && out.contains("offset 3"));
assert!(!out.contains("bom.bin"));
let (listed, names) = t_walk_hits(&root, &[Str::lit("-l"), Str::lit("-E"), rt::owned(&enc), Str::lit("BM")])?;
assert!(listed && names.contains("plain.bin") && !names.contains("bom.bin"));
}
// Three raw bytes can expand to four decoded bytes, including the newline or the NUL.
rt::sys::fs::write(&rt::path::join(&root, "expanded.bin"), &b"\xE9A\n\x00tail\n".to_vec())?;
rt::sys::fs::write(&rt::path::join(&root, "early.bin"), &b"\xE9\n\x00tail\n".to_vec())?;
let (found, lines) = t_walk_hits(&root, &[Str::lit("-E"), Str::lit("latin1"), Str::lit("é")])?;
assert!(found && lines.contains("expanded.bin:éA\n") && lines.contains("offset 4"));
assert!(!lines.contains("early.bin"));
Ok(())
}
});
}

#[test]
fn v0_1_4_p0_5_the_parallel_walker_reports_walked_binary_pre_nul_matches_and_l_paths() {
rt::testing::check(|| {
{
let _layer_173 = rt::tasks::deterministic();
let _layer_174 = rt::sys::SystemFs::provide();
let _layer_175 = rt::sys::SystemStdio::provide();

let root: Str = rt::os::temp_dir("/tmp", "b2_bgrep_v014_walk")?;
let end_172__ = 'defer_172: {
let _p: Str = match t_binary(&root, "pre.bin", "BM\n", 1, "xyz\n") { Ok(v) => v, Err(e) => break 'defer_172 Err(e.into()) };
let _q: Str = match t_binary(&root, "same.bin", "BM", 1, "xyz\n") { Ok(v) => v, Err(e) => break 'defer_172 Err(e.into()) };
let _t: Str = match t_binary(&root, "plain.txt", "no needle here\n", 0, "") { Ok(v) => v, Err(e) => break 'defer_172 Err(e.into()) };
let (m_plain, out_plain) = match t_walk_hits(&root, &[Str::lit("BM")]) { Ok(v) => v, Err(e) => break 'defer_172 Err(e.into()) };
assert!(m_plain && out_plain.contains("pre.bin:BM"));
assert!(out_plain.contains("WARNING: stopped searching binary file after match"));
assert!(!out_plain.contains("same.bin"));
let (m_list, out_list) = match t_walk_hits(&root, &[Str::lit("-l"), Str::lit("BM")]) { Ok(v) => v, Err(e) => break 'defer_172 Err(e.into()) };
assert!(m_list && out_list.contains("pre.bin"));
assert!(!out_list.contains("same.bin"));
let (m_json, out_json) = match t_walk_hits(&root, &[Str::lit("--json"), Str::lit("BM")]) { Ok(v) => v, Err(e) => break 'defer_172 Err(e.into()) };
assert!(m_json && out_json.contains("\"bytes_searched\":3"));
Ok(())
};
t_cleanup(&root);
end_172__
}
});
}

#[test]
fn v0_1_4_p1_11_2_an_early_nul_plus_a_long_nul_run_stops_at_the_match_chunk_not_the_file_end() {
rt::testing::check(|| {
{
let _layer_177 = rt::tasks::deterministic();
let _layer_178 = rt::sys::SystemFs::provide();
let _layer_179 = rt::sys::SystemStdio::provide();

let root: Str = rt::os::temp_dir("/tmp", "b2_bgrep_v014_perf")?;
let end_176__ = 'defer_176: {
// 768 KiB of NULs after the first NUL: the old per-byte `find_nul_range` loop made the
// binary-notice scan walk all of it (21x the match-chunk cost).
let p_tail: Str = match t_binary(&root, "tail.bin", "BM\n", 786433, "") { Ok(v) => v, Err(e) => break 'defer_176 Err(e.into()) };
let (h_tail, out_tail) = match t_search(&p_tail, &[Str::lit("BM")], PathOrigin::Explicit) { Ok(v) => v, Err(e) => break 'defer_176 Err(e.into()) };
assert!(h_tail.matched);
assert!(out_tail.contains("binary file matches (found \"\\0\" byte around offset 3)"));
assert!(h_tail.searched < 262144);
// A match only reachable past the NUL run is still found, and `-c` still counts past the NUL.
let p_late: Str = match t_binary(&root, "late.bin", "", 786433, "NEEDLE\n") { Ok(v) => v, Err(e) => break 'defer_176 Err(e.into()) };
let (h_late, out_late) = match t_search(&p_late, &[Str::lit("NEEDLE")], PathOrigin::Explicit) { Ok(v) => v, Err(e) => break 'defer_176 Err(e.into()) };
assert!(h_late.matched && out_late.contains("binary file matches"));
let (h_lc, out_lc) = match t_search(&p_late, &[Str::lit("-c"), Str::lit("NEEDLE")], PathOrigin::Explicit) { Ok(v) => v, Err(e) => break 'defer_176 Err(e.into()) };
assert!(h_lc.matched && h_lc.matched_lines == 1 && out_lc.ends_with(":1\n"));
let (h_cm, out_cm) = match t_search(&p_late, &[Str::lit("--count-matches"), Str::lit("NEEDLE")], PathOrigin::Explicit) { Ok(v) => v, Err(e) => break 'defer_176 Err(e.into()) };
assert!(h_cm.matched && h_cm.matches == 1 && out_cm.ends_with(":1\n"));
// `-a`/`--text` keeps searching the whole file as text.
let (h_a, out_a) = match t_search(&p_late, &[Str::lit("-a"), Str::lit("NEEDLE")], PathOrigin::Explicit) { Ok(v) => v, Err(e) => break 'defer_176 Err(e.into()) };
assert!(h_a.matched && out_a.contains("NEEDLE"));
// `-v` keeps the explicit binary notice, and `--json` keeps its binary offset + match record.
let (h_v, out_v) = match t_search(&p_late, &[Str::lit("-v"), Str::lit("NEEDLE")], PathOrigin::Explicit) { Ok(v) => v, Err(e) => break 'defer_176 Err(e.into()) };
assert!(h_v.matched && out_v.contains("binary file matches"));
let (h_j, out_j) = match t_search(&p_tail, &[Str::lit("--json"), Str::lit("BM")], PathOrigin::Explicit) { Ok(v) => v, Err(e) => break 'defer_176 Err(e.into()) };
assert!(h_j.matched && out_j.contains("\"binary_offset\":3"));
assert!(out_j.contains("\"type\":\"match\""));
Ok(())
};
t_cleanup(&root);
end_176__
}
});
}

#[test]
fn v0_1_5_r1_null_data_splits_records_on_nul_keeps_inner_newlines_and_never_flags_nul_binary() {
rt::testing::check(|| {
{
let _layer_181 = rt::tasks::deterministic();
let _layer_182 = rt::sys::SystemFs::provide();
let _layer_183 = rt::sys::SystemStdio::provide();

let root: Str = rt::os::temp_dir("/tmp", "b2_bgrep_v015_nd")?;
let end_180__ = 'defer_180: {
// `foo\nbar\0baz\0`: two records, the first holding a newline.
let p: Str = match t_binary_records(&root, "n.dat", "foo\nbar", 1, "baz", 1) { Ok(v) => v, Err(e) => break 'defer_180 Err(e.into()) };
// 1. `foo` prints its whole record, newline intact, terminated by NUL (rg: `foo\nbar\0`).
let (h_foo, out_foo) = match t_search(&p, &[Str::lit("--null-data"), Str::lit("-I"), Str::lit("foo")], PathOrigin::Explicit) { Ok(v) => v, Err(e) => break 'defer_180 Err(e.into()) };
assert!(h_foo.matched && h_foo.matched_lines == 1);
assert!(t_record(&out_foo, "foo\nbar"));
assert_eq!(out_foo.as_bytes()[out_foo.len() - 1], 0);
// 2. `^baz$` anchors at the record boundary the NUL makes (rg: `baz\0`).
let (h_baz, out_baz) = match t_search(&p, &[Str::lit("--null-data"), Str::lit("-I"), Str::lit("^baz$")], PathOrigin::Explicit) { Ok(v) => v, Err(e) => break 'defer_180 Err(e.into()) };
assert!(h_baz.matched && t_record(&out_baz, "baz"));
assert_eq!(out_baz.as_bytes()[out_baz.len() - 1], 0);
// 3. A record is one haystack: `^`/`$` anchor its edges only, never the newline inside
//    record one (rg 16: `^bar` and `foo$` do not match `foo\nbar\0`). `.` still refuses
//    the newline, and a pattern's literal newline matches across it.
let (h_bar, _out_bar) = match t_search(&p, &[Str::lit("--null-data"), Str::lit("-I"), Str::lit("^bar")], PathOrigin::Explicit) { Ok(v) => v, Err(e) => break 'defer_180 Err(e.into()) };
assert!(!h_bar.matched);
let (h_foobar, _out_foobar) = match t_search(&p, &[Str::lit("--null-data"), Str::lit("-I"), Str::lit("foo$")], PathOrigin::Explicit) { Ok(v) => v, Err(e) => break 'defer_180 Err(e.into()) };
assert!(!h_foobar.matched);
let (h_dot, out_dot) = match t_search(&p, &[Str::lit("--null-data"), Str::lit("-I"), Str::lit("foo.bar")], PathOrigin::Explicit) { Ok(v) => v, Err(e) => break 'defer_180 Err(e.into()) };
assert!(!h_dot.matched && out_dot.is_empty());
let (h_lit_nl, out_lit_nl) = match t_search(&p, &[Str::lit("--null-data"), Str::lit("-I"), Str::lit("foo\nbar")], PathOrigin::Explicit) { Ok(v) => v, Err(e) => break 'defer_180 Err(e.into()) };
assert!(h_lit_nl.matched && t_record(&out_lit_nl, "foo\nbar"));
let (h_sp, out_sp) = match t_search(&p, &[Str::lit("--null-data"), Str::lit("-I"), Str::lit("foo\\s+bar")], PathOrigin::Explicit) { Ok(v) => v, Err(e) => break 'defer_180 Err(e.into()) };
assert!(h_sp.matched && t_record(&out_sp, "foo\nbar"));
// 3b. `-0`'s filename separator stays NUL even though records end at NUL (rg:
//     `path\0foo\nbar\0`), so a filename is never confused with a record.
let (h_n0, out_n0) = match t_search(&p, &[Str::lit("--null-data"), Str::lit("-0"), Str::lit("-H"), Str::lit("foo")], PathOrigin::Explicit) { Ok(v) => v, Err(e) => break 'defer_180 Err(e.into()) };
assert!(h_n0.matched && out_n0.len() as u64 == p.len() as u64 + 1 + "foo\nbar".len() as u64 + 1);
assert!(out_n0.starts_with(&*p));
assert_eq!(out_n0.as_bytes()[p.len()], 0);
assert!(out_n0[p.len() + 1..out_n0.len()].starts_with("foo\nbar"));
assert_eq!(out_n0.as_bytes()[out_n0.len() - 1], 0);
// 4. `-l` and `-c` end with NUL instead of newline, and NUL is a record terminator, never a
//    binary marker.
let (h_l, out_l) = match t_search(&p, &[Str::lit("--null-data"), Str::lit("-l"), Str::lit("foo")], PathOrigin::Explicit) { Ok(v) => v, Err(e) => break 'defer_180 Err(e.into()) };
assert!(h_l.matched && out_l.len() as u64 == p.len() as u64 + 1);
assert!(out_l.starts_with(&*p));
assert_eq!(out_l.as_bytes()[out_l.len() - 1], 0);
let (h_c, out_c) = match t_search(&p, &[Str::lit("--null-data"), Str::lit("-I"), Str::lit("-c"), Str::lit("foo")], PathOrigin::Explicit) { Ok(v) => v, Err(e) => break 'defer_180 Err(e.into()) };
assert!(h_c.matched && t_record(&out_c, "1"));
assert_eq!(out_c.as_bytes()[out_c.len() - 1], 0);
assert!(!out_c.contains("binary"));
// 5. Context lines keep their own NUL terminators (`rg --null-data -n -A1`).
let p_ctx: Str = match t_binary_records(&root, "ctx.dat", "a", 1, "target", 1) { Ok(v) => v, Err(e) => break 'defer_180 Err(e.into()) };
let (h_ctx, out_ctx) = match t_search(&p_ctx, &[Str::lit("--null-data"), Str::lit("-I"), Str::lit("-n"), Str::lit("-A1"), Str::lit("target")], PathOrigin::Explicit) { Ok(v) => v, Err(e) => break 'defer_180 Err(e.into()) };
assert!(h_ctx.matched && t_record(&out_ctx, "2:target"));
assert_eq!(out_ctx.as_bytes()[out_ctx.len() - 1], 0);
// 6. A pattern's own newline stands for the record's newline: `x\ny` matches `x\ny\0`.
let p_nl: Str = match t_binary_records(&root, "nl.dat", "x\ny", 1, "", 0) { Ok(v) => v, Err(e) => break 'defer_180 Err(e.into()) };
let (h_nl, out_nl) = match t_search(&p_nl, &[Str::lit("--null-data"), Str::lit("-I"), Str::lit("x\ny")], PathOrigin::Explicit) { Ok(v) => v, Err(e) => break 'defer_180 Err(e.into()) };
assert!(h_nl.matched && t_record(&out_nl, "x\ny"));
assert_eq!(out_nl.as_bytes()[out_nl.len() - 1], 0);
// 7. The same file without `--null-data` is binary; with it, it is not.
let p_bin: Str = match t_binary_records(&root, "bin.dat", "hello", 1, "needle", 1) { Ok(v) => v, Err(e) => break 'defer_180 Err(e.into()) };
let (h_plain, out_plain) = match t_search(&p_bin, &[Str::lit("needle")], PathOrigin::Explicit) { Ok(v) => v, Err(e) => break 'defer_180 Err(e.into()) };
assert!(h_plain.matched && out_plain.contains("binary file matches"));
let (h_nd, out_nd) = match t_search(&p_bin, &[Str::lit("--null-data"), Str::lit("-I"), Str::lit("needle")], PathOrigin::Explicit) { Ok(v) => v, Err(e) => break 'defer_180 Err(e.into()) };
assert!(h_nd.matched && t_record(&out_nd, "needle"));
assert_eq!(out_nd.as_bytes()[out_nd.len() - 1], 0);
Ok(())
};
t_cleanup(&root);
end_180__
}
});
}

#[test]
fn v0_1_5_r1_null_data_also_governs_walked_files() {
rt::testing::check(|| {
{
let _layer_185 = rt::tasks::deterministic();
let _layer_186 = rt::sys::SystemFs::provide();
let _layer_187 = rt::sys::SystemStdio::provide();

let root: Str = rt::os::temp_dir("/tmp", "b2_bgrep_v015_nd_walk")?;
let end_184__ = 'defer_184: {
let p_w: Str = match t_binary_records(&root, "a.dat", "needle\nsecond", 1, "other", 1) { Ok(v) => v, Err(e) => break 'defer_184 Err(e.into()) };
let (m, out) = match t_walk_hits(&root, &[Str::lit("--null-data"), Str::lit("needle")]) { Ok(v) => v, Err(e) => break 'defer_184 Err(e.into()) };
assert!(m);
assert!(t_record(&out, &rt::text(&[&p_w, &":needle\nsecond"])));
assert_eq!(out.as_bytes()[out.len() - 1], 0);
Ok(())
};
t_cleanup(&root);
end_184__
}
});
}

#[test]
fn v0_1_5_r1_null_data_reads_a_walked_file_past_walked_whole_max_as_one_record() {
rt::testing::check(|| {
{
let _layer_189 = rt::tasks::deterministic();
let _layer_190 = rt::sys::SystemFs::provide();
let _layer_191 = rt::sys::SystemStdio::provide();

let root: Str = rt::os::temp_dir("/tmp", "b2_bgrep_v015_nd_big")?;
let end_188__ = 'defer_188: {
// One record larger than WALKED_WHOLE_MAX (256 KiB) that holds newlines and the match late:
// the newline-block streaming path would split it, so this pins the whole-record walk.
let pad: Str = flags_repeat("x", 300_000);
let rec: Str = rt::text(&[&"pad", &pad, &"\nneedle\nsecond"]);
let p: Str = match t_binary_records(&root, "big.dat", &rec, 1, "", 0) { Ok(v) => v, Err(e) => break 'defer_188 Err(e.into()) };
assert!(rec.len() > 262144);
let (m, out) = match t_walk_hits(&root, &[Str::lit("--null-data"), Str::lit("needle")]) { Ok(v) => v, Err(e) => break 'defer_188 Err(e.into()) };
assert!(m);
assert_eq!(out.len() as u64, p.len() as u64 + 1 + rec.len() as u64 + 1);
assert!(out.starts_with(&*rt::text(&[&p, &":"])));
assert!(out[p.len() + 1..out.len()].starts_with(&*rec));
assert_eq!(out.as_bytes()[out.len() - 1], 0);
Ok(())
};
t_cleanup(&root);
end_188__
}
});
}

#[test]
fn v0_1_5_r1_a_binary_are_last_flag_wins_and_the_ignore_flags_parse_into_opts() {
rt::testing::check(|| {
{
let _layer_193 = rt::tasks::deterministic();
let _layer_194 = rt::sys::SystemFs::provide();
let _layer_195 = rt::sys::SystemStdio::provide();

let root: Str = rt::os::temp_dir("/tmp", "b2_bgrep_v015_ab")?;
let end_192__ = 'defer_192: {
let o_ab: Options = match t_opts(&[Str::lit("-a"), Str::lit("--binary"), Str::lit("needle"), Str::lit("x")]) { Ok(v) => v, Err(e) => break 'defer_192 Err(e.into()) };
assert!(o_ab.binary && !o_ab.text);
let o_ba: Options = match t_opts(&[Str::lit("--binary"), Str::lit("-a"), Str::lit("needle"), Str::lit("x")]) { Ok(v) => v, Err(e) => break 'defer_192 Err(e.into()) };
assert!(o_ba.text && !o_ba.binary);
let o_uuu_a: Options = match t_opts(&[Str::lit("-uuu"), Str::lit("-a"), Str::lit("needle"), Str::lit("x")]) { Ok(v) => v, Err(e) => break 'defer_192 Err(e.into()) };
assert!(o_uuu_a.text && !o_uuu_a.binary);
let o_a_uuu: Options = match t_opts(&[Str::lit("-a"), Str::lit("-uuu"), Str::lit("needle"), Str::lit("x")]) { Ok(v) => v, Err(e) => break 'defer_192 Err(e.into()) };
assert!(o_a_uuu.binary && !o_a_uuu.text);
// Flag order decides between the notice and the raw text line.
let p: Str = match t_binary_records(&root, "bin.dat", "hello", 1, "needle", 1) { Ok(v) => v, Err(e) => break 'defer_192 Err(e.into()) };
let (h_ab, out_ab) = match t_search(&p, &[Str::lit("-a"), Str::lit("--binary"), Str::lit("needle")], PathOrigin::Explicit) { Ok(v) => v, Err(e) => break 'defer_192 Err(e.into()) };
assert!(h_ab.matched && out_ab.contains("binary file matches"));
let (h_ba, out_ba) = match t_search(&p, &[Str::lit("--binary"), Str::lit("-a"), Str::lit("needle")], PathOrigin::Explicit) { Ok(v) => v, Err(e) => break 'defer_192 Err(e.into()) };
assert!(h_ba.matched && out_ba.contains("needle"));
assert!(!out_ba.contains("binary file matches"));
// Lane 2's ignore hooks are parsed (each is one `walk.Options` line once that lane lands).
let o_ig: Options = match t_opts(&[Str::lit("--no-ignore-dot"), Str::lit("--no-ignore-global"), Str::lit("--no-ignore-exclude"), Str::lit("--no-ignore-files"), Str::lit("--ignore-file-case-insensitive"), Str::lit("--one-file-system"), Str::lit("--require-git"), Str::lit("x")]) { Ok(v) => v, Err(e) => break 'defer_192 Err(e.into()) };
assert!(o_ig.no_ignore_dot && o_ig.no_ignore_global && o_ig.no_ignore_exclude);
assert!(o_ig.no_ignore_files && o_ig.ignore_file_case_insensitive && o_ig.one_file_system);
assert!(!o_ig.no_require_git);
let o_nrg: Options = match t_opts(&[Str::lit("--require-git"), Str::lit("--no-require-git"), Str::lit("x")]) { Ok(v) => v, Err(e) => break 'defer_192 Err(e.into()) };
assert!(o_nrg.no_require_git);
Ok(())
};
t_cleanup(&root);
end_192__
}
});
}

#[test]
fn v0_1_5_r1_r3_null_data_starts_a_fresh_context_window_per_file_and_nul_ends_the_gap() {
rt::testing::check(|| {
{
let _layer_197 = rt::tasks::deterministic();
let _layer_198 = rt::sys::SystemFs::provide();
let _layer_199 = rt::sys::SystemStdio::provide();

let root: Str = rt::os::temp_dir("/tmp", "b2_bgrep_v015_nd_files")?;
let end_196__ = 'defer_196: {
let f1: Str = match t_binary_records(&root, "f1.dat", "a\nx", 1, "b ny", 1) { Ok(v) => v, Err(e) => break 'defer_196 Err(e.into()) };
let f2: Str = match t_binary_records(&root, "f2.dat", "c\nx", 1, "d\ny", 1) { Ok(v) => v, Err(e) => break 'defer_196 Err(e.into()) };
// Each file begins its own window: f1's `last_printed` must not swallow f2's `--` gap, and
// that gap is a record, so it ends with NUL instead of a stray newline.
let (m, out) = match flags_search_seq(&vec![f1.clone(), f2.clone()], &vec![Str::lit("--null-data"), Str::lit("-C"), Str::lit("1"), Str::lit("-I"), Str::lit("x")]) { Ok(v) => v, Err(e) => break 'defer_196 Err(e.into()) };
assert!(m);
assert_eq!(&*out, &*join_records(&[Str::lit("a\nx"), Str::lit("b ny"), Str::lit("--"), Str::lit("c\nx"), Str::lit("d\ny")], 0));
// The heading gap goes through `Format.term` too, so no newline appears between files.
let (mh, out_h) = match flags_search_seq(&vec![f1.clone(), f2.clone()], &vec![Str::lit("--null-data"), Str::lit("--heading"), Str::lit("-H"), Str::lit("x")]) { Ok(v) => v, Err(e) => break 'defer_196 Err(e.into()) };
assert!(mh);
assert_eq!(&*out_h, &*join_records(&[f1, Str::lit("a\nx"), Str::new(), f2, Str::lit("c\nx")], 0));
Ok(())
};
t_cleanup(&root);
end_196__
}
});
}

#[test]
fn v0_1_5_r1_r3_an_inter_file_gap_is_a_record_terminator_under_null_data() {
rt::testing::check(|| {
let o: Options = t_opts(&[Str::lit("--null-data"), Str::lit("-C"), Str::lit("1"), Str::lit("x")])?;
let mut b: Bytes = Bytes::new();
assert_eq!(push_group_sep_if_needed(&mut b, &o), 3);
assert!(b.len() == 3 && (&b)[0] == 45 && (&b)[1] == 45 && (&b)[2] == 0);
let oh: Options = t_opts(&[Str::lit("--null-data"), Str::lit("--heading"), Str::lit("x")])?;
b.clear();
assert!(push_group_sep_if_needed(&mut b, &oh) == 1 && (&b)[0] == 0);
// Without `--null-data` the same gap stays `--\n` / a blank `\n` line.
let o_n: Options = t_opts(&[Str::lit("-C"), Str::lit("1"), Str::lit("x")])?;
b.clear();
assert!(push_group_sep_if_needed(&mut b, &o_n) == 3 && (&b)[2] == NL);
Ok(())
});
}

#[test]
fn v0_1_5_r1_r3_no_unicode_reaches_pcre2_the_fold_needles_and_null_data_alike() {
rt::testing::check(|| {
{
let _layer_201 = rt::tasks::deterministic();
let _layer_202 = rt::sys::SystemFs::provide();
let _layer_203 = rt::sys::SystemStdio::provide();

let root: Str = rt::os::temp_dir("/tmp", "b2_bgrep_v015_uni2")?;
let end_200__ = 'defer_200: {
// `-P --no-unicode`: PCRE2's `\w` is ASCII, exactly as on the default engine.
let p_cafe: Str = match t_text(&root, "cafe.txt", "café\n") { Ok(v) => v, Err(e) => break 'defer_200 Err(e.into()) };
let (h_p, out_p) = match t_search(&p_cafe, &[Str::lit("-I"), Str::lit("-P"), Str::lit("--no-unicode"), Str::lit("-o"), Str::lit("\\w+")], PathOrigin::Explicit) { Ok(v) => v, Err(e) => break 'defer_200 Err(e.into()) };
assert!(h_p.matched && out_p == "caf\n");
// `--no-pcre2-unicode` (the deprecated alias) still turns Unicode folding off under `-P`,
// while the Unicode default keeps folding `ſ` to `s`.
let p_sk: Str = match t_text(&root, "sk.txt", "ſſ\n") { Ok(v) => v, Err(e) => break 'defer_200 Err(e.into()) };
let (h_alias, out_alias) = match t_search(&p_sk, &[Str::lit("-I"), Str::lit("-P"), Str::lit("--no-pcre2-unicode"), Str::lit("-i"), Str::lit("s+")], PathOrigin::Explicit) { Ok(v) => v, Err(e) => break 'defer_200 Err(e.into()) };
assert!(!h_alias.matched && out_alias.is_empty());
let (h_uni, out_uni) = match t_search(&p_sk, &[Str::lit("-I"), Str::lit("-P"), Str::lit("-i"), Str::lit("s+")], PathOrigin::Explicit) { Ok(v) => v, Err(e) => break 'defer_200 Err(e.into()) };
assert!(h_uni.matched && out_uni == "ſſ\n");
// `--null-data` + `-i -F`: no Unicode fold needle is built, so the ASCII `ss` never matches.
let p_nul: Str = match t_binary_records(&root, "sk.dat", "ſſ", 1, "", 0) { Ok(v) => v, Err(e) => break 'defer_200 Err(e.into()) };
let (h_nd, out_nd) = match t_search(&p_nul, &[Str::lit("--null-data"), Str::lit("--no-unicode"), Str::lit("-i"), Str::lit("-F"), Str::lit("ss")], PathOrigin::Explicit) { Ok(v) => v, Err(e) => break 'defer_200 Err(e.into()) };
assert!(!h_nd.matched && out_nd.is_empty());
let (h_ndu, out_ndu) = match t_search(&p_nul, &[Str::lit("--null-data"), Str::lit("-I"), Str::lit("-i"), Str::lit("-F"), Str::lit("ss")], PathOrigin::Explicit) { Ok(v) => v, Err(e) => break 'defer_200 Err(e.into()) };
assert!(h_ndu.matched && t_record(&out_ndu, "ſſ"));
Ok(())
};
t_cleanup(&root);
end_200__
}
});
}

#[test]
fn p3_null_data_anchors_the_whole_nul_record_not_its_inner_newlines() {
rt::testing::check(|| {
{
let _layer_205 = rt::tasks::deterministic();
let _layer_206 = rt::sys::SystemFs::provide();
let _layer_207 = rt::sys::SystemStdio::provide();

let root: Str = t_fresh("b2_bgrep_jf_nulrec")?;
let end_204__ = 'defer_204: {
let p: Str = t_host_join(&root, "n.dat");
let mut bytes: Vec<u8> = "aaa\nbbb".as_bytes().to_vec();
bytes.push(0);
match rt::sys::fs::write(&p, &bytes) { Ok(v) => v, Err(e) => break 'defer_204 Err(e.into()) };
// Record-inner newlines are ordinary bytes: ^/$ never see them.
let (h_b, _ob) = match config_search(&p, &vec![Str::lit("--null-data"), Str::lit("-I"), Str::lit("^bbb")], PathOrigin::Explicit) { Ok(v) => v, Err(e) => break 'defer_204 Err(e.into()) };
assert!(!h_b.matched);
let (h_a, _oa) = match config_search(&p, &vec![Str::lit("--null-data"), Str::lit("-I"), Str::lit("aaa$")], PathOrigin::Explicit) { Ok(v) => v, Err(e) => break 'defer_204 Err(e.into()) };
assert!(!h_a.matched);
let (h_x, _ox) = match config_search(&p, &vec![Str::lit("--null-data"), Str::lit("-I"), Str::lit("-x"), Str::lit("aaa")], PathOrigin::Explicit) { Ok(v) => v, Err(e) => break 'defer_204 Err(e.into()) };
assert!(!h_x.matched);
// Record edges are real: ^aaa, bbb$ and -x on the whole record all match.
let (h_s, out_s) = match config_search(&p, &vec![Str::lit("--null-data"), Str::lit("-I"), Str::lit("^aaa")], PathOrigin::Explicit) { Ok(v) => v, Err(e) => break 'defer_204 Err(e.into()) };
assert!(h_s.matched && t_record(&out_s, "aaa\nbbb"));
let (h_e, out_e) = match config_search(&p, &vec![Str::lit("--null-data"), Str::lit("-I"), Str::lit("bbb$")], PathOrigin::Explicit) { Ok(v) => v, Err(e) => break 'defer_204 Err(e.into()) };
assert!(h_e.matched && t_record(&out_e, "aaa\nbbb"));
let (h_w, out_w) = match config_search(&p, &vec![Str::lit("--null-data"), Str::lit("-I"), Str::lit("-x"), Str::lit("aaa\nbbb")], PathOrigin::Explicit) { Ok(v) => v, Err(e) => break 'defer_204 Err(e.into()) };
assert!(h_w.matched && t_record(&out_w, "aaa\nbbb"));
// -o spans stay inside the record, with record-edge anchors.
let (h_o, out_o) = match config_search(&p, &vec![Str::lit("--null-data"), Str::lit("-I"), Str::lit("-o"), Str::lit("-N"), Str::lit("bbb$")], PathOrigin::Explicit) { Ok(v) => v, Err(e) => break 'defer_204 Err(e.into()) };
assert!(h_o.matched && t_record(&out_o, "bbb"));
// An explicit -U still compiles the multi-line engine, so ^ sees the record's newline…
let (h_u, out_u) = match config_search(&p, &vec![Str::lit("--null-data"), Str::lit("-U"), Str::lit("-I"), Str::lit("^bbb")], PathOrigin::Explicit) { Ok(v) => v, Err(e) => break 'defer_204 Err(e.into()) };
assert!(h_u.matched && t_record(&out_u, "aaa\nbbb"));
// …and --multiline-dotall still lets . cross it, matching `rg --null-data -U`.
let (h_d, out_d) = match config_search(&p, &vec![Str::lit("--null-data"), Str::lit("-U"), Str::lit("--multiline-dotall"), Str::lit("-I"), Str::lit("aaa.bbb")], PathOrigin::Explicit) { Ok(v) => v, Err(e) => break 'defer_204 Err(e.into()) };
assert!(h_d.matched && t_record(&out_d, "aaa\nbbb"));
Ok(())
};
t_cleanup(&root);
end_204__
}
});
}

/// Writes `pre`, one NUL, then `post`, returning the path.
pub(crate) fn flags_bin(root: &str, name: &str, pre: &str, post: &str) -> Result<Str, IoError> {
t_binary(root, name, pre, 1, post)
}

pub(crate) fn flags_walk(root: &str, args: &[Str]) -> Result<(bool, Str, Totals), rt::OneOf3<Errno, Fault, heme_regex::Refused>> {
let opts: Options = t_opts(args).map_err(rt::OneOf3::B)?;
let mut totals: Totals = Totals { searches: 0, matched_files: 0, bytes: 0, lines: 0, matches: 0, bytes_printed: 0, elapsed_ns: 0 };
let mut sink: Bytes = Bytes::new();
let mut ctx: Ctx = Ctx::new(opts.before, opts.after);
let res: ParDirOutcome = par_search_dir(root.as_bytes(), RootPrefix::Keep, &None, &[], &opts, &Engine::new(&opts).map_err(rt::OneOf3::C)?, false, 2, SinkMode::Buffer, &mut totals, &mut sink, &mut ctx).map_err(rt::OneOf3::A)?;
Ok((res.matched, rt::text::from_utf8_lossy(&sink), totals))
}

/// A > 400 KiB deterministic line file: a match every 37th line, short enough to stay on the
/// whole-file (not HUGE) context path.
pub(crate) fn flags_big_file(root: &str) -> Result<Str, IoError> {
let p: Str = t_host_join(root, "big.txt");
let mut s: Str = Str::new();
let mut i: u64 = 0;
while s.len() < 430_000 {
if i % 37 == 0 {
s.push_str("MATCH ");
}
let mut j: u64 = 0;
while j < 48 {
s.push_str("x");
j = j + 1;
}
s.push_str("\n");
i = i + 1;
}
rt::sys::fs::write(&p, &s.as_bytes().to_vec())?;
Ok(p.clone())
}

#[test]
fn v0_1_5_v_reports_the_pre_nul_line_of_a_walked_binary_and_binary_and_v_json_keep_rg_parity() {
rt::testing::check(|| {
{
let _layer_211 = rt::tasks::deterministic();
let _layer_212 = rt::sys::SystemFs::provide();
let _layer_213 = rt::sys::SystemStdio::provide();

let root: Str = rt::os::temp_dir("/tmp", "b2_bgrep_v015_inv")?;
let end_210__ = 'defer_210: {
let p: Str = match flags_bin(&root, "p.bmp", "BM\n", "xyz\n") { Ok(v) => v, Err(e) => break 'defer_210 Err(e.into()) };
let (h_e, out_e) = match t_search(&p, &[Str::lit("-v"), Str::lit("needle")], PathOrigin::Explicit) { Ok(v) => v, Err(e) => break 'defer_210 Err(e.into()) };
assert!(h_e.matched);
assert!(out_e.contains("binary file matches"));
let (matched_w, out_w, _tm) = match flags_walk(&root, &[Str::lit("-v"), Str::lit("needle")]) { Ok(v) => v, Err(e) => break 'defer_210 Err(e.into()) };
assert!(matched_w);
assert!(out_w.contains(":BM\n"));
assert!(out_w.contains("WARNING: stopped searching binary file after match"));
assert!(!out_w.contains("xyz"));
let (h_b, out_b) = match t_search(&p, &[Str::lit("--binary"), Str::lit("-v"), Str::lit("needle")], PathOrigin::Explicit) { Ok(v) => v, Err(e) => break 'defer_210 Err(e.into()) };
assert!(h_b.matched && out_b.contains("binary file matches"));
let (h_j, out_j) = match t_search(&p, &[Str::lit("-v"), Str::lit("--json"), Str::lit("needle")], PathOrigin::Explicit) { Ok(v) => v, Err(e) => break 'defer_210 Err(e.into()) };
assert!(h_j.matched && h_j.matched_lines == 2);
assert_eq!(h_j.searched, 3);
assert!(out_j.contains("\"line_number\":1"));
assert!(out_j.contains("\"line_number\":2"));
assert!(out_j.contains("\\u0000xyz\\n"));
assert!(out_j.contains("\"bytes_searched\":3"));
Ok(())
};
t_cleanup(&root);
end_210__
}
});
}

#[test]
fn v0_1_5_stats_and_json_bytes_searched_count_the_pre_nul_prefix_of_an_abandoned_binary() {
rt::testing::check(|| {
{
let _layer_215 = rt::tasks::deterministic();
let _layer_216 = rt::sys::SystemFs::provide();
let _layer_217 = rt::sys::SystemStdio::provide();

let root: Str = rt::os::temp_dir("/tmp", "b2_bgrep_v015_stats")?;
let end_214__ = 'defer_214: {
let text: Str = t_host_join(&root, "t.txt");
match rt::sys::fs::write(&text, &"0123456789ab".as_bytes().to_vec()) { Ok(v) => v, Err(e) => break 'defer_214 Err(e.into()) };
let bin: Str = match flags_bin(&root, "p.bmp", "BM\n", "xyz\n") { Ok(v) => v, Err(e) => break 'defer_214 Err(e.into()) };
let (ht, _txt) = match t_search(&text, &[Str::lit("--stats"), Str::lit("zzz")], PathOrigin::Explicit) { Ok(v) => v, Err(e) => break 'defer_214 Err(e.into()) };
assert_eq!(ht.searched, 12);
let (hb, _bin) = match t_search(&bin, &[Str::lit("--stats"), Str::lit("zzz")], PathOrigin::Explicit) { Ok(v) => v, Err(e) => break 'defer_214 Err(e.into()) };
assert_eq!(hb.searched, 3);
let (hj, _jbin) = match t_search(&bin, &[Str::lit("--json"), Str::lit("zzz")], PathOrigin::Explicit) { Ok(v) => v, Err(e) => break 'defer_214 Err(e.into()) };
assert_eq!(hj.searched, 3);
// Walked: the abandoned binary still counts as searched with its 3-byte pre-NUL prefix,
// so `--stats` totals are 12 + 3 = 15 bytes over 2 files (rg's bin-stats-mix).
let (wm, wout, wt) = match flags_walk(&root, &[Str::lit("--stats"), Str::lit("zzz")]) { Ok(v) => v, Err(e) => break 'defer_214 Err(e.into()) };
assert!(!wm && wout.is_empty());
assert!(wt.searches == 2 && wt.bytes == 15 && wt.matched_files == 0);
// `-v --stats`: both pre-NUL text lines are inverted matches; the binary is still 3 bytes.
let (vm, vout, vt) = match flags_walk(&root, &[Str::lit("-v"), Str::lit("--stats"), Str::lit("zzz")]) { Ok(v) => v, Err(e) => break 'defer_214 Err(e.into()) };
assert!(vm && vout.contains(":BM\n"));
assert!(vt.searches == 2 && vt.bytes == 15 && vt.matched_files == 2);
// `-v --stats` on a pattern the prefix holds: only the text file inverts, 3 bytes searched.
let (pm, pout, pt) = match flags_walk(&root, &[Str::lit("-v"), Str::lit("--stats"), Str::lit("BM")]) { Ok(v) => v, Err(e) => break 'defer_214 Err(e.into()) };
assert!(pm && !pout.contains(":BM\n"));
assert!(pt.searches == 2 && pt.bytes == 15 && pt.matched_files == 1);
Ok(())
};
t_cleanup(&root);
end_214__
}
});
}

#[test]
fn v0_1_5_json_line_numbers_count_only_newlines_in_nul_bearing_files() {
rt::testing::check(|| {
{
let _layer_219 = rt::tasks::deterministic();
let _layer_220 = rt::sys::SystemFs::provide();
let _layer_221 = rt::sys::SystemStdio::provide();

let root: Str = rt::os::temp_dir("/tmp", "b2_bgrep_v015_nul")?;
let end_218__ = 'defer_218: {
let p: Str = t_host_join(&root, "n");
let mut v: Vec<u8> = "aa".as_bytes().to_vec();
v.push(0);
v.extend_from_slice(&"bb\ncc needle".as_bytes().to_vec());
v.push(0);
v.extend_from_slice(&"dd\nee needle\n".as_bytes().to_vec());
match rt::sys::fs::write(&p, &v) { Ok(v) => v, Err(e) => break 'defer_218 Err(e.into()) };
let (h, out) = match t_search(&p, &[Str::lit("--json"), Str::lit("needle")], PathOrigin::Explicit) { Ok(v) => v, Err(e) => break 'defer_218 Err(e.into()) };
assert!(h.matched && h.matched_lines == 2 && h.searched == 2);
assert!(out.contains("\"line_number\":2"));
assert!(out.contains("\"line_number\":3"));
assert!(!out.contains("\"line_number\":5"));
assert!(out.contains("cc needle\\u0000dd\\n"));
assert!(out.contains("\"bytes_searched\":2"));
Ok(())
};
t_cleanup(&root);
end_218__
}
});
}

#[test]
fn p1_7_files_prints_an_explicit_non_regular_operand_dev_null_and_a_fifo() {
rt::testing::check(|| {
{
let _layer_223 = rt::tasks::deterministic();
let _layer_224 = rt::sys::SystemFs::provide();
let _layer_225 = rt::sys::SystemProcess::provide();
let _layer_226 = W15Env::provide();
let _layer_227 = rt::sys::stdio::Capture::provide();
let _layer_228 = rt::sys::clock::Live::provide();

let present: bool = rt::sys::fs::exists("/dev/null")?;
assert!(present);
// `flush` writes fd 1 directly, so a test pins the exit status (`matched`, rc 0) and
// the walk-level contract; the printed path is `display_path(root)` under `push_path`.
let r_dev: RunResult = run_with_args(&[Str::lit("--no-config"), Str::lit("--files"), Str::lit("/dev/null")], &Vec::new())?;
assert!(r_dev.matched && !r_dev.had_error);
let root: Str = t_fresh("b2_bgrep_p17_fifo")?;
let end_222__ = 'defer_222: {
let fifo: Str = rt::path::join(&root, "pipe");
assert!(t_mkfifo(&fifo));
let r_fifo: RunResult = match run_with_args(&[Str::lit("--no-config"), Str::lit("--files"), fifo.clone()], &Vec::new()) { Ok(v) => v, Err(e) => break 'defer_222 Err(e.into()) };
assert!(r_fifo.matched && !r_fifo.had_error);
// A walked directory lists regular files only (rg parity): the FIFO inside it is not
// printed, while the same path named as an operand above is.
let r_dir: RunResult = match run_with_args(&[Str::lit("--no-config"), Str::lit("--files"), root.clone()], &Vec::new()) { Ok(v) => v, Err(e) => break 'defer_222 Err(e.into()) };
assert!(!r_dir.matched && !r_dir.had_error);
Ok(())
};
t_cleanup(&root);
end_222__
}
});
}

#[test]
fn p1_7_walk_walk_next_raw_yields_an_explicit_dev_null_operand_instead_of_skipping_it() {
rt::testing::check(|| {
{
let _layer_229 = rt::sys::SystemFs::provide();

let present: bool = rt::sys::fs::exists("/dev/null")?;
assert!(present);
let mut w: heme_walk::Walk = heme_walk::Walk::new(heme_walk::Options::from_strs(&[Str::lit("/dev/null")]));
match w.next_raw() {
Some(e) => {
assert!(e.rel.len() == 0 && e.name.view_of() == b"null");
assert!(!matches!(e.kind, FileKind::Dir));
},
None => { assert!(false); },
}
assert!(matches!(w.next_raw(), None));
Ok(())
}
});
}

#[test]
fn v0_1_6_empty_null_data_records_are_lines_and_match_empty_patterns() {
rt::testing::check(|| {
{
let _layer_231 = rt::tasks::deterministic();
let _layer_232 = rt::sys::SystemFs::provide();
let _layer_233 = rt::sys::SystemStdio::provide();

let root: Str = rt::os::temp_dir("/tmp", "b2_bgrep_v016_nd")?;
let end_230__ = 'defer_230: {
let p: Str = match t_nuls(&root, "f3", 3) { Ok(v) => v, Err(e) => break 'defer_230 Err(e.into()) };
// `-c ''` and `-c '^$'` count every empty record (rg prints `3\0`).
let (h_c, out_c) = match t_search(&p, &[Str::lit("--null-data"), Str::lit("-I"), Str::lit("-c"), Str::new()], PathOrigin::Explicit) { Ok(v) => v, Err(e) => break 'defer_230 Err(e.into()) };
assert!(h_c.matched && t_record(&out_c, "3"));
let (h_e, out_e) = match t_search(&p, &[Str::lit("--null-data"), Str::lit("-I"), Str::lit("-c"), Str::lit("^$")], PathOrigin::Explicit) { Ok(v) => v, Err(e) => break 'defer_230 Err(e.into()) };
assert!(h_e.matched && t_record(&out_e, "3"));
let (h_cm, out_cm) = match t_search(&p, &[Str::lit("--null-data"), Str::lit("-I"), Str::lit("--count-matches"), Str::new()], PathOrigin::Explicit) { Ok(v) => v, Err(e) => break 'defer_230 Err(e.into()) };
assert!(h_cm.matched && t_record(&out_cm, "3"));
// `-x ''`, `--passthru ''` and `-o ''` print the three records, each ending in NUL.
let (h_x, out_x) = match t_search(&p, &[Str::lit("--null-data"), Str::lit("-I"), Str::lit("-x"), Str::new()], PathOrigin::Explicit) { Ok(v) => v, Err(e) => break 'defer_230 Err(e.into()) };
assert!(h_x.matched && stream_nul_records(&out_x, 3));
let (h_p, out_p) = match t_search(&p, &[Str::lit("--null-data"), Str::lit("-I"), Str::lit("--passthru"), Str::new()], PathOrigin::Explicit) { Ok(v) => v, Err(e) => break 'defer_230 Err(e.into()) };
assert!(h_p.matched && stream_nul_records(&out_p, 3));
let (h_o, out_o) = match t_search(&p, &[Str::lit("--null-data"), Str::lit("-I"), Str::lit("-o"), Str::new()], PathOrigin::Explicit) { Ok(v) => v, Err(e) => break 'defer_230 Err(e.into()) };
assert!(h_o.matched && stream_nul_records(&out_o, 3));
// `-v ''` selects nothing, `-l`/`-q` report a match, and `--files-without-match` does not.
let (h_v, out_v) = match t_search(&p, &[Str::lit("--null-data"), Str::lit("-I"), Str::lit("-v"), Str::new()], PathOrigin::Explicit) { Ok(v) => v, Err(e) => break 'defer_230 Err(e.into()) };
assert!(!h_v.matched && out_v.is_empty());
let (h_l, out_l) = match t_search(&p, &[Str::lit("--null-data"), Str::lit("-l"), Str::new()], PathOrigin::Explicit) { Ok(v) => v, Err(e) => break 'defer_230 Err(e.into()) };
assert!(h_l.matched && out_l.len() as u64 == p.len() as u64 + 1 && out_l.as_bytes()[out_l.len() - 1] == 0);
let (h_q, out_q) = match t_search(&p, &[Str::lit("--null-data"), Str::lit("-q"), Str::new()], PathOrigin::Explicit) { Ok(v) => v, Err(e) => break 'defer_230 Err(e.into()) };
assert!(h_q.matched && out_q.is_empty());
let (h_fw, out_fw) = match t_search(&p, &[Str::lit("--null-data"), Str::lit("--files-without-match"), Str::new()], PathOrigin::Explicit) { Ok(v) => v, Err(e) => break 'defer_230 Err(e.into()) };
assert!(!h_fw.matched && out_fw.is_empty());
// A non-empty pattern still finds nothing in an empty record.
let (h_a, out_a) = match t_search(&p, &[Str::lit("--null-data"), Str::lit("-I"), Str::lit("-c"), Str::lit("a")], PathOrigin::Explicit) { Ok(v) => v, Err(e) => break 'defer_230 Err(e.into()) };
assert!(!h_a.matched && out_a.is_empty());
Ok(())
};
t_cleanup(&root);
end_230__
}
});
}

#[test]
fn v0_1_6_null_data_transcodes_e_and_bom_before_nul_splitting() {
rt::testing::check(|| {
{
let _layer_236 = rt::tasks::deterministic();
let _layer_237 = rt::sys::SystemFs::provide();
let _layer_238 = rt::sys::SystemStdio::provide();

let root: Str = rt::os::temp_dir("/tmp", "b2_bgrep_v016_u16")?;
let end_234__ = 'defer_234: {
let le: Str = match stream_utf16(&root, "le16", &[Str::lit("foo"), Str::lit("bar")], false, false) { Ok(v) => v, Err(e) => break 'defer_234 Err(e.into()) };
let be: Str = match stream_utf16(&root, "be16", &[Str::lit("foo"), Str::lit("bar")], true, false) { Ok(v) => v, Err(e) => break 'defer_234 Err(e.into()) };
let bom_le: Str = match stream_utf16(&root, "bomle", &[Str::lit("foo"), Str::lit("bar")], false, true) { Ok(v) => v, Err(e) => break 'defer_234 Err(e.into()) };
let bom_be: Str = match stream_utf16(&root, "bombe", &[Str::lit("foo"), Str::lit("bar")], true, true) { Ok(v) => v, Err(e) => break 'defer_234 Err(e.into()) };
for path in [le.clone(), be.clone(), bom_le.clone(), bom_be.clone()].iter() {
let enc: Str = if *path == be || *path == bom_be {
Str::lit("utf-16be")
} else {
Str::lit("utf-16le")
};
let (h_c, out_c) = match t_search(path, &[Str::lit("--null-data"), Str::lit("-E"), enc, Str::lit("-I"), Str::lit("-c"), Str::lit("foo")], PathOrigin::Explicit) { Ok(v) => v, Err(e) => break 'defer_234 Err(e.into()) };
assert!(h_c.matched && t_record(&out_c, "1"));
}
// A BOM is auto-detected without -E, and the record prints its own decoded text.
let (h_b, out_b) = match t_search(&bom_le, &[Str::lit("--null-data"), Str::lit("-I"), Str::lit("foo")], PathOrigin::Explicit) { Ok(v) => v, Err(e) => break 'defer_234 Err(e.into()) };
assert!(h_b.matched && t_record(&out_b, "foo"));
// `^bar$` sees the record's boundaries, never the UTF-16 NUL padding.
let (h_r, out_r) = match t_search(&le, &[Str::lit("--null-data"), Str::lit("-E"), Str::lit("utf-16le"), Str::lit("-I"), Str::lit("-c"), Str::lit("^bar$")], PathOrigin::Explicit) { Ok(v) => v, Err(e) => break 'defer_234 Err(e.into()) };
assert!(h_r.matched && t_record(&out_r, "1"));
Ok(())
};
t_cleanup(&root);
end_234__
}
});
}

#[test]
fn v0_1_6_crlf_null_data_and_the_unicode_flags_obey_last_flag_wins() {
rt::testing::check(|| {
{
let _layer_240 = rt::tasks::deterministic();
let _layer_241 = rt::sys::SystemFs::provide();
let _layer_242 = rt::sys::SystemStdio::provide();

let root: Str = rt::os::temp_dir("/tmp", "b2_bgrep_v016_lw")?;
let end_239__ = 'defer_239: {
let o_nc: Options = match t_opts(&[Str::lit("--null-data"), Str::lit("--crlf"), Str::lit("x")]) { Ok(v) => v, Err(e) => break 'defer_239 Err(e.into()) };
assert!(o_nc.crlf && !o_nc.null_data);
let o_cn: Options = match t_opts(&[Str::lit("--crlf"), Str::lit("--null-data"), Str::lit("x")]) { Ok(v) => v, Err(e) => break 'defer_239 Err(e.into()) };
assert!(o_cn.null_data && !o_cn.crlf);
// The same last flag decides the live search: `--crlf` last means NUL is binary again and
// the count line ends CRLF; `--null-data` last means one NUL-terminated record.
let ab: Str = match stream_raw(&root, "ab", b"a\x00b\x00") { Ok(v) => v, Err(e) => break 'defer_239 Err(e.into()) };
let (h_nc, out_nc) = match t_search(&ab, &[Str::lit("--null-data"), Str::lit("--crlf"), Str::lit("-I"), Str::lit("-c"), Str::lit("a")], PathOrigin::Explicit) { Ok(v) => v, Err(e) => break 'defer_239 Err(e.into()) };
assert!(h_nc.matched && out_nc == "1\r\n");
let (h_cn, out_cn) = match t_search(&ab, &[Str::lit("--crlf"), Str::lit("--null-data"), Str::lit("-I"), Str::lit("-c"), Str::lit("a")], PathOrigin::Explicit) { Ok(v) => v, Err(e) => break 'defer_239 Err(e.into()) };
assert!(h_cn.matched && t_record(&out_cn, "1"));
let o_nu: Options = match t_opts(&[Str::lit("--no-unicode"), Str::lit("--unicode"), Str::lit("x")]) { Ok(v) => v, Err(e) => break 'defer_239 Err(e.into()) };
assert!(!o_nu.no_unicode);
let o_un: Options = match t_opts(&[Str::lit("--unicode"), Str::lit("--no-unicode"), Str::lit("x")]) { Ok(v) => v, Err(e) => break 'defer_239 Err(e.into()) };
assert!(o_un.no_unicode);
let o_np: Options = match t_opts(&[Str::lit("--no-unicode"), Str::lit("--pcre2-unicode"), Str::lit("x")]) { Ok(v) => v, Err(e) => break 'defer_239 Err(e.into()) };
assert!(!o_np.no_unicode);
let o_pn: Options = match t_opts(&[Str::lit("--pcre2-unicode"), Str::lit("--no-unicode"), Str::lit("x")]) { Ok(v) => v, Err(e) => break 'defer_239 Err(e.into()) };
assert!(o_pn.no_unicode);
// `--no-pcre2-unicode` writes the same `no_unicode` switch, disabling Unicode for every
// engine (rg 14).
let o_alias: Options = match t_opts(&[Str::lit("--no-unicode"), Str::lit("--no-pcre2-unicode"), Str::lit("x")]) { Ok(v) => v, Err(e) => break 'defer_239 Err(e.into()) };
assert!(o_alias.no_unicode);
let o_alias2: Options = match t_opts(&[Str::lit("--no-pcre2-unicode"), Str::lit("x")]) { Ok(v) => v, Err(e) => break 'defer_239 Err(e.into()) };
assert!(o_alias2.no_unicode);
Ok(())
};
t_cleanup(&root);
end_239__
}
});
}

#[test]
fn v0_1_6_a_literal_nul_under_null_data_is_refused_a_mixed_class_is_not() {
rt::testing::check(|| {
{
let _layer_243 = rt::tasks::deterministic();
let _layer_244 = rt::sys::SystemFs::provide();
let _layer_245 = rt::sys::SystemStdio::provide();

assert!(stream_engine_refuses(&vec![Str::lit("--null-data"), Str::lit("\\x00")])?);
assert!(stream_engine_refuses(&vec![Str::lit("--null-data"), Str::lit("a\\x00b")])?);
assert!(stream_engine_refuses(&vec![Str::lit("--null-data"), Str::lit("[\\x00]")])?);
// A class with another scalar simply loses NUL, and NUL is an ordinary byte otherwise.
assert!(!stream_engine_refuses(&vec![Str::lit("--null-data"), Str::lit("[a\\x00]")])?);
assert!(!stream_engine_refuses(&vec![Str::lit("--null-data"), Str::lit("[\\x00-\\x01]")])?);
assert!(!stream_engine_refuses(&vec![Str::lit("\\x00")])?);
// PCRE2 keeps its own byte patterns, so it compiles a NUL escape.
assert!(!stream_engine_refuses(&vec![Str::lit("--null-data"), Str::lit("-P"), Str::lit("\\x00")])?);
Ok(())
}
});
}

#[test]
fn v0_1_6_r2_byte_mode_w_literal_nul_routing_and_one_byte_empty_steps() {
rt::testing::check(|| {
{
let _layer_247 = rt::tasks::deterministic();
let _layer_248 = rt::sys::SystemFs::provide();
let _layer_249 = rt::sys::SystemStdio::provide();

let root: Str = rt::os::temp_dir("/tmp", "b2_bgrep_v016_r2")?;
let end_246__ = 'defer_246: {
let ff: Str = match stream_raw(&root, "ff", b"\xff\n") { Ok(v) => v, Err(e) => break 'defer_246 Err(e.into()) };
let eacute: Str = match t_text(&root, "eacute", "é\n") { Ok(v) => v, Err(e) => break 'defer_246 Err(e.into()) };
// Byte-mode `-w` stays on the default engine: the raw byte is the match and ASCII bounds
// are the word check (PCRE2 would judge the file as UTF-8).
let (h_wff, out_wff) = match t_search(&ff, &[Str::lit("--no-unicode"), Str::lit("-a"), Str::lit("-I"), Str::lit("-w"), Str::lit("--count-matches"), Str::lit("\\xff")], PathOrigin::Explicit) { Ok(v) => v, Err(e) => break 'defer_246 Err(e.into()) };
assert!(h_wff.matched && out_wff == "1\n");
let (h_wd, out_wd) = match t_search(&ff, &[Str::lit("--no-unicode"), Str::lit("-a"), Str::lit("-I"), Str::lit("-w"), Str::lit("--count-matches"), Str::lit(".")], PathOrigin::Explicit) { Ok(v) => v, Err(e) => break 'defer_246 Err(e.into()) };
assert!(h_wd.matched && out_wd == "1\n");
// The line path refuses a literal NUL under `--null-data` too, for the default engine only.
assert!((match stream_engine_refuses(&vec![Str::lit("--null-data"), Str::lit("--no-unicode"), Str::lit("-w"), Str::lit("\\x00")]) { Ok(v) => v, Err(e) => break 'defer_246 Err(e.into()) }));
assert!((match stream_engine_refuses(&vec![Str::lit("--null-data"), Str::lit("\\x00")]) { Ok(v) => v, Err(e) => break 'defer_246 Err(e.into()) }));
assert!(!(match stream_engine_refuses(&vec![Str::lit("--null-data"), Str::lit("--auto-hybrid-regex"), Str::lit("\\x00")]) { Ok(v) => v, Err(e) => break 'defer_246 Err(e.into()) }));
// A non-ASCII scalar cannot join a byte class: `rg` refuses it instead of falling to PCRE2.
assert!((match stream_engine_refuses(&vec![Str::lit("--no-unicode"), Str::lit("[é]"), Str::lit("x")]) { Ok(v) => v, Err(e) => break 'defer_246 Err(e.into()) }));
// Empty matches step one byte in byte mode, so `é\n` holds three (`rg` counts three).
let (h_e, out_e) = match t_search(&eacute, &[Str::lit("--no-unicode"), Str::lit("-I"), Str::lit("--count-matches"), Str::new()], PathOrigin::Explicit) { Ok(v) => v, Err(e) => break 'defer_246 Err(e.into()) };
assert!(h_e.matched && out_e == "3\n");
let (h_a, out_a) = match t_search(&eacute, &[Str::lit("--no-unicode"), Str::lit("-I"), Str::lit("--count-matches"), Str::lit("a*")], PathOrigin::Explicit) { Ok(v) => v, Err(e) => break 'defer_246 Err(e.into()) };
assert!(h_a.matched && out_a == "3\n");
Ok(())
};
t_cleanup(&root);
end_246__
}
});
}

#[test]
fn v0_1_6_r3e_null_data_byte_mode_empty_matches_step_one_byte() {
rt::testing::check(|| {
{
let _layer_251 = rt::tasks::deterministic();
let _layer_252 = rt::sys::SystemFs::provide();
let _layer_253 = rt::sys::SystemStdio::provide();

let root: Str = rt::os::temp_dir("/tmp", "b2_bgrep_v016_r3e")?;
let end_250__ = 'defer_250: {
let enul: Str = match t_text(&root, "enul", "é\x00") { Ok(v) => v, Err(e) => break 'defer_250 Err(e.into()) };
// The NUL record \`é\0\` holds three empty matches in byte mode (rg prints \`3\0\`).
let (h_nul, out_nul) = match t_search(&enul, &[Str::lit("--null-data"), Str::lit("--no-unicode"), Str::lit("-I"), Str::lit("--count-matches"), Str::new()], PathOrigin::Explicit) { Ok(v) => v, Err(e) => break 'defer_250 Err(e.into()) };
assert!(h_nul.matched && t_record(&out_nul, "3"));
Ok(())
};
t_cleanup(&root);
end_250__
}
});
}

#[test]
fn p0_null_data_streams_records_across_read_block_with_exact_numbers_offsets_and_counts() {
rt::testing::check(|| {
{
let _layer_255 = rt::tasks::deterministic();
let _layer_256 = rt::sys::SystemFs::provide();

let root: Str = t_fresh("b2_bgrep_v016_nd_stream")?;
let end_254__ = 'defer_254: {
let p: Str = match stream_null_fixture(&root, "stream.dat") { Ok(v) => v, Err(e) => break 'defer_254 Err(e.into()) };
let st = match rt::sys::fs::stat(&p) { Ok(v) => v, Err(e) => break 'defer_254 Err(e.into()) };
assert_eq!(st.len, 135594);
// Record numbers count NUL records, not the inner newlines of record 7.
let (h_n, o_n) = match t_search(&p, &[Str::lit("--null-data"), Str::lit("-I"), Str::lit("-n"), Str::lit("hit")], PathOrigin::Explicit) { Ok(v) => v, Err(e) => break 'defer_254 Err(e.into()) };
assert!(h_n.matched && h_n.matched_lines == 3);
assert_eq!(&*o_n, &*join_records(&[Str::lit("4:hit one"), Str::lit("6:hit two"), Str::lit("8:hit three")], 0));
let (h_c, o_c) = match t_search(&p, &[Str::lit("--null-data"), Str::lit("-I"), Str::lit("-c"), Str::lit("hit")], PathOrigin::Explicit) { Ok(v) => v, Err(e) => break 'defer_254 Err(e.into()) };
assert!(h_c.matched && h_c.matched_lines == 3);
assert_eq!(&*o_c, &*join_records(&[Str::lit("3")], 0));
let (h_o, o_o) = match t_search(&p, &[Str::lit("--null-data"), Str::lit("-I"), Str::lit("-o"), Str::lit("hit")], PathOrigin::Explicit) { Ok(v) => v, Err(e) => break 'defer_254 Err(e.into()) };
assert!(h_o.matched && h_o.matched_lines == 3);
assert_eq!(&*o_o, &*join_records(&[Str::lit("hit"), Str::lit("hit"), Str::lit("hit")], 0));
// Byte offsets are absolute across the 64 KiB block boundary.
let (h_b, o_b) = match t_search(&p, &[Str::lit("--null-data"), Str::lit("-I"), Str::lit("-n"), Str::lit("-b"), Str::lit("hit")], PathOrigin::Explicit) { Ok(v) => v, Err(e) => break 'defer_254 Err(e.into()) };
assert!(h_b.matched);
assert_eq!(&*o_b, &*join_records(&[Str::lit("4:135538:hit one"), Str::lit("6:135551:hit two"), Str::lit("8:135578:hit three")], 0));
let (h_ob, o_ob) = match t_search(&p, &[Str::lit("--null-data"), Str::lit("-I"), Str::lit("-n"), Str::lit("-b"), Str::lit("-o"), Str::lit("hit")], PathOrigin::Explicit) { Ok(v) => v, Err(e) => break 'defer_254 Err(e.into()) };
assert!(h_ob.matched);
assert_eq!(&*o_ob, &*join_records(&[Str::lit("4:135538:hit"), Str::lit("6:135551:hit"), Str::lit("8:135578:hit")], 0));
let (h_m, o_m) = match t_search(&p, &[Str::lit("--null-data"), Str::lit("-I"), Str::lit("-n"), Str::lit("-m"), Str::lit("2"), Str::lit("hit")], PathOrigin::Explicit) { Ok(v) => v, Err(e) => break 'defer_254 Err(e.into()) };
assert!(h_m.matched && h_m.matched_lines == 2);
assert_eq!(&*o_m, &*join_records(&[Str::lit("4:hit one"), Str::lit("6:hit two")], 0));
let (h_a, o_a) = match t_search(&p, &[Str::lit("--null-data"), Str::lit("-I"), Str::lit("-n"), Str::lit("-A"), Str::lit("1"), Str::lit("hit")], PathOrigin::Explicit) { Ok(v) => v, Err(e) => break 'defer_254 Err(e.into()) };
assert!(h_a.matched && h_a.matched_lines == 3);
assert_eq!(&*o_a, &*join_records(&[Str::lit("4:hit one"), Str::lit("5-beta"), Str::lit("6:hit two"), Str::lit("7-gamma\nwith newline"), Str::lit("8:hit three"), Str::lit("9-omega")], 0));
let (h_bb, o_bb) = match t_search(&p, &[Str::lit("--null-data"), Str::lit("-I"), Str::lit("-n"), Str::lit("-B"), Str::lit("1"), Str::lit("hit")], PathOrigin::Explicit) { Ok(v) => v, Err(e) => break 'defer_254 Err(e.into()) };
assert!(h_bb.matched && h_bb.matched_lines == 3);
assert_eq!(&*o_bb, &*join_records(&[Str::lit("3-alpha"), Str::lit("4:hit one"), Str::lit("5-beta"), Str::lit("6:hit two"), Str::lit("7-gamma\nwith newline"), Str::lit("8:hit three")], 0));
// JSON keeps each record's own NUL escaped and reports its absolute offset and spans.
let (h_j, o_j) = match t_search(&p, &[Str::lit("--null-data"), Str::lit("--json"), Str::lit("hit")], PathOrigin::Explicit) { Ok(v) => v, Err(e) => break 'defer_254 Err(e.into()) };
assert!(h_j.matched && h_j.matched_lines == 3 && h_j.matches == 3);
assert!(o_j.contains("\"text\":\"hit one\\u0000\""));
assert!(o_j.contains("\"line_number\":4,\"absolute_offset\":135538,\"submatches\":[{\"match\":{\"text\":\"hit\"},\"start\":0,\"end\":3}]"));
assert!(o_j.contains("\"line_number\":8,\"absolute_offset\":135578"));
Ok(())
};
t_cleanup(&root);
end_254__
}
});
}

#[test]
fn p0_null_data_walks_the_same_record_fixture_at_1_and_2_workers() {
rt::testing::check(|| {
{
let _layer_258 = rt::tasks::deterministic();
let _layer_259 = rt::sys::SystemFs::provide();
let _layer_260 = rt::sys::SystemStdio::provide();

let root: Str = t_fresh("b2_bgrep_v016_nd_walk")?;
let end_257__ = 'defer_257: {
let _p: Str = match stream_null_fixture(&root, "data.dat") { Ok(v) => v, Err(e) => break 'defer_257 Err(e.into()) };
// A subdirectory keeps the 2-worker path on the listed parallel walker.
match rt::sys::fs::make_dir_all(&t_host_join(&root, "sub")) { Ok(v) => v, Err(e) => break 'defer_257 Err(e.into()) };
let want: Str = join_records(&[Str::lit("4:hit one"), Str::lit("6:hit two"), Str::lit("8:hit three")], 0);
let (m1, e1, o1) = match t_parallel_walk(&root.clone(), &(match t_opts(&[Str::lit("--null-data"), Str::lit("-I"), Str::lit("-n"), Str::lit("hit")]) { Ok(v) => v, Err(e) => break 'defer_257 Err(e.into()) }), 1) { Ok(v) => v, Err(e) => break 'defer_257 Err(e.into()) };
assert!(m1 && !e1 && o1 == want);
let (m2, e2, o2) = match t_parallel_walk(&root.clone(), &(match t_opts(&[Str::lit("--null-data"), Str::lit("-I"), Str::lit("-n"), Str::lit("hit")]) { Ok(v) => v, Err(e) => break 'defer_257 Err(e.into()) }), 2) { Ok(v) => v, Err(e) => break 'defer_257 Err(e.into()) };
assert!(m2 && !e2 && o2 == want);
let (c1, ce1, co1) = match t_parallel_walk(&root.clone(), &(match t_opts(&[Str::lit("--null-data"), Str::lit("-I"), Str::lit("-c"), Str::lit("hit")]) { Ok(v) => v, Err(e) => break 'defer_257 Err(e.into()) }), 1) { Ok(v) => v, Err(e) => break 'defer_257 Err(e.into()) };
assert!(c1 && !ce1 && co1 == join_records(&[Str::lit("3")], 0));
let (c2, ce2, co2) = match t_parallel_walk(&root, &(match t_opts(&[Str::lit("--null-data"), Str::lit("-I"), Str::lit("-c"), Str::lit("hit")]) { Ok(v) => v, Err(e) => break 'defer_257 Err(e.into()) }), 2) { Ok(v) => v, Err(e) => break 'defer_257 Err(e.into()) };
assert!(c2 && !ce2 && co2 == join_records(&[Str::lit("3")], 0));
Ok(())
};
t_cleanup(&root);
end_257__
}
});
}

#[test]
fn p1_json_streams_a_nul_padded_5k_line_with_exact_escapes_and_spans() {
rt::testing::check(|| {
let mut pad: Vec<u8> = vec![0; 5000];
let hitv: Vec<u8> = "hit\n".as_bytes().to_vec();
pad.extend_from_slice(&hitv);
let data = &pad[..];
let o: Options = t_opts(&[Str::lit("-a"), Str::lit("--json"), Str::lit("-o"), Str::lit("hit")])?;
let e: Engine = Engine::new(&o)?;
let shape: Shape = file_shape(&o);
let mut sink: Bytes = Bytes::new();
let mut ctx: Ctx = Ctx::new(0, 0);
let h: FileHit = search_slice(b"a.txt", &o, &e, false, data, BinaryCheck::Checked, &mut sink, &mut ctx, &make_paint(b"a.txt", &o, false, shape), shape)?;
let whole: Str = bytes_to_str(&sink)?;
assert!(h.matched && h.matched_lines == 1);
assert_eq!(rt::text::count(&whole, "\\u0000"), 5000);
assert!(whole.contains("\"line_number\":1,\"absolute_offset\":0,\"submatches\":[{\"match\":{\"text\":\"hit\"},\"start\":5000,\"end\":5003}]"));
// The streamed JSON record is byte-identical to the buffered twin.
let found: Scan = scan_block(data, &o, &e, None, true)?;
let mut buf: Bytes = Bytes::new();
render_scan_block(&mut buf, b"a.txt", data, &found, 1, 0, &o, &e, false);
let mut live: Bytes = Bytes::new();
let emitted: u64 = render_scan_block_live(&mut live, b"a.txt", data, &found, 1, 0, &o, &e, false, SinkMode::Flush)?;
let got: Str = bytes_to_str(&live)?;
assert_eq!(emitted, got.len() as u64);
assert_eq!(&*got, &*bytes_to_str(&buf)?);
assert_eq!(rt::text::count(&got, "\\u0000"), 5000);
Ok(())
});
}

#[test]
fn p1_c_b_passthru_on_an_explicit_binary_file_stop_at_the_first_nul() {
rt::testing::check(|| {
{
let _layer_262 = rt::tasks::deterministic();
let _layer_263 = rt::sys::SystemFs::provide();

let root: Str = t_fresh("b2_bgrep_v016_binctx")?;
let end_261__ = 'defer_261: {
assert!((match stream_binary_miss(&(match t_binary(&root, "nul_first.bin", "", 1, "match\n") { Ok(v) => v, Err(e) => break 'defer_261 Err(e.into()) })) { Ok(v) => v, Err(e) => break 'defer_261 Err(e.into()) }));
assert!((match stream_binary_miss(&(match t_binary(&root, "a_nul.bin", "a", 1, "match\n") { Ok(v) => v, Err(e) => break 'defer_261 Err(e.into()) })) { Ok(v) => v, Err(e) => break 'defer_261 Err(e.into()) }));
assert!((match stream_binary_miss(&(match t_binary(&root, "lines_nul.bin", "x\nx\n", 1, "\nmatch\n") { Ok(v) => v, Err(e) => break 'defer_261 Err(e.into()) })) { Ok(v) => v, Err(e) => break 'defer_261 Err(e.into()) }));
assert!((match stream_binary_hit(&(match t_binary(&root, "match_nul.bin", "match", 1, "\n") { Ok(v) => v, Err(e) => break 'defer_261 Err(e.into()) })) { Ok(v) => v, Err(e) => break 'defer_261 Err(e.into()) }));
assert!((match stream_binary_hit(&(match t_binary(&root, "match_x_nul.bin", "match\nx\n", 1, "\n") { Ok(v) => v, Err(e) => break 'defer_261 Err(e.into()) })) { Ok(v) => v, Err(e) => break 'defer_261 Err(e.into()) }));
Ok(())
};
t_cleanup(&root);
end_261__
}
});
}

#[test]
fn p0_multi_file_null_data_m_1_clears_scratch_between_files_no_cross_file_leak() {
rt::testing::check(|| {
{
let _layer_265 = rt::tasks::deterministic();
let _layer_266 = rt::sys::SystemFs::provide();

let root: Str = t_fresh("b2_bgrep_v016_nd_multi")?;
let end_264__ = 'defer_264: {
let f1: Str = t_host_join(&root, "f1.bin");
let f2: Str = t_host_join(&root, "f2.bin");
let mut b1: Vec<u8> = "hit_one".as_bytes().to_vec();
b1.push(0);
let tail1: Vec<u8> = "LEAK_FROM_F1".as_bytes().to_vec();
b1.extend_from_slice(&tail1);
match rt::sys::fs::write(&f1, &b1) { Ok(v) => v, Err(e) => break 'defer_264 Err(e.into()) };
let mut b2: Vec<u8> = "clean_second".as_bytes().to_vec();
b2.push(0);
match rt::sys::fs::write(&f2, &b2) { Ok(v) => v, Err(e) => break 'defer_264 Err(e.into()) };
let opts: Options = match t_opts(&[Str::lit("--null-data"), Str::lit("-m"), Str::lit("1"), Str::lit("hit_one|LEAK_FROM_F1|clean_second")]) { Ok(v) => v, Err(e) => break 'defer_264 Err(e.into()) };
let e: Engine = match Engine::new(&opts) { Ok(v) => v, Err(e) => break 'defer_264 Err(e.into()) };
let mut scratch: Bytes = Bytes::with_capacity(READ_BLOCK as usize);
let mut sink: Bytes = Bytes::new();
let mut ctx: Ctx = Ctx::new(0, 0);
let h1: FileHit = match search_file(f1.as_bytes(), &opts, &e, false, PathOrigin::Explicit, &mut scratch, &mut sink, &mut ctx, SinkMode::Buffer) { Ok(v) => v, Err(e) => break 'defer_264 Err(e.into()) };
assert!(h1.matched && h1.matched_lines == 1);
assert_eq!(scratch.len() as u64, 0);
sink.clear();
let h2: FileHit = match search_file(f2.as_bytes(), &opts, &e, false, PathOrigin::Explicit, &mut scratch, &mut sink, &mut ctx, SinkMode::Buffer) { Ok(v) => v, Err(e) => break 'defer_264 Err(e.into()) };
assert!(h2.matched && h2.matched_lines == 1);
let out2: Str = rt::text::from_utf8_lossy(&sink);
assert!(out2.contains("clean_second"));
assert!(!out2.contains("LEAK_FROM_F1"));
Ok(())
};
t_cleanup(&root);
end_264__
}
});
}

#[test]
fn p1_q_passthru_c_b_on_explicit_binary_matches_rg_16_0_0_rc_0() {
rt::testing::check(|| {
{
let _layer_268 = rt::tasks::deterministic();
let _layer_269 = rt::sys::SystemFs::provide();

let root: Str = t_fresh("b2_bgrep_v016_binq")?;
let end_267__ = 'defer_267: {
let p: Str = match t_binary(&root, "nul_m.bin", "", 1, "match\n") { Ok(v) => v, Err(e) => break 'defer_267 Err(e.into()) };
let (h1, o1) = match t_search(&p, &[Str::lit("-q"), Str::lit("--passthru"), Str::lit("match")], PathOrigin::Explicit) { Ok(v) => v, Err(e) => break 'defer_267 Err(e.into()) };
assert!(h1.matched && o1.is_empty());
let (h2, o2) = match t_search(&p, &[Str::lit("-q"), Str::lit("-C"), Str::lit("2"), Str::lit("match")], PathOrigin::Explicit) { Ok(v) => v, Err(e) => break 'defer_267 Err(e.into()) };
assert!(h2.matched && o2.is_empty());
let (h3, o3) = match t_search(&p, &[Str::lit("-q"), Str::lit("-B"), Str::lit("2"), Str::lit("match")], PathOrigin::Explicit) { Ok(v) => v, Err(e) => break 'defer_267 Err(e.into()) };
assert!(h3.matched && o3.is_empty());
Ok(())
};
t_cleanup(&root);
end_267__
}
});
}

/// Writes `body` to `name` under `root` and returns the file's path.
pub(crate) fn named_put(root: &str, name: &[u8], body: &[u8]) -> Result<Bytes, Errno> {
let dir: DirFd = rt::DirFd::open_dir(root)?;
let mut dir_scope = Scoped::new(dir, rt::DirFd::close_quiet);
let dir = &mut *dir_scope;
let fd: Fd = dir.open_at_bytes(name, rt::os::O_WRONLY | rt::os::O_CREAT | rt::os::O_TRUNC, 420)?;
let _fd_guard = Scoped::new(fd, rt::os::close_quiet);
rt::os::write_all(fd, body)?;
let mut path: Bytes = path_bytes(root.as_bytes());
rt::push_byte(&mut path, 47);
rt::push_bytes(&mut path, name);
Ok(path)
}

/// Appends `needle N\n` for every `N` in `lo..hi`.
pub(crate) fn named_needles(out: &mut Bytes, lo: u64, hi: u64) {
for i in lo..hi {
rt::push_bytes(out, "needle ".as_bytes());
rt::bytes::bytes_::push_u64(out, i);
rt::push_byte(out, NL);
}
}

/// The reporter's file: `needle 1..10000`, `nul \0 here`, `needle 10001..10100` (NUL at 118898).
pub(crate) fn named_late() -> Bytes {
let mut b: Bytes = Bytes::new();
named_needles(&mut b, 1, 10001);
rt::push_bytes(&mut b, b"nul \x00 here\n");
named_needles(&mut b, 10001, 10101);
b
}

/// Non-matching filler, then `<word> \0 tail` (a 6-byte `word`) with its NUL at byte `at`, then
/// three matching lines.
pub(crate) fn named_nul_at(at: u64, word: &[u8]) -> Bytes {
let fill: u64 = at - 7;
let mut b: Bytes = Bytes::with_capacity((at + 64) as usize);
while b.len() as u64 + 64 <= fill {
for _k in 0u64..63 {
rt::push_byte(&mut b, 122);
}
rt::push_byte(&mut b, NL);
}
let rest: u64 = fill - b.len() as u64;
if rest > 0 {
for _k in 0..rest - 1 {
rt::push_byte(&mut b, 122);
}
rt::push_byte(&mut b, NL);
}
rt::push_bytes(&mut b, word);
rt::push_bytes(&mut b, b" \x00 tail\n");
for _k in 0u64..3 {
rt::push_bytes(&mut b, b"needle after\n");
}
b
}

/// ripgrep's notice for a named binary file whose first NUL is at `at`.
pub(crate) fn named_notice(at: u64) -> Bytes {
let mut b: Bytes = Bytes::new();
rt::push_bytes(&mut b, "binary file matches (found \"\\0\" byte around offset ".as_bytes());
rt::bytes::bytes_::push_u64(&mut b, at);
rt::push_bytes(&mut b, ")\n".as_bytes());
b
}

/// `rg needle PATH` piped (no path, no line numbers) under the given map choice.
pub(crate) fn named_opts(mmap: MmapMode) -> Options {
let mut o: Options = Options::new();
o.mode = Mode::Lines;
o.with_filename = false;
o.line_number = false;
o.color = ColorMode::Never;
o.query = Str::lit("needle");
o.patterns = vec![Str::lit("needle")];
o.mmap = mmap;
o
}

/// Searches one named file into a fresh sink.
pub(crate) fn named_search(path: &[u8], opts: &Options) -> Result<Bytes, rt::OneOf3<Errno, NotFound, heme_regex::Refused>> {
let e: Engine = Engine::new(opts).map_err(rt::OneOf3::C)?;
let mut scratch: Bytes = Bytes::with_capacity(READ_BLOCK as usize);
let mut sink: Bytes = Bytes::new();
let mut ctx: Ctx = Ctx::new(opts.before, opts.after);
let _hit: FileHit = search_file(path, opts, &e, false, PathOrigin::Explicit, &mut scratch, &mut sink, &mut ctx, SinkMode::Buffer).map_err(|e| match e { rt::OneOf2::A(e) => rt::OneOf3::A(e), rt::OneOf2::B(e) => rt::OneOf3::B(e) })?;
Ok(sink)
}

/// [[n36_search]] with the file's [[FileHit]] (`--stats` counts, bytes searched).
pub(crate) fn named_hit(path: &[u8], opts: &Options) -> Result<(FileHit, Bytes), rt::OneOf3<Errno, NotFound, heme_regex::Refused>> {
let e: Engine = Engine::new(opts).map_err(rt::OneOf3::C)?;
let mut scratch: Bytes = Bytes::with_capacity(READ_BLOCK as usize);
let mut sink: Bytes = Bytes::new();
let mut ctx: Ctx = Ctx::new(opts.before, opts.after);
let hit: FileHit = search_file(path, opts, &e, false, PathOrigin::Explicit, &mut scratch, &mut sink, &mut ctx, SinkMode::Buffer).map_err(|e| match e { rt::OneOf2::A(e) => rt::OneOf3::A(e), rt::OneOf2::B(e) => rt::OneOf3::B(e) })?;
Ok((hit, sink))
}

/// `body` padded with non-matching 64-byte `z` lines to exactly `size` bytes.
pub(crate) fn named_padded(body: &[u8], size: u64) -> Bytes {
let mut b: Bytes = Bytes::with_capacity(size as usize);
rt::push_bytes(&mut b, body);
while b.len() as u64 + 64 <= size {
for _k in 0u64..63 {
rt::push_byte(&mut b, 122);
}
rt::push_byte(&mut b, NL);
}
if (b.len() as u64) < size {
while b.len() as u64 + 1 < size {
rt::push_byte(&mut b, 122);
}
rt::push_byte(&mut b, NL);
}
b
}

/// The reporter's file with a matching NUL line: `needle 1..10000`, `needle \0 nul` (NUL at
/// 118901), `needle 10001..10100`.
pub(crate) fn named_late2() -> Bytes {
let mut b: Bytes = Bytes::new();
named_needles(&mut b, 1, 10001);
rt::push_bytes(&mut b, b"needle \x00 nul\n");
named_needles(&mut b, 10001, 10101);
b
}

/// `count` copies of a 64-byte line: 63 `fill` bytes and a newline.
pub(crate) fn named_lines64(out: &mut Bytes, fill: u8, count: u64) {
for _i in 0..count {
for _k in 0u64..63 {
rt::push_byte(out, fill);
}
rt::push_byte(out, NL);
}
}

#[test]
fn homebrew_tap_36_a_mapped_named_file_with_a_nul_past_64_kib_prints_every_match_like_rg() {
rt::testing::check(|| {
{
let _layer_281 = rt::tasks::deterministic();
let _layer_282 = rt::sys::SystemFs::provide();

let root: Str = rt::os::temp_dir("/tmp", "b2_bgrep_n36_late")?;
let end_280__ = 'defer_280: {
let body: Bytes = named_late();
let late: Bytes = match named_put(&root, b"late.txt", &body) { Ok(v) => v, Err(e) => break 'defer_280 Err(e.into()) };
// Mapped (Linux default, `--mmap`): the NUL at 118898 is past the mapped check, so all 10100
// matches print and no notice follows.
let mut want_map: Bytes = Bytes::new();
named_needles(&mut want_map, 1, 10101);
let got_map: Bytes = match named_search(&late, &named_opts(MmapMode::Always)) { Ok(v) => v, Err(e) => break 'defer_280 Err(e.into()) };
assert!(&got_map == &want_map);
// Read buffer (`--no-mmap`, macOS): lines 1..5553 fill the first 64 KiB read; the next read
// holds the NUL, so ripgrep prints the notice instead of any match from it on.
let mut want_read: Bytes = Bytes::new();
named_needles(&mut want_read, 1, 5554);
let notice: Bytes = named_notice(118898);
rt::push_bytes(&mut want_read, &notice);
let got_read: Bytes = match named_search(&late, &named_opts(MmapMode::Never)) { Ok(v) => v, Err(e) => break 'defer_280 Err(e.into()) };
assert!(&got_read == &want_read);
Ok(())
};
t_cleanup(&root);
end_280__
}
});
}

#[test]
fn homebrew_tap_36_the_mapped_check_ends_at_64_kib_a_nul_at_65535_is_binary_at_65536_is_text() {
rt::testing::check(|| {
{
let _layer_284 = rt::tasks::deterministic();
let _layer_285 = rt::sys::SystemFs::provide();

let root: Str = rt::os::temp_dir("/tmp", "b2_bgrep_n36_edge")?;
let end_283__ = 'defer_283: {
let body_last: Bytes = named_nul_at(65535, b"filler");
let at_last: Bytes = match named_put(&root, b"at65535.txt", &body_last) { Ok(v) => v, Err(e) => break 'defer_283 Err(e.into()) };
let body_past: Bytes = named_nul_at(65536, b"filler");
let past: Bytes = match named_put(&root, b"at65536.txt", &body_past) { Ok(v) => v, Err(e) => break 'defer_283 Err(e.into()) };
let got_last: Bytes = match named_search(&at_last, &named_opts(MmapMode::Always)) { Ok(v) => v, Err(e) => break 'defer_283 Err(e.into()) };
let notice_last: Bytes = named_notice(65535);
assert!(&got_last == &notice_last);
// Past the check the NUL line is plain text, and it is never printed, so nothing stops.
let got_past: Bytes = match named_search(&past, &named_opts(MmapMode::Always)) { Ok(v) => v, Err(e) => break 'defer_283 Err(e.into()) };
let want_past: &[u8] = b"needle after\nneedle after\nneedle after\n";
assert!(&got_past == want_past);
// The read buffer still sees it: its second read starts at the last line end (65529).
let got_read: Bytes = match named_search(&past, &named_opts(MmapMode::Never)) { Ok(v) => v, Err(e) => break 'defer_283 Err(e.into()) };
let notice_past: Bytes = named_notice(65536);
assert!(&got_read == &notice_past);
Ok(())
};
t_cleanup(&root);
end_283__
}
});
}

#[test]
fn homebrew_tap_36_a_mapped_file_stops_at_the_first_printed_line_holding_a_nul_match_or_context() {
rt::testing::check(|| {
{
let _layer_287 = rt::tasks::deterministic();
let _layer_288 = rt::sys::SystemFs::provide();

let root: Str = rt::os::temp_dir("/tmp", "b2_bgrep_n36_printed")?;
let end_286__ = 'defer_286: {
// The NUL line matches: ripgrep prints lines 1..10000, then the notice at that NUL.
let mut body2: Bytes = Bytes::new();
named_needles(&mut body2, 1, 10001);
rt::push_bytes(&mut body2, b"needle \x00 nul\n");
named_needles(&mut body2, 10001, 10101);
let late2: Bytes = match named_put(&root, b"late2.txt", &body2) { Ok(v) => v, Err(e) => break 'defer_286 Err(e.into()) };
let mut want: Bytes = Bytes::new();
named_needles(&mut want, 1, 10001);
let notice2: Bytes = named_notice(118901);
rt::push_bytes(&mut want, &notice2);
let got: Bytes = match named_search(&late2, &named_opts(MmapMode::Always)) { Ok(v) => v, Err(e) => break 'defer_286 Err(e.into()) };
assert!(&got == &want);
// The reporter's NUL line only prints as `-A 1` context, and that is enough to stop.
let body: Bytes = named_late();
let late: Bytes = match named_put(&root, b"late.txt", &body) { Ok(v) => v, Err(e) => break 'defer_286 Err(e.into()) };
let mut ctx_opts: Options = named_opts(MmapMode::Always);
ctx_opts.after = 1;
let mut want_ctx: Bytes = Bytes::new();
named_needles(&mut want_ctx, 1, 10001);
let notice: Bytes = named_notice(118898);
rt::push_bytes(&mut want_ctx, &notice);
let got_ctx: Bytes = match named_search(&late, &ctx_opts) { Ok(v) => v, Err(e) => break 'defer_286 Err(e.into()) };
assert!(&got_ctx == &want_ctx);
// `-v`: the NUL line is the only inverted match, so only the notice prints.
let mut inv_opts: Options = named_opts(MmapMode::Always);
inv_opts.invert = true;
let got_inv: Bytes = match named_search(&late, &inv_opts) { Ok(v) => v, Err(e) => break 'defer_286 Err(e.into()) };
assert!(&got_inv == &notice);
Ok(())
};
t_cleanup(&root);
end_286__
}
});
}

#[test]
fn homebrew_tap_36_a_nul_past_64_kib_keeps_ripgrep_s_verdict_at_and_past_2_mib() {
rt::testing::check(|| {
{
let _layer_291 = rt::tasks::deterministic();
let _layer_292 = rt::sys::SystemFs::provide();

let root: Str = rt::os::temp_dir("/tmp", "b2_bgrep_n36_huge")?;
let end_289__ = 'defer_289: {
let late: Bytes = named_late();
let mut want_map: Bytes = Bytes::new();
named_needles(&mut want_map, 1, 10101);
let mut want_read: Bytes = Bytes::new();
named_needles(&mut want_read, 1, 5554);
let notice: Bytes = named_notice(118898);
rt::push_bytes(&mut want_read, &notice);
// One byte under `HUGE` reads whole; `HUGE` and past stream (and fan out): same verdict.
let sizes: &[u64] = &[HUGE - 1, HUGE, 3 * HUGE / 2];
for i in 0..sizes.len() as u64 {
let body: Bytes = named_padded(&late, sizes[i as usize]);
let path: Bytes = match named_put(&root, b"cliff.txt", &body) { Ok(v) => v, Err(e) => break 'defer_289 Err(e.into()) };
let got_map: Bytes = match named_search(&path, &named_opts(MmapMode::Always)) { Ok(v) => v, Err(e) => break 'defer_289 Err(e.into()) };
assert!(&got_map == &want_map);
let got_read: Bytes = match named_search(&path, &named_opts(MmapMode::Never)) { Ok(v) => v, Err(e) => break 'defer_289 Err(e.into()) };
assert!(&got_read == &want_read);
}
// A matching NUL line in a mapped 2 MiB file still ends the output, as rg's does.
let late2: Bytes = named_late2();
let body2: Bytes = named_padded(&late2, HUGE);
let path2: Bytes = match named_put(&root, b"cliff2.txt", &body2) { Ok(v) => v, Err(e) => break 'defer_289 Err(e.into()) };
let mut want2: Bytes = Bytes::new();
named_needles(&mut want2, 1, 10001);
let notice2: Bytes = named_notice(118901);
rt::push_bytes(&mut want2, &notice2);
let got2: Bytes = match named_search(&path2, &named_opts(MmapMode::Always)) { Ok(v) => v, Err(e) => break 'defer_289 Err(e.into()) };
assert!(&got2 == &want2);
Ok(())
};
t_cleanup(&root);
end_289__
}
});
}

#[test]
fn homebrew_tap_36_u_on_a_mapped_file_stops_at_the_nul_line_and_never_prints_a_raw_nul() {
rt::testing::check(|| {
{
let _layer_294 = rt::tasks::deterministic();
let _layer_295 = rt::sys::SystemFs::provide();

let root: Str = rt::os::temp_dir("/tmp", "b2_bgrep_n36_multi")?;
let end_293__ = 'defer_293: {
let body: Bytes = named_late2();
let late2: Bytes = match named_put(&root, b"late2.txt", &body) { Ok(v) => v, Err(e) => break 'defer_293 Err(e.into()) };
let mut o: Options = named_opts(MmapMode::Always);
o.multiline = true;
let mut want: Bytes = Bytes::new();
named_needles(&mut want, 1, 10001);
let notice: Bytes = named_notice(118901);
rt::push_bytes(&mut want, &notice);
let got: Bytes = match named_search(&late2, &o) { Ok(v) => v, Err(e) => break 'defer_293 Err(e.into()) };
assert!(&got == &want);
Ok(())
};
t_cleanup(&root);
end_293__
}
});
}

#[test]
fn homebrew_tap_36_a_utf_8_bom_file_s_read_buffer_starts_past_the_stripped_mark() {
rt::testing::check(|| {
{
let _layer_299 = rt::tasks::deterministic();
let _layer_300 = rt::sys::SystemFs::provide();

let root: Str = rt::os::temp_dir("/tmp", "b2_bgrep_n36_bom")?;
let end_296__ = 'defer_296: {
// After the mark, 1023 `y` lines and `x..xzz` fill ripgrep's first 64 KiB buffer exactly;
// the next buffer holds the NUL (65603 past the mark). No line is `zz`.
let mut b: Bytes = Bytes::new();
rt::push_bytes(&mut b, b"\xEF\xBB\xBF");
named_lines64(&mut b, 121, 1023);
for _k in 0u64..61 {
rt::push_byte(&mut b, 120);
}
rt::push_bytes(&mut b, b"zz\n");
named_lines64(&mut b, 121, 1);
rt::push_bytes(&mut b, b"yy \x00 yy\nneedle tail\n");
let path: Bytes = match named_put(&root, b"bomroll.txt", &b) { Ok(v) => v, Err(e) => break 'defer_296 Err(e.into()) };
let modes: &[MmapMode] = &[MmapMode::Never, MmapMode::Always];
for i in 0..modes.len() as u64 {
// The buffer is checked from its own start, never from 3 bytes back inside `x..xzz`.
let mut zz: Options = named_opts(modes[i as usize]);
zz.query = Str::lit("zz");
zz.patterns = vec![Str::lit("zz")];
zz.line_regexp = true;
let (hit_zz, got_zz) = match named_hit(&path, &zz) { Ok(v) => v, Err(e) => break 'defer_296 Err(e.into()) };
assert!(!hit_zz.matched && got_zz.is_empty());
let got: Bytes = match named_search(&path, &named_opts(modes[i as usize])) { Ok(v) => v, Err(e) => break 'defer_296 Err(e.into()) };
let notice: Bytes = named_notice(65603);
assert!(&got == &notice);
}
Ok(())
};
t_cleanup(&root);
end_296__
}
});
}

/// `prefix`, 70000 `x` bytes and a newline, then `suffix`: the late-NUL bodies below.
pub(crate) fn walked_mmap_body(prefix: &[u8], suffix: &[u8]) -> Bytes {
let mut b: Bytes = Bytes::with_capacity(prefix.len() + 70001 + suffix.len());
rt::push_bytes(&mut b, prefix);
for _i in 0u64..70000 {
rt::push_byte(&mut b, 120);
}
rt::push_byte(&mut b, NL);
rt::push_bytes(&mut b, suffix);
b
}

/// Piped search options for `args` with an explicit map choice and no filename/line prefix.
pub(crate) fn walked_opts(args: &[Str], mmap: MmapMode) -> Result<Options, Fault> {
let mut o: Options = argv_opts(args)?;
o.with_filename = false;
o.line_number = false;
o.color = ColorMode::Never;
o.mmap = mmap;
Ok(o)
}

/// Searches `path` as a walked regular file into a fresh sink.
pub(crate) fn walked_search(path: &[u8], opts: &Options, origin: PathOrigin) -> Result<(FileHit, Bytes), rt::OneOf3<Errno, NotFound, heme_regex::Refused>> {
let e: Engine = Engine::new(opts).map_err(rt::OneOf3::C)?;
let mut scratch: Bytes = Bytes::with_capacity(READ_BLOCK as usize);
let mut sink: Bytes = Bytes::new();
let mut ctx: Ctx = Ctx::new(opts.before, opts.after);
if matches!(file_shape(opts), Shape::Context) {
Ctx::begin_file(&mut ctx);
}
let hit: FileHit = search_file(path, opts, &e, false, origin, &mut scratch, &mut sink, &mut ctx, SinkMode::Buffer).map_err(|e| match e { rt::OneOf2::A(e) => rt::OneOf3::A(e), rt::OneOf2::B(e) => rt::OneOf3::B(e) })?;
Ok((hit, sink))
}

#[test]
fn walked_files_under_mmap_follow_ripgrep_late_nul_semantics() {
rt::testing::check(|| {
{
let _layer_304 = rt::tasks::deterministic();
let _layer_305 = rt::sys::SystemFs::provide();
let _layer_306 = rt::sys::SystemStdio::provide();

let root: Str = rt::os::temp_dir("/tmp", "b2_bgrep_walk_mmap")?;
let end_302__ = 'defer_302: {
// 1. A NUL line no pattern prints stays invisible under an explicit map, with or without --binary.
let nonmatch_body: Bytes = walked_mmap_body(b"hit1\n", b"hit2\n\0\nhit3\n");
let nonmatch: Bytes = match named_put(&root, b"nonmatch.txt", &nonmatch_body) { Ok(v) => v, Err(e) => break 'defer_302 Err(e.into()) };
let (nm_hit, nm_out_b) = match walked_search(&nonmatch, &(match walked_opts(&[Str::lit("hit")], MmapMode::Always) { Ok(v) => v, Err(e) => break 'defer_302 Err(e.into()) }), PathOrigin::Walked) { Ok(v) => v, Err(e) => break 'defer_302 Err(e.into()) };
let nm_out: Str = rt::text::from_utf8_lossy(&nm_out_b);
assert!(nm_hit.matched && nm_hit.matched_lines == 3);
assert_eq!(&*nm_out, "hit1\nhit2\nhit3\n");
let (nmb_hit, nmb_out_b) = match walked_search(&nonmatch, &(match walked_opts(&[Str::lit("--binary"), Str::lit("hit")], MmapMode::Always) { Ok(v) => v, Err(e) => break 'defer_302 Err(e.into()) }), PathOrigin::Walked) { Ok(v) => v, Err(e) => break 'defer_302 Err(e.into()) };
let nmb_out: Str = rt::text::from_utf8_lossy(&nmb_out_b);
assert!(nmb_hit.matched && nmb_out == "hit1\nhit2\nhit3\n");
let (nmr_hit, nmr_out_b) = match walked_search(&nonmatch, &(match walked_opts(&[Str::lit("hit")], MmapMode::Never) { Ok(v) => v, Err(e) => break 'defer_302 Err(e.into()) }), PathOrigin::Walked) { Ok(v) => v, Err(e) => break 'defer_302 Err(e.into()) };
let nmr_out: Str = rt::text::from_utf8_lossy(&nmr_out_b);
assert!(nmr_hit.matched && nmr_out.contains("hit1\n"));
assert!(nmr_out.contains("WARNING: stopped searching binary file after match"));
assert!(!nmr_out.contains("hit2") && !nmr_out.contains("hit3"));
// 2. Only a match on the printed NUL line: mapped walked files report nothing.
let only_nul_body: Bytes = walked_mmap_body(b"", b"hit2\0bad\nhit3\n");
let only_nul: Bytes = match named_put(&root, b"only_match_nul.txt", &only_nul_body) { Ok(v) => v, Err(e) => break 'defer_302 Err(e.into()) };
let (onn_hit, onn_out_b) = match walked_search(&only_nul, &(match walked_opts(&[Str::lit("hit")], MmapMode::Always) { Ok(v) => v, Err(e) => break 'defer_302 Err(e.into()) }), PathOrigin::Walked) { Ok(v) => v, Err(e) => break 'defer_302 Err(e.into()) };
assert!(!onn_hit.matched && onn_out_b.is_empty());
let (onb_hit, onb_out_b) = match walked_search(&only_nul, &(match walked_opts(&[Str::lit("--binary"), Str::lit("hit")], MmapMode::Always) { Ok(v) => v, Err(e) => break 'defer_302 Err(e.into()) }), PathOrigin::Walked) { Ok(v) => v, Err(e) => break 'defer_302 Err(e.into()) };
let onb_out: Str = rt::text::from_utf8_lossy(&onb_out_b);
assert!(onb_hit.matched && onb_out.contains("binary file matches"));
// 3. A match before the printed NUL line: without --binary stop after it with the warning;
//    with --binary the same stop reports the binary notice.
let after_body: Bytes = walked_mmap_body(b"hit1\n", b"hit2\0bad\nhit3\n");
let after_nul: Bytes = match named_put(&root, b"after_hit_nul.txt", &after_body) { Ok(v) => v, Err(e) => break 'defer_302 Err(e.into()) };
let (anh_hit, anh_out_b) = match walked_search(&after_nul, &(match walked_opts(&[Str::lit("hit")], MmapMode::Always) { Ok(v) => v, Err(e) => break 'defer_302 Err(e.into()) }), PathOrigin::Walked) { Ok(v) => v, Err(e) => break 'defer_302 Err(e.into()) };
let anh_out: Str = rt::text::from_utf8_lossy(&anh_out_b);
assert!(anh_hit.matched && anh_out.contains("hit1\n"));
assert!(anh_out.contains("WARNING: stopped searching binary file after match (found \"\\0\" byte around offset 70010)"));
assert!(!anh_out.contains("hit2") && !anh_out.contains("hit3"));
let (anb_hit, anb_out_b) = match walked_search(&after_nul, &(match walked_opts(&[Str::lit("--binary"), Str::lit("hit")], MmapMode::Always) { Ok(v) => v, Err(e) => break 'defer_302 Err(e.into()) }), PathOrigin::Walked) { Ok(v) => v, Err(e) => break 'defer_302 Err(e.into()) };
let anb_out: Str = rt::text::from_utf8_lossy(&anb_out_b);
assert!(anb_hit.matched && anb_out.contains("hit1\n"));
assert!(anb_out.contains("binary file matches (found \"\\0\" byte around offset 70010)"));
assert!(!anb_out.contains("hit2") && !anb_out.contains("hit3"));
// 4. -B 1 still prints the context line owed before the NUL match line, with no notice.
let b1_body: Bytes = walked_mmap_body(b"", b"ctx_before\nhit2\0bad\n");
let b1: Bytes = match named_put(&root, b"only_match_nul_b1.txt", &b1_body) { Ok(v) => v, Err(e) => break 'defer_302 Err(e.into()) };
let b1_opts: Options = match walked_opts(&[Str::lit("-B"), Str::lit("1"), Str::lit("hit")], MmapMode::Always) { Ok(v) => v, Err(e) => break 'defer_302 Err(e.into()) };
let (b1_hit, b1_out_b) = match walked_search(&b1, &b1_opts, PathOrigin::Walked) { Ok(v) => v, Err(e) => break 'defer_302 Err(e.into()) };
let b1_out: Str = rt::text::from_utf8_lossy(&b1_out_b);
assert!(!b1_hit.matched && b1_out.contains("ctx_before"));
assert!(!b1_out.contains("WARNING") && !b1_out.contains("binary"));
// 5. A UTF-8 BOM is not mapped by ripgrep: walked files follow the read buffer instead.
let bom_body: Bytes = walked_mmap_body(b"\xEF\xBB\xBFhit1\n", b"hit2\n\0\nhit3\n");
let bom_path: Bytes = match named_put(&root, b"bom_nonmatch.txt", &bom_body) { Ok(v) => v, Err(e) => break 'defer_302 Err(e.into()) };
let (bom_hit, bom_out_b) = match walked_search(&bom_path, &(match walked_opts(&[Str::lit("hit")], MmapMode::Always) { Ok(v) => v, Err(e) => break 'defer_302 Err(e.into()) }), PathOrigin::Walked) { Ok(v) => v, Err(e) => break 'defer_302 Err(e.into()) };
let bom_out: Str = rt::text::from_utf8_lossy(&bom_out_b);
assert!(bom_hit.matched && bom_out.contains("hit1"));
assert!(bom_out.contains("WARNING: stopped searching binary file after match"));
assert!(!bom_out.contains("hit3"));
// 6. JSON reports binary_offset and stops a walked non---binary search at the printed NUL line;
//    --binary scans on past it.
let (aj_hit, aj_out_b) = match walked_search(&after_nul, &(match walked_opts(&[Str::lit("--json"), Str::lit("hit")], MmapMode::Always) { Ok(v) => v, Err(e) => break 'defer_302 Err(e.into()) }), PathOrigin::Walked) { Ok(v) => v, Err(e) => break 'defer_302 Err(e.into()) };
let aj_out: Str = rt::text::from_utf8_lossy(&aj_out_b);
assert!(aj_hit.matched && aj_out.contains("hit1"));
assert!(aj_out.contains("\"binary_offset\":70010"));
assert!(!aj_out.contains("hit2"));
let (oj_hit, oj_out_b) = match walked_search(&only_nul, &(match walked_opts(&[Str::lit("--json"), Str::lit("hit")], MmapMode::Always) { Ok(v) => v, Err(e) => break 'defer_302 Err(e.into()) }), PathOrigin::Walked) { Ok(v) => v, Err(e) => break 'defer_302 Err(e.into()) };
assert!(!oj_hit.matched && oj_out_b.is_empty());
let (obj_hit, obj_out_b) = match walked_search(&only_nul, &(match walked_opts(&[Str::lit("--binary"), Str::lit("--json"), Str::lit("hit")], MmapMode::Always) { Ok(v) => v, Err(e) => break 'defer_302 Err(e.into()) }), PathOrigin::Walked) { Ok(v) => v, Err(e) => break 'defer_302 Err(e.into()) };
let obj_out: Str = rt::text::from_utf8_lossy(&obj_out_b);
assert!(obj_hit.matched && obj_out.contains("hit2"));
assert!(obj_out.contains("\"binary_offset\":70005"));
// 7. Both real directory walkers (-j1 seq and -j2 sorted/unsorted) agree on these files.
let walk_nm: Str = t_host_join(&root, "walk_nm");
match rt::sys::fs::make_dir_all(&walk_nm) { Ok(v) => v, Err(e) => break 'defer_302 Err(e.into()) };
let _ = match named_put(&walk_nm, b"nonmatch.txt", &nonmatch_body) { Ok(v) => v, Err(e) => break 'defer_302 Err(e.into()) };
let sub_nm: Str = t_host_join(&walk_nm, "sub");
match rt::sys::fs::make_dir_all(&sub_nm) { Ok(v) => v, Err(e) => break 'defer_302 Err(e.into()) };
let _ = match named_put(&sub_nm, b"dummy.txt", b"nothing\n") { Ok(v) => v, Err(e) => break 'defer_302 Err(e.into()) };
let walk_after: Str = t_host_join(&root, "walk_after");
match rt::sys::fs::make_dir_all(&walk_after) { Ok(v) => v, Err(e) => break 'defer_302 Err(e.into()) };
let _ = match named_put(&walk_after, b"after_hit_nul.txt", &after_body) { Ok(v) => v, Err(e) => break 'defer_302 Err(e.into()) };
let sub_after: Str = t_host_join(&walk_after, "sub");
match rt::sys::fs::make_dir_all(&sub_after) { Ok(v) => v, Err(e) => break 'defer_302 Err(e.into()) };
let _ = match named_put(&sub_after, b"dummy.txt", b"nothing\n") { Ok(v) => v, Err(e) => break 'defer_302 Err(e.into()) };
let (w1_nm, _, _, w1_nm_out) = match run_par_dir(&walk_nm, &(match walked_opts(&[Str::lit("hit")], MmapMode::Always) { Ok(v) => v, Err(e) => break 'defer_302 Err(e.into()) }), false, 1) { Ok(v) => v, Err(e) => break 'defer_302 Err(e.into()) };
assert!(w1_nm && w1_nm_out.contains("hit1") && w1_nm_out.contains("hit2") && w1_nm_out.contains("hit3"));
assert!(!w1_nm_out.contains("WARNING") && !w1_nm_out.contains("binary file"));
let mut w2_opts: Options = match argv_opts(&[Str::lit("--sort"), Str::lit("path"), Str::lit("hit")]) { Ok(v) => v, Err(e) => break 'defer_302 Err(e.into()) };
w2_opts.mmap = MmapMode::Always;
let (w2_nm, _, _, w2_nm_out) = match run_par_dir(&walk_nm, &w2_opts, false, 2) { Ok(v) => v, Err(e) => break 'defer_302 Err(e.into()) };
assert!(w2_nm && w2_nm_out.contains("hit1") && w2_nm_out.contains("hit2") && w2_nm_out.contains("hit3"));
assert!(!w2_nm_out.contains("WARNING") && !w2_nm_out.contains("binary file"));
let (u2_nm, _, _, u2_nm_out) = match run_par_dir(&walk_nm, &(match walked_opts(&[Str::lit("hit")], MmapMode::Always) { Ok(v) => v, Err(e) => break 'defer_302 Err(e.into()) }), false, 2) { Ok(v) => v, Err(e) => break 'defer_302 Err(e.into()) };
assert!(u2_nm && u2_nm_out.contains("hit1") && u2_nm_out.contains("hit2") && u2_nm_out.contains("hit3"));
assert!(!u2_nm_out.contains("WARNING") && !u2_nm_out.contains("binary file"));
let (w1_ah, _, _, w1_ah_out) = match run_par_dir(&walk_after, &(match walked_opts(&[Str::lit("hit")], MmapMode::Always) { Ok(v) => v, Err(e) => break 'defer_302 Err(e.into()) }), false, 1) { Ok(v) => v, Err(e) => break 'defer_302 Err(e.into()) };
assert!(w1_ah && w1_ah_out.contains("hit1"));
assert!(w1_ah_out.contains("WARNING: stopped searching binary file after match (found \"\\0\" byte around offset 70010)"));
assert!(!w1_ah_out.contains("hit2") && !w1_ah_out.contains("hit3"));
let mut w2_ah_opts: Options = match argv_opts(&[Str::lit("--sort"), Str::lit("path"), Str::lit("hit")]) { Ok(v) => v, Err(e) => break 'defer_302 Err(e.into()) };
w2_ah_opts.mmap = MmapMode::Always;
let (w2_ah, _, _, w2_ah_out) = match run_par_dir(&walk_after, &w2_ah_opts, false, 2) { Ok(v) => v, Err(e) => break 'defer_302 Err(e.into()) };
assert!(w2_ah && w2_ah_out.contains("hit1"));
assert!(w2_ah_out.contains("WARNING: stopped searching binary file after match (found \"\\0\" byte around offset 70010)"));
assert!(!w2_ah_out.contains("hit2") && !w2_ah_out.contains("hit3"));
let (u2_ah, _, _, u2_ah_out) = match run_par_dir(&walk_after, &(match walked_opts(&[Str::lit("hit")], MmapMode::Always) { Ok(v) => v, Err(e) => break 'defer_302 Err(e.into()) }), false, 2) { Ok(v) => v, Err(e) => break 'defer_302 Err(e.into()) };
assert!(u2_ah && u2_ah_out.contains("hit1"));
assert!(u2_ah_out.contains("WARNING: stopped searching binary file after match (found \"\\0\" byte around offset 70010)"));
assert!(!u2_ah_out.contains("hit2") && !u2_ah_out.contains("hit3"));
// 8. JSON context and --passthru end records keep begin/end balanced and bytes_searched exact.
let (b1j_hit, b1j_out_b) = match walked_search(&b1, &(match walked_opts(&[Str::lit("--json"), Str::lit("-B"), Str::lit("1"), Str::lit("hit")], MmapMode::Always) { Ok(v) => v, Err(e) => break 'defer_302 Err(e.into()) }), PathOrigin::Walked) { Ok(v) => v, Err(e) => break 'defer_302 Err(e.into()) };
let b1j_out: Str = rt::text::from_utf8_lossy(&b1j_out_b);
assert!(!b1j_hit.matched);
assert!(b1j_out.contains("\"type\":\"begin\"") && b1j_out.contains("\"type\":\"context\"") && b1j_out.contains("\"type\":\"end\""));
assert!(b1j_out.contains("\"binary_offset\":70016"));
assert!(b1j_out.contains("\"searches_with_match\":0") && b1j_out.contains("\"bytes_searched\":70016"));
assert!(b1j_hit.searched == 70016 && b1j_hit.bytes_printed > 0);
let pt_body: Bytes = walked_mmap_body(b"", b"bad\0line\nhit2\n");
let pt_path: Bytes = match named_put(&root, b"passthru_nul.txt", &pt_body) { Ok(v) => v, Err(e) => break 'defer_302 Err(e.into()) };
let (pt_hit, pt_out_b) = match walked_search(&pt_path, &(match walked_opts(&[Str::lit("--json"), Str::lit("--passthru"), Str::lit("hit")], MmapMode::Always) { Ok(v) => v, Err(e) => break 'defer_302 Err(e.into()) }), PathOrigin::Walked) { Ok(v) => v, Err(e) => break 'defer_302 Err(e.into()) };
let pt_out: Str = rt::text::from_utf8_lossy(&pt_out_b);
assert!(!pt_hit.matched);
assert!(pt_out.contains("\"type\":\"begin\"") && pt_out.contains("\"type\":\"end\""));
assert!(pt_out.contains("\"binary_offset\":70004") && pt_out.contains("\"searches_with_match\":0") && pt_out.contains("\"bytes_searched\":70004"));
assert!(pt_hit.searched == 70004 && pt_hit.bytes_printed > 0);
let ab1_body: Bytes = walked_mmap_body(b"hit1\n", b"ctx_before\nhit2\0bad\n");
let ab1: Bytes = match named_put(&root, b"after_hit_nul_b1.txt", &ab1_body) { Ok(v) => v, Err(e) => break 'defer_302 Err(e.into()) };
let (ab1_hit, ab1_out_b) = match walked_search(&ab1, &(match walked_opts(&[Str::lit("--json"), Str::lit("-B"), Str::lit("1"), Str::lit("hit")], MmapMode::Always) { Ok(v) => v, Err(e) => break 'defer_302 Err(e.into()) }), PathOrigin::Walked) { Ok(v) => v, Err(e) => break 'defer_302 Err(e.into()) };
let ab1_out: Str = rt::text::from_utf8_lossy(&ab1_out_b);
assert!(ab1_hit.matched && ab1_hit.searched == 70021);
assert!(ab1_out.contains("\"bytes_searched\":70021") && ab1_out.contains("\"binary_offset\":70021"));
assert!(!ab1_out.contains("hit2"));
assert!(ab1_out.contains(&*rt::text(&[&"\"bytes_printed\":", &ab1_hit.bytes_printed])));
let end_at: u64 = rt::bytes::find(&ab1_out_b, 0, ab1_out_b.len() as u64, b"{\"type\":\"end\"");
assert!(end_at > 0 && ab1_hit.bytes_printed == end_at);
let (ons_hit, _ons_out) = match walked_search(&only_nul, &(match walked_opts(&[Str::lit("--stats"), Str::lit("hit")], MmapMode::Always) { Ok(v) => v, Err(e) => break 'defer_302 Err(e.into()) }), PathOrigin::Walked) { Ok(v) => v, Err(e) => break 'defer_302 Err(e.into()) };
assert_eq!(ons_hit.searched, 70005);
let (ahs_hit, _ahs_out) = match walked_search(&after_nul, &(match walked_opts(&[Str::lit("--stats"), Str::lit("hit")], MmapMode::Always) { Ok(v) => v, Err(e) => break 'defer_302 Err(e.into()) }), PathOrigin::Walked) { Ok(v) => v, Err(e) => break 'defer_302 Err(e.into()) };
assert_eq!(ahs_hit.searched, 70010);
let huge_dir: Str = t_host_join(&root, "walk_huge_nul");
match rt::sys::fs::make_dir_all(&huge_dir) { Ok(v) => v, Err(e) => break 'defer_302 Err(e.into()) };
let huge_sub: Str = t_host_join(&huge_dir, "sub");
match rt::sys::fs::make_dir_all(&huge_sub) { Ok(v) => v, Err(e) => break 'defer_302 Err(e.into()) };
let _ = match named_put(&huge_sub, b"dummy.txt", b"nothing\n") { Ok(v) => v, Err(e) => break 'defer_302 Err(e.into()) };
let mut huge_body: Bytes = Bytes::with_capacity((HUGE + 4096) as usize);
rt::push_bytes(&mut huge_body, "hit_start\n".as_bytes());
let huge_x: Vec<u8> = vec![120; HUGE as usize];
rt::push_bytes(&mut huge_body, &huge_x);
rt::push_bytes(&mut huge_body, "\n\0\n".as_bytes());
let huge_tail: Str = Str::lit("hit_tail_0123456789abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789abcdefghij\n");
for _i in 0u64..500 {
rt::push_bytes(&mut huge_body, huge_tail.as_bytes());
}
rt::push_bytes(&mut huge_body, "hit_end\n".as_bytes());
let _ = match named_put(&huge_dir, b"huge_mm.txt", &huge_body) { Ok(v) => v, Err(e) => break 'defer_302 Err(e.into()) };
let mut huge_opts: Options = match argv_opts(&[Str::lit("--sort"), Str::lit("path"), Str::lit("hit")]) { Ok(v) => v, Err(e) => break 'defer_302 Err(e.into()) };
huge_opts.mmap = MmapMode::Always;
let (huge_m, _, _, huge_out) = match run_par_dir(&huge_dir, &huge_opts, false, 2) { Ok(v) => v, Err(e) => break 'defer_302 Err(e.into()) };
assert!(huge_m && huge_out.contains("hit_start") && huge_out.contains("hit_tail_0123") && huge_out.contains("hit_end"));
assert!(!huge_out.contains("WARNING:") && !huge_out.contains("binary file matches"));
let huge_start_at: u64 = match rt::text::find(&huge_out, "hit_start") { Ok(v) => v, Err(e) => break 'defer_302 Err(e.into()) };
let huge_end_at: u64 = match rt::text::find(&huge_out, "hit_end") { Ok(v) => v, Err(e) => break 'defer_302 Err(e.into()) };
assert!(huge_start_at < huge_end_at);
let huge_dir2: Str = t_host_join(&root, "walk_huge_stop");
match rt::sys::fs::make_dir_all(&huge_dir2) { Ok(v) => v, Err(e) => break 'defer_302 Err(e.into()) };
let huge_sub2: Str = t_host_join(&huge_dir2, "sub");
match rt::sys::fs::make_dir_all(&huge_sub2) { Ok(v) => v, Err(e) => break 'defer_302 Err(e.into()) };
let _ = match named_put(&huge_sub2, b"dummy.txt", b"nothing\n") { Ok(v) => v, Err(e) => break 'defer_302 Err(e.into()) };
let mut huge_stop_body: Bytes = Bytes::with_capacity((HUGE + 64) as usize);
rt::push_bytes(&mut huge_stop_body, "hit_before\n".as_bytes());
rt::push_bytes(&mut huge_stop_body, &huge_x);
rt::push_bytes(&mut huge_stop_body, "\nhit_nul\0bad\nhit_after\n".as_bytes());
let _ = match named_put(&huge_dir2, b"huge_stop.txt", &huge_stop_body) { Ok(v) => v, Err(e) => break 'defer_302 Err(e.into()) };
let mut huge_stop_opts: Options = match argv_opts(&[Str::lit("--sort"), Str::lit("path"), Str::lit("hit")]) { Ok(v) => v, Err(e) => break 'defer_302 Err(e.into()) };
huge_stop_opts.mmap = MmapMode::Always;
let (huge_stop_m, _, _, huge_stop_out) = match run_par_dir(&huge_dir2, &huge_stop_opts, false, 2) { Ok(v) => v, Err(e) => break 'defer_302 Err(e.into()) };
assert!(huge_stop_m && huge_stop_out.contains("hit_before"));
assert!(huge_stop_out.contains("WARNING: stopped searching binary file after match"));
assert!(!huge_stop_out.contains("hit_nul") && !huge_stop_out.contains("hit_after"));
Ok(())
};
t_cleanup(&root);
end_302__
}
});
}

#[test]
fn read_append_with_zero_cap_preserves_buffers_and_file_offset_and_caps_zero_spare_reads() {
rt::testing::check(|| {
{
let _layer_311 = rt::sys::SystemFs::provide();
let _layer_312 = rt::sys::SystemEnv::provide();

let payload: &[u8] = b"0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdefXYZ";
let tf: TempFile = rt::TempFile::create("b2_bgrep_read_append_zero")?;
let path: Str = tf.path();
let w_err: Option<IoError> = match 'try_307: {
match tf.write_all(payload) { Ok(v) => v, Err(e) => break 'try_307 Err(e) };
Ok(None)
} { Ok(v) => v, Err(e) => Some(e.clone()), };
if let Some(e) = &w_err {
rt::TempFile::remove(tf);
return Err(e.clone().into());
}
let end_308__ = 'defer_308: {
match rt::TempFile::close(tf) { Ok(v) => v, Err(e) => break 'defer_308 Err(e.into()) };
let fd: Fd = match rt::os::open(&path, rt::os::O_RDONLY, 0) { Ok(v) => v, Err(e) => break 'defer_308 Err(e.into()) };
let end_309__ = 'defer_309: {
// New buffer (cap == 0) with spare == 0, count == 0: must not grow or advance fd.
let mut fresh: Bytes = Bytes::new();
assert_eq!(match read_append(fd, &mut fresh, 0, 0) { Ok(v) => v, Err(e) => break 'defer_309 Err(e.into()) }, 0);
assert!(fresh.is_empty() && fresh.capacity() == 0);
assert_eq!(match fd.lseek(0, rt::os::SEEK_CUR) { Ok(v) => v, Err(e) => break 'defer_309 Err(e.into()) }, 0);
// Full buffer (len == cap) with spare == 0, count == 0: must not grow or advance fd.
let mut full: Bytes = Bytes::with_capacity(4);
rt::push_bytes(&mut full, b"PRE:");
while full.len() < full.capacity() {
rt::push_byte(&mut full, 46);
}
let full_len0: u64 = full.len() as u64;
let full_cap0: u64 = full.capacity() as u64;
assert!(full_len0 == full_cap0 && full_cap0 >= 4);
assert_eq!(match read_append(fd, &mut full, 0, 0) { Ok(v) => v, Err(e) => break 'defer_309 Err(e.into()) }, 0);
assert!(full.len() as u64 == full_len0 && full.capacity() as u64 == full_cap0);
assert_eq!(match fd.lseek(0, rt::os::SEEK_CUR) { Ok(v) => v, Err(e) => break 'defer_309 Err(e.into()) }, 0);
// Buffer with existing spare and count == 0: must not read or advance fd.
let mut spare_buf: Bytes = Bytes::with_capacity(16);
let spare_cap0: u64 = spare_buf.capacity() as u64;
assert_eq!(match read_append(fd, &mut spare_buf, 0, 0) { Ok(v) => v, Err(e) => break 'defer_309 Err(e.into()) }, 0);
assert!(spare_buf.is_empty() && spare_buf.capacity() as u64 == spare_cap0);
assert_eq!(match fd.lseek(0, rt::os::SEEK_CUR) { Ok(v) => v, Err(e) => break 'defer_309 Err(e.into()) }, 0);
// New buffer with spare == 0, count == 1: must cap at 1 byte even though grow allocates >= 64.
let mut one: Bytes = Bytes::new();
assert_eq!(match read_append(fd, &mut one, 0, 1) { Ok(v) => v, Err(e) => break 'defer_309 Err(e.into()) }, 1);
assert!(one.len() == 1 && (&one)[0] == 48);
assert_eq!(match fd.lseek(0, rt::os::SEEK_CUR) { Ok(v) => v, Err(e) => break 'defer_309 Err(e.into()) }, 1);
// Full buffer with spare == 0, count == 1: must also cap at 1 byte and preserve prefix.
assert_eq!(match read_append(fd, &mut full, 0, 1) { Ok(v) => v, Err(e) => break 'defer_309 Err(e.into()) }, 1);
assert!(full.len() as u64 == full_len0 + 1 && (&full)[full_len0 as usize] == 49);
assert!(&full[..4] == b"PRE:");
assert_eq!(match fd.lseek(0, rt::os::SEEK_CUR) { Ok(v) => v, Err(e) => break 'defer_309 Err(e.into()) }, 2);
// Subsequent zero-cap read at a non-zero offset preserves that offset.
assert_eq!(match read_append(fd, &mut fresh, 0, 0) { Ok(v) => v, Err(e) => break 'defer_309 Err(e.into()) }, 0);
assert!(fresh.is_empty() && fresh.capacity() == 0);
assert_eq!(match fd.lseek(0, rt::os::SEEK_CUR) { Ok(v) => v, Err(e) => break 'defer_309 Err(e.into()) }, 2);
// Non-zero spare with zero cap also preserves the file offset.
let mut reserved: Bytes = Bytes::new();
assert_eq!(match read_append(fd, &mut reserved, 16, 0) { Ok(v) => v, Err(e) => break 'defer_309 Err(e.into()) }, 0);
assert_eq!(reserved.len() as u64, 0);
assert_eq!(match fd.lseek(0, rt::os::SEEK_CUR) { Ok(v) => v, Err(e) => break 'defer_309 Err(e.into()) }, 2);
Ok(())
};
rt::os::close_quiet(fd);
end_309__
};
rt::os::unlink_quiet(&path);
end_308__
}
});
}

#[test]
fn nul_byte_parity_walked_mmap_summary_modes_buffered_late_nul_and_b_c_line_1() {
rt::testing::check(|| {
{
let _layer_323 = rt::sys::SystemFs::provide();
let _layer_324 = rt::sys::SystemProcess::provide();
let _layer_325 = rt::sys::SystemStdio::provide();

let root: Str = rt::os::temp_dir("/tmp", "bgrep_nul_parity")?;
let end_313__ = 'defer_313: {
// 1. Walked file with NUL past 64 KiB under explicit `--mmap`.
let p_after: Str = rt::path::join(&root, "after.bin");
let mut b_after: Vec<u8> = Vec::with_capacity(105000);
for _i in 0u64..20000 {
push_s(&mut b_after, "line\n");
}
push_s(&mut b_after, "HIT\nbad");
let nul_after: u64 = b_after.len() as u64;
b_after.push(0);
push_s(&mut b_after, "x\n");
match rt::sys::fs::write(&p_after, &b_after) { Ok(v) => v, Err(e) => break 'defer_313 Err(e.into()) };
let p_before: Str = rt::path::join(&root, "before.bin");
let mut b_before: Vec<u8> = Vec::with_capacity(105000);
for _i in 0u64..20000 {
push_s(&mut b_before, "line\n");
}
push_s(&mut b_before, "bad");
b_before.push(0);
push_s(&mut b_before, "x\nHIT\n");
match rt::sys::fs::write(&p_before, &b_before) { Ok(v) => v, Err(e) => break 'defer_313 Err(e.into()) };
let p_both: Str = rt::path::join(&root, "both.bin");
let mut b_both: Vec<u8> = Vec::with_capacity(80000);
for _i in 0u64..35000 {
push_s(&mut b_both, "a\n");
}
push_s(&mut b_both, "HIT");
b_both.push(0);
push_s(&mut b_both, "x\nHIT\n");
match rt::sys::fs::write(&p_both, &b_both) { Ok(v) => v, Err(e) => break 'defer_313 Err(e.into()) };
// `-c`, `--count-matches`, `-l`, `-q`, and `--files-without-match` when the NUL is not on a delivered line.
let (h_c, o_c) = match t_search(&p_after, &[Str::lit("-j1"), Str::lit("--mmap"), Str::lit("-I"), Str::lit("-c"), Str::lit("HIT")], PathOrigin::Walked) { Ok(v) => v, Err(e) => break 'defer_313 Err(e.into()) };
assert!(h_c.matched && o_c == "1\n");
let (h_cm, o_cm) = match t_search(&p_after, &[Str::lit("-j1"), Str::lit("--mmap"), Str::lit("-I"), Str::lit("--count-matches"), Str::lit("HIT")], PathOrigin::Walked) { Ok(v) => v, Err(e) => break 'defer_313 Err(e.into()) };
assert!(h_cm.matched && o_cm == "1\n");
let (h_l, o_l) = match t_search(&p_after, &[Str::lit("-j1"), Str::lit("--mmap"), Str::lit("-l"), Str::lit("HIT")], PathOrigin::Walked) { Ok(v) => v, Err(e) => break 'defer_313 Err(e.into()) };
assert!(h_l.matched && o_l == rt::text(&[&p_after, &"\n"]));
let (h_q, o_q) = match t_search(&p_after, &[Str::lit("-j1"), Str::lit("--mmap"), Str::lit("-q"), Str::lit("HIT")], PathOrigin::Walked) { Ok(v) => v, Err(e) => break 'defer_313 Err(e.into()) };
assert!(h_q.matched && o_q.is_empty());
let (h_fwm_hit, o_fwm_hit) = match t_search(&p_after, &[Str::lit("-j1"), Str::lit("--mmap"), Str::lit("--files-without-match"), Str::lit("HIT")], PathOrigin::Walked) { Ok(v) => v, Err(e) => break 'defer_313 Err(e.into()) };
assert!(!h_fwm_hit.matched && o_fwm_hit.is_empty());
let (h_fwm_miss, o_fwm_miss) = match t_search(&p_after, &[Str::lit("-j1"), Str::lit("--mmap"), Str::lit("--files-without-match"), Str::lit("NOPE")], PathOrigin::Walked) { Ok(v) => v, Err(e) => break 'defer_313 Err(e.into()) };
assert!(h_fwm_miss.matched && o_fwm_miss == rt::text(&[&p_after, &"\n"]));
// Delivered context line holding a NUL suppresses `-c`; `-l`/`-q` keep an earlier match
// unless `--stats` disables early exit (then binary quit clears `matched` and keeps counts).
let (h_ac, o_ac) = match t_search(&p_after, &[Str::lit("-j1"), Str::lit("--mmap"), Str::lit("-I"), Str::lit("-A1"), Str::lit("-c"), Str::lit("HIT")], PathOrigin::Walked) { Ok(v) => v, Err(e) => break 'defer_313 Err(e.into()) };
assert!(!h_ac.matched && o_ac.is_empty());
let (h_al, o_al) = match t_search(&p_after, &[Str::lit("-j1"), Str::lit("--mmap"), Str::lit("-A1"), Str::lit("-l"), Str::lit("HIT")], PathOrigin::Walked) { Ok(v) => v, Err(e) => break 'defer_313 Err(e.into()) };
assert!(h_al.matched && o_al == rt::text(&[&p_after, &"\n"]));
let (h_aq, o_aq) = match t_search(&p_after, &[Str::lit("-j1"), Str::lit("--mmap"), Str::lit("-A1"), Str::lit("-q"), Str::lit("HIT")], PathOrigin::Walked) { Ok(v) => v, Err(e) => break 'defer_313 Err(e.into()) };
assert!(h_aq.matched && o_aq.is_empty());
let (h_als, o_als) = match t_search(&p_after, &[Str::lit("-j1"), Str::lit("--mmap"), Str::lit("-A1"), Str::lit("-l"), Str::lit("--stats"), Str::lit("HIT")], PathOrigin::Walked) { Ok(v) => v, Err(e) => break 'defer_313 Err(e.into()) };
assert!(!h_als.matched && o_als.is_empty() && h_als.matched_lines == 1 && h_als.matches == 1);
let (h_aqs, o_aqs) = match t_search(&p_after, &[Str::lit("-j1"), Str::lit("--mmap"), Str::lit("-A1"), Str::lit("-q"), Str::lit("--stats"), Str::lit("HIT")], PathOrigin::Walked) { Ok(v) => v, Err(e) => break 'defer_313 Err(e.into()) };
assert!(!h_aqs.matched && o_aqs.is_empty() && h_aqs.matched_lines == 1 && h_aqs.matches == 1);
let (h_bc_ok, o_bc_ok) = match t_search(&p_before, &[Str::lit("-j1"), Str::lit("--mmap"), Str::lit("-I"), Str::lit("-c"), Str::lit("HIT")], PathOrigin::Walked) { Ok(v) => v, Err(e) => break 'defer_313 Err(e.into()) };
assert!(h_bc_ok.matched && o_bc_ok == "1\n");
let (h_bc_skip, o_bc_skip) = match t_search(&p_before, &[Str::lit("-j1"), Str::lit("--mmap"), Str::lit("-I"), Str::lit("-B1"), Str::lit("-c"), Str::lit("HIT")], PathOrigin::Walked) { Ok(v) => v, Err(e) => break 'defer_313 Err(e.into()) };
assert!(!h_bc_skip.matched && o_bc_skip.is_empty());
// Count modes and inverted `-l` also suppress output while retaining `--stats` counts.
let (h_acs, o_acs) = match t_search(&p_after, &[Str::lit("-j1"), Str::lit("--mmap"), Str::lit("-I"), Str::lit("-A1"), Str::lit("-c"), Str::lit("--stats"), Str::lit("HIT")], PathOrigin::Walked) { Ok(v) => v, Err(e) => break 'defer_313 Err(e.into()) };
assert!(!h_acs.matched && o_acs.is_empty() && h_acs.matched_lines == 1 && h_acs.matches == 1 && h_acs.searched == 100004);
let (h_m1ls, o_m1ls) = match t_search(&p_after, &[Str::lit("-j1"), Str::lit("--mmap"), Str::lit("-m1"), Str::lit("-A1"), Str::lit("-l"), Str::lit("--stats"), Str::lit("HIT")], PathOrigin::Walked) { Ok(v) => v, Err(e) => break 'defer_313 Err(e.into()) };
assert!(!h_m1ls.matched && o_m1ls.is_empty() && h_m1ls.matched_lines == 1 && h_m1ls.searched == 100004);
let (h_m1qs, o_m1qs) = match t_search(&p_after, &[Str::lit("-j1"), Str::lit("--mmap"), Str::lit("-m1"), Str::lit("-A1"), Str::lit("-q"), Str::lit("--stats"), Str::lit("HIT")], PathOrigin::Walked) { Ok(v) => v, Err(e) => break 'defer_313 Err(e.into()) };
assert!(!h_m1qs.matched && o_m1qs.is_empty() && h_m1qs.matched_lines == 1 && h_m1qs.searched == 100004);
let (h_lvs, o_lvs) = match t_search(&p_after, &[Str::lit("-j1"), Str::lit("--mmap"), Str::lit("-l"), Str::lit("-v"), Str::lit("--stats"), Str::lit("HIT")], PathOrigin::Walked) { Ok(v) => v, Err(e) => break 'defer_313 Err(e.into()) };
assert!(!h_lvs.matched && o_lvs.is_empty() && h_lvs.matched_lines == 20000);
// Walked binary quit under `--files-without-match` inverts to matched (exit 0, empty stdout)
// while keeping `--stats` counts and matching ripgrep's `bytes_searched` cursor.
let (h_fwm_both, o_fwm_both) = match t_search(&p_both, &[Str::lit("-j1"), Str::lit("--mmap"), Str::lit("--files-without-match"), Str::lit("--stats"), Str::lit("HIT")], PathOrigin::Walked) { Ok(v) => v, Err(e) => break 'defer_313 Err(e.into()) };
assert!(h_fwm_both.matched && o_fwm_both.is_empty() && h_fwm_both.searched == 70003);
let (h_fwm_a1, o_fwm_a1) = match t_search(&p_after, &[Str::lit("-j1"), Str::lit("--mmap"), Str::lit("-A1"), Str::lit("--files-without-match"), Str::lit("--stats"), Str::lit("HIT")], PathOrigin::Walked) { Ok(v) => v, Err(e) => break 'defer_313 Err(e.into()) };
assert!(h_fwm_a1.matched && o_fwm_a1.is_empty() && h_fwm_a1.matched_lines == 1 && h_fwm_a1.searched == 100004);
let (h_fwm_b1, o_fwm_b1) = match t_search(&p_before, &[Str::lit("-j1"), Str::lit("--mmap"), Str::lit("-B1"), Str::lit("--files-without-match"), Str::lit("--stats"), Str::lit("HIT")], PathOrigin::Walked) { Ok(v) => v, Err(e) => break 'defer_313 Err(e.into()) };
assert!(h_fwm_b1.matched && o_fwm_b1.is_empty() && h_fwm_b1.searched == 0);
// `--files-without-match` under `--mmap` does not stop after the first clean match: a later
// NUL-bearing matching line still triggers a binary quit (unless `-m1` caps the search).
let p_two: Str = rt::path::join(&root, "two.bin");
let mut b_two: Vec<u8> = Vec::with_capacity(80000);
for _i in 0u64..35000 {
push_s(&mut b_two, "a\n");
}
push_s(&mut b_two, "HIT\nHIT");
b_two.push(0);
push_s(&mut b_two, "x\n");
match rt::sys::fs::write(&p_two, &b_two) { Ok(v) => v, Err(e) => break 'defer_313 Err(e.into()) };
let (h_two, o_two) = match t_search(&p_two, &[Str::lit("-j1"), Str::lit("--mmap"), Str::lit("--files-without-match"), Str::lit("HIT")], PathOrigin::Walked) { Ok(v) => v, Err(e) => break 'defer_313 Err(e.into()) };
assert!(h_two.matched && o_two.is_empty());
let (h_two_q, o_two_q) = match t_search(&p_two, &[Str::lit("-j1"), Str::lit("--mmap"), Str::lit("-q"), Str::lit("--files-without-match"), Str::lit("HIT")], PathOrigin::Walked) { Ok(v) => v, Err(e) => break 'defer_313 Err(e.into()) };
assert!(h_two_q.matched && o_two_q.is_empty());
let (h_two_m1, o_two_m1) = match t_search(&p_two, &[Str::lit("-j1"), Str::lit("--mmap"), Str::lit("-m1"), Str::lit("--files-without-match"), Str::lit("HIT")], PathOrigin::Walked) { Ok(v) => v, Err(e) => break 'defer_313 Err(e.into()) };
assert!(!h_two_m1.matched && o_two_m1.is_empty());
// Quiet precedence over `-c` and with `--json` (which enables stats on the quiet summary).
let (h_qc, o_qc) = match t_search(&p_after, &[Str::lit("-j1"), Str::lit("--mmap"), Str::lit("-q"), Str::lit("-c"), Str::lit("-A1"), Str::lit("HIT")], PathOrigin::Walked) { Ok(v) => v, Err(e) => break 'defer_313 Err(e.into()) };
assert!(h_qc.matched && o_qc.is_empty());
let (h_qj, o_qj) = match t_search(&p_after, &[Str::lit("-j1"), Str::lit("--mmap"), Str::lit("-q"), Str::lit("--json"), Str::lit("-A1"), Str::lit("HIT")], PathOrigin::Walked) { Ok(v) => v, Err(e) => break 'defer_313 Err(e.into()) };
assert!(!h_qj.matched && o_qj.is_empty() && h_qj.matched_lines == 1);
// `-v` and `--passthru` advance the cursor before delivering context, so `searched` is `p.at`.
let p_inv: Str = rt::path::join(&root, "inv.bin");
let mut b_inv: Vec<u8> = Vec::with_capacity(80000);
for _i in 0u64..17500 {
push_s(&mut b_inv, "HIT\n");
}
push_s(&mut b_inv, "HIT");
b_inv.push(0);
push_s(&mut b_inv, "x\nother\n");
match rt::sys::fs::write(&p_inv, &b_inv) { Ok(v) => v, Err(e) => break 'defer_313 Err(e.into()) };
let (h_inv, o_inv) = match t_search(&p_inv, &[Str::lit("-j1"), Str::lit("--mmap"), Str::lit("-I"), Str::lit("-v"), Str::lit("-B1"), Str::lit("-c"), Str::lit("--stats"), Str::lit("HIT")], PathOrigin::Walked) { Ok(v) => v, Err(e) => break 'defer_313 Err(e.into()) };
assert!(!h_inv.matched && o_inv.is_empty() && h_inv.searched == 70003);
let (h_pt, o_pt) = match t_search(&p_before, &[Str::lit("-j1"), Str::lit("--mmap"), Str::lit("-I"), Str::lit("--passthru"), Str::lit("-c"), Str::lit("--stats"), Str::lit("HIT")], PathOrigin::Walked) { Ok(v) => v, Err(e) => break 'defer_313 Err(e.into()) };
assert!(!h_pt.matched && o_pt.is_empty() && h_pt.searched == 100003);
// Exact 64 KiB boundary (match ends at byte 65536, `-A1` NUL in the next read block) via directory walk.
let bdir: Str = rt::path::join(&root, "bnd_dir");
match rt::os::mkdir_all(&bdir) { Ok(v) => v, Err(e) => break 'defer_313 Err(e.into()) };
let mut b_bnd: Vec<u8> = Vec::with_capacity(66000);
for _i in 0u64..32766 {
push_s(&mut b_bnd, "a\n");
}
push_s(&mut b_bnd, "HIT\nbad");
b_bnd.push(0);
push_s(&mut b_bnd, "x\n");
match rt::sys::fs::write(&rt::path::join(&bdir, "bnd.bin"), &b_bnd) { Ok(v) => v, Err(e) => break 'defer_313 Err(e.into()) };
let (bm_l, be_l, bt_l, bs_l) = match run_par_dir(&bdir, &(match t_opts(&[Str::lit("--no-ignore"), Str::lit("--mmap"), Str::lit("-m1"), Str::lit("-A1"), Str::lit("-l"), Str::lit("--stats"), Str::lit("HIT")]) { Ok(v) => v, Err(e) => break 'defer_313 Err(e.into()) }), false, 1) { Ok(v) => v, Err(e) => break 'defer_313 Err(e.into()) };
assert!(!bm_l && !be_l && bt_l.lines == 1 && bs_l.is_empty());
let (bm_q, be_q, bt_q, bs_q) = match run_par_dir(&bdir, &(match t_opts(&[Str::lit("--no-ignore"), Str::lit("--mmap"), Str::lit("-m1"), Str::lit("-A1"), Str::lit("-q"), Str::lit("--stats"), Str::lit("HIT")]) { Ok(v) => v, Err(e) => break 'defer_313 Err(e.into()) }), false, 1) { Ok(v) => v, Err(e) => break 'defer_313 Err(e.into()) };
assert!(!bm_q && !be_q && bt_q.lines == 1 && bs_q.is_empty());
let (bm_f, be_f, _bt_f, bs_f) = match run_par_dir(&bdir, &(match t_opts(&[Str::lit("--no-ignore"), Str::lit("--mmap"), Str::lit("-m1"), Str::lit("-A1"), Str::lit("--files-without-match"), Str::lit("HIT")]) { Ok(v) => v, Err(e) => break 'defer_313 Err(e.into()) }), false, 1) { Ok(v) => v, Err(e) => break 'defer_313 Err(e.into()) };
assert!(bm_f && !be_f && bs_f.is_empty());
let (bm_pl, be_pl, bt_pl, bs_pl) = match run_par_dir(&bdir, &(match t_opts(&[Str::lit("--no-ignore"), Str::lit("--mmap"), Str::lit("--passthru"), Str::lit("-m1"), Str::lit("-l"), Str::lit("--stats"), Str::lit("HIT")]) { Ok(v) => v, Err(e) => break 'defer_313 Err(e.into()) }), false, 1) { Ok(v) => v, Err(e) => break 'defer_313 Err(e.into()) };
assert!(!bm_pl && !be_pl && bt_pl.lines == 1 && bs_pl.is_empty());
let (bm_pc, be_pc, _bt_pc, bs_pc) = match run_par_dir(&bdir, &(match t_opts(&[Str::lit("--no-ignore"), Str::lit("--mmap"), Str::lit("--passthru"), Str::lit("-m1"), Str::lit("-c"), Str::lit("HIT")]) { Ok(v) => v, Err(e) => break 'defer_313 Err(e.into()) }), false, 1) { Ok(v) => v, Err(e) => break 'defer_313 Err(e.into()) };
assert!(!bm_pc && !be_pc && bs_pc.is_empty());
let (bm_pf, be_pf, _bt_pf, bs_pf) = match run_par_dir(&bdir, &(match t_opts(&[Str::lit("--no-ignore"), Str::lit("--mmap"), Str::lit("--passthru"), Str::lit("-m1"), Str::lit("--files-without-match"), Str::lit("HIT")]) { Ok(v) => v, Err(e) => break 'defer_313 Err(e.into()) }), false, 1) { Ok(v) => v, Err(e) => break 'defer_313 Err(e.into()) };
assert!(bm_pf && !be_pf && bs_pf.is_empty());
// Mapped-to-mapped `CHUNK` boundary (undelivered NUL at 64 KiB enters `search_mapped_rest`,
// then `HIT\n` ends exactly at `READ_BLOCK + CHUNK` with `bad\0x\n` in the next chunk).
let mdir: Str = rt::path::join(&root, "mchunk_dir");
match rt::os::mkdir_all(&mdir) { Ok(v) => v, Err(e) => break 'defer_313 Err(e.into()) };
let mut b_mc: Vec<u8> = Vec::with_capacity((READ_BLOCK + CHUNK + 16) as usize);
for _i in 0u64..32768 {
push_s(&mut b_mc, "a\n");
}
push_s(&mut b_mc, "x");
b_mc.push(0);
push_s(&mut b_mc, "y\n");
while b_mc.len() as u64 + 4 < READ_BLOCK + CHUNK {
push_s(&mut b_mc, "a\n");
}
push_s(&mut b_mc, "HIT\nbad");
b_mc.push(0);
push_s(&mut b_mc, "x\n");
match rt::sys::fs::write(&rt::path::join(&mdir, "mchunk.bin"), &b_mc) { Ok(v) => v, Err(e) => break 'defer_313 Err(e.into()) };
let (mm_l, me_l, mt_l, ms_l) = match run_par_dir(&mdir, &(match t_opts(&[Str::lit("--no-ignore"), Str::lit("--mmap"), Str::lit("-m1"), Str::lit("-A1"), Str::lit("-l"), Str::lit("--stats"), Str::lit("HIT")]) { Ok(v) => v, Err(e) => break 'defer_313 Err(e.into()) }), false, 1) { Ok(v) => v, Err(e) => break 'defer_313 Err(e.into()) };
assert!(!mm_l && !me_l && mt_l.lines == 1 && ms_l.is_empty());
let (mm_f, me_f, _mt_f, ms_f) = match run_par_dir(&mdir, &(match t_opts(&[Str::lit("--no-ignore"), Str::lit("--mmap"), Str::lit("-m1"), Str::lit("-A1"), Str::lit("--files-without-match"), Str::lit("HIT")]) { Ok(v) => v, Err(e) => break 'defer_313 Err(e.into()) }), false, 1) { Ok(v) => v, Err(e) => break 'defer_313 Err(e.into()) };
assert!(mm_f && !me_f && ms_f.is_empty());
// Incidental matching context line ending at byte 65536 must not extend an exhausted `-m1 -A2`
// window onto `bad\0x\n` (2 lines after the second `HIT`, 3 lines after the first).
let hdir: Str = rt::path::join(&root, "hh_dir");
match rt::os::mkdir_all(&hdir) { Ok(v) => v, Err(e) => break 'defer_313 Err(e.into()) };
let mut b_hh: Vec<u8> = Vec::with_capacity(66000);
for _i in 0u64..32764 {
push_s(&mut b_hh, "a\n");
}
push_s(&mut b_hh, "HIT\nHIT\na\nbad");
b_hh.push(0);
push_s(&mut b_hh, "x\n");
let p_hh: Str = rt::path::join(&hdir, "hh.bin");
match rt::sys::fs::write(&p_hh, &b_hh) { Ok(v) => v, Err(e) => break 'defer_313 Err(e.into()) };
let (hm_c, he_c, _ht_c, hs_c) = match run_par_dir(&hdir, &(match t_opts(&[Str::lit("--no-ignore"), Str::lit("--mmap"), Str::lit("-I"), Str::lit("-m1"), Str::lit("-A2"), Str::lit("-c"), Str::lit("HIT")]) { Ok(v) => v, Err(e) => break 'defer_313 Err(e.into()) }), false, 1) { Ok(v) => v, Err(e) => break 'defer_313 Err(e.into()) };
assert!(hm_c && !he_c && hs_c == "2\n");
let (hm_l, he_l, ht_l, hs_l) = match run_par_dir(&hdir, &(match t_opts(&[Str::lit("--no-ignore"), Str::lit("--mmap"), Str::lit("-m1"), Str::lit("-A2"), Str::lit("-l"), Str::lit("--stats"), Str::lit("HIT")]) { Ok(v) => v, Err(e) => break 'defer_313 Err(e.into()) }), false, 1) { Ok(v) => v, Err(e) => break 'defer_313 Err(e.into()) };
assert!(hm_l && !he_l && ht_l.lines == 2 && hs_l == rt::text(&[&p_hh, &"\n"]));
let (hm_f, he_f, _ht_f, hs_f) = match run_par_dir(&hdir, &(match t_opts(&[Str::lit("--no-ignore"), Str::lit("--mmap"), Str::lit("-m1"), Str::lit("-A2"), Str::lit("--files-without-match"), Str::lit("HIT")]) { Ok(v) => v, Err(e) => break 'defer_313 Err(e.into()) }), false, 1) { Ok(v) => v, Err(e) => break 'defer_313 Err(e.into()) };
assert!(!hm_f && !he_f && hs_f.is_empty());
// PCRE2 (`-P`) uses the slow line matcher, so `searched` caps at `p.at` on context NULs.
let (h_pcre, o_pcre) = match t_search(&p_before, &[Str::lit("-j1"), Str::lit("--mmap"), Str::lit("-I"), Str::lit("-P"), Str::lit("-B1"), Str::lit("-c"), Str::lit("--stats"), Str::lit("HIT")], PathOrigin::Walked) { Ok(v) => v, Err(e) => break 'defer_313 Err(e.into()) };
assert!(!h_pcre.matched && o_pcre.is_empty() && h_pcre.searched == 100003);
// Without `--binary`, a NUL on a delivered match line abandons the walked file;
// `--mmap --binary -c` still scans the full file past it.
let (h_both_skip, o_both_skip) = match t_search(&p_both, &[Str::lit("-j1"), Str::lit("--mmap"), Str::lit("-I"), Str::lit("-c"), Str::lit("HIT")], PathOrigin::Walked) { Ok(v) => v, Err(e) => break 'defer_313 Err(e.into()) };
assert!(!h_both_skip.matched && o_both_skip.is_empty());
let (h_both_bin, o_both_bin) = match t_search(&p_both, &[Str::lit("-j1"), Str::lit("--mmap"), Str::lit("--binary"), Str::lit("-I"), Str::lit("-c"), Str::lit("HIT")], PathOrigin::Walked) { Ok(v) => v, Err(e) => break 'defer_313 Err(e.into()) };
assert!(h_both_bin.matched && o_both_bin == "2\n");
// 2. Buffered explicit stream (named `--no-mmap -A1` and `size == 0` stdin-style serial stream)
// prints only the notice when the match shares the 64 KiB read block with the NUL.
let want_notice: Str = rt::text(&[&"binary file matches (found \"\\0\" byte around offset ", &nul_after, &")\n"]);
let (h_a1, o_a1) = match t_search(&p_after, &[Str::lit("-j1"), Str::lit("--no-mmap"), Str::lit("-I"), Str::lit("-A1"), Str::lit("HIT")], PathOrigin::Explicit) { Ok(v) => v, Err(e) => break 'defer_313 Err(e.into()) };
assert!(h_a1.matched && o_a1 == want_notice);
let mut scratch: Bytes = Bytes::new();
let mut sink: Bytes = Bytes::new();
let fd_in: Fd = match open_read_bytes(p_after.as_bytes()) { Ok(v) => v, Err(e) => break 'defer_313 Err(e.into()) };
let _fd_in_guard = Scoped::new(fd_in, rt::os::close_quiet);
let o_in: Options = match argv_opts(&[Str::lit("-j1"), Str::lit("-I"), Str::lit("HIT")]) { Ok(v) => v, Err(e) => break 'defer_313 Err(e.into()) };
let sh_in: Shape = file_shape(&o_in);
let pt_in: Paint = make_paint(b"<stdin>", &o_in, false, sh_in);
let mut c_in: Ctx = Ctx::new(0, 0);
let h_in: FileHit = match huge_search_serial(b"<stdin>", &o_in, &(match Engine::new(&o_in) { Ok(v) => v, Err(e) => break 'defer_313 Err(e.into()) }), &mut scratch, &mut sink, &mut c_in, &pt_in, sh_in, fd_in, 0, PathOrigin::Explicit, READ_BLOCK, SinkMode::Buffer) { Ok(v) => v, Err(e) => break 'defer_313 Err(e.into()) };
assert!(h_in.matched && (match bytes_to_str(&sink) { Ok(v) => v, Err(e) => break 'defer_313 Err(e.into()) }) == want_notice);
// 3. Explicit binary file with `-B1`/`-C1`: only line 1 reports a notice. Buffered reads
// convert NUL to `\n` (so `\0HIT\n` matches `^$` and misses `HIT`); mapped regular files
// search the raw first line up to `\n` (so `a\0HIT\n` and `\0HIT\n` match `HIT`).
let p_l2: Str = match t_binary(&root, "l2.bin", "a1\nHIT\nbad", 1, "x\n") { Ok(v) => v, Err(e) => break 'defer_313 Err(e.into()) };
let p_l1: Str = match t_binary(&root, "l1.bin", "HIT\nbad", 1, "x\n") { Ok(v) => v, Err(e) => break 'defer_313 Err(e.into()) };
let p_l1n: Str = match t_binary(&root, "l1n.bin", "HIT", 1, "x\n") { Ok(v) => v, Err(e) => break 'defer_313 Err(e.into()) };
let p_nl1: Str = match t_binary(&root, "nl1.bin", "", 1, "HIT\n") { Ok(v) => v, Err(e) => break 'defer_313 Err(e.into()) };
let p_anl: Str = match t_binary(&root, "anl.bin", "a", 1, "HIT\n") { Ok(v) => v, Err(e) => break 'defer_313 Err(e.into()) };
let (h_l2b, o_l2b) = match t_search(&p_l2, &[Str::lit("-j1"), Str::lit("--no-mmap"), Str::lit("-I"), Str::lit("-B1"), Str::lit("HIT")], PathOrigin::Explicit) { Ok(v) => v, Err(e) => break 'defer_313 Err(e.into()) };
assert!(!h_l2b.matched && o_l2b.is_empty());
let (h_l2c, o_l2c) = match t_search(&p_l2, &[Str::lit("-j1"), Str::lit("--no-mmap"), Str::lit("-I"), Str::lit("-C1"), Str::lit("HIT")], PathOrigin::Explicit) { Ok(v) => v, Err(e) => break 'defer_313 Err(e.into()) };
assert!(!h_l2c.matched && o_l2c.is_empty());
let (h_l1, o_l1) = match t_search(&p_l1, &[Str::lit("-j1"), Str::lit("--no-mmap"), Str::lit("-I"), Str::lit("-B1"), Str::lit("HIT")], PathOrigin::Explicit) { Ok(v) => v, Err(e) => break 'defer_313 Err(e.into()) };
assert!(h_l1.matched && o_l1 == "binary file matches (found \"\\0\" byte around offset 7)\n");
let (h_l1n, o_l1n) = match t_search(&p_l1n, &[Str::lit("-j1"), Str::lit("--no-mmap"), Str::lit("-I"), Str::lit("-B1"), Str::lit("HIT")], PathOrigin::Explicit) { Ok(v) => v, Err(e) => break 'defer_313 Err(e.into()) };
assert!(h_l1n.matched && o_l1n == "binary file matches (found \"\\0\" byte around offset 3)\n");
let (h_nl1_nm, o_nl1_nm) = match t_search(&p_nl1, &[Str::lit("-j1"), Str::lit("--no-mmap"), Str::lit("-I"), Str::lit("-B1"), Str::lit("HIT")], PathOrigin::Explicit) { Ok(v) => v, Err(e) => break 'defer_313 Err(e.into()) };
assert!(!h_nl1_nm.matched && o_nl1_nm.is_empty());
let (h_nl1_emp, o_nl1_emp) = match t_search(&p_nl1, &[Str::lit("-j1"), Str::lit("--no-mmap"), Str::lit("-I"), Str::lit("-B1"), Str::lit("^$")], PathOrigin::Explicit) { Ok(v) => v, Err(e) => break 'defer_313 Err(e.into()) };
assert!(h_nl1_emp.matched && o_nl1_emp == "binary file matches (found \"\\0\" byte around offset 0)\n");
let (h_anl_nm, o_anl_nm) = match t_search(&p_anl, &[Str::lit("-j1"), Str::lit("--no-mmap"), Str::lit("-I"), Str::lit("-B1"), Str::lit("HIT")], PathOrigin::Explicit) { Ok(v) => v, Err(e) => break 'defer_313 Err(e.into()) };
assert!(!h_anl_nm.matched && o_anl_nm.is_empty());
let (h_anl_mm, o_anl_mm) = match t_search(&p_anl, &[Str::lit("-j1"), Str::lit("--mmap"), Str::lit("-I"), Str::lit("-B1"), Str::lit("HIT")], PathOrigin::Explicit) { Ok(v) => v, Err(e) => break 'defer_313 Err(e.into()) };
assert!(h_anl_mm.matched && o_anl_mm == "binary file matches (found \"\\0\" byte around offset 1)\n");
let (h_nl1_mm, o_nl1_mm) = match t_search(&p_nl1, &[Str::lit("-j1"), Str::lit("--mmap"), Str::lit("-I"), Str::lit("-B1"), Str::lit("HIT")], PathOrigin::Explicit) { Ok(v) => v, Err(e) => break 'defer_313 Err(e.into()) };
assert!(h_nl1_mm.matched && o_nl1_mm == "binary file matches (found \"\\0\" byte around offset 0)\n");
let (h_nl1_mme, o_nl1_mme) = match t_search(&p_nl1, &[Str::lit("-j1"), Str::lit("--mmap"), Str::lit("-I"), Str::lit("-B1"), Str::lit("^$")], PathOrigin::Explicit) { Ok(v) => v, Err(e) => break 'defer_313 Err(e.into()) };
assert!(!h_nl1_mme.matched && o_nl1_mme.is_empty());
// BOM-bearing and explicit `-E` files stay on the buffered path even under `--mmap`.
let p_bom: Str = rt::path::join(&root, "bom.bin");
let mut b_bom: Vec<u8> = Vec::new();
b_bom.push(0xef);
b_bom.push(0xbb);
b_bom.push(0xbf);
push_s(&mut b_bom, "a");
b_bom.push(0);
push_s(&mut b_bom, "HIT\n");
match rt::sys::fs::write(&p_bom, &b_bom) { Ok(v) => v, Err(e) => break 'defer_313 Err(e.into()) };
let (h_bom, o_bom) = match t_search(&p_bom, &[Str::lit("-j1"), Str::lit("--mmap"), Str::lit("-I"), Str::lit("-B1"), Str::lit("HIT")], PathOrigin::Explicit) { Ok(v) => v, Err(e) => break 'defer_313 Err(e.into()) };
assert!(!h_bom.matched && o_bom.is_empty());
let (h_bom_none, o_bom_none) = match t_search(&p_bom, &[Str::lit("-j1"), Str::lit("--mmap"), Str::lit("-E"), Str::lit("none"), Str::lit("-I"), Str::lit("-B1"), Str::lit("HIT")], PathOrigin::Explicit) { Ok(v) => v, Err(e) => break 'defer_313 Err(e.into()) };
assert!(h_bom_none.matched && o_bom_none == "binary file matches (found \"\\0\" byte around offset 4)\n");
let (h_enc, o_enc) = match t_search(&p_anl, &[Str::lit("-j1"), Str::lit("--mmap"), Str::lit("-E"), Str::lit("utf-8"), Str::lit("-I"), Str::lit("-B1"), Str::lit("HIT")], PathOrigin::Explicit) { Ok(v) => v, Err(e) => break 'defer_313 Err(e.into()) };
assert!(!h_enc.matched && o_enc.is_empty());
// Summary modes (`-l`, `-q`, `-c`) emit no context and still report the match, including
// when entering `search_binary_fd` directly (bypassing `is_early_stream`).
let (h_sl, o_sl) = match t_search(&p_l2, &[Str::lit("-j1"), Str::lit("--no-mmap"), Str::lit("-B1"), Str::lit("-l"), Str::lit("HIT")], PathOrigin::Explicit) { Ok(v) => v, Err(e) => break 'defer_313 Err(e.into()) };
assert!(h_sl.matched && o_sl == rt::text(&[&p_l2, &"\n"]));
let (h_sq, o_sq) = match t_search(&p_l2, &[Str::lit("-j1"), Str::lit("--no-mmap"), Str::lit("-B1"), Str::lit("-q"), Str::lit("HIT")], PathOrigin::Explicit) { Ok(v) => v, Err(e) => break 'defer_313 Err(e.into()) };
assert!(h_sq.matched && o_sq.is_empty());
let (h_sc, o_sc) = match t_search(&p_l2, &[Str::lit("-j1"), Str::lit("--no-mmap"), Str::lit("-I"), Str::lit("-B1"), Str::lit("-c"), Str::lit("HIT")], PathOrigin::Explicit) { Ok(v) => v, Err(e) => break 'defer_313 Err(e.into()) };
assert!(h_sc.matched && o_sc == "1\n");
sink.clear();
scratch.clear();
let fd_nl1: Fd = match open_read_bytes(p_nl1.as_bytes()) { Ok(v) => v, Err(e) => break 'defer_313 Err(e.into()) };
let _fd_nl1_guard = Scoped::new(fd_nl1, rt::os::close_quiet);
let _got: u64 = match read_append(fd_nl1, &mut scratch, READ_BLOCK, READ_BLOCK) { Ok(v) => v, Err(e) => break 'defer_313 Err(e.into()) };
let o_sbf: Options = match argv_opts(&[Str::lit("-j1"), Str::lit("--no-mmap"), Str::lit("-B1"), Str::lit("-l"), Str::lit("HIT")]) { Ok(v) => v, Err(e) => break 'defer_313 Err(e.into()) };
let mut c_sbf: Ctx = Ctx::new(1, 0);
let h_sbf: FileHit = match search_binary_fd(p_nl1.as_bytes(), &o_sbf, &(match Engine::new(&o_sbf) { Ok(v) => v, Err(e) => break 'defer_313 Err(e.into()) }), false, file_shape(&o_sbf), 0, fd_nl1, &mut scratch, &mut sink, &mut c_sbf, SinkMode::Buffer) { Ok(v) => v, Err(e) => break 'defer_313 Err(e.into()) };
assert!(h_sbf.matched && (match bytes_to_str(&sink) { Ok(v) => v, Err(e) => break 'defer_313 Err(e.into()) }) == rt::text(&[&p_nl1, &"\n"]));
Ok(())
};
t_cleanup(&root);
end_313__
}
});
}

#[test]
fn parallel_pread_and_held_back_serial_streams_preserve_late_nul_parity() {
rt::testing::check(|| {
{
let _layer_330 = rt::sys::SystemFs::provide();
let _layer_331 = rt::sys::SystemProcess::provide();
let _layer_332 = rt::sys::SystemStdio::provide();

let root: Str = rt::os::temp_dir("/tmp", "bgrep_par_late_nul")?;
let end_326__ = 'defer_326: {
assert!(!quits_on_first_match(&(match t_opts(&[Str::lit("--mmap"), Str::lit("--files-without-match"), Str::lit("HIT")]) { Ok(v) => v, Err(e) => break 'defer_326 Err(e.into()) })));
assert!(quits_on_first_match(&(match t_opts(&[Str::lit("--no-mmap"), Str::lit("--files-without-match"), Str::lit("HIT")]) { Ok(v) => v, Err(e) => break 'defer_326 Err(e.into()) })));
assert!(quits_on_first_match(&(match t_opts(&[Str::lit("--mmap"), Str::lit("-l"), Str::lit("HIT")]) { Ok(v) => v, Err(e) => break 'defer_326 Err(e.into()) })));
assert!(!quits_on_first_match(&(match t_opts(&[Str::lit("--mmap"), Str::lit("-l"), Str::lit("--stats"), Str::lit("HIT")]) { Ok(v) => v, Err(e) => break 'defer_326 Err(e.into()) })));
// >= 2 MiB file: HIT past the first 64 KiB (inside window 0, skipping the early-hit serial
// shortcut), clean windows through ~2.1 MiB so commit_n >= 1, then a late NUL.
let mut base: Vec<u8> = Vec::with_capacity((PAR_HUGE_MIN + 131072) as usize);
let pad_line: Str = Str::lit("0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcde\n");
while base.len() < 98304 {
push_s(&mut base, &pad_line);
}
push_s(&mut base, "HIT\n");
let want_end: u64 = base.len() as u64;
while (base.len() as u64) < PAR_HUGE_MIN + 65536 {
push_s(&mut base, &pad_line);
}
// 1. Walked --mmap --files-without-match must not quit on window 0 before a later NUL hit.
let p_fwm: Str = rt::path::join(&root, "fwm.bin");
let mut b_fwm: Vec<u8> = rt::clone_vec(&base);
push_s(&mut b_fwm, "HIT");
b_fwm.push(0);
push_s(&mut b_fwm, "x\n");
match rt::sys::fs::write(&p_fwm, &b_fwm) { Ok(v) => v, Err(e) => break 'defer_326 Err(e.into()) };
let (f1, fo1) = match t_search(&p_fwm, &[Str::lit("-j1"), Str::lit("--mmap"), Str::lit("--files-without-match"), Str::lit("HIT")], PathOrigin::Walked) { Ok(v) => v, Err(e) => break 'defer_326 Err(e.into()) };
let (f4, fo4) = match t_search(&p_fwm, &[Str::lit("-j4"), Str::lit("--mmap"), Str::lit("--files-without-match"), Str::lit("HIT")], PathOrigin::Walked) { Ok(v) => v, Err(e) => break 'defer_326 Err(e.into()) };
assert!(f1.matched && f4.matched && fo1.is_empty() && fo4.is_empty());
// 2. NUL on a non-matching line: --files-without-match stays false (control), while
//    --stats -c -B1 quits on the before-context NUL and reports window 0's last_match_end.
let p_ctx: Str = rt::path::join(&root, "ctx.bin");
push_s(&mut base, "bad");
base.push(0);
push_s(&mut base, "x\nHIT\n");
match rt::sys::fs::write(&p_ctx, &base) { Ok(v) => v, Err(e) => break 'defer_326 Err(e.into()) };
let (c_fwm1, _) = match t_search(&p_ctx, &[Str::lit("-j1"), Str::lit("--mmap"), Str::lit("--files-without-match"), Str::lit("HIT")], PathOrigin::Walked) { Ok(v) => v, Err(e) => break 'defer_326 Err(e.into()) };
let (c_fwm4, _) = match t_search(&p_ctx, &[Str::lit("-j4"), Str::lit("--mmap"), Str::lit("--files-without-match"), Str::lit("HIT")], PathOrigin::Walked) { Ok(v) => v, Err(e) => break 'defer_326 Err(e.into()) };
assert!(!c_fwm1.matched && !c_fwm4.matched);
let (s1, so1) = match t_search(&p_ctx, &[Str::lit("-j1"), Str::lit("--mmap"), Str::lit("--stats"), Str::lit("-c"), Str::lit("-B1"), Str::lit("HIT")], PathOrigin::Walked) { Ok(v) => v, Err(e) => break 'defer_326 Err(e.into()) };
let (s4, so4) = match t_search(&p_ctx, &[Str::lit("-j4"), Str::lit("--mmap"), Str::lit("--stats"), Str::lit("-c"), Str::lit("-B1"), Str::lit("HIT")], PathOrigin::Walked) { Ok(v) => v, Err(e) => break 'defer_326 Err(e.into()) };
assert!(!s1.matched && !s4.matched && so1.is_empty() && so4.is_empty());
assert!(s1.matched_lines == 1 && s4.matched_lines == 1);
assert!(s1.searched == want_end && s4.searched == want_end);
// 3. When hold > 0 and finish_late_nul returns None (fd smaller than nul_abs), the
//    held-back clean READ_BLOCK prefix is still drained before finish_stream_binary.
let p_tail: Str = rt::path::join(&root, "tail.bin");
match rt::sys::fs::write(&p_tail, &vec![0, b'\n']) { Ok(v) => v, Err(e) => break 'defer_326 Err(e.into()) };
let fd_tail: Fd = match open_read_bytes(p_tail.as_bytes()) { Ok(v) => v, Err(e) => break 'defer_326 Err(e.into()) };
let _fd_tail_guard = Scoped::new(fd_tail, rt::os::close_quiet);
let o_hold: Options = match argv_opts(&[Str::lit("-j1"), Str::lit("--no-mmap"), Str::lit("-I"), Str::lit("HIT")]) { Ok(v) => v, Err(e) => break 'defer_326 Err(e.into()) };
let sh_hold: Shape = file_shape(&o_hold);
assert_eq!(late_nul_hold(&o_hold, PathOrigin::Explicit, sh_hold), READ_BLOCK);
let mut carry: Bytes = Bytes::with_capacity((READ_BLOCK + 16) as usize);
rt::push_bytes(&mut carry, "HIT\n".as_bytes());
while (carry.len() as u64) < READ_BLOCK {
rt::push_bytes(&mut carry, "a\n".as_bytes());
}
assert_eq!(carry.len() as u64, READ_BLOCK);
let init_st: StreamState = StreamState { base: 0, line_no: 1, remaining: file_limit(&o_hold), matched_lines: 0, matches: 0, started: false, stopped: None, stop_line: 0, done: false, binary_offset: None, bytes_printed: 0, start_ns: 0, last_match_end: 0, keep_summary_after: false };
let mut sink: Bytes = Bytes::new();
let mut ctx: Ctx = Ctx::new(0, 0);
let paint: Paint = make_paint(p_tail.as_bytes(), &o_hold, false, sh_hold);
let h_hold: FileHit = match huge_search_serial_from(p_tail.as_bytes(), &o_hold, &(match Engine::new(&o_hold) { Ok(v) => v, Err(e) => break 'defer_326 Err(e.into()) }), init_st, &mut carry, &mut sink, &mut ctx, &paint, sh_hold, fd_tail, READ_BLOCK + 2, PathOrigin::Explicit, READ_BLOCK, SinkMode::Buffer) { Ok(v) => v, Err(e) => break 'defer_326 Err(e.into()) };
assert!(h_hold.matched && h_hold.matched_lines == 1 && h_hold.searched == READ_BLOCK);
assert_eq!(&*(match bytes_to_str(&sink) { Ok(v) => v, Err(e) => break 'defer_326 Err(e.into()) }), "1:HIT\nbinary file matches (found \"\\0\" byte around offset 65536)\n");
Ok(())
};
t_cleanup(&root);
end_326__
}
});
}

pub(crate) fn write_long_line_nul_fixture(path: &str, hit_at: u64, line_end: u64, after_line: &str, nul_at: u64) -> Result<(), IoError> {
let run64: Str = Str::lit("xxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxx");
let pad64: Str = Str::lit("yyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyy\n");
let mut b: Bytes = Bytes::with_capacity((PAR_HUGE_MIN + 8192) as usize);
rt::push_bytes(&mut b, "a\n".as_bytes());
while (b.len() as u64) < hit_at {
rt::push_bytes(&mut b, run64.as_bytes());
}
rt::push_bytes(&mut b, "HIT".as_bytes());
while (b.len() as u64) < line_end {
rt::push_bytes(&mut b, run64.as_bytes());
}
rt::push_bytes(&mut b, after_line.as_bytes());
while (b.len() as u64) < nul_at {
rt::push_bytes(&mut b, pad64.as_bytes());
}
rt::push_bytes(&mut b, b"z\0z\n");
while (b.len() as u64) < PAR_HUGE_MIN + 4096 {
rt::push_bytes(&mut b, pad64.as_bytes());
}
rt::sys::fs::write(path, &(&b).to_vec())
}

#[test]
fn parallel_pread_does_not_rewind_or_over_commit_past_a_long_line_spanning_a_skipped_window() {
rt::testing::check(|| {
{
let _layer_338 = rt::sys::SystemFs::provide();
let _layer_339 = rt::sys::SystemProcess::provide();
let _layer_340 = rt::sys::SystemStdio::provide();

let root: Str = rt::os::temp_dir("/tmp", "bgrep_par_long_line_nul")?;
let end_337__ = 'defer_337: {
// -n -o uses 64 KiB windows: line 2 spans job 1 (64..128 KiB + 4 KiB peek) into job 2; NUL in job 3.
let p_mid: Str = rt::path::join(&root, "mid.bin");
match write_long_line_nul_fixture(&p_mid, 140_000, 150_000, "\nHIT\n", 205_000) { Ok(v) => v, Err(e) => break 'defer_337 Err(e.into()) };
let (a1, ao1) = match t_search(&p_mid, &[Str::lit("-j1"), Str::lit("--no-mmap"), Str::lit("-n"), Str::lit("-o"), Str::lit("HIT")], PathOrigin::Walked) { Ok(v) => v, Err(e) => break 'defer_337 Err(e.into()) };
let (a4, ao4) = match t_search(&p_mid, &[Str::lit("-j4"), Str::lit("--no-mmap"), Str::lit("-n"), Str::lit("-o"), Str::lit("HIT")], PathOrigin::Walked) { Ok(v) => v, Err(e) => break 'defer_337 Err(e.into()) };
assert!(a1.matched && a4.matched && a1.matched_lines == 2 && a4.matched_lines == 2 && ao1 == ao4 && ao4.starts_with(&*rt::text(&[&p_mid, &":2:HIT\n", &p_mid, &":3:HIT\n"])));
// Line 2 spans jobs 1 and 2, ending past floor_64k in the same 64 KiB block as job 3's NUL.
let p_over: Str = rt::path::join(&root, "over.bin");
match write_long_line_nul_fixture(&p_over, 205_000, 205_000, "\n", 205_000) { Ok(v) => v, Err(e) => break 'defer_337 Err(e.into()) };
let (b1, bo1) = match t_search(&p_over, &[Str::lit("-j1"), Str::lit("--no-mmap"), Str::lit("-n"), Str::lit("-o"), Str::lit("HIT")], PathOrigin::Walked) { Ok(v) => v, Err(e) => break 'defer_337 Err(e.into()) };
let (b4, bo4) = match t_search(&p_over, &[Str::lit("-j4"), Str::lit("--no-mmap"), Str::lit("-n"), Str::lit("-o"), Str::lit("HIT")], PathOrigin::Walked) { Ok(v) => v, Err(e) => break 'defer_337 Err(e.into()) };
assert!(!b1.matched && !b4.matched && b1.matched_lines == 0 && b4.matched_lines == 0 && bo1.is_empty() && bo4.is_empty());
// Same over-commit guard under limit_one (-l uses <= 256 KiB windows; 800_000 passes job 2 + peek).
let p_list: Str = rt::path::join(&root, "list.bin");
match write_long_line_nul_fixture(&p_list, 800_000, 800_000, "\n", 800_000) { Ok(v) => v, Err(e) => break 'defer_337 Err(e.into()) };
let (c1, co1) = match t_search(&p_list, &[Str::lit("-j1"), Str::lit("--no-mmap"), Str::lit("-l"), Str::lit("HIT")], PathOrigin::Walked) { Ok(v) => v, Err(e) => break 'defer_337 Err(e.into()) };
let (c4, co4) = match t_search(&p_list, &[Str::lit("-j4"), Str::lit("--no-mmap"), Str::lit("-l"), Str::lit("HIT")], PathOrigin::Walked) { Ok(v) => v, Err(e) => break 'defer_337 Err(e.into()) };
assert!(!c1.matched && !c4.matched && co1.is_empty() && co4.is_empty());
Ok(())
};
t_cleanup(&root);
end_337__
}
});
}

pub(crate) fn write_wave_nul_fixture(path: &str, prefix_hits: bool, hit_at: u64, cross_line: bool, nul_at: u64, split_at: Option<u64>) -> Result<(), IoError> {
let total: u64 = PAR_HUGE_MIN + 4096;
let mut v: Vec<u8> = vec![b'y'; total as usize];
let mut i: u64 = 63;
while i < total {
v[i as usize] = b'\n';
i += 64;
}
if let Some(at) = split_at {
v[at as usize] = b'y';
}
if prefix_hits {
v[0] = b'H';
v[1] = b'I';
v[2] = b'T';
// Inside window 3 (196_608..262_144), still strictly before the 262_144 block boundary.
v[262_016] = b'H';
v[262_017] = b'I';
v[262_018] = b'T';
}
if cross_line {
v[(hit_at - 1) as usize] = b'y';
}
v[hit_at as usize] = b'H';
v[(hit_at + 1) as usize] = b'I';
v[(hit_at + 2) as usize] = b'T';
v[(hit_at + 3) as usize] = b'\n';
v[nul_at as usize] = 0;
rt::sys::fs::write(path, &v)
}

#[test]
fn parallel_pread_checks_remainder_of_64_kib_block_at_unaligned_wave_end() {
rt::testing::check(|| {
{
let _layer_343 = rt::sys::SystemFs::provide();
let _layer_344 = rt::sys::SystemProcess::provide();
let _layer_345 = rt::sys::SystemStdio::provide();

let root: Str = rt::os::temp_dir("/tmp", "bgrep_par_wave_end_nul")?;
let end_342__ = 'defer_342: {
// -j4 -n -o uses 4 x 64 KiB = 262_144 B waves. A short line crossing 262_144 ends at 262_148,
// a NUL at 262_200 shares [262_144, 327_680), so only the two earlier hits may be emitted.
let p_cross: Str = rt::path::join(&root, "cross.bin");
match write_wave_nul_fixture(&p_cross, true, 262_144, true, 262_200, None) { Ok(v) => v, Err(e) => break 'defer_342 Err(e.into()) };
let (a1, ao1) = match t_search(&p_cross, &[Str::lit("-j1"), Str::lit("--no-mmap"), Str::lit("-n"), Str::lit("-o"), Str::lit("HIT")], PathOrigin::Walked) { Ok(v) => v, Err(e) => break 'defer_342 Err(e.into()) };
let (a4, ao4) = match t_search(&p_cross, &[Str::lit("-j4"), Str::lit("--no-mmap"), Str::lit("-n"), Str::lit("-o"), Str::lit("HIT")], PathOrigin::Walked) { Ok(v) => v, Err(e) => break 'defer_342 Err(e.into()) };
assert!(a1.matched && a4.matched && a1.matched_lines == 2 && a4.matched_lines == 2 && ao1 == ao4);
// A line starting right at 262_144 is also pulled into the first wave; NUL is the block's last byte.
let p_last: Str = rt::path::join(&root, "last.bin");
match write_wave_nul_fixture(&p_last, false, 262_144, false, 327_679, None) { Ok(v) => v, Err(e) => break 'defer_342 Err(e.into()) };
let (b1, bo1) = match t_search(&p_last, &[Str::lit("-j1"), Str::lit("--no-mmap"), Str::lit("-n"), Str::lit("-o"), Str::lit("HIT")], PathOrigin::Walked) { Ok(v) => v, Err(e) => break 'defer_342 Err(e.into()) };
let (b4, bo4) = match t_search(&p_last, &[Str::lit("-j4"), Str::lit("--no-mmap"), Str::lit("-n"), Str::lit("-o"), Str::lit("HIT")], PathOrigin::Walked) { Ok(v) => v, Err(e) => break 'defer_342 Err(e.into()) };
assert!(!b1.matched && !b4.matched && b1.matched_lines == 0 && b4.matched_lines == 0 && bo1.is_empty() && bo4.is_empty());
let (bt1, bto1) = match t_search(&p_last, &[Str::lit("-j1"), Str::lit("--no-mmap"), Str::lit("-a"), Str::lit("-n"), Str::lit("-o"), Str::lit("HIT")], PathOrigin::Walked) { Ok(v) => v, Err(e) => break 'defer_342 Err(e.into()) };
let (bt4, bto4) = match t_search(&p_last, &[Str::lit("-j4"), Str::lit("--no-mmap"), Str::lit("-a"), Str::lit("-n"), Str::lit("-o"), Str::lit("HIT")], PathOrigin::Walked) { Ok(v) => v, Err(e) => break 'defer_342 Err(e.into()) };
assert!(bt1.matched && bt4.matched && bt1.matched_lines == 1 && bt4.matched_lines == 1 && bto1 == bto4);
// Positive control: NUL at the first byte of the next 64 KiB block (327_680) keeps the crossing hit.
let p_next: Str = rt::path::join(&root, "next.bin");
match write_wave_nul_fixture(&p_next, true, 262_144, true, 327_680, None) { Ok(v) => v, Err(e) => break 'defer_342 Err(e.into()) };
let (c1, co1) = match t_search(&p_next, &[Str::lit("-j1"), Str::lit("--no-mmap"), Str::lit("-n"), Str::lit("-o"), Str::lit("HIT")], PathOrigin::Walked) { Ok(v) => v, Err(e) => break 'defer_342 Err(e.into()) };
let (c4, co4) = match t_search(&p_next, &[Str::lit("-j4"), Str::lit("--no-mmap"), Str::lit("-n"), Str::lit("-o"), Str::lit("HIT")], PathOrigin::Walked) { Ok(v) => v, Err(e) => break 'defer_342 Err(e.into()) };
assert!(c1.matched && c4.matched && c1.matched_lines == 3 && c4.matched_lines == 3 && co1 == co4);
// -j3 --json uses 3 x 32 KiB = 98_304 B waves (mid-block); a NUL at 100_000 suppresses a hit at 70_016.
let p_json: Str = rt::path::join(&root, "json.bin");
match write_wave_nul_fixture(&p_json, false, 70_016, false, 100_000, None) { Ok(v) => v, Err(e) => break 'defer_342 Err(e.into()) };
let (d1, do1) = match t_search(&p_json, &[Str::lit("-j1"), Str::lit("--no-mmap"), Str::lit("--json"), Str::lit("HIT")], PathOrigin::Walked) { Ok(v) => v, Err(e) => break 'defer_342 Err(e.into()) };
let (d3, do3) = match t_search(&p_json, &[Str::lit("-j3"), Str::lit("--no-mmap"), Str::lit("--json"), Str::lit("HIT")], PathOrigin::Walked) { Ok(v) => v, Err(e) => break 'defer_342 Err(e.into()) };
assert!(!d1.matched && !d3.matched && d1.matched_lines == 0 && d3.matched_lines == 0 && do1.is_empty() && do3.is_empty());
Ok(())
};
t_cleanup(&root);
end_342__
}
});
}

#[test]
fn serial_and_sorted_walk_chunk_reads_stay_read_block_aligned_after_a_partial_line() {
rt::testing::check(|| {
{
let _layer_349 = rt::sys::SystemFs::provide();
let _layer_350 = rt::sys::SystemProcess::provide();
let _layer_351 = rt::sys::SystemStdio::provide();

let root: Str = rt::os::temp_dir("/tmp", "bgrep_chunk_align_nul")?;
let end_346__ = 'defer_346: {
let total: u64 = PAR_HUGE_MIN + 4096;
// v[65_535] = 'y' leaves a 64-byte partial line after the first 64 KiB read; without alignment,
// the next CHUNK read stops at 327_616 and emits HIT at 262_144 before seeing NUL at 327_679.
let p_drift: Str = rt::path::join(&root, "drift.bin");
match write_wave_nul_fixture(&p_drift, false, 262_144, false, 327_679, Some(65_535)) { Ok(v) => v, Err(e) => break 'defer_346 Err(e.into()) };
let (s1, so1) = match t_search(&p_drift, &[Str::lit("-j1"), Str::lit("--no-mmap"), Str::lit("-n"), Str::lit("-o"), Str::lit("HIT")], PathOrigin::Walked) { Ok(v) => v, Err(e) => break 'defer_346 Err(e.into()) };
let (s4, so4) = match t_search(&p_drift, &[Str::lit("-j4"), Str::lit("--no-mmap"), Str::lit("-n"), Str::lit("-o"), Str::lit("HIT")], PathOrigin::Walked) { Ok(v) => v, Err(e) => break 'defer_346 Err(e.into()) };
assert!(!s1.matched && !s4.matched && s1.matched_lines == 0 && so1.is_empty() && so4.is_empty());
let (sa, _) = match t_search(&p_drift, &[Str::lit("-j1"), Str::lit("--no-mmap"), Str::lit("-a"), Str::lit("-n"), Str::lit("-o"), Str::lit("HIT")], PathOrigin::Walked) { Ok(v) => v, Err(e) => break 'defer_346 Err(e.into()) };
assert!(sa.matched && sa.matched_lines == 1);
// Positive control: NUL at 327_680 (next 64 KiB block) keeps the hit at 262_144.
let p_next: Str = rt::path::join(&root, "next.bin");
match write_wave_nul_fixture(&p_next, false, 262_144, false, 327_680, Some(65_535)) { Ok(v) => v, Err(e) => break 'defer_346 Err(e.into()) };
let (n1, no1) = match t_search(&p_next, &[Str::lit("-j1"), Str::lit("--no-mmap"), Str::lit("-n"), Str::lit("-o"), Str::lit("HIT")], PathOrigin::Walked) { Ok(v) => v, Err(e) => break 'defer_346 Err(e.into()) };
let (n4, no4) = match t_search(&p_next, &[Str::lit("-j4"), Str::lit("--no-mmap"), Str::lit("-n"), Str::lit("-o"), Str::lit("HIT")], PathOrigin::Walked) { Ok(v) => v, Err(e) => break 'defer_346 Err(e.into()) };
assert!(n1.matched && n4.matched && n1.matched_lines == 1 && no1 == no4);
// Unaligned pre-filled carry (simulating a short read ending at 327_616) holds back [262_144, 327_616).
let o_ser: Options = match argv_opts(&[Str::lit("-j1"), Str::lit("--no-mmap"), Str::lit("-n"), Str::lit("-o"), Str::lit("HIT")]) { Ok(v) => v, Err(e) => break 'defer_346 Err(e.into()) };
let sh_ser: Shape = file_shape(&o_ser);
for (fp, want) in [(p_drift, 0u64), (p_next, 1u64)].iter() {
let fd: Fd = match open_read_bytes(fp.as_bytes()) { Ok(v) => v, Err(e) => break 'defer_346 Err(e.into()) };
let _fd_guard = Scoped::new(fd, rt::os::close_quiet);
let mut carry: Bytes = Bytes::with_capacity(327_616);
while carry.len() < 327_616 {
let g: u64 = match { let max_bytes = 327_616 - carry.len() as u64; rt::bytes::bytes_::read_from_fd_upto(&mut carry, fd, max_bytes) } { Ok(v) => v, Err(e) => break 'defer_346 Err(e.into()) };
assert!(g > 0);
}
let init_st: StreamState = StreamState { base: 0, line_no: 1, remaining: file_limit(&o_ser), matched_lines: 0, matches: 0, started: false, stopped: None, stop_line: 0, done: false, binary_offset: None, bytes_printed: 0, start_ns: 0, last_match_end: 0, keep_summary_after: false };
let mut sink: Bytes = Bytes::new();
let mut ctx: Ctx = Ctx::new(0, 0);
let h: FileHit = match huge_search_serial_from(fp.as_bytes(), &o_ser, &(match Engine::new(&o_ser) { Ok(v) => v, Err(e) => break 'defer_346 Err(e.into()) }), init_st, &mut carry, &mut sink, &mut ctx, &make_paint(fp.as_bytes(), &o_ser, false, sh_ser), sh_ser, fd, total, PathOrigin::Walked, CHUNK, SinkMode::Buffer) { Ok(v) => v, Err(e) => break 'defer_346 Err(e.into()) };
assert!(h.matched_lines == *want && h.matched == (*want > 0));
}
// Sorted parallel walk (`stream_walked_huge_sorted`) doubles 256 KiB -> 512 KiB on the 64-byte
// carry, so without alignment its second read stops at 589_760 before NUL at 589_823.
let wdir: Str = rt::path::join(&root, "w");
match rt::sys::fs::make_dir_all(&wdir) { Ok(v) => v, Err(e) => break 'defer_346 Err(e.into()) };
match write_wave_nul_fixture(&rt::path::join(&wdir, "a_drop.bin"), false, 524_288, false, 589_823, Some(65_535)) { Ok(v) => v, Err(e) => break 'defer_346 Err(e.into()) };
match write_wave_nul_fixture(&rt::path::join(&wdir, "b_keep.bin"), false, 524_288, false, 589_824, Some(65_535)) { Ok(v) => v, Err(e) => break 'defer_346 Err(e.into()) };
let wo: Options = match argv_opts(&[Str::lit("--sort"), Str::lit("path"), Str::lit("--no-mmap"), Str::lit("-n"), Str::lit("-o"), Str::lit("HIT")]) { Ok(v) => v, Err(e) => break 'defer_346 Err(e.into()) };
let (wm, _, _, wout) = match run_par_dir(&wdir, &wo, false, 2) { Ok(v) => v, Err(e) => break 'defer_346 Err(e.into()) };
assert!(wm && !wout.contains("a_drop.bin") && wout.contains("b_keep.bin"));
Ok(())
};
t_cleanup(&root);
end_346__
}
});
}

pub(crate) fn t_search_fifo(root: &str, name: &str, src_name: &str, args: &[Str]) -> Result<(FileHit, Str), rt::OneOf5<Errno, Fault, IoError, NotFound, heme_regex::Refused>> {
par_spawn_fifo_writer(root, name, src_name).map_err(rt::OneOf5::C)?;
Ok(t_search(&rt::path::join(root, name), args, PathOrigin::Explicit).map_err(|e| match e { rt::OneOf4::A(e) => rt::OneOf5::A(e), rt::OneOf4::B(e) => rt::OneOf5::B(e), rt::OneOf4::C(e) => rt::OneOf5::D(e), rt::OneOf4::D(e) => rt::OneOf5::E(e) })?)
}

#[test]
fn buffered_explicit_streams_drain_complete_lines_inside_the_3_byte_bom_peek_before_nul() {
rt::testing::check(|| {
{
let _layer_353 = rt::tasks::deterministic();
let _layer_354 = rt::sys::SystemFs::provide();
let _layer_355 = rt::sys::SystemProcess::provide();
let _layer_356 = rt::sys::SystemStdio::provide();

let root: Str = rt::os::temp_dir("/tmp", "bgrep_explicit_bom_peek")?;
let end_352__ = 'defer_352: {
let p_ar: Str = match t_binary(&root, "ar.bin", "ar\nb\n", 1, "") { Ok(v) => v, Err(e) => break 'defer_352 Err(e.into()) };
let p_arr: Str = match t_binary(&root, "arr.bin", "arr\nb\n", 1, "") { Ok(v) => v, Err(e) => break 'defer_352 Err(e.into()) };
let p_ab: Str = match t_binary(&root, "ab.bin", "a\nb\n", 1, "") { Ok(v) => v, Err(e) => break 'defer_352 Err(e.into()) };
let p_n2: Str = match t_binary(&root, "n2.bin", "a\n", 1, "") { Ok(v) => v, Err(e) => break 'defer_352 Err(e.into()) };
let p_n3: Str = match t_binary(&root, "n3.bin", "ar\n", 1, "") { Ok(v) => v, Err(e) => break 'defer_352 Err(e.into()) };
let p_bom: Str = rt::path::join(&root, "bom.bin");
match rt::sys::fs::write(&p_bom, &b"\xEF\xBB\xBFar\nb\n\x00".to_vec()) { Ok(v) => v, Err(e) => break 'defer_352 Err(e.into()) };
let n5: Str = Str::lit("binary file matches (found \"\\0\" byte around offset 5)\n");
// Buffered regular file (`--no-mmap`) drains a 3-byte `ar\n` line; mapped (`--mmap`) does not.
let (h_nm, o_nm) = match t_search(&p_ar, &[Str::lit("--no-mmap"), Str::lit("-I"), Str::lit("a")], PathOrigin::Explicit) { Ok(v) => v, Err(e) => break 'defer_352 Err(e.into()) };
assert!(h_nm.matched && o_nm == rt::text(&[&"ar\n", &n5]));
let (h_mm, o_mm) = match t_search(&p_ar, &[Str::lit("--mmap"), Str::lit("-I"), Str::lit("a")], PathOrigin::Explicit) { Ok(v) => v, Err(e) => break 'defer_352 Err(e.into()) };
assert!(h_mm.matched && o_mm == n5);
let (h_mm1, o_mm1) = match t_search(&p_ar, &[Str::lit("--mmap"), Str::lit("-I"), Str::lit("-m1"), Str::lit("a")], PathOrigin::Explicit) { Ok(v) => v, Err(e) => break 'defer_352 Err(e.into()) };
assert!(h_mm1.matched && o_mm1 == n5);
// Boundary, `-m1`, context, `--binary`, `-a`, and stripped UTF-8 BOM under `--no-mmap`.
let (h_arr, o_arr) = match t_search(&p_arr, &[Str::lit("--no-mmap"), Str::lit("-I"), Str::lit("a")], PathOrigin::Explicit) { Ok(v) => v, Err(e) => break 'defer_352 Err(e.into()) };
assert!(h_arr.matched && o_arr == "binary file matches (found \"\\0\" byte around offset 6)\n");
let (h_ab, o_ab) = match t_search(&p_ab, &[Str::lit("--no-mmap"), Str::lit("-I"), Str::lit("b")], PathOrigin::Explicit) { Ok(v) => v, Err(e) => break 'defer_352 Err(e.into()) };
assert!(h_ab.matched && o_ab == "binary file matches (found \"\\0\" byte around offset 4)\n");
let (h_n2, o_n2) = match t_search(&p_n2, &[Str::lit("--no-mmap"), Str::lit("-I"), Str::lit("a")], PathOrigin::Explicit) { Ok(v) => v, Err(e) => break 'defer_352 Err(e.into()) };
assert!(h_n2.matched && o_n2 == "binary file matches (found \"\\0\" byte around offset 2)\n");
let (h_n3, o_n3) = match t_search(&p_n3, &[Str::lit("--no-mmap"), Str::lit("-I"), Str::lit("a")], PathOrigin::Explicit) { Ok(v) => v, Err(e) => break 'defer_352 Err(e.into()) };
assert!(h_n3.matched && o_n3 == "ar\nbinary file matches (found \"\\0\" byte around offset 3)\n");
let (h_m1, o_m1) = match t_search(&p_ar, &[Str::lit("--no-mmap"), Str::lit("-I"), Str::lit("-m1"), Str::lit("a")], PathOrigin::Explicit) { Ok(v) => v, Err(e) => break 'defer_352 Err(e.into()) };
assert!(h_m1.matched && o_m1 == "ar\n");
let (h_b1, o_b1) = match t_search(&p_ar, &[Str::lit("--no-mmap"), Str::lit("-I"), Str::lit("-B1"), Str::lit("a")], PathOrigin::Explicit) { Ok(v) => v, Err(e) => break 'defer_352 Err(e.into()) };
assert!(h_b1.matched && o_b1 == rt::text(&[&"ar\n", &n5]));
let (h_a1, o_a1) = match t_search(&p_ar, &[Str::lit("--no-mmap"), Str::lit("-I"), Str::lit("-A1"), Str::lit("a")], PathOrigin::Explicit) { Ok(v) => v, Err(e) => break 'defer_352 Err(e.into()) };
assert!(h_a1.matched && o_a1 == rt::text(&[&"ar\n", &n5]));
let (h_c1, o_c1) = match t_search(&p_ar, &[Str::lit("--no-mmap"), Str::lit("-I"), Str::lit("-C1"), Str::lit("a")], PathOrigin::Explicit) { Ok(v) => v, Err(e) => break 'defer_352 Err(e.into()) };
assert!(h_c1.matched && o_c1 == rt::text(&[&"ar\n", &n5]));
let (h_b1m, o_b1m) = match t_search(&p_ab, &[Str::lit("--no-mmap"), Str::lit("-I"), Str::lit("-B1"), Str::lit("b")], PathOrigin::Explicit) { Ok(v) => v, Err(e) => break 'defer_352 Err(e.into()) };
assert!(!h_b1m.matched && o_b1m.is_empty());
let (h_bin, o_bin) = match t_search(&p_ar, &[Str::lit("--no-mmap"), Str::lit("-I"), Str::lit("--binary"), Str::lit("a")], PathOrigin::Explicit) { Ok(v) => v, Err(e) => break 'defer_352 Err(e.into()) };
assert!(h_bin.matched && o_bin == rt::text(&[&"ar\n", &n5]));
let (h_txt, o_txt) = match t_search(&p_ar, &[Str::lit("--no-mmap"), Str::lit("-I"), Str::lit("-a"), Str::lit("a")], PathOrigin::Explicit) { Ok(v) => v, Err(e) => break 'defer_352 Err(e.into()) };
assert!(h_txt.matched && o_txt == "ar\n");
let (h_bom, o_bom) = match t_search(&p_bom, &[Str::lit("--no-mmap"), Str::lit("-I"), Str::lit("a")], PathOrigin::Explicit) { Ok(v) => v, Err(e) => break 'defer_352 Err(e.into()) };
assert!(h_bom.matched && o_bom == n5);
// Non-regular streams (FIFOs) cannot be mapped, so even `--mmap` drains the peek, while
// a stripped UTF-8 BOM on a FIFO keeps `peek_len == 0` and prints only the notice.
{
let (hf, of) = match t_search_fifo(&root, "ar.fifo", "ar.bin", &[Str::lit("--no-mmap"), Str::lit("-I"), Str::lit("a")]) { Ok(v) => v, Err(e) => break 'defer_352 Err(e.into()) };
assert!(hf.matched && of == rt::text(&[&"ar\n", &n5]));
let (hfm, ofm) = match t_search_fifo(&root, "ar_mm.fifo", "ar.bin", &[Str::lit("--mmap"), Str::lit("-I"), Str::lit("a")]) { Ok(v) => v, Err(e) => break 'defer_352 Err(e.into()) };
assert!(hfm.matched && ofm == rt::text(&[&"ar\n", &n5]));
let (hf1, of1) = match t_search_fifo(&root, "ar_m1.fifo", "ar.bin", &[Str::lit("-I"), Str::lit("-m1"), Str::lit("a")]) { Ok(v) => v, Err(e) => break 'defer_352 Err(e.into()) };
assert!(hf1.matched && of1 == "ar\n");
let (hfb, ofb) = match t_search_fifo(&root, "bom.fifo", "bom.bin", &[Str::lit("--no-mmap"), Str::lit("-I"), Str::lit("a")]) { Ok(v) => v, Err(e) => break 'defer_352 Err(e.into()) };
assert!(hfb.matched && ofb == n5);
Ok(())
}
};
t_cleanup(&root);
end_352__
}
});
}

#[test]
fn walked_binary_searches_stdin_mmap_and_chunk_utf_8_bom_peek_boundaries() {
rt::testing::check(|| {
{
let _layer_363 = rt::sys::SystemFs::provide();
let _layer_364 = rt::sys::SystemProcess::provide();
let _layer_365 = rt::sys::SystemStdio::provide();
let _layer_366 = EmptyEnv::provide();

let root: Str = rt::os::temp_dir("/tmp", "bgrep_walk_bom_peek")?;
let end_357__ = 'defer_357: {
let wdir: Str = rt::path::join(&root, "w");
let sub: Str = rt::path::join(&wdir, "sub");
match rt::sys::fs::make_dir_all(&sub) { Ok(v) => v, Err(e) => break 'defer_357 Err(e.into()) };
let p_ar: Str = match t_binary(&sub, "ar.bin", "ar\nb\n", 1, "") { Ok(v) => v, Err(e) => break 'defer_357 Err(e.into()) };
let p_arr: Str = match t_binary(&sub, "arr.bin", "arr\nb\n", 1, "") { Ok(v) => v, Err(e) => break 'defer_357 Err(e.into()) };
let n5: Str = Str::lit("binary file matches (found \"\\0\" byte around offset 5)\n");
let n6: Str = Str::lit("binary file matches (found \"\\0\" byte around offset 6)\n");
let want_ar: Str = rt::text(&[&p_ar, &":ar\n", &p_ar, &": ", &n5]);
let want_arr: Str = rt::text(&[&p_arr, &": ", &n6]);
// Sequential (-j1), parallel (-j2), path-sorted, and modified-sorted --no-mmap --binary
// walks all drain a 3-byte line inside BOM_PEEK and keep a 4-byte line notice-only.
let walk_cases: Vec<(Vec<Str>, u64)> = vec![(vec![Str::lit("--no-mmap"), Str::lit("--binary"), Str::lit("-H"), Str::lit("-N"), Str::lit("a")], 1), (vec![Str::lit("--no-mmap"), Str::lit("--binary"), Str::lit("-H"), Str::lit("-N"), Str::lit("a")], 2), (vec![Str::lit("--no-mmap"), Str::lit("--binary"), Str::lit("-H"), Str::lit("-N"), Str::lit("--sort"), Str::lit("path"), Str::lit("a")], 2)];
for (args, threads) in walk_cases.iter() {
let wo: Options = match argv_opts(args) { Ok(v) => v, Err(e) => break 'defer_357 Err(e.into()) };
let (wm, _, _, wout) = match run_par_dir(&wdir, &wo, false, *threads) { Ok(v) => v, Err(e) => break 'defer_357 Err(e.into()) };
assert!(wm && wout.contains(&*want_ar) && wout.contains(&*want_arr));
assert_eq!(wout.len() as u64, want_ar.len() as u64 + want_arr.len() as u64);
}
// Time-sorted searches dispatch through `search_time_sorted`, not `par_search_dir`.
let (sm, sout) = match flags_sorted(&vec![Str::lit("--no-mmap"), Str::lit("--binary"), Str::lit("-H"), Str::lit("-N"), Str::lit("--sort"), Str::lit("modified"), Str::lit("a"), wdir.clone()]) { Ok(v) => v, Err(e) => break 'defer_357 Err(e.into()) };
assert!(sm && sout.contains(&*want_ar) && sout.contains(&*want_arr));
assert_eq!(sout.len() as u64, want_ar.len() as u64 + want_arr.len() as u64);
// `-m1` stops after the 3-byte match without emitting the binary notice for ar.bin.
let want_ar_m1: Str = rt::text(&[&p_ar, &":ar\n"]);
for &threads in [1u64, 2u64].iter() {
let wo: Options = match argv_opts(&[Str::lit("--no-mmap"), Str::lit("--binary"), Str::lit("-H"), Str::lit("-N"), Str::lit("-m1"), Str::lit("a")]) { Ok(v) => v, Err(e) => break 'defer_357 Err(e.into()) };
let (wm, _, _, wout) = match run_par_dir(&wdir, &wo, false, threads) { Ok(v) => v, Err(e) => break 'defer_357 Err(e.into()) };
assert!(wm && wout.contains(&*want_ar_m1) && !wout.contains(&*rt::text(&[&p_ar, &": ", &n5])) && wout.contains(&*want_arr));
}
// `--mmap --binary` skips the BOM_PEEK read and emits only the notice.
for &threads in [1u64, 2u64].iter() {
let wo: Options = match argv_opts(&[Str::lit("--mmap"), Str::lit("--binary"), Str::lit("-H"), Str::lit("-N"), Str::lit("a")]) { Ok(v) => v, Err(e) => break 'defer_357 Err(e.into()) };
let (wm, _, _, wout) = match run_par_dir(&wdir, &wo, false, threads) { Ok(v) => v, Err(e) => break 'defer_357 Err(e.into()) };
assert!(wm && !wout.contains(&*rt::text(&[&p_ar, &":ar\n"])) && wout.contains(&*rt::text(&[&p_ar, &": ", &n5])) && wout.contains(&*want_arr));
}
// `search_stdin` ignores `--mmap` even when backed by a regular file.
let stdin_cases: Vec<(Vec<Str>, Str)> = vec![(vec![Str::lit("--mmap"), Str::lit("-I"), Str::lit("-N"), Str::lit("a")], rt::text(&[&"ar\n", &n5])), (vec![Str::lit("--mmap"), Str::lit("-I"), Str::lit("-N"), Str::lit("-m1"), Str::lit("a")], Str::lit("ar\n"))];
for (args, want) in stdin_cases.iter() {
let so: Options = match argv_opts(args) { Ok(v) => v, Err(e) => break 'defer_357 Err(e.into()) };
let fd: Fd = match open_read_bytes(p_ar.as_bytes()) { Ok(v) => v, Err(e) => break 'defer_357 Err(e.into()) };
let _fd_guard = Scoped::new(fd, rt::os::close_quiet);
let mut scratch: Bytes = Bytes::new();
let mut sink: Bytes = Bytes::new();
let mut ctx: Ctx = Ctx::new(0, 0);
let h: FileHit = match search_stdin_fd(fd, &so, &(match Engine::new(&so) { Ok(v) => v, Err(e) => break 'defer_357 Err(e.into()) }), false, &mut scratch, &mut sink, &mut ctx, SinkMode::Buffer) { Ok(v) => v, Err(e) => break 'defer_357 Err(e.into()) };
assert!(h.matched && rt::text::from_utf8_lossy(&sink) == *want);
}
// `search_huge_bom` with a stripped UTF-8 BOM and `size > 0` (`step == CHUNK > READ_BLOCK`)
// keeps `peek_len == 0` on an early NUL (`< READ_BLOCK`) in both initial carry and loop read.
let p_empty: Str = rt::path::join(&root, "empty.bin");
match rt::sys::fs::write(&p_empty, &Vec::new()) { Ok(v) => v, Err(e) => break 'defer_357 Err(e.into()) };
let bo: Options = match argv_opts(&[Str::lit("--no-mmap"), Str::lit("-I"), Str::lit("-N"), Str::lit("a")]) { Ok(v) => v, Err(e) => break 'defer_357 Err(e.into()) };
let bsh: Shape = file_shape(&bo);
for &prefill in [true, false].iter() {
let fd: Fd = match open_read_bytes((if prefill {
&p_empty
} else {
&p_ar
}).as_bytes()) { Ok(v) => v, Err(e) => break 'defer_357 Err(e.into()) };
let _fd_guard = Scoped::new(fd, rt::os::close_quiet);
let mut carry: Bytes = Bytes::new();
if prefill {
rt::push_bytes(&mut carry, b"ar\nb\n\x00");
}
let mut sink: Bytes = Bytes::new();
let mut ctx: Ctx = Ctx::new(0, 0);
let h: FileHit = match search_huge_bom(p_ar.as_bytes(), &bo, &(match Engine::new(&bo) { Ok(v) => v, Err(e) => break 'defer_357 Err(e.into()) }), Transcoder::from_bom(BomKind::Utf8), fd, 6, PathOrigin::Explicit, &mut carry, &mut sink, &mut ctx, &make_paint(p_ar.as_bytes(), &bo, false, bsh), bsh, SinkMode::Buffer) { Ok(v) => v, Err(e) => break 'defer_357 Err(e.into()) };
assert!(h.matched && rt::text::from_utf8_lossy(&sink) == n5);
}
Ok(())
};
t_cleanup(&root);
end_357__
}
});
}
