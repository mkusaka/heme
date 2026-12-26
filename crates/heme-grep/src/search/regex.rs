//! Regex verification: DFA and PikeVM span extraction, anchored windows for huge lines, the
//! leading-literal / hint-line / AST-prefilter scan drives, and the leftmost-first span check.
use crate::*;

/// The DFA's valid-UTF-8 spans on one raw byte line (`-w` boundaries are compiled into `m`).
pub fn regex_spans_line(m: &heme_regex::Matcher, line: &[u8]) -> Vec<Submatch> {
    let spans = heme_regex::find_all_bytes_raw(m, line);
    let mut out = Vec::with_capacity(spans.len());
    for k in 0..spans.len() {
        let sp = spans[k];
        out.push(Submatch {
            start: sp.lo,
            end: sp.hi,
        });
    }
    out
}

/// Leftmost-first PikeVM spans on one raw byte line so `-r` span boundaries and captures come from one engine.
pub fn regex_pike_spans_line(m: &heme_regex::Matcher, line: &[u8]) -> Vec<Submatch> {
    let spans = heme_regex::pike_find_all_bytes_raw(m, line);
    let mut out = Vec::with_capacity(spans.len());
    for k in 0..spans.len() {
        let sp = spans[k];
        out.push(Submatch {
            start: sp.lo,
            end: sp.hi,
        });
    }
    out
}

/// Whether `slice` matches `m` (dispatching to `ascii_m` only when `m` lacks a flat byte DFA).
#[inline]
pub fn regex_line_is_match(
    slice: &[u8],
    m: &heme_regex::Matcher,
    ascii_m: Option<&heme_regex::Matcher>,
) -> bool {
    if m.has_flat_dfa() {
        return heme_regex::is_match_bytes(m, slice);
    }
    match ascii_m {
        Some(am) => {
            if is_ascii(slice) {
                heme_regex::is_match_bytes(am, slice)
            } else {
                heme_regex::is_match_bytes(m, slice)
            }
        }
        None => heme_regex::is_match_bytes(m, slice),
    }
}

/// Extracts match spans from `slice`, borrowing `m` directly when both flat DFAs exist.
#[inline]
pub fn regex_line_spans(
    slice: &[u8],
    m: &heme_regex::Matcher,
    ascii_m: Option<&heme_regex::Matcher>,
) -> Vec<Submatch> {
    if m.has_flat_dfa() {
        return regex_spans_line(m, slice);
    }
    match ascii_m {
        Some(am) => {
            if is_ascii(slice) {
                regex_spans_line(am, slice)
            } else {
                regex_spans_line(m, slice)
            }
        }
        None => regex_spans_line(m, slice),
    }
}

/// Minimum line byte length before anchored window extraction kicks in.
pub const ANCHOR_MIN_LINE: usize = 1024;

pub fn anchor_usable(slice: &[u8], aw: &AnchorWindow) -> bool {
    slice.len() >= ANCHOR_MIN_LINE
        && (!aw.lit_has_sk || !aw.fold || !data_has_ascii_fold_twin(slice))
}

#[inline(always)]
pub fn next_anchor_window(
    slice: &[u8],
    aw: &AnchorWindow,
    lit: &[u8],
    search: &mut usize,
    preset: &mut usize,
) -> Option<(usize, usize)> {
    let p: usize = if *preset != NO_POS {
        let v = *preset;
        *preset = NO_POS;
        v
    } else {
        find_lit_probe(slice, *search, slice.len(), lit, aw.fold, aw.probe)
    };
    if p >= slice.len() || lit.len() > slice.len() - p {
        return None;
    }
    let mut win_lo = p;
    while win_lo > *search && aw.before.allows(slice[win_lo - 1]) {
        win_lo -= 1;
    }
    let mut win_hi = p + lit.len();
    if win_hi > slice.len() {
        win_hi = slice.len();
    }
    while win_hi < slice.len() && aw.all.allows(slice[win_hi]) {
        win_hi += 1;
    }
    *search = if win_hi < slice.len() {
        win_hi + 1
    } else {
        slice.len()
    };
    Some((win_lo, win_hi))
}

pub fn anchor_line_is_match_from(
    slice: &[u8],
    aw: &AnchorWindow,
    first_hit: usize,
    m: &heme_regex::Matcher,
    ascii_m: Option<&heme_regex::Matcher>,
) -> bool {
    let lit = &aw.lit[..];
    let mut search: usize = 0;
    let mut preset = first_hit;
    while search < slice.len() {
        match next_anchor_window(slice, aw, lit, &mut search, &mut preset) {
            Some(w) => {
                let (win_lo, win_hi) = w;
                if regex_line_is_match(&slice[win_lo..win_hi], m, ascii_m) {
                    return true;
                }
            }
            None => {
                return false;
            }
        }
    }
    false
}

pub fn anchor_line_spans_from(
    slice: &[u8],
    aw: &AnchorWindow,
    first_hit: usize,
    m: &heme_regex::Matcher,
    ascii_m: Option<&heme_regex::Matcher>,
    pike_spans: bool,
) -> Vec<Submatch> {
    let lit = &aw.lit[..];
    let mut out: Vec<Submatch> = Vec::new();
    let mut search: usize = 0;
    let mut preset = first_hit;
    while search < slice.len() {
        match next_anchor_window(slice, aw, lit, &mut search, &mut preset) {
            Some(w) => {
                let (win_lo, win_hi) = w;
                let sub_sl = &slice[win_lo..win_hi];
                let part = if pike_spans {
                    regex_pike_spans_line(m, sub_sl)
                } else {
                    regex_line_spans(sub_sl, m, ascii_m)
                };
                for k in 0..part.len() {
                    out.push(Submatch {
                        start: part[k].start + win_lo,
                        end: part[k].end + win_lo,
                    });
                }
            }
            None => {
                break;
            }
        }
    }
    out
}

#[inline]
pub fn regex_line_is_match_anchored(
    slice: &[u8],
    m: &heme_regex::Matcher,
    ascii_m: Option<&heme_regex::Matcher>,
    anchor: Option<&AnchorWindow>,
    first_hit: usize,
) -> bool {
    if slice.len() >= ANCHOR_MIN_LINE
        && let Some(aw) = anchor
        && anchor_usable(slice, aw)
    {
        return anchor_line_is_match_from(slice, aw, first_hit, m, ascii_m);
    }
    regex_line_is_match(slice, m, ascii_m)
}

/// Verifies `data[start..line_end]` against `m` (or flat `ascii_m` on pure-ASCII lines, or
/// `anchor` on huge lines >= 1 KiB), lazily updates `number`/`counted_at`, appends `LineMatch`,
/// and returns whether `limit` was hit.
#[inline]
pub fn record_regex_line(
    data: &[u8],
    start: usize,
    line_end: usize,
    m: &heme_regex::Matcher,
    ascii_m: Option<&heme_regex::Matcher>,
    anchor: Option<&AnchorWindow>,
    flags: MatchFlags,
    limit: Option<usize>,
    line_cap: usize,
    counted_at: &mut usize,
    number: &mut usize,
    out: &mut Vec<LineMatch>,
) -> bool {
    let te = crlf_text_end(data, start, line_end, flags.crlf);
    let slice = &data[start..te];
    let has_nl = line_end < data.len();
    if slice.len() >= ANCHOR_MIN_LINE
        && let Some(aw) = anchor
        && anchor_usable(slice, aw)
    {
        if flags.spans {
            let mut subs =
                anchor_line_spans_from(slice, aw, flags.anchor_hit, m, ascii_m, flags.pike_spans);
            if subs.is_empty() {
                return false;
            }
            trim_eof_empty_span(&mut subs, slice.len(), has_nl);
            *number += advance_line_no(data, *counted_at, start, line_cap);
            *counted_at = start;
            let full_end: usize = if has_nl { line_end + 1 } else { line_end };
            out.push(LineMatch {
                number: *number,
                start,
                text_end: te,
                full_end,
                matches: subs,
            });
            return reached_limit(out.len(), limit);
        }
        if !anchor_line_is_match_from(slice, aw, flags.anchor_hit, m, ascii_m) {
            return false;
        }
        *number += advance_line_no(data, *counted_at, start, line_cap);
        *counted_at = start;
        let full_end: usize = if has_nl { line_end + 1 } else { line_end };
        out.push(LineMatch {
            number: *number,
            start,
            text_end: te,
            full_end,
            matches: Vec::new(),
        });
        return reached_limit(out.len(), limit);
    }
    let use_ascii = if m.has_flat_dfa() {
        false
    } else if ascii_m.is_some() {
        is_ascii(slice)
    } else {
        false
    };
    let mut subs: Vec<Submatch> = Vec::new();
    if flags.spans && !flags.pike_spans {
        subs = if use_ascii {
            match ascii_m {
                Some(am) => regex_spans_line(am, slice),
                None => Vec::new(),
            }
        } else {
            regex_spans_line(m, slice)
        };
        if subs.is_empty() {
            return false;
        }
    } else {
        let matched = if use_ascii {
            match ascii_m {
                Some(am) => heme_regex::is_match_bytes(am, slice),
                None => false,
            }
        } else {
            heme_regex::is_match_bytes(m, slice)
        };
        if !matched {
            return false;
        }
        if flags.spans {
            subs = regex_pike_spans_line(m, slice);
        }
    }
    if flags.spans {
        trim_eof_empty_span(&mut subs, slice.len(), has_nl);
    }
    *number += advance_line_no(data, *counted_at, start, line_cap);
    *counted_at = start;
    let full_end: usize = if has_nl { line_end + 1 } else { line_end };
    out.push(LineMatch {
        number: *number,
        start,
        text_end: te,
        full_end,
        matches: subs,
    });
    reached_limit(out.len(), limit)
}

#[inline]
pub fn record_regex_tail(
    data: &[u8],
    from: usize,
    p: usize,
    line_end: usize,
    m: &heme_regex::Matcher,
    ascii_m: Option<&heme_regex::Matcher>,
    flags: MatchFlags,
    limit: Option<usize>,
    line_cap: usize,
    counted_at: &mut usize,
    number: &mut usize,
    out: &mut Vec<LineMatch>,
) -> bool {
    let te = crlf_text_end(data, p, line_end, flags.crlf);
    let tail = &data[p..te];
    let has_nl = line_end < data.len();
    if flags.pike_spans {
        if !regex_line_is_match(tail, m, ascii_m) {
            return false;
        }
        let start: usize = if p == from || data[p - 1] == NL {
            p
        } else {
            line_begin(data, p)
        };
        let line_te = crlf_text_end(data, start, line_end, flags.crlf);
        let mut subs = regex_pike_spans_line(m, &data[start..line_te]);
        if subs.is_empty() {
            return false;
        }
        trim_eof_empty_span(&mut subs, line_te - start, has_nl);
        *number += advance_line_no(data, *counted_at, start, line_cap);
        *counted_at = start;
        let full_end: usize = if has_nl { line_end + 1 } else { line_end };
        out.push(LineMatch {
            number: *number,
            start,
            text_end: line_te,
            full_end,
            matches: subs,
        });
        return reached_limit(out.len(), limit);
    }
    let mut subs = if flags.spans {
        regex_line_spans(tail, m, ascii_m)
    } else {
        Vec::new()
    };
    let ok = if flags.spans {
        !subs.is_empty()
    } else {
        regex_line_is_match(tail, m, ascii_m)
    };
    if !ok {
        return false;
    }
    let start: usize = if p == from || data[p - 1] == NL {
        p
    } else {
        line_begin(data, p)
    };
    let line_te = crlf_text_end(data, start, line_end, flags.crlf);
    let off = p - start;
    if flags.spans && off > 0 {
        for sub in subs.iter_mut() {
            *sub = Submatch {
                start: sub.start + off,
                end: sub.end + off,
            };
        }
    }
    if flags.spans {
        trim_eof_empty_span(&mut subs, line_te - start, has_nl);
    }
    *number += advance_line_no(data, *counted_at, start, line_cap);
    *counted_at = start;
    let full_end: usize = if has_nl { line_end + 1 } else { line_end };
    out.push(LineMatch {
        number: *number,
        start,
        text_end: line_te,
        full_end,
        matches: subs,
    });
    reached_limit(out.len(), limit)
}

#[inline(always)]
pub fn suffix_check_ok(data: &[u8], pos: usize, sc: SuffixCheck) -> bool {
    if pos > data.len() || data.len() - pos < sc.min_len as usize {
        return false;
    }
    let mut i: usize = 0;
    let n = sc.n as usize;
    while i < n {
        let b = data[pos + sc.offs[i] as usize];
        if b < sc.los[i] || b > sc.his[i] {
            return false;
        }
        i += 1;
    }
    true
}

/// Single leading-literal regex scan paired with a precompiled anchored flat DFA for `^(?:q)`,
/// adaptive column reprobe on prefix misses, inline `suffix_check`, and `alt_req_plan` fallback.
pub fn drive_regex_prefix_anchored<S: MatchSink>(
    data: &[u8],
    m: &heme_regex::Matcher,
    ascii_m: Option<&heme_regex::Matcher>,
    anchor: Option<&AnchorWindow>,
    am: &heme_regex::Matcher,
    hint: &[u8],
    skip: usize,
    suffix_check: Option<SuffixCheck>,
    alt_req_plan: Option<&AltPlan>,
    flags: MatchFlags,
    limit: Option<usize>,
    sink: &mut S,
) {
    let mlen = hint.len();
    if budget_spent(limit)
        || mlen < 2
        || skip > mlen
        || data.len() < mlen
        || find_byte(hint, 0, mlen, NL) < mlen
    {
        return;
    }
    let pr = make_lit_probe(hint, false);
    if !pr.has_pair {
        return;
    }
    let starts = data.len().wrapping_sub(mlen).wrapping_add(1);
    let mut k1 = pr.k1;
    let mut k2 = pr.k2;
    let mut c1 = pr.c1;
    let mut c2 = pr.c2;
    let mut a = &data[k1..k1.wrapping_add(starts)];
    let mut b = &data[k2..k2.wrapping_add(starts)];
    if a.len() != starts || b.len() != starts {
        return;
    }
    let mut use_rare = starts >= 256 && heme_regex::BYTE_FREQ[c1 as usize] as usize <= 64;
    let mut at: usize = 0;
    let mut events: usize = 0;
    let mut lit_fp: usize = 0;
    let mut re_miss: usize = 0;
    let mut reprobes: u8 = 0;
    while at < starts {
        let hit: usize = if use_rare {
            next_byte_hit256(a, at, c1)
        } else {
            next_pair_hit128(a, b, at, c1, c2)
        };
        if hit >= starts {
            return;
        }
        if !lit_holds(data, hit, hint) {
            lit_fp = lit_fp.wrapping_add(1);
            if mlen >= 3 && ((reprobes == 0 && lit_fp >= 16) || (reprobes == 1 && lit_fp >= 64)) {
                for mm in 0..mlen {
                    if mm != k1 && mm != k2 && data[hit.wrapping_add(mm)] != hint[mm] {
                        if reprobes == 0 {
                            k2 = mm;
                            c2 = hint[mm];
                            b = &data[k2..k2.wrapping_add(starts)];
                        } else {
                            k1 = mm;
                            c1 = hint[mm];
                            a = &data[k1..k1.wrapping_add(starts)];
                        }
                        use_rare = false;
                        break;
                    }
                }
                reprobes = reprobes.wrapping_add(1);
            }
            at = hit.wrapping_add(1);
        } else {
            let matched = match suffix_check {
                Some(sc) => {
                    suffix_check_ok(data, hit.wrapping_add(skip), sc)
                        && (sc.exact
                            || heme_regex::is_match_bytes(am, &data[hit.wrapping_add(skip)..]))
                }
                None => heme_regex::is_match_bytes(am, &data[hit.wrapping_add(skip)..]),
            };
            if matched {
                at = sink.on_span(data, hit, hit.wrapping_add(mlen), false, limit);
                if at >= starts {
                    return;
                }
            } else {
                re_miss = re_miss.wrapping_add(1);
                at = hit.wrapping_add(1);
                if re_miss >= 64 && at < re_miss.wrapping_mul(512) && alt_req_plan.is_some() {
                    drive_regex_lines_from(
                        data,
                        line_begin(data, hit),
                        m,
                        ascii_m,
                        anchor,
                        &Vec::new(),
                        alt_req_plan,
                        false,
                        flags,
                        limit,
                        sink,
                    );
                    return;
                }
            }
        }
        if use_rare {
            events = events.wrapping_add(1);
            if events >= 4 && (at >> 11) < events {
                use_rare = false;
            }
        }
    }
}

/// Single leading-literal regex scan; keeps learned pair-probe columns and switches to `alt_req_plan` on dense hits.
pub fn drive_regex_prefix<S: MatchSink>(
    data: &[u8],
    m: &heme_regex::Matcher,
    ascii_m: Option<&heme_regex::Matcher>,
    anchor: Option<&AnchorWindow>,
    hint: &[u8],
    slice: LineSlice,
    flags: MatchFlags,
    limit: Option<usize>,
    sink: &mut S,
    alt_req_plan: Option<&AltPlan>,
) {
    if budget_spent(limit) || find_byte(hint, 0, hint.len(), NL) < hint.len() {
        return;
    }
    let mut pr = make_lit_probe(hint, flags.fold);
    let mut from: usize = 0;
    let mut hits: usize = 0;
    while from < data.len() {
        let p: usize = if !flags.fold && pr.has_pair {
            find_exact_adaptive(data, from, data.len(), hint, &mut pr)
        } else {
            find_lit_probe(data, from, data.len(), hint, flags.fold, pr)
        };
        if p >= data.len() {
            break;
        }
        let line_end = find_byte(data, p + hint.len(), data.len(), NL);
        if matches!(slice, LineSlice::Tail) && !m.is_anchored() && !flags.word {
            if sink.on_regex_tail(data, from, p, line_end, m, ascii_m, flags, limit) {
                break;
            }
        } else {
            let start = line_begin(data, p);
            if !(matches!(slice, LineSlice::Anchored) && p > start)
                && sink.on_regex_line(data, start, line_end, m, ascii_m, anchor, flags, limit)
            {
                break;
            }
        }
        if line_end >= data.len() {
            break;
        }
        from = line_end + 1;
        hits += 1;
        if hits >= 64 && from < hits * 512 && alt_req_plan.is_some() {
            drive_regex_lines_from(
                data,
                from,
                m,
                ascii_m,
                anchor,
                &Vec::new(),
                alt_req_plan,
                false,
                flags,
                limit,
                sink,
            );
            return;
        }
    }
}

/// Whole-buffer regex scan accelerated by a sound AST `regex.Prefilter`.
pub fn drive_regex_prefilter<S: MatchSink>(
    data: &[u8],
    m: &heme_regex::Matcher,
    ascii_m: Option<&heme_regex::Matcher>,
    aw: Option<&AnchorWindow>,
    pf: heme_regex::Prefilter,
    flags: MatchFlags,
    limit: Option<usize>,
    sink: &mut S,
) {
    if budget_spent(limit) {
        return;
    }
    match pf {
        heme_regex::Prefilter::None => {
            drive_regex_all(data, m, ascii_m, aw, flags, limit, sink);
        }
        heme_regex::Prefilter::Pair {
            first,
            b2,
            fold2,
            gap,
            min_after2,
            prev2,
            next2,
        } => {
            if first.min_before > data.len()
                || gap > data.len() - first.min_before
                || min_after2 >= data.len() - first.min_before - gap
            {
                return;
            }
            let last_p = data.len() - 1 - gap - min_after2;
            let mut from = first.min_before;
            while from <= last_p {
                let p = next_pair_hit(
                    data, from, last_p, first, b2, fold2, gap, min_after2, prev2, next2,
                );
                if p >= data.len() {
                    break;
                }
                let start = line_begin(data, p);
                if p - start < first.min_before {
                    from = p + 1;
                    continue;
                }
                let line_end = find_byte(data, p, data.len(), NL);
                if line_end - p > gap + min_after2
                    && sink.on_regex_line(data, start, line_end, m, ascii_m, aw, flags, limit)
                {
                    break;
                }
                if line_end >= data.len() {
                    break;
                }
                from = line_end + 1;
            }
        }
        heme_regex::Prefilter::Byte {
            anchor,
            has_after,
            after_b,
            after_fold,
            after_gap,
        } => {
            if anchor.min_before > data.len() || anchor.min_after >= data.len() - anchor.min_before
            {
                return;
            }
            let last_p = data.len() - 1 - anchor.min_after;
            let mut from = anchor.min_before;
            while from <= last_p {
                let p = next_byte_hit(data, from, last_p, anchor);
                if p >= data.len() {
                    break;
                }
                let start = line_begin(data, p);
                if p - start < anchor.min_before {
                    from = p + 1;
                    continue;
                }
                let line_end = find_byte(data, p, data.len(), NL);
                let mut ok = line_end - p > anchor.min_after;
                if ok && has_after {
                    ok = after_gap < line_end - p
                        && (if after_fold {
                            find_byte2(data, p + after_gap, line_end, after_b, after_b - 32)
                        } else {
                            find_byte(data, p + after_gap, line_end, after_b)
                        }) < line_end;
                }
                if ok && sink.on_regex_line(data, start, line_end, m, ascii_m, aw, flags, limit) {
                    break;
                }
                if line_end >= data.len() {
                    break;
                }
                from = line_end + 1;
            }
        }
    }
}

pub trait PairScanner {
    fn is_whole(&self) -> bool;
    fn next_hit(&self, data: &[u8], from: usize) -> usize;
}

impl PairScanner for DotPair {
    #[inline]
    fn is_whole(&self) -> bool {
        self.whole
    }
    #[inline]
    fn next_hit(&self, data: &[u8], from: usize) -> usize {
        scan_dot_pair_hit(data, from, *self)
    }
}

impl PairScanner for ClassPair {
    #[inline]
    fn is_whole(&self) -> bool {
        self.whole
    }
    #[inline]
    fn next_hit(&self, data: &[u8], from: usize) -> usize {
        scan_class_pair_hit(data, from, *self)
    }
}

/// Whole-buffer regex scan accelerated by an exact pair scanner (`DotPair` or `ClassPair`);
/// skips DFA re-verification when the pair covers the entire unanchored pattern without span extraction.
#[inline(always)]
pub fn drive_regex_pair<S: MatchSink, P: PairScanner>(
    data: &[u8],
    m: &heme_regex::Matcher,
    ascii_m: Option<&heme_regex::Matcher>,
    aw: Option<&AnchorWindow>,
    pair: &P,
    flags: MatchFlags,
    limit: Option<usize>,
    sink: &mut S,
) {
    if budget_spent(limit) {
        return;
    }
    let n = data.len();
    let exact = pair.is_whole() && !flags.spans && !flags.word && !flags.crlf;
    let mut from: usize = 0;
    while from < n {
        let p = pair.next_hit(data, from);
        if p >= n {
            break;
        }
        if exact {
            let nxt = sink.on_span(data, p, p + 1, false, limit);
            if nxt >= n {
                break;
            }
            from = nxt;
        } else {
            let start = line_begin(data, p);
            let line_end = find_byte(data, p, n, NL);
            if sink.on_regex_line(data, start, line_end, m, ascii_m, aw, flags, limit) {
                break;
            }
            if line_end >= n {
                break;
            }
            from = line_end + 1;
        }
    }
}

/// Whole-buffer regex scan accelerated by an exact UTF-8 `b1 .^dots b2` scanner; skips DFA
/// re-verification when `dp.whole` covers the entire unanchored pattern without span extraction.
pub fn drive_regex_dot_pair<S: MatchSink>(
    data: &[u8],
    m: &heme_regex::Matcher,
    ascii_m: Option<&heme_regex::Matcher>,
    aw: Option<&AnchorWindow>,
    dp: DotPair,
    flags: MatchFlags,
    limit: Option<usize>,
    sink: &mut S,
) {
    drive_regex_pair(data, m, ascii_m, aw, &dp, flags, limit, sink);
}

/// Whole-buffer regex scan accelerated by an exact `b1 [class]+/* b2` ASCII-class scanner; skips
/// DFA re-verification when `cp.whole` covers the entire unanchored pattern without span extraction.
pub fn drive_regex_class_pair<S: MatchSink>(
    data: &[u8],
    m: &heme_regex::Matcher,
    ascii_m: Option<&heme_regex::Matcher>,
    aw: Option<&AnchorWindow>,
    cp: ClassPair,
    flags: MatchFlags,
    limit: Option<usize>,
    sink: &mut S,
) {
    drive_regex_pair(data, m, ascii_m, aw, &cp, flags, limit, sink);
}

/// Every line against the DFA, for a pattern with no required literal.
pub fn drive_regex_all<S: MatchSink>(
    data: &[u8],
    m: &heme_regex::Matcher,
    ascii_m: Option<&heme_regex::Matcher>,
    anchor: Option<&AnchorWindow>,
    flags: MatchFlags,
    limit: Option<usize>,
    sink: &mut S,
) {
    if budget_spent(limit) {
        return;
    }
    let mut at: usize = 0;
    while at < data.len() {
        let end = find_byte(data, at, data.len(), NL);
        if sink.on_regex_line(data, at, end, m, ascii_m, anchor, flags, limit) {
            break;
        }
        if end >= data.len() {
            break;
        }
        at = end + 1;
    }
}

/// Next hit byte offset across `hints` (via `AltPlan` SIMD when `hint_plan` is non-`each`, else
/// cached per-branch `find_lit`).
#[inline]
pub fn next_hint_pos(
    data: &[u8],
    cursor: usize,
    hints: &[Vec<u8>],
    hint_plan: Option<&AltPlan>,
    cached: &mut [usize],
    fold: bool,
    mode: &mut u8,
    fp_streak: &mut usize,
) -> usize {
    if let Some(hp) = hint_plan
        && !hp.each
    {
        return match alt_next_dispatch(data, cursor, hp, false, mode, fp_streak) {
            Some(sm) => sm.start,
            None => data.len(),
        };
    }
    let mut best = data.len();
    for i in 0..hints.len() {
        let mut at = cached[i];
        if at == NO_POS || at < cursor {
            at = find_lit(data, cursor, data.len(), &hints[i][..], fold);
            cached[i] = at;
        }
        if at < best {
            best = at;
        }
    }
    best
}

/// The DFA over only the lines some hint lands in, via `AltPlan` SIMD or cached per-branch `find_lit`.
pub fn drive_regex_lines<S: MatchSink>(
    data: &[u8],
    m: &heme_regex::Matcher,
    ascii_m: Option<&heme_regex::Matcher>,
    anchor: Option<&AnchorWindow>,
    hints: &[Vec<u8>],
    hint_plan: Option<&AltPlan>,
    tail_ok: bool,
    flags: MatchFlags,
    limit: Option<usize>,
    sink: &mut S,
) {
    drive_regex_lines_from(
        data, 0, m, ascii_m, anchor, hints, hint_plan, tail_ok, flags, limit, sink,
    );
}

pub fn drive_regex_lines_from<S: MatchSink>(
    data: &[u8],
    start_cursor: usize,
    m: &heme_regex::Matcher,
    ascii_m: Option<&heme_regex::Matcher>,
    anchor: Option<&AnchorWindow>,
    hints: &[Vec<u8>],
    hint_plan: Option<&AltPlan>,
    tail_ok: bool,
    flags: MatchFlags,
    limit: Option<usize>,
    sink: &mut S,
) {
    if budget_spent(limit) {
        return;
    }
    let use_plan = if let Some(hp) = hint_plan
        && !hp.each
    {
        true
    } else {
        false
    };
    let mut cached: Vec<usize> = Vec::new();
    if !use_plan {
        for _i in 0..hints.len() {
            cached.push(NO_POS);
        }
    }
    let mut cursor = start_cursor;
    let mut mode: u8 = 0;
    let mut fp_streak: usize = 0;
    while cursor < data.len() {
        let best = next_hint_pos(
            data,
            cursor,
            hints,
            hint_plan,
            &mut cached,
            flags.fold,
            &mut mode,
            &mut fp_streak,
        );
        if best >= data.len() {
            break;
        }
        let line_end = find_byte(data, best, data.len(), NL);
        if tail_ok {
            if sink.on_regex_tail(data, cursor, best, line_end, m, ascii_m, flags, limit) {
                break;
            }
        } else {
            let start = line_begin(data, best);
            if sink.on_regex_line(data, start, line_end, m, ascii_m, anchor, flags, limit) {
                break;
            }
        }
        if line_end >= data.len() {
            break;
        }
        cursor = line_end + 1;
    }
}

/// Multi-hint regex line scan that times the first 64 primary hint hits, trials the AST
/// required-literal `alt_req_plan` for up to 64 hits, and keeps the sparser of the two.
pub fn drive_regex_lines_adaptive<S: MatchSink>(
    data: &[u8],
    m: &heme_regex::Matcher,
    ascii_m: Option<&heme_regex::Matcher>,
    anchor: Option<&AnchorWindow>,
    hints: &[Vec<u8>],
    hint_plan: Option<&AltPlan>,
    alt_req_plan: Option<&AltPlan>,
    tail_ok: bool,
    flags: MatchFlags,
    limit: Option<usize>,
    sink: &mut S,
) {
    if budget_spent(limit) {
        return;
    }
    let alt_ok = if let Some(ap) = alt_req_plan
        && !ap.each
    {
        true
    } else {
        false
    };
    if !alt_ok {
        drive_regex_lines(
            data, m, ascii_m, anchor, hints, hint_plan, tail_ok, flags, limit, sink,
        );
        return;
    }
    let use_plan = if let Some(hp) = hint_plan
        && !hp.each
    {
        true
    } else {
        false
    };
    let mut cached: Vec<usize> = Vec::new();
    if !use_plan {
        for _i in 0..hints.len() {
            cached.push(NO_POS);
        }
    }
    let mut cursor: usize = 0;
    let mut mode: u8 = 0;
    let mut fp_streak: usize = 0;
    let mut hits: usize = 0;
    let mut pri_bph: usize = 0;
    while cursor < data.len() {
        let best = next_hint_pos(
            data,
            cursor,
            hints,
            hint_plan,
            &mut cached,
            flags.fold,
            &mut mode,
            &mut fp_streak,
        );
        if best >= data.len() {
            return;
        }
        let line_end = find_byte(data, best, data.len(), NL);
        if tail_ok {
            if sink.on_regex_tail(data, cursor, best, line_end, m, ascii_m, flags, limit) {
                return;
            }
        } else {
            let start = line_begin(data, best);
            if sink.on_regex_line(data, start, line_end, m, ascii_m, anchor, flags, limit) {
                return;
            }
        }
        if line_end >= data.len() {
            return;
        }
        cursor = line_end + 1;
        hits += 1;
        if hits >= 64 && cursor < hits * 512 {
            pri_bph = cursor / hits;
            break;
        }
    }
    if cursor >= data.len() {
        return;
    }
    let trial_start = cursor;
    let mut alt_hits: usize = 0;
    let mut alt_mode: u8 = 0;
    let mut alt_fp: usize = 0;
    let empty_hints: Vec<Vec<u8>> = Vec::new();
    let alt_flags = MatchFlags {
        fold: false,
        ..flags
    };
    let mut keep_alt = true;
    while cursor < data.len() {
        let best = next_hint_pos(
            data,
            cursor,
            &empty_hints,
            alt_req_plan,
            &mut cached,
            false,
            &mut alt_mode,
            &mut alt_fp,
        );
        if best >= data.len() {
            return;
        }
        let line_end = find_byte(data, best, data.len(), NL);
        let start = line_begin(data, best);
        if sink.on_regex_line(data, start, line_end, m, ascii_m, anchor, alt_flags, limit) {
            return;
        }
        if line_end >= data.len() {
            return;
        }
        cursor = line_end + 1;
        alt_hits += 1;
        let span = cursor - trial_start;
        if alt_hits >= 64 {
            keep_alt = span * 4 >= pri_bph * alt_hits * 5;
            break;
        }
        if span >= 64 * 512 {
            break;
        }
    }
    if cursor >= data.len() {
        return;
    }
    if keep_alt {
        drive_regex_lines_from(
            data,
            cursor,
            m,
            ascii_m,
            anchor,
            &Vec::new(),
            alt_req_plan,
            false,
            alt_flags,
            limit,
            sink,
        );
    } else {
        drive_regex_lines_from(
            data, cursor, m, ascii_m, anchor, hints, hint_plan, tail_ok, flags, limit, sink,
        );
    }
}

/// Whether checking `std.bytes.is_ascii(data)` up front unlocks a strictly stronger scan strategy
/// than running `uni_m`'s own prefilter (avoiding a redundant memory pass when both already share
/// a `Byte`/`Pair` SIMD anchor, such as `@` in `\w+@\w+\.\w+`).
pub fn want_whole_ascii_check(
    uni_m: &heme_regex::Matcher,
    asc_m: &heme_regex::Matcher,
    hints: &[Vec<u8>],
    fold: bool,
) -> bool {
    if !hints.is_empty() {
        if fold && any_needs_uni_fold(hints) {
            return true;
        }
        return hints.len() == 1
            && hints[0].len() == 1
            && !matches!(uni_m.prefilter(), heme_regex::Prefilter::Pair { .. })
            && matches!(asc_m.prefilter(), heme_regex::Prefilter::Pair { .. });
    }
    match uni_m.prefilter() {
        heme_regex::Prefilter::None => true,
        heme_regex::Prefilter::Byte { .. } => {
            matches!(asc_m.prefilter(), heme_regex::Prefilter::Pair { .. })
        }
        heme_regex::Prefilter::Pair { .. } => false,
    }
}

pub fn drive_regex_whole_buf<S: MatchSink>(
    data: &[u8],
    m: &heme_regex::Matcher,
    ascii_m: Option<&heme_regex::Matcher>,
    anchor: Option<&AnchorWindow>,
    flags: MatchFlags,
    limit: Option<usize>,
    sink: &mut S,
) {
    if budget_spent(limit) {
        return;
    }
    // Without spans or a huge-line anchor the whole-buffer match already proves the line, so
    // emit its span directly instead of re-running `regex.is_match_bytes` by hand per matched line.
    let direct = !flags.spans && anchor.is_none();
    let mut cursor: usize = 0;
    while cursor < data.len() {
        match heme_regex::find_bytes(m, &data[cursor..]) {
            None => {
                break;
            }
            Some(sp) => {
                let hit_at = cursor + sp.lo;
                if direct {
                    let next = sink.on_span(data, hit_at, cursor + sp.hi, false, limit);
                    if next >= data.len() {
                        break;
                    }
                    cursor = next;
                } else {
                    let start = line_begin(data, hit_at);
                    let line_end = find_byte(data, cursor + sp.hi, data.len(), NL);
                    if sink.on_regex_line(data, start, line_end, m, ascii_m, anchor, flags, limit) {
                        break;
                    }
                    if line_end >= data.len() {
                        break;
                    }
                    cursor = line_end + 1;
                }
            }
        }
    }
}

pub fn drive_regex_dispatch<S: MatchSink>(
    data: &[u8],
    m: &heme_regex::Matcher,
    ascii_m: Option<&heme_regex::Matcher>,
    anchor: Option<&AnchorWindow>,
    hints: &[Vec<u8>],
    hint_plan: Option<&AltPlan>,
    alt_req_plan: Option<&AltPlan>,
    use_hints: bool,
    slice: LineSlice,
    flags: MatchFlags,
    limit: Option<usize>,
    whole_buf_ok: bool,
    sink: &mut S,
) {
    if use_hints {
        if hints.len() == 1 {
            let h = &hints[0][..];
            if h.len() == 1 {
                if matches!(m.prefilter(), heme_regex::Prefilter::Pair { .. }) {
                    drive_regex_prefilter(
                        data,
                        m,
                        ascii_m,
                        anchor,
                        m.prefilter(),
                        flags,
                        limit,
                        sink,
                    );
                    return;
                }
                if let heme_regex::Prefilter::Byte {
                    anchor: pa,
                    has_after,
                    ..
                } = m.prefilter()
                {
                    let hint_f: usize = if flags.fold {
                        freq_fold(h[0])
                    } else {
                        heme_regex::BYTE_FREQ[h[0] as usize] as usize
                    };
                    let pf_f: usize = if pa.fold {
                        freq_fold(pa.b)
                    } else {
                        heme_regex::BYTE_FREQ[pa.b as usize] as usize
                    };
                    if pf_f < hint_f || (pf_f == hint_f && has_after) {
                        drive_regex_prefilter(
                            data,
                            m,
                            ascii_m,
                            anchor,
                            m.prefilter(),
                            flags,
                            limit,
                            sink,
                        );
                        return;
                    }
                }
            }
            drive_regex_prefix(
                data,
                m,
                ascii_m,
                anchor,
                h,
                slice,
                flags,
                limit,
                sink,
                alt_req_plan,
            );
            return;
        }
        if alt_req_plan.is_some() {
            drive_regex_lines_adaptive(
                data,
                m,
                ascii_m,
                anchor,
                hints,
                hint_plan,
                alt_req_plan,
                matches!(slice, LineSlice::Tail),
                flags,
                limit,
                sink,
            );
        } else {
            drive_regex_lines(
                data,
                m,
                ascii_m,
                anchor,
                hints,
                hint_plan,
                matches!(slice, LineSlice::Tail),
                flags,
                limit,
                sink,
            );
        }
        return;
    }
    if let Some(aw) = anchor
        && aw.lit.len() >= 2
        && (!aw.lit_has_sk || !aw.fold || !data_has_ascii_fold_twin(data))
    {
        let lit = &aw.lit[..];
        let mut from: usize = 0;
        while from < data.len() {
            let p = find_lit_probe(data, from, data.len(), lit, aw.fold, aw.probe);
            if p >= data.len() {
                break;
            }
            let start = line_begin(data, p);
            let line_end = find_byte(data, p + lit.len(), data.len(), NL);
            let te = crlf_text_end(data, start, line_end, flags.crlf);
            let ahit: usize = if p + lit.len() <= te {
                p - start
            } else {
                NO_POS
            };
            let hflags = MatchFlags {
                anchor_hit: ahit,
                ..flags
            };
            if sink.on_regex_line(data, start, line_end, m, ascii_m, anchor, hflags, limit) {
                break;
            }
            if line_end >= data.len() {
                break;
            }
            from = line_end + 1;
        }
        return;
    }
    if whole_buf_ok && !flags.crlf && m.has_teddy() && m.teddy_is_full() {
        drive_regex_whole_buf(data, m, ascii_m, anchor, flags, limit, sink);
        return;
    }
    if !matches!(m.prefilter(), heme_regex::Prefilter::None) {
        drive_regex_prefilter(data, m, ascii_m, anchor, m.prefilter(), flags, limit, sink);
        return;
    }
    if whole_buf_ok && !flags.crlf {
        drive_regex_whole_buf(data, m, ascii_m, anchor, flags, limit, sink);
        return;
    }
    drive_regex_all(data, m, ascii_m, anchor, flags, limit, sink);
}

/// Scans one block with the DFA, choosing ASCII bypass, full Teddy, leading-literal, hint-lines, AST prefilter, or full scan.
pub fn drive_regex_block<S: MatchSink>(
    data: &[u8],
    m: &heme_regex::Matcher,
    ascii_m: Option<&heme_regex::Matcher>,
    anchor: Option<&AnchorWindow>,
    hints: &[Vec<u8>],
    hint_plan: Option<&AltPlan>,
    alt_req_plan: Option<&AltPlan>,
    slice: LineSlice,
    flags: MatchFlags,
    limit: Option<usize>,
    whole_buf_ok: bool,
    sink: &mut S,
) {
    let has_hints = !hints.is_empty();
    if whole_buf_ok
        && !flags.crlf
        && m.has_teddy()
        && m.teddy_is_full()
        && (!has_hints || (flags.fold && any_needs_uni_fold(hints)))
    {
        drive_regex_whole_buf(data, m, ascii_m, anchor, flags, limit, sink);
        return;
    }
    if !flags.pike_spans
        && let Some(am) = ascii_m
        && want_whole_ascii_check(m, am, hints, flags.fold)
        && is_ascii(data)
    {
        drive_regex_dispatch(
            data,
            am,
            None,
            anchor,
            hints,
            hint_plan,
            alt_req_plan,
            has_hints,
            slice,
            flags,
            limit,
            whole_buf_ok && am.has_flat_dfa(),
            sink,
        );
        return;
    }
    let uni_hints_ok = has_hints
        && (!flags.fold
            || !any_needs_uni_fold(hints)
            || (all_needles_ascii(hints) && !data_has_ascii_fold_twin(data)));
    drive_regex_dispatch(
        data,
        m,
        ascii_m,
        anchor,
        hints,
        hint_plan,
        alt_req_plan,
        uni_hints_ok,
        slice,
        flags,
        limit,
        whole_buf_ok,
        sink,
    );
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AtomSet {
    pub ok: bool,
    pub non_ascii: bool,
    pub lo: usize,
    pub hi: usize,
}

#[inline]
pub fn aset_add(s: &mut AtomSet, b: u8, fold: bool) {
    if b < 64 {
        s.lo |= 1 << b as usize;
    } else if b < 128 {
        let lb: u8 = if fold && b.is_ascii_uppercase() {
            b | 32
        } else {
            b
        };
        let ub: u8 = if fold && b.is_ascii_lowercase() {
            b - 32
        } else {
            b
        };
        if fold && (lb == b's' || lb == b'k') {
            s.non_ascii = true;
        }
        s.hi = s.hi | (1 << (lb - 64) as usize) | (1 << (ub - 64) as usize);
    }
}

pub fn aset_from_class(q: &str, start: usize, end: usize, fold: bool) -> AtomSet {
    let bad = AtomSet {
        ok: false,
        non_ascii: true,
        lo: 0,
        hi: 0,
    };
    let mut s = AtomSet {
        ok: true,
        non_ascii: false,
        lo: 0,
        hi: 0,
    };
    let neg = q.as_bytes()[start] == b'^';
    let mut k: usize = if neg { start + 1 } else { start };
    while k < end {
        let bc = q.as_bytes()[k];
        if bc == b'[' {
            return bad;
        }
        let mut b = bc;
        if bc == b'\\' {
            if k + 1 >= end {
                return bad;
            }
            let ec = q.as_bytes()[k + 1];
            if ec == b'd' {
                s.lo |= 0x03FF_0000_0000_0000;
                s.non_ascii = true;
                k += 2;
                continue;
            }
            if ec == b'w' {
                s.lo |= 0x03FF_0000_0000_0000;
                s.hi |= 0x07FF_FFFE_87FF_FFFE;
                s.non_ascii = true;
                k += 2;
                continue;
            }
            if (32..127).contains(&ec) && is_regex_meta(ec) {
                b = ec;
                k += 1;
            } else {
                return bad;
            }
        } else if bc >= 128 {
            return bad;
        }
        if k + 2 < end && q.as_bytes()[k + 1] == b'-' && q.as_bytes()[k + 2] != b']' {
            let hi_b = q.as_bytes()[k + 2];
            if hi_b == b'\\' || hi_b >= 128 || hi_b < b {
                return bad;
            }
            let mut x = b;
            loop {
                aset_add(&mut s, x, fold);
                if x == hi_b {
                    break;
                }
                x += 1;
            }
            k += 3;
        } else {
            aset_add(&mut s, b, fold);
            k += 1;
        }
    }
    if neg {
        s.lo ^= 0xFFFF_FFFF_FFFF_FFFF;
        s.hi ^= 0xFFFF_FFFF_FFFF_FFFF;
        s.non_ascii = true;
    }
    s
}

/// Returns `true` if regex `q` may produce different match spans under leftmost-first (PikeVM)
/// vs leftmost-longest (DFA). Returns `false` when `q` has no `|`, no lazy/swap-greed/multiline/
/// free-spacing/lookaround flags, no quantified groups, and every greedy variable quantifier on a
/// single-symbol atom is either final, disjoint from the immediately following atom, or a final
/// pure-ASCII `A{m,} B C{p,}` suffix with `B ⊆ A` and `C ⊆ A` (e.g. emails, IPv4, `\w+@\w+\.\w+`).
pub fn pattern_needs_pike_spans(q: &str) -> bool {
    pattern_needs_pike_spans_fold(q, false)
}

pub fn pattern_needs_pike_spans_fold(q: &str, init_fold: bool) -> bool {
    let no_set = AtomSet {
        ok: false,
        non_ascii: true,
        lo: 0,
        hi: 0,
    };
    let mut i: usize = 0;
    let mut depth: usize = 0;
    let mut in_fold = init_fold;
    let mut fold_dirty = false;
    let mut saw_var_quant = false;
    let mut prev_unbounded = false;
    let mut prev_set = no_set;
    let mut tail_phase: u8 = 0;
    let mut tail_lo: usize = 0;
    let mut tail_hi: usize = 0;
    while i < q.len() {
        let c = q.as_bytes()[i];
        if c == b'|' {
            return true;
        }
        if c == b'^' || c == b'$' {
            if tail_phase > 0 {
                return true;
            }
            i += 1;
            continue;
        }
        if c == b'(' {
            if i + 1 < q.len() && q.as_bytes()[i + 1] == b'?' {
                if i + 2 >= q.len() {
                    return true;
                }
                let nxt = q.as_bytes()[i + 2];
                if nxt == b':' {
                    depth += 1;
                    i += 3;
                    continue;
                }
                let mut k = i + 2;
                let mut saw_flag = false;
                while k < q.len() {
                    let fc = q.as_bytes()[k];
                    if fc == b'i' || fc == b's' || fc == b'u' || fc == b'-' {
                        if fc == b'i' {
                            in_fold = true;
                        }
                        if fc == b'-' {
                            fold_dirty = true;
                        }
                        saw_flag = true;
                        k += 1;
                    } else {
                        break;
                    }
                }
                if saw_flag && k < q.len() && q.as_bytes()[k] == b')' {
                    i = k + 1;
                    continue;
                }
                if saw_flag && k < q.len() && q.as_bytes()[k] == b':' {
                    fold_dirty = true;
                    depth += 1;
                    i = k + 1;
                    continue;
                }
                return true;
            }
            depth += 1;
            i += 1;
            continue;
        }
        if c == b')' {
            if depth == 0 {
                return true;
            }
            depth -= 1;
            i += 1;
            if i < q.len() {
                let qch = q.as_bytes()[i];
                if qch == b'*' || qch == b'+' || qch == b'?' || qch == b'{' {
                    return true;
                }
            }
            continue;
        }
        if c == b'\\' && i + 1 < q.len() {
            let ec = q.as_bytes()[i + 1];
            if ec == b'A' || ec == b'z' || ec == b'b' || ec == b'B' || ec == b'<' || ec == b'>' {
                if tail_phase > 0 {
                    return true;
                }
                i += 2;
                continue;
            }
        }
        let mut cur_set = no_set;
        if c == b'[' {
            let Some(k) = skip_char_class(q, i) else {
                return true;
            };
            if !fold_dirty {
                cur_set = aset_from_class(q, i + 1, k - 1, in_fold);
            }
            i = k;
        } else if c == b'\\' {
            if i + 1 >= q.len() {
                return true;
            }
            let ec = q.as_bytes()[i + 1];
            if (ec == b'p' || ec == b'P')
                || ((ec == b'x' || ec == b'u' || ec == b'U')
                    && i + 2 < q.len()
                    && q.as_bytes()[i + 2] == b'{')
            {
                if i + 2 >= q.len() {
                    return true;
                }
                if q.as_bytes()[i + 2] == b'{' {
                    let mut k = i + 3;
                    while k < q.len() && q.as_bytes()[k] != b'}' {
                        k += 1;
                    }
                    if k >= q.len() {
                        return true;
                    }
                    i = k + 1;
                } else {
                    i += 3;
                }
            } else if ec == b'x' || ec == b'u' || ec == b'U' {
                let need: usize = if ec == b'x' {
                    4
                } else if ec == b'u' {
                    6
                } else {
                    10
                };
                if i + need > q.len() {
                    return true;
                }
                i += need;
            } else if (49..=57).contains(&ec) {
                return true;
            } else {
                if !fold_dirty {
                    if ec == b'd' {
                        cur_set = AtomSet {
                            ok: true,
                            non_ascii: true,
                            lo: 0x03FF_0000_0000_0000,
                            hi: 0,
                        };
                    } else if ec == b'w' {
                        cur_set = AtomSet {
                            ok: true,
                            non_ascii: true,
                            lo: 0x03FF_0000_0000_0000,
                            hi: 0x07FF_FFFE_87FF_FFFE,
                        };
                    } else if ec == b'n' || ec == b'r' || ec == b't' || is_regex_meta(ec) {
                        let b: u8 = match ec {
                            b'n' => b'\n',
                            b'r' => b'\r',
                            b't' => b'\t',
                            _ => ec,
                        };
                        let mut tmp = AtomSet {
                            ok: true,
                            non_ascii: false,
                            lo: 0,
                            hi: 0,
                        };
                        aset_add(&mut tmp, b, false);
                        cur_set = tmp;
                    }
                }
                i += 2;
            }
        } else if c == b'*' || c == b'+' || c == b'?' || c == b'{' {
            return true;
        } else if c >= 128 {
            i += scalar_len(c);
        } else {
            if !fold_dirty && c != b'.' {
                let mut tmp = AtomSet {
                    ok: true,
                    non_ascii: false,
                    lo: 0,
                    hi: 0,
                };
                aset_add(&mut tmp, c, in_fold);
                cur_set = tmp;
            }
            i += 1;
        }
        let mut cur_var = false;
        let mut cur_unbounded = false;
        let mut cur_min: usize = 1;
        if i < q.len() {
            let qc = q.as_bytes()[i];
            if qc == b'*' || qc == b'+' || qc == b'?' {
                cur_var = true;
                cur_unbounded = qc != b'?';
                if qc != b'+' {
                    cur_min = 0;
                }
                i += 1;
                if i < q.len() {
                    let mc = q.as_bytes()[i];
                    if mc == b'?' || mc == b'+' || mc == b'*' || mc == b'{' {
                        return true;
                    }
                }
            } else if qc == b'{' {
                let mut k = i + 1;
                let mut min_v: usize = 0;
                let mut saw_min = false;
                while k < q.len() && q.as_bytes()[k] >= b'0' && q.as_bytes()[k] <= b'9' {
                    saw_min = true;
                    if min_v < 1000000 {
                        min_v = min_v * 10 + (q.as_bytes()[k] - 48) as usize;
                    }
                    k += 1;
                }
                if k < q.len() && q.as_bytes()[k] == b',' {
                    k += 1;
                    let mut max_v: usize = 0;
                    let mut saw_max = false;
                    while k < q.len() && q.as_bytes()[k] >= b'0' && q.as_bytes()[k] <= b'9' {
                        saw_max = true;
                        if max_v < 1000000 {
                            max_v = max_v * 10 + (q.as_bytes()[k] - 48) as usize;
                        }
                        k += 1;
                    }
                    cur_var = !saw_max || !saw_min || max_v != min_v;
                    cur_unbounded = !saw_max;
                }
                if k >= q.len() || q.as_bytes()[k] != b'}' || !saw_min {
                    return true;
                }
                cur_min = min_v;
                i = k + 1;
                if i < q.len() {
                    let mc = q.as_bytes()[i];
                    if mc == b'?' || mc == b'+' || mc == b'*' || mc == b'{' {
                        return true;
                    }
                }
            }
        }
        if tail_phase == 2 {
            return true;
        }
        if tail_phase == 1 {
            if cur_unbounded
                && cur_set.ok
                && !cur_set.non_ascii
                && (cur_set.lo | tail_lo) == tail_lo
                && (cur_set.hi | tail_hi) == tail_hi
            {
                tail_phase = 2;
            } else {
                return true;
            }
        } else if saw_var_quant
            && !(prev_set.ok
                && cur_set.ok
                && (!prev_set.non_ascii || !cur_set.non_ascii)
                && (prev_set.lo & cur_set.lo) == 0
                && (prev_set.hi & cur_set.hi) == 0)
        {
            if prev_unbounded
                && prev_set.ok
                && !prev_set.non_ascii
                && !cur_var
                && cur_min >= 1
                && cur_set.ok
                && !cur_set.non_ascii
                && (cur_set.lo | prev_set.lo) == prev_set.lo
                && (cur_set.hi | prev_set.hi) == prev_set.hi
            {
                tail_phase = 1;
                tail_lo = prev_set.lo;
                tail_hi = prev_set.hi;
            } else {
                return true;
            }
        }
        saw_var_quant = cur_var;
        prev_unbounded = cur_unbounded;
        prev_set = cur_set;
    }
    depth != 0 || tail_phase == 1
}

/// Collects every non-overlapping leftmost-first match span of `m` on `line` starting at `start_at`,
/// reusing `sc` and failing with `ERR_PCRE_MATCH_LIMIT` if `m` exceeds the PCRE2 step budget.
/// `matched` reports that `m` hit the line at all: the trailing `\Z`/empty end-of-line match on an
/// unterminated last line is a hit with no span (ripgrep prints the line, `--json` lists no
/// submatch), while empty-match probes step a whole byte so they terminate on any UTF-8 input.
pub fn pcre_spans_line_scratch(
    m: &heme_regex::PcreMatcher,
    line: &[u8],
    start_at: usize,
    has_nl: bool,
    sc: &mut heme_regex::PcreScratch,
    matched: &mut bool,
) -> Result<Vec<Submatch>, os::Errno> {
    let mut out: Vec<Submatch> = Vec::new();
    let mut pos = start_at;
    let mut has_last_ne = false;
    let mut last_ne_end: usize = 0;
    loop {
        let sp_opt: Option<heme_regex::Span> = match m.try_find_at_scratch(line, pos, sc) {
            Ok(v) => v,
            Err(heme_regex::MatchLimitExceeded {}) => {
                return Err(os::Errno {
                    code: ERR_PCRE_MATCH_LIMIT,
                });
            }
        };
        match sp_opt {
            None => {
                break;
            }
            Some(sp) => {
                let hi: usize = if sp.hi < sp.lo { sp.lo } else { sp.hi };
                if sp.lo == hi {
                    if has_last_ne && sp.lo == last_ne_end {
                        if pos >= line.len() {
                            break;
                        }
                        pos += 1;
                        continue;
                    }
                    if sp.lo == line.len() && !has_nl && !line.is_empty() {
                        *matched = true;
                        break;
                    }
                    out.push(Submatch {
                        start: sp.lo,
                        end: hi,
                    });
                    *matched = true;
                    let base: usize = if hi > pos { hi } else { pos };
                    if base >= line.len() {
                        break;
                    }
                    pos = base + 1;
                } else {
                    out.push(Submatch {
                        start: sp.lo,
                        end: hi,
                    });
                    *matched = true;
                    has_last_ne = true;
                    last_ne_end = hi;
                    if hi > pos {
                        pos = hi;
                    } else {
                        if pos >= line.len() {
                            break;
                        }
                        pos += 1;
                    }
                }
            }
        }
    }
    Ok(out)
}

#[inline]
pub fn pcre_try_find_line(
    m: &heme_regex::PcreMatcher,
    line: &[u8],
    start_at: usize,
    sc: &mut heme_regex::PcreScratch,
) -> Result<Option<heme_regex::Span>, os::Errno> {
    Ok(match m.try_find_at_scratch(line, start_at, sc) {
        Ok(v) => v,
        Err(heme_regex::MatchLimitExceeded {}) => {
            return Err(os::Errno {
                code: ERR_PCRE_MATCH_LIMIT,
            });
        }
    })
}

/// Whole-buffer SIMD-prefiltered and scratch-reusing scanner driving `regex.PcreMatcher` into any `MatchSink`.
pub fn drive_pcre_block<S: MatchSink>(
    data: &[u8],
    m: &heme_regex::PcreMatcher,
    flags: MatchFlags,
    limit: Option<usize>,
    sink: &mut S,
) -> Result<(), os::Errno> {
    if budget_spent(limit) || data.is_empty() {
        return Ok(());
    }
    let mut matched_lines: usize = 0;
    if m.has_buf_prefilter(flags.crlf) {
        let needs_sc = m.buf_prefilter_needs_scratch();
        let next_p: usize = if !needs_sc {
            m.find_buf_candidate_fast(data, 0, flags.crlf)
        } else {
            0
        };
        if !needs_sc && next_p >= data.len() {
            return Ok(());
        }
        let mut sc = m.scratch();
        let is_start = m.buf_candidate_is_start();
        let mut from: usize = 0;
        let mut have_first = !needs_sc;
        while from < data.len() {
            let p: usize = if have_first {
                have_first = false;
                next_p
            } else if !needs_sc {
                m.find_buf_candidate_fast(data, from, flags.crlf)
            } else {
                m.find_buf_candidate(data, from, flags.crlf, &mut sc)
            };
            if p >= data.len() {
                return Ok(());
            }
            let start = line_begin(data, p);
            let line_end = find_byte(data, p, data.len(), NL);
            let full_end: usize = if line_end < data.len() {
                line_end + 1
            } else {
                line_end
            };
            let has_nl = full_end > line_end;
            let te = crlf_text_end(data, start, line_end, flags.crlf);
            let line = &data[start..te];
            if m.line_passes_prefilter(line) {
                let start_at: usize = if is_start && p >= start && p <= te {
                    p - start
                } else {
                    0
                };
                if flags.spans {
                    let mut line_hit = false;
                    let subs =
                        pcre_spans_line_scratch(m, line, start_at, has_nl, &mut sc, &mut line_hit)?;
                    if !subs.is_empty() {
                        for k in 0..subs.len() {
                            let sm = subs[k];
                            let _ =
                                sink.on_span(data, start + sm.start, start + sm.end, true, limit);
                        }
                        matched_lines += 1;
                        if reached_limit(matched_lines, limit) {
                            return Ok(());
                        }
                    } else if line_hit {
                        let _ = sink.on_span(data, start, start, false, limit);
                        matched_lines += 1;
                        if reached_limit(matched_lines, limit) {
                            return Ok(());
                        }
                    }
                } else if let Some(sp) = pcre_try_find_line(m, line, start_at, &mut sc)? {
                    let nxt = sink.on_span(data, start + sp.lo, start + sp.hi, false, limit);
                    matched_lines += 1;
                    if reached_limit(matched_lines, limit) || nxt >= data.len() {
                        return Ok(());
                    }
                }
            }
            if full_end == line_end && line_end == data.len() {
                return Ok(());
            }
            from = full_end;
        }
        return Ok(());
    }
    let mut sc = m.scratch();
    let min_line = m.min_line_bytes();
    let mut at: usize = 0;
    while at < data.len() {
        let line_end = find_byte(data, at, data.len(), NL);
        let full_end: usize = if line_end < data.len() {
            line_end + 1
        } else {
            line_end
        };
        let has_nl = full_end > line_end;
        let te = crlf_text_end(data, at, line_end, flags.crlf);
        let line = &data[at..te];
        if line.len() >= min_line {
            if flags.spans {
                let mut line_hit = false;
                let subs = pcre_spans_line_scratch(m, line, 0, has_nl, &mut sc, &mut line_hit)?;
                if !subs.is_empty() {
                    for k in 0..subs.len() {
                        let sm = subs[k];
                        let _ = sink.on_span(data, at + sm.start, at + sm.end, true, limit);
                    }
                    matched_lines += 1;
                    if reached_limit(matched_lines, limit) {
                        return Ok(());
                    }
                } else if line_hit {
                    let _ = sink.on_span(data, at, at, false, limit);
                    matched_lines += 1;
                    if reached_limit(matched_lines, limit) {
                        return Ok(());
                    }
                }
            } else if let Some(sp) = pcre_try_find_line(m, line, 0, &mut sc)? {
                let nxt = sink.on_span(data, at + sp.lo, at + sp.hi, false, limit);
                matched_lines += 1;
                if reached_limit(matched_lines, limit) || nxt >= data.len() {
                    return Ok(());
                }
            }
        }
        if full_end == line_end && line_end == data.len() {
            break;
        }
        at = full_end;
    }
    Ok(())
}
