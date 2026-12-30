//! `apps/bdu/du_cli_tests.blood`.
use crate::*;
#[allow(unused_imports)]
use crate::tests_cli_path_fidelity::*;
#[allow(unused_imports)]
use crate::tests_du_ncdu::*;
#[allow(unused_imports)]
use crate::tests_du_scan::*;
#[allow(unused_imports)]
use crate::tests_du::*;
#[allow(unused_imports)]
use crate::tests_du_tui::*;
#[allow(unused_imports)]
use crate::tests_report_parity::*;
#[allow(unused_imports)]
use crate::tests_sum_fast::*;

pub(crate) fn parse_fault(words: &Vec<Str>) -> Option<Fault> {
match 'try_1: {
let _ = match parse_args(words) { Ok(v) => v, Err(e) => break 'try_1 Err(e) };
Ok(None)
} { Ok(v) => v, Err(rt::OneOf2::B(Fault::Help)) => Some(Fault::Help), Err(rt::OneOf2::B(Fault::Version)) => Some(Fault::Version), Err(rt::OneOf2::B(Fault::Usage)) => Some(Fault::Usage), Err(rt::OneOf2::B(Fault::UsageNamed(message))) => Some(Fault::UsageNamed(message)), Err(rt::OneOf2::A(BadSize { .. })) => None, }
}

/// The exact message a refused command line names, for tests that pin the bad flag or value.
pub(crate) fn parse_named(words: &Vec<Str>) -> Option<Str> {
match 'try_2: {
let _ = match parse_args(words) { Ok(v) => v, Err(e) => break 'try_2 Err(e) };
Ok(None)
} { Ok(v) => v, Err(rt::OneOf2::B(Fault::Help)) => None, Err(rt::OneOf2::B(Fault::Version)) => None, Err(rt::OneOf2::B(Fault::Usage)) => None, Err(rt::OneOf2::B(Fault::UsageNamed(message))) => Some(message), Err(rt::OneOf2::A(BadSize { .. })) => None, }
}

#[test]
fn cli_help_version_short_circuit_option_value_v_and_invalid_flags() {
rt::testing::check(|| {
// `-h` is du's human-readable size flag; `--help` is the help flag that used to be both.
assert!(matches!(parse_fault(&vec![Str::lit("--help")]), Some(Fault::Help)));
assert!(matches!(parse_args(&vec![Str::lit("-h")])?.report.block, BlockUnit::Human));
assert!(parse_args(&vec![Str::lit("-sh"), Str::lit(".")])?.report.summarize && matches!(parse_args(&vec![Str::lit("-h"), Str::lit(".")])?.mode, OutputMode::Human));
assert!(matches!(parse_fault(&vec![Str::lit("-V")]), Some(Fault::Version)));
assert!(matches!(parse_fault(&vec![Str::lit("--version")]), Some(Fault::Version)));
assert!(matches!(parse_fault(&vec![Str::lit("-V"), Str::lit("--no-such-flag")]), Some(Fault::Version)));
assert_eq!(&*parse_args(&vec![Str::lit("--"), Str::lit("-V")])?.path, "-V");
assert!(parse_args(&vec![Str::lit("-o"), Str::lit("-V")])?.export_file == Some(Str::lit("-V")));
assert!(matches!(parse_named(&vec![Str::lit("--no-such-flag")]), Some(msg) if msg.contains("--no-such-flag")));
assert!(matches!(parse_named(&vec![Str::lit("--sort"), Str::lit("bogus")]), Some(msg2) if msg2.contains("'bogus'")));
assert!(matches!(parse_named(&vec![Str::lit("-k"), Str::lit("-m")]), Some(msg3) if msg3.contains("-k") && msg3.contains("-m")));
// Multiple operands are accepted now; they share one hardlink seen-set at scan time.
assert_eq!(parse_args(&vec![Str::lit("a"), Str::lit("b")])?.paths.len() as u64, 2);
let full: AppOpts = parse_args(&vec![Str::lit("--top"), Str::lit("5"), Str::lit("--by-ext"), Str::lit("--si"), Str::lit("-x"), Str::lit("-E"), Str::lit("*.tmp"), Str::lit("sub")])?;
assert!(full.path == "sub" && full.report.top == Some(5) && full.report.by_ext && full.report.si && full.scan.one_file_system && full.scan.excludes.len() == 1);
let du: AppOpts = parse_args(&vec![Str::lit("-s"), Str::lit("-k"), Str::lit("a")])?;
assert!(matches!(du.mode, OutputMode::Du) && du.report.summarize && matches!(du.report.block, BlockUnit::KiB));
let bb: AppOpts = parse_args(&vec![Str::lit("-b"), Str::lit("a")])?;
assert!(bb.report.apparent && matches!(bb.report.block, BlockUnit::Bytes) && matches!(bb.mode, OutputMode::Du));
assert_eq!(parse_args(&vec![Str::lit("-t"), Str::lit("1M"), Str::lit("a")])?.report.min_bytes, 1_048_576);
assert!(matches!(parse_args(&vec![Str::lit("--sort"), Str::lit("name"), Str::lit("a")])?.report.sort, SortKey::Name));
let ll: AppOpts = parse_args(&vec![Str::lit("-L"), Str::lit("-l"), Str::lit("a")])?;
assert!(ll.scan.deref && ll.scan.count_links);
assert!(matches!(parse_args(&vec![Str::lit("-m"), Str::lit("a")])?.report.block, BlockUnit::MiB));
Ok(())
});
}

#[test]
fn missing_root_reports_enoent_root_errno_for_exit_1_cli_contract() {
rt::testing::check(|| {
{
let _layer_3 = rt::sys::SystemEnv::provide();

let (t, sc) = scan_at(&join_host_path(&test_tmp_root(), "bdu-definitely-missing-path-xyz987"), ScanOpts::default());
assert!(sc.root_errno == libc::ENOENT && sc.done && t.error_count == 1);
Ok(())
}
});
}

#[test]
fn p1_2_0_and_paths_only_preserve_exact_raw_non_utf_8_bytes_including_non_utf_8_root_argv() {
rt::testing::check(|| {
// parse_raw_args preserves raw non-UTF-8 paths after value flags, short clusters, and `--`.
let mut raw_v: Vec<Bytes> = Vec::new();
let mut f0: Bytes = Bytes::new();
rt::push_bytes(&mut f0, "-aj".as_bytes());
let mut f1: Bytes = Bytes::new();
rt::push_bytes(&mut f1, "4".as_bytes());
let mut f2: Bytes = Bytes::new();
rt::push_bytes(&mut f2, "--top=5".as_bytes());
let mut f3: Bytes = Bytes::new();
rt::push_bytes(&mut f3, "-E".as_bytes());
let mut f4: Bytes = Bytes::new();
rt::push_bytes(&mut f4, "*.o".as_bytes());
let mut f5: Bytes = Bytes::new();
rt::push_bytes(&mut f5, "--".as_bytes());
let mut fp: Bytes = Bytes::new();
rt::push_bytes(&mut fp, "-dir_".as_bytes());
rt::push_byte(&mut fp, 0x80);
rt::push_byte(&mut fp, 0xFF);
raw_v.push(f0);
raw_v.push(f1);
raw_v.push(f2);
raw_v.push(f3);
raw_v.push(f4);
raw_v.push(f5);
raw_v.push(fp);
let raw_opts: AppOpts = parse_raw_args(&raw_v)?;
assert!(raw_opts.raw_paths.len() == 1 && &raw_opts.raw_paths[0] == b"-dir_\x80\xff");
assert!(raw_opts.report.apparent && raw_opts.scan.threads == 4 && raw_opts.report.top == Some(5) && raw_opts.scan.excludes.len() == 1);
{
let _layer_7 = rt::tasks::deterministic();
let _layer_8 = rt::sys::SystemEnv::provide();
let _layer_9 = rt::sys::SystemFs::provide();

let base: Str = fresh_dir("raw-bytes-p1")?;
let mut bad_root_leaf: Bytes = Bytes::new();
rt::push_bytes(&mut bad_root_leaf, "r_".as_bytes());
rt::push_byte(&mut bad_root_leaf, 0x80);
rt::push_byte(&mut bad_root_leaf, 0xFF);
// The non-UTF-8 root goes by bytes first: a `str` remove cannot name it, and a leftover fails
// the next run's `fresh_dir`.
let end_4__ = 'defer_4: {
let mut raw_root: Bytes = Bytes::new();
rt::push_bytes(&mut raw_root, base.as_bytes());
push_path_sep_if_needed(&mut raw_root, rt::path::host_flavor());
rt::push_bytes(&mut raw_root, &bad_root_leaf);
{
let bdir: DirFd = match rt::DirFd::open_dir_nofollow(&base) { Ok(v) => v, Err(e) => break 'defer_4 Err(e.into()) };
let mut bdir_scope = Scoped::new(bdir, rt::DirFd::close_quiet);
let bdir = &mut *bdir_scope;
let ok: bool = match 'try_5: {
match bdir.mkdir_at_bytes(&bad_root_leaf, 493) { Ok(v) => v, Err(e) => break 'try_5 Err(e) };
Ok(true)
} { Ok(v) => v, Err(Errno { code }) => if (cfg!(target_os = "macos") && code == 92) {
false
} else {
break 'defer_4 Err(Errno { code }.into());
}, };
if !ok {
break 'defer_4 Ok(());
}
let rdir: DirFd = match bdir.open_dir_at_nofollow_bytes(&bad_root_leaf) { Ok(v) => v, Err(e) => break 'defer_4 Err(e.into()) };
let mut rdir_scope = Scoped::new(rdir, rt::DirFd::close_quiet);
let rdir = &mut *rdir_scope;
let mut n80: Bytes = Bytes::new();
rt::push_bytes(&mut n80, "bad_".as_bytes());
rt::push_byte(&mut n80, 0x80);
rt::push_bytes(&mut n80, ".bin".as_bytes());
let mut nff: Bytes = Bytes::new();
rt::push_bytes(&mut nff, "bad_".as_bytes());
rt::push_byte(&mut nff, 0xFF);
rt::push_bytes(&mut nff, ".bin".as_bytes());
let fd1: Fd = match rdir.open_at_bytes(&n80, rt::os::O_WRONLY | rt::os::O_CREAT | rt::os::O_TRUNC, 420) { Ok(v) => v, Err(e) => break 'defer_4 Err(e.into()) };
let _fd1_guard = Scoped::new(fd1, rt::os::close_quiet);
let p1: Vec<u8> = vec![1; 2000];
match rt::os::write_all(fd1, &p1) { Ok(v) => v, Err(e) => break 'defer_4 Err(e.into()) };
let fd2: Fd = match rdir.open_at_bytes(&nff, rt::os::O_WRONLY | rt::os::O_CREAT | rt::os::O_TRUNC, 420) { Ok(v) => v, Err(e) => break 'defer_4 Err(e.into()) };
let _fd2_guard = Scoped::new(fd2, rt::os::close_quiet);
let p2: Vec<u8> = vec![2; 4000];
match rt::os::write_all(fd2, &p2) { Ok(v) => v, Err(e) => break 'defer_4 Err(e.into()) };
}
let (mut t, mut sc) = Scanner::start_bytes(&raw_root, ScanOpts::default());
assert_eq!(sc.root_errno, 0);
sc.scan_all(&mut t);
assert!(t.file_count == 2 && t.nodes[0].asize == 6000);
let mut ro: ReportOpts = ReportOpts::default();
ro.apparent = true;
ro.nul_delim = true;
ro.paths_only = true;
ro.top = Some(10);
let rep_r: Result<SummaryReport, i32> = scan_summary_bytes(&raw_root, ScanOpts::default(), ro);
let rep: SummaryReport = unwrap_sum(rep_r);
let mut pt: Bytes = Bytes::new();
let mut ps: Bytes = Bytes::new();
render_paths(&t, ro, &mut pt);
render_paths_summary(&rep, ro, &mut ps);
assert_eq!(pt.len() as u64, ps.len() as u64);
let mut saw_80: bool = false;
let mut saw_ff: bool = false;
let mut saw_fffd: bool = false;
for i in 0..pt.len() as u64 {
assert_eq!(pt[i as usize], ps[i as usize]);
if pt[i as usize] == 0x80 {
saw_80 = true;
}
if pt[i as usize] == 0xFF {
saw_ff = true;
}
if i + 2 < pt.len() as u64 && pt[i as usize] == 0xEF && pt[(i + 1) as usize] == 0xBF && pt[(i + 2) as usize] == 0xBD {
saw_fffd = true;
}
}
assert!(saw_80 && saw_ff && !saw_fffd);
// JSON stays valid UTF-8 and matches bit-for-bit between Tree and Summary.
let mut jt: Bytes = Bytes::new();
let mut js: Bytes = Bytes::new();
render_json(&t, ro, &mut jt);
render_json_summary(&rep, ro, &mut js);
assert_eq!(&*(match bytes_str(&jt) { Ok(v) => v, Err(e) => break 'defer_4 Err(e.into()) }), &*(match bytes_str(&js) { Ok(v) => v, Err(e) => break 'defer_4 Err(e.into()) }));
let mut jpos: u64 = 0;
match rt::json::skip_value(&jt, &mut jpos) { Ok(v) => v, Err(e) => break 'defer_4 Err(e.into()) };
Ok(())
};
{
let _ = remove_raw_leaf(&base, &bad_root_leaf);
let _ = rt::os::remove_all(&base);
}
end_4__
}
});
}

#[test]
fn p1_4_non_tui_human_output_and_slow_scan_stderr_escape_ansi_control_bytes_while_0_stays_raw() {
rt::testing::check(|| {
let mut t: Tree = Tree::new("/esc", "/esc", 1, 0, 0, 0);
let mut nb: Bytes = Bytes::new();
let mut es: Vec<RawEntry> = Vec::new();
let mut evil: Bytes = Bytes::new();
rt::push_bytes(&mut evil, "a_".as_bytes());
rt::push_byte(&mut evil, 0x1B);
rt::push_bytes(&mut evil, "]0;PWN".as_bytes());
rt::push_byte(&mut evil, 0x07);
rt::push_byte(&mut evil, b'\n');
rt::push_byte(&mut evil, b'\r');
rt::push_byte(&mut evil, 0x7F);
rt::push_bytes(&mut evil, ".txt".as_bytes());
let off: u32 = nb.len() as u64 as u32;
rt::push_bytes(&mut nb, &evil);
es.push(RawEntry { name_off: off, name_len: evil.len() as u64 as u16, kind: EntryKind::File, exclude: ExcludeKind::None, dsize: 4096, asize: 100, dev: 1, ino: 1, nlink: 1, mtime: 0, read_err: false, flags_extra: 0, child_ticket: 0, errno_code: 0 });
let _ = apply_span_dirs(&mut t, zero_own(1), &es, &nb, ROOT_ID);
let mut ro: ReportOpts = ReportOpts::default();
let mut h: Bytes = Bytes::new();
render_human(&t, ro, &mut h);
let hs: Str = bytes_str(&h)?;
assert!(hs.contains("\\x1b]0;PWN\\x07\\n\\r\\x7f.txt"));
for i in 0..h.len() as u64 {
let b: u8 = h[i as usize];
assert!((b == b'\n' || (b >= b' ' && b != 127)));
}
ro.flat = true;
let mut fl: Bytes = Bytes::new();
render_human(&t, ro, &mut fl);
assert!(bytes_str(&fl)?.contains("\\x1b]0;PWN\\x07"));
ro.flat = false;
ro.tree_view = true;
let mut tr: Bytes = Bytes::new();
render_human(&t, ro, &mut tr);
assert!(bytes_str(&tr)?.contains("\\x1b]0;PWN\\x07"));
let mut slow: Bytes = Bytes::new();
format_slow_scan_line(&evil, 2, 10, &mut slow);
assert!(bytes_str(&slow)?.contains("\\x1b]0;PWN\\x07\\n\\r\\x7f.txt"));
ro.tree_view = false;
ro.paths_only = true;
ro.nul_delim = true;
let mut p0: Bytes = Bytes::new();
render_paths(&t, ro, &mut p0);
let mut has_raw_esc: bool = false;
for i in 0..p0.len() as u64 {
if p0[i as usize] == 0x1B {
has_raw_esc = true;
}
}
assert!(has_raw_esc);
Ok(())
});
}

#[test]
fn p1_5_p2_7_consistent_top_option_u64_including_top_0_fast_path_and_single_file_root_output() {
rt::testing::check(|| {
assert!(matches!(parse_args(&vec![Str::lit("sub")])?.report.top, None));
assert!(parse_args(&vec![Str::lit("--top"), Str::lit("0"), Str::lit("sub")])?.report.top == Some(0));
assert!(can_use_streaming_summary(&parse_args(&vec![Str::lit("--top"), Str::lit("0"), Str::lit("sub")])?, false));
assert!(can_use_streaming_summary(&parse_args(&vec![Str::lit("--top"), Str::lit("0"), Str::lit("--json"), Str::lit("sub")])?, false));
assert!(can_use_streaming_summary(&parse_args(&vec![Str::lit("--top"), Str::lit("0"), Str::lit("-0"), Str::lit("sub")])?, false));
assert!(!can_use_streaming_summary(&parse_args(&vec![Str::lit("-0"), Str::lit("sub")])?, false));
assert!(!can_use_streaming_summary(&parse_args(&vec![Str::lit("--tree"), Str::lit("sub")])?, false));
// 25-file tree: unset top -> 20 for human/json, 25 for paths/tree; --top 0 still reports the
// 25 rows it hid, while rendering none of them.
let mut t: Tree = Tree::new("/t25", "/t25", 1, 0, 0, 0);
let mut nb: Bytes = Bytes::new();
let mut es: Vec<RawEntry> = Vec::new();
for i in 0..25u64 {
es.push(mk_entry(&mut nb, &rt::text(&[&"f", &i, &".bin"]), EntryKind::File, (i + 1) * 100, (i + 1) * 100, 1, i + 1, 1));
}
let _ = apply_span_dirs(&mut t, zero_own(1), &es, &nb, ROOT_ID);
let mut ro_unset: ReportOpts = ReportOpts::default();
ro_unset.paths_only = true;
let mut pu: Bytes = Bytes::new();
render_paths(&t, ro_unset, &mut pu);
let mut nl_u: u64 = 0;
for i in 0..pu.len() as u64 {
if pu[i as usize] == b'\n' {
nl_u += 1;
}
}
assert_eq!(nl_u, 25);
let mut ro0: ReportOpts = ReportOpts::default();
ro0.top = Some(0);
ro0.by_ext = true;
let mut j0: Bytes = Bytes::new();
render_json(&t, ro0, &mut j0);
let js0: Str = bytes_str(&j0)?;
assert!(js0.contains("\"top_dirs\":[],\"top_files\":[],\"entries\":[],\"total_entries\":25,\"truncated\":true,\"by_ext\":[]"));
let mut h0: Bytes = Bytes::new();
render_human(&t, ro0, &mut h0);
assert!(!bytes_str(&h0)?.contains("Largest files:") && !bytes_str(&h0)?.contains("By extension:"));
ro0.flat = true;
let mut f0: Bytes = Bytes::new();
render_human(&t, ro0, &mut f0);
assert!(!bytes_str(&f0)?.contains("Top entries:"));
ro0.flat = false;
ro0.tree_view = true;
let mut tr0: Bytes = Bytes::new();
render_human(&t, ro0, &mut tr0);
assert!(!bytes_str(&tr0)?.contains("f24.bin"));
ro0.tree_view = false;
ro0.paths_only = true;
let mut p0: Bytes = Bytes::new();
render_paths(&t, ro0, &mut p0);
assert_eq!(p0.len() as u64, 0);
// Single-file root appears in --paths-only, -0, and --flat in both Tree and SummaryReport.
{
let _layer_15 = rt::tasks::deterministic();
let _layer_16 = rt::sys::SystemEnv::provide();
let _layer_17 = rt::sys::SystemFs::provide();

let dir: Str = fresh_dir("single-file-p2")?;
let end_14__ = 'defer_14: {
let fp: Str = rt::text(&[&dir, &"/solo.bin"]);
match write_n(&fp, 5000) { Ok(v) => v, Err(e) => break 'defer_14 Err(e.into()) };
let (mut st, mut ssc) = scan_at(&fp, ScanOpts::default());
ssc.scan_all(&mut st);
let mut rsf: ReportOpts = ReportOpts::default();
rsf.apparent = true;
rsf.scan_ms = 0;
let mut srep: SummaryReport = unwrap_sum(scan_summary_str(&fp, ScanOpts::default(), rsf));
srep.scan_ms = 0;
let mut pt: Bytes = Bytes::new();
let mut ps: Bytes = Bytes::new();
render_paths(&st, rsf, &mut pt);
render_paths_summary(&srep, rsf, &mut ps);
assert!((match bytes_str(&pt) { Ok(v) => v, Err(e) => break 'defer_14 Err(e.into()) }) == rt::text(&[&fp, &"\n"]) && (match bytes_str(&ps) { Ok(v) => v, Err(e) => break 'defer_14 Err(e.into()) }) == rt::text(&[&fp, &"\n"]));
rsf.flat = true;
let mut ft: Bytes = Bytes::new();
let mut fs: Bytes = Bytes::new();
render_human(&st, rsf, &mut ft);
render_human_summary(&srep, rsf, &mut fs);
assert!((match bytes_str(&ft) { Ok(v) => v, Err(e) => break 'defer_14 Err(e.into()) }) == (match bytes_str(&fs) { Ok(v) => v, Err(e) => break 'defer_14 Err(e.into()) }) && (match bytes_str(&ft) { Ok(v) => v, Err(e) => break 'defer_14 Err(e.into()) }).contains("Top entries:") && (match bytes_str(&ft) { Ok(v) => v, Err(e) => break 'defer_14 Err(e.into()) }).contains(&*fp));
Ok(())
};
let _ = rt::os::remove_all(&dir);
end_14__
}
});
}

#[test]
fn p2_6_p2_9_p2_10_p2_11_p2_12_empty_path_posix_errors_progress_gating_p_e_si_sizes_and_outer_collapsed_dir_size() {
rt::testing::check(|| {
// Empty path never says stdout; POSIX human messages match child errors; ESC sanitized.
assert_eq!(&*format_io_error(IoKind::NotFound, ""), "hdu: '': No such file or directory");
assert_eq!(&*format_io_error(IoKind::Denied, "/locked"), "hdu: /locked: Permission denied");
assert_eq!(&*format_io_error(IoKind::IsDir, "/dir"), "hdu: /dir: Is a directory");
assert!(format_io_error(IoKind::NotFound, "a\u{001B}b").contains("\\x1b"));
// Slow-scan stderr line gated on stderr TTY and non-machine stdout modes.
assert!(should_show_progress(&parse_args(&vec![Str::lit("sub")])?, true));
assert!(!should_show_progress(&parse_args(&vec![Str::lit("sub")])?, false));
assert!(!should_show_progress(&parse_args(&vec![Str::lit("--json"), Str::lit("sub")])?, true));
assert!(!should_show_progress(&parse_args(&vec![Str::lit("-0"), Str::lit("sub")])?, true));
assert!(!should_show_progress(&parse_args(&vec![Str::lit("-o"), Str::lit("-"), Str::lit("sub")])?, true));
assert!(should_show_progress(&parse_args(&vec![Str::lit("-o"), Str::lit("out.json"), Str::lit("sub")])?, true));
// --min-bytes P/E suffixes, --si bare units, and overflow-free fractional math.
assert_eq!(parse_size("1P", false)?, 1_125_899_906_842_624);
assert_eq!(parse_size("1PiB", false)?, 1_125_899_906_842_624);
assert_eq!(parse_size("1PB", false)?, 1_000_000_000_000_000);
assert_eq!(parse_size("1E", false)?, 1_152_921_504_606_846_976);
assert_eq!(parse_size("1EiB", false)?, 1_152_921_504_606_846_976);
assert_eq!(parse_size("1EB", false)?, 1_000_000_000_000_000_000);
assert_eq!(parse_size("1.5E", false)?, 1_729_382_256_910_270_464);
assert!(parse_size("1K", true)? == 1_000 && parse_size("1KiB", true)? == 1_024);
assert!(parse_size("1P", true)? == 1_000_000_000_000_000 && parse_size("1PiB", true)? == 1_125_899_906_842_624);
assert!(parse_size("1E", true)? == 1_000_000_000_000_000_000 && parse_size("1EiB", true)? == 1_152_921_504_606_846_976);
assert_eq!(parse_args(&vec![Str::lit("--si"), Str::lit("--min-bytes"), Str::lit("2K"), Str::lit("sub")])?.report.min_bytes, 2_000);
assert!(matches!(parse_size("16E", false), Err(..)));
assert!(matches!(parse_size("19EB", false), Err(..)));
// Single-child chain collapse keeps the DEEPEST path it prints and that path's own bytes:
// never the outer wrapper's blocks (which no longer belong to the printed path).
{
let _layer_20 = rt::tasks::deterministic();
let _layer_21 = rt::sys::SystemEnv::provide();
let _layer_22 = rt::sys::SystemFs::provide();

let root: Str = fresh_dir("chain-outer-disk")?;
let end_18__ = 'defer_18: {
match rt::sys::fs::make_dir_all(&rt::text(&[&root, &"/a/b/c/d"])) { Ok(v) => v, Err(e) => break 'defer_18 Err(e.into()) };
match write_n(&rt::text(&[&root, &"/a/b/c/d/big.bin"]), 102400) { Ok(v) => v, Err(e) => break 'defer_18 Err(e.into()) };
let (mut ct, mut csc) = scan_at(&root, ScanOpts::default());
csc.scan_all(&mut ct);
let mut ro: ReportOpts = ReportOpts::default();
ro.top = Some(5);
ro.scan_ms = 0;
let mut crep: SummaryReport = unwrap_sum(scan_summary_str(&root, ScanOpts::default(), ro));
crep.scan_ms = 0;
let mut deepest: NodeId = ct.children[0];
loop {
let dm: DirMeta = ct.dirs[ct.nodes[deepest.raw as u64 as usize].aux as u64 as usize];
if dm.child_len != 1 {
break;
}
let only: NodeId = ct.children[dm.child_start as u64 as usize];
if !ct.is_dir(only) {
break;
}
deepest = only;
}
let expected_d: u64 = ct.nodes[deepest.raw as u64 as usize].dsize;
let expected_items: u64 = ct.items_of(deepest);
let rows_b: Vec<ReportRow> = collect_top_rows(&ct, ro, RowFilter::Dirs, Some(5));
let rows_u: Vec<ReportRow> = collect_top_rows(&ct, ro, RowFilter::Dirs, None);
assert!(rows_b.len() == 1 && rows_b[0].dsize == expected_d && rows_u[0].dsize == expected_d);
assert!(rows_b[0].handle == EntryHandle::Entry(deepest.raw) && rows_b[0].items == expected_items);
let mut j1: Bytes = Bytes::new();
let mut j2: Bytes = Bytes::new();
render_json(&ct, ro, &mut j1);
render_json_summary(&crep, ro, &mut j2);
assert!((match bytes_str(&j1) { Ok(v) => v, Err(e) => break 'defer_18 Err(e.into()) }) == (match bytes_str(&j2) { Ok(v) => v, Err(e) => break 'defer_18 Err(e.into()) }) && (match bytes_str(&j1) { Ok(v) => v, Err(e) => break 'defer_18 Err(e.into()) }).contains(&*rt::text(&[&"\"disk_bytes\":", &expected_d])));
Ok(())
};
let _ = rt::os::remove_all(&root);
end_18__
}
});
}

#[test]
fn windows_drive_roots_unc_roots_backslash_separators_and_target_os_path_helpers() {
rt::testing::check(|| {
let win: PathFlavor = PathFlavor::Windows;
let posix: PathFlavor = PathFlavor::Posix;
// Trailing separator detection preserves Windows drive/UNC/verbatim roots without flagging follow_root.
assert!(!has_trailing_sep_bytes(b"C:\\", win));
assert!(!has_trailing_sep_bytes(b"C:/", win));
assert!(has_trailing_sep_bytes(b"C:\\Users\\", win));
assert!(has_trailing_sep_bytes(b"C:/Users/", win));
assert!(!has_trailing_sep_bytes(b"C:\\Users", win));
assert!(!has_trailing_sep_bytes(b"C:", win));
assert!(has_trailing_sep_bytes(b"C:sub\\", win));
assert!(!has_trailing_sep_bytes(b"\\\\server\\share", win));
assert!(!has_trailing_sep_bytes(b"\\\\server\\share\\", win));
assert!(has_trailing_sep_bytes(b"\\\\server\\share\\dir\\", win));
assert!(!has_trailing_sep_bytes(b"\\\\?\\C:\\", win));
assert!(has_trailing_sep_bytes(b"\\\\?\\C:\\dir\\", win));
assert!(!has_trailing_sep_bytes(b"\\", win));
assert!(has_trailing_sep_bytes(b"sub\\", win));
assert!(!has_trailing_sep_bytes(b"/", posix));
assert!(has_trailing_sep_bytes(b"/tmp/", posix));
// clean_root_bytes preserves C:\, UNC roots, and verbatim roots while stripping redundant trailing seps.
assert_eq!(&*bytes_str(&clean_root_bytes(b"C:\\", win))?, "C:\\");
assert_eq!(&*bytes_str(&clean_root_bytes(b"C:\\\\\\", win))?, "C:\\");
assert_eq!(&*bytes_str(&clean_root_bytes(b"C:/", win))?, "C:/");
assert_eq!(&*bytes_str(&clean_root_bytes(b"C:\\Users\\", win))?, "C:\\Users");
assert_eq!(&*bytes_str(&clean_root_bytes(b"C:/Users///", win))?, "C:/Users");
assert_eq!(&*bytes_str(&clean_root_bytes(b"C:", win))?, "C:");
assert_eq!(&*bytes_str(&clean_root_bytes(b"\\\\server\\share\\", win))?, "\\\\server\\share\\");
assert_eq!(&*bytes_str(&clean_root_bytes(b"\\\\server\\share", win))?, "\\\\server\\share");
assert_eq!(&*bytes_str(&clean_root_bytes(b"\\\\server\\share\\dir\\", win))?, "\\\\server\\share\\dir");
assert_eq!(&*bytes_str(&clean_root_bytes(b"\\\\?\\C:\\", win))?, "\\\\?\\C:\\");
assert_eq!(&*bytes_str(&clean_root_bytes(b"\\\\?\\C:\\dir\\", win))?, "\\\\?\\C:\\dir");
assert_eq!(&*bytes_str(&clean_root_bytes(b"/", posix))?, "/");
assert_eq!(&*bytes_str(&clean_root_bytes(b"/tmp///", posix))?, "/tmp");
// Root detection, normalization, and parent climbing stop cleanly at C:\ and \\server\share\.
assert!(is_root_path("C:\\", win) && is_root_path("C:/", win));
assert!(is_root_path("\\\\server\\share\\", win) && is_root_path("\\\\server\\share", win));
assert!(is_root_path("\\\\?\\C:\\", win) && !is_root_path("C:\\Users", win));
assert_eq!(&*normalize_abs_path("C:\\Users\\demo", "code\\.\\proj\\..", win), "C:\\Users\\demo\\code");
assert_eq!(&*normalize_abs_path("C:\\Users\\demo", "D:\\work\\sub", win), "D:\\work\\sub");
assert_eq!(&*normalize_abs_path("C:\\Users\\demo", "\\rootdir", win), "C:\\rootdir");
assert!(climb_parent_path("C:\\Users\\demo", "C:\\", win) == Some((Str::lit("C:\\Users"), Str::lit("demo"))));
assert!(climb_parent_path("C:\\Users", "C:\\", win) == Some((Str::lit("C:\\"), Str::lit("Users"))));
assert!(matches!(climb_parent_path("C:\\", "C:\\", win), None));
assert!(climb_parent_path("\\\\server\\share\\sub", "C:\\", win) == Some((Str::lit("\\\\server\\share\\"), Str::lit("sub"))));
assert!(matches!(climb_parent_path("\\\\server\\share\\", "C:\\", win), None));
// push_path_sep_if_needed avoids doubling separators on Windows roots and skips after bare C:.
let mut pb: Bytes = Bytes::new();
rt::push_bytes(&mut pb, "C:\\".as_bytes());
push_path_sep_if_needed(&mut pb, win);
rt::push_bytes(&mut pb, "Users".as_bytes());
assert_eq!(&*bytes_str(&pb)?, "C:\\Users");
push_path_sep_if_needed(&mut pb, win);
rt::push_bytes(&mut pb, "demo".as_bytes());
assert_eq!(&*bytes_str(&pb)?, "C:\\Users\\demo");
pb.clear();
rt::push_bytes(&mut pb, "C:".as_bytes());
push_path_sep_if_needed(&mut pb, win);
rt::push_bytes(&mut pb, "work".as_bytes());
assert_eq!(&*bytes_str(&pb)?, "C:work");
Ok(())
});
}

/// `words` as the raw argv `main` reads.
pub(crate) fn raw_of(words: &Vec<Str>) -> Vec<Bytes> {
let mut raw: Vec<Bytes> = Vec::with_capacity(words.len());
for w in words.iter() {
let mut b: Bytes = Bytes::with_capacity(w.len());
rt::push_bytes(&mut b, w.as_bytes());
raw.push(b);
}
raw
}

#[test]
fn parse_raw_args_steps_over_spec_derived_value_options_and_ends_at() {
rt::testing::check(|| {
let raw: Vec<Bytes> = raw_of(&vec![Str::lit("-o"), Str::lit("report.json"), Str::lit("--top"), Str::lit("3"), Str::lit("dir")]);
let o_raw: AppOpts = parse_raw_args(&raw)?;
assert!(o_raw.paths.len() == 1 && o_raw.path == "dir" && o_raw.export_file == Some(Str::lit("report.json")) && o_raw.report.top == Some(3));
// A short option that glues its value (`-Ebuild`) leaves the next word free.
let glued: Vec<Bytes> = raw_of(&vec![Str::lit("-Ebuild"), Str::lit("-o"), Str::lit("report.json"), Str::lit("dir")]);
let o_g: AppOpts = parse_raw_args(&glued)?;
assert!(o_g.paths.len() == 1 && o_g.path == "dir" && o_g.scan.excludes.len() == 1);
// ...and `-Ebuild -- -dir` still ends the option region at `--`.
let glued_dd: Vec<Bytes> = raw_of(&vec![Str::lit("-Ebuild"), Str::lit("--"), Str::lit("-dir")]);
let o_gd: AppOpts = parse_raw_args(&glued_dd)?;
assert!(o_gd.paths.len() == 1 && o_gd.path == "-dir");
// A bare flag between operands leaves both operands in order.
let after: Vec<Bytes> = raw_of(&vec![Str::lit("dir"), Str::lit("-a"), Str::lit("other")]);
let o_a: AppOpts = parse_raw_args(&after)?;
assert!(o_a.paths.len() == 2 && o_a.paths[0] == "dir" && o_a.paths[1] == "other" && o_a.report.apparent);
// `--version` is this tool's own flag and takes no value.
assert!(matches!(parse_fault(&vec![Str::lit("--version"), Str::lit("dir")]), Some(Fault::Version)));
Ok(())
});
}

#[test]
fn resolve_output_mode_keeps_d_and_min_bytes_out_of_the_interactive_tui_fail_first() {
rt::testing::check(|| {
let mut c: Cli = Cli { top: None, json: false, by_ext: false, flat: false, tree: false, max_depth: None, min_bytes: None, apparent: false, print0: false, paths_only: false, threads: None, exclude: Vec::new(), exclude_caches: false, exclude_kernfs: false, one_file_system: false, export_json: None, import_file: None, read_only: false, no_tui: false, si: false, summarize: false, total: false, dereference_args: false, dereference: false, no_dereference: false, separate_dirs: false, inodes: false, time: false, count_links: false, block_bytes: false, block_k: false, block_m: false, block_size: None, threshold: None, sort: None, human: false, paths: Vec::new() };
assert!(matches!(resolve_output_mode(&c, true, 1), OutputMode::Auto));
assert!(matches!(resolve_output_mode(&c, true, 2), OutputMode::Human));
c.max_depth = Some(1);
assert!(matches!(resolve_output_mode(&c, true, 1), OutputMode::Human));
c.max_depth = None;
c.min_bytes = Some(Str::lit("1024"));
assert!(matches!(resolve_output_mode(&c, true, 1), OutputMode::Human));
c.max_depth = Some(1);
c.min_bytes = Some(Str::lit("1024"));
assert!(matches!(resolve_output_mode(&c, true, 1), OutputMode::Human));
c.max_depth = None;
c.min_bytes = None;
c.summarize = true;
assert!(matches!(resolve_output_mode(&c, true, 1), OutputMode::Du));
c.summarize = false;
c.block_k = true;
assert!(matches!(resolve_output_mode(&c, true, 1), OutputMode::Du));
c.block_k = false;
c.block_size = Some(Str::lit("1"));
assert!(matches!(resolve_output_mode(&c, true, 1), OutputMode::Du));
c.block_size = None;
assert!(matches!(resolve_output_mode(&c, false, 1), OutputMode::Human));
let mb: AppOpts = parse_args(&vec![Str::lit("--min-bytes"), Str::lit("1K"), Str::lit(".")])?;
assert!(mb.report.min_bytes == 1024 && matches!(mb.mode, OutputMode::Human));
assert!(matches!(parse_args(&vec![Str::lit("-d"), Str::lit("1"), Str::lit(".")])?.mode, OutputMode::Human));
Ok(())
});
}

#[test]
fn multi_path_forest_shares_hardlink_and_directory_seen_sets_gnu_du_parity() {
rt::testing::check(|| {
{
let _layer_26 = rt::tasks::deterministic();
let _layer_27 = rt::sys::SystemEnv::provide();
let _layer_28 = rt::sys::SystemFs::provide();
let _layer_29 = rt::sys::SystemStdio::provide();
let _layer_30 = rt::sys::SystemProcess::provide();

let root: Str = fresh_dir("forest-share")?;
let end_24__ = 'defer_24: {
match rt::sys::fs::make_dir_all(&rt::text(&[&root, &"/a"])) { Ok(v) => v, Err(e) => break 'defer_24 Err(e.into()) };
match rt::sys::fs::make_dir_all(&rt::text(&[&root, &"/b"])) { Ok(v) => v, Err(e) => break 'defer_24 Err(e.into()) };
match rt::sys::fs::make_dir_all(&rt::text(&[&root, &"/sub/deep"])) { Ok(v) => v, Err(e) => break 'defer_24 Err(e.into()) };
match write_n(&rt::text(&[&root, &"/a/x"]), 100000) { Ok(v) => v, Err(e) => break 'defer_24 Err(e.into()) };
match make_hardlink(&rt::text(&[&root, &"/a/x"]), &rt::text(&[&root, &"/b/y"])) { Ok(v) => v, Err(e) => break 'defer_24 Err(e.into()) };
match write_n(&rt::text(&[&root, &"/sub/deep/z"]), 20000) { Ok(v) => v, Err(e) => break 'defer_24 Err(e.into()) };
let a: Str = join_host_path(&root, "a");
let b: Str = join_host_path(&root, "b");
let f: Forest = match scan_forest(&raw_of(&vec![a.clone(), b.clone()]), &ScanOpts::default()) { Ok(v) => v, Err(e) => break 'defer_24 Err(e.into()) };
assert_eq!(f.trees.len() as u64, 2);
// a paid for the shared inode; b only owns its (empty) directory block.
assert!(f.trees[0].du_bytes(false) > f.trees[1].du_bytes(false));
assert_eq!(f.trees[1].du_bytes(false), f.trees[1].dirs[0].own_dsize);
// bdu . sub and bdu sub . both agree with GNU du: the overlap is counted once and
// the later, wider operand loses exactly the subtree it already paid for.
let sub: Str = join_host_path(&root, "sub");
let g: Forest = match scan_forest(&raw_of(&vec![root.clone(), sub.clone()]), &ScanOpts::default()) { Ok(v) => v, Err(e) => break 'defer_24 Err(e.into()) };
assert_eq!(g.trees.len() as u64, 1);
let whole: Forest = match scan_forest(&raw_of(&vec![root.clone()]), &ScanOpts::default()) { Ok(v) => v, Err(e) => break 'defer_24 Err(e.into()) };
let only_sub: Forest = match scan_forest(&raw_of(&vec![sub.clone()]), &ScanOpts::default()) { Ok(v) => v, Err(e) => break 'defer_24 Err(e.into()) };
let reversed: Forest = match scan_forest(&raw_of(&vec![sub.clone(), root.clone()]), &ScanOpts::default()) { Ok(v) => v, Err(e) => break 'defer_24 Err(e.into()) };
assert_eq!(reversed.trees.len() as u64, 2);
assert_eq!(reversed.trees[1].du_bytes(false), whole.trees[0].du_bytes(false) - only_sub.trees[0].du_bytes(false));
// -l disables the dedupe: every name is counted again, like du -l.
let mut lo: ScanOpts = ScanOpts::default();
lo.count_links = true;
let lf: Forest = match scan_forest(&raw_of(&vec![a.clone(), b.clone()]), &lo) { Ok(v) => v, Err(e) => break 'defer_24 Err(e.into()) };
assert!(lf.trees[1].du_bytes(false) > f.trees[1].du_bytes(false));
let mut ro: ReportOpts = ReportOpts::default();
ro.summarize = true;
ro.total = true;
let mut du_out: Bytes = Bytes::new();
render_forest_du(&f, ro, &mut du_out);
assert!((match bytes_str(&du_out) { Ok(v) => v, Err(e) => break 'defer_24 Err(e.into()) }).contains("\ttotal\n"));
// Even an operand whose only file was a cross-root duplicate still names itself.
let mut rp: ReportOpts = ReportOpts::default();
rp.paths_only = true;
rp.nul_delim = true;
let mut pb: Bytes = Bytes::new();
render_forest_paths(&f, rp, &mut pb);
let mut nuls: u64 = 0;
for i in 0..pb.len() as u64 {
if pb[i as usize] == 0 {
nuls += 1;
}
}
assert_eq!(nuls, 2);
Ok(())
};
let _ = rt::os::remove_all(&root);
end_24__
}
});
}

#[test]
fn render_forest_paths_restricts_root_fallback_to_dedup_emptied_dirs_and_honors_filters() {
rt::testing::check(|| {
{
let _layer_32 = rt::tasks::deterministic();
let _layer_33 = rt::sys::SystemEnv::provide();
let _layer_34 = rt::sys::SystemFs::provide();
let _layer_35 = rt::sys::clock::Live::provide();
let _layer_36 = rt::sys::stdio::Capture::provide();

let root: Str = fresh_dir("forest-paths-filter")?;
let end_31__ = 'defer_31: {
match rt::sys::fs::make_dir_all(&rt::text(&[&root, &"/a"])) { Ok(v) => v, Err(e) => break 'defer_31 Err(e.into()) };
match rt::sys::fs::make_dir_all(&rt::text(&[&root, &"/b"])) { Ok(v) => v, Err(e) => break 'defer_31 Err(e.into()) };
match rt::sys::fs::make_dir_all(&rt::text(&[&root, &"/empty1"])) { Ok(v) => v, Err(e) => break 'defer_31 Err(e.into()) };
match rt::sys::fs::make_dir_all(&rt::text(&[&root, &"/empty2"])) { Ok(v) => v, Err(e) => break 'defer_31 Err(e.into()) };
match rt::sys::fs::make_dir_all(&rt::text(&[&root, &"/small"])) { Ok(v) => v, Err(e) => break 'defer_31 Err(e.into()) };
match rt::sys::fs::make_dir_all(&rt::text(&[&root, &"/mixed"])) { Ok(v) => v, Err(e) => break 'defer_31 Err(e.into()) };
let f1: Str = join_host_path(&root, "f1");
let f2: Str = join_host_path(&root, "f2");
let big: Str = join_host_path(&root, "big");
match write_n(&f1, 1) { Ok(v) => v, Err(e) => break 'defer_31 Err(e.into()) };
match write_n(&f2, 1) { Ok(v) => v, Err(e) => break 'defer_31 Err(e.into()) };
match write_n(&big, 20) { Ok(v) => v, Err(e) => break 'defer_31 Err(e.into()) };
match write_n(&rt::text(&[&root, &"/a/x"]), 4096) { Ok(v) => v, Err(e) => break 'defer_31 Err(e.into()) };
match make_hardlink(&rt::text(&[&root, &"/a/x"]), &rt::text(&[&root, &"/b/y"])) { Ok(v) => v, Err(e) => break 'defer_31 Err(e.into()) };
match write_n(&rt::text(&[&root, &"/small/tiny"]), 1) { Ok(v) => v, Err(e) => break 'defer_31 Err(e.into()) };
match make_hardlink(&rt::text(&[&root, &"/a/x"]), &rt::text(&[&root, &"/mixed/y"])) { Ok(v) => v, Err(e) => break 'defer_31 Err(e.into()) };
match write_n(&rt::text(&[&root, &"/mixed/tiny"]), 1) { Ok(v) => v, Err(e) => break 'defer_31 Err(e.into()) };
let a: Str = join_host_path(&root, "a");
let ax: Str = join_host_path(&a, "x");
let b: Str = join_host_path(&root, "b");
let empty1: Str = join_host_path(&root, "empty1");
let empty2: Str = join_host_path(&root, "empty2");
let small: Str = join_host_path(&root, "small");
let mixed: Str = join_host_path(&root, "mixed");
// Two distinct undersized file operands emit nothing with --paths-only or -0.
rt::sys::stdio::Capture::clear_stdout();
assert_eq!(match run_words(&vec![Str::lit("--paths-only"), Str::lit("-a"), Str::lit("--min-bytes"), Str::lit("10"), f1.clone(), f2.clone()]) { Ok(v) => v, Err(e) => break 'defer_31 Err(e.into()) }, 0);
assert_eq!(rt::sys::stdio::Capture::stdout_bytes().len() as u64, 0);
rt::sys::stdio::Capture::clear_stdout();
assert_eq!(match run_words(&vec![Str::lit("-0"), Str::lit("-a"), Str::lit("--min-bytes"), Str::lit("10"), f1.clone(), f2]) { Ok(v) => v, Err(e) => break 'defer_31 Err(e.into()) }, 0);
assert_eq!(rt::sys::stdio::Capture::stdout_bytes().len() as u64, 0);
// Only the qualifying file operand survives when paired with an undersized one.
rt::sys::stdio::Capture::clear_stdout();
assert_eq!(match run_words(&vec![Str::lit("--paths-only"), Str::lit("-a"), Str::lit("--min-bytes"), Str::lit("10"), f1.clone(), big.clone()]) { Ok(v) => v, Err(e) => break 'defer_31 Err(e.into()) }, 0);
assert_eq!(&*(match rt::sys::stdio::Capture::stdout_text() { Ok(v) => v, Err(e) => break 'defer_31 Err(e.into()) }), &*rt::text(&[&big, &"\n"]));
// --top 0 suppresses output for both file operands and dedup-emptied directories.
rt::sys::stdio::Capture::clear_stdout();
assert_eq!(match run_words(&vec![Str::lit("--paths-only"), Str::lit("--top"), Str::lit("0"), f1.clone(), big.clone()]) { Ok(v) => v, Err(e) => break 'defer_31 Err(e.into()) }, 0);
assert_eq!(rt::sys::stdio::Capture::stdout_bytes().len() as u64, 0);
rt::sys::stdio::Capture::clear_stdout();
assert_eq!(match run_words(&vec![Str::lit("-0"), Str::lit("--top"), Str::lit("0"), f1, big]) { Ok(v) => v, Err(e) => break 'defer_31 Err(e.into()) }, 0);
assert_eq!(rt::sys::stdio::Capture::stdout_bytes().len() as u64, 0);
rt::sys::stdio::Capture::clear_stdout();
assert_eq!(match run_words(&vec![Str::lit("--paths-only"), Str::lit("--top"), Str::lit("0"), a.clone(), b.clone()]) { Ok(v) => v, Err(e) => break 'defer_31 Err(e.into()) }, 0);
assert_eq!(rt::sys::stdio::Capture::stdout_bytes().len() as u64, 0);
rt::sys::stdio::Capture::clear_stdout();
assert_eq!(match run_words(&vec![Str::lit("-0"), Str::lit("--top"), Str::lit("0"), a.clone(), b.clone()]) { Ok(v) => v, Err(e) => break 'defer_31 Err(e.into()) }, 0);
assert_eq!(rt::sys::stdio::Capture::stdout_bytes().len() as u64, 0);
// A dedup-emptied directory still prints when unfiltered, and is dropped by --min-bytes.
rt::sys::stdio::Capture::clear_stdout();
assert_eq!(match run_words(&vec![Str::lit("--paths-only"), Str::lit("-a"), a.clone(), b.clone()]) { Ok(v) => v, Err(e) => break 'defer_31 Err(e.into()) }, 0);
assert_eq!(&*(match rt::sys::stdio::Capture::stdout_text() { Ok(v) => v, Err(e) => break 'defer_31 Err(e.into()) }), &*rt::text(&[&ax, &"\n", &b, &"\n"]));
rt::sys::stdio::Capture::clear_stdout();
assert_eq!(match run_words(&vec![Str::lit("--paths-only"), Str::lit("-a"), Str::lit("--min-bytes"), Str::lit("1"), a.clone(), b]) { Ok(v) => v, Err(e) => break 'defer_31 Err(e.into()) }, 0);
assert_eq!(&*(match rt::sys::stdio::Capture::stdout_text() { Ok(v) => v, Err(e) => break 'defer_31 Err(e.into()) }), &*rt::text(&[&ax, &"\n"]));
// Originally empty directories and directories with filtered-out live files do not fall back.
rt::sys::stdio::Capture::clear_stdout();
assert_eq!(match run_words(&vec![Str::lit("--paths-only"), empty1, empty2]) { Ok(v) => v, Err(e) => break 'defer_31 Err(e.into()) }, 0);
assert_eq!(rt::sys::stdio::Capture::stdout_bytes().len() as u64, 0);
rt::sys::stdio::Capture::clear_stdout();
assert_eq!(match run_words(&vec![Str::lit("--paths-only"), Str::lit("-a"), Str::lit("--min-bytes"), Str::lit("10"), a, small, mixed]) { Ok(v) => v, Err(e) => break 'defer_31 Err(e.into()) }, 0);
assert_eq!(&*(match rt::sys::stdio::Capture::stdout_text() { Ok(v) => v, Err(e) => break 'defer_31 Err(e.into()) }), &*rt::text(&[&ax, &"\n"]));
Ok(())
};
let _ = rt::os::remove_all(&root);
end_31__
}
});
}

#[test]
fn du_line_mode_quantizes_k_m_b_honors_s_c_and_t_filters_rows() {
rt::testing::check(|| {
{
let _layer_38 = rt::tasks::deterministic();
let _layer_39 = rt::sys::SystemEnv::provide();
let _layer_40 = rt::sys::SystemFs::provide();

let root: Str = fresh_dir("du-lines")?;
let end_37__ = 'defer_37: {
match write_n(&rt::text(&[&root, &"/f"]), 5000) { Ok(v) => v, Err(e) => break 'defer_37 Err(e.into()) };
let mut ro: ReportOpts = ReportOpts::default();
ro.apparent = true;
ro.summarize = true;
ro.scan_ms = 0;
ro.block = BlockUnit::Bytes;
let mut rep: SummaryReport = unwrap_sum(scan_summary_str(&root, ScanOpts::default(), ro));
rep.scan_ms = 0;
let mut o1: Bytes = Bytes::new();
render_du_summary(&rep, ro, false, &mut o1);
assert_eq!(&*(match bytes_str(&o1) { Ok(v) => v, Err(e) => break 'defer_37 Err(e.into()) }), &*rt::text(&[&"5000\t", &root, &"\n"]));
let mut o2: Bytes = Bytes::new();
render_du_summary(&rep, ro, true, &mut o2);
assert!((match bytes_str(&o2) { Ok(v) => v, Err(e) => break 'defer_37 Err(e.into()) }).contains("\n5000\ttotal\n"));
ro.block = BlockUnit::MiB;
let mut o3: Bytes = Bytes::new();
render_du_summary(&rep, ro, false, &mut o3);
assert_eq!(&*(match bytes_str(&o3) { Ok(v) => v, Err(e) => break 'defer_37 Err(e.into()) }), &*rt::text(&[&"1\t", &root, &"\n"]));
let (mut t, mut sc) = scan_at(&root, ScanOpts::default());
sc.scan_all(&mut t);
let mut ro_t: ReportOpts = ReportOpts::default();
ro_t.apparent = true;
ro_t.summarize = true;
ro_t.scan_ms = 0;
ro_t.block = BlockUnit::Bytes;
let mut t1: Bytes = Bytes::new();
render_du_tree(&t, ro_t, true, &mut t1);
assert_eq!(&*(match bytes_str(&t1) { Ok(v) => v, Err(e) => break 'defer_37 Err(e.into()) }), &*rt::text(&[&"5000\t", &root, &"\n5000\ttotal\n"]));
// -t drops the smaller root line entirely.
ro.min_bytes = 6000;
let mut o4: Bytes = Bytes::new();
render_du_summary(&rep, ro, false, &mut o4);
assert_eq!(o4.len() as u64, 0);
Ok(())
};
let _ = rt::os::remove_all(&root);
end_37__
}
});
}

#[test]
fn audit_p0_json_marks_a_top_that_hid_rows_and_names_how_many_there_were() {
rt::testing::check(|| {
{
let _layer_43 = rt::tasks::deterministic();
let _layer_44 = rt::sys::SystemEnv::provide();
let _layer_45 = rt::sys::SystemFs::provide();

let root: Str = fresh_dir("json-trunc")?;
let end_41__ = 'defer_41: {
for i in 0..25u64 {
match write_n(&rt::text(&[&root, &"/f", &i, &".bin"]), (i + 1) * 100) { Ok(v) => v, Err(e) => break 'defer_41 Err(e.into()) };
}
let (mut t, mut sc) = scan_at(&root, ScanOpts::default());
sc.scan_all(&mut t);
let mut ro: ReportOpts = ReportOpts::default();
ro.top = Some(5);
ro.scan_ms = 0;
let mut j: Bytes = Bytes::new();
render_json(&t, ro, &mut j);
let js: Str = match bytes_str(&j) { Ok(v) => v, Err(e) => break 'defer_41 Err(e.into()) };
assert!(js.contains("\"truncated\":true") && js.contains("\"total_entries\":25"));
let rep: SummaryReport = unwrap_sum(scan_summary_str(&root, ScanOpts::default(), ro));
let mut j2: Bytes = Bytes::new();
render_json_summary(&rep, ro, &mut j2);
let js2: Str = match bytes_str(&j2) { Ok(v) => v, Err(e) => break 'defer_41 Err(e.into()) };
assert!(js2.contains("\"truncated\":true") && js2.contains("\"total_entries\":25"));
let mut rl: ReportOpts = ReportOpts::default();
rl.top = Some(100);
rl.scan_ms = 0;
let mut j3: Bytes = Bytes::new();
render_json(&t, rl, &mut j3);
let js3: Str = match bytes_str(&j3) { Ok(v) => v, Err(e) => break 'defer_41 Err(e.into()) };
assert!(!js3.contains("\"truncated\":true") && js3.contains("\"total_entries\":25"));
Ok(())
};
let _ = rt::os::remove_all(&root);
end_41__
}
});
}

#[test]
fn h_is_human_readable_du_h_by_ext_alone_is_the_extension_view() {
rt::testing::check(|| {
let o: AppOpts = parse_args(&vec![Str::lit("-h"), Str::lit(".")])?;
assert!(matches!(o.mode, OutputMode::Human) && matches!(o.report.block, BlockUnit::Human));
let sh: AppOpts = parse_args(&vec![Str::lit("-sh"), Str::lit(".")])?;
assert!(matches!(sh.mode, OutputMode::Du) && sh.report.summarize && matches!(sh.report.block, BlockUnit::Human));
assert!(matches!(parse_fault(&vec![Str::lit("--help")]), Some(Fault::Help)));
let mut t: Tree = Tree::new("root", "root", 0, 0, 0, 0);
let mut nb: Bytes = Bytes::new();
let mut es: Vec<RawEntry> = Vec::new();
es.push(mk_entry(&mut nb, "blob.bin", EntryKind::File, 4096, 4096, 0, 1, 1));
let _ = apply_span_dirs(&mut t, zero_own(0), &es, &nb, ROOT_ID);
let mut ro: ReportOpts = ReportOpts::default();
ro.summarize = true;
ro.block = BlockUnit::Human;
ro.scan_ms = 0;
let mut du: Bytes = Bytes::new();
render_du_tree(&t, ro, false, &mut du);
let dut: Str = bytes_str(&du)?;
assert!(dut.starts_with("4.0K\t") && !dut.starts_with("4096"));
let mut ext: ReportOpts = ReportOpts::default();
ext.by_ext = true;
ext.scan_ms = 0;
let mut h: Bytes = Bytes::new();
render_human(&t, ext, &mut h);
let ht: Str = bytes_str(&h)?;
assert!(ht.contains("By extension:") && !ht.contains("Largest files:") && !ht.contains("Largest directories:"));
Ok(())
});
}

#[test]
fn p1_json_on_an_unreadable_root_still_prints_a_json_document_that_names_the_failure() {
rt::testing::check(|| {
{
let _layer_48 = rt::tasks::deterministic();
let _layer_49 = rt::sys::SystemEnv::provide();
let _layer_50 = rt::sys::SystemFs::provide();
let _layer_51 = rt::sys::SystemProcess::provide();
let _layer_52 = rt::sys::clock::Live::provide();
let _layer_53 = rt::sys::stdio::Capture::provide();

let root: Str = fresh_dir_hard("json-root-err")?;
let end_46__ = 'defer_46: {
let missing: Str = rt::text(&[&root, &"/missing"]);
assert_eq!(match run_words(&vec![Str::lit("--json"), missing.clone()]) { Ok(v) => v, Err(e) => break 'defer_46 Err(e.into()) }, 1);
let out: Str = match rt::sys::stdio::Capture::stdout_text() { Ok(v) => v, Err(e) => break 'defer_46 Err(e.into()) };
assert!(out.contains("\"error\":\"No such file or directory\""));
assert!(out.contains("\"total_bytes\":0") && out.contains("\"error_count\":1"));
let mut at: u64 = 0;
match rt::json::skip_value(out.as_bytes(), &mut at) { Ok(v) => v, Err(e) => break 'defer_46 Err(e.into()) };
assert!(at == out.len() as u64 - 1 && out.as_bytes()[out.len() - 1] == b'\n');
// The reported case: a root that exists but cannot be opened. Same document, same exit.
let locked: Str = rt::text(&[&root, &"/locked"]);
match rt::sys::fs::make_dir_all(&locked) { Ok(v) => v, Err(e) => break 'defer_46 Err(e.into()) };
match write_n(&rt::text(&[&locked, &"/hidden.txt"]), 100) { Ok(v) => v, Err(e) => break 'defer_46 Err(e.into()) };
match run_cmd_ok("chmod", &vec![Str::lit("000"), locked.clone()]) { Ok(v) => v, Err(e) => break 'defer_46 Err(e.into()) };
let end_47__ = 'defer_47: {
rt::sys::stdio::Capture::clear_stdout();
let lcode: u8 = match run_words(&vec![Str::lit("--json"), locked.clone()]) { Ok(v) => v, Err(e) => break 'defer_47 Err(e.into()) };
let is_root_uid: bool = matches!(rt::os::exists(&rt::text(&[&locked, &"/hidden.txt"])), Ok(true));
if !is_root_uid {
assert_eq!(lcode, 1);
let lout: Str = match rt::sys::stdio::Capture::stdout_text() { Ok(v) => v, Err(e) => break 'defer_47 Err(e.into()) };
assert!(lout.contains("\"error\":\"Permission denied\""));
let mut lat: u64 = 0;
match rt::json::skip_value(lout.as_bytes(), &mut lat) { Ok(v) => v, Err(e) => break 'defer_47 Err(e.into()) };
assert!(lat == lout.len() as u64 - 1 && lout.as_bytes()[lout.len() - 1] == b'\n');
};
Ok(())
};
let _ = run_cmd_ok("chmod", &vec![Str::lit("755"), locked.clone()]);
end_47__
};
let _ = rt::os::remove_all(&root);
end_46__
}
});
}

#[test]
fn p1_a_missing_operand_reports_on_stderr_while_a_valid_root_still_prints_and_the_run_exits_1() {
rt::testing::check(|| {
{
let _layer_55 = rt::tasks::deterministic();
let _layer_56 = rt::sys::SystemEnv::provide();
let _layer_57 = rt::sys::SystemFs::provide();
let _layer_58 = rt::sys::SystemProcess::provide();
let _layer_59 = rt::sys::clock::Live::provide();
let _layer_60 = rt::sys::stdio::Capture::provide();

let root: Str = fresh_dir("multi-root-missing")?;
let end_54__ = 'defer_54: {
let good: Str = rt::text(&[&root, &"/good"]);
match rt::sys::fs::make_dir_all(&good) { Ok(v) => v, Err(e) => break 'defer_54 Err(e.into()) };
match write_n(&rt::text(&[&good, &"/one.bin"]), 4096) { Ok(v) => v, Err(e) => break 'defer_54 Err(e.into()) };
let missing: Str = rt::text(&[&root, &"/nope"]);
// GNU `du`: the readable operand prints, the missing one is named on stderr, exit 1.
rt::sys::stdio::Capture::clear_stdout();
rt::sys::stdio::Capture::clear_stderr();
assert_eq!(match run_words(&vec![Str::lit("-s"), good.clone(), missing.clone()]) { Ok(v) => v, Err(e) => break 'defer_54 Err(e.into()) }, 1);
let out: Str = match rt::sys::stdio::Capture::stdout_text() { Ok(v) => v, Err(e) => break 'defer_54 Err(e.into()) };
let err: Str = match rt::sys::stdio::Capture::stderr_text() { Ok(v) => v, Err(e) => break 'defer_54 Err(e.into()) };
assert!(out.contains(&*good) && !out.contains("nope"));
assert!(err.contains("cannot access") && err.contains(&*missing));
// Order does not matter: one bad operand never swallows the good one that follows it.
rt::sys::stdio::Capture::clear_stdout();
rt::sys::stdio::Capture::clear_stderr();
assert_eq!(match run_words(&vec![Str::lit("-s"), missing.clone(), good.clone()]) { Ok(v) => v, Err(e) => break 'defer_54 Err(e.into()) }, 1);
let out2: Str = match rt::sys::stdio::Capture::stdout_text() { Ok(v) => v, Err(e) => break 'defer_54 Err(e.into()) };
let err2: Str = match rt::sys::stdio::Capture::stderr_text() { Ok(v) => v, Err(e) => break 'defer_54 Err(e.into()) };
assert!(out2.contains(&*good) && err2.contains(&*missing));
Ok(())
};
let _ = rt::os::remove_all(&root);
end_54__
}
});
}

#[test]
fn p1_json_top_0_still_reports_the_true_total_entries_it_hid() {
rt::testing::check(|| {
{
let _layer_62 = rt::tasks::deterministic();
let _layer_63 = rt::sys::SystemEnv::provide();
let _layer_64 = rt::sys::SystemFs::provide();
let _layer_65 = rt::sys::SystemProcess::provide();
let _layer_66 = rt::sys::clock::Live::provide();
let _layer_67 = rt::sys::stdio::Capture::provide();

let root: Str = fresh_dir("json-top-zero")?;
let end_61__ = 'defer_61: {
match rt::sys::fs::make_dir_all(&rt::text(&[&root, &"/sub"])) { Ok(v) => v, Err(e) => break 'defer_61 Err(e.into()) };
match write_n(&rt::text(&[&root, &"/one.bin"]), 4096) { Ok(v) => v, Err(e) => break 'defer_61 Err(e.into()) };
match write_n(&rt::text(&[&root, &"/two.bin"]), 2048) { Ok(v) => v, Err(e) => break 'defer_61 Err(e.into()) };
// One directory plus two files: three rows the `--top 0` view shows none of.
rt::sys::stdio::Capture::clear_stdout();
assert_eq!(match run_words(&vec![Str::lit("--json"), Str::lit("--top"), Str::lit("0"), root.clone()]) { Ok(v) => v, Err(e) => break 'defer_61 Err(e.into()) }, 0);
let out: Str = match rt::sys::stdio::Capture::stdout_text() { Ok(v) => v, Err(e) => break 'defer_61 Err(e.into()) };
assert!(out.contains("\"entries\":[]"));
assert!(out.contains("\"total_entries\":3"));
// The tree view reads the other count implementation and answers the same number.
rt::sys::stdio::Capture::clear_stdout();
assert_eq!(match run_words(&vec![Str::lit("--json"), Str::lit("--tree"), Str::lit("--top"), Str::lit("0"), root.clone()]) { Ok(v) => v, Err(e) => break 'defer_61 Err(e.into()) }, 0);
let tout: Str = match rt::sys::stdio::Capture::stdout_text() { Ok(v) => v, Err(e) => break 'defer_61 Err(e.into()) };
assert!(tout.contains("\"entries\":[]"));
assert!(tout.contains("\"total_entries\":3"));
Ok(())
};
let _ = rt::os::remove_all(&root);
end_61__
}
});
}

#[test]
fn p1_tree_by_ext_prints_the_extension_table_beside_the_tree() {
rt::testing::check(|| {
{
let _layer_69 = rt::tasks::deterministic();
let _layer_70 = rt::sys::SystemEnv::provide();
let _layer_71 = rt::sys::SystemFs::provide();
let _layer_72 = rt::sys::SystemProcess::provide();
let _layer_73 = rt::sys::clock::Live::provide();
let _layer_74 = rt::sys::stdio::Capture::provide();

let root: Str = fresh_dir("tree-by-ext")?;
let end_68__ = 'defer_68: {
match write_n(&rt::text(&[&root, &"/a.log"]), 4096) { Ok(v) => v, Err(e) => break 'defer_68 Err(e.into()) };
match write_n(&rt::text(&[&root, &"/b.txt"]), 2048) { Ok(v) => v, Err(e) => break 'defer_68 Err(e.into()) };
rt::sys::stdio::Capture::clear_stdout();
assert_eq!(match run_words(&vec![Str::lit("--tree"), Str::lit("--by-ext"), root.clone()]) { Ok(v) => v, Err(e) => break 'defer_68 Err(e.into()) }, 0);
let out: Str = match rt::sys::stdio::Capture::stdout_text() { Ok(v) => v, Err(e) => break 'defer_68 Err(e.into()) };
// Both halves: the indented tree and the extension table `--by-ext` promises.
assert!(out.contains("a.log") && out.contains("b.txt"));
assert!(out.contains("By extension:"));
assert!(out.contains(".log") && out.contains(".txt"));
Ok(())
};
let _ = rt::os::remove_all(&root);
end_68__
}
});
}

#[test]
fn p1_json_tree_lists_every_entry_unless_top_caps_it() {
rt::testing::check(|| {
{
let _layer_77 = rt::tasks::deterministic();
let _layer_78 = rt::sys::SystemEnv::provide();
let _layer_79 = rt::sys::SystemFs::provide();
let _layer_80 = rt::sys::SystemProcess::provide();
let _layer_81 = rt::sys::clock::Live::provide();
let _layer_82 = rt::sys::stdio::Capture::provide();

let root: Str = fresh_dir("json-tree-uncapped")?;
let end_75__ = 'defer_75: {
for i in 0..30u64 {
match write_n(&rt::text(&[&root, &"/f", &i, &".bin"]), 1024) { Ok(v) => v, Err(e) => break 'defer_75 Err(e.into()) };
}
// `--tree` is the unlimited view, so its JSON holds all thirty rows and is not truncated.
rt::sys::stdio::Capture::clear_stdout();
assert_eq!(match run_words(&vec![Str::lit("--json"), Str::lit("--tree"), root.clone()]) { Ok(v) => v, Err(e) => break 'defer_75 Err(e.into()) }, 0);
let out: Str = match rt::sys::stdio::Capture::stdout_text() { Ok(v) => v, Err(e) => break 'defer_75 Err(e.into()) };
assert!(out.contains("\"total_entries\":30"));
assert!(!out.contains("\"truncated\":true"));
// Plain `--json` keeps its documented default of 20 rows, and says that it truncated.
rt::sys::stdio::Capture::clear_stdout();
assert_eq!(match run_words(&vec![Str::lit("--json"), root.clone()]) { Ok(v) => v, Err(e) => break 'defer_75 Err(e.into()) }, 0);
let capped: Str = match rt::sys::stdio::Capture::stdout_text() { Ok(v) => v, Err(e) => break 'defer_75 Err(e.into()) };
assert!(capped.contains("\"total_entries\":30"));
assert!(capped.contains("\"truncated\":true"));
// An explicit `--top` still caps the tree JSON.
rt::sys::stdio::Capture::clear_stdout();
assert_eq!(match run_words(&vec![Str::lit("--json"), Str::lit("--tree"), Str::lit("--top"), Str::lit("5"), root.clone()]) { Ok(v) => v, Err(e) => break 'defer_75 Err(e.into()) }, 0);
let five: Str = match rt::sys::stdio::Capture::stdout_text() { Ok(v) => v, Err(e) => break 'defer_75 Err(e.into()) };
assert!(five.contains("\"total_entries\":30"));
assert!(five.contains("\"truncated\":true"));
Ok(())
};
let _ = rt::os::remove_all(&root);
end_75__
}
});
}

#[test]
fn p1_bdu_sc_d_d_f_counts_the_file_operand_once_as_gnu_du_does() {
rt::testing::check(|| {
{
let _layer_84 = rt::tasks::deterministic();
let _layer_85 = rt::sys::SystemEnv::provide();
let _layer_86 = rt::sys::SystemFs::provide();
let _layer_87 = rt::sys::SystemProcess::provide();
let _layer_88 = rt::sys::clock::Live::provide();
let _layer_89 = rt::sys::stdio::Capture::provide();

let root: Str = fresh_dir("multi-root-file")?;
let end_83__ = 'defer_83: {
let d: Str = rt::text(&[&root, &"/d"]);
match rt::sys::fs::make_dir_all(&d.clone()) { Ok(v) => v, Err(e) => break 'defer_83 Err(e.into()) };
match write_n(&rt::text(&[&d, &"/f"]), 4096) { Ok(v) => v, Err(e) => break 'defer_83 Err(e.into()) };
rt::sys::stdio::Capture::clear_stdout();
assert_eq!(match run_words(&vec![Str::lit("-s"), Str::lit("-c"), d.clone()]) { Ok(v) => v, Err(e) => break 'defer_83 Err(e.into()) }, 0);
let one: Str = match rt::sys::stdio::Capture::stdout_text() { Ok(v) => v, Err(e) => break 'defer_83 Err(e.into()) };
rt::sys::stdio::Capture::clear_stdout();
assert_eq!(match run_words(&vec![Str::lit("-s"), Str::lit("-c"), d.clone(), rt::text(&[&d, &"/f"])]) { Ok(v) => v, Err(e) => break 'defer_83 Err(e.into()) }, 0);
let both: Str = match rt::sys::stdio::Capture::stdout_text() { Ok(v) => v, Err(e) => break 'defer_83 Err(e.into()) };
// The duplicate file operand prints nothing and adds nothing: the run is `d` alone.
assert_eq!(&*both, &*one);
assert!(!both.contains("/d/f"));
// A file operand first, then its parent: the file pays, and the parent loses those bytes.
rt::sys::stdio::Capture::clear_stdout();
assert_eq!(match run_words(&vec![Str::lit("-s"), Str::lit("-c"), rt::text(&[&d, &"/f"]), d.clone()]) { Ok(v) => v, Err(e) => break 'defer_83 Err(e.into()) }, 0);
let rev: Str = match rt::sys::stdio::Capture::stdout_text() { Ok(v) => v, Err(e) => break 'defer_83 Err(e.into()) };
assert!(rev.contains("/d/f"));
Ok(())
};
let _ = rt::os::remove_all(&root);
end_83__
}
});
}

/// A run's process exit code, mapped exactly as `main` maps a raised failure: an unreadable
/// path or a failed stdout write is a run failure (1), and only a bad command line is 2.
pub(crate) fn run_exit(words: &Vec<Str>) -> u8 {
match run_words(words) { Ok(v) => v, Err(rt::OneOf4::C(IoError { kind, path })) => {
rt::sys::stdio::eprintln(&format_io_error(kind, &path));
1
}, Err(rt::OneOf4::B(Fault::Help)) => 0, Err(rt::OneOf4::B(Fault::Version)) => 0, Err(rt::OneOf4::B(Fault::Usage)) => 2, Err(rt::OneOf4::B(Fault::UsageNamed(..))) => 2, Err(rt::OneOf4::A(BadSize { .. })) => 2, Err(rt::OneOf4::D(NcduError { .. })) => 2, }
}

#[test]
fn p1_a_missing_path_and_a_failed_stdout_write_exit_1_never_the_cli_usage_code_2() {
rt::testing::check(|| {
{
let _layer_92 = rt::tasks::deterministic();
let _layer_93 = rt::sys::SystemEnv::provide();
let _layer_94 = rt::sys::SystemFs::provide();
let _layer_95 = rt::sys::SystemProcess::provide();
let _layer_96 = rt::sys::clock::Live::provide();
let _layer_97 = rt::sys::stdio::Capture::provide();

let root: Str = fresh_dir("exit-one")?;
let end_90__ = 'defer_90: {
match write_n(&rt::text(&[&root, &"/one.bin"]), 4096) { Ok(v) => v, Err(e) => break 'defer_90 Err(e.into()) };
let missing: Str = rt::text(&[&root, &"/nope"]);
rt::sys::stdio::Capture::clear_stdout();
rt::sys::stdio::Capture::clear_stderr();
assert_eq!(run_exit(&vec![Str::lit("-s"), missing.clone()]), 1);
assert!((match rt::sys::stdio::Capture::stderr_text() { Ok(v) => v, Err(e) => break 'defer_90 Err(e.into()) }).contains("No such file"));
// A full/closed stdout is an I/O failure too: 1, not the usage error.
{
let _layer_91 = rt::sys::stdio::Full::provide();

assert_eq!(run_exit(&vec![Str::lit("-s"), root.clone()]), 1);
Ok(())
}
};
let _ = rt::os::remove_all(&root);
end_90__
}
});
}

pub(crate) fn first_newline(raw: &[u8]) -> u64 {
for i in 0..raw.len() as u64 {
if raw[i as usize] == b'\n' {
return i;
}
}
raw.len() as u64
}

/// The multiplier a parsed command line's `-B` named, or `0` when the line names no `-B`.
pub(crate) fn parsed_block_size(words: &Vec<Str>) -> Result<u64, rt::OneOf2<BadSize, Fault>> {
match parse_args(words)?.report.block {
BlockUnit::Bytes | BlockUnit::KiB | BlockUnit::MiB | BlockUnit::Human => Ok(0),
other => Ok(du_unit(other)),
}
}

#[test]
fn t_9_b_block_size_reads_gnu_size_specs_stays_distinct_from_b_and_refuses_bad_ones() {
rt::testing::check(|| {
// A count alone is bytes, and a unit alone is a multiplier of 1 (`-BK` = 1024, `-BKB` = 1000).
assert!(parse_block_size("1") == Some(1));
assert!(parse_block_size("512") == Some(512));
assert!(parse_block_size("1024") == Some(1024));
assert!(parse_block_size("4096") == Some(4096));
assert!(parse_block_size("K") == Some(1024));
assert!(parse_block_size("1K") == Some(1024));
assert!(parse_block_size("KiB") == Some(1024));
assert!(parse_block_size("1KiB") == Some(1024));
assert!(parse_block_size("KB") == Some(1000));
assert!(parse_block_size("2KB") == Some(2000));
assert!(parse_block_size("M") == Some(1_048_576));
assert!(parse_block_size("MiB") == Some(1_048_576));
assert!(parse_block_size("MB") == Some(1_000_000));
assert!(parse_block_size("G") == Some(1_073_741_824));
assert!(parse_block_size("GiB") == Some(1_073_741_824));
assert!(parse_block_size("GB") == Some(1_000_000_000));
assert!(parse_block_size("T") == Some(1_099_511_627_776));
assert!(parse_block_size("TiB") == Some(1_099_511_627_776));
assert!(parse_block_size("TB") == Some(1_000_000_000_000));
assert!(parse_block_size("P") == Some(1_125_899_906_842_624));
assert!(parse_block_size("PiB") == Some(1_125_899_906_842_624));
assert!(parse_block_size("PB") == Some(1_000_000_000_000_000));
assert!(parse_block_size("B") == Some(1));
assert!(parse_block_size("1B") == Some(1));
// GNU `du` reads the suffix case-insensitively, and surrounding blanks are not part of it.
assert!(parse_block_size("1k") == Some(1024));
assert!(parse_block_size("1mb") == Some(1_000_000));
assert!(parse_block_size(" 4K ") == Some(4096));
// Zero, empty, a fraction, an unknown suffix and an overflowing product are all refused.
assert!(parse_block_size("") == None);
assert!(parse_block_size("   ") == None);
assert!(parse_block_size("0") == None);
assert!(parse_block_size("0K") == None);
assert!(parse_block_size("000") == None);
assert!(parse_block_size("1.5K") == None);
assert!(parse_block_size("xyz") == None);
assert!(parse_block_size("-1") == None);
assert!(parse_block_size("1X") == None);
assert!(parse_block_size("KX") == None);
assert!(parse_block_size("1KiX") == None);
assert!(parse_block_size("KiX") == None);
assert!(parse_block_size("1KiBB") == None);
assert!(parse_block_size("99999999999999999999999") == None);
assert!(parse_block_size("18446744073709551615K") == None);
// Every spelling on the command line lands in the same multiplier.
assert_eq!(parsed_block_size(&vec![Str::lit("-B1"), Str::lit("-s"), Str::lit(".")])?, 1);
assert_eq!(parsed_block_size(&vec![Str::lit("--block-size=1"), Str::lit("-s"), Str::lit("--"), Str::lit(".")])?, 1);
assert_eq!(parsed_block_size(&vec![Str::lit("-s"), Str::lit("-B1"), Str::lit("-c"), Str::lit("--"), Str::lit(".")])?, 1);
assert_eq!(parsed_block_size(&vec![Str::lit("-B"), Str::lit("1"), Str::lit("-s"), Str::lit(".")])?, 1);
assert_eq!(parsed_block_size(&vec![Str::lit("-BK"), Str::lit("-s"), Str::lit(".")])?, 1024);
assert_eq!(parsed_block_size(&vec![Str::lit("-BKB"), Str::lit("-s"), Str::lit(".")])?, 1000);
assert_eq!(parsed_block_size(&vec![Str::lit("-B4096"), Str::lit("-s"), Str::lit(".")])?, 4096);
assert_eq!(parsed_block_size(&vec![Str::lit("-B"), Str::lit("1K"), Str::lit("-s"), Str::lit(".")])?, 1024);
assert_eq!(parsed_block_size(&vec![Str::lit("--block-size"), Str::lit("1MiB"), Str::lit("-s"), Str::lit(".")])?, 1_048_576);
// A clustered flag keeps its own value: `-sB1` is `-s -B1`, not an unknown `-sB`.
assert_eq!(parsed_block_size(&vec![Str::lit("-sB1"), Str::lit(".")])?, 1);
assert_eq!(parsed_block_size(&vec![Str::lit("-B1"), Str::lit("-a"), Str::lit(".")])?, 1);
assert_eq!(du_unit(BlockUnit::Blocks(1000)), 1000);
assert_eq!(du_unit(BlockUnit::KiB), 1024);
// -B alone is a Du view over allocated blocks; -b stays apparent size at block size 1.
let alloc: AppOpts = parse_args(&vec![Str::lit("-B1"), Str::lit("-s"), Str::lit(".")])?;
assert!(matches!(alloc.mode, OutputMode::Du) && alloc.report.summarize && !alloc.report.apparent);
let app: AppOpts = parse_args(&vec![Str::lit("-B1"), Str::lit("-a"), Str::lit("-s"), Str::lit(".")])?;
assert!(app.report.apparent && matches!(app.mode, OutputMode::Du));
let bb: AppOpts = parse_args(&vec![Str::lit("-b"), Str::lit(".")])?;
assert!(bb.report.apparent && matches!(bb.report.block, BlockUnit::Bytes));
// -B never turns the ranked view into the TUI, even without -s/-c.
assert!(matches!(parse_args(&vec![Str::lit("-B1"), Str::lit(".")])?.mode, OutputMode::Du));
// A refused spec is a usage error (exit 2) that quotes what it read.
assert!(matches!(parse_named(&vec![Str::lit("-B0"), Str::lit("-s"), Str::lit(".")]), Some(m0) if m0.contains("--block-size") && m0.contains("'0'")));
assert!(matches!(parse_named(&vec![Str::lit("-Bxyz"), Str::lit(".")]), Some(m1) if m1.contains("'xyz'")));
assert!(matches!(parse_named(&vec![Str::lit("--block-size="), Str::lit(".")]), Some(m2) if m2.contains("--block-size")));
assert!(matches!(parse_named(&vec![Str::lit("--block-size"), Str::lit("0"), Str::lit(".")]), Some(m3) if m3.contains("'0'")));
assert!(matches!(parse_named(&vec![Str::lit("-B"), Str::lit("1.5K"), Str::lit("-s"), Str::lit(".")]), Some(m4) if m4.contains("'1.5K'")));
// The fixed units name their own size, so combining them with -B is refused like -k/-m/-b.
assert!(matches!(parse_named(&vec![Str::lit("-B1"), Str::lit("-k"), Str::lit(".")]), Some(m5) if m5.contains("--block-size") && m5.contains("-k")));
assert!(matches!(parse_named(&vec![Str::lit("-B1"), Str::lit("-m"), Str::lit(".")]), Some(m6) if m6.contains("-B/--block-size")));
assert!(matches!(parse_named(&vec![Str::lit("-b"), Str::lit("-B1"), Str::lit(".")]), Some(m7) if m7.contains("-b")));
assert!(matches!(parse_named(&vec![Str::lit("-h"), Str::lit("-B1"), Str::lit(".")]), Some(m8) if m8.contains("-h")));
// Ceiling division, and an entry with no bytes is zero blocks rather than one.
let mut zero: Bytes = Bytes::new();
push_du_size(&mut zero, 0, BlockUnit::Blocks(4096), false);
assert_eq!(&*bytes_str(&zero)?, "0");
let mut exact: Bytes = Bytes::new();
push_du_size(&mut exact, 4096, BlockUnit::Blocks(4096), false);
assert_eq!(&*bytes_str(&exact)?, "1");
let mut over: Bytes = Bytes::new();
push_du_size(&mut over, 4097, BlockUnit::Blocks(4096), false);
assert_eq!(&*bytes_str(&over)?, "2");
let mut bytes1: Bytes = Bytes::new();
push_du_size(&mut bytes1, 5000, BlockUnit::Blocks(1), false);
assert_eq!(&*bytes_str(&bytes1)?, "5000");
Ok(())
});
}

#[test]
fn t_9_b_scales_du_lines_b1_prints_allocated_bytes_and_a_switches_the_size_it_scales() {
rt::testing::check(|| {
{
let _layer_100 = rt::tasks::deterministic();
let _layer_101 = rt::sys::SystemEnv::provide();
let _layer_102 = rt::sys::SystemFs::provide();

let root: Str = fresh_dir("du-block-size")?;
let end_99__ = 'defer_99: {
match write_n(&rt::text(&[&root, &"/f"]), 5000) { Ok(v) => v, Err(e) => break 'defer_99 Err(e.into()) };
let mut ro: ReportOpts = ReportOpts::default();
ro.summarize = true;
ro.scan_ms = 0;
ro.block = BlockUnit::Blocks(1);
let mut rep: SummaryReport = unwrap_sum(scan_summary_str(&root, ScanOpts::default(), ro));
rep.scan_ms = 0;
// -B1 counts allocated bytes, so the line is the disk total with no rounding.
let mut one: Bytes = Bytes::new();
render_du_summary(&rep, ro, false, &mut one);
assert_eq!(&*(match bytes_str(&one) { Ok(v) => v, Err(e) => break 'defer_99 Err(e.into()) }), &*rt::text(&[&rep.root_dsize, &"\t", &root, &"\n"]));
// -B1024 rounds up: the root and the -c total agree, byte for byte.
ro.block = BlockUnit::Blocks(1024);
let mut kib: Bytes = Bytes::new();
render_du_summary(&rep, ro, true, &mut kib);
let want_kib: u64 = (rep.root_dsize + 1023) / 1024;
assert_eq!(&*(match bytes_str(&kib) { Ok(v) => v, Err(e) => break 'defer_99 Err(e.into()) }), &*rt::text(&[&want_kib, &"\t", &root, &"\n", &want_kib, &"\ttotal\n"]));
// -B4096 rounds the same disk total up to page-sized blocks instead.
ro.block = BlockUnit::Blocks(4096);
let want_pg: u64 = (rep.root_dsize + 4095) / 4096;
let mut pg: Bytes = Bytes::new();
render_du_summary(&rep, ro, false, &mut pg);
assert_eq!(&*(match bytes_str(&pg) { Ok(v) => v, Err(e) => break 'defer_99 Err(e.into()) }), &*rt::text(&[&want_pg, &"\t", &root, &"\n"]));
// -a keeps -B's multiplier but scales apparent bytes: -B1 -a reads like -b.
ro.apparent = true;
ro.block = BlockUnit::Blocks(1);
let mut app: Bytes = Bytes::new();
render_du_summary(&rep, ro, false, &mut app);
assert_eq!(&*(match bytes_str(&app) { Ok(v) => v, Err(e) => break 'defer_99 Err(e.into()) }), &*rt::text(&[&"5000\t", &root, &"\n"]));
ro.block = BlockUnit::Blocks(1024);
let mut app_k: Bytes = Bytes::new();
render_du_summary(&rep, ro, false, &mut app_k);
assert_eq!(&*(match bytes_str(&app_k) { Ok(v) => v, Err(e) => break 'defer_99 Err(e.into()) }), &*rt::text(&[&"5\t", &root, &"\n"]));
Ok(())
};
let _ = rt::os::remove_all(&root);
end_99__
}
});
}

pub(crate) fn fmt_du_human_str(bytes: u64, si: bool) -> Str {
let mut b: Bytes = Bytes::new();
push_du_human(&mut b, bytes, si);
bytes_to_str_lossy(&b, 0, b.len() as u64)
}

#[test]
fn gnu_du_flag_parity_si_with_s_negative_t_threshold_and_s_d_conflict() {
rt::testing::check(|| {
// [T35] --si enables base-1000 human-readable output on its own in du-style views.
let si_s: AppOpts = parse_args(&vec![Str::lit("--si"), Str::lit("-s"), Str::lit(".")])?;
assert!(matches!(si_s.mode, OutputMode::Du) && si_s.report.summarize && si_s.report.si && matches!(si_s.report.block, BlockUnit::Human));
let sk_si: AppOpts = parse_args(&vec![Str::lit("-sk"), Str::lit("--si"), Str::lit(".")])?;
assert!(matches!(sk_si.mode, OutputMode::Du) && matches!(sk_si.report.block, BlockUnit::KiB));
let sb_si: AppOpts = parse_args(&vec![Str::lit("-sb"), Str::lit("--si"), Str::lit(".")])?;
assert!(matches!(sb_si.mode, OutputMode::Du) && matches!(sb_si.report.block, BlockUnit::Bytes));
// GNU du ceiling rounding + lowercase 'k' for SI vs uppercase 'K' for binary.
assert!(fmt_du_human_str(0, true) == "0" && fmt_du_human_str(999, true) == "999");
assert!(fmt_du_human_str(1000, true) == "1.0k" && fmt_du_human_str(1001, true) == "1.1k");
assert!(fmt_du_human_str(1901, true) == "2.0k" && fmt_du_human_str(4096, true) == "4.1k");
assert!(fmt_du_human_str(9900, true) == "9.9k" && fmt_du_human_str(9901, true) == "10k");
assert!(fmt_du_human_str(10001, true) == "11k" && fmt_du_human_str(16384, true) == "17k");
assert!(fmt_du_human_str(20480, true) == "21k" && fmt_du_human_str(999000, true) == "999k");
assert_eq!(&*fmt_du_human_str(999001, true), "1.0M");
assert!(fmt_du_human_str(1024, false) == "1.0K" && fmt_du_human_str(1025, false) == "1.1K");
assert!(fmt_du_human_str(4096, false) == "4.0K" && fmt_du_human_str(20480, false) == "20K");
assert!(fmt_du_human_str(20481, false) == "21K" && fmt_du_human_str(1047552, false) == "1023K");
assert_eq!(&*fmt_du_human_str(1047553, false), "1.0M");
// [T36] Negative -t/--threshold sets an upper bound (<= |SIZE|); -0 and malformed values fail.
assert!(parse_threshold("-1K", false)? == Threshold::Max(1024));
assert!(parse_threshold("-1K", true)? == Threshold::Max(1000));
assert!(parse_threshold("-1KB", false)? == Threshold::Max(1000));
assert!(parse_threshold("+8K", false)? == Threshold::Min(8192));
assert!(parse_threshold("0", false)? == Threshold::Min(0));
assert!(matches!(parse_threshold("-0", false), Err(..)));
assert!(matches!(parse_threshold("-0K", false), Err(..)));
assert!(matches!(parse_threshold("-", false), Err(..)));
assert!(matches!(parse_threshold("--1K", false), Err(..)));
assert!(matches!(parse_threshold("-banana", false), Err(..)));
let neg_t: AppOpts = parse_args(&vec![Str::lit("-s"), Str::lit("-t"), Str::lit("-1K"), Str::lit(".")])?;
assert!(neg_t.report.min_bytes == 0 && neg_t.report.max_bytes == Some(1024));
// [T37] -s/--summarize conflicts with -d/--max-depth.
assert!(matches!(parse_named(&vec![Str::lit("-sk"), Str::lit("-d"), Str::lit("1"), Str::lit(".")]), Some(m1) if m1.contains("--max-depth=1")));
assert!(matches!(parse_named(&vec![Str::lit("-s"), Str::lit("-d"), Str::lit("0"), Str::lit(".")]), Some(m0) if m0.contains("--max-depth=0")));
assert!(matches!(parse_named(&vec![Str::lit("--summarize"), Str::lit("--max-depth=2"), Str::lit(".")]), Some(m2) if m2.contains("--max-depth=2")));
// Live tree + streaming summary parity for --si and negative -t.
{
let _layer_104 = rt::tasks::deterministic();
let _layer_105 = rt::sys::SystemEnv::provide();
let _layer_106 = rt::sys::SystemFs::provide();

let root: Str = fresh_dir("du-flags-parity")?;
let end_103__ = 'defer_103: {
match rt::sys::fs::make_dir_all(&rt::text(&[&root, &"/small"])) { Ok(v) => v, Err(e) => break 'defer_103 Err(e.into()) };
match write_n(&rt::text(&[&root, &"/big.bin"]), 16384) { Ok(v) => v, Err(e) => break 'defer_103 Err(e.into()) };
match write_n(&rt::text(&[&root, &"/small/tiny.txt"]), 10) { Ok(v) => v, Err(e) => break 'defer_103 Err(e.into()) };
let mut ro_si: ReportOpts = ReportOpts::default();
ro_si.summarize = true;
ro_si.apparent = true;
ro_si.si = true;
ro_si.block = BlockUnit::Human;
let rep_si: SummaryReport = unwrap_sum(scan_summary_str(&root, ScanOpts::default(), ro_si));
let mut out_si: Bytes = Bytes::new();
render_du_summary(&rep_si, ro_si, false, &mut out_si);
assert_eq!(&*(match bytes_str(&out_si) { Ok(v) => v, Err(e) => break 'defer_103 Err(e.into()) }), &*rt::text(&[&"17k\t", &root, &"\n"]));
// Negative threshold -t -1K: omits 16394-byte root, keeps 10-byte subdir (tree == summary).
let mut ro_neg: ReportOpts = ReportOpts::default();
ro_neg.apparent = true;
ro_neg.max_bytes = Some(1024);
ro_neg.block = BlockUnit::Bytes;
let rep_neg: SummaryReport = unwrap_sum(scan_summary_str(&root, ScanOpts::default(), ro_neg));
let (mut t_neg, mut sc_neg) = scan_at(&root, ScanOpts::default());
sc_neg.scan_all(&mut t_neg);
let mut sum_out: Bytes = Bytes::new();
render_du_summary(&rep_neg, ro_neg, false, &mut sum_out);
let mut tree_out: Bytes = Bytes::new();
render_du_tree(&t_neg, ro_neg, false, &mut tree_out);
let stxt: Str = match bytes_str(&sum_out) { Ok(v) => v, Err(e) => break 'defer_103 Err(e.into()) };
assert_eq!(&*stxt, &*(match bytes_str(&tree_out) { Ok(v) => v, Err(e) => break 'defer_103 Err(e.into()) }));
let small_path: Str = rt::path::join_in(rt::path::host_flavor(), &root, "small");
assert_eq!(&*stxt, &*rt::text(&[&"10\t", &small_path, &"\n"]));
// With -s and -t -1K: root (16394B > 1024B) produces empty stdout.
ro_neg.summarize = true;
let mut sum_s: Bytes = Bytes::new();
render_du_summary(&rep_neg, ro_neg, false, &mut sum_s);
assert_eq!(sum_s.len() as u64, 0);
Ok(())
};
let _ = rt::os::remove_all(&root);
end_103__
}
});
}

#[test]
fn t34_unreadable_dir_operand_prints_own_size_line_stderr_diagnostic_and_exits_1() {
rt::testing::check(|| {
{
let _layer_108 = rt::tasks::deterministic();
let _layer_109 = rt::sys::SystemEnv::provide();
let _layer_110 = rt::sys::SystemFs::provide();
let _layer_111 = rt::sys::SystemProcess::provide();
let _layer_112 = rt::sys::clock::Live::provide();
let _layer_113 = rt::sys::stdio::Capture::provide();

let root: Str = fresh_dir("unreadable-root-operand")?;
let locked: Str = rt::text(&[&root, &"/noperm"]);
let open_dir: Str = rt::text(&[&root, &"/open"]);
let end_107__ = 'defer_107: {
match rt::sys::fs::make_dir_all(&locked.clone()) { Ok(v) => v, Err(e) => break 'defer_107 Err(e.into()) };
match rt::sys::fs::make_dir_all(&open_dir.clone()) { Ok(v) => v, Err(e) => break 'defer_107 Err(e.into()) };
match write_n(&rt::text(&[&locked, &"/secret.bin"]), 4096) { Ok(v) => v, Err(e) => break 'defer_107 Err(e.into()) };
match write_n(&rt::text(&[&open_dir, &"/ok.bin"]), 4096) { Ok(v) => v, Err(e) => break 'defer_107 Err(e.into()) };
match run_cmd_ok("chmod", &vec![Str::lit("000"), locked.clone()]) { Ok(v) => v, Err(e) => break 'defer_107 Err(e.into()) };
let is_root_uid: bool = matches!(rt::os::exists(&rt::text(&[&locked, &"/secret.bin"])), Ok(true));
if !is_root_uid {
// Streaming summary path: prints own dir line + stderr error + exit 1.
rt::sys::stdio::Capture::clear_stdout();
rt::sys::stdio::Capture::clear_stderr();
assert_eq!(match run_words(&vec![Str::lit("-sk"), locked.clone()]) { Ok(v) => v, Err(e) => break 'defer_107 Err(e.into()) }, 1);
let out1: Str = match rt::sys::stdio::Capture::stdout_text() { Ok(v) => v, Err(e) => break 'defer_107 Err(e.into()) };
let err1: Str = match rt::sys::stdio::Capture::stderr_text() { Ok(v) => v, Err(e) => break 'defer_107 Err(e.into()) };
assert!(out1.ends_with(&*rt::text(&[&"\t", &locked, &"\n"])) && err1.contains(&*locked) && err1.contains("Permission denied"));
// Full Tree path (--top 500 > TOP_K_FAST_CAP): identical size line + stderr + exit 1.
rt::sys::stdio::Capture::clear_stdout();
rt::sys::stdio::Capture::clear_stderr();
assert_eq!(match run_words(&vec![Str::lit("-sk"), Str::lit("--top"), Str::lit("500"), locked.clone()]) { Ok(v) => v, Err(e) => break 'defer_107 Err(e.into()) }, 1);
let out2: Str = match rt::sys::stdio::Capture::stdout_text() { Ok(v) => v, Err(e) => break 'defer_107 Err(e.into()) };
let err2: Str = match rt::sys::stdio::Capture::stderr_text() { Ok(v) => v, Err(e) => break 'defer_107 Err(e.into()) };
assert!(out2 == out1 && err2.contains(&*locked) && err2.contains("Permission denied"));
// Multi-operand forest path: prints both locked dir's own line and readable sibling, exits 1.
rt::sys::stdio::Capture::clear_stdout();
rt::sys::stdio::Capture::clear_stderr();
assert_eq!(match run_words(&vec![Str::lit("-sk"), locked.clone(), open_dir.clone()]) { Ok(v) => v, Err(e) => break 'defer_107 Err(e.into()) }, 1);
let out3: Str = match rt::sys::stdio::Capture::stdout_text() { Ok(v) => v, Err(e) => break 'defer_107 Err(e.into()) };
let err3: Str = match rt::sys::stdio::Capture::stderr_text() { Ok(v) => v, Err(e) => break 'defer_107 Err(e.into()) };
assert!(out3.contains(&*rt::text(&[&"\t", &locked, &"\n"])) && out3.contains(&*rt::text(&[&"\t", &open_dir, &"\n"])) && err3.contains(&*locked));
// --json still emits a structured root error document on both summary and full Tree paths.
rt::sys::stdio::Capture::clear_stdout();
rt::sys::stdio::Capture::clear_stderr();
assert_eq!(match run_words(&vec![Str::lit("--json"), Str::lit("--top"), Str::lit("500"), locked.clone()]) { Ok(v) => v, Err(e) => break 'defer_107 Err(e.into()) }, 1);
let jout: Str = match rt::sys::stdio::Capture::stdout_text() { Ok(v) => v, Err(e) => break 'defer_107 Err(e.into()) };
assert!(jout.contains("\"error\":\"Permission denied\"") && jout.contains("\"error_count\":1"));
};
Ok(())
};
{
let _ = run_cmd_ok("chmod", &vec![Str::lit("755"), locked.clone()]);
let _ = rt::os::remove_all(&root);
}
end_107__
}
});
}

#[test]
fn derived_usage_text_and_spec_driven_raw_cli_helpers_cover_help_version_and_value_flags() {
rt::testing::check(|| {
let help: Str = usage_text();
assert!(help.starts_with(&*rt::text(&[&VERSION, &" — fast disk usage analyzer\n\n"])));
assert!(help.contains("Usage: hdu [OPTIONS] [PATH]..."));
assert!(help.contains("--top <N>"));
assert!(help.contains("-d, --max-depth <N>"));
assert!(help.contains("-B, --block-size <SIZE>"));
assert!(help.contains("-h, --human-readable"));
assert!(help.contains("--sort <KEY>"));
assert!(help.contains("--help") && !help.contains("-h, --help"));
assert!(help.contains("-V, --version"));
assert!(help.contains("Print help") && help.contains("Print version"));
let spec: heme_cli::Spec = command_spec();
assert!(is_value_long(&spec, b"--top") && is_value_long(&spec, b"--block-size") && is_value_long(&spec, b"--export-json"));
assert!(!is_value_long(&spec, b"--json") && !is_value_long(&spec, b"--help") && !is_value_long(&spec, b"--no-such"));
assert!(is_value_short(&spec, b'd') && is_value_short(&spec, b'B') && is_value_short(&spec, b'o') && is_value_short(&spec, b'E'));
assert!(!is_value_short(&spec, b'h') && !is_value_short(&spec, b'V') && !is_value_short(&spec, b'a') && !is_value_short(&spec, b'-'));
// `-o=<raw>` preserves raw bytes and `-E=<bad>` reports 1-based original argv index before splitting.
let raw_o: Bytes = heme_cli::raw_arg("-o=out-", &[0xff]);
let parsed_o: AppOpts = parse_raw_args(&[raw_o])?;
assert!(matches!(&parsed_o.raw_export_file, Some(ep) if ep.view_of() == b"out-\xff"));
let a_flag: Bytes = heme_cli::raw_arg("-a", &[]);
let bad_e: Bytes = heme_cli::raw_arg("-E=ok", &[0xff]);
let bad_msg: Str = match 'try_114: {
let _ = match parse_raw_args(&[a_flag, bad_e]) { Ok(v) => v, Err(e) => break 'try_114 Err(e) };
Ok(Str::lit("<ok>"))
} { Ok(v) => v, Err(rt::OneOf2::B(Fault::UsageNamed(message))) => message, Err(e) => return Err(e.into()), };
heme_cli::assert_bad_utf8_named(&bad_msg, 2);
Ok(())
});
}

pub(crate) fn count_substr_bdu(hay: &str, needle: &str) -> u64 {
if needle.is_empty() || needle.len() > hay.len() {
return 0;
}
let mut hits: u64 = 0;
let mut i: u64 = 0;
while (i + needle.len() as u64) <= hay.len() as u64 {
let mut ok: bool = true;
for j in 0..needle.len() as u64 {
if hay.as_bytes()[(i + j) as usize] != needle.as_bytes()[j as usize] {
ok = false;
break;
}
}
if ok {
hits += 1;
i += needle.len() as u64;
} else {
i += 1;
}
}
hits
}

#[test]
fn run_forest_opts_emits_child_access_diagnostics_without_double_printing_unreadable_root() {
rt::testing::check(|| {
{
let _layer_118 = rt::tasks::deterministic();
let _layer_119 = rt::sys::SystemEnv::provide();
let _layer_120 = rt::sys::SystemFs::provide();
let _layer_121 = rt::sys::SystemProcess::provide();
let _layer_122 = rt::sys::clock::Live::provide();
let _layer_123 = rt::sys::stdio::Capture::provide();

let root: Str = fresh_dir_hard("forest-diags")?;
let locked_root: Str = join_host_path(&root, "locked_root");
let parent: Str = join_host_path(&root, "parent");
let locked_child: Str = join_host_path(&parent, "locked_child");
let missing: Str = join_host_path(&root, "missing");
let end_117__ = 'defer_117: {
match rt::sys::fs::make_dir_all(&locked_root) { Ok(v) => v, Err(e) => break 'defer_117 Err(e.into()) };
match rt::sys::fs::make_dir_all(&locked_child) { Ok(v) => v, Err(e) => break 'defer_117 Err(e.into()) };
match write_n(&join_host_path(&locked_root, "a.bin"), 4096) { Ok(v) => v, Err(e) => break 'defer_117 Err(e.into()) };
match write_n(&join_host_path(&locked_child, "b.bin"), 4096) { Ok(v) => v, Err(e) => break 'defer_117 Err(e.into()) };
match write_n(&join_host_path(&parent, "ok.bin"), 4096) { Ok(v) => v, Err(e) => break 'defer_117 Err(e.into()) };
match run_cmd_ok("chmod", &vec![Str::lit("000"), locked_root.clone(), locked_child.clone()]) { Ok(v) => v, Err(e) => break 'defer_117 Err(e.into()) };
let is_root_uid: bool = matches!(rt::os::exists(&join_host_path(&locked_root, "a.bin")), Ok(true));
if !is_root_uid {
rt::sys::stdio::Capture::clear_stdout();
rt::sys::stdio::Capture::clear_stderr();
assert_eq!(match run_words(&vec![Str::lit("-sk"), locked_root.clone(), parent.clone()]) { Ok(v) => v, Err(e) => break 'defer_117 Err(e.into()) }, 1);
let err1: Str = match rt::sys::stdio::Capture::stderr_text() { Ok(v) => v, Err(e) => break 'defer_117 Err(e.into()) };
assert_eq!(count_substr_bdu(&err1, &locked_root), 1);
assert_eq!(count_substr_bdu(&err1, &locked_child), 1);
rt::sys::stdio::Capture::clear_stdout();
rt::sys::stdio::Capture::clear_stderr();
assert_eq!(match run_words(&vec![Str::lit("--json"), rt::text(&[&locked_root, &"/"]), parent.clone(), missing.clone()]) { Ok(v) => v, Err(e) => break 'defer_117 Err(e.into()) }, 1);
let out2: Str = match rt::sys::stdio::Capture::stdout_text() { Ok(v) => v, Err(e) => break 'defer_117 Err(e.into()) };
let err2: Str = match rt::sys::stdio::Capture::stderr_text() { Ok(v) => v, Err(e) => break 'defer_117 Err(e.into()) };
assert!(out2.starts_with("{\"total_bytes\":"));
assert_eq!(count_substr_bdu(&err2, &locked_root), 1);
assert_eq!(count_substr_bdu(&err2, &locked_child), 1);
assert_eq!(count_substr_bdu(&err2, &missing), 1);
};
Ok(())
};
{
let _ = run_cmd_any("chmod", &vec![Str::lit("755"), locked_root.clone(), locked_child.clone()]);
let _ = rt::os::remove_all(&root);
}
end_117__
}
});
}

#[test]
fn render_du_summary_handles_excluded_cache_root_with_empty_dirs_without_trapping() {
rt::testing::check(|| {
{
let _layer_126 = rt::tasks::deterministic();
let _layer_127 = rt::sys::SystemEnv::provide();
let _layer_128 = rt::sys::SystemFs::provide();

let root: Str = fresh_dir("du-cache-root")?;
let end_124__ = 'defer_124: {
let cache: Str = rt::text(&[&root, &"/cache"]);
match rt::sys::fs::make_dir_all(&cache) { Ok(v) => v, Err(e) => break 'defer_124 Err(e.into()) };
match write_n(&rt::text(&[&cache, &"/inner.bin"]), 4096) { Ok(v) => v, Err(e) => break 'defer_124 Err(e.into()) };
let tag_txt: Str = rt::text(&[&CACHEDIR_SIG, &"\n"]);
let mut tag_bytes: Vec<u8> = Vec::new();
for i in 0..tag_txt.len() as u64 {
tag_bytes.push(tag_txt.as_bytes()[i as usize]);
}
match rt::sys::fs::write(&rt::text(&[&cache, &"/CACHEDIR.TAG"]), &tag_bytes) { Ok(v) => v, Err(e) => break 'defer_124 Err(e.into()) };
let mut so: ScanOpts = ScanOpts::default();
so.exclude_caches = true;
let mut ro: ReportOpts = ReportOpts::default();
ro.apparent = true;
ro.summarize = false;
ro.scan_ms = 0;
ro.block = BlockUnit::Bytes;
let rep: SummaryReport = unwrap_sum(scan_summary_str(&cache, so.clone_opts(), ro));
assert!(rep.root_is_dir && rep.dirs.is_empty());
let mut s_out: Bytes = Bytes::new();
render_du_summary(&rep, ro, false, &mut s_out);
assert_eq!(&*(match bytes_str(&s_out) { Ok(v) => v, Err(e) => break 'defer_124 Err(e.into()) }), &*rt::text(&[&"0\t", &cache, &"\n"]));
let mut s_tot: Bytes = Bytes::new();
render_du_summary(&rep, ro, true, &mut s_tot);
assert_eq!(&*(match bytes_str(&s_tot) { Ok(v) => v, Err(e) => break 'defer_124 Err(e.into()) }), &*rt::text(&[&"0\t", &cache, &"\n0\ttotal\n"]));
let (mut t, mut sc) = scan_at(&cache, so.clone_opts());
sc.scan_all(&mut t);
let mut t_tot: Bytes = Bytes::new();
render_du_tree(&t, ro, true, &mut t_tot);
assert_eq!(&*(match bytes_str(&t_tot) { Ok(v) => v, Err(e) => break 'defer_124 Err(e.into()) }), &*rt::text(&[&"0\t", &cache, &"\n0\ttotal\n"]));
ro.min_bytes = 1;
let mut s_filt: Bytes = Bytes::new();
render_du_summary(&rep, ro, false, &mut s_filt);
assert_eq!(&*(match bytes_str(&s_filt) { Ok(v) => v, Err(e) => break 'defer_124 Err(e.into()) }), "");
Ok(())
};
let _ = rt::os::remove_all(&root);
end_124__
}
});
}

#[test]
fn b75_h_l_p_last_wins_s_inodes_time_cli_flags_streaming_gate_and_a_help() {
rt::testing::check(|| {
let h_only: AppOpts = parse_args(&vec![Str::lit("-H"), Str::lit("d")])?;
assert!(h_only.scan.deref_args && !h_only.scan.deref);
assert!(!can_use_streaming_summary(&h_only, false));
let l_then_p: AppOpts = parse_args(&vec![Str::lit("-L"), Str::lit("-P"), Str::lit("d")])?;
assert!(!l_then_p.scan.deref && !l_then_p.scan.deref_args);
let lp_packed: AppOpts = parse_args(&vec![Str::lit("-LP"), Str::lit("d")])?;
assert!(!lp_packed.scan.deref && !lp_packed.scan.deref_args);
let p_then_h: AppOpts = parse_args(&vec![Str::lit("-P"), Str::lit("-H"), Str::lit("d")])?;
assert!(!p_then_h.scan.deref && p_then_h.scan.deref_args);
let shl_packed: AppOpts = parse_args(&vec![Str::lit("-sHL"), Str::lit("d")])?;
assert!(shl_packed.scan.deref && !shl_packed.scan.deref_args && shl_packed.report.summarize);
let l_then_h: AppOpts = parse_args(&vec![Str::lit("--dereference"), Str::lit("--dereference-args"), Str::lit("d")])?;
assert!(!l_then_h.scan.deref && l_then_h.scan.deref_args);
let h_then_p_long: AppOpts = parse_args(&vec![Str::lit("-H"), Str::lit("--no-dereference"), Str::lit("d")])?;
assert!(!h_then_p_long.scan.deref && !h_then_p_long.scan.deref_args);
// Values consumed by `-E` and operands after `--` must not alter deref mode.
let excl_p: AppOpts = parse_args(&vec![Str::lit("-L"), Str::lit("-E"), Str::lit("-P"), Str::lit("--"), Str::lit("-H")])?;
assert!(excl_p.scan.deref && !excl_p.scan.deref_args && excl_p.path == "-H");
let sep: AppOpts = parse_args(&vec![Str::lit("-S"), Str::lit("d")])?;
assert!(sep.report.separate_dirs && matches!(sep.mode, OutputMode::Du) && !can_use_streaming_summary(&sep, false));
assert!(parse_args(&vec![Str::lit("--separate-dirs"), Str::lit("d")])?.report.separate_dirs);
let ino: AppOpts = parse_args(&vec![Str::lit("--inodes"), Str::lit("d")])?;
assert!(ino.report.inodes && matches!(ino.mode, OutputMode::Du) && !can_use_streaming_summary(&ino, false));
let tm: AppOpts = parse_args(&vec![Str::lit("--time"), Str::lit("d")])?;
assert!(tm.report.show_time && matches!(tm.mode, OutputMode::Du) && !can_use_streaming_summary(&tm, false));
let help: Str = usage_text();
assert!(help.contains("-H, --dereference-args"));
assert!(help.contains("-P, --no-dereference"));
assert!(help.contains("-S, --separate-dirs"));
assert!(help.contains("--inodes"));
assert!(help.contains("--time"));
assert!(help.contains("dust-style"));
Ok(())
});
}

#[test]
fn threshold_keeps_binary_k_under_si_and_bare_b_keeps_its_output_suffix() {
rt::testing::check(|| {
assert_eq!(parse_args(&vec![Str::lit("--si"), Str::lit("-t"), Str::lit("1K"), Str::lit(".")])?.report.min_bytes, 1024);
assert_eq!(parse_args(&vec![Str::lit("-t"), Str::lit("1K"), Str::lit("--si"), Str::lit(".")])?.report.min_bytes, 1024);
assert_eq!(parse_args(&vec![Str::lit("--si"), Str::lit("--threshold=1KB"), Str::lit(".")])?.report.min_bytes, 1000);
assert_eq!(parse_args(&vec![Str::lit("--si"), Str::lit("-t"), Str::lit("1KiB"), Str::lit(".")])?.report.min_bytes, 1024);
assert!(parse_args(&vec![Str::lit("--si"), Str::lit("-t"), Str::lit("-1K"), Str::lit(".")])?.report.max_bytes == Some(1024));
assert!(parse_args(&vec![Str::lit("-t"), Str::lit("-1K"), Str::lit("--si"), Str::lit(".")])?.report.max_bytes == Some(1024));
assert!(parse_args(&vec![Str::lit("--si"), Str::lit("-t"), Str::lit("-1KB"), Str::lit(".")])?.report.max_bytes == Some(1000));
{
let _layer_131 = rt::tasks::deterministic();
let _layer_132 = rt::sys::SystemEnv::provide();
let _layer_133 = rt::sys::SystemFs::provide();
let _layer_134 = rt::sys::SystemProcess::provide();
let _layer_135 = rt::sys::clock::Live::provide();
let _layer_136 = rt::sys::stdio::Capture::provide();

let root = fresh_dir("du-si-thresh-bare-b")?;
let end_129__ = 'defer_129: {
let f0 = rt::text(&[&root, &"/f0"]);
let f1000 = rt::text(&[&root, &"/f1000"]);
let f1024 = rt::text(&[&root, &"/f1024"]);
let sub = rt::text(&[&root, &"/sub"]);
let f4096 = rt::text(&[&sub, &"/f4096"]);
match rt::sys::fs::make_dir_all(&sub) { Ok(v) => v, Err(e) => break 'defer_129 Err(e.into()) };
match write_n(&f0, 0) { Ok(v) => v, Err(e) => break 'defer_129 Err(e.into()) };
match write_n(&f1000, 1000) { Ok(v) => v, Err(e) => break 'defer_129 Err(e.into()) };
match write_n(&f1024, 1024) { Ok(v) => v, Err(e) => break 'defer_129 Err(e.into()) };
match write_n(&f4096, 4096) { Ok(v) => v, Err(e) => break 'defer_129 Err(e.into()) };
rt::sys::stdio::Capture::clear_stdout();
assert_eq!(match run_words(&vec![Str::lit("-a"), Str::lit("-s"), Str::lit("--si"), Str::lit("-t"), Str::lit("1K"), f1000.clone(), f1024.clone()]) { Ok(v) => v, Err(e) => break 'defer_129 Err(e.into()) }, 0);
assert_eq!(&*(match rt::sys::stdio::Capture::stdout_text() { Ok(v) => v, Err(e) => break 'defer_129 Err(e.into()) }), &*rt::text(&[&"1.1k\t", &f1024, &"\n"]));
rt::sys::stdio::Capture::clear_stdout();
assert_eq!(match run_words(&vec![Str::lit("-a"), Str::lit("-s"), Str::lit("--si"), Str::lit("-t"), Str::lit("1KB"), f1000.clone(), f1024.clone()]) { Ok(v) => v, Err(e) => break 'defer_129 Err(e.into()) }, 0);
assert_eq!(&*(match rt::sys::stdio::Capture::stdout_text() { Ok(v) => v, Err(e) => break 'defer_129 Err(e.into()) }), &*rt::text(&[&"1.0k\t", &f1000, &"\n1.1k\t", &f1024, &"\n"]));
rt::sys::stdio::Capture::clear_stdout();
assert_eq!(match run_words(&vec![Str::lit("-a"), Str::lit("-s"), Str::lit("--si"), Str::lit("-t"), Str::lit("-1K"), f1000.clone(), f1024.clone()]) { Ok(v) => v, Err(e) => break 'defer_129 Err(e.into()) }, 0);
assert_eq!(&*(match rt::sys::stdio::Capture::stdout_text() { Ok(v) => v, Err(e) => break 'defer_129 Err(e.into()) }), &*rt::text(&[&"1.0k\t", &f1000, &"\n1.1k\t", &f1024, &"\n"]));
rt::sys::stdio::Capture::clear_stdout();
assert_eq!(match run_words(&vec![Str::lit("-a"), Str::lit("-s"), Str::lit("--si"), Str::lit("-t"), Str::lit("-1KB"), f1000.clone(), f1024.clone()]) { Ok(v) => v, Err(e) => break 'defer_129 Err(e.into()) }, 0);
assert_eq!(&*(match rt::sys::stdio::Capture::stdout_text() { Ok(v) => v, Err(e) => break 'defer_129 Err(e.into()) }), &*rt::text(&[&"1.0k\t", &f1000, &"\n"]));
let specs: [Str; 17] = [Str::lit("K"), Str::lit("k"), Str::lit("1K"), Str::lit("01K"), Str::lit("KB"), Str::lit("kB"), Str::lit("1KB"), Str::lit("KiB"), Str::lit("1KiB"), Str::lit("M"), Str::lit("MB"), Str::lit("MiB"), Str::lit("1M"), Str::lit("G"), Str::lit("TB"), Str::lit("PiB"), Str::lit("E")];
let wants: [Str; 17] = [Str::lit("4K"), Str::lit("4K"), Str::lit("4"), Str::lit("4"), Str::lit("5kB"), Str::lit("5kB"), Str::lit("5"), Str::lit("4KiB"), Str::lit("4"), Str::lit("1M"), Str::lit("1MB"), Str::lit("1MiB"), Str::lit("1"), Str::lit("1G"), Str::lit("1TB"), Str::lit("1PiB"), Str::lit("1E")];
for i in 0..specs.len() as u64 {
rt::sys::stdio::Capture::clear_stdout();
assert_eq!(match run_words(&vec![Str::lit("-a"), Str::lit("-s"), Str::lit("-B"), specs[i as usize].clone(), f4096.clone()]) { Ok(v) => v, Err(e) => break 'defer_129 Err(e.into()) }, 0);
assert_eq!(&*(match rt::sys::stdio::Capture::stdout_text() { Ok(v) => v, Err(e) => break 'defer_129 Err(e.into()) }), &*rt::text(&[&wants[i as usize], &"\t", &f4096, &"\n"]));
}
rt::sys::stdio::Capture::clear_stdout();
assert_eq!(match run_words(&vec![Str::lit("-a"), Str::lit("-s"), Str::lit("--block-size=K"), f4096.clone()]) { Ok(v) => v, Err(e) => break 'defer_129 Err(e.into()) }, 0);
assert_eq!(&*(match rt::sys::stdio::Capture::stdout_text() { Ok(v) => v, Err(e) => break 'defer_129 Err(e.into()) }), &*rt::text(&[&"4K\t", &f4096, &"\n"]));
rt::sys::stdio::Capture::clear_stdout();
assert_eq!(match run_words(&vec![Str::lit("-a"), Str::lit("-s"), Str::lit("-BB"), f4096.clone()]) { Ok(v) => v, Err(e) => break 'defer_129 Err(e.into()) }, 0);
assert_eq!(&*(match rt::sys::stdio::Capture::stdout_text() { Ok(v) => v, Err(e) => break 'defer_129 Err(e.into()) }), &*rt::text(&[&"4096\t", &f4096, &"\n"]));
rt::sys::stdio::Capture::clear_stdout();
assert_eq!(match run_words(&vec![Str::lit("-a"), Str::lit("-s"), Str::lit("-BK"), f0.clone()]) { Ok(v) => v, Err(e) => break 'defer_129 Err(e.into()) }, 0);
assert_eq!(&*(match rt::sys::stdio::Capture::stdout_text() { Ok(v) => v, Err(e) => break 'defer_129 Err(e.into()) }), &*rt::text(&[&"0K\t", &f0, &"\n"]));
rt::sys::stdio::Capture::clear_stdout();
assert_eq!(match run_words(&vec![Str::lit("-a"), Str::lit("-s"), Str::lit("-c"), Str::lit("-BK"), sub.clone()]) { Ok(v) => v, Err(e) => break 'defer_129 Err(e.into()) }, 0);
assert_eq!(&*(match rt::sys::stdio::Capture::stdout_text() { Ok(v) => v, Err(e) => break 'defer_129 Err(e.into()) }), &*rt::text(&[&"4K\t", &sub, &"\n4K\ttotal\n"]));
rt::sys::stdio::Capture::clear_stdout();
assert_eq!(match run_words(&vec![Str::lit("-a"), Str::lit("-S"), Str::lit("-s"), Str::lit("-BK"), sub.clone()]) { Ok(v) => v, Err(e) => break 'defer_129 Err(e.into()) }, 0);
assert_eq!(&*(match rt::sys::stdio::Capture::stdout_text() { Ok(v) => v, Err(e) => break 'defer_129 Err(e.into()) }), &*rt::text(&[&"4K\t", &sub, &"\n"]));
rt::sys::stdio::Capture::clear_stdout();
assert_eq!(match run_words(&vec![Str::lit("--inodes"), Str::lit("-s"), Str::lit("-BK"), f4096.clone()]) { Ok(v) => v, Err(e) => break 'defer_129 Err(e.into()) }, 0);
assert_eq!(&*(match rt::sys::stdio::Capture::stdout_text() { Ok(v) => v, Err(e) => break 'defer_129 Err(e.into()) }), &*rt::text(&[&"1\t", &f4096, &"\n"]));
Ok(())
};
let _ = rt::os::remove_all(&root);
end_129__
}
});
}
