//! Kernel: AhoCorasick.find_plain steps 4 bytes per iteration with speculative masked dense-table loads and a cold fallback for sparse targets.
//! Reference: pkg/regex/aho_tests.blood#ref_aho_find
//! Test: pkg/regex/aho_tests.blood#aho partial-dense plain scan matches brute-force oracle
//! Aho–Corasick scanning for a **wide** literal alternation: the `65+`-arm case `Teddy`'s
//! `2..=64` bucket tables cannot reach. A 5,000-arm `tok0000|…|tok4999` used to fall through to
//! the PikeVM, which steps every arm at every byte; this automaton steps the bytes once and reports
//! the leftmost-first arm that matches, so a 4 MB scan costs milliseconds instead of seconds.
use crate::*;

/// Sentinel for absent trie edges, outputs, and output links (node and edge ids are `u32`).
pub(crate) const AC_NONE: u32 = u32::MAX;

/// Most distinct first bytes a pattern may have and still take the `mask64` block skip; above
/// this the scan steps every byte and the skip would cost more than it saves.
pub(crate) const AC_SKIP_MAX: u8 = 3;

/// How many dense 256-wide goto rows the build fills, for the shallowest trie states in BFS order
/// (`4096` rows of `256` `u32`s is 4 MiB). Deep enough that a shared-prefix trie answers every
/// byte of a non-matching scan in one lookup, short enough that a wide 50k-arm trie's table is a
/// few milliseconds of array copies instead of millions of edge walks.
pub(crate) const AC_DENSE_ROWS_MAX: usize = 4096;

/// One trie node: its `(byte, child)` edges as a singly linked list (`AC_NONE` ends it), its
/// failure link, the head of its output list, and the nearest failure ancestor that has outputs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct AcNode {
    pub(crate) head: u32,
    pub(crate) fail: u32,
    pub(crate) out: u32,
    pub(crate) out_link: u32,
}

/// One `(byte, child)` trie edge; `next` chains the edges of one node.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct AcEdge {
    pub(crate) b: u8,
    pub(crate) next: u32,
    pub(crate) kid: u32,
}

/// One needle ending at a node, in alternation order: its byte length and `0`-based arm index.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct AcOut {
    pub(crate) len: u32,
    pub(crate) idx: u32,
    pub(crate) next: u32,
}

/// A compiled Aho–Corasick automaton over non-empty exact byte literals, with a dense root row and
/// a first-byte `mask64` skip for blocks that cannot start any literal (`first_n == 0` disables it).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AhoCorasick {
    pub(crate) nodes: Vec<AcNode>,
    /// Trie depth in bytes of each node (the root is `0`): the length of the longest needle
    /// prefix state `s` stands for, which bounds every unfinished arm at the scan byte.
    pub(crate) depth: Vec<u32>,
    pub(crate) edges: Vec<AcEdge>,
    pub(crate) outs: Vec<AcOut>,
    pub(crate) first: Vec<u32>,
    pub(crate) min_len: usize,
    pub(crate) first_n: u8,
    pub(crate) first_bytes: [u8; 3],
    pub(crate) first_nib_ok: bool,
    pub(crate) first_nib_lo: [u8; 32],
    /// Dense O(1) transitions for the shallowest `AC_DENSE_ROWS_MAX` trie states (root at row 0):
    /// an unanchored scan that never matches lives in the top of the trie, where an edge-list walk
    /// would pay a cache miss per byte. When `nodes.len() > AC_DENSE_ROWS_MAX`, `dense_row[s]` is
    /// `s`'s row or `AC_NONE` and `row_node[row]` maps back to the trie node id; both stay empty
    /// when every state fits (`row == node_id`).
    pub(crate) dense_row: Vec<u32>,
    pub(crate) row_node: Vec<u32>,
    pub(crate) dense: Vec<u32>,
    /// ASCII lowercase both the trie's bytes and each scanned byte (`bgrep -i` over plain
    /// literals). The first-byte block skip stays off here because it would need a folded mask.
    pub(crate) fold: bool,
}

/// Child of `s` under `b` by walking its edge list, or `AC_NONE`.
#[inline]
pub(crate) fn ac_child(nodes: &[AcNode], edges: &[AcEdge], s: u32, b: u8) -> u32 {
    let mut e = nodes[s as usize].head;
    while e != AC_NONE {
        let edge = edges[e as usize];
        if edge.b == b {
            return edge.kid;
        }
        e = edge.next;
    }
    AC_NONE
}

/// The edge-walk transition: one step of the automaton for a state with no dense row.
#[cold]
pub(crate) fn ac_step_raw(
    nodes: &[AcNode],
    edges: &[AcEdge],
    first: &[u32],
    state: u32,
    b: u8,
) -> u32 {
    let mut s = state;
    loop {
        if s == 0 {
            return first[b as usize];
        }
        let kid = ac_child(nodes, edges, s, b);
        if kid != AC_NONE {
            return kid;
        }
        s = nodes[s as usize].fail;
    }
}

/// The first-byte mask of the 64 bytes at `at` (`0` when no literal can start inside the block).
#[inline]
pub(crate) fn ac_first_mask(a: &AhoCorasick, d: &[u8], at: usize) -> usize {
    assert!(at <= d.len() && d.len().wrapping_sub(at) >= 64);
    if a.first_n == 1 {
        mask64(d, at, a.first_bytes[0])
    } else if a.first_n == 2 {
        mask64_2(d, at, a.first_bytes[0], a.first_bytes[1])
    } else {
        mask64_3(d, at, a.first_bytes[0], a.first_bytes[1], a.first_bytes[2])
    }
}

/// Whether `b` is already one of the recorded first bytes.
#[inline]
pub(crate) fn ac_first_seen(first_bytes: &[u8; 3], first_n: u8, b: u8) -> bool {
    let mut k: u8 = 0;
    while k < first_n {
        if first_bytes[k as usize] == b {
            return true;
        }
        k += 1;
    }
    false
}

/// Build an automaton over `needles` in alternation order, or `None` for a degenerate set (fewer
/// than two arms, an empty arm, or more trie nodes than 30-bit node ids can name).
pub fn aho_build(needles: &[String]) -> Option<AhoCorasick> {
    aho_build_fold(needles, false)
}

/// Build an automaton over `needles` in alternation order, ASCII-lowercasing both sides when
/// `fold` is set (simple ASCII case folding, exactly `bgrep`'s literal fold).
pub fn aho_build_fold(needles: &[String], fold: bool) -> Option<AhoCorasick> {
    let n = needles.len();
    if n < 2 {
        return None;
    }
    let mut nodes: Vec<AcNode> = Vec::new();
    let mut edges: Vec<AcEdge> = Vec::new();
    let mut outs: Vec<AcOut> = Vec::new();
    // `depth` holds one entry per node, pushed in lockstep with `nodes`.
    let mut depth: Vec<u32> = Vec::new();
    nodes.push(AcNode {
        head: AC_NONE,
        fail: 0,
        out: AC_NONE,
        out_link: AC_NONE,
    });
    depth.push(0);
    let mut min_len = usize::MAX;
    let mut first_bytes: [u8; 3] = [0; 3];
    let mut first_n: u8 = 0;
    for i in 0..n {
        let s = needles[i].as_bytes();
        if s.is_empty() {
            return None;
        }
        if s.len() < min_len {
            min_len = s.len();
        }
        if !fold && first_n <= AC_SKIP_MAX && !ac_first_seen(&first_bytes, first_n, s[0]) {
            if first_n == AC_SKIP_MAX {
                first_n = AC_SKIP_MAX + 1;
            } else {
                first_bytes[first_n as usize] = s[0];
                first_n += 1;
            }
        }
        let mut st: u32 = 0;
        for k in 0..s.len() {
            let b: u8 = if fold { ascii_lower(s[k]) } else { s[k] };
            let kid = ac_child(&nodes, &edges, st, b);
            if kid != AC_NONE {
                st = kid;
            } else {
                if nodes.len() >= AC_MAX_NODES {
                    return None;
                }
                let next = nodes.len() as u32;
                nodes.push(AcNode {
                    head: AC_NONE,
                    fail: 0,
                    out: AC_NONE,
                    out_link: AC_NONE,
                });
                depth.push((k + 1) as u32);
                edges.push(AcEdge {
                    b,
                    next: nodes[st as usize].head,
                    kid: next,
                });
                let nd = nodes[st as usize];
                nodes[st as usize] = AcNode {
                    head: edges.len() as u32 - 1,
                    fail: nd.fail,
                    out: nd.out,
                    out_link: nd.out_link,
                };
                st = next;
            }
        }
        let prev = nodes[st as usize];
        outs.push(AcOut {
            len: s.len() as u32,
            idx: i as u32,
            next: prev.out,
        });
        nodes[st as usize] = AcNode {
            head: prev.head,
            fail: prev.fail,
            out: outs.len() as u32 - 1,
            out_link: prev.out_link,
        };
    }
    if first_n > AC_SKIP_MAX {
        first_n = 0;
        first_bytes = [0; 3];
    }
    // Root row: one dense lookup per byte, so a root step never walks an edge list.
    let mut first = vec![0; 256];
    let mut e = nodes[0].head;
    while e != AC_NONE {
        let edge = edges[e as usize];
        first[edge.b as usize] = edge.kid;
        e = edge.next;
    }
    // Breadth-first failure links (root children fail to the root), then output links.
    let mut queue: Vec<u32> = Vec::new();
    let mut q = nodes[0].head;
    while q != AC_NONE {
        let edge = edges[q as usize];
        queue.push(edge.kid);
        q = edge.next;
    }
    let mut at: usize = 0;
    while at < queue.len() {
        let s = queue[at];
        at += 1;
        let base = nodes[s as usize];
        let fail_of = nodes[base.fail as usize];
        let out_link: u32 = if fail_of.out != AC_NONE {
            base.fail
        } else {
            fail_of.out_link
        };
        nodes[s as usize] = AcNode {
            head: base.head,
            fail: base.fail,
            out: base.out,
            out_link,
        };
        let mut cur = base.head;
        while cur != AC_NONE {
            let edge = edges[cur as usize];
            let kid = edge.kid;
            let mut f = base.fail;
            let mut target = AC_NONE;
            loop {
                let t = ac_child(&nodes, &edges, f, edge.b);
                if t != AC_NONE {
                    target = t;
                    break;
                }
                if f == 0 {
                    break;
                }
                f = nodes[f as usize].fail;
            }
            let fail: u32 = if target != AC_NONE && target != kid {
                target
            } else {
                0
            };
            let kd = nodes[kid as usize];
            nodes[kid as usize] = AcNode {
                head: kd.head,
                fail,
                out: kd.out,
                out_link: kd.out_link,
            };
            queue.push(kid);
            cur = edge.next;
        }
    }
    // Build a power-of-two table of tagged 256-wide goto rows indexed by `row << 8 | byte` (root
    // at row 0), packing `AC_MATCH_BIT` and (for unadmitted targets) `AC_SPARSE_BIT` so the hot
    // scan takes one masked load per byte. Because `fail(s)` is strictly shallower than `s` and
    // admission takes a BFS prefix of `queue`, `fail(s)` always has an earlier filled row: each
    // row copies `fail(s)`'s row and overwrites `s`'s own edges. When every state fits,
    // `row == node_id` and `dense_row`/`row_node` stay empty; otherwise all admitted rows are
    // assigned up front so forward edges into admitted states immediately encode `row << 8`.
    let mut dense_row: Vec<u32> = Vec::new();
    let mut row_node: Vec<u32> = Vec::new();
    let partial = nodes.len() > AC_DENSE_ROWS_MAX;
    let active_rows: usize = if partial {
        AC_DENSE_ROWS_MAX
    } else {
        nodes.len()
    };
    let mut cap_rows: usize = 1;
    while cap_rows < active_rows {
        cap_rows <<= 1;
    }
    let n_fill = active_rows - 1;
    if partial {
        dense_row = vec![AC_NONE; nodes.len()];
        row_node = vec![0; AC_DENSE_ROWS_MAX];
        dense_row[0] = 0;
        for qi in 0..n_fill {
            let s = queue[qi];
            let row = qi + 1;
            dense_row[s as usize] = row as u32;
            row_node[row] = s;
        }
    }
    let mut dense = vec![0; cap_rows * 256];
    for b in 0..256 {
        dense[b] = ac_tagged_entry(&nodes, &dense_row, first[b]);
    }
    for qi in 0..n_fill {
        let s = queue[qi];
        let f = nodes[s as usize].fail;
        let srow: usize = if partial { qi + 1 } else { s as usize };
        let frow: usize = if partial {
            dense_row[f as usize] as usize
        } else {
            f as usize
        };
        let sbase = srow * 256;
        let fbase = frow * 256;
        for b in 0..256 {
            dense[sbase + b] = dense[fbase + b];
        }
        let mut e = nodes[s as usize].head;
        while e != AC_NONE {
            let edge = edges[e as usize];
            dense[sbase + edge.b as usize] = ac_tagged_entry(&nodes, &dense_row, edge.kid);
            e = edge.next;
        }
    }
    if fold {
        for r in 0..active_rows {
            let sbase = r * 256;
            for b in 65..91 {
                dense[sbase + b] = dense[sbase + b + 32];
            }
        }
    }
    let mut first_nib_lo: [u8; 32] = [0; 32];
    let mut nib_cnt: usize = 0;
    let mut nib_freq: usize = 0;
    let mut nib_ok = first_n == 0 || fold;
    if nib_ok {
        for b in 0..256 {
            if first[b] != 0 {
                if b >= 128 {
                    nib_ok = false;
                    break;
                }
                let bu = b as u8;
                ascii_nib_add(&mut first_nib_lo, bu);
                nib_cnt += 1;
                nib_freq += BYTE_FREQ[b] as usize;
                if fold && bu.is_ascii_lowercase() {
                    ascii_nib_add(&mut first_nib_lo, bu - 32);
                    nib_cnt += 1;
                    nib_freq += BYTE_FREQ[b - 32] as usize;
                }
            }
        }
    }
    let first_nib_ok = nib_ok && (1..=32).contains(&nib_cnt) && nib_freq <= 1200;
    Some(AhoCorasick {
        nodes,
        depth,
        edges,
        outs,
        first,
        min_len,
        first_n,
        first_bytes,
        first_nib_ok,
        first_nib_lo,
        fold,
        dense_row,
        row_node,
        dense,
    })
}

/// High bit in dense-table entries flagging states with an output or output link.
pub(crate) const AC_MATCH_BIT: u32 = 0x8000_0000;

/// Second-highest bit in dense-table entries flagging a target with no dense row (low 30 bits are
/// the raw trie node id).
pub(crate) const AC_SPARSE_BIT: u32 = 0x4000_0000;

/// Strips `AC_MATCH_BIT` while preserving `AC_SPARSE_BIT`.
pub(crate) const AC_STATE_MASK: u32 = 0x7fff_ffff;

/// Strips both tag bits: `row << 8` when dense, raw `node_id` when sparse.
pub(crate) const AC_PAYLOAD_MASK: u32 = 0x3fff_ffff;

/// Maximum trie node count (2^30); node ids 0..2^30 fit in AC_PAYLOAD_MASK, and the next insertion is refused.
pub(crate) const AC_MAX_NODES: usize = 0x4000_0000;

/// Tie-breaking order among matches sharing the same start offset.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum AcTie {
    First,
    Longest,
}

impl AcNode {
    /// Returns `AC_MATCH_BIT` when `nd` carries a direct output or suffix output link, else `0`.
    #[inline(always)]
    pub(crate) fn match_bit(self) -> u32 {
        if self.out != AC_NONE || self.out_link != AC_NONE {
            AC_MATCH_BIT
        } else {
            0
        }
    }
}

/// Encodes `target` as a tagged dense-table entry: `row << 8` when admitted (`row == target` in
/// full-flat mode where `dense_row` is empty), or `target | AC_SPARSE_BIT` otherwise, OR'd with
/// `AC_MATCH_BIT` when `target` matches.
#[inline(always)]
pub(crate) fn ac_tagged_entry(nodes: &[AcNode], dense_row: &[u32], target: u32) -> u32 {
    let hit = nodes[target as usize].match_bit();
    if dense_row.is_empty() {
        return (target << 8) | hit;
    }
    let row = dense_row[target as usize];
    if row != AC_NONE {
        (row << 8) | hit
    } else {
        target | AC_SPARSE_BIT | hit
    }
}

impl AhoCorasick {
    /// Masks off both tag bits of `st` and returns its trie node id: the raw node id for sparse
    /// entries, `row` directly when `row_node` is empty, or `row_node[row]` in partial-dense mode.
    #[inline(always)]
    pub(crate) fn entry_node(&self, st: u32) -> u32 {
        let v = st & AC_PAYLOAD_MASK;
        if (st & AC_SPARSE_BIT) != 0 {
            return v;
        }
        let row = v >> 8;
        if self.row_node.is_empty() {
            row
        } else {
            self.row_node[row as usize]
        }
    }
}

impl AhoCorasick {
    /// Steps one byte from raw trie `node` via edge/failure links (ASCII-lowercasing `raw_b` when
    /// `a.fold` is set) and encodes the target through `a.dense_row`; partial-dense mode only.
    #[cold]
    pub(crate) fn step_sparse_tagged(&self, node: u32, raw_b: u8) -> u32 {
        let b: u8 = if self.fold { ascii_lower(raw_b) } else { raw_b };
        let next = ac_step_raw(&self.nodes, &self.edges, &self.first, node, b);
        ac_tagged_entry(&self.nodes, &self.dense_row, next)
    }
}

impl AhoCorasick {
    /// Steps one byte from a match-bit-cleared tagged state `st` using a masked lookup in `dense`
    /// (`dmask == dense.len() - 1`, power of two) or `step_sparse_tagged` when `AC_SPARSE_BIT` is set.
    #[inline(always)]
    pub(crate) fn step_tagged(&self, dense: &[u32], dmask: usize, st: u32, raw_b: u8) -> u32 {
        if st < AC_SPARSE_BIT {
            dense[((st as usize).wrapping_add(raw_b as usize)) & dmask]
        } else {
            self.step_sparse_tagged(st & AC_PAYLOAD_MASK, raw_b)
        }
    }
}

impl AhoCorasick {
    /// Record all outputs ending at `at` in state `start_s` into `(best_lo, best_hi, best_idx)`
    /// without word-boundary checks.
    #[cold]
    pub(crate) fn record_hits_bare(
        &self,
        start_s: u32,
        at: usize,
        tie: AcTie,
        best_lo: &mut usize,
        best_hi: &mut usize,
        best_idx: &mut usize,
    ) {
        let mut s = start_s;
        loop {
            let nd = self.nodes[s as usize];
            let mut o = nd.out;
            while o != AC_NONE {
                let out = self.outs[o as usize];
                let lo = at.wrapping_sub(out.len as usize);
                let idx = out.idx as usize;
                let tie_ok = if matches!(tie, AcTie::Longest) {
                    at > *best_hi || (at == *best_hi && idx < *best_idx)
                } else {
                    idx < *best_idx
                };
                if lo < *best_lo || (lo == *best_lo && tie_ok) {
                    *best_lo = lo;
                    *best_hi = at;
                    *best_idx = idx;
                }
                o = out.next;
            }
            if nd.out_link == AC_NONE {
                break;
            }
            s = nd.out_link;
        }
    }
}

impl AhoCorasick {
    /// Record all outputs ending at `at` in state `start_s`, checking `m.wrap_word` when enabled.
    #[cold]
    pub(crate) fn record_hits_mode(
        &self,
        m: &Matcher,
        d: &[u8],
        start_s: u32,
        at: usize,
        tie: AcTie,
        best_lo: &mut usize,
        best_hi: &mut usize,
        best_idx: &mut usize,
    ) {
        if !m.wrap_word {
            self.record_hits_bare(start_s, at, tie, best_lo, best_hi, best_idx);
            return;
        }
        let mut s = start_s;
        loop {
            let nd = self.nodes[s as usize];
            let mut o = nd.out;
            while o != AC_NONE {
                let out = self.outs[o as usize];
                let lo = at.wrapping_sub(out.len as usize);
                let idx = out.idx as usize;
                let tie_ok = if matches!(tie, AcTie::Longest) {
                    at > *best_hi || (at == *best_hi && idx < *best_idx)
                } else {
                    idx < *best_idx
                };
                if (lo < *best_lo || (lo == *best_lo && tie_ok)) && ac_word_edges(m, d, lo, at) {
                    *best_lo = lo;
                    *best_hi = at;
                    *best_idx = idx;
                }
                o = out.next;
            }
            if nd.out_link == AC_NONE {
                break;
            }
            s = nd.out_link;
        }
    }
}

impl AhoCorasick {
    /// Settle the leftmost match starting from the first matching tagged entry `first_e` ending at
    /// `start_at`, stopping once `depth[node]` proves no later hit can start at or before `best_lo`.
    #[cold]
    pub(crate) fn settle_bare(
        &self,
        dense: &[u32],
        dmask: usize,
        d: &[u8],
        first_e: u32,
        start_at: usize,
        tie: AcTie,
    ) -> Option<Span> {
        let mut cur = first_e & AC_STATE_MASK;
        let mut node = self.entry_node(cur);
        let mut at = start_at;
        let mut best_lo = usize::MAX;
        let mut best_hi: usize = 0;
        let mut best_idx = usize::MAX;
        self.record_hits_bare(node, at, tie, &mut best_lo, &mut best_hi, &mut best_idx);
        while at < d.len() {
            if best_lo != usize::MAX
                && at.wrapping_sub(best_lo) > self.depth[node as usize] as usize
            {
                break;
            }
            let e2 = self.step_tagged(dense, dmask, cur, d[at]);
            at = at.wrapping_add(1);
            cur = e2 & AC_STATE_MASK;
            node = self.entry_node(cur);
            if e2 >= AC_MATCH_BIT {
                self.record_hits_bare(node, at, tie, &mut best_lo, &mut best_hi, &mut best_idx);
            }
        }
        if best_lo == usize::MAX {
            None
        } else {
            Some(Span {
                lo: best_lo,
                hi: best_hi,
            })
        }
    }
}

impl AhoCorasick {
    /// Handle a matching or sparse transition `e` from `find_plain`. Returns `.Some` once a
    /// match settles, or `.None` after either returning to a dense non-matching state in `st` or
    /// reaching EOF (`at == d.len()`).
    #[cold]
    pub(crate) fn resolve_special_bare(
        &self,
        dense: &[u32],
        dmask: usize,
        d: &[u8],
        e: u32,
        tie: AcTie,
        at: &mut usize,
        st: &mut u32,
    ) -> Option<Span> {
        if e >= AC_MATCH_BIT {
            return self.settle_bare(dense, dmask, d, e, *at, tie);
        }
        let mut cur = e & AC_PAYLOAD_MASK;
        while *at < d.len() {
            let next_e = self.step_sparse_tagged(cur, d[*at]);
            *at = (*at).wrapping_add(1);
            if next_e >= AC_MATCH_BIT {
                return self.settle_bare(dense, dmask, d, next_e, *at, tie);
            }
            if next_e < AC_SPARSE_BIT {
                *st = next_e;
                return None;
            }
            cur = next_e & AC_PAYLOAD_MASK;
        }
        None
    }
}

impl AhoCorasick {
    /// Tight tagged dense-table scan for both full-flat and partial-dense automata (`!m.wrap_word`,
    /// `a.first_n == 0`, which `a.fold` implies; `A..Z` mirrored into `dense` when `a.fold`).
    pub(crate) fn find_plain(&self, d: &[u8], from: usize, tie: AcTie) -> Option<Span> {
        let dense = &self.dense[..];
        let dmask = dense.len().wrapping_sub(1);
        if dense.len() < 256 || (dense.len() & dmask) != 0 {
            return None;
        }
        let nib_ok = self.first_nib_ok;
        let mut st: u32 = 0;
        let mut at = from;
        let lv = U8x32::from_array(self.first_nib_lo);
        let hv = U8x32::from_array(ASCII_NIB_HI);
        let m0f = U8x32::splat(15);
        let sh4 = U8x32::splat(4);
        let z = U8x32::splat(0);
        while at < d.len() {
            if !nib_ok {
                while d.len().wrapping_sub(at) >= 4 {
                    let e0 = dense[((st as usize).wrapping_add(d[at] as usize)) & dmask];
                    let e1 =
                        dense[((e0 as usize).wrapping_add(d[at.wrapping_add(1)] as usize)) & dmask];
                    let e2 =
                        dense[((e1 as usize).wrapping_add(d[at.wrapping_add(2)] as usize)) & dmask];
                    let e3 =
                        dense[((e2 as usize).wrapping_add(d[at.wrapping_add(3)] as usize)) & dmask];
                    if (e0 | e1 | e2 | e3) >= AC_SPARSE_BIT {
                        break;
                    }
                    st = e3;
                    at = at.wrapping_add(4);
                }
                if at >= d.len() {
                    break;
                }
            } else if st == 0 && d.len().wrapping_sub(at) >= 32 {
                let v = U8x32::load(d, at);
                let pm = (!(lv.swizzle(v & m0f) & hv.swizzle(v >> sh4)).eq(z)).bitmask();
                if pm == 0 {
                    at = at.wrapping_add(32);
                    continue;
                }
                at = at.wrapping_add((pm as usize).trailing_zeros() as usize);
            }
            let e = dense[((st as usize).wrapping_add(d[at] as usize)) & dmask];
            at = at.wrapping_add(1);
            if e < AC_SPARSE_BIT {
                st = e;
                continue;
            }
            if let Some(sp) = self.resolve_special_bare(dense, dmask, d, e, tie, &mut at, &mut st) {
                return Some(sp);
            }
        }
        None
    }
}

impl AhoCorasick {
    /// Tagged dense-table scan supporting `first_n` SIMD skip, `fold`, and `m.wrap_word`.
    pub(crate) fn find_general(
        &self,
        m: &Matcher,
        d: &[u8],
        from: usize,
        tie: AcTie,
    ) -> Option<Span> {
        let dense = &self.dense[..];
        let dmask = dense.len().wrapping_sub(1);
        if dense.len() < 256 || (dense.len() & dmask) != 0 {
            return None;
        }
        let has_skip = !self.fold && self.first_n > 0;
        let nib_ok = !has_skip && self.first_nib_ok;
        let lv = U8x32::from_array(self.first_nib_lo);
        let hv = U8x32::from_array(ASCII_NIB_HI);
        let m0f = U8x32::splat(15);
        let sh4 = U8x32::splat(4);
        let z = U8x32::splat(0);
        let mut st: u32 = 0;
        let mut at = from;
        let mut best_lo = usize::MAX;
        let mut best_hi: usize = 0;
        let mut best_idx = usize::MAX;
        while at < d.len() {
            if st == 0 {
                if has_skip && d.len().wrapping_sub(at) >= 64 {
                    let skip = ac_first_mask(self, d, at);
                    if skip == 0 {
                        at = at.wrapping_add(64);
                        continue;
                    }
                    at = at.wrapping_add(skip.trailing_zeros() as usize);
                } else if nib_ok && d.len().wrapping_sub(at) >= 32 {
                    let v = U8x32::load(d, at);
                    let pm = (!(lv.swizzle(v & m0f) & hv.swizzle(v >> sh4)).eq(z)).bitmask();
                    if pm == 0 {
                        at = at.wrapping_add(32);
                        continue;
                    }
                    at = at.wrapping_add((pm as usize).trailing_zeros() as usize);
                }
            }
            let e = self.step_tagged(dense, dmask, st, d[at]);
            at = at.wrapping_add(1);
            st = e & AC_STATE_MASK;
            if e >= AC_MATCH_BIT {
                self.record_hits_mode(
                    m,
                    d,
                    self.entry_node(st),
                    at,
                    tie,
                    &mut best_lo,
                    &mut best_hi,
                    &mut best_idx,
                );
            }
            if best_lo != usize::MAX
                && at.wrapping_sub(best_lo) > self.depth[self.entry_node(st) as usize] as usize
            {
                break;
            }
        }
        if best_lo == usize::MAX {
            None
        } else {
            Some(Span {
                lo: best_lo,
                hi: best_hi,
            })
        }
    }
}

impl AhoCorasick {
    /// Number of literals the automaton holds.
    pub fn len(&self) -> usize {
        self.outs.len()
    }
}

impl AhoCorasick {
    /// Shortest literal byte length (`>= 1`).
    pub fn min_len(&self) -> usize {
        self.min_len
    }
}

impl AhoCorasick {
    /// Leftmost-first match at or after byte `from`: the smallest start where any arm matches, and
    /// among the arms matching there the lowest arm index (alternation order), like the PikeVM.
    ///
    /// A `-w` matcher checks every arm's `(?<!\w)…(?!\w)` edges **before** the arm can become the
    /// best hit, so an arm the boundary rejects never hides another arm at the same start (`a|ab` on
    /// `"ab "` reports `ab`, `a b|a` on `"a bc"` reports `a`).
    pub fn find_at(&self, m: &Matcher, d: &[u8], from: usize) -> Option<Span> {
        self.find_at_mode(m, d, from, false)
    }
}

impl AhoCorasick {
    pub fn find_at_mode(&self, m: &Matcher, d: &[u8], from: usize, longest: bool) -> Option<Span> {
        if from > d.len() {
            return None;
        }
        if d.len().wrapping_sub(from) < self.min_len {
            return None;
        }
        let tie = if longest {
            AcTie::Longest
        } else {
            AcTie::First
        };
        if self.first_n == 0 && !m.wrap_word {
            return self.find_plain(d, from, tie);
        }
        self.find_general(m, d, from, tie)
    }
}

impl AhoCorasick {
    /// Tagged dense-table byte scan supporting `first_n` SIMD skip and `fold` without a `Matcher`.
    pub(crate) fn find_bytes_general(&self, d: &[u8], from: usize) -> Option<Span> {
        let dense = &self.dense[..];
        let dmask = dense.len().wrapping_sub(1);
        if dense.len() < 256 || (dense.len() & dmask) != 0 {
            return None;
        }
        let has_skip = !self.fold && self.first_n > 0;
        let nib_ok = !has_skip && self.first_nib_ok;
        let lv = U8x32::from_array(self.first_nib_lo);
        let hv = U8x32::from_array(ASCII_NIB_HI);
        let m0f = U8x32::splat(15);
        let sh4 = U8x32::splat(4);
        let z = U8x32::splat(0);
        let mut st: u32 = 0;
        let mut at = from;
        let mut best_lo = usize::MAX;
        let mut best_hi: usize = 0;
        let mut best_idx = usize::MAX;
        while at < d.len() {
            if st == 0 {
                if has_skip && d.len().wrapping_sub(at) >= 64 {
                    let skip = ac_first_mask(self, d, at);
                    if skip == 0 {
                        at = at.wrapping_add(64);
                        continue;
                    }
                    at = at.wrapping_add(skip.trailing_zeros() as usize);
                } else if nib_ok && d.len().wrapping_sub(at) >= 32 {
                    let v = U8x32::load(d, at);
                    let pm = (!(lv.swizzle(v & m0f) & hv.swizzle(v >> sh4)).eq(z)).bitmask();
                    if pm == 0 {
                        at = at.wrapping_add(32);
                        continue;
                    }
                    at = at.wrapping_add((pm as usize).trailing_zeros() as usize);
                }
            }
            let e = self.step_tagged(dense, dmask, st, d[at]);
            at = at.wrapping_add(1);
            st = e & AC_STATE_MASK;
            if e >= AC_MATCH_BIT {
                self.record_hits_bare(
                    self.entry_node(st),
                    at,
                    AcTie::First,
                    &mut best_lo,
                    &mut best_hi,
                    &mut best_idx,
                );
            }
            if best_lo != usize::MAX
                && at.wrapping_sub(best_lo) > self.depth[self.entry_node(st) as usize] as usize
            {
                break;
            }
        }
        if best_lo == usize::MAX {
            None
        } else {
            Some(Span {
                lo: best_lo,
                hi: best_hi,
            })
        }
    }
}

impl AhoCorasick {
    /// Leftmost-first match at or after byte `from` over plain byte haystacks: the smallest start
    /// where any arm matches, and among the arms matching there the lowest alternation index. No
    /// `Matcher` and no word boundaries — `bgrep` applies its own Unicode `-w` edges and re-asks
    /// other arms at the same start, exactly as it does after a Teddy hit.
    pub fn find_bytes_at(&self, d: &[u8], from: usize) -> Option<Span> {
        if from > d.len() {
            return None;
        }
        if d.len().wrapping_sub(from) < self.min_len {
            return None;
        }
        if self.first_n == 0 {
            return self.find_plain(d, from, AcTie::First);
        }
        self.find_bytes_general(d, from)
    }
}

impl AhoCorasick {
    /// Earliest byte offset `>= from` where a match starts, or `d.len` when none does. A `-w` answer
    /// is a real match start, never a start whose boundary an arm already failed.
    pub fn find_candidate_at(&self, m: &Matcher, d: &[u8], from: usize) -> usize {
        match self.find_at(m, d, from) {
            Some(sp) => sp.lo,
            None => d.len(),
        }
    }
}

/// The `AhoCorasick` for a pattern that is exactly a `65+`-arm alternation of plain literal runs
/// (`tok0000|tok0001|…`), or `None` for every other pattern. Teddy already covers `2..=64` arms
/// with SIMD buckets; beyond that the buckets stop paying and one automaton is the whole answer.
pub(crate) fn extract_aho(parsed: &Parsed) -> Option<AhoCorasick> {
    if parsed.anchored || parsed.mixed_anchor || parsed.has_multiline {
        return None;
    }
    // Cheapest test first: only a wide choice is worth naming its arms.
    let root = pat_bare_root(&parsed.parts, parsed.root);
    match &parsed.parts[root] {
        Part::Choice { kids } => {
            if kids.len() <= TEDDY_MAX_LITERALS {
                return None;
            }
        }
        _ => {
            return None;
        }
    }
    let alts = pat_literal_alts(parsed);
    if alts.len() <= TEDDY_MAX_LITERALS {
        return None;
    }
    aho_build(&alts)
}

/// `(valid, is_word)` for the scalar starting at `at`, over `m`'s `\w` set: the end of input is
/// a valid non-word position, and a stray ill-formed byte is neither, so `-w`'s `(?!\w)` fails
/// there exactly as `NextNotWord` does (`tok0000` followed by `0xFF` is no match).
#[inline]
pub(crate) fn ac_next_scalar(m: &Matcher, d: &[u8], at: usize) -> (bool, bool) {
    if at >= d.len() {
        return (true, false);
    }
    let b = d[at];
    if b < 128 {
        return (
            true,
            ((m.word_mask >> m.alphabet.ascii[b as usize] as usize) & 1) != 0,
        );
    }
    let ws = match_wide_step(m, d, at);
    if ws.width == 0 {
        return (false, false);
    }
    (true, ((m.word_mask >> ws.cls) & 1) != 0)
}

/// Whether `lo..hi` satisfies `-w`'s `(?<!\w)…(?!\w)`; either side next to a stray ill-formed
/// byte fails it, the same relation `PrevNotWord` / `NextNotWord` hold.
#[inline]
pub(crate) fn ac_word_edges(m: &Matcher, d: &[u8], lo: usize, hi: usize) -> bool {
    if match_prev_word_bytes(m, d, lo) {
        return false;
    }
    let (nv, nw) = ac_next_scalar(m, d, hi);
    nv && !nw
}
