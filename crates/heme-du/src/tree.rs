//! The scanned tree: a flat arena of 32-byte nodes, with children stored contiguously.
//! Hard links are charged once, to the lowest directory that contains all of their names.
use crate::sys::Kind;
use std::cmp::Ordering;
use std::collections::{HashMap, HashSet};
use std::hash::{BuildHasherDefault, Hasher};

pub type Id = u32;
pub const ROOT: Id = 0;

pub const HARDLINK: u16 = 0x40;
pub const READ_ERR: u16 = 0x20;
pub const DATALESS: u16 = 0x100;
pub const COMPRESSED: u16 = 0x400;
/// The entry could not even be statted, as opposed to a directory that could not be opened.
pub const STAT_ERR: u16 = 0x800;
pub const DELETED: u16 = 0x1000;

/// Why an entry is listed but not counted.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(u8)]
pub enum Excl {
    None,
    Pattern,
    OtherFs,
    KernFs,
    Firmlink,
    Cache,
    Cycle,
}

const EXCLS: [Excl; 8] = [
    Excl::None,
    Excl::Pattern,
    Excl::OtherFs,
    Excl::KernFs,
    Excl::Firmlink,
    Excl::Cache,
    Excl::Cycle,
    Excl::None,
];

#[derive(Clone, Copy)]
pub struct Flags(pub u16);

impl Flags {
    pub fn new(kind: Kind, excl: Excl, extra: u16) -> Flags {
        Flags(kind as u16 | (excl as u16) << 2 | extra)
    }
    pub fn kind(self) -> Kind {
        match self.0 & 3 {
            0 => Kind::File,
            1 => Kind::Dir,
            2 => Kind::Symlink,
            _ => Kind::Other,
        }
    }
    pub fn excl(self) -> Excl {
        EXCLS[(self.0 >> 2 & 7) as usize]
    }
    pub fn has(self, bit: u16) -> bool {
        self.0 & bit != 0
    }
    /// Whether the entry counts toward totals and listings.
    pub fn live(self) -> bool {
        self.0 & (DELETED | 7 << 2) == 0
    }
}

#[derive(Clone, Copy)]
pub struct Node {
    pub dsize: u64,
    pub asize: u64,
    pub parent: Id,
    /// Directory index, hard link record, or the mtime of any other file.
    pub aux: u32,
    pub name_off: u32,
    pub name_len: u16,
    pub flags: Flags,
}

#[derive(Clone, Copy)]
pub struct Dir {
    pub node: Id,
    pub child_start: u32,
    pub child_len: u32,
    /// Entries the scan counted without keeping a node for them.
    pub hidden: u32,
    pub items: u64,
    pub mtime: i64,
    pub own_dsize: u64,
    pub own_asize: u64,
    pub dev: u64,
    pub ino: u64,
}

/// One inode with possibly several names. Bytes are charged by [`Tree::finalize`].
pub struct Link {
    pub dev: u64,
    pub ino: u64,
    pub nlink: u32,
    pub seen: u32,
    /// The name that shows the bytes: the first one in directory order.
    pub owner: Id,
    /// Index + 1 of the next name in `Tree::names_of`, or 0.
    more: u32,
    pub dsize: u64,
    pub asize: u64,
    pub mtime: i64,
    charged: Option<Id>,
}

/// Mixes `(dev, ino)` pairs, which are sequential and need no flood protection.
#[derive(Default)]
pub struct IdHasher(u64);

impl Hasher for IdHasher {
    fn finish(&self) -> u64 {
        self.0
    }
    fn write(&mut self, bytes: &[u8]) {
        for b in bytes {
            self.write_u64(*b as u64);
        }
    }
    fn write_u64(&mut self, v: u64) {
        let x = (self.0.rotate_left(26) ^ v).wrapping_mul(0x9E37_79B9_7F4A_7C15);
        self.0 = x ^ (x >> 32);
    }
}

pub type IdSet = HashSet<(u64, u64), BuildHasherDefault<IdHasher>>;
type IdMap = HashMap<(u64, u64), u32, BuildHasherDefault<IdHasher>>;

#[derive(Default)]
pub struct Counts {
    pub files: u64,
    pub symlinks: u64,
    pub dirs: u64,
    pub errors: u64,
}

pub struct Tree {
    /// The root exactly as the filesystem spells it.
    pub root: Vec<u8>,
    pub follow_root: bool,
    /// Identity of a root that is not a directory.
    pub root_id: (u64, u64),
    pub nodes: Vec<Node>,
    pub children: Vec<Id>,
    pub dirs: Vec<Dir>,
    pub names: Vec<u8>,
    pub errors: Vec<(Vec<u8>, i32)>,
    pub links: Vec<Link>,
    link_index: IdMap,
    link_names: Vec<(Id, u32)>,
    /// Every counted file's identity, kept only when several operands are deduplicated.
    pub inodes: Vec<(u64, u64, Id)>,
    pub count: Counts,
    /// Rows that match the filters but have no node.
    pub hidden_rows: u64,
    /// Extensions of the entries without a node.
    pub hidden_exts: crate::report::Exts,
}

pub fn clamp_mtime(t: i64) -> u32 {
    t.clamp(0, u32::MAX as i64) as u32
}

impl Tree {
    pub fn new(root: &[u8], dsize: u64, asize: u64, mtime: i64, dev: u64, ino: u64) -> Tree {
        let mut t = Tree {
            root: root.to_vec(),
            follow_root: false,
            root_id: (dev, ino),
            nodes: vec![],
            children: vec![],
            dirs: vec![Dir {
                node: ROOT,
                child_start: 0,
                child_len: 0,
                hidden: 0,
                items: 0,
                mtime,
                own_dsize: dsize,
                own_asize: asize,
                dev,
                ino,
            }],
            names: vec![],
            errors: vec![],
            links: vec![],
            link_index: IdMap::default(),
            link_names: vec![],
            inodes: vec![],
            count: Counts {
                dirs: 1,
                ..Counts::default()
            },
            hidden_rows: 0,
            hidden_exts: Default::default(),
        };
        t.push(
            ROOT,
            root,
            dsize,
            asize,
            0,
            Flags::new(Kind::Dir, Excl::None, 0),
        );
        t
    }

    /// Adds a node without linking it into its parent's children.
    pub fn push(
        &mut self,
        parent: Id,
        name: &[u8],
        dsize: u64,
        asize: u64,
        aux: u32,
        flags: Flags,
    ) -> Id {
        let id = self.nodes.len() as Id;
        let name_off = self.names.len() as u32;
        let name = &name[..crate::fmt::clamp_utf8(name, u16::MAX as usize)];
        self.names.extend_from_slice(name);
        self.nodes.push(Node {
            dsize,
            asize,
            parent,
            aux,
            name_off,
            name_len: name.len() as u16,
            flags,
        });
        id
    }

    pub fn node(&self, id: Id) -> &Node {
        &self.nodes[id as usize]
    }

    fn node_mut(&mut self, id: Id) -> &mut Node {
        &mut self.nodes[id as usize]
    }

    pub fn name(&self, id: Id) -> &[u8] {
        let n = self.node(id);
        let at = n.name_off as usize;
        &self.names[at..at + n.name_len as usize]
    }

    pub fn is_dir(&self, id: Id) -> bool {
        self.node(id).flags.kind() == Kind::Dir
    }

    /// The directory record of `id`, which must be a directory.
    pub fn dir(&self, id: Id) -> &Dir {
        &self.dirs[self.node(id).aux as usize]
    }

    pub fn kids(&self, id: Id) -> &[Id] {
        if !self.is_dir(id) {
            return &[];
        }
        let d = self.dir(id);
        &self.children[d.child_start as usize..][..d.child_len as usize]
    }

    pub fn items(&self, id: Id) -> u64 {
        if self.is_dir(id) {
            self.dir(id).items
        } else {
            1
        }
    }

    pub fn size(&self, id: Id, apparent: bool) -> u64 {
        let n = self.node(id);
        if apparent { n.asize } else { n.dsize }
    }

    pub fn depth(&self, mut id: Id) -> u64 {
        let mut d = 0;
        while id != ROOT {
            id = self.node(id).parent;
            d += 1;
        }
        d
    }

    /// Appends the path below the root, without the root itself.
    pub fn put_rel(&self, id: Id, out: &mut Vec<u8>) {
        if id == ROOT {
            return;
        }
        // Filled from the leaf backwards so that no ancestor list is needed.
        let mut len = 0;
        let mut cur = id;
        while cur != ROOT {
            len += self.node(cur).name_len as usize + 1;
            cur = self.node(cur).parent;
        }
        let start = out.len();
        out.resize(start + len - 1, b'/');
        let mut end = out.len();
        cur = id;
        while cur != ROOT {
            let name = self.name(cur);
            out[end - name.len()..end].copy_from_slice(name);
            end = (end - name.len()).saturating_sub(1);
            cur = self.node(cur).parent;
        }
    }

    pub fn put_path(&self, id: Id, out: &mut Vec<u8>) {
        out.extend_from_slice(&self.root);
        if id != ROOT {
            if out.last().is_some_and(|b| *b != b'/') {
                out.push(b'/');
            }
            self.put_rel(id, out);
        }
    }

    pub fn path(&self, id: Id) -> Vec<u8> {
        let mut v = vec![];
        self.put_path(id, &mut v);
        v
    }

    /// Records one name of a hard-linked inode and returns its record index.
    pub fn add_link(&mut self, id: Id, key: (u64, u64), nlink: u32, size: (u64, u64), mtime: i64) {
        let next = self.links.len() as u32;
        let rec = *self.link_index.entry(key).or_insert(next);
        if rec == next {
            self.links.push(Link {
                dev: key.0,
                ino: key.1,
                nlink,
                seen: 0,
                owner: id,
                more: 0,
                dsize: size.0,
                asize: size.1,
                mtime,
                charged: None,
            });
        }
        let l = &mut self.links[rec as usize];
        l.seen += 1;
        if l.seen > 1 {
            self.link_names.push((id, l.more));
            l.more = self.link_names.len() as u32;
        }
        let n = self.node_mut(id);
        n.aux = rec;
        n.flags.0 |= HARDLINK;
        // Every name shows 0 until one of them is chosen as the owner.
        (n.dsize, n.asize) = (0, 0);
    }

    fn live_names(&self, rec: usize) -> impl Iterator<Item = Id> + '_ {
        let l = &self.links[rec];
        let mut at = l.more;
        std::iter::once(l.owner)
            .chain(std::iter::from_fn(move || {
                let (id, next) = *self.link_names.get((at as usize).checked_sub(1)?)?;
                at = next;
                Some(id)
            }))
            .filter(|id| !self.node(*id).flags.has(DELETED))
    }

    /// Adds each directory's own totals to its ancestors. Parents precede their children.
    pub fn roll_up(&mut self) {
        for i in (1..self.dirs.len()).rev() {
            let (id, items) = (self.dirs[i].node, self.dirs[i].items);
            let n = *self.node(id);
            if !n.flags.live() {
                continue;
            }
            let p = self.node_mut(n.parent);
            p.dsize = p.dsize.saturating_add(n.dsize);
            p.asize = p.asize.saturating_add(n.asize);
            let pd = p.aux as usize;
            self.dirs[pd].items += items;
        }
    }

    /// Chooses each inode's owner and charges its bytes. Call once, after [`Tree::roll_up`].
    pub fn finalize(&mut self) {
        let ranks = if self.link_names.is_empty() {
            vec![]
        } else {
            self.ranks()
        };
        for rec in 0..self.links.len() {
            if self.links[rec].seen > 1 {
                let owner = self.live_names(rec).min_by_key(|id| ranks[*id as usize]);
                self.set_owner(rec, owner);
            }
            self.charge(rec);
        }
    }

    /// Makes `owner` the first name of the chain, swapping it with the previous one.
    fn set_owner(&mut self, rec: usize, owner: Option<Id>) {
        let (Some(new), old) = (owner, self.links[rec].owner) else {
            return;
        };
        if new == old {
            return;
        }
        let mut at = self.links[rec].more;
        while at > 0 {
            let e = &mut self.link_names[at as usize - 1];
            if e.0 == new {
                e.0 = old;
                break;
            }
            at = e.1;
        }
        self.links[rec].owner = new;
    }

    fn charge(&mut self, rec: usize) {
        let mut lca = None;
        for id in self.live_names(rec) {
            let p = self.node(id).parent;
            lca = Some(lca.map_or(p, |l| self.common_dir(l, p)));
        }
        let l = &mut self.links[rec];
        l.charged = lca;
        let (owner, d, a) = (l.owner, l.dsize, l.asize);
        if let Some(dir) = lca {
            self.add_up(dir, d, a);
            let n = self.node_mut(owner);
            (n.dsize, n.asize) = (d, a);
        }
    }

    fn uncharge(&mut self, rec: usize) {
        let l = &mut self.links[rec];
        let (d, a) = (l.dsize, l.asize);
        if let Some(dir) = l.charged.take() {
            self.sub_up(dir, d, a, 0);
        }
    }

    /// Each node's position in a serial depth-first walk, which is the order `du` counts in.
    fn ranks(&self) -> Vec<u32> {
        let mut ranks = vec![0; self.nodes.len()];
        let mut next = 0;
        let mut stack = vec![(ROOT, 0)];
        while let Some((dir, i)) = stack.last_mut() {
            let Some(&kid) = self.kids(*dir).get(*i) else {
                stack.pop();
                continue;
            };
            *i += 1;
            next += 1;
            ranks[kid as usize] = next;
            if self.is_dir(kid) {
                stack.push((kid, 0));
            }
        }
        ranks
    }

    fn common_dir(&self, mut a: Id, mut b: Id) -> Id {
        if a == b {
            return a;
        }
        let (mut da, mut db) = (self.depth(a), self.depth(b));
        while a != b {
            if da >= db {
                a = self.node(a).parent;
                da = da.saturating_sub(1);
            } else {
                b = self.node(b).parent;
                db -= 1;
            }
        }
        a
    }

    fn add_up(&mut self, mut dir: Id, d: u64, a: u64) {
        loop {
            let n = self.node_mut(dir);
            n.dsize = n.dsize.saturating_add(d);
            n.asize = n.asize.saturating_add(a);
            if dir == ROOT {
                return;
            }
            dir = n.parent;
        }
    }

    fn sub_up(&mut self, mut dir: Id, d: u64, a: u64, items: u64) {
        loop {
            let n = self.node_mut(dir);
            n.dsize = n.dsize.saturating_sub(d);
            n.asize = n.asize.saturating_sub(a);
            let (aux, parent) = (n.aux as usize, n.parent);
            let it = &mut self.dirs[aux].items;
            *it = it.saturating_sub(items);
            if dir == ROOT {
                return;
            }
            dir = parent;
        }
    }

    /// Marks one node deleted and takes it out of the counters, but not out of its ancestors.
    fn drop_node(&mut self, id: Id) {
        let n = *self.node(id);
        self.node_mut(id).flags.0 |= DELETED;
        if !n.flags.live() {
            return;
        }
        let c = match n.flags.kind() {
            Kind::File => &mut self.count.files,
            Kind::Symlink => &mut self.count.symlinks,
            Kind::Dir => &mut self.count.dirs,
            Kind::Other => return,
        };
        *c = c.saturating_sub(1);
    }

    fn remove_leaf(&mut self, id: Id) {
        let n = *self.node(id);
        self.drop_node(id);
        if !n.flags.live() {
            return;
        }
        if n.flags.has(HARDLINK) {
            let rec = n.aux as usize;
            self.sub_up(n.parent, 0, 0, 1);
            self.uncharge(rec);
            if self.links[rec].owner == id {
                // Any survivor will do; re-ranking the tree per deleted name would be quadratic.
                let next = self.live_names(rec).next();
                self.set_owner(rec, next);
            }
            self.charge(rec);
        } else {
            self.sub_up(n.parent, n.dsize, n.asize, 1);
        }
        let n = self.node_mut(id);
        (n.dsize, n.asize) = (0, 0);
    }

    /// Every live node at or below `top`, parents first.
    fn subtree(&self, top: Id) -> Vec<Id> {
        let mut out = vec![top];
        let mut i = 0;
        while let Some(&id) = out.get(i) {
            i += 1;
            let kids = self.kids(id).iter().copied();
            out.extend(kids.filter(|k| !self.node(*k).flags.has(DELETED)));
        }
        out
    }

    /// Takes a deleted entry out of the tree, moving shared bytes to the surviving names.
    pub fn delete(&mut self, top: Id) {
        if top == ROOT || self.node(top).flags.has(DELETED) {
            return;
        }
        for id in self.subtree(top).into_iter().rev() {
            if self.is_dir(id) {
                let (n, d) = (*self.node(id), *self.dir(id));
                self.drop_node(id);
                if n.flags.live() {
                    self.sub_up(n.parent, d.own_dsize, d.own_asize, 1);
                }
            } else {
                self.remove_leaf(id);
            }
        }
    }

    /// Hides one file that an earlier operand already counted.
    fn hide_leaf(&mut self, id: Id) {
        let n = *self.node(id);
        self.sub_up(n.parent, 0, 0, 1);
        self.drop_node(id);
        let n = self.node_mut(id);
        (n.dsize, n.asize) = (0, 0);
    }

    /// Hides every file and directory that earlier operands already counted, then records the
    /// identities found here.
    pub fn dedupe(&mut self, files: &mut IdSet, dirs: &mut IdSet) {
        if !self.is_dir(ROOT) {
            if self.root_id.1 != 0 {
                files.insert(self.root_id);
            }
            return;
        }
        for rec in 0..self.links.len() {
            if files.contains(&(self.links[rec].dev, self.links[rec].ino)) {
                self.uncharge(rec);
                for id in self.live_names(rec).collect::<Vec<_>>() {
                    self.hide_leaf(id);
                }
            }
        }
        for (dev, ino, id) in std::mem::take(&mut self.inodes) {
            let n = *self.node(id);
            if n.flags.has(DELETED | HARDLINK) {
                self.inodes.push((dev, ino, id));
                continue;
            }
            if files.contains(&(dev, ino)) {
                self.sub_up(n.parent, n.dsize, n.asize, 0);
                self.hide_leaf(id);
            }
            self.inodes.push((dev, ino, id));
        }
        files.extend(self.links.iter().map(|l| (l.dev, l.ino)));
        files.extend(self.inodes.iter().map(|i| (i.0, i.1)));
        for i in 1..self.dirs.len() {
            let d = self.dirs[i];
            let n = *self.node(d.node);
            if d.ino == 0 || n.flags.has(DELETED) || !dirs.contains(&(d.dev, d.ino)) {
                continue;
            }
            let all = self.subtree(d.node);
            let live = all.iter().filter(|i| self.node(**i).flags.live()).count();
            self.sub_up(n.parent, n.dsize, n.asize, live as u64);
            for id in all {
                self.drop_node(id);
            }
        }
        dirs.extend(
            self.dirs
                .iter()
                .filter(|d| d.ino != 0)
                .map(|d| (d.dev, d.ino)),
        );
    }

    /// The only live child of a directory when that child is itself a directory.
    pub fn only_child_dir(&self, id: Id) -> Option<Id> {
        if self.dir(id).hidden > 0 {
            return None;
        }
        let mut live = self.kids(id).iter().filter(|k| self.node(**k).flags.live());
        let first = *live.next()?;
        (live.next().is_none() && self.is_dir(first)).then_some(first)
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Sort {
    Size,
    Apparent,
    Name,
    Count,
}

impl Tree {
    /// Order of the interactive browser and of `--tree`.
    pub fn sort_kids(&self, ids: &mut [Id], key: Sort, desc: bool, dirs_first: bool) {
        ids.sort_unstable_by(|&a, &b| {
            let group = self.is_dir(b).cmp(&self.is_dir(a));
            if dirs_first && group != Ordering::Equal {
                return group;
            }
            let primary = match key {
                Sort::Size => self.size(a, false).cmp(&self.size(b, false)),
                Sort::Apparent => self.size(a, true).cmp(&self.size(b, true)),
                Sort::Count => self.items(a).cmp(&self.items(b)),
                Sort::Name => self.name(a).cmp(self.name(b)),
            };
            (if desc { primary.reverse() } else { primary })
                .then_with(|| self.name(a).cmp(self.name(b)))
                .then(a.cmp(&b))
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// root(1) { a(1) { x, s1 }, b(1) { s2 } } where s1 and s2 are one 100-byte inode.
    fn sample() -> Tree {
        let mut t = Tree::new(b"r", 1, 0, 0, 9, 1);
        let dir = |t: &mut Tree, name: &[u8], ino| {
            let aux = t.dirs.len() as u32;
            let id = t.push(ROOT, name, 1, 0, aux, Flags::new(Kind::Dir, Excl::None, 0));
            t.dirs.push(Dir {
                node: id,
                own_dsize: 1,
                ino,
                items: 0,
                ..t.dirs[0]
            });
            t.count.dirs += 1;
            id
        };
        let (a, b) = (dir(&mut t, b"a", 2), dir(&mut t, b"b", 3));
        let file = Flags::new(Kind::File, Excl::None, 0);
        let x = t.push(a, b"x", 10, 5, 0, file);
        // The later name is seen first, as can happen in a parallel walk.
        let s2 = t.push(b, b"s2", 100, 50, 0, file);
        t.add_link(s2, (9, 7), 2, (100, 50), 0);
        let s1 = t.push(a, b"s1", 100, 50, 0, file);
        t.add_link(s1, (9, 7), 2, (100, 50), 0);
        t.count.files = 3;
        t.children = vec![a, b, x, s1, s2];
        for (d, start, len, items) in [(0, 0, 2, 2), (1, 2, 2, 2), (2, 4, 1, 1)] {
            let d = &mut t.dirs[d];
            (d.child_start, d.child_len, d.items) = (start, len, items);
        }
        t.nodes[a as usize].dsize += 10;
        t.roll_up();
        t.finalize();
        t
    }

    fn sizes(t: &Tree) -> Vec<u64> {
        (0..t.nodes.len() as Id).map(|i| t.size(i, false)).collect()
    }

    #[test]
    fn shared_bytes_go_to_the_common_parent_and_the_first_name() {
        let t = sample();
        assert_eq!(sizes(&t), [113, 11, 1, 10, 0, 100]);
        assert_eq!(t.dirs[0].items, 5);
        assert_eq!(t.path(5), b"r/a/s1");
    }

    #[test]
    fn deleting_names_moves_then_drops_the_bytes() {
        let mut t = sample();
        t.delete(5);
        assert_eq!(sizes(&t), [113, 11, 101, 10, 100, 0]);
        t.delete(2);
        assert_eq!(t.size(ROOT, false), 12);
        assert_eq!((t.count.files, t.count.dirs, t.dirs[0].items), (1, 2, 2));
    }

    #[test]
    fn earlier_operands_are_not_counted_again() {
        let mut t = sample();
        let mut files = IdSet::from_iter([(9, 7)]);
        let mut dirs = IdSet::from_iter([(9, 3)]);
        t.dedupe(&mut files, &mut dirs);
        assert_eq!(t.size(ROOT, false), 12);
        assert_eq!((t.count.files, t.count.dirs, t.dirs[0].items), (1, 2, 2));
        assert!(dirs.contains(&(9, 1)) && dirs.contains(&(9, 2)));
    }
}
