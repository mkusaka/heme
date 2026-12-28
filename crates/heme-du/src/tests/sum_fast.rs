//! `apps/bdu/sum_fast_tests.blood`.
use crate::*;
#[allow(unused_imports)]
use crate::tests_cli_path_fidelity::*;
#[allow(unused_imports)]
use crate::tests_du_cli::*;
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

pub(crate) fn raw_word(s: &str) -> Bytes {
let mut b: Bytes = Bytes::with_capacity(s.len());
rt::push_bytes(&mut b, s.as_bytes());
b
}

pub(crate) fn sf_scratch() -> FastScratch {
FastScratch { buf: Bytes::new(), stx: rt::os::zero_statx(), st: rt::sys::zero_stat(), path_buf: Bytes::with_capacity(256), sub_names: Bytes::new(), subs: Vec::new(), anc: Vec::new(), hl_seen: FastInoSet::new(), hl_hits: Vec::new(), deferred_jobs: Vec::new(), diags: Vec::new(), total: 0, errors: 0, overflow: false, fast_excl: Vec::new(), sum_mode: 0, cur_tk: 0, cur_ptk: 0, cur_depth: 0, cur_ord: 0, cur_leaf_ord: 0, cur_leaf_len: 0, root_rel_off: 0, next_tk: 1, cur_own_d: 0, sink: new_summary_sink(ReportOpts::default(), false, false) }
}

pub(crate) fn sf_lstat(p: &str) -> CStat {
let b: Bytes = raw_word(p);
match lstat_via_parent_bytes(&b) {
Ok(s) => s,
Err(_) => {
assert!(false);
rt::sys::zero_stat()
},
}
}

pub(crate) fn sf_cmd(prog: &str, args: &[Str]) -> Result<(), IoError> {
let mut cmd: Command = rt::sys::command(prog);
for a in args.iter() {
rt::sys::arg(&mut cmd, a);
}
let outs: Vec<Output> = rt::sys::run_batch(&vec![cmd], 1)?;
assert!(outs.len() == 1 && matches!(outs[0].status, Exit::Code(0)));
Ok(())
}

#[test]
fn du_summary_options_preserve_short_bundles_block_units_and_raw_roots() {
rt::testing::check(|| {
let separate = parse_args(&vec![Str::lit("-s"), Str::lit("-B"), Str::lit("1"), Str::lit("-j"), Str::lit("8"), Str::lit("dir")])?;
assert!(matches!(separate.mode, OutputMode::Du) && separate.report.summarize);
assert!(separate.scan.threads == 8 && separate.path == "dir");
assert!(!separate.report.apparent && separate.report.block == BlockUnit::Blocks(1));
let bundled = parse_args(&vec![Str::lit("-sbclx")])?;
assert!(matches!(bundled.mode, OutputMode::Du) && bundled.report.summarize && bundled.report.total);
assert!(matches!(bundled.report.block, BlockUnit::Bytes) && bundled.report.apparent);
assert!(bundled.scan.count_links && bundled.scan.one_file_system && bundled.scan.threads == 0);
assert!(bundled.path == "." && &bundled.raw_path == b".");
let attached = parse_args(&vec![Str::lit("dir"), Str::lit("-sB1"), Str::lit("-j01")])?;
assert!(attached.scan.threads == 1 && attached.path == "dir");
assert!(attached.report.block == BlockUnit::Blocks(1));
let human = parse_args(&vec![Str::lit("-sh"), Str::lit("--"), Str::lit("-dir")])?;
assert!(matches!(human.report.block, BlockUnit::Human) && human.path == "-dir");
assert!(parse_named(&vec![Str::lit("-skm"), Str::lit(".")]).is_some());
assert!(parse_named(&vec![Str::lit("-sbk"), Str::lit(".")]).is_some());
assert!(parse_named(&vec![Str::lit("-s"), Str::lit("-B1"), Str::lit("-h"), Str::lit(".")]).is_some());
assert!(parse_named(&vec![Str::lit("-s"), Str::lit("-B1"), Str::lit("-B1"), Str::lit(".")]).is_some());
assert!(parse_named(&vec![Str::lit("-s"), Str::lit("-j1"), Str::lit("-j2"), Str::lit(".")]).is_some());
assert!(parse_named(&vec![Str::lit("-s"), Str::lit("-j"), Str::lit("abc"), Str::lit(".")]).is_some());
Ok(())
});
}

#[test]
fn fast_open_cap_for_honors_tight_rlimit_nofile_budgets() {
rt::testing::check(|| {
assert_eq!(fast_open_cap_for(6, 17), 0);
assert_eq!(fast_open_cap_for(1, 17), 9);
assert_eq!(fast_open_cap_for(8, 1024), FAST_OPEN_CAP_MT);
assert_eq!(fast_open_cap_for(1, 1024), FAST_OPEN_CAP_1T);
Ok(())
});
}

#[test]
fn fast_frame_fits_u32_rejects_u32_overflow_and_fast_merge_and_replay_mt_returns_none() {
rt::testing::check(|| {
let max32: u64 = u32::MAX as u64;
let over: u64 = max32 + 1;
assert!(fast_frame_fits_u32(max32, max32, max32, max32));
assert!(!fast_frame_fits_u32(over, max32, max32, max32));
assert!(!fast_frame_fits_u32(max32, over, max32, max32));
assert!(!fast_frame_fits_u32(max32, max32, over, max32));
assert!(!fast_frame_fits_u32(max32, max32, max32, over));
{
let cfg: FastSumCfg = FastSumCfg { apparent: false, count_links: false, one_file_system: false, root_dev: 0, open_cap: 1, defer_hl: true, has_excl: false };
let ok_w: FastScratch = sf_scratch();
let mut ov_w: FastScratch = sf_scratch();
ov_w.overflow = true;
assert!(matches!(fast_merge_and_replay_mt(cfg, vec![ok_w, ov_w]), None));
Ok(())
}
});
}

#[test]
fn fast_process_chunk_rejects_min_length_dot_dirent_without_out_of_bounds_read() {
rt::testing::check(|| {
let cfg: FastSumCfg = FastSumCfg { apparent: false, count_links: false, one_file_system: false, root_dev: 0, open_cap: 1, defer_hl: false, has_excl: false };
let mut sc: FastScratch = FastScratch { buf: Bytes::new(), stx: rt::os::zero_statx(), st: rt::sys::zero_stat(), path_buf: Bytes::new(), sub_names: Bytes::new(), subs: Vec::new(), anc: Vec::new(), hl_seen: FastInoSet::new(), hl_hits: Vec::new(), deferred_jobs: Vec::new(), diags: Vec::new(), total: 0, errors: 0, overflow: false, fast_excl: Vec::new(), sum_mode: 0, cur_tk: 0, cur_ptk: 0, cur_depth: 0, cur_ord: 0, cur_leaf_ord: 0, cur_leaf_len: 0, root_rel_off: 0, next_tk: 1, cur_own_d: 0, sink: new_summary_sink(ReportOpts::default(), false, false) };
for _ in 0u64..16 {
rt::push_byte(&mut sc.buf, 0);
}
rt::push_byte(&mut sc.buf, 20);
rt::push_byte(&mut sc.buf, 0);
rt::push_byte(&mut sc.buf, 0);
rt::push_byte(&mut sc.buf, 46);
let dir: DirFd = rt::DirFd::from_raw(-1);
let ok: bool = fast_process_chunk(cfg, &dir, 20, &mut sc);
let _ = rt::DirFd::into_raw(dir);
assert!(!ok && sc.errors == 1 && sc.diags.len() == 1 && sc.diags[0].code == libc::EINVAL);
// SWAR decode_linux_dirent lengths 1..20 (crossing reclen=27 boundary) and FastExcl u64 word rules.
let mut buf: Vec<u8> = vec![0; 64];
for &bad in [0u8, 18u8, 19u8, 65u8].iter() {
buf[16] = bad;
assert!(matches!(decode_linux_dirent(&buf, 0), None));
}
assert!(matches!(decode_linux_dirent(&buf, 45), None));
for nlen in 1u64..=20 {
let reclen: u64 = 20 + nlen;
let off: u64 = 4;
let mut b: Vec<u8> = vec![0x5A; (reclen + off) as usize];
b[(off + 16) as usize] = reclen as u8;
b[(off + 17) as usize] = 0;
b[(off + 18) as usize] = 8;
assert!(matches!(decode_linux_dirent(&b, off), None));
b[(off + 19 + nlen) as usize] = 0;
match decode_linux_dirent(&b, off) {
Some(de) => { assert!(de.next_at == off + reclen && de.name_off == off + 19 && de.name_len == nlen && de.dtype == 8); },
None => { assert!(false); },
}
b[(off + 19) as usize] = 0;
assert!(matches!(decode_linux_dirent(&b, off), None));
if nlen >= 2 {
b[(off + 19) as usize] = 0x5A;
b[(off + 20) as usize] = 0;
match decode_linux_dirent(&b, off) {
Some(de) => { assert_eq!(de.name_len, 1); },
None => { assert!(false); },
}
}
}
let mut pats: Vec<heme_walk::Glob> = Vec::new();
for &p in ["*.dat", "*z", "pre*", "exact", "eightchr", "ninechars", "*.longsuffix", "d_only/"].iter() {
pats.push(heme_walk::Glob::parse(p));
}
let rules: Vec<FastExcl> = match compile_fast_excludes(&pats) {
Some(r) => r,
None => {
assert!(false);
return Ok(());
},
};
assert!(!fast_excl_matches(&rules, b"", false));
assert!(fast_excl_matches(&rules, b"f_00000.dat", false) && fast_excl_matches(&rules, b"a.dat", false));
assert!(!fast_excl_matches(&rules, b"a.dax", false) && !fast_excl_matches(&rules, b"f_00000.dax", false));
assert!(fast_excl_matches(&rules, b"z", false) && fast_excl_matches(&rules, b"abcdefghz", false));
assert!(fast_excl_matches(&rules, b"pre", false) && fast_excl_matches(&rules, b"prefix_long", false) && !fast_excl_matches(&rules, b"prx_long", false));
assert!(fast_excl_matches(&rules, b"exact", false) && !fast_excl_matches(&rules, b"exact2", false));
assert!(fast_excl_matches(&rules, b"eightchr", false) && !fast_excl_matches(&rules, b"eightchx", false));
assert!(fast_excl_matches(&rules, b"ninechars", false) && !fast_excl_matches(&rules, b"ninecharx", false));
assert!(fast_excl_matches(&rules, b"x.longsuffix", false) && !fast_excl_matches(&rules, b"x.longsuffiy", false));
assert!(!fast_excl_matches(&rules, b"d_only", false) && fast_excl_matches(&rules, b"d_only", true));
let mid: Vec<heme_walk::Glob> = vec![heme_walk::Glob::parse("*mid*")];
assert!(matches!(compile_fast_excludes(&mid), None));
Ok(())
});
}

#[test]
fn try_scan_du_summarize_linux_matches_scan_summary_bytes_across_1t_4t_and_edge_cases() {
rt::testing::check(|| {
if !cfg!(target_os = "linux") {
return Ok(());
}
{
let _layer_13 = rt::sys::SystemEnv::provide();
let _layer_14 = rt::sys::SystemFs::provide();
let _layer_15 = rt::sys::SystemProcess::provide();

let td = rt::TempDir::with_prefix("bdu-fast-sum")?;
let mut td_scope = Scoped::new(td, rt::TempDir::close_quiet);
let td = &mut *td_scope;
let root: Str = rt::TempDir::path(td);
rt::sys::fs::make_dir_all(&rt::text(&[&root, &"/a/sub/empty"]))?;
rt::sys::fs::make_dir_all(&rt::text(&[&root, &"/b/chain1/chain2/chain3"]))?;
rt::sys::fs::make_dir_all(&rt::text(&[&root, &"/c"]))?;
rt::sys::write_text(&rt::text(&[&root, &"/a/shared.bin"]), "hello world payload 1234567890")?;
sf_cmd("ln", &[rt::text(&[&root, &"/a/shared.bin"]), rt::text(&[&root, &"/b/chain1/shared_hl.bin"])])?;
sf_cmd("ln", &[rt::text(&[&root, &"/a/shared.bin"]), rt::text(&[&root, &"/c/shared_hl2.bin"])])?;
sf_cmd("ln", &[Str::lit("-s"), Str::lit("shared.bin"), rt::text(&[&root, &"/a/sym_file"])])?;
sf_cmd("ln", &[Str::lit("-s"), rt::text(&[&root, &"/a"]), rt::text(&[&root, &"/c/sym_dir"])])?;
sf_cmd("ln", &[Str::lit("-s"), Str::lit("missing_target"), rt::text(&[&root, &"/c/dangling"])])?;
rt::sys::write_text(&rt::text(&[&root, &"/b/chain1/chain2/chain3/leaf.txt"]), "abc")?;
let locked: Str = rt::text(&[&root, &"/c/locked"]);
rt::sys::fs::make_dir_all(&locked)?;
rt::sys::write_text(&rt::text(&[&locked, &"/secret.txt"]), "hidden")?;
sf_cmd("chmod", &[Str::lit("000"), locked.clone()])?;
let end_6__ = 'defer_6: {
let root_sym: Str = rt::text(&[&root, &"-link"]);
match sf_cmd("ln", &[Str::lit("-s"), root.clone(), root_sym.clone()]) { Ok(v) => v, Err(e) => break 'defer_6 Err(e.into()) };
let end_7__ = 'defer_7: {
// Nonexistent, file, and symlink-without-trailing-slash roots defer to scan_summary_bytes.
let base_fo: FastSumOpts = FastSumOpts { threads: 1, apparent: false, count_links: false, one_file_system: false };
let miss: Bytes = raw_word(&rt::text(&[&root, &"/does-not-exist"]));
assert!(matches!(try_scan_du_summarize_linux(&miss, base_fo, &[]), None));
let solo: Bytes = raw_word(&rt::text(&[&root, &"/a/shared.bin"]));
assert!(matches!(try_scan_du_summarize_linux(&solo, base_fo, &[]), None));
let sl_no_trail: Bytes = raw_word(&root_sym);
assert!(matches!(try_scan_du_summarize_linux(&sl_no_trail, base_fo, &[]), None));
// Symlink root with trailing slash resolves cleanly and matches scan_summary_bytes.
let sl_trail: Bytes = raw_word(&rt::text(&[&root_sym, &"/"]));
let mut ro_trail: ReportOpts = ReportOpts::default();
ro_trail.summarize = true;
ro_trail.apparent = true;
let ref_trail: SummaryReport = match scan_summary_bytes(&sl_trail, ScanOpts::default(), ro_trail) {
Ok(r) => r,
Err(_) => {
assert!(false);
break 'defer_7 Ok(());
},
};
let fo_trail: FastSumOpts = FastSumOpts { threads: 1, apparent: true, count_links: false, one_file_system: false };
match try_scan_du_summarize_linux(&sl_trail, fo_trail, &[]) {
Some(res) => {
assert_eq!(res.total, ref_trail.root_asize);
assert_eq!(res.errors, ref_trail.error_count);
},
None => { assert!(false); },
}
// Cross-check 1T and 4T across (apparent, count_links, one_file_system).
let raw_r: Bytes = raw_word(&root);
let threads_list: [u64; 2] = [1, 4];
let bools: [bool; 2] = [false, true];
for &th in threads_list.iter() {
for &app in bools.iter() {
for &cl in bools.iter() {
for &xdev in bools.iter() {
let mut so: ScanOpts = ScanOpts::default();
so.threads = th;
so.count_links = cl;
so.one_file_system = xdev;
let mut ro: ReportOpts = ReportOpts::default();
ro.summarize = true;
ro.apparent = app;
let want: SummaryReport = match scan_summary_bytes(&raw_r, so, ro) {
Ok(r) => r,
Err(_) => {
assert!(false);
break 'defer_7 Ok(());
},
};
let fo: FastSumOpts = FastSumOpts { threads: th, apparent: app, count_links: cl, one_file_system: xdev };
match try_scan_du_summarize_linux(&raw_r, fo, &[]) {
Some(got) => {
let want_sz: u64 = if app {
want.root_asize
} else {
want.root_dsize
};
assert_eq!(got.total, want_sz);
assert_eq!(got.errors, want.error_count);
assert_eq!(got.diags.len() as u64, want.diag_errors.len() as u64);
},
None => { assert!(false); },
}
for &du_only in bools.iter() {
let mut s2: ScanOpts = ScanOpts::default();
s2.threads = th;
s2.count_links = cl;
s2.one_file_system = xdev;
s2.excludes = vec![heme_walk::Glob::parse("*.txt")];
let mut r2: ReportOpts = ReportOpts::default();
r2.apparent = app;
r2.by_ext = !du_only;
if du_only {
r2.top = Some(0);
} else {
r2.top = Some(2);
r2.skip_hl_dups = true;
}
let w2: SummaryReport = match scan_summary_bytes(&raw_r, s2.clone_opts(), r2) {
Ok(r) => r,
Err(_) => {
assert!(false);
break 'defer_7 Ok(());
},
};
match try_scan_summary_linux(&raw_r, &s2, r2, du_only) {
Some(g2) => {
if du_only {
assert_eq!((if app {
g2.root_asize
} else {
g2.root_dsize
}), (if app {
w2.root_asize
} else {
w2.root_dsize
}));
} else {
assert!(g2.root_dsize == w2.root_dsize && g2.root_asize == w2.root_asize);
assert!(g2.file_count == w2.file_count && g2.symlink_count == w2.symlink_count && g2.dir_count == w2.dir_count);
assert!(g2.excluded_count == w2.excluded_count && g2.exts.len() == w2.exts.len() && g2.top_files.len() == w2.top_files.len());
}
assert!(g2.error_count == w2.error_count && g2.diag_errors.len() == w2.diag_errors.len() && g2.dirs.len() == w2.dirs.len());
},
None => { assert!(false); },
}
}
}
}
}
}
Ok(())
};
let _ = sf_cmd("rm", &[Str::lit("-f"), root_sym.clone()]);
end_7__
};
let _ = sf_cmd("chmod", &[Str::lit("755"), locked.clone()]);
end_6__
}
});
}

#[test]
fn nul_mask_u64_and_is_ascii_printable_handle_every_lane_and_boundary() {
rt::testing::check(|| {
assert_eq!(nul_mask_u64(0x0102_0304_0506_0708), 0);
assert_eq!(nul_mask_u64(0x8080_8080_8080_8080), 0);
for lane in 0u64..8 {
let w: u64 = 0x5A5A_5A5A_5A5A_5A5A & !(0xFFu64 << (lane * 8));
let m: u64 = nul_mask_u64(w);
assert!(m != 0 && (m.trailing_zeros() as u64 >> 3u64) == lane);
let w2: u64 = w & !(0xFFu64 << (7u64 * 8));
assert_eq!((nul_mask_u64(w2).trailing_zeros() as u64 >> 3u64), lane);
}
assert!(is_ascii_printable(b"") && is_ascii_printable(b" ~abc_09"));
assert!(!is_ascii_printable(b"\x1f") && !is_ascii_printable(b"\x7f") && !is_ascii_printable(b"\x80") && !is_ascii_printable(b"a\nb"));
let dev_cases: [(u32, u32); 6] = [(0, 0), (8, 1), (259, 1), (259, 3), (0xFFF, 0xFFF), (0x12345, 0x6789A)];
for &(maj, min) in dev_cases.iter() {
let mut sx: StatxBuf = rt::os::zero_statx();
sx.dev_major = maj;
sx.dev_minor = min;
assert_eq!(stx_dev(sx), rt::os::linux_makedev(maj, min));
}
Ok(())
});
}

#[test]
fn fast_scanner_skips_cross_filesystem_non_directories_and_unreadable_directories_silently() {
rt::testing::check(|| {
if !cfg!(target_os = "linux") {
return Ok(());
}
{
let _layer_21 = rt::sys::SystemEnv::provide();
let _layer_22 = rt::sys::SystemFs::provide();
let _layer_23 = rt::sys::SystemProcess::provide();

let td = rt::TempDir::with_prefix("bdu-fast-xdev")?;
let mut td_scope = Scoped::new(td, rt::TempDir::close_quiet);
let td = &mut *td_scope;
let root: Str = rt::TempDir::path(td);
rt::sys::fs::make_dir_all(&rt::text(&[&root, &"/sub"]))?;
rt::sys::write_text(&rt::text(&[&root, &"/file.bin"]), "cross filesystem payload 0123456789")?;
sf_cmd("ln", &[rt::text(&[&root, &"/file.bin"]), rt::text(&[&root, &"/file_hl.bin"])])?;
sf_cmd("ln", &[Str::lit("-s"), Str::lit("file.bin"), rt::text(&[&root, &"/sym_file"])])?;
sf_cmd("mkfifo", &[rt::text(&[&root, &"/fifo"])])?;
rt::sys::write_text(&rt::text(&[&root, &"/sub/inner.bin"]), "nested")?;
let locked: Str = rt::text(&[&root, &"/locked"]);
rt::sys::fs::make_dir_all(&locked.clone())?;
rt::sys::write_text(&rt::text(&[&locked, &"/secret.bin"]), "hidden")?;
sf_cmd("chmod", &[Str::lit("000"), locked.clone()])?;
let end_18__ = 'defer_18: {
let raw_r: Bytes = raw_word(&root);
let rdir: DirFd = match rt::DirFd::open_dir_bytes(&raw_r) { Ok(v) => v, Err(e) => break 'defer_18 Err(e.into()) };
let mut rdir_scope = Scoped::new(rdir, rt::DirFd::close_quiet);
let rdir = &mut *rdir_scope;
let mut stx: StatxBuf = rt::os::zero_statx();
match rdir.statx_self(rt::os::STATX_INO | rt::os::STATX_BLOCKS, &mut stx) { Ok(v) => v, Err(e) => break 'defer_18 Err(e.into()) };
let real_dev: u64 = stx.dev();
let bools: [bool; 2] = [false, true];
for &app in bools.iter() {
for &def_hl in bools.iter() {
let rdir_x: DirFd = match rt::DirFd::open_dir_bytes(&raw_r) { Ok(v) => v, Err(e) => break 'defer_18 Err(e.into()) };
let mut rdir_x_scope = Scoped::new(rdir_x, rt::DirFd::close_quiet);
let rdir_x = &mut *rdir_x_scope;
let cfg_x: FastSumCfg = FastSumCfg { apparent: app, count_links: false, one_file_system: true, root_dev: real_dev ^ 1, open_cap: 4, defer_hl: def_hl, has_excl: false };
let mut sc_x: FastScratch = sf_scratch();
rt::push_bytes(&mut sc_x.path_buf, &raw_r);
assert!(fast_read_dir_all(cfg_x, rdir_x, 0, false, &mut sc_x));
assert_eq!(sc_x.total, 0);
assert_eq!(sc_x.errors, 0);
assert_eq!(sc_x.diags.len() as u64, 0);
assert_eq!(sc_x.subs.len() as u64, 0);
assert_eq!(sc_x.hl_seen.len, 0);
assert_eq!(sc_x.hl_hits.len() as u64, 0);
}
}
let is_root_uid: bool = matches!(rt::os::exists(&rt::text(&[&locked, &"/secret.bin"])), Ok(true));
if !is_root_uid {
let rdir_same: DirFd = match rt::DirFd::open_dir_bytes(&raw_r) { Ok(v) => v, Err(e) => break 'defer_18 Err(e.into()) };
let cfg_same: FastSumCfg = FastSumCfg { apparent: false, count_links: false, one_file_system: true, root_dev: real_dev, open_cap: 4, defer_hl: false, has_excl: false };
let mut sc_same: FastScratch = sf_scratch();
rt::push_bytes(&mut sc_same.path_buf, &raw_r);
let mut frames: Vec<FastFrame> = Vec::new();
let mut open_fds: u32 = 0;
fast_push_frame_for_dir(cfg_same, rdir_same, 0, real_dev, stx.ino, &mut frames, &mut open_fds, &mut sc_same);
fast_drain_1t(cfg_same, &mut frames, &mut open_fds, &mut sc_same);
assert_eq!(sc_same.errors, 1);
assert_eq!(sc_same.diags.len() as u64, 1);
assert!(sc_same.total > 0);
assert_eq!(open_fds, 0);
};
Ok(())
};
let _ = sf_cmd("chmod", &[Str::lit("755"), locked.clone()]);
end_18__
}
});
}

#[test]
fn fast_scanner_suppresses_diagnostics_for_unreadable_foreign_mountpoints_and_cycles() {
rt::testing::check(|| {
if !cfg!(target_os = "linux") {
return Ok(());
}
{
let _layer_27 = rt::sys::SystemEnv::provide();
let _layer_28 = rt::sys::SystemFs::provide();
let _layer_29 = rt::sys::SystemProcess::provide();

let td = rt::TempDir::with_prefix("bdu-fast-cyc")?;
let mut td_scope = Scoped::new(td, rt::TempDir::close_quiet);
let td = &mut *td_scope;
let root: Str = rt::TempDir::path(td);
let locked: Str = rt::text(&[&root, &"/locked"]);
rt::sys::fs::make_dir_all(&locked.clone())?;
rt::sys::write_text(&rt::text(&[&locked, &"/secret.bin"]), "hidden")?;
sf_cmd("chmod", &[Str::lit("000"), locked.clone()])?;
let end_24__ = 'defer_24: {
let raw_r: Bytes = raw_word(&root);
let raw_l: Bytes = raw_word(&locked);
let rdir: DirFd = match rt::DirFd::open_dir_bytes(&raw_r) { Ok(v) => v, Err(e) => break 'defer_24 Err(e.into()) };
let r_raw: i32 = rt::DirFd::into_raw(rdir);
let end_25__ = 'defer_25: {
let lst: CStat = match lstat_via_parent_bytes(&raw_l) {
Ok(s) => s,
Err(_) => {
assert!(false);
break 'defer_25 Ok(());
},
};
let l_dev: u64 = rt::sys::stat_dev(lst);
let l_ino: u64 = rt::sys::stat_ino(lst);
let l_disk: u64 = stat_disk_bytes(lst);
assert!(l_ino != 0);
let parents: [i32; 2] = [r_raw, -1];
for &praw in parents.iter() {
// Same-FS non-cycle deferred open error emits diagnostic and counts own directory disk size.
let cfg_same: FastSumCfg = FastSumCfg { apparent: false, count_links: false, one_file_system: true, root_dev: l_dev, open_cap: 1, defer_hl: false, has_excl: false };
let mut sc_same: FastScratch = sf_scratch();
rt::push_bytes(&mut sc_same.path_buf, &raw_l);
rt::push_bytes(&mut sc_same.sub_names, "locked".as_bytes());
rt::push_byte(&mut sc_same.sub_names, 0);
let sub: FastSub = FastSub { name_off: 0, name_len: 6, need_stat: true, dev: 0, ino: 0, ticket: 0, entry_ord: 0, depth: 0, pre_dsize: 0 };
fast_handle_open_err(cfg_same, praw, sub, libc::EACCES, &mut sc_same);
assert!(sc_same.errors == 1 && sc_same.diags.len() == 1 && sc_same.total == l_disk);
// Cross-FS deferred open error returns silently with zero bytes.
let cfg_other: FastSumCfg = FastSumCfg { apparent: false, count_links: false, one_file_system: true, root_dev: l_dev ^ 1, open_cap: 1, defer_hl: false, has_excl: false };
let mut sc_other: FastScratch = sf_scratch();
rt::push_bytes(&mut sc_other.path_buf, &raw_l);
rt::push_bytes(&mut sc_other.sub_names, "locked".as_bytes());
rt::push_byte(&mut sc_other.sub_names, 0);
fast_handle_open_err(cfg_other, praw, sub, libc::EACCES, &mut sc_other);
assert!(sc_other.errors == 0 && sc_other.diags.is_empty() && sc_other.total == 0);
// Unreadable ancestor cycle returns silently with zero bytes.
let cfg_cyc: FastSumCfg = FastSumCfg { apparent: false, count_links: false, one_file_system: false, root_dev: l_dev, open_cap: 1, defer_hl: false, has_excl: false };
let mut sc_cyc: FastScratch = sf_scratch();
rt::push_bytes(&mut sc_cyc.path_buf, &raw_l);
rt::push_bytes(&mut sc_cyc.sub_names, "locked".as_bytes());
rt::push_byte(&mut sc_cyc.sub_names, 0);
sc_cyc.anc.push(l_dev);
sc_cyc.anc.push(l_ino);
fast_handle_open_err(cfg_cyc, praw, sub, libc::EACCES, &mut sc_cyc);
assert!(sc_cyc.errors == 0 && sc_cyc.diags.is_empty() && sc_cyc.total == 0);
}
// End-to-end deferred DT_DIR open of an unreadable ancestor cycle stays silent and zero-byte.
let is_root_uid: bool = matches!(rt::os::exists(&rt::text(&[&locked, &"/secret.bin"])), Ok(true));
if !is_root_uid {
let mut stx2: StatxBuf = rt::os::zero_statx();
{
let rp: DirFd = match rt::DirFd::open_dir_bytes(&raw_r) { Ok(v) => v, Err(e) => break 'defer_25 Err(e.into()) };
let mut rp_scope = Scoped::new(rp, rt::DirFd::close_quiet);
let rp = &mut *rp_scope;
match rp.statx_self(rt::os::STATX_INO, &mut stx2) { Ok(v) => v, Err(e) => break 'defer_25 Err(e.into()) };
}
let rd2: DirFd = match rt::DirFd::open_dir_bytes(&raw_r) { Ok(v) => v, Err(e) => break 'defer_25 Err(e.into()) };
let cfg_walk: FastSumCfg = FastSumCfg { apparent: false, count_links: false, one_file_system: false, root_dev: l_dev, open_cap: 1, defer_hl: false, has_excl: false };
let mut sc_walk: FastScratch = sf_scratch();
rt::push_bytes(&mut sc_walk.path_buf, &raw_r);
sc_walk.anc.push(l_dev);
sc_walk.anc.push(l_ino);
let mut frames: Vec<FastFrame> = Vec::new();
let mut open_fds: u32 = 0;
fast_push_frame_for_dir(cfg_walk, rd2, 0, stx2.dev(), stx2.ino, &mut frames, &mut open_fds, &mut sc_walk);
fast_drain_1t(cfg_walk, &mut frames, &mut open_fds, &mut sc_walk);
assert!(sc_walk.errors == 0 && sc_walk.diags.is_empty() && sc_walk.total == 0 && open_fds == 0);
};
Ok(())
};
rt::DirFd::close_quiet(rt::DirFd::from_raw(r_raw));
end_25__
};
let _ = sf_cmd("chmod", &[Str::lit("755"), locked.clone()]);
end_24__
}
});
}

#[test]
fn fast_donate_shallow_retains_unsent_slots_on_closed_channel_and_tight_open_cap_matches_1t_2t() {
rt::testing::check(|| {
// Closed channel leaves sub_end untouched and restores out_cnt.
let ch_closed: Channel<FastJob> = rt::Channel::<FastJob>::unbounded();
ch_closed.close();
let out_cnt: Atomic<u64> = rt::Atomic::<u64>::new(1);
let mut sc_d: FastScratch = sf_scratch();
rt::push_bytes(&mut sc_d.path_buf, "/tmp".as_bytes());
for i in 0u64..4 {
let name: Str = rt::text(&[&"d", &i]);
let off: u64 = sc_d.sub_names.len() as u64;
rt::push_bytes(&mut sc_d.sub_names, name.as_bytes());
rt::push_byte(&mut sc_d.sub_names, 0);
sc_d.subs.push(FastSub { name_off: off, name_len: name.len() as u64 as u16, need_stat: true, dev: 0, ino: 0, ticket: 0, entry_ord: 0, depth: 0, pre_dsize: 0 });
}
let mut dframes: Vec<FastFrame> = vec![FastFrame { sub_base: 0, sub_idx: 0, sub_end: 4, name_base: 0, path_len: 4, parent_path_len: 0, anc_len: 0, has_anc: false, raw_fd: -1, ticket: 0 }];
fast_donate_shallow(&mut dframes, &sc_d, &ch_closed, &out_cnt);
assert_eq!(dframes[0].sub_end, 4);
assert_eq!(rt::Atomic::<u64>::into_inner(out_cnt), 1);
let _ = rt::Channel::<FastJob>::into_vec(ch_closed);
if !cfg!(target_os = "linux") {
return Ok(());
}
{
let _layer_32 = rt::sys::SystemEnv::provide();
let _layer_33 = rt::sys::SystemFs::provide();
let _layer_34 = rt::sys::SystemProcess::provide();

let td = rt::TempDir::with_prefix("bdu-fast-cap")?;
let mut td_scope = Scoped::new(td, rt::TempDir::close_quiet);
let td = &mut *td_scope;
let root: Str = rt::TempDir::path(td);
rt::sys::fs::make_dir_all(&rt::text(&[&root, &"/a/b/c/d/e"]))?;
rt::sys::fs::make_dir_all(&rt::text(&[&root, &"/a/b/sib1/x"]))?;
rt::sys::fs::make_dir_all(&rt::text(&[&root, &"/a/sib2/y/z"]))?;
rt::sys::fs::make_dir_all(&rt::text(&[&root, &"/p/q/r"]))?;
rt::sys::write_text(&rt::text(&[&root, &"/a/b/c/d/e/leaf.txt"]), "deep payload")?;
rt::sys::write_text(&rt::text(&[&root, &"/a/b/sib1/x/s1.txt"]), "sib one")?;
rt::sys::write_text(&rt::text(&[&root, &"/a/sib2/y/z/s2.txt"]), "sib two")?;
sf_cmd("ln", &[rt::text(&[&root, &"/a/b/c/d/e/leaf.txt"]), rt::text(&[&root, &"/p/q/r/leaf_hl.txt"])])?;
let raw_r: Bytes = raw_word(&root);
let mut root_stx: StatxBuf = rt::os::zero_statx();
{
let rp: DirFd = rt::DirFd::open_dir_bytes(&raw_r)?;
let mut rp_scope = Scoped::new(rp, rt::DirFd::close_quiet);
let rp = &mut *rp_scope;
rp.statx_self(rt::os::STATX_INO | rt::os::STATX_BLOCKS, &mut root_stx)?;
}
let rdev: u64 = root_stx.dev();
let rino: u64 = root_stx.ino;
let rblocks: u64 = root_stx.blocks;
let caps: [u32; 3] = [256, 1, 0];
let mut ref_total: u64 = 0;
for ci in 0..caps.len() as u64 {
let rd: DirFd = rt::DirFd::open_dir_bytes(&raw_r)?;
let cfg: FastSumCfg = FastSumCfg { apparent: false, count_links: false, one_file_system: false, root_dev: rdev, open_cap: caps[ci as usize], defer_hl: false, has_excl: false };
let mut sc: FastScratch = sf_scratch();
sc.total = u64_blocks_to_disk_bytes(rblocks);
rt::push_bytes(&mut sc.path_buf, &raw_r);
let mut frames: Vec<FastFrame> = Vec::new();
let mut open_fds: u32 = 0;
fast_push_frame_for_dir(cfg, rd, 0, rdev, rino, &mut frames, &mut open_fds, &mut sc);
fast_drain_1t(cfg, &mut frames, &mut open_fds, &mut sc);
assert!(sc.errors == 0 && open_fds == 0);
if ci == 0 {
ref_total = sc.total;
} else {
assert_eq!(sc.total, ref_total);
}
}
// 2-worker run with open_cap = 1 matches ref_total.
let cfg_mt: FastSumCfg = FastSumCfg { apparent: false, count_links: false, one_file_system: false, root_dev: rdev, open_cap: 1, defer_hl: true, has_excl: false };
let ch: Channel<FastJob> = rt::Channel::<FastJob>::unbounded();
let _ = ch.send(FastJob { path: raw_word(&root), anc: Vec::new(), need_stat: true, dev: 0, ino: 0, ticket: 0, parent_ticket: 0, entry_ord: 0, depth: 0, pre_dsize: 0, leaf_len: 0 });
let oc: Atomic<u64> = rt::Atomic::<u64>::new(1);
let idle: Atomic<u32> = rt::Atomic::<u32>::new(0);
let fdp: Atomic<u32> = rt::Atomic::<u32>::new(0);
let mut outs: Vec<FastScratch> = Vec::new();
fast_fork_workers(1, cfg_mt, &ch, &oc, &idle, &fdp, sf_scratch(), &mut outs);
let _ = rt::Channel::<FastJob>::into_vec(ch);
let _ = rt::Atomic::<u64>::into_inner(oc);
let _ = rt::Atomic::<u32>::into_inner(idle);
let _ = rt::Atomic::<u32>::into_inner(fdp);
match fast_merge_and_replay_mt(cfg_mt, outs) {
Some((mt_total, mt_errs, _mt_diags)) => { { assert!(mt_errs == 0 && mt_total == ref_total); }; Ok(()) },
None => { { assert!(false); }; Ok(()) },
}
}
});
}

#[test]
fn fast_handle_open_err_counts_stale_dt_dir_replaced_by_non_directory_cleanly() {
rt::testing::check(|| {
if !cfg!(target_os = "linux") {
return Ok(());
}
{
let _layer_38 = rt::sys::SystemEnv::provide();
let _layer_39 = rt::sys::SystemFs::provide();
let _layer_40 = rt::sys::SystemProcess::provide();

let td = rt::TempDir::with_prefix("bdu-fast-stale")?;
let mut td_scope = Scoped::new(td, rt::TempDir::close_quiet);
let td = &mut *td_scope;
let root: Str = rt::TempDir::path(td);
let reg1: Str = rt::text(&[&root, &"/reg1"]);
let reg2: Str = rt::text(&[&root, &"/reg2"]);
let sym: Str = rt::text(&[&root, &"/sym_dir"]);
let target: Str = rt::text(&[&root, &"/target_dir"]);
rt::sys::fs::make_dir_all(&target.clone())?;
rt::sys::write_text(&reg1.clone(), "stale directory replaced by regular file payload")?;
sf_cmd("ln", &[reg1.clone(), reg2.clone()])?;
sf_cmd("ln", &[Str::lit("-s"), target.clone(), sym.clone()])?;
let fifo: Str = rt::text(&[&root, &"/pipe"]);
sf_cmd("mkfifo", &[fifo.clone()])?;
let st_r1: CStat = sf_lstat(&reg1);
let st_sym: CStat = sf_lstat(&sym);
let st_fifo: CStat = sf_lstat(&fifo);
let dev: u64 = rt::sys::stat_dev(st_r1);
assert!(rt::sys::stat_nlink(st_r1) >= 2);
let raw_root: Bytes = raw_word(&root);
let rdir: DirFd = rt::DirFd::open_dir_bytes(&raw_root)?;
let r_raw: i32 = rt::DirFd::into_raw(rdir);
let end_35__ = {
let parents: [i32; 2] = [r_raw, -1];
let bools: [bool; 2] = [false, true];
for &praw in parents.iter() {
for &app in bools.iter() {
let r1_sz: u64 = if app {
stat_apparent_bytes(st_r1)
} else {
stat_disk_bytes(st_r1)
};
let sym_sz: u64 = if app {
stat_apparent_bytes(st_sym)
} else {
stat_disk_bytes(st_sym)
};
let fifo_sz: u64 = if app {
stat_apparent_bytes(st_fifo)
} else {
stat_disk_bytes(st_fifo)
};
// Two hardlinks counted once when count_links is false; symlink and FIFO counted without error.
let cfg_dedup: FastSumCfg = FastSumCfg { apparent: app, count_links: false, one_file_system: true, root_dev: dev, open_cap: 1, defer_hl: false, has_excl: false };
let mut sc: FastScratch = sf_scratch();
let o1: u64 = sc.sub_names.len() as u64;
rt::push_bytes(&mut sc.sub_names, "reg1".as_bytes());
rt::push_byte(&mut sc.sub_names, 0);
let o2: u64 = sc.sub_names.len() as u64;
rt::push_bytes(&mut sc.sub_names, "reg2".as_bytes());
rt::push_byte(&mut sc.sub_names, 0);
let os: u64 = sc.sub_names.len() as u64;
rt::push_bytes(&mut sc.sub_names, "sym_dir".as_bytes());
rt::push_byte(&mut sc.sub_names, 0);
let of: u64 = sc.sub_names.len() as u64;
rt::push_bytes(&mut sc.sub_names, "pipe".as_bytes());
rt::push_byte(&mut sc.sub_names, 0);
sc.path_buf.clear();
rt::push_bytes(&mut sc.path_buf, reg1.as_bytes());
fast_handle_open_err(cfg_dedup, praw, FastSub { name_off: o1, name_len: 4, need_stat: true, dev: 0, ino: 0, ticket: 0, entry_ord: 0, depth: 0, pre_dsize: 0 }, libc::ENOTDIR, &mut sc);
sc.path_buf.clear();
rt::push_bytes(&mut sc.path_buf, reg2.as_bytes());
fast_handle_open_err(cfg_dedup, praw, FastSub { name_off: o2, name_len: 4, need_stat: true, dev: 0, ino: 0, ticket: 0, entry_ord: 0, depth: 0, pre_dsize: 0 }, libc::ENOTDIR, &mut sc);
sc.path_buf.clear();
rt::push_bytes(&mut sc.path_buf, sym.as_bytes());
fast_handle_open_err(cfg_dedup, praw, FastSub { name_off: os, name_len: 7, need_stat: true, dev: 0, ino: 0, ticket: 0, entry_ord: 0, depth: 0, pre_dsize: 0 }, libc::ELOOP, &mut sc);
sc.path_buf.clear();
rt::push_bytes(&mut sc.path_buf, fifo.as_bytes());
fast_handle_open_err(cfg_dedup, praw, FastSub { name_off: of, name_len: 4, need_stat: true, dev: 0, ino: 0, ticket: 0, entry_ord: 0, depth: 0, pre_dsize: 0 }, libc::ENOTDIR, &mut sc);
assert!(sc.errors == 0 && sc.diags.is_empty());
assert_eq!(sc.total, r1_sz + sym_sz + fifo_sz);
// count_links = true counts both hardlink names.
let cfg_cl: FastSumCfg = FastSumCfg { apparent: app, count_links: true, one_file_system: false, root_dev: dev, open_cap: 1, defer_hl: false, has_excl: false };
let mut sc_cl: FastScratch = sf_scratch();
rt::push_bytes(&mut sc_cl.sub_names, "reg1".as_bytes());
rt::push_byte(&mut sc_cl.sub_names, 0);
let o2_cl: u64 = sc_cl.sub_names.len() as u64;
rt::push_bytes(&mut sc_cl.sub_names, "reg2".as_bytes());
rt::push_byte(&mut sc_cl.sub_names, 0);
rt::push_bytes(&mut sc_cl.path_buf, reg1.as_bytes());
fast_handle_open_err(cfg_cl, praw, FastSub { name_off: 0, name_len: 4, need_stat: true, dev: 0, ino: 0, ticket: 0, entry_ord: 0, depth: 0, pre_dsize: 0 }, libc::ENOTDIR, &mut sc_cl);
sc_cl.path_buf.clear();
rt::push_bytes(&mut sc_cl.path_buf, reg2.as_bytes());
fast_handle_open_err(cfg_cl, praw, FastSub { name_off: o2_cl, name_len: 4, need_stat: true, dev: 0, ino: 0, ticket: 0, entry_ord: 0, depth: 0, pre_dsize: 0 }, libc::ENOTDIR, &mut sc_cl);
assert!(sc_cl.errors == 0 && sc_cl.diags.is_empty() && sc_cl.total == r1_sz + r1_sz);
// Cross-filesystem non-directory under -x is skipped silently with zero bytes.
let cfg_x: FastSumCfg = FastSumCfg { apparent: app, count_links: false, one_file_system: true, root_dev: dev ^ 1, open_cap: 1, defer_hl: false, has_excl: false };
let mut sc_x: FastScratch = sf_scratch();
rt::push_bytes(&mut sc_x.sub_names, "reg1".as_bytes());
rt::push_byte(&mut sc_x.sub_names, 0);
rt::push_bytes(&mut sc_x.path_buf, reg1.as_bytes());
fast_handle_open_err(cfg_x, praw, FastSub { name_off: 0, name_len: 4, need_stat: true, dev: 0, ino: 0, ticket: 0, entry_ord: 0, depth: 0, pre_dsize: 0 }, libc::ENOTDIR, &mut sc_x);
assert!(sc_x.errors == 0 && sc_x.diags.is_empty() && sc_x.total == 0 && sc_x.hl_seen.len == 0);
}
// Deferred hardlink recording (MT mode) pushes one FastHl for duplicate hardlinks.
let cfg_def: FastSumCfg = FastSumCfg { apparent: true, count_links: false, one_file_system: false, root_dev: dev, open_cap: 1, defer_hl: true, has_excl: false };
let mut sc_def: FastScratch = sf_scratch();
rt::push_bytes(&mut sc_def.sub_names, "reg1".as_bytes());
rt::push_byte(&mut sc_def.sub_names, 0);
rt::push_bytes(&mut sc_def.path_buf, reg1.as_bytes());
fast_handle_open_err(cfg_def, praw, FastSub { name_off: 0, name_len: 4, need_stat: true, dev: 0, ino: 0, ticket: 0, entry_ord: 0, depth: 0, pre_dsize: 0 }, libc::ENOTDIR, &mut sc_def);
fast_handle_open_err(cfg_def, praw, FastSub { name_off: 0, name_len: 4, need_stat: true, dev: 0, ino: 0, ticket: 0, entry_ord: 0, depth: 0, pre_dsize: 0 }, libc::ENOTDIR, &mut sc_def);
assert!(sc_def.errors == 0 && sc_def.total == 0 && sc_def.hl_hits.len() == 1);
assert_eq!(sc_def.hl_hits[0].size, stat_apparent_bytes(st_r1));
// Non-ENOTDIR/ELOOP error on a non-directory still emits a diagnostic.
let cfg_err: FastSumCfg = FastSumCfg { apparent: true, count_links: false, one_file_system: false, root_dev: dev, open_cap: 1, defer_hl: false, has_excl: false };
let mut sc_err: FastScratch = sf_scratch();
rt::push_bytes(&mut sc_err.sub_names, "reg1".as_bytes());
rt::push_byte(&mut sc_err.sub_names, 0);
rt::push_bytes(&mut sc_err.path_buf, reg1.as_bytes());
fast_handle_open_err(cfg_err, praw, FastSub { name_off: 0, name_len: 4, need_stat: true, dev: 0, ino: 0, ticket: 0, entry_ord: 0, depth: 0, pre_dsize: 0 }, libc::EACCES, &mut sc_err);
assert!(sc_err.errors == 1 && sc_err.diags.len() == 1 && sc_err.diags[0].code == libc::EACCES && sc_err.total == 0);
}
Ok(())
};
rt::DirFd::close_quiet(rt::DirFd::from_raw(r_raw));
end_35__
}
});
}

#[test]
fn fast_merge_and_replay_mt_replays_deferred_jobs_with_cross_worker_hardlink_deduplication() {
rt::testing::check(|| {
if !cfg!(target_os = "linux") {
return Ok(());
}
{
let _layer_41 = rt::sys::SystemEnv::provide();
let _layer_42 = rt::sys::SystemFs::provide();
let _layer_43 = rt::sys::SystemProcess::provide();

let td = rt::TempDir::with_prefix("bdu-fast-replay")?;
let mut td_scope = Scoped::new(td, rt::TempDir::close_quiet);
let td = &mut *td_scope;
let root: Str = rt::TempDir::path(td);
rt::sys::fs::make_dir_all(&rt::text(&[&root, &"/seen"]))?;
rt::sys::fs::make_dir_all(&rt::text(&[&root, &"/d1"]))?;
rt::sys::fs::make_dir_all(&rt::text(&[&root, &"/d2/nested"]))?;
rt::sys::write_text(&rt::text(&[&root, &"/seen/shared.bin"]), "shared-worker-payload")?;
sf_cmd("ln", &[rt::text(&[&root, &"/seen/shared.bin"]), rt::text(&[&root, &"/d1/shared_hl.bin"])])?;
rt::sys::write_text(&rt::text(&[&root, &"/d1/pair.bin"]), "pair-deferred-payload-123")?;
sf_cmd("ln", &[rt::text(&[&root, &"/d1/pair.bin"]), rt::text(&[&root, &"/d2/nested/pair_hl.bin"])])?;
rt::sys::write_text(&rt::text(&[&root, &"/d2/unique.bin"]), "only-once")?;
let st_sh: CStat = sf_lstat(&rt::text(&[&root, &"/seen/shared.bin"]));
let st_d1: CStat = sf_lstat(&rt::text(&[&root, &"/d1"]));
let st_d2: CStat = sf_lstat(&rt::text(&[&root, &"/d2"]));
let st_n: CStat = sf_lstat(&rt::text(&[&root, &"/d2/nested"]));
let st_p: CStat = sf_lstat(&rt::text(&[&root, &"/d1/pair.bin"]));
let st_u: CStat = sf_lstat(&rt::text(&[&root, &"/d2/unique.bin"]));
let dev: u64 = rt::sys::stat_dev(st_sh);
let sh_ino: u64 = rt::sys::stat_ino(st_sh);
// Apparent mode: duplicate worker hl_hits, shared file in d1, paired hardlink across d1/d2,
// and one missing deferred directory reporting ENOENT.
let cfg_a: FastSumCfg = FastSumCfg { apparent: true, count_links: false, one_file_system: false, root_dev: dev, open_cap: 8, defer_hl: true, has_excl: false };
let mut w0: FastScratch = sf_scratch();
w0.total = 100;
w0.hl_hits.push(FastHl { dev, ino: sh_ino, size: stat_apparent_bytes(st_sh) });
w0.deferred_jobs.push(FastJob { path: raw_word(&rt::text(&[&root, &"/d1"])), anc: Vec::new(), need_stat: true, dev: 0, ino: 0, ticket: 0, parent_ticket: 0, entry_ord: 0, depth: 0, pre_dsize: 0, leaf_len: 0 });
w0.deferred_jobs.push(FastJob { path: raw_word(&rt::text(&[&root, &"/d2"])), anc: Vec::new(), need_stat: false, dev: rt::sys::stat_dev(st_d2), ino: rt::sys::stat_ino(st_d2), ticket: 0, parent_ticket: 0, entry_ord: 0, depth: 0, pre_dsize: 0, leaf_len: 0 });
let mut w1: FastScratch = sf_scratch();
w1.hl_hits.push(FastHl { dev, ino: sh_ino, size: stat_apparent_bytes(st_sh) });
w1.deferred_jobs.push(FastJob { path: raw_word(&rt::text(&[&root, &"/missing_def"])), anc: Vec::new(), need_stat: true, dev: 0, ino: 0, ticket: 0, parent_ticket: 0, entry_ord: 0, depth: 0, pre_dsize: 0, leaf_len: 0 });
match fast_merge_and_replay_mt(cfg_a, vec![w0, w1]) {
Some((tot_a, err_a, diag_a)) => {
assert_eq!(tot_a, 100 + stat_apparent_bytes(st_sh) + stat_apparent_bytes(st_p) + stat_apparent_bytes(st_u));
assert!(err_a == 1 && diag_a.len() == 1 && diag_a[0].code == libc::ENOENT);
},
None => { assert!(false); },
}
// Disk mode: d2 has need_stat = false so its pre-counted own directory blocks are not added twice.
let cfg_d: FastSumCfg = FastSumCfg { apparent: false, count_links: false, one_file_system: false, root_dev: dev, open_cap: 8, defer_hl: true, has_excl: false };
let mut wd: FastScratch = sf_scratch();
wd.total = stat_disk_bytes(st_d2);
wd.hl_hits.push(FastHl { dev, ino: sh_ino, size: stat_disk_bytes(st_sh) });
wd.deferred_jobs.push(FastJob { path: raw_word(&rt::text(&[&root, &"/d1"])), anc: Vec::new(), need_stat: true, dev: 0, ino: 0, ticket: 0, parent_ticket: 0, entry_ord: 0, depth: 0, pre_dsize: 0, leaf_len: 0 });
wd.deferred_jobs.push(FastJob { path: raw_word(&rt::text(&[&root, &"/d2"])), anc: Vec::new(), need_stat: false, dev: rt::sys::stat_dev(st_d2), ino: rt::sys::stat_ino(st_d2), ticket: 0, parent_ticket: 0, entry_ord: 0, depth: 0, pre_dsize: 0, leaf_len: 0 });
let want_d: u64 = stat_disk_bytes(st_d2) + stat_disk_bytes(st_d1) + stat_disk_bytes(st_n) + stat_disk_bytes(st_sh) + stat_disk_bytes(st_p) + stat_disk_bytes(st_u);
match fast_merge_and_replay_mt(cfg_d, vec![wd]) {
Some((tot_d, err_d, diag_d)) => { assert!(tot_d == want_d && err_d == 0 && diag_d.is_empty()); },
None => { assert!(false); },
}
// Genuine EMFILE during 1T open reports EMFILE and counts own directory disk size.
let mut sc_em: FastScratch = sf_scratch();
rt::push_bytes(&mut sc_em.path_buf, rt::text(&[&root, &"/d1"]).as_bytes());
fast_handle_open_err(cfg_d, -1, FastSub { name_off: 0, name_len: 0, need_stat: true, dev: 0, ino: 0, ticket: 0, entry_ord: 0, depth: 0, pre_dsize: 0 }, libc::EMFILE, &mut sc_em);
assert!(sc_em.errors == 1 && sc_em.diags.len() == 1 && sc_em.diags[0].code == libc::EMFILE);
assert_eq!(sc_em.total, stat_disk_bytes(st_d1));
Ok(())
}
});
}

#[test]
fn fastsub_name_off_and_fastframe_name_base_hold_u64_offsets() {
rt::testing::check(|| {
let big: u64 = 0x1_0000_0100;
let sub: FastSub = FastSub { name_off: big, name_len: 255, need_stat: true, dev: 0, ino: 0, ticket: 0, entry_ord: 0, depth: 0, pre_dsize: 0 };
let frame: FastFrame = FastFrame { sub_base: 0, sub_idx: 0, sub_end: 1, name_base: big, path_len: 1, parent_path_len: 0, anc_len: 0, has_anc: false, raw_fd: -1, ticket: 0 };
assert!(sub.name_off == big && frame.name_base == big);
Ok(())
});
}

#[test]
fn du_summary_prints_a_directory_total_and_falls_back_for_a_single_file() {
rt::testing::check(|| {
if !cfg!(target_os = "linux") {
return Ok(());
}
{
let _layer_44 = rt::sys::SystemEnv::provide();
let _layer_45 = rt::sys::SystemFs::provide();
let _layer_46 = rt::sys::clock::Live::provide();
let _layer_47 = rt::sys::stdio::Capture::provide();

let td = rt::TempDir::with_prefix("bdu-fast-disp")?;
let mut td_scope = Scoped::new(td, rt::TempDir::close_quiet);
let td = &mut *td_scope;
let root = rt::TempDir::path(td);
let solo = rt::text(&[&root, &"/solo.bin"]);
rt::sys::write_text(&solo.clone(), "abc")?;
assert_eq!(run_words(&vec![Str::lit("-sbc"), Str::lit("-j1"), root.clone()])?, 0);
assert_eq!(&*rt::sys::stdio::Capture::stdout_text()?, &*rt::text(&[&"3\t", &root, &"\n3\ttotal\n"]));
rt::sys::stdio::Capture::clear_stdout();
assert_eq!(run_words(&vec![Str::lit("-sb"), Str::lit("-j1"), solo.clone()])?, 0);
assert_eq!(&*rt::sys::stdio::Capture::stdout_text()?, &*rt::text(&[&"3\t", &solo, &"\n"]));
assert_eq!(&*rt::sys::stdio::Capture::stderr_text()?, "");
Ok(())
}
});
}

#[test]
fn fast_scan_flat_dir_mt_handles_inline_forks_and_keeps_deterministic_diagnostic_order() {
rt::testing::check(|| {
if !cfg!(target_os = "linux") {
return Ok(());
}
{
let _layer_53 = rt::sys::SystemEnv::provide();
let _layer_54 = rt::sys::SystemFs::provide();
let _layer_55 = rt::sys::SystemProcess::provide();

let td = rt::TempDir::with_prefix("bdu-fast-flat-diag")?;
let mut td_scope = Scoped::new(td, rt::TempDir::close_quiet);
let td = &mut *td_scope;
let root: Str = rt::TempDir::path(td);
let pad: Str = Str::lit("abcdefghijklmnopqrstuvwxyz0123456789abcdefghijklmnopqrstuvwxyz0123456789");
let nfiles: u64 = 900;
for i in 0..nfiles {
rt::sys::write_text(&rt::text(&[&root, &"/e_", &i, &"_", &pad]), "abcd")?;
}
// Inline fork path: call fast_scan_flat_dir_mt directly under Tasks.Deterministic.
{
let _layer_49 = rt::tasks::deterministic();

let dir: DirFd = rt::DirFd::open_dir_nofollow(&root)?;
let mut dir_scope = Scoped::new(dir, rt::DirFd::close_quiet);
let dir = &mut *dir_scope;
let mut cur: DirCursor = rt::DirCursor::new();
let mut sc: FastScratch = sf_scratch();
rt::push_bytes(&mut sc.path_buf, root.as_bytes());
assert!(cur.read_chunk(dir, &mut sc.buf, DENT_BUF_BYTES)?);
let filled: u64 = cur.chunk_bytes();
assert!(filled >= FAST_FLAT_FALLBACK_BYTES);
let cfg: FastSumCfg = FastSumCfg { apparent: true, count_links: false, one_file_system: false, root_dev: 0, open_cap: 0, defer_hl: true, has_excl: false };
fast_scan_flat_dir_mt(cfg, dir, 4, &mut cur, filled, &mut sc);
assert!(sc.total == nfiles * 4 && sc.errors == 0);
}
// Non-searchable readable directory: every statx fails with EACCES (skipped when root).
sf_cmd("chmod", &[Str::lit("0444"), root.clone()])?;
let end_50__ = 'defer_50: {
let raw_r: Bytes = raw_word(&root);
let fo1: FastSumOpts = FastSumOpts { threads: 1, apparent: true, count_links: false, one_file_system: false };
let ref_res: FastSumResult = match try_scan_du_summarize_linux(&raw_r, fo1, &[]) {
Some(r) => r,
None => {
assert!(false);
break 'defer_50 Ok(());
},
};
if (ref_res.diags.len() as u64) < nfiles {
break 'defer_50 Ok(());
}
let fo8: FastSumOpts = FastSumOpts { threads: 8, apparent: true, count_links: false, one_file_system: false };
for _run in 0..3u64 {
let got: FastSumResult = match try_scan_du_summarize_linux(&raw_r, fo8, &[]) {
Some(r) => r,
None => {
assert!(false);
break 'defer_50 Ok(());
},
};
assert!(got.errors == ref_res.errors && got.diags.len() == ref_res.diags.len());
for i in 0..ref_res.diags.len() as u64 {
assert!(got.diags[i as usize].path == ref_res.diags[i as usize].path && got.diags[i as usize].code == ref_res.diags[i as usize].code);
}
}
Ok(())
};
let _ = sf_cmd("chmod", &[Str::lit("0755"), root.clone()]);
end_50__
}
});
}
