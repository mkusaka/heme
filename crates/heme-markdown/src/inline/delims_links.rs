//! `pkg/md/inline/delims_links.blood`.
use crate::*;

#[inline(always)]
pub(crate) fn inl_punct(b: u8) -> bool {
b.wrapping_sub(33) <= 14 || b.wrapping_sub(58) <= 6 || b.wrapping_sub(91) <= 5 || b.wrapping_sub(123) <= 3
}

/// ASCII whitespace exactly as cmark's `cmark_isspace` classes it (vertical tab included).
#[inline(always)]
pub(crate) fn ascii_whitespace(b: u8) -> bool {
b == b' ' || b == b'\t' || b == b'\n' || b == b'\r' || b == 11 || b == 12
}

/// Unescapes backslash-escaped ASCII punctuation and resolves character references in
/// `bs[from..to]` into `dst`: the one rule a destination, title or fenced info string follows
/// (CommonMark §2.5, where entities are recognized in every context but code).
pub(crate) fn inl_unescape_into(dst: &mut Vec<u8>, bs: &[u8], from: u64, to: u64) {
let mut seg: u64 = from;
let mut i: u64 = from;
while i < to {
let hit: u64 = rt::bytes::find_byte2(bs, i, to, 92, 38);
if hit >= to {
break;
}
if hit > seg {
dst.extend_from_slice(&bs[seg as usize..hit as usize]);
}
if bs[hit as usize] == b'\\' && hit.wrapping_add(1) < to && inl_punct(bs[hit.wrapping_add(1) as usize]) {
dst.push(bs[hit.wrapping_add(1) as usize]);
i = hit.wrapping_add(2);
} else if bs[hit as usize] == 38 {
let (next, e) = entity_lookup(bs, hit);
if next != 0 {
entity_push(dst, e);
i = next;
} else {
dst.push(38);
i = hit.wrapping_add(1);
}
} else {
dst.push(bs[hit as usize]);
i = hit.wrapping_add(1);
}
seg = i;
}
if seg < to {
dst.extend_from_slice(&bs[seg as usize..to as usize]);
}
}

/// First inline-special byte in `bs[from..to]`, or `to`: one 64-byte `simd_swizzle` nibble mask a
/// step (`md.escape_at`).
#[inline(always)]
pub(crate) fn inl_special_at_b(bs: &[u8], from: u64, to: u64) -> u64 {
let lim: u64 = if to <= bs.len() as u64 {
to
} else {
bs.len() as u64
};
if from >= lim {
return lim;
}
if INLINE_LUT[bs[from as usize] as u64 as usize] != 0 {
return from;
}
if from.wrapping_add(1) >= lim {
return lim;
}
inline_special_at(bs, from.wrapping_add(1), lim)
}

#[inline]
pub(crate) fn inl_ci_prefix_b(s: &[u8], lit: &[u8]) -> bool {
if s.len() < lit.len() {
return false;
}
for i in 0..lit.len() as u64 {
if s[i as usize].to_ascii_lowercase() != lit[i as usize] {
return false;
}
}
true
}

#[inline]
pub(crate) fn inl_next_special(bs: &[u8], from: u64, stop: u64, mbase: &mut u64, mmask: &mut u64) -> u64 {
let lim: u64 = if stop <= bs.len() as u64 {
stop
} else {
bs.len() as u64
};
if from >= lim {
return lim;
}
let mut i: u64 = from;
if *mmask != 0 && i.wrapping_sub(*mbase) < 32 {
let sh: u64 = (*mmask).wrapping_shr(i.wrapping_sub(*mbase) as u32);
if sh != 0 {
let c: u64 = i.wrapping_add(sh.trailing_zeros() as u64);
return if c < lim {
c
} else {
lim
};
}
*mmask = 0;
i = (*mbase).wrapping_add(32);
if i >= lim {
return lim;
}
}
if INLINE_LUT[bs[i as usize] as u64 as usize] != 0 {
return i;
}
inline_special_at_cur(bs, i.wrapping_add(1), lim, mbase, mmask)
}

/// Direct forward search for a backtick run of exact length `want` starting at `from`.
#[inline]
pub(crate) fn find_tick_run_b(bs: &[u8], from: u64, want: u64) -> Option<u64> {
let n: u64 = bs.len() as u64;
let mut j: u64 = from;
let tv = U8x32::splat(96);
while j.wrapping_add(32) <= n {
let mut m: u64 = U8x32::load(bs, j as usize).eq(tv).bitmask() as u64;
while m != 0 {
let hit: u64 = j.wrapping_add(m.trailing_zeros() as u64);
let r: u64 = run_len_b(bs, hit, n, 96);
if r == want {
return Some(hit);
}
let adv: u64 = hit.wrapping_sub(j).wrapping_add(r);
if adv >= 32 {
j = hit.wrapping_add(r);
break;
}
m = m.wrapping_shr(adv as u32).wrapping_shl(adv as u32);
}
if m == 0 {
j = j.wrapping_add(32);
}
}
while j < n {
let hit: u64 = rt::bytes::find_byte(bs, j, n, 96);
if hit >= n {
return None;
}
let r: u64 = run_len_b(bs, hit, n, 96);
if r == want {
return Some(hit);
}
j = hit.wrapping_add(r);
}
None
}

/// Computes CommonMark flanking flags `(can_open, can_close)` for a run of `ch`.
#[inline(always)]
pub(crate) fn delim_flank(ch: u8, prev: u8, next: u8) -> (bool, bool) {
let left: bool = !md_is_ascii_space(next) && (!inl_punct(next) || md_is_ascii_space(prev) || inl_punct(prev));
let right: bool = !md_is_ascii_space(prev) && (!inl_punct(prev) || md_is_ascii_space(next) || inl_punct(next));
if ch == b'_' {
(left && (!right || inl_punct(prev)), right && (!left || inl_punct(next)))
} else {
(left, right)
}
}

#[inline(always)]
pub(crate) fn run_flanks(s: &[u8], i: u64, n: u64, ch: u8) -> (bool, bool) {
let prev: u8 = if i > 0 {
flank_byte(s, i - 1)
} else {
32
};
let next: u8 = if i + n < s.len() as u64 {
flank_byte(s, i + n)
} else {
32
};
delim_flank(ch, prev, next)
}

/// Returns `(st, en)` bounds inside a raw code span after stripping one leading and trailing
/// space/newline when both ends are space/newline and the span contains at least one other byte.
#[inline]
pub(crate) fn code_span_bounds(raw: &[u8]) -> (u64, u64) {
let n: u64 = raw.len() as u64;
if n < 2 {
return (0, n);
}
if (raw[0] == b' ' || raw[0] == b'\n') && (raw[n.wrapping_sub(1) as usize] == b' ' || raw[n.wrapping_sub(1) as usize] == b'\n') {
for i in 0..n {
if raw[i as usize] != b' ' && raw[i as usize] != b'\n' {
return (1, n.wrapping_sub(1));
}
}
}
(0, n)
}

/// Inline single-tag sentinels stored directly in `Delim.opens_head` / `Delim.closes_head` so a
/// delimiter paired once never allocates or appends to `InlScratch.tags`.
pub(crate) const TAG_INLINE_EM: u64 = 0xffff_ffff_ffff_fffc;

pub(crate) const TAG_INLINE_STRONG: u64 = 0xffff_ffff_ffff_fffd;

pub(crate) const TAG_INLINE_DEL: u64 = 0xffff_ffff_ffff_fffe;

#[inline(always)]
pub(crate) fn tag_to_inline(t: Tag) -> u64 {
match t {
Tag::Em => TAG_INLINE_EM,
Tag::Strong => TAG_INLINE_STRONG,
Tag::Del => TAG_INLINE_DEL,
}
}

#[inline(always)]
pub(crate) fn inline_to_tag(v: u64) -> Tag {
if v == TAG_INLINE_STRONG {
Tag::Strong
} else if v == TAG_INLINE_DEL {
Tag::Del
} else {
Tag::Em
}
}

/// Five opener stacks indexed by `(orig_len % 3, can_close)` for O(1) CommonMark §6.2 Rule-of-3
/// matching: `orig_len % 3 == 0` is never blocked, and `(1, 2)` / `(2, 1)` pairs are skipped
/// whenever either side can both open and close.
#[derive(Clone, Debug)]
pub(crate) struct DelimBuckets {
pub(crate) m0: Vec<u64>,
pub(crate) m1o: Vec<u64>,
pub(crate) m1b: Vec<u64>,
pub(crate) m2o: Vec<u64>,
pub(crate) m2b: Vec<u64>,
}

pub(crate) fn delim_buckets_new() -> DelimBuckets {
DelimBuckets { m0: Vec::new(), m1o: Vec::new(), m1b: Vec::new(), m2o: Vec::new(), m2b: Vec::new() }
}

#[inline(always)]
pub(crate) fn clear_if_set(v: &mut Vec<u64>, mask: u64, bit: u64) {
if (mask & bit) != 0 {
v.clear();
}
}

#[inline(always)]
pub(crate) fn buckets_clear(b: &mut DelimBuckets, mask: u64, shift: u64) {
let m: u64 = (mask >> shift) & 31;
if m == 0 {
return;
}
clear_if_set(&mut b.m0, m, 1);
clear_if_set(&mut b.m1o, m, 2);
clear_if_set(&mut b.m1b, m, 4);
clear_if_set(&mut b.m2o, m, 8);
clear_if_set(&mut b.m2b, m, 16);
}

#[inline]
pub(crate) fn buckets_push(b: &mut DelimBuckets, orig: u64, can_close: bool, at: u64, shift: u64) -> u64 {
let rem: u64 = orig % 3;
if rem == 0 {
b.m0.push(at);
1u64.wrapping_shl(shift as u32)
} else if rem == 1 {
if can_close {
b.m1b.push(at);
4u64.wrapping_shl(shift as u32)
} else {
b.m1o.push(at);
2u64.wrapping_shl(shift as u32)
}
} else {
if can_close {
b.m2b.push(at);
16u64.wrapping_shl(shift as u32)
} else {
b.m2o.push(at);
8u64.wrapping_shl(shift as u32)
}
}
}

#[inline(always)]
pub(crate) fn max_stack_top(best: u64, v: &[u64]) -> u64 {
if v.is_empty() {
return best;
}
let top: u64 = v[v.len() - 1];
if best == INL_NONE || top > best {
top
} else {
best
}
}

#[inline]
pub(crate) fn buckets_top(b: &DelimBuckets, orig: u64, can_open: bool, mask: u64, shift: u64) -> u64 {
let m: u64 = mask.wrapping_shr(shift as u32) & 31;
if m == 0 {
return INL_NONE;
}
let rem: u64 = orig % 3;
let mut best: u64 = if (m & 1) != 0 {
max_stack_top(INL_NONE, &b.m0)
} else {
INL_NONE
};
if rem != 2 {
if (m & 4) != 0 {
best = max_stack_top(best, &b.m1b);
}
if (m & 2) != 0 {
best = max_stack_top(best, &b.m1o);
}
} else if !can_open && (m & 2) != 0 {
best = max_stack_top(best, &b.m1o);
}
if rem != 1 {
if (m & 16) != 0 {
best = max_stack_top(best, &b.m2b);
}
if (m & 8) != 0 {
best = max_stack_top(best, &b.m2o);
}
} else if !can_open && (m & 8) != 0 {
best = max_stack_top(best, &b.m2o);
}
best
}

#[inline]
pub(crate) fn trim_kind(v: &mut Vec<u64>, len: u64) -> bool {
let mut keep: u64 = v.len() as u64;
while keep > 0 && v[keep.wrapping_sub(1) as usize] >= len {
keep = keep.wrapping_sub(1);
}
if keep != v.len() as u64 {
v.truncate(keep as usize);
}
keep != 0
}

pub(crate) fn buckets_trim(b: &mut DelimBuckets, len: u64, mask: &mut u64, shift: u64) -> u64 {
let m: u64 = (*mask).wrapping_shr(shift as u32) & 31;
if m == 0 {
return *mask;
}
if (m & 1) != 0 && !trim_kind(&mut b.m0, len) {
*mask = *mask & !1u64.wrapping_shl(shift as u32);
}
if (m & 2) != 0 && !trim_kind(&mut b.m1o, len) {
*mask = *mask & !2u64.wrapping_shl(shift as u32);
}
if (m & 4) != 0 && !trim_kind(&mut b.m1b, len) {
*mask = *mask & !4u64.wrapping_shl(shift as u32);
}
if (m & 8) != 0 && !trim_kind(&mut b.m2o, len) {
*mask = *mask & !8u64.wrapping_shl(shift as u32);
}
if (m & 16) != 0 && !trim_kind(&mut b.m2b, len) {
*mask = *mask & !16u64.wrapping_shl(shift as u32);
}
*mask
}

/// The openers still available to a closer: one global order plus per-character opener stacks,
/// bucketed by Rule-of-3 class for `*` and `_` so every closer lookup is strictly O(1).
/// `nonempty` tracks which of the 12 bucket stacks hold at least one entry.
#[derive(Clone, Debug)]
pub(crate) struct DStack {
pub(crate) all: Vec<u64>,
pub(crate) floors: Vec<u64>,
pub(crate) star: DelimBuckets,
pub(crate) under: DelimBuckets,
pub(crate) single: Vec<u64>,
pub(crate) double: Vec<u64>,
pub(crate) nonempty: u64,
}

pub(crate) fn dstack_new() -> DStack {
DStack { all: Vec::new(), floors: Vec::new(), star: delim_buckets_new(), under: delim_buckets_new(), single: Vec::new(), double: Vec::new(), nonempty: 0 }
}

#[cold]
pub(crate) fn dstack_clear(s: &mut DStack) {
let m: u64 = s.nonempty;
if !s.all.is_empty() {
s.all.clear();
}
if !s.floors.is_empty() {
s.floors.clear();
}
buckets_clear(&mut s.star, m, 0);
buckets_clear(&mut s.under, m, 5);
clear_if_set(&mut s.single, m, 1024);
clear_if_set(&mut s.double, m, 2048);
s.nonempty = 0;
}

#[inline]
pub(crate) fn dstack_push_at(s: &mut DStack, ch: u8, orig: u64, can_close: bool, slot: u64) {
let at: u64 = s.all.len() as u64;
s.all.push(slot);
if ch == 42 {
s.nonempty = s.nonempty | buckets_push(&mut s.star, orig, can_close, at, 0);
} else if ch == b'_' {
s.nonempty = s.nonempty | buckets_push(&mut s.under, orig, can_close, at, 5);
} else if orig == 1 {
s.single.push(at);
s.nonempty = s.nonempty | 1024;
} else {
s.double.push(at);
s.nonempty = s.nonempty | 2048;
}
}

#[inline]
pub(crate) fn dstack_find_opener(s: &DStack, ch: u8, orig: u64, can_open: bool) -> u64 {
let m: u64 = s.nonempty;
if ch == 42 {
buckets_top(&s.star, orig, can_open, m, 0)
} else if ch == b'_' {
buckets_top(&s.under, orig, can_open, m, 5)
} else if orig == 1 {
if (m & 1024) != 0 {
max_stack_top(INL_NONE, &s.single)
} else {
INL_NONE
}
} else {
if (m & 2048) != 0 {
max_stack_top(INL_NONE, &s.double)
} else {
INL_NONE
}
}
}

#[inline(always)]
pub(crate) fn dstack_cut(s: &mut DStack, len: u64) {
if (s.all.len() as u64) <= len {
return;
}
dstack_cut_slow(s, len);
}

pub(crate) fn dstack_cut_slow(s: &mut DStack, len: u64) {
s.all.truncate(len as usize);
if len == 0 {
let m: u64 = s.nonempty;
buckets_clear(&mut s.star, m, 0);
buckets_clear(&mut s.under, m, 5);
clear_if_set(&mut s.single, m, 1024);
clear_if_set(&mut s.double, m, 2048);
s.nonempty = 0;
return;
}
let mut m: u64 = s.nonempty;
m = buckets_trim(&mut s.star, len, &mut m, 0);
m = buckets_trim(&mut s.under, len, &mut m, 5);
if (m & 1024) != 0 && !trim_kind(&mut s.single, len) {
m = m & !1024;
}
if (m & 2048) != 0 && !trim_kind(&mut s.double, len) {
m = m & !2048;
}
s.nonempty = m;
}

pub(crate) fn tr_push_src_pool(tr: &mut TextRun, pool: &mut Vec<u8>, sb: &[u8], st: u64, en: u64) {
match *tr {
TextRun::Src { st: s0, en: e0 } => {
let pst: u64 = pool.len() as u64;
pool.extend_from_slice(&sb[s0 as usize..e0 as usize]);
pool.extend_from_slice(&sb[st as usize..en as usize]);
*tr = TextRun::Pool { st: pst, en: pool.len() as u64 };
},
TextRun::Pool { st: pst, en: _ } => {
pool.extend_from_slice(&sb[st as usize..en as usize]);
*tr = TextRun::Pool { st: pst, en: pool.len() as u64 };
},
TextRun::Empty => {
*tr = TextRun::Src { st, en };
},
}
}

#[inline(always)]
pub(crate) fn tr_push_src(tr: &mut TextRun, pool: &mut Vec<u8>, sb: &[u8], st: u64, en: u64) {
if st >= en {
return;
}
if matches!(*tr, TextRun::Empty) {
*tr = TextRun::Src { st, en };
return;
}
if let TextRun::Src { st: s0, en: e0 } = *tr && e0 == st {
*tr = TextRun::Src { st: s0, en };
return;
}
tr_push_src_pool(tr, pool, sb, st, en);
}

#[inline]
pub(crate) fn tr_push_byte(tr: &mut TextRun, pool: &mut Vec<u8>, sb: &[u8], b: u8) {
let pst: u64 = match *tr {
TextRun::Empty => pool.len() as u64,
TextRun::Src { st: s0, en: e0 } => {
let p: u64 = pool.len() as u64;
pool.extend_from_slice(&sb[s0 as usize..e0 as usize]);
p
},
TextRun::Pool { st: p, en: _ } => p,
};
pool.push(b);
*tr = TextRun::Pool { st: pst, en: pool.len() as u64 };
}

/// Flushes a pending `Src` run into `pool` and returns the offset that run now starts at, so
/// bytes decoded from a character reference can join the same text run.
#[inline]
pub(crate) fn tr_open_pool(tr: &mut TextRun, pool: &mut Vec<u8>, sb: &[u8]) -> u64 {
match *tr {
TextRun::Empty => pool.len() as u64,
TextRun::Src { st, en } => {
let p: u64 = pool.len() as u64;
pool.extend_from_slice(&sb[st as usize..en as usize]);
p
},
TextRun::Pool { st, en: _ } => st,
}
}

/// Only literal spaces in the source can turn a line ending into a hard
/// break. Trimming decoded text instead would eat `&#32;` and `&#9;`.
#[inline]
pub(crate) fn line_break(tr: &mut TextRun, s: &[u8], at: u64) -> BreakKind {
let mut i = at;
while i > 0 && s[(i - 1) as usize] != b'\n' && ascii_whitespace(s[(i - 1) as usize]) {
i -= 1;
}
let n = at - i;
if n > 0 {
match *tr {
TextRun::Empty => {},
TextRun::Src { st, en } => { *tr = TextRun::Src { st, en: en - n }; },
TextRun::Pool { st, en } => { *tr = TextRun::Pool { st, en: en - n }; },
}
}
if n >= 2 && s[(at - 1) as usize] == b' ' && s[(at - 2) as usize] == b' ' {
BreakKind::Hard
} else {
BreakKind::Soft
}
}

pub(crate) fn tr_flush_nonempty(tr: TextRun, toks: &mut Vec<Tok>) {
match tr {
TextRun::Src { st, en } => if en > st {
toks.push(Tok::TextSrc { st, en });
},
TextRun::Pool { st, en } => if en > st {
toks.push(Tok::TextPool { st, en });
},
TextRun::Empty => {},
}
}

#[inline(always)]
pub(crate) fn tr_flush(tr: &mut TextRun, toks: &mut Vec<Tok>) {
if matches!(*tr, TextRun::Empty) {
return;
}
tr_flush_nonempty(*tr, toks);
*tr = TextRun::Empty;
}

/// A refused reference can be used thousands of times without emitting its
/// destination. Pay to classify it just once, when the definition is stored.
pub(crate) fn store_target(s: &[u8], dest: Span, title: Option<Span>, origin: Origin, pool: &mut Vec<u8>) -> Target {
let start = pool.len() as u64;
inl_unescape_into(pool, s, dest.start, dest.end);
let end = pool.len() as u64;
let mut saved: Option<Span> = None;
if let Some(t) = title {
inl_unescape_into(pool, s, t.start, t.end);
saved = Some(Span { start: end, end: pool.len() as u64 });
}
let dv = &pool[start as usize..end as usize];
Target { origin, dest: Span { start, end }, title: saved, safe: safe_url_bytes(dv), url_safe: url_unsafe_at(dv, 0) == dv.len() as u64 }
}

/// Closing `>` of a CommonMark §6.3 `<...>` destination starting at `lt` (`sb[lt] == '<'`) within
/// `sb[lt..lim]`, honoring backslash-escaped ASCII punctuation and rejecting unescaped `<` or `\n`.
#[inline]
pub(crate) fn angle_dest_end(sb: &[u8], lt: u64, lim: u64) -> Option<u64> {
let mut k: u64 = lt.wrapping_add(1);
while k < lim {
let b: u8 = sb[k as usize];
if b == b'\\' {
k = if k.wrapping_add(1) < lim && inl_punct(sb[k.wrapping_add(1) as usize]) {
k.wrapping_add(2)
} else {
k.wrapping_add(1)
};
continue;
}
if b == 62 {
return Some(k);
}
if b == 60 || b == b'\n' {
return None;
}
k = k.wrapping_add(1);
}
None
}

#[inline]
pub(crate) fn find_unesc_title_end(sb: &[u8], from: u64, to: u64, close_ch: u8) -> u64 {
let mut k: u64 = from;
while k < to {
let b: u8 = sb[k as usize];
if b == b'\\' {
k = if k.wrapping_add(1) < to && inl_punct(sb[k.wrapping_add(1) as usize]) {
k.wrapping_add(2)
} else {
k.wrapping_add(1)
};
continue;
}
if close_ch == 41 {
if b == 40 || b == 41 {
return k;
}
} else if b == close_ch {
return k;
}
k = k.wrapping_add(1);
}
to
}

/// A single reverse pass finds the next run of each length. A backslash
/// can consume the first tick of an opener, leaving a shorter run. A closer
/// is always the entire run: backslashes inside code have no special meaning.
#[cold]
pub(crate) fn build_ticks_vec(sb: &[u8]) -> Vec<u64> {
let mut next: Vec<u64> = vec![INL_NONE; sb.len()];
let mut last: OrderedMap<u64, u64> = OrderedMap::new();
let mut i = sb.len() as u64;
while i > 0 {
if sb[(i - 1) as usize] != b'`' {
i -= 1;
continue;
}
let end = i;
while i > 0 && sb[(i - 1) as usize] == b'`' {
i -= 1;
}
let len = end - i;
if let Some(found) = last.get_cloned(&len) {
next[i as usize] = found;
}
if len > 1 && i > 0 && sb[(i - 1) as usize] == b'\\' {
if let Some(found) = last.get_cloned(&(len - 1)) {
next[(i + 1) as usize] = found;
}
}
last.insert(len, i);
}
next
}

#[inline]
pub(crate) fn table_opt_at(table: &[u64], at: u64) -> Option<u64> {
if at >= table.len() as u64 {
return None;
}
let v: u64 = table[at as usize];
if v == INL_NONE {
None
} else {
Some(v)
}
}

/// Looks up the closing backtick run matching `nticks` at `at` inside `sb`. Scans directly until
/// the first unmatched run trips `ticks`, then builds and reuses an O(N) lookup table.
#[inline]
pub(crate) fn lazy_find_tick_in(ticks: &mut LazyVec, sb: &[u8], at: u64, nticks: u64) -> Option<u64> {
match ticks {
LazyVec::Built(table) => table_opt_at(table, at),
LazyVec::Tripped => {
let table: Vec<u64> = build_ticks_vec(sb);
let res: Option<u64> = table_opt_at(&table, at);
*ticks = LazyVec::Built(table);
res
},
LazyVec::Direct => {
let found: Option<u64> = find_tick_run_b(sb, at.wrapping_add(nticks), nticks);
if matches!(found, None) {
*ticks = LazyVec::Tripped;
}
found
},
}
}

#[inline(always)]
pub(crate) fn link_gap(s: &[u8], from: u64) -> u64 {
let mut i = from;
while i < s.len() as u64 && md_is_ascii_space(s[i as usize]) {
i += 1;
}
i
}

/// CommonMark §6.3 permits a parenthesis limit (at least three). Limiting
/// *destination* nesting bounds overlap of failed scans like `[a]([a](`.
/// Bracket and image nesting itself has no limit.
pub(crate) const DEST_PARENS: u64 = 32;

#[inline]
pub(crate) fn bare_dest_end(s: &[u8], from: u64) -> Option<u64> {
let mut i: u64 = from;
let n: u64 = s.len() as u64;
let mut depth: u64 = 0;
if n >= 16 {
let lim16: u64 = n.wrapping_sub(16);
while i <= lim16 {
let v = U8x16::load(s, i as usize);
let m: u64 = (v.le(U8x16::splat(41u8)) | v.eq(U8x16::splat(92u8)) | v.eq(U8x16::splat(127u8))).bitmask() as u64;
if m != 0 {
i = i.wrapping_add(m.trailing_zeros() as u64);
break;
}
i = i.wrapping_add(16);
}
}
while i < n {
let b = s[i as usize];
if b > 41 && b != 92 && b != 127 {
i = i.wrapping_add(1);
continue;
}
if b == b'\\' && i.wrapping_add(1) < n && inl_punct(s[i.wrapping_add(1) as usize]) {
i = i.wrapping_add(2);
continue;
}
if b == b'(' {
if depth == DEST_PARENS {
return None;
}
depth = depth.wrapping_add(1);
} else if b == b')' {
if depth == 0 {
break;
}
depth = depth.wrapping_sub(1);
} else if (b != 0 && b <= b' ') || b == 127 {
break;
}
i = i.wrapping_add(1);
}
if depth == 0 {
Some(i)
} else {
None
}
}

/// Shared by inline destinations and reference definitions. Return both
/// the payload and the cursor after the optional angle brackets.
pub(crate) fn destination(s: &[u8], at: u64) -> Option<(Span, u64)> {
if at >= s.len() as u64 {
return None;
}
if s[at as usize] == b'<' {
let Some(gt) = angle_dest_end(s, at, s.len() as u64) else {
return None;
};
return Some((Span { start: at + 1, end: gt }, gt + 1));
}
let Some(stop) = bare_dest_end(s, at) else {
return None;
};
Some((Span { start: at, end: stop }, stop))
}

pub(crate) fn title_span(s: &[u8], at: u64) -> Option<Span> {
if at >= s.len() as u64 || (s[at as usize] != b'"' && s[at as usize] != b'\'' && s[at as usize] != b'(') {
return None;
}
let closer: u8 = if s[at as usize] == b'(' {
b')'
} else {
s[at as usize]
};
let end = find_unesc_title_end(s, at + 1, s.len() as u64, closer);
if end == s.len() as u64 || s[end as usize] != closer {
return None;
}
Some(Span { start: at + 1, end })
}

/// Parse the destination, optional title, and closing ')' index of an inline target starting at
/// `s[at] == '('` without decoding escapes or entities.
#[inline]
pub(crate) fn inline_target_spans(s: &[u8], at: u64) -> Option<(Span, Option<Span>, u64)> {
let Some(dst) = destination(s, link_gap(s, at + 1)) else {
return None;
};
let (dest, after) = dst;
let mut i = link_gap(s, after);
let mut title: Option<Span> = None;
if i > after && let Some(span) = title_span(s, i) {
title = Some(span);
i = link_gap(s, span.end + 1);
}
if i >= s.len() as u64 || s[i as usize] != b')' {
return None;
}
Some((dest, title, i))
}

/// Only decode a target once the final ')' has committed it. Simple links
/// keep spans into the source; only escapes and entities need the local pool.
pub(crate) fn inline_target(s: &[u8], at: u64, pool: &mut Vec<u8>) -> Option<(Target, u64)> {
let Some(found) = inline_target_spans(s, at) else {
return None;
};
let (dest, title, i) = found;
let target = if rt::bytes::find_byte2(s, dest.start, i, b'\\', b'&') == i {
Target { origin: Origin::Source, dest, title, safe: safe_url_bytes(&s[dest.start as usize..dest.end as usize]), url_safe: false }
} else {
store_target(s, dest, title, Origin::Paragraph, pool)
};
Some((target, i + 1))
}

pub(crate) fn resolve_target(s: &[u8], open: u64, close: u64, sc: &mut InlScratch) -> Option<(Target, u64)> {
if close + 1 < s.len() as u64 && s[(close + 1) as usize] == b'(' {
if let Some(found) = inline_target(s, close + 1, &mut sc.pool) {
return Some(found);
}
}
ref_resolve(&sc.refs, s, open, close)
}

/// Group adjacent openers in one frame. Keep a literal token for each:
/// an unsuccessful close requires no rollback even in a mixed label.
pub(crate) fn push_brackets(sc: &mut InlScratch, s: &[u8], from: u64, prior_link: u64) -> u64 {
let first_b: u8 = s[from as usize];
if first_b == b'[' && (from.wrapping_add(1) >= s.len() as u64 || s[from.wrapping_add(1) as usize] != b'[') {
let token: u64 = sc.toks.len() as u64;
sc.toks.push(Tok::TextSrc { st: from, en: from.wrapping_add(1) });
sc.brackets.push(Bracket { at: from, token, first: token, kind: BracketKind::Link, prior_link });
return from.wrapping_add(1);
}
let kind: BracketKind = if first_b == b'!' {
BracketKind::Image
} else {
BracketKind::Link
};
let step: u64 = if matches!(kind, BracketKind::Image) {
2
} else {
1
};
let mut end: u64 = from.wrapping_add(step);
while end.wrapping_add(step) <= s.len() as u64 && s[end as usize] == first_b && s[end.wrapping_add(step).wrapping_sub(1) as usize] == b'[' {
end = end.wrapping_add(step);
}
let token = sc.toks.len() as u64;
// Allow for label text, the close, and trailing text as well as the openers.
if end > from.wrapping_add(step) {
buf_reserve(&mut sc.toks, (end.wrapping_sub(from) / step).wrapping_add(3));
}
let mut i = from;
while i < end {
sc.toks.push(Tok::TextSrc { st: i, en: i.wrapping_add(step) });
i = i.wrapping_add(step);
}
sc.brackets.push(Bracket { at: end.wrapping_sub(1), token: (sc.toks.len() as u64).wrapping_sub(1), first: token, kind, prior_link });
end
}

/// A completed link deactivates every older link opener in O(1). The
/// document flavor isolates links in an image description from outer links.
/// Arithmetic stays within `0..=s.len` and `sc.brackets.len() >= 1` (guarded by caller).
pub(crate) fn close_bracket(s: &[u8], at: u64, last_link: &mut u64, tr: &mut TextRun, sc: &mut InlScratch) -> Option<u64> {
let top = (sc.brackets.len() as u64).wrapping_sub(1);
let b = sc.brackets[top as usize];
if b.token == b.first {
sc.brackets.truncate(top as usize);
} else {
sc.brackets[top as usize].at = sc.brackets[top as usize].at.wrapping_sub(if matches!(b.kind, BracketKind::Image) {
2
} else {
1
});
sc.brackets[top as usize].token = sc.brackets[top as usize].token.wrapping_sub(1);
}
if matches!(b.kind, BracketKind::Link) && b.at < *last_link {
return None;
}
let n: u64 = s.len() as u64;
if matches!(b.kind, BracketKind::Link) && at.wrapping_add(2) < n && s[at.wrapping_add(1) as usize] == b'(' && s[at.wrapping_add(2) as usize] != b'<' {
let d0: u64 = at.wrapping_add(2);
let mut j: u64 = d0;
let mut usafe: bool = true;
let u_lo = U8x32::from_array(URL_BAD_LOW32);
let u_hi = U8x32::from_array(URL_BAD_HIGH32);
// Stop set mirrors bare_dest_end / link_gap above so titles, escapes, entities, and balanced parens fall back.
while n.wrapping_sub(j) >= 32 {
let v = U8x32::load(s, j as usize);
let stop_m: u64 = (v.le(U8x32::splat(32u8)) | v.eq(U8x32::splat(38u8)) | v.eq(U8x32::splat(40u8)) | v.eq(U8x32::splat(41u8)) | v.eq(U8x32::splat(92u8)) | v.ge(U8x32::splat(127u8))).bitmask() as u64;
let bad_u: u64 = (!plain_nibble_vec32(v, u_lo, u_hi).eq(U8x32::splat(0u8))).bitmask() as u64;
if stop_m != 0 {
let tz: u64 = stop_m.trailing_zeros() as u64;
if (bad_u & rt::u64_::mask_below(tz)) != 0 {
usafe = false;
}
j = j.wrapping_add(tz);
break;
}
if bad_u != 0 {
usafe = false;
}
j = j.wrapping_add(32);
}
while j < n {
let c: u8 = s[j as usize];
if c <= 32 || c == 38 || c == 40 || c == 41 || c == 92 || c >= 127 {
break;
}
if URL_SAFE[c as u64 as usize] == 0 {
usafe = false;
}
j = j.wrapping_add(1);
}
if j < n && s[j as usize] == b')' {
tr_flush(tr, &mut sc.toks);
*last_link = at;
let slot: u64 = sc.links.len() as u64;
let dest = Span { start: d0, end: j };
sc.links.push(Link { kind: BracketKind::Link, target: Target { origin: Origin::Source, dest, title: None, safe: safe_url_bytes(&s[d0 as usize..j as usize]), url_safe: usafe } });
sc.toks[b.token as usize] = Tok::Open(slot);
sc.toks.push(Tok::Close(slot));
return Some(j.wrapping_add(1));
}
}
let Some(found) = resolve_target(s, b.at, at, sc) else {
return None;
};
let (target, end) = found;
tr_flush(tr, &mut sc.toks);
if matches!(b.kind, BracketKind::Link) {
*last_link = at;
} else {
if matches!(sc.flavor, Flavor::Document) {
*last_link = b.prior_link;
}
// An image whose entire label is another image shares its alt
// text. Only the outer target is observable in either renderer.
if b.token.wrapping_add(1) < sc.toks.len() as u64 && let Tok::Open(slot) = sc.toks[b.token.wrapping_add(1) as usize] && matches!(sc.links[slot as usize].kind, BracketKind::Image) && let Tok::Close(last) = sc.toks[(sc.toks.len() as u64).wrapping_sub(1) as usize] && last == slot {
sc.links[slot as usize].target = target;
sc.toks[b.token as usize] = Tok::Open(slot);
sc.toks[b.token.wrapping_add(1) as usize] = Tok::TextSrc { st: 0, en: 0 };
return Some(end);
}
}
let slot = sc.links.len() as u64;
sc.links.push(Link { kind: b.kind, target });
sc.toks[b.token as usize] = Tok::Open(slot);
sc.toks.push(Tok::Close(slot));
Some(end)
}

#[cold]
pub(crate) fn pair_tags_spill_open(delims: &mut Vec<Delim>, tags: &mut Vec<TagNode>, oi: u64, old: u64, tag: Tag) {
let next_idx: u64 = if old >= TAG_INLINE_EM {
let spilled: u64 = tags.len() as u64;
tags.push(TagNode { tag: inline_to_tag(old), next: INL_NONE });
spilled
} else {
old
};
let o_idx: u64 = tags.len() as u64;
tags.push(TagNode { tag, next: next_idx });
delims[oi as usize].opens_head = o_idx;
}

#[cold]
pub(crate) fn pair_tags_spill_close(delims: &mut Vec<Delim>, tags: &mut Vec<TagNode>, slot: u64, old: u64, tag: Tag) {
if old >= TAG_INLINE_EM {
let spilled: u64 = tags.len() as u64;
tags.push(TagNode { tag: inline_to_tag(old), next: spilled + 1 });
tags.push(TagNode { tag, next: INL_NONE });
delims[slot as usize].closes_head = spilled;
delims[slot as usize].closes_tail = spilled + 1;
} else {
let c_idx: u64 = tags.len() as u64;
tags.push(TagNode { tag, next: INL_NONE });
tags[delims[slot as usize].closes_tail as usize].next = c_idx;
delims[slot as usize].closes_tail = c_idx;
}
}

#[inline(always)]
pub(crate) fn pair_tags(delims: &mut Vec<Delim>, tags: &mut Vec<TagNode>, oi: u64, slot: u64, use_n: u64) {
delims[oi as usize].literal = delims[oi as usize].literal.wrapping_sub(use_n);
delims[slot as usize].literal = delims[slot as usize].literal.wrapping_sub(use_n);
let tag: Tag = if delims[slot as usize].ch == b'~' {
Tag::Del
} else if use_n == 2 {
Tag::Strong
} else {
Tag::Em
};
let encoded: u64 = tag_to_inline(tag);
let oh: u64 = delims[oi as usize].opens_head;
if oh == INL_NONE {
delims[oi as usize].opens_head = encoded;
} else {
pair_tags_spill_open(delims, tags, oi, oh, tag);
}
let ch: u64 = delims[slot as usize].closes_head;
if ch == INL_NONE {
delims[slot as usize].closes_head = encoded;
} else {
pair_tags_spill_close(delims, tags, slot, ch, tag);
}
}

#[inline(always)]
pub(crate) fn resolve_one_delim(delims: &mut Vec<Delim>, tags: &mut Vec<TagNode>, st: &mut DStack, slot: u64, floor: u64, pending: &mut u64) {
let dch: u8 = delims[slot as usize].ch;
let dorig: u64 = delims[slot as usize].orig_len;
let dopen: bool = delims[slot as usize].can_open;
let dclose: bool = delims[slot as usize].can_close;
if *pending != INL_NONE {
let oi: u64 = *pending;
*pending = INL_NONE;
if dclose && delims[oi as usize].ch == dch && delims[oi as usize].orig_len == dorig {
pair_tags(delims, tags, oi, slot, dorig);
return;
}
dstack_push_at(st, delims[oi as usize].ch, delims[oi as usize].orig_len, delims[oi as usize].can_close, oi);
}
let min_use: u64 = if dch == b'~' && dorig > 1 {
2
} else {
1
};
if dclose && st.all.len() as u64 > floor {
loop {
let dc: u64 = delims[slot as usize].literal;
if dc < min_use {
break;
}
let found: u64 = dstack_find_opener(st, dch, dorig, dopen);
if found == INL_NONE || found < floor {
break;
}
let oi: u64 = st.all[found as usize];
let oc: u64 = delims[oi as usize].literal;
if oc < min_use {
break;
}
let use_n: u64 = if oc >= 2 && dc >= 2 {
2
} else {
1
};
pair_tags(delims, tags, oi, slot, use_n);
dstack_cut(st, if delims[oi as usize].literal >= min_use {
found.wrapping_add(1)
} else {
found
});
}
}
if dopen && delims[slot as usize].literal >= min_use {
if dorig <= 2 && delims[slot as usize].literal == dorig {
*pending = slot;
} else {
dstack_push_at(st, dch, dorig, dclose, slot);
}
}
}

/// Fast path when no link or image completed in the paragraph: `delims` is already in token order.
pub(crate) fn inl_resolve_delims_flat(delims: &mut Vec<Delim>, tags: &mut Vec<TagNode>, st: &mut DStack) {
if !st.all.is_empty() || !st.floors.is_empty() {
dstack_clear(st);
}
let mut pending: u64 = INL_NONE;
let n: u64 = delims.len() as u64;
let mut slot: u64 = 0;
while slot < n {
resolve_one_delim(delims, tags, st, slot, 0, &mut pending);
slot = slot.wrapping_add(1);
}
}

pub(crate) fn inl_resolve_delims(toks: &[Tok], delims: &mut Vec<Delim>, tags: &mut Vec<TagNode>, st: &mut DStack) {
if !st.all.is_empty() || !st.floors.is_empty() {
dstack_clear(st);
}
let mut pending: u64 = INL_NONE;
let mut floor: u64 = 0;
for i in 0..toks.len() as u64 {
match toks[i as usize] {
Tok::Delim(slot) => resolve_one_delim(delims, tags, st, slot, floor, &mut pending),
Tok::Open(..) => {
if pending != INL_NONE {
let oi: u64 = pending;
pending = INL_NONE;
dstack_push_at(st, delims[oi as usize].ch, delims[oi as usize].orig_len, delims[oi as usize].can_close, oi);
}
st.floors.push(floor);
floor = st.all.len() as u64;
},
Tok::Close(..) => {
if pending != INL_NONE {
let oi: u64 = pending;
pending = INL_NONE;
dstack_push_at(st, delims[oi as usize].ch, delims[oi as usize].orig_len, delims[oi as usize].can_close, oi);
}
if st.all.len() as u64 != floor {
dstack_cut(st, floor);
}
floor = st.floors.pop().ok_or(NotFound {}).unwrap_or(0);
},
_ => {},
}
}
}
