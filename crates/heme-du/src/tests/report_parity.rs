//! `apps/bdu/report_parity_tests.blood`.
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
use crate::tests_sum_fast::*;

#[test]
fn single_child_dirs_keep_their_own_d_flat_json_paths_rows_gnu_du_parity() {
rt::testing::check(|| {
{
let _layer_5 = rt::tasks::deterministic();
let _layer_6 = rt::sys::SystemEnv::provide();
let _layer_7 = rt::sys::SystemFs::provide();
let _layer_8 = rt::sys::SystemProcess::provide();

let root: Str = fresh_dir("du-parity-only")?;
let end_1__ = 'defer_1: {
match rt::sys::fs::make_dir_all(&rt::text(&[&root, &"/only/child"])) { Ok(v) => v, Err(e) => break 'defer_1 Err(e.into()) };
match rt::sys::fs::make_dir_all(&rt::text(&[&root, &"/sibling"])) { Ok(v) => v, Err(e) => break 'defer_1 Err(e.into()) };
match write_n(&rt::text(&[&root, &"/only/child/f"]), 12288) { Ok(v) => v, Err(e) => break 'defer_1 Err(e.into()) };
match write_n(&rt::text(&[&root, &"/sibling/g"]), 4096) { Ok(v) => v, Err(e) => break 'defer_1 Err(e.into()) };
let (mut t, mut sc) = scan_at(&root, ScanOpts::default());
sc.scan_all(&mut t);
let mut only_id: NodeId = ROOT_ID;
let mut sibling_id: NodeId = ROOT_ID;
for i in 0..t.children.len() as u64 {
let id: NodeId = t.children[i as usize];
if t.name_of(id) == "only" {
only_id = id;
} else if t.name_of(id) == "sibling" {
sibling_id = id;
}
}
assert!(only_id != ROOT_ID && sibling_id != ROOT_ID);
let odm: DirMeta = t.dirs[t.nodes[only_id.raw as u64 as usize].aux as u64 as usize];
let child_id: NodeId = t.children[odm.child_start as u64 as usize];
let only_sz: u64 = t.nodes[only_id.raw as u64 as usize].dsize;
let child_sz: u64 = t.nodes[child_id.raw as u64 as usize].dsize;
assert!(only_sz >= child_sz);
// `-d 2`: both the parent and its only child keep their own rows and their own bytes.
let mut ro: ReportOpts = ReportOpts::default();
ro.max_depth = Some(2);
ro.top = Some(20);
ro.scan_ms = 0;
let dv: Vec<ReportRow> = collect_top_rows_mode(&t, ro, RowFilter::Dirs, Some(20), true);
assert_eq!(dv.len() as u64, 3);
let mut saw_only: bool = false;
let mut saw_child: bool = false;
for i in 0..dv.len() as u64 {
let r: ReportRow = dv[i as usize];
if r.handle == EntryHandle::Entry(only_id.raw) {
saw_only = true;
assert_eq!(r.dsize, only_sz);
}
if r.handle == EntryHandle::Entry(child_id.raw) {
saw_child = true;
assert_eq!(r.dsize, child_sz);
}
}
assert!(saw_only && saw_child);
let mut rep: SummaryReport = unwrap_sum(scan_summary_str(&root, ScanOpts::default(), ro));
rep.scan_ms = 0;
let mut h1: Bytes = Bytes::new();
let mut h2: Bytes = Bytes::new();
render_human(&t, ro, &mut h1);
render_human_summary(&rep, ro, &mut h2);
let htxt: Str = match bytes_str(&h1) { Ok(v) => v, Err(e) => break 'defer_1 Err(e.into()) };
assert_eq!(&*htxt, &*(match bytes_str(&h2) { Ok(v) => v, Err(e) => break 'defer_1 Err(e.into()) }));
assert!(htxt.contains(&*rt::text(&[&root, &"/only/ ("])) && htxt.contains(&*rt::text(&[&root, &"/only/child/ ("])));
// `--flat` is a flat listing too: parent and child both appear.
let mut rf: ReportOpts = ro;
rf.flat = true;
let mut f1: Bytes = Bytes::new();
let mut f2: Bytes = Bytes::new();
render_human(&t, rf, &mut f1);
render_human_summary(&rep, rf, &mut f2);
let ftxt: Str = match bytes_str(&f1) { Ok(v) => v, Err(e) => break 'defer_1 Err(e.into()) };
assert!(ftxt == (match bytes_str(&f2) { Ok(v) => v, Err(e) => break 'defer_1 Err(e.into()) }) && ftxt.contains("Top entries:"));
assert!(ftxt.contains(&*rt::text(&[&root, &"/only/ ("])) && ftxt.contains(&*rt::text(&[&root, &"/only/child/ ("])));
// `--json` must carry both dirs with their own disk bytes.
let mut j1: Bytes = Bytes::new();
let mut j2: Bytes = Bytes::new();
render_json(&t, ro, &mut j1);
render_json_summary(&rep, ro, &mut j2);
let jtxt: Str = match bytes_str(&j1) { Ok(v) => v, Err(e) => break 'defer_1 Err(e.into()) };
assert_eq!(&*jtxt, &*(match bytes_str(&j2) { Ok(v) => v, Err(e) => break 'defer_1 Err(e.into()) }));
assert!(jtxt.contains(&*rt::text(&[&"\"path\":\"", &root, &"/only\""])) && jtxt.contains(&*rt::text(&[&"\"path\":\"", &root, &"/only/child\""])));
assert!(jtxt.contains(&*rt::text(&[&"\"disk_bytes\":", &child_sz])));
// `--paths-only` must list the parent path as well.
let mut rp: ReportOpts = ro;
rp.paths_only = true;
let mut rp_rep: SummaryReport = unwrap_sum(scan_summary_str(&root, ScanOpts::default(), rp));
rp_rep.scan_ms = 0;
let mut p1: Bytes = Bytes::new();
let mut p2: Bytes = Bytes::new();
render_paths(&t, rp, &mut p1);
render_paths_summary(&rp_rep, rp, &mut p2);
let ptxt: Str = match bytes_str(&p1) { Ok(v) => v, Err(e) => break 'defer_1 Err(e.into()) };
assert_eq!(&*ptxt, &*(match bytes_str(&p2) { Ok(v) => v, Err(e) => break 'defer_1 Err(e.into()) }));
assert!(ptxt.contains(&*rt::text(&[&root, &"/only\n"])) && ptxt.contains(&*rt::text(&[&root, &"/only/child\n"])));
// The ranked interactive summary keeps folding the chain (deepest useful dir wins), and
// the surviving row must describe exactly the path it prints: the child's own bytes/items.
let mut rd: ReportOpts = ReportOpts::default();
rd.top = Some(20);
rd.scan_ms = 0;
let df: Vec<ReportRow> = collect_top_rows(&t, rd, RowFilter::Dirs, Some(20));
let mut folded_outer: bool = false;
let mut folded_child: bool = false;
for i in 0..df.len() as u64 {
let r: ReportRow = df[i as usize];
if r.handle == EntryHandle::Entry(only_id.raw) {
folded_outer = true;
}
if r.handle == EntryHandle::Entry(child_id.raw) {
folded_child = r.dsize == child_sz && r.items == t.items_of(child_id);
}
}
assert!(!folded_outer && folded_child);
Ok(())
};
let _ = rt::os::remove_all(&root);
end_1__
}
});
}

#[test]
fn long_single_child_chain_keeps_every_d_row_at_its_own_size_gnu_du_parity() {
rt::testing::check(|| {
{
let _layer_11 = rt::tasks::deterministic();
let _layer_12 = rt::sys::SystemEnv::provide();
let _layer_13 = rt::sys::SystemFs::provide();
let _layer_14 = rt::sys::SystemProcess::provide();

let root: Str = fresh_dir("du-parity-chain")?;
let end_9__ = 'defer_9: {
match rt::sys::fs::make_dir_all(&rt::text(&[&root, &"/a/b/c/d"])) { Ok(v) => v, Err(e) => break 'defer_9 Err(e.into()) };
match write_n(&rt::text(&[&root, &"/a/b/c/d/big.bin"]), 102400) { Ok(v) => v, Err(e) => break 'defer_9 Err(e.into()) };
let (mut t, mut sc) = scan_at(&root, ScanOpts::default());
sc.scan_all(&mut t);
// root/a (1), root/a/b (2), root/a/b/c (3), root/a/b/c/d (4)
let a_id: NodeId = t.children[0];
let adm: DirMeta = t.dirs[t.nodes[a_id.raw as u64 as usize].aux as u64 as usize];
let b_id: NodeId = t.children[adm.child_start as u64 as usize];
let bdm: DirMeta = t.dirs[t.nodes[b_id.raw as u64 as usize].aux as u64 as usize];
let c_id: NodeId = t.children[bdm.child_start as u64 as usize];
let mut ro: ReportOpts = ReportOpts::default();
ro.max_depth = Some(3);
ro.top = Some(10);
ro.scan_ms = 0;
let dv: Vec<ReportRow> = collect_top_rows_mode(&t, ro, RowFilter::Dirs, Some(10), true);
assert_eq!(dv.len() as u64, 3);
let mut a_hit: bool = false;
let mut b_hit: bool = false;
let mut c_hit: bool = false;
for i in 0..dv.len() as u64 {
let r: ReportRow = dv[i as usize];
if r.handle == EntryHandle::Entry(a_id.raw) {
a_hit = true;
assert_eq!(r.dsize, t.nodes[a_id.raw as u64 as usize].dsize);
}
if r.handle == EntryHandle::Entry(b_id.raw) {
b_hit = true;
assert_eq!(r.dsize, t.nodes[b_id.raw as u64 as usize].dsize);
}
if r.handle == EntryHandle::Entry(c_id.raw) {
c_hit = true;
assert_eq!(r.dsize, t.nodes[c_id.raw as u64 as usize].dsize);
}
}
assert!(a_hit && b_hit && c_hit);
let mut rep: SummaryReport = unwrap_sum(scan_summary_str(&root, ScanOpts::default(), ro));
rep.scan_ms = 0;
let mut j1: Bytes = Bytes::new();
let mut j2: Bytes = Bytes::new();
render_json(&t, ro, &mut j1);
render_json_summary(&rep, ro, &mut j2);
assert_eq!(&*(match bytes_str(&j1) { Ok(v) => v, Err(e) => break 'defer_9 Err(e.into()) }), &*(match bytes_str(&j2) { Ok(v) => v, Err(e) => break 'defer_9 Err(e.into()) }));
let jtxt: Str = match bytes_str(&j1) { Ok(v) => v, Err(e) => break 'defer_9 Err(e.into()) };
assert!(jtxt.contains(&*rt::text(&[&"\"path\":\"", &root, &"/a\""])) && jtxt.contains(&*rt::text(&[&"\"path\":\"", &root, &"/a/b\""])) && jtxt.contains(&*rt::text(&[&"\"path\":\"", &root, &"/a/b/c\""])));
// -d 1 stays valid: only `a`, and it keeps `a`'s own recursive total (never its parent's).
let mut r1: ReportOpts = ReportOpts::default();
r1.max_depth = Some(1);
r1.top = Some(10);
r1.scan_ms = 0;
let d1: Vec<ReportRow> = collect_top_rows_mode(&t, r1, RowFilter::Dirs, Some(10), true);
assert!(d1.len() == 1 && d1[0].handle == EntryHandle::Entry(a_id.raw) && d1[0].dsize == t.nodes[a_id.raw as u64 as usize].dsize);
Ok(())
};
let _ = rt::os::remove_all(&root);
end_9__
}
});
}

#[test]
fn tree_keeps_every_level_it_reaches_and_honors_explicit_d_fail_first() {
rt::testing::check(|| {
{
let _layer_16 = rt::tasks::deterministic();
let _layer_17 = rt::sys::SystemEnv::provide();
let _layer_18 = rt::sys::SystemFs::provide();
let _layer_19 = rt::sys::SystemProcess::provide();

let root: Str = fresh_dir("bdu-tree-depth")?;
let end_15__ = 'defer_15: {
match rt::sys::fs::make_dir_all(&rt::text(&[&root, &"/l1/l2/l3/l4/l5"])) { Ok(v) => v, Err(e) => break 'defer_15 Err(e.into()) };
match write_n(&rt::text(&[&root, &"/l1/l2/l3/l4/l5/deep.bin"]), 8192) { Ok(v) => v, Err(e) => break 'defer_15 Err(e.into()) };
let (mut t, mut sc) = scan_at(&root, ScanOpts::default());
sc.scan_all(&mut t);
let mut ro: ReportOpts = ReportOpts::default();
ro.tree_view = true;
ro.scan_ms = 0;
let mut full: Bytes = Bytes::new();
render_human(&t, ro, &mut full);
let ftxt: Str = match bytes_str(&full) { Ok(v) => v, Err(e) => break 'defer_15 Err(e.into()) };
assert!(ftxt.contains("deep.bin"));
assert!(ftxt.contains("]            l5/"));
let mut rd: ReportOpts = ro;
rd.max_depth = Some(2);
let mut cut: Bytes = Bytes::new();
render_human(&t, rd, &mut cut);
let ctxt: Str = match bytes_str(&cut) { Ok(v) => v, Err(e) => break 'defer_15 Err(e.into()) };
assert!(ctxt.contains("l2/") && !ctxt.contains("l3/") && !ctxt.contains("deep.bin"));
Ok(())
};
let _ = rt::os::remove_all(&root);
end_15__
}
});
}

#[test]
fn json_by_ext_applies_min_bytes_like_the_human_breakdown_fail_first() {
rt::testing::check(|| {
{
let _layer_21 = rt::tasks::deterministic();
let _layer_22 = rt::sys::SystemEnv::provide();
let _layer_23 = rt::sys::SystemFs::provide();
let _layer_24 = rt::sys::SystemProcess::provide();

let root: Str = fresh_dir("bdu-json-ext-min")?;
let end_20__ = 'defer_20: {
match write_n(&rt::text(&[&root, &"/big.bin"]), 20000) { Ok(v) => v, Err(e) => break 'defer_20 Err(e.into()) };
match write_n(&rt::text(&[&root, &"/tiny.txt"]), 10) { Ok(v) => v, Err(e) => break 'defer_20 Err(e.into()) };
let (mut t, mut sc) = scan_at(&root, ScanOpts::default());
sc.scan_all(&mut t);
let mut ro: ReportOpts = ReportOpts::default();
ro.by_ext = true;
ro.apparent = true;
ro.min_bytes = 1024;
ro.scan_ms = 0;
let mut j1: Bytes = Bytes::new();
render_json(&t, ro, &mut j1);
let jtxt: Str = match bytes_str(&j1) { Ok(v) => v, Err(e) => break 'defer_20 Err(e.into()) };
assert!(jtxt.contains("\".bin\"") && !jtxt.contains("\".txt\""));
let mut rep: SummaryReport = unwrap_sum(scan_summary_str(&root, ScanOpts::default(), ro));
rep.scan_ms = 0;
let mut j2: Bytes = Bytes::new();
render_json_summary(&rep, ro, &mut j2);
assert_eq!(&*(match bytes_str(&j1) { Ok(v) => v, Err(e) => break 'defer_20 Err(e.into()) }), &*(match bytes_str(&j2) { Ok(v) => v, Err(e) => break 'defer_20 Err(e.into()) }));
assert!(jtxt.contains("\"by_ext\":[{\"ext\":\".bin\""));
Ok(())
};
let _ = rt::os::remove_all(&root);
end_20__
}
});
}

#[test]
fn hardlink_finalize_keeps_the_displaced_first_owner_for_delete_hand_off_fail_first() {
rt::testing::check(|| {
let mut t: Tree = Tree::new("/r", "/r", 1, 0, 0, 0);
let mut nr: Bytes = Bytes::new();
let mut er: Vec<RawEntry> = Vec::new();
er.push(mk_entry(&mut nr, "zz", EntryKind::Dir, 0, 0, 1, 10, 2));
er.push(mk_entry(&mut nr, "aa", EntryKind::Dir, 0, 0, 1, 11, 2));
let ds: Vec<NodeId> = apply_span_dirs(&mut t, zero_own(1), &er, &nr, ROOT_ID);
let dir_zz: NodeId = ds[0];
let dir_aa: NodeId = ds[1];
let mut nz: Bytes = Bytes::new();
let mut ez: Vec<RawEntry> = Vec::new();
ez.push(mk_entry(&mut nz, "y", EntryKind::File, 4096, 1000, 1, 500, 2));
let _ = apply_span_dirs(&mut t, zero_own(1), &ez, &nz, dir_zz);
let mut na: Bytes = Bytes::new();
let mut ea: Vec<RawEntry> = Vec::new();
ea.push(mk_entry(&mut na, "x", EntryKind::File, 4096, 1000, 1, 500, 2));
let _ = apply_span_dirs(&mut t, zero_own(1), &ea, &na, dir_aa);
let zy: NodeId = match find_child(&t, dir_zz, "y") {
Some(id) => id,
None => {
assert!(false);
ROOT_ID
},
};
let ax: NodeId = match find_child(&t, dir_aa, "x") {
Some(id) => id,
None => {
assert!(false);
ROOT_ID
},
};
t.finalize_hardlinks();
assert!(t.items_of(dir_zz) == 1 && t.items_of(dir_aa) == 1);
// zz is readdir-first, so its name is the credited file row; the shared bytes are charged to
// the siblings' LCA (the root), leaving both directories with their own block only.
assert!(t.hl.recs[t.nodes[ax.raw as u64 as usize].aux as u64 as usize].first_node == zy);
assert_eq!(t.nodes[zy.raw as u64 as usize].dsize, 4096);
assert_eq!(t.nodes[ax.raw as u64 as usize].dsize, 0);
assert_eq!(t.nodes[0].dsize, 4096);
t.tombstone_delete(zy);
// The surviving name takes the display credit and the charge moves to its own directory.
assert_eq!(t.nodes[ax.raw as u64 as usize].dsize, 4096);
assert_eq!(t.nodes[dir_aa.raw as u64 as usize].dsize, 4096);
assert_eq!(t.nodes[0].dsize, 4096);
assert!(t.items_of(dir_aa) == 1 && t.items_of(dir_zz) == 0);
Ok(())
});
}

#[test]
fn deleting_a_non_owner_hardlink_never_leaks_the_item_count_fail_first() {
rt::testing::check(|| {
let mut t: Tree = Tree::new("/r", "/r", 1, 0, 0, 0);
let mut nr: Bytes = Bytes::new();
let mut er: Vec<RawEntry> = Vec::new();
er.push(mk_entry(&mut nr, "zz", EntryKind::Dir, 0, 0, 1, 10, 2));
er.push(mk_entry(&mut nr, "aa", EntryKind::Dir, 0, 0, 1, 11, 2));
let ds: Vec<NodeId> = apply_span_dirs(&mut t, zero_own(1), &er, &nr, ROOT_ID);
let dir_zz: NodeId = ds[0];
let mut nz: Bytes = Bytes::new();
let mut ez: Vec<RawEntry> = Vec::new();
ez.push(mk_entry(&mut nz, "y", EntryKind::File, 4096, 1000, 1, 500, 2));
let _ = apply_span_dirs(&mut t, zero_own(1), &ez, &nz, dir_zz);
let mut na: Bytes = Bytes::new();
let mut ea: Vec<RawEntry> = Vec::new();
ea.push(mk_entry(&mut na, "x", EntryKind::File, 4096, 1000, 1, 500, 2));
let _ = apply_span_dirs(&mut t, zero_own(1), &ea, &na, ds[1]);
let zy: NodeId = match find_child(&t, dir_zz, "y") {
Some(id) => id,
None => {
assert!(false);
ROOT_ID
},
};
assert_eq!(t.items_of(dir_zz), 1);
t.tombstone_delete(zy);
assert_eq!(t.items_of(dir_zz), 0);
assert_eq!(t.nodes[0].dsize, 4096);
Ok(())
});
}

#[test]
fn ncdu_export_writes_the_real_hardlink_size_on_every_name_and_f_round_trips_fail_first() {
rt::testing::check(|| {
let mut t: Tree = Tree::new("/r", "/r", 1, 0, 0, 0);
let mut nr: Bytes = Bytes::new();
let mut er: Vec<RawEntry> = Vec::new();
er.push(mk_entry(&mut nr, "zz", EntryKind::Dir, 0, 0, 1, 10, 2));
er.push(mk_entry(&mut nr, "aa", EntryKind::Dir, 0, 0, 1, 11, 2));
let ds: Vec<NodeId> = apply_span_dirs(&mut t, zero_own(1), &er, &nr, ROOT_ID);
let mut nz: Bytes = Bytes::new();
let mut ez: Vec<RawEntry> = Vec::new();
ez.push(mk_entry(&mut nz, "y", EntryKind::File, 4096, 1000, 1, 500, 2));
let _ = apply_span_dirs(&mut t, zero_own(1), &ez, &nz, ds[0]);
let mut na: Bytes = Bytes::new();
let mut ea: Vec<RawEntry> = Vec::new();
ea.push(mk_entry(&mut na, "x", EntryKind::File, 4096, 1000, 1, 500, 2));
let _ = apply_span_dirs(&mut t, zero_own(1), &ea, &na, ds[1]);
t.finalize_hardlinks();
let mut out: Bytes = Bytes::new();
export_ncdu_mem(&t, 1700000000, &mut out);
assert!(bytes_str(&out)?.contains("\"name\":\"y\",\"asize\":1000,\"dsize\":4096"));
let it: Tree = import_ncdu(&out)?;
assert_eq!(it.du_bytes(false), 4096);
Ok(())
});
}

#[test]
fn multi_operand_l_scans_overlapping_roots_and_flat_walks_never_re_emit_a_paid_subtree_fail_first() {
rt::testing::check(|| {
{
let _layer_27 = rt::tasks::deterministic();
let _layer_28 = rt::sys::SystemEnv::provide();
let _layer_29 = rt::sys::SystemFs::provide();
let _layer_30 = rt::sys::SystemStdio::provide();
let _layer_31 = rt::sys::SystemProcess::provide();

let root: Str = fresh_dir("forest-overlap")?;
let end_25__ = 'defer_25: {
match rt::sys::fs::make_dir_all(&rt::text(&[&root, &"/sub/deep"])) { Ok(v) => v, Err(e) => break 'defer_25 Err(e.into()) };
match rt::sys::fs::make_dir_all(&rt::text(&[&root, &"/a"])) { Ok(v) => v, Err(e) => break 'defer_25 Err(e.into()) };
match rt::sys::fs::make_dir_all(&rt::text(&[&root, &"/b"])) { Ok(v) => v, Err(e) => break 'defer_25 Err(e.into()) };
match write_n(&rt::text(&[&root, &"/a/x"]), 100000) { Ok(v) => v, Err(e) => break 'defer_25 Err(e.into()) };
match make_hardlink(&rt::text(&[&root, &"/a/x"]), &rt::text(&[&root, &"/b/y"])) { Ok(v) => v, Err(e) => break 'defer_25 Err(e.into()) };
match write_n(&rt::text(&[&root, &"/sub/deep/z"]), 20000) { Ok(v) => v, Err(e) => break 'defer_25 Err(e.into()) };
let sub: Str = join_host_path(&root, "sub");
let base: Forest = match scan_forest(&raw_of(&vec![root.clone(), sub.clone()]), &ScanOpts::default()) { Ok(v) => v, Err(e) => break 'defer_25 Err(e.into()) };
assert_eq!(base.trees.len() as u64, 1);
let mut lo: ScanOpts = ScanOpts::default();
lo.count_links = true;
let lf: Forest = match scan_forest(&raw_of(&vec![root.clone(), sub.clone()]), &lo) { Ok(v) => v, Err(e) => break 'defer_25 Err(e.into()) };
assert_eq!(lf.trees.len() as u64, 2);
assert!(lf.trees[0].du_bytes(false) > base.trees[0].du_bytes(false));
let rev: Forest = match scan_forest(&raw_of(&vec![sub.clone(), root.clone()]), &ScanOpts::default()) { Ok(v) => v, Err(e) => break 'defer_25 Err(e.into()) };
assert_eq!(rev.trees.len() as u64, 2);
let mut rp: ReportOpts = ReportOpts::default();
rp.paths_only = true;
rp.top = Some(1000);
let mut pb: Bytes = Bytes::new();
render_forest_paths(&rev, rp, &mut pb);
let ptxt: Str = match bytes_str(&pb) { Ok(v) => v, Err(e) => break 'defer_25 Err(e.into()) };
let mut hits: u64 = 0;
let mut k: u64 = 0;
while k + 6 <= ptxt.len() as u64 {
if ptxt.as_bytes()[k as usize] == 100 && ptxt.as_bytes()[(k + 1) as usize] == 101 && ptxt.as_bytes()[(k + 2) as usize] == 101 && ptxt.as_bytes()[(k + 3) as usize] == 112 && ptxt.as_bytes()[(k + 4) as usize] == b'/' && ptxt.as_bytes()[(k + 5) as usize] == b'z' {
hits += 1;
}
k += 1;
}
assert_eq!(hits, 1);
Ok(())
};
let _ = rt::os::remove_all(&root);
end_25__
}
});
}

#[test]
fn file_operands_dedupe_across_roots_unless_l_fail_first() {
rt::testing::check(|| {
{
let _layer_33 = rt::tasks::deterministic();
let _layer_34 = rt::sys::SystemEnv::provide();
let _layer_35 = rt::sys::SystemFs::provide();
let _layer_36 = rt::sys::SystemStdio::provide();
let _layer_37 = rt::sys::SystemProcess::provide();

let root: Str = fresh_dir("file-operands")?;
let end_32__ = 'defer_32: {
match rt::sys::fs::make_dir_all(&rt::text(&[&root, &"/a"])) { Ok(v) => v, Err(e) => break 'defer_32 Err(e.into()) };
match rt::sys::fs::make_dir_all(&rt::text(&[&root, &"/b"])) { Ok(v) => v, Err(e) => break 'defer_32 Err(e.into()) };
match write_n(&rt::text(&[&root, &"/a/x"]), 100000) { Ok(v) => v, Err(e) => break 'defer_32 Err(e.into()) };
match make_hardlink(&rt::text(&[&root, &"/a/x"]), &rt::text(&[&root, &"/b/y"])) { Ok(v) => v, Err(e) => break 'defer_32 Err(e.into()) };
let x: Str = join_host_path(&root, "a");
let y: Str = join_host_path(&root, "b");
let fx: Str = join_host_path(&x, "x");
let fy: Str = join_host_path(&y, "y");
let f1: Forest = match scan_forest(&raw_of(&vec![fx.clone(), fx.clone()]), &ScanOpts::default()) { Ok(v) => v, Err(e) => break 'defer_32 Err(e.into()) };
assert_eq!(f1.trees.len() as u64, 1);
let f2: Forest = match scan_forest(&raw_of(&vec![fx.clone(), fy.clone()]), &ScanOpts::default()) { Ok(v) => v, Err(e) => break 'defer_32 Err(e.into()) };
assert_eq!(f2.trees.len() as u64, 1);
let mut ro: ReportOpts = ReportOpts::default();
ro.summarize = true;
ro.total = true;
let mut out: Bytes = Bytes::new();
render_forest_du(&f2, ro, &mut out);
assert!((match bytes_str(&out) { Ok(v) => v, Err(e) => break 'defer_32 Err(e.into()) }).contains("\ttotal\n"));
let mut lo: ScanOpts = ScanOpts::default();
lo.count_links = true;
let f3: Forest = match scan_forest(&raw_of(&vec![fx.clone(), fy.clone()]), &lo) { Ok(v) => v, Err(e) => break 'defer_32 Err(e.into()) };
assert_eq!(f3.trees.len() as u64, 2);
Ok(())
};
let _ = rt::os::remove_all(&root);
end_32__
}
});
}

#[test]
fn l_descends_inner_symlinked_dirs_once_skips_cycles_and_honors_l_fail_first() {
rt::testing::check(|| {
{
let _layer_39 = rt::tasks::deterministic();
let _layer_40 = rt::sys::SystemEnv::provide();
let _layer_41 = rt::sys::SystemFs::provide();
let _layer_42 = rt::sys::SystemStdio::provide();
let _layer_43 = rt::sys::SystemProcess::provide();

let root: Str = fresh_dir("deref-inner")?;
let end_38__ = 'defer_38: {
match rt::sys::fs::make_dir_all(&rt::text(&[&root, &"/real"])) { Ok(v) => v, Err(e) => break 'defer_38 Err(e.into()) };
match write_n(&rt::text(&[&root, &"/real/f"]), 30000) { Ok(v) => v, Err(e) => break 'defer_38 Err(e.into()) };
let link: Str = join_host_path(&root, "link");
match run_ln(&vec![Str::lit("-s"), Str::lit("real"), link.clone()]) { Ok(v) => v, Err(e) => break 'defer_38 Err(e.into()) };
match run_ln(&vec![Str::lit("-s"), Str::lit(".."), rt::text(&[&root, &"/real/up"])]) { Ok(v) => v, Err(e) => break 'defer_38 Err(e.into()) };
let mut so: ScanOpts = ScanOpts::default();
so.deref = true;
let (mut dt, mut dsc) = scan_at(&root.clone(), so);
dsc.scan_all(&mut dt);
assert_eq!(dsc.root_errno, 0);
assert!(dt.file_count == 1 && dt.dir_count == 2);
let (mut rt, mut rsc) = scan_at(&join_host_path(&root, "real"), ScanOpts::default());
rsc.scan_all(&mut rt);
assert_eq!(dt.du_bytes(false), rt.du_bytes(false) + dt.dirs[0].own_dsize);
let mut lo: ScanOpts = ScanOpts::default();
lo.deref = true;
lo.count_links = true;
let (mut lt, mut lsc) = scan_at(&root.clone(), lo);
lsc.scan_all(&mut lt);
assert_eq!(lsc.root_errno, 0);
assert_eq!(lt.file_count, 2);
assert_eq!(lt.du_bytes(false), rt.du_bytes(false) * 2 + lt.dirs[0].own_dsize);
let mut uo: ScanOpts = ScanOpts::default();
uo.deref = true;
uo.force_dt_unknown = true;
let (mut ut, mut usc) = scan_at(&root.clone(), uo);
usc.scan_all(&mut ut);
assert_eq!(usc.root_errno, 0);
assert!(ut.file_count == 1 && ut.du_bytes(false) == dt.du_bytes(false));
let mut fo: ScanOpts = ScanOpts::default();
fo.deref = true;
let fl: Forest = match scan_forest(&raw_of(&vec![link.clone(), join_host_path(&root, "real")]), &fo) { Ok(v) => v, Err(e) => break 'defer_38 Err(e.into()) };
assert_eq!(fl.trees.len() as u64, 1);
Ok(())
};
let _ = rt::os::remove_all(&root);
end_38__
}
});
}

#[test]
fn sort_name_count_ranks_every_file_in_summary_and_tree_alike_fail_first() {
rt::testing::check(|| {
{
let _layer_46 = rt::tasks::deterministic();
let _layer_47 = rt::sys::SystemEnv::provide();
let _layer_48 = rt::sys::SystemFs::provide();
let _layer_49 = rt::sys::SystemProcess::provide();

let root: Str = fresh_dir("sort-all")?;
let end_44__ = 'defer_44: {
match rt::sys::fs::make_dir_all(&rt::text(&[&root, &"/sub"])) { Ok(v) => v, Err(e) => break 'defer_44 Err(e.into()) };
for i in 0..30u64 {
match write_n(&rt::text(&[&root, &"/f", &i, &".bin"]), (i + 1) * 1000) { Ok(v) => v, Err(e) => break 'defer_44 Err(e.into()) };
}
match write_n(&rt::text(&[&root, &"/sub/zzz.bin"]), 500) { Ok(v) => v, Err(e) => break 'defer_44 Err(e.into()) };
let (mut t, mut sc) = scan_at(&root.clone(), ScanOpts::default());
sc.scan_all(&mut t);
let mut rn: ReportOpts = ReportOpts::default();
rn.top = Some(5);
rn.scan_ms = 0;
rn.sort = SortKey::Name;
let mut rc: ReportOpts = ReportOpts::default();
rc.top = Some(5);
rc.scan_ms = 0;
rc.sort = SortKey::Count;
let mut rep_n: SummaryReport = unwrap_sum(scan_summary_str(&root.clone(), ScanOpts::default(), rn));
rep_n.scan_ms = 0;
let mut rep_c: SummaryReport = unwrap_sum(scan_summary_str(&root.clone(), ScanOpts::default(), rc));
rep_c.scan_ms = 0;
let mut hn: Bytes = Bytes::new();
render_human(&t, rn, &mut hn);
let mut sn: Bytes = Bytes::new();
render_human_summary(&rep_n, rn, &mut sn);
let ntxt: Str = match bytes_str(&hn) { Ok(v) => v, Err(e) => break 'defer_44 Err(e.into()) };
assert_eq!(&*ntxt, &*(match bytes_str(&sn) { Ok(v) => v, Err(e) => break 'defer_44 Err(e.into()) }));
assert!(ntxt.contains("/f0.bin"));
let mut hc: Bytes = Bytes::new();
render_human(&t, rc, &mut hc);
let mut sc2: Bytes = Bytes::new();
render_human_summary(&rep_c, rc, &mut sc2);
let ctxt: Str = match bytes_str(&hc) { Ok(v) => v, Err(e) => break 'defer_44 Err(e.into()) };
assert_eq!(&*ctxt, &*(match bytes_str(&sc2) { Ok(v) => v, Err(e) => break 'defer_44 Err(e.into()) }));
assert!(ctxt.contains("/f0.bin"));
Ok(())
};
let _ = rt::os::remove_all(&root);
end_44__
}
});
}

#[test]
fn derefseen_grows_by_load_and_a_50_directory_l_scan_stays_small_fail_first() {
rt::testing::check(|| {
{
let _layer_53 = rt::tasks::deterministic();
let _layer_54 = rt::sys::SystemEnv::provide();
let _layer_55 = rt::sys::SystemFs::provide();
let _layer_56 = rt::sys::SystemStdio::provide();
let _layer_57 = rt::sys::SystemProcess::provide();

// Growth follows the load factor (inserted keys vs table capacity). The old
// `(used.len() + 1) * 10 >= used.len() * 7` compared capacity with itself, so it doubled
// on every insert: 20 keys left a 2^20-slot table instead of 64.
let mut seen: DerefSeen = DerefSeen::new();
for i in 0..20u64 {
assert!(!seen.take(7, i));
}
assert_eq!(seen.used.len() as u64, 64);
assert!(seen.take(7, 3));
// 50 sibling directories: 51 takes plus the root grow the table once, never per take.
let root: Str = fresh_dir("deref-50")?;
let end_51__ = 'defer_51: {
for i in 0..50u64 {
match rt::sys::fs::make_dir_all(&rt::text(&[&root, &"/d", &i])) { Ok(v) => v, Err(e) => break 'defer_51 Err(e.into()) };
match write_n(&rt::text(&[&root, &"/d", &i, &"/f"]), 4096 * (i + 1)) { Ok(v) => v, Err(e) => break 'defer_51 Err(e.into()) };
}
let mut so: ScanOpts = ScanOpts::default();
so.deref = true;
let (mut t, mut sc) = scan_at(&root.clone(), so);
sc.scan_all(&mut t);
assert_eq!(sc.root_errno, 0);
assert!(t.dir_count == 51 && t.file_count == 50);
assert_eq!(t.du_bytes(true), 50 * 4096 * 51 / 2);
Ok(())
};
let _ = rt::os::remove_all(&root);
end_51__
}
});
}

#[test]
fn one_scan_worker_rule_clamps_l_for_the_cli_plan_and_the_tui_plan_alike_fail_first() {
rt::testing::check(|| {
let auto: ScanOpts = ScanOpts::default();
assert_eq!(scan_threads(&auto), 0);
let mut many: ScanOpts = ScanOpts::default();
many.threads = 8;
assert_eq!(scan_threads(&many), 8);
// The TUI resolves its FdPlan through this same rule, so a deref session walks serially and
// per-worker cycle/visited guards stay sound.
let mut deref: ScanOpts = ScanOpts::default();
deref.threads = 8;
deref.deref = true;
assert_eq!(scan_threads(&deref), 1);
Ok(())
});
}

#[test]
fn l_dedups_file_symlink_targets_with_nlink_1_unless_l_fail_first() {
rt::testing::check(|| {
{
let _layer_59 = rt::tasks::deterministic();
let _layer_60 = rt::sys::SystemEnv::provide();
let _layer_61 = rt::sys::SystemFs::provide();
let _layer_62 = rt::sys::SystemStdio::provide();
let _layer_63 = rt::sys::SystemProcess::provide();

let root: Str = fresh_dir("deref-file-links")?;
let end_58__ = 'defer_58: {
match write_n(&rt::text(&[&root, &"/f"]), 100000) { Ok(v) => v, Err(e) => break 'defer_58 Err(e.into()) };
match run_ln(&vec![Str::lit("-s"), Str::lit("f"), join_host_path(&root, "l1")]) { Ok(v) => v, Err(e) => break 'defer_58 Err(e.into()) };
match run_ln(&vec![Str::lit("-s"), Str::lit("f"), join_host_path(&root, "l2")]) { Ok(v) => v, Err(e) => break 'defer_58 Err(e.into()) };
// Without -L the two symlinks are symlinks; the file itself is counted once.
let (mut nt, mut nsc) = scan_at(&root.clone(), ScanOpts::default());
nsc.scan_all(&mut nt);
assert!(nt.file_count == 1 && nt.symlink_count == 2);
let fnode: NodeId = match find_child(&nt, ROOT_ID, "f") {
Some(v) => v,
None => {
assert!(false);
ROOT_ID
},
};
let fsz: u64 = nt.nodes[fnode.raw as u64 as usize].dsize;
// -L follows all three names to one `nlink == 1` inode: file + symlink to it counts once.
let mut so: ScanOpts = ScanOpts::default();
so.deref = true;
let (mut dt, mut dsc) = scan_at(&root.clone(), so);
dsc.scan_all(&mut dt);
assert_eq!(dsc.root_errno, 0);
assert_eq!(dt.file_count, 3);
assert_eq!(dt.du_bytes(false), dt.dirs[0].own_dsize + fsz);
// -l asks for every name, so the inode is counted three times.
let mut lo: ScanOpts = ScanOpts::default();
lo.deref = true;
lo.count_links = true;
let (mut lt, mut lsc) = scan_at(&root.clone(), lo);
lsc.scan_all(&mut lt);
assert_eq!(lsc.root_errno, 0);
assert_eq!(lt.du_bytes(false), lt.dirs[0].own_dsize + fsz * 3);
Ok(())
};
let _ = rt::os::remove_all(&root);
end_58__
}
});
}

#[test]
fn a_file_operand_and_a_directory_hardlink_share_one_seen_set_and_revoke_drops_counts_fail_first() {
rt::testing::check(|| {
{
let _layer_65 = rt::tasks::deterministic();
let _layer_66 = rt::sys::SystemEnv::provide();
let _layer_67 = rt::sys::SystemFs::provide();
let _layer_68 = rt::sys::SystemStdio::provide();
let _layer_69 = rt::sys::SystemProcess::provide();

let root: Str = fresh_dir("forest-file-link")?;
let end_64__ = 'defer_64: {
match rt::sys::fs::make_dir_all(&rt::text(&[&root, &"/a"])) { Ok(v) => v, Err(e) => break 'defer_64 Err(e.into()) };
match rt::sys::fs::make_dir_all(&rt::text(&[&root, &"/b"])) { Ok(v) => v, Err(e) => break 'defer_64 Err(e.into()) };
match write_n(&rt::text(&[&root, &"/a/x"]), 100000) { Ok(v) => v, Err(e) => break 'defer_64 Err(e.into()) };
match make_hardlink(&rt::text(&[&root, &"/a/x"]), &rt::text(&[&root, &"/b/y"])) { Ok(v) => v, Err(e) => break 'defer_64 Err(e.into()) };
let x: Str = join_host_path(&join_host_path(&root, "a"), "x");
let b: Str = join_host_path(&root, "b");
// `bdu a/x b`: the file operand names the inode, so `b/y` is a duplicate inside `b`.
let fwd: Forest = match scan_forest(&raw_of(&vec![x.clone(), b.clone()]), &ScanOpts::default()) { Ok(v) => v, Err(e) => break 'defer_64 Err(e.into()) };
assert_eq!(fwd.trees.len() as u64, 2);
assert_eq!(fwd.trees[0].du_bytes(true), 100000);
assert_eq!(fwd.trees[1].du_bytes(true), 0);
assert_eq!(fwd.trees[1].file_count, 0);
assert_eq!(fwd.trees[1].dirs[0].items, 0);
// Reversed, the directory credits the inode and the file operand is skipped whole.
let rev: Forest = match scan_forest(&raw_of(&vec![b.clone(), x.clone()]), &ScanOpts::default()) { Ok(v) => v, Err(e) => break 'defer_64 Err(e.into()) };
assert_eq!(rev.trees.len() as u64, 1);
assert_eq!(rev.trees[0].du_bytes(true), 100000);
// -l counts every name again.
let mut lo: ScanOpts = ScanOpts::default();
lo.count_links = true;
let lf: Forest = match scan_forest(&raw_of(&vec![x.clone(), b.clone()]), &lo) { Ok(v) => v, Err(e) => break 'defer_64 Err(e.into()) };
assert_eq!(lf.trees.len() as u64, 2);
assert!(lf.trees[0].du_bytes(true) == 100000 && lf.trees[1].du_bytes(true) == 100000);
Ok(())
};
let _ = rt::os::remove_all(&root);
end_64__
}
});
}

#[test]
fn ncdu_import_fails_fast_on_dev_zero_without_unbounded_read() {
rt::testing::check(|| {
{
let _layer_71 = rt::tasks::deterministic();
let _layer_72 = rt::sys::SystemFs::provide();
let _layer_73 = rt::sys::SystemEnv::provide();
let _layer_74 = rt::sys::stdio::Null::provide();
let _layer_75 = rt::sys::SystemProcess::provide();
let _layer_76 = rt::sys::clock::Live::provide();

if rt::os::exists("/dev/zero")? {
let at0: u64 = match 'try_70: {
let _ = match run_words(&vec![Str::lit("-f"), Str::lit("/dev/zero"), Str::lit("--json")]) { Ok(v) => v, Err(e) => break 'try_70 Err(e) };
Ok(999)
} { Ok(v) => v, Err(rt::OneOf4::D(NcduError { at, .. })) => at, Err(rt::OneOf4::B(Fault::Help)) => 998, Err(rt::OneOf4::B(Fault::Version)) => 998, Err(rt::OneOf4::B(Fault::Usage)) => 998, Err(rt::OneOf4::B(Fault::UsageNamed(..))) => 998, Err(rt::OneOf4::A(BadSize { .. })) => 998, Err(rt::OneOf4::C(IoError { .. })) => 998, };
assert_eq!(at0, 0);
};
Ok(())
}
});
}

#[test]
fn paths_only_0_and_flat_include_hardlink_sibling_paths_in_tree_and_summary_without_breaking_total_bytes() {
rt::testing::check(|| {
{
let _layer_78 = rt::tasks::deterministic();
let _layer_79 = rt::sys::SystemEnv::provide();
let _layer_80 = rt::sys::SystemFs::provide();
let _layer_81 = rt::sys::SystemProcess::provide();

let root: Str = fresh_dir("hl-paths-flat")?;
let end_77__ = 'defer_77: {
match rt::sys::fs::make_dir_all(&rt::text(&[&root, &"/a"])) { Ok(v) => v, Err(e) => break 'defer_77 Err(e.into()) };
match rt::sys::fs::make_dir_all(&rt::text(&[&root, &"/b"])) { Ok(v) => v, Err(e) => break 'defer_77 Err(e.into()) };
match write_n(&rt::text(&[&root, &"/a/x"]), 8192) { Ok(v) => v, Err(e) => break 'defer_77 Err(e.into()) };
match make_hardlink(&rt::text(&[&root, &"/a/x"]), &rt::text(&[&root, &"/b/y"])) { Ok(v) => v, Err(e) => break 'defer_77 Err(e.into()) };
let (mut t, mut sc) = scan_at(&root.clone(), ScanOpts::default());
sc.scan_all(&mut t);
t.finalize_hardlinks();
let mut ro: ReportOpts = ReportOpts::default();
ro.top = Some(20);
ro.apparent = true;
ro.scan_ms = 0;
let mut rep: SummaryReport = unwrap_sum(scan_summary_str(&root.clone(), ScanOpts::default(), ro));
rep.scan_ms = 0;
assert!(t.nodes[0].asize == 8192 && rep.root_asize == 8192);
assert!(t.file_count == 2 && rep.file_count == 2);
let mut rp: ReportOpts = ro;
rp.paths_only = true;
let mut pt: Bytes = Bytes::new();
let mut ps: Bytes = Bytes::new();
render_paths(&t, rp, &mut pt);
render_paths_summary(&rep, rp, &mut ps);
let ptxt: Str = match bytes_str(&pt) { Ok(v) => v, Err(e) => break 'defer_77 Err(e.into()) };
assert_eq!(&*ptxt, &*(match bytes_str(&ps) { Ok(v) => v, Err(e) => break 'defer_77 Err(e.into()) }));
assert!(ptxt.contains("/a/x\n") && ptxt.contains("/b/y\n"));
let mut rz: ReportOpts = rp;
rz.nul_delim = true;
let mut zt: Bytes = Bytes::new();
let mut zs: Bytes = Bytes::new();
render_paths(&t, rz, &mut zt);
render_paths_summary(&rep, rz, &mut zs);
assert!(matches!(cmp_byte_slices(&zt, &zs), Ordering::Equal));
let mut rf: ReportOpts = ro;
rf.flat = true;
let mut ft: Bytes = Bytes::new();
let mut fs: Bytes = Bytes::new();
render_human(&t, rf, &mut ft);
render_human_summary(&rep, rf, &mut fs);
let ftxt: Str = match bytes_str(&ft) { Ok(v) => v, Err(e) => break 'defer_77 Err(e.into()) };
assert_eq!(&*ftxt, &*(match bytes_str(&fs) { Ok(v) => v, Err(e) => break 'defer_77 Err(e.into()) }));
assert!(ftxt.contains("/a/x\n") && ftxt.contains("/b/y\n"));
Ok(())
};
let _ = rt::os::remove_all(&root);
end_77__
}
});
}

#[test]
fn tree_by_ext_renders_extension_breakdown_and_e_z_strips_short_option_separator() {
rt::testing::check(|| {
{
let _layer_83 = rt::tasks::deterministic();
let _layer_84 = rt::sys::SystemEnv::provide();
let _layer_85 = rt::sys::SystemFs::provide();
let _layer_86 = rt::sys::SystemProcess::provide();

let root: Str = fresh_dir("tree-ext-eq")?;
let end_82__ = 'defer_82: {
match write_n(&rt::text(&[&root, &"/=z"]), 4096) { Ok(v) => v, Err(e) => break 'defer_82 Err(e.into()) };
match write_n(&rt::text(&[&root, &"/keep.txt"]), 8192) { Ok(v) => v, Err(e) => break 'defer_82 Err(e.into()) };
let parsed: AppOpts = match parse_args(&vec![Str::lit("-E==z"), root.clone()]) { Ok(v) => v, Err(e) => break 'defer_82 Err(e.into()) };
assert_eq!(parsed.scan.excludes.len() as u64, 1);
let (mut te, mut sce) = scan_at(&root.clone(), parsed.scan.clone_opts());
sce.scan_all(&mut te);
assert!(te.file_count == 1 && te.excluded_count == 1);
// Past `--`, `-E==z` stays a literal positional operand.
let lit: AppOpts = match parse_args(&vec![Str::lit("--"), Str::lit("-E==z")]) { Ok(v) => v, Err(e) => break 'defer_82 Err(e.into()) };
assert!(lit.path == "-E==z" && lit.scan.excludes.is_empty());
let (mut t, mut sc) = scan_at(&root.clone(), ScanOpts::default());
sc.scan_all(&mut t);
let mut ro: ReportOpts = ReportOpts::default();
ro.tree_view = true;
ro.by_ext = true;
ro.apparent = true;
ro.scan_ms = 0;
let mut out: Bytes = Bytes::new();
render_human(&t, ro, &mut out);
let txt: Str = match bytes_str(&out) { Ok(v) => v, Err(e) => break 'defer_82 Err(e.into()) };
assert!(txt.contains("keep.txt") && txt.contains("By extension:") && txt.contains(".txt"));
Ok(())
};
let _ = rt::os::remove_all(&root);
end_82__
}
});
}

#[test]
fn chmod_111_parent_stats_direct_file_cleanly_and_chmod_444_dir_emits_valid_json_with_exit_1() {
rt::testing::check(|| {
{
let _layer_88 = rt::tasks::deterministic();
let _layer_89 = rt::sys::SystemFs::provide();
let _layer_90 = rt::sys::SystemEnv::provide();
let _layer_91 = rt::sys::stdio::Null::provide();
let _layer_92 = rt::sys::SystemProcess::provide();
let _layer_93 = rt::sys::clock::Live::provide();

let root: Str = fresh_dir("perm-111-444")?;
let d111: Str = rt::text(&[&root, &"/exec_only"]);
let d444: Str = rt::text(&[&root, &"/read_only"]);
let end_87__ = 'defer_87: {
match rt::sys::fs::make_dir_all(&d111.clone()) { Ok(v) => v, Err(e) => break 'defer_87 Err(e.into()) };
match rt::sys::fs::make_dir_all(&d444.clone()) { Ok(v) => v, Err(e) => break 'defer_87 Err(e.into()) };
match write_n(&rt::text(&[&d111, &"/target.bin"]), 4096) { Ok(v) => v, Err(e) => break 'defer_87 Err(e.into()) };
match write_n(&rt::text(&[&d444, &"/child.bin"]), 4096) { Ok(v) => v, Err(e) => break 'defer_87 Err(e.into()) };
match run_cmd_ok("chmod", &vec![Str::lit("111"), d111.clone()]) { Ok(v) => v, Err(e) => break 'defer_87 Err(e.into()) };
match run_cmd_ok("chmod", &vec![Str::lit("444"), d444.clone()]) { Ok(v) => v, Err(e) => break 'defer_87 Err(e.into()) };
let target: Str = rt::text(&[&d111, &"/target.bin"]);
let (mut tf, mut scf) = scan_at(&target.clone(), ScanOpts::default());
scf.scan_all(&mut tf);
assert!(scf.root_errno == 0 && tf.file_count == 1 && tf.nodes[0].asize == 4096);
let rf_sum: SummaryReport = unwrap_sum(scan_summary_str(&target.clone(), ScanOpts::default(), ReportOpts::default()));
assert!(rf_sum.file_count == 1 && rf_sum.root_asize == 4096);
let is_root_uid: bool = matches!(rt::os::exists(&rt::text(&[&d444, &"/child.bin"])), Ok(true));
if !is_root_uid {
let r4_sum: SummaryReport = unwrap_sum(scan_summary_str(&d444.clone(), ScanOpts::default(), ReportOpts::default()));
assert!(r4_sum.error_count >= 1 && r4_sum.dir_count == 1);
let mut jbuf: Bytes = Bytes::new();
render_json_summary(&r4_sum, ReportOpts::default(), &mut jbuf);
let jtxt: Str = match bytes_str(&jbuf) { Ok(v) => v, Err(e) => break 'defer_87 Err(e.into()) };
assert!(jtxt.starts_with("{\"root\":") && jtxt.contains("\"error_count\":1"));
let rc_json: u8 = match run_words(&vec![Str::lit("--json"), d444.clone()]) { Ok(v) => v, Err(e) => break 'defer_87 Err(e.into()) };
assert_eq!(rc_json, 1);
};
Ok(())
};
{
let _ = run_cmd_ok("chmod", &vec![Str::lit("755"), d111.clone()]);
let _ = run_cmd_ok("chmod", &vec![Str::lit("755"), d444.clone()]);
let _ = rt::os::remove_all(&root);
}
end_87__
}
});
}

#[test]
fn parallel_j_8_equal_size_same_leaf_tie_ordering_matches_j_1_deterministically() {
rt::testing::check(|| {
{
let _layer_98 = rt::sys::SystemEnv::provide();
let _layer_99 = rt::sys::SystemFs::provide();
let _layer_100 = rt::sys::SystemProcess::provide();

let root: Str = fresh_dir("par-tie-det")?;
let end_94__ = 'defer_94: {
for i in 0..8u64 {
for j in 0..4u64 {
match rt::sys::fs::make_dir_all(&rt::text(&[&root, &"/d", &i, &"/s", &j])) { Ok(v) => v, Err(e) => break 'defer_94 Err(e.into()) };
match write_n(&rt::text(&[&root, &"/d", &i, &"/s", &j, &"/same.dat"]), 4096) { Ok(v) => v, Err(e) => break 'defer_94 Err(e.into()) };
}
}
let mut o1: ScanOpts = ScanOpts::default();
o1.threads = 1;
let mut o8: ScanOpts = ScanOpts::default();
o8.threads = 8;
let mut ro: ReportOpts = ReportOpts::default();
ro.paths_only = true;
ro.apparent = true;
ro.scan_ms = 0;
let (mut t1, mut sc1) = scan_at(&root.clone(), o1.clone_opts());
sc1.scan_all(&mut t1);
let mut p1: Bytes = Bytes::new();
render_paths(&t1, ro, &mut p1);
let ref_txt: Str = match bytes_str(&p1) { Ok(v) => v, Err(e) => break 'defer_94 Err(e.into()) };
let mut ro_top: ReportOpts = ro;
ro_top.top = Some(20);
let mut s1: SummaryReport = unwrap_sum(scan_summary_str(&root.clone(), o1, ro_top));
s1.scan_ms = 0;
let mut ps1: Bytes = Bytes::new();
render_paths_summary(&s1, ro_top, &mut ps1);
let ref_sum: Str = match bytes_str(&ps1) { Ok(v) => v, Err(e) => break 'defer_94 Err(e.into()) };
for _r in 0..5u64 {
let (mut t8, mut sc8) = scan_at(&root, o8.clone_opts());
sc8.scan_all(&mut t8);
let mut p8: Bytes = Bytes::new();
render_paths(&t8, ro, &mut p8);
assert_eq!(&*(match bytes_str(&p8) { Ok(v) => v, Err(e) => break 'defer_94 Err(e.into()) }), &*ref_txt);
let mut s8: SummaryReport = unwrap_sum(scan_summary_str(&root, o8.clone_opts(), ro_top));
s8.scan_ms = 0;
let mut ps8: Bytes = Bytes::new();
render_paths_summary(&s8, ro_top, &mut ps8);
assert_eq!(&*(match bytes_str(&ps8) { Ok(v) => v, Err(e) => break 'defer_94 Err(e.into()) }), &*ref_sum);
}
Ok(())
};
let _ = rt::os::remove_all(&root);
end_94__
}
});
}

#[test]
fn push_bytes_human_promotes_unit_on_rounding_carry_and_clamps_at_tib_tb() {
rt::testing::check(|| {
assert_eq!(&*format_bytes_str(1_048_524, false), "1023.9 KiB");
assert_eq!(&*format_bytes_str(1_048_525, false), "1.0 MiB");
assert_eq!(&*format_bytes_str(1_048_575, false), "1.0 MiB");
assert_eq!(&*format_bytes_str(1_073_741_823, false), "1.0 GiB");
assert_eq!(&*format_bytes_str(1_099_511_627_775, false), "1.0 TiB");
assert_eq!(&*format_bytes_str(1_125_899_906_842_623, false), "1024.0 TiB");
assert_eq!(&*format_bytes_str(u64::MAX, false), "16777216.0 TiB");
assert_eq!(&*format_bytes_str(999_949, true), "999.9 KB");
assert_eq!(&*format_bytes_str(999_950, true), "1.0 MB");
assert_eq!(&*format_bytes_str(999_999_999, true), "1.0 GB");
assert_eq!(&*format_bytes_str(999_999_999_999, true), "1.0 TB");
assert_eq!(&*format_bytes_str(999_999_999_999_999, true), "1000.0 TB");
assert_eq!(&*format_bytes_str(u64::MAX, true), "18446744.1 TB");
Ok(())
});
}

pub(crate) fn mk_test_summary_sink(rep_opts: ReportOpts) -> SummarySink {
SummarySink { rep_opts, top_limit: rep_opts.top.unwrap_or(20), count_links: false, deref: false, keep_all_files: false, dirs: Vec::new(), dir_names: NameSlab::new(), top_files: Vec::new(), file_names: NameSlab::new(), hl_hits: Vec::new(), hl_names: NameSlab::new(), ext_tab: ExtTable::new(), diags: Vec::new(), files: 0, symlinks: 0, dirs_count: 0, errors: 0, excluded: 0, file_rows: 0, cur_acc_d: 0, cur_acc_a: 0, cur_acc_items: 0, cur_direct_non_dirs: 0, top_rels: TopRelPaths::new() }
}

#[test]
fn summarysink_on_entry_honors_explicit_cur_ord_over_zeroed_rawentry_name_off() {
rt::testing::check(|| {
let mut ro: ReportOpts = ReportOpts::default();
ro.apparent = true;
ro.by_ext = true;
ro.top = Some(20);
let own: RawDirMeta = zero_own(1);
let root_job: heme_walk::DirJob = heme_walk::DirJob::root("/r", 1, 0, false);
let sub0_job: heme_walk::DirJob = heme_walk::DirJob::child(&root_job, 1, 0, b"sub0", 1, 0, false);
let sub1_job: heme_walk::DirJob = heme_walk::DirJob::child(&root_job, 2, 1, b"sub1", 1, 0, false);
let hl_entry: RawEntry = RawEntry { name_off: 0, name_len: 0, kind: EntryKind::File, exclude: ExcludeKind::None, dsize: 4096, asize: 8192, dev: 7, ino: 42, nlink: 5, mtime: 0, read_err: false, flags_extra: 0, child_ticket: 0, errno_code: 0 };
let mut sink: SummarySink = mk_test_summary_sink(ro);
sink.begin_dir(&root_job, own);
let _ = sink.on_entry(&root_job, 2, b"late.parent", true, hl_entry);
let _ = sink.on_entry(&root_job, 0, b"first.zero", true, hl_entry);
sink.end_dir(&root_job, 2, 1);
sink.begin_dir(&sub1_job, own);
let _ = sink.on_entry(&sub1_job, 1, b"second.b", true, hl_entry);
let _ = sink.on_entry(&sub1_job, 0, b"early.child", true, hl_entry);
sink.end_dir(&sub1_job, 0, 0);
sink.begin_dir(&sub0_job, own);
let _ = sink.on_entry(&sub0_job, 1, b"sub0.a", true, hl_entry);
sink.end_dir(&sub0_job, 0, 0);
assert_eq!(sink.hl_hits[0].entry_ord, 2);
assert_eq!(sink.hl_hits[1].entry_ord, 0);
assert_eq!(sink.hl_hits[2].entry_ord, 1);
assert_eq!(sink.hl_hits[3].entry_ord, 0);
assert_eq!(sink.hl_hits[4].entry_ord, 1);
let mut names: NameSlab = NameSlab::new();
let (s0o, s0l) = names.push_str("sub0");
let (s1o, s1l) = names.push_str("sub1");
let mut dirs: Vec<SumDir> = vec![SumDir { parent_ticket: 0, entry_ord: 0, depth: 0, hl_stamp: 0, only_child_ticket: 0, dsize: 0, asize: 0, items: 0, name_off: NameOff { raw: 0 }, name_len: 0, present: true }, SumDir { parent_ticket: 0, entry_ord: 0, depth: 1, hl_stamp: 0, only_child_ticket: 0, dsize: 0, asize: 0, items: 0, name_off: s0o, name_len: s0l, present: true }, SumDir { parent_ticket: 0, entry_ord: 1, depth: 1, hl_stamp: 0, only_child_ticket: 0, dsize: 0, asize: 0, items: 0, name_off: s1o, name_len: s1l, present: true }];
let outs: Vec<SummarySink> = vec![sink];
let c_late: SumHlCanon = SumHlCanon { has_val: true, worker_idx: 0, hit_idx: 0, parent_ticket: 0, entry_ord: 2 };
let c_first: SumHlCanon = SumHlCanon { has_val: true, worker_idx: 0, hit_idx: 1, parent_ticket: 0, entry_ord: 0 };
let c_s1_1: SumHlCanon = SumHlCanon { has_val: true, worker_idx: 0, hit_idx: 2, parent_ticket: 2, entry_ord: 1 };
let c_s1_0: SumHlCanon = SumHlCanon { has_val: true, worker_idx: 0, hit_idx: 3, parent_ticket: 2, entry_ord: 0 };
let c_s0_1: SumHlCanon = SumHlCanon { has_val: true, worker_idx: 0, hit_idx: 4, parent_ticket: 1, entry_ord: 1 };
assert!(sum_hit_order_less(&dirs, &outs, c_first, c_s0_1) && !sum_hit_order_less(&dirs, &outs, c_s0_1, c_first));
assert!(sum_hit_order_less(&dirs, &outs, c_s0_1, c_s1_0) && !sum_hit_order_less(&dirs, &outs, c_s1_0, c_s0_1));
assert!(sum_hit_order_less(&dirs, &outs, c_s1_0, c_s1_1) && !sum_hit_order_less(&dirs, &outs, c_s1_1, c_s1_0));
assert!(sum_hit_order_less(&dirs, &outs, c_s1_1, c_late) && !sum_hit_order_less(&dirs, &outs, c_late, c_s1_1));
let mut sink2: SummarySink = mk_test_summary_sink(ro);
sink2.begin_dir(&root_job, own);
let _ = sink2.on_entry(&root_job, 2, b"late.parent", true, hl_entry);
sink2.end_dir(&root_job, 1, 2);
sink2.begin_dir(&sub1_job, own);
let _ = sink2.on_entry(&sub1_job, 0, b"early.child", true, hl_entry);
sink2.end_dir(&sub1_job, 0, 0);
let outs2: Vec<SummarySink> = vec![sink2];
let mut top_files: Vec<SumTopFile> = Vec::new();
let mut hl_dup_files: Vec<SumTopFile> = Vec::new();
let mut file_names: NameSlab = NameSlab::new();
let mut merged_exts: ExtTable = ExtTable::new();
let mut file_rows: u64 = 0;
apply_summary_hardlinks(&mut dirs, &names, &outs2, ro, 20, false, &mut top_files, &mut hl_dup_files, &mut file_names, &mut merged_exts, &mut file_rows);
assert_eq!(dirs[0].asize, 8192);
assert!(top_files.len() == 1 && top_files[0].parent_ticket == 2 && top_files[0].entry_ord == 0);
assert_eq!(&*file_names.get(top_files[0].name_off, top_files[0].name_len), "early.child");
let exts: Vec<ExtStat> = finalize_ext_table(merged_exts);
assert!(exts.len() == 1 && exts[0].ext == ".child" && exts[0].bytes == 8192 && exts[0].count == 1);
Ok(())
});
}

#[test]
fn linux_multi_slice_stat_farm_credits_earlier_child_dir_hardlink_over_later_parent_link() {
rt::testing::check(|| {
if !cfg!(target_os = "linux") {
return Ok(());
}
{
let _layer_105 = rt::sys::SystemEnv::provide();
let _layer_106 = rt::sys::SystemFs::provide();
let _layer_107 = rt::sys::SystemProcess::provide();

let plan: heme_walk::FdPlan = heme_walk::compute_fd_plan_reserved(4, CLI_FD_RESERVE);
if plan.workers < 2 {
return Ok(());
}
let root: Str = fresh_dir("farm-ord-hl")?;
let end_101__ = 'defer_101: {
// Size padding from FARM_SLICE_BYTES / FARM_BYTES (~144 B per linux_dirent64) and
// interleave 32 `d_*` / `c_*.parent` pairs across the directory so creation-order, LIFO,
// and hashed filesystems all place a `d_*` at `ord >= 1` before a `c_*.parent` in slice
// `>= 1` within the first chunk.
let pad: Str = Str::lit("xxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxx");
let empty: Vec<u8> = Vec::new();
let target_bytes: u64 = FARM_SLICE_BYTES * 2 + 8192;
let chunk_cap: u64 = if FARM_BYTES > 4096 {
FARM_BYTES - 4096
} else {
FARM_BYTES
};
let budget: u64 = if target_bytes < chunk_cap {
target_bytes
} else {
chunk_cap
};
let stride_raw: u64 = (budget / 144) / 32;
let stride: u64 = if stride_raw > 0 {
stride_raw
} else {
1
};
match rt::sys::fs::write(&rt::text(&[&root, &"/lead_", &pad]), &empty) { Ok(v) => v, Err(e) => break 'defer_101 Err(e.into()) };
for k in 0..32u64 {
match rt::sys::fs::make_dir_all(&rt::text(&[&root, &"/d_", &k])) { Ok(v) => v, Err(e) => break 'defer_101 Err(e.into()) };
match rt::sys::fs::write(&rt::text(&[&root, &"/c_", &k, &".parent"]), &empty) { Ok(v) => v, Err(e) => break 'defer_101 Err(e.into()) };
for j in 0..stride {
let idx: u64 = k * stride + j;
match rt::sys::fs::write(&rt::text(&[&root, &"/p_", &idx, &"_", &pad]), &empty) { Ok(v) => v, Err(e) => break 'defer_101 Err(e.into()) };
}
}
let mut buf: Bytes = Bytes::new();
let mut cur: DirCursor = rt::DirCursor::new();
let got_chunk: bool = {
let dir: DirFd = match rt::DirFd::open_dir_bytes(root.as_bytes()) { Ok(v) => v, Err(e) => break 'defer_101 Err(e.into()) };
let mut dir_scope = Scoped::new(dir, rt::DirFd::close_quiet);
let dir = &mut *dir_scope;
match cur.read_chunk(dir, &mut buf, FARM_BYTES) { Ok(v) => v, Err(e) => break 'defer_101 Err(e.into()) }
};
assert!(got_chunk);
let filled: u64 = cur.chunk_bytes();
let mut bounds: Vec<u64> = Vec::new();
assert!(farm_slices(&buf, filled, plan.workers, &mut bounds));
if bounds.len() <= 2 {
break 'defer_101 Ok(());
}
let mut sub_name: Str = Str::new();
let mut sub_ord: u32 = 0;
let mut par_name: Str = Str::new();
let mut par_ord: u32 = 0;
let mut rc: DirCursor = rt::DirCursor::over(filled, 0);
let mut ord: u32 = 0;
loop {
let rec_off: u64 = rt::DirCursor::at(rc);
let Some(rd) = (match rc.next_in_chunk(&buf) { Ok(v) => v, Err(e) => break 'defer_101 Err(e.into()) }) else {
break;
};
let name: Str = bytes_to_str_lossy(&buf, rd.name_off, rd.name_off + rd.name_len);
if sub_name.is_empty() && ord >= 1 && name.starts_with("d_") {
sub_name = name;
sub_ord = ord;
} else if rec_off >= bounds[1] && name.starts_with("c_") && name.ends_with(".parent") {
par_name = name;
par_ord = ord;
}
ord += 1;
}
if sub_name.is_empty() || par_name.is_empty() || sub_ord < 1 || sub_ord >= par_ord {
break 'defer_101 Ok(());
}
let par_path: Str = rt::text(&[&root, &"/", &par_name]);
let child_path: Str = rt::text(&[&root, &"/", &sub_name, &"/inner.child"]);
// Write in place rather than via `write_n` / `Fs.write`, which atomically renames a temp
// file and can move `par_name`'s `getdents64` position (e.g. to `ord = 0` on `tmpfs`).
{
let fd: Fd = match rt::sys::fs::open(&par_path, OpenHow::WriteOnly) { Ok(v) => v, Err(e) => break 'defer_101 Err(e.into()) };
let _fd_guard = Scoped::new(fd, rt::sys::fs::close_quiet);
let payload: Vec<u8> = vec![65; 8192];
match rt::sys::fs::write_all(fd, &payload) { Ok(v) => v, Err(e) => break 'defer_101 Err(e.into()) };
}
match make_hardlink(&par_path, &child_path) { Ok(v) => v, Err(e) => break 'defer_101 Err(e.into()) };
let mut o1: ScanOpts = ScanOpts::default();
o1.threads = 1;
let mut o4: ScanOpts = ScanOpts::default();
o4.threads = 4;
let mut ro: ReportOpts = ReportOpts::default();
ro.apparent = true;
ro.by_ext = true;
ro.top = Some(20);
ro.scan_ms = 0;
let mut s1: SummaryReport = unwrap_sum(scan_summary_str(&root, o1.clone_opts(), ro));
s1.scan_ms = 0;
let mut b_s1: Bytes = Bytes::new();
render_json_summary(&s1, ro, &mut b_s1);
let js1: Str = match bytes_str(&b_s1) { Ok(v) => v, Err(e) => break 'defer_101 Err(e.into()) };
let (mut t1, mut sc1) = scan_at(&root, o1);
sc1.scan_all(&mut t1);
let mut b_t1: Bytes = Bytes::new();
render_json(&t1, ro, &mut b_t1);
let jt1: Str = match bytes_str(&b_t1) { Ok(v) => v, Err(e) => break 'defer_101 Err(e.into()) };
assert!(s1.root_asize == 8192 && t1.nodes[0].asize == 8192);
assert_eq!(&*js1, &*jt1);
let mut s4: SummaryReport = unwrap_sum(scan_summary_str(&root, o4.clone_opts(), ro));
s4.scan_ms = 0;
let mut b_s4: Bytes = Bytes::new();
render_json_summary(&s4, ro, &mut b_s4);
let js4: Str = match bytes_str(&b_s4) { Ok(v) => v, Err(e) => break 'defer_101 Err(e.into()) };
let (mut t4, mut sc4) = scan_at(&root, o4);
sc4.scan_all(&mut t4);
let mut b_t4: Bytes = Bytes::new();
render_json(&t4, ro, &mut b_t4);
let jt4: Str = match bytes_str(&b_t4) { Ok(v) => v, Err(e) => break 'defer_101 Err(e.into()) };
assert!(s4.root_asize == 8192 && t4.nodes[0].asize == 8192);
assert!(js4 == js1 && jt4 == js1);
assert!(js4.contains(&*rt::text(&[&"\"top_files\":[{\"path\":\"", &child_path, &"\""])));
assert!(js4.contains("{\"ext\":\".child\",\"bytes\":8192,\"count\":1}"));
assert!(js4.contains("{\"ext\":\".parent\",\"bytes\":0,\"count\":31}"));
Ok(())
};
let _ = rt::os::remove_all(&root);
end_101__
}
});
}

#[test]
fn tie_run_arena_cap_fallback_matches_batched_ordering_across_byte_edges_and_deep_ncdu_imports() {
rt::testing::check(|| {
let mut t: Tree = Tree::new("/r", "r", 1, 0, 0, 0);
let mut all_ids: Vec<NodeId> = Vec::new();
let f_flags: ItemFlags = pack_flags(EntryKind::File, ExcludeKind::None, 0);
let d_flags: ItemFlags = pack_flags(EntryKind::Dir, ExcludeKind::None, 0);
// Helper arrays: each (parent, name_bytes, dsize, asize, items, track) inserts a dir node,
// and each (parent, name, dsize, asize) inserts a tracked file node.
// 0: "a"
// 1: "b"
// 2: "aa"
// 3: "ab"
// 4: "a\0"
// 5: "a\0\0"
// 6: "abcdef" (rel "abcdef/x" == 8 B)
// 7: "abcdefg" (9 B)
// 8: "abcdefgh"
// 9: "abcdefghi"
// 10: "abcdefgh\0"
// 11: 0x7f
// 12: 0x80
// 13: 0xff
// 14: "abcdefgh\x7f"
// 15: "abcdefgh\x80"
// 16: "abcdefgh\xff"
// 17: "p"
// 18: "dup"
let dir_specs: Vec<(NodeId, Vec<u8>, u64, u64, u64, bool)> = vec![(ROOT_ID, vec![97], 8192, 8192, 3, true), (ROOT_ID, vec![98], 8192, 8192, 3, true), (ROOT_ID, vec![97, 97], 0, 0, 1, false), (ROOT_ID, vec![97, 98], 0, 0, 1, false), (ROOT_ID, vec![97, 0], 0, 0, 1, false), (ROOT_ID, vec![97, 0, 0], 0, 0, 1, false), (ROOT_ID, vec![97, 98, 99, 100, 101, 102], 0, 0, 1, false), (ROOT_ID, vec![97, 98, 99, 100, 101, 102, 103], 0, 0, 1, false), (ROOT_ID, vec![97, 98, 99, 100, 101, 102, 103, 104], 0, 0, 1, false), (ROOT_ID, vec![97, 98, 99, 100, 101, 102, 103, 104, 105], 0, 0, 1, false), (ROOT_ID, vec![97, 98, 99, 100, 101, 102, 103, 104, 0], 0, 0, 1, false), (ROOT_ID, vec![127], 0, 0, 1, false), (ROOT_ID, vec![128], 0, 0, 1, false), (ROOT_ID, vec![255], 0, 0, 1, false), (ROOT_ID, vec![97, 98, 99, 100, 101, 102, 103, 104, 127], 0, 0, 1, false), (ROOT_ID, vec![97, 98, 99, 100, 101, 102, 103, 104, 128], 0, 0, 1, false), (ROOT_ID, vec![97, 98, 99, 100, 101, 102, 103, 104, 255], 0, 0, 1, false), (ROOT_ID, vec![112], 0, 0, 1, false), (ROOT_ID, vec![100, 117, 112], 0, 0, 2, false)];
let mut dirs_out: Vec<NodeId> = Vec::new();
for i in 0..dir_specs.len() as u64 {
let (no, nl) = t.names.push_bytes(&dir_specs[i as usize].1);
let id: NodeId = NodeId { raw: t.nodes.len() as u64 as u32 };
let di: u32 = t.dirs.len() as u64 as u32;
t.nodes.push(Node { dsize: dir_specs[i as usize].2, asize: dir_specs[i as usize].3, parent: dir_specs[i as usize].0, aux: di, name_off: no, name_len: nl, flags: d_flags });
t.dirs.push(DirMeta { node: id, child_start: 0, child_len: 0, hl_stamp: 0, items: dir_specs[i as usize].4, mtime: 0, own_dsize: dir_specs[i as usize].2, own_asize: dir_specs[i as usize].3, dev_idx: 0, scan_state: SCAN_DONE, ino: 0 });
if dir_specs[i as usize].5 {
all_ids.push(id);
}
dirs_out.push(id);
}
let da: NodeId = dirs_out[0];
let db: NodeId = dirs_out[1];
// strict prefix dir "p/x" tied with child file "p/x/x"
let sub_specs: Vec<(NodeId, Str, u64, bool)> = vec![(da, Str::lit("a"), 0, false), (da, Str::lit("b"), 0, false), (dirs_out[4], Str::lit("a"), 0, false), (dirs_out[6], Str::lit("a"), 0, false), (dirs_out[8], Str::lit("0"), 0, false), (dirs_out[8], Str::lit("a"), 0, false), (dirs_out[8], Str::lit("b"), 0, false), (dirs_out[17], Str::lit("x"), 4096, true)];
let mut sub_ids: Vec<NodeId> = Vec::new();
for i in 0..sub_specs.len() as u64 {
let (no, nl) = t.names.push_str(&sub_specs[i as usize].1);
let id: NodeId = NodeId { raw: t.nodes.len() as u64 as u32 };
let di: u32 = t.dirs.len() as u64 as u32;
t.nodes.push(Node { dsize: sub_specs[i as usize].2, asize: sub_specs[i as usize].2, parent: sub_specs[i as usize].0, aux: di, name_off: no, name_len: nl, flags: d_flags });
t.dirs.push(DirMeta { node: id, child_start: 0, child_len: 0, hl_stamp: 0, items: 1, mtime: 0, own_dsize: sub_specs[i as usize].2, own_asize: sub_specs[i as usize].2, dev_idx: 0, scan_state: SCAN_DONE, ino: 0 });
if sub_specs[i as usize].3 {
all_ids.push(id);
}
sub_ids.push(id);
}
let mut deep: NodeId = ROOT_ID;
for _i in 0..70u64 {
let (no, nl) = t.names.push_str("d");
let id: NodeId = NodeId { raw: t.nodes.len() as u64 as u32 };
let di: u32 = t.dirs.len() as u64 as u32;
t.nodes.push(Node { dsize: 0, asize: 0, parent: deep, aux: di, name_off: no, name_len: nl, flags: d_flags });
t.dirs.push(DirMeta { node: id, child_start: 0, child_len: 0, hl_stamp: 0, items: 2, mtime: 0, own_dsize: 0, own_asize: 0, dev_idx: 0, scan_state: SCAN_DONE, ino: 0 });
deep = id;
}
let tail_names: [Str; 6] = [Str::lit("z1"), Str::lit("z0"), Str::lit("d3"), Str::lit("d1"), Str::lit("d2"), Str::lit("d0")];
let mut tail_ids: Vec<NodeId> = Vec::new();
for i in 0..6u64 {
let par: NodeId = if i < 2 {
deep
} else {
ROOT_ID
};
let (no, nl) = t.names.push_str(&tail_names[i as usize]);
let id: NodeId = NodeId { raw: t.nodes.len() as u64 as u32 };
let di: u32 = t.dirs.len() as u64 as u32;
t.nodes.push(Node { dsize: 0, asize: 0, parent: par, aux: di, name_off: no, name_len: nl, flags: d_flags });
t.dirs.push(DirMeta { node: id, child_start: 0, child_len: 0, hl_stamp: 0, items: 1, mtime: 0, own_dsize: 0, own_asize: 0, dev_idx: 0, scan_state: SCAN_DONE, ino: 0 });
tail_ids.push(id);
}
// Equal-size, equal-basename "x" files (including duplicate "dup/x" for NodeId.raw tie-break),
// followed by run == 2 ("y"), run == 1 ("z"), and >8-byte basename run == 4 ("longname_1234").
let mut file_specs: Vec<(NodeId, Str, u64, u64)> = vec![(ROOT_ID, Str::lit("x"), 4096, 4096), (dirs_out[18], Str::lit("x"), 4096, 4096), (tail_ids[0], Str::lit("x"), 4096, 4096), (tail_ids[1], Str::lit("x"), 4096, 4096), (db, Str::lit("y"), 4096, 2048), (da, Str::lit("y"), 4096, 2048), (da, Str::lit("z"), 4096, 1024), (tail_ids[2], Str::lit("longname_1234"), 1024, 1024), (tail_ids[3], Str::lit("longname_1234"), 1024, 1024), (tail_ids[4], Str::lit("longname_1234"), 1024, 1024), (tail_ids[5], Str::lit("longname_1234"), 1024, 1024)];
for i in 0..dirs_out.len() as u64 {
file_specs.push((dirs_out[i as usize], Str::lit("x"), 4096, 4096));
}
for i in 0..sub_ids.len() as u64 {
file_specs.push((sub_ids[i as usize], Str::lit("x"), 4096, 4096));
}
for i in 0..file_specs.len() as u64 {
let (no, nl) = t.names.push_str(&file_specs[i as usize].1);
let id: NodeId = NodeId { raw: t.nodes.len() as u64 as u32 };
t.nodes.push(Node { dsize: file_specs[i as usize].2, asize: file_specs[i as usize].3, parent: file_specs[i as usize].0, aux: 0, name_off: no, name_len: nl, flags: f_flags });
all_ids.push(id);
}
let m: u64 = all_ids.len() as u64;
let mut scrambled: Vec<NodeId> = Vec::with_capacity(m as usize);
let mut idx: u64 = m;
while idx > 0 {
idx -= 1;
scrambled.push(all_ids[idx as usize]);
}
let caps: [u64; 7] = [0, 1, 8, 16, 64, 256, TIE_ARENA_CAP];
let modes: [(bool, SortKey); 3] = [(false, SortKey::Size), (true, SortKey::Size), (false, SortKey::Count)];
let mut pa: Bytes = Bytes::new();
let mut pb: Bytes = Bytes::new();
for mi in 0..3u64 {
let (app, sk) = modes[mi as usize];
let mut expected: Vec<NodeId> = rt::clone_vec(&scrambled);
sort_path_ids_ordered_capped(&t, &mut expected, app, sk, u64::MAX);
for i in 1..m {
let a: NodeId = expected[(i - 1) as usize];
let b: NodeId = expected[i as usize];
let pri_a: u64 = if matches!(sk, SortKey::Count) {
t.items_of(a)
} else {
t.bytes_of(a, app)
};
let pri_b: u64 = if matches!(sk, SortKey::Count) {
t.items_of(b)
} else {
t.bytes_of(b, app)
};
let mut ord: Ordering = pri_b.cmp(&pri_a);
if matches!(ord, Ordering::Equal) {
let na: Node = t.nodes[a.raw as u64 as usize];
let nb: Node = t.nodes[b.raw as u64 as usize];
ord = t.names.cmp_at(na.name_off, na.name_len, nb.name_off, nb.name_len);
}
if matches!(ord, Ordering::Equal) {
pa.clear();
pb.clear();
t.push_path_into(a, &mut pa);
t.push_path_into(b, &mut pb);
ord = cmp_byte_slices(&pa, &pb);
}
if matches!(ord, Ordering::Equal) {
ord = a.raw.cmp(&b.raw);
}
assert!(matches!(ord, Ordering::Less));
}
for ci in 0..7u64 {
let mut got: Vec<NodeId> = rt::clone_vec(&scrambled);
sort_path_ids_ordered_capped(&t, &mut got, app, sk, caps[ci as usize]);
assert_eq!(got.len() as u64, m);
for i in 0..m {
assert!(got[i as usize] == expected[i as usize]);
}
}
}
// Deep ncdu import whose single "x" tie run (~4.4 MiB) exceeds TIE_ARENA_CAP (4 MiB).
let mut seg: Bytes = Bytes::with_capacity(220);
for _i in 0..220u64 {
rt::push_byte(&mut seg, b'a');
}
let seg_s: Str = bytes_str(&seg)?;
let depth: u64 = 100;
let count: u64 = 200;
let mut json: Bytes = Bytes::with_capacity((depth * 240 + count * 64 + 256) as usize);
rt::push_bytes(&mut json, "[1,0,{},[{\"name\":\"/\"},".as_bytes());
for _i in 0..depth {
rt::push_bytes(&mut json, "[{\"name\":\"".as_bytes());
rt::push_bytes(&mut json, seg_s.as_bytes());
rt::push_bytes(&mut json, "\"},".as_bytes());
}
for i in 0..count {
if i > 0 {
rt::push_byte(&mut json, b',');
}
let k: u64 = (i * 73) % count;
let d0: u8 = (48 + (k / 100)) as u8;
let d1: u8 = (48 + ((k / 10) % 10)) as u8;
let d2: u8 = (48 + (k % 10)) as u8;
rt::push_bytes(&mut json, "[{\"name\":\"c".as_bytes());
rt::push_byte(&mut json, d0);
rt::push_byte(&mut json, d1);
rt::push_byte(&mut json, d2);
rt::push_bytes(&mut json, "\"},{\"name\":\"x\",\"asize\":4096,\"dsize\":4096}]".as_bytes());
}
for _i in 0..depth {
rt::push_byte(&mut json, b']');
}
rt::push_bytes(&mut json, "]]".as_bytes());
let dt: Tree = import_ncdu(&json)?;
let mut ro1: ReportOpts = ReportOpts::default();
ro1.paths_only = true;
ro1.nul_delim = true;
ro1.top = Some(1);
let top1: Vec<NodeId> = collect_path_ids(&dt, ro1, ro1.top);
assert!(top1.len() == 1 && dt.name_of(top1[0]) == seg_s);
let mut ro_tie: ReportOpts = ReportOpts::default();
ro_tie.paths_only = true;
ro_tie.min_bytes = 4096;
ro_tie.max_bytes = Some(4096);
let got_tie: Vec<NodeId> = collect_path_ids(&dt, ro_tie, None);
assert_eq!(got_tie.len() as u64, count * 2);
let mut label: Bytes = Bytes::with_capacity(4);
for i in 0..count {
label.clear();
rt::push_byte(&mut label, b'c');
rt::push_byte(&mut label, (48 + (i / 100)) as u8);
rt::push_byte(&mut label, (48 + ((i / 10) % 10)) as u8);
rt::push_byte(&mut label, (48 + (i % 10)) as u8);
let want: Str = bytes_str(&label)?;
assert_eq!(&*dt.name_of(got_tie[i as usize]), &*want);
assert_eq!(&*dt.name_of(dt.nodes[got_tie[(count + i) as usize].raw as u64 as usize].parent), &*want);
}
Ok(())
});
}

pub struct UtcTestClock;
impl UtcTestClock {
pub fn provide() -> rt::service::Provided {
rt::sys::CLOCK.provide_fixed(&(&Self as &dyn rt::sys::Clock))
}
}
impl rt::sys::Clock for UtcTestClock {
fn now(&self) -> u64 {
0
}
fn wall(&self) -> Timestamp {
Timestamp { ns: 0 }
}
fn zone_offset(&self, _t: Timestamp) -> Result<i64, IoError> {
Ok(0)
}
fn sleep(&self, _d: Duration) {
}
}

pub struct FixedOffsetTestClock;
impl FixedOffsetTestClock {
pub fn provide() -> rt::service::Provided {
rt::sys::CLOCK.provide_fixed(&(&Self as &dyn rt::sys::Clock))
}
}
impl rt::sys::Clock for FixedOffsetTestClock {
fn now(&self) -> u64 {
0
}
fn wall(&self) -> Timestamp {
Timestamp { ns: 0 }
}
fn zone_offset(&self, _t: Timestamp) -> Result<i64, IoError> {
Ok(-18000)
}
fn sleep(&self, _d: Duration) {
}
}

#[test]
fn b75_h_p_s_inodes_and_time_match_gnu_du_semantics() {
rt::testing::check(|| {
{
let _layer_127 = rt::tasks::deterministic();
let _layer_128 = rt::sys::SystemEnv::provide();
let _layer_129 = rt::sys::SystemFs::provide();
let _layer_130 = rt::sys::SystemProcess::provide();
let _layer_131 = UtcTestClock::provide();
let _layer_132 = rt::sys::stdio::Capture::provide();

let root: Str = fresh_dir_hard("b75-du")?;
let end_125__ = 'defer_125: {
let real: Str = join_host_path(&root, "real");
let sub: Str = join_host_path(&real, "sub");
let sub2: Str = join_host_path(&real, "sub2");
let other: Str = join_host_path(&root, "other");
match rt::sys::fs::make_dir_all(&sub) { Ok(v) => v, Err(e) => break 'defer_125 Err(e.into()) };
match rt::sys::fs::make_dir_all(&sub2) { Ok(v) => v, Err(e) => break 'defer_125 Err(e.into()) };
match rt::sys::fs::make_dir_all(&other) { Ok(v) => v, Err(e) => break 'defer_125 Err(e.into()) };
let fa: Str = join_host_path(&real, "a.txt");
let fb: Str = join_host_path(&sub, "b.txt");
let fb_hl: Str = join_host_path(&sub2, "b_hard.txt");
let fc: Str = join_host_path(&other, "c.txt");
match write_n(&fa, 5) { Ok(v) => v, Err(e) => break 'defer_125 Err(e.into()) };
match write_n(&fb, 10) { Ok(v) => v, Err(e) => break 'defer_125 Err(e.into()) };
match run_cmd_ok("ln", &vec![fb.clone(), fb_hl.clone()]) { Ok(v) => v, Err(e) => break 'defer_125 Err(e.into()) };
match write_n(&fc, 9) { Ok(v) => v, Err(e) => break 'defer_125 Err(e.into()) };
let inner_link: Str = join_host_path(&real, "inner_link");
let file_link: Str = join_host_path(&root, "file_link");
let root_link: Str = join_host_path(&root, "root_link");
let fa_link: Str = join_host_path(&root, "fa_link");
match run_cmd_ok("ln", &vec![Str::lit("-s"), other.clone(), inner_link.clone()]) { Ok(v) => v, Err(e) => break 'defer_125 Err(e.into()) };
match run_cmd_ok("ln", &vec![Str::lit("-s"), fc.clone(), file_link.clone()]) { Ok(v) => v, Err(e) => break 'defer_125 Err(e.into()) };
match run_cmd_ok("ln", &vec![Str::lit("-s"), real.clone(), root_link.clone()]) { Ok(v) => v, Err(e) => break 'defer_125 Err(e.into()) };
match run_cmd_ok("ln", &vec![Str::lit("-s"), fa.clone(), fa_link.clone()]) { Ok(v) => v, Err(e) => break 'defer_125 Err(e.into()) };
// Pin deterministic mtimes: b.txt (2025-07-04 08:09 UTC), a.txt (2024-03-15 10:20 UTC),
// inner_link (2023-06-01 01:02 UTC), sub (2023-01-02 03:04 UTC), sub2/real (2022-05-06 07:08 UTC).
match run_cmd_ok("touch", &vec![Str::lit("-d"), Str::lit("2024-03-15T10:20:30Z"), fa.clone()]) { Ok(v) => v, Err(e) => break 'defer_125 Err(e.into()) };
match run_cmd_ok("touch", &vec![Str::lit("-d"), Str::lit("2025-07-04T08:09:00Z"), fb.clone()]) { Ok(v) => v, Err(e) => break 'defer_125 Err(e.into()) };
match run_cmd_ok("touch", &vec![Str::lit("-h"), Str::lit("-d"), Str::lit("2023-06-01T01:02:00Z"), inner_link.clone()]) { Ok(v) => v, Err(e) => break 'defer_125 Err(e.into()) };
match run_cmd_ok("touch", &vec![Str::lit("-d"), Str::lit("2023-01-02T03:04:05Z"), sub.clone()]) { Ok(v) => v, Err(e) => break 'defer_125 Err(e.into()) };
match run_cmd_ok("touch", &vec![Str::lit("-d"), Str::lit("2022-05-06T07:08:09Z"), sub2.clone()]) { Ok(v) => v, Err(e) => break 'defer_125 Err(e.into()) };
match run_cmd_ok("touch", &vec![Str::lit("-d"), Str::lit("2022-05-06T07:08:09Z"), real.clone()]) { Ok(v) => v, Err(e) => break 'defer_125 Err(e.into()) };
// `-H` follows command-line file symlink and dir symlink, but NOT inner `inner_link -> other`.
rt::sys::stdio::Capture::clear_stdout();
assert_eq!(match run_words(&vec![Str::lit("-Hb"), file_link.clone()]) { Ok(v) => v, Err(e) => break 'defer_125 Err(e.into()) }, 0);
assert_eq!(&*(match rt::sys::stdio::Capture::stdout_text() { Ok(v) => v, Err(e) => break 'defer_125 Err(e.into()) }), &*rt::text(&[&"9\t", &file_link, &"\n"]));
rt::sys::stdio::Capture::clear_stdout();
assert_eq!(match run_words(&vec![Str::lit("-Lb"), Str::lit("-P"), file_link.clone()]) { Ok(v) => v, Err(e) => break 'defer_125 Err(e.into()) }, 0);
let p_out: Str = match rt::sys::stdio::Capture::stdout_text() { Ok(v) => v, Err(e) => break 'defer_125 Err(e.into()) };
assert!(!p_out.starts_with("9\t"));
rt::sys::stdio::Capture::clear_stdout();
assert_eq!(match run_words(&vec![Str::lit("-Hsb"), root_link.clone()]) { Ok(v) => v, Err(e) => break 'defer_125 Err(e.into()) }, 0);
let h_dir_out: Str = match rt::sys::stdio::Capture::stdout_text() { Ok(v) => v, Err(e) => break 'defer_125 Err(e.into()) };
rt::sys::stdio::Capture::clear_stdout();
assert_eq!(match run_words(&vec![Str::lit("-sb"), real.clone()]) { Ok(v) => v, Err(e) => break 'defer_125 Err(e.into()) }, 0);
let real_out: Str = match rt::sys::stdio::Capture::stdout_text() { Ok(v) => v, Err(e) => break 'defer_125 Err(e.into()) };
let h_tab: u64 = rt::bytes::find_byte(h_dir_out.as_bytes(), 0, h_dir_out.len() as u64, 9);
let r_tab: u64 = rt::bytes::find_byte(real_out.as_bytes(), 0, real_out.len() as u64, 9);
let h_sz: Str = if h_tab < h_dir_out.len() as u64 {
Str::from(&h_dir_out[..h_tab as usize])
} else {
Str::new()
};
let r_sz: Str = if r_tab < real_out.len() as u64 {
Str::from(&real_out[..r_tab as usize])
} else {
Str::new()
};
assert!(h_sz == r_sz && h_sz != "0");
// Multi-operand `-H` dedups both `link real` and `real link`, plus `real fa_link`.
rt::sys::stdio::Capture::clear_stdout();
assert_eq!(match run_words(&vec![Str::lit("-Hsb"), root_link.clone(), real.clone()]) { Ok(v) => v, Err(e) => break 'defer_125 Err(e.into()) }, 0);
let hl1: Str = match rt::sys::stdio::Capture::stdout_text() { Ok(v) => v, Err(e) => break 'defer_125 Err(e.into()) };
assert!(hl1.contains(&*root_link) && !hl1.contains(&*real));
rt::sys::stdio::Capture::clear_stdout();
assert_eq!(match run_words(&vec![Str::lit("-Hsb"), real.clone(), root_link.clone()]) { Ok(v) => v, Err(e) => break 'defer_125 Err(e.into()) }, 0);
let hl2: Str = match rt::sys::stdio::Capture::stdout_text() { Ok(v) => v, Err(e) => break 'defer_125 Err(e.into()) };
assert!(hl2.contains(&*real) && !hl2.contains(&*root_link));
rt::sys::stdio::Capture::clear_stdout();
assert_eq!(match run_words(&vec![Str::lit("-Hsb"), real.clone(), fa_link.clone()]) { Ok(v) => v, Err(e) => break 'defer_125 Err(e.into()) }, 0);
let hl3: Str = match rt::sys::stdio::Capture::stdout_text() { Ok(v) => v, Err(e) => break 'defer_125 Err(e.into()) };
assert!(hl3.contains(&*real) && !hl3.contains(&*fa_link));
// With `-l`, both operands remain counted.
rt::sys::stdio::Capture::clear_stdout();
assert_eq!(match run_words(&vec![Str::lit("-Hlsb"), real.clone(), root_link.clone()]) { Ok(v) => v, Err(e) => break 'defer_125 Err(e.into()) }, 0);
let hl4: Str = match rt::sys::stdio::Capture::stdout_text() { Ok(v) => v, Err(e) => break 'defer_125 Err(e.into()) };
assert!(hl4.contains(&*real) && hl4.contains(&*root_link));
// `-S`: `real` counts only `a.txt` (5) + `inner_link` target-path length, excluding `sub` and `sub2` (10).
// `total` under `-S -s -c` still reports the full subtree total (`real` + `sub` + `sub2`).
rt::sys::stdio::Capture::clear_stdout();
assert_eq!(match run_words(&vec![Str::lit("-Sbsc"), real.clone()]) { Ok(v) => v, Err(e) => break 'defer_125 Err(e.into()) }, 0);
let s_out: Str = match rt::sys::stdio::Capture::stdout_text() { Ok(v) => v, Err(e) => break 'defer_125 Err(e.into()) };
let expected_real_sep: u64 = 5 + other.len() as u64;
assert_eq!(&*s_out, &*rt::text(&[&expected_real_sep, &"\t", &real, &"\n", &r_sz, &"\ttotal\n"]));
// `--inodes`: real + a.txt + inner_link + sub + sub2 + (one of b.txt / b_hard.txt) = 6; `-l` = 7.
rt::sys::stdio::Capture::clear_stdout();
assert_eq!(match run_words(&vec![Str::lit("--inodes"), Str::lit("-s"), real.clone()]) { Ok(v) => v, Err(e) => break 'defer_125 Err(e.into()) }, 0);
assert_eq!(&*(match rt::sys::stdio::Capture::stdout_text() { Ok(v) => v, Err(e) => break 'defer_125 Err(e.into()) }), &*rt::text(&[&"6\t", &real, &"\n"]));
rt::sys::stdio::Capture::clear_stdout();
assert_eq!(match run_words(&vec![Str::lit("--inodes"), Str::lit("-s"), Str::lit("-l"), real.clone()]) { Ok(v) => v, Err(e) => break 'defer_125 Err(e.into()) }, 0);
assert_eq!(&*(match rt::sys::stdio::Capture::stdout_text() { Ok(v) => v, Err(e) => break 'defer_125 Err(e.into()) }), &*rt::text(&[&"7\t", &real, &"\n"]));
// `--inodes -S -s`: real + a.txt + inner_link = 3; `-c` total is still 6.
rt::sys::stdio::Capture::clear_stdout();
assert_eq!(match run_words(&vec![Str::lit("--inodes"), Str::lit("-S"), Str::lit("-s"), Str::lit("-c"), real.clone()]) { Ok(v) => v, Err(e) => break 'defer_125 Err(e.into()) }, 0);
assert_eq!(&*(match rt::sys::stdio::Capture::stdout_text() { Ok(v) => v, Err(e) => break 'defer_125 Err(e.into()) }), &*rt::text(&[&"3\t", &real, &"\n6\ttotal\n"]));
// `--inodes` prints raw counts even with `-k`/`-B10` and honors `-h` / `-t`.
rt::sys::stdio::Capture::clear_stdout();
assert_eq!(match run_words(&vec![Str::lit("--inodes"), Str::lit("-s"), Str::lit("-B10"), real.clone()]) { Ok(v) => v, Err(e) => break 'defer_125 Err(e.into()) }, 0);
assert_eq!(&*(match rt::sys::stdio::Capture::stdout_text() { Ok(v) => v, Err(e) => break 'defer_125 Err(e.into()) }), &*rt::text(&[&"6\t", &real, &"\n"]));
rt::sys::stdio::Capture::clear_stdout();
assert_eq!(match run_words(&vec![Str::lit("--inodes"), Str::lit("-s"), Str::lit("-h"), real.clone()]) { Ok(v) => v, Err(e) => break 'defer_125 Err(e.into()) }, 0);
assert_eq!(&*(match rt::sys::stdio::Capture::stdout_text() { Ok(v) => v, Err(e) => break 'defer_125 Err(e.into()) }), &*rt::text(&[&"6\t", &real, &"\n"]));
rt::sys::stdio::Capture::clear_stdout();
assert_eq!(match run_words(&vec![Str::lit("--inodes"), Str::lit("-s"), Str::lit("-t"), Str::lit("7"), real.clone()]) { Ok(v) => v, Err(e) => break 'defer_125 Err(e.into()) }, 0);
assert_eq!(&*(match rt::sys::stdio::Capture::stdout_text() { Ok(v) => v, Err(e) => break 'defer_125 Err(e.into()) }), "");
// `--inodes` on single file root.
rt::sys::stdio::Capture::clear_stdout();
assert_eq!(match run_words(&vec![Str::lit("--inodes"), fa.clone()]) { Ok(v) => v, Err(e) => break 'defer_125 Err(e.into()) }, 0);
assert_eq!(&*(match rt::sys::stdio::Capture::stdout_text() { Ok(v) => v, Err(e) => break 'defer_125 Err(e.into()) }), &*rt::text(&[&"1\t", &fa, &"\n"]));
// `--time`: full subtree max mtime is `b.txt` (hardlinked! `2025-07-04 08:09`).
// With `-S -s -c`, `real` drops back to `a.txt` (`2024-03-15 10:20`), while `total` stays `2025-07-04 08:09`.
rt::sys::stdio::Capture::clear_stdout();
assert_eq!(match run_words(&vec![Str::lit("--time"), Str::lit("-s"), Str::lit("-b"), real.clone()]) { Ok(v) => v, Err(e) => break 'defer_125 Err(e.into()) }, 0);
assert_eq!(&*(match rt::sys::stdio::Capture::stdout_text() { Ok(v) => v, Err(e) => break 'defer_125 Err(e.into()) }), &*rt::text(&[&r_sz, &"\t2025-07-04 08:09\t", &real, &"\n"]));
rt::sys::stdio::Capture::clear_stdout();
assert_eq!(match run_words(&vec![Str::lit("--time"), Str::lit("-S"), Str::lit("-s"), Str::lit("-c"), Str::lit("-b"), real.clone()]) { Ok(v) => v, Err(e) => break 'defer_125 Err(e.into()) }, 0);
assert_eq!(&*(match rt::sys::stdio::Capture::stdout_text() { Ok(v) => v, Err(e) => break 'defer_125 Err(e.into()) }), &*rt::text(&[&expected_real_sep, &"\t2024-03-15 10:20\t", &real, &"\n", &r_sz, &"\t2025-07-04 08:09\ttotal\n"]));
// `--time` on single file root and combined with `--inodes`.
rt::sys::stdio::Capture::clear_stdout();
assert_eq!(match run_words(&vec![Str::lit("--inodes"), Str::lit("--time"), fa.clone()]) { Ok(v) => v, Err(e) => break 'defer_125 Err(e.into()) }, 0);
assert_eq!(&*(match rt::sys::stdio::Capture::stdout_text() { Ok(v) => v, Err(e) => break 'defer_125 Err(e.into()) }), &*rt::text(&[&"1\t2024-03-15 10:20\t", &fa, &"\n"]));
// Non-UTC local timezone via `Clock.zone_offset` (-05:00): `2024-03-15 10:20 UTC` -> `2024-03-15 05:20`.
{
let _layer_126 = FixedOffsetTestClock::provide();

let mut tb: Bytes = Bytes::new();
push_du_time(&mut tb, 1710498030);
assert_eq!(&*(match bytes_str(&tb) { Ok(v) => v, Err(e) => break 'defer_125 Err(e.into()) }), "2024-03-15 05:20");
}
// `-H d d/link` and `-H d d/flink`: scanning `d` records only the symlink's own inode, so
// passing the symlink as a later operand must follow it to the external target.
let inner_flink: Str = join_host_path(&real, "inner_flink");
let inner_broken: Str = join_host_path(&real, "inner_broken");
match run_cmd_ok("ln", &vec![Str::lit("-s"), fc.clone(), inner_flink.clone()]) { Ok(v) => v, Err(e) => break 'defer_125 Err(e.into()) };
match run_cmd_ok("ln", &vec![Str::lit("-s"), join_host_path(&root, "does-not-exist"), inner_broken.clone()]) { Ok(v) => v, Err(e) => break 'defer_125 Err(e.into()) };
rt::sys::stdio::Capture::clear_stdout();
assert_eq!(match run_words(&vec![Str::lit("-Hsb"), real.clone(), inner_link.clone()]) { Ok(v) => v, Err(e) => break 'defer_125 Err(e.into()) }, 0);
let hd_link: Str = match rt::sys::stdio::Capture::stdout_text() { Ok(v) => v, Err(e) => break 'defer_125 Err(e.into()) };
assert!(hd_link.contains(&*rt::text(&[&"\t", &real, &"\n"])) && hd_link.contains(&*rt::text(&[&"9\t", &inner_link, &"\n"])));
rt::sys::stdio::Capture::clear_stdout();
assert_eq!(match run_words(&vec![Str::lit("-Hsb"), real.clone(), inner_flink.clone()]) { Ok(v) => v, Err(e) => break 'defer_125 Err(e.into()) }, 0);
let hd_flink: Str = match rt::sys::stdio::Capture::stdout_text() { Ok(v) => v, Err(e) => break 'defer_125 Err(e.into()) };
assert!(hd_flink.contains(&*rt::text(&[&"\t", &real, &"\n"])) && hd_flink.contains(&*rt::text(&[&"9\t", &inner_flink, &"\n"])));
// `-H d d/broken`: broken symlink's own inode was recorded inside `d`, so it must still
// emit an error diagnostic and exit 1 instead of being silently skipped.
rt::sys::stdio::Capture::clear_stdout();
rt::sys::stdio::Capture::clear_stderr();
assert_eq!(match run_words(&vec![Str::lit("-Hsb"), real.clone(), inner_broken.clone()]) { Ok(v) => v, Err(e) => break 'defer_125 Err(e.into()) }, 1);
assert!((match rt::sys::stdio::Capture::stderr_text() { Ok(v) => v, Err(e) => break 'defer_125 Err(e.into()) }).contains(&*inner_broken));
// `-H file_link real` dedups `fc` against `other` when reversed too, and `-H olink outside`
// keeps the first operand.
rt::sys::stdio::Capture::clear_stdout();
assert_eq!(match run_words(&vec![Str::lit("-Hsb"), file_link.clone(), fc.clone()]) { Ok(v) => v, Err(e) => break 'defer_125 Err(e.into()) }, 0);
assert_eq!(&*(match rt::sys::stdio::Capture::stdout_text() { Ok(v) => v, Err(e) => break 'defer_125 Err(e.into()) }), &*rt::text(&[&"9\t", &file_link, &"\n"]));
rt::sys::stdio::Capture::clear_stdout();
assert_eq!(match run_words(&vec![Str::lit("-Hsb"), fc.clone(), file_link.clone()]) { Ok(v) => v, Err(e) => break 'defer_125 Err(e.into()) }, 0);
assert_eq!(&*(match rt::sys::stdio::Capture::stdout_text() { Ok(v) => v, Err(e) => break 'defer_125 Err(e.into()) }), &*rt::text(&[&"9\t", &fc, &"\n"]));
// Trailing slash on a file (or symlink to file) under `-H` / `-L` preserves ENOTDIR.
let trail_file: Str = rt::text(&[&fc, &"/"]);
let trail_link: Str = rt::text(&[&file_link, &"/"]);
assert_eq!((match run_words(&vec![Str::lit("-Hs"), trail_file.clone()]) { Ok(v) => v, Err(rt::OneOf4::C(IoError { .. })) => 1, Err(_) => 2, }), 1);
assert_eq!((match run_words(&vec![Str::lit("-Hs"), trail_link.clone()]) { Ok(v) => v, Err(rt::OneOf4::C(IoError { .. })) => 1, Err(_) => 2, }), 1);
assert_eq!((match run_words(&vec![Str::lit("-Ls"), trail_link.clone()]) { Ok(v) => v, Err(rt::OneOf4::C(IoError { .. })) => 1, Err(_) => 2, }), 1);
Ok(())
};
let _ = rt::os::remove_all(&root);
end_125__
}
});
}

#[test]
fn b75_push_du_time_handles_i64_min_and_i64_max_without_overflow() {
rt::testing::check(|| {
{
let _layer_133 = UtcTestClock::provide();

let mut lo: Bytes = Bytes::new();
push_du_time(&mut lo, i64::MIN);
let lo_s: Str = bytes_str(&lo)?;
// `std.i64.rem_floor(i64.MIN, 86400) == 30592` -> `08:29:52`.
assert!(lo_s.starts_with("-") && lo_s.ends_with(" 08:29"));
let mut hi: Bytes = Bytes::new();
push_du_time(&mut hi, i64::MAX);
let hi_s: Str = bytes_str(&hi)?;
// `std.i64.rem_floor(i64.MAX, 86400) == 55807` -> `15:30:07`.
assert!(hi_s.ends_with(" 15:30"));
Ok(())
}
});
}
