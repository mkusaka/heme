//! `pkg/fuzzy/fuzzy_query.blood`.
use crate::*;

/// A term's shape after the extended syntax is read off it.
#[derive(Clone, Copy, Debug)]
pub enum TermKind {
    Fuzzy,
    Exact,
    Boundary,
    Prefix,
    Suffix,
    Whole,
}

/// How bare (unprefixed) words in a query are matched: `Fuzzy` treats them as subsequences
/// (`fzf`'s default, where `'word` flips to exact); `Exact` treats them as literal substrings
/// (`fzf --exact`, where `'word` flips back to fuzzy).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum QueryMode {
    Fuzzy,
    Exact,
}
rt::shown_piece!(QueryMode);
impl std::fmt::Display for QueryMode {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            QueryMode::Fuzzy => f.write_str("QueryMode.Fuzzy"),
            QueryMode::Exact => f.write_str("QueryMode.Exact"),
        }
    }
}

/// One whitespace-separated term: its shape, whether `!` negates it, and its owned text.
#[derive(Clone, Debug)]
pub struct Term {
    pub kind: TermKind,
    pub negate: bool,
    pub text: Str,
}

/// Where an anchored term sits in a line.
#[derive(Clone, Copy, Debug)]
pub enum Anchor {
    Exact,
    Boundary,
    Prefix,
    Suffix,
    Whole,
}

/// Candidate with cached line length so top-k/sort comparisons never chase `lines[index]`.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Scored {
    pub(crate) index: u64,
    pub(crate) score: i64,
    pub(crate) len: u64,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct AnchorHit {
    pub(crate) start: u64,
    pub(crate) end: u64,
    pub(crate) mismatches: u64,
}

/// Raw byte span `[start, end)` of one ASCII-whitespace-separated token in `query` (where `\ `
/// keeps the escaped ASCII space inside the token), paired with whether at least one `\ `
/// escape appeared inside it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct QueryToken {
    pub start: u64,
    pub end: u64,
    pub has_escape: bool,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct TermShape {
    pub(crate) kind: TermKind,
    pub(crate) negate: bool,
    pub(crate) from: u64,
    pub(crate) to: u64,
}

/// Scans the next ASCII-whitespace-separated token in `query` starting at or after byte `at`,
/// keeping each `\ ` (backslash immediately followed by ASCII space `' '`) inside the token.
/// Matches `fzf` 0.75.0 (`src/pattern.go`) on backslash escapes: only `\ ` decodes to a space, so
/// `foo\\ bar` keeps the first backslash and escapes the space (`foo\ bar`), while `\t`, `\|`, and
/// a trailing `\` stay literal. Other ASCII whitespace bytes (`\t`, `\n`, `\f`, `\r`) remain token
/// separators, preserving the whitespace-only query contract without replicating `fzf`'s internal
/// raw-tab sentinel quirk. Returns `None` when `at` is out of bounds or not on a UTF-8 char
/// boundary, or when no token remains.
pub fn next_query_token(query: &str, at: u64) -> Option<QueryToken> {
    let n: u64 = query.len() as u64;
    let mut start: u64 = at;
    while start < n && rt::text::is_ascii_space(query.as_bytes()[start as usize]) {
        start += 1;
    }
    // Continuation bytes are >= 0x80 (never ASCII space), so checking `start` rejects both
    // non-boundary `at` and a stray continuation byte after whitespace.
    if start >= n || !rt::text::is_char_boundary(query, start) {
        return None;
    }
    let mut i: u64 = start;
    let mut has_escape: bool = false;
    while i < n {
        let b: u8 = query.as_bytes()[i as usize];
        if b == b'\\' && i + 1 < n && query.as_bytes()[(i + 1) as usize] == b' ' {
            has_escape = true;
            i += 2;
        } else if rt::text::is_ascii_space(b) {
            break;
        } else {
            i += 1;
        }
    }
    Some(QueryToken {
        start,
        end: i,
        has_escape,
    })
}

pub(crate) fn classify_term(raw: &str, start: u64, end: u64, exact: bool) -> Option<TermShape> {
    if start >= end {
        return None;
    }
    let mut lo: u64 = start;
    let mut hi: u64 = end;
    let negate: bool = lo < hi && raw.as_bytes()[lo as usize] == b'!';
    if negate {
        lo += 1;
    }
    let tail: bool = hi - lo > 1 && raw.as_bytes()[(hi - 1) as usize] == b'$';
    if tail {
        hi -= 1;
    }
    let head: bool = lo < hi && raw.as_bytes()[lo as usize] == b'^';
    let quoted: bool = lo < hi && raw.as_bytes()[lo as usize] == b'\'';
    let boundary: bool = quoted && hi - lo > 2 && raw.as_bytes()[(hi - 1) as usize] == b'\'';
    if head || quoted {
        lo += 1;
    }
    if boundary {
        hi -= 1;
    }
    if hi <= lo || !rt::text::is_char_boundary(raw, lo) {
        return None;
    }
    let kind: TermKind = if boundary {
        TermKind::Boundary
    } else if quoted {
        // `'` flips the default: exact where words are fuzzy, fuzzy under `--exact` and
        // behind `!` (`!'a` is `fzf`'s inverse-fuzzy).
        if negate || exact {
            TermKind::Fuzzy
        } else {
            TermKind::Exact
        }
    } else if head && tail {
        TermKind::Whole
    } else if head {
        TermKind::Prefix
    } else if tail {
        TermKind::Suffix
    } else if negate || exact {
        TermKind::Exact
    } else {
        TermKind::Fuzzy
    };
    Some(TermShape {
        kind,
        negate,
        from: lo,
        to: hi,
    })
}

/// Decodes every `\ ` inside `query[from..to]` to `' '` with zero heap allocations when the
/// decoded text fits in the 23-byte inline `str` buffer and one allocation otherwise.
/// Caller ensures `from <= to` and both offsets lie on UTF-8 char boundaries.
pub(crate) fn decode_escaped_spaces(query: &str, from: u64, to: u64) -> Str {
    let raw = query.as_bytes();
    let span: u64 = to.wrapping_sub(from);
    // Each `\ ` shrinks two bytes to one, so every `<= 23`-byte decoded result has `span <= 46`.
    // Staging on the stack skips `str.push`'s out-of-line inline-SSO path and avoids reserving a
    // heap block when a 24..=46-byte raw span decodes to 23 bytes or fewer.
    if span <= 46 {
        let mut scratch: [u8; 46] = [0u8; 46];
        let mut written: u64 = 0;
        let mut i: u64 = from;
        while i < to {
            let b: u8 = raw[i as usize];
            if b == b'\\' && i.wrapping_add(1) < to && raw[i.wrapping_add(1) as usize] == b' ' {
                scratch[written as usize] = b' ';
                i = i.wrapping_add(2);
            } else {
                scratch[written as usize] = b;
                i = i.wrapping_add(1);
            }
            written = written.wrapping_add(1);
        }
        return bytes_to_str(&scratch[..written as usize]).unwrap_or_default();
    }
    let mut out: Str = Str::with_capacity(span as usize);
    let mut segment: u64 = from;
    let mut i: u64 = from;
    let limit: u64 = to.wrapping_sub(1);
    while i < limit {
        let hit: u64 = rt::bytes::find_byte(raw, i, limit, b'\\');
        if hit >= limit {
            break;
        }
        if raw[hit.wrapping_add(1) as usize] == b' ' {
            if hit > segment {
                out.push_str(&query[segment as usize..hit as usize]);
            }
            segment = hit.wrapping_add(1);
            i = hit.wrapping_add(2);
        } else {
            i = hit.wrapping_add(1);
        }
    }
    if segment < to {
        out.push_str(&query[segment as usize..to as usize]);
    }
    out
}

/// Parses one token produced by [[fuzzy.next_query_token]] using `fzf` 0.75.0 extended syntax,
/// decoding `\ ` to `' '` only when `tok.has_escape` is `true` (zero extra allocation when
/// `false`). Returns `None` when `tok` is empty, inverted, out of bounds, or not on UTF-8 char
/// boundaries, or when no text remains after stripping its syntax markers.
pub fn parse_query_token(query: &str, tok: QueryToken, mode: QueryMode) -> Option<Term> {
    let exact: bool = matches!(mode, QueryMode::Exact);
    if tok.start >= tok.end
        || !rt::text::is_char_boundary(query, tok.start)
        || !rt::text::is_char_boundary(query, tok.end)
    {
        return None;
    }
    // `\ ` decodes to a single `' '`, which never matches `!`, `^`, `'`, or `$` and never
    // empties a non-empty payload, so classifying the raw span matches classifying after decode.
    let Some(s) = classify_term(query, tok.start, tok.end, exact) else {
        return None;
    };
    let text: Str = if tok.has_escape {
        decode_escaped_spaces(query, s.from, s.to)
    } else {
        Str::from(&query[s.from as usize..s.to as usize])
    };
    Some(Term {
        kind: s.kind,
        negate: s.negate,
        text,
    })
}

/// Every term in `query`: `^a` is a prefix, `a$` a suffix, `^a$` the whole line, `'a` a
/// substring anywhere, `'a'` an exact word-boundary match, and anything else fuzzy unless `mode`
/// is [[QueryMode.Exact]], which makes plain words substrings too. Tokens are scanned by [[fuzzy.next_query_token]], so `\ `
/// keeps a literal ASCII space inside the term (`foo\\ bar` becomes `foo\ bar`, while `\t`, `\|`,
/// and a trailing `\` stay literal). `!` negates the shape behind it: a bare `!a` is `fzf`'s
/// inverse-exact, `!'a` flips to inverse-fuzzy, and under [[QueryMode.Exact]] a positive `'a` flips back to
/// fuzzy. A term whose text is empty after its markers is dropped, so a query of only markers
/// matches every line. Matching `fzf` 0.75.0 (`src/pattern.go`), after stripping `!`, a trailing
/// `$` is stripped whenever `rest.len > 1` (including quoted terms such as `'foo$` and `'foo'$`,
/// while a lone `$` or `!$` stays literal `$`), and then paired quotes select `TermKind.Boundary`
/// only when `body.len > 2` before exactness inversion (so `''` and `''$` stay a single-quoted
/// literal `'`, while `'foo'`, `'foo'$`, `!'foo'`, and `!'foo'$` stay `Boundary` even under
/// [[QueryMode.Exact]] or `!`).
pub fn parse_terms(query: &str, mode: QueryMode) -> Vec<Term> {
    let mut out: Vec<Term> = Vec::new();
    let mut at: u64 = 0;
    while let Some(tok) = next_query_token(query, at) {
        at = tok.end;
        if let Some(term) = parse_query_token(query, tok, mode) {
            out.push(term);
        }
    }
    out
}

/// Counts exact-byte mismatches when `needle` already matched `line[at..at + needle.len]` folded.
#[inline]
pub(crate) fn count_ascii_case_diff(needle: &[u8], line: &[u8], at: u64) -> u64 {
    let mut diff: u64 = 0;
    for k in 0..needle.len() as u64 {
        if needle[k as usize] != line[at.wrapping_add(k) as usize] {
            diff = diff.wrapping_add(1);
        }
    }
    diff
}

/// Whether `needle` sits at `at` in `line` (pure ASCII / exact byte check), folded as `fold` asks.
#[inline]
pub(crate) fn region_eq(needle: &[u8], line: &[u8], at: u64, fold: bool) -> bool {
    if fold {
        'find_7: {
            for k in 0..needle.len() as u64 {
                let a: u8 = needle[k as usize];
                let b: u8 = line[at.wrapping_add(k) as usize];
                if a != b && to_lower(a) != to_lower(b) {
                    break 'find_7 false;
                }
            }
            true
        }
    } else {
        'find_9: {
            for k in 0..needle.len() as u64 {
                if needle[k as usize] != line[at.wrapping_add(k) as usize] {
                    break 'find_9 false;
                }
            }
            true
        }
    }
}

/// True when `[start, end)` sits on `fzf` word boundaries on both sides: start/end of `line` or
/// an adjacent decoded unit outside Unicode General Category `L | N` (so `_`, punctuation,
/// whitespace, marks, symbols, and raw invalid UTF-8 bytes are boundaries).
#[inline]
pub(crate) fn is_boundary_span(line: &[u8], start: u64, end: u64) -> bool {
    if start > 0 {
        let lb: u8 = line[start.wrapping_sub(1) as usize];
        let prev_alnum: bool = if lb < 128 {
            rt::text::is_ascii_alnum(lb)
        } else {
            let ps: u64 = decode_utf8_prev(line, 0, start);
            is_alnum_unit(decode_utf8_unit(line, ps).code)
        };
        if prev_alnum {
            return false;
        }
    }
    if end < line.len() as u64 {
        let rb: u8 = line[end as usize];
        let next_alnum: bool = if rb < 128 {
            rt::text::is_ascii_alnum(rb)
        } else {
            is_alnum_unit(decode_utf8_unit(line, end).code)
        };
        if next_alnum {
            return false;
        }
    }
    true
}

/// Comparison key for a raw byte: ASCII-lowercased when `fold`, exact otherwise.
#[inline(always)]
pub(crate) fn ascii_key(b: u8, fold: bool) -> u8 {
    if fold { to_lower(b) } else { b }
}

/// Comparison key for a decoded `Unit.code`: simple case-folded when `fold`, exact otherwise.
#[inline(always)]
pub(crate) fn unit_key(code: u32, fold: bool) -> u32 {
    if fold { fold_unit(code) } else { code }
}

/// Checks if `needle` matches `line` starting at `at` on decoded UTF-8 unit boundaries (folded
/// when `fold`, exact otherwise), returning the matched end byte offset and mismatch count.
#[cold]
pub(crate) fn region_match_unicode(
    needle: &[u8],
    line: &[u8],
    at: u64,
    fold: bool,
) -> Option<AnchorHit> {
    let mut np: u64 = 0;
    let mut hp: u64 = at;
    let mut diff: u64 = 0;
    while np < needle.len() as u64 {
        if hp >= line.len() as u64 {
            return None;
        }
        let nu: Unit = decode_utf8_unit(needle, np);
        let hu: Unit = decode_utf8_unit(line, hp);
        if fold {
            if fold_unit(nu.code) != fold_unit(hu.code) {
                return None;
            }
            if nu.code != hu.code {
                diff = diff.wrapping_add(1);
            }
        } else if nu.code != hu.code {
            return None;
        }
        np = np.wrapping_add(nu.len);
        hp = hp.wrapping_add(hu.len);
    }
    Some(AnchorHit {
        start: at,
        end: hp,
        mismatches: diff,
    })
}

/// Cached per-term KMP slices backed by `Matcher.q_lps` and `Matcher.q_nf` (or owned by an `AnchorSlot`).
#[derive(Clone, Copy, Debug)]
pub(crate) struct TermPrep {
    pub(crate) fold: bool,
    pub(crate) is_ascii: bool,
    pub(crate) need_hay_ascii: bool,
    pub(crate) invalid_utf8: bool,
    pub(crate) trim: EdgeTrim,
    pub(crate) ascii_lps_off: u64,
    pub(crate) ascii_lps_len: u64,
    pub(crate) uni_nf_off: u64,
    pub(crate) uni_lps_off: u64,
    pub(crate) uni_len: u64,
}

#[cold]
pub(crate) fn build_ascii_lps(needle: &[u8], fold: bool, dst: &mut Vec<u64>) -> (u64, u64) {
    let off: u64 = dst.len() as u64;
    let n: u64 = needle.len() as u64;
    for _i in 0u64..n {
        dst.push(0);
    }
    let mut len: u64 = 0;
    let mut i: u64 = 1;
    while i < n {
        let c: u8 = ascii_key(needle[i as usize], fold);
        while len > 0 && ascii_key(needle[len as usize], fold) != c {
            len = dst[(off + len - 1) as usize];
        }
        if ascii_key(needle[len as usize], fold) == c {
            len += 1;
        }
        dst[(off + i) as usize] = len;
        i += 1;
    }
    (off, n)
}

#[cold]
pub(crate) fn build_unicode_kmp(
    needle: &[u8],
    fold: bool,
    nf_dst: &mut Vec<u32>,
    lps_dst: &mut Vec<u64>,
) -> (u64, u64, u64) {
    let nf_off: u64 = nf_dst.len() as u64;
    let mut np: u64 = 0;
    while np < needle.len() as u64 {
        let nu: Unit = decode_utf8_unit(needle, np);
        nf_dst.push(unit_key(nu.code, fold));
        np += nu.len;
    }
    let m: u64 = nf_dst.len() as u64 - nf_off;
    let lps_off: u64 = lps_dst.len() as u64;
    for _i in 0u64..m {
        lps_dst.push(0);
    }
    let mut len: u64 = 0;
    let mut i: u64 = 1;
    while i < m {
        let c: u32 = nf_dst[(nf_off + i) as usize];
        while len > 0 && nf_dst[(nf_off + len) as usize] != c {
            len = lps_dst[(lps_off + len - 1) as usize];
        }
        if nf_dst[(nf_off + len) as usize] == c {
            len += 1;
        }
        lps_dst[(lps_off + i) as usize] = len;
        i += 1;
    }
    (nf_off, lps_off, m)
}

#[cold]
pub(crate) fn run_unicode_kmp(
    hay: &[u8],
    needle: &[u8],
    from: u64,
    fold: bool,
    boundary: bool,
    nf: &[u32],
    lps: &[u64],
    starts: &mut Vec<u64>,
) -> Option<AnchorHit> {
    let m: u64 = nf.len() as u64;
    if (starts.len() as u64) < m {
        {
            let spare__ = m.wrapping_sub(starts.len() as u64);
            buf_reserve(starts, spare__)
        };
    }
    while (starts.len() as u64) < m {
        starts.push(0);
    }
    let mut head: u64 = 0;
    let mut matched: u64 = 0;
    let mut hp: u64 = from;
    while hp < hay.len() as u64 {
        let hu: Unit = decode_utf8_unit(hay, hp);
        let c: u32 = unit_key(hu.code, fold);
        while matched > 0 && nf[matched as usize] != c {
            let drop: u64 = matched.wrapping_sub(lps[matched.wrapping_sub(1) as usize]);
            head = head.wrapping_add(drop) % m;
            matched = lps[matched.wrapping_sub(1) as usize];
        }
        if nf[matched as usize] == c {
            starts[(head.wrapping_add(matched) % m) as usize] = hp;
            matched = matched.wrapping_add(1);
            if matched == m {
                let h_start: u64 = starts[head as usize];
                let h_end: u64 = hp.wrapping_add(hu.len);
                if !boundary || is_boundary_span(hay, h_start, h_end) {
                    return region_match_unicode(needle, hay, h_start, fold);
                }
                let drop: u64 = matched.wrapping_sub(lps[matched.wrapping_sub(1) as usize]);
                head = head.wrapping_add(drop) % m;
                matched = lps[matched.wrapping_sub(1) as usize];
            }
        }
        hp = hp.wrapping_add(hu.len);
    }
    None
}

pub(crate) fn find_unicode_hit_core(
    hay: &[u8],
    needle: &[u8],
    fold: bool,
    boundary: bool,
) -> (Option<AnchorHit>, u64) {
    if needle.is_empty() {
        return (None, (hay.len() as u64).wrapping_add(1));
    }
    let nu0: Unit = decode_utf8_unit(needle, 0);
    let want0: u32 = unit_key(nu0.code, fold);
    let budget: u64 = (hay.len() as u64).wrapping_add(64);
    let mut work: u64 = 0;
    let mut hp: u64 = 0;
    while hp < hay.len() as u64 {
        let hu: Unit = decode_utf8_unit(hay, hp);
        if unit_key(hu.code, fold) == want0 {
            let mut np: u64 = nu0.len;
            let mut qp: u64 = hp.wrapping_add(hu.len);
            let mut diff: u64 = if fold && hu.code != nu0.code { 1 } else { 0 };
            let mut ok: bool = true;
            while np < needle.len() as u64 {
                if qp >= hay.len() as u64 {
                    ok = false;
                    break;
                }
                let nu: Unit = decode_utf8_unit(needle, np);
                let qu: Unit = decode_utf8_unit(hay, qp);
                work = work.wrapping_add(1);
                if unit_key(nu.code, fold) != unit_key(qu.code, fold) {
                    ok = false;
                    break;
                }
                if fold && nu.code != qu.code {
                    diff = diff.wrapping_add(1);
                }
                np = np.wrapping_add(nu.len);
                qp = qp.wrapping_add(qu.len);
            }
            if ok && (!boundary || is_boundary_span(hay, hp, qp)) {
                return (
                    Some(AnchorHit {
                        start: hp,
                        end: qp,
                        mismatches: diff,
                    }),
                    (hay.len() as u64).wrapping_add(1),
                );
            }
            if work > budget {
                return (None, hp.wrapping_add(hu.len));
            }
        }
        hp = hp.wrapping_add(hu.len);
    }
    (None, (hay.len() as u64).wrapping_add(1))
}

#[cold]
pub(crate) fn find_unicode_hit_cached(
    m: &mut Matcher,
    tp: &mut TermPrep,
    hay: &[u8],
    needle: &[u8],
    fold: bool,
    boundary: bool,
    pre_nf: &[u32],
    pre_lps: &[u64],
) -> Option<AnchorHit> {
    let (hit, resume) = find_unicode_hit_core(hay, needle, fold, boundary);
    if resume > hay.len() as u64 {
        return hit;
    }
    if !pre_nf.is_empty() {
        return run_unicode_kmp(
            hay,
            needle,
            resume,
            fold,
            boundary,
            pre_nf,
            pre_lps,
            &mut m.q_starts,
        );
    }
    if tp.uni_len == 0 {
        let (no, lo, ml) = build_unicode_kmp(needle, fold, &mut m.q_nf, &mut m.q_lps);
        tp.uni_nf_off = no;
        tp.uni_lps_off = lo;
        tp.uni_len = ml;
    }
    let nfv = &m.q_nf[..];
    let lpsv = &m.q_lps[..];
    run_unicode_kmp(
        hay,
        needle,
        resume,
        fold,
        boundary,
        &nfv[tp.uni_nf_off as usize..(tp.uni_nf_off + tp.uni_len) as usize],
        &lpsv[tp.uni_lps_off as usize..(tp.uni_lps_off + tp.uni_len) as usize],
        &mut m.q_starts,
    )
}

/// Checks whether `needle` matches a suffix of `line` on decoded UTF-8 unit boundaries (folded
/// when `fold`, exact otherwise) in `O(needle.len)` time (walking back at most `4 * needle_units` bytes).
#[cold]
pub(crate) fn suffix_match_unicode(needle: &[u8], line: &[u8], fold: bool) -> Option<AnchorHit> {
    let mut nn: u64 = 0;
    let mut np: u64 = 0;
    while np < needle.len() as u64 {
        np = np.wrapping_add(decode_utf8_unit(needle, np).len);
        nn = nn.wrapping_add(1);
    }
    let max_back: u64 = nn.wrapping_mul(4);
    let mut scan: u64 = if line.len() as u64 > max_back {
        (line.len() as u64).wrapping_sub(max_back)
    } else {
        0
    };
    let mut adj: u64 = 0;
    while scan > 0 && adj < 3 && (line[scan as usize] & 0xC0) == 0x80 {
        scan = scan.wrapping_sub(1);
        adj = adj.wrapping_add(1);
    }
    let mut count: u64 = 0;
    let mut hp: u64 = scan;
    while hp < line.len() as u64 {
        count = count.wrapping_add(1);
        hp = hp.wrapping_add(decode_utf8_unit(line, hp).len);
    }
    if count < nn {
        return None;
    }
    let skip: u64 = count.wrapping_sub(nn);
    let mut start: u64 = scan;
    let mut s_i: u64 = 0;
    while s_i < skip {
        start = start.wrapping_add(decode_utf8_unit(line, start).len);
        s_i = s_i.wrapping_add(1);
    }
    let hit: AnchorHit = region_match_unicode(needle, line, start, fold)?;
    if hit.end == line.len() as u64 {
        Some(hit)
    } else {
        None
    }
}

pub(crate) fn find_fold_ascii_core(
    hay: &[u8],
    needle: &[u8],
    boundary: bool,
    check_ascii: bool,
) -> (Option<u64>, u64) {
    let n: u64 = needle.len() as u64;
    let h: u64 = hay.len() as u64;
    if n == 0 || n > h {
        return (None, h.wrapping_add(1));
    }
    let r0: u8 = needle[0];
    let rl: u8 = needle[n.wrapping_sub(1) as usize];
    if h >= 16 && h <= 64 {
        let l0: u8 = r0 | 32;
        let a0: bool = is_lower(l0);
        let ll: u8 = rl | 32;
        let al: bool = is_lower(ll);
        let mut cands: u64 = if h >= 32 {
            let shift: u64 = h.wrapping_sub(32);
            let v0 = U8x32::load(hay, 0);
            let v1 = U8x32::load(hay, shift as usize);
            if check_ascii && vecs_have_non_ascii_32(v0, v1) {
                return (None, u64::MAX);
            }
            let v0l = v0 | U8x32::splat(32u8);
            let v1l = v1 | U8x32::splat(32u8);
            let m0: u64 = mask32_pre(v0, v1, v0l, v1l, shift, r0, l0, a0);
            if n == 1 || m0 == 0 {
                m0
            } else {
                m0 & mask32_pre(v0, v1, v0l, v1l, shift, rl, ll, al)
                    .wrapping_shr(n.wrapping_sub(1) as u32)
            }
        } else {
            let shift: u64 = h.wrapping_sub(16);
            let v0 = U8x16::load(hay, 0);
            let v1 = U8x16::load(hay, shift as usize);
            if check_ascii && vecs_have_non_ascii_16(v0, v1) {
                return (None, u64::MAX);
            }
            let v0l = v0 | U8x16::splat(32u8);
            let v1l = v1 | U8x16::splat(32u8);
            let m0: u64 = mask16_pre(v0, v1, v0l, v1l, shift, r0, l0, a0);
            if n == 1 || m0 == 0 {
                m0
            } else {
                m0 & mask16_pre(v0, v1, v0l, v1l, shift, rl, ll, al)
                    .wrapping_shr(n.wrapping_sub(1) as u32)
            }
        };
        while cands != 0 {
            let at: u64 = cands.trailing_zeros() as u64;
            cands &= cands.wrapping_sub(1);
            if n <= 2 {
                if !boundary || is_boundary_span(hay, at, at.wrapping_add(n)) {
                    return (Some(at), h.wrapping_add(1));
                }
            } else {
                let mut k: u64 = 1;
                while k.wrapping_add(1) < n
                    && to_lower(hay[at.wrapping_add(k) as usize]) == to_lower(needle[k as usize])
                {
                    k = k.wrapping_add(1);
                }
                if k.wrapping_add(1) == n
                    && (!boundary || is_boundary_span(hay, at, at.wrapping_add(n)))
                {
                    return (Some(at), h.wrapping_add(1));
                }
            }
        }
        return (None, h.wrapping_add(1));
    }
    let l0: u8 = r0 | 32;
    let a0: bool = is_lower(l0);
    let ll: u8 = rl | 32;
    let al: bool = is_lower(ll);
    let last: u8 = if al { ll } else { rl };
    let limit: u64 = h.wrapping_sub(n).wrapping_add(1);
    let budget: u64 = h.wrapping_add(64);
    let mut work: u64 = 0;
    let mut p: u64 = 0;
    if n >= 2 && limit >= 32 {
        let w0: u8 = if a0 { l0 } else { r0 };
        let span_off: u64 = n.wrapping_sub(1);
        let simd_end: u64 = limit.wrapping_sub(32);
        while p <= simd_end {
            let v0 = U8x32::load(hay, p as usize);
            let vl = U8x32::load(hay, p.wrapping_add(span_off) as usize);
            let m0: u32 = if a0 {
                (v0 | U8x32::splat(32u8)).eq(U8x32::splat(w0)).bitmask()
            } else {
                v0.eq(U8x32::splat(w0)).bitmask()
            };
            let ml: u32 = if al {
                (vl | U8x32::splat(32u8)).eq(U8x32::splat(last)).bitmask()
            } else {
                vl.eq(U8x32::splat(last)).bitmask()
            };
            let mut cands: u32 = m0 & ml;
            while cands != 0 {
                let at: u64 = p.wrapping_add(cands.trailing_zeros() as u32 as u64);
                cands &= cands.wrapping_sub(1);
                let mut k: u64 = 1;
                while k < span_off
                    && to_lower(hay[at.wrapping_add(k) as usize]) == to_lower(needle[k as usize])
                {
                    k = k.wrapping_add(1);
                }
                if k == span_off && (!boundary || is_boundary_span(hay, at, at.wrapping_add(n))) {
                    return (Some(at), h.wrapping_add(1));
                }
                work = work.wrapping_add(k);
                if work > budget {
                    return (None, at.wrapping_add(1));
                }
            }
            p = p.wrapping_add(32);
        }
        if p < limit {
            let v0 = U8x32::load(hay, simd_end as usize);
            let vl = U8x32::load(hay, simd_end.wrapping_add(span_off) as usize);
            let m0: u32 = if a0 {
                (v0 | U8x32::splat(32u8)).eq(U8x32::splat(w0)).bitmask()
            } else {
                v0.eq(U8x32::splat(w0)).bitmask()
            };
            let ml: u32 = if al {
                (vl | U8x32::splat(32u8)).eq(U8x32::splat(last)).bitmask()
            } else {
                vl.eq(U8x32::splat(last)).bitmask()
            };
            let mut cands: u32 = m0 & ml;
            while cands != 0 {
                let at: u64 = simd_end.wrapping_add(cands.trailing_zeros() as u32 as u64);
                cands &= cands.wrapping_sub(1);
                let mut k: u64 = 1;
                while k < span_off
                    && to_lower(hay[at.wrapping_add(k) as usize]) == to_lower(needle[k as usize])
                {
                    k = k.wrapping_add(1);
                }
                if k == span_off && (!boundary || is_boundary_span(hay, at, at.wrapping_add(n))) {
                    return (Some(at), h.wrapping_add(1));
                }
                work = work.wrapping_add(k);
                if work > budget {
                    return (None, at.wrapping_add(1));
                }
            }
            return (None, h.wrapping_add(1));
        }
    }
    while p < limit {
        let at: u64 = if a0 {
            find_byte_fast(hay, p, limit, l0, true)
        } else {
            find_byte_fast(hay, p, limit, r0, false)
        };
        if at >= limit {
            return (None, h.wrapping_add(1));
        }
        if n == 1 {
            if !boundary || is_boundary_span(hay, at, at.wrapping_add(1)) {
                return (Some(at), h.wrapping_add(1));
            }
            p = at.wrapping_add(1);
            continue;
        }
        if to_lower(hay[at.wrapping_add(n).wrapping_sub(1) as usize]) == last {
            let mut k: u64 = 1;
            while k.wrapping_add(1) < n
                && to_lower(hay[at.wrapping_add(k) as usize]) == to_lower(needle[k as usize])
            {
                k = k.wrapping_add(1);
            }
            if k.wrapping_add(1) == n
                && (!boundary || is_boundary_span(hay, at, at.wrapping_add(n)))
            {
                return (Some(at), h.wrapping_add(1));
            }
            work = work.wrapping_add(k);
            if work > budget {
                return (None, at.wrapping_add(1));
            }
        }
        p = at.wrapping_add(1);
    }
    (None, h.wrapping_add(1))
}

/// Maximum byte length of a case-sensitive needle scanned with `std.bytes.find`; longer needles
/// route directly to byte KMP so near-miss verification cannot scale quadratically.
pub(crate) const EXACT_KMP_CUT: u64 = 64;

#[inline]
pub(crate) fn find_exact_ascii_core(
    hay: &[u8],
    needle: &[u8],
    boundary: bool,
) -> (Option<u64>, u64) {
    let n: u64 = needle.len() as u64;
    let l: u64 = hay.len() as u64;
    if n == 0 || n > l {
        return (None, l.wrapping_add(1));
    }
    if n > EXACT_KMP_CUT {
        return (None, 0);
    }
    if !boundary {
        let at: u64 = rt::bytes::find(hay, 0, l, needle);
        if at < l {
            return (Some(at), l.wrapping_add(1));
        }
        return (None, l.wrapping_add(1));
    }
    let limit: u64 = l.wrapping_sub(n).wrapping_add(1);
    let budget: u64 = l.wrapping_add(64);
    let mut work: u64 = 0;
    let mut p: u64 = 0;
    while p < limit {
        let at: u64 = rt::bytes::find(hay, p, l, needle);
        if at >= l {
            return (None, l.wrapping_add(1));
        }
        if is_boundary_span(hay, at, at.wrapping_add(n)) {
            return (Some(at), l.wrapping_add(1));
        }
        work = work.wrapping_add(n);
        if work > budget {
            return (None, at.wrapping_add(1));
        }
        p = at.wrapping_add(1);
    }
    (None, l.wrapping_add(1))
}

/// Linear-time byte KMP search (ASCII-folded when `fold`, exact otherwise) starting at byte
/// `from` of `hay`, requiring word boundaries on both edges when `boundary` is true.
#[cold]
pub(crate) fn run_ascii_kmp(
    hay: &[u8],
    needle: &[u8],
    from: u64,
    fold: bool,
    boundary: bool,
    lps: &[u64],
) -> Option<u64> {
    let n: u64 = needle.len() as u64;
    let mut matched: u64 = 0;
    let mut j: u64 = from;
    while j < hay.len() as u64 {
        let c: u8 = ascii_key(hay[j as usize], fold);
        while matched > 0 && ascii_key(needle[matched as usize], fold) != c {
            matched = lps[matched.wrapping_sub(1) as usize];
        }
        if ascii_key(needle[matched as usize], fold) == c {
            matched = matched.wrapping_add(1);
            if matched == n {
                let at: u64 = j.wrapping_add(1).wrapping_sub(n);
                if !boundary || is_boundary_span(hay, at, j.wrapping_add(1)) {
                    return Some(at);
                }
                matched = lps[matched.wrapping_sub(1) as usize];
            }
        }
        j = j.wrapping_add(1);
    }
    None
}

#[cold]
pub(crate) fn find_ascii_kmp_cached(
    m: &mut Matcher,
    tp: &mut TermPrep,
    hay: &[u8],
    needle: &[u8],
    from: u64,
    boundary: bool,
    pre_lps: &[u64],
) -> Option<u64> {
    if !pre_lps.is_empty() {
        return run_ascii_kmp(hay, needle, from, tp.fold, boundary, pre_lps);
    }
    if tp.ascii_lps_len == 0 {
        let (off, nl) = build_ascii_lps(needle, tp.fold, &mut m.q_lps);
        tp.ascii_lps_off = off;
        tp.ascii_lps_len = nl;
    }
    let lv = &m.q_lps[..];
    run_ascii_kmp(
        hay,
        needle,
        from,
        tp.fold,
        boundary,
        &lv[tp.ascii_lps_off as usize..tp.ascii_lps_off.wrapping_add(tp.ascii_lps_len) as usize],
    )
}

pub(crate) fn find_fold_ascii_cached(
    m: &mut Matcher,
    tp: &mut TermPrep,
    hay: &[u8],
    needle: &[u8],
    boundary: bool,
    pre_lps: &[u64],
) -> Option<u64> {
    let (hit, resume) = find_fold_ascii_core(hay, needle, boundary, false);
    if resume > hay.len() as u64 {
        hit
    } else {
        find_ascii_kmp_cached(m, tp, hay, needle, resume, boundary, pre_lps)
    }
}

/// Cached case-sensitive counterpart of `find_fold_ascii_cached`; caller guarantees `!tp.fold`.
#[inline]
pub(crate) fn find_exact_ascii_cached(
    m: &mut Matcher,
    tp: &mut TermPrep,
    hay: &[u8],
    needle: &[u8],
    boundary: bool,
    pre_lps: &[u64],
) -> Option<u64> {
    let (hit, resume) = find_exact_ascii_core(hay, needle, boundary);
    if resume > hay.len() as u64 {
        hit
    } else {
        find_ascii_kmp_cached(m, tp, hay, needle, resume, boundary, pre_lps)
    }
}

/// Self-contained prepared anchor for repeated anchored searches. Owns its needle bytes,
/// precomputed classification flags, and eager KMP fallback tables (for needles longer than
/// `EXACT_KMP_CUT`), so it remains valid across lines, [[Matcher.rank_lines]] calls, and distinct
/// [[Matcher]] instances without invalidation.
#[derive(Clone, Debug)]
pub struct AnchorSlot {
    pub(crate) needle: Vec<u8>,
    pub(crate) tp: TermPrep,
    pub(crate) lps: Vec<u64>,
    pub(crate) uni_nf: Vec<u32>,
}

#[inline]
pub(crate) fn make_term_prep(needle: &[u8], fold: bool) -> TermPrep {
    let flags: u8 = scan_needle_flags(needle);
    let is_ascii: bool = (flags & 1) == 0;
    let need_hay_ascii: bool = fold && is_ascii && (flags & 4) != 0;
    let invalid_utf8: bool = !fold && !is_ascii && !rt::bytes::is_valid_utf8(needle);
    TermPrep {
        fold,
        is_ascii,
        need_hay_ascii,
        invalid_utf8,
        trim: EdgeTrim::Keep,
        ascii_lps_off: 0,
        ascii_lps_len: 0,
        uni_nf_off: 0,
        uni_lps_off: 0,
        uni_len: 0,
    }
}

impl AnchorSlot {
    /// Prepares a reusable [[AnchorSlot]] for `needle` (folded when `fold` is [[CaseFold.Fold]]).
    /// Needles longer than `EXACT_KMP_CUT` build their KMP tables once here so repeated searches
    /// never rebuild them; shorter needles skip eager KMP allocation and reuse the caller's
    /// [[Matcher]] scratch only if a candidate exceeds the fast-scan budget.
    pub fn new(needle: &[u8], fold: CaseFold) -> AnchorSlot {
        let mut tp: TermPrep = make_term_prep(needle, matches!(fold, CaseFold::Fold));
        if needle.is_empty() {
            return AnchorSlot {
                needle: Vec::new(),
                tp,
                lps: Vec::new(),
                uni_nf: Vec::new(),
            };
        }
        let mut owned: Vec<u8> = Vec::with_capacity(needle.len());
        owned.extend_from_slice(needle);
        let mut lps: Vec<u64> = Vec::new();
        let mut uni_nf: Vec<u32> = Vec::new();
        if needle.len() as u64 > EXACT_KMP_CUT {
            let need_ascii: bool = if tp.fold {
                tp.is_ascii
            } else {
                !tp.invalid_utf8
            };
            let need_uni: bool = if tp.fold {
                !tp.is_ascii || tp.need_hay_ascii
            } else {
                tp.invalid_utf8
            };
            if need_ascii {
                let (off, nl) = build_ascii_lps(needle, tp.fold, &mut lps);
                tp.ascii_lps_off = off;
                tp.ascii_lps_len = nl;
            }
            if need_uni {
                let (no, lo, ml) = build_unicode_kmp(needle, tp.fold, &mut uni_nf, &mut lps);
                tp.uni_nf_off = no;
                tp.uni_lps_off = lo;
                tp.uni_len = ml;
            }
        }
        AnchorSlot {
            needle: owned,
            tp,
            lps,
            uni_nf,
        }
    }
}

/// The one pure-ASCII anchored search: no Unicode prescan, using `pre_lps` when supplied or
/// reusing `m.q_lps` via `tp` whenever a needle exceeds `EXACT_KMP_CUT` or trips the near-miss
/// budget.
#[inline]
pub(crate) fn anchor_hit_ascii_with(
    m: &mut Matcher,
    tp: &mut TermPrep,
    needle: &[u8],
    line: &[u8],
    anchor: Anchor,
    need_diff: bool,
    pre_lps: &[u64],
) -> Option<AnchorHit> {
    let n: u64 = needle.len() as u64;
    let l: u64 = line.len() as u64;
    if n == 0 || n > l {
        return None;
    }
    let fold: bool = tp.fold;
    let at: u64 = match anchor {
        Anchor::Whole => {
            if n == l && region_eq(needle, line, 0, fold) {
                0
            } else {
                return None;
            }
        }
        Anchor::Prefix => {
            if region_eq(needle, line, 0, fold) {
                0
            } else {
                return None;
            }
        }
        Anchor::Suffix => {
            if region_eq(needle, line, l.wrapping_sub(n), fold) {
                l.wrapping_sub(n)
            } else {
                return None;
            }
        }
        Anchor::Exact => {
            if fold {
                find_fold_ascii_cached(m, tp, line, needle, false, pre_lps)?
            } else {
                find_exact_ascii_cached(m, tp, line, needle, false, pre_lps)?
            }
        }
        Anchor::Boundary => {
            if fold {
                find_fold_ascii_cached(m, tp, line, needle, true, pre_lps)?
            } else {
                find_exact_ascii_cached(m, tp, line, needle, true, pre_lps)?
            }
        }
    };
    let diff: u64 = if need_diff && fold {
        count_ascii_case_diff(needle, line, at)
    } else {
        0
    };
    Some(AnchorHit {
        start: at,
        end: at.wrapping_add(n),
        mismatches: diff,
    })
}

/// The one anchored score; n is the needle length, not the (possibly wider) hit span.
#[inline]
pub(crate) fn anchor_hit_score(line: &[u8], h: AnchorHit, n: u64) -> i64 {
    let consec: i64 = BONUS_CONSECUTIVE.wrapping_mul(n.wrapping_sub(1) as i64);
    let bon: i64 = boundary_bonus(line, h.start);
    ANCHOR_BONUS
        .wrapping_add(SCORE_MATCH.wrapping_mul(n as i64))
        .wrapping_add(consec)
        .wrapping_add(bon)
        .wrapping_sub(PENALTY_CASE.wrapping_mul(h.mismatches as i64))
}

/// Minimum haystack byte length that can match an `n`-byte needle under `tp`.
/// Simple case folding maps 1 scalar to 1 scalar; only `ſ` (2B -> `s`) and `K` (3B -> `k`)
/// shrink to ASCII, so unfolded or pure-ASCII needles need at least `n` bytes while folded
/// non-ASCII needles need at least `ceil(n / 3)` bytes.
#[inline]
pub(crate) fn folded_min_len(tp: TermPrep, n: u64) -> u64 {
    if !tp.fold || tp.is_ascii || n == 0 {
        n
    } else {
        (n - 1) / 3 + 1
    }
}

/// Checks ASCII-ness only over the byte region inspected by `anchor` (`0..n` for `Prefix`,
/// `len - n..len` for `Suffix`, full `line` only when `len == n` for `Whole`), avoiding full-line
/// scans when a folded ASCII needle containing `s`/`k` is anchored to a line edge.
#[inline]
pub(crate) fn anchor_region_ascii(line: &[u8], n: u64, anchor: Anchor) -> bool {
    let l: u64 = line.len() as u64;
    let sub = match anchor {
        Anchor::Prefix => &line[..l.min(n) as usize],
        Anchor::Suffix => {
            if rt::bytes::is_ascii(&line[(l - l.min(n)) as usize..l as usize]) {
                return true;
            }
            &line[(l - l.min(n + 2)) as usize..l as usize]
        }
        Anchor::Whole => {
            if l == n {
                line
            } else {
                return false;
            }
        }
        Anchor::Exact | Anchor::Boundary => line,
    };
    rt::bytes::is_ascii(sub) || !hay_has_sk_slow(sub, n)
}

/// Whether an anchored match must use the UTF-8 scalar path instead of the byte fast path.
#[inline]
pub(crate) fn anchor_needs_unicode(tp: TermPrep, line_ascii: bool) -> bool {
    if tp.fold {
        !tp.is_ascii || (tp.need_hay_ascii && !line_ascii)
    } else {
        tp.invalid_utf8
    }
}

/// The one general anchored search (Unicode or ASCII), using prebuilt KMP slices when supplied or
/// reusing `m`'s KMP scratch via `tp`.
#[inline]
pub(crate) fn anchor_hit_with(
    m: &mut Matcher,
    tp: &mut TermPrep,
    needle: &[u8],
    line: &[u8],
    line_ascii: bool,
    anchor: Anchor,
    need_diff: bool,
    pre_ascii_lps: &[u64],
    pre_uni_nf: &[u32],
    pre_uni_lps: &[u64],
) -> Option<AnchorHit> {
    let n: u64 = needle.len() as u64;
    let l: u64 = line.len() as u64;
    let fold: bool = tp.fold;
    if n == 0 || folded_min_len(*tp, n) > l {
        return None;
    }
    if anchor_needs_unicode(*tp, line_ascii) {
        return match anchor {
            Anchor::Whole => {
                let h: AnchorHit = region_match_unicode(needle, line, 0, fold)?;
                if h.end == l { Some(h) } else { None }
            }
            Anchor::Prefix => region_match_unicode(needle, line, 0, fold),
            Anchor::Suffix => suffix_match_unicode(needle, line, fold),
            Anchor::Exact => {
                find_unicode_hit_cached(m, tp, line, needle, fold, false, pre_uni_nf, pre_uni_lps)
            }
            Anchor::Boundary => {
                find_unicode_hit_cached(m, tp, line, needle, fold, true, pre_uni_nf, pre_uni_lps)
            }
        };
    }
    anchor_hit_ascii_with(m, tp, needle, line, anchor, need_diff, pre_ascii_lps)
}

impl Matcher {
    #[cold]
    pub(crate) fn slot_hit_unicode(
        &mut self,
        slot: &AnchorSlot,
        line: &[u8],
        anchor: Anchor,
        need_diff: bool,
    ) -> Option<AnchorHit> {
        let needle = &slot.needle[..];
        let mut tp: TermPrep = slot.tp;
        let lv = &slot.lps[..];
        let nfv = &slot.uni_nf[..];
        let pre_ascii =
            &lv[tp.ascii_lps_off as usize..(tp.ascii_lps_off + tp.ascii_lps_len) as usize];
        let pre_uni_nf = &nfv[tp.uni_nf_off as usize..(tp.uni_nf_off + tp.uni_len) as usize];
        let pre_uni_lps = &lv[tp.uni_lps_off as usize..(tp.uni_lps_off + tp.uni_len) as usize];
        let saved_lps: u64 = self.q_lps.len() as u64;
        let saved_nf: u64 = self.q_nf.len() as u64;
        let hit: Option<AnchorHit> = anchor_hit_with(
            self,
            &mut tp,
            needle,
            line,
            false,
            anchor,
            need_diff,
            pre_ascii,
            pre_uni_nf,
            pre_uni_lps,
        );
        if self.q_lps.len() as u64 != saved_lps {
            self.q_lps.truncate(saved_lps as usize);
        }
        if self.q_nf.len() as u64 != saved_nf {
            self.q_nf.truncate(saved_nf as usize);
        }
        hit
    }
}

impl Matcher {
    #[inline]
    pub(crate) fn slot_hit(
        &mut self,
        slot: &AnchorSlot,
        line: &[u8],
        anchor: Anchor,
        need_diff: bool,
    ) -> Option<AnchorHit> {
        let needle = &slot.needle[..];
        let n: u64 = needle.len() as u64;
        if n == 0 {
            return None;
        }
        let mut tp: TermPrep = slot.tp;
        let l: u64 = line.len() as u64;
        if l < folded_min_len(tp, n) {
            return None;
        }
        if tp.is_ascii
            && tp.fold
            && !tp.invalid_utf8
            && l >= 16
            && l <= 64
            && (matches!(anchor, Anchor::Exact) || matches!(anchor, Anchor::Boundary))
        {
            let (h0, res) = find_fold_ascii_core(
                line,
                needle,
                matches!(anchor, Anchor::Boundary),
                tp.need_hay_ascii,
            );
            if res > l && res != u64::MAX {
                let at: u64 = h0?;
                return Some(AnchorHit {
                    start: at,
                    end: at + n,
                    mismatches: if need_diff {
                        count_ascii_case_diff(needle, line, at)
                    } else {
                        0
                    },
                });
            }
        }
        let line_ascii: bool = !tp.need_hay_ascii || anchor_region_ascii(line, n, anchor);
        if anchor_needs_unicode(tp, line_ascii) {
            return self.slot_hit_unicode(slot, line, anchor, need_diff);
        }
        let lv = &slot.lps[..];
        let pre_lps =
            &lv[tp.ascii_lps_off as usize..(tp.ascii_lps_off + tp.ascii_lps_len) as usize];
        let saved_lps: u64 = self.q_lps.len() as u64;
        let hit: Option<AnchorHit> =
            anchor_hit_ascii_with(self, &mut tp, needle, line, anchor, need_diff, pre_lps);
        if self.q_lps.len() as u64 != saved_lps {
            self.q_lps.truncate(saved_lps as usize);
        }
        hit
    }
}

impl Matcher {
    /// Anchored matched byte span `[start, end)` using `slot`'s owned needle and prebuilt KMP tables.
    /// For `Anchor.Exact` and `Anchor.Boundary`, returns the earliest match (not the highest-scoring
    /// occurrence). Returns `None` when `slot`'s needle is empty or absent.
    #[inline]
    pub fn anchored_span(
        &mut self,
        slot: &AnchorSlot,
        line: &[u8],
        anchor: Anchor,
    ) -> Option<ByteSpan> {
        let h: AnchorHit = self.slot_hit(slot, line, anchor, false)?;
        Some(ByteSpan {
            start: h.start,
            end: h.end,
        })
    }
}

impl Matcher {
    /// Anchored score using `slot`'s owned needle and prebuilt KMP tables (shared with `bfzf`).
    /// For `Anchor.Exact` and `Anchor.Boundary`, scores the earliest match (not the highest-scoring
    /// occurrence). Returns `None` when `slot`'s needle is empty or absent.
    #[inline]
    pub fn anchored_score(
        &mut self,
        slot: &AnchorSlot,
        line: &[u8],
        anchor: Anchor,
    ) -> Option<i64> {
        let h: AnchorHit = self.slot_hit(slot, line, anchor, true)?;
        Some(anchor_hit_score(line, h, slot.needle.len() as u64))
    }
}

#[inline]
pub(crate) fn anchor_hit_oneshot(
    needle: &[u8],
    line: &[u8],
    fold: bool,
    anchor: Anchor,
    need_diff: bool,
) -> Option<AnchorHit> {
    if needle.is_empty() || (!fold && needle.len() > line.len()) {
        return None;
    }
    let mut m: Matcher = Matcher::new(CaseMode::Sensitive);
    let mut tp: TermPrep = make_term_prep(needle, fold);
    if (line.len() as u64) < folded_min_len(tp, needle.len() as u64) {
        return None;
    }
    let line_ascii: bool =
        !tp.need_hay_ascii || anchor_region_ascii(line, needle.len() as u64, anchor);
    let no_lps: [u64; 0] = [];
    let no_nf: [u32; 0] = [];
    anchor_hit_with(
        &mut m, &mut tp, needle, line, line_ascii, anchor, need_diff, &no_lps, &no_nf, &no_lps,
    )
}

/// Where `needle` first sits in `line` as a literal, folded as `mode` asks: the earliest
/// occurrence's byte offset, or `None` when `needle` is empty or absent.
pub fn exact_at(needle: &str, line: &str, mode: CaseMode) -> Option<u64> {
    let h: AnchorHit = anchor_hit_oneshot(
        needle.as_bytes(),
        line.as_bytes(),
        matches!(fold_of(mode, needle.as_bytes()), CaseFold::Fold),
        Anchor::Exact,
        false,
    )?;
    Some(h.start)
}

/// One-shot anchored score for `needle` in `line`, or `None` when empty or absent in that shape.
/// For `Anchor.Exact` and `Anchor.Boundary`, scores the earliest match (not the highest-scoring
/// occurrence). Repeated callers should prepare an [[AnchorSlot]] and call [[Matcher.anchored_score]].
pub fn anchored(needle: &str, line: &str, mode: CaseMode, anchor: Anchor) -> Option<i64> {
    if needle.is_empty() {
        return None;
    }
    let h: AnchorHit = anchor_hit_oneshot(
        needle.as_bytes(),
        line.as_bytes(),
        matches!(fold_of(mode, needle.as_bytes()), CaseFold::Fold),
        anchor,
        true,
    )?;
    Some(anchor_hit_score(line.as_bytes(), h, needle.len() as u64))
}

#[inline]
pub(crate) fn anchored_prepared(
    m: &mut Matcher,
    tp: &mut TermPrep,
    needle: &[u8],
    line: &[u8],
    line_ascii: bool,
    anchor: Anchor,
    want_score: bool,
) -> Option<i64> {
    let no_lps: [u64; 0] = [];
    let no_nf: [u32; 0] = [];
    let h: AnchorHit = anchor_hit_with(
        m, tp, needle, line, line_ascii, anchor, want_score, &no_lps, &no_nf, &no_lps,
    )?;
    if want_score {
        Some(anchor_hit_score(line, h, needle.len() as u64))
    } else {
        Some(0)
    }
}

#[inline]
pub(crate) fn term_score(
    m: &mut Matcher,
    t: &Term,
    tp: &mut TermPrep,
    line: &[u8],
    line_ascii: bool,
) -> Option<i64> {
    let want_score: bool = !t.negate;
    if t.negate && matches!(t.kind, TermKind::Fuzzy) {
        let matched: bool = if tp.is_ascii {
            is_subseq_ascii_needle(
                t.text.as_bytes(),
                line,
                tp.fold,
                tp.need_hay_ascii && !line_ascii,
            )
        } else {
            matches!(
                forward_scan_unicode(t.text.as_bytes(), line, tp.fold),
                Some(..)
            )
        };
        return if matched { None } else { Some(0) };
    }
    let hit: Option<i64> = match t.kind {
        TermKind::Fuzzy => {
            if tp.is_ascii {
                if tp.need_hay_ascii && !line_ascii {
                    score_sk_fallback(m, t.text.as_bytes(), line, MatchGoal::Score)
                } else {
                    score_ascii_needle(m, t.text.as_bytes(), line, tp.fold, false)
                }
            } else {
                score_unicode_only(m, t.text.as_bytes(), line, tp.fold)
            }
        }
        TermKind::Exact => anchored_prepared(
            m,
            tp,
            t.text.as_bytes(),
            line,
            line_ascii,
            Anchor::Exact,
            want_score,
        ),
        TermKind::Boundary => anchored_prepared(
            m,
            tp,
            t.text.as_bytes(),
            line,
            line_ascii,
            Anchor::Boundary,
            want_score,
        ),
        TermKind::Prefix => anchored_prepared(
            m,
            tp,
            t.text.as_bytes(),
            line,
            line_ascii,
            Anchor::Prefix,
            want_score,
        ),
        TermKind::Suffix => anchored_prepared(
            m,
            tp,
            t.text.as_bytes(),
            line,
            line_ascii,
            Anchor::Suffix,
            want_score,
        ),
        TermKind::Whole => anchored_prepared(
            m,
            tp,
            t.text.as_bytes(),
            line,
            line_ascii,
            Anchor::Whole,
            want_score,
        ),
    };
    if t.negate {
        match hit {
            Some(_) => None,
            None => Some(0),
        }
    } else {
        hit
    }
}

pub(crate) const TERM_TIERS: u64 = 5;

pub(crate) fn term_tier(t: &Term) -> u8 {
    if !t.negate {
        match t.kind {
            TermKind::Whole => 0,
            TermKind::Prefix => 0,
            TermKind::Suffix => 0,
            TermKind::Boundary => 1,
            TermKind::Exact => 1,
            TermKind::Fuzzy => 4,
        }
    } else if matches!(t.kind, TermKind::Fuzzy) {
        3
    } else {
        2
    }
}

/// Stable counting sort of `terms` indices by [[term_tier]] (`0..TERM_TIERS`) in `O(terms.len())`.
pub(crate) fn term_order_by_tier(terms: &[Term]) -> Vec<u64> {
    let nt: u64 = terms.len() as u64;
    if nt == 0 {
        return Vec::new();
    }
    let mut counts: [u64; 5] = [0u64; 5];
    for ti in 0u64..nt {
        let raw_t: u64 = term_tier(&terms[ti as usize]) as u64;
        let kt: u64 = if raw_t < TERM_TIERS {
            raw_t
        } else {
            TERM_TIERS - 1
        };
        counts[kt as usize] = counts[kt as usize] + 1;
    }
    let mut offsets: [u64; 5] = [0u64; 5];
    for k in 1u64..TERM_TIERS {
        offsets[k as usize] = offsets[(k - 1) as usize] + counts[(k - 1) as usize];
    }
    let mut order: Vec<u64> = vec![0; nt as usize];
    for ti in 0u64..nt {
        let raw_t: u64 = term_tier(&terms[ti as usize]) as u64;
        let kt: u64 = if raw_t < TERM_TIERS {
            raw_t
        } else {
            TERM_TIERS - 1
        };
        let dst: u64 = offsets[kt as usize];
        order[dst as usize] = ti;
        offsets[kt as usize] = dst + 1;
    }
    order
}

/// Which edges of a candidate line `rank_lines` trims before matching an anchored query term.
#[derive(Clone, Copy, Debug)]
pub(crate) enum EdgeTrim {
    Keep,
    Left,
    Right,
    Both,
}

/// Byte width of a Unicode `White_Space` scalar starting at `bytes[at]` inside `bytes[..limit]`,
/// or `None` for non-whitespace or invalid UTF-8.
#[inline]
pub(crate) fn whitespace_width_at(bytes: &[u8], at: u64, limit: u64) -> Option<u64> {
    if at >= limit {
        return None;
    }
    let b: u8 = bytes[at as usize];
    if b < 128 {
        return if rt::bytes::is_space(b) {
            Some(1)
        } else {
            None
        };
    }
    let u: Unit = decode_utf8_unit(bytes, at);
    if (u.code & RAW_BYTE_TAG) != 0 || u.len > limit - at {
        return None;
    }
    let c: u32 = char::from_u32(u.code).map(u32::from)?;
    if rt::text::is_whitespace(c) {
        Some(u.len)
    } else {
        None
    }
}

/// Byte width of a Unicode `White_Space` scalar ending immediately before `hi` (exclusive) inside
/// `bytes[lo..hi]`, or `None` for non-whitespace or invalid UTF-8.
#[inline]
pub(crate) fn whitespace_width_before(bytes: &[u8], lo: u64, hi: u64) -> Option<u64> {
    if hi <= lo {
        return None;
    }
    let last: u8 = bytes[(hi - 1) as usize];
    if last < 128 {
        return if rt::bytes::is_space(last) {
            Some(1)
        } else {
            None
        };
    }
    let start: u64 = decode_utf8_prev(bytes, lo, hi);
    let u: Unit = decode_utf8_unit(bytes, start);
    if (u.code & RAW_BYTE_TAG) != 0 || start + u.len != hi {
        return None;
    }
    let c: u32 = char::from_u32(u.code).map(u32::from)?;
    if rt::text::is_whitespace(c) {
        Some(u.len)
    } else {
        None
    }
}

/// Edge trimming for a query term: trims leading Unicode `White_Space` for `Prefix`/`Whole` and
/// trailing for `Suffix`/`Whole`, disabling trimming only on an edge where `needle` itself starts
/// or ends with whitespace (matching `fzf`).
#[inline]
pub(crate) fn edge_trim_of(kind: TermKind, needle: &[u8]) -> EdgeTrim {
    let n: u64 = needle.len() as u64;
    if n == 0 {
        return EdgeTrim::Keep;
    }
    let left: bool = matches!(kind, TermKind::Prefix | TermKind::Whole)
        && matches!(whitespace_width_at(needle, 0, n), None);
    let right: bool = matches!(kind, TermKind::Suffix | TermKind::Whole)
        && matches!(whitespace_width_before(needle, 0, n), None);
    if left && right {
        EdgeTrim::Both
    } else if left {
        EdgeTrim::Left
    } else if right {
        EdgeTrim::Right
    } else {
        EdgeTrim::Keep
    }
}

/// Subslice of `line` with the edges selected by `trim` stripped of Unicode `White_Space`.
#[inline]
pub(crate) fn trim_anchor_line(line: &[u8], trim: EdgeTrim) -> &[u8] {
    let mut lo: u64 = 0;
    let mut hi: u64 = line.len() as u64;
    if matches!(trim, EdgeTrim::Left | EdgeTrim::Both) {
        while let Some(w) = whitespace_width_at(line, lo, hi) {
            lo += w;
        }
    }
    if matches!(trim, EdgeTrim::Right | EdgeTrim::Both) {
        while let Some(w) = whitespace_width_before(line, lo, hi) {
            hi -= w;
        }
    }
    &line[lo as usize..hi as usize]
}

/// Every term's score summed, or `None` when one of them rejects the line.
/// Evaluates `terms` in `order` (cheaper anchored checks before fuzzy DP), rejects impossible
/// minimum-length matches in `O(1)` before scanning `line`, and checks `line` ASCII-ness lazily
/// only when a term actually needs it (`fold && has_ascii_sk`).
#[inline]
pub(crate) fn rank_one(
    m: &mut Matcher,
    terms: &[Term],
    order: &[u64],
    preps: &mut Vec<TermPrep>,
    line: &[u8],
) -> Option<i64> {
    let mut total: i64 = 0;
    let mut ascii_state: u8 = 0;
    for oi in 0..order.len() as u64 {
        let i: u64 = order[oi as usize];
        let mut tp: TermPrep = preps[i as usize];
        let tlen: u64 = terms[i as usize].text.len() as u64;
        let min_len: u64 = folded_min_len(tp, tlen);
        if min_len > line.len() as u64 {
            if terms[i as usize].negate {
                continue;
            }
            return None;
        }
        let sub = if matches!(tp.trim, EdgeTrim::Keep) {
            line
        } else {
            trim_anchor_line(line, tp.trim)
        };
        if min_len > sub.len() as u64 {
            if terms[i as usize].negate {
                continue;
            }
            return None;
        }
        let line_ascii: bool = if !tp.need_hay_ascii {
            true
        } else if ascii_state != 0 {
            ascii_state == 1
        } else {
            match terms[i as usize].kind {
                TermKind::Prefix => {
                    let ok: bool = anchor_region_ascii(sub, tlen, Anchor::Prefix);
                    if !ok {
                        ascii_state = 2;
                    }
                    ok
                }
                TermKind::Suffix => {
                    let ok: bool = anchor_region_ascii(sub, tlen, Anchor::Suffix);
                    if !ok {
                        ascii_state = 2;
                    }
                    ok
                }
                TermKind::Whole => {
                    if sub.len() as u64 == tlen {
                        let ok: bool = rt::bytes::is_ascii(sub);
                        if !ok {
                            ascii_state = 2;
                        } else if sub.len() == line.len() {
                            ascii_state = 1;
                        }
                        ok
                    } else {
                        false
                    }
                }
                TermKind::Fuzzy | TermKind::Exact | TermKind::Boundary => {
                    ascii_state = if rt::bytes::is_ascii(line) { 1 } else { 2 };
                    ascii_state == 1
                }
            }
        };
        let old_al: u64 = tp.ascii_lps_len;
        let old_ul: u64 = tp.uni_len;
        let sc: Option<i64> = term_score(m, &terms[i as usize], &mut tp, sub, line_ascii);
        if tp.ascii_lps_len != old_al || tp.uni_len != old_ul {
            preps[i as usize] = tp;
        }
        match sc {
            None => return None,
            Some(s) => {
                total = total.wrapping_add(s);
            }
        }
    }
    Some(total)
}

/// True when `a` ranks strictly worse than `b` (so `a` belongs above `b` in our min-heap).
#[inline(always)]
pub(crate) fn is_worse(a: Scored, b: Scored) -> bool {
    a.score < b.score
        || (a.score == b.score && (a.len > b.len || (a.len == b.len && a.index > b.index)))
}

#[inline]
pub(crate) fn heap_sift_up(heap: &mut Vec<Scored>, start: u64) {
    let mut pos: u64 = start;
    while pos > 0 {
        let parent: u64 = pos.wrapping_sub(1) >> 1u64;
        if is_worse(heap[pos as usize], heap[parent as usize]) {
            heap.swap(pos as usize, parent as usize);
            pos = parent;
        } else {
            break;
        }
    }
}

#[inline]
pub(crate) fn heap_sift_down(heap: &mut Vec<Scored>, start: u64, n: u64) {
    let mut pos: u64 = start;
    loop {
        let left: u64 = (pos << 1u64).wrapping_add(1);
        if left >= n {
            break;
        }
        let right: u64 = left.wrapping_add(1);
        let mut pick: u64 = left;
        if right < n && is_worse(heap[right as usize], heap[left as usize]) {
            pick = right;
        }
        if is_worse(heap[pick as usize], heap[pos as usize]) {
            heap.swap(pos as usize, pick as usize);
            pos = pick;
        } else {
            break;
        }
    }
}

#[inline]
pub(crate) fn push_top(heap: &mut Vec<Scored>, cand: Scored, limit: u64) {
    let hlen: u64 = heap.len() as u64;
    if hlen < limit {
        heap.push(cand);
        heap_sift_up(heap, hlen);
    } else if is_worse(heap[0], cand) {
        heap[0] = cand;
        heap_sift_down(heap, 0, limit);
    }
}

pub(crate) fn sort_and_strip(items: &mut Vec<Scored>, by_index: bool) -> Vec<Ranked> {
    let n: u64 = items.len() as u64;
    if n == 0 {
        return Vec::new();
    }
    if by_index && n >= 64 {
        let iv = &*items;
        let mut min_s: i64 = iv[0].score;
        let mut max_s: i64 = min_s;
        let mut max_l: u64 = iv[0].len;
        for i in 1u64..n {
            let s: Scored = iv[i as usize];
            if s.score < min_s {
                min_s = s.score;
            }
            if s.score > max_s {
                max_s = s.score;
            }
            if s.len > max_l {
                max_l = s.len;
            }
        }
        let span_u: u64 = if max_s >= min_s {
            (max_s as u64).wrapping_sub(min_s as u64)
        } else {
            9999
        };
        if span_u == 0 && max_l <= 4096 {
            let mut cnt: Vec<u64> = vec![0; max_l.wrapping_add(1) as usize];
            for i in 0u64..n {
                cnt[iv[i as usize].len as usize] = cnt[iv[i as usize].len as usize].wrapping_add(1);
            }
            let mut acc: u64 = 0;
            for b in 0u64..max_l.wrapping_add(1) {
                let c: u64 = cnt[b as usize];
                cnt[b as usize] = acc;
                acc = acc.wrapping_add(c);
            }
            // SAFETY: `Ranked` has only numbers and `bool`s, and all of them are zero.
            let mut out: Vec<Ranked> =
                unsafe { rt::zeroed(Ranked { index: 0, score: 0 }, n as usize) };
            for i in 0u64..n {
                let s: Scored = iv[i as usize];
                let d: u64 = cnt[s.len as usize];
                cnt[s.len as usize] = d.wrapping_add(1);
                out[d as usize] = Ranked {
                    index: s.index,
                    score: s.score,
                };
            }
            return out;
        }
        if span_u < 2048 && max_l <= 1024 {
            let mut lcnt: Vec<u64> = vec![0; max_l.wrapping_add(1) as usize];
            let mut scnt: Vec<u64> = vec![0; span_u.wrapping_add(1) as usize];
            let ms_u: u64 = max_s as u64;
            for i in 0u64..n {
                let s: Scored = iv[i as usize];
                lcnt[s.len as usize] = lcnt[s.len as usize].wrapping_add(1);
                let sb: u64 = ms_u.wrapping_sub(s.score as u64);
                scnt[sb as usize] = scnt[sb as usize].wrapping_add(1);
            }
            let mut la: u64 = 0;
            for b in 0u64..max_l.wrapping_add(1) {
                let c: u64 = lcnt[b as usize];
                lcnt[b as usize] = la;
                la = la.wrapping_add(c);
            }
            let mut sa: u64 = 0;
            for b in 0u64..span_u.wrapping_add(1) {
                let c: u64 = scnt[b as usize];
                scnt[b as usize] = sa;
                sa = sa.wrapping_add(c);
            }
            let mut tmp: Vec<Scored> = vec![iv[0]; n as usize];
            for i in 0u64..n {
                let s: Scored = iv[i as usize];
                let d: u64 = lcnt[s.len as usize];
                lcnt[s.len as usize] = d.wrapping_add(1);
                tmp[d as usize] = s;
            }
            let tv = &tmp[..];
            // SAFETY: `Ranked` has only numbers and `bool`s, and all of them are zero.
            let mut out: Vec<Ranked> =
                unsafe { rt::zeroed(Ranked { index: 0, score: 0 }, n as usize) };
            for i in 0u64..n {
                let s: Scored = tv[i as usize];
                let sb: u64 = ms_u.wrapping_sub(s.score as u64);
                let d: u64 = scnt[sb as usize];
                scnt[sb as usize] = d.wrapping_add(1);
                out[d as usize] = Ranked {
                    index: s.index,
                    score: s.score,
                };
            }
            return out;
        }
    }
    // In-place heapsort using the existing worst-at-root `heap_sift_down` (skip heapify when already a top-K heap).
    if by_index {
        let mut k: u64 = n >> 1u64;
        while k > 0 {
            k = k.wrapping_sub(1);
            heap_sift_down(items, k, n);
        }
    }
    let mut end: u64 = n;
    while end > 1 {
        end = end.wrapping_sub(1);
        items.swap(0, end as usize);
        heap_sift_down(items, 0, end);
    }
    let mut out: Vec<Ranked> = Vec::with_capacity(n as usize);
    for &s in items.iter() {
        out.push(Ranked {
            index: s.index,
            score: s.score,
        });
    }
    out
}

/// Single-term ASCII fuzzy scan loop with pre-warmed needle cache and sound top-K ceiling pruning.
pub(crate) fn rank_ascii_single(
    m: &mut Matcher,
    needle: &[u8],
    lines: &[Str],
    limit: u64,
    fold: bool,
    check_hay_ascii: bool,
    use_heap: bool,
    kept: &mut Vec<Scored>,
) {
    let n: u64 = needle.len() as u64;
    let cached: bool = n >= 3 && n <= MASK_CACHE_MAX;
    if cached && !needle_cache_hit(m, needle, fold) {
        fill_needle_cache_free(m, needle, fold);
    }
    let r0: u8 = needle[0];
    let l0: u8 = r0 | 32;
    let a0: bool = fold && is_lower(l0);
    let w0: u8 = if a0 { l0 } else { r0 };
    let sk0: bool = check_hay_ascii && a0 && is_ascii_sk_lower(l0);
    let base_max: i64 = SCORE_MATCH
        .wrapping_mul(n as i64)
        .wrapping_add(BONUS_CONSECUTIVE.wrapping_mul(n.wrapping_sub(1) as i64));
    let inner_ceil: i64 = base_max.wrapping_add(BONUS_PATH);
    let first_ceil: i64 = base_max.wrapping_add(BONUS_FIRST);
    for i in 0u64..lines.len() as u64 {
        let line = lines[i as usize].as_bytes();
        let h: u64 = line.len() as u64;
        if n > h {
            continue;
        }
        if use_heap && kept.len() as u64 == limit {
            let w: Scored = kept[0];
            if w.score > first_ceil || (w.score == first_ceil && h >= w.len) {
                continue;
            }
            if w.score > inner_ceil || (w.score == inner_ceil && h >= w.len) {
                let b0: u8 = line[0];
                if !(if a0 { (b0 | 32) == w0 } else { b0 == w0 }) && !(sk0 && b0 >= 128) {
                    continue;
                }
            }
        }
        let sc: Option<i64> = if cached {
            score_cached_ascii(m, needle, line, fold, check_hay_ascii)
        } else {
            score_ascii_needle(m, needle, line, fold, check_hay_ascii)
        };
        if let Some(score) = sc {
            let cand: Scored = Scored {
                index: i,
                score,
                len: h,
            };
            if use_heap {
                push_top(kept, cand, limit);
            } else {
                kept.push(cand);
            }
        }
    }
}

impl Matcher {
    /// The lines `query` keeps, best first: score descending, then the shorter line, then input
    /// order, cut to `limit` lines (`0` keeps every match), with plain terms substrings when
    /// `mode` is [[QueryMode.Exact]]. An empty query keeps every line, shorter first, which is what
    /// a picker shows before anyone types. Like `fzf`, `^` and `$` terms skip leading/trailing Unicode
    /// `White_Space`; whitespace at the start or end of a term disables trimming only on that edge (so
    /// `^foo\ $` still trims leading whitespace). Tie-breaking still uses the raw line length.
    pub fn rank_lines(
        &mut self,
        query: &str,
        lines: &[Str],
        limit: u64,
        mode: QueryMode,
    ) -> Vec<Ranked> {
        self.q_lps.clear();
        self.q_nf.clear();
        if lines.is_empty() {
            return Vec::new();
        }
        let terms: Vec<Term> = parse_terms(query, mode);
        let use_heap: bool = limit > 0 && limit < lines.len() as u64;
        let init_cap: u64 = if use_heap {
            limit
        } else if terms.is_empty() {
            lines.len() as u64
        } else {
            0
        };
        let mut kept: Vec<Scored> = Vec::with_capacity(init_cap as usize);
        let tv = &terms[..];
        if tv.is_empty() {
            for i in 0u64..lines.len() as u64 {
                let cand: Scored = Scored {
                    index: i,
                    score: 0,
                    len: lines[i as usize].len() as u64,
                };
                if use_heap {
                    push_top(&mut kept, cand, limit);
                } else {
                    kept.push(cand);
                }
            }
        } else if tv.len() == 1 && !tv[0].negate && matches!(tv[0].kind, TermKind::Fuzzy) {
            let needle = tv[0].text.as_bytes();
            let fold: bool = matches!(fold_of(self.mode, needle), CaseFold::Fold);
            let flags: u8 = scan_needle_flags(needle);
            if (flags & 1) != 0 {
                for i in 0..lines.len() as u64 {
                    let line = lines[i as usize].as_bytes();
                    if let Some(score) = score_unicode_only(self, needle, line, fold) {
                        let cand: Scored = Scored {
                            index: i,
                            score,
                            len: line.len() as u64,
                        };
                        if use_heap {
                            push_top(&mut kept, cand, limit);
                        } else {
                            kept.push(cand);
                        }
                    }
                }
            } else {
                // parse_terms drops empty-body terms via classify_term (hi <= lo).
                let check_hay_ascii: bool = fold && (flags & 4) != 0;
                rank_ascii_single(
                    self,
                    needle,
                    lines,
                    limit,
                    fold,
                    check_hay_ascii,
                    use_heap,
                    &mut kept,
                );
            }
        } else if tv.len() == 1 && !tv[0].negate {
            let needle = tv[0].text.as_bytes();
            let mut tp: TermPrep =
                make_term_prep(needle, matches!(fold_of(self.mode, needle), CaseFold::Fold));
            let anc: Anchor = match tv[0].kind {
                TermKind::Exact => Anchor::Exact,
                TermKind::Boundary => Anchor::Boundary,
                TermKind::Prefix => Anchor::Prefix,
                TermKind::Suffix => Anchor::Suffix,
                _ => Anchor::Whole,
            };
            let trim: EdgeTrim = edge_trim_of(tv[0].kind, needle);
            let no_lps: [u64; 0] = [];
            let no_nf: [u32; 0] = [];
            let n: u64 = needle.len() as u64;
            let is_fold_sub: bool = n > 0
                && tp.is_ascii
                && tp.fold
                && !tp.invalid_utf8
                && (matches!(anc, Anchor::Exact) || matches!(anc, Anchor::Boundary));
            let is_edge: bool = n > 0
                && tp.is_ascii
                && !tp.invalid_utf8
                && (matches!(anc, Anchor::Prefix) || matches!(anc, Anchor::Suffix));
            let is_suf: bool = matches!(anc, Anchor::Suffix);
            let min_len: u64 = folded_min_len(tp, n);
            for i in 0u64..lines.len() as u64 {
                let raw = lines[i as usize].as_bytes();
                let raw_len: u64 = raw.len() as u64;
                if min_len > raw_len {
                    continue;
                }
                let line = if matches!(trim, EdgeTrim::Keep) {
                    raw
                } else {
                    trim_anchor_line(raw, trim)
                };
                let l: u64 = line.len() as u64;
                let hit: Option<AnchorHit> = if is_edge {
                    if n > l {
                        None
                    } else if tp.need_hay_ascii && !anchor_region_ascii(line, n, anc) {
                        anchor_hit_with(
                            self, &mut tp, needle, line, false, anc, true, &no_lps, &no_nf, &no_lps,
                        )
                    } else {
                        let at: u64 = if is_suf { l - n } else { 0 };
                        if region_eq(needle, line, at, tp.fold) {
                            Some(AnchorHit {
                                start: at,
                                end: at + n,
                                mismatches: if tp.fold {
                                    count_ascii_case_diff(needle, line, at)
                                } else {
                                    0
                                },
                            })
                        } else {
                            None
                        }
                    }
                } else if is_fold_sub && l >= 16 && l <= 64 && n <= l {
                    let (h0, res) = find_fold_ascii_core(
                        line,
                        needle,
                        matches!(anc, Anchor::Boundary),
                        tp.need_hay_ascii,
                    );
                    if res == u64::MAX {
                        anchor_hit_with(
                            self,
                            &mut tp,
                            needle,
                            line,
                            !hay_has_sk_slow(line, n),
                            anc,
                            true,
                            &no_lps,
                            &no_nf,
                            &no_lps,
                        )
                    } else {
                        let hf: Option<u64> = if res > l {
                            h0
                        } else {
                            find_ascii_kmp_cached(
                                self,
                                &mut tp,
                                line,
                                needle,
                                res,
                                matches!(anc, Anchor::Boundary),
                                &no_lps,
                            )
                        };
                        match hf {
                            None => None,
                            Some(at) => Some(AnchorHit {
                                start: at,
                                end: at + n,
                                mismatches: count_ascii_case_diff(needle, line, at),
                            }),
                        }
                    }
                } else {
                    let la: bool = !tp.need_hay_ascii || anchor_region_ascii(line, n, anc);
                    anchor_hit_with(
                        self, &mut tp, needle, line, la, anc, true, &no_lps, &no_nf, &no_lps,
                    )
                };
                if let Some(hh) = hit {
                    let cand: Scored = Scored {
                        index: i,
                        score: anchor_hit_score(line, hh, n),
                        len: raw_len,
                    };
                    if use_heap {
                        push_top(&mut kept, cand, limit);
                    } else {
                        kept.push(cand);
                    }
                }
            }
        } else {
            let mut preps: Vec<TermPrep> = Vec::with_capacity(tv.len());
            for ti in 0..tv.len() as u64 {
                let t = &tv[ti as usize];
                let mut tp: TermPrep = make_term_prep(
                    t.text.as_bytes(),
                    matches!(fold_of(self.mode, t.text.as_bytes()), CaseFold::Fold),
                );
                tp.trim = edge_trim_of(t.kind, t.text.as_bytes());
                preps.push(tp);
            }
            let order: Vec<u64> = term_order_by_tier(tv);
            let ov = &order[..];
            for i in 0..lines.len() as u64 {
                let line = lines[i as usize].as_bytes();
                if let Some(score) = rank_one(self, tv, ov, &mut preps, line) {
                    let cand: Scored = Scored {
                        index: i,
                        score,
                        len: line.len() as u64,
                    };
                    if use_heap {
                        push_top(&mut kept, cand, limit);
                    } else {
                        kept.push(cand);
                    }
                }
            }
        }
        sort_and_strip(&mut kept, !use_heap)
    }
}
