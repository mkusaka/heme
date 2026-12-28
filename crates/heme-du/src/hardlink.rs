//! `apps/bdu/hardlink.blood`.
use crate::*;

pub const LINK_END: u32 = 0;

#[derive(Clone, Copy, Debug)]
pub struct HlBucket {
pub ino: u64,
pub dev_idx: u32,
pub used: bool,
pub rec: u32,
}

#[derive(Clone, Copy, Debug)]
pub struct HlLink {
pub node: NodeId,
pub next: u32,
}

#[derive(Clone, Copy, Debug)]
pub struct DirAccum {
pub dsize: u64,
pub asize: u64,
pub items: u64,
}

#[derive(Clone, Copy, Debug)]
pub struct HardlinkRec {
pub ino: u64,
pub dev_idx: u32,
pub nlink: u32,
pub seen: u32,
pub first_node: NodeId,
pub extra_head: u32,
pub dsize: u64,
pub asize: u64,
/// Where this inode's bytes are currently charged in the directory tree: the LCA of all its
/// names once finalized, or the credited name's parent before that. `charged` distinguishes
/// an unset value from a real charge at the root.
pub charged_dir: NodeId,
pub charged: bool,
}

#[derive(Debug)]
pub struct HardlinkTable {
pub buckets: Vec<HlBucket>,
pub recs: Vec<HardlinkRec>,
pub links: Vec<HlLink>,
}

impl HardlinkTable {
pub fn new() -> HardlinkTable {
HardlinkTable { buckets: Vec::new(), recs: Vec::new(), links: Vec::new() }
}
}

/// Whether a non-directory entry participates in hardlink deduplication (`!count_links`, non-zero
/// inode, and either multiple links or `-L` symlink dereferencing).
#[inline]
pub(crate) fn should_dedupe_hardlink(count_links: bool, deref: bool, nlink: u32, ino: u64) -> bool {
!count_links && ino != 0 && (nlink > 1 || deref)
}

pub fn mix_dev_ino(dev: u64, ino: u64) -> u64 {
let mut x: u64 = ino ^ dev.wrapping_mul(0x9E37_79B9_7F4A_7C15);
x = (x ^ (x >> 30u64)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
x = (x ^ (x >> 27u64)).wrapping_mul(0x94D0_49BB_1331_11EB);
x ^ (x >> 31u64)
}

impl HardlinkTable {
pub(crate) fn grow(&mut self) {
let new_cap: u64 = if self.buckets.is_empty() {
64
} else {
self.buckets.len() as u64 * 2
};
// SAFETY: `HlBucket` has only numbers and `bool`s, and all of them are zero.
let mut nb: Vec<HlBucket> = unsafe { rt::zeroed(HlBucket { ino: 0, dev_idx: 0, used: false, rec: 0 }, new_cap as usize) };
let mask: u64 = new_cap - 1;
for i in 0..self.buckets.len() as u64 {
let b: HlBucket = self.buckets[i as usize];
if !b.used {
continue;
}
let mut slot: u64 = mix_dev_ino(b.dev_idx as u64, b.ino) & mask;
while nb[slot as usize].used {
slot = (slot + 1) & mask;
}
nb[slot as usize] = b;
}
self.buckets = nb;
}
}

impl HardlinkTable {
pub fn get_or_insert(&mut self, dev_idx: u32, ino: u64, nlink: u32, dsize: u64, asize: u64) -> HardlinkId {
if self.buckets.is_empty() || (self.recs.len() as u64 + 1) * 10 >= self.buckets.len() as u64 * 7 {
self.grow();
}
let mask: u64 = self.buckets.len() as u64 - 1;
let mut slot: u64 = mix_dev_ino(dev_idx as u64, ino) & mask;
loop {
let b: HlBucket = self.buckets[slot as usize];
if !b.used {
let id: u32 = self.recs.len() as u64 as u32;
self.recs.push(HardlinkRec { ino, dev_idx, nlink, seen: 0, first_node: ROOT_ID, extra_head: LINK_END, dsize, asize, charged_dir: ROOT_ID, charged: false });
self.buckets[slot as usize] = HlBucket { ino, dev_idx, used: true, rec: id };
return HardlinkId { raw: id };
}
if b.ino == ino && b.dev_idx == dev_idx {
return HardlinkId { raw: b.rec };
}
slot = (slot + 1) & mask;
}
}
}

/// Credits the inode to `node` only when this is its first occurrence in the walk; every later
/// link is remembered (for delete hand-off) but contributes 0 bytes to any folder.
pub fn credit_hardlink_batched(t: &mut Tree, rec_id: HardlinkId, node: NodeId, parent_dir: NodeId) -> bool {
let _ = parent_dir;
let ri: u64 = rec_id.raw as u64;
let seen: u32 = t.hl.recs[ri as usize].seen;
if seen == 0 {
t.hl.recs[ri as usize].seen = 1;
t.hl.recs[ri as usize].first_node = node;
return true;
}
let first_idx: u64 = t.hl.recs[ri as usize].first_node.raw as u64;
t.nodes[first_idx as usize].flags = t.nodes[first_idx as usize].flags.with(FLAG_HARDLINK);
t.nodes[first_idx as usize].aux = rec_id.raw;
t.nodes[node.raw as u64 as usize].flags = t.nodes[node.raw as u64 as usize].flags.with(FLAG_HARDLINK);
t.nodes[node.raw as u64 as usize].aux = rec_id.raw;
t.hl.recs[ri as usize].seen = seen + 1;
let prev_head: u32 = t.hl.recs[ri as usize].extra_head;
t.hl.links.push(HlLink { node, next: prev_head });
t.hl.recs[ri as usize].extra_head = t.hl.links.len() as u64 as u32;
false
}

pub(crate) fn add_ancestor_sizes(t: &mut Tree, start_dir: NodeId, dsize: u64, asize: u64) {
let mut cur: NodeId = start_dir;
loop {
let ni: u64 = cur.raw as u64;
t.nodes[ni as usize].dsize = add_sat(t.nodes[ni as usize].dsize, dsize);
t.nodes[ni as usize].asize = add_sat(t.nodes[ni as usize].asize, asize);
if cur == ROOT_ID {
break;
}
cur = t.nodes[ni as usize].parent;
}
}

pub(crate) fn sub_ancestor_sizes(t: &mut Tree, start_dir: NodeId, dsize: u64, asize: u64) {
let mut cur: NodeId = start_dir;
loop {
let ni: u64 = cur.raw as u64;
t.nodes[ni as usize].dsize = sub_sat(t.nodes[ni as usize].dsize, dsize);
t.nodes[ni as usize].asize = sub_sat(t.nodes[ni as usize].asize, asize);
if cur == ROOT_ID {
break;
}
cur = t.nodes[ni as usize].parent;
}
}

/// One depth-first walk frame: the directory still being visited and the next child to enter.
#[derive(Clone, Copy, Debug)]
pub(crate) struct RankFrame {
pub(crate) id: NodeId,
pub(crate) next: u64,
}

impl Tree {
/// Every node's position in a deterministic pre-order traversal: the root first, then each
/// directory's entries in readdir order, descending into a directory before its next sibling.
/// That is exactly GNU `du`'s counting order, so the canonical hardlink name is the one a serial
/// walk would reach first, never whichever worker happened to insert the inode first.
pub(crate) fn traversal_ranks(&self) -> Vec<u64> {
let mut ranks: Vec<u64> = vec![0; self.nodes.len()];
ranks[0] = 0;
let mut next: u64 = 1;
let mut stack: Vec<RankFrame> = vec![RankFrame { id: ROOT_ID, next: 0 }];
while !stack.is_empty() {
let fi: u64 = stack.len() as u64 - 1;
let cur: NodeId = stack[fi as usize].id;
let step: u64 = stack[fi as usize].next;
if self.is_dir(cur) {
let dm: DirMeta = self.dirs[self.nodes[cur.raw as u64 as usize].aux as u64 as usize];
if step < dm.child_len as u64 {
stack[fi as usize] = RankFrame { id: cur, next: step + 1 };
let cid: NodeId = self.children[(dm.child_start as u64 + step) as usize];
ranks[cid.raw as u64 as usize] = next;
next += 1;
if self.is_dir(cid) {
stack.push(RankFrame { id: cid, next: 0 });
}
continue;
}
}
let _ = match stack.pop().ok_or(NotFound {}) { Ok(v) => v, Err(NotFound {  }) => break, };
}
ranks
}
}

impl Tree {
/// The lowest common ancestor of two directory nodes, by walking each name's parent chain.
pub(crate) fn lca_dir(&self, a: NodeId, b: NodeId) -> NodeId {
if a == b {
return a;
}
let mut da: u64 = 0;
let mut ca: NodeId = a;
while ca != ROOT_ID {
ca = self.nodes[ca.raw as u64 as usize].parent;
da += 1;
}
let mut db: u64 = 0;
let mut cb: NodeId = b;
while cb != ROOT_ID {
cb = self.nodes[cb.raw as u64 as usize].parent;
db += 1;
}
ca = a;
cb = b;
while da > db {
ca = self.nodes[ca.raw as u64 as usize].parent;
da -= 1;
}
while db > da {
cb = self.nodes[cb.raw as u64 as usize].parent;
db -= 1;
}
while ca != cb {
ca = self.nodes[ca.raw as u64 as usize].parent;
cb = self.nodes[cb.raw as u64 as usize].parent;
}
ca
}
}

impl Tree {
/// The lowest common ancestor of every live name of hardlink record `r`, or `None` when none is
/// live. Charging the shared bytes here (the directory that contains all the names) is what
/// `ncdu` shows and never credits one arbitrarily chosen sibling subtree.
pub fn hardlink_name_lca(&self, r: u64) -> Option<NodeId> {
let rec: HardlinkRec = self.hl.recs[r as usize];
let mut found: bool = false;
let mut lca: NodeId = ROOT_ID;
if rec.first_node != ROOT_ID && !self.is_deleted(rec.first_node) {
lca = self.nodes[rec.first_node.raw as u64 as usize].parent;
found = true;
}
let mut cur: u32 = rec.extra_head;
while cur != LINK_END {
let l: HlLink = self.hl.links[(cur - 1) as u64 as usize];
cur = l.next;
if self.is_deleted(l.node) {
continue;
}
if !found {
lca = self.nodes[l.node.raw as u64 as usize].parent;
found = true;
} else {
lca = self.lca_dir(lca, self.nodes[l.node.raw as u64 as usize].parent);
}
}
if found {
Some(lca)
} else {
None
}
}
}

impl Tree {
/// Picks each inode's canonical owner by traversal order (the first name a serial walk meets,
/// independent of which parallel worker saw it first), moves the credit when the walk's credited
/// node is a later name, and zeroes every non-owner occurrence's own bytes.
pub fn finalize_hardlinks(&mut self) {
if self.hl.recs.is_empty() || self.hl.links.is_empty() {
return;
}
let ranks: Vec<u64> = self.traversal_ranks();
for r in 0..self.hl.recs.len() as u64 {
let rec: HardlinkRec = self.hl.recs[r as usize];
if rec.seen == 0 {
continue;
}
// One occurrence already owns its bytes: only competing links need a tie-break.
if rec.seen == 1 {
continue;
}
let owner: NodeId = rec.first_node;
if self.is_deleted(owner) {
continue;
}
let mut best: NodeId = owner;
let mut best_rank: u64 = ranks[owner.raw as u64 as usize];
let mut cur_link: u32 = rec.extra_head;
while cur_link != LINK_END {
let l: HlLink = self.hl.links[(cur_link - 1) as u64 as usize];
cur_link = l.next;
if self.is_deleted(l.node) {
continue;
}
if ranks[l.node.raw as u64 as usize] < best_rank {
best = l.node;
best_rank = ranks[l.node.raw as u64 as usize];
}
}
// Shared bytes belong to the LCA of every name (ncdu's attribution), never to the
// subtree of whichever sibling the walk happened to reach first. A directory whose link
// is inside a child but whose names also live in sibling children keeps only its own
// block, so `d/f` plus `d/a*/link` and `d/s*/link` both leave every child at its own
// 4096-byte block and charge the inode once at `d`.
let old_charge: NodeId = if rec.charged {
rec.charged_dir
} else {
self.nodes[rec.first_node.raw as u64 as usize].parent
};
if let Some(lca) = self.hardlink_name_lca(r) {
if old_charge != lca {
sub_ancestor_sizes(self, old_charge, rec.dsize, rec.asize);
add_ancestor_sizes(self, lca, rec.dsize, rec.asize);
}
self.hl.recs[r as usize].charged = true;
self.hl.recs[r as usize].charged_dir = lca;
}
if best != owner {
// The displaced credited name must stay in the link chain: interactive delete of the
// new owner hands the credit to the next live name, and that name may be this very
// node (it was the scan-order credited one before the tie-break).
let prev_head: u32 = self.hl.recs[r as usize].extra_head;
self.hl.links.push(HlLink { node: owner, next: prev_head });
self.hl.recs[r as usize].extra_head = self.hl.links.len() as u64 as u32;
self.hl.recs[r as usize].first_node = best;
}
self.nodes[best.raw as u64 as usize].dsize = rec.dsize;
self.nodes[best.raw as u64 as usize].asize = rec.asize;
let first_idx: u64 = rec.first_node.raw as u64;
if first_idx != best.raw as u64 {
self.nodes[first_idx as usize].dsize = 0;
self.nodes[first_idx as usize].asize = 0;
}
let mut cl2: u32 = self.hl.recs[r as usize].extra_head;
while cl2 != LINK_END {
let l: HlLink = self.hl.links[(cl2 - 1) as u64 as usize];
cl2 = l.next;
if l.node != best {
self.nodes[l.node.raw as u64 as usize].dsize = 0;
self.nodes[l.node.raw as u64 as usize].asize = 0;
}
}
}
}
}

pub(crate) fn sub_sat(a: u64, b: u64) -> u64 {
if a >= b {
a - b
} else {
0
}
}

/// Subtracts `dsize`/`asize` from every ancestor of `start_dir` (inclusive). Used by delete to
/// undo exactly the bytes a leaf had contributed.
pub(crate) fn sub_ancestors(t: &mut Tree, start_dir: NodeId, dsize: u64, asize: u64) {
let mut cur: NodeId = start_dir;
loop {
let ci: u64 = cur.raw as u64;
let di: u64 = t.nodes[ci as usize].aux as u64;
t.nodes[ci as usize].dsize = sub_sat(t.nodes[ci as usize].dsize, dsize);
t.nodes[ci as usize].asize = sub_sat(t.nodes[ci as usize].asize, asize);
t.dirs[di as usize].items = sub_sat(t.dirs[di as usize].items, 1);
if cur == ROOT_ID {
break;
}
cur = t.nodes[ci as usize].parent;
}
}

pub(crate) fn tombstone_leaf(t: &mut Tree, leaf: NodeId) {
let li: u64 = leaf.raw as u64;
if t.nodes[li as usize].flags.has(FLAG_DELETED) {
return;
}
let n: Node = t.nodes[li as usize];
t.nodes[li as usize].flags = n.flags.with(FLAG_DELETED);
if !matches!(n.flags.exclude(), ExcludeKind::None) {
t.excluded_count = sub_sat(t.excluded_count, 1);
return;
}
match n.flags.kind() {
EntryKind::File => {
t.file_count = sub_sat(t.file_count, 1);
},
EntryKind::Symlink => {
t.symlink_count = sub_sat(t.symlink_count, 1);
},
EntryKind::Dir | EntryKind::Other => {},
}
if n.flags.has(FLAG_HARDLINK) {
let ri: u64 = n.aux as u64;
let rec: HardlinkRec = t.hl.recs[ri as usize];
let old_charge: NodeId = if rec.charged {
rec.charged_dir
} else {
t.nodes[rec.first_node.raw as u64 as usize].parent
};
// Every name is one item in every ancestor; the leaf itself is now dead.
sub_ancestor_items(t, n.parent, 1);
t.nodes[li as usize].dsize = 0;
t.nodes[li as usize].asize = 0;
t.nodes[li as usize].flags = n.flags.with(FLAG_DELETED);
// The inode still lives through its other names: its bytes move to the LCA of those that
// remain, never to a sibling of the deleted name. With no name left the charge is gone.
match t.hardlink_name_lca(ri) {
Some(new_lca) => {
if old_charge != new_lca {
sub_ancestor_sizes(t, old_charge, rec.dsize, rec.asize);
add_ancestor_sizes(t, new_lca, rec.dsize, rec.asize);
}
t.hl.recs[ri as usize].charged = true;
t.hl.recs[ri as usize].charged_dir = new_lca;
if rec.first_node == leaf {
let mut cur_link: u32 = rec.extra_head;
while cur_link != LINK_END {
let l: HlLink = t.hl.links[(cur_link - 1) as u64 as usize];
cur_link = l.next;
if t.is_deleted(l.node) {
continue;
}
t.nodes[l.node.raw as u64 as usize].dsize = rec.dsize;
t.nodes[l.node.raw as u64 as usize].asize = rec.asize;
t.hl.recs[ri as usize].first_node = l.node;
break;
}
}
},
None => {
sub_ancestor_sizes(t, old_charge, rec.dsize, rec.asize);
t.hl.recs[ri as usize].charged = false;
t.hl.recs[ri as usize].first_node = ROOT_ID;
},
}
} else {
sub_ancestors(t, n.parent, n.dsize, n.asize);
}
}

impl Tree {
pub fn tombstone_delete(&mut self, target: NodeId) {
if target == ROOT_ID || self.is_deleted(target) {
return;
}
if !self.is_dir(target) {
tombstone_leaf(self, target);
return;
}
let mut stack: Vec<NodeId> = vec![target];
let mut dirs_post: Vec<NodeId> = Vec::new();
while !stack.is_empty() {
let cur: NodeId = match stack.pop().ok_or(NotFound {}) { Ok(v) => v, Err(NotFound {  }) => break, };
if self.is_deleted(cur) {
continue;
}
if self.is_dir(cur) {
dirs_post.push(cur);
let dm: DirMeta = self.dirs[self.nodes[cur.raw as u64 as usize].aux as u64 as usize];
let cs: u64 = dm.child_start as u64;
for i in cs..(cs + dm.child_len as u64) {
stack.push(self.children[i as usize]);
}
} else {
tombstone_leaf(self, cur);
}
}
let mut k: u64 = dirs_post.len() as u64;
while k > 0 {
k -= 1;
let di_node: u64 = dirs_post[k as usize].raw as u64;
let n: Node = self.nodes[di_node as usize];
self.nodes[di_node as usize].flags = n.flags.with(FLAG_DELETED);
if matches!(n.flags.exclude(), ExcludeKind::None) {
let dm: DirMeta = self.dirs[n.aux as u64 as usize];
self.dir_count = sub_sat(self.dir_count, 1);
sub_ancestors(self, n.parent, dm.own_dsize, dm.own_asize);
} else {
self.excluded_count = sub_sat(self.excluded_count, 1);
}
}
}
}

pub(crate) fn ingest_packed_entries(t: &mut Tree, own: RawDirMeta, entries: &[PackedEntry], extras: &[EntryExtra], name_bytes: &[u8], parent_node: NodeId, ticket_nodes: &mut Vec<NodeId>) -> DirAccum {
let p_idx: u64 = parent_node.raw as u64;
let p_dir: u64 = t.nodes[p_idx as usize].aux as u64;
if own.read_err {
t.nodes[p_idx as usize].flags = t.nodes[p_idx as usize].flags.with(FLAG_READ_ERR);
t.error_count += 1;
if own.errno_code != 0 {
t.diag_errors.push(ScanErrDiag { path: t.path_of(parent_node), code: own.errno_code });
}
}
if own.flags_extra != 0 {
t.nodes[p_idx as usize].flags = t.nodes[p_idx as usize].flags.with(own.flags_extra);
}
let mut batch_d: u64 = 0;
let mut batch_a: u64 = 0;
let mut batch_items: u64 = 0;
if own.has_own && parent_node != ROOT_ID {
t.dirs[p_dir as usize].own_dsize = own.own_dsize;
t.dirs[p_dir as usize].own_asize = own.own_asize;
t.dirs[p_dir as usize].mtime = own.mtime;
t.dirs[p_dir as usize].dev_idx = t.intern_dev(own.dev);
if own.ino != 0 {
t.dirs[p_dir as usize].ino = own.ino;
}
batch_d = add_sat(batch_d, own.own_dsize);
batch_a = add_sat(batch_a, own.own_asize);
}
let child_start: u32 = t.children.len() as u64 as u32;
let n: u64 = entries.len() as u64;
let base_off: u32 = t.names.bytes.len() as u64 as u32;
if !name_bytes.is_empty() {
rt::push_bytes(&mut t.names.bytes, name_bytes);
}
for i in 0..n {
let p: PackedEntry = entries[i as usize];
let id: NodeId = NodeId { raw: t.nodes.len() as u64 as u32 };
let name_off: NameOff = NameOff { raw: base_off + p.name_off };
let clean_bits: u16 = p.flags & 0xDFFF;
let has_extra: bool = (p.flags & PACK_HAS_EXTRA) != 0;
let fl: ItemFlags = ItemFlags { bits: clean_bits };
let kind: EntryKind = fl.kind();
let is_excl: bool = !matches!(fl.exclude(), ExcludeKind::None);
let read_err: bool = fl.has(FLAG_READ_ERR);
let od: u64 = if is_excl {
0
} else {
p.dsize
};
let oa: u64 = if is_excl {
0
} else {
p.asize
};
if read_err {
t.error_count += 1;
}
if is_excl {
t.excluded_count += 1;
}
if !has_extra {
t.nodes.push(Node { dsize: od, asize: oa, parent: parent_node, aux: p.aux, name_off, name_len: p.name_len, flags: fl });
if !is_excl {
match kind {
EntryKind::File => {
t.file_count += 1;
},
EntryKind::Symlink => {
t.symlink_count += 1;
},
EntryKind::Dir | EntryKind::Other => {},
}
batch_items += 1;
batch_d = add_sat(batch_d, od);
batch_a = add_sat(batch_a, oa);
}
} else {
let x: EntryExtra = extras[p.aux as u64 as usize];
if matches!(kind, EntryKind::Dir) {
let dir_idx: u32 = t.dirs.len() as u64 as u32;
let dev_idx: u32 = t.intern_dev(x.dev);
t.nodes.push(Node { dsize: od, asize: oa, parent: parent_node, aux: dir_idx, name_off, name_len: p.name_len, flags: fl });
t.dirs.push(DirMeta { node: id, child_start: 0, child_len: 0, hl_stamp: 0, items: 0, mtime: x.mtime, own_dsize: od, own_asize: oa, dev_idx, scan_state: if is_excl || read_err {
SCAN_DONE
} else {
SCAN_PENDING
}, ino: x.ino });
if !is_excl && !read_err && (x.child_ticket as u64) < ticket_nodes.len() as u64 {
ticket_nodes[x.child_ticket as u64 as usize] = id;
}
if !is_excl {
t.dir_count += 1;
batch_d = add_sat(batch_d, od);
batch_a = add_sat(batch_a, oa);
batch_items += 1;
}
} else {
let track_hl: bool = !is_excl && should_dedupe_hardlink(t.count_links, t.deref, x.nlink, x.ino);
let nfl: ItemFlags = if track_hl {
fl.with(FLAG_HARDLINK)
} else {
fl
};
t.nodes.push(Node { dsize: od, asize: oa, parent: parent_node, aux: clamp_mtime_u32(x.mtime), name_off, name_len: p.name_len, flags: nfl });
if !is_excl {
match kind {
EntryKind::File => {
t.file_count += 1;
},
EntryKind::Symlink => {
t.symlink_count += 1;
},
EntryKind::Dir | EntryKind::Other => {},
}
batch_items += 1;
if t.track_inodes && x.ino != 0 {
t.inodes.push(TrackedInode { dev: x.dev, ino: x.ino, node: id });
}
if track_hl {
let rec_id: HardlinkId = { let dev_idx = t.intern_dev(x.dev); t.hl.get_or_insert(dev_idx, x.ino, x.nlink, od, oa) };
t.nodes[id.raw as u64 as usize].aux = rec_id.raw;
if credit_hardlink_batched(t, rec_id, id, parent_node) {
batch_d = add_sat(batch_d, od);
batch_a = add_sat(batch_a, oa);
}
} else {
batch_d = add_sat(batch_d, od);
batch_a = add_sat(batch_a, oa);
}
}
}
if read_err && x.errno_code != 0 {
t.diag_errors.push(ScanErrDiag { path: t.path_of(id), code: x.errno_code });
}
}
t.children.push(id);
}
t.dirs[p_dir as usize].child_start = child_start;
t.dirs[p_dir as usize].child_len = n as u32;
t.dirs[p_dir as usize].scan_state = SCAN_DONE;
DirAccum { dsize: batch_d, asize: batch_a, items: batch_items }
}

impl Tree {
pub fn apply_packed_span(&mut self, own: RawDirMeta, entries: &[PackedEntry], extras: &[EntryExtra], name_bytes: &[u8], parent_node: NodeId, ticket_nodes: &mut Vec<NodeId>, accum: &mut Vec<DirAccum>) {
let p_dir: u64 = self.nodes[parent_node.raw as u64 as usize].aux as u64;
let acc: DirAccum = ingest_packed_entries(self, own, entries, extras, name_bytes, parent_node, ticket_nodes);
if self.dirs.len() > accum.len() {
{ let spare__ = self.dirs.len() as u64 - accum.len() as u64; buf_reserve(accum, spare__) };
while accum.len() < self.dirs.len() {
accum.push(DirAccum { dsize: 0, asize: 0, items: 0 });
}
}
accum[p_dir as usize].dsize = add_sat(accum[p_dir as usize].dsize, acc.dsize);
accum[p_dir as usize].asize = add_sat(accum[p_dir as usize].asize, acc.asize);
accum[p_dir as usize].items = add_sat(accum[p_dir as usize].items, acc.items);
}
}

pub(crate) fn apply_span_deferred(t: &mut Tree, own: RawDirMeta, entries: &[RawEntry], name_bytes: &[u8], parent_node: NodeId, names_valid_utf8: bool, ticket_nodes: &mut Vec<NodeId>, accum: &mut Vec<DirAccum>) {
let _ = names_valid_utf8;
let mut packed: Vec<PackedEntry> = Vec::with_capacity(entries.len());
let mut extras: Vec<EntryExtra> = Vec::with_capacity(entries.len());
for i in 0..entries.len() as u64 {
let e: RawEntry = entries[i as usize];
let fl: u16 = pack_flags(e.kind, e.exclude, e.flags_extra | (if e.read_err {
FLAG_READ_ERR
} else {
0
})).bits | PACK_HAS_EXTRA;
packed.push(PackedEntry { dsize: e.dsize, asize: e.asize, aux: i as u32, name_off: e.name_off, name_len: e.name_len, flags: fl });
extras.push(EntryExtra { dev: e.dev, ino: e.ino, mtime: e.mtime, nlink: e.nlink, child_ticket: e.child_ticket, errno_code: e.errno_code });
}
buf_reserve(&mut t.nodes, entries.len() as u64);
buf_reserve(&mut t.children, entries.len() as u64);
bytes_reserve(&mut t.names.bytes, name_bytes.len() as u64);
t.apply_packed_span(own, &packed, &extras, name_bytes, parent_node, ticket_nodes, accum);
}

impl Tree {
pub fn rollup_bottom_up(&mut self, accum: &mut Vec<DirAccum>) {
let mut d: u64 = accum.len() as u64;
while d > 0 {
d -= 1;
let acc: DirAccum = accum[d as usize];
if acc.dsize == 0 && acc.asize == 0 && acc.items == 0 {
continue;
}
let node: NodeId = self.dirs[d as usize].node;
let ni: u64 = node.raw as u64;
self.nodes[ni as usize].dsize = add_sat(self.nodes[ni as usize].dsize, acc.dsize);
self.nodes[ni as usize].asize = add_sat(self.nodes[ni as usize].asize, acc.asize);
self.dirs[d as usize].items = add_sat(self.dirs[d as usize].items, acc.items);
if node != ROOT_ID {
let p_dir: u64 = self.nodes[self.nodes[ni as usize].parent.raw as u64 as usize].aux as u64;
accum[p_dir as usize].dsize = add_sat(accum[p_dir as usize].dsize, acc.dsize);
accum[p_dir as usize].asize = add_sat(accum[p_dir as usize].asize, acc.asize);
accum[p_dir as usize].items = add_sat(accum[p_dir as usize].items, acc.items);
}
}
}
}

/// One credited inode across several scanned roots, ordered by (dev, ino).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct HlKey {
pub dev: u64,
pub ino: u64,
}
impl rt::Hash for HlKey {
fn hash(&self) -> u64 {
((0xcbf2_9ce4_8422_2325u64 ^ rt::Hash::hash(&self.dev)).wrapping_mul(0x0000_0100_0000_01b3) ^ rt::Hash::hash(&self.ino)).wrapping_mul(0x0000_0100_0000_01b3)
}
}

/// One non-directory entry's identity in scan order, recorded only for a multi-operand scan so a
/// later operand can be deduplicated against every inode an earlier one already counted.
#[derive(Clone, Copy, Debug)]
pub struct TrackedInode {
pub dev: u64,
pub ino: u64,
pub node: NodeId,
}

pub(crate) fn cmp_hl_key(a: HlKey, b: HlKey) -> Ordering {
a.dev.cmp(&b.dev).then(a.ino.cmp(&b.ino))
}

/// True when `key` is already in the sorted `seen` list, without inserting it.
pub fn seen_hl_has(seen: &[HlKey], key: HlKey) -> bool {
let mut lo: u64 = 0;
let mut hi: u64 = seen.len() as u64;
while lo < hi {
let mid: u64 = lo + (hi - lo) / 2;
let c: Ordering = cmp_hl_key(seen[mid as usize], key);
if matches!(c, Ordering::Less) {
lo = mid + 1;
} else if matches!(c, Ordering::Greater) {
hi = mid;
} else {
return true;
}
}
false
}

pub(crate) fn seen_hl_is_sorted(seen: &[HlKey]) -> bool {
for i in 1..seen.len() as u64 {
if matches!(cmp_hl_key(seen[(i - 1) as usize], seen[i as usize]), Ordering::Greater) {
return false;
}
}
true
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct PendingHl {
pub(crate) key: HlKey,
pub(crate) rec_idx: u64,
}

pub(crate) fn cmp_pending_hl(a: PendingHl, b: PendingHl) -> Ordering {
cmp_hl_key(a.key, b.key).then(a.rec_idx.cmp(&b.rec_idx))
}

/// Appends `key` to the sorted `out` list unless it matches the last entry.
pub(crate) fn push_unique_hl(out: &mut Vec<HlKey>, key: HlKey) {
let n: u64 = out.len() as u64;
if n == 0 || !matches!(cmp_hl_key(out[(n - 1) as usize], key), Ordering::Equal) {
out.push(key);
}
}

/// Merges the sorted `keys` into the sorted `seen` set, dropping duplicates of either side.
pub(crate) fn seen_inodes_merge(seen: &mut Vec<HlKey>, keys: &[HlKey]) {
if keys.is_empty() {
return;
}
let sn: u64 = seen.len() as u64;
if sn == 0 || matches!(cmp_hl_key(seen[(sn - 1) as usize], keys[0]), Ordering::Less) {
for j in 0..keys.len() as u64 {
push_unique_hl(seen, keys[j as usize]);
}
return;
}
let mut out: Vec<HlKey> = Vec::with_capacity((sn + keys.len() as u64) as usize);
let mut i: u64 = 0;
let mut j: u64 = 0;
while i < seen.len() as u64 && j < keys.len() as u64 {
let c: Ordering = cmp_hl_key(seen[i as usize], keys[j as usize]);
if matches!(c, Ordering::Less) {
push_unique_hl(&mut out, seen[i as usize]);
i += 1;
} else if matches!(c, Ordering::Greater) {
push_unique_hl(&mut out, keys[j as usize]);
j += 1;
} else {
push_unique_hl(&mut out, seen[i as usize]);
i += 1;
j += 1;
}
}
while i < seen.len() as u64 {
push_unique_hl(&mut out, seen[i as usize]);
i += 1;
}
while j < keys.len() as u64 {
push_unique_hl(&mut out, keys[j as usize]);
j += 1;
}
*seen = out;
}

/// True when `key` is already in the sorted `seen` list (and inserts it when it is not).
pub fn seen_hl_take(seen: &mut Vec<HlKey>, key: HlKey) -> bool {
let mut lo: u64 = 0;
let mut hi: u64 = seen.len() as u64;
while lo < hi {
let mid: u64 = lo + (hi - lo) / 2;
let c: Ordering = cmp_hl_key(seen[mid as usize], key);
if matches!(c, Ordering::Less) {
lo = mid + 1;
} else if matches!(c, Ordering::Greater) {
hi = mid;
} else {
return true;
}
}
seen.push(key);
let mut k: u64 = seen.len() as u64 - 1;
while k > lo {
seen[k as usize] = seen[(k - 1) as usize];
k -= 1;
}
seen[lo as usize] = key;
false
}

pub(crate) fn hide_duplicate_leaf(t: &mut Tree, id: NodeId) {
let ni: u64 = id.raw as u64;
// Hiding the name takes it out of every ancestor's item count and the tree's file/symlink
// total, exactly like a real delete, so a wider operand's counts match its bytes.
{ let start_dir = t.nodes[ni as usize].parent; sub_ancestor_items(t, start_dir, 1) };
match t.nodes[ni as usize].flags.kind() {
EntryKind::File => {
t.file_count = sub_sat(t.file_count, 1);
},
EntryKind::Symlink => {
t.symlink_count = sub_sat(t.symlink_count, 1);
},
EntryKind::Dir | EntryKind::Other => {},
}
t.nodes[ni as usize].dsize = 0;
t.nodes[ni as usize].asize = 0;
// The duplicate name is hidden (not a real delete): its inode already has a credited path.
t.nodes[ni as usize].flags = t.nodes[ni as usize].flags.with(FLAG_DELETED);
}

impl Tree {
/// Removes one inode's credit and every live name from this tree (the same file was already
/// counted under an earlier root), leaving totals equal to what the earlier root paid for.
pub fn revoke_external_duplicate(&mut self, ri: u64) {
let rec: HardlinkRec = self.hl.recs[ri as usize];
let owner: NodeId = rec.first_node;
if owner != ROOT_ID && !self.is_deleted(owner) {
let oi: u64 = owner.raw as u64;
// The bytes are charged at the inode's LCA (or the credited name's parent before finalize),
// so remove them there once; extra links never added bytes to ancestor totals.
let charge: NodeId = if rec.charged {
rec.charged_dir
} else {
self.nodes[oi as usize].parent
};
sub_ancestor_sizes(self, charge, rec.dsize, rec.asize);
self.hl.recs[ri as usize].charged = false;
hide_duplicate_leaf(self, owner);
}
// Hide every remaining live extra link (skipping nodes already marked deleted, including a
// `first_node` promoted by `finalize_hardlinks` that still sits in `extra_head`). Cap steps at
// `links.len()` so a cyclic chain cannot loop forever.
let max_steps: u64 = self.hl.links.len() as u64;
let mut steps: u64 = 0;
let mut cur: u32 = rec.extra_head;
while cur != LINK_END && steps < max_steps {
let idx: u64 = (cur - 1) as u64;
if idx >= max_steps {
break;
}
let l: HlLink = self.hl.links[idx as usize];
cur = l.next;
steps += 1;
if l.node == ROOT_ID || self.is_deleted(l.node) {
continue;
}
hide_duplicate_leaf(self, l.node);
}
}
}

impl Tree {
/// Deduplicates hardlinks ACROSS roots in operand order: an inode counted by an earlier root
/// contributes nothing here. Call after `finalize_hardlinks` for every newly scanned tree.
pub fn dedupe_against_roots(&mut self, seen: &mut Vec<HlKey>) {
let n: u64 = self.hl.recs.len() as u64;
if n == 0 {
return;
}
let mut pending: Vec<PendingHl> = Vec::new();
for r in 0..n {
let rec: HardlinkRec = self.hl.recs[r as usize];
if rec.seen == 0 {
continue;
}
let key: HlKey = HlKey { dev: self.devs[rec.dev_idx as u64 as usize], ino: rec.ino };
if seen_hl_has(seen, key) {
self.revoke_external_duplicate(r);
} else {
pending.push(PendingHl { key, rec_idx: r });
}
}
let pn: u64 = pending.len() as u64;
if pn == 0 {
return;
}
if pn == 1 {
let _ = seen_hl_take(seen, pending[0].key);
return;
}
rt::sure(rt::vec_::sort_by(&mut pending, |&a, &b| -> Result<_, std::convert::Infallible> { Ok(cmp_pending_hl(a, b)) }));
let mut keys: Vec<HlKey> = Vec::with_capacity(pn as usize);
let mut prev: HlKey = pending[0].key;
keys.push(prev);
for i in 1..pn {
let cur: PendingHl = pending[i as usize];
if matches!(cmp_hl_key(prev, cur.key), Ordering::Equal) {
self.revoke_external_duplicate(cur.rec_idx);
} else {
prev = cur.key;
keys.push(cur.key);
}
}
seen_inodes_merge(seen, &keys);
}
}

impl Tree {
/// Hides one tracked non-directory entry whose inode an earlier operand already paid for:
/// subtracts its bytes and item from every ancestor, drops it from the file/symlink counts, and
/// marks the name deleted so a flat listing does not print it twice.
pub(crate) fn revoke_tracked_inode(&mut self, node: NodeId) {
let n: Node = self.nodes[node.raw as u64 as usize];
let parent: NodeId = n.parent;
let mut charge: NodeId = parent;
if n.flags.has(FLAG_HARDLINK) {
let rec: HardlinkRec = self.hl.recs[n.aux as u64 as usize];
if rec.charged {
charge = rec.charged_dir;
}
}
sub_ancestor_sizes(self, charge, n.dsize, n.asize);
sub_ancestor_items(self, parent, 1);
match n.flags.kind() {
EntryKind::File => {
self.file_count = sub_sat(self.file_count, 1);
},
EntryKind::Symlink => {
self.symlink_count = sub_sat(self.symlink_count, 1);
},
EntryKind::Dir | EntryKind::Other => {},
}
self.nodes[node.raw as u64 as usize].dsize = 0;
self.nodes[node.raw as u64 as usize].asize = 0;
self.nodes[node.raw as u64 as usize].flags = n.flags.with(FLAG_DELETED);
}
}

impl Tree {
/// Deduplicates EVERY non-directory inode across roots in operand order, not only `nlink > 1`
/// hardlinks: `bdu -sc d d/f` counts `d/f` once because the file operand's inode was already
/// credited inside `d`. Call after [[Tree.dedupe_against_roots]]; both sets are distinct, so a
/// tree's own hardlink records are not mistaken for duplicates of themselves.
pub fn dedupe_tracked_inodes(&mut self, seen: &mut Vec<HlKey>) {
if self.inodes.is_empty() {
return;
}
for i in 0..self.inodes.len() as u64 {
let e: TrackedInode = self.inodes[i as usize];
if self.is_deleted(e.node) {
continue;
}
let n: Node = self.nodes[e.node.raw as u64 as usize];
// A trailing hardlink name owns no bytes of its own; only the credited name is revoked.
if n.flags.has(FLAG_HARDLINK) {
let rec: HardlinkRec = self.hl.recs[n.aux as u64 as usize];
if rec.first_node != e.node {
continue;
}
}
if seen_hl_has(seen, HlKey { dev: e.dev, ino: e.ino }) {
self.revoke_tracked_inode(e.node);
}
}
let mut keys: Vec<HlKey> = Vec::with_capacity(self.inodes.len());
for i in 0..self.inodes.len() as u64 {
keys.push(HlKey { dev: self.inodes[i as usize].dev, ino: self.inodes[i as usize].ino });
}
rt::sure(rt::vec_::sort_by(&mut keys, |&a, &b| -> Result<_, std::convert::Infallible> { Ok(cmp_hl_key(a, b)) }));
seen_inodes_merge(seen, &keys);
}
}

pub(crate) fn seen_dirs_has(seen: &[HlKey], key: HlKey) -> bool {
for i in 0..seen.len() as u64 {
if seen[i as usize].dev == key.dev && seen[i as usize].ino == key.ino {
return true;
}
}
false
}

pub(crate) fn live_subtree_nodes(t: &Tree, top: NodeId) -> u64 {
let mut total: u64 = 0;
let mut stack: Vec<NodeId> = vec![top];
while !stack.is_empty() {
let cur: NodeId = match stack.pop().ok_or(NotFound {}) { Ok(v) => v, Err(NotFound {  }) => break, };
if t.is_deleted(cur) {
continue;
}
if matches!(t.nodes[cur.raw as u64 as usize].flags.exclude(), ExcludeKind::None) {
total += 1;
}
if t.is_dir(cur) {
let dm: DirMeta = t.dirs[t.nodes[cur.raw as u64 as usize].aux as u64 as usize];
let cs: u64 = dm.child_start as u64;
for i in cs..(cs + dm.child_len as u64) {
stack.push(t.children[i as usize]);
}
}
}
total
}

pub(crate) fn sub_ancestor_items(t: &mut Tree, start_dir: NodeId, count: u64) {
let mut cur: NodeId = start_dir;
loop {
let ci: u64 = cur.raw as u64;
let di: u64 = t.nodes[ci as usize].aux as u64;
t.dirs[di as usize].items = sub_sat(t.dirs[di as usize].items, count);
if cur == ROOT_ID {
break;
}
cur = t.nodes[ci as usize].parent;
}
}

/// Hides a whole subtree (flags only) and takes its names out of the file/dir totals, so a flat
/// listing cannot re-emit files already paid for by an earlier operand.
pub(crate) fn tombstone_subtree(t: &mut Tree, top: NodeId) {
let mut stack: Vec<NodeId> = vec![top];
while !stack.is_empty() {
let cur: NodeId = match stack.pop().ok_or(NotFound {}) { Ok(v) => v, Err(NotFound {  }) => break, };
if t.is_deleted(cur) {
continue;
}
let n: Node = t.nodes[cur.raw as u64 as usize];
t.nodes[cur.raw as u64 as usize].flags = n.flags.with(FLAG_DELETED);
if matches!(n.flags.exclude(), ExcludeKind::None) {
match n.flags.kind() {
EntryKind::File => {
t.file_count = sub_sat(t.file_count, 1);
},
EntryKind::Symlink => {
t.symlink_count = sub_sat(t.symlink_count, 1);
},
EntryKind::Dir => {
t.dir_count = sub_sat(t.dir_count, 1);
},
EntryKind::Other => {},
}
} else {
t.excluded_count = sub_sat(t.excluded_count, 1);
}
if matches!(n.flags.kind(), EntryKind::Dir) {
let dm: DirMeta = t.dirs[n.aux as u64 as usize];
let cs: u64 = dm.child_start as u64;
for i in cs..(cs + dm.child_len as u64) {
stack.push(t.children[i as usize]);
}
}
}
}

impl Tree {
/// Shared implementation for [[Tree.revoke_seen_dirs]] when `seen` is already sorted by `(dev, ino)`
/// (or scanned linearly when `sorted` is false for tiny unsorted caller slices).
pub(crate) fn revoke_seen_dirs_in(&mut self, seen: &[HlKey], sorted: bool) {
for i in 1..self.dirs.len() as u64 {
let dm: DirMeta = self.dirs[i as usize];
if dm.ino == 0 {
continue;
}
let ni: u64 = dm.node.raw as u64;
if self.is_deleted(dm.node) {
continue;
}
let key: HlKey = HlKey { dev: self.devs[dm.dev_idx as u64 as usize], ino: dm.ino };
let hit: bool = if sorted {
seen_hl_has(seen, key)
} else {
seen_dirs_has(seen, key)
};
if !hit {
continue;
}
let parent: NodeId = self.nodes[ni as usize].parent;
// Only the top-most seen directory subtracts its whole subtree; descendants are inside
// that same subtree and must not be removed a second time.
let parent_seen: bool = parent != ROOT_ID && {
let pd: DirMeta = self.dirs[self.nodes[parent.raw as u64 as usize].aux as u64 as usize];
pd.ino != 0 && {
let pkey: HlKey = HlKey { dev: self.devs[pd.dev_idx as u64 as usize], ino: pd.ino };
if sorted {
seen_hl_has(seen, pkey)
} else {
seen_dirs_has(seen, pkey)
}
}
};
if !parent_seen {
let live: u64 = live_subtree_nodes(self, dm.node);
{ let dsize = self.nodes[ni as usize].dsize; let asize = self.nodes[ni as usize].asize; sub_ancestor_sizes(self, parent, dsize, asize) };
sub_ancestor_items(self, parent, live);
// Hide every name inside the already-paid subtree, not just the directory node, so
// flat / --paths-only walks of the wider operand do not emit those files again.
tombstone_subtree(self, dm.node);
} else {
self.nodes[ni as usize].dsize = 0;
self.nodes[ni as usize].asize = 0;
self.nodes[ni as usize].flags = self.nodes[ni as usize].flags.with(FLAG_DELETED);
}
}
}
}

impl Tree {
/// Undoes the duplicate directory inodes of a subtree an earlier operand already walked: with
/// files deduplicated by inode, only the per-directory blocks remain, and each is subtracted from
/// exactly its own ancestor chain. `-l` intentionally skips this (it counts every name again).
pub fn revoke_seen_dirs(&mut self, seen: &Vec<HlKey>) {
if self.count_links || seen.is_empty() || self.dirs.len() <= 1 {
return;
}
let sv = seen;
if sv.len() <= 16 {
self.revoke_seen_dirs_in(sv, false);
} else if seen_hl_is_sorted(sv) {
self.revoke_seen_dirs_in(sv, true);
} else {
let mut sorted: Vec<HlKey> = Vec::with_capacity(sv.len());
for i in 0..sv.len() as u64 {
sorted.push(sv[i as usize]);
}
rt::sure(rt::vec_::sort_by(&mut sorted, |&a, &b| -> Result<_, std::convert::Infallible> { Ok(cmp_hl_key(a, b)) }));
self.revoke_seen_dirs_in(&sorted, true);
}
}
}

impl Tree {
/// Every directory identity this tree walked, for skipping an operand already inside an earlier one.
pub fn append_dir_identities(&self, out: &mut Vec<HlKey>) {
for i in 0..self.dirs.len() as u64 {
let dm: DirMeta = self.dirs[i as usize];
if dm.ino == 0 {
continue;
}
out.push(HlKey { dev: self.devs[dm.dev_idx as u64 as usize], ino: dm.ino });
}
}
}

impl Tree {
/// Merges every directory identity this tree walked into the sorted `seen` set.
pub fn merge_dir_identities(&self, seen: &mut Vec<HlKey>) {
let mut keys: Vec<HlKey> = Vec::with_capacity(self.dirs.len());
self.append_dir_identities(&mut keys);
if keys.is_empty() {
return;
}
if keys.len() == 1 {
let _ = seen_hl_take(seen, keys[0]);
return;
}
rt::sure(rt::vec_::sort_by(&mut keys, |&a, &b| -> Result<_, std::convert::Infallible> { Ok(cmp_hl_key(a, b)) }));
seen_inodes_merge(seen, &keys);
}
}
