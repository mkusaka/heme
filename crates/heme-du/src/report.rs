//! `apps/bdu/report.blood`.
use crate::*;

pub const TOP_K_FAST_CAP: u64 = 256;

/// Identifies the entry backing a [[ReportRow]] inside its [[ReportSource]] without sentinel
/// integers: `Entry` holds a source-local `u32` slot (`Tree` `NodeId.raw`, or `SummaryReport`
/// dir/file index) and `RootFile` names the standalone file of a single-file `SummaryReport`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum EntryHandle {
Entry(u32),
RootFile,
}
rt::shown_piece!(EntryHandle);
impl std::fmt::Display for EntryHandle {
fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
match self {
EntryHandle::Entry(v0) => write!(f, "EntryHandle.Entry {{ 0: {} }}", v0),
EntryHandle::RootFile => f.write_str("EntryHandle.RootFile"),
}
}
}

/// Trailing separator appended to directory names in human output: `\` on Windows, `/` on POSIX.
pub fn dir_trail_sep(os: u8) -> u8 {
if os == 2 {
b'\\'
} else {
b'/'
}
}

#[derive(Clone, Copy, Debug)]
pub enum RowFilter {
Dirs,
Files,
All,
}

impl RowFilter {
pub(crate) fn matches(self, is_dir: bool) -> bool {
match self {
RowFilter::Dirs => is_dir,
RowFilter::Files => !is_dir,
RowFilter::All => true,
}
}
}

/// How a `du`-style size field is counted: a fixed unit for `-b`/`-k`/`-m`, `Human` for `-h`,
/// and `Blocks` for `-B SIZE`, which carries the multiplier the command line named.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BlockUnit {
Bytes,
KiB,
MiB,
Human,
Blocks(u64),
}
rt::shown_piece!(BlockUnit);
impl std::fmt::Display for BlockUnit {
fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
match self {
BlockUnit::Bytes => f.write_str("BlockUnit.Bytes"),
BlockUnit::KiB => f.write_str("BlockUnit.KiB"),
BlockUnit::MiB => f.write_str("BlockUnit.MiB"),
BlockUnit::Human => f.write_str("BlockUnit.Human"),
BlockUnit::Blocks(v0) => write!(f, "BlockUnit.Blocks {{ size: {} }}", v0),
}
}
}

#[derive(Clone, Copy, Debug)]
pub struct ReportOpts {
pub top: Option<u64>,
pub max_depth: Option<u64>,
pub min_bytes: u64,
pub max_bytes: Option<u64>,
pub apparent: bool,
pub by_ext: bool,
pub flat: bool,
pub tree_view: bool,
pub paths_only: bool,
pub nul_delim: bool,
pub si: bool,
pub scan_ms: u64,
pub sort: SortKey,
pub summarize: bool,
pub total: bool,
pub skip_hl_dups: bool,
pub block: BlockUnit,
pub separate_dirs: bool,
pub inodes: bool,
pub show_time: bool,
}

impl ReportOpts {
pub fn default() -> ReportOpts {
ReportOpts { top: None, max_depth: None, min_bytes: 0, max_bytes: None, apparent: false, by_ext: false, flat: false, tree_view: false, paths_only: false, nul_delim: false, si: false, scan_ms: 0, sort: SortKey::Size, summarize: false, total: false, block: BlockUnit::KiB, separate_dirs: false, inodes: false, show_time: false, skip_hl_dups: false }
}
}

#[derive(Clone, Debug)]
pub struct ExtStat {
pub ext: Str,
pub bytes: u64,
pub count: u64,
}

#[inline]
pub fn depth_ok(depth: u64, limit: Option<u64>) -> bool {
match limit {
None => true,
Some(v) => depth <= v,
}
}

#[inline]
pub fn size_ok(sz: u64, opts: ReportOpts) -> bool {
sz >= opts.min_bytes && (match opts.max_bytes {
None => true,
Some(lim) => sz <= lim,
})
}

#[inline]
pub(crate) fn opt_min(limit: Option<u64>, total: u64) -> u64 {
match limit {
Some(k) => if k < total {
k
} else {
total
},
None => total,
}
}

#[inline]
pub(crate) fn opt_zero(limit: Option<u64>) -> bool {
match limit {
Some(k) => k == 0,
None => false,
}
}

pub fn depth_of(t: &Tree, id: NodeId) -> u64 {
let mut d: u64 = 0;
let mut cur: NodeId = id;
while cur != ROOT_ID {
d += 1;
cur = t.nodes[cur.raw as u64 as usize].parent;
}
d
}

pub(crate) fn hash_bytes_fnv(raw: &[u8]) -> u64 {
let mut h: u64 = 0xCBF2_9CE4_8422_2325;
for i in 0..raw.len() as u64 {
h = (h ^ raw[i as usize] as u64).wrapping_mul(0x0000_0100_0000_01B3);
}
h ^ (h >> 33u64)
}

pub(crate) fn str_eq_bytes(s: &str, raw: &[u8]) -> bool {
if s.len() != raw.len() {
return false;
}
for i in 0..raw.len() as u64 {
if s.as_bytes()[i as usize] != raw[i as usize] {
return false;
}
}
true
}

pub(crate) fn grow_ext_slots(stats: &Vec<ExtStat>, slots: &mut Vec<u32>) {
let new_cap: u64 = if slots.is_empty() {
64
} else {
slots.len() as u64 * 2
};
let mut ns: Vec<u32> = vec![0; new_cap as usize];
let mask: u64 = new_cap - 1;
let mut scratch: Bytes = Bytes::new();
for i in 0..stats.len() as u64 {
scratch.clear();
rt::push_bytes(&mut scratch, stats[i as usize].ext.as_bytes());
let mut p: u64 = hash_bytes_fnv(&scratch) & mask;
while ns[p as usize] != 0 {
p = (p + 1) & mask;
}
ns[p as usize] = (i + 1) as u32;
}
*slots = ns;
}

pub fn fill_ext_from_slice(raw: &[u8], scratch: &mut Bytes) {
scratch.clear();
let mut end: u64 = raw.len() as u64;
loop {
let mut d: u64 = end;
let mut i: u64 = end;
while i > 0 {
i -= 1;
if raw[i as usize] == b'.' {
d = i;
break;
}
}
if d == 0 || d + 1 >= end {
break;
}
let mut all_digits: bool = true;
for k in (d + 1)..end {
if !raw[k as usize].is_ascii_digit() {
all_digits = false;
break;
}
}
if all_digits {
end = d;
} else {
break;
}
}
let mut dot: u64 = end;
let mut j: u64 = end;
while j > 0 {
j -= 1;
if raw[j as usize] == b'.' {
dot = j;
break;
}
}
if dot == 0 || dot + 1 >= end {
rt::push_bytes(scratch, "(no ext)".as_bytes());
return;
}
let ext_slice = &raw[dot as usize..end as usize];
if rt::bytes::is_valid_utf8(ext_slice) {
let take: u64 = clamp_utf8_prefix(ext_slice, 256);
for k in 0..take {
rt::push_byte(scratch, ext_slice[k as usize].to_ascii_lowercase());
}
} else {
let mut tmp: Bytes = Bytes::with_capacity(ext_slice.len() + 4);
let _ = push_sanitized_utf8(ext_slice, 256, &mut tmp);
for k in 0..tmp.len() as u64 {
rt::push_byte(scratch, tmp[k as usize].to_ascii_lowercase());
}
}
}

pub fn record_ext_key_bytes(stats: &mut Vec<ExtStat>, slots: &mut Vec<u32>, ext_raw: &[u8], sz: u64, count: u64) {
if slots.is_empty() || (stats.len() as u64 + 1) * 10 >= slots.len() as u64 * 7 {
grow_ext_slots(stats, slots);
}
let mask: u64 = slots.len() as u64 - 1;
let mut p: u64 = hash_bytes_fnv(ext_raw) & mask;
loop {
let v: u32 = slots[p as usize];
if v == 0 {
stats.push(ExtStat { ext: rt::text::from_utf8_lossy(ext_raw), bytes: sz, count });
slots[p as usize] = stats.len() as u64 as u32;
return;
}
let idx: u64 = (v - 1) as u64;
if str_eq_bytes(&stats[idx as usize].ext, ext_raw) {
stats[idx as usize].bytes = add_sat(stats[idx as usize].bytes, sz);
stats[idx as usize].count = add_sat(stats[idx as usize].count, count);
return;
}
p = (p + 1) & mask;
}
}

pub fn record_ext_bytes(tab: &mut ExtTable, raw_leaf: &[u8], sz: u64) {
let n: u64 = raw_leaf.len() as u64;
let mut i: u64 = n;
let mut all_digits: bool = true;
let mut all_lower_ascii: bool = true;
let mut dot: u64 = n;
while i > 0 {
i -= 1;
let b: u8 = raw_leaf[i as usize];
if b == b'.' {
dot = i;
break;
}
if b < 48 || b > 57 {
all_digits = false;
}
if (b >= 65 && b <= 90) || b >= 128 {
all_lower_ascii = false;
break;
}
}
if all_lower_ascii {
if dot == n || dot == 0 || dot + 1 >= n {
record_ext_key_bytes(&mut tab.stats, &mut tab.slots, b"(no ext)", sz, 1);
return;
}
if !all_digits && (n - dot) <= 256 {
record_ext_key_bytes(&mut tab.stats, &mut tab.slots, &raw_leaf[dot as usize..n as usize], sz, 1);
return;
}
}
fill_ext_from_slice(raw_leaf, &mut tab.scratch);
record_ext_key_bytes(&mut tab.stats, &mut tab.slots, &tab.scratch, sz, 1);
}

/// Records the extension of a single-file root using its basename only, so a dot in a parent
/// directory never turns into a bogus extension.
pub(crate) fn record_root_ext_bytes(tab: &mut ExtTable, raw_path: &[u8], sz: u64) {
let flavor: PathFlavor = rt::path::host_flavor();
let floor: u64 = match flavor {
PathFlavor::Posix => 0,
PathFlavor::Windows => rt::path::parse_win_prefix(raw_path).root_end,
};
let mut end: u64 = raw_path.len() as u64;
while end > floor && rt::path::is_sep_in(flavor, raw_path[(end - 1) as usize]) {
end -= 1;
}
let mut start: u64 = end;
while start > floor && !rt::path::is_sep_in(flavor, raw_path[(start - 1) as usize]) {
start -= 1;
}
record_ext_bytes(tab, &raw_path[start as usize..end as usize], sz);
}

pub fn merge_ext_table(dst: &mut ExtTable, src: &ExtTable) {
for i in 0..src.stats.len() as u64 {
let e = &src.stats[i as usize];
dst.scratch.clear();
rt::push_bytes(&mut dst.scratch, e.ext.as_bytes());
record_ext_key_bytes(&mut dst.stats, &mut dst.slots, &dst.scratch, e.bytes, e.count);
}
}

pub fn finalize_ext_table(tab: ExtTable) -> Vec<ExtStat> {
let ExtTable { mut stats, .. } = tab;
rt::sure(rt::vec_::sort_by(&mut stats, |a: &ExtStat, b: &ExtStat| -> Result<_, std::convert::Infallible> { Ok(b.bytes.cmp(&a.bytes).then(a.ext.cmp(&b.ext))) }));
stats
}

#[derive(Clone, Copy, Debug)]
pub struct ReportRow {
pub handle: EntryHandle,
pub is_dir: bool,
pub kind: EntryKind,
pub dsize: u64,
pub asize: u64,
pub items: u64,
pub depth: u32,
pub tie_a: u32,
pub tie_b: u32,
}

#[inline]
pub(crate) fn row_sz(r: ReportRow, apparent: bool) -> u64 {
if apparent {
r.asize
} else {
r.dsize
}
}

pub trait ReportSource: Send + Sync {
fn root_path(&self) -> Str;
fn root_dsize(&self) -> u64;
fn root_asize(&self) -> u64;
fn file_count(&self) -> u64;
fn symlink_count(&self) -> u64;
fn dir_count(&self) -> u64;
fn error_count(&self) -> u64;
fn cmp_row_names(&self, a: ReportRow, b: ReportRow) -> Ordering;
fn push_row_path(&self, r: ReportRow, out: &mut Bytes);
/// The row's own name as the raw bytes the filesystem holds (never a lossy rendering), so
/// `--json` can tell a non-UTF-8 name from one that only looks like its replacement.
fn push_row_name_raw(&self, r: ReportRow, out: &mut Bytes);
/// The scan root's raw bytes, for the same reason.
fn push_root_raw(&self, out: &mut Bytes);
fn top_dirs_and_files(&self, opts: ReportOpts, limit: Option<u64>, exact: bool, include_hl_dups: bool) -> (Vec<ReportRow>, Vec<ReportRow>);
fn by_ext(&self, opts: ReportOpts) -> Vec<ExtStat>;
/// How many rows the uncapped `entries` view would list: a `--top` that is smaller than this
/// is what `"truncated": true` reports, and this number is `"total_entries"`.
fn ranked_entry_count(&self, opts: ReportOpts) -> u64;
}

/// Display order: `--sort size` ranks by the current size column, `name` is ascending bytes,
/// and `count` ranks by recursive item count. Name then stable tie-breakers keep it total.
pub(crate) fn cmp_rows_ordered<S: ReportSource>(src: &S, a: ReportRow, b: ReportRow, apparent: bool, sort: SortKey) -> Ordering {
let primary: Ordering = match sort {
// Name order compares whole paths, not just the leaf, so equal basenames stay stable by
// location instead of falling through to a scan-order tie-breaker.
SortKey::Name => {
let mut ab: Bytes = Bytes::with_capacity(160);
let mut bb: Bytes = Bytes::with_capacity(160);
src.push_row_path(a, &mut ab);
src.push_row_path(b, &mut bb);
cmp_byte_slices(&ab, &bb)
},
SortKey::Count => b.items.cmp(&a.items),
SortKey::Size | SortKey::Apparent => row_sz(b, apparent).cmp(&row_sz(a, apparent)),
};
if !matches!(primary, Ordering::Equal) {
return primary;
}
let c: Ordering = src.cmp_row_names(a, b);
if !matches!(c, Ordering::Equal) {
return c;
}
if !matches!(sort, SortKey::Name) {
let mut ab: Bytes = Bytes::with_capacity(160);
let mut bb: Bytes = Bytes::with_capacity(160);
src.push_row_path(a, &mut ab);
src.push_row_path(b, &mut bb);
let pc: Ordering = cmp_byte_slices(&ab, &bb);
if !matches!(pc, Ordering::Equal) {
return pc;
}
}
a.tie_a.cmp(&b.tie_a).then(a.tie_b.cmp(&b.tie_b))
}

pub(crate) fn insert_row_top_k<S: ReportSource>(src: &S, out: &mut Vec<ReportRow>, cand: ReportRow, limit: u64, apparent: bool, sort: SortKey) {
let sz: u64 = row_sz(cand, apparent);
if limit > 0 && out.len() as u64 == limit {
let worst: ReportRow = out[(limit - 1) as usize];
let wsz: u64 = row_sz(worst, apparent);
if sz < wsz || (sz == wsz && !matches!(cmp_rows_ordered::<S>(src, cand, worst, apparent, sort), Ordering::Less)) {
return;
}
out[(limit - 1) as usize] = cand;
} else {
out.push(cand);
}
let mut pos: u64 = out.len() as u64 - 1;
while pos > 0 {
let prev: ReportRow = out[(pos - 1) as usize];
if matches!(cmp_rows_ordered::<S>(src, cand, prev, apparent, sort), Ordering::Less) {
out[pos as usize] = prev;
out[(pos - 1) as usize] = cand;
pos -= 1;
} else {
break;
}
}
}

pub(crate) fn sort_row_slice_by_path<S: ReportSource>(src: &S, sl: &mut [ReportRow]) {
let m: u64 = sl.len() as u64;
let cap_bytes: u64 = if m > 1048576 {
33554432
} else {
m * 32
};
let mut arena: Bytes = Bytes::with_capacity(cap_bytes as usize);
let mut ties: Vec<TieSortKey> = Vec::with_capacity(m as usize);
for i in 0..m {
let off: u64 = arena.len() as u64;
src.push_row_path(sl[i as usize], &mut arena);
let end: u64 = arena.len() as u64;
ties.push(TieSortKey { pfx: prefix8_be(&arena[off as usize..end as usize]), off, len: end - off, id: i as u32 });
}
let av = &arena[..];
sort_tie_keys(&mut ties, |a, b| {
let pc: Ordering = cmp_tie_tail(av, a, b);
if !matches!(pc, Ordering::Equal) {
return pc;
}
let ra: ReportRow = sl[a.id as u64 as usize];
let rb: ReportRow = sl[b.id as u64 as usize];
let nc: Ordering = src.cmp_row_names(ra, rb);
if !matches!(nc, Ordering::Equal) {
nc
} else {
ra.tie_a.cmp(&rb.tie_a).then(ra.tie_b.cmp(&rb.tie_b))
}
});
let mut tmp: Vec<ReportRow> = Vec::with_capacity(m as usize);
for i in 0..m {
tmp.push(sl[ties[i as usize].id as u64 as usize]);
}
let _ = rt::slice::copy_from(sl, &tmp);
}

/// Sorts `rows` in `cmp_rows_ordered` order. For `SortKey.Name` and non-`Name` basename tie runs
/// of at least 16 rows, materializes every row's full path once into a contiguous byte arena and
/// sorts an index vector instead of allocating and rebuilding paths on every comparator call.
pub(crate) fn sort_rows_ordered<S: ReportSource>(src: &S, rows: &mut Vec<ReportRow>, apparent: bool, sort: SortKey) {
let n: u64 = rows.len() as u64;
if n < 2 {
return;
}
if !matches!(sort, SortKey::Name) {
if n >= 64 {
let by_cnt: bool = matches!(sort, SortKey::Count);
rt::sure(rt::vec_::sort_by_key(rows, |&r| -> Result<_, std::convert::Infallible> { Ok(u64::MAX - (if by_cnt {
r.items
} else {
row_sz(r, apparent)
})) }));
let mut lo: u64 = 0;
while lo < n {
let p0: u64 = if by_cnt {
rows[lo as usize].items
} else {
row_sz(rows[lo as usize], apparent)
};
let mut hi: u64 = lo + 1;
while hi < n && (if by_cnt {
rows[hi as usize].items
} else {
row_sz(rows[hi as usize], apparent)
}) == p0 {
hi += 1;
}
let rlen: u64 = hi - lo;
if rlen > 1 {
if rlen >= 16 {
let sl0 = &mut rows[lo as usize..hi as usize];
rt::sure(rt::slice::sort_unstable_by(sl0, |&a, &b| -> Result<_, std::convert::Infallible> { Ok(src.cmp_row_names(a, b)) }));
let mut nlo: u64 = 0;
while nlo < rlen {
let mut nhi: u64 = nlo + 1;
while nhi < rlen && matches!(src.cmp_row_names(rows[(lo + nlo) as usize], rows[(lo + nhi) as usize]), Ordering::Equal) {
nhi += 1;
}
if nhi - nlo >= 16 {
let sub = &mut rows[(lo + nlo) as usize..(lo + nhi) as usize];
sort_row_slice_by_path::<S>(src, sub);
} else if nhi - nlo > 1 {
let sub = &mut rows[(lo + nlo) as usize..(lo + nhi) as usize];
rt::sure(rt::slice::sort_unstable_by(sub, |&a, &b| -> Result<_, std::convert::Infallible> { Ok(cmp_rows_ordered::<S>(src, a, b, apparent, sort)) }));
}
nlo = nhi;
}
} else {
let sl = &mut rows[lo as usize..hi as usize];
rt::sure(rt::slice::sort_unstable_by(sl, |&a, &b| -> Result<_, std::convert::Infallible> { Ok(cmp_rows_ordered::<S>(src, a, b, apparent, sort)) }));
}
}
lo = hi;
}
return;
}
rt::sure(rt::vec_::sort_unstable_by(rows, |&a, &b| -> Result<_, std::convert::Infallible> { Ok(cmp_rows_ordered::<S>(src, a, b, apparent, sort)) }));
return;
}
let all = &mut rows[..n as usize];
sort_row_slice_by_path::<S>(src, all);
}

pub(crate) fn merge_top_rows<S: ReportSource>(src: &S, a: &Vec<ReportRow>, b: &Vec<ReportRow>, limit: Option<u64>, apparent: bool, sort: SortKey) -> Vec<ReportRow> {
let total: u64 = a.len() as u64 + b.len() as u64;
let cap: u64 = opt_min(limit, total);
let mut out: Vec<ReportRow> = Vec::with_capacity(cap as usize);
let mut ia: u64 = 0;
let mut ib: u64 = 0;
if matches!(sort, SortKey::Name) && !a.is_empty() && !b.is_empty() {
let mut ab: Bytes = Bytes::with_capacity(160);
let mut bb: Bytes = Bytes::with_capacity(160);
let mut ab_idx: u64 = a.len() as u64;
let mut bb_idx: u64 = b.len() as u64;
while (out.len() as u64) < cap {
if ia < a.len() as u64 && ib < b.len() as u64 {
if ab_idx != ia {
ab.clear();
src.push_row_path(a[ia as usize], &mut ab);
ab_idx = ia;
}
if bb_idx != ib {
bb.clear();
src.push_row_path(b[ib as usize], &mut bb);
bb_idx = ib;
}
let ra: ReportRow = a[ia as usize];
let rb: ReportRow = b[ib as usize];
let pc: Ordering = cmp_byte_slices(&ab, &bb);
let ord: Ordering = if !matches!(pc, Ordering::Equal) {
pc
} else {
let nc: Ordering = src.cmp_row_names(ra, rb);
if !matches!(nc, Ordering::Equal) {
nc
} else {
ra.tie_a.cmp(&rb.tie_a).then(ra.tie_b.cmp(&rb.tie_b))
}
};
if matches!(ord, Ordering::Less) {
out.push(ra);
ia += 1;
} else {
out.push(rb);
ib += 1;
}
} else if ia < a.len() as u64 {
out.push(a[ia as usize]);
ia += 1;
} else if ib < b.len() as u64 {
out.push(b[ib as usize]);
ib += 1;
} else {
break;
}
}
return out;
}
while (out.len() as u64) < cap {
if ia < a.len() as u64 && (ib >= b.len() as u64 || matches!(cmp_rows_ordered::<S>(src, a[ia as usize], b[ib as usize], apparent, sort), Ordering::Less)) {
out.push(a[ia as usize]);
ia += 1;
} else if ib < b.len() as u64 {
out.push(b[ib as usize]);
ib += 1;
} else {
break;
}
}
out
}

pub(crate) fn tree_handle_node(h: EntryHandle) -> NodeId {
match h {
EntryHandle::Entry(raw) => NodeId { raw },
EntryHandle::RootFile => ROOT_ID,
}
}

pub(crate) fn tree_node_row(t: &Tree, id: NodeId, depth: u64) -> ReportRow {
let n: Node = t.nodes[id.raw as u64 as usize];
let kind: EntryKind = n.flags.kind();
ReportRow { handle: EntryHandle::Entry(id.raw), is_dir: matches!(kind, EntryKind::Dir), kind, dsize: n.dsize, asize: n.asize, items: t.items_of(id), depth: depth as u32, tie_a: id.raw, tie_b: 0 }
}

pub fn collect_top_rows(t: &Tree, opts: ReportOpts, filter: RowFilter, limit: Option<u64>) -> Vec<ReportRow> {
collect_top_rows_mode(t, opts, filter, limit, false)
}

/// `exact` turns single-child folding off: every directory keeps its own row and its own byte
/// count, so `-d N`, `--flat`, `--json` and `--paths-only` match GNU `du` row for row.
/// Folding stays on for the interactive/ranked summary view only.
pub(crate) fn collect_top_rows_mode(t: &Tree, opts: ReportOpts, filter: RowFilter, limit: Option<u64>, exact: bool) -> Vec<ReportRow> {
collect_top_rows_ex(t, opts, filter, limit, exact, false)
}

pub(crate) fn collect_top_rows_ex(t: &Tree, opts: ReportOpts, filter: RowFilter, limit: Option<u64>, exact: bool, include_hl_dups: bool) -> Vec<ReportRow> {
if opt_zero(limit) {
return Vec::new();
}
if !t.is_dir(ROOT_ID) {
let rn: Node = t.nodes[0];
let ok: bool = filter.matches(false) && !rn.flags.has(FLAG_DELETED) && matches!(rn.flags.exclude(), ExcludeKind::None) && size_ok(if opts.apparent {
rn.asize
} else {
rn.dsize
}, opts) && depth_ok(0, opts.max_depth);
return if ok {
vec![tree_node_row(t, ROOT_ID, 0)]
} else {
Vec::new()
};
}
let cap: u64 = match limit {
Some(k) => if k <= TOP_K_FAST_CAP {
k
} else {
0
},
None => 0,
};
// A non-size order needs every row before it can pick the leaders, so skip the top-k heap.
let bounded: bool = cap > 0 && matches!(opts.sort, SortKey::Size);
let has_depth: bool = matches!(opts.max_depth, Some(_));
let mut rows: Vec<ReportRow> = if bounded {
Vec::with_capacity(cap as usize)
} else {
Vec::new()
};
for i in 1..t.nodes.len() as u64 {
let n: Node = t.nodes[i as usize];
if n.flags.has(FLAG_DELETED) || !matches!(n.flags.exclude(), ExcludeKind::None) {
continue;
}
let is_d: bool = matches!(n.flags.kind(), EntryKind::Dir);
if !filter.matches(is_d) {
continue;
}
let sz: u64 = if opts.apparent {
n.asize
} else {
n.dsize
};
if !size_ok(sz, opts) {
continue;
}
if !is_d && bounded && !n.flags.has(FLAG_HARDLINK) && rows.len() as u64 == cap && sz < row_sz(rows[(cap - 1) as usize], opts.apparent) {
continue;
}
let id: NodeId = NodeId { raw: i as u32 };
let d: u64 = depth_of(t, id);
if has_depth && !depth_ok(d, opts.max_depth) {
continue;
}
let row: ReportRow = tree_node_row(t, id, d);
if is_d {
if !exact {
// Fold a single-child wrapper away, but keep the surviving row's own bytes/items:
// the path printed is the child's, so its size must be the child's too.
if let Some(cid) = t.single_child_dir(id) {
if depth_ok(d + 1, opts.max_depth) && size_ok(t.bytes_of(cid, opts.apparent), opts) {
continue;
}
}
}
if bounded && rows.len() as u64 == cap && row_sz(row, opts.apparent) < row_sz(rows[(cap - 1) as usize], opts.apparent) {
continue;
}
} else if !include_hl_dups && n.flags.has(FLAG_HARDLINK) {
// Only the inode's one credited path is a row; the other names carry 0 bytes.
if t.hl.recs[n.aux as u64 as usize].first_node != id {
continue;
}
}
if bounded {
insert_row_top_k::<Tree>(t, &mut rows, row, cap, opts.apparent, opts.sort);
} else {
rows.push(row);
}
}
if !bounded {
sort_rows_ordered::<Tree>(t, &mut rows, opts.apparent, opts.sort);
rows.truncate(opt_min(limit, rows.len() as u64) as usize);
}
rows
}

impl ReportSource for Tree {
fn root_path(&self) -> Str {
self.root_path.clone()
}
fn root_dsize(&self) -> u64 {
self.nodes[0].dsize
}
fn root_asize(&self) -> u64 {
self.nodes[0].asize
}
fn file_count(&self) -> u64 {
self.file_count
}
fn symlink_count(&self) -> u64 {
self.symlink_count
}
fn dir_count(&self) -> u64 {
self.dir_count
}
fn error_count(&self) -> u64 {
self.error_count
}
fn cmp_row_names(&self, a: ReportRow, b: ReportRow) -> Ordering {
let na: Node = self.nodes[tree_handle_node(a.handle).raw as u64 as usize];
let nb: Node = self.nodes[tree_handle_node(b.handle).raw as u64 as usize];
self.names.cmp_at(na.name_off, na.name_len, nb.name_off, nb.name_len)
}
fn push_row_path(&self, r: ReportRow, out: &mut Bytes) {
self.push_path_into(tree_handle_node(r.handle), out);
}
fn push_row_name_raw(&self, r: ReportRow, out: &mut Bytes) {
let n: Node = self.nodes[tree_handle_node(r.handle).raw as u64 as usize];
self.names.push_into(n.name_off, n.name_len, out);
}
fn push_root_raw(&self, out: &mut Bytes) {
self.push_root_raw_into(out);
}
fn top_dirs_and_files(&self, opts: ReportOpts, limit: Option<u64>, exact: bool, include_hl_dups: bool) -> (Vec<ReportRow>, Vec<ReportRow>) {
let dirs: Vec<ReportRow> = if exact {
collect_top_rows_mode(self, opts, RowFilter::Dirs, limit, true)
} else {
collect_top_rows(self, opts, RowFilter::Dirs, limit)
};
let files: Vec<ReportRow> = if include_hl_dups {
collect_top_rows_ex(self, opts, RowFilter::Files, limit, exact, true)
} else if exact {
collect_top_rows_mode(self, opts, RowFilter::Files, limit, true)
} else {
collect_top_rows(self, opts, RowFilter::Files, limit)
};
(dirs, files)
}
fn ranked_entry_count(&self, opts: ReportOpts) -> u64 {
// `--top 0` hides every row, but `total_entries` names how many rows the view hid, so it
// is the tree's whole count rather than zero.
if !self.is_dir(ROOT_ID) {
let rn: Node = self.nodes[0];
let ok: bool = !rn.flags.has(FLAG_DELETED) && matches!(rn.flags.exclude(), ExcludeKind::None) && size_ok(if opts.apparent {
rn.asize
} else {
rn.dsize
}, opts) && depth_ok(0, opts.max_depth);
return if ok {
1
} else {
0
};
}
let mut n: u64 = 0;
for i in 1..self.nodes.len() as u64 {
let node: Node = self.nodes[i as usize];
if node.flags.has(FLAG_DELETED) || !matches!(node.flags.exclude(), ExcludeKind::None) {
continue;
}
let id: NodeId = NodeId { raw: i as u32 };
let is_d: bool = matches!(node.flags.kind(), EntryKind::Dir);
let sz: u64 = if opts.apparent {
node.asize
} else {
node.dsize
};
if !size_ok(sz, opts) {
continue;
}
if !depth_ok(depth_of(self, id), opts.max_depth) {
continue;
}
if !is_d && node.flags.has(FLAG_HARDLINK) && self.hl.recs[node.aux as u64 as usize].first_node != id {
continue;
}
n += 1;
}
n
}
fn by_ext(&self, opts: ReportOpts) -> Vec<ExtStat> {
let mut tab: ExtTable = ExtTable::new();
{
let slab_raw = &self.names.bytes[..];
for i in 0..self.nodes.len() as u64 {
let n: Node = self.nodes[i as usize];
if n.flags.has(FLAG_DELETED) || matches!(n.flags.kind(), EntryKind::Dir) || !matches!(n.flags.exclude(), ExcludeKind::None) {
continue;
}
if n.flags.has(FLAG_HARDLINK) && self.hl.recs[n.aux as u64 as usize].first_node.raw != i as u32 {
continue;
}
let fo: u64 = n.name_off.raw as u64;
let raw = &slab_raw[fo as usize..(fo + n.name_len as u64) as usize];
let sz: u64 = if opts.apparent {
n.asize
} else {
n.dsize
};
if i == 0 {
record_root_ext_bytes(&mut tab, raw, sz);
} else {
record_ext_bytes(&mut tab, raw, sz);
}
}
}
finalize_ext_table(tab)
}
}

pub(crate) fn push_sum_root_raw(rep: &SummaryReport, out: &mut Bytes) {
if !rep.root_raw.is_empty() {
rt::push_bytes(out, &rep.root_raw);
} else {
rt::push_bytes(out, rep.root_path.as_bytes());
}
}

pub fn push_sum_dir_path(rep: &SummaryReport, dir_tk: u32, out: &mut Bytes) {
push_sum_root_raw(rep, out);
if dir_tk == 0 || dir_tk as u64 >= rep.dirs.len() as u64 {
return;
}
push_path_sep_if_needed(out);
push_sum_rel_path(&rep.dirs, &rep.names, dir_tk, out);
}

pub(crate) fn sum_file_at(rep: &SummaryReport, idx: u64) -> SumTopFile {
if idx < rep.top_files.len() as u64 {
rep.top_files[idx as usize]
} else {
rep.hl_dup_files[(idx - rep.top_files.len() as u64) as usize]
}
}

pub(crate) fn sum_row_name(rep: &SummaryReport, raw: u32, is_dir: bool) -> (NameOff, u16) {
if is_dir {
let d: SumDir = rep.dirs[raw as u64 as usize];
(d.name_off, d.name_len)
} else {
let f: SumTopFile = sum_file_at(rep, raw as u64);
(f.name_off, f.name_len)
}
}

impl ReportSource for SummaryReport {
fn root_path(&self) -> Str {
self.root_path.clone()
}
fn root_dsize(&self) -> u64 {
self.root_dsize
}
fn root_asize(&self) -> u64 {
self.root_asize
}
fn file_count(&self) -> u64 {
self.file_count
}
fn symlink_count(&self) -> u64 {
self.symlink_count
}
fn dir_count(&self) -> u64 {
self.dir_count
}
fn error_count(&self) -> u64 {
self.error_count
}
fn cmp_row_names(&self, a: ReportRow, b: ReportRow) -> Ordering {
match (a.handle, b.handle) {
(EntryHandle::Entry(ra), EntryHandle::Entry(rb)) => {
let (ao, al) = sum_row_name(self, ra, a.is_dir);
let (bo, bl) = sum_row_name(self, rb, b.is_dir);
self.names.cmp_at(ao, al, bo, bl)
},
(ha, hb) => ha.cmp(&hb),
}
}
fn push_row_path(&self, r: ReportRow, out: &mut Bytes) {
match r.handle {
EntryHandle::RootFile => push_sum_root_raw(self, out),
EntryHandle::Entry(raw) => {
if r.is_dir {
push_sum_dir_path(self, raw, out);
return;
}
let f: SumTopFile = sum_file_at(self, raw as u64);
push_sum_dir_path(self, f.parent_ticket, out);
push_path_sep_if_needed(out);
self.names.push_into(f.name_off, f.name_len, out);
},
}
}
fn push_row_name_raw(&self, r: ReportRow, out: &mut Bytes) {
match r.handle {
EntryHandle::RootFile => push_sum_root_raw(self, out),
EntryHandle::Entry(raw) => {
let (no, nl) = sum_row_name(self, raw, r.is_dir);
self.names.push_into(no, nl, out);
},
}
}
fn push_root_raw(&self, out: &mut Bytes) {
push_sum_root_raw(self, out);
}
fn top_dirs_and_files(&self, opts: ReportOpts, limit: Option<u64>, exact: bool, include_hl_dups: bool) -> (Vec<ReportRow>, Vec<ReportRow>) {
if opt_zero(limit) {
return (Vec::new(), Vec::new());
}
if !self.root_is_dir {
let ok: bool = self.excluded_count == 0 && size_ok(if opts.apparent {
self.root_asize
} else {
self.root_dsize
}, opts) && depth_ok(0, opts.max_depth);
return (Vec::new(), if ok {
vec![ReportRow { handle: EntryHandle::RootFile, is_dir: false, kind: self.root_kind, dsize: self.root_dsize, asize: self.root_asize, items: 1, depth: 0, tie_a: 0, tie_b: 0 }]
} else {
Vec::new()
});
}
let mut d_rows: Vec<ReportRow> = Vec::new();
let cap: u64 = limit.unwrap_or(0);
let bounded: bool = cap > 0 && cap <= TOP_K_FAST_CAP && matches!(opts.sort, SortKey::Size);
if self.dirs.len() > 1 {
if bounded {
buf_reserve(&mut d_rows, cap);
}
for tk in 1..self.dirs.len() as u64 {
let d: SumDir = self.dirs[tk as usize];
if !d.present {
continue;
}
let sz: u64 = if opts.apparent {
d.asize
} else {
d.dsize
};
if !size_ok(sz, opts) || !depth_ok(d.depth as u64, opts.max_depth) {
continue;
}
if !exact {
let c_tk: u64 = d.only_child_ticket as u64;
if c_tk > 0 && c_tk < self.dirs.len() as u64 && self.dirs[c_tk as usize].present {
let cd: SumDir = self.dirs[c_tk as usize];
if depth_ok(cd.depth as u64, opts.max_depth) && size_ok(if opts.apparent {
cd.asize
} else {
cd.dsize
}, opts) {
continue;
}
}
}
if bounded && d_rows.len() as u64 == cap && sz < row_sz(d_rows[(cap - 1) as usize], opts.apparent) {
continue;
}
let row: ReportRow = ReportRow { handle: EntryHandle::Entry(tk as u32), is_dir: true, kind: EntryKind::Dir, dsize: d.dsize, asize: d.asize, items: d.items, depth: d.depth, tie_a: d.parent_ticket, tie_b: d.entry_ord };
if bounded {
insert_row_top_k::<SummaryReport>(self, &mut d_rows, row, cap, opts.apparent, opts.sort);
} else {
d_rows.push(row);
}
}
}
if !bounded {
sort_rows_ordered::<SummaryReport>(self, &mut d_rows, opts.apparent, opts.sort);
d_rows.truncate(opt_min(limit, d_rows.len() as u64) as usize);
}
// A name/count order ranks every file before truncating; taking the first `cap` rows of
// the size-sorted list here would silently drop the smallest names.
let need_resort: bool = !matches!(opts.sort, SortKey::Size) || (include_hl_dups && !self.hl_dup_files.is_empty());
let nf: u64 = if need_resort {
self.top_files.len() as u64
} else if cap > 0 && self.top_files.len() as u64 > cap {
cap
} else {
self.top_files.len() as u64
};
let mut f_rows: Vec<ReportRow> = Vec::with_capacity((nf + (if include_hl_dups {
self.hl_dup_files.len() as u64
} else {
0
})) as usize);
for i in 0..nf {
let f: SumTopFile = self.top_files[i as usize];
f_rows.push(ReportRow { handle: EntryHandle::Entry(i as u32), is_dir: false, kind: f.kind, dsize: f.dsize, asize: f.asize, items: 1, depth: f.depth, tie_a: f.parent_ticket, tie_b: f.entry_ord });
}
if include_hl_dups {
let base: u64 = self.top_files.len() as u64;
for j in 0..self.hl_dup_files.len() as u64 {
let f: SumTopFile = self.hl_dup_files[j as usize];
let sz: u64 = if opts.apparent {
f.asize
} else {
f.dsize
};
if !size_ok(sz, opts) || !depth_ok(f.depth as u64, opts.max_depth) {
continue;
}
f_rows.push(ReportRow { handle: EntryHandle::Entry((base + j) as u32), is_dir: false, kind: f.kind, dsize: f.dsize, asize: f.asize, items: 1, depth: f.depth, tie_a: f.parent_ticket, tie_b: f.entry_ord });
}
}
if need_resort {
sort_rows_ordered::<SummaryReport>(self, &mut f_rows, opts.apparent, opts.sort);
f_rows.truncate(opt_min(limit, f_rows.len() as u64) as usize);
}
(d_rows, f_rows)
}
fn ranked_entry_count(&self, opts: ReportOpts) -> u64 {
if !self.root_is_dir {
let ok: bool = self.excluded_count == 0 && size_ok(if opts.apparent {
self.root_asize
} else {
self.root_dsize
}, opts) && depth_ok(0, opts.max_depth);
return if ok {
1
} else {
0
};
}
let mut d_n: u64 = 0;
if self.root_is_dir {
for tk in 1..self.dirs.len() as u64 {
let d: SumDir = self.dirs[tk as usize];
if !d.present {
continue;
}
let sz: u64 = if opts.apparent {
d.asize
} else {
d.dsize
};
if !size_ok(sz, opts) || !depth_ok(d.depth as u64, opts.max_depth) {
continue;
}
d_n += 1;
}
}
d_n + self.file_rows
}
fn by_ext(&self, opts: ReportOpts) -> Vec<ExtStat> {
let _ = opts.apparent;
rt::clone_vec(&self.exts)
}
}

pub(crate) fn push_row_prefix_with(out: &mut Bytes, sz: u64, total: u64, si: bool, sbuf: &mut Bytes) {
sbuf.clear();
push_bytes_human(sbuf, sz, si);
let slen: u64 = sbuf.len() as u64;
if slen < 10 {
rt::push_bytes(out, &b"          "[..(10 - slen) as usize]);
}
rt::push_bytes(out, sbuf);
rt::push_bytes(out, b"  ");
push_pct(out, sz, total);
rt::push_bytes(out, b"  [");
push_bar(out, if sz == 0 {
0
} else {
scale_ratio(sz, total, 1000, false)
}, 12);
rt::push_bytes(out, b"]  ");
}

pub(crate) fn push_row_prefix(out: &mut Bytes, sz: u64, total: u64, si: bool) {
let mut sbuf: Bytes = Bytes::with_capacity(16);
push_row_prefix_with(out, sz, total, si, &mut sbuf);
}

pub(crate) fn push_human_header<S: ReportSource>(src: &S, opts: ReportOpts, out: &mut Bytes) {
let dsize: u64 = src.root_dsize();
let asize: u64 = src.root_asize();
rt::push_bytes(out, "hdu: ".as_bytes());
push_human_str(&src.root_path(), out);
rt::push_bytes(out, "  total=".as_bytes());
if opts.apparent {
push_bytes_human(out, asize, opts.si);
rt::push_bytes(out, " (apparent; disk=".as_bytes());
push_bytes_human(out, dsize, opts.si);
} else {
push_bytes_human(out, dsize, opts.si);
rt::push_bytes(out, " (disk; apparent=".as_bytes());
push_bytes_human(out, asize, opts.si);
}
rt::push_bytes(out, ")  files=".as_bytes());
rt::bytes::bytes_::push_u64(out, src.file_count());
let syms: u64 = src.symlink_count();
if syms > 0 {
rt::push_bytes(out, " symlinks=".as_bytes());
rt::bytes::bytes_::push_u64(out, syms);
}
rt::push_bytes(out, " dirs=".as_bytes());
rt::bytes::bytes_::push_u64(out, src.dir_count());
rt::push_bytes(out, " errors=".as_bytes());
rt::bytes::bytes_::push_u64(out, src.error_count());
rt::push_bytes(out, " scan=".as_bytes());
rt::bytes::bytes_::push_u64(out, opts.scan_ms);
rt::push_bytes(out, "ms\n".as_bytes());
}

pub(crate) fn push_ranked_src_rows<S: ReportSource>(src: &S, rows: &Vec<ReportRow>, limit: u64, total: u64, opts: ReportOpts, out: &mut Bytes) {
let n: u64 = if (rows.len() as u64) < limit {
rows.len() as u64
} else {
limit
};
let mut pbuf: Bytes = Bytes::with_capacity(128);
for i in 0..n {
let r: ReportRow = rows[i as usize];
push_row_prefix(out, row_sz(r, opts.apparent), total, opts.si);
pbuf.clear();
src.push_row_path(r, &mut pbuf);
push_human_sanitized(&pbuf, u64::MAX, out);
if r.is_dir {
rt::push_byte(out, dir_trail_sep(target_os() as u8));
rt::push_bytes(out, " (".as_bytes());
rt::bytes::bytes_::push_u64(out, r.items);
rt::push_byte(out, b')');
}
rt::push_byte(out, b'\n');
}
}

pub(crate) fn push_by_ext_human(exts: &Vec<ExtStat>, limit: u64, total: u64, opts: ReportOpts, out: &mut Bytes) {
if limit == 0 {
return;
}
rt::push_bytes(out, "\nBy extension:\n".as_bytes());
let mut emitted: u64 = 0;
for i in 0..exts.len() as u64 {
let e = &exts[i as usize];
if !size_ok(e.bytes, opts) {
continue;
}
push_pad_left(out, &format_bytes_str(e.bytes, opts.si), 10);
rt::push_bytes(out, "  ".as_bytes());
push_pct(out, e.bytes, total);
rt::push_bytes(out, "  ".as_bytes());
push_pad_left(out, &rt::text(&[&e.count]), 7);
rt::push_bytes(out, "  ".as_bytes());
push_human_str(&e.ext, out);
rt::push_byte(out, b'\n');
emitted += 1;
if emitted == limit {
break;
}
}
}

/// Pre-order walk over a tree view's rows: siblings largest first, a directory's children pushed
/// as soon as it is yielded, and `--top` / `--max-depth` / `--min-bytes` honored. The in-memory
/// and streaming renderers both drive this one state machine, so they cannot drift.
#[derive(Debug)]
pub struct TreeWalk {
pub stack: Vec<NodeId>,
pub depths: Vec<u64>,
pub shown: u64,
}

impl TreeWalk {
pub fn new() -> TreeWalk {
TreeWalk { stack: vec![ROOT_ID], depths: vec![0], shown: 0 }
}
}

pub(crate) fn tree_walk_next_with(t: &Tree, opts: ReportOpts, w: &mut TreeWalk, kids: &mut Vec<NodeId>) -> Option<(NodeId, u64)> {
let key: SortKey = if opts.apparent {
SortKey::Apparent
} else {
SortKey::Size
};
while !w.stack.is_empty() {
if !(match opts.top {
None => true,
Some(lim) => w.shown < lim,
}) {
return None;
}
let cid: NodeId = match w.stack.pop().ok_or(NotFound {}) { Ok(v) => v, Err(NotFound {  }) => return None, };
let d: u64 = match w.depths.pop().ok_or(NotFound {}) { Ok(v) => v, Err(NotFound {  }) => 0, };
let nd: Node = t.nodes[cid.raw as u64 as usize];
if nd.flags.has(FLAG_DELETED) {
continue;
}
let sz: u64 = if opts.apparent {
nd.asize
} else {
nd.dsize
};
if d > 0 && !size_ok(sz, opts) {
continue;
}
w.shown += 1;
if matches!(nd.flags.kind(), EntryKind::Dir) && depth_ok(d + 1, opts.max_depth) {
let dm: DirMeta = t.dirs[nd.aux as u64 as usize];
let cs: u64 = dm.child_start as u64;
let cl: u64 = dm.child_len as u64;
kids.clear();
buf_reserve(kids, cl);
for i in cs..(cs + cl) {
let kid: NodeId = t.children[i as usize];
if matches!(t.nodes[kid.raw as u64 as usize].flags.exclude(), ExcludeKind::None) {
kids.push(kid);
}
}
if kids.len() > 1 {
t.sort_ids(kids, key, SortOrder::Desc, false);
}
let mut k: u64 = kids.len() as u64;
while k > 0 {
k -= 1;
w.stack.push(kids[k as usize]);
w.depths.push(d + 1);
}
}
return Some((cid, d));
}
None
}

/// One `--tree` row into `out`: the size prefix, the depth's indent, the name (root path at
/// depth 0) and a directory's trailing `/`.
#[inline(always)]
pub(crate) fn push_tree_line(t: &Tree, nb: &[u8], psep: u8, opts: ReportOpts, total: u64, id: NodeId, d: u64, sbuf: &mut Bytes, pfx: &mut Bytes, prev_sz: &mut u64, out: &mut Bytes) {
let nd: Node = t.nodes[id.raw as u64 as usize];
let sz: u64 = if opts.apparent {
nd.asize
} else {
nd.dsize
};
if pfx.is_empty() || sz != *prev_sz {
pfx.clear();
push_row_prefix_with(pfx, sz, total, opts.si, sbuf);
*prev_sz = sz;
}
rt::push_bytes(out, pfx);
if d <= 8 {
rt::push_bytes(out, &b"                "[..(d * 2) as usize]);
} else {
for _k in 0..d {
rt::push_bytes(out, b"  ");
}
}
if d == 0 {
push_human_str(&t.root_path, out);
} else {
let no: u64 = nd.name_off.raw as u64;
push_human_sanitized(&nb[no as usize..(no + nd.name_len as u64) as usize], u64::MAX, out);
}
if d > 0 && matches!(nd.flags.kind(), EntryKind::Dir) {
rt::push_byte(out, psep);
}
rt::push_byte(out, b'\n');
}

pub(crate) fn render_tree_lines(t: &Tree, opts: ReportOpts, total: u64, out: &mut Bytes) {
let mut w: TreeWalk = TreeWalk::new();
let mut kids: Vec<NodeId> = Vec::new();
let mut prev_sz: u64 = 0;
let mut sbuf: Bytes = Bytes::with_capacity(16);
let mut pfx: Bytes = Bytes::with_capacity(48);
let nb = &t.names.bytes[..];
let psep: u8 = dir_trail_sep(target_os() as u8);
while let Some((cid, d)) = tree_walk_next_with(t, opts, &mut w, &mut kids) {
push_tree_line(t, nb, psep, opts, total, cid, d, &mut sbuf, &mut pfx, &mut prev_sz, out);
}
}

/// `--tree` written as it is walked: a 200k-row tree is megabytes of text, and none of it has to
/// be held once it is on stdout.
pub fn render_tree_stream(t: &Tree, opts: ReportOpts, ob: &mut StdoutWriter) -> Result<(), IoError> {
let total: u64 = t.bytes_of(ROOT_ID, opts.apparent);
let mut batch: Bytes = Bytes::with_capacity(66048);
push_human_header::<Tree>(t, opts, &mut batch);
rt::push_byte(&mut batch, 10);
let mut w: TreeWalk = TreeWalk::new();
let mut kids: Vec<NodeId> = Vec::new();
let mut prev_sz: u64 = 0;
let mut sbuf: Bytes = Bytes::with_capacity(16);
let mut pfx: Bytes = Bytes::with_capacity(48);
let nb = &t.names.bytes[..];
let psep: u8 = dir_trail_sep(target_os() as u8);
while let Some((cid, d)) = tree_walk_next_with(t, opts, &mut w, &mut kids) {
push_tree_line(t, nb, psep, opts, total, cid, d, &mut sbuf, &mut pfx, &mut prev_sz, &mut batch);
if batch.len() >= 65536 {
ob.write_bytes(&batch)?;
batch.clear();
}
}
if opts.by_ext {
push_by_ext_human(&t.by_ext(opts), opts.top.unwrap_or(20), total, opts, &mut batch);
}
if !batch.is_empty() {
ob.write_bytes(&batch)?;
};
Ok(())
}

pub(crate) fn render_human_src<S: ReportSource>(src: &S, opts: ReportOpts, out: &mut Bytes) {
let total: u64 = if opts.apparent {
src.root_asize()
} else {
src.root_dsize()
};
push_human_header::<S>(src, opts, out);
let limit: u64 = opts.top.unwrap_or(20);
if opts.by_ext && !opts.flat && !opts.tree_view && matches!(opts.top, None) && matches!(opts.max_depth, None) && opts.min_bytes == 0 && matches!(opts.max_bytes, None) {
// `--by-ext` alone is the extension view: the two ranked sections would push the table off
// the first screen, which is exactly what `bdu --by-ext . | head` must show.
push_by_ext_human(&src.by_ext(opts), limit, total, opts, out);
return;
}
let exact: bool = opts.flat || opts.paths_only || matches!(opts.max_depth, Some(_));
let (dirs, files) = src.top_dirs_and_files(opts, Some(limit), exact, opts.flat);
if opts.flat {
let rows: Vec<ReportRow> = merge_top_rows::<S>(src, &dirs, &files, Some(limit), opts.apparent, opts.sort);
drop((dirs, files));
if !rows.is_empty() {
rt::push_bytes(out, "\nTop entries:\n".as_bytes());
push_ranked_src_rows::<S>(src, &rows, limit, total, opts, out);
}
} else {
if !dirs.is_empty() {
rt::push_bytes(out, "\nLargest directories:\n".as_bytes());
push_ranked_src_rows::<S>(src, &dirs, limit, total, opts, out);
}
// Symlinks are their own section: a symlink-only root must never print an empty
// "Largest files:" header (its lstat size is usually 0 disk blocks).
let mut real_files: Vec<ReportRow> = Vec::new();
let mut sym_files: Vec<ReportRow> = Vec::new();
for i in 0..files.len() as u64 {
if matches!(files[i as usize].kind, EntryKind::Symlink) {
sym_files.push(files[i as usize]);
} else {
real_files.push(files[i as usize]);
}
}
if !real_files.is_empty() {
rt::push_bytes(out, "\nLargest files:\n".as_bytes());
push_ranked_src_rows::<S>(src, &real_files, limit, total, opts, out);
}
if !sym_files.is_empty() {
rt::push_bytes(out, "\nLargest symlinks:\n".as_bytes());
push_ranked_src_rows::<S>(src, &sym_files, limit, total, opts, out);
}
}
if opts.by_ext {
push_by_ext_human(&src.by_ext(opts), limit, total, opts, out);
}
}

pub(crate) fn render_paths_src<S: ReportSource>(src: &S, opts: ReportOpts, out: &mut Bytes) {
let (dirs, files) = src.top_dirs_and_files(opts, opts.top, true, true);
let all: Vec<ReportRow> = merge_top_rows::<S>(src, &dirs, &files, opts.top, opts.apparent, opts.sort);
let take: u64 = opt_min(opts.top, all.len() as u64);
let sep: u8 = if opts.nul_delim {
0
} else {
b'\n'
};
for i in 0..take {
src.push_row_path(all[i as usize], out);
rt::push_byte(out, sep);
}
}

pub(crate) fn kind_str(k: EntryKind) -> Str {
match k {
EntryKind::File => Str::lit("file"),
EntryKind::Dir => Str::lit("dir"),
EntryKind::Symlink => Str::lit("symlink"),
EntryKind::Other => Str::lit("other"),
}
}

/// The bytes `--json` cannot carry in its `"path"`/`"name"` strings, written as the
/// `*_raw_hex` field that keeps the entry identifiable and the document valid RFC 8259.
pub(crate) fn push_raw_hex_field(out: &mut Bytes, key: &str, raw: &[u8]) {
if rt::bytes::is_valid_utf8(raw) {
return;
}
rt::push_bytes(out, ",\"".as_bytes());
rt::push_bytes(out, key.as_bytes());
rt::push_bytes(out, "\":".as_bytes());
push_hex_quoted(out, raw);
}

pub(crate) fn push_json_src_rows<S: ReportSource>(src: &S, rows: &Vec<ReportRow>, limit: Option<u64>, total: u64, apparent: bool, path_buf: &mut Bytes, name_buf: &mut Bytes, out: &mut Bytes) {
rt::push_byte(out, b'[');
// .None is the whole list (`--tree` without a `--top`), so no row is dropped silently.
let n_emit: u64 = match limit {
Some(k) => if (rows.len() as u64) < k {
rows.len() as u64
} else {
k
},
None => rows.len() as u64,
};
for i in 0..n_emit {
if i > 0 {
rt::push_byte(out, b',');
}
let r: ReportRow = rows[i as usize];
let sz: u64 = row_sz(r, apparent);
let pct_x100: u64 = scale_ratio(sz, total, 10000, true);
path_buf.clear();
src.push_row_path(r, path_buf);
rt::push_bytes(out, "{\"path\":".as_bytes());
push_json_bytes(out, path_buf);
push_raw_hex_field(out, "path_raw_hex", path_buf);
name_buf.clear();
src.push_row_name_raw(r, name_buf);
rt::push_bytes(out, ",\"name\":".as_bytes());
push_json_bytes(out, name_buf);
push_raw_hex_field(out, "name_raw_hex", name_buf);
push_kv_str(out, "kind", &kind_str(r.kind));
push_kv_u64(out, "bytes", sz);
push_kv_u64(out, "disk_bytes", r.dsize);
push_kv_u64(out, "apparent_bytes", r.asize);
rt::push_bytes(out, ",\"share_pct\":".as_bytes());
rt::bytes::bytes_::push_u64(out, pct_x100 / 100);
rt::push_byte(out, b'.');
let rem: u64 = pct_x100 % 100;
if rem < 10 {
rt::push_byte(out, b'0');
}
rt::bytes::bytes_::push_u64(out, rem);
push_kv_u64(out, "items", r.items);
push_kv_u64(out, "depth", r.depth as u64);
rt::push_byte(out, b'}');
}
rt::push_byte(out, b']');
}

pub(crate) fn render_json_src<S: ReportSource>(src: &S, opts: ReportOpts, out: &mut Bytes) {
let total: u64 = if opts.apparent {
src.root_asize()
} else {
src.root_dsize()
};
// `--tree` promises the whole tree, so its JSON is uncapped unless `--top` names a cap;
// every other JSON view keeps the documented default of 20 rows.
let limit: Option<u64> = match opts.top {
Some(k) => Some(k),
None => if opts.tree_view {
None
} else {
Some(20)
},
};
let (top_dirs, top_files) = src.top_dirs_and_files(opts, limit, true, false);
let entries: Vec<ReportRow> = merge_top_rows::<S>(src, &top_dirs, &top_files, limit, opts.apparent, opts.sort);
let rp: Str = src.root_path();
let mut path_buf: Bytes = Bytes::with_capacity(rp.len() + 64);
let mut name_buf: Bytes = Bytes::with_capacity(96);
let mut root_buf: Bytes = Bytes::with_capacity(rp.len() + 8);
src.push_root_raw(&mut root_buf);
rt::push_bytes(out, "{\"root\":".as_bytes());
rt::json::push_str(out, &rp);
push_raw_hex_field(out, "root_raw_hex", &root_buf);
push_kv_u64(out, "total_bytes", total);
push_kv_u64(out, "disk_bytes", src.root_dsize());
push_kv_u64(out, "apparent_bytes", src.root_asize());
push_kv_u64(out, "file_count", src.file_count());
push_kv_u64(out, "symlink_count", src.symlink_count());
push_kv_u64(out, "dir_count", src.dir_count());
push_kv_u64(out, "error_count", src.error_count());
push_kv_u64(out, "scan_ms", opts.scan_ms);
rt::push_bytes(out, ",\"top_dirs\":".as_bytes());
push_json_src_rows::<S>(src, &top_dirs, limit, total, opts.apparent, &mut path_buf, &mut name_buf, out);
rt::push_bytes(out, ",\"top_files\":".as_bytes());
push_json_src_rows::<S>(src, &top_files, limit, total, opts.apparent, &mut path_buf, &mut name_buf, out);
rt::push_bytes(out, ",\"entries\":".as_bytes());
push_json_src_rows::<S>(src, &entries, limit, total, opts.apparent, &mut path_buf, &mut name_buf, out);
// A `--top` that hides rows must say so, and name how many there were: a script reading
// `entries` otherwise cannot tell a complete list from the first twenty of a million.
let total_entries: u64 = src.ranked_entry_count(opts);
push_kv_u64(out, "total_entries", total_entries);
if total_entries > entries.len() as u64 {
rt::push_bytes(out, ",\"truncated\":true".as_bytes());
}
if opts.by_ext {
rt::push_bytes(out, ",\"by_ext\":[".as_bytes());
if !opt_zero(limit) {
let exts: Vec<ExtStat> = src.by_ext(opts);
let mut emitted: u64 = 0;
for i in 0..exts.len() as u64 {
let e = &exts[i as usize];
if !size_ok(e.bytes, opts) {
continue;
}
if emitted > 0 {
rt::push_byte(out, b',');
}
emitted += 1;
rt::push_bytes(out, "{\"ext\":".as_bytes());
rt::json::push_str(out, &e.ext);
rt::push_bytes(out, ",\"bytes\":".as_bytes());
rt::bytes::bytes_::push_u64(out, e.bytes);
rt::push_bytes(out, ",\"count\":".as_bytes());
rt::bytes::bytes_::push_u64(out, e.count);
rt::push_byte(out, b'}');
if match limit {
Some(k) => emitted == k,
None => false,
} {
break;
}
}
}
rt::push_byte(out, b']');
}
rt::push_bytes(out, "}\n".as_bytes());
}

/// `--json`'s answer when the scan root itself cannot be opened: the same document shape, zero
/// counts and an `"error"` naming the failure, so a script that parses stdout always gets JSON
/// (the non-zero exit is what says the scan failed).
pub fn render_json_root_error(root: &str, message: &str, out: &mut Bytes) {
rt::push_bytes(out, "{\"root\":".as_bytes());
rt::json::push_str(out, root);
rt::push_bytes(out, ",\"error\":".as_bytes());
rt::json::push_str(out, message);
rt::push_bytes(out, ",\"total_bytes\":0,\"disk_bytes\":0,\"apparent_bytes\":0,\"file_count\":0,\"symlink_count\":0".as_bytes());
rt::push_bytes(out, ",\"dir_count\":0,\"error_count\":1,\"scan_ms\":0".as_bytes());
rt::push_bytes(out, ",\"top_dirs\":[],\"top_files\":[],\"entries\":[],\"total_entries\":0}\n".as_bytes());
}

pub fn render_human(t: &Tree, opts: ReportOpts, out: &mut Bytes) {
if opts.tree_view {
let total: u64 = t.bytes_of(ROOT_ID, opts.apparent);
push_human_header::<Tree>(t, opts, out);
rt::push_byte(out, b'\n');
render_tree_lines(t, opts, total, out);
if opts.by_ext {
push_by_ext_human(&t.by_ext(opts), opts.top.unwrap_or(20), total, opts, out);
}
return;
}
render_human_src::<Tree>(t, opts, out);
}

/// Whether `id` is a `--paths-only` row: visible, unfiltered, big enough and shallow enough.
/// Every directory keeps its own row (`exact` semantics) and every hardlinked name appears.
pub(crate) fn path_row_ok(t: &Tree, id: NodeId, opts: ReportOpts, d: u64) -> bool {
let n: Node = t.nodes[id.raw as u64 as usize];
if n.flags.has(FLAG_DELETED) || !matches!(n.flags.exclude(), ExcludeKind::None) {
return false;
}
let sz: u64 = if opts.apparent {
n.asize
} else {
n.dsize
};
if !size_ok(sz, opts) {
return false;
}
depth_ok(d, opts.max_depth)
}

pub(crate) const TIE_ARENA_CAP: u64 = 4 * 1024 * 1024;

#[derive(Clone, Copy, Debug)]
pub(crate) struct PathSortKey {
pub(crate) primary: u64,
pub(crate) name_pfx: u64,
pub(crate) name_off: u32,
pub(crate) name_len: u16,
pub(crate) id: u32,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct TieSortKey {
pub(crate) pfx: u64,
pub(crate) off: u64,
pub(crate) len: u64,
pub(crate) id: u32,
}

#[inline(always)]
pub(crate) fn cmp_path_key_tail(nb: &[u8], a: PathSortKey, b: PathSortKey) -> Ordering {
if a.name_len <= 8 && b.name_len <= 8 {
return a.name_len.cmp(&b.name_len);
}
if a.name_len <= 8 {
return Ordering::Less;
}
if b.name_len <= 8 {
return Ordering::Greater;
}
let ao: u64 = a.name_off as u64 + 8;
let bo: u64 = b.name_off as u64 + 8;
cmp_byte_slices(&nb[ao as usize..(ao + a.name_len as u64 - 8) as usize], &nb[bo as usize..(bo + b.name_len as u64 - 8) as usize])
}

#[inline(always)]
pub(crate) fn cmp_tie_tail(av: &[u8], a: TieSortKey, b: TieSortKey) -> Ordering {
if a.len > 8 && b.len > 8 {
cmp_byte_slices(&av[(a.off + 8) as usize..(a.off + a.len) as usize], &av[(b.off + 8) as usize..(b.off + b.len) as usize])
} else {
a.len.cmp(&b.len)
}
}

pub(crate) fn sort_tie_keys(ties: &mut Vec<TieSortKey>, mut cmp_tail: impl FnMut(TieSortKey, TieSortKey) -> Ordering) {
let n: u64 = ties.len() as u64;
if n < 2 {
return;
}
if n >= 64 {
rt::sure(rt::vec_::sort_by_key(ties, |&k| -> Result<_, std::convert::Infallible> { Ok(k.pfx) }));
let mut lo: u64 = 0;
while lo < n {
let p0: u64 = ties[lo as usize].pfx;
let mut hi: u64 = lo + 1;
while hi < n && ties[hi as usize].pfx == p0 {
hi += 1;
}
if hi - lo > 1 {
let sl = &mut ties[lo as usize..hi as usize];
rt::sure(rt::slice::sort_unstable_by(sl, |&a, &b| -> Result<_, std::convert::Infallible> { Ok(cmp_tail(a, b)) }));
}
lo = hi;
}
return;
}
rt::sure(rt::vec_::sort_unstable_by(ties, |&a, &b| -> Result<_, std::convert::Infallible> { if a.pfx != b.pfx {
if a.pfx < b.pfx {
Ok(Ordering::Less)
} else {
Ok(Ordering::Greater)
}
} else {
Ok(cmp_tail(a, b))
} }));
}

#[inline]
pub(crate) fn push_rel_path_fast(t: &Tree, nodes: &[Node], nb: &[u8], psep: u8, id: NodeId, stack: &mut [u32; 64], out: &mut Bytes) {
if id == ROOT_ID {
return;
}
let nd: Node = nodes[id.raw as u64 as usize];
if nd.parent == ROOT_ID {
let no: u64 = nd.name_off.raw as u64;
rt::push_bytes(out, &nb[no as usize..(no + nd.name_len as u64) as usize]);
return;
}
let mut d: u64 = 0;
let mut cur: NodeId = id;
while cur != ROOT_ID && d < 64 {
stack[d as usize] = cur.raw;
d += 1;
cur = nodes[cur.raw as u64 as usize].parent;
}
if cur != ROOT_ID {
t.push_rel_path_into(id, out);
return;
}
while d > 0 {
d -= 1;
let cn: Node = nodes[stack[d as usize] as u64 as usize];
let no: u64 = cn.name_off.raw as u64;
rt::push_bytes(out, &nb[no as usize..(no + cn.name_len as u64) as usize]);
if d > 0 {
rt::push_byte(out, psep);
}
}
}

pub(crate) fn sort_tie_run_pairwise(t: &Tree, keys: &Vec<PathSortKey>, lo: u64, hi: u64, ids: &mut Vec<NodeId>) {
for i in lo..hi {
ids[i as usize] = NodeId { raw: keys[i as usize].id };
}
let mut pa: Bytes = Bytes::new();
let mut pb: Bytes = Bytes::new();
let sub = &mut ids[lo as usize..hi as usize];
rt::sure(rt::slice::sort_unstable_by(sub, |&a, &b| -> Result<_, std::convert::Infallible> {
if a.raw == b.raw {
return Ok(Ordering::Equal);
}
pa.clear();
pb.clear();
t.push_rel_path_into(a, &mut pa);
t.push_rel_path_into(b, &mut pb);
let pc: Ordering = cmp_byte_slices(&pa, &pb);
if !matches!(pc, Ordering::Equal) {
Ok(pc)
} else {
Ok(a.raw.cmp(&b.raw))
}
}));
}

pub(crate) fn sort_path_ids_ordered(t: &Tree, ids: &mut Vec<NodeId>, apparent: bool, sort: SortKey) {
sort_path_ids_ordered_capped(t, ids, apparent, sort, TIE_ARENA_CAP);
}

pub(crate) fn sort_path_ids_ordered_capped(t: &Tree, ids: &mut Vec<NodeId>, apparent: bool, sort: SortKey, tie_cap: u64) {
let n: u64 = ids.len() as u64;
if n < 2 {
return;
}
if !matches!(sort, SortKey::Name) {
let by_count: bool = matches!(sort, SortKey::Count);
let mut keys: Vec<PathSortKey> = Vec::with_capacity(n as usize);
let nb = &t.names.bytes[..];
let nodes = &t.nodes[..];
let mut pri_sorted: bool = true;
let mut prev_pri: u64 = u64::MAX;
for i in 0..n {
let id: NodeId = ids[i as usize];
let nd: Node = nodes[id.raw as u64 as usize];
let pri: u64 = if by_count {
t.items_of(id)
} else if apparent {
nd.asize
} else {
nd.dsize
};
if pri > prev_pri {
pri_sorted = false;
}
prev_pri = pri;
let no: u64 = nd.name_off.raw as u64;
keys.push(PathSortKey { primary: pri, name_pfx: prefix8_be(&nb[no as usize..(no + nd.name_len as u64) as usize]), name_off: nd.name_off.raw, name_len: nd.name_len, id: id.raw });
}
if n >= 64 {
if !pri_sorted {
rt::sure(rt::vec_::sort_by_key(&mut keys, |&k| -> Result<_, std::convert::Infallible> { Ok(u64::MAX - k.primary) }));
}
let mut plo: u64 = 0;
while plo < n {
let p0: u64 = keys[plo as usize].primary;
let mut phi: u64 = plo + 1;
while phi < n && keys[phi as usize].primary == p0 {
phi += 1;
}
let rlen: u64 = phi - plo;
if rlen >= 64 {
{
let sl = &mut keys[plo as usize..phi as usize];
rt::sure(rt::slice::sort_by_key(sl, |&k| -> Result<_, std::convert::Infallible> { Ok(k.name_pfx) }));
}
let mut qlo: u64 = plo;
while qlo < phi {
let f0: u64 = keys[qlo as usize].name_pfx;
let l0: u16 = keys[qlo as usize].name_len;
let mut qhi: u64 = qlo + 1;
let mut need_tail: bool = l0 > 8;
while qhi < phi && keys[qhi as usize].name_pfx == f0 {
let ql: u16 = keys[qhi as usize].name_len;
if ql != l0 || ql > 8 {
need_tail = true;
}
qhi += 1;
}
if qhi - qlo > 1 && need_tail {
let sl = &mut keys[qlo as usize..qhi as usize];
rt::sure(rt::slice::sort_unstable_by(sl, |&a, &b| -> Result<_, std::convert::Infallible> { Ok(cmp_path_key_tail(nb, a, b)) }));
}
qlo = qhi;
}
} else if rlen > 1 {
let sl = &mut keys[plo as usize..phi as usize];
rt::sure(rt::slice::sort_unstable_by(sl, |&a, &b| -> Result<_, std::convert::Infallible> { if a.name_pfx != b.name_pfx {
if a.name_pfx < b.name_pfx {
Ok(Ordering::Less)
} else {
Ok(Ordering::Greater)
}
} else {
Ok(cmp_path_key_tail(nb, a, b))
} }));
}
plo = phi;
}
} else {
rt::sure(rt::vec_::sort_unstable_by(&mut keys, |&a, &b| -> Result<_, std::convert::Infallible> {
if b.primary != a.primary {
return Ok(if b.primary < a.primary {
Ordering::Less
} else {
Ordering::Greater
});
}
if a.name_pfx != b.name_pfx {
return Ok(if a.name_pfx < b.name_pfx {
Ordering::Less
} else {
Ordering::Greater
});
}
Ok(cmp_path_key_tail(nb, a, b))
}));
}
let mut arena: Bytes = Bytes::new();
let mut ties: Vec<TieSortKey> = Vec::new();
let psep: u8 = dir_trail_sep(target_os() as u8);
let mut stack: [u32; 64] = [0u32; 64];
let mut lo: u64 = 0;
while lo < n {
let k0: PathSortKey = keys[lo as usize];
let mut hi: u64 = lo + 1;
while hi < n && keys[hi as usize].primary == k0.primary && keys[hi as usize].name_pfx == k0.name_pfx && keys[hi as usize].name_len == k0.name_len && (k0.name_len <= 8 || matches!(cmp_byte_slices(&nb[(keys[hi as usize].name_off as u64 + 8) as usize..(keys[hi as usize].name_off as u64 + k0.name_len as u64) as usize], &nb[(k0.name_off as u64 + 8) as usize..(k0.name_off as u64 + k0.name_len as u64) as usize]), Ordering::Equal)) {
hi += 1;
}
let run: u64 = hi - lo;
if run == 1 {
ids[lo as usize] = NodeId { raw: k0.id };
} else if run == 2 {
arena.clear();
push_rel_path_fast(t, nodes, nb, psep, NodeId { raw: k0.id }, &mut stack, &mut arena);
let mid: u64 = arena.len() as u64;
let k1: PathSortKey = keys[(lo + 1) as usize];
push_rel_path_fast(t, nodes, nb, psep, NodeId { raw: k1.id }, &mut stack, &mut arena);
let pc: Ordering = cmp_byte_slices(&arena[..mid as usize], &arena[mid as usize..]);
if matches!(pc, Ordering::Greater) || (matches!(pc, Ordering::Equal) && k1.id < k0.id) {
ids[lo as usize] = NodeId { raw: k1.id };
ids[(lo + 1) as usize] = NodeId { raw: k0.id };
} else {
ids[lo as usize] = NodeId { raw: k0.id };
ids[(lo + 1) as usize] = NodeId { raw: k1.id };
}
} else {
arena.clear();
ties.clear();
buf_reserve(&mut ties, run);
let mut overflow: bool = false;
for r in 0..run {
let off: u64 = arena.len() as u64;
let nid: u32 = keys[(lo + r) as usize].id;
push_rel_path_fast(t, nodes, nb, psep, NodeId { raw: nid }, &mut stack, &mut arena);
let end: u64 = arena.len() as u64;
if end > tie_cap {
overflow = true;
break;
}
ties.push(TieSortKey { pfx: prefix8_be(&arena[off as usize..end as usize]), off, len: end - off, id: nid });
}
if overflow {
arena = Bytes::new();
ties = Vec::new();
sort_tie_run_pairwise(t, &keys, lo, hi, ids);
lo = hi;
continue;
}
let av = &arena[..];
sort_tie_keys(&mut ties, |a, b| {
let pc: Ordering = cmp_tie_tail(av, a, b);
if !matches!(pc, Ordering::Equal) {
pc
} else {
a.id.cmp(&b.id)
}
});
for r in 0..run {
ids[(lo + r) as usize] = NodeId { raw: ties[r as usize].id };
}
}
lo = hi;
}
return;
}
let cap_bytes: u64 = if n > 1048576 {
33554432
} else {
n * 24
};
let mut arena: Bytes = Bytes::with_capacity(cap_bytes as usize);
let mut ties: Vec<TieSortKey> = Vec::with_capacity(n as usize);
let nodes = &t.nodes[..];
let nb = &t.names.bytes[..];
let psep: u8 = dir_trail_sep(target_os() as u8);
let mut stack: [u32; 64] = [0u32; 64];
for i in 0..n {
let off: u64 = arena.len() as u64;
push_rel_path_fast(t, nodes, nb, psep, ids[i as usize], &mut stack, &mut arena);
let end: u64 = arena.len() as u64;
ties.push(TieSortKey { pfx: prefix8_be(&arena[off as usize..end as usize]), off, len: end - off, id: ids[i as usize].raw });
}
let av = &arena[..];
sort_tie_keys(&mut ties, |a, b| {
let pc: Ordering = cmp_tie_tail(av, a, b);
if !matches!(pc, Ordering::Equal) {
pc
} else {
a.id.cmp(&b.id)
}
});
for i in 0..n {
ids[i as usize] = NodeId { raw: ties[i as usize].id };
}
}

/// The `--paths-only` / `-0` rows in order, capped by `--top`: four bytes of node id per row
/// rather than a 44-byte `ReportRow` copy, which is most of what an unbounded listing cost.
pub fn collect_path_ids(t: &Tree, opts: ReportOpts, limit: Option<u64>) -> Vec<NodeId> {
if opt_zero(limit) {
return Vec::new();
}
if !t.is_dir(ROOT_ID) {
return if path_row_ok(t, ROOT_ID, opts, 0) {
vec![ROOT_ID]
} else {
Vec::new()
};
}
let mut ids: Vec<NodeId> = Vec::with_capacity(t.nodes.len());
let has_md: bool = matches!(opts.max_depth, Some(_));
for i in 1..t.nodes.len() as u64 {
let id: NodeId = NodeId { raw: i as u32 };
let nd: Node = t.nodes[i as usize];
if nd.flags.has(FLAG_DELETED) || !matches!(nd.flags.exclude(), ExcludeKind::None) {
continue;
}
let sz: u64 = if opts.apparent {
nd.asize
} else {
nd.dsize
};
if !size_ok(sz, opts) {
continue;
}
if has_md && !depth_ok(depth_of(t, id), opts.max_depth) {
continue;
}
ids.push(id);
}
sort_path_ids_ordered(t, &mut ids, opts.apparent, opts.sort);
ids.truncate(opt_min(limit, ids.len() as u64) as usize);
ids
}

pub fn render_paths(t: &Tree, opts: ReportOpts, out: &mut Bytes) {
let ids: Vec<NodeId> = collect_path_ids(t, opts, opts.top);
let sep: u8 = if opts.nul_delim {
0
} else {
10
};
for i in 0..ids.len() as u64 {
t.push_path_into(ids[i as usize], out);
rt::push_byte(out, sep);
}
}

/// `--paths-only` / `-0` written as each row is reached from the sorted ids: only one path is
/// ever assembled, so an unbounded listing never holds its own output.
pub fn render_paths_stream(t: &Tree, opts: ReportOpts, ob: &mut StdoutWriter) -> Result<(), IoError> {
let ids: Vec<NodeId> = collect_path_ids(t, opts, opts.top);
let sep: u8 = if opts.nul_delim {
0
} else {
10
};
let mut pfx: Bytes = Bytes::with_capacity(t.root_path.len() + 2);
t.push_root_raw_into(&mut pfx);
push_path_sep_if_needed(&mut pfx);
let pv = &pfx[..];
let nodes = &t.nodes[..];
let nb = &t.names.bytes[..];
let psep: u8 = dir_trail_sep(target_os() as u8);
let mut stack: [u32; 64] = [0u32; 64];
let mut batch: Bytes = Bytes::with_capacity(66048);
for i in 0..ids.len() as u64 {
let id: NodeId = ids[i as usize];
if id == ROOT_ID {
t.push_root_raw_into(&mut batch);
} else {
rt::push_bytes(&mut batch, pv);
push_rel_path_fast(t, nodes, nb, psep, id, &mut stack, &mut batch);
}
rt::push_byte(&mut batch, sep);
if batch.len() >= 65536 {
ob.write_bytes(&batch)?;
batch.clear();
}
}
if !batch.is_empty() {
ob.write_bytes(&batch)?;
};
Ok(())
}

pub fn render_json(t: &Tree, opts: ReportOpts, out: &mut Bytes) {
render_json_src::<Tree>(t, opts, out);
}

pub fn render_human_summary(rep: &SummaryReport, opts: ReportOpts, out: &mut Bytes) {
render_human_src::<SummaryReport>(rep, opts, out);
}

pub fn render_paths_summary(rep: &SummaryReport, opts: ReportOpts, out: &mut Bytes) {
render_paths_src::<SummaryReport>(rep, opts, out);
}

pub fn render_json_summary(rep: &SummaryReport, opts: ReportOpts, out: &mut Bytes) {
render_json_src::<SummaryReport>(rep, opts, out);
}

/// Full-subtree total and newest modification time returned by [[render_du_tree_ext]] so
/// multi-operand `-c` lines aggregate the whole forest even under `-S` or `-s`.
#[derive(Clone, Copy, Debug)]
pub struct DuTreeTotals {
pub total: u64,
pub max_mtime: Option<i64>,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct DuExtFrame {
pub(crate) id: NodeId,
pub(crate) next: u64,
pub(crate) depth: u64,
}

#[inline]
pub(crate) fn is_du_live_node(n: Node) -> bool {
!n.flags.has(FLAG_DELETED) && matches!(n.flags.exclude(), ExcludeKind::None)
}

#[inline]
pub(crate) fn is_du_inode_owner(t: &Tree, id: NodeId, n: Node) -> bool {
if !is_du_live_node(n) {
return false;
}
if matches!(n.flags.kind(), EntryKind::Dir) || !n.flags.has(FLAG_HARDLINK) {
return true;
}
t.hl.recs[n.aux as u64 as usize].first_node == id
}

pub(crate) fn push_du_metric(out: &mut Bytes, val: u64, opts: ReportOpts) {
if opts.inodes {
match opts.block {
BlockUnit::Human => push_du_human(out, val, opts.si),
_ => rt::bytes::bytes_::push_u64(out, val),
}
} else {
push_du_size(out, val, opts.block, opts.si);
}
}

pub(crate) fn push_du_ext_line(out: &mut Bytes, val: u64, mtime: i64, label: &[u8], opts: ReportOpts) {
push_du_metric(out, val, opts);
rt::push_byte(out, 9);
if opts.show_time {
push_du_time(out, mtime);
rt::push_byte(out, 9);
}
rt::push_bytes(out, label);
rt::push_byte(out, 10);
}

/// Best available `mtime` (seconds since epoch) for `id`: full signed `i64` `DirMeta.mtime` for
/// directories and single-file roots (kept in `dirs[0]`), `u32`-clamped seconds (1970..2106) in
/// `n.aux` for ordinary files, and a fallback `lstat`/`stat` for the canonical credited name of a
/// hardlinked file (whose `aux` stores its `HardlinkId`). Non-owner hardlink names return `.None`
/// to match GNU `du --time`.
pub(crate) fn node_du_mtime(t: &Tree, id: NodeId, n: Node, pbuf: &mut Bytes) -> Option<i64> {
if matches!(n.flags.kind(), EntryKind::Dir) {
return Some(t.dirs[n.aux as u64 as usize].mtime);
}
if id == ROOT_ID && !t.dirs.is_empty() {
return Some(t.dirs[0].mtime);
}
if n.flags.has(FLAG_HARDLINK) {
if t.hl.recs[n.aux as u64 as usize].first_node != id {
return None;
}
pbuf.clear();
t.push_path_into(id, pbuf);
return match lstat_via_parent_bytes_follow(pbuf, t.deref) {
Ok(st) => Some(rt::sys::stat_mtime(st).sec),
Err(_) => None,
};
}
Some(n.aux as i64)
}

/// `du`-compatible renderer supporting `-S`/`--separate-dirs`, `--inodes`, and `--time` (alone or
/// combined) in a single O(N) post-order traversal. Matches GNU `du 9.4`: `-S` excludes child
/// directories from each row's value and mtime, while `total` always reports the full subtree.
pub fn render_du_tree_ext(t: &Tree, opts: ReportOpts, with_total: bool, out: &mut Bytes) -> DuTreeTotals {
let mut pbuf: Bytes = Bytes::with_capacity(t.root_path.len() + 64);
if !t.is_dir(ROOT_ID) {
let rn: Node = t.nodes[0];
let live: bool = is_du_live_node(rn);
let val: u64 = if opts.inodes {
if live {
1
} else {
0
}
} else {
t.du_bytes(opts.apparent)
};
let mt: Option<i64> = if opts.show_time && live {
node_du_mtime(t, ROOT_ID, rn, &mut pbuf)
} else {
None
};
if size_ok(val, opts) {
pbuf.clear();
t.push_path_into(ROOT_ID, &mut pbuf);
push_du_ext_line(out, val, mt.unwrap_or(0), &pbuf, opts);
}
if with_total {
push_du_ext_line(out, val, mt.unwrap_or(0), b"total", opts);
}
return DuTreeTotals { total: val, max_mtime: mt };
}
if t.dirs.is_empty() || !is_du_live_node(t.nodes[0]) {
let mt: Option<i64> = if opts.show_time && !t.dirs.is_empty() {
Some(t.dirs[0].mtime)
} else {
None
};
if size_ok(0, opts) {
pbuf.clear();
t.push_path_into(ROOT_ID, &mut pbuf);
push_du_ext_line(out, 0, mt.unwrap_or(0), &pbuf, opts);
}
if with_total {
push_du_ext_line(out, 0, mt.unwrap_or(0), b"total", opts);
}
return DuTreeTotals { total: 0, max_mtime: mt };
}
let nd: u64 = t.dirs.len() as u64;
let mut sub_inodes: Vec<u64> = if opts.inodes {
vec![0; nd as usize]
} else {
Vec::new()
};
let mut sub_mt: Vec<i64> = if opts.show_time {
vec![0; nd as usize]
} else {
Vec::new()
};
let mut sub_has_mt: Vec<bool> = if opts.show_time {
vec![false; nd as usize]
} else {
Vec::new()
};
let mut frames: Vec<DuExtFrame> = vec![DuExtFrame { id: ROOT_ID, next: 0, depth: 0 }];
while !frames.is_empty() {
let fi: u64 = frames.len() as u64 - 1;
let cur: NodeId = frames[fi as usize].id;
let depth: u64 = frames[fi as usize].depth;
let ni: u64 = cur.raw as u64;
let di: u64 = t.nodes[ni as usize].aux as u64;
let dm: DirMeta = t.dirs[di as usize];
let cs: u64 = dm.child_start as u64;
let cl: u64 = dm.child_len as u64;
let next: u64 = frames[fi as usize].next;
if next < cl {
frames[fi as usize].next = next + 1;
let cid: NodeId = t.children[(cs + next) as usize];
let cn: Node = t.nodes[cid.raw as u64 as usize];
if is_du_live_node(cn) && matches!(cn.flags.kind(), EntryKind::Dir) {
frames.push(DuExtFrame { id: cid, next: 0, depth: depth + 1 });
}
continue;
}
let _ = match frames.pop().ok_or(NotFound {}) { Ok(v) => v, Err(NotFound {  }) => break, };
let mut own_val: u64 = if opts.inodes {
1
} else if opts.separate_dirs {
if opts.apparent {
dm.own_asize
} else {
dm.own_dsize
}
} else {
0
};
let mut tot_inodes: u64 = own_val;
let mut own_mt: i64 = dm.mtime;
let mut tot_mt: i64 = dm.mtime;
if opts.inodes || opts.separate_dirs || opts.show_time {
for i in cs..(cs + cl) {
let cid: NodeId = t.children[i as usize];
let cn: Node = t.nodes[cid.raw as u64 as usize];
if !is_du_live_node(cn) {
continue;
}
if matches!(cn.flags.kind(), EntryKind::Dir) {
let cdi: u64 = cn.aux as u64;
if opts.inodes {
tot_inodes = add_sat(tot_inodes, sub_inodes[cdi as usize]);
}
if opts.show_time && sub_has_mt[cdi as usize] && sub_mt[cdi as usize] > tot_mt {
tot_mt = sub_mt[cdi as usize];
}
} else {
if opts.inodes {
if is_du_inode_owner(t, cid, cn) {
own_val = add_sat(own_val, 1);
tot_inodes = add_sat(tot_inodes, 1);
}
} else if opts.separate_dirs {
own_val = add_sat(own_val, if opts.apparent {
cn.asize
} else {
cn.dsize
});
}
if opts.show_time {
if let Some(cmt) = node_du_mtime(t, cid, cn, &mut pbuf) {
if cmt > own_mt {
own_mt = cmt;
}
if cmt > tot_mt {
tot_mt = cmt;
}
}
}
}
}
}
if opts.inodes {
sub_inodes[di as usize] = tot_inodes;
}
if opts.show_time {
sub_mt[di as usize] = tot_mt;
sub_has_mt[di as usize] = true;
}
let emit: bool = if opts.summarize {
cur == ROOT_ID
} else {
cur == ROOT_ID || depth_ok(depth, opts.max_depth)
};
if !emit {
continue;
}
let n: Node = t.nodes[ni as usize];
let shown_val: u64 = if opts.inodes {
if opts.separate_dirs {
own_val
} else {
tot_inodes
}
} else if opts.separate_dirs {
own_val
} else if opts.apparent {
n.asize
} else {
n.dsize
};
if !size_ok(shown_val, opts) {
continue;
}
let shown_mt: i64 = if opts.show_time {
if opts.separate_dirs {
own_mt
} else {
tot_mt
}
} else {
0
};
pbuf.clear();
t.push_path_into(cur, &mut pbuf);
push_du_ext_line(out, shown_val, shown_mt, &pbuf, opts);
}
let tree_total: u64 = if opts.inodes {
sub_inodes[0]
} else {
t.du_bytes(opts.apparent)
};
let tree_mt: Option<i64> = if opts.show_time && sub_has_mt[0] {
Some(sub_mt[0])
} else {
None
};
if with_total {
push_du_ext_line(out, tree_total, tree_mt.unwrap_or(0), b"total", opts);
}
DuTreeTotals { total: tree_total, max_mtime: tree_mt }
}

pub fn render_forest_du_ext(f: &Forest, opts: ReportOpts, out: &mut Bytes) {
let mut grand: u64 = 0;
let mut has_mt: bool = false;
let mut grand_mt: i64 = 0;
for i in 0..f.trees.len() as u64 {
let r: DuTreeTotals = render_du_tree_ext(&f.trees[i as usize], opts, false, out);
grand = add_sat(grand, r.total);
if let Some(mt) = r.max_mtime {
if !has_mt || mt > grand_mt {
has_mt = true;
grand_mt = mt;
}
}
}
if opts.total {
push_du_ext_line(out, grand, if has_mt {
grand_mt
} else {
0
}, b"total", opts);
}
}
