//! Single-owner hard-link deduplication: each (dev, ino) credits exactly ONE node (its
//! deterministic first path), so every directory's children sum to its own total. `--count-links`
//! bypasses the table entirely and the canonical owner is re-picked by path at finalize time.
use crate::*;

pub const LINK_END: u32 = 0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HlBucket {
    pub ino: usize,
    pub dev_idx: u32,
    pub used: bool,
    pub rec: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HlLink {
    pub node: NodeId,
    pub next: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DirAccum {
    pub dsize: usize,
    pub asize: usize,
    pub items: usize,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HardlinkRec {
    pub ino: usize,
    pub dev_idx: u32,
    pub nlink: u32,
    pub seen: u32,
    pub first_node: NodeId,
    pub extra_head: u32,
    pub dsize: usize,
    pub asize: usize,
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
        HardlinkTable {
            buckets: Vec::new(),
            recs: Vec::new(),
            links: Vec::new(),
        }
    }
}

/// Whether a non-directory entry participates in hardlink deduplication (`!count_links`, non-zero
/// inode, and either multiple links or `-L` symlink dereferencing).
#[inline]
pub fn should_dedupe_hardlink(count_links: bool, deref: bool, nlink: u32, ino: usize) -> bool {
    !count_links && ino != 0 && (nlink > 1 || deref)
}

pub fn mix_dev_ino(dev: usize, ino: usize) -> usize {
    let mut x = ino ^ dev.wrapping_mul(0x9E37_79B9_7F4A_7C15);
    x = (x ^ (x >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    x = (x ^ (x >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    x ^ (x >> 31)
}

impl HardlinkTable {
    pub fn grow(&mut self) {
        let new_cap: usize = if self.buckets.is_empty() {
            64
        } else {
            self.buckets.len() * 2
        };
        let mut nb = vec![
            HlBucket {
                ino: 0,
                dev_idx: 0,
                used: false,
                rec: 0
            };
            new_cap
        ];
        let mask = new_cap - 1;
        for i in 0..self.buckets.len() {
            let b = self.buckets[i];
            if !b.used {
                continue;
            }
            let mut slot = mix_dev_ino(b.dev_idx as usize, b.ino) & mask;
            while nb[slot].used {
                slot = (slot + 1) & mask;
            }
            nb[slot] = b;
        }
        self.buckets = nb;
    }
}

impl HardlinkTable {
    pub fn get_or_insert(
        &mut self,
        dev_idx: u32,
        ino: usize,
        nlink: u32,
        dsize: usize,
        asize: usize,
    ) -> HardlinkId {
        if self.buckets.is_empty() || (self.recs.len() + 1) * 10 >= self.buckets.len() * 7 {
            self.grow();
        }
        let mask = self.buckets.len() - 1;
        let mut slot = mix_dev_ino(dev_idx as usize, ino) & mask;
        loop {
            let b = self.buckets[slot];
            if !b.used {
                let id = self.recs.len() as u32;
                self.recs.push(HardlinkRec {
                    ino,
                    dev_idx,
                    nlink,
                    seen: 0,
                    first_node: ROOT_ID,
                    extra_head: LINK_END,
                    dsize,
                    asize,
                    charged_dir: ROOT_ID,
                    charged: false,
                });
                self.buckets[slot] = HlBucket {
                    ino,
                    dev_idx,
                    used: true,
                    rec: id,
                };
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
pub fn credit_hardlink_batched(
    t: &mut Tree,
    rec_id: HardlinkId,
    node: NodeId,
    parent_dir: NodeId,
) -> bool {
    let _ = parent_dir;
    let ri = rec_id.raw as usize;
    let seen = t.hl.recs[ri].seen;
    if seen == 0 {
        t.hl.recs[ri].seen = 1;
        t.hl.recs[ri].first_node = node;
        return true;
    }
    let first_idx = t.hl.recs[ri].first_node.raw as usize;
    t.nodes[first_idx].flags = t.nodes[first_idx].flags.with(FLAG_HARDLINK);
    t.nodes[first_idx].aux = rec_id.raw;
    t.nodes[node.raw as usize].flags = t.nodes[node.raw as usize].flags.with(FLAG_HARDLINK);
    t.nodes[node.raw as usize].aux = rec_id.raw;
    t.hl.recs[ri].seen = seen + 1;
    let prev_head = t.hl.recs[ri].extra_head;
    t.hl.links.push(HlLink {
        node,
        next: prev_head,
    });
    t.hl.recs[ri].extra_head = t.hl.links.len() as u32;
    false
}

pub fn add_ancestor_sizes(t: &mut Tree, start_dir: NodeId, dsize: usize, asize: usize) {
    let mut cur = start_dir;
    loop {
        let ni = cur.raw as usize;
        t.nodes[ni].dsize = add_sat(t.nodes[ni].dsize, dsize);
        t.nodes[ni].asize = add_sat(t.nodes[ni].asize, asize);
        if cur == ROOT_ID {
            break;
        }
        cur = t.nodes[ni].parent;
    }
}

pub fn sub_ancestor_sizes(t: &mut Tree, start_dir: NodeId, dsize: usize, asize: usize) {
    let mut cur = start_dir;
    loop {
        let ni = cur.raw as usize;
        t.nodes[ni].dsize = sub_sat(t.nodes[ni].dsize, dsize);
        t.nodes[ni].asize = sub_sat(t.nodes[ni].asize, asize);
        if cur == ROOT_ID {
            break;
        }
        cur = t.nodes[ni].parent;
    }
}

/// One depth-first walk frame: the directory still being visited and the next child to enter.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RankFrame {
    pub id: NodeId,
    pub next: usize,
}

impl Tree {
    /// Every node's position in a deterministic pre-order traversal: the root first, then each
    /// directory's entries in readdir order, descending into a directory before its next sibling.
    /// That is exactly GNU `du`'s counting order, so the canonical hardlink name is the one a serial
    /// walk would reach first, never whichever worker happened to insert the inode first.
    pub fn traversal_ranks(&self) -> Vec<usize> {
        let mut ranks = vec![0; self.nodes.len()];
        ranks[0] = 0;
        let mut next: usize = 1;
        let mut stack: Vec<RankFrame> = vec![RankFrame {
            id: ROOT_ID,
            next: 0,
        }];
        while !stack.is_empty() {
            let fi = stack.len() - 1;
            let cur = stack[fi].id;
            let step = stack[fi].next;
            if self.is_dir(cur) {
                let dm = self.dirs[self.nodes[cur.raw as usize].aux as usize];
                if step < dm.child_len as usize {
                    stack[fi] = RankFrame {
                        id: cur,
                        next: step + 1,
                    };
                    let cid = self.children[dm.child_start as usize + step];
                    ranks[cid.raw as usize] = next;
                    next += 1;
                    if self.is_dir(cid) {
                        stack.push(RankFrame { id: cid, next: 0 });
                    }
                    continue;
                }
            }
            let _ = match stack.pop() {
                Some(v) => v,
                None => {
                    break;
                }
            };
        }
        ranks
    }
}

impl Tree {
    /// The lowest common ancestor of two directory nodes, by walking each name's parent chain.
    pub fn lca_dir(&self, a: NodeId, b: NodeId) -> NodeId {
        if a == b {
            return a;
        }
        let mut da: usize = 0;
        let mut ca = a;
        while ca != ROOT_ID {
            ca = self.nodes[ca.raw as usize].parent;
            da += 1;
        }
        let mut db: usize = 0;
        let mut cb = b;
        while cb != ROOT_ID {
            cb = self.nodes[cb.raw as usize].parent;
            db += 1;
        }
        ca = a;
        cb = b;
        while da > db {
            ca = self.nodes[ca.raw as usize].parent;
            da -= 1;
        }
        while db > da {
            cb = self.nodes[cb.raw as usize].parent;
            db -= 1;
        }
        while ca != cb {
            ca = self.nodes[ca.raw as usize].parent;
            cb = self.nodes[cb.raw as usize].parent;
        }
        ca
    }
}

impl Tree {
    /// The lowest common ancestor of every live name of hardlink record `r`, or `None` when none is
    /// live. Charging the shared bytes here (the directory that contains all the names) is what
    /// `ncdu` shows and never credits one arbitrarily chosen sibling subtree.
    pub fn hardlink_name_lca(&self, r: usize) -> Option<NodeId> {
        let rec = self.hl.recs[r];
        let mut found = false;
        let mut lca = ROOT_ID;
        if rec.first_node != ROOT_ID && !self.is_deleted(rec.first_node) {
            lca = self.nodes[rec.first_node.raw as usize].parent;
            found = true;
        }
        let mut cur = rec.extra_head;
        while cur != LINK_END {
            let l = self.hl.links[(cur - 1) as usize];
            cur = l.next;
            if self.is_deleted(l.node) {
                continue;
            }
            if !found {
                lca = self.nodes[l.node.raw as usize].parent;
                found = true;
            } else {
                lca = self.lca_dir(lca, self.nodes[l.node.raw as usize].parent);
            }
        }
        if found { Some(lca) } else { None }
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
        let ranks = self.traversal_ranks();
        for r in 0..self.hl.recs.len() {
            let rec = self.hl.recs[r];
            if rec.seen == 0 {
                continue;
            }
            // One occurrence already owns its bytes: only competing links need a tie-break.
            if rec.seen == 1 {
                continue;
            }
            let owner = rec.first_node;
            if self.is_deleted(owner) {
                continue;
            }
            let mut best = owner;
            let mut best_rank = ranks[owner.raw as usize];
            let mut cur_link = rec.extra_head;
            while cur_link != LINK_END {
                let l = self.hl.links[(cur_link - 1) as usize];
                cur_link = l.next;
                if self.is_deleted(l.node) {
                    continue;
                }
                if ranks[l.node.raw as usize] < best_rank {
                    best = l.node;
                    best_rank = ranks[l.node.raw as usize];
                }
            }
            // Shared bytes belong to the LCA of every name (ncdu's attribution), never to the
            // subtree of whichever sibling the walk happened to reach first. A directory whose link
            // is inside a child but whose names also live in sibling children keeps only its own
            // block, so `d/f` plus `d/a*/link` and `d/s*/link` both leave every child at its own
            // 4096-byte block and charge the inode once at `d`.
            let old_charge = if rec.charged {
                rec.charged_dir
            } else {
                self.nodes[rec.first_node.raw as usize].parent
            };
            if let Some(lca) = self.hardlink_name_lca(r) {
                if old_charge != lca {
                    sub_ancestor_sizes(self, old_charge, rec.dsize, rec.asize);
                    add_ancestor_sizes(self, lca, rec.dsize, rec.asize);
                }
                self.hl.recs[r].charged = true;
                self.hl.recs[r].charged_dir = lca;
            }
            if best != owner {
                // The displaced credited name must stay in the link chain: interactive delete of the
                // new owner hands the credit to the next live name, and that name may be this very
                // node (it was the scan-order credited one before the tie-break).
                let prev_head = self.hl.recs[r].extra_head;
                self.hl.links.push(HlLink {
                    node: owner,
                    next: prev_head,
                });
                self.hl.recs[r].extra_head = self.hl.links.len() as u32;
                self.hl.recs[r].first_node = best;
            }
            self.nodes[best.raw as usize].dsize = rec.dsize;
            self.nodes[best.raw as usize].asize = rec.asize;
            let first_idx = rec.first_node.raw as usize;
            if first_idx != best.raw as usize {
                self.nodes[first_idx].dsize = 0;
                self.nodes[first_idx].asize = 0;
            }
            let mut cl2 = self.hl.recs[r].extra_head;
            while cl2 != LINK_END {
                let l = self.hl.links[(cl2 - 1) as usize];
                cl2 = l.next;
                if l.node != best {
                    self.nodes[l.node.raw as usize].dsize = 0;
                    self.nodes[l.node.raw as usize].asize = 0;
                }
            }
        }
    }
}

pub fn sub_sat(a: usize, b: usize) -> usize {
    a.saturating_sub(b)
}

/// Subtracts `dsize`/`asize` from every ancestor of `start_dir` (inclusive). Used by delete to
/// undo exactly the bytes a leaf had contributed.
pub fn sub_ancestors(t: &mut Tree, start_dir: NodeId, dsize: usize, asize: usize) {
    let mut cur = start_dir;
    loop {
        let ci = cur.raw as usize;
        let di = t.nodes[ci].aux as usize;
        t.nodes[ci].dsize = sub_sat(t.nodes[ci].dsize, dsize);
        t.nodes[ci].asize = sub_sat(t.nodes[ci].asize, asize);
        t.dirs[di].items = sub_sat(t.dirs[di].items, 1);
        if cur == ROOT_ID {
            break;
        }
        cur = t.nodes[ci].parent;
    }
}

pub fn tombstone_leaf(t: &mut Tree, leaf: NodeId) {
    let li = leaf.raw as usize;
    if t.nodes[li].flags.has(FLAG_DELETED) {
        return;
    }
    let n = t.nodes[li];
    t.nodes[li].flags = n.flags.with(FLAG_DELETED);
    if !matches!(n.flags.exclude(), ExcludeKind::None) {
        t.excluded_count = sub_sat(t.excluded_count, 1);
        return;
    }
    match n.flags.kind() {
        EntryKind::File => {
            t.file_count = sub_sat(t.file_count, 1);
        }
        EntryKind::Symlink => {
            t.symlink_count = sub_sat(t.symlink_count, 1);
        }
        EntryKind::Dir | EntryKind::Other => {}
    }
    if n.flags.has(FLAG_HARDLINK) {
        let ri = n.aux as usize;
        let rec = t.hl.recs[ri];
        let old_charge = if rec.charged {
            rec.charged_dir
        } else {
            t.nodes[rec.first_node.raw as usize].parent
        };
        // Every name is one item in every ancestor; the leaf itself is now dead.
        sub_ancestor_items(t, n.parent, 1);
        t.nodes[li].dsize = 0;
        t.nodes[li].asize = 0;
        t.nodes[li].flags = n.flags.with(FLAG_DELETED);
        // The inode still lives through its other names: its bytes move to the LCA of those that
        // remain, never to a sibling of the deleted name. With no name left the charge is gone.
        match t.hardlink_name_lca(ri) {
            Some(new_lca) => {
                if old_charge != new_lca {
                    sub_ancestor_sizes(t, old_charge, rec.dsize, rec.asize);
                    add_ancestor_sizes(t, new_lca, rec.dsize, rec.asize);
                }
                t.hl.recs[ri].charged = true;
                t.hl.recs[ri].charged_dir = new_lca;
                if rec.first_node == leaf {
                    let mut cur_link = rec.extra_head;
                    while cur_link != LINK_END {
                        let l = t.hl.links[(cur_link - 1) as usize];
                        cur_link = l.next;
                        if t.is_deleted(l.node) {
                            continue;
                        }
                        t.nodes[l.node.raw as usize].dsize = rec.dsize;
                        t.nodes[l.node.raw as usize].asize = rec.asize;
                        t.hl.recs[ri].first_node = l.node;
                        break;
                    }
                }
            }
            None => {
                sub_ancestor_sizes(t, old_charge, rec.dsize, rec.asize);
                t.hl.recs[ri].charged = false;
                t.hl.recs[ri].first_node = ROOT_ID;
            }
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
            let cur = match stack.pop() {
                Some(v) => v,
                None => {
                    break;
                }
            };
            if self.is_deleted(cur) {
                continue;
            }
            if self.is_dir(cur) {
                dirs_post.push(cur);
                let dm = self.dirs[self.nodes[cur.raw as usize].aux as usize];
                let cs = dm.child_start as usize;
                for i in cs..(cs + dm.child_len as usize) {
                    stack.push(self.children[i]);
                }
            } else {
                tombstone_leaf(self, cur);
            }
        }
        let mut k = dirs_post.len();
        while k > 0 {
            k -= 1;
            let di_node = dirs_post[k].raw as usize;
            let n = self.nodes[di_node];
            self.nodes[di_node].flags = n.flags.with(FLAG_DELETED);
            if matches!(n.flags.exclude(), ExcludeKind::None) {
                let dm = self.dirs[n.aux as usize];
                self.dir_count = sub_sat(self.dir_count, 1);
                sub_ancestors(self, n.parent, dm.own_dsize, dm.own_asize);
            } else {
                self.excluded_count = sub_sat(self.excluded_count, 1);
            }
        }
    }
}

pub fn ingest_packed_entries(
    t: &mut Tree,
    own: RawDirMeta,
    entries: &[PackedEntry],
    extras: &[EntryExtra],
    name_bytes: &[u8],
    parent_node: NodeId,
    ticket_nodes: &mut [NodeId],
) -> DirAccum {
    let p_idx = parent_node.raw as usize;
    let p_dir = t.nodes[p_idx].aux as usize;
    if own.read_err {
        t.nodes[p_idx].flags = t.nodes[p_idx].flags.with(FLAG_READ_ERR);
        t.error_count += 1;
        if own.errno_code != 0 {
            t.diag_errors.push(ScanErrDiag {
                path: t.path_of(parent_node),
                code: own.errno_code,
            });
        }
    }
    if own.flags_extra != 0 {
        t.nodes[p_idx].flags = t.nodes[p_idx].flags.with(own.flags_extra);
    }
    let mut batch_d: usize = 0;
    let mut batch_a: usize = 0;
    let mut batch_items: usize = 0;
    if own.has_own && parent_node != ROOT_ID {
        t.dirs[p_dir].own_dsize = own.own_dsize;
        t.dirs[p_dir].own_asize = own.own_asize;
        t.dirs[p_dir].mtime = own.mtime;
        t.dirs[p_dir].dev_idx = t.intern_dev(own.dev);
        if own.ino != 0 {
            t.dirs[p_dir].ino = own.ino;
        }
        batch_d = add_sat(batch_d, own.own_dsize);
        batch_a = add_sat(batch_a, own.own_asize);
    }
    let child_start = t.children.len() as u32;
    let n = entries.len();
    let base_off = t.names.bytes.len() as u32;
    if !name_bytes.is_empty() {
        t.names.bytes.extend_from_slice(name_bytes);
    }
    for i in 0..n {
        let p = entries[i];
        let id = NodeId {
            raw: t.nodes.len() as u32,
        };
        let name_off = NameOff {
            raw: base_off + p.name_off,
        };
        let clean_bits = p.flags & 0xDFFF;
        let has_extra = (p.flags & PACK_HAS_EXTRA) != 0;
        let fl = ItemFlags { bits: clean_bits };
        let kind = fl.kind();
        let is_excl = !matches!(fl.exclude(), ExcludeKind::None);
        let read_err = fl.has(FLAG_READ_ERR);
        let od: usize = if is_excl { 0 } else { p.dsize };
        let oa: usize = if is_excl { 0 } else { p.asize };
        if read_err {
            t.error_count += 1;
        }
        if is_excl {
            t.excluded_count += 1;
        }
        if !has_extra {
            t.nodes.push(Node {
                dsize: od,
                asize: oa,
                parent: parent_node,
                aux: p.aux,
                name_off,
                name_len: p.name_len,
                flags: fl,
            });
            if !is_excl {
                match kind {
                    EntryKind::File => {
                        t.file_count += 1;
                    }
                    EntryKind::Symlink => {
                        t.symlink_count += 1;
                    }
                    EntryKind::Dir | EntryKind::Other => {}
                }
                batch_items += 1;
                batch_d = add_sat(batch_d, od);
                batch_a = add_sat(batch_a, oa);
            }
        } else {
            let x = extras[p.aux as usize];
            if matches!(kind, EntryKind::Dir) {
                let dir_idx = t.dirs.len() as u32;
                let dev_idx = t.intern_dev(x.dev);
                t.nodes.push(Node {
                    dsize: od,
                    asize: oa,
                    parent: parent_node,
                    aux: dir_idx,
                    name_off,
                    name_len: p.name_len,
                    flags: fl,
                });
                t.dirs.push(DirMeta {
                    node: id,
                    child_start: 0,
                    child_len: 0,
                    hl_stamp: 0,
                    items: 0,
                    mtime: x.mtime,
                    own_dsize: od,
                    own_asize: oa,
                    dev_idx,
                    scan_state: if is_excl || read_err {
                        SCAN_DONE
                    } else {
                        SCAN_PENDING
                    },
                    ino: x.ino,
                });
                if !is_excl && !read_err && (x.child_ticket as usize) < ticket_nodes.len() {
                    ticket_nodes[x.child_ticket as usize] = id;
                }
                if !is_excl {
                    t.dir_count += 1;
                    batch_d = add_sat(batch_d, od);
                    batch_a = add_sat(batch_a, oa);
                    batch_items += 1;
                }
            } else {
                let track_hl =
                    !is_excl && should_dedupe_hardlink(t.count_links, t.deref, x.nlink, x.ino);
                let nfl = if track_hl { fl.with(FLAG_HARDLINK) } else { fl };
                t.nodes.push(Node {
                    dsize: od,
                    asize: oa,
                    parent: parent_node,
                    aux: clamp_mtime_u32(x.mtime),
                    name_off,
                    name_len: p.name_len,
                    flags: nfl,
                });
                if !is_excl {
                    match kind {
                        EntryKind::File => {
                            t.file_count += 1;
                        }
                        EntryKind::Symlink => {
                            t.symlink_count += 1;
                        }
                        EntryKind::Dir | EntryKind::Other => {}
                    }
                    batch_items += 1;
                    if t.track_inodes && x.ino != 0 {
                        t.inodes.push(TrackedInode {
                            dev: x.dev,
                            ino: x.ino,
                            node: id,
                        });
                    }
                    if track_hl {
                        let dev_idx = t.intern_dev(x.dev);
                        let rec_id = t.hl.get_or_insert(dev_idx, x.ino, x.nlink, od, oa);
                        t.nodes[id.raw as usize].aux = rec_id.raw;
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
                t.diag_errors.push(ScanErrDiag {
                    path: t.path_of(id),
                    code: x.errno_code,
                });
            }
        }
        t.children.push(id);
    }
    t.dirs[p_dir].child_start = child_start;
    t.dirs[p_dir].child_len = n as u32;
    t.dirs[p_dir].scan_state = SCAN_DONE;
    DirAccum {
        dsize: batch_d,
        asize: batch_a,
        items: batch_items,
    }
}

impl Tree {
    pub fn apply_packed_span(
        &mut self,
        own: RawDirMeta,
        entries: &[PackedEntry],
        extras: &[EntryExtra],
        name_bytes: &[u8],
        parent_node: NodeId,
        ticket_nodes: &mut [NodeId],
        accum: &mut Vec<DirAccum>,
    ) {
        let p_dir = self.nodes[parent_node.raw as usize].aux as usize;
        let acc = ingest_packed_entries(
            self,
            own,
            entries,
            extras,
            name_bytes,
            parent_node,
            ticket_nodes,
        );
        if self.dirs.len() > accum.len() {
            accum.reserve(self.dirs.len() - accum.len());
            while accum.len() < self.dirs.len() {
                accum.push(DirAccum {
                    dsize: 0,
                    asize: 0,
                    items: 0,
                });
            }
        }
        accum[p_dir].dsize = add_sat(accum[p_dir].dsize, acc.dsize);
        accum[p_dir].asize = add_sat(accum[p_dir].asize, acc.asize);
        accum[p_dir].items = add_sat(accum[p_dir].items, acc.items);
    }
}

#[cfg(test)]
pub fn apply_span_deferred(
    t: &mut Tree,
    own: RawDirMeta,
    entries: &[RawEntry],
    name_bytes: &[u8],
    parent_node: NodeId,
    names_valid_utf8: bool,
    ticket_nodes: &mut [NodeId],
    accum: &mut Vec<DirAccum>,
) {
    let _ = names_valid_utf8;
    let mut packed = Vec::with_capacity(entries.len());
    let mut extras = Vec::with_capacity(entries.len());
    for i in 0..entries.len() {
        let e = entries[i];
        let fl = pack_flags(
            e.kind,
            e.exclude,
            e.flags_extra | (if e.read_err { FLAG_READ_ERR } else { 0 }),
        )
        .bits
            | PACK_HAS_EXTRA;
        packed.push(PackedEntry {
            dsize: e.dsize,
            asize: e.asize,
            aux: i as u32,
            name_off: e.name_off,
            name_len: e.name_len,
            flags: fl,
        });
        extras.push(EntryExtra {
            dev: e.dev,
            ino: e.ino,
            mtime: e.mtime,
            nlink: e.nlink,
            child_ticket: e.child_ticket,
            errno_code: e.errno_code,
        });
    }
    t.nodes.reserve(entries.len());
    t.children.reserve(entries.len());
    t.names.bytes.reserve(name_bytes.len());
    t.apply_packed_span(
        own,
        &packed[..],
        &extras[..],
        name_bytes,
        parent_node,
        ticket_nodes,
        accum,
    );
}

impl Tree {
    pub fn rollup_bottom_up(&mut self, accum: &mut [DirAccum]) {
        let mut d = accum.len();
        while d > 0 {
            d -= 1;
            let acc = accum[d];
            if acc.dsize == 0 && acc.asize == 0 && acc.items == 0 {
                continue;
            }
            let node = self.dirs[d].node;
            let ni = node.raw as usize;
            self.nodes[ni].dsize = add_sat(self.nodes[ni].dsize, acc.dsize);
            self.nodes[ni].asize = add_sat(self.nodes[ni].asize, acc.asize);
            self.dirs[d].items = add_sat(self.dirs[d].items, acc.items);
            if node != ROOT_ID {
                let p_dir = self.nodes[self.nodes[ni].parent.raw as usize].aux as usize;
                accum[p_dir].dsize = add_sat(accum[p_dir].dsize, acc.dsize);
                accum[p_dir].asize = add_sat(accum[p_dir].asize, acc.asize);
                accum[p_dir].items = add_sat(accum[p_dir].items, acc.items);
            }
        }
    }
}

/// One credited inode across several scanned roots, ordered by (dev, ino).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct HlKey {
    pub dev: usize,
    pub ino: usize,
}

/// One non-directory entry's identity in scan order, recorded only for a multi-operand scan so a
/// later operand can be deduplicated against every inode an earlier one already counted.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TrackedInode {
    pub dev: usize,
    pub ino: usize,
    pub node: NodeId,
}

pub fn cmp_hl_key(a: HlKey, b: HlKey) -> Ordering {
    a.dev.cmp(&b.dev).then(a.ino.cmp(&b.ino))
}

/// True when `key` is already in the sorted `seen` list, without inserting it.
pub fn seen_hl_has(seen: &[HlKey], key: HlKey) -> bool {
    let mut lo: usize = 0;
    let mut hi = seen.len();
    while lo < hi {
        let mid = lo + (hi - lo) / 2;
        let c = cmp_hl_key(seen[mid], key);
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

pub fn seen_hl_is_sorted(seen: &[HlKey]) -> bool {
    for i in 1..seen.len() {
        if matches!(cmp_hl_key(seen[i - 1], seen[i]), Ordering::Greater) {
            return false;
        }
    }
    true
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PendingHl {
    pub key: HlKey,
    pub rec_idx: usize,
}

pub fn cmp_pending_hl(a: PendingHl, b: PendingHl) -> Ordering {
    cmp_hl_key(a.key, b.key).then(a.rec_idx.cmp(&b.rec_idx))
}

/// Appends `key` to the sorted `out` list unless it matches the last entry.
pub fn push_unique_hl(out: &mut Vec<HlKey>, key: HlKey) {
    let n = out.len();
    if n == 0 || !matches!(cmp_hl_key(out[n - 1], key), Ordering::Equal) {
        out.push(key);
    }
}

/// Merges the sorted `keys` into the sorted `seen` set, dropping duplicates of either side.
pub fn seen_inodes_merge(seen: &mut Vec<HlKey>, keys: &[HlKey]) {
    if keys.is_empty() {
        return;
    }
    let sn = seen.len();
    if sn == 0 || matches!(cmp_hl_key(seen[sn - 1], keys[0]), Ordering::Less) {
        for j in 0..keys.len() {
            push_unique_hl(seen, keys[j]);
        }
        return;
    }
    let mut out = Vec::with_capacity(sn + keys.len());
    let mut i: usize = 0;
    let mut j: usize = 0;
    while i < seen.len() && j < keys.len() {
        let c = cmp_hl_key(seen[i], keys[j]);
        if matches!(c, Ordering::Less) {
            push_unique_hl(&mut out, seen[i]);
            i += 1;
        } else if matches!(c, Ordering::Greater) {
            push_unique_hl(&mut out, keys[j]);
            j += 1;
        } else {
            push_unique_hl(&mut out, seen[i]);
            i += 1;
            j += 1;
        }
    }
    while i < seen.len() {
        push_unique_hl(&mut out, seen[i]);
        i += 1;
    }
    while j < keys.len() {
        push_unique_hl(&mut out, keys[j]);
        j += 1;
    }
    *seen = out;
}

/// True when `key` is already in the sorted `seen` list (and inserts it when it is not).
pub fn seen_hl_take(seen: &mut Vec<HlKey>, key: HlKey) -> bool {
    let mut lo: usize = 0;
    let mut hi = seen.len();
    while lo < hi {
        let mid = lo + (hi - lo) / 2;
        let c = cmp_hl_key(seen[mid], key);
        if matches!(c, Ordering::Less) {
            lo = mid + 1;
        } else if matches!(c, Ordering::Greater) {
            hi = mid;
        } else {
            return true;
        }
    }
    seen.push(key);
    let mut k = seen.len() - 1;
    while k > lo {
        seen[k] = seen[k - 1];
        k -= 1;
    }
    seen[lo] = key;
    false
}

pub fn hide_duplicate_leaf(t: &mut Tree, id: NodeId) {
    let ni = id.raw as usize;
    // Hiding the name takes it out of every ancestor's item count and the tree's file/symlink
    // total, exactly like a real delete, so a wider operand's counts match its bytes.
    sub_ancestor_items(t, t.nodes[ni].parent, 1);
    match t.nodes[ni].flags.kind() {
        EntryKind::File => {
            t.file_count = sub_sat(t.file_count, 1);
        }
        EntryKind::Symlink => {
            t.symlink_count = sub_sat(t.symlink_count, 1);
        }
        EntryKind::Dir | EntryKind::Other => {}
    }
    t.nodes[ni].dsize = 0;
    t.nodes[ni].asize = 0;
    // The duplicate name is hidden (not a real delete): its inode already has a credited path.
    t.nodes[ni].flags = t.nodes[ni].flags.with(FLAG_DELETED);
}

impl Tree {
    /// Removes one inode's credit and every live name from this tree (the same file was already
    /// counted under an earlier root), leaving totals equal to what the earlier root paid for.
    pub fn revoke_external_duplicate(&mut self, ri: usize) {
        let rec = self.hl.recs[ri];
        let owner = rec.first_node;
        if owner != ROOT_ID && !self.is_deleted(owner) {
            let oi = owner.raw as usize;
            // The bytes are charged at the inode's LCA (or the credited name's parent before finalize),
            // so remove them there once; extra links never added bytes to ancestor totals.
            let charge = if rec.charged {
                rec.charged_dir
            } else {
                self.nodes[oi].parent
            };
            sub_ancestor_sizes(self, charge, rec.dsize, rec.asize);
            self.hl.recs[ri].charged = false;
            hide_duplicate_leaf(self, owner);
        }
        // Hide every remaining live extra link (skipping nodes already marked deleted, including a
        // `first_node` promoted by `finalize_hardlinks` that still sits in `extra_head`). Cap steps at
        // `links.len()` so a cyclic chain cannot loop forever.
        let max_steps = self.hl.links.len();
        let mut steps: usize = 0;
        let mut cur = rec.extra_head;
        while cur != LINK_END && steps < max_steps {
            let idx = (cur - 1) as usize;
            if idx >= max_steps {
                break;
            }
            let l = self.hl.links[idx];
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
        let n = self.hl.recs.len();
        if n == 0 {
            return;
        }
        let mut pending: Vec<PendingHl> = Vec::new();
        for r in 0..n {
            let rec = self.hl.recs[r];
            if rec.seen == 0 {
                continue;
            }
            let key = HlKey {
                dev: self.devs[rec.dev_idx as usize],
                ino: rec.ino,
            };
            if seen_hl_has(&seen[..], key) {
                self.revoke_external_duplicate(r);
            } else {
                pending.push(PendingHl { key, rec_idx: r });
            }
        }
        let pn = pending.len();
        if pn == 0 {
            return;
        }
        if pn == 1 {
            let _ = seen_hl_take(seen, pending[0].key);
            return;
        }
        pending.sort_by(|a, b| cmp_pending_hl(*a, *b));
        let mut keys = Vec::with_capacity(pn);
        let mut prev = pending[0].key;
        keys.push(prev);
        for i in 1..pn {
            let cur = pending[i];
            if matches!(cmp_hl_key(prev, cur.key), Ordering::Equal) {
                self.revoke_external_duplicate(cur.rec_idx);
            } else {
                prev = cur.key;
                keys.push(cur.key);
            }
        }
        seen_inodes_merge(seen, &keys[..]);
    }
}

impl Tree {
    /// Hides one tracked non-directory entry whose inode an earlier operand already paid for:
    /// subtracts its bytes and item from every ancestor, drops it from the file/symlink counts, and
    /// marks the name deleted so a flat listing does not print it twice.
    pub fn revoke_tracked_inode(&mut self, node: NodeId) {
        let n = self.nodes[node.raw as usize];
        let parent = n.parent;
        let mut charge = parent;
        if n.flags.has(FLAG_HARDLINK) {
            let rec = self.hl.recs[n.aux as usize];
            if rec.charged {
                charge = rec.charged_dir;
            }
        }
        sub_ancestor_sizes(self, charge, n.dsize, n.asize);
        sub_ancestor_items(self, parent, 1);
        match n.flags.kind() {
            EntryKind::File => {
                self.file_count = sub_sat(self.file_count, 1);
            }
            EntryKind::Symlink => {
                self.symlink_count = sub_sat(self.symlink_count, 1);
            }
            EntryKind::Dir | EntryKind::Other => {}
        }
        self.nodes[node.raw as usize].dsize = 0;
        self.nodes[node.raw as usize].asize = 0;
        self.nodes[node.raw as usize].flags = n.flags.with(FLAG_DELETED);
    }
}

impl Tree {
    /// Deduplicates EVERY non-directory inode across roots in operand order, not only `nlink > 1`
    /// hardlinks: `bdu -sc d d/f` counts `d/f` once because the file operand's inode was already
    /// credited inside `d`. Call after `Tree.dedupe_against_roots`; both sets are distinct, so a
    /// tree's own hardlink records are not mistaken for duplicates of themselves.
    pub fn dedupe_tracked_inodes(&mut self, seen: &mut Vec<HlKey>) {
        if self.inodes.is_empty() {
            return;
        }
        for i in 0..self.inodes.len() {
            let e = self.inodes[i];
            if self.is_deleted(e.node) {
                continue;
            }
            let n = self.nodes[e.node.raw as usize];
            // A trailing hardlink name owns no bytes of its own; only the credited name is revoked.
            if n.flags.has(FLAG_HARDLINK) {
                let rec = self.hl.recs[n.aux as usize];
                if rec.first_node != e.node {
                    continue;
                }
            }
            if seen_hl_has(
                &seen[..],
                HlKey {
                    dev: e.dev,
                    ino: e.ino,
                },
            ) {
                self.revoke_tracked_inode(e.node);
            }
        }
        let mut keys = Vec::with_capacity(self.inodes.len());
        for i in 0..self.inodes.len() {
            keys.push(HlKey {
                dev: self.inodes[i].dev,
                ino: self.inodes[i].ino,
            });
        }
        keys.sort_by(|a, b| cmp_hl_key(*a, *b));
        seen_inodes_merge(seen, &keys[..]);
    }
}

pub fn seen_dirs_has(seen: &[HlKey], key: HlKey) -> bool {
    for i in 0..seen.len() {
        if seen[i].dev == key.dev && seen[i].ino == key.ino {
            return true;
        }
    }
    false
}

pub fn live_subtree_nodes(t: &Tree, top: NodeId) -> usize {
    let mut total: usize = 0;
    let mut stack: Vec<NodeId> = vec![top];
    while !stack.is_empty() {
        let cur = match stack.pop() {
            Some(v) => v,
            None => {
                break;
            }
        };
        if t.is_deleted(cur) {
            continue;
        }
        if matches!(t.nodes[cur.raw as usize].flags.exclude(), ExcludeKind::None) {
            total += 1;
        }
        if t.is_dir(cur) {
            let dm = t.dirs[t.nodes[cur.raw as usize].aux as usize];
            let cs = dm.child_start as usize;
            for i in cs..(cs + dm.child_len as usize) {
                stack.push(t.children[i]);
            }
        }
    }
    total
}

pub fn sub_ancestor_items(t: &mut Tree, start_dir: NodeId, count: usize) {
    let mut cur = start_dir;
    loop {
        let ci = cur.raw as usize;
        let di = t.nodes[ci].aux as usize;
        t.dirs[di].items = sub_sat(t.dirs[di].items, count);
        if cur == ROOT_ID {
            break;
        }
        cur = t.nodes[ci].parent;
    }
}

/// Hides a whole subtree (flags only) and takes its names out of the file/dir totals, so a flat
/// listing cannot re-emit files already paid for by an earlier operand.
pub fn tombstone_subtree(t: &mut Tree, top: NodeId) {
    let mut stack: Vec<NodeId> = vec![top];
    while !stack.is_empty() {
        let cur = match stack.pop() {
            Some(v) => v,
            None => {
                break;
            }
        };
        if t.is_deleted(cur) {
            continue;
        }
        let n = t.nodes[cur.raw as usize];
        t.nodes[cur.raw as usize].flags = n.flags.with(FLAG_DELETED);
        if matches!(n.flags.exclude(), ExcludeKind::None) {
            match n.flags.kind() {
                EntryKind::File => {
                    t.file_count = sub_sat(t.file_count, 1);
                }
                EntryKind::Symlink => {
                    t.symlink_count = sub_sat(t.symlink_count, 1);
                }
                EntryKind::Dir => {
                    t.dir_count = sub_sat(t.dir_count, 1);
                }
                EntryKind::Other => {}
            }
        } else {
            t.excluded_count = sub_sat(t.excluded_count, 1);
        }
        if matches!(n.flags.kind(), EntryKind::Dir) {
            let dm = t.dirs[n.aux as usize];
            let cs = dm.child_start as usize;
            for i in cs..(cs + dm.child_len as usize) {
                stack.push(t.children[i]);
            }
        }
    }
}

impl Tree {
    /// Shared implementation for `Tree.revoke_seen_dirs` when `seen` is already sorted by `(dev, ino)`
    /// (or scanned linearly when `sorted` is false for tiny unsorted caller slices).
    pub fn revoke_seen_dirs_in(&mut self, seen: &[HlKey], sorted: bool) {
        for i in 1..self.dirs.len() {
            let dm = self.dirs[i];
            if dm.ino == 0 {
                continue;
            }
            let ni = dm.node.raw as usize;
            if self.is_deleted(dm.node) {
                continue;
            }
            let key = HlKey {
                dev: self.devs[dm.dev_idx as usize],
                ino: dm.ino,
            };
            let hit = if sorted {
                seen_hl_has(seen, key)
            } else {
                seen_dirs_has(seen, key)
            };
            if !hit {
                continue;
            }
            let parent = self.nodes[ni].parent;
            // Only the top-most seen directory subtracts its whole subtree; descendants are inside
            // that same subtree and must not be removed a second time.
            let parent_seen = parent != ROOT_ID && {
                let pd = self.dirs[self.nodes[parent.raw as usize].aux as usize];
                pd.ino != 0 && {
                    let pkey = HlKey {
                        dev: self.devs[pd.dev_idx as usize],
                        ino: pd.ino,
                    };
                    if sorted {
                        seen_hl_has(seen, pkey)
                    } else {
                        seen_dirs_has(seen, pkey)
                    }
                }
            };
            if !parent_seen {
                let live = live_subtree_nodes(self, dm.node);
                sub_ancestor_sizes(self, parent, self.nodes[ni].dsize, self.nodes[ni].asize);
                sub_ancestor_items(self, parent, live);
                // Hide every name inside the already-paid subtree, not just the directory node, so
                // flat / --paths-only walks of the wider operand do not emit those files again.
                tombstone_subtree(self, dm.node);
            } else {
                self.nodes[ni].dsize = 0;
                self.nodes[ni].asize = 0;
                self.nodes[ni].flags = self.nodes[ni].flags.with(FLAG_DELETED);
            }
        }
    }
}

impl Tree {
    /// Undoes the duplicate directory inodes of a subtree an earlier operand already walked: with
    /// files deduplicated by inode, only the per-directory blocks remain, and each is subtracted from
    /// exactly its own ancestor chain. `-l` intentionally skips this (it counts every name again).
    pub fn revoke_seen_dirs(&mut self, seen: &[HlKey]) {
        if self.count_links || seen.is_empty() || self.dirs.len() <= 1 {
            return;
        }
        let sv = seen;
        if sv.len() <= 16 {
            self.revoke_seen_dirs_in(sv, false);
        } else if seen_hl_is_sorted(sv) {
            self.revoke_seen_dirs_in(sv, true);
        } else {
            let mut sorted = Vec::with_capacity(sv.len());
            for i in 0..sv.len() {
                sorted.push(sv[i]);
            }
            sorted.sort_by(|a, b| cmp_hl_key(*a, *b));
            self.revoke_seen_dirs_in(&sorted[..], true);
        }
    }
}

impl Tree {
    /// Every directory identity this tree walked, for skipping an operand already inside an earlier one.
    pub fn append_dir_identities(&self, out: &mut Vec<HlKey>) {
        for i in 0..self.dirs.len() {
            let dm = self.dirs[i];
            if dm.ino == 0 {
                continue;
            }
            out.push(HlKey {
                dev: self.devs[dm.dev_idx as usize],
                ino: dm.ino,
            });
        }
    }
}

impl Tree {
    /// Merges every directory identity this tree walked into the sorted `seen` set.
    pub fn merge_dir_identities(&self, seen: &mut Vec<HlKey>) {
        let mut keys = Vec::with_capacity(self.dirs.len());
        self.append_dir_identities(&mut keys);
        if keys.is_empty() {
            return;
        }
        if keys.len() == 1 {
            let _ = seen_hl_take(seen, keys[0]);
            return;
        }
        keys.sort_by(|a, b| cmp_hl_key(*a, *b));
        seen_inodes_merge(seen, &keys[..]);
    }
}
