//! `apps/bgrep/fragments_tests.blood`.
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

pub fn fragment_matches_data(plan: FragmentPlan, data: &[u8]) -> bool {
let n: u64 = plan.count as u64;
if plan.is_and {
for i in 0..n {
if (partition_bits32(data, plan.reqs[i as usize].desc) & plan.reqs[i as usize].bit) == 0 {
return false;
}
}
true
} else {
for i in 0..n {
if (partition_bits32(data, plan.reqs[i as usize].desc) & plan.reqs[i as usize].bit) != 0 {
return true;
}
}
false
}
}

pub fn test_plan(args: &Vec<Str>) -> Result<Option<FragmentPlan>, rt::OneOf2<Fault, heme_regex::Refused>> {
let opts = parse_argv(args).map_err(rt::OneOf2::A)?;
Ok(fragment_plan_opts(&Engine::new(&opts).map_err(rt::OneOf2::B)?, query_no_unicode(&opts)))
}

#[test]
fn a_required_trigram_survives_every_byte_alignment_and_either_arm_of_a_choice() {
rt::testing::check(|| {
let Some(plan) = test_plan(&vec![Str::lit("foo|bar")])? else {
assert!(false);
return Ok(());
};
let mut data = Bytes::new();
for _i in 0u64..130 {
rt::push_byte(&mut data, b'x');
let pos = data.len() as u64;
rt::push_bytes(&mut data, b"foo");
assert!(fragment_matches_data(plan, &data));
data.truncate(pos as usize);
rt::push_bytes(&mut data, b"bar");
assert!(fragment_matches_data(plan, &data));
data.truncate(pos as usize);
}
assert!(!fragment_matches_data(plan, b"nothing here"));
Ok(())
});
}

#[test]
fn fragment_selection_uses_required_literals_inner_suffixes_folds_and_refuses_unsafe_nullable_arms() {
rt::testing::check(|| {
assert!(matches!(test_plan(&vec![Str::lit("foo[0-9]+")])?, Some(_)));
assert!(matches!(test_plan(&vec![Str::lit("-F"), Str::lit("a.b")])?, Some(_)));
assert!(matches!(test_plan(&vec![Str::lit("-F"), Str::lit("-e"), Str::lit("foo"), Str::lit("-e"), Str::lit("ba")])?, None));
assert!(matches!(test_plan(&vec![Str::lit("foo|b?")])?, None));
assert!(matches!(test_plan(&vec![Str::lit("a.*b")])?, None));
assert!(matches!(test_plan(&vec![Str::lit("[a-z]+")])?, None));
// Inner required literals & folded patterns are soundly extracted:
let Some(susp) = test_plan(&vec![Str::lit("[A-Z]+_SUSPEND")])? else {
assert!(false);
return Ok(());
};
assert!(fragment_matches_data(susp, b"PM_SUSPEND_MEM"));
assert!(!fragment_matches_data(susp, b"just ordinary c code"));
let Some(crbug) = test_plan(&vec![Str::lit("(?i)\\bTODO\\((?:crbug\\.com/\\d+|[a-zA-Z][\\w.-]*)\\)")])? else {
assert!(false);
return Ok(());
};
assert!(fragment_matches_data(crbug, b"// ToDo(crbug.com/12345)"));
assert!(fragment_matches_data(crbug, b"// todo(alice)"));
assert!(!fragment_matches_data(crbug, b"// nothing to do here"));
let Some(alt3) = test_plan(&vec![Str::lit("ERROR|WARN|FATAL")])? else {
assert!(false);
return Ok(());
};
assert!(fragment_matches_data(alt3, b"x ERROR y"));
assert!(fragment_matches_data(alt3, b"x WARN y"));
assert!(fragment_matches_data(alt3, b"x FATAL y"));
assert!(!fragment_matches_data(alt3, b"all good info"));
// Unicode fold orbits (`k`/`K`, `s`/`ſ`): safe suffix `elvin` / `tep` still matches Unicode twins!
let Some(kelv) = test_plan(&vec![Str::lit("(?i)kelvin")])? else {
assert!(false);
return Ok(());
};
assert!(fragment_matches_data(kelv, "Kelvin".as_bytes()));
assert!(fragment_matches_data(kelv, b"KELVIN"));
let Some(step) = test_plan(&vec![Str::lit("-i"), Str::lit("ſtep")])? else {
assert!(false);
return Ok(());
};
assert!(fragment_matches_data(step, "ſtep".as_bytes()));
assert!(fragment_matches_data(step, b"STEP"));
// Pure s/k folded short literals with no 3-byte safe run are refused.
assert!(matches!(test_plan(&vec![Str::lit("(?i)sks")])?, None));
assert!(matches!(test_plan(&vec![Str::lit("-i"), Str::lit("ks")])?, None));
Ok(())
});
}

#[test]
fn a_fragment_partition_records_other_windows_and_includes_the_final_trigram() {
rt::testing::check(|| {
let Some(first) = test_plan(&vec![Str::lit("TODO")])? else {
assert!(false);
return Ok(());
};
let Some(next) = test_plan(&vec![Str::lit("TOP")])? else {
assert!(false);
return Ok(());
};
let bits = partition_bits32(b"xxTOOTOP", next.reqs[0].desc);
assert!((bits & next.reqs[0].bit) != 0);
assert!(!fragment_matches_data(first, b"xxTOOTOP"));
assert_eq!(partition_bits32(b"TO", next.reqs[0].desc), 0);
Ok(())
});
}

#[test]
fn folded_trigram_partition_survives_every_byte_alignment_across_64_byte_simd_boundaries() {
rt::testing::check(|| {
let Some(plan) = test_plan(&vec![Str::lit("(?i)\\bTODO\\((?:crbug\\.com/\\d+|[a-zA-Z][\\w.-]*)\\)")])? else {
assert!(false);
return Ok(());
};
let mut data = Bytes::new();
for _i in 0u64..140 {
rt::push_byte(&mut data, b'z');
let pos = data.len() as u64;
rt::push_bytes(&mut data, b"tOdO(crbug.com/1)");
assert!(fragment_matches_data(plan, &data));
data.truncate(pos as usize);
}
assert!(!fragment_matches_data(plan, b"zzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzz"));
Ok(())
});
}

#[test]
fn per_row_integrity_tag_catches_single_bit_corruption_in_every_byte_of_a_64_byte_row() {
rt::testing::check(|| {
let mut row = Bytes::with_capacity(ROW_V2 as usize);
let bits: [u32; 8] = [0x11, 0x22, 0x33, 0x44, 0x55, 0x66, 0x77, 0x88];
push_row_v2(&mut row, 12345, 999_000_000_123, 999_000_000_456, 4096, 0x00FF, bits);
assert_eq!(row.len() as u64, ROW_V2);
assert!(row_tag_ok(&row, 0));
for byte_i in 0..ROW_V2 {
let mut corrupted = Bytes::with_capacity(ROW_V2 as usize);
rt::push_bytes(&mut corrupted, &row);
let sl = &mut corrupted[byte_i as usize..(byte_i + 1) as usize];
sl[0] = sl[0] ^ 1;
assert!(!row_tag_ok(&corrupted, 0));
}
Ok(())
});
}

#[test]
fn multi_slot_resolver_packs_4_benchmark_patterns_into_8_slots_with_zero_eviction_and_evicts_cleanly_on_9th() {
rt::testing::check(|| {
let Some(p1) = test_plan(&vec![Str::lit("TODO")])? else {
assert!(false);
return Ok(());
};
let Some(p2) = test_plan(&vec![Str::lit("(?i)\\bTODO\\((?:crbug\\.com/\\d+|[a-zA-Z][\\w.-]*)\\)")])? else {
assert!(false);
return Ok(());
};
let Some(p3) = test_plan(&vec![Str::lit("[A-Z]+_SUSPEND")])? else {
assert!(false);
return Ok(());
};
let Some(p4) = test_plan(&vec![Str::lit("ERROR|WARN|FATAL")])? else {
assert!(false);
return Ok(());
};
let Some(p5) = test_plan(&vec![Str::lit("XYZ123")])? else {
assert!(false);
return Ok(());
};
let mut c = FragmentCache { path: Str::new(), root: FileId { dev: 1, low: 1, high: 0 }, plan: p1, before: 100, written: 0, header_before: 0, row_count: 0, table_len: 0, table_mask: 0, rows_off: 0, dir_section_off: 0, dir_snap_ok: false, dir_filter_sig: 0, dir_has_loaded: false, dir_count: 0, dir_table_len: 0, dir_table_mask: 0, dir_blob_off: 0, dir_blob_end: 0, active_slot_count: 0, active_descs: [0u32; 8], evicted_mask: 0, has_loaded: false };
resolve_plan_slots(&mut c);
assert_eq!(c.evicted_mask, 0);
c.plan = p2;
resolve_plan_slots(&mut c);
assert_eq!(c.evicted_mask, 0);
c.plan = p3;
resolve_plan_slots(&mut c);
assert_eq!(c.evicted_mask, 0);
c.plan = p4;
resolve_plan_slots(&mut c);
assert_eq!(c.evicted_mask, 0);
assert_eq!(c.active_slot_count, 8);
// A 9th distinct bigram evicts a non-pinned slot cleanly and records it in `evicted_mask`.
c.plan = p5;
resolve_plan_slots(&mut c);
assert!(c.active_slot_count == 8 && c.evicted_mask != 0);
Ok(())
});
}

#[test]
fn fragmentaccum_matches_whole_file_partition_bits32_across_line_bounded_chunks() {
rt::testing::check(|| {
let Some(p) = test_plan(&vec![Str::lit("[A-Z]+_SUSPEND")])? else {
assert!(false);
return Ok(());
};
let mut c = FragmentCache { path: Str::new(), root: FileId { dev: 1, low: 1, high: 0 }, plan: p, before: 100, written: 0, header_before: 0, row_count: 0, table_len: 0, table_mask: 0, rows_off: 0, dir_section_off: 0, dir_snap_ok: false, dir_filter_sig: 0, dir_has_loaded: false, dir_count: 0, dir_table_len: 0, dir_table_mask: 0, dir_blob_off: 0, dir_blob_end: 0, active_slot_count: 0, active_descs: [0u32; 8], evicted_mask: 0, has_loaded: false };
resolve_plan_slots(&mut c);
let mut acc = FragmentAccum::begin(&c, b"", 0);
acc.feed(&c, b"alpha line one\n");
acc.feed(&c, b"PM_SUSPEND_MEM\n");
acc.feed(&c, b"omega trailing\n");
let whole: &[u8] = b"alpha line one\nPM_SUSPEND_MEM\nomega trailing\n";
for i in 0..c.plan.count as u64 {
let s: u64 = c.plan.reqs[i as usize].slot as u64;
assert_eq!(acc.bits[s as usize], partition_bits32(whole, c.plan.reqs[i as usize].desc));
}
Ok(())
});
}

#[test]
fn cache_switches_follow_command_line_order() {
rt::testing::check(|| {
let off: Vec<Str> = vec![Str::lit("--cache"), Str::lit("--no-cache"), Str::lit("foo")];
let on: Vec<Str> = vec![Str::lit("--no-cache"), Str::lit("--cache"), Str::lit("foo")];
assert!(parse_argv(&off)?.cache == Some(false));
assert!(parse_argv(&on)?.cache == Some(true));
Ok(())
});
}

#[test]
fn an_opted_in_walk_saves_mapped_file_and_directory_hits_and_rejects_stale_ones() {
rt::testing::check(|| {
{
let _layer_13 = rt::tasks::deterministic();
let _layer_14 = rt::sys::SystemFs::provide();
let _layer_15 = rt::sys::clock::Live::provide();
let _layer_16 = rt::sys::env::Test::provide();
let _layer_17 = rt::sys::stdio::Null::provide();

let tmp = rt::os::temp_dir("/tmp", "b2_bgrep_mapped")?;
let end_7__ = 'defer_7: {
rt::sys::env::Test::set("BGREP_CACHE_DIR", &rt::text(&[&tmp, &"/cache"]));
let root = rt::text(&[&tmp, &"/root"]);
let sub = rt::text(&[&root, &"/sub"]);
match rt::sys::fs::make_dir_all(&sub) { Ok(v) => v, Err(e) => break 'defer_7 Err(e.into()) };
let path = match t_text(&sub, "a", "bar\n") { Ok(v) => v, Err(e) => break 'defer_7 Err(e.into()) };
let mut opts = match t_opts(&[Str::lit("--cache"), Str::lit("--no-ignore"), Str::lit("foo"), root.clone()]) { Ok(v) => v, Err(e) => break 'defer_7 Err(e.into()) };
let engine = match Engine::new(&opts) { Ok(v) => v, Err(e) => break 'defer_7 Err(e.into()) };
// Cross only the fixture's current second, plus one coarse filesystem clock tick.
// Both the file and its directory must predate the real generation cutoff.
let now = rt::time::wall_ns() as u64;
rt::sys::clock::sleep(rt::time::nanos(1_000_000_000 - now % 1_000_000_000 + 10_000_000));
let (cold, empty) = open_fragments(&opts, &engine);
let end_8__ = 'defer_8: {
assert!(matches!(cold, Some(_)));
assert_eq!(empty.len(), 0);
opts.fragments = cold;
let mut totals = Totals { searches: 0, matched_files: 0, bytes: 0, lines: 0, matches: 0, bytes_printed: 0, elapsed_ns: 0 };
let mut sink = Bytes::new();
let mut ctx = Ctx::new(0, 0);
let result = match par_search_dir_cached(root.as_bytes(), RootPrefix::Keep, &None, &[], &opts, &engine, false, 2, SinkMode::Buffer, rt::ReadMap::view_of(&empty), &mut totals, &mut sink, &mut ctx) { Ok(v) => v, Err(e) => break 'defer_8 Err(e.into()) };
assert!(!result.had_error && !result.matched);
// Reopen with only the environment opt-in. A cold fallback cannot satisfy either hit.
rt::sys::env::Test::set("BGREP_CACHE", "1");
let env_opts = match t_opts(&[Str::lit("--no-ignore"), Str::lit("foo"), root.clone()]) { Ok(v) => v, Err(e) => break 'defer_8 Err(e.into()) };
let (warm, mapped) = open_fragments(&env_opts, &engine);
let end_9__ = 'defer_9: {
let Some(c) = &warm else {
assert!(false);
break 'defer_9 Ok(());
};
assert!(c.has_loaded && c.row_count == 1);
assert!(c.dir_has_loaded && c.dir_count == 1);
let bytes = rt::ReadMap::view_of(&mapped);
let dir = match rt::DirFd::open_dir(&sub) { Ok(v) => v, Err(e) => break 'defer_9 Err(e.into()) };
let mut dir_scope = Scoped::new(dir, rt::DirFd::close_quiet);
let dir = &mut *dir_scope;
let mut names = Bytes::new();
let mut subs: Vec<heme_walk::RawDirItem> = Vec::new();
let mut files: Vec<heme_walk::RawDirItem> = Vec::new();
assert!(probe_dir_snap(c, bytes, dir, c.dir_filter_sig, &mut names, &mut subs, &mut files));
assert!(files.len() == 1 && subs.is_empty());
let off = files[0].off as u64;
let len = files[0].len as u64;
assert!(&(&names)[off as usize..(off + len) as usize] == b"a");
assert!(matches!(probe_fragments(c, bytes, dir, &names, off, len), FragmentProbe::Skip));
// An in-place same-length edit invalidates only the row; adding a name invalidates the listing.
let fd = match rt::os::open(&path, rt::os::O_RDWR, 0) { Ok(v) => v, Err(e) => break 'defer_9 Err(e.into()) };
let end_10__ = 'defer_10: {
assert_eq!(match fd.pwrite(b"foo", 0) { Ok(v) => v, Err(e) => break 'defer_10 Err(e.into()) }, 3);
assert!(!matches!(probe_fragments(c, bytes, dir, &names, off, len), FragmentProbe::Skip));
assert!(probe_dir_snap(c, bytes, dir, c.dir_filter_sig, &mut names, &mut subs, &mut files));
let _ = match t_text(&sub, "b", "foo\n") { Ok(v) => v, Err(e) => break 'defer_10 Err(e.into()) };
assert!(!probe_dir_snap(c, bytes, dir, c.dir_filter_sig, &mut names, &mut subs, &mut files));
// A previous-generation DSN3 DirSnap section (with a valid header checksum) is discarded
// while the independently validated file-fragment rows still load.
let dir_off = c.dir_section_off;
let mut legacy = Bytes::with_capacity(bytes.len());
rt::push_bytes(&mut legacy, &bytes[..dir_off as usize]);
rt::push_bytes(&mut legacy, &0x334E5344u32.to_le_bytes());
rt::push_bytes(&mut legacy, &bytes[(dir_off + 4) as usize..(dir_off + 24) as usize]);
let legacy_crc = rt::hash::xxh64(&(&legacy)[dir_off as usize..(dir_off + 24) as usize], MAGIC_V2);
rt::push_bytes(&mut legacy, &legacy_crc.to_le_bytes());
rt::push_bytes(&mut legacy, &bytes[(dir_off + 32) as usize..bytes.len()]);
match rt::os::replace_file(&c.path, &legacy, Durability::RenameOnly) { Ok(v) => v, Err(e) => break 'defer_10 Err(e.into()) };
let (old_warm, old_mapped) = open_fragments(&env_opts, &engine);
let end_11__ = 'defer_11: {
let Some(old_c) = &old_warm else {
assert!(false);
break 'defer_11 Ok(());
};
assert!(old_c.has_loaded && old_c.row_count == 1);
assert!(!old_c.dir_has_loaded && old_c.dir_count == 0);
rt::sys::env::Test::set("BGREP_NO_CACHE", "1");
let (disabled, unused) = open_fragments(&opts, &engine);
let end_12__ = {
assert!(matches!(disabled, None) && unused.len() == 0);
Ok(())
};
{
let _ = rt::ReadMap::close(unused);

}
end_12__
};
rt::ReadMap::close(old_mapped).unwrap_or_else(|_| ());
end_11__
};
rt::os::close_quiet(fd);
end_10__
};
{
let _ = rt::ReadMap::close(mapped);

}
end_9__
};
{
let _ = rt::ReadMap::close(empty);

}
end_8__
};
t_cleanup(&tmp);
end_7__
}
});
}

#[test]
fn dirsnap_filter_signature_stamps_parent_ignores_and_worktree_excludes_from_relative_roots() {
rt::testing::check(|| {
{
let _layer_19 = rt::sys::SystemFs::provide();
let _layer_20 = EmptyEnv::provide();

let root: Str = rt::os::temp_dir("/tmp", "b2_bgrep_dsig")?;
let end_18__ = 'defer_18: {
let sub: Str = rt::path::join(&root, "sub");
match rt::sys::fs::make_dir_all(&sub) { Ok(v) => v, Err(e) => break 'defer_18 Err(e.into()) };
match rt::sys::fs::make_dir_all(&rt::path::join(&root, ".git/info")) { Ok(v) => v, Err(e) => break 'defer_18 Err(e.into()) };
match rt::sys::fs::write(&rt::path::join(&root, ".gitignore"), &text("a\n")) { Ok(v) => v, Err(e) => break 'defer_18 Err(e.into()) };
let opts: Options = match argv_opts(&[Str::lit("foo")]) { Ok(v) => v, Err(e) => break 'defer_18 Err(e.into()) };
// No file is inside the racy window, so every stamp is trusted.
let never: u64 = 0xFFFF_FFFF_FFFF_FFFF;
// `sub` (as for `bgrep foo sub`) and `.` from inside it resolve to the absolute root.
let (ok_rel, s_rel) = compute_dir_filter_sig_at(&opts, b"sub", root.as_bytes(), never);
let (ok_dot, s_dot) = compute_dir_filter_sig_at(&opts, b".", sub.as_bytes(), never);
let (ok_abs, s_abs) = compute_dir_filter_sig_at(&opts, sub.as_bytes(), b"", never);
assert!(ok_rel && ok_dot && ok_abs && s_rel == s_abs && s_dot == s_abs);
// Ignore-file glob case folding changes which paths a listing keeps, so it keys the signature.
let ci: Options = match argv_opts(&[Str::lit("--ignore-file-case-insensitive"), Str::lit("foo")]) { Ok(v) => v, Err(e) => break 'defer_18 Err(e.into()) };
let (ok_ci, s_ci) = compute_dir_filter_sig_at(&ci, sub.as_bytes(), b"", never);
assert!(ok_ci && s_ci != s_abs);
// A non-UTF-8 root never trusts DirSnap: it cannot be canonicalized like the walker's root.
let raw_root: Vec<u8> = vec![47, 116, 109, 112, 47, 0xFF];
let (ok_raw, _) = compute_dir_filter_sig_at(&opts, &raw_root, b"", never);
assert!(!ok_raw);
// A relative root with no absolute working directory never trusts DirSnap.
let (ok_nocwd, _) = compute_dir_filter_sig_at(&opts, b"sub", b"", never);
assert!(!ok_nocwd);
// A parent `.gitignore` edit invalidates a relative root.
match rt::sys::fs::write(&rt::path::join(&root, ".gitignore"), &text("a\nb\n")) { Ok(v) => v, Err(e) => break 'defer_18 Err(e.into()) };
let (ok2, s2) = compute_dir_filter_sig_at(&opts, b"sub", root.as_bytes(), never);
let (_, s2_dot) = compute_dir_filter_sig_at(&opts, b".", sub.as_bytes(), never);
assert!(ok2 && s2 != s_rel && s2_dot == s2);
// So does a parent `.git/info/exclude`, and a new `.git` boundary right at the root.
match rt::sys::fs::write(&rt::path::join(&root, ".git/info/exclude"), &text("x\n")) { Ok(v) => v, Err(e) => break 'defer_18 Err(e.into()) };
let (_, s3) = compute_dir_filter_sig_at(&opts, b".", sub.as_bytes(), never);
assert!(s3 != s2);
match rt::sys::fs::make_dir_all(&rt::path::join(&sub, ".git")) { Ok(v) => v, Err(e) => break 'defer_18 Err(e.into()) };
let (_, s4) = compute_dir_filter_sig_at(&opts, b".", sub.as_bytes(), never);
assert!(s4 != s3);
// A linked worktree's `.git` pointer file leads to the shared `commondir` exclude.
let main_git: Str = rt::path::join(&root, "main/.git");
match rt::sys::fs::make_dir_all(&rt::path::join(&main_git, "info")) { Ok(v) => v, Err(e) => break 'defer_18 Err(e.into()) };
match rt::sys::fs::make_dir_all(&rt::path::join(&main_git, "worktrees/wt")) { Ok(v) => v, Err(e) => break 'defer_18 Err(e.into()) };
match rt::sys::fs::write(&rt::path::join(&main_git, "worktrees/wt/commondir"), &text("../..\n")) { Ok(v) => v, Err(e) => break 'defer_18 Err(e.into()) };
let wt: Str = rt::path::join(&root, "wt");
match rt::sys::fs::make_dir_all(&wt) { Ok(v) => v, Err(e) => break 'defer_18 Err(e.into()) };
match rt::sys::fs::write(&rt::path::join(&wt, ".git"), &text(&rt::text(&[&"gitdir: ", &main_git, &"/worktrees/wt\n"]))) { Ok(v) => v, Err(e) => break 'defer_18 Err(e.into()) };
let (ok_w1, w1) = compute_dir_filter_sig_at(&opts, b".", wt.as_bytes(), never);
match rt::sys::fs::write(&rt::path::join(&main_git, "info/exclude"), &text("secret\n")) { Ok(v) => v, Err(e) => break 'defer_18 Err(e.into()) };
let (ok_w2, w2) = compute_dir_filter_sig_at(&opts, b".", wt.as_bytes(), never);
assert!(ok_w1 && ok_w2 && w1 != w2);
// `--no-ignore-parent` drops parent rules but keeps the ancestor `.git` boundary.
let np: Options = match argv_opts(&[Str::lit("--no-ignore-parent"), Str::lit("foo")]) { Ok(v) => v, Err(e) => break 'defer_18 Err(e.into()) };
let (_, n1) = compute_dir_filter_sig_at(&np, b"sub", root.as_bytes(), never);
match rt::sys::fs::write(&rt::path::join(&root, ".gitignore"), &text("a\nb\nc\n")) { Ok(v) => v, Err(e) => break 'defer_18 Err(e.into()) };
let (_, n2) = compute_dir_filter_sig_at(&np, b"sub", root.as_bytes(), never);
assert_eq!(n1, n2);
Ok(())
};
t_cleanup(&root);
end_18__
}
});
}

#[test]
fn the_cache_directory_keeps_at_most_cache_max_files_generations_and_drops_pre_v2_files() {
rt::testing::check(|| {
{
let _layer_25 = rt::sys::SystemFs::provide();

let dir: Str = rt::os::temp_dir("/tmp", "b2_bgrep_prune")?;
let end_21__ = 'defer_21: {
for i in 0u64..40 {
match rt::sys::fs::write(&rt::text(&[&dir, &"/fragments-1-", &i, &".v2.bin"]), &text("x")) { Ok(v) => v, Err(e) => break 'defer_21 Err(e.into()) };
}
match rt::sys::fs::write(&rt::text(&[&dir, &"/fragments-1-900.bin"]), &text("old")) { Ok(v) => v, Err(e) => break 'defer_21 Err(e.into()) };
match rt::sys::fs::write(&rt::text(&[&dir, &"/unrelated.bin"]), &text("keep")) { Ok(v) => v, Err(e) => break 'defer_21 Err(e.into()) };
match rt::sys::fs::make_dir_all(&rt::text(&[&dir, &"/fragments-dir.v2.bin"])) { Ok(v) => v, Err(e) => break 'defer_21 Err(e.into()) };
let keep: Str = rt::text(&[&dir, &"/fragments-1-7.v2.bin"]);
prune_cache_dir(&dir, &keep);
let mut gens: u64 = 0;
for ent in (match rt::sys::fs::list(&dir) { Ok(v) => v, Err(e) => break 'defer_21 Err(e.into()) }).iter() {
if matches!(ent.kind, FileKind::File) && ent.name.ends_with(".v2.bin") {
gens += 1;
}
}
assert_eq!(gens, CACHE_MAX_FILES);
assert!((match rt::sys::fs::exists(&keep) { Ok(v) => v, Err(e) => break 'defer_21 Err(e.into()) }));
assert!(!(match rt::sys::fs::exists(&rt::text(&[&dir, &"/fragments-1-900.bin"])) { Ok(v) => v, Err(e) => break 'defer_21 Err(e.into()) }));
assert!((match rt::sys::fs::exists(&rt::text(&[&dir, &"/unrelated.bin"])) { Ok(v) => v, Err(e) => break 'defer_21 Err(e.into()) }) && (match rt::sys::fs::exists(&rt::text(&[&dir, &"/fragments-dir.v2.bin"])) { Ok(v) => v, Err(e) => break 'defer_21 Err(e.into()) }));
// Under the cap, nothing is removed.
prune_cache_dir(&dir, &keep);
let mut again: u64 = 0;
for ent in (match rt::sys::fs::list(&dir) { Ok(v) => v, Err(e) => break 'defer_21 Err(e.into()) }).iter() {
if matches!(ent.kind, FileKind::File) && ent.name.ends_with(".v2.bin") {
again += 1;
}
}
assert_eq!(again, CACHE_MAX_FILES);
Ok(())
};
t_cleanup(&dir);
end_21__
}
});
}

pub(crate) fn make_dir_snap_blob(ino: u64, mtime: u64, ctime: u64, dig_sig: u64, n_subs: u32, n_files: u32, payload: &[u8]) -> Bytes {
let mut out: Bytes = Bytes::with_capacity((DIR_HEADER + 4 + DIR_REC_HDR + payload.len() as u64) as usize);
for _i in 0..DIR_HEADER {
rt::push_byte(&mut out, 0);
}
rt::push_bytes(&mut out, &1u32.to_le_bytes());
let names_len: u32 = payload.len() as u64 as u32;
let tag: u32 = compute_dir_tag(ino, mtime, ctime, dig_sig, n_subs, n_files, names_len, payload);
rt::push_bytes(&mut out, &ino.to_le_bytes());
rt::push_bytes(&mut out, &mtime.to_le_bytes());
rt::push_bytes(&mut out, &ctime.to_le_bytes());
rt::push_bytes(&mut out, &dig_sig.to_le_bytes());
rt::push_bytes(&mut out, &n_subs.to_le_bytes());
rt::push_bytes(&mut out, &n_files.to_le_bytes());
rt::push_bytes(&mut out, &names_len.to_le_bytes());
rt::push_bytes(&mut out, &tag.to_le_bytes());
rt::push_bytes(&mut out, payload);
out
}

pub(crate) fn make_dir_snap_cache(dev: u64, ino: u64, cutoff: u64, blob_end: u64, plan: FragmentPlan, loaded: bool) -> FragmentCache {
FragmentCache { path: Str::new(), root: FileId { dev, low: ino, high: 0 }, plan, before: cutoff, written: cutoff, header_before: cutoff, row_count: 0, table_len: 0, table_mask: 0, rows_off: 0, dir_section_off: 0, dir_snap_ok: true, dir_filter_sig: 0, dir_has_loaded: loaded, dir_count: 1, dir_table_len: 1, dir_table_mask: 0, dir_blob_off: DIR_HEADER + 4, dir_blob_end: blob_end, active_slot_count: 0, active_descs: [0u32; 8], evicted_mask: 0, has_loaded: false }
}

pub(crate) fn seed_stale_dir_items(subs: &mut Vec<heme_walk::RawDirItem>, files: &mut Vec<heme_walk::RawDirItem>) {
subs.clear();
files.clear();
subs.push(heme_walk::RawDirItem { off: 0, len: 1, kind: FileKind::Dir, hidden: false, ino: 0, meta: heme_walk::BulkMeta { present: false, size: 0, disk: 0, mtime_ns: 0, mode: 0 } });
files.push(heme_walk::RawDirItem { off: 0, len: 1, kind: FileKind::File, hidden: false, ino: 0, meta: heme_walk::BulkMeta { present: false, size: 0, disk: 0, mtime_ns: 0, mode: 0 } });
}

#[test]
fn probe_dir_snap_clears_pre_populated_subs_and_kept_files_on_every_false_return() {
rt::testing::check(|| {
if !cfg!(target_os = "linux") && !cfg!(target_os = "macos") {
return Ok(());
}
{
let _layer_28 = rt::sys::SystemFs::provide();

let Some(plan) = test_plan(&vec![Str::lit("TODO")])? else {
assert!(false);
return Ok(());
};
let tmp: Str = rt::os::temp_dir("/tmp", "b2_bgrep_snap_clr")?;
let end_27__ = 'defer_27: {
let dir: DirFd = match rt::DirFd::open_dir(&tmp) { Ok(v) => v, Err(e) => break 'defer_27 Err(e.into()) };
let mut dir_scope = Scoped::new(dir, rt::DirFd::close_quiet);
let dir = &mut *dir_scope;
let st = match dir.borrow().fstat() { Ok(v) => v, Err(e) => break 'defer_27 Err(e.into()) };
let dev: u64 = rt::sys::stat_dev(st);
let ino: u64 = rt::sys::stat_ino(st);
let Some(mtime) = stamp(rt::sys::stat_mtime(st)) else {
assert!(false);
break 'defer_27 Ok(());
};
let Some(ctime) = stamp(rt::sys::stat_ctime(st)) else {
assert!(false);
break 'defer_27 Ok(());
};
let cutoff: u64 = (if mtime > ctime {
mtime
} else {
ctime
}) + 1;
let sig: u64 = 0x1234_5678;
let mut names: Bytes = Bytes::new();
let mut subs: Vec<heme_walk::RawDirItem> = Vec::new();
let mut files: Vec<heme_walk::RawDirItem> = Vec::new();
// Sanity check: a well-formed record succeeds and populates both vectors.
let good: Bytes = make_dir_snap_blob(ino, mtime, ctime, sig, 1, 1, b"sub\x00file\x00");
let c_good: FragmentCache = make_dir_snap_cache(dev, ino, cutoff, good.len() as u64, plan, true);
seed_stale_dir_items(&mut subs, &mut files);
assert!(probe_dir_snap(&c_good, &good, dir, sig, &mut names, &mut subs, &mut files));
assert!(subs.len() == 1 && files.len() == 1 && &names == b"sub\x00file\x00");
// Early miss: unloaded cache.
let c_off: FragmentCache = make_dir_snap_cache(dev, ino, cutoff, good.len() as u64, plan, false);
seed_stale_dir_items(&mut subs, &mut files);
assert!(!probe_dir_snap(&c_off, &good, dir, sig, &mut names, &mut subs, &mut files));
assert!(subs.is_empty() && files.is_empty());
// Early miss: filter signature mismatch.
seed_stale_dir_items(&mut subs, &mut files);
assert!(!probe_dir_snap(&c_good, &good, dir, sig + 1, &mut names, &mut subs, &mut files));
assert!(subs.is_empty() && files.is_empty());
// Post-tag failure mid-subs loop after pushing the first valid subdirectory.
let bad_sub: Bytes = make_dir_snap_blob(ino, mtime, ctime, sig, 2, 1, b"ok\x00no_nul");
let c_bs: FragmentCache = make_dir_snap_cache(dev, ino, cutoff, bad_sub.len() as u64, plan, true);
seed_stale_dir_items(&mut subs, &mut files);
assert!(!probe_dir_snap(&c_bs, &bad_sub, dir, sig, &mut names, &mut subs, &mut files));
assert!(subs.is_empty() && files.is_empty());
// Post-tag failure mid-files loop (empty NUL frame after one valid sub and one valid file).
let bad_file: Bytes = make_dir_snap_blob(ino, mtime, ctime, sig, 1, 2, b"ok\x00a\x00\x00");
let c_bf: FragmentCache = make_dir_snap_cache(dev, ino, cutoff, bad_file.len() as u64, plan, true);
seed_stale_dir_items(&mut subs, &mut files);
assert!(!probe_dir_snap(&c_bf, &bad_file, dir, sig, &mut names, &mut subs, &mut files));
assert!(subs.is_empty() && files.is_empty());
// Post-tag failure: truncated before expected file entry.
let trunc_file: Bytes = make_dir_snap_blob(ino, mtime, ctime, sig, 1, 1, b"ok\x00");
let c_tf: FragmentCache = make_dir_snap_cache(dev, ino, cutoff, trunc_file.len() as u64, plan, true);
seed_stale_dir_items(&mut subs, &mut files);
assert!(!probe_dir_snap(&c_tf, &trunc_file, dir, sig, &mut names, &mut subs, &mut files));
assert!(subs.is_empty() && files.is_empty());
// Post-tag failure: trailing bytes after all declared entries.
let trailing: Bytes = make_dir_snap_blob(ino, mtime, ctime, sig, 1, 1, b"ok\x00a\x00extra");
let c_tr: FragmentCache = make_dir_snap_cache(dev, ino, cutoff, trailing.len() as u64, plan, true);
seed_stale_dir_items(&mut subs, &mut files);
assert!(!probe_dir_snap(&c_tr, &trailing, dir, sig, &mut names, &mut subs, &mut files));
assert!(subs.is_empty() && files.is_empty());
Ok(())
};
t_cleanup(&tmp);
end_27__
}
});
}

#[test]
fn fragment_root_id_rejects_unavailable_and_128_bit_high_word_fileids() {
rt::testing::check(|| {
assert!(matches!(fragment_root_id(rt::sys::stat_meta(rt::sys::zero_stat()).file_id()), None));
assert!(matches!(fragment_root_id(Some(FileId { dev: 7, low: 0, high: 1 })), None));
assert!(matches!(fragment_root_id(Some(FileId { dev: 7, low: 9, high: 1 })), None));
let ok = FileId { dev: 7, low: 9, high: 0 };
assert!(fragment_root_id(Some(ok)) == Some(ok));
Ok(())
});
}
