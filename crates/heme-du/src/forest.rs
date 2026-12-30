//! `apps/bdu/forest.blood`.
use crate::*;

#[derive(Debug)]
pub struct Forest {
pub trees: Vec<Tree>,
/// Operands whose root could not be opened. Each is already reported on stderr; the count
/// makes the run exit 1 while every other operand still scans and prints, as GNU `du` does.
pub failed: u64,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct DuFrame {
pub(crate) id: NodeId,
pub(crate) next: u64,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct SumDuFrame {
pub(crate) ticket: u32,
pub(crate) next: u32,
pub(crate) prev_len: u32,
}

pub(crate) const DU_NO_CHILD: u32 = 0xFFFF_FFFF;

pub fn du_unit(block: BlockUnit) -> u64 {
match block {
BlockUnit::Bytes => 1,
BlockUnit::KiB => 1024,
BlockUnit::MiB => 1_048_576,
BlockUnit::Human => 1,
BlockUnit::Blocks(size) => size,
BlockUnit::Suffixed(suffix) => block_suffix_bytes(suffix),
}
}

/// One `du` size field: block counts for `-b/-k/-m/-B` (with the unit suffix for a bare `-B UNIT`),
/// and `du -h`'s compact `4.0K` for `-h`.
pub fn push_du_size(out: &mut Bytes, bytes: u64, block: BlockUnit, si: bool) {
match block {
BlockUnit::Human => push_du_human(out, bytes, si),
BlockUnit::Suffixed(suffix) => {
rt::bytes::bytes_::push_u64(out, du_qty(bytes, block_suffix_bytes(suffix)));
match suffix {
BlockSuffix::Short(p) => rt::push_byte(out, unit_prefix_letter(p)),
BlockSuffix::Decimal(p) => {
rt::push_byte(out, if matches!(p, UnitPrefix::K) {
b'k'
} else {
unit_prefix_letter(p)
});
rt::push_byte(out, b'B');
},
BlockSuffix::Binary(p) => {
rt::push_byte(out, unit_prefix_letter(p));
rt::push_bytes(out, "iB".as_bytes());
},
}
},
_ => rt::bytes::bytes_::push_u64(out, du_qty(bytes, du_unit(block))),
}
}

/// Bytes to whole `du` blocks, rounding up like GNU `du` (`-b` and `-B1` print exact bytes, and
/// an empty entry is `0` blocks, never one).
pub(crate) fn du_qty(bytes: u64, unit: u64) -> u64 {
if unit <= 1 {
return bytes;
}
let rem: u64 = bytes % unit;
if rem == 0 {
bytes / unit
} else {
bytes / unit + 1
}
}

impl Tree {
pub fn du_bytes(&self, apparent: bool) -> u64 {
let n: Node = self.nodes[0];
if apparent {
n.asize
} else {
n.dsize
}
}
}

/// `du`-compatible lines for a `Tree`: every directory (or just the root under `-s`), children
/// before parents, quantized to the requested block unit and filtered by `-t`.
pub fn render_du_tree(t: &Tree, opts: ReportOpts, with_total: bool, out: &mut Bytes) {
let mut pbuf: Bytes = Bytes::with_capacity(t.root_path.len() + 64);
if !t.is_dir(ROOT_ID) {
let sz: u64 = t.du_bytes(opts.apparent);
if size_ok(sz, opts) {
pbuf.clear();
t.push_path_into(ROOT_ID, &mut pbuf);
push_du_size(out, sz, opts.block, opts.si);
rt::push_byte(out, 9);
rt::push_bytes(out, &pbuf);
rt::push_byte(out, 10);
}
if with_total {
push_du_size(out, sz, opts.block, opts.si);
rt::push_bytes(out, "\ttotal\n".as_bytes());
}
return;
}
if opts.summarize {
let sz: u64 = t.du_bytes(opts.apparent);
if size_ok(sz, opts) {
pbuf.clear();
t.push_path_into(ROOT_ID, &mut pbuf);
push_du_size(out, sz, opts.block, opts.si);
rt::push_byte(out, 9);
rt::push_bytes(out, &pbuf);
rt::push_byte(out, 10);
}
} else {
// Children-before-parent, siblings in directory (readdir) order: the same traversal
// order GNU du prints, so `bdu -c` reads like `du -c` on the same tree.
let mut frames: Vec<DuFrame> = vec![DuFrame { id: ROOT_ID, next: 0 }];
while !frames.is_empty() {
let fi: u64 = frames.len() as u64 - 1;
let cur: NodeId = frames[fi as usize].id;
let dm: DirMeta = t.dirs[t.nodes[cur.raw as u64 as usize].aux as u64 as usize];
let cs: u64 = dm.child_start as u64;
let next: u64 = frames[fi as usize].next;
if next < dm.child_len as u64 {
frames[fi as usize].next = next + 1;
let cid: NodeId = t.children[(cs + next) as usize];
let cn: Node = t.nodes[cid.raw as u64 as usize];
if !cn.flags.has(FLAG_DELETED) && matches!(cn.flags.exclude(), ExcludeKind::None) && matches!(cn.flags.kind(), EntryKind::Dir) {
frames.push(DuFrame { id: cid, next: 0 });
}
continue;
}
let _ = match frames.pop().ok_or(NotFound {}) { Ok(v) => v, Err(NotFound {  }) => break, };
let n: Node = t.nodes[cur.raw as u64 as usize];
let sz: u64 = if opts.apparent {
n.asize
} else {
n.dsize
};
if !size_ok(sz, opts) {
continue;
}
if cur != ROOT_ID && !depth_ok(depth_of(t, cur), opts.max_depth) {
continue;
}
pbuf.clear();
t.push_path_into(cur, &mut pbuf);
push_du_size(out, sz, opts.block, opts.si);
rt::push_byte(out, 9);
rt::push_bytes(out, &pbuf);
rt::push_byte(out, 10);
}
}
if with_total {
push_du_size(out, t.du_bytes(opts.apparent), opts.block, opts.si);
rt::push_bytes(out, "\ttotal\n".as_bytes());
}
}

/// `du`-compatible lines for a streaming `SummaryReport` (same facts, no arena).
pub fn render_du_summary(rep: &SummaryReport, opts: ReportOpts, with_total: bool, out: &mut Bytes) {
let mut pbuf: Bytes = Bytes::with_capacity(rep.root_path.len() + 64);
let root_sz: u64 = if opts.apparent {
rep.root_asize
} else {
rep.root_dsize
};
if !rep.root_is_dir || opts.summarize || rep.dirs.is_empty() {
if size_ok(root_sz, opts) {
pbuf.clear();
push_sum_dir_path(rep, 0, &mut pbuf);
push_du_size(out, root_sz, opts.block, opts.si);
rt::push_byte(out, 9);
rt::push_bytes(out, &pbuf);
rt::push_byte(out, 10);
}
} else {
let nd: u64 = rep.dirs.len() as u64;
let mut first: Vec<u32> = vec![DU_NO_CHILD; nd as usize];
let mut last: Vec<u32> = vec![DU_NO_CHILD; nd as usize];
let mut nexts: Vec<u32> = vec![DU_NO_CHILD; nd as usize];
for tk in 1..nd {
let d: SumDir = rep.dirs[tk as usize];
if !d.present {
continue;
}
let p: u64 = d.parent_ticket as u64;
if p >= nd {
continue;
}
if last[p as usize] == DU_NO_CHILD {
first[p as usize] = tk as u32;
} else {
nexts[last[p as usize] as u64 as usize] = tk as u32;
}
last[p as usize] = tk as u32;
}
push_sum_dir_path(rep, 0, &mut pbuf);
let mut frames: Vec<SumDuFrame> = vec![SumDuFrame { ticket: 0, next: first[0], prev_len: 0 }];
while !frames.is_empty() {
let fi: u64 = frames.len() as u64 - 1;
let f: SumDuFrame = frames[fi as usize];
if f.next != DU_NO_CHILD {
frames[fi as usize].next = nexts[f.next as u64 as usize];
let ct: u64 = f.next as u64;
let saved: u32 = pbuf.len() as u64 as u32;
let cd: SumDir = rep.dirs[ct as usize];
push_path_sep_if_needed(&mut pbuf, rt::path::host_flavor());
rep.names.push_into(cd.name_off, cd.name_len, &mut pbuf);
frames.push(SumDuFrame { ticket: f.next, next: first[ct as usize], prev_len: saved });
continue;
}
let _ = match frames.pop().ok_or(NotFound {}) { Ok(v) => v, Err(NotFound {  }) => break, };
let tk: u64 = f.ticket as u64;
if tk < nd {
let d: SumDir = rep.dirs[tk as usize];
if d.present && (tk == 0 || depth_ok(d.depth as u64, opts.max_depth)) {
let sz: u64 = if opts.apparent {
d.asize
} else {
d.dsize
};
if size_ok(sz, opts) {
push_du_size(out, sz, opts.block, opts.si);
rt::push_byte(out, 9);
rt::push_bytes(out, &pbuf);
rt::push_byte(out, 10);
}
}
}
pbuf.truncate(f.prev_len as u64 as usize);
}
}
if with_total {
push_du_size(out, root_sz, opts.block, opts.si);
rt::push_bytes(out, "\ttotal\n".as_bytes());
}
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) struct PendingId(FileId);

// The three-field std.Hash derive of std.sys.FileId, absent in heme-rt.
impl rt::Hash for PendingId {
fn hash(&self) -> u64 {
let mut h = 0xcbf2_9ce4_8422_2325u64;
for v in [self.0.dev, self.0.low, self.0.high] {
h = (h ^ rt::Hash::hash(&v)).wrapping_mul(0x0000_0100_0000_01b3);
}
h
}
}

pub(crate) fn seen_with_pending_has(seen: &[FileId], pending: &Set<PendingId>, key: FileId) -> bool {
pending.contains(&PendingId(key)) || seen_hl_has(seen, key)
}

pub(crate) fn seen_with_pending_take(seen: &[FileId], pending: &mut Set<PendingId>, key: FileId) -> bool {
if pending.contains(&PendingId(key)) || seen_hl_has(seen, key) {
return true;
}
let _ = pending.insert(PendingId(key));
false
}

pub(crate) fn flush_pending_hl(seen: &mut Vec<FileId>, pending: &mut Set<PendingId>) {
if pending.len() == 0 {
return;
}
let mut keys: Vec<FileId> = Vec::with_capacity(pending.len() as usize);
for &k in pending.items_view().iter() {
keys.push(k.0);
}
rt::vec_::sort(&mut keys);
seen_inodes_merge(seen, &keys);
pending.clear();
}

/// Scans every operand in command order. A root whose directory inode was already walked (e.g.
/// `bdu . sub`) is skipped whole, and hardlinked inodes already credited by an earlier root are
/// revoked here, so totals never count one file twice.
pub fn scan_forest(raw_paths: &Vec<Bytes>, scan: &ScanOpts) -> Result<Forest, IoError> {
let mut trees: Vec<Tree> = Vec::new();
let mut failed: u64 = 0;
let mut seen_dirs: Vec<FileId> = Vec::new();
// One inode set for the whole run: cross-root hardlinks and file operands share it, so a
// file operand and a hardlink to it inside a later directory are the same inode.
let mut seen_hl: Vec<FileId> = Vec::new();
let mut pending_hl: Set<PendingId> = rt::Set::new();
// GNU `du` counts each inode once across ALL operands, not only hardlinked ones. The tracked
// set makes `bdu -sc d d/f` pay for `d/f` inside `d` and print nothing for the duplicate file
// operand; it is recorded only for a multi-operand run, so a single root keeps the fast path.
let track: bool = raw_paths.len() > 1 && !scan.count_links;
let mut seen_inodes: Vec<FileId> = Vec::new();
let mut pending_inodes: Set<PendingId> = rt::Set::new();
for k in 0..raw_paths.len() as u64 {
let raw = &raw_paths[k as usize];
// `-l` counts every name again, so an operand already walked inside an earlier one must
// still be scanned: only the default inode-deduplicating mode skips the whole root.
if k > 0 && !scan.count_links {
let (dev, ino, kind) = probe_root_ident(raw, scan.deref || scan.deref_args);
if ino != 0 {
if matches!(kind, EntryKind::Dir) {
if seen_hl_has(&seen_dirs, FileId { dev, low: ino, high: 0 }) {
continue;
}
} else if seen_with_pending_has(&seen_inodes, &pending_inodes, FileId { dev, low: ino, high: 0 }) {
continue;
}
}
}
let mut sopts: ScanOpts = scan.clone_opts();
sopts.track_inodes = track;
let (mut tree, sc) = scan_tree_bytes_with_progress(raw, sopts);
// One operand that cannot be opened is that operand's failure, not the run's: report it
// the way `du` reports an unreadable operand and keep scanning the rest, so
// `bdu -s dir nope` still prints dir and exits 1 instead of losing both.
if sc.root_errno != 0 {
let lbl: Str = human_sanitize_str(&bytes_to_str_lossy(&raw_paths[k as usize], 0, raw.len() as u64));
rt::sys::stdio::eprintln(&rt::text(&[&"hdu: cannot access '", &lbl, &"': ", &(Errno { code: sc.root_errno }).message()]));
if !sc.root_open_only {
failed += 1;
continue;
}
// Already printed above; clear so callers emitting `tree.diag_errors` do not duplicate it.
tree.diag_errors.clear();
}
tree.finalize_hardlinks();
if !scan.count_links {
// A file operand names the inode itself, and it has no directory-entry record: enter
// its identity into both cross-root sets before a later operand is scanned.
if track && !tree.is_dir(ROOT_ID) && tree.root_ino != 0 {
let root_key: FileId = FileId { dev: tree.devs[0], low: tree.root_ino, high: 0 };
let _ = seen_with_pending_take(&seen_hl, &mut pending_hl, root_key);
let _ = seen_with_pending_take(&seen_inodes, &mut pending_inodes, root_key);
}
// A file operand names the inode itself: GNU `du` prints the first such operand and
// skips later ones (`bdu f f`, `bdu a/x b/y`, `bdu a/x b`). With inode tracking on,
// the pre-scan probe above already skipped a duplicate; a single-root run has none.
if !track && !tree.is_dir(ROOT_ID) && tree.root_ino != 0 {
if seen_with_pending_take(&seen_hl, &mut pending_hl, FileId { dev: tree.devs[0], low: tree.root_ino, high: 0 }) {
continue;
}
}
if !tree.hl.recs.is_empty() {
flush_pending_hl(&mut seen_hl, &mut pending_hl);
tree.dedupe_against_roots(&mut seen_hl);
}
if track && !tree.inodes.is_empty() {
flush_pending_hl(&mut seen_inodes, &mut pending_inodes);
tree.dedupe_tracked_inodes(&mut seen_inodes);
}
}
tree.revoke_seen_dirs(&seen_dirs);
tree.merge_dir_identities(&mut seen_dirs);
trees.push(tree);
}
Ok(Forest { trees, failed })
}

impl Forest {
pub(crate) fn total_bytes(&self, apparent: bool) -> u64 {
let mut total: u64 = 0;
for i in 0..self.trees.len() as u64 {
total = add_sat(total, self.trees[i as usize].du_bytes(apparent));
}
total
}
}

pub fn render_forest_human(f: &Forest, opts: ReportOpts, out: &mut Bytes) {
for i in 0..f.trees.len() as u64 {
if i > 0 {
rt::push_byte(out, 10);
}
render_human(&f.trees[i as usize], opts, out);
}
}

/// Whether `t` is a directory operand whose non-excluded entries were all removed by deduplication.
pub(crate) fn dir_emptied_by_dedupe(t: &Tree) -> bool {
if !t.is_dir(ROOT_ID) {
return false;
}
let mut removed: bool = false;
for i in 1..t.nodes.len() as u64 {
let flags: ItemFlags = t.nodes[i as usize].flags;
if !matches!(flags.exclude(), ExcludeKind::None) {
continue;
}
if flags.has(FLAG_DELETED) {
removed = true;
} else {
return false;
}
}
removed
}

pub fn render_forest_paths(f: &Forest, opts: ReportOpts, out: &mut Bytes) {
if opt_zero(opts.top) {
return;
}
let sep: u8 = if opts.nul_delim {
0
} else {
10
};
for i in 0..f.trees.len() as u64 {
let before: u64 = out.len() as u64;
render_paths(&f.trees[i as usize], opts, out);
// A directory whose only content was a cross-operand duplicate still names an operand
// when its root passes the same filter and row limit (GNU du -a does the same).
if out.len() as u64 == before && dir_emptied_by_dedupe(&f.trees[i as usize]) && path_row_ok(&f.trees[i as usize], ROOT_ID, opts, 0) {
f.trees[i as usize].push_path_into(ROOT_ID, out);
rt::push_byte(out, sep);
}
}
}

pub fn render_forest_json(f: &Forest, opts: ReportOpts, out: &mut Bytes) {
let mut tmp: Bytes = Bytes::with_capacity(4096);
rt::push_bytes(out, "{\"total_bytes\":".as_bytes());
rt::bytes::bytes_::push_u64(out, f.total_bytes(opts.apparent));
rt::push_bytes(out, ",\"roots\":[".as_bytes());
for i in 0..f.trees.len() as u64 {
if i > 0 {
rt::push_byte(out, 44);
}
tmp.clear();
render_json(&f.trees[i as usize], opts, &mut tmp);
if !tmp.is_empty() && tmp[tmp.len() - 1] == 10 {
tmp.truncate(tmp.len() - 1);
}
rt::push_bytes(out, &tmp);
}
rt::push_bytes(out, "]}\n".as_bytes());
}

pub fn render_forest_du(f: &Forest, opts: ReportOpts, out: &mut Bytes) {
for i in 0..f.trees.len() as u64 {
render_du_tree(&f.trees[i as usize], opts, false, out);
}
if opts.total {
push_du_size(out, f.total_bytes(opts.apparent), opts.block, opts.si);
rt::push_bytes(out, "\ttotal\n".as_bytes());
}
}
