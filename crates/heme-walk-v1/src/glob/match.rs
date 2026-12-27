//! Flat, plain and globstar matching, and bounded `{a,b,c}` brace expansion.

use super::class::{
    byte_eq, find_byte_ci, leaf_start_bytes, pat_seg_end, seg_end_bytes, seg_match, seg_match_impl,
    skip_class, trailing_bs_odd,
};
use super::{Glob, MAX_BRACE_BYTES, MAX_BRACE_PASSES, MAX_BRACE_VARIANTS, reserve_path};
use crate::ignore::eval::has_seg_seq;
use crate::ignore::index::is_path_lit_range;
use crate::simd::find_stop_nibble;
use crate::walk::{CaseMode, EntryKind};

/// The brace-aware flat matcher of `pat[pi..]` and `text[ti..]`: `/` is an ordinary byte, `*`, `?`
/// and `[...]` may match it, and `**` is the same as `*`.
pub(crate) fn glob_at_flat(
    pat: &[u8],
    pi: usize,
    text: &[u8],
    ti: usize,
    case_mode: CaseMode,
) -> bool {
    let (Some(rest), true) = (pat.get(pi..), ti <= text.len()) else {
        return false;
    };
    let flat =
        |pat: &[u8]| leaf_seg_fast_impl(pat, 0, pat.len(), text, ti, text.len(), case_mode, true);
    if !has_byte(rest, b'{') {
        return flat(rest);
    }
    if let Some(value) = try_ext_brace_match(pat, pi, text, ti, case_mode, true) {
        return value;
    }
    expand_braces(rest).iter().any(|variant| flat(variant))
}

/// Scans `pat` once: whether it has a `{`, and whether it has a `/` before that.
#[inline]
fn scan_brace_slash(pat: &[u8]) -> (bool, bool) {
    let mut slash = false;
    for &b in pat {
        if b == b'{' {
            return (true, slash);
        }
        slash |= b == b'/';
    }
    (false, slash)
}

/// Whether the first and last bytes of `pat[pi..]` rule `text[ti..]` out. Only meaningful for a
/// case-sensitive, non-empty pattern.
#[inline]
fn ends_differ(pat: &[u8], pi: usize, text: &[u8], ti: usize, braces: bool) -> bool {
    let first = pat[pi];
    if !matches!(first, b'*' | b'?' | b'[' | b'\\' | b'/')
        && !(braces && first == b'{')
        && (ti >= text.len() || text[ti] != first)
    {
        return true;
    }
    let last = pat[pat.len() - 1];
    !matches!(last, b'*' | b'?' | b']' | b'\\' | b'/')
        && !(braces && last == b'}')
        && (ti >= text.len() || text[text.len() - 1] != last)
}

pub(crate) fn glob_at_impl(
    pat: &[u8],
    pi: usize,
    text: &[u8],
    ti: usize,
    case_mode: CaseMode,
    text_is_leaf: bool,
) -> bool {
    glob_at_impl_cached(pat, pi, text, ti, case_mode, text_is_leaf, &[], &[])
}

/// `cache_variants` are the brace variants of `cache_pat`, used when that is `pat`.
#[inline]
#[expect(clippy::too_many_arguments)]
pub(crate) fn glob_at_impl_cached(
    pat: &[u8],
    pi: usize,
    text: &[u8],
    ti: usize,
    case_mode: CaseMode,
    text_is_leaf: bool,
    cache_pat: &[u8],
    cache_variants: &[Vec<u8>],
) -> bool {
    let pn = pat.len();
    let tn = text.len();
    let fold = case_mode.is_fold();
    if !fold && pi < pn && ends_differ(pat, pi, text, ti, true) {
        return false;
    }
    if text_is_leaf && !fold {
        if pn >= pi + 4
            && pat[pi] == b'*'
            && pat[pn - 1] == b'}'
            && let Some(value) = try_ext_brace_match(pat, pi, text, ti, case_mode, true)
        {
            return value;
        }
        if pi < pn && pat[pi] == b'*' {
            let mut s = pi + 1;
            while s < pn && pat[s] == b'*' {
                s += 1;
            }
            if s >= pn {
                return true;
            }
            let mut pe = pn;
            let mut te = tn;
            let mut fell_back = false;
            while pe > s {
                let pb = pat[pe - 1];
                if matches!(pb, b'*' | b'?' | b'[' | b'\\' | b']' | b'/' | b'{' | b'}') {
                    fell_back = true;
                    break;
                }
                if te <= ti || text[te - 1] != pb {
                    return false;
                }
                pe -= 1;
                te -= 1;
            }
            if !fell_back {
                return true;
            }
        }
        let (brace, slash) = scan_brace_slash(&pat[pi..]);
        if !brace {
            return if slash {
                glob_at_plain(pat, pi, text, ti, case_mode)
            } else {
                leaf_seg_fast(pat, pi, pn, text, ti, tn, case_mode)
            };
        }
    } else if !has_byte(&pat[pi..], b'{') {
        return glob_at_plain(pat, pi, text, ti, case_mode);
    } else if let Some(value) = try_ext_brace_match(pat, pi, text, ti, case_mode, text_is_leaf) {
        return value;
    }
    if pi == 0 && !cache_variants.is_empty() && cache_pat == pat {
        return glob_at_brace_variants(cache_variants, text, ti, case_mode);
    }
    glob_at_brace_variants(&expand_braces(&pat[pi..]), text, ti, case_mode)
}

fn glob_at_brace_variants(
    variants: &[Vec<u8>],
    text: &[u8],
    ti: usize,
    case_mode: CaseMode,
) -> bool {
    variants
        .iter()
        .any(|variant| glob_at_plain(variant, 0, text, ti, case_mode))
}

/// Matches a brace pattern with a `/` against `rel`, whose leaf starts at `leaf`. Every variant
/// has its trailing `/` (directories only) and leading `/` stripped, and its own anchoring. The
/// variants of `g` are used only while its pattern is the one they were expanded from.
pub(crate) fn glob_match_braces(
    g: &Glob,
    rel: &[u8],
    leaf: usize,
    kind: EntryKind,
    case_mode: CaseMode,
) -> bool {
    if !g.brace_variants.is_empty() && g.brace_pattern == g.pattern {
        return glob_match_braces_variants(
            &g.brace_variants,
            g.dir_only,
            rel,
            leaf,
            kind,
            case_mode,
        );
    }
    glob_match_braces_variants(
        &expand_braces(&g.pattern),
        g.dir_only,
        rel,
        leaf,
        kind,
        case_mode,
    )
}

fn glob_match_braces_variants(
    variants: &[Vec<u8>],
    outer_dir_only: bool,
    rel: &[u8],
    leaf: usize,
    kind: EntryKind,
    case_mode: CaseMode,
) -> bool {
    for variant in variants {
        let mut v = variant.as_slice();
        let mut dir_only = outer_dir_only;
        if !outer_dir_only && let Some(rest) = v.strip_suffix(b"/") {
            dir_only = true;
            v = rest;
        }
        if dir_only && kind != EntryKind::Dir {
            continue;
        }
        let lead = v.first() == Some(&b'/');
        if lead {
            v = &v[1..];
        }
        if v.is_empty() || trailing_bs_odd(v, 0, v.len()) {
            continue;
        }
        let start = if lead || has_byte(v, b'/') { 0 } else { leaf };
        if glob_at_plain(v, 0, rel, start, case_mode) {
            return true;
        }
    }
    false
}

/// The fast matcher of one segment. It compares the literal bytes at the end in one backward loop,
/// which settles `*suffix` without a scan, and those at the start, before `seg_match`. Folding
/// case makes that comparison meaningless, so it goes straight to the class-aware matcher.
#[inline]
pub(crate) fn leaf_seg_fast(
    pat: &[u8],
    ps: usize,
    pe: usize,
    text: &[u8],
    ts: usize,
    te: usize,
    case_mode: CaseMode,
) -> bool {
    leaf_seg_fast_impl(pat, ps, pe, text, ts, te, case_mode, false)
}

#[expect(clippy::too_many_arguments)]
fn leaf_seg_fast_impl(
    pat: &[u8],
    ps: usize,
    pe: usize,
    text: &[u8],
    ts: usize,
    te: usize,
    case_mode: CaseMode,
    allow_slash: bool,
) -> bool {
    if case_mode.is_fold() {
        return seg_match_impl(pat, ps, pe, text, ts, te, case_mode, allow_slash);
    }
    let empty = te == ts;
    if pe == ps {
        return empty;
    }
    let first = pat[ps];
    if first == b'*' {
        let mut s = ps + 1;
        while s < pe && pat[s] == b'*' {
            s += 1;
        }
        let mut p = pe;
        let mut t = te;
        while p > s {
            let pb = pat[p - 1];
            match pb {
                // The byte before this one may be escaped, so nothing already compared counts.
                b'\\' => return seg_match_impl(pat, ps, pe, text, ts, te, case_mode, allow_slash),
                b'*' | b'?' | b'[' | b']' => {
                    return seg_match_impl(pat, ps, p, text, ts, t, case_mode, allow_slash);
                }
                _ => {}
            }
            if t <= ts || text[t - 1] != pb {
                return false;
            }
            p -= 1;
            t -= 1;
        }
        return true;
    }
    if !matches!(first, b'?' | b'[' | b'\\') && (empty || text[ts] != first) {
        return false;
    }
    let last = pat[pe - 1];
    if !matches!(last, b'*' | b'?' | b']' | b'\\') && (empty || text[te - 1] != last) {
        return false;
    }
    seg_match_impl(pat, ps, pe, text, ts, te, case_mode, allow_slash)
}

/// The offset after every leading `**/` of `pat`.
#[inline]
pub(crate) fn strip_globstar_prefix(pat: &[u8]) -> usize {
    let mut off = 0;
    while pat[off..].starts_with(b"**/") {
        off += 3;
    }
    off
}

/// The matcher without braces, shared by `glob_at` and the ignore rules, which are expanded when
/// they are read. It walks path segments: `*` never crosses a slash, and a `**` segment takes any
/// number of whole segments, so `**/x` matches `x` at the root and `a/**/b` matches `a/b`.
pub(crate) fn glob_at_plain(
    pat: &[u8],
    pi: usize,
    text: &[u8],
    ti: usize,
    case_mode: CaseMode,
) -> bool {
    let fold = case_mode.is_fold();
    let mut ps = pi;
    let mut ts = ti;
    let pn = pat.len();
    let tn = text.len();
    if !fold && ps < pn && ends_differ(pat, ps, text, ts, false) {
        return false;
    }
    let gs = ps + strip_globstar_prefix(&pat[ps..]);
    if gs > ps {
        if !has_byte(&pat[gs..], b'/') {
            let leaf = leaf_start_bytes(text, ts);
            return leaf_seg_fast(pat, gs, pn, text, leaf, tn, case_mode);
        }
        if pn >= gs + 4
            && pat.ends_with(b"/**")
            && pat[gs] != b'/'
            && pat[pn - 4] != b'/'
            && is_path_lit_range(pat, gs, pn - 3)
        {
            let leaf = leaf_start_bytes(text, ts);
            return leaf > ts
                && has_seg_seq(text, ts, leaf - 1, &pat[gs..pn - 3], pat[pn - 4], case_mode);
        }
    }
    let mut star_pat = pn + 1;
    let mut star_text = 0;
    loop {
        let pe = pat_seg_end(pat, ps);
        let te = seg_end_bytes(text, ts);
        let seg_pe = if pe < pn && trailing_bs_odd(pat, ps, pe) {
            pe - 1
        } else {
            pe
        };
        if ps >= pn {
            if ts >= tn {
                return true;
            }
        } else if pe - ps == 2 && pat[ps] == b'*' && pat[ps + 1] == b'*' {
            if pe >= pn {
                return true;
            }
            star_pat = pe + 1;
            star_text = ts;
            ps = star_pat;
            continue;
        } else if (pe >= pn) == (te >= tn)
            && if fold {
                seg_match(pat, ps, seg_pe, text, ts, te, case_mode)
            } else {
                leaf_seg_fast(pat, ps, seg_pe, text, ts, te, case_mode)
            }
        {
            if pe >= pn {
                return true;
            }
            ps = pe + 1;
            ts = te + 1;
            continue;
        }
        if star_pat > pn {
            return false;
        }
        let se = seg_end_bytes(text, star_text);
        if se >= tn {
            return false;
        }
        star_text = se + 1;
        ps = star_pat;
        ts = star_text;
    }
}

/// Whether the anchored ancestor rule `pat` matches `prefix/rel`. A first segment that does not
/// match is rejected before the two are joined in `joined`, which keeps its capacity.
pub(crate) fn match_ancestor_anchored_into(
    pat: &[u8],
    prefix: &[u8],
    rel: &[u8],
    case_mode: CaseMode,
    joined: &mut Vec<u8>,
) -> bool {
    let pe = pat_seg_end(pat, 0);
    if &pat[..pe] != b"**" {
        if pe >= pat.len() {
            return false;
        }
        let seg_pe = if trailing_bs_odd(pat, 0, pe) {
            pe - 1
        } else {
            pe
        };
        let prefix_end = seg_end_bytes(prefix, 0);
        if !leaf_seg_fast(pat, 0, seg_pe, prefix, 0, prefix_end, case_mode) {
            return false;
        }
    }
    joined.clear();
    reserve_path(joined, prefix.len() + 1 + rel.len());
    joined.extend_from_slice(prefix);
    joined.push(b'/');
    joined.extend_from_slice(rel);
    glob_at_plain(pat, 0, joined, 0, case_mode)
}

/// Expands balanced unescaped `{a,b,c}` groups, nested ones too, stepping over `\` escapes and
/// `[...]` classes. The result holds at most `MAX_BRACE_VARIANTS` variants and `MAX_BRACE_BYTES`
/// bytes. An empty alternative is left out, as ripgrep and globset do; `{}` and an unclosed `{`
/// stay literal.
pub(crate) fn expand_braces(pat: &[u8]) -> Vec<Vec<u8>> {
    let mut cur = vec![pat.to_vec()];
    if !has_byte(pat, b'{') {
        return cur;
    }
    let mut cur_bytes = pat.len();
    for _ in 0..MAX_BRACE_PASSES {
        let mut next: Vec<Vec<u8>> = Vec::new();
        let mut next_bytes = 0;
        let mut left_bytes = cur_bytes;
        let mut expanded = false;
        let mut capped = false;
        let mut may_have_more = false;
        let n = cur.len();
        for (idx, item) in cur.into_iter().enumerate() {
            left_bytes -= item.len();
            let group = if capped {
                None
            } else {
                find_brace_group(&item)
            };
            let Some((open, close)) = group else {
                next_bytes += item.len();
                next.push(item);
                continue;
            };
            let alts = split_brace_alts(&item, open + 1, close);
            let rem = n - idx - 1;
            let frame = open + (item.len() - close - 1);
            let grow: usize = alts.iter().map(|alt| frame + alt.len()).sum();
            if alts.is_empty()
                || next.len() + alts.len() + rem > MAX_BRACE_VARIANTS
                || next_bytes + grow + left_bytes > MAX_BRACE_BYTES
            {
                capped = !alts.is_empty();
                next_bytes += item.len();
                next.push(item);
                continue;
            }
            next_bytes += grow;
            let prefix = &item[..open];
            let suffix = &item[close + 1..];
            may_have_more = may_have_more || has_byte(prefix, b'{') || has_byte(suffix, b'{');
            for alt in alts {
                may_have_more = may_have_more || has_byte(alt, b'{');
                next.push([prefix, alt, suffix].concat());
            }
            expanded = true;
        }
        cur = next;
        cur_bytes = next_bytes;
        if !expanded || capped || !may_have_more {
            break;
        }
    }
    cur
}

/// Whether `s` contains `needle`.
#[inline]
pub(crate) fn has_byte(s: &[u8], needle: u8) -> bool {
    if s.len() <= 24 {
        return s.contains(&needle);
    }
    memchr::memchr(needle, s).is_some()
}

/// Nibble tables that match exactly `*`, `/`, `?`, `[`, `\`, `{` and `}`.
const BRACE_META_LO: [u8; 16] = [0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1, 4, 8, 16, 0, 2];
const BRACE_META_HI: [u8; 16] = [0, 0, 3, 2, 0, 12, 0, 20, 0, 0, 0, 0, 0, 0, 0, 0];

fn ext_brace_budget_ok(body: &[u8], open: usize) -> bool {
    let mut alts = 0;
    let mut bytes = 0;
    for alt in body.split(|&b| b == b',').filter(|alt| !alt.is_empty()) {
        alts += 1;
        bytes += open + alt.len();
        if alts > MAX_BRACE_VARIANTS || bytes > MAX_BRACE_BYTES {
            return false;
        }
    }
    alts > 0
}

/// Matches `*<literal>{a,b,...}` without allocating: the nibble tables show that nothing else is
/// special, and only the alternatives that end with the last byte of the text are compared.
/// `None` when the pattern has another form.
pub(crate) fn try_ext_brace_match(
    pat: &[u8],
    pi: usize,
    text: &[u8],
    ti: usize,
    case_mode: CaseMode,
    text_is_leaf: bool,
) -> Option<bool> {
    let pn = pat.len();
    if pn < pi + 4 || pat[pi] != b'*' || pat[pn - 1] != b'}' {
        return None;
    }
    let body_hi = pn - 1;
    let mut s = pi + 1;
    while s < pn && pat[s] == b'*' {
        s += 1;
    }
    if s >= body_hi {
        return None;
    }
    let open = find_stop_nibble(pat, s, body_hi, &BRACE_META_LO, &BRACE_META_HI);
    if open >= body_hi || pat[open] != b'{' {
        return None;
    }
    let alo = open + 1;
    if alo >= body_hi
        || find_stop_nibble(pat, alo, body_hi, &BRACE_META_LO, &BRACE_META_HI) < body_hi
    {
        return None;
    }
    // At most (body + 1) / 2 alternatives are not empty, and 256 * 250 + 512 = 64,512 is within
    // MAX_BRACE_BYTES.
    let budget_ok = (body_hi - alo + 1) >> 1 <= MAX_BRACE_VARIANTS && open <= 250;
    if !budget_ok && !ext_brace_budget_ok(&pat[alo..body_hi], open) {
        return None;
    }
    let lit = &pat[s..open];
    let text_tail = &text[ti..];
    let fold = case_mode.is_fold();
    if text_tail.len() > lit.len()
        && let Some(&last) = text_tail.last()
        && last != b','
    {
        let mut pos = alo;
        while pos < body_hi {
            let hit = find_byte_ci(pat, pos, body_hi, last, fold);
            if hit >= body_hi {
                break;
            }
            let end = hit + 1;
            if end == body_hi || pat[end] == b',' {
                let mut st = hit;
                while st > alo && pat[st - 1] != b',' {
                    st -= 1;
                }
                let alt = &pat[st..end];
                let need = lit.len() + alt.len();
                if text_tail.len() >= need {
                    let (text_lit, text_alt) =
                        text_tail[text_tail.len() - need..].split_at(lit.len());
                    let matched = if fold {
                        bytes_eq_ci(alt, text_alt) && bytes_eq_ci(lit, text_lit)
                    } else {
                        alt == text_alt && lit == text_lit
                    };
                    if matched {
                        return Some(text_is_leaf || !has_byte(text_tail, b'/'));
                    }
                }
            }
            pos = end;
        }
    }
    if budget_ok && pat[alo..body_hi].iter().all(|&b| b == b',') {
        return None;
    }
    Some(false)
}

/// Whether two slices of one length are equal when ASCII case is folded.
#[inline]
pub(crate) fn bytes_eq_ci(a: &[u8], b: &[u8]) -> bool {
    debug_assert_eq!(a.len(), b.len());
    if a.len() >= 16 {
        return crate::simd::eq_ignore_ascii_case(a, b);
    }
    a.iter()
        .zip(b)
        .all(|(&x, &y)| byte_eq(y, x, CaseMode::Insensitive))
}

/// The first balanced unescaped `{...}` outside `[...]` with an alternative that is not empty.
fn find_brace_group(s: &[u8]) -> Option<(usize, usize)> {
    let mut i = 0;
    while i < s.len() {
        match s[i] {
            b'\\' => {
                i = (i + 2).min(s.len());
                continue;
            }
            b'[' => {
                i = skip_class(s, i, s.len());
                continue;
            }
            b'{' => {
                if let Some(close) = brace_group_end(s, i + 1) {
                    return Some((i, close));
                }
            }
            _ => {}
        }
        i += 1;
    }
    None
}

/// The `}` that closes the group whose body starts at `from`, if an alternative is not empty.
fn brace_group_end(s: &[u8], from: usize) -> Option<usize> {
    let mut depth = 1;
    let mut j = from;
    let mut seg_lo = from;
    let mut non_empty = false;
    while j < s.len() {
        match s[j] {
            b'\\' => {
                j = (j + 2).min(s.len());
                continue;
            }
            b'[' => {
                j = skip_class(s, j, s.len());
                continue;
            }
            b'{' => depth += 1,
            b'}' => {
                depth -= 1;
                if depth == 0 {
                    return (non_empty || j > seg_lo).then_some(j);
                }
            }
            b',' if depth == 1 => {
                non_empty |= j > seg_lo;
                seg_lo = j + 1;
            }
            _ => {}
        }
        j += 1;
    }
    None
}

/// Splits `s[lo..hi]` at top-level unescaped commas and leaves empty alternatives out.
fn split_brace_alts(s: &[u8], lo: usize, hi: usize) -> Vec<&[u8]> {
    let mut out = Vec::new();
    let mut depth = 0u32;
    let mut start = lo;
    let mut i = lo;
    while i < hi {
        match s[i] {
            b'\\' => {
                i = (i + 2).min(hi);
                continue;
            }
            b'[' => {
                i = skip_class(s, i, hi);
                continue;
            }
            b'{' => depth += 1,
            b'}' => depth = depth.saturating_sub(1),
            b',' if depth == 0 => {
                if i > start {
                    out.push(&s[start..i]);
                }
                start = i + 1;
            }
            _ => {}
        }
        i += 1;
    }
    if hi > start {
        out.push(&s[start..hi]);
    }
    out
}
