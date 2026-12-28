//! `apps/bdu/du_scan_tests.blood`.
use crate::*;
#[allow(unused_imports)]
use crate::tests_cli_path_fidelity::*;
#[allow(unused_imports)]
use crate::tests_du_cli::*;
#[allow(unused_imports)]
use crate::tests_du_ncdu::*;
#[allow(unused_imports)]
use crate::tests_du::*;
#[allow(unused_imports)]
use crate::tests_du_tui::*;
#[allow(unused_imports)]
use crate::tests_report_parity::*;
#[allow(unused_imports)]
use crate::tests_sum_fast::*;

#[test]
fn real_fs_scan_counts_nested_tree_separates_files_vs_symlinks_non_repeating_header_deduplicates_hardlinks() {
rt::testing::check(|| {
{
let _layer_2 = rt::tasks::deterministic();
let _layer_3 = rt::sys::SystemEnv::provide();
let _layer_4 = rt::sys::SystemFs::provide();
let _layer_5 = rt::sys::SystemProcess::provide();

let root: Str = fresh_dir("real")?;
let ext: Str = fresh_dir("external")?;
let end_1__ = 'defer_1: {
match rt::sys::fs::make_dir_all(&rt::text(&[&root, &"/sub1"])) { Ok(v) => v, Err(e) => break 'defer_1 Err(e.into()) };
match rt::sys::fs::make_dir_all(&rt::text(&[&root, &"/sub2"])) { Ok(v) => v, Err(e) => break 'defer_1 Err(e.into()) };
match rt::sys::fs::make_dir_all(&rt::text(&[&root, &"/ignored"])) { Ok(v) => v, Err(e) => break 'defer_1 Err(e.into()) };
match write_n(&rt::text(&[&root, &"/sub1/big.bin"]), 5000) { Ok(v) => v, Err(e) => break 'defer_1 Err(e.into()) };
match write_n(&rt::text(&[&root, &"/sub1/note.txt"]), 100) { Ok(v) => v, Err(e) => break 'defer_1 Err(e.into()) };
match write_n(&rt::text(&[&root, &"/ignored/skip.bin"]), 9000) { Ok(v) => v, Err(e) => break 'defer_1 Err(e.into()) };
match write_n(&rt::text(&[&ext, &"/huge.bin"]), 50000) { Ok(v) => v, Err(e) => break 'defer_1 Err(e.into()) };
match run_ln(&vec![Str::lit("-s"), ext.clone(), rt::text(&[&root, &"/sym_ext"])]) { Ok(v) => v, Err(e) => break 'defer_1 Err(e.into()) };
match run_ln(&vec![Str::lit("-s"), Str::lit("/tmp/does-not-exist-bdu-999"), rt::text(&[&root, &"/dangling"])]) { Ok(v) => v, Err(e) => break 'defer_1 Err(e.into()) };
match make_hardlink(&rt::text(&[&root, &"/sub1/big.bin"]), &rt::text(&[&root, &"/sub2/big_hardlink.bin"])) { Ok(v) => v, Err(e) => break 'defer_1 Err(e.into()) };
let mut opts: ScanOpts = ScanOpts::default();
opts.excludes.push(heme_walk::Glob::parse("ignored"));
let (mut tree, mut sc) = scan_at(&root, opts.clone_opts());
sc.scan_all(&mut tree);
assert_eq!(tree.excluded_count, 1);
assert!(tree.file_count == 3 && tree.symlink_count == 2);
assert!(tree.nodes[0].asize < 25000);
// one header line, files=3 symlinks=2, JSON symlink_count exact
let mut ro: ReportOpts = ReportOpts::default();
ro.top = Some(5);
ro.by_ext = true;
ro.apparent = true;
ro.scan_ms = 0;
let mut jbuf: Bytes = Bytes::new();
render_json(&tree, ro, &mut jbuf);
let jtxt: Str = match bytes_str(&jbuf) { Ok(v) => v, Err(e) => break 'defer_1 Err(e.into()) };
let mut pos: u64 = 0;
match rt::json::skip_value(&jbuf, &mut pos) { Ok(v) => v, Err(e) => break 'defer_1 Err(e.into()) };
assert!(jtxt.contains(&*rt::text(&[&"\"total_bytes\":", &tree.nodes[0].asize])));
assert!(jtxt.contains("\"file_count\":3,\"symlink_count\":2"));
assert!(jtxt.contains("\"by_ext\":[") && jtxt.contains("\".bin\""));
let mut h_app: Bytes = Bytes::new();
render_human(&tree, ro, &mut h_app);
let h_app_txt: Str = match bytes_str(&h_app) { Ok(v) => v, Err(e) => break 'defer_1 Err(e.into()) };
assert!(h_app_txt.contains("(apparent; disk=") && !h_app_txt.contains("(apparent "));
assert!(h_app_txt.contains("files=3 symlinks=2 dirs="));
let mut ro_disk: ReportOpts = ro;
ro_disk.apparent = false;
let mut h_disk: Bytes = Bytes::new();
render_human(&tree, ro_disk, &mut h_disk);
let h_disk_txt: Str = match bytes_str(&h_disk) { Ok(v) => v, Err(e) => break 'defer_1 Err(e.into()) };
assert!(h_disk_txt.contains("(disk; apparent="));
let mut rep: SummaryReport = unwrap_sum(scan_summary_str(&root, opts, ro));
rep.scan_ms = 0;
let mut h_sum: Bytes = Bytes::new();
render_human_summary(&rep, ro, &mut h_sum);
assert_eq!(&*(match bytes_str(&h_sum) { Ok(v) => v, Err(e) => break 'defer_1 Err(e.into()) }), &*h_app_txt);
ro.min_bytes = 5000;
ro.nul_delim = true;
let mut pbuf: Bytes = Bytes::new();
render_paths(&tree, ro, &mut pbuf);
assert!(!pbuf.is_empty() && pbuf[pbuf.len() - 1] == 0);
let mut nbuf: Bytes = Bytes::new();
export_ncdu_mem(&tree, 1700000000, &mut nbuf);
let imp: Tree = match import_ncdu(&nbuf) { Ok(v) => v, Err(e) => break 'defer_1 Err(e.into()) };
assert_eq!(&*imp.root_path, &*tree.root_path);
assert!(imp.nodes[0].asize == tree.nodes[0].asize && imp.nodes[0].dsize == tree.nodes[0].dsize);
assert!(imp.file_count == tree.file_count && imp.symlink_count == tree.symlink_count && imp.dir_count == tree.dir_count);
Ok(())
};
{
let _ = rt::sys::fs::remove_tree(&root);
let _ = rt::sys::fs::remove_tree(&ext);
}
end_1__
}
});
}

#[test]
fn deterministic_slowprogress_stderr_emission_with_no_sleep_and_o_top_limit_file_names_compaction() {
rt::testing::check(|| {
let prog = SlowProgress::new(2, 1_000_000_000, 2_000_000_000, true);
let mut path_b: Bytes = Bytes::new();
rt::push_bytes(&mut path_b, "/Users/demo/Library/Messages".as_bytes());
let mut path_newer: Bytes = Bytes::new();
rt::push_bytes(&mut path_newer, "/Users/demo/fast".as_bytes());
{
SlowProgress::set_active(&prog, 0, &path_b, 1_050_000_000);
SlowProgress::set_active(&prog, 1, &path_newer, 2_900_000_000);
}
SlowProgress::add_dir(&prog, 4210, 0);
let mut log0: Bytes = Bytes::new();
let took0: bool = SlowProgress::maybe_take_line(&prog, 2_999_999_999, &mut log0);
let mut log1: Bytes = Bytes::new();
let took1: bool = SlowProgress::maybe_take_line(&prog, 3_100_000_000, &mut log1);
let mut log2: Bytes = Bytes::new();
let took_early: bool = SlowProgress::maybe_take_line(&prog, 4_500_000_000, &mut log2);
let took2: bool = SlowProgress::maybe_take_line(&prog, 5_200_000_000, &mut log2);
SlowProgress::close(prog);
assert!(!took0 && log0.is_empty());
assert!(took1 && bytes_str(&log1)? == "hdu: still scanning /Users/demo/Library/Messages (2s, 4210 files)...\n");
assert!(!took_early && took2 && bytes_str(&log2)?.contains("(4s, 4210 files)..."));
// 400 increasing-size evictions into top_limit=4 keeps file_names slab compacted <= 1024 B!
let mut top: Vec<SumTopFile> = Vec::new();
let mut slab: NameSlab = NameSlab::new();
let mut rels: TopRelPaths = TopRelPaths::new();
for i in 1..401u64 {
let mut nm: Bytes = Bytes::new();
rt::push_bytes(&mut nm, rt::text(&[&"very_long_evicted_filename_padding_segment_number_", &i, &".bin"]).as_bytes());
consider_worker_top_file(&mut top, &mut slab, &mut rels, 4, true, 0, i as u32, 1, EntryKind::File, i * 100, i * 100, b"", &nm);
}
assert!(top.len() == 4 && rels.spans.len() == 4);
assert!(slab.bytes.len() <= 1024);
assert_eq!(top[0].asize, 40000);
assert!(slab.get(top[0].name_off, top[0].name_len).contains("_400.bin"));
Ok(())
});
}

#[test]
fn audit_exclude_caches_leaves_the_cache_directory_and_its_tag_out_of_totals_and_listing() {
rt::testing::check(|| {
{
let _layer_11 = rt::tasks::deterministic();
let _layer_12 = rt::sys::SystemEnv::provide();
let _layer_13 = rt::sys::SystemFs::provide();

let root: Str = fresh_dir("multichunk-cache")?;
let end_7__ = 'defer_7: {
let cache: Str = rt::text(&[&root, &"/cache_dir"]);
match rt::sys::fs::make_dir_all(&cache) { Ok(v) => v, Err(e) => break 'defer_7 Err(e.into()) };
for i in 0..900u64 {
match write_n(&rt::text(&[&cache, &"/cache_entry_with_long_filename_to_exceed_32k_chunk_", &i, &".dat"]), 100) { Ok(v) => v, Err(e) => break 'defer_7 Err(e.into()) };
}
let tag_txt: Str = rt::text(&[&CACHEDIR_SIG, &"\n"]);
let mut tag_bytes: Vec<u8> = Vec::new();
for i in 0..tag_txt.len() as u64 {
tag_bytes.push(tag_txt.as_bytes()[i as usize]);
}
match rt::sys::fs::write(&rt::text(&[&cache, &"/CACHEDIR.TAG"]), &tag_bytes) { Ok(v) => v, Err(e) => break 'defer_7 Err(e.into()) };
match write_n(&rt::text(&[&root, &"/kept.bin"]), 77) { Ok(v) => v, Err(e) => break 'defer_7 Err(e.into()) };
let mut o1: ScanOpts = ScanOpts::default();
o1.exclude_caches = true;
let (mut t, mut sc) = scan_at(&root, o1.clone_opts());
sc.scan_all(&mut t);
// The directory carrying the tag is one excluded row; nothing inside it — the tag
// included — is ever counted or listed, while its sibling still is.
assert!(t.excluded_count == 1 && t.file_count == 1 && t.dir_count == 1);
assert_eq!(t.nodes[0].asize, 77);
let (mut t2, mut sc2) = scan_at(&root, ScanOpts::default());
sc2.scan_all(&mut t2);
assert!(t2.excluded_count == 0 && t2.file_count == 902 && t2.nodes[0].asize == 90121);
let mut cache_tag: Vec<u8> = Vec::new();
for i in 0..CACHEDIR_SIG.len() as u64 {
cache_tag.push(CACHEDIR_SIG.as_bytes()[i as usize]);
}
let mut ro: ReportOpts = ReportOpts::default();
ro.apparent = true;
let rep: SummaryReport = unwrap_sum(scan_summary_str(&root, o1, ro));
assert!(rep.excluded_count == 1 && rep.file_count == 1 && rep.root_asize == 77);
let mut pbuf: Bytes = Bytes::new();
let mut pro: ReportOpts = ReportOpts::default();
pro.paths_only = true;
pro.top = Some(100);
render_paths_summary(&rep, pro, &mut pbuf);
let paths: Str = match bytes_str(&pbuf) { Ok(v) => v, Err(e) => break 'defer_7 Err(e.into()) };
assert!(!paths.contains("cache_dir") && !paths.contains("CACHEDIR.TAG") && paths.contains("kept.bin"));
Ok(())
};
let _ = rt::os::remove_all(&root);
end_7__
}
});
}

#[test]
fn empty_directory_and_deep_iterative_directory_depth_80_scan_cleanly() {
rt::testing::check(|| {
{
let _layer_16 = rt::tasks::deterministic();
let _layer_17 = rt::sys::SystemEnv::provide();
let _layer_18 = rt::sys::SystemFs::provide();

let empty: Str = fresh_dir("empty")?;
let deep: Str = fresh_dir("deep")?;
let end_14__ = 'defer_14: {
let (mut et, mut esc) = scan_at(&empty, ScanOpts::default());
esc.scan_all(&mut et);
assert!(et.file_count == 0 && et.dir_count == 1 && et.error_count == 0);
let mut cur: Str = deep.clone();
for _i in 0..80u64 {
cur = rt::text(&[&cur, &"/d"]);
}
match rt::sys::fs::make_dir_all(&cur) { Ok(v) => v, Err(e) => break 'defer_14 Err(e.into()) };
match write_n(&rt::text(&[&cur, &"/leaf.dat"]), 123) { Ok(v) => v, Err(e) => break 'defer_14 Err(e.into()) };
let (mut dt, mut dsc) = scan_at(&deep, ScanOpts::default());
dsc.scan_all(&mut dt);
assert!(dt.file_count == 1 && dt.dir_count == 81 && dt.error_count == 0);
Ok(())
};
{
let _ = rt::sys::fs::remove_tree(&empty);
let _ = rt::sys::fs::remove_tree(&deep);
}
end_14__
}
});
}

#[test]
fn one_file_system_x_excludes_entries_with_st_dev_root_dev_and_maps_darwin_flags() {
rt::testing::check(|| {
assert!(!is_other_fs(false, 2, 1) && !is_other_fs(true, 1, 1) && is_other_fs(true, 2, 1));
assert_eq!(darwin_stat_extra_flags(0), 0);
assert_eq!(darwin_stat_extra_flags(DARWIN_SF_DATALESS), FLAG_DATALESS);
assert_eq!(darwin_stat_extra_flags(DARWIN_UF_COMPRESSED), FLAG_COMPRESSED);
assert_eq!(darwin_stat_extra_flags(DARWIN_SF_DATALESS | DARWIN_UF_COMPRESSED), (FLAG_DATALESS | FLAG_COMPRESSED));
{
let _layer_21 = rt::tasks::deterministic();
let _layer_22 = rt::sys::SystemEnv::provide();
let _layer_23 = rt::sys::SystemFs::provide();
let _layer_24 = rt::sys::SystemProcess::provide();

let root: Str = fresh_dir("onefs")?;
let end_19__ = 'defer_19: {
match rt::sys::fs::make_dir_all(&rt::text(&[&root, &"/sub"])) { Ok(v) => v, Err(e) => break 'defer_19 Err(e.into()) };
match write_n(&rt::text(&[&root, &"/a.bin"]), 1024) { Ok(v) => v, Err(e) => break 'defer_19 Err(e.into()) };
match write_n(&rt::text(&[&root, &"/sub/b.bin"]), 2048) { Ok(v) => v, Err(e) => break 'defer_19 Err(e.into()) };
let dir: DirFd = match rt::DirFd::open_dir_nofollow(&root) { Ok(v) => v, Err(e) => break 'defer_19 Err(e.into()) };
let mut dir_scope = Scoped::new(dir, rt::DirFd::close_quiet);
let dir = &mut *dir_scope;
let real_dev: u64 = rt::sys::stat_dev(match dir.fstatat(".", STAT_FLAGS) { Ok(v) => v, Err(e) => break 'defer_19 Err(e.into()) });
let other_root: u64 = real_dev ^ 1;
let mut opts: ScanOpts = ScanOpts::default();
opts.one_file_system = true;
let mut ws: WorkerScratch = WorkerScratch::new();
let mut sink: TreeSink = TreeSink::new(&opts.clone_opts());
let mut rjob: heme_walk::DirJob = heme_walk::DirJob::root(&root, other_root, 0, false);
let _ = walk_dir_into::<TreeSink>(&opts, dir, &mut rjob, other_root, zero_own(other_root), &mut ws, &mut sink);
sink.end_dir(&rjob, 0, 0);
assert_eq!(sink.entries.len() as u64, 2);
for i in 0..sink.entries.len() as u64 {
let u: RawEntry = unpack_entry(sink.entries[i as usize], &sink.extras);
assert!(matches!(u.exclude, ExcludeKind::OtherFs));
assert!(u.dsize == 0 && u.asize == 0);
}
let (mut ft, mut fsc) = scan_at(&rt::text(&[&root, &"/a.bin"]), ScanOpts::default());
fsc.scan_all(&mut ft);
assert!(ft.file_count == 1 && ft.symlink_count == 0 && ft.dir_count == 0 && ft.nodes[0].asize == 1024);
match run_ln(&vec![Str::lit("-s"), rt::text(&[&root, &"/sub"]), rt::text(&[&root, &"/root_sym"])]) { Ok(v) => v, Err(e) => break 'defer_19 Err(e.into()) };
let (mut st_tree, mut ssc) = scan_at(&rt::text(&[&root, &"/root_sym"]), ScanOpts::default());
ssc.scan_all(&mut st_tree);
assert!(matches!(st_tree.kind_of(ROOT_ID), EntryKind::Symlink) && st_tree.file_count == 0 && st_tree.symlink_count == 1 && st_tree.dir_count == 0);
Ok(())
};
let _ = rt::os::remove_all(&root);
end_19__
}
});
}

#[test]
fn cli_j_threads_and_parallel_multi_worker_dirfd_scan_parity_hardlinks_cachedir_tag_permission_denied_subdir() {
rt::testing::check(|| {
assert_eq!(parse_args(&vec![Str::lit("-j"), Str::lit("4"), Str::lit("sub")])?.scan.threads, 4);
assert_eq!(parse_args(&vec![Str::lit("--threads"), Str::lit("1")])?.scan.threads, 1);
assert_eq!(parse_args(&vec![Str::lit("-j"), Str::lit("0")])?.scan.threads, 0);
{
assert_eq!(heme_walk::compute_fd_plan(1).workers, 1);
assert!(heme_walk::compute_fd_plan(64).workers <= heme_walk::MAX_WORKERS);
}
{
let _layer_27 = rt::tasks::deterministic();
let _layer_28 = rt::sys::SystemEnv::provide();
let _layer_29 = rt::sys::SystemFs::provide();
let _layer_30 = rt::sys::SystemProcess::provide();

let root: Str = fresh_dir("par-parity")?;
let denied: Str = rt::text(&[&root, &"/denied"]);
let end_25__ = 'defer_25: {
match rt::sys::fs::make_dir_all(&rt::text(&[&root, &"/a/deep"])) { Ok(v) => v, Err(e) => break 'defer_25 Err(e.into()) };
match rt::sys::fs::make_dir_all(&rt::text(&[&root, &"/b"])) { Ok(v) => v, Err(e) => break 'defer_25 Err(e.into()) };
match rt::sys::fs::make_dir_all(&rt::text(&[&root, &"/cached"])) { Ok(v) => v, Err(e) => break 'defer_25 Err(e.into()) };
match rt::sys::fs::make_dir_all(&denied) { Ok(v) => v, Err(e) => break 'defer_25 Err(e.into()) };
match write_n(&rt::text(&[&root, &"/a/deep/data.bin"]), 6000) { Ok(v) => v, Err(e) => break 'defer_25 Err(e.into()) };
match write_n(&rt::text(&[&root, &"/b/small.txt"]), 250) { Ok(v) => v, Err(e) => break 'defer_25 Err(e.into()) };
match make_hardlink(&rt::text(&[&root, &"/a/deep/data.bin"]), &rt::text(&[&root, &"/b/data_hl.bin"])) { Ok(v) => v, Err(e) => break 'defer_25 Err(e.into()) };
match run_ln(&vec![Str::lit("-s"), Str::lit("/nonexistent-par-sym-target"), rt::text(&[&root, &"/b/dangling"])]) { Ok(v) => v, Err(e) => break 'defer_25 Err(e.into()) };
let tag_txt: Str = rt::text(&[&CACHEDIR_SIG, &"\n"]);
let mut tag_bytes: Vec<u8> = Vec::new();
for i in 0..tag_txt.len() as u64 {
tag_bytes.push(tag_txt.as_bytes()[i as usize]);
}
match rt::sys::fs::write(&rt::text(&[&root, &"/cached/CACHEDIR.TAG"]), &tag_bytes) { Ok(v) => v, Err(e) => break 'defer_25 Err(e.into()) };
match write_n(&rt::text(&[&root, &"/cached/ignored_blob.bin"]), 16384) { Ok(v) => v, Err(e) => break 'defer_25 Err(e.into()) };
match write_n(&rt::text(&[&denied, &"/secret.bin"]), 4096) { Ok(v) => v, Err(e) => break 'defer_25 Err(e.into()) };
match run_cmd_ok("chmod", &vec![Str::lit("000"), denied.clone()]) { Ok(v) => v, Err(e) => break 'defer_25 Err(e.into()) };
let o1: ScanOpts = ScanOpts { one_file_system: false, exclude_caches: true, exclude_kernfs: false, threads: 1, excludes: Vec::new(), force_dt_unknown: false, show_progress: false, kern_dev: None, count_links: false, deref: false, deref_args: false, track_inodes: false, stat_workers: 1 };
let (mut t1, mut sc1) = scan_at(&root, o1);
sc1.scan_all(&mut t1);
let o8: ScanOpts = ScanOpts { one_file_system: false, exclude_caches: true, exclude_kernfs: false, threads: 8, excludes: Vec::new(), force_dt_unknown: false, show_progress: false, kern_dev: None, count_links: false, deref: false, deref_args: false, track_inodes: false, stat_workers: 1 };
let (mut t8, mut sc8) = scan_at(&root, o8);
sc8.scan_all(&mut t8);
assert!(t1.nodes[0].dsize == t8.nodes[0].dsize && t1.nodes[0].asize == t8.nodes[0].asize);
// The cache directory is the one excluded row, and its tag is never seen at all.
assert!(t1.file_count == 3 && t1.symlink_count == 1 && t1.dir_count == 5);
assert!(t1.file_count == t8.file_count && t1.symlink_count == t8.symlink_count && t1.dir_count == t8.dir_count);
assert!(t1.error_count == 1 && t8.error_count == 1);
assert!(t1.excluded_count == 1 && t8.excluded_count == 1);
assert_eq!(t8.nodes[0].asize, 6277);
Ok(())
};
{
let _ = run_cmd_ok("chmod", &vec![Str::lit("755"), denied.clone()]);
let _ = rt::os::remove_all(&root);
}
end_25__
}
});
}

#[test]
fn non_utf_8_filenames_and_directories_scan_report_and_delete_node_safe_cleanly() {
rt::testing::check(|| {
{
let _layer_33 = rt::tasks::deterministic();
let _layer_34 = rt::sys::SystemEnv::provide();
let _layer_35 = rt::sys::SystemFs::provide();
let _layer_36 = rt::sys::SystemProcess::provide();

let root: Str = fresh_dir("non-utf8")?;
let end_31__ = 'defer_31: {
{
let rdir: DirFd = match rt::DirFd::open_dir_nofollow(&root) { Ok(v) => v, Err(e) => break 'defer_31 Err(e.into()) };
let mut rdir_scope = Scoped::new(rdir, rt::DirFd::close_quiet);
let rdir = &mut *rdir_scope;
let mut bad_dir: Bytes = Bytes::new();
rt::push_bytes(&mut bad_dir, "dir_".as_bytes());
rt::push_byte(&mut bad_dir, 0xFF);
rt::push_byte(&mut bad_dir, 0x80);
let mk_ok: bool = match 'try_32: {
match rdir.mkdir_at_bytes(&bad_dir, 493) { Ok(v) => v, Err(e) => break 'try_32 Err(e) };
Ok(true)
} { Ok(v) => v, Err(Errno { code }) => if (cfg!(target_os = "macos") && code == 92) {
false
} else {
break 'defer_31 Err(Errno { code }.into());
}, };
if !mk_ok {
break 'defer_31 Ok(());
}
let sdir: DirFd = match rdir.open_dir_at_nofollow_bytes(&bad_dir) { Ok(v) => v, Err(e) => break 'defer_31 Err(e.into()) };
let mut sdir_scope = Scoped::new(sdir, rt::DirFd::close_quiet);
let sdir = &mut *sdir_scope;
let mut bad_file: Bytes = Bytes::new();
rt::push_bytes(&mut bad_file, "file_".as_bytes());
rt::push_byte(&mut bad_file, 0xFE);
rt::push_bytes(&mut bad_file, ".bin".as_bytes());
let ffd: Fd = match sdir.open_at_bytes(&bad_file, rt::os::O_WRONLY | rt::os::O_CREAT | rt::os::O_TRUNC, 420) { Ok(v) => v, Err(e) => break 'defer_31 Err(e.into()) };
let _ffd_guard = Scoped::new(ffd, rt::os::close_quiet);
let payload: Vec<u8> = vec![90; 3333];
match rt::os::write_all(ffd, &payload) { Ok(v) => v, Err(e) => break 'defer_31 Err(e.into()) };
}
let (mut t, mut sc) = scan_at(&root, ScanOpts::default());
sc.scan_all(&mut t);
assert!(t.error_count == 0 && t.file_count == 1 && t.dir_count == 2 && t.nodes[0].asize == 3333);
let mut ro: ReportOpts = ReportOpts::default();
ro.apparent = true;
ro.by_ext = true;
let rep: SummaryReport = unwrap_sum(scan_summary_str(&root, ScanOpts::default(), ro));
assert!(rep.error_count == 0 && rep.file_count == 1 && rep.dir_count == 2);
assert!(rep.root_asize == 3333 && rep.root_dsize == t.nodes[0].dsize);
let mut j_tree: Bytes = Bytes::new();
let mut j_sum: Bytes = Bytes::new();
render_json(&t, ro, &mut j_tree);
render_json_summary(&rep, ro, &mut j_sum);
assert_eq!(&*(match bytes_str(&j_tree) { Ok(v) => v, Err(e) => break 'defer_31 Err(e.into()) }), &*(match bytes_str(&j_sum) { Ok(v) => v, Err(e) => break 'defer_31 Err(e.into()) }));
assert!(delete_ok(&t, t.children[0]));
let (mut t2, mut sc2) = scan_at(&root, ScanOpts::default());
sc2.scan_all(&mut t2);
assert!(t2.file_count == 0 && t2.dir_count == 1);
Ok(())
};
let _ = rt::os::remove_all(&root);
end_31__
}
});
}

#[test]
fn t_250_deep_path_max_5500_byte_path_scans_and_deletes_cleanly_via_descriptor_relative_dirfd() {
rt::testing::check(|| {
{
let _layer_41 = rt::tasks::deterministic();
let _layer_42 = rt::sys::SystemEnv::provide();
let _layer_43 = rt::sys::SystemFs::provide();

let root: Str = fresh_dir("pathmax-250")?;
let end_37__ = 'defer_37: {
let seg: Str = Str::lit("segment_twenty_two_chr");
let mut seg_b: Bytes = Bytes::new();
rt::push_bytes(&mut seg_b, seg.as_bytes());
{
let rdir: DirFd = match rt::DirFd::open_dir_nofollow(&root) { Ok(v) => v, Err(e) => break 'defer_37 Err(e.into()) };
let leaf_dir: DirFd = {
let (mut cur, mut depth): (DirFd, u64) = (rdir, 0);
loop {
if depth == 250 {
break cur;
}
let next: DirFd = match 'try_39: {
Ok({
match cur.mkdir_at_bytes(&seg_b, 493) { Ok(v) => v, Err(e) => break 'try_39 Err(e) };
match cur.open_dir_at_nofollow_bytes(&seg_b) { Ok(v) => v, Err(e) => break 'try_39 Err(e) }
})
} { Ok(v) => v, Err(Errno { code }) => {
rt::DirFd::close_quiet(cur);
break 'defer_37 Err(Errno { code }.into());
}, };
rt::DirFd::close_quiet(cur);
{
(cur, depth) = (next, depth + 1);
continue;
};
}
};
let mut leaf_dir_scope = Scoped::new(leaf_dir, rt::DirFd::close_quiet);
let leaf_dir = &mut *leaf_dir_scope;
let mut lf_name: Bytes = Bytes::new();
rt::push_bytes(&mut lf_name, "deep_leaf.bin".as_bytes());
let ffd: Fd = match leaf_dir.open_at_bytes(&lf_name, rt::os::O_WRONLY | rt::os::O_CREAT | rt::os::O_TRUNC, 420) { Ok(v) => v, Err(e) => break 'defer_37 Err(e.into()) };
let _ffd_guard = Scoped::new(ffd, rt::os::close_quiet);
let data: Vec<u8> = vec![66; 7777];
match rt::os::write_all(ffd, &data) { Ok(v) => v, Err(e) => break 'defer_37 Err(e.into()) };
}
let mut full_raw: Bytes = Bytes::with_capacity(6000);
rt::push_bytes(&mut full_raw, root.as_bytes());
for _d in 0..250u64 {
rt::push_byte(&mut full_raw, b'/');
rt::push_bytes(&mut full_raw, seg.as_bytes());
}
assert!(full_raw.len() > 5500);
let chk_fd: DirFd = match rt::DirFd::open_path_bytes(&full_raw, false) { Ok(v) => v, Err(e) => break 'defer_37 Err(e.into()) };
rt::DirFd::close_quiet(chk_fd);
let rep: SummaryReport = unwrap_sum(scan_summary_str(&root, ScanOpts::default(), ReportOpts::default()));
assert!(rep.error_count == 0 && rep.file_count == 1 && rep.dir_count == 251 && rep.root_asize == 7777);
let (mut t, mut sc) = scan_at(&root, ScanOpts::default());
sc.scan_all(&mut t);
assert!(t.error_count == 0 && t.file_count == 1 && t.dir_count == 251 && t.nodes[0].asize == 7777);
assert!(delete_ok(&t, t.children[0]));
Ok(())
};
let _ = rt::os::remove_all(&root);
end_37__
}
});
}

#[test]
fn trailing_slash_root_symlink_traverses_target_while_non_slash_root_stats_symlink_itself() {
rt::testing::check(|| {
{
let _layer_45 = rt::tasks::deterministic();
let _layer_46 = rt::sys::SystemEnv::provide();
let _layer_47 = rt::sys::SystemFs::provide();
let _layer_48 = rt::sys::SystemProcess::provide();

let target: Str = fresh_dir("sym-target")?;
let link_holder: Str = fresh_dir("sym-holder")?;
let end_44__ = 'defer_44: {
match rt::sys::fs::make_dir_all(&rt::text(&[&target, &"/inner"])) { Ok(v) => v, Err(e) => break 'defer_44 Err(e.into()) };
match write_n(&rt::text(&[&target, &"/inner/payload.bin"]), 6144) { Ok(v) => v, Err(e) => break 'defer_44 Err(e.into()) };
let sym_path: Str = rt::text(&[&link_holder, &"/sym_dir"]);
match run_ln(&vec![Str::lit("-s"), target.clone(), sym_path.clone()]) { Ok(v) => v, Err(e) => break 'defer_44 Err(e.into()) };
// Without trailing slash: stats symlink itself (0 dirs, 0 regular files, 1 symlink).
let (mut t_no, mut sc_no) = scan_at(&sym_path, ScanOpts::default());
sc_no.scan_all(&mut t_no);
assert!(matches!(t_no.kind_of(ROOT_ID), EntryKind::Symlink) && t_no.dir_count == 0 && t_no.file_count == 0 && t_no.symlink_count == 1);
let rep_no: SummaryReport = unwrap_sum(scan_summary_str(&sym_path, ScanOpts::default(), ReportOpts::default()));
assert!(rep_no.dir_count == 0 && rep_no.file_count == 0 && rep_no.symlink_count == 1);
// With trailing slash (`sym_dir/`): traverses target directory matching POSIX `du sym_dir/`.
let (mut t_sl, mut sc_sl) = scan_at(&rt::text(&[&sym_path, &"/"]), ScanOpts::default());
sc_sl.scan_all(&mut t_sl);
assert!(matches!(t_sl.kind_of(ROOT_ID), EntryKind::Dir) && t_sl.dir_count == 2 && t_sl.file_count == 1 && t_sl.symlink_count == 0);
assert_eq!(t_sl.nodes[0].asize, 6144);
let rep_sl: SummaryReport = unwrap_sum(scan_summary_str(&rt::text(&[&sym_path, &"/"]), ScanOpts::default(), ReportOpts::default()));
assert!(rep_sl.dir_count == 2 && rep_sl.file_count == 1 && rep_sl.symlink_count == 0 && rep_sl.root_asize == 6144);
Ok(())
};
{
let _ = rt::os::remove_all(&target);
let _ = rt::os::remove_all(&link_holder);
}
end_44__
}
});
}

#[test]
fn dt_unknown_dtype_0_evaluates_e_exclusion_globs_after_statx_fstatat_in_both_tree_and_summary() {
rt::testing::check(|| {
{
let _layer_50 = rt::tasks::deterministic();
let _layer_51 = rt::sys::SystemEnv::provide();
let _layer_52 = rt::sys::SystemFs::provide();

let root: Str = fresh_dir("dt-unknown")?;
let end_49__ = 'defer_49: {
match rt::sys::fs::make_dir_all(&rt::text(&[&root, &"/skip_dir"])) { Ok(v) => v, Err(e) => break 'defer_49 Err(e.into()) };
match rt::sys::fs::make_dir_all(&rt::text(&[&root, &"/keep_dir"])) { Ok(v) => v, Err(e) => break 'defer_49 Err(e.into()) };
match write_n(&rt::text(&[&root, &"/skip_dir/huge.bin"]), 20000) { Ok(v) => v, Err(e) => break 'defer_49 Err(e.into()) };
match write_n(&rt::text(&[&root, &"/keep_dir/drop.skip"]), 10000) { Ok(v) => v, Err(e) => break 'defer_49 Err(e.into()) };
match write_n(&rt::text(&[&root, &"/keep_dir/keep.dat"]), 1234) { Ok(v) => v, Err(e) => break 'defer_49 Err(e.into()) };
let mut opts1: ScanOpts = ScanOpts::default();
opts1.force_dt_unknown = true;
opts1.excludes.push(heme_walk::Glob::parse("skip_dir/"));
opts1.excludes.push(heme_walk::Glob::parse("*.skip"));
let (mut t, mut sc) = scan_at(&root, opts1.clone_opts());
sc.scan_all(&mut t);
assert!(t.excluded_count == 2 && t.file_count == 1 && t.dir_count == 2 && t.nodes[0].asize == 1234);
let rep: SummaryReport = unwrap_sum(scan_summary_str(&root, opts1, ReportOpts::default()));
assert!(rep.excluded_count == 2 && rep.file_count == 1 && rep.dir_count == 2 && rep.root_asize == 1234);
Ok(())
};
let _ = rt::os::remove_all(&root);
end_49__
}
});
}

#[test]
fn eacces_subdirectory_records_stderr_diagnostic_and_returns_exit_code_1_kernfs_magic_matches() {
rt::testing::check(|| {
assert!(rt::os::is_linux_kernfs_magic(0x9fa0) && rt::os::is_linux_kernfs_magic(0x62656572));
assert!(!rt::os::is_linux_kernfs_magic(0xef53) && !rt::os::is_linux_kernfs_magic(0x01021994));
{
let _layer_54 = rt::tasks::deterministic();
let _layer_55 = rt::sys::SystemFs::provide();
let _layer_56 = rt::sys::SystemEnv::provide();
let _layer_57 = rt::sys::stdio::Null::provide();
let _layer_58 = rt::sys::SystemProcess::provide();
let _layer_59 = rt::sys::clock::Live::provide();

let root: Str = fresh_dir("eacces-exit1")?;
let locked: Str = rt::text(&[&root, &"/locked"]);
let end_53__ = 'defer_53: {
match rt::sys::fs::make_dir_all(&locked) { Ok(v) => v, Err(e) => break 'defer_53 Err(e.into()) };
match write_n(&rt::text(&[&root, &"/ok.txt"]), 500) { Ok(v) => v, Err(e) => break 'defer_53 Err(e.into()) };
match write_n(&rt::text(&[&locked, &"/hidden.txt"]), 4000) { Ok(v) => v, Err(e) => break 'defer_53 Err(e.into()) };
match run_cmd_ok("chmod", &vec![Str::lit("000"), locked.clone()]) { Ok(v) => v, Err(e) => break 'defer_53 Err(e.into()) };
let code_stream: u8 = match run_words(&vec![Str::lit("--json"), root.clone()]) { Ok(v) => v, Err(e) => break 'defer_53 Err(e.into()) };
let code_tree: u8 = match run_words(&vec![Str::lit("--tree"), root.clone()]) { Ok(v) => v, Err(e) => break 'defer_53 Err(e.into()) };
let is_root_uid: bool = matches!(rt::os::exists(&rt::text(&[&locked, &"/hidden.txt"])), Ok(true));
if !is_root_uid {
assert!(code_stream == 1 && code_tree == 1);
let rep_e: SummaryReport = unwrap_sum(scan_summary_str(&root, ScanOpts::default(), ReportOpts::default()));
assert!(rep_e.error_count == 1 && rep_e.diag_errors.len() == 1);
assert!(rep_e.diag_errors[0].code == libc::EACCES && rep_e.diag_errors[0].path == locked);
};
Ok(())
};
{
let _ = run_cmd_ok("chmod", &vec![Str::lit("755"), locked.clone()]);
let _ = rt::os::remove_all(&root);
}
end_53__
}
});
}

/// Starts a scan of a UTF-8 path (the CLI and TUI start from raw argv bytes).
pub(crate) fn scan_at(root_path: &str, opts: ScanOpts) -> (Tree, Scanner) {
let mut rb: Bytes = Bytes::with_capacity(root_path.len());
rt::push_bytes(&mut rb, root_path.as_bytes());
Scanner::start_bytes(&rb, opts)
}

/// Removes `base/leaf` by its raw bytes, for a leaf a `str` path cannot name.
pub(crate) fn remove_raw_leaf(base: &str, leaf: &[u8]) -> Result<(), Errno> {
let bd: DirFd = rt::DirFd::open_dir_nofollow(base)?;
let mut bd_scope = Scoped::new(bd, rt::DirFd::close_quiet);
let bd = &mut *bd_scope;
bd.remove_tree_at_bytes(leaf)
}

#[test]
fn p1_3_exclude_kernfs_skips_dev_on_linux_and_macos_without_skipping_user_dirs_named_dev() {
rt::testing::check(|| {
{
assert!(is_exact_dev_bytes(b"/dev") && is_exact_dev_bytes(b"/dev/") && is_exact_dev_bytes(b"///dev//"));
assert!(!is_exact_dev_bytes(b"/dev/null") && !is_exact_dev_bytes(b"/tmp/dev") && !is_exact_dev_bytes(b"dev") && !is_exact_dev_bytes(b"/"));
}
{
let _layer_61 = rt::tasks::deterministic();
let _layer_62 = rt::sys::SystemEnv::provide();
let _layer_63 = rt::sys::SystemFs::provide();

let mut kopts: ScanOpts = ScanOpts::default();
kopts.exclude_kernfs = true;
{
let krep: SummaryReport = unwrap_sum(scan_summary_str("/dev", kopts.clone_opts(), ReportOpts::default()));
assert!(krep.excluded_count == 1 && krep.file_count == 0 && krep.error_count == 0 && krep.root_dsize == 0 && krep.root_asize == 0);
let (mut kt, mut ksc) = scan_at("/dev", kopts.clone_opts());
ksc.scan_all(&mut kt);
assert!(kt.excluded_count == 1 && kt.file_count == 0 && kt.error_count == 0 && kt.nodes[0].dsize == 0);
}
let root: Str = fresh_dir("user-dev-dir")?;
let end_60__ = 'defer_60: {
match rt::sys::fs::make_dir_all(&rt::text(&[&root, &"/dev"])) { Ok(v) => v, Err(e) => break 'defer_60 Err(e.into()) };
match write_n(&rt::text(&[&root, &"/dev/keep.bin"]), 1234) { Ok(v) => v, Err(e) => break 'defer_60 Err(e.into()) };
let urep: SummaryReport = unwrap_sum(scan_summary_str(&root, kopts, ReportOpts::default()));
assert!(urep.excluded_count == 0 && urep.file_count == 1 && urep.root_asize == 1234);
Ok(())
};
let _ = rt::os::remove_all(&root);
end_60__
}
});
}

pub(crate) fn bytes_contains_str(hay: &[u8], needle: &str) -> bool {
if needle.is_empty() {
return true;
}
if hay.len() < needle.len() {
return false;
}
let limit: u64 = hay.len() as u64 - needle.len() as u64 + 1;
for i in 0..limit {
let mut ok: bool = true;
for k in 0..needle.len() as u64 {
if hay[(i + k) as usize] != needle.as_bytes()[k as usize] {
ok = false;
break;
}
}
if ok {
return true;
}
}
false
}

#[derive(Debug)]
pub(crate) struct DepthStallHook {
pub(crate) needle: Str,
pub(crate) stall_ns: u64,
pub(crate) max_stalls: u64,
pub(crate) entered: Atomic<u64>,
pub(crate) release: WaitFlag,
}

impl OpenHook for DepthStallHook {
fn before_open(&self, path: &[u8]) {
if bytes_contains_str(path, &self.needle) {
let prev: u64 = self.entered.fetch_add(1, rt::sync::Ordering::AcqRel);
if self.max_stalls == 0 || prev < self.max_stalls {
let _ = self.release.wait_timeout(self.stall_ns);
}
}
}
}

#[derive(Debug)]
pub(crate) struct SiblingReleaseHook {
pub(crate) stuck_name: Str,
pub(crate) healthy_name: Str,
pub(crate) stuck_entered: WaitFlag,
pub(crate) healthy_opened: WaitFlag,
pub(crate) unblocked: Atomic<u32>,
}

impl OpenHook for SiblingReleaseHook {
fn before_open(&self, path: &[u8]) {
if bytes_contains_str(path, &self.stuck_name) {
self.stuck_entered.notify_all();
if self.healthy_opened.wait_timeout(4_000_000_000) {
let _ = self.unblocked.fetch_add(1, rt::sync::Ordering::AcqRel);
}
} else if bytes_contains_str(path, &self.healthy_name) {
self.healthy_opened.notify_all();
}
}
}

#[derive(Debug)]
pub(crate) struct CaptureProgressSink {
pub(crate) t0: u64,
pub(crate) lines: Vec<Str>,
pub(crate) deltas: Vec<u64>,
}

impl ProgressSink for CaptureProgressSink {
fn emit_line(&mut self, msg: &[u8], fired_ns: u64) {
let mut b: Bytes = Bytes::with_capacity(msg.len());
rt::push_bytes(&mut b, msg);
self.lines.push(bytes_to_str_lossy(&b, 0, b.len() as u64));
self.deltas.push(if fired_ns > self.t0 {
fired_ns - self.t0
} else {
0
});
}
}

pub(crate) fn capture_progress(t0: u64) -> ProgressOut<CaptureProgressSink> {
ProgressOut::Sink(CaptureProgressSink { t0, lines: Vec::new(), deltas: Vec::new() })
}

pub(crate) fn unwrap_progress(out: ProgressOut<CaptureProgressSink>) -> CaptureProgressSink {
match out {
ProgressOut::Sink(sink) => sink,
ProgressOut::Stderr => CaptureProgressSink { t0: 0, lines: Vec::new(), deltas: Vec::new() },
}
}

#[test]
fn phase_1_compute_fd_plan_reserved_enforces_cli_reserve_4_and_tui_reserve_7_nofile_17_caps() {
rt::testing::check(|| {
let cli: heme_walk::FdPlan = heme_walk::compute_fd_plan_for_reserved(0, 16, 17, CLI_FD_RESERVE);
assert!(cli.workers == 6 && cli.pin_budget == 0 && (3 + cli.workers * 2) <= 17);
let tui: heme_walk::FdPlan = heme_walk::compute_fd_plan_for_reserved(0, 16, 17, TUI_FD_RESERVE);
assert!(tui.workers == 5 && tui.pin_budget == 0 && (6 + tui.workers * 2) <= 17);
Ok(())
});
}

#[test]
fn phase_1_cachedir_tag_stat_ok_rejects_darwin_sf_dataless_and_verify_cachedir_tag_rejects_symlink() {
rt::testing::check(|| {
let reg_mode: u16 = 0x81A4;
assert!(cachedir_tag_stat_ok(reg_mode, 0, 0));
assert!(cachedir_tag_stat_ok(reg_mode, 0, 1));
assert!(cachedir_tag_stat_ok(reg_mode, 0, 2));
assert!(cachedir_tag_stat_ok(reg_mode, DARWIN_SF_DATALESS, 0));
assert!(!cachedir_tag_stat_ok(reg_mode, DARWIN_SF_DATALESS, 1));
assert!(cachedir_tag_stat_ok(reg_mode, DARWIN_SF_DATALESS, 2));
assert!(!cachedir_tag_stat_ok(0xA1FF, 0, 1));
{
let _layer_67 = rt::sys::SystemEnv::provide();
let _layer_68 = rt::sys::SystemFs::provide();
let _layer_69 = rt::sys::SystemProcess::provide();

let root: Str = fresh_dir("cachedir-sym")?;
let end_66__ = 'defer_66: {
{
match rt::sys::fs::make_dir_all(&rt::text(&[&root, &"/target_dir"])) { Ok(v) => v, Err(e) => break 'defer_66 Err(e.into()) };
match rt::sys::fs::write(&rt::text(&[&root, &"/real.tag"]), &rt::text(&[&CACHEDIR_SIG, &"\n# comment\n"]).as_bytes().to_vec()) { Ok(v) => v, Err(e) => break 'defer_66 Err(e.into()) };
match run_ln(&vec![Str::lit("-s"), rt::text(&[&root, &"/real.tag"]), rt::text(&[&root, &"/target_dir/CACHEDIR.TAG"])]) { Ok(v) => v, Err(e) => break 'defer_66 Err(e.into()) };
let dir: DirFd = match rt::DirFd::open_dir_nofollow(&rt::text(&[&root, &"/target_dir"])) { Ok(v) => v, Err(e) => break 'defer_66 Err(e.into()) };
let mut dir_scope = Scoped::new(dir, rt::DirFd::close_quiet);
let dir = &mut *dir_scope;
assert!(!verify_cachedir_tag(dir));
}
match rt::sys::fs::make_dir_all(&rt::text(&[&root, &"/real_cache"])) { Ok(v) => v, Err(e) => break 'defer_66 Err(e.into()) };
match rt::sys::fs::write(&rt::text(&[&root, &"/real_cache/CACHEDIR.TAG"]), &rt::text(&[&CACHEDIR_SIG, &"\n"]).as_bytes().to_vec()) { Ok(v) => v, Err(e) => break 'defer_66 Err(e.into()) };
let rdir: DirFd = match rt::DirFd::open_dir_nofollow(&rt::text(&[&root, &"/real_cache"])) { Ok(v) => v, Err(e) => break 'defer_66 Err(e.into()) };
let mut rdir_scope = Scoped::new(rdir, rt::DirFd::close_quiet);
let rdir = &mut *rdir_scope;
assert!(verify_cachedir_tag(rdir));
Ok(())
};
let _ = rt::os::remove_all(&root);
end_66__
}
});
}

#[test]
fn phase_1_sibling_first_dispatch_children_never_strands_healthy_sibling_when_worker_stalls_in_openat() {
rt::testing::check(|| {
{
let _layer_71 = rt::sys::SystemEnv::provide();
let _layer_72 = rt::sys::SystemFs::provide();

let root: Str = fresh_dir("sibling-strand")?;
let end_70__ = 'defer_70: {
match rt::sys::fs::make_dir_all(&rt::text(&[&root, &"/sub/stuck_child"])) { Ok(v) => v, Err(e) => break 'defer_70 Err(e.into()) };
match rt::sys::fs::make_dir_all(&rt::text(&[&root, &"/sub/healthy_child"])) { Ok(v) => v, Err(e) => break 'defer_70 Err(e.into()) };
match write_n(&rt::text(&[&root, &"/sub/stuck_child/a.bin"]), 1024) { Ok(v) => v, Err(e) => break 'defer_70 Err(e.into()) };
match write_n(&rt::text(&[&root, &"/sub/healthy_child/b.bin"]), 2048) { Ok(v) => v, Err(e) => break 'defer_70 Err(e.into()) };
let hook = SiblingReleaseHook { stuck_name: Str::lit("stuck_child"), healthy_name: Str::lit("healthy_child"), stuck_entered: rt::WaitFlag::new(), healthy_opened: rt::WaitFlag::new(), unblocked: rt::Atomic::<u32>::new(0) };
let mut opts: ScanOpts = ScanOpts::default();
opts.threads = 2;
opts.show_progress = true;
let mut rb: Bytes = Bytes::new();
rt::push_bytes(&mut rb, root.as_bytes());
let t0: u64 = now_ns();
let mut ps = capture_progress(t0);
let raw_rep: Result<SummaryReport, i32> = scan_summary_with_hooks::<SiblingReleaseHook, CaptureProgressSink>(&rb, opts, ReportOpts::default(), SLOW_SCAN_INTERVAL_NS, &hook, &mut ps);
let rep: SummaryReport = unwrap_sum(raw_rep);
let elapsed_ns: u64 = now_ns() - t0;
let SiblingReleaseHook { stuck_entered, healthy_opened, unblocked, .. } = hook;
rt::WaitFlag::close(stuck_entered);
rt::WaitFlag::close(healthy_opened);
let ok: u32 = rt::Atomic::<u32>::into_inner(unblocked);
assert!(ok == 1 && rep.file_count == 2 && elapsed_ns < 2_000_000_000);
Ok(())
};
let _ = rt::os::remove_all(&root);
end_70__
}
});
}

#[test]
fn phase_1_all_14_workers_stalled_at_depth_6_emit_exact_deep_path_2s_heartbeat_on_schedule() {
rt::testing::check(|| {
{
let _layer_75 = rt::sys::SystemEnv::provide();
let _layer_76 = rt::sys::SystemFs::provide();

let root: Str = fresh_dir("stall-14w")?;
let end_73__ = 'defer_73: {
for i in 0..14u64 {
match rt::sys::fs::make_dir_all(&rt::text(&[&root, &"/w", &i, &"/l2/l3/l4/l5/deep_stall_", &i])) { Ok(v) => v, Err(e) => break 'defer_73 Err(e.into()) };
match write_n(&rt::text(&[&root, &"/w", &i, &"/l2/l3/l4/l5/deep_stall_", &i, &"/f.bin"]), 64) { Ok(v) => v, Err(e) => break 'defer_73 Err(e.into()) };
}
let hook = DepthStallHook { needle: Str::lit("deep_stall_"), stall_ns: 2_300_000_000, max_stalls: 0, entered: rt::Atomic::<u64>::new(0), release: rt::WaitFlag::new() };
let mut opts: ScanOpts = ScanOpts::default();
opts.threads = 14;
opts.show_progress = true;
let mut rb: Bytes = Bytes::new();
rt::push_bytes(&mut rb, root.as_bytes());
let t0: u64 = now_ns();
let mut ps_out = capture_progress(t0);
let raw_rep: Result<SummaryReport, i32> = scan_summary_with_hooks::<DepthStallHook, CaptureProgressSink>(&rb, opts, ReportOpts::default(), SLOW_SCAN_INTERVAL_NS, &hook, &mut ps_out);
let ps = unwrap_progress(ps_out);
let rep: SummaryReport = unwrap_sum(raw_rep);
let DepthStallHook { entered, release, .. } = hook;
let got_entered: u64 = rt::Atomic::<u64>::into_inner(entered);
rt::WaitFlag::close(release);
assert!(rep.file_count == 14 && got_entered == 14);
assert!(ps.lines.len() >= 1);
assert!(ps.lines[0].contains("hdu: still scanning "));
assert!(ps.lines[0].contains("/l2/l3/l4/l5/deep_stall_"));
assert!(ps.lines[0].contains("(2s, "));
assert!(ps.deltas[0] >= 2_000_000_000 && ps.deltas[0] <= 2_250_000_000);
Ok(())
};
let _ = rt::os::remove_all(&root);
end_73__
}
});
}

#[test]
fn phase_1_j_1_single_worker_stall_at_depth_6_emits_exact_deep_path_2s_heartbeat_works_on_1_core() {
rt::testing::check(|| {
{
let _layer_78 = rt::sys::SystemEnv::provide();
let _layer_79 = rt::sys::SystemFs::provide();

let root: Str = fresh_dir("stall-1w")?;
let end_77__ = 'defer_77: {
match rt::sys::fs::make_dir_all(&rt::text(&[&root, &"/d1/d2/d3/d4/d5/deep_tcc_target"])) { Ok(v) => v, Err(e) => break 'defer_77 Err(e.into()) };
match write_n(&rt::text(&[&root, &"/d1/d2/d3/d4/d5/deep_tcc_target/x.bin"]), 128) { Ok(v) => v, Err(e) => break 'defer_77 Err(e.into()) };
let hook = DepthStallHook { needle: Str::lit("deep_tcc_target"), stall_ns: 2_300_000_000, max_stalls: 0, entered: rt::Atomic::<u64>::new(0), release: rt::WaitFlag::new() };
let mut opts: ScanOpts = ScanOpts::default();
opts.threads = 1;
opts.show_progress = true;
let mut rb: Bytes = Bytes::new();
rt::push_bytes(&mut rb, root.as_bytes());
let t0: u64 = now_ns();
let mut ps_out = capture_progress(t0);
let raw_rep: Result<SummaryReport, i32> = scan_summary_with_hooks::<DepthStallHook, CaptureProgressSink>(&rb, opts, ReportOpts::default(), SLOW_SCAN_INTERVAL_NS, &hook, &mut ps_out);
let ps = unwrap_progress(ps_out);
let rep: SummaryReport = unwrap_sum(raw_rep);
let DepthStallHook { entered, release, .. } = hook;
let got_entered: u64 = rt::Atomic::<u64>::into_inner(entered);
rt::WaitFlag::close(release);
assert!(rep.file_count == 1 && got_entered == 1);
assert!(ps.lines.len() >= 1);
assert!(ps.lines[0].contains(&*rt::text(&[&"hdu: still scanning ", &root, &"/d1/d2/d3/d4/d5/deep_tcc_target (2s, "])));
assert!(ps.deltas[0] >= 2_000_000_000 && ps.deltas[0] <= 2_250_000_000);
Ok(())
};
let _ = rt::os::remove_all(&root);
end_77__
}
});
}

#[test]
fn phase_1_probe_root_bytes_stall_emits_root_path_heartbeat_in_both_streaming_summary_and_tree_modes() {
rt::testing::check(|| {
{
let _layer_81 = rt::sys::SystemEnv::provide();
let _layer_82 = rt::sys::SystemFs::provide();

let root: Str = fresh_dir("stall-root-probe")?;
let end_80__ = 'defer_80: {
match write_n(&rt::text(&[&root, &"/one.bin"]), 32) { Ok(v) => v, Err(e) => break 'defer_80 Err(e.into()) };
let mut rb: Bytes = Bytes::new();
rt::push_bytes(&mut rb, root.as_bytes());
let hook1 = DepthStallHook { needle: Str::lit("stall-root-probe"), stall_ns: 2_300_000_000, max_stalls: 1, entered: rt::Atomic::<u64>::new(0), release: rt::WaitFlag::new() };
let mut o1: ScanOpts = ScanOpts::default();
o1.threads = 1;
o1.show_progress = true;
let t0: u64 = now_ns();
let mut ps1_out = capture_progress(t0);
let raw_rep: Result<SummaryReport, i32> = scan_summary_with_hooks::<DepthStallHook, CaptureProgressSink>(&rb, o1, ReportOpts::default(), SLOW_SCAN_INTERVAL_NS, &hook1, &mut ps1_out);
let ps1 = unwrap_progress(ps1_out);
let rep: SummaryReport = unwrap_sum(raw_rep);
let DepthStallHook { entered: e1, release: r1, .. } = hook1;
let _ = rt::Atomic::<u64>::into_inner(e1);
rt::WaitFlag::close(r1);
assert!(rep.file_count == 1 && ps1.lines.len() >= 1);
assert!(ps1.lines[0].contains(&*rt::text(&[&"hdu: still scanning ", &root, &" (2s, 0 files)..."])));
assert!(ps1.deltas[0] >= 2_000_000_000 && ps1.deltas[0] <= 2_250_000_000);
// Full-tree path (e.g. --tree / -o out.json) with 120 ms interval covers root probe too.
let hook2 = DepthStallHook { needle: Str::lit("stall-root-probe"), stall_ns: 220_000_000, max_stalls: 1, entered: rt::Atomic::<u64>::new(0), release: rt::WaitFlag::new() };
let mut o2: ScanOpts = ScanOpts::default();
o2.threads = 1;
o2.show_progress = true;
let mut ps2_out = capture_progress(now_ns());
let (tr, _sc) = scan_tree_bytes_with_hooks::<DepthStallHook, CaptureProgressSink>(&rb, o2, 120_000_000, &hook2, &mut ps2_out);
let ps2 = unwrap_progress(ps2_out);
let DepthStallHook { entered: e2, release: r2, .. } = hook2;
let _ = rt::Atomic::<u64>::into_inner(e2);
rt::WaitFlag::close(r2);
assert!(tr.file_count == 1 && ps2.lines.len() >= 1);
assert!(ps2.lines[0].contains(&*rt::text(&[&"hdu: still scanning ", &root, &" ("])));
Ok(())
};
let _ = rt::os::remove_all(&root);
end_80__
}
});
}

#[test]
fn phase_1_fast_tty_scan_wakes_in_2_ms_with_0_progress_lines_no_20_ms_pause_us_tail() {
rt::testing::check(|| {
{
let _layer_86 = rt::sys::SystemEnv::provide();
let _layer_87 = rt::sys::SystemFs::provide();

let root: Str = fresh_dir("fast-tty-wake")?;
let end_83__ = 'defer_83: {
for i in 0..8u64 {
match rt::sys::fs::make_dir_all(&rt::text(&[&root, &"/d", &i])) { Ok(v) => v, Err(e) => break 'defer_83 Err(e.into()) };
match write_n(&rt::text(&[&root, &"/d", &i, &"/f.bin"]), 64) { Ok(v) => v, Err(e) => break 'defer_83 Err(e.into()) };
}
let mut rb: Bytes = Bytes::new();
rt::push_bytes(&mut rb, root.as_bytes());
let mut ow: ScanOpts = ScanOpts::default();
ow.show_progress = true;
ow.threads = 4;
let mut psw = capture_progress(now_ns());
let warm_raw: Result<SummaryReport, i32> = scan_summary_with_hooks::<NoOpenHook, CaptureProgressSink>(&rb, ow, ReportOpts::default(), SLOW_SCAN_INTERVAL_NS, &NoOpenHook {  }, &mut psw);
let _ = unwrap_sum(warm_raw);
let mut emitted: u64 = 0;
let mut min_ns: u64 = 0xFFFF_FFFF_FFFF_FFFF;
for _ in 0..5u64 {
let mut o: ScanOpts = ScanOpts::default();
o.show_progress = true;
o.threads = 4;
let t0: u64 = now_ns();
let mut ps_out = capture_progress(t0);
let raw_r: Result<SummaryReport, i32> = scan_summary_with_hooks::<NoOpenHook, CaptureProgressSink>(&rb, o, ReportOpts::default(), SLOW_SCAN_INTERVAL_NS, &NoOpenHook {  }, &mut ps_out);
let ps = unwrap_progress(ps_out);
let dt: u64 = now_ns() - t0;
let rep: SummaryReport = unwrap_sum(raw_r);
assert_eq!(rep.file_count, 8);
emitted += ps.lines.len() as u64;
if dt < min_ns {
min_ns = dt;
}
}
assert!(emitted == 0 && min_ns < 2_000_000);
Ok(())
};
let _ = rt::os::remove_all(&root);
end_83__
}
});
}

#[test]
fn phase_1_std_tasks_run_workers_runs_worker_0_on_caller_thread_and_forks_1_n_concurrently_under_pooltasks() {
rt::testing::check(|| {
let caller_tid: u64 = rt::perf::thread_id();
let entered = rt::Atomic::<u64>::new(0);
let go = rt::WaitFlag::new();
let outs: Vec<(u64, bool, u64)> = rt::tasks::run_workers::<(u64, bool, u64)>(4, |wi| {
let n: u64 = entered.fetch_add(1, rt::sync::Ordering::AcqRel) + 1;
if n == 4 {
go.notify_all();
}
let woke: bool = go.wait_timeout(2_000_000_000);
(wi * 10 + 1, woke, rt::perf::thread_id())
});
let got: u64 = rt::Atomic::<u64>::into_inner(entered);
rt::WaitFlag::close(go);
assert!(got == 4 && outs.len() == 4);
assert!(outs[0].0 == 1 && outs[1].0 == 11 && outs[2].0 == 21 && outs[3].0 == 31);
assert!(outs[0].1 && outs[1].1 && outs[2].1 && outs[3].1);
assert_eq!(outs[0].2, caller_tid);
Ok(())
});
}

#[test]
fn t_32_worker_slowprogress_slots_and_18_thread_bulk_vs_cursor_differential_parity_peeled_chains_hardlinks_caches_excludes() {
rt::testing::check(|| {
let prog = SlowProgress::new(32, 1_000_000_000, 2_000_000_000, true);
SlowProgress::set_active(&prog, 17, b"/cellar/llvm", 1_500_000_000);
SlowProgress::set_active(&prog, 31, b"/cellar/oldest_slot31", 1_100_000_000);
let mut chosen: Bytes = Bytes::new();
let best: Option<u64> = SlowProgress::oldest_active(&prog, &mut chosen);
SlowProgress::close(prog);
assert!(best == Some(1_100_000_000) && bytes_to_str_lossy(&chosen, 0, chosen.len() as u64) == "/cellar/oldest_slot31");
{
let _layer_91 = rt::sys::SystemEnv::provide();
let _layer_92 = rt::sys::SystemFs::provide();
let _layer_93 = rt::sys::SystemProcess::provide();

let root: Str = fresh_dir("bulk-cursor-parity")?;
let end_88__ = 'defer_88: {
// Flat leaf-only root exercises 0-fork root-peel completion.
let flat: Str = rt::text(&[&root, &"/flat_only"]);
match rt::sys::fs::make_dir_all(&flat) { Ok(v) => v, Err(e) => break 'defer_88 Err(e.into()) };
match write_n(&rt::text(&[&flat, &"/x.bin"]), 4096) { Ok(v) => v, Err(e) => break 'defer_88 Err(e.into()) };
match write_n(&rt::text(&[&flat, &"/y.txt"]), 777) { Ok(v) => v, Err(e) => break 'defer_88 Err(e.into()) };
let mut flat_o18: ScanOpts = ScanOpts::default();
flat_o18.threads = 18;
let flat_rep: SummaryReport = unwrap_sum(scan_summary_str(&flat, flat_o18, ReportOpts::default()));
assert!(flat_rep.file_count == 2 && flat_rep.dir_count == 1 && flat_rep.root_asize == 4873);
// Single-child wrapper chain a -> b -> fanout exercises multi-hop peel_root_chain_into + 18-worker fanout.
let chain: Str = rt::text(&[&root, &"/wrap_a/wrap_b"]);
for i in 0..12u64 {
match rt::sys::fs::make_dir_all(&rt::text(&[&chain, &"/pkg_", &i, &"/sub"])) { Ok(v) => v, Err(e) => break 'defer_88 Err(e.into()) };
match write_n(&rt::text(&[&chain, &"/pkg_", &i, &"/lib.a"]), 2048 + i * 137) { Ok(v) => v, Err(e) => break 'defer_88 Err(e.into()) };
match write_n(&rt::text(&[&chain, &"/pkg_", &i, &"/sub/drop.skip"]), 8192) { Ok(v) => v, Err(e) => break 'defer_88 Err(e.into()) };
}
match make_hardlink(&rt::text(&[&chain, &"/pkg_0/lib.a"]), &rt::text(&[&chain, &"/pkg_1/lib_hl.a"])) { Ok(v) => v, Err(e) => break 'defer_88 Err(e.into()) };
match run_ln(&vec![Str::lit("-s"), Str::lit("lib.a"), rt::text(&[&chain, &"/pkg_2/sym.a"])]) { Ok(v) => v, Err(e) => break 'defer_88 Err(e.into()) };
match rt::sys::fs::make_dir_all(&rt::text(&[&chain, &"/cached_dir"])) { Ok(v) => v, Err(e) => break 'defer_88 Err(e.into()) };
match rt::sys::fs::write(&rt::text(&[&chain, &"/cached_dir/CACHEDIR.TAG"]), &rt::text(&[&CACHEDIR_SIG, &"\n"]).as_bytes().to_vec()) { Ok(v) => v, Err(e) => break 'defer_88 Err(e.into()) };
match write_n(&rt::text(&[&chain, &"/cached_dir/ignored_blob.bin"]), 65536) { Ok(v) => v, Err(e) => break 'defer_88 Err(e.into()) };
let wrap_root: Str = rt::text(&[&root, &"/wrap_a"]);
let o_bulk: ScanOpts = ScanOpts { one_file_system: true, exclude_caches: true, exclude_kernfs: false, threads: 18, excludes: vec![heme_walk::Glob::parse("*.skip")], force_dt_unknown: false, show_progress: false, kern_dev: None, count_links: false, deref: false, deref_args: false, track_inodes: false, stat_workers: 1 };
let mut o_curs: ScanOpts = o_bulk.clone_opts();
o_curs.force_dt_unknown = true;
o_curs.threads = 1;
let mut ro: ReportOpts = ReportOpts::default();
ro.by_ext = true;
let sum_bulk: SummaryReport = unwrap_sum(scan_summary_str(&wrap_root, o_bulk.clone_opts(), ro));
let sum_curs: SummaryReport = unwrap_sum(scan_summary_str(&wrap_root, o_curs.clone_opts(), ro));
assert!(sum_bulk.root_dsize == sum_curs.root_dsize && sum_bulk.root_asize == sum_curs.root_asize);
assert!(sum_bulk.file_count == sum_curs.file_count && sum_bulk.dir_count == sum_curs.dir_count);
assert!(sum_bulk.symlink_count == sum_curs.symlink_count && sum_bulk.excluded_count == sum_curs.excluded_count);
assert_eq!(sum_bulk.exts.len() as u64, sum_curs.exts.len() as u64);
let (mut tb, mut scb) = scan_at(&wrap_root, o_bulk);
scb.scan_all(&mut tb);
let (mut tc, mut scc) = scan_at(&wrap_root, o_curs);
scc.scan_all(&mut tc);
assert!(tb.nodes[0].dsize == tc.nodes[0].dsize && tb.nodes[0].asize == tc.nodes[0].asize);
assert!(tb.file_count == tc.file_count && tb.dir_count == tc.dir_count && tb.symlink_count == tc.symlink_count && tb.excluded_count == tc.excluded_count);
// The tree prints mtimes, so every kept entry must carry the kernel's own: a bulk
// request that omitted ATTR_CMN_MODTIME would leave all of them at epoch zero here.
for i in 0..tb.nodes.len() as u64 {
let n: Node = tb.nodes[i as usize];
if matches!(n.flags.exclude(), ExcludeKind::None) && !n.flags.has(FLAG_READ_ERR) && !n.flags.has(FLAG_HARDLINK) {
if matches!(n.flags.kind(), EntryKind::Dir) {
assert!(tb.dirs[n.aux as u64 as usize].mtime != 0);
} else {
assert!(n.aux != 0);
}
}
}
Ok(())
};
let _ = rt::os::remove_all(&root);
end_88__
}
});
}

#[test]
fn lock_free_walk_stealworker_retains_open_parent_dir_for_self_job_and_donates_shallow_half_to_idle_sibling() {
rt::testing::check(|| {
{
let _layer_97 = rt::sys::SystemEnv::provide();
let _layer_98 = rt::sys::SystemFs::provide();

let root: Str = fresh_dir("steal-lockfree")?;
let end_94__ = 'defer_94: {
for k in 0..4u64 {
match rt::sys::fs::make_dir_all(&rt::text(&[&root, &"/s", &k])) { Ok(v) => v, Err(e) => break 'defer_94 Err(e.into()) };
}
let rdir: DirFd = match rt::DirFd::open_dir(&root) { Ok(v) => v, Err(e) => break 'defer_94 Err(e.into()) };
let rjob: heme_walk::DirJob = heme_walk::DirJob::root(&root, 1, 0, false);
let mut seeds: Vec<heme_walk::DirJob> = vec![heme_walk::DirJob::root(&root, 1, 0, false)];
let sh = heme_walk::StealShared::new(&mut seeds, 1, 4, 0);
let mut w: heme_walk::StealWorker = heme_walk::StealWorker::new(0);
let first_opt: Option<heme_walk::ActiveDirJob> = w.next_job(&sh, None, || {});
let had_first: bool = match first_opt {
Some(a0) => {
let heme_walk::ActiveDirJob { job: _j0, parent_dir: pd0 } = a0;
if let Some(d0) = pd0 {
rt::DirFd::close_quiet(d0);
}
true
},
None => false,
};
assert!(had_first);
let mut kids: Vec<heme_walk::DirJob> = Vec::new();
for k in 0..4u64 {
kids.push(heme_walk::DirJob::child(&rjob, (k + 1) as u32, k as u32, rt::text(&[&"s", &k]).as_bytes(), 1, 0, true));
}
let (stop0, next0) = w.dispatch_children(&sh, 2, rdir, &mut kids);
assert!(!stop0);
match next0 {
Some(act) => {
assert!(matches!(act.parent_dir, Some(_)));
let _ = sh.2.fetch_add(1, rt::sync::Ordering::AcqRel);
let kept_act: Option<heme_walk::ActiveDirJob> = w.next_job(&sh, Some(act), || {});
let _ = sh.2.fetch_sub(1, rt::sync::Ordering::AcqRel);
let rem_left: Vec<heme_walk::DirJob> = w.close(kept_act);
let (ftk, chan_donated) = heme_walk::StealShared::finish(sh);
assert!(ftk == 1 && rem_left.len() == 2 && chan_donated.len() == 2);
Ok(())
},
None => {
let _ = w.close(None);
let _ = heme_walk::StealShared::finish(sh);
assert!(false);
Ok(())
},
}
};
let _ = rt::os::remove_all(&root);
end_94__
}
});
}

pub(crate) fn push_mock_darwin_rec(buf: &mut Bytes, name: &str, ret_cmn: u32, ret_file: u32, objtype: u32, mode: u32, mtime_sec: u64, ino: u64, nlink: u32, alloc_sz: u64, data_sz: u64) {
let start: u64 = buf.len() as u64;
// Reserve 24-byte returned_attrs header (length + 5 x u32 bitmaps).
for _i in 0..6u64 {
rt::push_bytes(buf, &0u32.to_le_bytes());
}
let name_ref_at: u64 = buf.len() as u64;
// Reserve 8-byte attrreference_t (int32 offset from name_ref_at, uint32 length incl NUL).
rt::push_bytes(buf, &0u32.to_le_bytes());
rt::push_bytes(buf, &0u32.to_le_bytes());
if (ret_cmn & heme_walk::DARWIN_ATTR_CMN_OBJTYPE) != 0 {
rt::push_bytes(buf, &objtype.to_le_bytes());
}
if (ret_cmn & heme_walk::DARWIN_ATTR_CMN_MODTIME) != 0 {
rt::push_bytes(buf, &mtime_sec.to_le_bytes());
rt::push_bytes(buf, &0u64.to_le_bytes());
}
if (ret_cmn & heme_walk::DARWIN_ATTR_CMN_ACCESSMASK) != 0 {
rt::push_bytes(buf, &mode.to_le_bytes());
}
if (ret_cmn & heme_walk::DARWIN_ATTR_CMN_FILEID) != 0 {
rt::push_bytes(buf, &ino.to_le_bytes());
}
if (ret_file & heme_walk::DARWIN_ATTR_FILE_LINKCOUNT) != 0 {
rt::push_bytes(buf, &nlink.to_le_bytes());
}
if (ret_file & heme_walk::DARWIN_ATTR_FILE_ALLOCSIZE) != 0 {
rt::push_bytes(buf, &alloc_sz.to_le_bytes());
}
if (ret_file & heme_walk::DARWIN_ATTR_FILE_DATALENGTH) != 0 {
rt::push_bytes(buf, &data_sz.to_le_bytes());
}
let name_at: u64 = buf.len() as u64;
rt::push_bytes(buf, name.as_bytes());
rt::push_byte(buf, 0);
while (buf.len() as u64 & 3) != 0 {
rt::push_byte(buf, 0);
}
let rec_len: u32 = (buf.len() as u64 - start) as u32;
let name_off_rel: u32 = (name_at - name_ref_at) as u32;
let name_len_nul: u32 = (name.len() as u64 + 1) as u32;
store_u32_le(buf, start, rec_len);
store_u32_le(buf, start + 4, ret_cmn);
store_u32_le(buf, start + 16, ret_file);
store_u32_le(buf, name_ref_at, name_off_rel);
store_u32_le(buf, name_ref_at + 4, name_len_nul);
}

#[test]
fn unreadable_subdir_under_x_is_counted_once_in_treesink_and_matches_summarysink() {
rt::testing::check(|| {
{
let _layer_102 = rt::sys::SystemEnv::provide();
let _layer_103 = rt::sys::SystemFs::provide();
let _layer_104 = rt::sys::SystemProcess::provide();

let root: Str = fresh_dir("locked-no-double")?;
let locked: Str = rt::text(&[&root, &"/locked"]);
let sib: Str = rt::text(&[&root, &"/sib"]);
let wrap: Str = fresh_dir("locked-single-peel")?;
let wrap_locked: Str = rt::text(&[&wrap, &"/only_locked"]);
let end_101__ = 'defer_101: {
match rt::sys::fs::make_dir_all(&locked.clone()) { Ok(v) => v, Err(e) => break 'defer_101 Err(e.into()) };
match rt::sys::fs::make_dir_all(&sib.clone()) { Ok(v) => v, Err(e) => break 'defer_101 Err(e.into()) };
match rt::sys::fs::make_dir_all(&wrap_locked.clone()) { Ok(v) => v, Err(e) => break 'defer_101 Err(e.into()) };
match write_n(&rt::text(&[&root, &"/ok.bin"]), 4096) { Ok(v) => v, Err(e) => break 'defer_101 Err(e.into()) };
match write_n(&rt::text(&[&sib, &"/s.bin"]), 4096) { Ok(v) => v, Err(e) => break 'defer_101 Err(e.into()) };
match write_n(&rt::text(&[&locked, &"/secret.bin"]), 16384) { Ok(v) => v, Err(e) => break 'defer_101 Err(e.into()) };
match write_n(&rt::text(&[&wrap_locked, &"/secret2.bin"]), 16384) { Ok(v) => v, Err(e) => break 'defer_101 Err(e.into()) };
match run_cmd_ok("chmod", &vec![Str::lit("000"), locked.clone()]) { Ok(v) => v, Err(e) => break 'defer_101 Err(e.into()) };
match run_cmd_ok("chmod", &vec![Str::lit("000"), wrap_locked.clone()]) { Ok(v) => v, Err(e) => break 'defer_101 Err(e.into()) };
let is_root_uid: bool = matches!(rt::os::exists(&rt::text(&[&locked, &"/secret.bin"])), Ok(true));
if !is_root_uid {
// `-x` (`one_file_system: true`) forces parent pre-stat (`need_own_stat == false`, `pre_own_dsize > 0`).
let o_sum: ScanOpts = ScanOpts { one_file_system: true, exclude_caches: false, exclude_kernfs: false, threads: 4, excludes: Vec::new(), force_dt_unknown: false, show_progress: false, kern_dev: None, count_links: false, deref: false, deref_args: false, track_inodes: false, stat_workers: 1 };
let sum: SummaryReport = unwrap_sum(scan_summary_str(&root, o_sum.clone_opts(), ReportOpts::default()));
let (mut tree, mut sc) = scan_at(&root, o_sum);
sc.scan_all(&mut tree);
assert!(tree.nodes[0].dsize == sum.root_dsize && tree.nodes[0].asize == sum.root_asize);
assert!(tree.error_count == 1 && sum.error_count == 1);
// Also cover single-child `peel_root_chain_into` (`parent_dir: .Some(dir)` path in `open_active_job`).
let ow: ScanOpts = ScanOpts { one_file_system: true, exclude_caches: false, exclude_kernfs: false, threads: 1, excludes: Vec::new(), force_dt_unknown: false, show_progress: false, kern_dev: None, count_links: false, deref: false, deref_args: false, track_inodes: false, stat_workers: 1 };
let sum_w: SummaryReport = unwrap_sum(scan_summary_str(&wrap, ow.clone_opts(), ReportOpts::default()));
let (mut tree_w, mut sc_w) = scan_at(&wrap, ow);
sc_w.scan_all(&mut tree_w);
assert!(tree_w.nodes[0].dsize == sum_w.root_dsize && tree_w.error_count == 1);
};
Ok(())
};
{
let _ = run_cmd_ok("chmod", &vec![Str::lit("755"), locked.clone()]);
let _ = run_cmd_ok("chmod", &vec![Str::lit("755"), wrap_locked.clone()]);
let _ = rt::os::remove_all(&root);
let _ = rt::os::remove_all(&wrap);
}
end_101__
}
});
}

#[test]
fn process_darwin_bulk_chunk_falls_back_to_stat_dirent_raw_on_missing_attrs_and_skips_single_malformed_records() {
rt::testing::check(|| {
{
let _layer_107 = rt::sys::SystemEnv::provide();
let _layer_108 = rt::sys::SystemFs::provide();

let root: Str = fresh_dir("darwin-bulk-fallback")?;
let end_105__ = 'defer_105: {
match write_n(&rt::text(&[&root, &"/a.bin"]), 4096) { Ok(v) => v, Err(e) => break 'defer_105 Err(e.into()) };
match write_n(&rt::text(&[&root, &"/b.bin"]), 2048) { Ok(v) => v, Err(e) => break 'defer_105 Err(e.into()) };
match write_n(&rt::text(&[&root, &"/c.bin"]), 512) { Ok(v) => v, Err(e) => break 'defer_105 Err(e.into()) };
let dir: DirFd = match rt::DirFd::open_dir(&root) { Ok(v) => v, Err(e) => break 'defer_105 Err(e.into()) };
let mut dir_scope = Scoped::new(dir, rt::DirFd::close_quiet);
let dir = &mut *dir_scope;
let mut stx: StatxBuf = rt::os::zero_statx();
let own_meta: RawDirMeta = match stat_open_dir(dir, &mut stx, true) { Ok(v) => v, Err(e) => break 'defer_105 Err(e.into()) };
let job: heme_walk::DirJob = heme_walk::DirJob::root(&root, own_meta.dev, own_meta.own_dsize, false);
let mut ws: WorkerScratch = WorkerScratch::new();
ws.dent_buf.clear();
// Record 0: regular file `a.bin` where volume returns OBJTYPE + FILEID but omits FILE_ALLOCSIZE/DATALENGTH/LINKCOUNT.
push_mock_darwin_rec(&mut ws.dent_buf, "a.bin", heme_walk::DARWIN_ATTR_CMN_NAME | heme_walk::DARWIN_ATTR_CMN_OBJTYPE | heme_walk::DARWIN_ATTR_CMN_FILEID, 0, 1, 0, 0, 999, 1, 0, 0);
// Record 1: malformed 28-byte record in the middle of the chunk (missing ATTR_CMN_NAME).
rt::push_bytes(&mut ws.dent_buf, &28u32.to_le_bytes());
for _i in 0..6u64 {
rt::push_bytes(&mut ws.dent_buf, &0u32.to_le_bytes());
}
// Record 2: regular file `b.bin` where volume returns OBJTYPE + file sizes but omits ATTR_CMN_FILEID.
push_mock_darwin_rec(&mut ws.dent_buf, "b.bin", heme_walk::DARWIN_ATTR_CMN_NAME | heme_walk::DARWIN_ATTR_CMN_OBJTYPE, heme_walk::DARWIN_ATTR_FILE_LINKCOUNT | heme_walk::DARWIN_ATTR_FILE_ALLOCSIZE | heme_walk::DARWIN_ATTR_FILE_DATALENGTH, 1, 0, 0, 0, 1, 4096, 2048);
// Record 3: every attribute present except ATTR_CMN_MODTIME, which a TreeSink prints:
// the bulk fast path must not hand out an epoch-zero mtime for it.
push_mock_darwin_rec(&mut ws.dent_buf, "c.bin", heme_walk::DARWIN_ATTR_CMN_NAME | heme_walk::DARWIN_ATTR_CMN_OBJTYPE | heme_walk::DARWIN_ATTR_CMN_ACCESSMASK | heme_walk::DARWIN_ATTR_CMN_FILEID, heme_walk::DARWIN_ATTR_FILE_LINKCOUNT | heme_walk::DARWIN_ATTR_FILE_ALLOCSIZE | heme_walk::DARWIN_ATTR_FILE_DATALENGTH, 1, 0x0000_81A4, 0, 4242, 1, 8192, 512);
let mut sopts: ScanOpts = ScanOpts::default();
sopts.track_inodes = true;
let mut sink: TreeSink = TreeSink::new(&sopts.clone_opts());
sink.begin_dir(&job, own_meta);
let mut ord: u32 = 0;
let mut reg_files: u64 = 0;
let mut dir_bytes: u64 = 0;
match process_darwin_bulk_chunk::<TreeSink>(&ScanOpts::default(), dir, &job, own_meta.dev, own_meta.dev, true, ChunkSlot::Primary, 4, &mut ord, &mut reg_files, &mut dir_bytes, &mut ws, &mut sink) { Ok(v) => v, Err(e) => break 'defer_105 Err(e.into()) };
sink.end_dir(&job, 0, 0);
// Malformed middle record was recorded as a dirent error without aborting `b.bin`,
// and `a.bin`, `b.bin` and `c.bin` all fell back to `stat_dirent_raw` instead of
// silently reporting 0 B or an epoch-zero mtime!
assert!(sink.cur_own.read_err && sink.cur_own.errno_code == libc::EINVAL);
assert!(reg_files == 3 && sink.entries.len() == 3);
let e0: RawEntry = unpack_entry(sink.entries[0], &sink.extras);
let e1: RawEntry = unpack_entry(sink.entries[1], &sink.extras);
let e2: RawEntry = unpack_entry(sink.entries[2], &sink.extras);
assert!(e0.asize == 4096 && e0.dsize >= 4096 && e0.ino != 0);
assert!(e1.asize == 2048 && e1.dsize >= 2048 && e1.ino != 0);
assert!(e2.asize == 512 && e2.mtime != 0 && e2.ino != 0);
Ok(())
};
let _ = rt::os::remove_all(&root);
end_105__
}
});
}

#[test]
fn symlink_roots_use_a_symlink_section_l_resolves_file_and_directory_targets() {
rt::testing::check(|| {
{
let _layer_110 = rt::tasks::deterministic();
let _layer_111 = rt::sys::SystemEnv::provide();
let _layer_112 = rt::sys::SystemFs::provide();
let _layer_113 = rt::sys::SystemProcess::provide();

let root: Str = fresh_dir("symlink-root")?;
let end_109__ = 'defer_109: {
match rt::sys::fs::make_dir_all(&rt::text(&[&root, &"/target"])) { Ok(v) => v, Err(e) => break 'defer_109 Err(e.into()) };
match write_n(&rt::text(&[&root, &"/target/f"]), 4000) { Ok(v) => v, Err(e) => break 'defer_109 Err(e.into()) };
let link: Str = join_host_path(&root, "link");
match run_ln(&vec![Str::lit("-s"), join_host_path(&root, "target"), link.clone()]) { Ok(v) => v, Err(e) => break 'defer_109 Err(e.into()) };
let (mut lt, mut lsc) = scan_at(&link.clone(), ScanOpts::default());
lsc.scan_all(&mut lt);
let mut ro: ReportOpts = ReportOpts::default();
ro.scan_ms = 0;
let mut h: Bytes = Bytes::new();
render_human(&lt, ro, &mut h);
let htxt: Str = match bytes_str(&h) { Ok(v) => v, Err(e) => break 'defer_109 Err(e.into()) };
assert!(htxt.contains("Largest symlinks:") && !htxt.contains("Largest files:"));
let mut so: ScanOpts = ScanOpts::default();
so.deref = true;
let (mut dt, mut dsc) = scan_at(&link.clone(), so);
dsc.scan_all(&mut dt);
assert!(dt.is_dir(ROOT_ID) && dt.file_count == 1);
assert!(dt.du_bytes(false) >= 4096);
Ok(())
};
let _ = rt::os::remove_all(&root);
end_109__
}
});
}

#[test]
fn issue_245_a_stolen_dirjob_carries_the_root_to_parent_dev_ino_chain() {
rt::testing::check(|| {
// Root (dev 1, ino 10) with six sibling branches: the shape a wide tree publishes to the
// work-stealing channel. Each branch is created by the worker that walked the root and then
// runs on a worker that never saw it, so the ancestor chain has to ride in the job itself.
let root: heme_walk::DirJob = heme_walk::DirJob::root("/scan", 1, 0, false);
assert!(root.ancestors.is_empty() && !root.ancestor_has(1, 10));
let mut branches: Vec<heme_walk::DirJob> = Vec::new();
for k in 0..6u64 {
let mut bj: heme_walk::DirJob = heme_walk::DirJob::child(&root, (k + 1) as u32, k as u32, b"branch", 1, 0, true);
heme_walk::DirJob::push_ancestor(&mut bj, 1, 10);
branches.push(bj);
}
assert_eq!(branches.len() as u64, 6);
// A fresh worker owns ONE branch (no WorkerScratch, no ticket table) after a steal.
let mine = &branches[4];
assert!(mine.depth == 1 && mine.ancestor_has(1, 10));
assert!(!mine.ancestor_has(1, 11) && !mine.ancestor_has(2, 10));
// Its own child is published again: the chain now names the root and branch 4, so the worker
// that steals the child rejects a bind mount of EITHER, although it walked neither.
let mut gc: heme_walk::DirJob = heme_walk::DirJob::child(mine, 42, 0, b"loop", 1, 0, true);
heme_walk::DirJob::push_ancestor(&mut gc, 1, 11);
assert_eq!(gc.depth, 2);
assert!(gc.ancestor_has(1, 10) && gc.ancestor_has(1, 11));
// The same pair at another dev, and a sibling's identity, are not ancestors: no false cycle.
assert!(!gc.ancestor_has(2, 10) && !gc.ancestor_has(1, 12));
// A wide, deep tree still scans cleanly with four workers: the richer chain must never excuse
// an entry that merely shares a sibling's identity.
{
let _layer_117 = rt::tasks::deterministic();
let _layer_118 = rt::sys::SystemEnv::provide();
let _layer_119 = rt::sys::SystemFs::provide();

let root_dir: Str = fresh_dir("ancestor-multiworker")?;
let end_115__ = 'defer_115: {
for b in 0..6u64 {
match rt::sys::fs::make_dir_all(&rt::text(&[&root_dir, &"/b", &b, &"/x/y"])) { Ok(v) => v, Err(e) => break 'defer_115 Err(e.into()) };
match write_n(&rt::text(&[&root_dir, &"/b", &b, &"/x/y/f.bin"]), 512 + b) { Ok(v) => v, Err(e) => break 'defer_115 Err(e.into()) };
}
let mut opts: ScanOpts = ScanOpts::default();
opts.threads = 4;
let (mut t, mut sc) = scan_at(&root_dir, opts);
sc.scan_all(&mut t);
assert!(t.error_count == 0 && t.excluded_count == 0);
assert!(t.file_count == 6 && t.dir_count == 19);
Ok(())
};
let _ = rt::os::remove_all(&root_dir);
end_115__
}
});
}

#[test]
fn t_247_take_seed_batch_keeps_the_pending_stack_s_exact_lifo_order() {
rt::testing::check(|| {
// 130 pending dirs, one step's worth plus two: the batch must be the newest 128 in their own
// stack order, so `StealShared.new`'s pop yields 129, 128, ... — the order one worker would
// take them. Popping straight into a batch instead yields 2, 3, ... and reorders nested
// tickets, which is the bug this pins.
let mut pending: Vec<heme_walk::DirJob> = Vec::new();
for k in 0..130u64 {
let mut j: heme_walk::DirJob = heme_walk::DirJob::root("d", 1, 0, false);
j.ticket = k as u32;
pending.push(j);
}
let mut batch: Vec<heme_walk::DirJob> = take_seed_batch(&mut pending);
assert!(batch.len() as u64 == SCAN_STEP_SEEDS && pending.len() == 2);
for i in 0..batch.len() as u64 {
assert_eq!(batch[i as usize].ticket, (i + 2) as u32);
}
assert!(pending[0].ticket == 0 && pending[1].ticket == 1);
let mut order: Vec<u32> = Vec::new();
while !batch.is_empty() {
let j: heme_walk::DirJob = match batch.pop().ok_or(NotFound {}) { Ok(v) => v, Err(NotFound {  }) => break, };
order.push(j.ticket);
}
assert_eq!(order.len() as u64, SCAN_STEP_SEEDS);
for i in 0..order.len() as u64 {
assert_eq!(order[i as usize], (129 - i) as u32);
}
Ok(())
});
}

pub(crate) fn mk_sum_dir_node(parent_ticket: u32, entry_ord: u32, depth: u32, names: &mut NameSlab, label: &str) -> SumDir {
let (off, len) = if !label.is_empty() {
names.push_str(label)
} else {
(NameOff { raw: 0 }, 0)
};
SumDir { parent_ticket, entry_ord, depth, hl_stamp: 0, only_child_ticket: 0, dsize: 0, asize: 0, items: 0, name_off: off, name_len: len, present: true }
}

pub(crate) fn merged_top_rel_paths(limit: u64, apparent: bool, dir_labels: &Vec<Str>, tickets: &Vec<u32>, feed_order: &Vec<u64>) -> Vec<Str> {
let mut dir_names: NameSlab = NameSlab::new();
let mut max_tk: u64 = 0;
for i in 0..tickets.len() as u64 {
let t: u64 = tickets[i as usize] as u64;
if t > max_tk {
max_tk = t;
}
}
// SAFETY: `SumDir` has only numbers and `bool`s, and all of them are zero.
let mut dirs: Vec<SumDir> = unsafe { rt::zeroed(SumDir { parent_ticket: 0, entry_ord: 0, depth: 0, hl_stamp: 0, only_child_ticket: 0, dsize: 0, asize: 0, items: 0, name_off: NameOff { raw: 0 }, name_len: 0, present: false }, (max_tk + 1) as usize) };
dirs[0] = mk_sum_dir_node(0, 0, 0, &mut dir_names, "");
let root_job: heme_walk::DirJob = heme_walk::DirJob::root("/scan", 1, 0, false);
let mut ro: ReportOpts = ReportOpts::default();
ro.apparent = apparent;
ro.top = Some(limit);
let mut sink: SummarySink = mk_test_summary_sink(ro);
let own: RawDirMeta = RawDirMeta { own_dsize: 0, own_asize: 0, mtime: 0, dev: 1, ino: 0, read_err: false, errno_code: 0, flags_extra: 0, has_own: false };
let entry: RawEntry = RawEntry { name_off: 0, name_len: 0, kind: EntryKind::File, exclude: ExcludeKind::None, dsize: 4096, asize: 4096, dev: 1, ino: 10, nlink: 1, mtime: 0, read_err: false, flags_extra: 0, child_ticket: 0, errno_code: 0 };
for i in 0..dir_labels.len() as u64 {
let tk: u32 = tickets[i as usize];
dirs[tk as u64 as usize] = mk_sum_dir_node(0, i as u32, 1, &mut dir_names, &dir_labels[i as usize].clone());
}
for fi in 0..feed_order.len() as u64 {
let idx: u64 = feed_order[fi as usize];
let lbl: Str = dir_labels[idx as usize].clone();
let job: heme_walk::DirJob = heme_walk::DirJob::child(&root_job, tickets[idx as usize], 0, lbl.as_bytes(), 1, 0, false);
sink.begin_dir(&job, own);
let _ = sink.on_entry(&job, 0, b"same.bin", true, entry);
sink.end_dir(&job, 0, 0);
}
let mut merged: Vec<SumTopFile> = Vec::new();
let mut mslab: NameSlab = NameSlab::new();
for i in 0..sink.top_files.len() as u64 {
let wf: SumTopFile = sink.top_files[i as usize];
let fo: u64 = wf.name_off.raw as u64;
let leaf = &sink.file_names.bytes[fo as usize..(fo + wf.name_len as u64) as usize];
consider_merged_top_file(&dirs, &dir_names, &mut merged, &mut mslab, limit, apparent, wf.parent_ticket, wf.entry_ord, wf.depth, wf.kind, wf.dsize, wf.asize, leaf);
}
let mut out: Vec<Str> = Vec::new();
for i in 0..merged.len() as u64 {
let f: SumTopFile = merged[i as usize];
let mut pb: Bytes = Bytes::new();
push_sum_rel_path(&dirs, &dir_names, f.parent_ticket, &mut pb);
rt::push_byte(&mut pb, b'/');
mslab.push_into(f.name_off, f.name_len, &mut pb);
out.push(bytes_to_str_lossy(&pb, 0, pb.len() as u64));
}
out
}

#[test]
fn worker_top_k_breaks_equal_size_leaf_ties_by_relative_path_regardless_of_parent_ticket() {
rt::testing::check(|| {
let labels: Vec<Str> = vec![Str::lit("alpha"), Str::lit("beta"), Str::lit("gamma"), Str::lit("delta"), Str::lit("epsilon")];
let asc_tk: Vec<u32> = vec![1, 2, 3, 4, 5];
let rev_tk: Vec<u32> = vec![5, 4, 3, 2, 1];
let mix_tk: Vec<u32> = vec![99, 42, 1, 17, 3];
let asc_ord: Vec<u64> = vec![0, 1, 2, 3, 4];
let rev_ord: Vec<u64> = vec![4, 3, 2, 1, 0];
let mix_ord: Vec<u64> = vec![2, 4, 3, 1, 0];
for &apparent in [true, false].iter() {
let r1: Vec<Str> = merged_top_rel_paths(2, apparent, &labels, &asc_tk, &asc_ord);
let r2: Vec<Str> = merged_top_rel_paths(2, apparent, &labels, &rev_tk, &rev_ord);
let r3: Vec<Str> = merged_top_rel_paths(2, apparent, &labels, &mix_tk, &mix_ord);
assert!(r1 == vec![Str::lit("alpha/same.bin"), Str::lit("beta/same.bin")]);
assert!(r2 == r1);
assert!(r3 == r1);
let one: Vec<Str> = merged_top_rel_paths(1, apparent, &labels, &rev_tk, &rev_ord);
assert!(one == vec![Str::lit("alpha/same.bin")]);
let zero: Vec<Str> = merged_top_rel_paths(0, apparent, &labels, &rev_tk, &rev_ord);
assert_eq!(zero.len() as u64, 0);
}
// Direct limit=0 safety on both helpers.
let z_dirs: Vec<SumDir> = Vec::new();
let mut z_top: Vec<SumTopFile> = Vec::new();
let mut z_slab: NameSlab = NameSlab::new();
let mut z_rels: TopRelPaths = TopRelPaths::new();
consider_worker_top_file(&mut z_top, &mut z_slab, &mut z_rels, 0, true, 1, 0, 1, EntryKind::File, 100, 100, b"a", b"x.bin");
consider_merged_top_file(&z_dirs, &NameSlab::new(), &mut z_top, &mut z_slab, 0, true, 1, 0, 1, EntryKind::File, 100, 100, b"x.bin");
assert!(z_top.is_empty() && z_slab.bytes.is_empty() && z_rels.spans.is_empty());
// Nested and root-vs-subdir ties match push_sum_rel_path when nested winner has a higher ticket.
let mut top: Vec<SumTopFile> = Vec::new();
let mut slab: NameSlab = NameSlab::new();
let mut rels: TopRelPaths = TopRelPaths::new();
consider_worker_top_file(&mut top, &mut slab, &mut rels, 2, true, 1, 0, 2, EntryKind::File, 512, 512, b"b/x", b"dup.dat");
consider_worker_top_file(&mut top, &mut slab, &mut rels, 2, true, 2, 0, 2, EntryKind::File, 512, 512, b"a/z", b"dup.dat");
consider_worker_top_file(&mut top, &mut slab, &mut rels, 2, true, 3, 0, 2, EntryKind::File, 512, 512, b"a/y", b"dup.dat");
consider_worker_top_file(&mut top, &mut slab, &mut rels, 2, true, 4, 0, 1, EntryKind::File, 512, 512, b"", b"dup.dat");
assert!(top.len() == 2 && top[0].parent_ticket == 4 && top[1].parent_ticket == 3);
// Large equal (size, leaf) tie stays strictly bounded and picks the smallest relative paths
// even when they carry the highest tickets and arrive last.
let mut big_top: Vec<SumTopFile> = Vec::new();
let mut big_slab: NameSlab = NameSlab::new();
let mut big_rels: TopRelPaths = TopRelPaths::new();
for step in 0..500u64 {
let rank: u64 = 499 - step;
let tk: u32 = (step + 1) as u32;
let mut p: Bytes = Bytes::new();
rt::push_bytes(&mut p, "d/".as_bytes());
rt::push_byte(&mut p, (48 + (rank / 100)) as u8);
rt::push_byte(&mut p, (48 + ((rank / 10) % 10)) as u8);
rt::push_byte(&mut p, (48 + (rank % 10)) as u8);
rt::push_bytes(&mut p, "_pad_segment_for_compaction_check".as_bytes());
consider_worker_top_file(&mut big_top, &mut big_slab, &mut big_rels, 4, true, tk, 0, 2, EntryKind::File, 4096, 4096, &p, b"tie.bin");
}
assert!(big_top.len() == 4 && big_rels.spans.len() == 4);
assert!(big_slab.bytes.len() <= 1024 && big_rels.bytes.len() <= 1024);
assert!(big_top[0].parent_ticket == 500 && big_top[1].parent_ticket == 499);
assert!(big_top[2].parent_ticket == 498 && big_top[3].parent_ticket == 497);
// Long relative paths exceeding limit * 256 trigger compaction and stay bounded.
let mut long_top: Vec<SumTopFile> = Vec::new();
let mut long_slab: NameSlab = NameSlab::new();
let mut long_rels: TopRelPaths = TopRelPaths::new();
for step in 0..80u64 {
let rank: u64 = 79 - step;
let mut lp: Bytes = Bytes::new();
rt::push_byte(&mut lp, (48 + (rank / 10)) as u8);
rt::push_byte(&mut lp, (48 + (rank % 10)) as u8);
for _ in 0..60u64 {
rt::push_bytes(&mut lp, "/segment12".as_bytes());
}
consider_worker_top_file(&mut long_top, &mut long_slab, &mut long_rels, 2, true, (step + 1) as u32, 0, 61, EntryKind::File, 64, 64, &lp, b"t.bin");
}
assert!(long_top.len() == 2 && long_top[0].parent_ticket == 80 && long_top[1].parent_ticket == 79);
assert!((long_rels.bytes.len() as u64) <= 2 * (2 * 602) + 602);
// Two workers with a shared top-2 cutoff tie and inverted parent_ticket assignment still
// merge to the lexicographically smallest relative paths alongside a strictly larger file.
let mut w0_top: Vec<SumTopFile> = Vec::new();
let mut w0_slab: NameSlab = NameSlab::new();
let mut w0_rels: TopRelPaths = TopRelPaths::new();
consider_worker_top_file(&mut w0_top, &mut w0_slab, &mut w0_rels, 2, true, 1, 0, 1, EntryKind::File, 100, 100, b"z", b"same.bin");
consider_worker_top_file(&mut w0_top, &mut w0_slab, &mut w0_rels, 2, true, 2, 0, 1, EntryKind::File, 100, 100, b"m", b"same.bin");
consider_worker_top_file(&mut w0_top, &mut w0_slab, &mut w0_rels, 2, true, 5, 0, 1, EntryKind::File, 100, 100, b"a", b"same.bin");
let mut w1_top: Vec<SumTopFile> = Vec::new();
let mut w1_slab: NameSlab = NameSlab::new();
let mut w1_rels: TopRelPaths = TopRelPaths::new();
consider_worker_top_file(&mut w1_top, &mut w1_slab, &mut w1_rels, 2, true, 3, 0, 1, EntryKind::File, 999, 999, b"top", b"huge.bin");
consider_worker_top_file(&mut w1_top, &mut w1_slab, &mut w1_rels, 2, true, 4, 0, 1, EntryKind::File, 100, 100, b"b", b"same.bin");
let mut dnames: NameSlab = NameSlab::new();
let ddirs: Vec<SumDir> = vec![mk_sum_dir_node(0, 0, 0, &mut dnames, ""), mk_sum_dir_node(0, 0, 1, &mut dnames, "z"), mk_sum_dir_node(0, 1, 1, &mut dnames, "m"), mk_sum_dir_node(0, 2, 1, &mut dnames, "top"), mk_sum_dir_node(0, 3, 1, &mut dnames, "b"), mk_sum_dir_node(0, 4, 1, &mut dnames, "a")];
let mut mtop: Vec<SumTopFile> = Vec::new();
let mut mslab: NameSlab = NameSlab::new();
for i in 0..w0_top.len() as u64 {
let f: SumTopFile = w0_top[i as usize];
let fo: u64 = f.name_off.raw as u64;
consider_merged_top_file(&ddirs, &dnames, &mut mtop, &mut mslab, 2, true, f.parent_ticket, f.entry_ord, f.depth, f.kind, f.dsize, f.asize, &w0_slab.bytes[fo as usize..(fo + f.name_len as u64) as usize]);
}
for i in 0..w1_top.len() as u64 {
let f: SumTopFile = w1_top[i as usize];
let fo: u64 = f.name_off.raw as u64;
consider_merged_top_file(&ddirs, &dnames, &mut mtop, &mut mslab, 2, true, f.parent_ticket, f.entry_ord, f.depth, f.kind, f.dsize, f.asize, &w1_slab.bytes[fo as usize..(fo + f.name_len as u64) as usize]);
}
assert!(mtop.len() == 2 && mtop[0].parent_ticket == 3 && mtop[1].parent_ticket == 5);
Ok(())
});
}

pub(crate) fn run_farm_pipe_once(root: &str, farm: u64) -> Result<(u64, u64, u64, Bytes), Errno> {
let dir: DirFd = rt::DirFd::open_dir_nofollow(root)?;
let mut dir_scope = Scoped::new(dir, rt::DirFd::close_quiet);
let dir = &mut *dir_scope;
let rdev: u64 = rt::sys::stat_dev(dir.fstatat(".", STAT_FLAGS)?);
let mut opts: ScanOpts = ScanOpts::default();
opts.stat_workers = farm;
let mut ws: WorkerScratch = WorkerScratch::new();
let mut sink: TreeSink = TreeSink::new(&opts.clone_opts());
let rjob: heme_walk::DirJob = heme_walk::DirJob::root(root, rdev, 0, false);
sink.begin_dir(&rjob, zero_own(rdev));
let mut cur: DirCursor = rt::DirCursor::new();
let mut bounds: Vec<u64> = Vec::new();
let mut entry_ord: u32 = 0;
let mut dir_files: u64 = 0;
let mut dir_bytes: u64 = 0;
if cur.read_chunk(dir, &mut ws.dent_buf, FARM_BYTES)? {
if !farm_slices(&ws.dent_buf, cur.chunk_bytes(), farm, &mut bounds) {
return Err(Errno { code: libc::EINVAL });
}
farm_pipe_dir::<TreeSink>(&opts, false, dir, &rjob, rdev, rdev, false, farm, &mut cur, &mut bounds, &mut entry_ord, &mut dir_files, &mut dir_bytes, &mut ws, &mut sink)?;
}
sink.end_dir(&rjob, 0, 0);
let nent: u64 = sink.entries.len() as u64;
for i in 0..nent {
let u: RawEntry = unpack_entry(sink.entries[i as usize], &sink.extras);
if u.asize != 2 {
return Err(Errno { code: libc::EIO });
}
}
Ok((dir_files, dir_bytes, nent, sink.names))
}

#[test]
fn farm_pipe_dir_handles_inline_forks_without_deadlock_and_bounds_outstanding_window() {
rt::testing::check(|| {
if !cfg!(target_os = "linux") {
return Ok(());
}
let root: Str = {
let _layer_136 = rt::sys::SystemEnv::provide();
let _layer_137 = rt::sys::SystemFs::provide();

fresh_dir("farm-pipe-inline")?
};
let end_138__ = 'defer_138: {
let pad: Str = Str::lit("abcdefghijklmnopqrstuvwxyz0123456789abcdefghijklmnopqrstuvwxyz0123456789abcdefghijklmnopqrstuvwxyz");
let nfiles: u64 = 1600;
{
let _layer_140 = rt::sys::SystemFs::provide();

for i in 0..nfiles {
match rt::sys::write_text(&rt::text(&[&root, &"/f_", &i, &"_", &pad]), "xy") { Ok(v) => v, Err(e) => break 'defer_138 Err(e.into()) };
}
}
let (f_ref, b_ref, n_ref, names_ref) = {
let _layer_141 = rt::tasks::deterministic();

match run_farm_pipe_once(&root, 4) { Ok(v) => v, Err(e) => break 'defer_138 Err(e.into()) }
};
assert!(f_ref == nfiles && n_ref == nfiles);
let (f_blk, b_blk, n_blk, names_blk) = rt::tasks::scope(|scope_142__| {
let t: rt::tasks::Task<'_, Result<Result<(u64, u64, u64, Bytes), i32>, std::convert::Infallible>> = {
let root = &root;
scope_142__.fork(move || -> Result<_, std::convert::Infallible> {
let res: Result<(u64, u64, u64, Bytes), i32> = match 'try_143: {
Ok(Ok(match run_farm_pipe_once(root, 8) { Ok(v) => v, Err(e) => break 'try_143 Err(e) }))
} { Ok(v) => v, Err(Errno { code }) => Err(code), };
Ok(res)
})
};
match t.join() {
Ok(inner) => match inner {
Ok(v) => v,
Err(_) => {
assert!(false);
(0u64, 0u64, 0u64, Bytes::new())
},
},
Err(_) => {
assert!(false);
(0u64, 0u64, 0u64, Bytes::new())
},
}
});
assert!(f_blk == f_ref && b_blk == b_ref && n_blk == n_ref && &names_blk == &names_ref);
let (f_pool, b_pool, n_pool, names_pool) = match run_farm_pipe_once(&root, 4) { Ok(v) => v, Err(e) => break 'defer_138 Err(e.into()) };
assert!(f_pool == f_ref && b_pool == b_ref && n_pool == n_ref && &names_pool == &names_ref);
// Permit window invariant: holding seq 0 (stalled worker) prevents issuing past max_flight = 4.
{
let dir: DirFd = match rt::DirFd::open_dir_nofollow(&root) { Ok(v) => v, Err(e) => break 'defer_138 Err(e.into()) };
let mut dir_scope = Scoped::new(dir, rt::DirFd::close_quiet);
let dir = &mut *dir_scope;
let mut cur: DirCursor = rt::DirCursor::new();
let mut buf: Bytes = Bytes::new();
assert!((match cur.read_chunk(dir, &mut buf, FARM_BYTES) { Ok(v) => v, Err(e) => break 'defer_138 Err(e.into()) }));
let mut bounds: Vec<u64> = Vec::new();
assert!(farm_slices(&buf, cur.chunk_bytes(), 8, &mut bounds) && bounds.len() > 5);
let state: Mutex<FarmPullState> = rt::Mutex::new(FarmPullState { cur, rbuf: buf, bounds, bidx: 0, issue_seq: 0, want: 8, req_cap: FARM_BYTES, done: false, err_code: 0 });
let max_flight: u64 = 4;
let permits: Channel<u8> = rt::Channel::<u8>::new(max_flight);
for _k in 0..max_flight {
let _ = permits.send(0);
}
assert!(matches!(permits.try_recv(), Ok(_)));
assert!(matches!(farm_pull_next(&state, dir), Some(_)));
let mut pulled: u64 = 1;
while matches!(permits.try_recv(), Ok(_)) {
if matches!(farm_pull_next(&state, dir), Some(_)) {
pulled += 1;
} else {
break;
}
}
let (issued_stall, done_stall): (u64, bool) = rt::sure(state.with(|st: &mut FarmPullState| -> Result<_, std::convert::Infallible> { Ok((st.issue_seq, st.done)) }));
assert!(pulled == max_flight && issued_stall == max_flight && !done_stall);
let _ = permits.try_send(0);
assert!(matches!(permits.try_recv(), Ok(_)) && matches!(farm_pull_next(&state, dir), Some(_)));
let _ = rt::Channel::<u8>::into_vec(permits);
let _ = rt::Mutex::<FarmPullState>::into_inner(state);
Ok(())
}
};
{
let _layer_146 = rt::sys::SystemFs::provide();

let _ = rt::os::remove_all(&root);
}
end_138__
});
}
