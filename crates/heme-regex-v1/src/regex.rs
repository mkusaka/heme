//! regex: compile an ordered alternative of a small regex subset into a Mealy scanner inside a
//! const, then read the pieces of valid UTF-8 with it. `regex.pattern` reads the pattern's text
//! into this program; there is deliberately no lookbehind, backreference, lazy quantifier or long
//! lookahead (those are separate items, not a wider grammar).
//!
//! `regex.compile(nfa, root, representatives)` returns `regex.Build.Ready { table }` or
//! `regex.Build.Refused { reason }`. Build the NFA backwards: a constructor takes the index of
//! the node that follows it and returns the index at which the new fragment starts. For example,
//! `a+|.` over the two input classes `a` and `b`:
//!
//!     fn make() -> Build {
//!         let n: Nfa = nfa();
//!         let m: u64 = accept(mut n);
//!         let letters: u64 = take(mut n, 1, star(mut n, 1, m));
//!         let any: u64 = take(mut n, 3, m);
//!         let start: u64 = alt(mut n, letters, any);
//!         compile(n, start, "ab")
//!     }
//!     const SPLITTER: regex.Build = make();
//!
//! The caller partitions scalars before building the NFA. Supply one shortest UTF-8 representative
//! per class, in bit order; EOF is the next bit. There can be at most 63 input classes. `take` never
//! consumes EOF. `ahead` observes the next class without consuming it: a whitespace-or-EOF mask
//! implements `(?!\S)`, an EOF-only mask implements `$`. `alt` prefers its first branch.
//! `open_repeat`/`close_repeat` tie a greedy loop around a subexpression; `possessive` handles one
//! atom with `{min,max}+` bounds, using `std.u64.MAX` for unbounded. Its exit guard is removed at
//! the maximum, not before.
//!
//! `regex.reader(table, alphabet)` prepares a `regex.Scanner` in a const. The alphabet
//! supplies 128 ASCII classes and a two-stage wide-scalar map:
//! `cells[pages[c >> 8] * 256 + (c & 255)]`. Bind the scanner once outside the piece loop.
//! `regex.end(scanner, bytes, start)` returns the exclusive byte end of the piece; input must
//! be valid UTF-8 and `start` a scalar boundary, and a byte on which that promise breaks ends the
//! piece there rather than reading past the buffer or matching through an overlong spelling.
//! `regex.end_open` works on an unfinished
//! prefix, including a partial last scalar. Commit each `regex.Cut.At { end }`. On
//! `regex.Cut.Pending`, append input and retry from the uncommitted piece's start. Only use
//! `end` to finalize at real EOF.
//!
//! The reader starts at state 1 with no saved end. For class `k`, `regex.edge(table,state,k)`
//! encodes the next state and whether to save the offset **before** this scalar. The reader folds
//! the ASCII map into the transition rows and inlines the first ASCII transition. A state with an
//! ASCII interval that loops with the same save bit can skip whole words inside that interval; a
//! mixed word returns to byte-at-a-time range checks. No runtime streak counter is needed.
//!
//! The compiler cuts lower-priority threads at the first match, limits the build to 256 ordered
//! subsets, minimizes by successor partition **and output bit**, then merges equal columns.
//! Totality is exhaustive over the reachable graph: it refuses any nonempty input that can stop
//! without saving a positive end and returns its class path and representative text. It does not
//! require a match after the first scalar.
//!
//! The work check is a measured refusal, not a proof of asymptotic complexity. For every live
//! non-saving edge on a cycle it constructs a shortest route back, pumps the cycle 64 times after a
//! reachable prefix, and tries every one-symbol tail and EOF. It counts the reader's transitions
//! over the entire split, including replay after falling back, and refuses above four transitions
//! per UTF-8 byte. For example, `a+b|.` needs 2,345 transitions on a 67-byte probe; scanning a piece
//! only once in isolation would miss that cost.
use crate::*;

/// Ordered Thompson programs over a caller-supplied partition of the scalar alphabet.
/// Node addresses are continuations: build from the end back to the start. Bit `k` in a
/// mask names input class `k`; the last class is the distinct end-of-input symbol.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Node {
    Take { mask: usize, to: usize },
    Fork { first: usize, second: usize },
    Ahead { mask: usize, to: usize, inv: bool },
    Match,
}

/// The most NFA nodes one pattern may build. Bounded repeats multiply, so the twenty-five bytes
/// `((((a{64}){64}){64}){64})` ask for 16.7M nodes and eleven levels overflow a `u64`; the budget
/// turns both into a refusal.
pub(crate) const MAX_NODES: usize = 16384;

/// The most NFA node visits one compile may spend. An ordered subset construction whose state
/// sets explode (for example `(a|b)*a(a|b){20}`) refuses here instead of interning thousands of
/// sets first.
pub(crate) const COMPILE_WORK_BUDGET: usize = 32768;

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Nfa {
    pub(crate) nodes: Vec<Node>,
    pub(crate) star_slots: Vec<usize>,
    pub(crate) over: bool,
}

pub(crate) fn nfa() -> Nfa {
    Nfa {
        nodes: Vec::new(),
        star_slots: Vec::new(),
        over: false,
    }
}

/// Append `v`, or record that the budget is spent: `over` keeps every builder to `MAX_NODES`
/// nodes, and `node_over` is the one message a refusal carries.
pub(crate) fn add(n: &mut Nfa, v: Node) -> usize {
    let id = n.nodes.len();
    if id >= MAX_NODES {
        n.over = true;
    } else {
        n.nodes.push(v);
    }
    id
}

pub(crate) fn accept(n: &mut Nfa) -> usize {
    add(n, Node::Match)
}

pub(crate) fn take(n: &mut Nfa, mask: usize, to: usize) -> usize {
    add(n, Node::Take { mask, to })
}

pub(crate) fn alt(n: &mut Nfa, first: usize, second: usize) -> usize {
    add(n, Node::Fork { first, second })
}

/// Inspect but do not consume the next symbol. `$` uses only the EOF bit;
/// `(?!\S)` uses whitespace plus EOF. The continuation can be any node.
pub(crate) fn ahead(n: &mut Nfa, mask: usize, to: usize) -> usize {
    add(
        n,
        Node::Ahead {
            mask,
            to,
            inv: false,
        },
    )
}

/// Like `ahead`, but also succeeds immediately before an ill-formed UTF-8 byte (for `\b`/`\B`,
/// whole-word exits, possessive exits, and byte-mode or empty `(?!X)`).
pub(crate) fn ahead_inv(n: &mut Nfa, mask: usize, to: usize) -> usize {
    add(
        n,
        Node::Ahead {
            mask,
            to,
            inv: true,
        },
    )
}

/// Build a greedy repeat of a whole subexpression back to front: emit its body
/// with `head` as its continuation, then tie the back edge with `close_repeat`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Repeat {
    pub(crate) head: usize,
    pub(crate) exit: usize,
}

pub(crate) fn open_repeat(n: &mut Nfa, exit: usize) -> Repeat {
    Repeat {
        head: alt(n, exit, exit),
        exit,
    }
}

pub(crate) fn close_repeat(n: &mut Nfa, r: Repeat, body: usize) -> usize {
    if n.over || r.head >= n.nodes.len() {
        return r.head;
    }
    n.nodes[r.head] = Node::Fork {
        first: body,
        second: r.exit,
    };
    r.head
}

/// Reuse an existing single-symbol `mask*` loop with the same `lazy` priority and `to` exit
/// when one already exists in `n.nodes`. Two copies of `mask* · L(to)` are bisimilar in the
/// capture-free Thompson NFA, so sharing collapses redundant trailing `.*` tails across branches.
/// One direct-mapped cache slot per `(mask, to, lazy)` makes the lookup O(1); verifying the
/// candidate loop means a collision only misses the cache, never shares a different loop.
pub(crate) fn star_shared(n: &mut Nfa, mask: usize, to: usize, lazy: bool) -> usize {
    if n.star_slots.is_empty() {
        n.star_slots = vec![0; 256];
    }
    let h = mask.wrapping_mul(FNV_PRIME) ^ to.wrapping_mul(FNV_BASIS) ^ (if lazy { 1 } else { 0 });
    let slot = (h ^ (h >> 32)) & 255;
    let entry = n.star_slots[slot];
    if entry != 0 && entry <= n.nodes.len() {
        let id = entry - 1;
        if let Node::Fork { first, second } = n.nodes[id] {
            let (loop_id, exit_id) = if lazy {
                (second, first)
            } else {
                (first, second)
            };
            if exit_id == to
                && loop_id < n.nodes.len()
                && let Node::Take { mask: tm, to: tt } = n.nodes[loop_id]
                && tm == mask
                && tt == id
            {
                return id;
            }
        }
    }
    let r = open_repeat(n, to);
    let body = take(n, mask, r.head);
    let id: usize = if lazy {
        close_repeat_lazy(n, r, body)
    } else {
        close_repeat(n, r, body)
    };
    if id < n.nodes.len() {
        n.star_slots[slot] = id + 1;
    }
    id
}

pub(crate) fn star(n: &mut Nfa, mask: usize, to: usize) -> usize {
    star_shared(n, mask, to, false)
}

/// `mask{min,max}+`, with `u64.MAX` for no upper bound (other bounds are the
/// parser's unrolling budget). At the maximum the continuation is unconditional.
/// Before the maximum a thread cannot exit while it could consume one more.
pub(crate) fn possessive(n: &mut Nfa, mask: usize, min: usize, max: usize, to: usize) -> usize {
    assert!(min <= max);
    let exit = ahead_inv(n, mask ^ usize::MAX, to);
    let mut p = to;
    if max == usize::MAX {
        p = star(n, mask, exit);
    } else {
        for _i in min..max {
            let more = take(n, mask, p);
            p = alt(n, more, exit);
        }
    }
    for _i in 0..min {
        p = take(n, mask, p);
    }
    p
}

/// Mealy scanner. State 0 is dead, 1 starts a piece. `columns` maps input classes
/// (including EOF) to compressed columns. An edge is `next * 2 + save_end_before_symbol`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Table {
    pub states: usize,
    pub stride: usize,
    pub columns: Vec<u8>,
    pub edges: Vec<u16>,
}

pub(crate) fn edge(t: &Table, state: usize, symbol: usize) -> usize {
    t.edges[state * t.stride + t.columns[symbol] as usize] as usize
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Build {
    Ready { table: Table },
    Refused { reason: String },
}

pub(crate) fn numbers(n: usize, value: usize) -> Vec<usize> {
    vec![value; n]
}

pub(crate) fn same_list(a: &[usize], b: &[usize]) -> bool {
    let mut same = a.len() == b.len();
    if same {
        for i in 0..a.len() {
            if a[i] != b[i] {
                same = false;
                break;
            }
        }
    }
    same
}

pub(crate) fn list_hash(list: &[usize]) -> usize {
    let mut h = FNV_BASIS;
    for i in 0..list.len() {
        h = (h ^ list[i]).wrapping_mul(FNV_PRIME);
    }
    h
}

/// Put the states a caller built before its first `intern` into the index.
pub(crate) fn index_seed(states: &[Vec<usize>], index: &mut [usize]) {
    let cap = index.len();
    if cap == 0 || (cap & (cap - 1)) != 0 {
        return;
    }
    let mask = cap - 1;
    for i in 0..states.len() {
        let mut slot = list_hash(&states[i]) & mask;
        for _step in 0..cap {
            if index[slot] == 0 {
                index[slot] = i + 1;
                break;
            }
            slot = (slot + 1) & mask;
        }
    }
}

/// Ensure `index` is a power-of-two table strictly larger than `states.len() * 2` (so at least
/// half its slots remain empty before the next insertion), doubling and reseeding on growth.
pub(crate) fn index_ensure(states: &[Vec<usize>], index: &mut Vec<usize>) {
    let cap = index.len();
    if cap > 0 && (cap & (cap - 1)) == 0 && states.len() * 2 < cap {
        return;
    }
    let need = states.len() * 2 + 1;
    let mut next_cap: usize = 64;
    while next_cap < need {
        next_cap *= 2;
    }
    *index = vec![0; next_cap];
    index_seed(states, index);
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct InternSlot {
    pub(crate) found: bool,
    pub(crate) val: usize,
}

/// Bounded linear probe for `list` in power-of-two `index` (`<= index.len()` steps).
/// Returns `(true, state_id)` on hit, `(false, slot)` on an empty slot, or `(false, cap)` if full.
pub(crate) fn intern_probe(
    states: &[Vec<usize>],
    index: &[usize],
    list: &[usize],
    hash: usize,
) -> InternSlot {
    let cap = index.len();
    if cap == 0 || (cap & (cap - 1)) != 0 {
        return InternSlot {
            found: false,
            val: cap,
        };
    }
    let mask = cap - 1;
    let mut slot = hash & mask;
    for _step in 0..cap {
        let at = index[slot];
        if at == 0 {
            return InternSlot {
                found: false,
                val: slot,
            };
        }
        if at - 1 < states.len() && same_list(&states[at - 1], list) {
            return InternSlot {
                found: true,
                val: at - 1,
            };
        }
        slot = (slot + 1) & mask;
    }
    InternSlot {
        found: false,
        val: cap,
    }
}

pub(crate) fn intern_find(
    states: &[Vec<usize>],
    index: &mut Vec<usize>,
    list: &[usize],
) -> InternSlot {
    index_ensure(states, index);
    let h = list_hash(list);
    let p = intern_probe(states, index, list, h);
    if p.found || p.val < index.len() {
        return p;
    }
    // Defensive rebuild if a caller passed a stale/saturated table with no empty slot.
    let need = states.len() * 2 + 1;
    let mut next_cap: usize = 64;
    while next_cap < need {
        next_cap *= 2;
    }
    *index = vec![0; next_cap];
    index_seed(states, index);
    intern_probe(states, index, list, h)
}

/// Intern `list` through an open-addressed index holding `state + 1` (zero is empty): grows
/// before insertion when `states.len() * 2 >= index.len()` and probes at most `index.len()` slots.
/// Like `intern`, cloning `list` only when inserting a previously unseen state.
pub(crate) fn intern_cloned(
    states: &mut Vec<Vec<usize>>,
    index: &mut Vec<usize>,
    list: &[usize],
) -> usize {
    let p = intern_find(states, index, list);
    if p.found {
        return p.val;
    }
    let id = states.len();
    states.push(list.to_vec());
    if p.val < index.len() {
        index[p.val] = id + 1;
    }
    id
}

pub(crate) fn intern(
    states: &mut Vec<Vec<usize>>,
    index: &mut Vec<usize>,
    list: Vec<usize>,
) -> usize {
    let p = intern_find(states, index, &list);
    if p.found {
        return p.val;
    }
    let id = states.len();
    states.push(list);
    if p.val < index.len() {
        index[p.val] = id + 1;
    }
    id
}

/// One generation per edge. The stack explores the first alternative completely before
/// the second; revisiting a node at the same position cannot improve its priority.
/// At Match, higher-priority continuations already in `next` survive, lower ones do not.
/// `visits` counts the nodes the stack popped, the work the compile budget charges.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Step {
    pub(crate) save: usize,
    pub(crate) visits: usize,
}

pub(crate) fn step(
    n: &Nfa,
    threads: &[usize],
    k: usize,
    eof: usize,
    next: &mut Vec<usize>,
    seen: &mut [usize],
    queued: &mut [usize],
    gen_: usize,
) -> Step {
    let mut stack: Vec<usize> = Vec::new();
    let mut visits: usize = 0;
    for i in 0..threads.len() {
        stack.push(threads[threads.len() - 1 - i]);
    }
    loop {
        if stack.is_empty() {
            break Step { save: 0, visits };
        }
        let pc = stack.pop().unwrap();
        if seen[pc] != gen_ {
            seen[pc] = gen_;
            visits += 1;
            match n.nodes[pc] {
                Node::Match => {
                    break Step { save: 1, visits };
                }
                Node::Fork { first, second } => {
                    stack.push(second);
                    stack.push(first);
                }
                Node::Ahead { mask, to, .. } => {
                    if (mask >> k & 1) != 0 {
                        stack.push(to);
                    }
                }
                Node::Take { mask, to } => {
                    if k != eof && (mask >> k & 1) != 0 && queued[to] != gen_ {
                        queued[to] = gen_;
                        next.push(to);
                    }
                }
            }
        }
        continue;
    }
}

/// One representative scalar per class, in bit order. Use a shortest UTF-8
/// representative so replay probes test the worst byte width. EOF is implicit.
pub(crate) fn compile(n: &Nfa, root: usize, representatives: &str) -> Build {
    let mut alphabet: Vec<u32> = Vec::new();
    let mut at: usize = 0;
    for _i in 0..representatives.len() {
        if at == representatives.len() {
            break;
        }
        alphabet.push(scalar_at(representatives, at));
        at += scalar_len(representatives.as_bytes()[at]);
    }
    let classes = alphabet.len() + 1;
    let why = check_input(n, root, classes);
    if !why.is_empty() {
        Build::Refused { reason: why }
    } else {
        subsets(n, root, classes, &alphabet)
    }
}

pub(crate) fn check_input(n: &Nfa, root: usize, classes: usize) -> String {
    let mut why = node_over(n);
    let nodes = n.nodes.len();
    if !why.is_empty() {
    } else if !(2..=64).contains(&classes) {
        why = "class count ".to_string();
        regex_decimal(&mut why, classes);
        why.push_str(" outside 2..64 including EOF");
    } else if root >= nodes {
        why = "root outside NFA".to_string();
    } else {
        for pc in 0..nodes {
            let ok = match n.nodes[pc] {
                Node::Match => true,
                Node::Fork { first, second } => first < nodes && second < nodes,
                Node::Ahead { to, .. } => to < nodes,
                Node::Take { to, .. } => to < nodes,
            };
            if !ok {
                why = "invalid continuation at node ".to_string();
                regex_decimal(&mut why, pc);
                break;
            }
        }
    }
    why
}

pub(crate) fn subsets(n: &Nfa, root: usize, classes: usize, alphabet: &[u32]) -> Build {
    let nodes = n.nodes.len();
    let mut states = vec![Vec::new()];
    states.push(vec![root]);
    let mut seen = numbers(nodes, 0);
    let mut queued = numbers(nodes, 0);
    let mut edges: Vec<u16> = Vec::new();
    let mut columns: Vec<u8> = Vec::new();
    let mut index = vec![0; 512];
    index_seed(&states, &mut index);
    for k in 0..classes {
        columns.push(k as u8);
        edges.push(0);
    }
    let mut spent: usize = 0;
    let mut blow = false;
    let refused = {
        let mut s = 1;
        loop {
            if s >= states.len() {
                break false;
            }
            for k in 0..classes {
                let mut next: Vec<usize> = Vec::new();
                let st = step(
                    n,
                    &states[s],
                    k,
                    classes - 1,
                    &mut next,
                    &mut seen,
                    &mut queued,
                    s * classes + k,
                );
                spent += st.visits;
                if spent > COMPILE_WORK_BUDGET {
                    blow = true;
                    break;
                }
                let id = intern(&mut states, &mut index, next);
                if id >= 256 {
                    break;
                }
                edges.push((id * 2 + st.save) as u16);
            }
            if blow || states.len() > 256 {
                break true;
            }
            s += 1;
            continue;
        }
    };
    if blow {
        Build::Refused {
            reason: "the pattern asks for more compile work than the budget allows".to_string(),
        }
    } else if refused {
        Build::Refused {
            reason: "257 ordered subsets exceed the limit of 256".to_string(),
        }
    } else {
        finish(
            &Table {
                states: states.len(),
                stride: classes,
                columns,
                edges,
            },
            alphabet,
        )
    }
}

/// Equivalence for a partition of Mealy states: the immediate output bit and
/// the successor partition agree for each input. Keep the stopping state separate.
pub(crate) fn equivalent(t: &Table, a: usize, b: usize, groups: &[usize]) -> bool {
    'scan: {
        for k in 0..t.stride {
            let x = edge(t, a, k);
            let y = edge(t, b, k);
            if (x & 1) != (y & 1) || groups[x >> 1] != groups[y >> 1] {
                break 'scan false;
            }
        }
        true
    }
}

pub(crate) fn same_column(t: &Table, groups: &[usize], reps: &[usize], a: usize, b: usize) -> bool {
    'scan: {
        for i in 0..reps.len() {
            let s = reps[i];
            let x = edge(t, s, a);
            let y = edge(t, s, b);
            if (x & 1) != (y & 1) || groups[x >> 1] != groups[y >> 1] {
                break 'scan false;
            }
        }
        true
    }
}

pub(crate) fn compact(t: &Table) -> Table {
    let mut groups = numbers(t.states, 1);
    groups[0] = 0;
    let mut reps: Vec<usize> = Vec::with_capacity(t.states);
    let mut next: Vec<usize> = Vec::with_capacity(t.states);
    for _round in 0..t.states {
        reps.clear();
        reps.push(0);
        next.clear();
        next.push(0);
        for s in 1..t.states {
            let mut id = reps.len();
            for j in 1..reps.len() {
                if equivalent(t, s, reps[j], &groups) {
                    id = j;
                    break;
                }
            }
            if id == reps.len() {
                reps.push(s);
            }
            next.push(id);
        }
        let done = same_list(&groups, &next);
        groups[..t.states].copy_from_slice(&next[..t.states]);
        if done {
            break;
        }
    }
    let mut columns: Vec<u8> = Vec::with_capacity(t.stride);
    let mut keys: Vec<usize> = Vec::with_capacity(t.stride);
    for k in 0..t.stride {
        let mut id = keys.len();
        for j in 0..keys.len() {
            if same_column(t, &groups, &reps, k, keys[j]) {
                id = j;
                break;
            }
        }
        if id == keys.len() {
            keys.push(k);
        }
        columns.push(id as u8);
    }
    let mut edges: Vec<u16> = Vec::with_capacity(reps.len() * keys.len());
    for i in 0..reps.len() {
        for j in 0..keys.len() {
            let e = edge(t, reps[i], keys[j]);
            edges.push((groups[e >> 1] * 2 + (e & 1)) as u16);
        }
    }
    Table {
        states: reps.len(),
        stride: keys.len(),
        columns,
        edges,
    }
}

/// Why `n` is past `MAX_NODES`, or `""` when it fits: every builder says the budget once here.
pub(crate) fn node_over(n: &Nfa) -> String {
    let mut why = String::new();
    if n.over {
        why = "the pattern needs more than ".to_string();
        regex_decimal(&mut why, MAX_NODES);
        why.push_str(" NFA nodes");
    }
    why
}

/// Const-safe decimal text for a witness (`u64` fits in twenty digits).
pub(crate) fn regex_decimal(out: &mut String, value: usize) {
    let mut digits: Vec<u32> = Vec::new();
    let mut v = value;
    for _i in 0..20usize {
        digits.push((48 + v % 10) as u32);
        v /= 10;
        if v == 0 {
            break;
        }
    }
    for i in 0..digits.len() {
        out.push_str(&from_scalar(digits[digits.len() - 1 - i]));
    }
}

/// Find a nonempty input which stops before any positive-length match has been
/// saved. The queue holds exactly paths without a save. Once saved, whatever
/// happens in a higher-priority thread, the reader can make progress. A return
/// to the start after consuming input is not the initial empty prefix.
pub(crate) fn uncovered(t: &Table, alphabet: &[u32]) -> String {
    let mut queue = vec![1];
    let mut via = vec![PathEdge {
        parent: 0,
        symbol: 0,
    }];
    let mut seen = numbers(t.states, 0);
    let eof = t.columns.len() - 1;
    let mut why = String::new();
    for i in 0..t.states + 1 {
        if i >= queue.len() {
            break;
        }
        let s = queue[i];
        for k in 0..eof + 1 {
            let e = edge(t, s, k);
            let to = e >> 1;
            if (i == 0 || (e & 1) == 0) && (i > 0 || k != eof) && (to == 0 || seen[to] == 0) {
                via.push(PathEdge {
                    parent: i,
                    symbol: k,
                });
                if to == 0 {
                    let path = reverse_path(&via, 0, via.len() - 1);
                    let mut word = String::new();
                    why = "uncovered class path:".to_string();
                    for j in 0..path.len() {
                        let sym = path[path.len() - 1 - j];
                        why.push(' ');
                        if sym == eof {
                            why.push_str("EOF");
                        } else {
                            regex_decimal(&mut why, sym);
                            word.push_str(&from_scalar(alphabet[sym]));
                        }
                    }
                    why.push_str("; input: ");
                    why.push_str(&word);
                    break;
                }
                seen[to] = 1;
                queue.push(to);
            }
        }
        if !why.is_empty() {
            break;
        }
    }
    why
}

/// Count actual transitions including the lookahead at each piece end and all
/// replay from the last saved end. The input holds class IDs, not UTF-8 bytes.
pub(crate) fn transitions(t: &Table, input: &[u8]) -> usize {
    let mut steps: usize = 0;
    {
        let mut start = 0;
        loop {
            if start >= input.len() {
                break;
            }
            let end: usize = {
                let mut s = 1;
                let mut p = start;
                let mut saved = start;
                loop {
                    let k: usize = if p == input.len() {
                        t.columns.len() - 1
                    } else {
                        input[p] as usize
                    };
                    let e = edge(t, s, k);
                    steps += 1;
                    let last: usize = if (e & 1) == 1 { p } else { saved };
                    if e < 2 {
                        break last;
                    }
                    (s, p, saved) = (e >> 1, p + 1, last);
                    continue;
                }
            };
            if end <= start {
                steps = usize::MAX;
                break;
            }
            start = end;
            continue;
        }
    }
    steps
}

pub(crate) fn finish(raw: &Table, alphabet: &[u32]) -> Build {
    let table = compact(raw);
    let hole = uncovered(&table, alphabet);
    if !hole.is_empty() {
        Build::Refused { reason: hole }
    } else {
        let why = work_check(&table, alphabet);
        if why.is_empty() {
            Build::Ready { table }
        } else {
            Build::Refused { reason: why }
        }
    }
}

/// Each discovery records one edge, not a copy of the word that reached its parent.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct PathEdge {
    pub(crate) parent: usize,
    pub(crate) symbol: usize,
}

pub(crate) fn reverse_path(via: &[PathEdge], start: usize, end: usize) -> Vec<usize> {
    let mut word = Vec::new();
    {
        let mut s = end;
        loop {
            if s == start || via[s].parent == usize::MAX {
                break;
            }
            word.push(via[s].symbol);
            s = via[s].parent;
            continue;
        }
    }
    word
}

/// Shortest paths reaching each live state, optionally without saving. An
/// empty word means the start or an unreachable state. Acyclic stretches without a save have at
/// most `states` steps, so only cycles can create unbounded replay.
pub(crate) fn paths(t: &Table, start: usize, without_save: bool) -> Vec<PathEdge> {
    let mut via = vec![
        PathEdge {
            parent: usize::MAX,
            symbol: 0
        };
        t.states
    ];
    let mut queue = vec![start];
    let mut seen = numbers(t.states, 0);
    seen[start] = 1;
    for i in 0..t.states {
        if i >= queue.len() {
            break;
        }
        let s = queue[i];
        for k in 0..t.columns.len() - 1 {
            let e = edge(t, s, k);
            let to = e >> 1;
            if to != 0 && (!without_save || (e & 1) == 0) && seen[to] == 0 {
                via[to] = PathEdge {
                    parent: s,
                    symbol: k,
                };
                queue.push(to);
                seen[to] = 1;
            }
        }
    }
    via
}

/// Pump every edge that can begin a non-saving cycle, following a shortest
/// path back to its origin. Terminate the run at EOF or a
/// real symbol. Refuse measured work above four transitions per input byte.
/// This is a stress gate, not a claim that finite probes decide asymptotics.
pub(crate) fn work_check(t: &Table, alphabet: &[u32]) -> String {
    let mut widths: Vec<usize> = Vec::with_capacity(alphabet.len());
    for i in 0..alphabet.len() {
        widths.push(from_scalar(alphabet[i]).len());
    }
    let prefixes = paths(t, 1, false);
    let mut why = String::new();
    let mut backs = vec![Vec::new()];
    for s in 1..t.states {
        backs.push(paths(t, s, true));
    }
    for s in 1..t.states {
        for k in 0..t.columns.len() - 1 {
            let e = edge(t, s, k);
            let to = e >> 1;
            if to == 0 || (e & 1) != 0 {
                continue;
            }
            let back = reverse_path(&backs[to], to, s);
            if to != s && back.is_empty() {
                continue;
            }
            let prefix = reverse_path(&prefixes, 1, s);
            let mut run = Vec::new();
            for j in 0..prefix.len() {
                run.push(prefix[prefix.len() - 1 - j] as u8);
            }
            for _r in 0..64usize {
                run.push(k as u8);
                for j in 0..back.len() {
                    run.push(back[back.len() - 1 - j] as u8);
                }
            }
            let mut run_bytes: usize = 0;
            for i in 0..run.len() {
                run_bytes += widths[run[i] as usize];
            }
            for tail in 0..t.columns.len() {
                let mut bytes = run_bytes;
                let has_tail = tail + 1 < t.columns.len();
                if has_tail {
                    run.push(tail as u8);
                    bytes += widths[tail];
                }
                let steps = transitions(t, &run);
                if has_tail {
                    run.pop().unwrap();
                }
                if steps > 4 * bytes {
                    why = "work limit: ".to_string();
                    regex_decimal(&mut why, steps);
                    why.push_str(" transitions / ");
                    regex_decimal(&mut why, bytes);
                    why.push_str(" bytes exceeds 4 per byte; cycle at state ");
                    regex_decimal(&mut why, s);
                    break;
                }
            }
            if !why.is_empty() {
                break;
            }
        }
        if !why.is_empty() {
            break;
        }
    }
    why
}

/// Read one piece of valid UTF-8. ASCII uses an inline table; wide scalars use
/// a deduplicated two-stage map (256 scalars per page). Both maps hold class IDs. An empty `pages`
/// means the pattern split nothing beyond ASCII, so every wide scalar is the one class `cells[0]`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Alphabet {
    pub ascii: [u8; 128],
    pub pages: Vec<u16>,
    pub cells: Vec<u8>,
    pub raw_ill: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Run {
    pub lo: usize,
    pub hi: usize,
}

/// A scanner edge: the next row (shifted up 8, 0 to stop), whether taking it saves the cut,
/// and whether it loops its row over the row's ASCII run.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Edge {
    pub raw: u16,
}

impl Edge {
    pub fn next(self) -> usize {
        self.raw as usize & 0xff00
    }
}

impl Edge {
    pub fn saves(self) -> bool {
        (self.raw & 1) != 0
    }
}

impl Edge {
    pub fn runs(self) -> bool {
        (self.raw & 2) != 0
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Scanner {
    pub(crate) first: [u16; 128],
    pub(crate) eof: usize,
    pub(crate) edges: Vec<Edge>,
    pub(crate) pages: Vec<u16>,
    pub(crate) cells: Vec<u8>,
    pub(crate) runs: Vec<Run>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cut {
    At { end: usize },
    Pending,
}

impl Scanner {
    /// A valid inert `Scanner` with two states and no accepting transitions. `end` stops at the
    /// starting offset for ASCII, EOF, and valid wide scalars (or `d.len` on invalid UTF-8);
    /// `end_open` returns `Cut.Pending` only at EOF or an incomplete valid UTF-8 prefix.
    pub fn empty() -> Scanner {
        let s = Scanner {
            first: [0; 128],
            eof: 128,
            edges: vec![Edge { raw: 0 }; 512],
            pages: Vec::new(),
            cells: vec![0],
            runs: vec![Run { lo: 0, hi: 0 }; 2],
        };
        assert!(scanner_tables_valid(&s));
        s
    }
}

impl Scanner {
    /// Construct a `Scanner` from serialized tables after validating every cross-table index, row
    /// alignment, class bound, and SWAR run invariant needed so `end` and `end_open` never trap.
    pub fn from_tables(
        first: &[u16; 128],
        eof: usize,
        edges: Vec<Edge>,
        pages: Vec<u16>,
        cells: Vec<u8>,
        runs: Vec<Run>,
    ) -> Option<Scanner> {
        let s = Scanner {
            first: *first,
            eof,
            edges,
            pages,
            cells,
            runs,
        };
        if scanner_tables_valid(&s) {
            Some(s)
        } else {
            None
        }
    }
}

pub(crate) fn scanner_tables_valid(s: &Scanner) -> bool {
    let edge_cnt = s.edges.len();
    let page_cnt = s.pages.len();
    let cell_cnt = s.cells.len();
    let run_cnt = s.runs.len();
    if s.eof < 128
        || s.eof >= 256
        || !(512..=65536).contains(&edge_cnt)
        || (edge_cnt & 255) != 0
        || run_cnt != (edge_cnt >> 8)
    {
        return false;
    }
    if !((page_cnt == 0 && cell_cnt >= 1) || page_cnt == 4352) {
        return false;
    }
    for b in 0..128 {
        let f = s.first[b] as usize;
        if (f & 255) != 0 || f >= edge_cnt {
            return false;
        }
    }
    let ones: usize = 0x0101010101010101;
    for i in 0..run_cnt {
        let r = s.runs[i];
        let lo = r.lo & 255;
        let hi = r.hi & 255;
        if lo > hi || hi >= 128 || r.lo != lo * ones || r.hi != hi * ones {
            return false;
        }
        let row = i << 8;
        let mut marked = false;
        for key in 0..256 {
            let e = s.edges[row + key];
            if (e.raw & 0x00fc) != 0 || e.next() >= edge_cnt {
                return false;
            }
            if e.runs() {
                if key < lo || key > hi {
                    return false;
                }
                marked = true;
            }
        }
        // The bulk step skips every byte in the interval, even an unmarked edge.
        if marked {
            let save = s.edges[row + lo].saves();
            for key in lo..=hi {
                let e = s.edges[row + key];
                if e.next() != row || e.saves() != save {
                    return false;
                }
            }
        }
    }
    for i in 0..page_cnt {
        if ((s.pages[i] as usize) << 8) + 256 > cell_cnt {
            return false;
        }
    }
    for i in 0..cell_cnt {
        if s.cells[i] >= 128 {
            return false;
        }
    }
    true
}

/// Whether `t` and `alphabet` agree well enough for `reader` to build a scanner: exactly one
/// column name per input class (the last is EOF), one nonempty `stride`-wide edge row per state
/// (two to 256 states, so a row index fits an `Edge`), and a class map naming only columns the
/// table holds. Reading the map before checking it is what would trap on a malformed table, so
/// `reader` asserts this first and a decoder can refuse a hostile table without building one.
/// A minimized table may merge every class into one column, so `stride` counts from one.
pub fn reader_tables_valid(t: &Table, alphabet: &Alphabet) -> bool {
    let col_cnt = t.columns.len();
    if t.stride < 1 || col_cnt < 1 || t.states < 2 || t.states > 256 {
        return false;
    }
    // `states` is 2..=256 here, so a division proves `edges.len() == states * stride` without the
    // product overflowing first on a hostile table whose `stride` is any `u64`.
    if t.edges.len() / t.states != t.stride || !t.edges.len().is_multiple_of(t.states) {
        return false;
    }
    for i in 0..t.edges.len() {
        if (t.edges[i] as usize >> 1) >= t.states {
            return false;
        }
    }
    for k in 0..col_cnt {
        if t.columns[k] as usize >= t.stride {
            return false;
        }
    }
    // The EOF edge is `128 + columns[col_cnt - 1]`, an index into one 256-entry row.
    if t.columns[col_cnt - 1] as usize >= 128 {
        return false;
    }
    for b in 0..128 {
        if alphabet.ascii[b] as usize >= col_cnt {
            return false;
        }
    }
    let page_cnt = alphabet.pages.len();
    let cell_cnt = alphabet.cells.len();
    // Either no pages (every wide scalar is `cells[0]`) or one page per 256 scalars.
    if !((page_cnt == 0 && cell_cnt >= 1) || page_cnt == 4352) {
        return false;
    }
    for i in 0..page_cnt {
        if ((alphabet.pages[i] as usize) << 8) + 256 > cell_cnt {
            return false;
        }
    }
    for i in 0..cell_cnt {
        let raw = alphabet.cells[i] as usize;
        if raw >= col_cnt || t.columns[raw] >= 128 {
            return false;
        }
    }
    true
}

/// Map raw classes to compact columns once. For each state, record its longest
/// contiguous ASCII interval that loops with the same save bit. Mark only edges
/// with that action. Other self-loops still use the ordinary table walk.
pub fn reader(t: &Table, alphabet: &Alphabet) -> Scanner {
    // A table and class map that disagree describe no scanner: refuse before the first index
    // (below reads `columns[columns.len() - 1]` and every class) instead of trapping on one.
    assert!(reader_tables_valid(t, alphabet));
    let mut a = alphabet.clone();
    for i in 0..128 {
        a.ascii[i] = t.columns[alphabet.ascii[i] as usize];
    }
    for i in 0..a.cells.len() {
        a.cells[i] = t.columns[alphabet.cells[i] as usize];
    }
    let mut runs: Vec<Run> = Vec::new();
    let mut edges: Vec<Edge> = Vec::new();
    for state in 0..t.states {
        let mut low: usize = 0;
        let mut length: usize = 0;
        let mut count: usize = 0;
        let mut prior: usize = 0;
        for b in 0..128 {
            let e = edge(t, state, alphabet.ascii[b] as usize);
            count = if e >> 1 != state {
                0
            } else if e != prior {
                1
            } else {
                count + 1
            };
            if count > 0 && count >= length {
                low = b + 1 - count;
                length = count;
            }
            prior = e;
        }
        let ones: usize = 0x0101010101010101;
        runs.push(Run {
            lo: low * ones,
            hi: (low + (if length == 0 { 0 } else { length - 1 })) * ones,
        });
        for key in 0..256 {
            let col: usize = if key < 128 {
                a.ascii[key] as usize
            } else {
                key - 128
            };
            let e: usize = if col < t.stride {
                t.edges[state * t.stride + col] as usize
            } else {
                0
            };
            let fast: usize = if key < 128 && key >= low && key < low + length {
                2
            } else {
                0
            };
            edges.push(Edge {
                raw: ((e >> 1) << 8 | (e & 1) | fast) as u16,
            });
        }
    }
    let mut first: [u16; 128] = [0; 128];
    for b in 0..128 {
        first[b] = edges[256 + b].next() as u16;
    }
    let eof = 128 + t.columns[t.columns.len() - 1] as usize;
    let Alphabet { pages, cells, .. } = &a;
    let s = Scanner {
        first,
        eof,
        edges,
        pages: pages.to_vec(),
        cells: cells.to_vec(),
        runs,
    };
    // A compiler-produced table must satisfy the same invariants as a decoded one.
    assert!(scanner_tables_valid(&s));
    s
}

/// No scalar: the bytes at a position are not one well-formed UTF-8 scalar, so no class matches.
pub(crate) const WIDE_NONE: usize = usize::MAX;

/// The class of the wide scalar at `at`, or `WIDE_NONE` when the bytes there are short of the
/// length their lead byte announces, a stray continuation byte, an overlong spelling (`C0 AF` is
/// `/` written twice), a missing continuation byte, a surrogate, or past U+10FFFF. `end` takes
/// input a caller promised is valid UTF-8; this keeps a broken promise from becoming a bounds trap
/// or a piece matched through an overlong encoding.
#[inline]
pub(crate) fn wide_class(a: &Scanner, d: &[u8], at: usize, width: usize) -> usize {
    if width < 2 || width > d.len() - at {
        return WIDE_NONE;
    }
    let b = d[at] as usize;
    let lead = if width == 2 {
        (194..=223).contains(&b)
    } else if width == 3 {
        (224..=239).contains(&b)
    } else {
        (240..=244).contains(&b)
    };
    if !lead {
        return WIDE_NONE;
    }
    let z = d[at + 1] as usize & 63;
    let c: usize = if width == 2 {
        (b & 31) << 6 | z
    } else if width == 3 {
        (b & 15) << 12 | z << 6 | (d[at + 2] as usize & 63)
    } else {
        (b & 7) << 18 | z << 12 | (d[at + 2] as usize & 63) << 6 | (d[at + 3] as usize & 63)
    };
    let least: usize = if width == 2 {
        128
    } else if width == 3 {
        2048
    } else {
        65536
    };
    let mut ok = c >= least && c <= 1114111 && !(55296..57344).contains(&c);
    for i in 1..width {
        if (d[at + i] & 192) != 128 {
            ok = false;
        }
    }
    if !ok {
        WIDE_NONE
    } else if a.pages.is_empty() {
        a.cells[0] as usize
    } else {
        a.cells[(a.pages[c >> 8] as usize) << 8 | (c & 255)] as usize
    }
}

/// Whether the truncated UTF-8 prefix at `at` can still grow into one valid RFC 3629 scalar once
/// unseen bytes arrive. Delegates to `std.bytes.utf8_step`, which owns the single RFC 3629 table:
/// a viable cut-off fails at `d.len`, while any doomed byte fails strictly before `d.len`.
pub(crate) fn utf8_can_complete(d: &[u8], at: usize) -> bool {
    if at >= d.len() {
        return false;
    }
    match (|| {
        let _ = utf8_step(d, at)?;
        Ok(false)
    })() {
        Ok(v) => v,
        Err(Malformed { at: bad }) => bad == d.len(),
    }
}

/// `Pending` while unseen input could still decide the piece, `At` once the piece ends here.
/// Every definitive end is strictly past the start for valid compiled tables on nonempty input,
/// though a hostile table's zero entry stops immediately at `i`. No EOF edge is fed while open.
/// An ill-formed scalar ends the piece at it, and one at the piece's first byte stops at `d.len`,
/// so a caller that breaks the valid-UTF-8 promise gets a stop and never reads past the buffer.
#[inline(always)]
pub(crate) fn walk(s: &Scanner, d: &[u8], i: usize, open: bool) -> Cut {
    let ascii = i < d.len() && d[i] < 128;
    let initial: usize = if ascii {
        s.first[d[i] as usize] as usize
    } else {
        256
    };
    if initial == 0 {
        return Cut::At { end: i };
    }
    let edges = &s.edges[..];
    {
        let mut p = if ascii { i + 1 } else { i };
        let mut row = initial;
        let mut saved = i;
        loop {
            if p >= d.len() {
                if open {
                    break Cut::Pending;
                }
                break Cut::At {
                    end: if edges[row | s.eof].saves() { p } else { saved },
                };
            }
            let b = d[p];
            let mut width: usize = 1;
            let mut key = b as usize;
            if b >= 128 {
                width = scalar_len(b);
                if open && width > d.len() - p && utf8_can_complete(d, p) {
                    break Cut::Pending;
                }
                let wide = wide_class(s, d, p, width);
                if wide == WIDE_NONE {
                    break Cut::At {
                        end: if p > i { p } else { d.len() },
                    };
                }
                key = wide + 128;
            }
            let e = edges[row | key];
            let next = e.next();
            let last: usize = if e.saves() { p } else { saved };
            if next == 0 {
                break Cut::At { end: last };
            }
            if e.runs() && width == 1 {
                let r = s.runs[row >> 8];
                let bulk: usize = {
                    let mut q = p + 1;
                    loop {
                        if d.len() - q < 8 {
                            break q;
                        }
                        let w = load_u64_le(d, q);
                        let outside = w | w.wrapping_sub(r.lo) | r.hi.wrapping_sub(w);
                        if (outside & 0x8080808080808080) != 0 {
                            break q;
                        }
                        q += 8;
                        continue;
                    }
                };
                let lo = (r.lo & 255) as u8;
                let span = ((r.hi - r.lo) & 255) as u8;
                let stop: usize = {
                    let mut q = bulk;
                    loop {
                        if q >= d.len() || d[q].wrapping_sub(lo) > span {
                            break q;
                        }
                        q += 1;
                        continue;
                    }
                };
                (p, saved) = (stop, if e.saves() { stop - 1 } else { last });
                continue;
            } else {
                (p, row, saved) = (p + width, next, last);
                continue;
            }
        }
    }
}

/// `i` past the buffer is no position in it: the piece ends at `d.len`.
pub fn end(s: &Scanner, d: &[u8], i: usize) -> usize {
    if i > d.len() {
        return d.len();
    }
    match walk(s, d, i, false) {
        Cut::At { end: hi } => hi,
        Cut::Pending => d.len(),
    }
}

/// A definitively known piece end, or `Pending` if the decision requires unseen
/// input (including the tail of a partially received UTF-8 scalar). A complete but ill-formed
/// scalar is no such case, and neither is an incomplete one no later byte could repair: both end
/// the piece, as `end` does, instead of waiting for bytes that could never arrive.
pub fn end_open(s: &Scanner, d: &[u8], i: usize) -> Cut {
    if i > d.len() {
        return Cut::At { end: d.len() };
    }
    walk(s, d, i, true)
}
