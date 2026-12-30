//! `apps/bdu/ncdu.blood`.
use crate::*;

pub const NCDU_MAX_DEPTH: u64 = 4096;

/// The largest `-f` export bdu reads. A real ncdu export of a whole disk is far smaller, and an
/// unbounded device or pipe (`/dev/zero`, `yes |`) must fail at a known point rather than grow
/// memory until the allocator traps.
pub const NCDU_MAX_IMPORT_BYTES: u64 = 268_435_456;

#[derive(Debug)]
pub struct NcduError {
pub msg: Str,
pub at: u64,
}

pub(crate) fn exclude_label(e: ExcludeKind) -> Str {
match e {
ExcludeKind::None => Str::new(),
ExcludeKind::Pattern => Str::lit("pattern"),
ExcludeKind::OtherFs => Str::lit("otherfs"),
ExcludeKind::KernFs => Str::lit("kernfs"),
ExcludeKind::Firmlink => Str::lit("frmlink"),
ExcludeKind::CacheTag => Str::lit("cache"),
ExcludeKind::Cycle => Str::lit("cycle"),
}
}

pub(crate) fn parse_exclude_label(s: &str) -> ExcludeKind {
if s == "pattern" {
ExcludeKind::Pattern
} else if s == "otherfs" {
ExcludeKind::OtherFs
} else if s == "kernfs" {
ExcludeKind::KernFs
} else if s == "frmlink" {
ExcludeKind::Firmlink
} else if s == "cache" {
ExcludeKind::CacheTag
} else if s == "cycle" {
ExcludeKind::Cycle
} else {
ExcludeKind::None
}
}

pub(crate) fn push_entry_obj(t: &Tree, id: NodeId, out: &mut Bytes) {
push_entry_obj_named(t, id, None, out);
}

/// One ncdu entry object. `name_override` names the entry when the tree's own name is the whole
/// scanned path (a single-file root), whose export needs the bare basename; both forms carry the
/// exact bytes, never a lossy `str` rendering.
pub(crate) fn push_entry_obj_named(t: &Tree, id: NodeId, name_override: Option<&[u8]>, out: &mut Bytes) {
let n: Node = t.nodes[id.raw as u64 as usize];
let kind: EntryKind = n.flags.kind();
rt::push_bytes(out, "{\"name\":".as_bytes());
match name_override {
Some(name) => push_json_raw_bytes(out, name),
None => t.names.push_json_raw_into(n.name_off, n.name_len, out),
}
let (asize, dsize, mtime) = if matches!(kind, EntryKind::Dir) {
let dm: DirMeta = t.dirs[n.aux as u64 as usize];
(dm.own_asize, dm.own_dsize, dm.mtime)
} else if n.flags.has(FLAG_HARDLINK) {
// ncdu v1 gives every name of a hardlinked inode its real size and dedups by `ino` on
// import. Writing the zeroed non-owner size would lose the bytes whenever a non-owner
// happens to be serialized before the credited path.
let rec: HardlinkRec = t.hl.recs[n.aux as u64 as usize];
(rec.asize, rec.dsize, if rec.has_mtime {
rec.mtime
} else {
0
})
} else {
(n.asize, n.dsize, n.aux as i64)
};
if asize > 0 {
push_kv_u64(out, "asize", asize);
}
if dsize > 0 {
push_kv_u64(out, "dsize", dsize);
}
if mtime > 0 {
push_kv_u64(out, "mtime", mtime as u64);
}
if matches!(kind, EntryKind::Dir) {
let dev: u64 = t.devs[t.dirs[n.aux as u64 as usize].dev_idx as u64 as usize];
if id == ROOT_ID || dev != 0 {
push_kv_u64(out, "dev", dev);
}
} else {
if !matches!(kind, EntryKind::File) {
rt::push_bytes(out, ",\"notreg\":true".as_bytes());
}
if matches!(kind, EntryKind::Symlink) {
rt::push_bytes(out, ",\"symlink\":true".as_bytes());
}
if n.flags.has(FLAG_HARDLINK) {
let rec: HardlinkRec = t.hl.recs[n.aux as u64 as usize];
push_kv_u64(out, "ino", rec.ino);
rt::push_bytes(out, ",\"hlnkc\":true".as_bytes());
let nl: u32 = if rec.nlink > 1 {
rec.nlink
} else {
rec.seen
};
if nl > 1 {
push_kv_u64(out, "nlink", nl as u64);
}
}
}
if n.flags.has(FLAG_READ_ERR) {
rt::push_bytes(out, ",\"read_error\":true".as_bytes());
}
let excl: ExcludeKind = n.flags.exclude();
if !matches!(excl, ExcludeKind::None) {
push_kv_str(out, "excluded", &exclude_label(excl));
}
rt::push_byte(out, 125);
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct ExportFrame {
pub(crate) next_child: u64,
pub(crate) end_child: u64,
}

#[derive(Debug)]
pub struct ExportCursor {
pub stack: Vec<ExportFrame>,
pub done: bool,
}

impl ExportCursor {
pub fn start(tree: &Tree, timestamp: i64, out: &mut Bytes) -> ExportCursor {
// The export states this build's own version, the same single source `--version` prints.
rt::push_bytes(out, rt::text(&[&"[1,0,{\"progname\":\"hdu\",\"progver\":\"", &VERSION_TRIPLE, &"\",\"timestamp\":"]).as_bytes());
rt::bytes::bytes_::push_i64(out, timestamp);
rt::push_bytes(out, "},".as_bytes());
if !tree.is_dir(ROOT_ID) {
// ncdu v1 requires the top-level entry (`[3]`) to be a directory array; a bare file
// object is rejected with "Top-level item must be a directory." Wrap the file in its
// parent directory so `ncdu -f` and `bdu -f` both accept a single-file export.
let flavor: PathFlavor = rt::path::host_flavor();
// Split the root's own bytes, never its lossy rendering: the wrapper directory and the
// leaf both keep the exact bytes the filesystem holds.
let mut raw: Bytes = Bytes::with_capacity(tree.root_path.len() + 8);
tree.push_root_raw_into(&mut raw);
let root = &raw[..];
let (leaf_start, leaf_end, parent_end) = single_root_bounds(root, flavor);
let leaf = if leaf_end > leaf_start {
&root[leaf_start as usize..leaf_end as usize]
} else {
root
};
rt::push_byte(out, 91);
rt::push_bytes(out, "{\"name\":".as_bytes());
if parent_end == 0 {
rt::push_bytes(out, "\".\"".as_bytes());
} else {
push_json_raw_bytes(out, &root[..parent_end as usize]);
}
rt::push_byte(out, 125);
rt::push_byte(out, 44);
push_entry_obj_named(tree, ROOT_ID, Some(leaf), out);
rt::push_bytes(out, "]]\n".as_bytes());
return ExportCursor { stack: Vec::new(), done: true };
}
let rdm: DirMeta = tree.dirs[0];
let rs: u64 = rdm.child_start as u64;
rt::push_byte(out, 91);
push_entry_obj(tree, ROOT_ID, out);
ExportCursor { stack: vec![ExportFrame { next_child: rs, end_child: rs + rdm.child_len as u64 }], done: false }
}
}

pub fn fill_export_chunk(cur: &mut ExportCursor, tree: &Tree, out: &mut Bytes, limit_bytes: u64) -> bool {
while !cur.done {
if limit_bytes > 0 && out.len() as u64 >= limit_bytes {
return true;
}
if cur.stack.is_empty() {
rt::push_bytes(out, "]\n".as_bytes());
cur.done = true;
return !out.is_empty();
}
let top_i: u64 = cur.stack.len() as u64 - 1;
let next: u64 = cur.stack[top_i as usize].next_child;
if next >= cur.stack[top_i as usize].end_child {
rt::push_byte(out, 93);
let _ = match cur.stack.pop().ok_or(NotFound {}) { Ok(v) => v, Err(NotFound {  }) => break, };
continue;
}
cur.stack[top_i as usize].next_child = next + 1;
let cid: NodeId = tree.children[next as usize];
if tree.is_deleted(cid) {
continue;
}
rt::push_byte(out, 44);
if tree.is_dir(cid) {
let dm: DirMeta = tree.dirs[tree.nodes[cid.raw as u64 as usize].aux as u64 as usize];
let cs: u64 = dm.child_start as u64;
rt::push_byte(out, 91);
push_entry_obj(tree, cid, out);
cur.stack.push(ExportFrame { next_child: cs, end_child: cs + dm.child_len as u64 });
} else {
push_entry_obj(tree, cid, out);
}
}
!out.is_empty()
}

pub fn export_ncdu_to_os(tree: &Tree, timestamp: i64, path: &OsPath) -> Result<(), IoError> {
let mut chunk: Bytes = Bytes::with_capacity((rt::io::STDOUT_BUFFER_BYTES + 1024) as usize);
let mut cur: ExportCursor = ExportCursor::start(tree, timestamp, &mut chunk);
if path.is_dash() {
while !cur.done || !chunk.is_empty() {
let _ = fill_export_chunk(&mut cur, tree, &mut chunk, rt::io::STDOUT_BUFFER_BYTES);
if !chunk.is_empty() {
let ok: bool = write_stdout_bytes(&chunk)?;
chunk.clear();
if !ok {
return Ok(());
}
}
}
return Ok(());
}
let fd: Fd = rt::sys::fs::open_os(path, OpenHow::Truncate)?;
let _fd_guard = Scoped::new(fd, rt::sys::close_quiet);
while !cur.done || !chunk.is_empty() {
let _ = fill_export_chunk(&mut cur, tree, &mut chunk, rt::io::STDOUT_BUFFER_BYTES);
if !chunk.is_empty() {
rt::sys::fs::write_all(fd, &chunk)?;
chunk.clear();
}
}
Ok(())
}

pub(crate) fn export_ncdu_to(tree: &Tree, timestamp: i64, path: &str) -> Result<(), IoError> {
export_ncdu_to_os(tree, timestamp, &rt::OsPath::from_str(path))
}

pub(crate) fn j_expect(d: &[u8], at: &mut u64, want: u8) -> Result<(), Bad> {
*at = rt::json::skip_ws(d, *at);
if *at >= d.len() as u64 || d[*at as usize] != want {
return Err(Bad { at: *at, field: None, expected: Str::lit("unexpected token"), found: rt::json::Token::Other });
}
*at += 1;
Ok(())
}

pub(crate) fn j_mtime(d: &[u8], at: &mut u64) -> Result<i64, Bad> {
let s: u64 = rt::json::skip_ws(d, *at);
if s < d.len() as u64 && d[s as usize] == 45 {
i64_from_json(d, at)
} else {
let v: u64 = u64_from_json(d, at)?;
if v > 0x7FFF_FFFF_FFFF_FFFF {
Ok(0x7FFF_FFFF_FFFF_FFFF)
} else {
Ok(v as i64)
}
}
}

#[derive(Debug)]
pub(crate) struct ParsedMeta {
/// Raw name bytes: an ncdu export names an entry by the exact bytes the filesystem holds, and
/// one of them need not be UTF-8. Only `str` renderings escape or replace them.
pub(crate) name: Bytes,
pub(crate) asize: u64,
pub(crate) dsize: u64,
pub(crate) mtime: i64,
pub(crate) has_mtime: bool,
pub(crate) dev: u64,
pub(crate) has_dev: bool,
pub(crate) ino: u64,
pub(crate) nlink: u32,
pub(crate) hlnkc: bool,
pub(crate) notreg: bool,
pub(crate) is_symlink: bool,
pub(crate) read_err: bool,
pub(crate) excl: ExcludeKind,
}

pub(crate) fn validate_entry_name(name: &Bytes, at: u64) -> Result<(), Bad> {
if name.is_empty() {
return Err(Bad { at, field: Some(Str::lit("name")), expected: Str::lit("non-empty entry name"), found: rt::json::Token::Str });
}
for i in 0..name.len() as u64 {
if name[i as usize] == 0 {
return Err(Bad { at, field: Some(Str::lit("name")), expected: Str::lit("entry name without NUL byte"), found: rt::json::Token::Str });
}
}
Ok(())
}

pub(crate) fn meta_leaf_kind(m: &ParsedMeta) -> EntryKind {
if m.is_symlink {
EntryKind::Symlink
} else if m.notreg {
EntryKind::Other
} else {
EntryKind::File
}
}

/// The tree an export's root names: the raw bytes ride in `root_raw` and in the root node's
/// own name (so `--paths-only`, `-o` and `--json` all write them exactly) while `root_path` is
/// their UTF-8 rendering, so every `str` layer — the header, `--json`'s `"root"` — stays valid
/// UTF-8 even when the export's root name is not.
pub(crate) fn tree_for_root(name: &Bytes, dev: u64, dsize: u64, asize: u64, mtime: i64) -> Tree {
let n: u64 = name.len() as u64;
let display: Str = bytes_to_str_lossy(name, 0, n);
let mut t: Tree = Tree::new(&display, &display, dev, dsize, asize, mtime);
t.set_root_raw(name);
t
}

/// Byte bounds of a single-file root's own name: `(leaf_start, leaf_end, parent_end)`. The
/// parent is `root[0..parent_end]` (empty means `"."`), the way `std.path.parent_in` /
/// `file_name_in` split the same path, but over the exact bytes.
pub(crate) fn single_root_bounds(root: &[u8], flavor: PathFlavor) -> (u64, u64, u64) {
let floor: u64 = match flavor {
PathFlavor::Posix => 0,
PathFlavor::Windows => rt::path::parse_win_prefix(root).root_end,
};
let mut end: u64 = root.len() as u64;
while end > floor && rt::path::is_sep_in(flavor, root[(end - 1) as usize]) {
end -= 1;
}
let mut start: u64 = end;
while start > floor && !rt::path::is_sep_in(flavor, root[(start - 1) as usize]) {
start -= 1;
}
let parent_end: u64 = if start == 0 {
0
} else if start <= floor {
floor
} else {
let mut pe: u64 = start - 1;
while pe > floor && rt::path::is_sep_in(flavor, root[(pe - 1) as usize]) {
pe -= 1;
}
if pe == floor && floor == 0 {
1
} else {
pe
}
};
(start, end, parent_end)
}

pub(crate) fn parse_meta_obj(d: &[u8], at: &mut u64) -> Result<ParsedMeta, Bad> {
j_expect(d, at, 123)?;
let mut m = ParsedMeta { name: Bytes::new(), asize: 0, dsize: 0, mtime: 0, has_mtime: false, dev: 0, has_dev: false, ino: 0, nlink: 1, hlnkc: false, notreg: false, is_symlink: false, read_err: false, excl: ExcludeKind::None };
*at = rt::json::skip_ws(d, *at);
if *at < d.len() as u64 && d[*at as usize] == 125 {
*at += 1;
validate_entry_name(&m.name, *at)?;
return Ok(m);
}
loop {
let key: Str = rt::json::get_str(d, at)?;
j_expect(d, at, 58)?;
// A name is raw bytes in an ncdu export (2.9 writes a non-UTF-8 name as it is), so the
// byte-preserving decoder is the one that can read every export; display layers escape
// or replace the bytes they cannot show.
if key == "name" {
m.name = rt::json::get_str_bytes(d, at)?;
} else if key == "asize" {
m.asize = u64_from_json(d, at)?;
} else if key == "dsize" {
m.dsize = u64_from_json(d, at)?;
} else if key == "mtime" {
m.mtime = j_mtime(d, at)?;
m.has_mtime = true;
} else if key == "dev" {
m.dev = u64_from_json(d, at)?;
m.has_dev = true;
} else if key == "ino" {
m.ino = u64_from_json(d, at)?;
} else if key == "nlink" {
m.nlink = clamp_nlink_u32(u64_from_json(d, at)?);
} else if key == "hlnkc" {
m.hlnkc = bool_from_json(d, at)?;
} else if key == "notreg" {
m.notreg = bool_from_json(d, at)?;
} else if key == "symlink" {
m.is_symlink = bool_from_json(d, at)?;
} else if key == "mode" {
if (u64_from_json(d, at)? & 0xF000) == 0xA000 {
m.is_symlink = true;
}
} else if key == "read_error" {
m.read_err = bool_from_json(d, at)?;
} else if key == "excluded" {
m.excl = parse_exclude_label(&rt::json::get_str(d, at)?);
} else {
rt::json::skip_value(d, at)?;
}
*at = rt::json::skip_ws(d, *at);
if *at < d.len() as u64 && d[*at as usize] == 125 {
*at += 1;
break;
}
j_expect(d, at, 44)?;
}
validate_entry_name(&m.name, *at)?;
Ok(m)
}

#[derive(Debug)]
pub(crate) struct ImportFrame {
pub(crate) dir_node: NodeId,
pub(crate) dev: u64,
pub(crate) sum_d: u64,
pub(crate) sum_a: u64,
pub(crate) sum_items: u64,
pub(crate) excluded: bool,
pub(crate) kids: Vec<NodeId>,
}

pub(crate) fn add_imported_leaf(tree: &mut Tree, parent_id: NodeId, parent_dev: u64, fm: &ParsedMeta) -> (NodeId, u64, u64, u64) {
let (noff, nlen) = tree.names.push_bytes(&fm.name);
let is_excl: bool = !matches!(fm.excl, ExcludeKind::None);
let kind: EntryKind = meta_leaf_kind(fm);
let is_hl: bool = !is_excl && (fm.hlnkc || fm.nlink > 1) && fm.ino != 0;
let ef: u16 = (if fm.read_err {
FLAG_READ_ERR
} else {
0
}) | (if is_hl {
FLAG_HARDLINK
} else {
0
});
let cid: NodeId = NodeId { raw: tree.nodes.len() as u64 as u32 };
let od: u64 = if is_excl {
0
} else {
fm.dsize
};
let oa: u64 = if is_excl {
0
} else {
fm.asize
};
tree.nodes.push(Node { dsize: od, asize: oa, parent: parent_id, aux: clamp_mtime_u32(fm.mtime), name_off: noff, name_len: nlen, flags: pack_flags(kind, fm.excl, ef) });
if fm.read_err {
tree.error_count += 1;
}
if is_excl {
tree.excluded_count += 1;
return (cid, 0, 0, 0);
}
match kind {
EntryKind::File => {
tree.file_count += 1;
},
EntryKind::Symlink => {
tree.symlink_count += 1;
},
EntryKind::Dir | EntryKind::Other => {},
}
if is_hl {
let dev_idx: u32 = tree.intern_dev(if fm.has_dev {
fm.dev
} else {
parent_dev
});
let rid: HardlinkId = tree.hl.get_or_insert(dev_idx, fm.ino, if fm.nlink > 1 {
fm.nlink
} else {
2
}, od, oa);
tree.nodes[cid.raw as u64 as usize].aux = rid.raw;
if fm.has_mtime && !tree.hl.recs[rid.raw as u64 as usize].has_mtime {
tree.hl.recs[rid.raw as u64 as usize].has_mtime = true;
tree.hl.recs[rid.raw as u64 as usize].mtime = fm.mtime;
}
if !credit_hardlink_batched(tree, rid, cid, parent_id) {
return (cid, 0, 0, 1);
}
}
(cid, od, oa, 1)
}

pub fn import_ncdu(data: &[u8]) -> Result<Tree, NcduError> {
Ok(match import_ncdu_inner(data) { Ok(v) => v, Err(Bad { at, expected, .. }) => return Err(NcduError { msg: expected, at }), })
}

pub(crate) fn import_ncdu_inner(data: &[u8]) -> Result<Tree, Bad> {
let mut at: u64 = 0;
j_expect(data, &mut at, 91)?;
if u64_from_json(data, &mut at)? != 1 {
return Err(Bad { at, field: None, expected: Str::lit("unsupported ncdu version"), found: rt::json::Token::Number });
}
j_expect(data, &mut at, 44)?;
let _ = u64_from_json(data, &mut at)?;
j_expect(data, &mut at, 44)?;
at = rt::json::skip_ws(data, at);
if at >= data.len() as u64 || data[at as usize] != 123 {
return Err(Bad { at, field: None, expected: Str::lit("ncdu metadata object"), found: rt::json::Token::Other });
}
rt::json::skip_value(data, &mut at)?;
j_expect(data, &mut at, 44)?;
at = rt::json::skip_ws(data, at);
if at >= data.len() as u64 {
return Err(Bad { at, field: None, expected: Str::lit("unexpected eof"), found: rt::json::Token::End });
}
if data[at as usize] == 123 {
let rm: ParsedMeta = parse_meta_obj(data, &mut at)?;
let is_excl: bool = !matches!(rm.excl, ExcludeKind::None);
let rk: EntryKind = meta_leaf_kind(&rm);
let mut t: Tree = tree_for_root(&rm.name, rm.dev, if is_excl {
0
} else {
rm.dsize
}, if is_excl {
0
} else {
rm.asize
}, rm.mtime);
t.nodes[0].flags = pack_flags(rk, rm.excl, if rm.read_err {
FLAG_READ_ERR
} else {
0
});
t.dir_count = 0;
if rm.read_err {
t.error_count = 1;
}
if is_excl {
t.excluded_count = 1;
} else if matches!(rk, EntryKind::File) {
t.file_count = 1;
} else if matches!(rk, EntryKind::Symlink) {
t.symlink_count = 1;
}
j_expect(data, &mut at, 93)?;
at = rt::json::skip_ws(data, at);
if at != data.len() as u64 {
return Err(Bad { at, field: None, expected: Str::lit("end of input"), found: rt::json::Token::Other });
}
return Ok(t);
}
j_expect(data, &mut at, 91)?;
let root_m: ParsedMeta = parse_meta_obj(data, &mut at)?;
let root_excl: bool = !matches!(root_m.excl, ExcludeKind::None);
let mut tree: Tree = tree_for_root(&root_m.name, root_m.dev, if root_excl {
0
} else {
root_m.dsize
}, if root_excl {
0
} else {
root_m.asize
}, root_m.mtime);
tree.nodes[0].flags = pack_flags(EntryKind::Dir, root_m.excl, if root_m.read_err {
FLAG_READ_ERR
} else {
0
});
if root_m.read_err {
tree.error_count = 1;
}
if root_excl {
tree.excluded_count = 1;
tree.dirs[0].scan_state = SCAN_DONE;
}
let mut stack: Vec<ImportFrame> = vec![ImportFrame { dir_node: ROOT_ID, dev: root_m.dev, sum_d: 0, sum_a: 0, sum_items: 0, excluded: root_excl, kids: Vec::new() }];
while !stack.is_empty() {
at = rt::json::skip_ws(data, at);
if at < data.len() as u64 && data[at as usize] == 93 {
at += 1;
let fr: ImportFrame = match stack.pop().ok_or(NotFound {}) { Ok(v) => v, Err(NotFound {  }) => break, };
if !fr.excluded {
let cs: u32 = tree.children.len() as u64 as u32;
buf_reserve(&mut tree.children, fr.kids.len() as u64);
for i in 0..fr.kids.len() as u64 {
tree.children.push(fr.kids[i as usize]);
}
let ni: u64 = fr.dir_node.raw as u64;
let di: u64 = tree.nodes[ni as usize].aux as u64;
tree.dirs[di as usize].child_start = cs;
tree.dirs[di as usize].child_len = fr.kids.len() as u64 as u32;
tree.dirs[di as usize].scan_state = SCAN_DONE;
if fr.sum_items > 0 || fr.sum_d > 0 || fr.sum_a > 0 {
tree.nodes[ni as usize].dsize = add_sat(tree.nodes[ni as usize].dsize, fr.sum_d);
tree.nodes[ni as usize].asize = add_sat(tree.nodes[ni as usize].asize, fr.sum_a);
tree.dirs[di as usize].items = add_sat(tree.dirs[di as usize].items, fr.sum_items);
if !stack.is_empty() {
let pi: u64 = stack.len() as u64 - 1;
stack[pi as usize].sum_d = add_sat(stack[pi as usize].sum_d, fr.sum_d);
stack[pi as usize].sum_a = add_sat(stack[pi as usize].sum_a, fr.sum_a);
stack[pi as usize].sum_items = add_sat(stack[pi as usize].sum_items, fr.sum_items);
}
}
}
continue;
}
j_expect(data, &mut at, 44)?;
at = rt::json::skip_ws(data, at);
if at >= data.len() as u64 {
return Err(Bad { at, field: None, expected: Str::lit("unexpected eof"), found: rt::json::Token::End });
}
let ti: u64 = stack.len() as u64 - 1;
let parent_id: NodeId = stack[ti as usize].dir_node;
let parent_dev: u64 = stack[ti as usize].dev;
let parent_excl: bool = stack[ti as usize].excluded;
if data[at as usize] == 91 {
if stack.len() as u64 >= NCDU_MAX_DEPTH {
return Err(Bad { at, field: None, expected: Str::lit("ncdu directory nesting exceeds 4096 levels"), found: rt::json::Token::Other });
}
at += 1;
let dm: ParsedMeta = parse_meta_obj(data, &mut at)?;
if parent_excl {
stack.push(ImportFrame { dir_node: ROOT_ID, dev: parent_dev, sum_d: 0, sum_a: 0, sum_items: 0, excluded: true, kids: Vec::new() });
continue;
}
let dev: u64 = if dm.has_dev {
dm.dev
} else {
parent_dev
};
let (noff, nlen) = tree.names.push_bytes(&dm.name);
let is_excl: bool = !matches!(dm.excl, ExcludeKind::None);
let cid: NodeId = NodeId { raw: tree.nodes.len() as u64 as u32 };
let didx: u32 = tree.dirs.len() as u64 as u32;
let od: u64 = if is_excl {
0
} else {
dm.dsize
};
let oa: u64 = if is_excl {
0
} else {
dm.asize
};
tree.nodes.push(Node { dsize: od, asize: oa, parent: parent_id, aux: didx, name_off: noff, name_len: nlen, flags: pack_flags(EntryKind::Dir, dm.excl, if dm.read_err {
FLAG_READ_ERR
} else {
0
}) });
let dev_idx__ = tree.intern_dev(dev);
tree.dirs.push(DirMeta { node: cid, child_start: 0, child_len: 0, hl_stamp: 0, items: 0, mtime: dm.mtime, own_dsize: od, own_asize: oa, dev_idx: dev_idx__, scan_state: if is_excl {
SCAN_DONE
} else {
SCAN_SCANNING
}, ino: 0 });
stack[ti as usize].kids.push(cid);
if dm.read_err {
tree.error_count += 1;
}
if is_excl {
tree.excluded_count += 1;
} else {
tree.dir_count += 1;
stack[ti as usize].sum_d = add_sat(stack[ti as usize].sum_d, od);
stack[ti as usize].sum_a = add_sat(stack[ti as usize].sum_a, oa);
stack[ti as usize].sum_items += 1;
}
stack.push(ImportFrame { dir_node: cid, dev, sum_d: 0, sum_a: 0, sum_items: 0, excluded: is_excl, kids: Vec::new() });
} else {
let fm: ParsedMeta = parse_meta_obj(data, &mut at)?;
if parent_excl {
continue;
}
let (cid, dd, da, di_cnt) = add_imported_leaf(&mut tree, parent_id, parent_dev, &fm);
stack[ti as usize].kids.push(cid);
stack[ti as usize].sum_d = add_sat(stack[ti as usize].sum_d, dd);
stack[ti as usize].sum_a = add_sat(stack[ti as usize].sum_a, da);
stack[ti as usize].sum_items += di_cnt;
}
}
j_expect(data, &mut at, 93)?;
at = rt::json::skip_ws(data, at);
if at != data.len() as u64 {
return Err(Bad { at, field: None, expected: Str::lit("end of input"), found: rt::json::Token::Other });
}
tree.finalize_hardlinks();
Ok(tree)
}
