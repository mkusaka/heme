//! Flat arena tree for `bdu`: exact 32-byte `Node` records, CSR contiguous children,
//! directory-only `DirMeta`, packed single-`Bytes` `NameSlab`, and deterministic sorting.
use crate::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NodeId {
    pub raw: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HardlinkId {
    pub raw: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NameOff {
    pub raw: u32,
}

pub const ROOT_ID: NodeId = NodeId { raw: 0 };

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EntryKind {
    File,
    Dir,
    Symlink,
    Other,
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

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SortKey {
    Size,
    Apparent,
    Name,
    Count,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SortOrder {
    Desc,
    Asc,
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
    ItemFlags {
        bits: k | (e << 2) | (extra & 0xFFE0),
    }
}

impl ItemFlags {
    #[inline]
    pub fn kind(self) -> EntryKind {
        let k = self.bits & 3;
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
        let e = (self.bits >> 2) & 7;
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
        ItemFlags {
            bits: self.bits | bit,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Node {
    pub dsize: usize,
    pub asize: usize,
    pub parent: NodeId,
    pub aux: u32,
    pub name_off: NameOff,
    pub name_len: u16,
    pub flags: ItemFlags,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DirMeta {
    pub node: NodeId,
    pub child_start: u32,
    pub child_len: u32,
    pub hl_stamp: u32,
    pub items: usize,
    pub mtime: i64,
    pub own_dsize: usize,
    pub own_asize: usize,
    pub dev_idx: u32,
    pub scan_state: u8,
    pub ino: usize,
}

#[derive(Debug)]
pub struct ScanErrDiag {
    pub path: String,
    pub code: i32,
}

#[derive(Debug)]
pub struct NameSlab {
    pub bytes: Vec<u8>,
}

impl NameSlab {
    pub fn new() -> NameSlab {
        NameSlab {
            bytes: Vec::with_capacity(4096),
        }
    }
}

impl NameSlab {
    #[inline]
    pub fn empty() -> NameSlab {
        NameSlab { bytes: Vec::new() }
    }
}

impl NameSlab {
    pub fn push_bytes(&mut self, raw: &[u8]) -> (NameOff, u16) {
        let off = self.bytes.len() as u32;
        let take: usize = if raw.len() <= 65535 {
            raw.len()
        } else if std::str::from_utf8(raw).is_ok() {
            clamp_utf8_prefix(raw, 65535)
        } else {
            65535
        };
        self.bytes.extend_from_slice(&raw[..take]);
        (NameOff { raw: off }, take as u16)
    }
}

impl NameSlab {
    pub fn push_str(&mut self, s: &str) -> (NameOff, u16) {
        let off = self.bytes.len() as u32;
        let take: usize = if s.len() <= 65535 {
            s.len()
        } else {
            floor_char_boundary(s, 65535)
        };
        self.bytes.extend_from_slice(&s.as_bytes()[..take]);
        (NameOff { raw: off }, take as u16)
    }
}

impl NameSlab {
    pub fn get(&self, off: NameOff, len: u16) -> String {
        let from = off.raw as usize;
        bytes_to_str_lossy(&self.bytes, from, from + len as usize)
    }
}

#[inline]
pub fn prefix8_be(s: &[u8]) -> usize {
    let n = s.len();
    if n >= 8 {
        return load_u64_be(s, 0);
    }
    let mut w: usize = 0;
    let mut i: usize = 0;
    while i < n {
        w |= (s[i] as usize) << ((7 - i) * 8);
        i += 1;
    }
    w
}

#[inline]
pub fn cmp_byte_slices(a: &[u8], b: &[u8]) -> Ordering {
    let common: usize = if a.len() < b.len() { a.len() } else { b.len() };
    let mut i: usize = 0;
    while i + 8 <= common {
        let wa = load_u64_be(a, i);
        let wb = load_u64_be(b, i);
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
        if a[i] != b[i] {
            return if a[i] < b[i] {
                Ordering::Less
            } else {
                Ordering::Greater
            };
        }
        i += 1;
    }
    a.len().cmp(&b.len())
}

impl NameSlab {
    #[inline]
    pub fn cmp_at(&self, a_off: NameOff, a_len: u16, b_off: NameOff, b_len: u16) -> Ordering {
        if a_off.raw == b_off.raw && a_len == b_len {
            return Ordering::Equal;
        }
        let ao = a_off.raw as usize;
        let bo = b_off.raw as usize;
        cmp_byte_slices(
            &self.bytes[ao..ao + a_len as usize],
            &self.bytes[bo..bo + b_len as usize],
        )
    }
}

impl NameSlab {
    pub fn push_into(&self, off: NameOff, len: u16, out: &mut Vec<u8>) {
        {
            let from = off.raw as usize;
            out.extend_from_slice(&self.bytes[from..from + len as usize]);
        }
    }
}

impl NameSlab {
    pub fn push_json_raw_into(&self, off: NameOff, len: u16, out: &mut Vec<u8>) {
        {
            let from = off.raw as usize;
            push_json_raw_bytes(out, &self.bytes[from..from + len as usize]);
        }
    }
}

impl NameSlab {
    pub fn contains_ci_at(&self, off: NameOff, len: u16, needle: &str) -> bool {
        if needle.is_empty() {
            return true;
        }
        let hlen = len as usize;
        if needle.len() > hlen {
            return false;
        }
        {
            let raw = &self.bytes[..];
            let base = off.raw as usize;
            for i in 0..(hlen - needle.len() + 1) {
                let ok = 'scan: {
                    for j in 0..needle.len() {
                        if ascii_lower(raw[base + i + j]) != ascii_lower(needle.as_bytes()[j]) {
                            break 'scan false;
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
    } else if mtime as usize > 0xFFFF_FFFF {
        0xFFFF_FFFF
    } else {
        mtime as u32
    }
}

#[derive(Debug)]
pub struct Tree {
    pub root_path: String,
    pub root_raw: Vec<u8>,
    pub follow_root: bool,
    pub root_ino: usize,
    pub nodes: Vec<Node>,
    pub children: Vec<NodeId>,
    pub dirs: Vec<DirMeta>,
    pub names: NameSlab,
    pub diag_errors: Vec<ScanErrDiag>,
    pub devs: Vec<usize>,
    pub dev_index: HashMap<usize, u32>,
    pub hl: HardlinkTable,
    #[cfg_attr(not(test), expect(dead_code, reason = "only tests read it"))]
    pub hl_epoch: u32,
    pub count_links: bool,
    /// The scan followed symlinks, so a file's identity is `(dev, ino)` even when `nlink == 1`.
    pub deref: bool,
    /// Multi-operand scans record every non-directory entry's identity, so a later operand can be
    /// deduplicated against what an earlier one already paid for (GNU `du`'s one-inode-one-count).
    pub track_inodes: bool,
    pub inodes: Vec<TrackedInode>,
    pub file_count: usize,
    pub symlink_count: usize,
    pub dir_count: usize,
    pub error_count: usize,
    pub excluded_count: usize,
}

impl Tree {
    pub fn new(
        root_path: &str,
        root_name: &str,
        root_dev: usize,
        own_dsize: usize,
        own_asize: usize,
        mtime: i64,
    ) -> Tree {
        let mut names = NameSlab::new();
        let (name_off, name_len) = names.push_str(root_name);
        let mut nodes = Vec::with_capacity(256);
        nodes.push(Node {
            dsize: own_dsize,
            asize: own_asize,
            parent: ROOT_ID,
            aux: 0,
            name_off,
            name_len,
            flags: pack_flags(EntryKind::Dir, ExcludeKind::None, 0),
        });
        let mut dirs = Vec::with_capacity(64);
        dirs.push(DirMeta {
            node: ROOT_ID,
            child_start: 0,
            child_len: 0,
            hl_stamp: 0,
            items: 0,
            mtime,
            own_dsize,
            own_asize,
            dev_idx: 0,
            scan_state: SCAN_PENDING,
            ino: 0,
        });
        Tree {
            root_path: root_path.to_string(),
            root_raw: Vec::new(),
            follow_root: false,
            nodes,
            children: Vec::with_capacity(256),
            dirs,
            names,
            diag_errors: Vec::new(),
            devs: vec![root_dev],
            hl: HardlinkTable::new(),
            hl_epoch: 0,
            file_count: 0,
            symlink_count: 0,
            dir_count: 1,
            error_count: 0,
            excluded_count: 0,
            root_ino: 0,
            dev_index: HashMap::new(),
            count_links: false,
            deref: false,
            track_inodes: false,
            inodes: Vec::new(),
        }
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
        let mut bytes = Vec::with_capacity(raw.len());
        bytes.extend_from_slice(raw);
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
    pub fn intern_dev(&mut self, dev: usize) -> u32 {
        if self.dev_index.is_empty() {
            for i in 0..self.devs.len() {
                if self.devs[i] == dev {
                    return i as u32;
                }
            }
            if self.devs.len() < 16 {
                let idx = self.devs.len() as u32;
                self.devs.push(dev);
                return idx;
            }
            for i in 0..self.devs.len() {
                self.dev_index.insert(self.devs[i], i as u32);
            }
        } else if let Some(idx) = self.dev_index.get(&dev).copied() {
            return idx;
        }
        let idx = self.devs.len() as u32;
        self.devs.push(dev);
        self.dev_index.insert(dev, idx);
        idx
    }
}

impl Tree {
    pub fn name_of(&self, id: NodeId) -> String {
        let n = self.nodes[id.raw as usize];
        self.names.get(n.name_off, n.name_len)
    }
}

impl Tree {
    pub fn push_root_raw_into(&self, out: &mut Vec<u8>) {
        if !self.root_raw.is_empty() {
            out.extend_from_slice(&self.root_raw[..]);
        } else {
            out.extend_from_slice(self.root_path.as_bytes());
        }
    }
}

impl Tree {
    pub fn push_raw_leaf_into(&self, id: NodeId, out: &mut Vec<u8>) {
        self.push_name_into(id, out);
    }
}

impl Tree {
    pub fn push_name_into(&self, id: NodeId, out: &mut Vec<u8>) {
        let n = self.nodes[id.raw as usize];
        self.names.push_into(n.name_off, n.name_len, out);
    }
}

impl Tree {
    #[inline]
    pub fn kind_of(&self, id: NodeId) -> EntryKind {
        self.nodes[id.raw as usize].flags.kind()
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
        self.nodes[id.raw as usize].flags.has(FLAG_DELETED)
    }
}

impl Tree {
    #[inline]
    pub fn items_of(&self, id: NodeId) -> usize {
        if self.is_dir(id) {
            self.dirs[self.nodes[id.raw as usize].aux as usize].items
        } else {
            1
        }
    }
}

impl Tree {
    #[inline]
    pub fn bytes_of(&self, id: NodeId, apparent: bool) -> usize {
        let n = self.nodes[id.raw as usize];
        if apparent { n.asize } else { n.dsize }
    }
}

impl Tree {
    pub fn single_child_dir(&self, id: NodeId) -> Option<NodeId> {
        if !self.is_dir(id) {
            return None;
        }
        let dm = self.dirs[self.nodes[id.raw as usize].aux as usize];
        let cs = dm.child_start as usize;
        let mut only_dir: Option<NodeId> = None;
        for i in cs..(cs + dm.child_len as usize) {
            let cid = self.children[i];
            let cn = self.nodes[cid.raw as usize];
            if cn.flags.has(FLAG_DELETED) || !matches!(cn.flags.exclude(), ExcludeKind::None) {
                continue;
            }
            if !matches!(cn.flags.kind(), EntryKind::Dir) || only_dir.is_some() {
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
    pub fn push_path_into(&self, id: NodeId, out: &mut Vec<u8>) {
        self.push_root_raw_into(out);
        if id == ROOT_ID {
            return;
        }
        push_path_sep_if_needed(out);
        self.push_rel_path_into(id, out);
    }
}

impl Tree {
    /// Relative path below `ROOT_ID` without the shared root prefix (for deterministic tie-breaks).
    pub fn push_rel_path_into(&self, id: NodeId, out: &mut Vec<u8>) {
        if id == ROOT_ID {
            return;
        }
        let leaf_n = self.nodes[id.raw as usize];
        if leaf_n.parent == ROOT_ID {
            self.names.push_into(leaf_n.name_off, leaf_n.name_len, out);
            return;
        }
        let mut stack: [u32; 64] = [0; 64];
        let mut depth: usize = 0;
        let mut cur = id;
        while cur != ROOT_ID && depth < 64 {
            stack[depth] = cur.raw;
            depth += 1;
            cur = self.nodes[cur.raw as usize].parent;
        }
        let sep = dir_trail_sep(os::target_os());
        let mut first = true;
        if cur != ROOT_ID {
            let mut overflow: Vec<NodeId> = Vec::new();
            while cur != ROOT_ID {
                overflow.push(cur);
                cur = self.nodes[cur.raw as usize].parent;
            }
            out.reserve((64 + overflow.len()) * 16);
            let mut k = overflow.len();
            while k > 0 {
                k -= 1;
                if !first {
                    out.push(sep);
                }
                first = false;
                self.push_name_into(overflow[k], out);
            }
        } else {
            out.reserve(depth * 16);
        }
        let mut k = depth;
        while k > 0 {
            k -= 1;
            if !first {
                out.push(sep);
            }
            first = false;
            self.push_name_into(NodeId { raw: stack[k] }, out);
        }
    }
}

impl Tree {
    pub fn path_of(&self, id: NodeId) -> String {
        if id == ROOT_ID {
            return self.root_path.clone();
        }
        let mut out = Vec::with_capacity(self.root_path.len() + 64);
        self.push_path_into(id, &mut out);
        bytes_to_str_lossy(&out, 0, out.len())
    }
}

pub fn cmp_nodes_inner(
    t: &Tree,
    a: NodeId,
    b: NodeId,
    key: SortKey,
    order: SortOrder,
    dirs_first: bool,
) -> Ordering {
    let ai = a.raw as usize;
    let bi = b.raw as usize;
    let na = t.nodes[ai];
    let nb = t.nodes[bi];
    if dirs_first {
        let ad = matches!(na.flags.kind(), EntryKind::Dir);
        let bd = matches!(nb.flags.kind(), EntryKind::Dir);
        if ad != bd {
            return if ad {
                Ordering::Less
            } else {
                Ordering::Greater
            };
        }
    }
    let asc = matches!(order, SortOrder::Asc);
    let primary = match key {
        SortKey::Size => {
            if asc {
                na.dsize.cmp(&nb.dsize)
            } else {
                nb.dsize.cmp(&na.dsize)
            }
        }
        SortKey::Apparent => {
            if asc {
                na.asize.cmp(&nb.asize)
            } else {
                nb.asize.cmp(&na.asize)
            }
        }
        SortKey::Count => {
            if asc {
                t.items_of(a).cmp(&t.items_of(b))
            } else {
                t.items_of(b).cmp(&t.items_of(a))
            }
        }
        SortKey::Name => {
            if asc {
                t.names
                    .cmp_at(na.name_off, na.name_len, nb.name_off, nb.name_len)
            } else {
                t.names
                    .cmp_at(nb.name_off, nb.name_len, na.name_off, na.name_len)
            }
        }
    };
    if !matches!(primary, Ordering::Equal) {
        return primary;
    }
    let nc = t
        .names
        .cmp_at(na.name_off, na.name_len, nb.name_off, nb.name_len);
    if !matches!(nc, Ordering::Equal) {
        return nc;
    }
    ai.cmp(&bi)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NodeSortKey {
    pub pri: usize,
    pub pfx: usize,
    pub id: NodeId,
}

pub fn sort_node_key_runs(t: &Tree, ks: &mut [NodeSortKey], key: SortKey, order: SortOrder) {
    let n = ks.len();
    let asc = matches!(order, SortOrder::Asc);
    let mut lo: usize = 0;
    while lo < n {
        let p0 = ks[lo].pri;
        let mut hi = lo + 1;
        while hi < n && ks[hi].pri == p0 {
            hi += 1;
        }
        let rlen = hi - lo;
        if rlen > 1 {
            if rlen >= 64 && !matches!(key, SortKey::Name) {
                {
                    let sl = &mut ks[lo..hi];
                    sl.sort_by_key(|k| k.pfx);
                }
                let mut ql = lo;
                while ql < hi {
                    let f0 = ks[ql].pfx;
                    let mut qh = ql + 1;
                    while qh < hi && ks[qh].pfx == f0 {
                        qh += 1;
                    }
                    if qh - ql > 1 {
                        let sl = &mut ks[ql..qh];
                        sl.sort_unstable_by(|a, b| {
                            cmp_nodes_inner(t, a.id, b.id, key, order, false)
                        });
                    }
                    ql = qh;
                }
            } else {
                let sl = &mut ks[lo..hi];
                sl.sort_unstable_by(|a, b| {
                    if a.pfx != b.pfx {
                        return if (a.pfx < b.pfx) != (matches!(key, SortKey::Name) && !asc) {
                            Ordering::Less
                        } else {
                            Ordering::Greater
                        };
                    }
                    cmp_nodes_inner(t, a.id, b.id, key, order, false)
                });
            }
        }
        lo = hi;
    }
}

impl Tree {
    pub fn sort_ids(&self, ids: &mut [NodeId], key: SortKey, order: SortOrder, dirs_first: bool) {
        let n = ids.len();
        if n < 2 {
            return;
        }
        if n >= 64 && !dirs_first {
            let asc = matches!(order, SortOrder::Asc);
            let nb = &self.names.bytes[..];
            let mut ks = Vec::with_capacity(n);
            for i in 0..n {
                let id = ids[i];
                let nd = self.nodes[id.raw as usize];
                let no = nd.name_off.raw as usize;
                let pfx = prefix8_be(&nb[no..(no + nd.name_len as usize)]);
                let raw_p: usize = match key {
                    SortKey::Size => nd.dsize,
                    SortKey::Apparent => nd.asize,
                    SortKey::Count => self.items_of(id),
                    SortKey::Name => pfx,
                };
                let pri: usize = if asc { raw_p } else { usize::MAX - raw_p };
                ks.push(NodeSortKey { pri, pfx, id });
            }
            ks.sort_by_key(|k| k.pri);
            sort_node_key_runs(self, &mut ks, key, order);
            for i in 0..n {
                ids[i] = ks[i].id;
            }
            return;
        }
        ids.sort_unstable_by(|a, b| cmp_nodes_inner(self, *a, *b, key, order, dirs_first));
    }
}
