//! `apps/bgrep/prefilter/classes.blood`.
use crate::*;

/// Sound ASCII + wide-byte membership over-approximation for anchored window extraction on huge lines.
#[derive(Clone, Copy, Debug)]
pub struct ByteSet256 {
pub w0: u64,
pub w1: u64,
pub wide: bool,
}

impl ByteSet256 {
pub fn empty() -> ByteSet256 {
ByteSet256 { w0: 0, w1: 0, wide: false }
}
}

impl ByteSet256 {
#[inline]
pub fn allows(self, b: u8) -> bool {
if b < 64 {
((self.w0 >> b as u64) & 1) != 0
} else if b < 128 {
((self.w1 >> (b - 64) as u64) & 1) != 0
} else {
self.wide
}
}
}

pub(crate) fn bs_add_raw(s: &mut ByteSet256, b: u8) {
if b < 64 {
s.w0 = s.w0 | (1u64 << b as u64);
} else if b < 128 {
s.w1 = s.w1 | (1u64 << (b - 64) as u64);
} else {
s.wide = true;
}
}

pub(crate) fn bs_add(s: &mut ByteSet256, b: u8, fold: bool) {
bs_add_raw(s, b);
if fold {
if b >= b'a' && b <= b'z' {
bs_add_raw(s, b - 32);
if b == 115 || b == 107 {
s.wide = true;
}
} else if b >= b'A' && b <= b'Z' {
bs_add_raw(s, b + 32);
if b == 83 || b == 75 {
s.wide = true;
}
}
}
}

pub(crate) fn bs_add_wide_scalar(s: &mut ByteSet256, sc: u32, fold: bool) {
s.wide = true;
if fold {
if sc == 0x017F {
bs_add(s, 115, true);
} else if sc == 0x212A {
bs_add(s, 107, true);
}
}
}

pub(crate) fn bs_add_range(s: &mut ByteSet256, lo: u8, hi: u8, fold: bool) {
if lo > hi {
return;
}
let mut c: u64 = lo as u64;
let end: u64 = hi as u64;
while c <= end {
bs_add(s, c as u8, fold);
c += 1;
}
}

pub(crate) fn bs_union(a: ByteSet256, b: ByteSet256) -> ByteSet256 {
ByteSet256 { w0: a.w0 | b.w0, w1: a.w1 | b.w1, wide: a.wide || b.wide }
}

pub(crate) fn bs_add_word(s: &mut ByteSet256) {
bs_add_range(s, 48, 57, false);
bs_add_range(s, 65, 90, false);
bs_add_range(s, 97, 122, false);
bs_add_raw(s, 95);
s.wide = true;
}

pub(crate) fn bs_add_digit(s: &mut ByteSet256) {
bs_add_range(s, 48, 57, false);
s.wide = true;
}

pub(crate) fn bs_add_space(s: &mut ByteSet256) {
bs_add_raw(s, 9);
bs_add_raw(s, 10);
bs_add_raw(s, 11);
bs_add_raw(s, 12);
bs_add_raw(s, 13);
bs_add_raw(s, 32);
s.wide = true;
}

pub(crate) fn bs_invert(s: ByteSet256) -> ByteSet256 {
ByteSet256 { w0: s.w0 ^ u64::MAX, w1: s.w1 ^ u64::MAX, wide: true }
}

pub(crate) fn parse_class_escape(q: &str, pos: u64, fold: bool, out: &mut ByteSet256) -> Option<(u64, u8, bool)> {
if pos >= q.len() as u64 {
return None;
}
let e: u8 = q.as_bytes()[pos as usize];
if e == b'w' {
bs_add_word(out);
return Some((pos + 1, 0, false));
}
if e == b'd' {
bs_add_digit(out);
return Some((pos + 1, 0, false));
}
if e == b's' {
bs_add_space(out);
return Some((pos + 1, 0, false));
}
if e == b'W' {
let mut t: ByteSet256 = ByteSet256::empty();
bs_add_word(&mut t);
*out = bs_union(*out, bs_invert(t));
return Some((pos + 1, 0, false));
}
if e == b'D' {
let mut t: ByteSet256 = ByteSet256::empty();
bs_add_digit(&mut t);
*out = bs_union(*out, bs_invert(t));
return Some((pos + 1, 0, false));
}
if e == b'S' {
let mut t: ByteSet256 = ByteSet256::empty();
bs_add_space(&mut t);
*out = bs_union(*out, bs_invert(t));
return Some((pos + 1, 0, false));
}
if e == b't' {
bs_add_raw(out, 9);
return Some((pos + 1, 9, true));
}
if e == b'r' {
bs_add_raw(out, 13);
return Some((pos + 1, 13, true));
}
if e == b'n' {
bs_add_raw(out, 10);
return Some((pos + 1, 10, true));
}
if e == b'f' {
bs_add_raw(out, 12);
return Some((pos + 1, 12, true));
}
if e == b'v' {
bs_add_raw(out, 11);
return Some((pos + 1, 11, true));
}
if e == b'0' {
bs_add_raw(out, 0);
return Some((pos + 1, 0, true));
}
if e == b'x' && pos + 2 < q.len() as u64 && q.as_bytes()[(pos + 1) as usize] != b'{' {
let hi: u8 = match rt::enc::hex_nibble(q.as_bytes()[(pos + 1) as usize]) {
Some(v) => v,
None => return None,
};
let lo: u8 = match rt::enc::hex_nibble(q.as_bytes()[(pos + 2) as usize]) {
Some(v) => v,
None => return None,
};
let v: u8 = (hi << 4u8) | lo;
if v < 128 {
bs_add(out, v, fold);
return Some((pos + 3, v, true));
}
out.wide = true;
return Some((pos + 3, 0, false));
}
if e < 128 && !is_word(e) {
bs_add_raw(out, e);
return Some((pos + 1, e, true));
}
None
}

/// Whether `q` starts a character-class set operator (`&&`, `--`, or `~~`) at `at`.
pub(crate) fn is_class_set_op(q: &str, at: u64) -> bool {
if at + 1 >= q.len() as u64 {
return false;
}
let c: u8 = q.as_bytes()[at as usize];
(c == b'&' || c == b'-' || c == b'~') && q.as_bytes()[(at + 1) as usize] == c
}

/// Parses `[...]` starting at index after `[`, returning `(next_pos, set)` or `None` on complex/unknown syntax.
pub(crate) fn parse_bracket_set(q: &str, start: u64, fold: bool) -> Option<(u64, ByteSet256)> {
let mut i: u64 = start;
if i >= q.len() as u64 {
return None;
}
let neg: bool = q.as_bytes()[i as usize] == b'^';
if neg {
i += 1;
}
let body_start: u64 = i;
let mut set: ByteSet256 = ByteSet256::empty();
let mut has_prev: bool = false;
let mut prev_b: u8 = 0;
while i < q.len() as u64 {
let c: u8 = q.as_bytes()[i as usize];
if c == b']' && i > body_start {
if neg {
set = bs_invert(set);
}
return Some((i + 1, set));
}
// Reject nested classes and set ops (`[...]`, `[[:...:]]`, `&&`, `--`, `~~`) conservatively.
if c == b'[' {
return None;
}
if is_class_set_op(q, i) {
return None;
}
if c == b'-' && has_prev && i + 1 < q.len() as u64 && q.as_bytes()[(i + 1) as usize] != b']' {
let mut hi_b: u8 = 0;
let mut hi_ok: bool = false;
if q.as_bytes()[(i + 1) as usize] == b'\\' {
let mut tmp: ByteSet256 = ByteSet256::empty();
match parse_class_escape(q, i + 2, fold, &mut tmp) {
Some((np, b, is_single)) => {
if !is_single {
return None;
}
hi_b = b;
hi_ok = true;
i = np;
},
None => return None,
}
} else {
let nb: u8 = q.as_bytes()[(i + 1) as usize];
// The `--` check above already rejected `--` at `i`, so only `&&` and `~~` can match here.
if nb >= 128 || nb == b'[' || is_class_set_op(q, i + 1) {
return None;
}
hi_b = nb;
hi_ok = true;
i += 2;
}
if !hi_ok || prev_b > hi_b {
return None;
}
bs_add_range(&mut set, prev_b, hi_b, fold);
has_prev = false;
continue;
}
if c == b'\\' {
match parse_class_escape(q, i + 1, fold, &mut set) {
Some((np, b, is_single)) => {
if !is_single && np < q.len() as u64 && q.as_bytes()[np as usize] == b'-' && np + 1 < q.len() as u64 && q.as_bytes()[(np + 1) as usize] != b']' {
return None;
}
i = np;
has_prev = is_single;
prev_b = b;
},
None => return None,
}
continue;
}
if c >= 128 {
let w: u64 = rt::text::scalar_len(c);
if i + w < q.len() as u64 && q.as_bytes()[(i + w) as usize] == b'-' && i + w + 1 < q.len() as u64 && q.as_bytes()[(i + w + 1) as usize] != b']' {
return None;
}
bs_add_wide_scalar(&mut set, rt::text::scalar_at(q, i), fold);
has_prev = false;
i += w;
continue;
}
bs_add(&mut set, c, fold);
has_prev = true;
prev_b = c;
i += 1;
}
None
}

/// Inspects an optional quantifier starting at `pos`, returning `(next_pos, is_optional, is_repeated)`.
/// Consumes only an optional lazy `?` suffix; trailing `+` stays unconsumed because `pkg/regex`
/// `BudgetMode.Runtime` parses it as a stacked repeat rather than a possessive modifier
/// (`pkg/regex/engine/parse_tree.blood`), so [[try_build_anchor_window]] declines it uniformly.
pub(crate) fn scan_quant(q: &str, pos: u64) -> (u64, bool, bool) {
if pos >= q.len() as u64 {
return (pos, false, false);
}
let c: u8 = q.as_bytes()[pos as usize];
if c == b'?' {
let n: u64 = if pos + 1 < q.len() as u64 && q.as_bytes()[(pos + 1) as usize] == b'?' {
pos + 2
} else {
pos + 1
};
return (n, true, false);
}
if c == b'*' {
let n: u64 = if pos + 1 < q.len() as u64 && q.as_bytes()[(pos + 1) as usize] == b'?' {
pos + 2
} else {
pos + 1
};
return (n, true, true);
}
if c == b'+' {
let n: u64 = if pos + 1 < q.len() as u64 && q.as_bytes()[(pos + 1) as usize] == b'?' {
pos + 2
} else {
pos + 1
};
return (n, false, true);
}
if c == b'{' {
let mut k: u64 = pos + 1;
let mut min_v: u64 = 0;
let mut saw_d: bool = false;
while k < q.len() as u64 && q.as_bytes()[k as usize] >= b'0' && q.as_bytes()[k as usize] <= b'9' {
saw_d = true;
if min_v < 1000000 {
min_v = min_v * 10 + (q.as_bytes()[k as usize] - 48) as u64;
}
k += 1;
}
let mut has_comma: bool = false;
if k < q.len() as u64 && q.as_bytes()[k as usize] == b',' {
has_comma = true;
k += 1;
while k < q.len() as u64 && q.as_bytes()[k as usize] >= b'0' && q.as_bytes()[k as usize] <= b'9' {
k += 1;
}
}
if k < q.len() as u64 && q.as_bytes()[k as usize] == b'}' && (saw_d || has_comma) {
let n: u64 = if k + 1 < q.len() as u64 && q.as_bytes()[(k + 1) as usize] == b'?' {
k + 2
} else {
k + 1
};
return (n, min_v == 0, has_comma || min_v > 1);
}
}
(pos, false, false)
}

/// Sound anchored-window plan for speeding up unanchored regex scans on huge single lines
/// (e.g. `[A-Z0-9_]+NEEDLE` on a 10 MiB line): SIMD finds required `lit`, walks backward across
/// `before` bytes and forward across `all` bytes, and runs the exact matcher only on that window.
#[derive(Clone, Debug)]
pub struct AnchorWindow {
pub lit: Vec<u8>,
pub probe: LitScanProbe,
pub before: ByteSet256,
pub all: ByteSet256,
pub fold: bool,
pub lit_has_sk: bool,
}

pub(crate) fn score_lit_run(run: &[u8], fold: bool) -> u64 {
if run.is_empty() {
return 0;
}
let mut best_rarity: u64 = 0;
for i in 0..run.len() as u64 {
let b: u8 = run[i as usize];
let f: u64 = if fold {
freq_fold(b)
} else {
heme_regex::BYTE_FREQ[b as u64 as usize] as u64
};
let r: u64 = if f < 2000 {
2000 - f
} else {
1
};
if r > best_rarity {
best_rarity = r;
}
}
run.len() as u64 * 1000 + best_rarity
}

/// Attempts to build a sound [[AnchorWindow]] from regex pattern `q`, or returns `None` when
/// any construct falls outside the verified subset (top-level `|`, anchors, boundaries, inline
/// flag toggles, stacked quantifiers, `. `, or full-ASCII `all` mask).
pub fn try_build_anchor_window(q: &str, fold: bool) -> Option<AnchorWindow> {
if q.len() < 2 {
return None;
}
let mut all_mask: ByteSet256 = ByteSet256::empty();
let mut depth: u64 = 0;
let mut cur_run: Vec<u8> = Vec::new();
let mut cur_before: ByteSet256 = ByteSet256::empty();
let mut best_lit: Vec<u8> = Vec::new();
let mut best_before: ByteSet256 = ByteSet256::empty();
let mut best_score: u64 = 0;
let mut i: u64 = 0;
while i < q.len() as u64 {
let c: u8 = q.as_bytes()[i as usize];
if c == b'^' || c == b'$' || c == b'.' {
return None;
}
if c == b'|' {
if depth == 0 {
return None;
}
if !cur_run.is_empty() {
let sc: u64 = score_lit_run(&cur_run, fold);
if sc > best_score {
best_score = sc;
std::mem::swap(&mut best_lit, &mut cur_run);
best_before = cur_before;
}
cur_run.clear();
}
i += 1;
continue;
}
if c == b'(' {
if !cur_run.is_empty() {
let sc: u64 = score_lit_run(&cur_run, fold);
if sc > best_score {
best_score = sc;
std::mem::swap(&mut best_lit, &mut cur_run);
best_before = cur_before;
}
cur_run.clear();
}
if i + 1 < q.len() as u64 && q.as_bytes()[(i + 1) as usize] == b'?' {
if i + 2 < q.len() as u64 && q.as_bytes()[(i + 2) as usize] == b':' {
i += 3;
} else if i + 3 < q.len() as u64 && q.as_bytes()[(i + 2) as usize] == b'P' && q.as_bytes()[(i + 3) as usize] == b'<' {
let mut k: u64 = i + 4;
while k < q.len() as u64 && q.as_bytes()[k as usize] != b'>' {
if !is_word(q.as_bytes()[k as usize]) {
return None;
}
k += 1;
}
if k == i + 4 || k >= q.len() as u64 {
return None;
}
i = k + 1;
} else {
return None;
}
} else {
i += 1;
}
depth += 1;
continue;
}
if c == b')' {
if depth == 0 {
return None;
}
depth -= 1;
let (nq, _opt, _rep) = scan_quant(q, i + 1);
i = nq;
continue;
}
if c == b'[' {
if !cur_run.is_empty() {
let sc: u64 = score_lit_run(&cur_run, fold);
if sc > best_score {
best_score = sc;
std::mem::swap(&mut best_lit, &mut cur_run);
best_before = cur_before;
}
cur_run.clear();
}
let Some((np, bset)) = parse_bracket_set(q, i + 1, fold) else {
return None;
};
let (nq, _opt, _rep) = scan_quant(q, np);
all_mask = bs_union(all_mask, bset);
i = nq;
continue;
}
let mut atom_set: ByteSet256 = ByteSet256::empty();
let mut lit_byte: u8 = 0;
let mut is_ascii_lit: bool = false;
let mut atom_end: u64 = i + 1;
if c == b'\\' {
if i + 1 >= q.len() as u64 {
return None;
}
let e: u8 = q.as_bytes()[(i + 1) as usize];
if e == b'b' || e == b'B' || e == b'<' || e == b'>' || e == b'A' || e == b'z' || e == b'p' || e == b'P' {
return None;
}
let Some((np, b, is_single)) = parse_class_escape(q, i + 1, fold, &mut atom_set) else {
return None;
};
atom_end = np;
lit_byte = b;
is_ascii_lit = is_single && b < 128;
} else if c >= 128 {
bs_add_wide_scalar(&mut atom_set, rt::text::scalar_at(q, i), fold);
atom_end = i + rt::text::scalar_len(c);
} else if c == b'?' || c == b'*' || c == b'+' || c == b'{' || c == b'}' || c == b']' {
return None;
} else {
bs_add(&mut atom_set, c, fold);
lit_byte = c;
is_ascii_lit = true;
atom_end = i + 1;
}
let (nq, is_opt, is_rep) = scan_quant(q, atom_end);
let pre_mask: ByteSet256 = all_mask;
all_mask = bs_union(all_mask, atom_set);
if depth == 0 && is_ascii_lit && !is_opt {
if cur_run.is_empty() {
cur_before = pre_mask;
}
cur_run.push(lit_byte);
if is_rep {
let sc: u64 = score_lit_run(&cur_run, fold);
if sc > best_score {
best_score = sc;
std::mem::swap(&mut best_lit, &mut cur_run);
best_before = cur_before;
}
cur_run.clear();
}
} else if !cur_run.is_empty() {
let sc: u64 = score_lit_run(&cur_run, fold);
if sc > best_score {
best_score = sc;
std::mem::swap(&mut best_lit, &mut cur_run);
best_before = cur_before;
}
cur_run.clear();
}
i = nq;
}
if depth != 0 {
return None;
}
if !cur_run.is_empty() {
let sc: u64 = score_lit_run(&cur_run, fold);
if sc > best_score {
best_score = sc;
best_lit = std::mem::take(&mut cur_run);
best_before = cur_before;
}
}
if best_lit.is_empty() {
return None;
}
if best_lit.len() == 1 {
let b: u8 = best_lit[0];
let f: u64 = if fold {
freq_fold(b)
} else {
heme_regex::BYTE_FREQ[b as u64 as usize] as u64
};
if f >= 50 {
return None;
}
}
// Skip when every ASCII byte is allowed (backward/forward walk could never stop on ASCII).
if all_mask.w0 == u64::MAX && all_mask.w1 == u64::MAX {
return None;
}
let (ws, wk) = needle_sk_flags(&best_lit);
let pat_sk: bool = ws || wk || data_has_ascii_fold_twin(q.as_bytes()) || all_mask.allows(115) || all_mask.allows(83) || all_mask.allows(107) || all_mask.allows(75);
let probe: LitScanProbe = make_lit_probe(&best_lit, fold);
Some(AnchorWindow { lit: best_lit, probe, before: best_before, all: all_mask, fold, lit_has_sk: pat_sk })
}

/// Required ASCII byte pair separated by exactly `dots` (`1..=8`) non-newline Unicode scalars
/// (`b1 .^dots b2`), extracted only from patterns with no top-level `|`, inline flags, or escapes.
#[derive(Clone, Copy, Debug)]
pub struct DotPair {
pub b1: u8,
pub m1: u8,
pub b2: u8,
pub m2: u8,
pub dots: u64,
pub anchor_second: bool,
pub b1_sk: bool,
pub b2_sk: bool,
pub whole: bool,
}

/// Extracts the rarest sound [[DotPair]] from Unicode regex `q` (allowing at most one `s`/`k`
/// side under `fold` by anchoring on the non-`s`/`k` byte and checking `ſ`/`K` twins when draining).
/// Returns `None` whenever any atom could be optional or mode flags might change dot/case semantics.
pub fn try_build_dot_pair(q: &str, fold: bool) -> Option<DotPair> {
let n: u64 = q.len() as u64;
if n < 3 {
return None;
}
let mut depth: u64 = 0;
let mut in_class: bool = false;
let mut state: u8 = 0;
let mut cur_b1: u8 = 0;
let mut cur_dots: u64 = 0;
let mut has_cand: bool = false;
let mut best_b1: u8 = 0;
let mut best_b2: u8 = 0;
let mut best_dots: u64 = 0;
let mut best_score: u64 = u64::MAX;
let mut i: u64 = 0;
while i < n {
let c: u8 = q.as_bytes()[i as usize];
if in_class {
if c == 92 || c == b'[' {
return None;
}
if c == b']' {
in_class = false;
}
i += 1;
continue;
}
if c == 92 {
return None;
}
if c == b'(' {
if i + 1 < n && q.as_bytes()[(i + 1) as usize] == b'?' {
return None;
}
depth += 1;
state = 0;
i += 1;
continue;
}
if c == b')' {
if depth == 0 {
return None;
}
depth -= 1;
state = 0;
i += 1;
continue;
}
if c == b'[' {
in_class = true;
state = 0;
i += 1;
if i < n && q.as_bytes()[i as usize] == b'^' {
i += 1;
}
if i < n && q.as_bytes()[i as usize] == b']' {
i += 1;
}
continue;
}
if c == b'|' {
if depth == 0 {
return None;
}
state = 0;
i += 1;
continue;
}
if depth > 0 {
i += 1;
continue;
}
if c == b'^' || c == b'$' || c == b'?' || c == b'*' || c == b'+' || c == b'{' || c == b'}' {
state = 0;
i += 1;
continue;
}
let nxt: u8 = if i + 1 < n {
q.as_bytes()[(i + 1) as usize]
} else {
0
};
let mut qi: u64 = i + 1;
while qi < n && q.as_bytes()[qi as usize] == b'+' {
qi += 1;
if qi < n && q.as_bytes()[qi as usize] == b'?' {
qi += 1;
}
}
let tail_q: u8 = if qi < n {
q.as_bytes()[qi as usize]
} else {
0
};
let is_opt_or_brace: bool = tail_q == b'?' || tail_q == b'*' || tail_q == b'{';
if c == b'.' {
if (state == 1 || state == 2) && !is_opt_or_brace && nxt != b'+' {
let nd: u64 = if state == 1 {
1
} else {
cur_dots + 1
};
if nd <= 8 {
cur_dots = nd;
state = 2;
} else {
state = 0;
}
} else {
state = 0;
}
i += 1;
continue;
}
let ok_ascii: bool = c < 128 && c != NL;
if ok_ascii && !is_opt_or_brace {
let c_sk: bool = fold && is_uni_fold_ascii(c);
let b1_sk_cur: bool = fold && is_uni_fold_ascii(cur_b1);
if state == 2 && !(b1_sk_cur && c_sk) {
let f1: u64 = if fold {
freq_fold(cur_b1)
} else {
heme_regex::BYTE_FREQ[cur_b1 as u64 as usize] as u64
};
let f2: u64 = if fold {
freq_fold(c)
} else {
heme_regex::BYTE_FREQ[c as u64 as usize] as u64
};
let sc: u64 = f1 * f2;
if !has_cand || sc < best_score {
has_cand = true;
best_b1 = cur_b1;
best_b2 = c;
best_dots = cur_dots;
best_score = sc;
}
}
cur_b1 = c;
cur_dots = 0;
state = 1;
} else {
state = 0;
}
i += 1;
}
if depth != 0 || in_class || !has_cand {
return None;
}
let lo1: u8 = if fold {
best_b1.to_ascii_lowercase()
} else {
best_b1
};
let lo2: u8 = if fold {
best_b2.to_ascii_lowercase()
} else {
best_b2
};
let m1: u8 = if fold {
fold_mask(lo1)
} else {
0
};
let m2: u8 = if fold {
fold_mask(lo2)
} else {
0
};
let b1_sk: bool = fold && is_uni_fold_ascii(best_b1);
let b2_sk: bool = fold && is_uni_fold_ascii(best_b2);
let f1: u64 = if fold {
freq_fold(best_b1)
} else {
heme_regex::BYTE_FREQ[best_b1 as u64 as usize] as u64
};
let f2: u64 = if fold {
freq_fold(best_b2)
} else {
heme_regex::BYTE_FREQ[best_b2 as u64 as usize] as u64
};
// Always anchor on the byte without a non-ASCII Unicode fold twin when one exists.
let anchor_second: bool = if b1_sk {
true
} else if b2_sk {
false
} else {
f2 <= f1
};
let whole: bool = n == best_dots + 2 && best_b1 != 0 && best_b2 != 0 && best_b1 != 13 && best_b2 != 13;
Some(DotPair { b1: lo1, m1, b2: lo2, m2, dots: best_dots, anchor_second, b1_sk, b2_sk, whole })
}

/// Whole-pattern `b1 <class>+ b2` or `b1 <class>* b2` descriptor over a pure-ASCII byte class
/// (`!cls.wide`, excluding `\0`, `\n`, and `\r`). Anchors on the rarer side (preferring a side
/// without a non-ASCII Unicode fold twin when `fold` is active).
#[derive(Clone, Copy, Debug)]
pub struct ClassPair {
pub b1: u8,
pub m1: u8,
pub b2: u8,
pub m2: u8,
pub min_rep: u8,
pub cls_lo: u8,
pub cls_span: u8,
pub has_range: bool,
pub anchor_second: bool,
pub b1_sk: bool,
pub b2_sk: bool,
pub whole: bool,
pub cls: ByteSet256,
}

#[inline(always)]
pub(crate) fn is_plain_ascii_regex_byte(c: u8) -> bool {
if c >= 128 || c == 0 || c == NL || c == 13 {
return false;
}
c != 92 && c != b'.' && c != b'+' && c != b'*' && c != b'?' && c != b'(' && c != b')' && c != b'|' && c != b'[' && c != b']' && c != b'{' && c != b'}' && c != b'^' && c != b'$'
}

/// Returns `(true, lo, hi - lo)` when non-empty ASCII `set` is one contiguous byte range `[lo..=hi]`.
pub(crate) fn byteset_contiguous_range(set: ByteSet256) -> (bool, u8, u8) {
if set.wide {
return (false, 0, 0);
}
let w0: u64 = set.w0;
let w1: u64 = set.w1;
if w0 == 0 && w1 == 0 {
return (false, 0, 0);
}
let lo: u64 = if w0 != 0 {
w0.trailing_zeros() as u64
} else {
64 + w1.trailing_zeros() as u64
};
let hi: u64 = if w1 != 0 {
127 - w1.leading_zeros() as u64
} else {
63 - w0.leading_zeros() as u64
};
let cnt: u64 = w0.count_ones() as u64 + w1.count_ones() as u64;
if hi >= lo && cnt == hi - lo + 1 {
(true, lo as u8, (hi - lo) as u8)
} else {
(false, 0, 0)
}
}

/// Extracts an exact whole-pattern [[ClassPair]] for `b1 [...] + b2` or `b1 [...] * b2` (optional
/// lazy `?` modifier on the class quantifier) when the bracket class is pure ASCII and
/// excludes `\0`, `\n`, and `\r`. Returns `None` on any other pattern shape.
pub fn try_build_class_pair(q: &str, fold: bool) -> Option<ClassPair> {
let n: u64 = q.len() as u64;
if n < 6 {
return None;
}
let c1: u8 = q.as_bytes()[0];
if !is_plain_ascii_regex_byte(c1) || q.as_bytes()[1] != b'[' {
return None;
}
let (after_cls, cls) = parse_bracket_set(q, 2, fold)?;
if cls.wide || (cls.w0 == 0 && cls.w1 == 0) || cls.allows(0) || cls.allows(NL) || cls.allows(13) {
return None;
}
if after_cls >= n {
return None;
}
let qc: u8 = q.as_bytes()[after_cls as usize];
let min_rep: u8 = if qc == b'+' {
1
} else if qc == b'*' {
0
} else {
return None;
};
let mut pos: u64 = after_cls + 1;
if pos < n && q.as_bytes()[pos as usize] == b'?' {
pos += 1;
}
if pos >= n || pos + 1 != n {
return None;
}
let c2: u8 = q.as_bytes()[pos as usize];
if !is_plain_ascii_regex_byte(c2) {
return None;
}
let b1_sk: bool = fold && is_uni_fold_ascii(c1);
let b2_sk: bool = fold && is_uni_fold_ascii(c2);
if b1_sk && b2_sk {
return None;
}
let lo1: u8 = if fold {
c1.to_ascii_lowercase()
} else {
c1
};
let lo2: u8 = if fold {
c2.to_ascii_lowercase()
} else {
c2
};
let m1: u8 = if fold {
fold_mask(lo1)
} else {
0
};
let m2: u8 = if fold {
fold_mask(lo2)
} else {
0
};
let f1: u64 = if fold {
freq_fold(c1)
} else {
heme_regex::BYTE_FREQ[c1 as u64 as usize] as u64
};
let f2: u64 = if fold {
freq_fold(c2)
} else {
heme_regex::BYTE_FREQ[c2 as u64 as usize] as u64
};
let anchor_second: bool = if b1_sk {
true
} else if b2_sk {
false
} else {
f2 <= f1
};
let (has_range, cls_lo, cls_span) = byteset_contiguous_range(cls);
Some(ClassPair { b1: lo1, m1, b2: lo2, m2, min_rep, cls_lo, cls_span, has_range, anchor_second, b1_sk, b2_sk, whole: true, cls })
}
