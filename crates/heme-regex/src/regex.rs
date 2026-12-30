//! `pkg/regex/regex.blood`.
use crate::*;

/// Ordered Thompson programs over a caller-supplied partition of the scalar alphabet.
/// Node addresses are continuations: build from the end back to the start. Bit `k` in a
/// mask names input class `k`; the last class is the distinct end-of-input symbol.
#[derive(Clone, Copy, Debug)]
pub(crate) enum Node {
Take { mask: u64, to: u64 },
Fork { first: u64, second: u64 },
Ahead { mask: u64, to: u64, inv: bool },
Match,
}

/// The most NFA nodes one pattern may build. Bounded repeats multiply, so the twenty-five bytes
/// `((((a{64}){64}){64}){64})` ask for 16.7M nodes and eleven levels overflow a `u64`; the budget
/// turns both into a refusal.
pub(crate) const MAX_NODES: u64 = 16384;

/// The most NFA node visits one compile may spend. An ordered subset construction whose state
/// sets explode (for example `(a|b)*a(a|b){20}`) refuses here instead of interning thousands of
/// sets first.
pub(crate) const COMPILE_WORK_BUDGET: u64 = 32768;

#[derive(Clone, Debug)]
pub(crate) struct Nfa {
pub(crate) nodes: Vec<Node>,
pub(crate) star_slots: Vec<u64>,
pub(crate) open_heads: Vec<u64>,
pub(crate) eps_visits: u64,
pub(crate) over: bool,
}

pub(crate) fn nfa() -> Nfa {
Nfa { nodes: Vec::new(), star_slots: Vec::new(), open_heads: Vec::new(), eps_visits: 0, over: false }
}

/// Append `v`, or record that the budget is spent: `over` keeps every builder to `MAX_NODES`
/// nodes, and `node_over` is the one message a refusal carries.
pub(crate) fn add(n: &mut Nfa, v: Node) -> u64 {
let id: u64 = n.nodes.len() as u64;
if id >= MAX_NODES {
n.over = true;
} else {
n.nodes.push(v);
}
id
}

pub(crate) fn accept(n: &mut Nfa) -> u64 {
add(n, Node::Match)
}

pub(crate) fn take(n: &mut Nfa, mask: u64, to: u64) -> u64 {
add(n, Node::Take { mask, to })
}

pub(crate) fn alt(n: &mut Nfa, first: u64, second: u64) -> u64 {
add(n, Node::Fork { first, second })
}

/// Inspect but do not consume the next symbol. `$` uses only the EOF bit;
/// `(?!\S)` uses whitespace plus EOF. The continuation can be any node.
pub(crate) fn ahead(n: &mut Nfa, mask: u64, to: u64) -> u64 {
add(n, Node::Ahead { mask, to, inv: false })
}

/// Like `ahead`, but also succeeds immediately before an ill-formed UTF-8 byte (for `\b`/`\B`,
/// whole-word exits, possessive exits, and byte-mode or empty `(?!X)`).
pub(crate) fn ahead_inv(n: &mut Nfa, mask: u64, to: u64) -> u64 {
add(n, Node::Ahead { mask, to, inv: true })
}

/// Build a greedy repeat of a whole subexpression back to front: emit its body
/// with `head` as its continuation, then tie the back edge with `close_repeat`.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Repeat {
pub(crate) head: u64,
pub(crate) exit: u64,
}

pub(crate) fn open_repeat(n: &mut Nfa, exit: u64) -> Repeat {
let head = alt(n, exit, exit);
n.open_heads.push(head);
Repeat { head, exit }
}

pub(crate) fn drop_open_repeat(n: &mut Nfa, head: u64) {
let len = n.open_heads.len() as u64;
for k in 0..len {
let i = len - 1 - k;
if n.open_heads[i as usize] == head {
let last = n.open_heads.pop().expect("pop of an empty buffer");
if i + 1 < len {
n.open_heads[i as usize] = last;
}
return;
}
}
}

pub(crate) fn close_repeat(n: &mut Nfa, r: Repeat, body: u64) -> u64 {
drop_open_repeat(n, r.head);
if n.over || r.head >= n.nodes.len() as u64 {
return r.head;
}
n.nodes[r.head as usize] = Node::Fork { first: body, second: r.exit };
r.head
}

pub(crate) fn eps_enqueue(n: &Nfa, queue: &mut [u64; 64], tail: &mut u64, pc: u64) -> bool {
if pc >= n.nodes.len() as u64 {
return false;
}
if matches!(n.nodes[pc as usize], Node::Match | Node::Take { .. }) {
return true;
}
for i in 0..*tail {
if queue[i as usize] == pc {
return true;
}
}
if *tail >= 64 {
return false;
}
queue[*tail as usize] = pc;
*tail += 1;
true
}

/// Whether `to`'s epsilon frontier is finalized and cannot reach any open repeat head (always a
/// `Fork { first: exit, second: exit }` in `n.open_heads`). Caps at 64 distinct epsilon nodes per
/// call and `COMPILE_WORK_BUDGET` cumulative epsilon-node visits per `Nfa`, failing closed.
pub(crate) fn eps_closed(n: &mut Nfa, to: u64) -> bool {
if n.over {
return false;
}
if n.open_heads.is_empty() {
return true;
}
let mut queue: [u64; 64] = [0u64; 64];
let mut tail: u64 = 0;
if !eps_enqueue(n, &mut queue, &mut tail, to) {
return false;
}
let mut head: u64 = 0;
while head < tail {
if n.eps_visits >= COMPILE_WORK_BUDGET {
return false;
}
n.eps_visits += 1;
let pc = queue[head as usize];
head += 1;
match n.nodes[pc as usize] {
Node::Match | Node::Take { .. } => {},
Node::Ahead { to: nx, .. } => if !eps_enqueue(n, &mut queue, &mut tail, nx) {
return false;
},
Node::Fork { first, second } => {
if first == second {
for i in 0..n.open_heads.len() as u64 {
if n.open_heads[i as usize] == pc {
return false;
}
}
}
if !eps_enqueue(n, &mut queue, &mut tail, first) {
return false;
}
if second != first && !eps_enqueue(n, &mut queue, &mut tail, second) {
return false;
}
},
}
}
true
}

/// Reuse an existing single-symbol `mask*` loop with the same `lazy` priority and `to` exit when
/// safe. Greedy heads queue `Take` before `to`, so copies are always bisimilar; lazy heads visit
/// `to` first, so sharing across an epsilon cycle can prune a second lazy head and is allowed only
/// when `eps_closed(mut n, to)` holds (no open repeat, or <= 64 epsilon nodes all ending at `Match`
/// or `Take`). One direct-mapped cache slot per `(mask, to, lazy)` gives O(1) lookup, verified on
/// hit before running `eps_closed` (lazy entries are only inserted once closed, and only open repeat
/// heads are ever patched during lowering; a greedy entry's exit precedes `id` so it cannot be a
/// `Take` looping back to `id`).
pub(crate) fn star_shared(n: &mut Nfa, mask: u64, to: u64, lazy: bool) -> u64 {
let h: u64 = mask.wrapping_mul(rt::hash::FNV_PRIME) ^ to.wrapping_mul(rt::hash::FNV_BASIS) ^ (if lazy {
1
} else {
0
});
let slot: u64 = (h ^ (h >> 32)) & 255;
if !n.over && !n.star_slots.is_empty() {
let entry: u64 = n.star_slots[slot as usize];
if entry != 0 && entry <= n.nodes.len() as u64 {
let id: u64 = entry - 1;
if let Node::Fork { first, second } = n.nodes[id as usize] {
let (loop_id, exit_id) = if lazy {
(second, first)
} else {
(first, second)
};
if exit_id == to && loop_id < n.nodes.len() as u64 {
if let Node::Take { mask: tm, to: tt } = n.nodes[loop_id as usize] && tm == mask && tt == id {
return id;
}
}
}
}
}
if lazy && !eps_closed(n, to) {
let r = open_repeat(n, to);
let body = take(n, mask, r.head);
return close_repeat_lazy(n, r, body);
}
let r: Repeat = open_repeat(n, to);
let body: u64 = take(n, mask, r.head);
let id: u64 = if lazy {
close_repeat_lazy(n, r, body)
} else {
close_repeat(n, r, body)
};
if !n.over && id < n.nodes.len() as u64 {
if n.star_slots.is_empty() {
n.star_slots = vec![0; 256];
}
n.star_slots[slot as usize] = id + 1;
}
id
}

pub(crate) fn star(n: &mut Nfa, mask: u64, to: u64) -> u64 {
star_shared(n, mask, to, false)
}

/// `mask{min,max}+`, with `u64.MAX` for no upper bound (other bounds are the
/// parser's unrolling budget). At the maximum the continuation is unconditional.
/// Before the maximum a thread cannot exit while it could consume one more.
pub(crate) fn possessive(n: &mut Nfa, mask: u64, min: u64, max: u64, to: u64) -> u64 {
assert!(min <= max);
let exit: u64 = ahead_inv(n, mask ^ u64::MAX, to);
let mut p: u64 = to;
if max == u64::MAX {
p = star(n, mask, exit);
} else {
for _i in min..max {
let more: u64 = take(n, mask, p);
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
#[derive(Clone, Debug)]
pub struct Table {
pub states: u64,
pub stride: u64,
pub columns: Vec<u8>,
pub edges: Vec<u16>,
}

pub(crate) fn edge(t: &Table, state: u64, symbol: u64) -> u64 {
t.edges[(state * t.stride + t.columns[symbol as usize] as u64) as usize] as u64
}

#[derive(Clone, Debug)]
pub(crate) enum Build {
Ready(Table),
Refused(Str),
}

pub(crate) fn numbers(n: u64, value: u64) -> Vec<u64> {
vec![value; n as usize]
}

pub(crate) fn same_list(a: &Vec<u64>, b: &Vec<u64>) -> bool {
let mut same: bool = a.len() == b.len();
if same {
for i in 0..a.len() as u64 {
if a[i as usize] != b[i as usize] {
same = false;
break;
}
}
}
same
}

pub(crate) fn list_hash(list: &Vec<u64>) -> u64 {
let mut h: u64 = rt::hash::FNV_BASIS;
for i in 0..list.len() as u64 {
h = (h ^ list[i as usize]).wrapping_mul(rt::hash::FNV_PRIME);
}
h
}

/// Put the states a caller built before its first `intern` into the index.
pub(crate) fn index_seed(states: &Vec<Vec<u64>>, index: &mut Vec<u64>) {
let cap: u64 = index.len() as u64;
if cap == 0 || (cap & (cap - 1)) != 0 {
return;
}
let mask: u64 = cap - 1;
for i in 0..states.len() as u64 {
let mut slot: u64 = list_hash(&states[i as usize]) & mask;
for _step in 0..cap {
if index[slot as usize] == 0 {
index[slot as usize] = i + 1;
break;
}
slot = (slot + 1) & mask;
}
}
}

/// Ensure `index` is a power-of-two table strictly larger than `states.len() * 2` (so at least
/// half its slots remain empty before the next insertion), doubling and reseeding on growth.
pub(crate) fn index_ensure(states: &Vec<Vec<u64>>, index: &mut Vec<u64>) {
let cap: u64 = index.len() as u64;
if cap > 0 && (cap & (cap - 1)) == 0 && states.len() as u64 * 2 < cap {
return;
}
let need: u64 = states.len() as u64 * 2 + 1;
let mut next_cap: u64 = 64;
while next_cap < need {
next_cap = next_cap * 2;
}
*index = vec![0; next_cap as usize];
index_seed(states, index);
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct InternSlot {
pub(crate) found: bool,
pub(crate) val: u64,
}

/// Bounded linear probe for `list` in power-of-two `index` (`<= index.len()` steps).
/// Returns `(true, state_id)` on hit, `(false, slot)` on an empty slot, or `(false, cap)` if full.
pub(crate) fn intern_probe(states: &Vec<Vec<u64>>, index: &Vec<u64>, list: &Vec<u64>, hash: u64) -> InternSlot {
let cap: u64 = index.len() as u64;
if cap == 0 || (cap & (cap - 1)) != 0 {
return InternSlot { found: false, val: cap };
}
let mask: u64 = cap - 1;
let mut slot: u64 = hash & mask;
for _step in 0..cap {
let at: u64 = index[slot as usize];
if at == 0 {
return InternSlot { found: false, val: slot };
}
if at - 1 < states.len() as u64 && same_list(&states[(at - 1) as usize], list) {
return InternSlot { found: true, val: at - 1 };
}
slot = (slot + 1) & mask;
}
InternSlot { found: false, val: cap }
}

pub(crate) fn intern_find(states: &Vec<Vec<u64>>, index: &mut Vec<u64>, list: &Vec<u64>) -> InternSlot {
index_ensure(states, index);
let h: u64 = list_hash(list);
let p: InternSlot = intern_probe(states, index, list, h);
if p.found || p.val < index.len() as u64 {
return p;
}
// Defensive rebuild if a caller passed a stale/saturated table with no empty slot.
let need: u64 = states.len() as u64 * 2 + 1;
let mut next_cap: u64 = 64;
while next_cap < need {
next_cap = next_cap * 2;
}
*index = vec![0; next_cap as usize];
index_seed(states, index);
intern_probe(states, index, list, h)
}

/// Intern `list` through an open-addressed index holding `state + 1` (zero is empty): grows
/// before insertion when `states.len() * 2 >= index.len()` and probes at most `index.len()` slots.
/// Like `intern`, cloning `list` only when inserting a previously unseen state.
pub(crate) fn intern_cloned(states: &mut Vec<Vec<u64>>, index: &mut Vec<u64>, list: &Vec<u64>) -> u64 {
let p: InternSlot = intern_find(states, index, list);
if p.found {
return p.val;
}
let id: u64 = states.len() as u64;
states.push(rt::clone_vec(list));
if p.val < index.len() as u64 {
index[p.val as usize] = id + 1;
}
id
}

pub(crate) fn intern(states: &mut Vec<Vec<u64>>, index: &mut Vec<u64>, list: Vec<u64>) -> u64 {
let p: InternSlot = intern_find(states, index, &list);
if p.found {
return p.val;
}
let id: u64 = states.len() as u64;
states.push(list);
if p.val < index.len() as u64 {
index[p.val as usize] = id + 1;
}
id
}

/// One generation per edge. The stack explores the first alternative completely before
/// the second; revisiting a node at the same position cannot improve its priority.
/// At Match, higher-priority continuations already in `next` survive, lower ones do not.
/// `visits` counts the nodes the stack popped, the work the compile budget charges.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Step {
pub(crate) save: u64,
pub(crate) visits: u64,
}

pub(crate) fn step(n: &Nfa, threads: &Vec<u64>, k: u64, eof: u64, next: &mut Vec<u64>, seen: &mut Vec<u64>, queued: &mut Vec<u64>, gen_: u64) -> Step {
let mut stack: Vec<u64> = Vec::new();
let mut visits: u64 = 0;
for i in 0..threads.len() as u64 {
stack.push(threads[(threads.len() as u64 - 1 - i) as usize]);
}
loop {
if stack.is_empty() {
break Step { save: 0, visits };
}
let pc: u64 = stack.pop().expect("pop of an empty buffer");
if seen[pc as usize] != gen_ {
seen[pc as usize] = gen_;
visits = visits + 1;
match n.nodes[pc as usize] {
Node::Match => {
break Step { save: 1, visits };
},
Node::Fork { first, second } => {
stack.push(second);
stack.push(first);
},
Node::Ahead { mask, to, inv: _ } => {
if (mask >> k & 1) != 0 {
stack.push(to);
}
},
Node::Take { mask, to } => {
if k != eof && (mask >> k & 1) != 0 && queued[to as usize] != gen_ {
queued[to as usize] = gen_;
next.push(to);
}
},
}
}
continue;
}
}

/// One representative scalar per class, in bit order. Use a shortest UTF-8
/// representative so replay probes test the worst byte width. EOF is implicit.
pub(crate) fn compile(n: &Nfa, root: u64, representatives: &str) -> Build {
let mut alphabet: Vec<u32> = Vec::new();
let mut at: u64 = 0;
for _i in 0..representatives.len() as u64 {
if at == representatives.len() as u64 {
break;
}
alphabet.push(rt::text::scalar_at(representatives, at));
at = at + rt::text::scalar_len(representatives.as_bytes()[at as usize]);
}
let classes: u64 = alphabet.len() as u64 + 1;
let why: Str = check_input(n, root, classes);
if !why.is_empty() {
Build::Refused(why)
} else {
subsets(n, root, classes, &alphabet)
}
}

pub(crate) fn check_input(n: &Nfa, root: u64, classes: u64) -> Str {
let mut why: Str = node_over(n);
let nodes: u64 = n.nodes.len() as u64;
if !why.is_empty() {} else if classes < 2 || classes > 64 {
why = Str::lit("class count ");
regex_decimal(&mut why, classes);
why.push_str(" outside 2..64 including EOF");
} else if root >= nodes {
why = Str::lit("root outside NFA");
} else {
for pc in 0..nodes {
let ok: bool = match n.nodes[pc as usize] {
Node::Match => true,
Node::Fork { first, second } => first < nodes && second < nodes,
Node::Ahead { mask: _, to, inv: _ } => to < nodes,
Node::Take { mask: _, to } => to < nodes,
};
if !ok {
why = Str::lit("invalid continuation at node ");
regex_decimal(&mut why, pc);
break;
}
}
}
why
}

pub(crate) fn subsets(n: &Nfa, root: u64, classes: u64, alphabet: &Vec<u32>) -> Build {
let nodes: u64 = n.nodes.len() as u64;
let mut states: Vec<Vec<u64>> = vec![Vec::new()];
states.push(vec![root]);
let mut seen: Vec<u64> = numbers(nodes, 0);
let mut queued: Vec<u64> = numbers(nodes, 0);
let mut edges: Vec<u16> = Vec::new();
let mut columns: Vec<u8> = Vec::new();
let mut index: Vec<u64> = vec![0; 512];
index_seed(&states, &mut index);
for k in 0..classes {
columns.push(k as u8);
edges.push(0);
}
let mut spent: u64 = 0;
let mut blow: bool = false;
let refused: bool = {
let mut s: u64 = 1;
loop {
if s >= states.len() as u64 {
break false;
}
for k in 0..classes {
let mut next: Vec<u64> = Vec::new();
let st: Step = step(n, &states[s as usize], k, classes - 1, &mut next, &mut seen, &mut queued, s * classes + k);
spent = spent + st.visits;
if spent > COMPILE_WORK_BUDGET {
blow = true;
break;
}
let id: u64 = intern(&mut states, &mut index, next);
if id >= 256 {
break;
}
edges.push((id * 2 + st.save) as u16);
}
if blow || states.len() > 256 {
break true;
}
{
s = s + 1;
continue;
};
}
};
if blow {
Build::Refused(Str::lit("the pattern asks for more compile work than the budget allows"))
} else if refused {
Build::Refused(Str::lit("257 ordered subsets exceed the limit of 256"))
} else {
finish(&Table { states: states.len() as u64, stride: classes, columns, edges }, alphabet)
}
}

/// Equivalence for a partition of Mealy states: the immediate output bit and
/// the successor partition agree for each input. Keep the stopping state separate.
pub(crate) fn equivalent(t: &Table, a: u64, b: u64, groups: &Vec<u64>) -> bool {
let ok: bool = 'find_21: { for k in 0..t.stride {
let x: u64 = edge(t, a, k);
let y: u64 = edge(t, b, k);
if (x & 1) != (y & 1) || groups[(x >> 1) as usize] != groups[(y >> 1) as usize] {
break 'find_21 false;
}
}
true
 };
ok
}

pub(crate) fn same_column(t: &Table, groups: &Vec<u64>, reps: &Vec<u64>, a: u64, b: u64) -> bool {
let ok: bool = 'find_23: { for i in 0..reps.len() as u64 {
let s: u64 = reps[i as usize];
let x: u64 = edge(t, s, a);
let y: u64 = edge(t, s, b);
if (x & 1) != (y & 1) || groups[(x >> 1) as usize] != groups[(y >> 1) as usize] {
break 'find_23 false;
}
}
true
 };
ok
}

pub(crate) fn compact(t: &Table) -> Table {
let mut groups: Vec<u64> = numbers(t.states, 1);
groups[0] = 0;
let mut reps: Vec<u64> = Vec::new();
buf_reserve(&mut reps, t.states);
let mut next: Vec<u64> = Vec::new();
buf_reserve(&mut next, t.states);
for _round in 0..t.states {
reps.clear();
reps.push(0);
next.clear();
next.push(0);
for s in 1..t.states {
let mut id: u64 = reps.len() as u64;
for j in 1..reps.len() as u64 {
if equivalent(t, s, reps[j as usize], &groups) {
id = j;
break;
}
}
if id == reps.len() as u64 {
reps.push(s);
}
next.push(id);
}
let done: bool = same_list(&groups, &next);
for s in 0..t.states {
groups[s as usize] = next[s as usize];
}
if done {
break;
}
}
let mut columns: Vec<u8> = Vec::new();
buf_reserve(&mut columns, t.stride);
let mut keys: Vec<u64> = Vec::new();
buf_reserve(&mut keys, t.stride);
for k in 0..t.stride {
let mut id: u64 = keys.len() as u64;
for j in 0..keys.len() as u64 {
if same_column(t, &groups, &reps, k, keys[j as usize]) {
id = j;
break;
}
}
if id == keys.len() as u64 {
keys.push(k);
}
columns.push(id as u8);
}
let mut edges: Vec<u16> = Vec::new();
buf_reserve(&mut edges, reps.len() as u64 * keys.len() as u64);
for i in 0..reps.len() as u64 {
for j in 0..keys.len() as u64 {
let e: u64 = edge(t, reps[i as usize], keys[j as usize]);
edges.push((groups[(e >> 1) as usize] * 2 + (e & 1)) as u16);
}
}
Table { states: reps.len() as u64, stride: keys.len() as u64, columns, edges }
}

/// Why `n` is past `MAX_NODES`, or `""` when it fits: every builder says the budget once here.
pub(crate) fn node_over(n: &Nfa) -> Str {
let mut why: Str = Str::new();
if n.over {
why = Str::lit("the pattern needs more than ");
regex_decimal(&mut why, MAX_NODES);
why.push_str(" NFA nodes");
}
why
}

/// Const-safe decimal text for a witness (`u64` fits in twenty digits).
pub(crate) fn regex_decimal(out: &mut Str, value: u64) {
let mut digits: Vec<u32> = Vec::new();
let mut v: u64 = value;
for _i in 0u64..20 {
digits.push((48 + v % 10) as u32);
v = v / 10;
if v == 0 {
break;
}
}
for i in 0..digits.len() as u64 {
out.push_str(&rt::text::from_scalar(digits[(digits.len() as u64 - 1 - i) as usize]));
}
}

/// Find a nonempty input which stops before any positive-length match has been
/// saved. The queue holds exactly paths without a save. Once saved, whatever
/// happens in a higher-priority thread, the reader can make progress. A return
/// to the start after consuming input is not the initial empty prefix.
pub(crate) fn uncovered(t: &Table, alphabet: &Vec<u32>) -> Str {
let mut queue: Vec<u64> = vec![1];
let mut via = vec![PathEdge { parent: 0, symbol: 0 }];
let mut seen: Vec<u64> = numbers(t.states, 0);
let eof: u64 = t.columns.len() as u64 - 1;
let mut why: Str = Str::new();
for i in 0..t.states + 1 {
if i >= queue.len() as u64 {
break;
}
let s: u64 = queue[i as usize];
for k in 0..eof + 1 {
let e: u64 = edge(t, s, k);
let to: u64 = e >> 1;
if (i == 0 || (e & 1) == 0) && (i > 0 || k != eof) {
if to == 0 || seen[to as usize] == 0 {
via.push(PathEdge { parent: i, symbol: k });
if to == 0 {
let path = reverse_path(&via, 0, via.len() as u64 - 1);
let mut word = Str::new();
why = Str::lit("uncovered class path:");
for j in 0..path.len() as u64 {
let sym = path[(path.len() as u64 - 1 - j) as usize];
why.push_str(" ");
if sym == eof {
why.push_str("EOF");
} else {
regex_decimal(&mut why, sym);
word.push_str(&rt::text::from_scalar(alphabet[sym as usize]));
}
}
why.push_str("; input: ");
why.push_str(&word);
break;
}
seen[to as usize] = 1;
queue.push(to);
}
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
pub(crate) fn transitions(t: &Table, input: &Vec<u8>) -> u64 {
let mut steps: u64 = 0;
{
let mut start: u64 = 0;
loop {
if start >= input.len() as u64 {
break;
}
let end: u64 = {
let (mut s, mut p, mut saved): (u64, u64, u64) = (1, start, start);
loop {
let k: u64 = if p == input.len() as u64 {
t.columns.len() as u64 - 1
} else {
input[p as usize] as u64
};
let e: u64 = edge(t, s, k);
steps = steps + 1;
let last: u64 = if (e & 1) == 1 {
p
} else {
saved
};
if e < 2 {
break last;
}
{
(s, p, saved) = (e >> 1, p + 1, last);
continue;
};
}
};
if end <= start {
steps = u64::MAX;
break;
}
{
start = end;
continue;
};
}
}
steps
}

pub(crate) fn finish(raw: &Table, alphabet: &Vec<u32>) -> Build {
let table: Table = compact(raw);
let hole: Str = uncovered(&table, alphabet);
if !hole.is_empty() {
Build::Refused(hole)
} else {
let why: Str = work_check(&table, alphabet);
if why.is_empty() {
Build::Ready(table)
} else {
Build::Refused(why)
}
}
}

/// Each discovery records one edge, not a copy of the word that reached its parent.
#[derive(Clone, Copy, Debug)]
pub(crate) struct PathEdge {
pub(crate) parent: u64,
pub(crate) symbol: u64,
}

pub(crate) fn reverse_path(via: &Vec<PathEdge>, start: u64, end: u64) -> Vec<u64> {
let mut word: Vec<u64> = Vec::new();
{
let mut s: u64 = end;
loop {
if s == start || via[s as usize].parent == u64::MAX {
break;
}
word.push(via[s as usize].symbol);
{
s = via[s as usize].parent;
continue;
};
}
}
word
}

/// Shortest paths reaching each live state, optionally without saving. An
/// empty word means the start or an unreachable state. Acyclic stretches without a save have at
/// most `states` steps, so only cycles can create unbounded replay.
pub(crate) fn paths(t: &Table, start: u64, without_save: bool) -> Vec<PathEdge> {
let mut via = vec![PathEdge { parent: u64::MAX, symbol: 0 }; t.states as usize];
let mut queue: Vec<u64> = vec![start];
let mut seen: Vec<u64> = numbers(t.states, 0);
seen[start as usize] = 1;
for i in 0..t.states {
if i >= queue.len() as u64 {
break;
}
let s: u64 = queue[i as usize];
for k in 0..t.columns.len() as u64 - 1 {
let e: u64 = edge(t, s, k);
let to: u64 = e >> 1;
if to != 0 && (!without_save || (e & 1) == 0) {
if seen[to as usize] == 0 {
via[to as usize] = PathEdge { parent: s, symbol: k };
queue.push(to);
seen[to as usize] = 1;
}
}
}
}
via
}

/// Pump every edge that can begin a non-saving cycle, following a shortest
/// path back to its origin. Terminate the run at EOF or a
/// real symbol. Refuse measured work above four transitions per input byte.
/// This is a stress gate, not a claim that finite probes decide asymptotics.
pub(crate) fn work_check(t: &Table, alphabet: &Vec<u32>) -> Str {
let mut widths: Vec<u64> = Vec::new();
buf_reserve(&mut widths, alphabet.len() as u64);
for i in 0..alphabet.len() as u64 {
widths.push(rt::text::from_scalar(alphabet[i as usize]).len() as u64);
}
let prefixes = paths(t, 1, false);
let mut why: Str = Str::new();
let mut backs = vec![Vec::new()];
for s in 1..t.states {
backs.push(paths(t, s, true));
}
for s in 1..t.states {
for k in 0..t.columns.len() as u64 - 1 {
let e: u64 = edge(t, s, k);
let to: u64 = e >> 1;
if to == 0 || (e & 1) != 0 {
continue;
}
let back = reverse_path(&backs[to as usize], to, s);
if to != s && back.is_empty() {
continue;
}
let prefix = reverse_path(&prefixes, 1, s);
let mut run: Vec<u8> = Vec::new();
for j in 0..prefix.len() as u64 {
run.push(prefix[(prefix.len() as u64 - 1 - j) as usize] as u8);
}
for _r in 0u64..64 {
run.push(k as u8);
for j in 0..back.len() as u64 {
run.push(back[(back.len() as u64 - 1 - j) as usize] as u8);
}
}
let mut run_bytes: u64 = 0;
for i in 0..run.len() as u64 {
run_bytes = run_bytes + widths[run[i as usize] as u64 as usize];
}
for tail in 0..t.columns.len() as u64 {
let mut bytes: u64 = run_bytes;
let has_tail: bool = tail + 1 < t.columns.len() as u64;
if has_tail {
run.push(tail as u8);
bytes = bytes + widths[tail as usize];
}
let steps: u64 = transitions(t, &run);
if has_tail {
run.pop().expect("pop of an empty buffer");

}
if steps > 4 * bytes {
why = Str::lit("work limit: ");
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
#[derive(Clone, Debug)]
pub struct Alphabet {
pub ascii: [u8; 128],
pub pages: Vec<u16>,
pub cells: Vec<u8>,
pub raw_ill: bool,
}

#[derive(Clone, Copy, Debug)]
pub struct Run {
pub lo: u64,
pub hi: u64,
}

/// A scanner edge: the next row (shifted up 8, 0 to stop), whether taking it saves the cut,
/// and whether it loops its row over the row's ASCII run.
#[derive(Clone, Copy, Debug)]
pub struct Edge {
pub raw: u16,
}

impl Edge {
pub fn next(self) -> u64 {
self.raw as u64 & 0xff00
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

#[derive(Clone, Debug)]
pub struct Scanner {
pub(crate) first: [u16; 128],
pub(crate) eof: u64,
pub(crate) edges: Vec<Edge>,
pub(crate) pages: Vec<u16>,
pub(crate) cells: Vec<u8>,
pub(crate) runs: Vec<Run>,
}

#[derive(Clone, Copy, Debug)]
pub enum Cut {
At(u64),
Pending,
}

impl Scanner {
/// A valid inert `Scanner` with two states and no accepting transitions. `end` stops at the
/// starting offset for ASCII, EOF, and valid wide scalars (or `d.len` on invalid UTF-8);
/// `end_open` returns `Cut.Pending` only at EOF or an incomplete valid UTF-8 prefix.
pub fn empty() -> Scanner {
let s = Scanner { first: [0u16; 128], eof: 128, edges: vec![Edge { raw: 0 }; 512], pages: Vec::new(), cells: vec![0], runs: vec![Run { lo: 0, hi: 0 }; 2] };
assert!(scanner_tables_valid(&s));
s
}
}

impl Scanner {
/// Construct a `Scanner` from serialized tables after validating every cross-table index, row
/// alignment, class bound, and SWAR run invariant needed so `end` and `end_open` never trap.
pub fn from_tables(first: [u16; 128], eof: u64, edges: Vec<Edge>, pages: Vec<u16>, cells: Vec<u8>, runs: Vec<Run>) -> Option<Scanner> {
let s = Scanner { first, eof, edges, pages, cells, runs };
if scanner_tables_valid(&s) {
Some(s)
} else {
None
}
}
}

pub(crate) fn scanner_tables_valid(s: &Scanner) -> bool {
let edge_cnt: u64 = s.edges.len() as u64;
let page_cnt: u64 = s.pages.len() as u64;
let cell_cnt: u64 = s.cells.len() as u64;
let run_cnt: u64 = s.runs.len() as u64;
if s.eof < 128 || s.eof >= 256 || edge_cnt < 512 || edge_cnt > 65536 || (edge_cnt & 255) != 0 || run_cnt != (edge_cnt >> 8) {
return false;
}
if !((page_cnt == 0 && cell_cnt >= 1) || page_cnt == 4352) {
return false;
}
for b in 0u64..128 {
let f = s.first[b as usize] as u64;
if (f & 255) != 0 || f >= edge_cnt {
return false;
}
}
let ones: u64 = 0x0101010101010101;
for i in 0..run_cnt {
let r = s.runs[i as usize];
let lo = r.lo & 255;
let hi = r.hi & 255;
if lo > hi || hi >= 128 || r.lo != lo * ones || r.hi != hi * ones {
return false;
}
let row = i << 8;
let mut marked = false;
for key in 0u64..256 {
let e = s.edges[(row + key) as usize];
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
let save = s.edges[(row + lo) as usize].saves();
for key in lo..=hi {
let e = s.edges[(row + key) as usize];
if e.next() != row || e.saves() != save {
return false;
}
}
}
}
for i in 0..page_cnt {
if ((s.pages[i as usize] as u64) << 8) + 256 > cell_cnt {
return false;
}
}
for i in 0..cell_cnt {
if s.cells[i as usize] >= 128 {
return false;
}
}
true
}

/// Whether `t` and `alphabet` agree well enough for `reader` to build a scanner: exactly one
/// column name per input class (the last is EOF), one nonempty `stride`-wide edge row per state
/// (two to 256 states, so a row index fits an `Edge`), and a class map naming only columns the
/// table holds. Reading the map before checking it is what would trap on a malformed table, so
/// `reader` returns `.None` when this is false, and a decoder can check before building a scanner.
/// A minimized table may merge every class into one column, so `stride` counts from one.
pub fn reader_tables_valid(t: &Table, alphabet: &Alphabet) -> bool {
let col_cnt: u64 = t.columns.len() as u64;
if t.stride < 1 || col_cnt < 1 || t.states < 2 || t.states > 256 {
return false;
}
// `states` is 2..=256 here, so a division proves `edges.len() == states * stride` without the
// product overflowing first on a hostile table whose `stride` is any `u64`.
if t.edges.len() as u64 / t.states != t.stride || (t.edges.len() as u64 % t.states) != 0 {
return false;
}
for i in 0..t.edges.len() as u64 {
if (t.edges[i as usize] as u64 >> 1) >= t.states {
return false;
}
}
for k in 0..col_cnt {
if t.columns[k as usize] as u64 >= t.stride {
return false;
}
}
// The EOF edge is `128 + columns[col_cnt - 1]`, an index into one 256-entry row.
if t.columns[(col_cnt - 1) as usize] as u64 >= 128 {
return false;
}
for b in 0u64..128 {
if alphabet.ascii[b as usize] as u64 >= col_cnt {
return false;
}
}
let page_cnt: u64 = alphabet.pages.len() as u64;
let cell_cnt: u64 = alphabet.cells.len() as u64;
// Either no pages (every wide scalar is `cells[0]`) or one page per 256 scalars.
if !((page_cnt == 0 && cell_cnt >= 1) || page_cnt == 4352) {
return false;
}
for i in 0..page_cnt {
if ((alphabet.pages[i as usize] as u64) << 8) + 256 > cell_cnt {
return false;
}
}
for i in 0..cell_cnt {
let raw = alphabet.cells[i as usize] as u64;
if raw >= col_cnt || t.columns[raw as usize] >= 128 {
return false;
}
}
true
}

/// Map raw classes to compact columns once. For each state, record its longest
/// contiguous ASCII interval that loops with the same save bit. Mark only edges
/// with that action. Other self-loops still use the ordinary table walk.
/// Returns `.None` when `t` and `alphabet` disagree (failing `reader_tables_valid`)
/// or the built scanner fails table validation.
pub fn reader(t: &Table, alphabet: &Alphabet) -> Option<Scanner> {
// A table and class map that disagree describe no scanner: refuse before the first index
// (build_reader reads `columns[columns.len() - 1]` and every class) instead of trapping.
if !reader_tables_valid(t, alphabet) {
return None;
}
let s = build_reader(t, alphabet);
if scanner_tables_valid(&s) {
Some(s)
} else {
None
}
}

/// Build a `Scanner` from tables that already satisfy `reader_tables_valid`.
pub(crate) fn build_reader(t: &Table, alphabet: &Alphabet) -> Scanner {
let mut a: Alphabet = alphabet.clone();
for i in 0u64..128 {
a.ascii[i as usize] = t.columns[alphabet.ascii[i as usize] as u64 as usize];
}
for i in 0..a.cells.len() as u64 {
a.cells[i as usize] = t.columns[alphabet.cells[i as usize] as u64 as usize];
}
let mut runs: Vec<Run> = Vec::new();
let mut edges: Vec<Edge> = Vec::new();
for state in 0..t.states {
let mut low: u64 = 0;
let mut length: u64 = 0;
let mut count: u64 = 0;
let mut prior: u64 = 0;
for b in 0u64..128 {
let e: u64 = edge(t, state, alphabet.ascii[b as usize] as u64);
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
let ones: u64 = 0x0101010101010101;
runs.push(Run { lo: low * ones, hi: (low + (if length == 0 {
0
} else {
length - 1
})) * ones });
for key in 0u64..256 {
let col: u64 = if key < 128 {
a.ascii[key as usize] as u64
} else {
key - 128
};
let e: u64 = if col < t.stride {
t.edges[(state * t.stride + col) as usize] as u64
} else {
0
};
let fast: u64 = if key < 128 && key >= low && key < low + length {
2
} else {
0
};
edges.push(Edge { raw: ((e >> 1) << 8 | (e & 1) | fast) as u16 });
}
}
let mut first: [u16; 128] = [0u16; 128];
for b in 0u64..128 {
first[b as usize] = edges[(256 + b) as usize].next() as u16;
}
let eof: u64 = 128 + t.columns[t.columns.len() - 1] as u64;
let Alphabet { ascii: _, pages, cells, .. } = a;
Scanner { first, eof, edges, pages, cells, runs }
}

/// No scalar: the bytes at a position are not one well-formed UTF-8 scalar, so no class matches.
pub(crate) const WIDE_NONE: u64 = u64::MAX;

/// The class of the wide scalar at `at`, or `WIDE_NONE` when the bytes there are short of the
/// length their lead byte announces, a stray continuation byte, an overlong spelling (`C0 AF` is
/// `/` written twice), a missing continuation byte, a surrogate, or past U+10FFFF. `end` takes
/// input a caller promised is valid UTF-8; this keeps a broken promise from becoming a bounds trap
/// or a piece matched through an overlong encoding.
#[inline]
pub(crate) fn wide_class(a: &Scanner, d: &[u8], at: u64, width: u64) -> u64 {
if width < 2 || width > d.len() as u64 - at {
return WIDE_NONE;
}
let b: u64 = d[at as usize] as u64;
let lead: bool = if width == 2 {
b >= 194 && b <= 223
} else if width == 3 {
b >= 224 && b <= 239
} else {
b >= 240 && b <= 244
};
if !lead {
return WIDE_NONE;
}
let z: u64 = d[(at + 1) as usize] as u64 & 63;
let c: u64 = if width == 2 {
(b & 31) << 6 | z
} else if width == 3 {
(b & 15) << 12 | z << 6 | (d[(at + 2) as usize] as u64 & 63)
} else {
(b & 7) << 18 | z << 12 | (d[(at + 2) as usize] as u64 & 63) << 6 | (d[(at + 3) as usize] as u64 & 63)
};
let least: u64 = if width == 2 {
128
} else if width == 3 {
2048
} else {
65536
};
let mut ok: bool = c >= least && c <= 1114111 && (c < 55296 || c >= 57344);
for i in 1..width {
if (d[(at + i) as usize] & 192) != 128 {
ok = false;
}
}
if !ok {
WIDE_NONE
} else if a.pages.is_empty() {
a.cells[0] as u64
} else {
a.cells[((a.pages[(c >> 8) as usize] as u64) << 8 | (c & 255)) as usize] as u64
}
}

/// Whether the truncated UTF-8 prefix at `at` can still grow into one valid RFC 3629 scalar once
/// unseen bytes arrive. Delegates to `std.bytes.utf8_step`, which owns the single RFC 3629 table:
/// a viable cut-off fails at `d.len`, while any doomed byte fails strictly before `d.len`.
pub(crate) fn utf8_can_complete(d: &[u8], at: u64) -> bool {
if at >= d.len() as u64 {
return false;
}
match 'try_70: {
let _ = match rt::bytes::utf8_step(d, at) { Ok(v) => v, Err(e) => break 'try_70 Err(e) };
Ok(false)
} { Ok(v) => v, Err(Malformed { at: bad }) => bad == d.len() as u64, }
}

/// `Pending` while unseen input could still decide the piece, `At` once the piece ends here.
/// Every definitive end is strictly past the start for valid compiled tables on nonempty input,
/// though a hostile table's zero entry stops immediately at `i`. No EOF edge is fed while open.
/// An ill-formed scalar ends the piece at it, and one at the piece's first byte stops at `d.len`,
/// so a caller that breaks the valid-UTF-8 promise gets a stop and never reads past the buffer.
#[inline(always)]
pub(crate) fn walk(s: &Scanner, d: &[u8], i: u64, open: bool) -> Cut {
let ascii: bool = i < d.len() as u64 && d[i as usize] < 128;
let initial: u64 = if ascii {
s.first[d[i as usize] as u64 as usize] as u64
} else {
256
};
if initial == 0 {
return Cut::At(i);
}
let edges = &s.edges[..s.edges.len()];
{
let (mut p, mut row, mut saved): (u64, u64, u64) = (if ascii {
i + 1
} else {
i
}, initial, i);
loop {
if p >= d.len() as u64 {
if open {
break Cut::Pending;
}
break Cut::At(if edges[(row | s.eof) as usize].saves() {
p
} else {
saved
});
}
let b: u8 = d[p as usize];
let mut width: u64 = 1;
let mut key: u64 = b as u64;
if b >= 128 {
width = rt::text::scalar_len(b);
if open && width > d.len() as u64 - p && utf8_can_complete(d, p) {
break Cut::Pending;
}
let wide: u64 = wide_class(s, d, p, width);
if wide == WIDE_NONE {
break Cut::At(if p > i {
p
} else {
d.len() as u64
});
}
key = wide + 128;
}
let e: Edge = edges[(row | key) as usize];
let next: u64 = e.next();
let last: u64 = if e.saves() {
p
} else {
saved
};
if next == 0 {
break Cut::At(last);
}
if e.runs() && width == 1 {
let r: Run = s.runs[(row >> 8) as usize];
let bulk: u64 = {
let mut q: u64 = p + 1;
loop {
if d.len() as u64 - q < 8 {
break q;
}
let w: u64 = load_u64_le(d, q);
let outside: u64 = w | w.wrapping_sub(r.lo) | r.hi.wrapping_sub(w);
if (outside & 0x8080808080808080) != 0 {
break q;
}
{
q = q + 8;
continue;
};
}
};
let lo: u8 = (r.lo & 255) as u8;
let span: u8 = ((r.hi - r.lo) & 255) as u8;
let stop: u64 = {
let mut q: u64 = bulk;
loop {
if q >= d.len() as u64 || d[q as usize].wrapping_sub(lo) > span {
break q;
}
{
q = q + 1;
continue;
};
}
};
{
(p, saved) = (stop, if e.saves() {
stop - 1
} else {
last
});
continue;
};
} else {
{
(p, row, saved) = (p + width, next, last);
continue;
};
}
}
}
}

/// `i` past the buffer is no position in it: the piece ends at `d.len`.
pub fn end(s: &Scanner, d: &[u8], i: u64) -> u64 {
if i > d.len() as u64 {
return d.len() as u64;
}
match walk(s, d, i, false) {
Cut::At(hi) => hi,
Cut::Pending => d.len() as u64,
}
}

/// A definitively known piece end, or `Pending` if the decision requires unseen
/// input (including the tail of a partially received UTF-8 scalar). A complete but ill-formed
/// scalar is no such case, and neither is an incomplete one no later byte could repair: both end
/// the piece, as `end` does, instead of waiting for bytes that could never arrive.
pub fn end_open(s: &Scanner, d: &[u8], i: u64) -> Cut {
if i > d.len() as u64 {
return Cut::At(d.len() as u64);
}
walk(s, d, i, true)
}
