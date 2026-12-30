//! The subset of Blood's `std/btree/btree.blood` used by walk and Markdown.
use crate::U32x8;
use std::borrow::Borrow;
use std::cmp::Ordering;
use std::mem::replace;

const STRIDE: usize = 32;
const MIN: usize = STRIDE / 2 - 1;
const NONE: u32 = u32::MAX;

#[derive(Clone, Debug)]
struct Node<K> {
    keys: Vec<K>,
    child_off: u32,
}

#[derive(Default)]
struct Path {
    nodes: [u32; 16],
    indices: [u8; 16],
    depth: usize,
}

impl Path {
    fn push(&mut self, id: usize, index: usize) {
        self.nodes[self.depth] = id as u32;
        self.indices[self.depth] = index as u8;
        self.depth += 1;
    }
    fn pop(&mut self) -> Option<(usize, usize)> {
        self.depth = self.depth.checked_sub(1)?;
        Some((
            self.nodes[self.depth] as usize,
            self.indices[self.depth] as usize,
        ))
    }
}

/// Each node owns a fixed block of value indices. Only internal nodes need child blocks.
#[derive(Clone, Debug)]
pub struct BTreeMap<K, V> {
    nodes: Vec<Node<K>>,
    free: Vec<u32>,
    node_vals: Vec<u32>,
    node_children: Vec<u32>,
    free_children: Vec<u32>,
    values: Vec<V>,
    val_node: Vec<u32>,
    root: u32,
}

fn slab_insert(s: &mut [u32], base: usize, len: usize, at: usize, val: u32) {
    s.copy_within(base + at..base + len, base + at + 1);
    s[base + at] = val;
}

fn slab_remove(s: &mut [u32], base: usize, len: usize, at: usize) -> u32 {
    let old = s[base + at];
    s.copy_within(base + at + 1..base + len, base + at);
    old
}

#[inline(always)]
fn search<K: Borrow<Q>, Q: Ord + ?Sized>(keys: &[K], key: &Q) -> Result<usize, usize> {
    // Shar steps for narrow keys (Markdown delimiter lengths). At most 31 live keys.
    if size_of::<K>() <= 8 && !keys.is_empty() {
        let n = keys.len();
        let mut base = 0;
        macro_rules! steps {
            ($width:literal, $($step:literal),+) => {{
                let d = n - $width;
                if keys[d].borrow() <= key { base = d; }
                $(if keys[base + $step].borrow() <= key { base += $step; })+
            }};
        }
        if n >= 16 {
            steps!(16, 8, 4, 2, 1);
        } else if n >= 8 {
            steps!(8, 4, 2, 1);
        } else if n >= 4 {
            steps!(4, 2, 1);
        } else if n >= 2 {
            steps!(2, 1);
        }
        return match keys[base].borrow().cmp(key) {
            Ordering::Equal => Ok(base),
            Ordering::Less => Err(base + 1),
            Ordering::Greater => Err(base),
        };
    }
    let (mut lo, mut hi) = (0, keys.len());
    while lo < hi {
        let mid = lo + ((hi - lo) >> 1);
        match keys[mid].borrow().cmp(key) {
            Ordering::Less => lo = mid + 1,
            Ordering::Greater => hi = mid,
            Ordering::Equal => return Ok(mid),
        }
    }
    Err(lo)
}

impl<K: Ord, V> Default for BTreeMap<K, V> {
    fn default() -> Self {
        Self::new()
    }
}

impl<K: Ord, V> BTreeMap<K, V> {
    pub fn new() -> Self {
        Self {
            nodes: vec![],
            free: vec![],
            node_vals: vec![],
            node_children: vec![],
            free_children: vec![],
            values: vec![],
            val_node: vec![],
            root: NONE,
        }
    }
    pub fn clear(&mut self) {
        self.nodes.clear();
        self.free.clear();
        self.node_vals.clear();
        self.node_children.clear();
        self.free_children.clear();
        self.values.clear();
        self.val_node.clear();
        self.root = NONE;
    }
    pub fn contains(&self, key: &K) -> bool {
        self.get_view(key).is_some()
    }
    pub fn is_empty(&self) -> bool {
        self.root == NONE
    }
    pub fn len(&self) -> u64 {
        self.values.len() as u64
    }

    fn alloc_node(&mut self, reserve: bool) -> usize {
        if let Some(id) = self.free.pop() {
            return id as usize;
        }
        let id = self.nodes.len();
        assert!(id < NONE as usize);
        self.nodes.reserve(2);
        self.nodes.push(Node {
            keys: Vec::with_capacity(if reserve { STRIDE } else { 0 }),
            child_off: NONE,
        });
        self.node_vals.extend_from_slice(&[0; STRIDE]);
        id
    }
    fn alloc_children(&mut self, id: usize) -> usize {
        let off = self.free_children.pop().unwrap_or_else(|| {
            let off = self.node_children.len();
            assert!(off + STRIDE < NONE as usize);
            self.node_children.extend_from_slice(&[0; STRIDE]);
            off as u32
        });
        self.nodes[id].child_off = off;
        off as usize
    }
    fn free_node(&mut self, id: usize) {
        let node = &mut self.nodes[id];
        node.keys.clear();
        if node.child_off != NONE {
            self.free_children.push(replace(&mut node.child_off, NONE));
        }
        self.free.push(id as u32);
    }
    pub fn get_view<Q: Ord + ?Sized>(&self, key: &Q) -> Option<&V>
    where
        K: Borrow<Q>,
    {
        let mut cur = self.root;
        while cur != NONE {
            let node = &self.nodes[cur as usize];
            match search(&node.keys, key) {
                Ok(i) => {
                    return Some(&self.values[self.node_vals[cur as usize * STRIDE + i] as usize]);
                }
                Err(_) if node.child_off == NONE => break,
                Err(i) => cur = self.node_children[node.child_off as usize + i],
            }
        }
        None
    }
    pub fn get_cloned<Q: Ord + ?Sized>(&self, key: &Q) -> Option<V>
    where
        K: Borrow<Q>,
        V: Clone,
    {
        self.get_view(key).cloned()
    }
    fn insert_slot(&mut self, id: usize, pos: usize, key: K, vid: u32) {
        let keys = &mut self.nodes[id].keys;
        slab_insert(&mut self.node_vals, id * STRIDE, keys.len(), pos, vid);
        keys.insert(pos, key);
        self.val_node[vid as usize] = id as u32;
    }
    pub fn insert(&mut self, key: K, value: V) {
        if self.root == NONE {
            self.root = self.alloc_node(false) as u32;
        }
        let mut id = self.root as usize;
        let mut path = Path::default();
        let pos = loop {
            let node = &self.nodes[id];
            match search(&node.keys, &key) {
                Ok(i) => {
                    self.values[self.node_vals[id * STRIDE + i] as usize] = value;
                    return;
                }
                Err(i) if node.child_off == NONE => break i,
                Err(i) => {
                    path.push(id, i);
                    id = self.node_children[node.child_off as usize + i] as usize;
                }
            }
        };
        let vid = u32::try_from(self.values.len()).unwrap();
        self.values.reserve(2);
        self.values.push(value);
        self.val_node.push(id as u32);
        self.insert_slot(id, pos, key, vid);
        if self.nodes[id].keys.len() == STRIDE {
            self.finish_split(id, path);
        }
    }

    /// Propagate the median upward, keeping the extra (33rd) child outside the slab.
    #[cold]
    fn finish_split(&mut self, mut left: usize, mut path: Path) {
        let (mut child_pos, mut child) = (0, NONE);
        loop {
            let right = self.alloc_node(true);
            let start = MIN + 1;
            let [l, r] = self.nodes.get_disjoint_mut([left, right]).unwrap();
            r.keys.extend(l.keys.drain(start..));
            let key = l.keys.pop().unwrap();
            let lv = left * STRIDE;
            let rv = right * STRIDE;
            self.node_vals.copy_within(lv + start..lv + STRIDE, rv);
            let vid = self.node_vals[lv + MIN];
            for &v in &self.node_vals[rv..rv + STRIDE - start] {
                self.val_node[v as usize] = right as u32;
            }
            if l.child_off != NONE {
                let lc = l.child_off as usize;
                let rc = self.alloc_children(right);
                if child_pos < start {
                    self.node_children.copy_within(lc + MIN..lc + STRIDE, rc);
                    slab_insert(&mut self.node_children, lc, MIN, child_pos, child);
                } else {
                    self.node_children.copy_within(lc + start..lc + STRIDE, rc);
                    slab_insert(
                        &mut self.node_children,
                        rc,
                        STRIDE - start,
                        child_pos - start,
                        child,
                    );
                }
            }
            let Some((parent, i)) = path.pop() else {
                let root = self.alloc_node(true);
                let off = self.alloc_children(root);
                self.insert_slot(root, 0, key, vid);
                self.node_children[off..off + 2].copy_from_slice(&[left as u32, right as u32]);
                self.root = root as u32;
                return;
            };
            self.insert_slot(parent, i, key, vid);
            let p = &self.nodes[parent];
            if p.keys.len() < STRIDE {
                slab_insert(
                    &mut self.node_children,
                    p.child_off as usize,
                    p.keys.len(),
                    i + 1,
                    right as u32,
                );
                return;
            }
            (left, child_pos, child) = (parent, i + 1, right as u32);
        }
    }

    fn take_slot(&mut self, id: usize, i: usize) -> (K, u32) {
        let keys = &mut self.nodes[id].keys;
        let vid = slab_remove(&mut self.node_vals, id * STRIDE, keys.len(), i);
        (keys.remove(i), vid)
    }
    fn replace_slot(&mut self, id: usize, i: usize, (key, vid): (K, u32)) -> (K, u32) {
        self.val_node[vid as usize] = id as u32;
        (
            replace(&mut self.nodes[id].keys[i], key),
            replace(&mut self.node_vals[id * STRIDE + i], vid),
        )
    }
    fn remove_val(&mut self, vid: u32) -> V {
        let last = self.values.len() - 1;
        if vid as usize != last {
            let owner = self.val_node[last] as usize;
            let base = owner * STRIDE;
            // A stale copy beyond the live prefix cannot precede the live index.
            let needle = U32x8::splat(last as u32);
            let lanes = |at| U32x8::load(&self.node_vals, base + at).eq(needle).bitmask();
            let mask = lanes(0) | lanes(8) << 8 | lanes(16) << 16 | lanes(24) << 24;
            let pos = mask.trailing_zeros() as usize;
            assert!(pos < self.nodes[owner].keys.len());
            self.node_vals[base + pos] = vid;
        }
        self.val_node.swap_remove(vid as usize);
        self.values.swap_remove(vid as usize)
    }
    pub fn remove(&mut self, key: &K) -> Option<V> {
        if self.root == NONE {
            return None;
        }
        let mut id = self.root as usize;
        let mut path = Path::default();
        let hit = loop {
            let node = &self.nodes[id];
            match search(&node.keys, key) {
                Ok(i) => break i,
                Err(_) if node.child_off == NONE => return None,
                Err(i) => {
                    path.push(id, i);
                    id = self.node_children[node.child_off as usize + i] as usize;
                }
            }
        };
        let (_, vid) = if self.nodes[id].child_off == NONE {
            self.take_slot(id, hit)
        } else {
            // Replace an internal match with the predecessor in its left subtree.
            let target = id;
            let mut idx = hit;
            while self.nodes[id].child_off != NONE {
                path.push(id, idx);
                id = self.node_children[self.nodes[id].child_off as usize + idx] as usize;
                idx = self.nodes[id].keys.len();
            }
            let pred = self.take_slot(id, idx - 1);
            self.replace_slot(target, hit, pred)
        };
        let old = self.remove_val(vid);
        let len = self.nodes[id].keys.len();
        if len == 0 || (path.depth > 0 && len < MIN) {
            self.rebalance(id, path);
        }
        Some(old)
    }

    #[cold]
    fn rebalance(&mut self, mut id: usize, mut path: Path) {
        while let Some((parent, i)) = path.pop() {
            let len = self.nodes[id].keys.len();
            if len >= MIN {
                return;
            }
            let off = self.nodes[parent].child_off as usize;
            let n = self.nodes[parent].keys.len();
            // Borrow from the left first, then the right, rotating through the separator.
            for left in [true, false] {
                if (left && i == 0) || (!left && i == n) {
                    continue;
                }
                let other = self.node_children[off + if left { i - 1 } else { i + 1 }] as usize;
                let count = self.nodes[other].keys.len();
                if count <= MIN {
                    continue;
                }
                let slot = self.take_slot(other, if left { count - 1 } else { 0 });
                let (key, vid) = self.replace_slot(parent, if left { i - 1 } else { i }, slot);
                self.insert_slot(id, if left { 0 } else { len }, key, vid);
                if self.nodes[other].child_off != NONE {
                    let from = self.nodes[other].child_off as usize;
                    let to = self.nodes[id].child_off as usize;
                    let child = slab_remove(
                        &mut self.node_children,
                        from,
                        count + 1,
                        if left { count } else { 0 },
                    );
                    slab_insert(
                        &mut self.node_children,
                        to,
                        len + 1,
                        if left { 0 } else { len + 1 },
                        child,
                    );
                }
                return;
            }
            // Merge right into left, retaining the freed node's key allocation.
            let sep = i.saturating_sub(1);
            let left = self.node_children[off + sep] as usize;
            let right = slab_remove(&mut self.node_children, off, n + 1, sep + 1) as usize;
            let (key, vid) = self.take_slot(parent, sep);
            self.insert_slot(left, self.nodes[left].keys.len(), key, vid);
            let [l, r] = self.nodes.get_disjoint_mut([left, right]).unwrap();
            let start = l.keys.len();
            let count = r.keys.len();
            let rv = right * STRIDE;
            for &v in &self.node_vals[rv..rv + count] {
                self.val_node[v as usize] = left as u32;
            }
            self.node_vals
                .copy_within(rv..rv + count, left * STRIDE + start);
            if l.child_off != NONE {
                let rc = r.child_off as usize;
                self.node_children
                    .copy_within(rc..rc + count + 1, l.child_off as usize + start);
            }
            l.keys.append(&mut r.keys);
            self.free_node(right);
            id = parent;
        }
        if self.nodes[id].keys.is_empty() {
            let off = self.nodes[id].child_off;
            self.root = if off == NONE {
                NONE
            } else {
                self.node_children[off as usize]
            };
            self.free_node(id);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::OsPath;

    #[test]
    fn simd_swap_remove_across_slab_lanes_and_stale_tail_slots() {
        let mut m = BTreeMap::new();
        for i in 0..31u64 {
            m.insert(i * 10, i * 100 + 7);
        }
        assert_eq!(m.nodes.len(), 1);
        for i in 0..31u64 {
            assert_eq!(m.remove(&(i * 10)), Some(i * 100 + 7));
        }
        assert_eq!(m.len(), 0);
        for i in 0..96u64 {
            let k = (i * 37) % 96;
            m.insert(k, k + 1);
        }
        for i in 0..96u64 {
            let k = (i * 53) % 96;
            assert_eq!(m.remove(&k), Some(k + 1));
        }
        assert_eq!(m.len(), 0);
    }

    #[test]
    fn ancestor_paths_split_merge_and_reuse_internal_nodes() {
        let mut m = BTreeMap::new();
        let key = |i: u32| OsPath::from_bytes(&i.to_be_bytes());
        for round in 0..2 {
            for i in 0..8192 {
                let k = (i * 37) % 8192;
                m.insert(key(k), i);
                m.insert(key(k), k + round);
            }
            assert_eq!(m.len(), 8192);
            for i in 0..8192 {
                let k = (i * 53) % 8192;
                assert_eq!(m.get_cloned(&key(k)), Some(k + round));
                assert_eq!(m.remove(&key(k)), Some(k + round));
                assert_eq!(m.remove(&key(k)), None);
            }
            assert_eq!(m.root, NONE);
            assert_eq!(m.free.len(), m.nodes.len());
            assert_eq!(m.free_children.len() * STRIDE, m.node_children.len());
        }
    }
}
