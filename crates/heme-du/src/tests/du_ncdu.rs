//! `apps/bdu/du_ncdu_tests.blood`.
use crate::*;
#[allow(unused_imports)]
use crate::tests_cli_path_fidelity::*;
#[allow(unused_imports)]
use crate::tests_du_cli::*;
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

#[test]
fn ncdu_export_import_round_trips_quotes_backslashes_and_firmlink_exclude_label() {
rt::testing::check(|| {
let mut t: Tree = Tree::new("/esc", "/esc", 7, 4096, 4096, 1700000000);
let mut nb: Bytes = Bytes::new();
let mut es: Vec<RawEntry> = Vec::new();
es.push(mk_entry(&mut nb, "a\"b\\c.txt", EntryKind::File, 4096, 42, 7, 55, 1));
let mut frm: RawEntry = mk_entry(&mut nb, "DataFirm", EntryKind::Dir, 0, 0, 8, 99, 2);
frm.exclude = ExcludeKind::Firmlink;
es.push(frm);
let _ = apply_span_dirs(&mut t, zero_own(7), &es, &nb, ROOT_ID);
let mut buf: Bytes = Bytes::new();
export_ncdu_mem(&t, 1700000000, &mut buf);
assert!(bytes_str(&buf)?.contains("\"excluded\":\"frmlink\""));
let imp: Tree = import_ncdu(&buf)?;
assert_eq!(&*imp.name_of(imp.children[0]), "a\"b\\c.txt");
assert!(matches!(imp.nodes[imp.children[1].raw as u64 as usize].flags.exclude(), ExcludeKind::Firmlink));
assert_eq!(imp.nodes[0].asize, 4138);
Ok(())
});
}

#[test]
fn streaming_export_ncdu_to_matches_in_memory_export_ncdu_byte_for_byte() {
rt::testing::check(|| {
{
let _layer_4 = rt::sys::SystemEnv::provide();
let _layer_5 = rt::sys::SystemFs::provide();
let _layer_6 = rt::sys::SystemStdio::provide();

let dir: Str = fresh_dir("stream-exp")?;
let end_1__ = 'defer_1: {
let mut t: Tree = Tree::new("/st", "/st", 3, 4096, 4096, 1700000000);
let mut nb: Bytes = Bytes::new();
let mut es: Vec<RawEntry> = Vec::new();
for i in 0..1500u64 {
es.push(mk_entry(&mut nb, &rt::text(&[&"entry_number_", &i, &"_with_padding_name.blood"]), EntryKind::File, 4096, i * 17, 3, i + 10, 1));
}
let _ = apply_span_dirs(&mut t, zero_own(3), &es, &nb, ROOT_ID);
let mut mem_out: Bytes = Bytes::new();
export_ncdu_mem(&t, 1700000000, &mut mem_out);
assert!(mem_out.len() as u64 > rt::io::STDOUT_BUFFER_BYTES);
let out_path: Str = rt::text(&[&dir, &"/out.json"]);
match export_ncdu_to(&t, 1700000000, &out_path) { Ok(v) => v, Err(e) => break 'defer_1 Err(e.into()) };
let mut file_out: Bytes = Bytes::new();
match rt::sys::fs::read_into(&out_path, &mut file_out) { Ok(v) => v, Err(e) => break 'defer_1 Err(e.into()) };
assert_eq!(file_out.len() as u64, mem_out.len() as u64);
for i in 0..mem_out.len() as u64 {
assert_eq!(file_out[i as usize], mem_out[i as usize]);
}
Ok(())
};
let _ = rt::sys::fs::remove_tree(&dir);
end_1__
}
});
}

#[test]
fn p1_1_p2_8_ncdu_import_o_n_linear_rollup_depth_cap_4096_strict_validation_excluded_subtrees_single_file_read_error_and_sy() {
rt::testing::check(|| {
// 1. Deep 2000-level nested ncdu imports accurately in linear time (no O(D^2) blowup).
let d_ok: u64 = 2000;
let mut deep_ok: Bytes = Bytes::with_capacity((d_ok * 16 + 64) as usize);
rt::push_bytes(&mut deep_ok, "[1,0,{},".as_bytes());
for _i in 0..d_ok {
rt::push_bytes(&mut deep_ok, "[{\"name\":\"d\",\"dsize\":4096},".as_bytes());
}
rt::push_bytes(&mut deep_ok, "{\"name\":\"f\",\"asize\":7,\"dsize\":8192}".as_bytes());
for _i in 0..d_ok {
rt::push_byte(&mut deep_ok, b']');
}
rt::push_byte(&mut deep_ok, b']');
let t0: u64 = now_ns();
let dt: Tree = import_ncdu(&deep_ok)?;
assert!(((now_ns() - t0) / 1_000_000) < 1000);
assert!(dt.dir_count == d_ok && dt.file_count == 1);
assert!(dt.nodes[0].asize == 7 && dt.nodes[0].dsize == d_ok * 4096 + 8192);
// 2. Nesting > 4096 fails cleanly with NcduError.
let d_bad: u64 = 4097;
let mut deep_bad: Bytes = Bytes::with_capacity((d_bad * 14 + 64) as usize);
rt::push_bytes(&mut deep_bad, "[1,0,{},".as_bytes());
for _i in 0..d_bad {
rt::push_bytes(&mut deep_bad, "[{\"name\":\"d\"},".as_bytes());
}
rt::push_bytes(&mut deep_bad, "{\"name\":\"f\"}".as_bytes());
for _i in 0..d_bad {
rt::push_byte(&mut deep_bad, b']');
}
rt::push_byte(&mut deep_bad, b']');
let cap_res: Result<Tree, NcduError> = import_ncdu(&deep_bad);
match cap_res {
Err(error) => { assert!(error.msg.contains("4096")); },
Ok(..) => { assert!(false); },
}
// 3. Reject negative minor/asize/dsize/ino/nlink/dev, non-object metadata, empty/missing/NUL names.
let bad_inputs: [Str; 11] = [Str::lit("[1,-1,{},[{\"name\":\"/\"}]]"), Str::lit("[1,0,[],[{\"name\":\"/\"}]]"), Str::lit("[1,0,{},[{\"name\":\"/\"},{\"name\":\"a\",\"asize\":-1}]]"), Str::lit("[1,0,{},[{\"name\":\"/\"},{\"name\":\"a\",\"dsize\":-4096}]]"), Str::lit("[1,0,{},[{\"name\":\"/\"},{\"name\":\"a\",\"ino\":-1}]]"), Str::lit("[1,0,{},[{\"name\":\"/\"},{\"name\":\"a\",\"nlink\":-2}]]"), Str::lit("[1,0,{},[{\"name\":\"/\"},{\"name\":\"a\",\"dev\":-3}]]"), Str::lit("[1,0,{},[{\"name\":\"\"}]]"), Str::lit("[1,0,{},[{}]]"), Str::lit("[1,0,{},[{\"name\":\"/\"},{\"name\":\"\"}]]"), Str::lit("[1,0,{},[{\"name\":\"/\"},{\"name\":\"a\\u0000b.txt\",\"asize\":1}]]")];
for i in 0..11u64 {
let mut b: Bytes = Bytes::new();
rt::push_bytes(&mut b, bad_inputs[i as usize].as_bytes());
assert!(matches!(import_ncdu(&b), Err(..)));
}
// 4. Negative mtime IS allowed.
let mut neg_mt: Bytes = Bytes::new();
rt::push_bytes(&mut neg_mt, "[1,0,{},[{\"name\":\"/\",\"mtime\":-86400},{\"name\":\"old\",\"asize\":10,\"dsize\":4096,\"mtime\":-1}]]".as_bytes());
let nmt: Tree = import_ncdu(&neg_mt)?;
assert!(nmt.file_count == 1 && nmt.nodes[0].asize == 10);
// 5. Children inside an "excluded" dir do NOT contribute to totals, counts, or top_files.
let mut exb: Bytes = Bytes::new();
rt::push_bytes(&mut exb, "[1,0,{},[{\"name\":\"/\"},[{\"name\":\"ex\",\"excluded\":\"pattern\",\"asize\":500,\"dsize\":4096},{\"name\":\"secret\",\"asize\":99999,\"dsize\":99999},[{\"name\":\"sub\"},{\"name\":\"deep\",\"asize\":88888,\"dsize\":88888}]]]]".as_bytes());
let ext: Tree = import_ncdu(&exb)?;
assert!(ext.nodes[0].dsize == 0 && ext.nodes[0].asize == 0);
assert!(ext.file_count == 0 && ext.dir_count == 1 && ext.excluded_count == 1);
assert_eq!(collect_top_rows(&ext, ReportOpts::default(), RowFilter::All, None).len() as u64, 0);
// 6. Single-file root with read_error:true sets error_count = 1.
let mut sfr: Bytes = Bytes::new();
rt::push_bytes(&mut sfr, "[1,0,{},{\"name\":\"/locked.bin\",\"asize\":0,\"dsize\":0,\"read_error\":true}]".as_bytes());
let sft: Tree = import_ncdu(&sfr)?;
assert!(sft.error_count == 1 && sft.file_count == 1 && sft.dir_count == 0);
// 7. Symlink roundtrip via "symlink":true AND ncdu -e "mode" (0o120777 = 41471), while plain notreg stays Other.
let mut syb: Bytes = Bytes::new();
rt::push_bytes(&mut syb, "[1,0,{},[{\"name\":\"/\"},{\"name\":\"l1\",\"asize\":5,\"notreg\":true,\"symlink\":true},{\"name\":\"l2\",\"asize\":6,\"notreg\":true,\"mode\":41471},{\"name\":\"fifo\",\"notreg\":true}]]".as_bytes());
let syt: Tree = import_ncdu(&syb)?;
assert!(syt.symlink_count == 2 && syt.file_count == 0);
let mut reexp: Bytes = Bytes::new();
export_ncdu_mem(&syt, 1700000000, &mut reexp);
let syt2: Tree = import_ncdu(&reexp)?;
assert!(syt2.symlink_count == 2 && syt2.file_count == 0);
Ok(())
});
}

#[test]
fn single_file_ncdu_export_is_a_v1_directory_array_and_round_trips_fail_first() {
rt::testing::check(|| {
let mut src: Bytes = Bytes::new();
rt::push_bytes(&mut src, "[1,0,{},{\"name\":\"/tmp/bdu-solo/solo.bin\",\"asize\":5000,\"dsize\":4096}]".as_bytes());
let ft: Tree = import_ncdu(&src)?;
assert!(!ft.is_dir(ROOT_ID));
let mut buf: Bytes = Bytes::new();
export_ncdu_mem(&ft, 1700000000, &mut buf);
let txt: Str = bytes_str(&buf)?;
assert!(txt.contains("},[{\"name\":\"/tmp/bdu-solo\"},{\"name\":\"solo.bin\""));
assert!(txt.contains("\"asize\":5000") && txt.contains("\"dsize\":4096"));
let imp: Tree = import_ncdu(&buf)?;
assert!(imp.is_dir(ROOT_ID) && imp.dir_count == 1 && imp.file_count == 1);
assert!(imp.nodes[0].asize == 5000 && imp.nodes[0].dsize == 4096);
assert!(matches!(find_child(&imp, ROOT_ID, "solo.bin"), Some(_)));
Ok(())
});
}

#[test]
fn issue_259_ncdu_import_reads_non_utf_8_names_as_bytes_json_stays_utf_8_paths_only_keeps_them_exact() {
rt::testing::check(|| {
let mut b: Bytes = Bytes::with_capacity(160);
rt::push_bytes(&mut b, "[1,0,{},[{\"name\":\"r\"},{\"name\":\"bad".as_bytes());
rt::push_byte(&mut b, 0xFF);
rt::push_bytes(&mut b, "name.txt\",\"asize\":10,\"dsize\":10},{\"name\":\"c".as_bytes());
rt::push_byte(&mut b, 0x80);
rt::push_bytes(&mut b, "tl\",\"asize\":20,\"dsize\":20}]]".as_bytes());
let t: Tree = import_ncdu(&b)?;
assert!(t.file_count == 2 && t.dir_count == 1);
let cid: NodeId = t.children[0];
// Raw bytes are kept in the name slab; the `str` rendering is lossy, never invalid.
let no: u64 = t.nodes[cid.raw as u64 as usize].name_off.raw as u64;
assert!(t.nodes[cid.raw as u64 as usize].name_len as u64 > 4);
assert_eq!(t.names.bytes[(no + 3) as usize], 0xFF);
assert!(t.name_of(cid).contains("bad") && rt::bytes::is_valid_utf8(t.name_of(cid).as_bytes()));
// `--paths-only` writes the exact bytes the export named, with no trap: the replacement
// characters a display layer uses would lose the name here.
let mut ro: ReportOpts = ReportOpts::default();
ro.paths_only = true;
ro.top = Some(10);
let mut p: Bytes = Bytes::new();
render_paths(&t, ro, &mut p);
let praw = &p[..];
let saw_ff: bool = 'find_12: { for i in 0..praw.len() as u64 {
if praw[i as usize] == 0xFF {
break 'find_12 true;
}
}
false
 };
let saw_80: bool = 'find_14: { for i in 0..praw.len() as u64 {
if praw[i as usize] == 0x80 {
break 'find_14 true;
}
}
false
 };
assert!(saw_ff && saw_80 && praw[praw.len() - 1] == 10);
// `--json` is always valid UTF-8: a `0xFF` name renders as U+FFFD instead of emitting the
// byte, and the document still parses as one JSON value.
let mut j: Bytes = Bytes::new();
render_json(&t, ReportOpts::default(), &mut j);
assert!(rt::bytes::is_valid_utf8(&j));
let jtxt: Str = bytes_str(&j)?;
assert!(jtxt.contains("\"bad") && jtxt.contains("name.txt"));
let mut jat: u64 = 0;
rt::json::skip_value(&j, &mut jat)?;
assert!(jat == j.len() as u64 - 1 && j[j.len() - 1] == 10);
let mut h: Bytes = Bytes::new();
render_human(&t, ReportOpts::default(), &mut h);
assert!(bytes_str(&h)?.contains("bad"));
// The root name is a `str` too: a non-UTF-8 root must not mint one. Display replaces the
// byte, `--paths-only` still prints it, and `--json`'s `"root"` stays valid UTF-8.
let mut rb: Bytes = Bytes::with_capacity(96);
rt::push_bytes(&mut rb, "[1,0,{},[{\"name\":\"r".as_bytes());
rt::push_byte(&mut rb, 0xFF);
rt::push_bytes(&mut rb, "oot\"},{\"name\":\"a.txt\",\"asize\":1,\"dsize\":1}]]".as_bytes());
let rt: Tree = import_ncdu(&rb)?;
assert!(rt::bytes::is_valid_utf8(rt.root_path.as_bytes()));
assert!(!rt.root_raw.is_empty() && rt.root_raw[1] == 0xFF);
let mut rj: Bytes = Bytes::new();
render_json(&rt, ReportOpts::default(), &mut rj);
assert!(rt::bytes::is_valid_utf8(&rj));
let mut rjat: u64 = 0;
rt::json::skip_value(&rj, &mut rjat)?;
assert!(rjat == rj.len() as u64 - 1 && rj[rj.len() - 1] == 10);
let mut rp: Bytes = Bytes::new();
let mut rro: ReportOpts = ReportOpts::default();
rro.paths_only = true;
rro.top = Some(10);
render_paths(&rt, rro, &mut rp);
assert_eq!((&rp)[1], 0xFF);
Ok(())
});
}

#[test]
fn sebastian_p0_f_refuses_a_nul_leading_byte_at_once_and_an_over_cap_input_before_reading_it() {
rt::testing::check(|| {
{
let _layer_20 = rt::tasks::deterministic();
let _layer_21 = rt::sys::SystemEnv::provide();
let _layer_22 = rt::sys::SystemFs::provide();
let _layer_23 = rt::sys::SystemProcess::provide();
let _layer_24 = rt::sys::clock::Live::provide();
let _layer_25 = rt::sys::stdio::Capture::provide();

let root: Str = fresh_dir("ncdu-guard")?;
let end_16__ = 'defer_16: {
// A NUL byte cannot start an export: it is refused at byte 0, not after a whole file (or an
// endless /dev/zero) has been buffered.
match rt::sys::fs::write(&rt::text(&[&root, &"/zero.ncdu"]), &vec![0; 8192]) { Ok(v) => v, Err(e) => break 'defer_16 Err(e.into()) };
let nul_at0: bool = match 'try_17: {
let _ = match read_ncdu_source(&rt::text(&[&root, &"/zero.ncdu"])) { Ok(v) => v, Err(e) => break 'try_17 Err(e) };
Ok(false)
} { Ok(v) => v, Err(rt::OneOf2::B(NcduError { at, .. })) => at == 0, Err(rt::OneOf2::A(IoError { .. })) => false, };
assert!(nul_at0);
// The same rule holds for stdin, and it does not drain it first: what an endless pipe
// would keep offering stays unread.
let nuls_big: Bytes = vec![0; 65536];
rt::sys::stdio::Capture::feed(&nuls_big);
let stdin_at0: bool = match 'try_18: {
let _ = match read_ncdu_source("-") { Ok(v) => v, Err(e) => break 'try_18 Err(e) };
Ok(false)
} { Ok(v) => v, Err(rt::OneOf2::B(NcduError { at, .. })) => at == 0, Err(rt::OneOf2::A(IoError { .. })) => false, };
assert!(stdin_at0 && rt::sys::stdio::Capture::stdin_left() > 0);
// A source larger than the cap is refused from its size, before any of it is read.
let fd: Fd = match rt::sys::fs::open(&rt::text(&[&root, &"/huge.ncdu"]), OpenHow::ReadWriteCreate) { Ok(v) => v, Err(e) => break 'defer_16 Err(e.into()) };
let _fd_guard = Scoped::new(fd, rt::sys::close_quiet);
match rt::sys::fs::truncate(fd, NCDU_MAX_IMPORT_BYTES + 1) { Ok(v) => v, Err(e) => break 'defer_16 Err(e.into()) };
let over_cap: bool = match 'try_19: {
let _ = match read_ncdu_source(&rt::text(&[&root, &"/huge.ncdu"])) { Ok(v) => v, Err(e) => break 'try_19 Err(e) };
Ok(false)
} { Ok(v) => v, Err(rt::OneOf2::B(NcduError { at, .. })) => at > NCDU_MAX_IMPORT_BYTES, Err(rt::OneOf2::A(IoError { .. })) => false, };
assert!(over_cap && NCDU_MAX_IMPORT_BYTES == 268_435_456);
// A real export still imports: leading whitespace is fine, only a byte that cannot start
// one is refused.
match rt::sys::fs::write(&rt::text(&[&root, &"/ok.ncdu"]), &" \n[1,0,{},[{\"name\":\"r\"},{\"name\":\"a.txt\",\"asize\":1,\"dsize\":1}]]".as_bytes().to_vec()) { Ok(v) => v, Err(e) => break 'defer_16 Err(e.into()) };
let good: Bytes = match read_ncdu_source(&rt::text(&[&root, &"/ok.ncdu"])) { Ok(v) => v, Err(e) => break 'defer_16 Err(e.into()) };
let gt: Tree = match import_ncdu(&good) { Ok(v) => v, Err(e) => break 'defer_16 Err(e.into()) };
assert_eq!(gt.file_count, 1);
Ok(())
};
let _ = rt::os::remove_all(&root);
end_16__
}
});
}

#[test]
fn p1_the_ncdu_export_states_this_build_s_version_triple_as_progver() {
rt::testing::check(|| {
{
let _layer_27 = rt::tasks::deterministic();
let _layer_28 = rt::sys::SystemEnv::provide();
let _layer_29 = rt::sys::SystemFs::provide();
let _layer_30 = rt::sys::SystemProcess::provide();
let _layer_31 = rt::sys::clock::Live::provide();
let _layer_32 = rt::sys::stdio::Capture::provide();

let root: Str = fresh_dir("ncdu-progver")?;
let end_26__ = 'defer_26: {
match write_n(&rt::text(&[&root, &"/one.bin"]), 4096) { Ok(v) => v, Err(e) => break 'defer_26 Err(e.into()) };
rt::sys::stdio::Capture::clear_stdout();
assert_eq!(match run_words(&vec![Str::lit("-o"), Str::lit("-"), root.clone()]) { Ok(v) => v, Err(e) => break 'defer_26 Err(e.into()) }, 0);
let out: Str = match rt::sys::stdio::Capture::stdout_text() { Ok(v) => v, Err(e) => break 'defer_26 Err(e.into()) };
// One source: the version the binary prints is the version the export states.
assert!(out.contains(&*rt::text(&[&"\"progver\":\"", &VERSION_TRIPLE, &"\""])));
Ok(())
};
let _ = rt::os::remove_all(&root);
end_26__
}
});
}

pub(crate) fn find_bytes(hay: &[u8], needle: &[u8]) -> Option<u64> {
if needle.is_empty() || needle.len() > hay.len() {
return None;
}
for i in 0..(hay.len() as u64 - needle.len() as u64 + 1) {
let mut ok: bool = true;
for j in 0..needle.len() as u64 {
if hay[(i + j) as usize] != needle[j as usize] {
ok = false;
break;
}
}
if ok {
return Some(i);
}
}
None
}

pub(crate) fn count_bytes(hay: &[u8], needle: &[u8]) -> u64 {
if needle.is_empty() || needle.len() > hay.len() {
return 0;
}
let mut n: u64 = 0;
for i in 0..(hay.len() as u64 - needle.len() as u64 + 1) {
let mut ok: bool = true;
for j in 0..needle.len() as u64 {
if hay[(i + j) as usize] != needle[j as usize] {
ok = false;
break;
}
}
if ok {
n += 1;
}
}
n
}

#[test]
fn t_244_o_writes_a_name_s_raw_bytes_and_json_names_the_two_colliding_files_distinctly() {
rt::testing::check(|| {
// The filesystem's `bad\xff\xfe` and the valid UTF-8 `bad\xef\xbf\xbd\xef\xbf\xbd` that a lossy
// renderer turns the first name into: the exact pair the issue reports as indistinguishable.
let mut t: Tree = Tree::new("/vv", "/vv", 1, 0, 0, 0);
let mut nm: Bytes = Bytes::with_capacity(64);
let mut bad: Bytes = Bytes::new();
rt::push_bytes(&mut bad, "bad".as_bytes());
rt::push_byte(&mut bad, 0xFF);
rt::push_byte(&mut bad, 0xFE);
let mut fffd: Bytes = Bytes::new();
rt::push_bytes(&mut fffd, "bad".as_bytes());
rt::push_byte(&mut fffd, 0xEF);
rt::push_byte(&mut fffd, 0xBF);
rt::push_byte(&mut fffd, 0xBD);
rt::push_byte(&mut fffd, 0xEF);
rt::push_byte(&mut fffd, 0xBF);
rt::push_byte(&mut fffd, 0xBD);
let mut es: Vec<RawEntry> = Vec::new();
let o1: u32 = nm.len() as u64 as u32;
rt::push_bytes(&mut nm, &bad);
es.push(RawEntry { name_off: o1, name_len: bad.len() as u64 as u16, kind: EntryKind::File, exclude: ExcludeKind::None, dsize: 4096, asize: 100, dev: 1, ino: 1, nlink: 1, mtime: 0, read_err: false, flags_extra: 0, child_ticket: 0, errno_code: 0 });
let o2: u32 = nm.len() as u64 as u32;
rt::push_bytes(&mut nm, &fffd);
es.push(RawEntry { name_off: o2, name_len: fffd.len() as u64 as u16, kind: EntryKind::File, exclude: ExcludeKind::None, dsize: 4096, asize: 200, dev: 1, ino: 2, nlink: 1, mtime: 0, read_err: false, flags_extra: 0, child_ticket: 0, errno_code: 0 });
let _ = apply_span_dirs(&mut t, zero_own(1), &es, &nm, ROOT_ID);
assert_eq!(t.file_count, 2);
// `-o` (ncdu v1) writes the bytes the filesystem held, like `ncdu 2.9.2`: raw `0xff\xfe`,
// never a U+FFFD rewrite, so the two names differ inside the export.
let mut exp: Bytes = Bytes::with_capacity(256);
export_ncdu_mem(&t, 0, &mut exp);
assert!(matches!(find_bytes(&exp, &bad), Some(_)));
assert!(matches!(find_bytes(&exp, &fffd), Some(_)));
assert!(!rt::bytes::is_valid_utf8(&exp));
// The export round-trips: re-importing and listing keeps the raw name.
let back: Tree = import_ncdu(&exp)?;
assert_eq!(back.file_count, 2);
let mut p: Bytes = Bytes::new();
let mut ro: ReportOpts = ReportOpts::default();
ro.top = Some(10);
render_paths(&back, ro, &mut p);
assert!(matches!(find_bytes(&p, &bad), Some(_)));
// `--json` stays one valid RFC 8259 document and carries the exact bytes beside the lossy
// `"name"`, so a `jq` reader can tell the 100-byte file from the 200-byte one.
let mut j: Bytes = Bytes::new();
render_json(&t, ReportOpts::default(), &mut j);
assert!(rt::bytes::is_valid_utf8(&j));
let mut jat: u64 = 0;
rt::json::skip_value(&j, &mut jat)?;
assert!(jat == j.len() as u64 - 1 && j[j.len() - 1] == 10);
let js: Str = bytes_str(&j)?;
assert!(js.contains("\"name_raw_hex\":\"626164fffe\""));
assert!(js.contains("\"path_raw_hex\":\"2f76762f626164fffe\""));
// Only the name RFC 8259 cannot carry gains a field (once in `top_files`, once in
// `entries`); the valid U+FFFD name is already exact and carries none.
assert_eq!(count_bytes(&j, &"\"name_raw_hex\"".as_bytes().to_vec()), 2);
assert_eq!(count_bytes(&j, &"\"path_raw_hex\"".as_bytes().to_vec()), 2);
assert!(!js.contains("\"name_raw_hex\":\"626164efbfbdefbfbd\""));
assert_eq!(count_bytes(&j, &"\"root_raw_hex\"".as_bytes().to_vec()), 0);
Ok(())
});
}

#[test]
fn t_244_real_raw_byte_sibling_files_stay_distinct_in_o_and_json_posix() {
rt::testing::check(|| {
{
let _layer_38 = rt::tasks::deterministic();
let _layer_39 = rt::sys::SystemEnv::provide();
let _layer_40 = rt::sys::SystemFs::provide();

let base: Str = fresh_dir("nonutf8-244-fs")?;
let mut n1: Bytes = Bytes::new();
rt::push_bytes(&mut n1, "bad".as_bytes());
rt::push_byte(&mut n1, 0xFF);
rt::push_byte(&mut n1, 0xFE);
let mut n2: Bytes = Bytes::new();
rt::push_bytes(&mut n2, "bad".as_bytes());
rt::push_byte(&mut n2, 0xEF);
rt::push_byte(&mut n2, 0xBF);
rt::push_byte(&mut n2, 0xBD);
rt::push_byte(&mut n2, 0xEF);
rt::push_byte(&mut n2, 0xBF);
rt::push_byte(&mut n2, 0xBD);
// A str cleanup cannot name these files, so they are removed by bytes first or the next
// run inherits them.
let end_37__ = 'defer_37: {
// A filesystem may refuse a byte that is not UTF-8 (macOS mounts vary); the synthetic test
// above still covers the model, so a refusal skips instead of failing.
let bdir: DirFd = match rt::DirFd::open_dir_nofollow(&base) { Ok(v) => v, Err(e) => break 'defer_37 Err(e.into()) };
let mut bdir_scope = Scoped::new(bdir, rt::DirFd::close_quiet);
let bdir = &mut *bdir_scope;
let p1: Vec<u8> = vec![65; 100];
let p2: Vec<u8> = vec![66; 200];
let fd1: Fd = match bdir.open_at_bytes(&n1, rt::os::O_WRONLY | rt::os::O_CREAT | rt::os::O_TRUNC, 420) { Ok(v) => v, Err(Errno { code }) => if code == libc::EINVAL || code == 92 {
break 'defer_37 Ok(());
} else {
break 'defer_37 Err(Errno { code }.into());
}, };
let _fd1_guard = Scoped::new(fd1, rt::os::close_quiet);
match rt::os::write_all(fd1, &p1) { Ok(v) => v, Err(e) => break 'defer_37 Err(e.into()) };
let fd2: Fd = match bdir.open_at_bytes(&n2, rt::os::O_WRONLY | rt::os::O_CREAT | rt::os::O_TRUNC, 420) { Ok(v) => v, Err(e) => break 'defer_37 Err(e.into()) };
let _fd2_guard = Scoped::new(fd2, rt::os::close_quiet);
match rt::os::write_all(fd2, &p2) { Ok(v) => v, Err(e) => break 'defer_37 Err(e.into()) };
let (mut t, mut sc) = scan_at(&base, ScanOpts::default());
sc.scan_all(&mut t);
assert!(t.file_count == 2 && t.error_count == 0);
let mut exp: Bytes = Bytes::with_capacity(512);
export_ncdu_mem(&t, 0, &mut exp);
assert!(matches!(find_bytes(&exp, &n1), Some(_)));
assert!(matches!(find_bytes(&exp, &n2), Some(_)));
let mut j: Bytes = Bytes::new();
render_json(&t, ReportOpts::default(), &mut j);
assert!(rt::bytes::is_valid_utf8(&j));
let js: Str = match bytes_str(&j) { Ok(v) => v, Err(e) => break 'defer_37 Err(e.into()) };
assert!(js.contains("\"name_raw_hex\":\"626164fffe\""));
assert_eq!(count_bytes(&j, &"\"name_raw_hex\"".as_bytes().to_vec()), 2);
// The streaming summary names the same entry the same way, byte for byte.
let rep: SummaryReport = unwrap_sum(scan_summary_bytes(&base.as_bytes().to_vec(), ScanOpts::default(), ReportOpts::default()));
let mut sj: Bytes = Bytes::new();
render_json_summary(&rep, ReportOpts::default(), &mut sj);
assert_eq!(&*(match bytes_str(&sj) { Ok(v) => v, Err(e) => break 'defer_37 Err(e.into()) }), &*js);
Ok(())
};
{
let cdir: DirFd = rt::DirFd::open_dir_nofollow(&base)?;
let _ = cdir.unlink_at_bytes(&n1, 0).unwrap_or_else(|_| ());
let _ = cdir.unlink_at_bytes(&n2, 0).unwrap_or_else(|_| ());
rt::DirFd::close_quiet(cdir);
let _ = rt::os::remove_all(&base);
}
end_37__
}
});
}

#[test]
fn t_247_listing_views_stream_exactly_the_bytes_they_buffer_across_several_scan_batches() {
rt::testing::check(|| {
{
let _layer_46 = rt::tasks::deterministic();
let _layer_47 = rt::sys::SystemEnv::provide();
let _layer_48 = rt::sys::SystemFs::provide();
let _layer_49 = rt::sys::SystemProcess::provide();
let _layer_50 = rt::sys::clock::Live::provide();
let _layer_51 = rt::sys::stdio::Capture::provide();

let root: Str = fresh_dir("listing-stream")?;
let end_41__ = 'defer_41: {
// More directories than one scan step dispatches, so the tree is assembled from several
// bounded batches: the counters must still describe the whole tree.
for d in 0..200u64 {
match rt::sys::fs::make_dir_all(&rt::text(&[&root, &"/d", &d])) { Ok(v) => v, Err(e) => break 'defer_41 Err(e.into()) };
for f in 0..3u64 {
match write_n(&rt::text(&[&root, &"/d", &d, &"/f", &f]), 1000 + (d * 3 + f)) { Ok(v) => v, Err(e) => break 'defer_41 Err(e.into()) };
}
}
let (mut t, mut sc) = scan_at(&root, ScanOpts::default());
sc.scan_all(&mut t);
assert!(t.dir_count == 201 && t.file_count == 600);
assert_eq!(t.nodes.len() as u64, 801);
let mut rp: ReportOpts = ReportOpts::default();
rp.paths_only = true;
let mut buffered: Bytes = Bytes::new();
render_paths(&t, rp, &mut buffered);
rt::sys::stdio::Capture::clear_stdout();
assert_eq!(match run_words(&vec![Str::lit("--paths-only"), root.clone()]) { Ok(v) => v, Err(e) => break 'defer_41 Err(e.into()) }, 0);
let streamed: Vec<u8> = rt::sys::stdio::Capture::stdout_bytes();
assert_eq!(streamed.len() as u64, buffered.len() as u64);
for i in 0..streamed.len() as u64 {
assert_eq!(streamed[i as usize], buffered[i as usize]);
}
// --tree streams too: its one header line aside, the bytes match the buffered renderer.
let mut ro: ReportOpts = ReportOpts::default();
ro.tree_view = true;
ro.scan_ms = 0;
let mut tree_buf: Bytes = Bytes::new();
render_human(&t, ro, &mut tree_buf);
rt::sys::stdio::Capture::clear_stdout();
assert_eq!(match run_words(&vec![Str::lit("--tree"), root.clone()]) { Ok(v) => v, Err(e) => break 'defer_41 Err(e.into()) }, 0);
let tree_out: Vec<u8> = rt::sys::stdio::Capture::stdout_bytes();
let buf_nl: u64 = first_newline(&tree_buf);
let out_nl: u64 = first_newline(&tree_out);
assert!(out_nl < tree_out.len() as u64 && buf_nl < tree_buf.len() as u64);
assert_eq!(tree_out.len() as u64 - (out_nl + 1), tree_buf.len() as u64 - (buf_nl + 1));
for i in 0..(tree_buf.len() as u64 - (buf_nl + 1)) {
assert_eq!(tree_out[(out_nl + 1 + i) as usize], tree_buf[(buf_nl + 1 + i) as usize]);
}
Ok(())
};
let _ = rt::os::remove_all(&root);
end_41__
}
});
}

#[test]
fn t_244_non_utf_8_directory_and_single_file_roots_keep_their_bytes_in_o_and_json() {
rt::testing::check(|| {
{
let _layer_54 = rt::tasks::deterministic();
let _layer_55 = rt::sys::SystemEnv::provide();
let _layer_56 = rt::sys::SystemFs::provide();

let base: Str = fresh_dir("nonutf8-roots-244")?;
// A directory root `r_<0x80><0xFF>` holding `f_<0xFE>.txt` and a plain file: both roots go
// by bytes, because a `str` cleanup cannot name either.
let mut dir_leaf: Bytes = Bytes::new();
rt::push_bytes(&mut dir_leaf, "r_".as_bytes());
rt::push_byte(&mut dir_leaf, 0x80);
rt::push_byte(&mut dir_leaf, 0xFF);
let mut file_leaf: Bytes = Bytes::new();
rt::push_bytes(&mut file_leaf, "f_".as_bytes());
rt::push_byte(&mut file_leaf, 0xFE);
rt::push_bytes(&mut file_leaf, ".txt".as_bytes());
let end_52__ = 'defer_52: {
let bdir: DirFd = match rt::DirFd::open_dir_nofollow(&base) { Ok(v) => v, Err(e) => break 'defer_52 Err(e.into()) };
let mut bdir_scope = Scoped::new(bdir, rt::DirFd::close_quiet);
let bdir = &mut *bdir_scope;
let made: bool = match 'try_53: {
match bdir.mkdir_at_bytes(&dir_leaf, 493) { Ok(v) => v, Err(e) => break 'try_53 Err(e) };
Ok(true)
} { Ok(v) => v, Err(Errno { code }) => if (cfg!(target_os = "macos") && code == 92) {
false
} else {
break 'defer_52 Err(Errno { code }.into());
}, };
if made {
let rd: DirFd = match bdir.open_dir_at_nofollow_bytes(&dir_leaf) { Ok(v) => v, Err(e) => break 'defer_52 Err(e.into()) };
let mut rd_scope = Scoped::new(rd, rt::DirFd::close_quiet);
let rd = &mut *rd_scope;
let payload: Vec<u8> = vec![65; 123];
let ffd: Fd = match rd.open_at_bytes(&file_leaf, rt::os::O_WRONLY | rt::os::O_CREAT | rt::os::O_TRUNC, 420) { Ok(v) => v, Err(e) => break 'defer_52 Err(e.into()) };
let _ffd_guard = Scoped::new(ffd, rt::os::close_quiet);
match rt::os::write_all(ffd, &payload) { Ok(v) => v, Err(e) => break 'defer_52 Err(e.into()) };
let inner: Fd = match rd.open_at_bytes(&"inside.bin".as_bytes().to_vec(), rt::os::O_WRONLY | rt::os::O_CREAT | rt::os::O_TRUNC, 420) { Ok(v) => v, Err(e) => break 'defer_52 Err(e.into()) };
let _inner_guard = Scoped::new(inner, rt::os::close_quiet);
let small: Vec<u8> = vec![66; 77];
match rt::os::write_all(inner, &small) { Ok(v) => v, Err(e) => break 'defer_52 Err(e.into()) };
}
// A filesystem may refuse a byte that is not UTF-8 (macOS mounts vary); the synthetic
// raw-byte test above still covers the model, so a refusal skips instead of failing.
if !made {
break 'defer_52 Ok(());
}
let sep: u8 = match rt::path::host_flavor() {
PathFlavor::Windows => 92,
PathFlavor::Posix => 47,
};
let mut raw_dir_root: Bytes = Bytes::with_capacity(base.len() + dir_leaf.len() + 2);
rt::push_bytes(&mut raw_dir_root, base.as_bytes());
rt::push_byte(&mut raw_dir_root, sep);
rt::push_bytes(&mut raw_dir_root, &dir_leaf);
let mut raw_file_root: Bytes = Bytes::with_capacity(raw_dir_root.len() + file_leaf.len() + 2);
rt::push_bytes(&mut raw_file_root, &raw_dir_root);
rt::push_byte(&mut raw_file_root, sep);
rt::push_bytes(&mut raw_file_root, &file_leaf);
// Directory root: `-o` names the root with its own bytes, and `--json` carries the same
// bytes in `root_raw_hex`.
let (mut dt, mut dsc) = Scanner::start_bytes(&raw_dir_root, ScanOpts::default());
assert_eq!(dsc.root_errno, 0);
dsc.scan_all(&mut dt);
assert!(dt.file_count == 2 && dt.dir_count == 1);
let mut dexp: Bytes = Bytes::with_capacity(512);
export_ncdu_mem(&dt, 0, &mut dexp);
assert!(matches!(find_bytes(&dexp, &dir_leaf), Some(_)));
let mut dj: Bytes = Bytes::new();
render_json(&dt, ReportOpts::default(), &mut dj);
assert!(rt::bytes::is_valid_utf8(&dj));
assert_eq!(count_bytes(&dj, &"\"root_raw_hex\"".as_bytes().to_vec()), 1);
let mut dhx: Bytes = Bytes::new();
push_hex_quoted(&mut dhx, &raw_dir_root);
assert!(matches!(find_bytes(&dj, &dhx), Some(_)));
let dback: Tree = match import_ncdu(&dexp) { Ok(v) => v, Err(e) => break 'defer_52 Err(e.into()) };
let mut ro: ReportOpts = ReportOpts::default();
ro.paths_only = true;
ro.top = Some(10);
let mut dp: Bytes = Bytes::new();
render_paths(&dback, ro, &mut dp);
assert!(matches!(find_bytes(&dp, &dir_leaf), Some(_)));
// Single-file root: `ExportCursor.start` splits the raw root bytes into the wrapper
// directory and the leaf, so both keep their exact bytes.
let (mut ft, mut fsc) = Scanner::start_bytes(&raw_file_root, ScanOpts::default());
assert_eq!(fsc.root_errno, 0);
fsc.scan_all(&mut ft);
assert!(!ft.is_dir(ROOT_ID) && ft.file_count == 1);
let mut fexp: Bytes = Bytes::with_capacity(512);
export_ncdu_mem(&ft, 0, &mut fexp);
assert!(matches!(find_bytes(&fexp, &file_leaf), Some(_)));
assert!(matches!(find_bytes(&fexp, &dir_leaf), Some(_)));
let fback: Tree = match import_ncdu(&fexp) { Ok(v) => v, Err(e) => break 'defer_52 Err(e.into()) };
assert_eq!(fback.file_count, 1);
// `--json` names the single-file root by bytes in both `"root_raw_hex"` and the row's
// `"name_raw_hex"`: the old lossy root omitted the latter and broke SummaryReport parity.
let mut fj: Bytes = Bytes::new();
render_json(&ft, ReportOpts::default(), &mut fj);
assert!(rt::bytes::is_valid_utf8(&fj));
assert_eq!(count_bytes(&fj, &"\"root_raw_hex\"".as_bytes().to_vec()), 1);
assert_eq!(count_bytes(&fj, &"\"name_raw_hex\"".as_bytes().to_vec()), 2);
let mut fhx: Bytes = Bytes::new();
push_hex_quoted(&mut fhx, &raw_file_root);
assert!(matches!(find_bytes(&fj, &fhx), Some(_)));
let frep: SummaryReport = unwrap_sum(scan_summary_bytes(&raw_file_root, ScanOpts::default(), ReportOpts::default()));
let mut fsj: Bytes = Bytes::new();
render_json_summary(&frep, ReportOpts::default(), &mut fsj);
assert_eq!(&*(match bytes_str(&fsj) { Ok(v) => v, Err(e) => break 'defer_52 Err(e.into()) }), &*(match bytes_str(&fj) { Ok(v) => v, Err(e) => break 'defer_52 Err(e.into()) }));
Ok(())
};
{
let _ = remove_raw_leaf(&base, &dir_leaf);
let _ = rt::os::remove_all(&base);
}
end_52__
}
});
}

#[test]
fn ncdu_import_time_uses_recorded_hardlink_mtime_without_statting_live_paths() {
rt::testing::check(|| {
{
let _layer_58 = rt::sys::SystemEnv::provide();
let _layer_59 = rt::sys::SystemFs::provide();
let _layer_60 = rt::sys::clock::Fixed::provide();

let dir = fresh_dir("ncdu-hl-mtime")?;
let end_57__ = 'defer_57: {
// Live file on disk has a current (post-2023) mtime; import must ignore it.
match rt::sys::fs::write(&join_host_path(&dir, "a"), &b"x".to_vec()) { Ok(v) => v, Err(e) => break 'defer_57 Err(e.into()) };
let mut live_buf = Bytes::new();
rt::push_bytes(&mut live_buf, "[1,0,{},[{\"name\":".as_bytes());
push_json_raw_bytes(&mut live_buf, &dir.as_bytes().to_vec());
rt::push_bytes(&mut live_buf, ",\"dev\":1,\"mtime\":1600000000},".as_bytes());
rt::push_bytes(&mut live_buf, "{\"name\":\"a\",\"asize\":1,\"dsize\":4096,\"ino\":42,".as_bytes());
rt::push_bytes(&mut live_buf, "\"hlnkc\":true,\"nlink\":2,\"mtime\":1700000000},".as_bytes());
rt::push_bytes(&mut live_buf, "{\"name\":\"b\",\"asize\":1,\"dsize\":4096,\"ino\":42,".as_bytes());
rt::push_bytes(&mut live_buf, "\"hlnkc\":true,\"nlink\":2,\"mtime\":1700000000}]]".as_bytes());
let live_tree = match import_ncdu(&live_buf) { Ok(v) => v, Err(e) => break 'defer_57 Err(e.into()) };
let mut opts = ReportOpts::default();
opts.show_time = true;
opts.summarize = true;
let mut out = Bytes::new();
let totals = render_du_tree_ext(&live_tree, opts, false, &mut out);
assert!(totals.max_mtime == Some(1700000000));
assert_eq!(&*(match bytes_str(&out) { Ok(v) => v, Err(e) => break 'defer_57 Err(e.into()) }), &*rt::text(&[&"4\t2023-11-14 22:13\t", &dir, &"\n"]));
// Re-exporting and re-importing preserves the recorded hardlink mtime.
let mut exp = Bytes::new();
export_ncdu_mem(&live_tree, 1700000000, &mut exp);
let rt_tree = match import_ncdu(&exp) { Ok(v) => v, Err(e) => break 'defer_57 Err(e.into()) };
let mut rt_out = Bytes::new();
let rt_totals = render_du_tree_ext(&rt_tree, opts, false, &mut rt_out);
assert!(rt_totals.max_mtime == Some(1700000000));
// Missing root path, same ino on distinct devs, and mtime only on the second link.
let mut missing = Bytes::new();
rt::push_bytes(&mut missing, "[1,0,{},[{\"name\":\"/nonexistent-bdu-ncdu-mtime\",\"dev\":1,".as_bytes());
rt::push_bytes(&mut missing, "\"mtime\":1600000000},".as_bytes());
rt::push_bytes(&mut missing, "[{\"name\":\"s1\",\"dev\":1,\"mtime\":1600000000},".as_bytes());
rt::push_bytes(&mut missing, "{\"name\":\"a\",\"asize\":1,\"dsize\":4096,\"ino\":42,".as_bytes());
rt::push_bytes(&mut missing, "\"hlnkc\":true,\"nlink\":2}],".as_bytes());
rt::push_bytes(&mut missing, "[{\"name\":\"s2\",\"dev\":1,\"mtime\":1600000000},".as_bytes());
rt::push_bytes(&mut missing, "{\"name\":\"b\",\"asize\":1,\"dsize\":4096,\"ino\":42,".as_bytes());
rt::push_bytes(&mut missing, "\"hlnkc\":true,\"nlink\":2,\"mtime\":1700000000}],".as_bytes());
rt::push_bytes(&mut missing, "[{\"name\":\"s3\",\"dev\":2,\"mtime\":1600000000},".as_bytes());
rt::push_bytes(&mut missing, "{\"name\":\"c\",\"asize\":1,\"dsize\":4096,\"ino\":42,".as_bytes());
rt::push_bytes(&mut missing, "\"hlnkc\":true,\"nlink\":2,\"mtime\":1750000000}]]]".as_bytes());
let mt_tree = match import_ncdu(&missing) { Ok(v) => v, Err(e) => break 'defer_57 Err(e.into()) };
let mut full_opts = ReportOpts::default();
full_opts.show_time = true;
let mut full_out = Bytes::new();
let mt_totals = render_du_tree_ext(&mt_tree, full_opts, false, &mut full_out);
assert!(mt_totals.max_mtime == Some(1750000000));
let full_text = match bytes_str(&full_out) { Ok(v) => v, Err(e) => break 'defer_57 Err(e.into()) };
// Canonical owner s1/a gets 1700000000; non-owner s2/b stays at s2's own mtime.
let s1 = join_host_path("/nonexistent-bdu-ncdu-mtime", "s1");
let s2 = join_host_path("/nonexistent-bdu-ncdu-mtime", "s2");
let s3 = join_host_path("/nonexistent-bdu-ncdu-mtime", "s3");
assert!(full_text.contains(&*rt::text(&[&"\t2023-11-14 22:13\t", &s1, &"\n"])));
assert!(full_text.contains(&*rt::text(&[&"\t2020-09-13 12:26\t", &s2, &"\n"])));
assert!(full_text.contains(&*rt::text(&[&"\t2025-06-15 15:06\t", &s3, &"\n"])));
// Omitted mtime stays absent (does not clamp over a negative dir mtime); negative wins.
let mut neg_buf = Bytes::new();
rt::push_bytes(&mut neg_buf, "[1,0,{},[{\"name\":\"/nonexistent-bdu-neg\",\"mtime\":-86400},".as_bytes());
rt::push_bytes(&mut neg_buf, "{\"name\":\"a\",\"asize\":1,\"dsize\":4096,\"ino\":7,".as_bytes());
rt::push_bytes(&mut neg_buf, "\"hlnkc\":true,\"nlink\":2}]]".as_bytes());
let mut neg_out = Bytes::new();
let neg_t = render_du_tree_ext(&(match import_ncdu(&neg_buf) { Ok(v) => v, Err(e) => break 'defer_57 Err(e.into()) }), opts, false, &mut neg_out);
assert!(neg_t.max_mtime == Some(-86400));
let mut neg_hl = Bytes::new();
rt::push_bytes(&mut neg_hl, "[1,0,{},[{\"name\":\"/nonexistent-bdu-neg2\",\"mtime\":-86400},".as_bytes());
rt::push_bytes(&mut neg_hl, "{\"name\":\"a\",\"asize\":1,\"dsize\":4096,\"ino\":7,".as_bytes());
rt::push_bytes(&mut neg_hl, "\"hlnkc\":true,\"nlink\":2,\"mtime\":-1}]]".as_bytes());
let mut neg_hl_out = Bytes::new();
let neg_hl_t = render_du_tree_ext(&(match import_ncdu(&neg_hl) { Ok(v) => v, Err(e) => break 'defer_57 Err(e.into()) }), opts, false, &mut neg_hl_out);
assert!(neg_hl_t.max_mtime == Some(-1));
Ok(())
};
let _ = rt::sys::fs::remove_tree(&dir);
end_57__
}
});
}
