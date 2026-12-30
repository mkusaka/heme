//! `apps/bdu/model.blood`.
use crate::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct NodeId {
pub raw: u32,
}
rt::shown_piece!(NodeId);
impl std::fmt::Display for NodeId {
fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
write!(f, "NodeId {{ raw: {} }}", self.raw)
}
}
impl rt::Hash for NodeId {
fn hash(&self) -> u64 {
(0xcbf2_9ce4_8422_2325u64 ^ rt::Hash::hash(&self.raw)).wrapping_mul(0x0000_0100_0000_01b3)
}
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct HardlinkId {
pub raw: u32,
}
rt::shown_piece!(HardlinkId);
impl std::fmt::Display for HardlinkId {
fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
write!(f, "HardlinkId {{ raw: {} }}", self.raw)
}
}
impl rt::Hash for HardlinkId {
fn hash(&self) -> u64 {
(0xcbf2_9ce4_8422_2325u64 ^ rt::Hash::hash(&self.raw)).wrapping_mul(0x0000_0100_0000_01b3)
}
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NameOff {
pub raw: u32,
}
rt::shown_piece!(NameOff);
impl std::fmt::Display for NameOff {
fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
write!(f, "NameOff {{ raw: {} }}", self.raw)
}
}

pub const ROOT_ID: NodeId = NodeId { raw: 0 };

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EntryKind {
File,
Dir,
Symlink,
Other,
}
rt::shown_piece!(EntryKind);
impl std::fmt::Display for EntryKind {
fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
match self {
EntryKind::File => f.write_str("EntryKind.File"),
EntryKind::Dir => f.write_str("EntryKind.Dir"),
EntryKind::Symlink => f.write_str("EntryKind.Symlink"),
EntryKind::Other => f.write_str("EntryKind.Other"),
}
}
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ExcludeKind {
None,
Pattern,
OtherFs,
KernFs,
Firmlink,
CacheTag,
Cycle,
}
rt::shown_piece!(ExcludeKind);
impl std::fmt::Display for ExcludeKind {
fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
match self {
ExcludeKind::None => f.write_str("ExcludeKind.None"),
ExcludeKind::Pattern => f.write_str("ExcludeKind.Pattern"),
ExcludeKind::OtherFs => f.write_str("ExcludeKind.OtherFs"),
ExcludeKind::KernFs => f.write_str("ExcludeKind.KernFs"),
ExcludeKind::Firmlink => f.write_str("ExcludeKind.Firmlink"),
ExcludeKind::CacheTag => f.write_str("ExcludeKind.CacheTag"),
ExcludeKind::Cycle => f.write_str("ExcludeKind.Cycle"),
}
}
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SortKey {
Size,
Apparent,
Name,
Count,
}
rt::shown_piece!(SortKey);
impl std::fmt::Display for SortKey {
fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
match self {
SortKey::Size => f.write_str("SortKey.Size"),
SortKey::Apparent => f.write_str("SortKey.Apparent"),
SortKey::Name => f.write_str("SortKey.Name"),
SortKey::Count => f.write_str("SortKey.Count"),
}
}
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SortOrder {
Desc,
Asc,
}
rt::shown_piece!(SortOrder);
impl std::fmt::Display for SortOrder {
fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
match self {
SortOrder::Desc => f.write_str("SortOrder.Desc"),
SortOrder::Asc => f.write_str("SortOrder.Asc"),
}
}
}

pub const SCAN_PENDING: u8 = 0;

pub const SCAN_SCANNING: u8 = 1;

pub const SCAN_DONE: u8 = 2;

pub const FLAG_READ_ERR: u16 = 0x0020;

pub const FLAG_HARDLINK: u16 = 0x0040;

pub const FLAG_DATALESS: u16 = 0x0100;

pub const FLAG_COMPRESSED: u16 = 0x0400;

pub const FLAG_DELETED: u16 = 0x1000;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ItemFlags {
pub bits: u16,
}
rt::shown_piece!(ItemFlags);
impl std::fmt::Display for ItemFlags {
fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
write!(f, "ItemFlags {{ bits: {} }}", self.bits)
}
}

pub fn pack_flags(kind: EntryKind, excl: ExcludeKind, extra: u16) -> ItemFlags {
let k: u16 = match kind {
EntryKind::File => 0,
EntryKind::Dir => 1,
EntryKind::Symlink => 2,
EntryKind::Other => 3,
};
let e: u16 = match excl {
ExcludeKind::None => 0,
ExcludeKind::Pattern => 1,
ExcludeKind::OtherFs => 2,
ExcludeKind::KernFs => 3,
ExcludeKind::Firmlink => 4,
ExcludeKind::CacheTag => 5,
ExcludeKind::Cycle => 6,
};
ItemFlags { bits: k | (e << 2u16) | (extra & 0xFFE0) }
}

impl ItemFlags {
#[inline]
pub fn kind(self) -> EntryKind {
let k: u16 = self.bits & 3;
if k == 0 {
EntryKind::File
} else if k == 1 {
EntryKind::Dir
} else if k == 2 {
EntryKind::Symlink
} else {
EntryKind::Other
}
}
}

impl ItemFlags {
#[inline]
pub fn exclude(self) -> ExcludeKind {
let e: u16 = (self.bits >> 2u16) & 7;
if e == 0 {
ExcludeKind::None
} else if e == 1 {
ExcludeKind::Pattern
} else if e == 2 {
ExcludeKind::OtherFs
} else if e == 3 {
ExcludeKind::KernFs
} else if e == 4 {
ExcludeKind::Firmlink
} else if e == 5 {
ExcludeKind::CacheTag
} else if e == 6 {
ExcludeKind::Cycle
} else {
ExcludeKind::None
}
}
}

impl ItemFlags {
#[inline]
pub fn has(self, bit: u16) -> bool {
(self.bits & bit) != 0
}
}

impl ItemFlags {
#[inline]
pub fn with(self, bit: u16) -> ItemFlags {
ItemFlags { bits: self.bits | bit }
}
}

#[derive(Clone, Copy, Debug)]
pub struct Node {
pub dsize: u64,
pub asize: u64,
pub parent: NodeId,
pub aux: u32,
pub name_off: NameOff,
pub name_len: u16,
pub flags: ItemFlags,
}

#[derive(Clone, Copy, Debug)]
pub struct DirMeta {
pub node: NodeId,
pub child_start: u32,
pub child_len: u32,
pub hl_stamp: u32,
pub items: u64,
pub mtime: i64,
pub own_dsize: u64,
pub own_asize: u64,
pub dev_idx: u32,
pub scan_state: u8,
pub ino: u64,
}

#[derive(Debug)]
pub struct ScanErrDiag {
pub path: Str,
pub code: i32,
}

#[derive(Debug)]
pub struct NameSlab {
pub bytes: Bytes,
}

impl NameSlab {
pub fn new() -> NameSlab {
NameSlab { bytes: Bytes::with_capacity(4096) }
}
}

impl NameSlab {
#[inline]
pub fn empty() -> NameSlab {
NameSlab { bytes: Bytes::new() }
}
}

impl NameSlab {
pub fn push_bytes(&mut self, raw: &[u8]) -> (NameOff, u16) {
let off: u32 = self.bytes.len() as u64 as u32;
let take: u64 = if raw.len() <= 65535 {
raw.len() as u64
} else if rt::bytes::is_valid_utf8(raw) {
clamp_utf8_prefix(raw, 65535)
} else {
65535
};
rt::push_bytes(&mut self.bytes, &raw[..take as usize]);
(NameOff { raw: off }, take as u16)
}
}

impl NameSlab {
pub fn push_str(&mut self, s: &str) -> (NameOff, u16) {
let off: u32 = self.bytes.len() as u64 as u32;
let take: u64 = if s.len() <= 65535 {
s.len() as u64
} else {
rt::text::floor_char_boundary(s, 65535)
};
rt::push_bytes(&mut self.bytes, (&s[..take as usize]).as_bytes());
(NameOff { raw: off }, take as u16)
}
}

impl NameSlab {
pub fn get(&self, off: NameOff, len: u16) -> Str {
let from: u64 = off.raw as u64;
bytes_to_str_lossy(&self.bytes, from, from + len as u64)
}
}

#[inline]
pub fn prefix8_be(s: &[u8]) -> u64 {
let n: u64 = s.len() as u64;
if n >= 8 {
return load_u64_be(s, 0);
}
let mut w: u64 = 0;
let mut i: u64 = 0;
while i < n {
w = w | ((s[i as usize] as u64) << ((7 - i) * 8));
i += 1;
}
w
}

#[inline]
pub fn cmp_byte_slices(a: &[u8], b: &[u8]) -> Ordering {
let common: u64 = if a.len() < b.len() {
a.len() as u64
} else {
b.len() as u64
};
let mut i: u64 = 0;
while i + 8 <= common {
let wa: u64 = load_u64_be(a, i);
let wb: u64 = load_u64_be(b, i);
if wa != wb {
return if wa < wb {
Ordering::Less
} else {
Ordering::Greater
};
}
i += 8;
}
while i < common {
if a[i as usize] != b[i as usize] {
return if a[i as usize] < b[i as usize] {
Ordering::Less
} else {
Ordering::Greater
};
}
i += 1;
}
(a.len() as u64).cmp(&(b.len() as u64))
}

impl NameSlab {
#[inline]
pub fn cmp_at(&self, a_off: NameOff, a_len: u16, b_off: NameOff, b_len: u16) -> Ordering {
if a_off.raw == b_off.raw && a_len == b_len {
return Ordering::Equal;
}
let ao: u64 = a_off.raw as u64;
let bo: u64 = b_off.raw as u64;
cmp_byte_slices(&self.bytes[ao as usize..(ao + a_len as u64) as usize], &self.bytes[bo as usize..(bo + b_len as u64) as usize])
}
}

impl NameSlab {
pub fn push_into(&self, off: NameOff, len: u16, out: &mut Bytes) {
{
let from: u64 = off.raw as u64;
rt::push_bytes(out, &self.bytes[from as usize..(from + len as u64) as usize]);
}
}
}

impl NameSlab {
pub fn push_json_raw_into(&self, off: NameOff, len: u16, out: &mut Bytes) {
{
let from: u64 = off.raw as u64;
push_json_raw_bytes(out, &self.bytes[from as usize..(from + len as u64) as usize]);
}
}
}

impl NameSlab {
pub fn contains_ci_at(&self, off: NameOff, len: u16, needle: &str) -> bool {
if needle.is_empty() {
return true;
}
let hlen: u64 = len as u64;
if needle.len() as u64 > hlen {
return false;
}
{
let raw = &self.bytes[..];
let base: u64 = off.raw as u64;
for i in 0..(hlen - needle.len() as u64 + 1) {
let ok: bool = 'find_5: { for j in 0..needle.len() as u64 {
if raw[(base + i + j) as usize].to_ascii_lowercase() != needle.as_bytes()[j as usize].to_ascii_lowercase() {
break 'find_5 false;
}
}
true
 };
if ok {
return true;
}
}
false
}
}
}

pub fn clamp_mtime_u32(mtime: i64) -> u32 {
if mtime <= 0 {
0
} else if mtime as u64 > 0xFFFF_FFFF {
0xFFFF_FFFF
} else {
mtime as u32
}
}

#[derive(Debug)]
pub struct Tree {
pub root_path: Str,
pub root_raw: Bytes,
pub follow_root: bool,
pub root_ino: u64,
pub nodes: Vec<Node>,
pub children: Vec<NodeId>,
pub dirs: Vec<DirMeta>,
pub names: NameSlab,
pub diag_errors: Vec<ScanErrDiag>,
pub devs: Vec<u64>,
pub dev_index: Map<u64, u32>,
pub hl: HardlinkTable,
pub hl_epoch: u32,
pub count_links: bool,
/// The scan followed symlinks, so a file's identity is `(dev, ino)` even when `nlink == 1`.
pub deref: bool,
/// Multi-operand scans record every non-directory entry's identity, so a later operand can be
/// deduplicated against what an earlier one already paid for (GNU `du`'s one-inode-one-count).
pub track_inodes: bool,
pub inodes: Vec<TrackedInode>,
pub file_count: u64,
pub symlink_count: u64,
pub dir_count: u64,
pub error_count: u64,
pub excluded_count: u64,
}

impl Tree {
pub fn new(root_path: &str, root_name: &str, root_dev: u64, own_dsize: u64, own_asize: u64, mtime: i64) -> Tree {
let mut names: NameSlab = NameSlab::new();
let (name_off, name_len) = names.push_str(root_name);
let mut nodes: Vec<Node> = Vec::with_capacity(256);
nodes.push(Node { dsize: own_dsize, asize: own_asize, parent: ROOT_ID, aux: 0, name_off, name_len, flags: pack_flags(EntryKind::Dir, ExcludeKind::None, 0) });
let mut dirs: Vec<DirMeta> = Vec::with_capacity(64);
dirs.push(DirMeta { node: ROOT_ID, child_start: 0, child_len: 0, hl_stamp: 0, items: 0, mtime, own_dsize, own_asize, dev_idx: 0, scan_state: SCAN_PENDING, ino: 0 });
Tree { root_path: rt::owned(&root_path), root_raw: Bytes::new(), follow_root: false, nodes, children: Vec::with_capacity(256), dirs, names, diag_errors: Vec::new(), devs: vec![root_dev], hl: HardlinkTable::new(), hl_epoch: 0, file_count: 0, symlink_count: 0, dir_count: 1, error_count: 0, excluded_count: 0, root_ino: 0, dev_index: rt::Map::new(), count_links: false, deref: false, track_inodes: false, inodes: Vec::new() }
}
}

impl Tree {
/// Replaces the root node's name with the exact bytes the filesystem returned, and keeps them as
/// `root_raw`, so `-o` and `--json` name a non-UTF-8 root by its bytes instead of a lossy U+FFFD
/// rendering. `root_path` stays the UTF-8 rendering every `str` layer reads.
pub fn set_root_raw(&mut self, raw: &[u8]) {
if raw.is_empty() {
return;
}
let mut bytes: Bytes = Bytes::with_capacity(raw.len());
rt::push_bytes(&mut bytes, raw);
self.root_raw = bytes;
let (off, len) = self.names.push_bytes(raw);
self.nodes[0].name_off = off;
self.nodes[0].name_len = len;
}
}

impl Tree {
/// Interns a filesystem device id into `t.devs` and returns its 32-bit arena index.
/// Scans linearly up to 16 distinct devices to avoid allocating for typical single-filesystem
/// scans, then promotes into `t.dev_index` for O(1) amortized lookups.
pub fn intern_dev(&mut self, dev: u64) -> u32 {
if self.dev_index.is_empty() {
for i in 0..self.devs.len() as u64 {
if self.devs[i as usize] == dev {
return i as u32;
}
}
if self.devs.len() < 16 {
let idx: u32 = self.devs.len() as u64 as u32;
self.devs.push(dev);
return idx;
}
for i in 0..self.devs.len() as u64 {
{ let k = self.devs[i as usize]; self.dev_index.insert(k, i as u32) };
}
} else if let Some(idx) = self.dev_index.get_cloned(&dev) {
return idx;
}
let idx: u32 = self.devs.len() as u64 as u32;
self.devs.push(dev);
self.dev_index.insert(dev, idx);
idx
}
}

impl Tree {
pub fn name_of(&self, id: NodeId) -> Str {
let n: Node = self.nodes[id.raw as u64 as usize];
self.names.get(n.name_off, n.name_len)
}
}

impl Tree {
pub fn push_root_raw_into(&self, out: &mut Bytes) {
if !self.root_raw.is_empty() {
rt::push_bytes(out, &self.root_raw);
} else {
rt::push_bytes(out, self.root_path.as_bytes());
}
}
}

impl Tree {
pub fn push_raw_leaf_into(&self, id: NodeId, out: &mut Bytes) {
self.push_name_into(id, out);
}
}

impl Tree {
pub fn push_name_into(&self, id: NodeId, out: &mut Bytes) {
let n: Node = self.nodes[id.raw as u64 as usize];
self.names.push_into(n.name_off, n.name_len, out);
}
}

impl Tree {
#[inline]
pub fn kind_of(&self, id: NodeId) -> EntryKind {
self.nodes[id.raw as u64 as usize].flags.kind()
}
}

impl Tree {
#[inline]
pub fn is_dir(&self, id: NodeId) -> bool {
matches!(self.kind_of(id), EntryKind::Dir)
}
}

impl Tree {
#[inline]
pub fn is_deleted(&self, id: NodeId) -> bool {
self.nodes[id.raw as u64 as usize].flags.has(FLAG_DELETED)
}
}

impl Tree {
#[inline]
pub fn items_of(&self, id: NodeId) -> u64 {
if self.is_dir(id) {
self.dirs[self.nodes[id.raw as u64 as usize].aux as u64 as usize].items
} else {
1
}
}
}

impl Tree {
#[inline]
pub fn bytes_of(&self, id: NodeId, apparent: bool) -> u64 {
let n: Node = self.nodes[id.raw as u64 as usize];
if apparent {
n.asize
} else {
n.dsize
}
}
}

impl Tree {
pub fn single_child_dir(&self, id: NodeId) -> Option<NodeId> {
if !self.is_dir(id) {
return None;
}
let dm: DirMeta = self.dirs[self.nodes[id.raw as u64 as usize].aux as u64 as usize];
let cs: u64 = dm.child_start as u64;
let mut only_dir: Option<NodeId> = None;
for i in cs..(cs + dm.child_len as u64) {
let cid: NodeId = self.children[i as usize];
let cn: Node = self.nodes[cid.raw as u64 as usize];
if cn.flags.has(FLAG_DELETED) || !matches!(cn.flags.exclude(), ExcludeKind::None) {
continue;
}
if !matches!(cn.flags.kind(), EntryKind::Dir) || matches!(only_dir, Some(_)) {
return None;
}
only_dir = Some(cid);
}
only_dir
}
}

impl Tree {
/// Root-to-`id` path. Ancestors up to 64 deep collect in a 256 B stack array (no heap); only deeper
/// chains spill the remaining ancestors into a `Vec`.
pub fn push_path_into(&self, id: NodeId, out: &mut Bytes) {
self.push_root_raw_into(out);
if id == ROOT_ID {
return;
}
push_path_sep_if_needed(out, rt::path::host_flavor());
self.push_rel_path_into(id, out);
}
}

impl Tree {
/// Relative path below `ROOT_ID` without the shared root prefix (for deterministic tie-breaks).
pub fn push_rel_path_into(&self, id: NodeId, out: &mut Bytes) {
if id == ROOT_ID {
return;
}
let leaf_n: Node = self.nodes[id.raw as u64 as usize];
if leaf_n.parent == ROOT_ID {
self.names.push_into(leaf_n.name_off, leaf_n.name_len, out);
return;
}
let mut stack: [u32; 64] = [0u32; 64];
let mut depth: u64 = 0;
let mut cur: NodeId = id;
while cur != ROOT_ID && depth < 64 {
stack[depth as usize] = cur.raw;
depth += 1;
cur = self.nodes[cur.raw as u64 as usize].parent;
}
let sep: u8 = dir_trail_sep(target_os() as u8);
let mut first: bool = true;
if cur != ROOT_ID {
let mut overflow: Vec<NodeId> = Vec::new();
while cur != ROOT_ID {
overflow.push(cur);
cur = self.nodes[cur.raw as u64 as usize].parent;
}
bytes_reserve(out, (64 + overflow.len() as u64) * 16);
let mut k: u64 = overflow.len() as u64;
while k > 0 {
k -= 1;
if !first {
rt::push_byte(out, sep);
}
first = false;
self.push_name_into(overflow[k as usize], out);
}
} else {
bytes_reserve(out, depth * 16);
}
let mut k: u64 = depth;
while k > 0 {
k -= 1;
if !first {
rt::push_byte(out, sep);
}
first = false;
self.push_name_into(NodeId { raw: stack[k as usize] }, out);
}
}
}

impl Tree {
pub fn path_of(&self, id: NodeId) -> Str {
if id == ROOT_ID {
return self.root_path.clone();
}
let mut out: Bytes = Bytes::with_capacity(self.root_path.len() + 64);
self.push_path_into(id, &mut out);
bytes_to_str_lossy(&out, 0, out.len() as u64)
}
}

pub(crate) fn cmp_nodes_inner(t: &Tree, a: NodeId, b: NodeId, key: SortKey, order: SortOrder, dirs_first: bool) -> Ordering {
let ai: u64 = a.raw as u64;
let bi: u64 = b.raw as u64;
let na: Node = t.nodes[ai as usize];
let nb: Node = t.nodes[bi as usize];
if dirs_first {
let ad: bool = matches!(na.flags.kind(), EntryKind::Dir);
let bd: bool = matches!(nb.flags.kind(), EntryKind::Dir);
if ad != bd {
return if ad {
Ordering::Less
} else {
Ordering::Greater
};
}
}
let asc: bool = matches!(order, SortOrder::Asc);
let primary: Ordering = match key {
SortKey::Size => if asc {
na.dsize.cmp(&nb.dsize)
} else {
nb.dsize.cmp(&na.dsize)
},
SortKey::Apparent => if asc {
na.asize.cmp(&nb.asize)
} else {
nb.asize.cmp(&na.asize)
},
SortKey::Count => if asc {
t.items_of(a).cmp(&t.items_of(b))
} else {
t.items_of(b).cmp(&t.items_of(a))
},
SortKey::Name => if asc {
t.names.cmp_at(na.name_off, na.name_len, nb.name_off, nb.name_len)
} else {
t.names.cmp_at(nb.name_off, nb.name_len, na.name_off, na.name_len)
},
};
if !matches!(primary, Ordering::Equal) {
return primary;
}
let nc: Ordering = t.names.cmp_at(na.name_off, na.name_len, nb.name_off, nb.name_len);
if !matches!(nc, Ordering::Equal) {
return nc;
}
ai.cmp(&bi)
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct NodeSortKey {
pub(crate) pri: u64,
pub(crate) pfx: u64,
pub(crate) id: NodeId,
}

pub(crate) fn sort_node_key_runs(t: &Tree, ks: &mut Vec<NodeSortKey>, key: SortKey, order: SortOrder) {
let n: u64 = ks.len() as u64;
let asc: bool = matches!(order, SortOrder::Asc);
let mut lo: u64 = 0;
while lo < n {
let p0: u64 = ks[lo as usize].pri;
let mut hi: u64 = lo + 1;
while hi < n && ks[hi as usize].pri == p0 {
hi += 1;
}
let rlen: u64 = hi - lo;
if rlen > 1 {
if rlen >= 64 && !matches!(key, SortKey::Name) {
{
let sl = &mut ks[lo as usize..hi as usize];
rt::sure(rt::slice::sort_by_key(sl, |&k| -> Result<_, std::convert::Infallible> { Ok(k.pfx) }));
}
let mut ql: u64 = lo;
while ql < hi {
let f0: u64 = ks[ql as usize].pfx;
let mut qh: u64 = ql + 1;
while qh < hi && ks[qh as usize].pfx == f0 {
qh += 1;
}
if qh - ql > 1 {
let sl = &mut ks[ql as usize..qh as usize];
rt::sure(rt::slice::sort_unstable_by(sl, |&a, &b| -> Result<_, std::convert::Infallible> { Ok(cmp_nodes_inner(t, a.id, b.id, key, order, false)) }));
}
ql = qh;
}
} else {
let sl = &mut ks[lo as usize..hi as usize];
rt::sure(rt::slice::sort_unstable_by(sl, |&a, &b| -> Result<_, std::convert::Infallible> {
if a.pfx != b.pfx {
return Ok(if (a.pfx < b.pfx) != (matches!(key, SortKey::Name) && !asc) {
Ordering::Less
} else {
Ordering::Greater
});
}
Ok(cmp_nodes_inner(t, a.id, b.id, key, order, false))
}));
}
}
lo = hi;
}
}

impl Tree {
pub fn sort_ids(&self, ids: &mut Vec<NodeId>, key: SortKey, order: SortOrder, dirs_first: bool) {
let n: u64 = ids.len() as u64;
if n < 2 {
return;
}
if n >= 64 && !dirs_first {
let asc: bool = matches!(order, SortOrder::Asc);
let nb = &self.names.bytes[..];
let mut ks: Vec<NodeSortKey> = Vec::with_capacity(n as usize);
for i in 0..n {
let id: NodeId = ids[i as usize];
let nd: Node = self.nodes[id.raw as u64 as usize];
let no: u64 = nd.name_off.raw as u64;
let pfx: u64 = prefix8_be(&nb[no as usize..(no + nd.name_len as u64) as usize]);
let raw_p: u64 = match key {
SortKey::Size => nd.dsize,
SortKey::Apparent => nd.asize,
SortKey::Count => self.items_of(id),
SortKey::Name => pfx,
};
let pri: u64 = if asc {
raw_p
} else {
u64::MAX - raw_p
};
ks.push(NodeSortKey { pri, pfx, id });
}
rt::sure(rt::vec_::sort_by_key(&mut ks, |&k| -> Result<_, std::convert::Infallible> { Ok(k.pri) }));
sort_node_key_runs(self, &mut ks, key, order);
for i in 0..n {
ids[i as usize] = ks[i as usize].id;
}
return;
}
rt::sure(rt::vec_::sort_unstable_by(ids, |&a, &b| -> Result<_, std::convert::Infallible> { Ok(cmp_nodes_inner(self, a, b, key, order, dirs_first)) }));
}
}
