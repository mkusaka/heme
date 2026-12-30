//! `pkg/regex/pattern.blood`.
use crate::*;

/// A compiled pattern: the minimized table, and the class map its atoms named for `reader`.
#[derive(Clone, Debug)]
pub struct Compiled {
pub(crate) table: Table,
pub(crate) alphabet: Alphabet,
}

/// A run of scalars no atom splits: every atom holds all of it or none.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Piece {
pub(crate) lo: u64,
pub(crate) hi: u64,
pub(crate) class: u64,
}

/// The shortest UTF-8 text with one scalar per class, in class order: the witness `compile`
/// prints and the byte widths its work check measures.
pub(crate) fn pat_representatives(pieces: &Vec<Piece>, count: u64) -> Str {
let mut first: Vec<u64> = vec![0; count as usize];
let mut seen: Vec<u64> = vec![0; count as usize];
for i in 0..pieces.len() as u64 {
let x: Piece = pieces[i as usize];
if seen[x.class as usize] == 0 {
seen[x.class as usize] = 1;
first[x.class as usize] = if x.lo >= 55296 && x.lo < 57344 {
57344
} else {
x.lo
};
}
}
let mut out: Str = Str::new();
for k in 0..count {
out.push_str(&rt::text::from_scalar(first[k as usize] as u32));
}
out
}

/// How many `u64` words each class signature needs for `atoms` distinct sets (at least 1).
pub(crate) fn pat_sig_words(atoms: u64) -> u64 {
if atoms == 0 {
1
} else {
(atoms + 63) >> 6
}
}

/// `0..PAT_SCALARS` cut into the classes the atoms name, with `sig[class * words + (a >> 6)]`
/// holding bit `a & 63` for every atom that holds the whole class. Compacts early when dead
/// classes accumulate, folding the surrogate block onto U+E000 first so a surrogate-only class
/// cannot trip the cap, and stops as soon as surviving classes already reach `PAT_CLASSES`.
pub(crate) fn pat_partition(sets: &Vec<Set>, sig: &mut Vec<u64>, words: u64) -> Vec<Piece> {
pat_partition_mode(sets, sig, words, false)
}

pub(crate) fn pat_partition_mode(sets: &Vec<Set>, sig: &mut Vec<u64>, words: u64, keep_surrogates: bool) -> Vec<Piece> {
let mut pieces: Vec<Piece> = Vec::new();
let mut out: Vec<Piece> = Vec::new();
let mut split_stk: [u64; 64] = [u64::MAX; 64];
let mut split_gen: [u32; 64] = [0u32; 64];
let mut gen_: u32 = 0;
pieces.push(Piece { lo: 0, hi: PAT_SCALARS, class: 0 });
for a in 0..sets.len() as u64 {
let s = &sets[a as usize];
let word_idx: u64 = a >> 6;
let bit: u64 = 1u64 << (a & 63);
let mut n_classes: u64 = sig.len() as u64 / words;
let use_stk: bool = n_classes <= 64;
gen_ = gen_.wrapping_add(1);
if gen_ == 0 {
split_gen = [0u32; 64];
gen_ = 1;
}
let mut split: Vec<u64> = if use_stk {
Vec::new()
} else {
vec![u64::MAX; n_classes as usize]
};
out.clear();
{
let ps = &pieces[..pieces.len()];
let rs = &s.ranges[..s.ranges.len()];
let mut r: u64 = 0;
for q in 0..ps.len() as u64 {
let pc: Piece = ps[q as usize];
while r < rs.len() as u64 && rs[r as usize].hi <= pc.lo {
r = r.wrapping_add(1);
}
let mut at: u64 = pc.lo;
loop {
if at >= pc.hi {
break;
}
if r >= rs.len() as u64 || rs[r as usize].lo >= pc.hi {
out.push(Piece { lo: at, hi: pc.hi, class: pc.class });
break;
}
let x: Chars = rs[r as usize];
if x.lo > at {
let stop: u64 = if x.lo < pc.hi {
x.lo
} else {
pc.hi
};
out.push(Piece { lo: at, hi: stop, class: pc.class });
at = stop;
if at >= pc.hi {
break;
}
}
let to: u64 = if x.hi < pc.hi {
x.hi
} else {
pc.hi
};
let mut k: u64 = if use_stk {
if split_gen[pc.class as usize] == gen_ {
split_stk[pc.class as usize]
} else {
u64::MAX
}
} else {
split[pc.class as usize]
};
if k == u64::MAX {
let base: u64 = pc.class.wrapping_mul(words);
let old: u64 = sig[base.wrapping_add(word_idx) as usize];
if (old & bit) != 0 {
k = pc.class;
} else {
k = n_classes;
for w in 0..words {
let v: u64 = sig[base.wrapping_add(w) as usize];
sig.push(if w == word_idx {
v | bit
} else {
v
});
}
n_classes = n_classes.wrapping_add(1);
}
if use_stk {
split_gen[pc.class as usize] = gen_;
split_stk[pc.class as usize] = k;
} else {
split[pc.class as usize] = k;
}
}
out.push(Piece { lo: at, hi: to, class: k });
at = to;
if at >= pc.hi {
break;
}
if x.hi <= at {
r = r.wrapping_add(1);
}
continue;
}
}
}
std::mem::swap(&mut pieces, &mut out);
if n_classes >= PAT_CLASSES {
let joined_own__;
let joined: &Vec<Piece> = if keep_surrogates {
&pieces
} else {
joined_own__ = pat_coalesce_surrogates(pieces);
&joined_own__
};
pieces = pat_compact(joined, sig, words);
if sig.len() as u64 / words >= PAT_CLASSES {
break;
}
}
}
pieces
}

/// Fold the UTF-16 surrogate block (`0xD800..0xE000`) onto the class of scalar `U+E000`. No valid
/// UTF-8 text can spell a surrogate, so a piece made only of them is a table column no reader can
/// ever take; joining it to its neighbour keeps `pieces` contiguous over `0..PAT_SCALARS`, which
/// `pat_page_hash` reads, and `pat_compact` drops the class no piece names any more.
pub(crate) fn pat_coalesce_surrogates(pieces: Vec<Piece>) -> Vec<Piece> {
let sur_lo: u64 = 55296;
let sur_hi: u64 = 57344;
let mut sur_class: u64 = 0;
let found: bool = 'find_8: { for i in 0..pieces.len() as u64 {
let p: Piece = pieces[i as usize];
if p.lo <= sur_hi && p.hi > sur_hi {
sur_class = p.class;
break 'find_8 true;
}
}
false
 };
if !found {
return pieces;
}
let mut out: Vec<Piece> = Vec::new();
for i in 0..pieces.len() as u64 {
let p: Piece = pieces[i as usize];
if p.hi <= sur_lo || p.lo >= sur_hi {
pat_push_piece(&mut out, p.lo, p.hi, p.class);
continue;
}
if p.lo < sur_lo {
pat_push_piece(&mut out, p.lo, sur_lo, p.class);
}
let mid_lo: u64 = if p.lo > sur_lo {
p.lo
} else {
sur_lo
};
let mid_hi: u64 = if p.hi < sur_hi {
p.hi
} else {
sur_hi
};
pat_push_piece(&mut out, mid_lo, mid_hi, sur_class);
if p.hi > sur_hi {
pat_push_piece(&mut out, sur_hi, p.hi, p.class);
}
}
out
}

/// Append `[lo, hi)` of class `class`, merging it into the trailing piece when it continues it.
pub(crate) fn pat_push_piece(out: &mut Vec<Piece>, lo: u64, hi: u64, class: u64) {
if lo >= hi {
return;
}
let n: u64 = out.len() as u64;
if n > 0 && out[(n - 1) as usize].class == class && out[(n - 1) as usize].hi == lo {
let last: Piece = out[(n - 1) as usize];
out[(n - 1) as usize] = Piece { lo: last.lo, hi, class }
} else {
out.push(Piece { lo, hi, class });
}
}

/// Number the classes that survived the split from 0, in the order their first scalar appears, and
/// drop the ones an atom emptied. A class no scalar belongs to would be a table column the reader
/// can never take, and `compile` rightly refuses an input class nothing can match.
pub(crate) fn pat_compact(pieces: &Vec<Piece>, sig: &mut Vec<u64>, words: u64) -> Vec<Piece> {
let mut map: Vec<u64> = vec![u64::MAX; (sig.len() as u64 / words) as usize];
let mut order: Vec<u64> = Vec::new();
let mut out: Vec<Piece> = Vec::new();
for i in 0..pieces.len() as u64 {
let x: Piece = pieces[i as usize];
let k: u64 = map[x.class as usize];
let id: u64 = if k == u64::MAX {
let fresh: u64 = order.len() as u64;
map[x.class as usize] = fresh;
order.push(x.class);
fresh
} else {
k
};
out.push(Piece { lo: x.lo, hi: x.hi, class: id });
}
let mut next: Vec<u64> = Vec::new();
for i in 0..order.len() as u64 {
let base: u64 = order[i as usize] * words;
for w in 0..words {
next.push(sig[(base + w) as usize]);
}
}
*sig = next;
out
}

/// The class mask of every one of `atoms` atoms: bit `class` for each class the atom holds whole.
/// One mask per atom, not per class: an atom can add no class at all when another atom already
/// separates everything it names (`[\s\S]` beside `\s`).
pub(crate) fn pat_masks(sig: &Vec<u64>, words: u64, atoms: u64) -> Vec<u64> {
let count: u64 = sig.len() as u64 / words;
let mut masks: Vec<u64> = Vec::new();
for a in 0..atoms {
let w: u64 = a >> 6;
let bit: u64 = 1u64 << (a & 63);
let mut mask: u64 = 0;
for k in 0..count {
if (sig[(k * words + w) as usize] & bit) != 0 {
mask = mask | (1u64 << k);
}
}
masks.push(mask);
}
masks
}

/// The reader's class map from the same partition: 128 ASCII classes inline, then one page per
/// `scalar >> 8`, deduplicated, so a wide scalar is `cells[pages[c >> 8] << 8 | (c & 255)]`.
///
/// A page is hashed and compared as the *runs* of classes it holds, not as 256 bytes: a page
/// inside one piece is two numbers, and only a distinct row is ever written out. That keeps the
/// whole map to a walk over the pieces plus one 256-byte row per distinct page.
///
/// A partition that splits nothing beyond ASCII needs neither stage: 128 inline classes cover the
/// input, and every scalar at or above 128 is the one class `cells[0]` names. `.` and `[^a]`
/// take this path, so compiling them never walks the 4,352 pages or writes their cells.
pub(crate) fn pat_alphabet_mode(pieces: &Vec<Piece>, raw_ill: bool) -> Alphabet {
let mut a: Alphabet = pat_alphabet(pieces);
a.raw_ill = raw_ill;
a
}

pub(crate) fn pat_alphabet(pieces: &Vec<Piece>) -> Alphabet {
let mut ascii: [u8; 128] = [0u8; 128];
let mut q: u64 = 0;
for b in 0u64..128 {
while q + 1 < pieces.len() as u64 && pieces[q as usize].hi <= b {
q = q + 1;
}
ascii[b as usize] = pieces[q as usize].class as u8;
}
let wide: Option<u8> = pat_ascii_wide(pieces);
if let Some(k) = wide {
return Alphabet { ascii, pages: Vec::new(), cells: vec![k], raw_ill: false };
}
pat_alphabet_pages(pieces, ascii)
}

/// The one class every scalar at or above 128 has, when the partition never splits them apart.
pub(crate) fn pat_ascii_wide(pieces: &Vec<Piece>) -> Option<u8> {
let mut wide: u64 = u64::MAX;
let same: bool = 'find_18: { for i in 0..pieces.len() as u64 {
let x: Piece = pieces[i as usize];
if x.hi > 128 {
if wide == u64::MAX {
wide = x.class;
} else if x.class != wide {
break 'find_18 false;
}
}
}
true
 };
if !same {
None
} else if wide == u64::MAX {
Some(0)
} else {
Some(wide as u8)
}
}

/// The full two-stage page map for a partition with real non-ASCII classes, deduplicated via
/// an open-addressed hash table (stores `id + 1`; `0` is empty) sized for `PAT_PAGES = 4352`.
pub(crate) fn pat_alphabet_pages(pieces: &Vec<Piece>, ascii: [u8; 128]) -> Alphabet {
let mut pages: Vec<u16> = Vec::new();
buf_reserve(&mut pages, PAT_PAGES);
let mut cells: Vec<u8> = Vec::new();
let mut keys: Vec<u64> = Vec::new();
let mut rows: Vec<u64> = Vec::new();
let mut firsts: Vec<u64> = Vec::new();
let mut uniform: [u16; 64] = [0xffff; 64];
let mut cap: u64 = 512;
let mut index: Vec<u64> = vec![0; cap as usize];
let mut at: u64 = 0;
let plen: u64 = pieces.len() as u64;
let mut page: u64 = 0;
while page < PAT_PAGES {
while at + 1 < plen && pieces[at as usize].hi <= page * PAT_PAGE {
at = at + 1;
}
let cur_p: Piece = pieces[at as usize];
let page_hi: u64 = (page + 1) * PAT_PAGE;
if cur_p.hi >= page_hi && cur_p.class < 64 {
let cls: u64 = cur_p.class;
let mut uid: u16 = uniform[cls as usize];
if uid == 0xffff {
let fresh: u64 = keys.len() as u64;
keys.push(0);
rows.push(page);
firsts.push(at);
let kb: u8 = cls as u8;
for _c in 0..PAT_PAGE {
cells.push(kb);
}
uid = fresh as u16;
uniform[cls as usize] = uid;
}
let mut end_page: u64 = cur_p.hi / PAT_PAGE;
if end_page > PAT_PAGES {
end_page = PAT_PAGES;
}
while page < end_page {
pages.push(uid);
page = page + 1;
}
continue;
}
let h: u64 = pat_page_hash(pieces, at, page);
if keys.len() as u64 * 2 >= cap {
cap = cap * 2;
index = vec![0; cap as usize];
let rmask: u64 = cap - 1;
for j in 0..keys.len() as u64 {
let mut rs: u64 = keys[j as usize] & rmask;
while index[rs as usize] != 0 {
rs = (rs + 1) & rmask;
}
index[rs as usize] = j + 1;
}
}
let mask: u64 = cap - 1;
let mut slot: u64 = h & mask;
let id: u64 = loop {
let entry: u64 = index[slot as usize];
if entry == 0 {
let fresh: u64 = keys.len() as u64;
keys.push(h);
rows.push(page);
firsts.push(at);
pat_page_out(&mut cells, pieces, at, page);
index[slot as usize] = fresh + 1;
break fresh;
}
let i: u64 = entry - 1;
if keys[i as usize] == h && pat_page_same(pieces, rows[i as usize], page, firsts[i as usize], at) {
break i;
}
slot = (slot + 1) & mask;
};
pages.push(id as u16);
page = page + 1;
}
Alphabet { ascii, pages, cells, raw_ill: false }
}

/// The run of `pieces` that holds the scalar at the page's start: the piece index to walk from.
pub(crate) fn pat_page_piece(pieces: &Vec<Piece>, at: u64, page: u64) -> u64 {
let c: u64 = page * PAT_PAGE;
let mut i: u64 = at;
while i + 1 < pieces.len() as u64 && pieces[i as usize].hi <= c {
i = i + 1;
}
i
}

/// One `PAT_PAGE`-scalar page's classes as a hash over its runs: each run is its length and class.
pub(crate) fn pat_page_hash(pieces: &Vec<Piece>, at: u64, page: u64) -> u64 {
let mut h: u64 = rt::hash::FNV_BASIS;
let hi: u64 = (page + 1) * PAT_PAGE;
let mut c: u64 = page * PAT_PAGE;
let mut i: u64 = pat_page_piece(pieces, at, page);
loop {
if c >= hi {
break h;
}
let p: Piece = pieces[i as usize];
let stop: u64 = if p.hi < hi {
p.hi
} else {
hi
};
h = (h ^ (stop - c)).wrapping_mul(rt::hash::FNV_PRIME);
h = (h ^ p.class).wrapping_mul(rt::hash::FNV_PRIME);
c = stop;
if i + 1 < pieces.len() as u64 {
i = i + 1;
}
continue;
}
}

/// Whether pages `a` and `b` hold the same runs of classes, starting from the pieces `ai` and `bi`
/// their first scalars are in.
pub(crate) fn pat_page_same(pieces: &Vec<Piece>, a: u64, b: u64, from_a: u64, from_b: u64) -> bool {
let mut same: bool = true;
let ahi: u64 = (a + 1) * PAT_PAGE;
let bhi: u64 = (b + 1) * PAT_PAGE;
let mut ca: u64 = a * PAT_PAGE;
let mut cb: u64 = b * PAT_PAGE;
let mut ai: u64 = from_a;
let mut bi: u64 = from_b;
loop {
if ca >= ahi || cb >= bhi {
same = ca >= ahi && cb >= bhi;
break;
}
let pa: Piece = pieces[ai as usize];
let pb: Piece = pieces[bi as usize];
let astop: u64 = if pa.hi < ahi {
pa.hi
} else {
ahi
};
let bstop: u64 = if pb.hi < bhi {
pb.hi
} else {
bhi
};
if astop - ca != bstop - cb || pa.class != pb.class {
same = false;
break;
}
ca = astop;
cb = bstop;
if ai + 1 < pieces.len() as u64 {
ai = ai + 1;
}
if bi + 1 < pieces.len() as u64 {
bi = bi + 1;
}
continue;
}
same
}

/// Write one page's `PAT_PAGE` classes onto `cells`.
pub(crate) fn pat_page_out(cells: &mut Vec<u8>, pieces: &Vec<Piece>, at: u64, page: u64) {
let hi: u64 = (page + 1) * PAT_PAGE;
let mut c: u64 = page * PAT_PAGE;
let ps = &pieces[..pieces.len()];
let mut i: u64 = pat_page_piece(pieces, at, page);
buf_reserve(cells, PAT_PAGE);
while c < hi {
let p: Piece = ps[i as usize];
let stop: u64 = if p.hi < hi {
p.hi
} else {
hi
};
let k: u8 = p.class as u8;
let n: u64 = stop - c;
for _ in 0..n {
cells.push(k);
}
c = stop;
if i + 1 < ps.len() as u64 {
i = i + 1;
}
}
}

/// The scanner for a compiled pattern, ready for `end` and `end_open`: the table plus the class
/// map its atoms named. Bind it once outside the piece loop.
pub fn scanner(c: &Compiled) -> Scanner {
assert!(reader_tables_valid(&c.table, &c.alphabet));
let s = build_reader(&c.table, &c.alphabet);
// A compiler-produced table must satisfy the same invariants as a decoded one.
assert!(scanner_tables_valid(&s));
s
}

/// `a + b`, or `std.u64.MAX` where the sum would trap: a hostile nest of `{64}`s must refuse
/// cleanly under a checked build, not overflow.
pub(crate) fn pat_saturating_add(a: u64, b: u64) -> u64 {
a.saturating_add(b)
}

/// `a * b`, or `std.u64.MAX` where the product would trap: see `pat_saturating_add`.
pub(crate) fn pat_saturating_mul(a: u64, b: u64) -> u64 {
a.saturating_mul(b)
}

/// The fewest scalars any input of part `i` can consume, saturating rather than trapping. A split
/// pattern that could match nothing would leave the reader where it started, so `pattern` refuses
/// one; every deeper nest is refused for its node count, so only the zero matters.
pub(crate) fn pat_least(parts: &Vec<Part>, i: u64) -> u64 {
match &parts[i as usize] {
Part::StartSearch | Part::EndTextOptNl(..) | Part::Atomic(..) | Part::Look { .. } | Part::Backref { .. } | Part::ResetStart | Part::Grapheme => 0,
Part::Nothing => 0,
Part::Sym(_) => 1,
Part::AtEnd => 0,
Part::AtStart => 0,
Part::LineStart(_) => 0,
Part::LineEnd(_) => 0,
Part::Capture { body, .. } => pat_least(parts, *body),
Part::Not { set: _, unicode: _ } => 0,
Part::WordBound { set: _, kind: _ } => 0,
Part::Series(kids) => {
let mut total: u64 = 0;
for k in 0..kids.len() as u64 {
total = pat_saturating_add(total, pat_least(parts, kids[k as usize]));
}
total
},
Part::Choice(kids) => {
let mut least: u64 = u64::MAX;
for k in 0..kids.len() as u64 {
let n: u64 = pat_least(parts, kids[k as usize]);
if n < least {
least = n;
}
}
least
},
Part::Repeat { body, min, max: _, possessive: _, lazy: _ } => {
if *min == 0 {
0
} else {
pat_saturating_mul(*min, pat_least(parts, *body))
}
},
}
}

/// Tie a lazy repeat back edge so the loop prefers its exit and falls back to the body.
pub(crate) fn close_repeat_lazy(n: &mut Nfa, r: Repeat, body: u64) -> u64 {
drop_open_repeat(n, r.head);
if n.over || r.head >= n.nodes.len() as u64 {
return r.head;
}
n.nodes[r.head as usize] = Node::Fork { first: r.exit, second: body };
r.head
}

/// Whether a parsed pattern permits strict Unicode `(?!X)` checks: neither `parsed.raw_bytes`
/// (distinct from `PikeProg.raw_bytes`, which is also set for large Unicode alphabets) nor
/// lossy (`parsed.raw_ill`).
///
/// Callers combine this with each node's `Part.Not.unicode` flag so scoped or re-toggled
/// `(?-u)` / `(?u)` groups apply locally rather than reading whole-pattern `parsed.byte_mode`.
/// A non-empty strict Unicode `(?!X)` rejects an ill-formed UTF-8 byte at the lookahead site;
/// an impossible empty class is always allowed, and `parsed.raw_bytes` or `parsed.raw_ill`
/// patterns inspect raw bytes instead.
pub(crate) fn pat_strict_not(parsed: &Parsed) -> bool {
!parsed.raw_bytes && !parsed.raw_ill
}

/// The NFA for part `i` whose continuation is `to`: the same ordered Thompson program `compile`
/// takes, built backwards through the tree. A repeat is greedy unless marked lazy, so its loop
/// prefers the body and falls back to the exit; non-symbol `{m,}` reuses the loop body as the
/// last required copy, nullable `*` enters through its own `Fork`, and `{m,n}` is `m` copies then
/// `n - m` optionals, innermost first.
pub(crate) fn pat_lower(n: &mut Nfa, parts: &Vec<Part>, i: u64, masks: &Vec<u64>, eof: u64, all: u64, strict_not: bool, to: u64) -> u64 {
if n.over {
return to;
}
match &parts[i as usize] {
Part::StartSearch | Part::EndTextOptNl(..) | Part::Atomic(..) | Part::Look { .. } | Part::Backref { .. } | Part::ResetStart | Part::Grapheme => {
n.over = true;
to
},
Part::Nothing => to,
Part::Sym(set) => take(n, masks[*set as usize], to),
Part::AtEnd => ahead(n, eof, to),
Part::AtStart => to,
Part::LineStart(_) => to,
Part::LineEnd(_) => to,
Part::Capture { body, .. } => pat_lower(n, parts, *body, masks, eof, all, strict_not, to),
Part::Not { set, unicode } => {
let nm: u64 = masks[*set as usize] ^ all;
if !(strict_not && *unicode) || nm == all {
ahead_inv(n, nm, to)
} else {
ahead(n, nm, to)
}
},
Part::WordBound { set: _, kind: _ } => to,
Part::Series(kids) => {
let mut p: u64 = to;
for k in 0..kids.len() as u64 {
p = pat_lower(n, parts, kids[(kids.len() as u64 - 1 - k) as usize], masks, eof, all, strict_not, p);
}
p
},
Part::Choice(kids) => {
let mut p: u64 = pat_lower(n, parts, kids[kids.len() - 1], masks, eof, all, strict_not, to);
for k in 0..kids.len() as u64 - 1 {
let j: u64 = kids.len() as u64 - 2 - k;
let first: u64 = pat_lower(n, parts, kids[j as usize], masks, eof, all, strict_not, to);
p = alt(n, first, p);
}
p
},
Part::Repeat { body, min, max, possessive: is_possessive, lazy } => {
if *max == 0 {
return to;
}
let mut mask: u64 = 0;
if *is_possessive {
match &parts[*body as usize] {
Part::Sym(set) => { mask = masks[*set as usize]; },
_ => { mask = 0; },
}
}
if mask != 0 {
possessive(n, mask, *min, *max, to)
} else if *max == u64::MAX {
// `star_shared` keeps lazy heads distinct when `to` may epsilon-reach an open
// repeat head or exceeds its bounded epsilon-frontier check.
if let Part::Sym(set) = &parts[*body as usize] {
let mut q = star_shared(n, masks[*set as usize], to, *lazy);
for _k in 0..*min {
q = pat_lower(n, parts, *body, masks, eof, all, strict_not, q);
}
q
} else {
let r = open_repeat(n, to);
let inner = pat_lower(n, parts, *body, masks, eof, all, strict_not, r.head);
let head = if *lazy {
close_repeat_lazy(n, r, inner)
} else {
close_repeat(n, r, inner)
};
// Match `pike_lower` (RE2 / Rust regex): the last required copy is the loop
// body, and a nullable star enters through its own `Fork` so the first empty
// pass exits at `head` while later empty passes at the same byte are pruned.
let mut q = if *min == 0 {
if pat_least(parts, *body) == 0 {
if *lazy {
alt(n, to, inner)
} else {
alt(n, inner, to)
}
} else {
head
}
} else {
inner
};
for _k in 1..*min {
q = pat_lower(n, parts, *body, masks, eof, all, strict_not, q);
}
q
}
} else {
let mut p: u64 = to;
for _k in 0..*max - *min {
let step: u64 = pat_lower(n, parts, *body, masks, eof, all, strict_not, p);
p = if *lazy {
alt(n, to, step)
} else {
alt(n, step, to)
};
}
let mut q: u64 = p;
for _k in 0..*min {
q = pat_lower(n, parts, *body, masks, eof, all, strict_not, q);
}
q
}
},
}
}

pub(crate) const WB_NONE: u64 = u64::MAX;

pub(crate) const WB_MIXED: u64 = u64::MAX - 1;

/// Whether a word-boundary set counts Unicode `\w` scalars (anything above 127), the set whose
/// members are scalars `rg` can call a word where an ASCII set has only raw bytes.
pub(crate) fn wb_unicode(s: &Set) -> bool {
!s.ranges.is_empty() && s.ranges[s.ranges.len() - 1].hi > 128
}

/// Whether `parts` holds a `\b{start-half}` over the Unicode word set: no scalar can stand before
/// the match there, so a start next to a stray ill-formed byte is refused rather than called non-word.
pub(crate) fn pat_start_half_unicode(parts: &Vec<Part>, sets: &Vec<Set>) -> bool {
for i in 0..parts.len() as u64 {
if let Part::WordBound { set, kind } = &parts[i as usize] {
if matches!(*kind, WordBoundKind::StartHalf) {
let s = &sets[*set as usize];
if wb_unicode(s) {
return true;
}
}
}
}
false
}

/// Unique `Part.WordBound.set` in `parts`, `WB_NONE` when absent, or `WB_MIXED` if two differ.
pub(crate) fn pat_wb_set(parts: &Vec<Part>) -> u64 {
let mut found: u64 = WB_NONE;
for i in 0..parts.len() as u64 {
if let Part::WordBound { set, kind: _ } = &parts[i as usize] {
if found == WB_NONE {
found = *set;
} else if found != *set {
return WB_MIXED;
}
}
}
found
}

/// Entry NFA nodes for the two previous-scalar lanes: non-word (`nw`) and word (`w`).
#[derive(Clone, Copy, Debug)]
pub(crate) struct LanePair {
pub(crate) nw: u64,
pub(crate) w: u64,
}

/// Two-lane Thompson lowering for patterns with `\b`/`\B`. Word symbols step into `to.w` and
/// non-word symbols into `to.nw`, turning `\b`/`\B` into ordinary one-symbol `Ahead` nodes.
pub(crate) fn pat_lower_wb(n: &mut Nfa, parts: &Vec<Part>, i: u64, masks: &Vec<u64>, word_mask: u64, word_uni: bool, eof: u64, all: u64, strict_not: bool, to: LanePair) -> LanePair {
if n.over {
return to;
}
let nw_mask: u64 = all ^ word_mask;
match &parts[i as usize] {
Part::StartSearch | Part::EndTextOptNl(..) | Part::Atomic(..) | Part::Look { .. } | Part::Backref { .. } | Part::ResetStart | Part::Grapheme => {
n.over = true;
to
},
Part::Nothing => to,
Part::AtStart => to,
Part::LineStart(_) => to,
Part::LineEnd(_) => to,
Part::Capture { body, .. } => pat_lower_wb(n, parts, *body, masks, word_mask, word_uni, eof, all, strict_not, to),
Part::AtEnd => LanePair { nw: ahead(n, eof, to.nw), w: ahead(n, eof, to.w) },
Part::Not { set, unicode } => {
let nm: u64 = masks[*set as usize] ^ all;
if !(strict_not && *unicode) || nm == all {
LanePair { nw: ahead_inv(n, nm, to.nw), w: ahead_inv(n, nm, to.w) }
} else {
LanePair { nw: ahead(n, nm, to.nw), w: ahead(n, nm, to.w) }
}
},
Part::WordBound { set: _, kind } => match *kind {
WordBoundKind::Boundary => LanePair { nw: ahead(n, word_mask, to.nw), w: ahead_inv(n, nw_mask, to.w) },
WordBoundKind::NotBoundary => if word_uni {
LanePair { nw: ahead(n, nw_mask, to.nw), w: ahead(n, word_mask, to.w) }
} else {
LanePair { nw: ahead_inv(n, nw_mask, to.nw), w: ahead(n, word_mask, to.w) }
},
WordBoundKind::Start => LanePair { nw: ahead(n, word_mask, to.nw), w: ahead(n, 0, to.w) },
WordBoundKind::End => LanePair { nw: ahead(n, 0, to.nw), w: ahead_inv(n, nw_mask, to.w) },
// `\b{start-half}` reads only the scalar before it, so the word lane dies outright.
// The start itself refuses an ill-formed byte before the match (`ill_prev_word`).
WordBoundKind::StartHalf => LanePair { nw: to.nw, w: ahead(n, 0, to.w) },
// `\b{end-half}` reads only the scalar after it, so both lanes survive it intact. A
// stray ill-formed byte there is no scalar `rg` can call non-word, so the Unicode set
// takes a plain `Ahead` (EOF included: `nw_mask` holds the end-of-input class) while an
// ASCII set takes `ahead_inv`, where a raw byte above 127 is simply a non-word byte.
WordBoundKind::EndHalf => if word_uni {
LanePair { nw: ahead(n, nw_mask, to.nw), w: ahead(n, nw_mask, to.w) }
} else {
LanePair { nw: ahead_inv(n, nw_mask, to.nw), w: ahead_inv(n, nw_mask, to.w) }
},
},
Part::Sym(set) => {
let sm: u64 = masks[*set as usize];
let wm: u64 = sm & word_mask;
let nm: u64 = sm & nw_mask;
let p: u64 = if wm != 0 && nm != 0 {
let tw: u64 = take(n, wm, to.w);
let tn: u64 = take(n, nm, to.nw);
alt(n, tw, tn)
} else if wm != 0 {
take(n, wm, to.w)
} else {
take(n, nm, to.nw)
};
LanePair { nw: p, w: p }
},
Part::Series(kids) => {
let mut p: LanePair = to;
for k in 0..kids.len() as u64 {
p = pat_lower_wb(n, parts, kids[(kids.len() as u64 - 1 - k) as usize], masks, word_mask, word_uni, eof, all, strict_not, p);
}
p
},
Part::Choice(kids) => {
let mut p: LanePair = pat_lower_wb(n, parts, kids[kids.len() - 1], masks, word_mask, word_uni, eof, all, strict_not, to);
for k in 0..kids.len() as u64 - 1 {
let f: LanePair = pat_lower_wb(n, parts, kids[(kids.len() as u64 - 2 - k) as usize], masks, word_mask, word_uni, eof, all, strict_not, to);
p = LanePair { nw: alt(n, f.nw, p.nw), w: alt(n, f.w, p.w) };
}
p
},
Part::Repeat { body, min, max, possessive: is_pos, lazy } => {
let mut pm: u64 = 0;
if *is_pos {
if let Part::Sym(set) = &parts[*body as usize] {
pm = masks[*set as usize];
}
}
let ex: LanePair = if pm != 0 {
LanePair { nw: ahead_inv(n, pm ^ all, to.nw), w: ahead_inv(n, pm ^ all, to.w) }
} else {
to
};
if *max == u64::MAX {
let r0: Repeat = open_repeat(n, ex.nw);
let r1: Repeat = open_repeat(n, ex.w);
let inner: LanePair = pat_lower_wb(n, parts, *body, masks, word_mask, word_uni, eof, all, strict_not, LanePair { nw: r0.head, w: r1.head });
let mut q: LanePair = if *lazy {
LanePair { nw: close_repeat_lazy(n, r0, inner.nw), w: close_repeat_lazy(n, r1, inner.w) }
} else {
LanePair { nw: close_repeat(n, r0, inner.nw), w: close_repeat(n, r1, inner.w) }
};
for _k in 0..*min {
q = pat_lower_wb(n, parts, *body, masks, word_mask, word_uni, eof, all, strict_not, q);
}
q
} else if *max == 0 {
to
} else {
let mut p: LanePair = to;
for _k in 0..*max - *min {
let step: LanePair = pat_lower_wb(n, parts, *body, masks, word_mask, word_uni, eof, all, strict_not, p);
p = if *lazy {
LanePair { nw: alt(n, ex.nw, step.nw), w: alt(n, ex.w, step.w) }
} else {
LanePair { nw: alt(n, step.nw, ex.nw), w: alt(n, step.w, ex.w) }
};
}
let mut q: LanePair = p;
for _k in 0..*min {
q = pat_lower_wb(n, parts, *body, masks, word_mask, word_uni, eof, all, strict_not, q);
}
q
}
},
}
}

/// Parse `text` against the pinned `u` and compile it, or refuse it with the bytes that made it
/// impossible. Most of the work is reading the pinned UCD files.
///
/// The classes are the coarsest alphabet the pattern's own atoms name, so nobody numbers a class
/// by hand: `[^\s\p{L}\p{N}]`, `'`, `/` and `\p{N}` each become one mask. A `^` is
/// refused by name: a splitter reads pieces, so it has no line for one to anchor to.
pub fn pattern(text: &str, u: &Unicode) -> Result<Compiled, Refused> {
pattern_from_parsed(text, &parse(text, u)?)
}

/// Parse `text` against the builtin pinned UCD 16.0.0 tables and compile it into a Mealy scanner,
/// or refuse it with the bytes that made it impossible.
///
/// Supports inline `(?-u)` / `(?u)` flags; refuses `^`, empty-matching patterns, unsupported
/// syntax, or unknown properties.
pub fn pattern_unicode(text: &str) -> Result<Compiled, Refused> {
pattern_from_parsed(text, &parse_unicode(text)?)
}

pub(crate) fn pattern_from_parsed(text: &str, parsed: &Parsed) -> Result<Compiled, Refused> {
if parsed.anchored || parsed.mixed_anchor || parsed.has_multiline {
return Err(Refused { from: 0, to: text.len() as u64, why: Str::lit("a splitter reads pieces, so `^` has no line to anchor to") });
}
if pat_wb_set(&parsed.parts) != WB_NONE {
return Err(Refused { from: 0, to: text.len() as u64, why: Str::lit("a splitter reads pieces, so `\\b`/`\\B` is not supported") });
}
if pat_least(&parsed.parts, parsed.root) == 0 {
return Err(Refused { from: 0, to: text.len() as u64, why: Str::lit("a split pattern must consume at least one symbol") });
}
let words: u64 = pat_sig_words(parsed.sets.len() as u64);
let mut sig: Vec<u64> = vec![0; words as usize];
let split: Vec<Piece> = pat_partition(&parsed.sets, &mut sig, words);
let joined: Vec<Piece> = pat_coalesce_surrogates(split);
let pieces: Vec<Piece> = pat_compact(&joined, &mut sig, words);
let count: u64 = sig.len() as u64 / words;
if count + 1 > PAT_CLASSES {
return Err(Refused { from: 0, to: text.len() as u64, why: Str::lit("the pattern names more classes than one mask holds") });
}
let masks: Vec<u64> = pat_masks(&sig, words, parsed.sets.len() as u64);
let all: u64 = if count + 1 >= 64 {
u64::MAX
} else {
(1u64 << (count + 1)) - 1
};
let eof: u64 = 1u64 << count;
let reps: Str = pat_representatives(&pieces, count);
let alphabet: Alphabet = pat_alphabet(&pieces);
let mut n: Nfa = nfa();
let end: u64 = accept(&mut n);
let start: u64 = pat_lower(&mut n, &parsed.parts, parsed.root, &masks, eof, all, pat_strict_not(parsed), end);
match compile(&n, start, &reps) {
Build::Ready(table) => Ok(Compiled { table, alphabet }),
Build::Refused(reason) => Err(Refused { from: 0, to: text.len() as u64, why: reason }),
}
}
