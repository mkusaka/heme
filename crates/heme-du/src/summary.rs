//! `apps/bdu/summary.blood`.
use crate::*;

#[derive(Clone, Copy, Debug)]
pub struct SumDir {
pub parent_ticket: u32,
pub entry_ord: u32,
pub depth: u32,
pub hl_stamp: u32,
pub only_child_ticket: u32,
pub dsize: u64,
pub asize: u64,
pub items: u64,
pub name_off: NameOff,
pub name_len: u16,
pub present: bool,
}

#[derive(Clone, Copy, Debug)]
pub struct SumTopFile {
pub parent_ticket: u32,
pub entry_ord: u32,
pub depth: u32,
pub kind: EntryKind,
pub dsize: u64,
pub asize: u64,
pub name_off: NameOff,
pub name_len: u16,
}

#[derive(Clone, Copy, Debug)]
pub struct SumHlHit {
pub parent_ticket: u32,
pub entry_ord: u32,
pub depth: u32,
pub kind: EntryKind,
pub dev: u64,
pub ino: u64,
pub dsize: u64,
pub asize: u64,
pub name_off: NameOff,
pub name_len: u16,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct SumWorkerDir {
pub(crate) ticket: u32,
pub(crate) parent_ticket: u32,
pub(crate) entry_ord: u32,
pub(crate) depth: u32,
pub(crate) only_child_ticket: u32,
pub(crate) dsize: u64,
pub(crate) asize: u64,
pub(crate) items: u64,
pub(crate) name_off: NameOff,
pub(crate) name_len: u16,
}

#[derive(Debug)]
pub struct ExtTable {
pub stats: Vec<ExtStat>,
pub slots: Vec<u32>,
pub scratch: Bytes,
}

impl ExtTable {
pub fn new() -> ExtTable {
ExtTable { stats: Vec::new(), slots: Vec::new(), scratch: Bytes::new() }
}
}

#[derive(Debug)]
pub struct SummaryReport {
pub root_path: Str,
pub root_raw: Bytes,
pub root_is_dir: bool,
pub root_kind: EntryKind,
pub root_dsize: u64,
pub root_asize: u64,
pub dirs: Vec<SumDir>,
pub names: NameSlab,
pub top_files: Vec<SumTopFile>,
pub hl_dup_files: Vec<SumTopFile>,
pub exts: Vec<ExtStat>,
pub diag_errors: Vec<ScanErrDiag>,
pub file_count: u64,
pub symlink_count: u64,
pub dir_count: u64,
pub error_count: u64,
pub excluded_count: u64,
pub scan_ms: u64,
/// File rows the uncapped `entries` view would list (hardlinks counted at their credited
/// name), so `--json` can say how many rows a `--top` cut away.
pub file_rows: u64,
/// Non-zero when the root directory existed and was statted, but could not be opened for reading.
pub root_open_errno: i32,
}

#[inline]
pub fn sum_file_sz(f: SumTopFile, apparent: bool) -> u64 {
if apparent {
f.asize
} else {
f.dsize
}
}

#[inline]
pub(crate) fn top_slab_thresh(limit: u64) -> u64 {
if limit > 4 {
limit.saturating_mul(256)
} else {
1024
}
}

#[derive(Clone, Copy, Debug)]
pub struct RelSpan {
pub off: u64,
pub len: u64,
}

/// Bounded, compacted relative parent paths kept parallel to a worker's `top_files` so equal
/// `(size, leaf)` cutoff ties break by path rather than dynamic `parent_ticket`.
#[derive(Debug)]
pub struct TopRelPaths {
pub spans: Vec<RelSpan>,
pub bytes: Bytes,
pub compact_at: u64,
}

impl TopRelPaths {
pub fn new() -> TopRelPaths {
TopRelPaths { spans: Vec::new(), bytes: Bytes::new(), compact_at: 0 }
}
}

impl TopRelPaths {
pub(crate) fn insert_at(&mut self, pos: u64, evicted: bool, limit: u64, rel: &[u8]) {
let off: u64 = self.bytes.len() as u64;
let rlen: u64 = rel.len() as u64;
if rlen > 0 {
rt::push_bytes(&mut self.bytes, rel);
}
let span: RelSpan = RelSpan { off, len: rlen };
if !evicted {
self.spans.push(span);
}
let mut k: u64 = self.spans.len() as u64 - 1;
while k > pos {
self.spans[k as usize] = self.spans[(k - 1) as usize];
k -= 1;
}
self.spans[pos as usize] = span;
let base: u64 = top_slab_thresh(limit);
let thresh: u64 = if self.compact_at > base {
self.compact_at
} else {
base
};
if evicted && self.bytes.len() as u64 > thresh {
let mut live: u64 = 0;
for i in 0..self.spans.len() as u64 {
live += self.spans[i as usize].len;
}
let mut fresh: Bytes = Bytes::with_capacity(live as usize);
for i in 0..self.spans.len() as u64 {
let sp: RelSpan = self.spans[i as usize];
let noff: u64 = fresh.len() as u64;
if sp.len > 0 {
rt::push_bytes(&mut fresh, &self.bytes[sp.off as usize..(sp.off + sp.len) as usize]);
}
self.spans[i as usize] = RelSpan { off: noff, len: sp.len };
}
self.bytes = fresh;
self.compact_at = live.saturating_mul(2);
}
}
}

pub fn compact_top_file_names(top: &mut Vec<SumTopFile>, slab: &mut NameSlab) {
let mut fresh: Bytes = Bytes::with_capacity((top.len() as u64 * 32) as usize);
for i in 0..top.len() as u64 {
let fo: u64 = top[i as usize].name_off.raw as u64;
let new_off: u32 = fresh.len() as u64 as u32;
rt::push_bytes(&mut fresh, &slab.bytes[fo as usize..(fo + top[i as usize].name_len as u64) as usize]);
top[i as usize].name_off = NameOff { raw: new_off };
}
slab.bytes = fresh;
}

/// Appends a worker's file row without a size-cap or insertion sort; `--sort name|count` needs
/// every file before it can pick the leaders, exactly like the `Tree` rows it must match.
pub(crate) fn push_worker_top_file_unranked(top: &mut Vec<SumTopFile>, slab: &mut NameSlab, parent_ticket: u32, entry_ord: u32, depth: u32, kind: EntryKind, dsize: u64, asize: u64, raw_leaf: &[u8]) {
let (noff, nlen) = slab.push_bytes(raw_leaf);
top.push(SumTopFile { parent_ticket, entry_ord, depth, kind, dsize, asize, name_off: noff, name_len: nlen });
}

#[inline]
pub(crate) fn cmp_top_cand_at(top: &Vec<SumTopFile>, slab: &NameSlab, idx: u64, apparent: bool, sz: u64, leaf: &[u8], tie_cmp: impl FnOnce(u64, SumTopFile) -> Ordering) -> Ordering {
let other: SumTopFile = top[idx as usize];
let sc: Ordering = sum_file_sz(other, apparent).cmp(&sz);
if !matches!(sc, Ordering::Equal) {
return sc;
}
let oo: u64 = other.name_off.raw as u64;
let nc: Ordering = cmp_byte_slices(leaf, &slab.bytes[oo as usize..(oo + other.name_len as u64) as usize]);
if !matches!(nc, Ordering::Equal) {
return nc;
}
tie_cmp(idx, other)
}

/// Shared bounded insertion into `top` (`top.len() <= limit`), rejecting below-cutoff rows
/// before writing to `slab` and compacting evicted leaf bytes past `top_slab_thresh(limit)`.
/// `tie_cmp(idx, other)` receives `other`'s original index before any shift.
pub(crate) fn consider_top_file(top: &mut Vec<SumTopFile>, slab: &mut NameSlab, limit: u64, apparent: bool, parent_ticket: u32, entry_ord: u32, depth: u32, kind: EntryKind, dsize: u64, asize: u64, raw_leaf: &[u8], mut tie_cmp: impl FnMut(u64, SumTopFile) -> Ordering) -> Option<u64> {
if limit == 0 {
return None;
}
let sz: u64 = if apparent {
asize
} else {
dsize
};
let full: bool = top.len() as u64 == limit;
if full && sz < sum_file_sz(top[(limit - 1) as usize], apparent) {
return None;
}
let leaf_n: u64 = if raw_leaf.len() <= 65535 {
raw_leaf.len() as u64
} else if rt::bytes::is_valid_utf8(raw_leaf) {
clamp_utf8_prefix(raw_leaf, 65535)
} else {
65535
};
let leaf = &raw_leaf[..leaf_n as usize];
if full && !matches!(cmp_top_cand_at(top, slab, limit - 1, apparent, sz, leaf, &mut tie_cmp), Ordering::Less) {
return None;
}
let (noff, nlen) = slab.push_bytes(leaf);
let cand: SumTopFile = SumTopFile { parent_ticket, entry_ord, depth, kind, dsize, asize, name_off: noff, name_len: nlen };
let mut pos: u64 = if full {
limit - 1
} else {
top.push(cand);
top.len() as u64 - 1
};
while pos > 0 {
if matches!(cmp_top_cand_at(top, slab, pos - 1, apparent, sz, leaf, &mut tie_cmp), Ordering::Less) {
top[pos as usize] = top[(pos - 1) as usize];
pos -= 1;
} else {
break;
}
}
top[pos as usize] = cand;
if full && slab.bytes.len() as u64 > top_slab_thresh(limit) {
compact_top_file_names(top, slab);
}
Some(pos)
}

pub fn consider_worker_top_file(top: &mut Vec<SumTopFile>, slab: &mut NameSlab, rels: &mut TopRelPaths, limit: u64, apparent: bool, parent_ticket: u32, entry_ord: u32, depth: u32, kind: EntryKind, dsize: u64, asize: u64, parent_rel: &[u8], raw_leaf: &[u8]) {
assert_eq!(rels.spans.len() as u64, top.len() as u64);
let was_full: bool = top.len() as u64 == limit;
let ins: Option<u64> = consider_top_file(top, slab, limit, apparent, parent_ticket, entry_ord, depth, kind, dsize, asize, raw_leaf, |idx, other| {
let sp: RelSpan = rels.spans[idx as usize];
let pc: Ordering = cmp_byte_slices(parent_rel, &rels.bytes[sp.off as usize..(sp.off + sp.len) as usize]);
if !matches!(pc, Ordering::Equal) {
return pc;
}
parent_ticket.cmp(&other.parent_ticket).then(entry_ord.cmp(&other.entry_ord))
});
if let Some(pos) = ins {
rels.insert_at(pos, was_full, limit, parent_rel);
}
}

#[derive(Debug)]
pub(crate) struct SummarySink {
pub(crate) rep_opts: ReportOpts,
pub(crate) top_limit: u64,
pub(crate) count_links: bool,
pub(crate) deref: bool,
pub(crate) keep_all_files: bool,
pub(crate) dirs: Vec<SumWorkerDir>,
pub(crate) dir_names: NameSlab,
pub(crate) top_files: Vec<SumTopFile>,
pub(crate) file_names: NameSlab,
pub(crate) top_rels: TopRelPaths,
pub(crate) hl_hits: Vec<SumHlHit>,
pub(crate) hl_names: NameSlab,
pub(crate) ext_tab: ExtTable,
pub(crate) diags: Vec<ScanErrDiag>,
pub(crate) files: u64,
pub(crate) symlinks: u64,
pub(crate) dirs_count: u64,
pub(crate) errors: u64,
pub(crate) excluded: u64,
pub(crate) file_rows: u64,
pub(crate) cur_acc_d: u64,
pub(crate) cur_acc_a: u64,
pub(crate) cur_acc_items: u64,
pub(crate) cur_direct_non_dirs: u32,
}

pub(crate) fn new_summary_sink(rep_opts: ReportOpts, count_links: bool, deref: bool) -> SummarySink {
SummarySink::new(rep_opts, count_links, deref)
}

impl SummarySink {
pub(crate) fn new(rep_opts: ReportOpts, count_links: bool, deref: bool) -> SummarySink {
SummarySink { rep_opts, top_limit: rep_opts.top.unwrap_or(20), count_links, deref, keep_all_files: matches!(rep_opts.sort, SortKey::Name) || matches!(rep_opts.sort, SortKey::Count), dirs: Vec::new(), dir_names: NameSlab::empty(), top_files: Vec::new(), file_names: NameSlab::empty(), top_rels: TopRelPaths::new(), hl_hits: Vec::new(), hl_names: NameSlab::empty(), ext_tab: ExtTable::new(), diags: Vec::new(), files: 0, symlinks: 0, dirs_count: 0, errors: 0, excluded: 0, file_rows: 0, cur_acc_d: 0, cur_acc_a: 0, cur_acc_items: 0, cur_direct_non_dirs: 0 }
}
}

pub(crate) fn push_job_leaf_name(job: &heme_walk::DirJob, dir_names: &mut NameSlab) -> (NameOff, u16) {
let nlen: u64 = job.leaf_len();
if nlen == 0 {
return (NameOff { raw: 0 }, 0);
}
let loff: u64 = job.leaf_off as u64;
dir_names.push_bytes(&job.path_cstr[loff as usize..(loff + nlen) as usize])
}

impl WalkSink for SummarySink {
fn want_mtime(&self) -> bool {
false
}
fn on_open_err(&mut self, job: &heme_walk::DirJob, own_err: RawDirMeta) {
self.errors += 1;
if own_err.errno_code != 0 {
self.diags.push(ScanErrDiag { path: job_path_str(job), code: own_err.errno_code });
}
let (d_noff, d_nlen) = push_job_leaf_name(job, &mut self.dir_names);
self.dirs.push(SumWorkerDir { ticket: job.ticket, parent_ticket: job.parent_ticket, entry_ord: job.entry_ord, depth: job.depth, only_child_ticket: 0, dsize: own_err.own_dsize, asize: 0, items: 0, name_off: d_noff, name_len: d_nlen });
}
fn begin_dir(&mut self, job: &heme_walk::DirJob, own: RawDirMeta) {
if own.read_err {
self.errors += 1;
if own.errno_code != 0 {
self.diags.push(ScanErrDiag { path: job_path_str(job), code: own.errno_code });
}
}
self.cur_acc_d = own.own_dsize;
self.cur_acc_a = 0;
self.cur_acc_items = 0;
self.cur_direct_non_dirs = 0;
}
fn on_dirent_err(&mut self, job: &heme_walk::DirJob, code: i32) {
self.errors += 1;
self.diags.push(ScanErrDiag { path: job_path_str(job), code });
}
fn on_entry(&mut self, job: &heme_walk::DirJob, cur_ord: u32, raw_leaf: &[u8], valid_utf8: bool, e: RawEntry) -> u64 {
let _ = valid_utf8;
let entry_ord: u32 = cur_ord;
if !matches!(e.exclude, ExcludeKind::None) {
self.excluded += 1;
return 0;
}
self.cur_acc_items += 1;
match e.kind {
EntryKind::Dir => {
self.dirs_count += 1;
if e.read_err {
self.cur_direct_non_dirs += 1;
}
},
EntryKind::File => {
self.files += 1;
self.cur_direct_non_dirs += 1;
},
EntryKind::Symlink => {
self.symlinks += 1;
self.cur_direct_non_dirs += 1;
},
EntryKind::Other => {
self.cur_direct_non_dirs += 1;
},
}
if e.read_err {
self.errors += 1;
if e.errno_code != 0 {
self.diags.push(ScanErrDiag { path: job_child_path_str(job, raw_leaf), code: e.errno_code });
}
return 0;
}
if matches!(e.kind, EntryKind::Dir) {
return 0;
}
let child_depth: u32 = job.depth + 1;
if should_dedupe_hardlink(self.count_links, self.deref, e.nlink, e.ino) {
let (hoff, hlen) = if self.top_limit > 0 || self.keep_all_files || self.rep_opts.by_ext {
self.hl_names.push_bytes(raw_leaf)
} else {
(NameOff { raw: 0 }, 0)
};
self.hl_hits.push(SumHlHit { parent_ticket: job.ticket, entry_ord, depth: child_depth, kind: e.kind, dev: e.dev, ino: e.ino, dsize: e.dsize, asize: e.asize, name_off: hoff, name_len: hlen });
return 0;
}
self.cur_acc_d = add_sat(self.cur_acc_d, e.dsize);
self.cur_acc_a = add_sat(self.cur_acc_a, e.asize);
let sz: u64 = if self.rep_opts.apparent {
e.asize
} else {
e.dsize
};
// Whether this file is a row at all is the filters' business, not the `--top` cap's: with
// `--top 0` no row is stored, yet `total_entries` must still count them.
if depth_ok(child_depth as u64, self.rep_opts.max_depth) && size_ok(sz, self.rep_opts) {
self.file_rows += 1;
if self.top_limit > 0 {
if self.keep_all_files {
push_worker_top_file_unranked(&mut self.top_files, &mut self.file_names, job.ticket, entry_ord, child_depth, e.kind, e.dsize, e.asize, raw_leaf);
} else if (self.top_files.len() as u64) < self.top_limit || sz >= sum_file_sz(self.top_files[(self.top_limit - 1) as usize], self.rep_opts.apparent) {
let parent_rel = &job.path_cstr[job.rel_off as u64 as usize..job.full_len() as usize];
{ let limit = self.top_limit; let apparent = self.rep_opts.apparent; consider_worker_top_file(&mut self.top_files, &mut self.file_names, &mut self.top_rels, limit, apparent, job.ticket, entry_ord, child_depth, e.kind, e.dsize, e.asize, parent_rel, raw_leaf) };
}
}
}
if self.rep_opts.by_ext {
record_ext_bytes(&mut self.ext_tab, raw_leaf, sz);
}
0
}
fn on_child_ticket(&mut self, sink_idx: u64, child_ticket: u32) {
let _ = sink_idx;
let _ = child_ticket;
}
fn end_dir(&mut self, job: &heme_walk::DirJob, sub_count: u32, first_child_ticket: u32) {
let only_child: u32 = if sub_count == 1 && self.cur_direct_non_dirs == 0 {
first_child_ticket
} else {
0
};
let (d_noff, d_nlen) = push_job_leaf_name(job, &mut self.dir_names);
self.dirs.push(SumWorkerDir { ticket: job.ticket, parent_ticket: job.parent_ticket, entry_ord: job.entry_ord, depth: job.depth, only_child_ticket: only_child, dsize: self.cur_acc_d, asize: self.cur_acc_a, items: self.cur_acc_items, name_off: d_noff, name_len: d_nlen });
}
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct SumHlBucket {
pub(crate) ino: u64,
pub(crate) dev: u64,
pub(crate) rec: u32,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct SumHlCanon {
pub(crate) has_val: bool,
pub(crate) worker_idx: u32,
pub(crate) hit_idx: u32,
pub(crate) parent_ticket: u32,
pub(crate) entry_ord: u32,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct SumHlRec {
pub(crate) dsize: u64,
pub(crate) asize: u64,
pub(crate) best: SumHlCanon,
pub(crate) lca: u32,
pub(crate) has_lca: bool,
}

/// Appends a directory ticket's relative path (root excluded) into `out` using a 256 B stack array.
pub(crate) fn push_sum_rel_path(dirs: &Vec<SumDir>, names: &NameSlab, ticket: u32, out: &mut Bytes) {
if ticket == 0 || ticket as u64 >= dirs.len() as u64 {
return;
}
let d0: SumDir = dirs[ticket as u64 as usize];
if d0.parent_ticket == 0 {
names.push_into(d0.name_off, d0.name_len, out);
return;
}
let mut stack: [u32; 64] = [0u32; 64];
let mut depth: u64 = 0;
let mut cur: u32 = ticket;
while cur != 0 && (cur as u64) < dirs.len() as u64 && depth < 64 {
stack[depth as usize] = cur;
depth += 1;
cur = dirs[cur as u64 as usize].parent_ticket;
}
let sep: u8 = path_sep_in(rt::path::host_flavor());
let start: u64 = out.len() as u64;
if cur != 0 && (cur as u64) < dirs.len() as u64 {
let mut ov: Vec<u32> = Vec::new();
while cur != 0 && (cur as u64) < dirs.len() as u64 {
ov.push(cur);
cur = dirs[cur as u64 as usize].parent_ticket;
}
let mut k: u64 = ov.len() as u64;
while k > 0 {
k -= 1;
if out.len() as u64 > start {
rt::push_byte(out, sep);
}
let d: SumDir = dirs[ov[k as usize] as u64 as usize];
names.push_into(d.name_off, d.name_len, out);
}
}
let mut k: u64 = depth;
while k > 0 {
k -= 1;
if out.len() as u64 > start {
rt::push_byte(out, sep);
}
let d: SumDir = dirs[stack[k as usize] as u64 as usize];
names.push_into(d.name_off, d.name_len, out);
}
}

/// The lowest common ancestor ticket of two directories, walking the deeper one up first.
pub(crate) fn sum_dir_lca(dirs: &Vec<SumDir>, a: u32, b: u32) -> u32 {
let mut x: u32 = a;
let mut y: u32 = b;
if x as u64 >= dirs.len() as u64 || y as u64 >= dirs.len() as u64 {
return 0;
}
let mut dx: u32 = dirs[x as u64 as usize].depth;
let mut dy: u32 = dirs[y as u64 as usize].depth;
while dx > dy {
x = dirs[x as u64 as usize].parent_ticket;
dx -= 1;
}
while dy > dx {
y = dirs[y as u64 as usize].parent_ticket;
dy -= 1;
}
while x != y {
x = dirs[x as u64 as usize].parent_ticket;
y = dirs[y as u64 as usize].parent_ticket;
}
x
}

/// Whether hit `a` comes strictly before hit `b` in traversal order (zero-alloc O(depth)).
pub(crate) fn sum_hit_order_less(dirs: &Vec<SumDir>, outs: &Vec<SummarySink>, a: SumHlCanon, b: SumHlCanon) -> bool {
let _ = outs;
let mut ax: u32 = a.parent_ticket;
let mut bx: u32 = b.parent_ticket;
let mut a_ord: u32 = a.entry_ord;
let mut b_ord: u32 = b.entry_ord;
if ax == bx {
return a_ord < b_ord;
}
let nd: u64 = dirs.len() as u64;
let da0: u32 = if ax != 0 && (ax as u64) < nd {
dirs[ax as u64 as usize].depth
} else {
0
};
let db0: u32 = if bx != 0 && (bx as u64) < nd {
dirs[bx as u64 as usize].depth
} else {
0
};
let mut da: u32 = da0;
let mut db: u32 = db0;
while da > db && ax != 0 && (ax as u64) < nd {
a_ord = dirs[ax as u64 as usize].entry_ord;
ax = dirs[ax as u64 as usize].parent_ticket;
da -= 1;
}
while db > da && bx != 0 && (bx as u64) < nd {
b_ord = dirs[bx as u64 as usize].entry_ord;
bx = dirs[bx as u64 as usize].parent_ticket;
db -= 1;
}
while ax != bx && ax != 0 && bx != 0 && (ax as u64) < nd && (bx as u64) < nd {
a_ord = dirs[ax as u64 as usize].entry_ord;
b_ord = dirs[bx as u64 as usize].entry_ord;
ax = dirs[ax as u64 as usize].parent_ticket;
bx = dirs[bx as u64 as usize].parent_ticket;
}
if a_ord != b_ord {
a_ord < b_ord
} else {
da0 < db0
}
}

/// Path-deterministic tie-breaker for merged summary files: breaks equal `(size, leaf)` ties by
/// relative directory path instead of parallel worker ticket order.
pub(crate) fn cmp_sum_file_parents(dirs: &Vec<SumDir>, dir_names: &NameSlab, parent_ticket: u32, entry_ord: u32, other: SumTopFile) -> Ordering {
if parent_ticket != other.parent_ticket {
let mut ab: Bytes = Bytes::with_capacity(128);
let mut bb: Bytes = Bytes::with_capacity(128);
push_sum_rel_path(dirs, dir_names, parent_ticket, &mut ab);
push_sum_rel_path(dirs, dir_names, other.parent_ticket, &mut bb);
let pc: Ordering = cmp_byte_slices(&ab, &bb);
if !matches!(pc, Ordering::Equal) {
return pc;
}
}
parent_ticket.cmp(&other.parent_ticket).then(entry_ord.cmp(&other.entry_ord))
}

pub(crate) fn consider_merged_top_file(dirs: &Vec<SumDir>, dir_names: &NameSlab, top: &mut Vec<SumTopFile>, slab: &mut NameSlab, limit: u64, apparent: bool, parent_ticket: u32, entry_ord: u32, depth: u32, kind: EntryKind, dsize: u64, asize: u64, raw_leaf: &[u8]) {
let _ = consider_top_file(top, slab, limit, apparent, parent_ticket, entry_ord, depth, kind, dsize, asize, raw_leaf, |_idx, other| cmp_sum_file_parents(dirs, dir_names, parent_ticket, entry_ord, other));
}

pub(crate) fn apply_summary_hardlinks(dirs: &mut Vec<SumDir>, names: &NameSlab, outs: &Vec<SummarySink>, rep_opts: ReportOpts, top_limit: u64, keep_all_files: bool, top_files: &mut Vec<SumTopFile>, hl_dup_files: &mut Vec<SumTopFile>, file_names: &mut NameSlab, merged_exts: &mut ExtTable, file_rows: &mut u64) {
let mut total_hits: u64 = 0;
for w in 0..outs.len() as u64 {
total_hits += outs[w as usize].hl_hits.len() as u64;
}
if total_hits == 0 {
return;
}
let mut cap: u64 = 64;
while cap * 7 <= total_hits * 10 {
cap *= 2;
}
// SAFETY: `SumHlBucket` has only numbers and `bool`s, and all of them are zero.
let mut buckets: Vec<SumHlBucket> = unsafe { rt::zeroed(SumHlBucket { ino: 0, dev: 0, rec: 0 }, cap as usize) };
let mut recs: Vec<SumHlRec> = Vec::with_capacity((if total_hits > 32 {
total_hits / 2
} else {
total_hits
}) as usize);
let mask: u64 = cap - 1;
let mut has_dups: bool = false;
for w in 0..outs.len() as u64 {
for i in 0..outs[w as usize].hl_hits.len() as u64 {
let h: SumHlHit = outs[w as usize].hl_hits[i as usize];
if h.ino == 0 {
continue;
}
let mut slot: u64 = mix_dev_ino(h.dev, h.ino) & mask;
let cand: SumHlCanon = SumHlCanon { has_val: true, worker_idx: w as u32, hit_idx: i as u32, parent_ticket: h.parent_ticket, entry_ord: h.entry_ord };
loop {
let b: SumHlBucket = buckets[slot as usize];
if b.ino == 0 {
let id: u32 = recs.len() as u64 as u32;
recs.push(SumHlRec { dsize: h.dsize, asize: h.asize, best: cand, lca: h.parent_ticket, has_lca: true });
buckets[slot as usize] = SumHlBucket { ino: h.ino, dev: h.dev, rec: id };
break;
}
if b.ino == h.ino && b.dev == h.dev {
has_dups = true;
let ri: u64 = b.rec as u64;
let prior: u32 = recs[ri as usize].lca;
if prior != h.parent_ticket && prior != 0 {
recs[ri as usize].lca = sum_dir_lca(dirs, prior, h.parent_ticket);
}
if sum_hit_order_less(dirs, outs, cand, recs[ri as usize].best) {
recs[ri as usize].best = cand;
}
break;
}
slot = (slot + 1) & mask;
}
}
}
for r in 0..recs.len() as u64 {
let rec: SumHlRec = recs[r as usize];
if !rec.best.has_val {
continue;
}
let tk: u64 = rec.lca as u64;
if tk >= dirs.len() as u64 || !dirs[tk as usize].present {
continue;
}
let mut cur: u64 = tk;
loop {
dirs[cur as usize].dsize = add_sat(dirs[cur as usize].dsize, rec.dsize);
dirs[cur as usize].asize = add_sat(dirs[cur as usize].asize, rec.asize);
if cur == 0 {
break;
}
cur = dirs[cur as usize].parent_ticket as u64;
}
let h: SumHlHit = outs[rec.best.worker_idx as u64 as usize].hl_hits[rec.best.hit_idx as u64 as usize];
let ho: u64 = h.name_off.raw as u64;
let hname = &outs[rec.best.worker_idx as u64 as usize].hl_names.bytes[ho as usize..(ho + h.name_len as u64) as usize];
if rep_opts.by_ext {
record_ext_bytes(merged_exts, hname, if rep_opts.apparent {
h.asize
} else {
h.dsize
});
}
let sz: u64 = if rep_opts.apparent {
h.asize
} else {
h.dsize
};
if (h.name_len > 0 || (top_limit == 0 && !keep_all_files && !rep_opts.by_ext)) && depth_ok(h.depth as u64, rep_opts.max_depth) && size_ok(sz, rep_opts) {
// The credited hardlink name is a row even when `--top 0` stores none of them.
*file_rows += 1;
if h.name_len == 0 {
continue;
}
if keep_all_files {
push_worker_top_file_unranked(top_files, file_names, h.parent_ticket, h.entry_ord, h.depth, h.kind, h.dsize, h.asize, hname);
} else {
consider_merged_top_file(dirs, names, top_files, file_names, top_limit, rep_opts.apparent, h.parent_ticket, h.entry_ord, h.depth, h.kind, h.dsize, h.asize, hname);
}
}
}
if has_dups && !rep_opts.skip_hl_dups && size_ok(0, rep_opts) && (keep_all_files || top_limit > 0) {
let mut dup_names: NameSlab = NameSlab::empty();
for w in 0..outs.len() as u64 {
for i in 0..outs[w as usize].hl_hits.len() as u64 {
let h: SumHlHit = outs[w as usize].hl_hits[i as usize];
if h.ino == 0 || h.name_len == 0 || !depth_ok(h.depth as u64, rep_opts.max_depth) {
continue;
}
let ho: u64 = h.name_off.raw as u64;
let hname = &outs[w as usize].hl_names.bytes[ho as usize..(ho + h.name_len as u64) as usize];
if !keep_all_files && hl_dup_files.len() as u64 == top_limit {
let wf: SumTopFile = hl_dup_files[(top_limit - 1) as usize];
let wo: u64 = wf.name_off.raw as u64;
if matches!(cmp_byte_slices(hname, &dup_names.bytes[wo as usize..(wo + wf.name_len as u64) as usize]), Ordering::Greater) {
continue;
}
}
let mut slot: u64 = mix_dev_ino(h.dev, h.ino) & mask;
let rec_idx: u32 = loop {
let b: SumHlBucket = buckets[slot as usize];
if b.ino == h.ino && b.dev == h.dev {
break b.rec;
}
slot = (slot + 1) & mask;
};
let best: SumHlCanon = recs[rec_idx as u64 as usize].best;
if best.worker_idx == w as u32 && best.hit_idx == i as u32 {
continue;
}
if keep_all_files {
push_worker_top_file_unranked(hl_dup_files, &mut dup_names, h.parent_ticket, h.entry_ord, h.depth, h.kind, 0, 0, hname);
} else {
consider_merged_top_file(dirs, names, hl_dup_files, &mut dup_names, top_limit, rep_opts.apparent, h.parent_ticket, h.entry_ord, h.depth, h.kind, 0, 0, hname);
}
}
}
let dbase: u32 = file_names.bytes.len() as u64 as u32;
if !dup_names.bytes.is_empty() {
rt::push_bytes(&mut file_names.bytes, &dup_names.bytes);
}
for j in 0..hl_dup_files.len() as u64 {
hl_dup_files[j as usize].name_off = NameOff { raw: dbase + hl_dup_files[j as usize].name_off.raw };
}
}
}

pub(crate) fn scan_summary_body<H: OpenHook>(raw_root: &[u8], opts_in: ScanOpts, rep_opts: ReportOpts, start_ns: u64, plan: heme_walk::FdPlan, prog: &SlowProgress, hook: &H) -> Result<SummaryReport, i32> {
let mut opts: ScanOpts = opts_in;
let p: RootProbe = probe_root_bytes_with_hook::<H>(raw_root, &opts, false, hook);
SlowProgress::clear_active(prog, 0);
if p.root_err {
return Err(p.root_errno);
}
opts.kern_dev = p.kern_dev;
// A kernfs root and a `--exclude-caches` root are both scanned-but-excluded: their own bytes
// and every entry below them stay out of the totals and the listing.
let skipped_root: bool = p.root_is_kernfs || p.root_is_cache;
if !skipped_root && matches!(p.root_kind, EntryKind::Dir) && !p.can_open_dir {
let root_dir: SumDir = SumDir { parent_ticket: 0, entry_ord: 0, depth: 0, hl_stamp: 0, only_child_ticket: 0, dsize: p.own_d, asize: p.own_a, items: 0, name_off: NameOff { raw: 0 }, name_len: 0, present: true };
return Ok(SummaryReport { root_path: p.clean.clone(), root_raw: p.clean_raw, root_is_dir: true, root_kind: EntryKind::Dir, root_dsize: p.own_d, root_asize: p.own_a, dirs: vec![root_dir], names: NameSlab::new(), top_files: Vec::new(), exts: Vec::new(), diag_errors: vec![ScanErrDiag { path: p.clean, code: p.root_errno }], file_count: 0, symlink_count: 0, dir_count: 1, error_count: 1, excluded_count: 0, scan_ms: (now_ns() - start_ns) / 1_000_000, file_rows: 0, root_open_errno: p.root_errno, hl_dup_files: Vec::new() });
}
if skipped_root || !matches!(p.root_kind, EntryKind::Dir) {
let (fc, sc) = if skipped_root {
(0u64, 0u64)
} else {
match p.root_kind {
EntryKind::File => (1, 0),
EntryKind::Symlink => (0, 1),
EntryKind::Dir | EntryKind::Other => (0, 0),
}
};
let exts: Vec<ExtStat> = if !skipped_root && rep_opts.by_ext {
let mut tab: ExtTable = ExtTable::new();
record_root_ext_bytes(&mut tab, &p.clean_raw, if rep_opts.apparent {
p.own_a
} else {
p.own_d
});
finalize_ext_table(tab)
} else {
Vec::new()
};
return Ok(SummaryReport { root_path: p.clean, root_raw: p.clean_raw, root_is_dir: skipped_root, root_kind: p.root_kind, root_dsize: if skipped_root {
0
} else {
p.own_d
}, root_asize: if skipped_root {
0
} else {
p.own_a
}, dirs: Vec::new(), names: NameSlab::new(), top_files: Vec::new(), exts, diag_errors: Vec::new(), file_count: fc, symlink_count: sc, dir_count: if skipped_root {
1
} else {
0
}, error_count: 0, excluded_count: if skipped_root {
1
} else {
0
}, scan_ms: (now_ns() - start_ns) / 1_000_000, file_rows: 0, hl_dup_files: Vec::new(), root_open_errno: 0 });
}
let root_dev: u64 = p.root_dev;
let pin_budget: u32 = plan.pin_budget;
let mut seeds: Vec<heme_walk::DirJob> = vec![make_root_job_bytes(raw_root, &p)];
let mut next_tk: u32 = 1;
let mut sink0: SummarySink = SummarySink::new(rep_opts, opts.count_links, opts.deref);
let mut ws0: WorkerScratch = WorkerScratch::new();
let mut peel_opts: ScanOpts = opts.clone_opts();
peel_opts.stat_workers = plan.workers;
peel_root_chain_into::<SummarySink, H>(&peel_opts, root_dev, 0, prog, hook, &mut seeds, &mut next_tk, &mut ws0, &mut sink0);
let mut outs: Vec<SummarySink> = Vec::with_capacity(plan.workers as usize);
let final_tk: u32 = if seeds.is_empty() {
outs.push(sink0);
next_tk
} else {
let sh = heme_walk::StealShared::new(&mut seeds, next_tk, plan.workers, 0);
let mut w_opts: ScanOpts = opts.clone_opts();
w_opts.stat_workers = 1;
if plan.workers <= 1 {
let (sink_done, _leftover) = run_walk_worker_with_scratch::<SummarySink, H>(0, &w_opts, root_dev, pin_budget, &sh, prog, hook, sink0, ws0);
outs.push(sink_done);
} else {
rt::tasks::scope(|scope_27__| {
let rest_t: rt::tasks::Task<'_, Result<Vec<SummarySink>, std::convert::Infallible>> = {
let sh = &sh;
let w_opts = &w_opts;
scope_27__.fork(move || -> Result<_, std::convert::Infallible> { Ok(rt::tasks::run_workers::<SummarySink>(plan.workers - 1, |k| {
let (sink, _leftover) = run_walk_worker_with_hook::<SummarySink, H>(k + 1, w_opts, root_dev, pin_budget, sh, prog, hook, SummarySink::new(rep_opts, w_opts.count_links, w_opts.deref));
sink
})) })
};
let (sink_done, _leftover) = run_walk_worker_with_scratch::<SummarySink, H>(0, &w_opts, root_dev, pin_budget, &sh, prog, hook, sink0, ws0);
outs.push(sink_done);
for s in rt::sure(rest_t.join()) {
outs.push(s);
}
});
}
let (ftk, _rem) = heme_walk::StealShared::finish(sh);
ftk
};
Ok(finalize_summary_report(p.clean, p.clean_raw, p.own_d, p.own_a, rep_opts, start_ns, final_tk, outs))
}

pub(crate) fn finalize_summary_report(root_path: Str, root_raw: Bytes, own_d: u64, own_a: u64, rep_opts: ReportOpts, start_ns: u64, final_tk: u32, mut outs: Vec<SummarySink>) -> SummaryReport {
let mut total_dir_name_bytes: u64 = 0;
let mut file_count: u64 = 0;
let mut symlink_count: u64 = 0;
let mut dir_count: u64 = 1;
let mut error_count: u64 = 0;
let mut excluded_count: u64 = 0;
let mut file_rows: u64 = 0;
for w in 0..outs.len() as u64 {
total_dir_name_bytes += outs[w as usize].dir_names.bytes.len() as u64;
file_count += outs[w as usize].files;
symlink_count += outs[w as usize].symlinks;
dir_count += outs[w as usize].dirs_count;
error_count += outs[w as usize].errors;
excluded_count += outs[w as usize].excluded;
file_rows += outs[w as usize].file_rows;
}
// SAFETY: `SumDir` has only numbers and `bool`s, and all of them are zero.
let mut dirs: Vec<SumDir> = unsafe { rt::zeroed(SumDir { parent_ticket: 0, entry_ord: 0, depth: 0, hl_stamp: 0, only_child_ticket: 0, dsize: 0, asize: 0, items: 0, name_off: NameOff { raw: 0 }, name_len: 0, present: false }, final_tk as u64 as usize) };
let mut names: NameSlab = NameSlab { bytes: Bytes::with_capacity((total_dir_name_bytes + 512) as usize) };
for w in 0..outs.len() as u64 {
let base_off: u32 = names.bytes.len() as u64 as u32;
if !outs[w as usize].dir_names.bytes.is_empty() {
rt::push_bytes(&mut names.bytes, &outs[w as usize].dir_names.bytes);
}
outs[w as usize].dir_names = NameSlab::empty();
for i in 0..outs[w as usize].dirs.len() as u64 {
let wd: SumWorkerDir = outs[w as usize].dirs[i as usize];
if (wd.ticket as u64) < dirs.len() as u64 {
dirs[wd.ticket as u64 as usize] = SumDir { parent_ticket: wd.parent_ticket, entry_ord: wd.entry_ord, depth: wd.depth, hl_stamp: 0, only_child_ticket: wd.only_child_ticket, dsize: wd.dsize, asize: wd.asize, items: wd.items, name_off: NameOff { raw: base_off + wd.name_off.raw }, name_len: wd.name_len, present: true };
}
}
outs[w as usize].dirs = Vec::new();
}
let mut tk: u64 = dirs.len() as u64;
while tk > 1 {
tk -= 1;
if !dirs[tk as usize].present {
continue;
}
let p_tk: u64 = dirs[tk as usize].parent_ticket as u64;
let cd: u64 = dirs[tk as usize].dsize;
let ca: u64 = dirs[tk as usize].asize;
let ci: u64 = dirs[tk as usize].items;
dirs[p_tk as usize].dsize = add_sat(dirs[p_tk as usize].dsize, cd);
dirs[p_tk as usize].asize = add_sat(dirs[p_tk as usize].asize, ca);
dirs[p_tk as usize].items = add_sat(dirs[p_tk as usize].items, ci);
}
let top_limit: u64 = rep_opts.top.unwrap_or(20);
let keep_all_files: bool = matches!(rep_opts.sort, SortKey::Name) || matches!(rep_opts.sort, SortKey::Count);
let mut top_files: Vec<SumTopFile> = Vec::with_capacity(top_limit as usize);
let mut hl_dup_files: Vec<SumTopFile> = Vec::new();
let mut tmp_fnames: NameSlab = NameSlab::empty();
if keep_all_files {
let mut tf_n: u64 = 0;
let mut tf_b: u64 = 0;
for w in 0..outs.len() as u64 {
tf_n += outs[w as usize].top_files.len() as u64;
tf_b += outs[w as usize].file_names.bytes.len() as u64;
}
buf_reserve(&mut top_files, tf_n);
bytes_reserve(&mut tmp_fnames.bytes, tf_b);
for w in 0..outs.len() as u64 {
let bo: u32 = tmp_fnames.bytes.len() as u64 as u32;
if !outs[w as usize].file_names.bytes.is_empty() {
rt::push_bytes(&mut tmp_fnames.bytes, &outs[w as usize].file_names.bytes);
}
for i in 0..outs[w as usize].top_files.len() as u64 {
let wf: SumTopFile = outs[w as usize].top_files[i as usize];
top_files.push(SumTopFile { parent_ticket: wf.parent_ticket, entry_ord: wf.entry_ord, depth: wf.depth, kind: wf.kind, dsize: wf.dsize, asize: wf.asize, name_off: NameOff { raw: bo + wf.name_off.raw }, name_len: wf.name_len });
}
}
} else {
for w in 0..outs.len() as u64 {
for i in 0..outs[w as usize].top_files.len() as u64 {
let wf: SumTopFile = outs[w as usize].top_files[i as usize];
let fo: u64 = wf.name_off.raw as u64;
consider_merged_top_file(&dirs, &names, &mut top_files, &mut tmp_fnames, top_limit, rep_opts.apparent, wf.parent_ticket, wf.entry_ord, wf.depth, wf.kind, wf.dsize, wf.asize, &outs[w as usize].file_names.bytes[fo as usize..(fo + wf.name_len as u64) as usize]);
}
}
}
let mut merged_exts: ExtTable = ExtTable::new();
apply_summary_hardlinks(&mut dirs, &names, &outs, rep_opts, top_limit, keep_all_files, &mut top_files, &mut hl_dup_files, &mut tmp_fnames, &mut merged_exts, &mut file_rows);
let fbase: u32 = names.bytes.len() as u64 as u32;
if !tmp_fnames.bytes.is_empty() {
rt::push_bytes(&mut names.bytes, &tmp_fnames.bytes);
}
for i in 0..top_files.len() as u64 {
top_files[i as usize].name_off = NameOff { raw: fbase + top_files[i as usize].name_off.raw };
}
for i in 0..hl_dup_files.len() as u64 {
hl_dup_files[i as usize].name_off = NameOff { raw: fbase + hl_dup_files[i as usize].name_off.raw };
}
let mut diags: Vec<ScanErrDiag> = Vec::new();
for w_sink in outs {
let SummarySink { ext_tab, diags: w_diags, .. } = w_sink;
if rep_opts.by_ext {
merge_ext_table(&mut merged_exts, &ext_tab);
}
for dg in w_diags {
diags.push(dg);
}
}
SummaryReport { root_path, root_raw, root_is_dir: true, root_kind: EntryKind::Dir, root_dsize: if !dirs.is_empty() {
dirs[0].dsize
} else {
own_d
}, root_asize: if !dirs.is_empty() {
dirs[0].asize
} else {
own_a
}, dirs, names, top_files, hl_dup_files, exts: finalize_ext_table(merged_exts), diag_errors: diags, file_count, symlink_count, dir_count, error_count, excluded_count, scan_ms: (now_ns() - start_ns) / 1_000_000, file_rows, root_open_errno: 0 }
}

/// Runs streaming summary inline when `!opts_in.show_progress` (+0 ms, +0 B, +0 FDs), or forks
/// `probe_root_bytes` + `run_workers` onto `Tasks` (`PoolTasks`) while the caller waits in
/// `WaitFlag.wait_timeout(interval_ns)` and invokes `on_line` on each heartbeat.
pub(crate) fn run_summary_scan_bg<H: OpenHook>(raw_root: &[u8], w_opts: &ScanOpts, rep_opts: ReportOpts, start_ns: u64, plan: heme_walk::FdPlan, prog: &SlowProgress, hook: &H, done: &WaitFlag) -> Result<SummaryReport, i32> {
let end_42__ = {
scan_summary_body::<H>(raw_root, w_opts.clone_opts(), rep_opts, start_ns, plan, prog, hook)
};
done.notify_all();
end_42__
}

/// Runs streaming summary inline when `!opts_in.show_progress` (+0 ms, +0 B, +0 FDs), or forks
/// `probe_root_bytes` + `run_workers` onto `Tasks` (`PoolTasks`) while the caller waits in
/// `WaitFlag.wait_timeout(interval_ns)` and notifies `ps` on each heartbeat.
pub fn scan_summary_with_hooks<H: OpenHook, P: ProgressSink>(raw_root: &[u8], opts_in: ScanOpts, rep_opts: ReportOpts, interval_ns: u64, hook: &H, ps: &mut ProgressOut<P>) -> Result<SummaryReport, i32> {
let start_ns: u64 = now_ns();
let plan: heme_walk::FdPlan = heme_walk::compute_fd_plan_reserved(if opts_in.deref {
1
} else {
opts_in.threads
}, CLI_FD_RESERVE);
if !opts_in.show_progress {
let prog: SlowProgress = SlowProgress::new(plan.workers, start_ns, interval_ns, false);
let res: Result<SummaryReport, i32> = scan_summary_body::<H>(raw_root, opts_in, rep_opts, start_ns, plan, &prog, hook);
SlowProgress::close(prog);
return res;
}
let prog: SlowProgress = SlowProgress::new(plan.workers, start_ns, interval_ns, true);
SlowProgress::set_active(&prog, 0, raw_root, start_ns);
let done: WaitFlag = rt::WaitFlag::new();
let res: Result<SummaryReport, i32> = rt::tasks::scope(|scope_43__| {
let t = {
let done = &done;
let opts_in = &opts_in;
let prog = &prog;
scope_43__.fork(move || -> Result<_, std::convert::Infallible> { Ok(run_summary_scan_bg::<H>(raw_root, opts_in, rep_opts, start_ns, plan, prog, hook, done)) })
};
let mut line: Bytes = Bytes::new();
while let Some(ts) = wait_progress_next(&done, &prog, &mut line) {
ProgressOut::<P>::emit(ps, &line, ts);
}
match t.join() {
Ok(value) => value,
Err(..) => Err(libc::EINTR),
}
});
rt::WaitFlag::close(done);
SlowProgress::close(prog);
res
}

pub fn scan_summary_bytes(raw_root: &[u8], opts: ScanOpts, rep_opts: ReportOpts) -> Result<SummaryReport, i32> {
let mut ps: ProgressOut<NoProgressSink> = ProgressOut::Stderr;
scan_summary_with_hooks::<NoOpenHook, NoProgressSink>(raw_root, opts, rep_opts, SLOW_SCAN_INTERVAL_NS, &NoOpenHook {  }, &mut ps)
}
