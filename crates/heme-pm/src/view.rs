//! `apps/bpm/view.blood`.
use crate::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SortKey {
Cpu,
Mem,
Pid,
Name,
Start,
}
rt::shown_piece!(SortKey);
impl std::fmt::Display for SortKey {
fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
match self {
SortKey::Cpu => f.write_str("SortKey.Cpu"),
SortKey::Mem => f.write_str("SortKey.Mem"),
SortKey::Pid => f.write_str("SortKey.Pid"),
SortKey::Name => f.write_str("SortKey.Name"),
SortKey::Start => f.write_str("SortKey.Start"),
}
}
}

pub const SORT_KEYS: [SortKey; 5] = [SortKey::Cpu, SortKey::Mem, SortKey::Pid, SortKey::Name, SortKey::Start];

impl SortKey {
pub fn name(self) -> Str {
match self {
SortKey::Cpu => Str::lit("cpu"),
SortKey::Mem => Str::lit("mem"),
SortKey::Pid => Str::lit("pid"),
SortKey::Name => Str::lit("name"),
SortKey::Start => Str::lit("start"),
}
}
}

pub fn sort_key_named(s: &str) -> Option<SortKey> {
'find_1: { for &k in SORT_KEYS.iter() {
if k.name() == *s {
break 'find_1 Some(k);
}
}
None
 }
}

impl SortKey {
/// The key after `k` in `SORT_KEYS`, wrapping.
pub fn next(self) -> SortKey {
let i: u64 = 'find_3: { for j in 0..SORT_KEYS.len() as u64 {
if SORT_KEYS[j as usize] == self {
break 'find_3 j;
}
}
0
 };
SORT_KEYS[((i + 1) % SORT_KEYS.len() as u64) as usize]
}
}

impl SortKey {
/// Each key's natural direction: busiest, biggest and newest first; pids and names ascending.
pub fn descending(self) -> bool {
match self {
SortKey::Cpu | SortKey::Mem | SortKey::Start => true,
SortKey::Pid | SortKey::Name => false,
}
}
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Layout {
Flat,
Tree,
}
rt::shown_piece!(Layout);
impl std::fmt::Display for Layout {
fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
match self {
Layout::Flat => f.write_str("Layout.Flat"),
Layout::Tree => f.write_str("Layout.Tree"),
}
}
}

/// Whether kernel threads are listed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum KernelView {
Show,
Hide,
}
rt::shown_piece!(KernelView);
impl std::fmt::Display for KernelView {
fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
match self {
KernelView::Show => f.write_str("KernelView.Show"),
KernelView::Hide => f.write_str("KernelView.Hide"),
}
}
}

/// The list's settings, shared by both modes and set by the same flags.
#[derive(Clone, Debug)]
pub struct ViewOpts {
pub sort: SortKey,
pub reverse: bool,
pub filter: Str,
pub layout: Layout,
pub kernel: KernelView,
/// bpm's own pid: a filter never matches bpm itself (its arguments name the filter).
pub own: u32,
}

/// Whether `r` is listed under `opts`' kernel setting.
pub fn listed(r: &Row, opts: &ViewOpts) -> bool {
if !opts.filter.is_empty() && opts.own != 0 && r.pid == opts.own {
return false;
}
!(matches!(opts.kernel, KernelView::Hide) && matches!(r.kind, Kind::Kernel))
}

/// One shown line: the index of its row and, in a tree, its prefix of guides (`│ `, `├─`, `└─`).
#[derive(Debug)]
pub struct Line {
pub row: u64,
pub depth: u64,
pub guide: Str,
}

/// The command a row shows: its arguments joined by spaces, or `[name]` when it has none (a
/// kernel thread, or a process whose arguments this user may not read). Not escaped.
pub fn command_of(r: &Row) -> Str {
if r.args.is_empty() {
return rt::text(&[&"[", &r.name, &"]"]);
}
rt::text::join(&r.args, " ")
}

/// Whether `needle` holds an ASCII uppercase letter, which no lowercased haystack can contain.
pub(crate) fn needle_has_upper(needle: &[u8]) -> bool {
for i in 0..needle.len() as u64 {
let b: u8 = needle[i as usize];
if b >= b'A' && b <= b'Z' {
return true;
}
}
false
}

/// Byte order of `a` and `b` under the ASCII fold of [[std.text.ascii_lower_str]], with the
/// same result and no heap allocation.
pub(crate) fn ascii_cmp_icase(a: &str, b: &str) -> Ordering {
let ab = a.as_bytes();
let bb = b.as_bytes();
let n: u64 = if ab.len() < bb.len() {
ab.len() as u64
} else {
bb.len() as u64
};
for i in 0..n {
let x: u8 = ab[i as usize].to_ascii_lowercase();
let y: u8 = bb[i as usize].to_ascii_lowercase();
if x < y {
return Ordering::Less;
}
if x > y {
return Ordering::Greater;
}
}
(ab.len() as u64).cmp(&(bb.len() as u64))
}

/// Whether `needle` is exactly the canonical decimal form of `pid`: digits only, no sign, no
/// leading zeros except `"0"`, the way `"${pid}"` prints it. No allocation.
pub(crate) fn pid_eq_str(pid: u32, needle: &str) -> bool {
let n: u64 = needle.len() as u64;
if n == 0 || n > 10 {
return false;
}
if n > 1 && needle.as_bytes()[0] == b'0' {
return false;
}
let mut value: u64 = 0;
for i in 0..n {
let b: u8 = needle.as_bytes()[i as usize];
if b < b'0' || b > b'9' {
return false;
}
value = value * 10 + (b - b'0') as u64;
}
value == pid as u64
}

/// Whether folding `hay` with only ASCII `A`..`Z` contains `needle`: identical to
/// `std.text.ascii_lower_str(hay).contains(needle)` and zero-alloc. A needle with ASCII
/// uppercase never matches because a folded haystack holds none.
pub(crate) fn slice_contains_folded(hay: &[u8], needle: &[u8]) -> bool {
let m: u64 = needle.len() as u64;
if m == 0 {
return true;
}
if m > hay.len() as u64 {
return false;
}
let f0: u8 = needle[0];
{
let mut from: u64 = 0;
loop {
let pos: u64 = if f0 >= b'a' && f0 <= b'z' {
rt::bytes::find_byte2(hay, from, hay.len() as u64, f0, f0 - 32)
} else {
rt::bytes::find_byte(hay, from, hay.len() as u64, f0)
};
if pos >= hay.len() as u64 {
break false;
}
if hay.len() as u64 - pos < m {
break false;
}
let matched: bool = {
let mut k: u64 = 0;
loop {
if k >= m {
break true;
}
if hay[(pos + k) as usize].to_ascii_lowercase() != needle[k as usize] {
break false;
}
{
k = k + 1;
continue;
};
}
};
if matched {
break true;
}
{
from = pos + 1;
continue;
};
}
}
}

/// `std.text.ascii_lower_str(hay).contains(needle_lower)` without allocating; an ASCII
/// uppercase byte in `needle_lower` returns false, as the lowered haystack has none.
pub(crate) fn ascii_contains_lower(hay: &[u8], needle_lower: &[u8]) -> bool {
if needle_has_upper(needle_lower) {
return false;
}
slice_contains_folded(hay, needle_lower)
}

/// Whether `"[" + name + "]"` folded contains `needle`, without building the string.
pub(crate) fn bracket_name_contains_lower(name: &str, needle: &[u8]) -> bool {
let m: u64 = needle.len() as u64;
if m == 0 {
return true;
}
let n: u64 = name.len() as u64 + 2;
if m > n {
return false;
}
let last: u64 = n - m;
for start in 0..(last + 1) {
let matched: bool = {
let mut k: u64 = 0;
loop {
if k >= m {
break true;
}
let at: u64 = start + k;
let hb: u8 = if at == 0 {
b'['
} else if at <= name.len() as u64 {
name.as_bytes()[(at - 1) as usize]
} else {
b']'
};
if hb.to_ascii_lowercase() != needle[k as usize] {
break false;
}
{
k = k + 1;
continue;
};
}
};
if matched {
return true;
}
}
false
}

/// Whether `needle` matches the virtual `join(args, " ")` starting at byte `start_off` of
/// `args[start_arg]`, or at the separator after that argument when `start_off` is its length.
pub(crate) fn args_match_at(args: &[Str], start_arg: u64, start_off: u64, needle: &[u8]) -> bool {
{
let (mut mi, mut ai, mut off): (u64, u64, u64) = (0, start_arg, start_off);
loop {
if mi >= needle.len() as u64 {
break true;
}
if ai >= args.len() as u64 {
break false;
}
let ab = args[ai as usize].as_bytes();
if off > ab.len() as u64 {
break false;
}
if off == ab.len() as u64 && ai + 1 >= args.len() as u64 {
break false;
}
let hb: u8 = if off < ab.len() as u64 {
ab[off as usize]
} else {
b' '
};
if hb.to_ascii_lowercase() != needle[mi as usize] {
break false;
}
if off + 1 < ab.len() as u64 {
{
(mi, off) = (mi + 1, off + 1);
continue;
};
}
if off + 1 == ab.len() as u64 && ai + 1 < args.len() as u64 {
{
(mi, off) = (mi + 1, off + 1);
continue;
};
}
{
(mi, ai, off) = (mi + 1, ai + 1, 0);
continue;
};
}
}
}

/// Whether `needle` (nonempty, lowercased, holding a space) appears in `join(args, " ")`.
pub(crate) fn args_contains_with_space(args: &[Str], needle: &[u8]) -> bool {
let first: u8 = needle[0];
for ai in 0..args.len() as u64 {
let ab = args[ai as usize].as_bytes();
for off in 0..ab.len() as u64 {
if ab[off as usize].to_ascii_lowercase() == first && args_match_at(args, ai, off, needle) {
return true;
}
}
if ai + 1 < args.len() as u64 && first == b' ' && args_match_at(args, ai, ab.len() as u64, needle) {
return true;
}
}
false
}

/// Whether `command_of(r)` folded contains `needle`, without allocating the lowered command
/// or the joined arguments.
pub(crate) fn command_contains_lower(r: &Row, needle_lower: &[u8]) -> bool {
if needle_has_upper(needle_lower) {
return false;
}
if needle_lower.is_empty() {
return true;
}
let n: u64 = r.args.len() as u64;
if n == 0 {
return bracket_name_contains_lower(&r.name, needle_lower);
}
if n == 1 {
let only = r.args[0].as_bytes();
return slice_contains_folded(only, needle_lower);
}
if rt::bytes::find_byte(needle_lower, 0, needle_lower.len() as u64, b' ') < needle_lower.len() as u64 {
return args_contains_with_space(&r.args, needle_lower);
}
for i in 0..n {
let arg = r.args[i as usize].as_bytes();
if slice_contains_folded(arg, needle_lower) {
return true;
}
}
false
}

/// Whether `r` matches `needle` (already lowercased): a substring of its name, command or
/// user, or exactly its pid. An empty needle matches everything.
pub fn matches(r: &Row, needle: &str) -> bool {
if needle.is_empty() {
return true;
}
if pid_eq_str(r.pid, needle) {
return true;
}
let nb = needle.as_bytes();
let name_b = r.name.as_bytes();
let user_b = r.user.as_bytes();
ascii_contains_lower(name_b, nb) || command_contains_lower(r, nb) || ascii_contains_lower(user_b, nb)
}

/// `a` against `b` under `key` in its natural direction, ties broken by pid so the order is
/// total and stable across refreshes.
pub fn compare(a: &Row, b: &Row, key: SortKey) -> Ordering {
let o: Ordering = match key {
SortKey::Cpu => b.cpu_tenths.cmp(&a.cpu_tenths),
SortKey::Mem => b.rss_bytes.cmp(&a.rss_bytes),
SortKey::Pid => a.pid.cmp(&b.pid),
SortKey::Name => ascii_cmp_icase(&a.name, &b.name),
SortKey::Start => b.start().cmp(&a.start()),
};
match o {
Ordering::Equal => a.pid.cmp(&b.pid),
_ => o,
}
}

pub(crate) fn compare_idx(rows: &[Row], x: u64, y: u64, opts: &ViewOpts) -> Ordering {
let o: Ordering = compare(&rows[x as usize], &rows[y as usize], opts.sort);
let d: Ordering = if opts.reverse {
o.reverse()
} else {
o
};
match d {
Ordering::Equal => x.cmp(&y),
_ => d,
}
}

pub(crate) fn ordered(rows: &[Row], idx: Vec<u64>, opts: &ViewOpts) -> Vec<u64> {
let mut out: Vec<u64> = idx;
rt::sure(rt::vec_::sort_by(&mut out, |&x, &y| -> Result<_, std::convert::Infallible> { Ok(compare_idx(rows, x, y, opts)) }));
out
}

/// The lines to show for `rows` under `opts`. Flat: the matching rows, sorted. Tree: every
/// process under its parent, siblings sorted, keeping a row when it or anything beneath it
/// matches; a process whose parent is not listed is a root, and any `ppid` cycle is broken at
/// its first row in sort order so no process is dropped.
pub fn arrange(rows: &[Row], opts: &ViewOpts) -> Vec<Line> {
let needle: Str = rt::text::ascii_lower_str(&opts.filter);
let mut lines: Vec<Line> = Vec::new();
if matches!(opts.layout, Layout::Flat) {
let mut keep: Vec<u64> = Vec::new();
for i in 0..rows.len() as u64 {
if listed(&rows[i as usize], opts) && matches(&rows[i as usize], &needle) {
keep.push(i);
}
}
for &i in ordered(rows, keep, opts).iter() {
lines.push(Line { row: i, depth: 0, guide: Str::new() });
}
return lines;
}
let mut at: Map<u64, u64> = rt::Map::with_capacity(rows.len() as u64);
for i in 0..rows.len() as u64 {
if listed(&rows[i as usize], opts) {
at.insert(rows[i as usize].pid as u64, i);
}
}
let mut parent: Vec<Option<u64>> = Vec::with_capacity(rows.len());
for i in 0..rows.len() as u64 {
let pp: u64 = rows[i as usize].ppid as u64;
parent.push(if pp == rows[i as usize].pid as u64 {
None
} else {
at.get_cloned(&pp)
});
}
let mut shown: Vec<bool> = Vec::with_capacity(rows.len());
for _ in 0..rows.len() as u64 {
shown.push(false);
}
for i in 0..rows.len() as u64 {
if !listed(&rows[i as usize], opts) || !matches(&rows[i as usize], &needle) {
continue;
}
{
let mut cur: Option<u64> = Some(i);
loop {
let Some(c) = cur else {
break;
};
if shown[c as usize] {
break;
}
shown[c as usize] = true;
{
cur = parent[c as usize];
continue;
};
}
}
}
// Break any 2+ node ppid cycle among shown rows by promoting its first row in sort order to
// a root, so no cycle or attached subtree vanishes and sibling guides stay exact.
// state: 0 = unvisited, 1 = on current walk, 2 = settled.
let mut state: Vec<u8> = Vec::with_capacity(rows.len());
for _ in 0..rows.len() as u64 {
state.push(0);
}
for i in 0..rows.len() as u64 {
if !shown[i as usize] || state[i as usize] != 0 {
continue;
}
let entry_opt: Option<u64> = {
let mut cur: Option<u64> = Some(i);
loop {
let Some(u) = cur else {
break None;
};
if state[u as usize] == 1 {
break Some(u);
}
if state[u as usize] == 2 {
break None;
}
state[u as usize] = 1;
{
cur = parent[u as usize];
continue;
};
}
};
let cut: Option<u64> = match entry_opt {
Some(entry) => {
let mut best: u64 = entry;
{
let mut u: u64 = parent[entry as usize].unwrap_or(entry);
loop {
if u == entry {
break;
}
if matches!(compare_idx(rows, u, best, opts), Ordering::Less) {
best = u;
}
{
u = parent[u as usize].unwrap_or(entry);
continue;
};
}
}
Some(best)
},
None => None,
};
// Settle the walk before severing the cycle edge so every member turns 2.
{
let mut cur: Option<u64> = Some(i);
loop {
let Some(u) = cur else {
break;
};
if state[u as usize] == 2 {
break;
}
state[u as usize] = 2;
{
cur = parent[u as usize];
continue;
};
}
}
if let Some(best) = cut {
parent[best as usize] = None;
}
}
let mut kids: Vec<Vec<u64>> = Vec::with_capacity(rows.len());
for _ in 0..rows.len() as u64 {
kids.push(Vec::new());
}
let mut roots: Vec<u64> = Vec::new();
for i in 0..rows.len() as u64 {
if !shown[i as usize] {
continue;
}
match parent[i as usize] {
Some(p) => kids[p as usize].push(i),
None => roots.push(i),
}
}
// Depth-first with an explicit stack of (row, depth, guide prefix, last sibling).
let mut stack: Vec<(u64, u64, Str, bool)> = Vec::new();
let top: Vec<u64> = ordered(rows, roots, opts);
for k in 0..top.len() as u64 {
let j: u64 = top.len() as u64 - 1 - k;
stack.push((top[j as usize], 0, Str::new(), true));
}
while let Ok(item) = stack.pop().ok_or(NotFound {}) {
let (i, depth, pre, last) = item;
let guide: Str = if depth == 0 {
Str::new()
} else if last {
rt::text(&[&pre, &"└─"])
} else {
rt::text(&[&pre, &"├─"])
};
lines.push(Line { row: i, depth, guide });
let child_pre_own__;
let child_pre: &str = if depth == 0 {
""
} else if last {
child_pre_own__ = rt::text(&[&pre, &"  "]);
&*child_pre_own__
} else {
child_pre_own__ = rt::text(&[&pre, &"│ "]);
&*child_pre_own__
};
let ch: Vec<u64> = ordered(rows, rt::clone_vec(&kids[i as usize]), opts);
for k in 0..ch.len() as u64 {
let j: u64 = ch.len() as u64 - 1 - k;
stack.push((ch[j as usize], depth + 1, rt::owned(&child_pre), k == 0));
}
}
lines
}
