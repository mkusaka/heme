//! `pkg/walk/glob/match.blood`.
use crate::*;

/// Brace-aware flat matcher where `'/'` is an ordinary literal byte, `*`, `?`, and `[...]` may
/// match `'/'`, and `**` collapses to `*`.
pub(crate) fn glob_at_flat(pat: &str, pi: u64, text: &[u8], ti: u64, case_mode: CaseMode) -> bool {
let pn: u64 = pat.len() as u64;
let tn: u64 = text.len() as u64;
if pi > pn || ti > tn {
return false;
}
if !has_byte_from(pat.as_bytes(), pi, b'{') {
return leaf_seg_fast_impl(pat.as_bytes(), pi, pn, text, ti, tn, case_mode, true);
}
if let Some(value) = try_ext_brace_match(pat, pi, text, ti, case_mode, true) {
return value;
}
let variants: Vec<Str> = expand_braces(&Str::from(&pat[pi as usize..pn as usize]));
for v in variants.iter() {
if leaf_seg_fast_impl(v.as_bytes(), 0, v.len() as u64, text, ti, tn, case_mode, true) {
return true;
}
}
false
}

/// Scans `pat[pi..]` once, returning bit 1 if `'{'` is present and bit 2 if `'/'` is present.
#[inline]
pub(crate) fn scan_brace_slash(pat: &str, pi: u64) -> u8 {
let mut flags: u8 = 0;
let mut i: u64 = pi;
let n: u64 = pat.len() as u64;
while i < n {
let b: u8 = pat.as_bytes()[i as usize];
if b == b'{' {
return flags | 1;
}
if b == b'/' {
flags = flags | 2;
}
i = i.wrapping_add(1);
}
flags
}

pub(crate) fn glob_at_impl(pat: &str, pi: u64, text: &[u8], ti: u64, case_mode: CaseMode, text_is_leaf: bool) -> bool {
glob_at_impl_cached(pat, pi, text, ti, case_mode, text_is_leaf, "", &[])
}

#[inline]
pub(crate) fn glob_at_impl_cached(pat: &str, pi: u64, text: &[u8], ti: u64, case_mode: CaseMode, text_is_leaf: bool, cache_pat: &str, cache_variants: &[Str]) -> bool {
let pn: u64 = pat.len() as u64;
let tn: u64 = text.len() as u64;
let fold: bool = matches!(case_mode, CaseMode::Insensitive);
if !fold && pi < pn {
let fb: u8 = pat.as_bytes()[pi as usize];
if fb != 42 && fb != 63 && fb != 91 && fb != 92 && fb != 47 && fb != 123 {
if ti >= tn || text[ti as usize] != fb {
return false;
}
}
let lb: u8 = pat.as_bytes()[pn.wrapping_sub(1) as usize];
if lb != 42 && lb != 63 && lb != 93 && lb != 92 && lb != 47 && lb != 125 {
if ti >= tn || text[tn.wrapping_sub(1) as usize] != lb {
return false;
}
}
}
if text_is_leaf && !fold {
if pn >= pi.wrapping_add(4) && pat.as_bytes()[pi as usize] == 42 && pat.as_bytes()[pn.wrapping_sub(1) as usize] == b'}' {
match try_ext_brace_match(pat, pi, text, ti, CaseMode::Sensitive, true) {
Some(value) => return value,
None => {},
}
}
if pi < pn && pat.as_bytes()[pi as usize] == 42 {
let mut s: u64 = pi.wrapping_add(1);
while s < pn && pat.as_bytes()[s as usize] == 42 {
s = s.wrapping_add(1);
}
if s >= pn {
return true;
}
let mut pi2: u64 = pn;
let mut ti2: u64 = tn;
let mut fell_back: bool = false;
while pi2 > s {
let pb: u8 = pat.as_bytes()[pi2.wrapping_sub(1) as usize];
if pb == 42 || pb == 63 || pb == 91 || pb == 92 || pb == 93 || pb == 47 || pb == 123 || pb == 125 {
fell_back = true;
break;
}
if ti2 <= ti || text[ti2.wrapping_sub(1) as usize] != pb {
return false;
}
pi2 = pi2.wrapping_sub(1);
ti2 = ti2.wrapping_sub(1);
}
if !fell_back {
return true;
}
}
let bs: u8 = scan_brace_slash(pat, pi);
if (bs & 1) == 0 {
if (bs & 2) == 0 {
return leaf_seg_fast(pat.as_bytes(), pi, pn, text, ti, tn, CaseMode::Sensitive);
}
return glob_at_plain(pat.as_bytes(), pi, text, ti, CaseMode::Sensitive, GlobstarMode::Double);
}
} else if !has_byte_from(pat.as_bytes(), pi, 123) {
return glob_at_plain(pat.as_bytes(), pi, text, ti, case_mode, GlobstarMode::Double);
} else {
match try_ext_brace_match(pat, pi, text, ti, case_mode, text_is_leaf) {
Some(value) => return value,
None => {},
}
}
if pi == 0 && !cache_variants.is_empty() && cache_pat == pat {
return glob_at_brace_variants(cache_variants, text, ti, case_mode);
}
glob_at_braces_slow(pat, pi, text, ti, case_mode)
}

pub(crate) fn glob_at_brace_variants(variants: &[Str], text: &[u8], ti: u64, case_mode: CaseMode) -> bool {
for i in 0..variants.len() as u64 {
if glob_at_plain(variants[i as usize].as_bytes(), 0, text, ti, case_mode, GlobstarMode::Double) {
return true;
}
}
false
}

pub(crate) fn glob_at_braces_slow(pat: &str, pi: u64, text: &[u8], ti: u64, case_mode: CaseMode) -> bool {
let sub: Str = Str::from(&pat[pi as usize..pat.len()]);
let variants: Vec<Str> = expand_braces(&sub);
glob_at_brace_variants(&variants, text, ti, case_mode)
}

/// Matches a brace pattern containing `'/'` against `rel` (with leaf starting at `leaf`),
/// stripping trailing `'/'` (`dir_only`), leading `'/'`, and computing `anchored` per variant.
/// Uses `g`'s parse-time variant cache only while `g.brace_variants.len() > 0 && g.brace_pattern == g.pattern`;
/// otherwise expands `pat` (field-wise `Glob` literals constructed outside this package, or after an
/// in-place `pattern` mutation).
pub(crate) fn glob_match_braces(g: &Glob, pat: &str, outer_dir_only: bool, rel: &[u8], leaf: u64, kind: EntryKind, case_mode: CaseMode) -> bool {
if !g.brace_variants.is_empty() && g.brace_pattern == g.pattern {
return glob_match_braces_variants(&g.brace_variants, outer_dir_only, rel, leaf, kind, case_mode);
}
let expanded: Vec<Str> = expand_braces(pat);
glob_match_braces_variants(&expanded, outer_dir_only, rel, leaf, kind, case_mode)
}

pub(crate) fn glob_match_braces_variants(variants: &[Str], outer_dir_only: bool, rel: &[u8], leaf: u64, kind: EntryKind, case_mode: CaseMode) -> bool {
for i in 0..variants.len() as u64 {
let v = &variants[i as usize];
let mut lo: u64 = 0;
let mut hi: u64 = v.len() as u64;
let mut dir_only: bool = outer_dir_only;
if !outer_dir_only && hi > lo && v.as_bytes()[hi.wrapping_sub(1) as usize] == b'/' {
dir_only = true;
hi = hi.wrapping_sub(1);
}
if dir_only && !matches!(kind, EntryKind::Dir) {
continue;
}
let lead: bool = hi > lo && v.as_bytes()[lo as usize] == b'/';
if lead {
lo = lo.wrapping_add(1);
}
if hi <= lo || trailing_bs_odd(v.as_bytes(), lo, hi) {
continue;
}
let anchored: bool = lead || has_byte_range(v.as_bytes(), lo, hi, 47);
let start: u64 = if anchored {
0
} else {
leaf
};
if glob_at_plain((&v[lo as usize..hi as usize]).as_bytes(), 0, rel, start, case_mode, GlobstarMode::Double) {
return true;
}
}
false
}

/// Fast single-segment matcher: checks literal trailing bytes in a single backward loop
/// (resolving `*suffix` with zero pre-scan) and literal leading bytes before falling back to
/// `seg_match`. Under `CaseMode.Insensitive` the literal scan is meaningless, so it goes straight to the
/// class-aware matcher, which folds literals and widens ranges without touching the pattern.
#[inline]
pub(crate) fn leaf_seg_fast(pat: &[u8], ps: u64, pe: u64, text: &[u8], ts: u64, te: u64, case_mode: CaseMode) -> bool {
leaf_seg_fast_impl(pat, ps, pe, text, ts, te, case_mode, false)
}

pub(crate) fn leaf_seg_fast_impl(pat: &[u8], ps: u64, pe: u64, text: &[u8], ts: u64, te: u64, case_mode: CaseMode, allow_slash: bool) -> bool {
if matches!(case_mode, CaseMode::Insensitive) {
return seg_match_impl(pat, ps, pe, text, ts, te, CaseMode::Insensitive, allow_slash);
}
let plen: u64 = pe.wrapping_sub(ps);
let tlen: u64 = te.wrapping_sub(ts);
if plen == 0 {
return tlen == 0;
}
let first: u8 = pat[ps as usize];
if first == 42 {
let mut s: u64 = ps.wrapping_add(1);
while s < pe && pat[s as usize] == 42 {
s = s.wrapping_add(1);
}
if s >= pe {
return true;
}
let mut pi2: u64 = pe;
let mut ti2: u64 = te;
while pi2 > s {
let pb: u8 = pat[pi2.wrapping_sub(1) as usize];
if pb == 92 {
return seg_match_impl(pat, ps, pe, text, ts, te, CaseMode::Sensitive, allow_slash);
}
if pb == 42 || pb == 63 || pb == 91 || pb == 93 {
return seg_match_impl(pat, ps, pi2, text, ts, ti2, CaseMode::Sensitive, allow_slash);
}
if ti2 <= ts || text[ti2.wrapping_sub(1) as usize] != pb {
return false;
}
pi2 = pi2.wrapping_sub(1);
ti2 = ti2.wrapping_sub(1);
}
return true;
}
if first != 63 && first != 91 && first != 92 {
if tlen == 0 || text[ts as usize] != first {
return false;
}
}
let last: u8 = pat[pe.wrapping_sub(1) as usize];
if last != 42 && last != 63 && last != 93 && last != 92 {
if tlen == 0 || text[te.wrapping_sub(1) as usize] != last {
return false;
}
}
seg_match_impl(pat, ps, pe, text, ts, te, CaseMode::Sensitive, allow_slash)
}

/// Strips zero or more leading `**/` segments from `pat`, returning the starting byte offset.
#[inline]
pub(crate) fn strip_globstar_prefix(pat: &str) -> u64 {
let mut off: u64 = 0;
while off.wrapping_add(3) <= pat.len() as u64 && pat.as_bytes()[off as usize] == 42 && pat.as_bytes()[off.wrapping_add(1) as usize] == 42 && pat.as_bytes()[off.wrapping_add(2) as usize] == b'/' {
off = off.wrapping_add(3);
}
off
}

/// Whether `pat[ps..pe]` is a whole-segment globstar under `mode`.
#[inline]
pub(crate) fn is_globstar_seg(pat: &[u8], ps: u64, pe: u64, mode: GlobstarMode) -> bool {
let len = pe.wrapping_sub(ps);
if len < 2 || pat[ps as usize] != b'*' || pat[ps.wrapping_add(1) as usize] != b'*' {
return false;
}
if len == 2 {
return true;
}
if matches!(mode, GlobstarMode::Double) {
return false;
}
for i in ps.wrapping_add(2)..pe {
if pat[i as usize] != b'*' {
return false;
}
}
true
}

/// Brace-free path matcher shared by `glob_at`, `glob_at_plain_bytes`, and pre-expanded `Ignore`
/// rules. Matching walks path segments: one `*` never crosses a slash, and a globstar segment
/// (`**`, or any run of two or more `'*'` under `.MultiStar`) absorbs zero or more whole segments
/// (or one or more when immediately followed by an escaped `\/` under `.MultiStar`), so `**/x`
/// matches `x` at the root and `a/**/b` matches `a/b`.
pub(crate) fn glob_at_plain(pat: &[u8], pi: u64, text: &[u8], ti: u64, case_mode: CaseMode, globstar_mode: GlobstarMode) -> bool {
let fold: bool = matches!(case_mode, CaseMode::Insensitive);
let mut ps: u64 = pi;
let mut ts: u64 = ti;
let pn: u64 = pat.len() as u64;
let tn: u64 = text.len() as u64;
if !fold && ps < pn {
let fb: u8 = pat[ps as usize];
if fb != 42 && fb != 63 && fb != 91 && fb != 92 && fb != 47 {
if ts >= tn || text[ts as usize] != fb {
return false;
}
}
let lb: u8 = pat[pn.wrapping_sub(1) as usize];
if lb != 42 && lb != 63 && lb != 93 && lb != 92 && lb != 47 {
if ts >= tn || text[tn.wrapping_sub(1) as usize] != lb {
return false;
}
}
}
if ps.wrapping_add(3) <= pn && pat[ps as usize] == 42 && pat[ps.wrapping_add(1) as usize] == 42 && pat[ps.wrapping_add(2) as usize] == 47 {
let mut gs: u64 = ps.wrapping_add(3);
while gs.wrapping_add(3) <= pn && pat[gs as usize] == 42 && pat[gs.wrapping_add(1) as usize] == 42 && pat[gs.wrapping_add(2) as usize] == 47 {
gs = gs.wrapping_add(3);
}
if !has_byte_range(pat, gs, pn, 47) {
let leaf: u64 = leaf_start_bytes(text, ts);
if !fold {
return leaf_seg_fast(pat, gs, pn, text, leaf, tn, CaseMode::Sensitive);
}
return seg_match(pat, gs, pn, text, leaf, tn, CaseMode::Insensitive);
}
if pn >= gs.wrapping_add(4) && pat[pn.wrapping_sub(3) as usize] == 47 && pat[pn.wrapping_sub(2) as usize] == 42 && pat[pn.wrapping_sub(1) as usize] == 42 && pat[gs as usize] != 47 && pat[pn.wrapping_sub(4) as usize] != 47 && is_path_lit_range(pat, gs, pn.wrapping_sub(3)) {
let leaf: u64 = leaf_start_bytes(text, ts);
return leaf > ts && has_seg_seq_in(PathFlavor::Posix, text, ts, leaf.wrapping_sub(1), pat, gs, pn.wrapping_sub(3).wrapping_sub(gs), pat[pn.wrapping_sub(4) as usize], case_mode);
}
}
let mut star_pat: u64 = pn.wrapping_add(1);
let mut star_text: u64 = 0;
loop {
let pe: u64 = pat_seg_end(pat, ps);
let te: u64 = seg_end_bytes(text, ts);
let seg_pe: u64 = if pe < pn && trailing_bs_odd(pat, ps, pe) {
pe.wrapping_sub(1)
} else {
pe
};
let escaped_sep = seg_pe < pe;
let gs_end = if matches!(globstar_mode, GlobstarMode::MultiStar) {
seg_pe
} else {
pe
};
let globstar = is_globstar_seg(pat, ps, gs_end, globstar_mode);
if ps >= pn {
if ts >= tn {
return true;
}
} else if globstar {
if pe >= pn {
return true;
}
if escaped_sep {
if te < tn {
star_pat = pe.wrapping_add(1);
star_text = te.wrapping_add(1);
ps = star_pat;
ts = star_text;
continue;
}
} else {
star_pat = pe.wrapping_add(1);
star_text = ts;
ps = star_pat;
continue;
}
} else if (pe >= pn) == (te >= tn) && (if !fold {
leaf_seg_fast(pat, ps, seg_pe, text, ts, te, CaseMode::Sensitive)
} else {
seg_match(pat, ps, seg_pe, text, ts, te, CaseMode::Insensitive)
}) {
if pe >= pn && te >= tn {
return true;
}
if pe < pn && te < tn {
ps = pe.wrapping_add(1);
ts = te.wrapping_add(1);
continue;
}
}
if star_pat > pn {
return false;
}
let se: u64 = seg_end_bytes(text, star_text);
if se >= tn {
return false;
}
star_text = se.wrapping_add(1);
ps = star_pat;
ts = star_text;
}
}

/// Whether anchored ancestor rule `pat` matches `"$prefix/$rel"` over raw OS byte slices.
/// One-shot wrapper around [[match_ancestor_anchored_into]] for callers without a reusable
/// buffer. `CaseMode.Insensitive` mirrors `--ignore-file-case-insensitive`: the prefix, the
/// joined path and every literal fold ASCII case, while the pattern keeps its exact bytes (classes
/// and ranges included).
pub(crate) fn match_ancestor_anchored(pat: &[u8], prefix: &[u8], rel: &[u8], case_mode: CaseMode) -> bool {
let mut joined: Bytes = Bytes::new();
match_ancestor_anchored_into(pat, prefix, rel, case_mode, &mut joined)
}

/// `match_ancestor_anchored` rejecting non-matching first segments before writing the joined
/// `"$prefix/$rel"` bytes into caller-owned `joined`, which keeps its capacity across calls so
/// rule scans allocate at most once.
pub(crate) fn match_ancestor_anchored_into(pat: &[u8], prefix: &[u8], rel: &[u8], case_mode: CaseMode, joined: &mut Bytes) -> bool {
let pe: u64 = pat_seg_end(pat, 0);
let is_gs: bool = pe == 2 && pat[0] == 42 && pat[1] == 42;
if !is_gs {
if pe >= pat.len() as u64 {
return false;
}
let seg_pe: u64 = if trailing_bs_odd(pat, 0, pe) {
pe.wrapping_sub(1)
} else {
pe
};
let pre_end: u64 = seg_end_bytes(prefix, 0);
if !leaf_seg_fast(pat, 0, seg_pe, prefix, 0, pre_end, case_mode) {
return false;
}
}
let need: u64 = (prefix.len() as u64).wrapping_add(1).wrapping_add(rel.len() as u64);
joined.clear();
if (joined.capacity() as u64) < need {
let cap: u64 = if need > 256 {
need
} else {
256
};
bytes_reserve(joined, cap);
}
rt::push_bytes(joined, prefix);
rt::push_byte(joined, 47);
rt::push_bytes(joined, rel);
glob_at_plain(pat, 0, joined, 0, case_mode, GlobstarMode::Double)
}

/// Expands balanced unescaped `{a,b,c}` brace groups (including nested groups, skipping `\`
/// escapes and `[...]` classes), capping output at `MAX_BRACE_VARIANTS` variants and
/// `MAX_BRACE_BYTES` total bytes. Empty
/// alternatives inside `{...}` are omitted to match `ripgrep`/`globset`; `{}` and unclosed `{`
/// stay literal.
pub(crate) fn expand_braces(pat: &str) -> Vec<Str> {
if !has_byte_from(pat.as_bytes(), 0, 123) {
return vec![rt::owned(&pat)];
}
let mut cur: Vec<Str> = vec![rt::owned(&pat)];
let mut cur_bytes: u64 = pat.len() as u64;
let mut pass: u64 = 0;
while pass < MAX_BRACE_PASSES {
pass = pass + 1;
let mut next: Vec<Str> = Vec::new();
let mut next_bytes: u64 = 0;
let mut left_bytes: u64 = cur_bytes;
let mut expanded: bool = false;
let mut capped: bool = false;
let mut may_have_more: bool = false;
let n: u64 = cur.len() as u64;
for idx in 0..n {
let item = &cur[idx as usize];
left_bytes = left_bytes - item.len() as u64;
if capped {
next.push(rt::owned(&item));
next_bytes = next_bytes + item.len() as u64;
continue;
}
match find_brace_group(item) {
None => {
next.push(rt::owned(&item));
next_bytes = next_bytes + item.len() as u64;
},
Some(span) => {
let (open, close) = span;
let alts: Vec<Str> = split_brace_alts(item, open + 1, close);
let rem: u64 = n - idx - 1;
let frame: u64 = open + (item.len() as u64 - close - 1);
let mut grow: u64 = 0;
for a in 0..alts.len() as u64 {
grow = grow + frame + alts[a as usize].len() as u64;
}
if alts.is_empty() || next.len() as u64 + alts.len() as u64 + rem > MAX_BRACE_VARIANTS || next_bytes + grow + left_bytes > MAX_BRACE_BYTES {
if !alts.is_empty() {
capped = true;
}
next.push(rt::owned(&item));
next_bytes = next_bytes + item.len() as u64;
} else {
next_bytes = next_bytes + grow;
let prefix = &item[..open as usize];
let suffix = &item[(close + 1) as usize..item.len()];
if !may_have_more && (has_byte_from(prefix.as_bytes(), 0, 123) || has_byte_from(suffix.as_bytes(), 0, 123)) {
may_have_more = true;
}
for a in 0..alts.len() as u64 {
let alt = &alts[a as usize];
if !may_have_more && has_byte_from(alt.as_bytes(), 0, 123) {
may_have_more = true;
}
let blen: u64 = prefix.len() as u64 + alt.len() as u64 + suffix.len() as u64;
let mut built: Str = if blen <= 23 {
Str::new()
} else {
Str::with_capacity(blen as usize)
};
built.push_str(prefix);
built.push_str(alt);
built.push_str(suffix);
next.push(built);
}
expanded = true;
}
},
}
}
cur = next;
cur_bytes = next_bytes;
if !expanded || capped || !may_have_more {
break;
}
}
cur
}

/// Whether `s[lo..hi]` contains byte `needle`.
#[inline]
pub(crate) fn has_byte_range(s: &[u8], lo: u64, hi: u64, needle: u8) -> bool {
if lo >= hi || hi > s.len() as u64 {
return false;
}
if hi.wrapping_sub(lo) <= 24 {
for i in lo..hi {
if s[i as usize] == needle {
return true;
}
}
return false;
}
rt::bytes::find_byte(s, lo, hi, needle) < hi
}

/// Whether `s[from..]` contains byte `needle`.
#[inline]
pub(crate) fn has_byte_from(s: &[u8], from: u64, needle: u8) -> bool {
has_byte_range(s, from, s.len() as u64, needle)
}

/// Zero-false-positive nibble LUT matching `*`, `/`, `?`, `[`, `\`, `{`, `}`.
pub(crate) const BRACE_META_LO: [u8; 16] = [0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1, 4, 8, 16, 0, 2];

pub(crate) const BRACE_META_HI: [u8; 16] = [0, 0, 3, 2, 0, 12, 0, 20, 0, 0, 0, 0, 0, 0, 0, 0];

pub(crate) fn ext_brace_budget_ok(pb: &[u8], open: u64, alo: u64, body_hi: u64) -> bool {
let mut alts: u64 = 0;
let mut bytes: u64 = 0;
let mut st: u64 = alo;
let mut j: u64 = alo;
while j <= body_hi {
if j == body_hi || pb[j as usize] == 44 {
let alen: u64 = j.wrapping_sub(st);
if alen > 0 {
alts = alts.wrapping_add(1);
if alts > MAX_BRACE_VARIANTS || open > MAX_BRACE_BYTES || alen > MAX_BRACE_BYTES.wrapping_sub(open) || bytes > MAX_BRACE_BYTES.wrapping_sub(open).wrapping_sub(alen) {
return false;
}
bytes = bytes.wrapping_add(open.wrapping_add(alen));
}
st = j.wrapping_add(1);
}
j = j.wrapping_add(1);
}
alts > 0
}

/// Zero-allocation matcher for literal suffix brace lists `*+<lit>{a,b,...}`:
/// validates metacharacters via nibble-LUT SIMD and scans candidate alternatives by trailing byte.
pub(crate) fn try_ext_brace_match(pat: &str, pi: u64, text: &[u8], ti: u64, case_mode: CaseMode, text_is_leaf: bool) -> Option<bool> {
let pb = pat.as_bytes();
let pn: u64 = pb.len() as u64;
if pn < pi.wrapping_add(4) || pb[pi as usize] != 42 || pb[pn.wrapping_sub(1) as usize] != 125 {
return None;
}
let mut s: u64 = pi.wrapping_add(1);
let body_hi: u64 = pn.wrapping_sub(1);
while s < pn && pb[s as usize] == 42 {
s = s.wrapping_add(1);
}
let open: u64 = rt::bytes::find_stop_nibble(pb, s, body_hi, BRACE_META_LO, BRACE_META_HI);
if open >= body_hi || pb[open as usize] != 123 {
return None;
}
let alo: u64 = open.wrapping_add(1);
if alo >= body_hi || rt::bytes::find_stop_nibble(pb, alo, body_hi, BRACE_META_LO, BRACE_META_HI) < body_hi {
return None;
}
// At most `(body_len + 1) / 2` non-empty alts; `256 * 250 + 512 = 64,512 <= MAX_BRACE_BYTES`.
let budget_ok: bool = (body_hi.wrapping_sub(alo).wrapping_add(1) >> 1u64) <= MAX_BRACE_VARIANTS && open <= 250;
if !budget_ok && !ext_brace_budget_ok(pb, open, alo, body_hi) {
return None;
}
let pre_len: u64 = open.wrapping_sub(s);
let tlen: u64 = (text.len() as u64).wrapping_sub(ti);
let fold: bool = matches!(case_mode, CaseMode::Insensitive);
if tlen > pre_len && text[(text.len() as u64).wrapping_sub(1) as usize] != 44 {
let last: u8 = text[(text.len() as u64).wrapping_sub(1) as usize];
let mut pos: u64 = alo;
while pos < body_hi {
let hit: u64 = find_byte_ci(pb, pos, body_hi, last, fold);
if hit >= body_hi {
break;
}
let end: u64 = hit.wrapping_add(1);
if end == body_hi || pb[end as usize] == 44 {
let mut st: u64 = hit;
while st > alo && pb[st.wrapping_sub(1) as usize] != 44 {
st = st.wrapping_sub(1);
}
let alen: u64 = end.wrapping_sub(st);
let need: u64 = pre_len.wrapping_add(alen);
if tlen >= need {
let matched: bool = if !fold {
(alen == 1 || rt::bytes::eq(&pb[st as usize..end as usize], &text[(text.len() as u64).wrapping_sub(alen) as usize..text.len()])) && (pre_len == 0 || (if pre_len == 1 {
pb[s as usize] == text[(text.len() as u64).wrapping_sub(need) as usize]
} else {
rt::bytes::eq(&pb[s as usize..open as usize], &text[(text.len() as u64).wrapping_sub(need) as usize..(text.len() as u64).wrapping_sub(alen) as usize])
}))
} else {
bytes_eq_ci(pb, st, text, (text.len() as u64).wrapping_sub(alen), alen) && bytes_eq_ci(pb, s, text, (text.len() as u64).wrapping_sub(need), pre_len)
};
if matched {
return Some(text_is_leaf || !has_byte_from(text, ti, 47));
}
}
}
pos = end;
}
}
if budget_ok && !('find_22: { for k in alo..body_hi {
if pb[k as usize] != 44 {
break 'find_22 true;
}
}
false
 }) {
return None;
}
Some(false)
}

/// Exact byte-range equality for pre-bounds-checked subranges `a[ai..ai+len]` and `b[bi..bi+len]`.
#[inline]
pub(crate) fn bytes_eq_exact(a: &str, ai: u64, b: &[u8], bi: u64, len: u64) -> bool {
if len == 0 {
return true;
}
if a.as_bytes()[ai as usize] != b[bi as usize] || a.as_bytes()[ai.wrapping_add(len).wrapping_sub(1) as usize] != b[bi.wrapping_add(len).wrapping_sub(1) as usize] {
return false;
}
if len <= 2 {
return true;
}
let ab = a.as_bytes();
rt::bytes::eq(&ab[ai as usize..ai.wrapping_add(len) as usize], &b[bi as usize..bi.wrapping_add(len) as usize])
}

pub(crate) fn bytes_eq_ci(a: &[u8], ai: u64, b: &[u8], bi: u64, len: u64) -> bool {
if len >= 16 {
let mut i: u64 = 0;
let lim: u64 = len.wrapping_sub(16);
loop {
let va: U8x16 = U8x16::load(a, ai.wrapping_add(i) as usize).to_ascii_lower();
let vb: U8x16 = U8x16::load(b, bi.wrapping_add(i) as usize).to_ascii_lower();
if (!va.eq(vb)).any() {
return false;
}
if i == lim {
return true;
}
i = if i.wrapping_add(16) <= lim {
i.wrapping_add(16)
} else {
lim
};
}
}
for i in 0u64..len {
if !byte_eq(b[bi.wrapping_add(i) as usize], a[ai.wrapping_add(i) as usize], CaseMode::Insensitive) {
return false;
}
}
true
}

/// Finds the first balanced unescaped `{...}` outside `[...]` that has at least one non-empty
/// top-level alternative.
pub(crate) fn find_brace_group(s: &str) -> Option<(u64, u64)> {
let mut i: u64 = 0;
while i < s.len() as u64 {
let b: u8 = s.as_bytes()[i as usize];
if b == b'\\' {
i = if i + 2 <= s.len() as u64 {
i + 2
} else {
s.len() as u64
};
continue;
}
if b == b'[' {
i = skip_class(s.as_bytes(), i, s.len() as u64);
continue;
}
if b == b'{' {
let mut depth: u64 = 1;
let mut j: u64 = i + 1;
let mut seg_lo: u64 = j;
let mut non_empty: bool = false;
while j < s.len() as u64 && depth > 0 {
let c: u8 = s.as_bytes()[j as usize];
if c == b'\\' {
j = if j + 2 <= s.len() as u64 {
j + 2
} else {
s.len() as u64
};
continue;
}
if c == b'[' {
j = skip_class(s.as_bytes(), j, s.len() as u64);
continue;
}
if c == b'{' {
depth = depth + 1;
} else if c == b'}' {
depth = depth - 1;
if depth == 0 {
if j > seg_lo {
non_empty = true;
}
if non_empty {
return Some((i, j));
}
break;
}
} else if c == 44 && depth == 1 {
if j > seg_lo {
non_empty = true;
}
seg_lo = j + 1;
}
j = j + 1;
}
}
i = i + 1;
}
None
}

/// Splits `s[lo..hi]` on top-level unescaped `,` (respecting nested `{...}` and `[...]`),
/// dropping empty alternatives to match `ripgrep`/`globset`.
pub(crate) fn split_brace_alts(s: &str, lo: u64, hi: u64) -> Vec<Str> {
let mut out: Vec<Str> = Vec::new();
let mut depth: u64 = 0;
let mut start: u64 = lo;
let mut i: u64 = lo;
while i < hi {
let b: u8 = s.as_bytes()[i as usize];
if b == b'\\' {
i = if i + 2 <= hi {
i + 2
} else {
hi
};
continue;
}
if b == b'[' {
i = skip_class(s.as_bytes(), i, hi);
continue;
}
if b == b'{' {
depth = depth + 1;
} else if b == b'}' && depth > 0 {
depth = depth - 1;
} else if b == 44 && depth == 0 {
if i > start {
out.push(Str::from(&s[start as usize..i as usize]));
}
start = i + 1;
}
i = i + 1;
}
if hi > start {
out.push(Str::from(&s[start as usize..hi as usize]));
}
out
}
