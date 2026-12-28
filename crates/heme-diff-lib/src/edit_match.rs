//! `pkg/diff/edit_match.blood`.
use crate::*;

/// One matched span, in the source's own bytes.
#[derive(Clone, Copy, Debug)]
pub struct MatchSpan {
    pub start: u64,
    pub end: u64,
}

/// Which pass of `matchView` answered.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MatchTier {
    Exact,
    Unicode,
    Trailing,
    None,
}

/// Every span `edit.ts` would replace, and the pass that found them.
#[derive(Clone, Debug)]
pub struct MatchSet {
    pub spans: Vec<MatchSpan>,
    pub tier: MatchTier,
}

/// The largest `before x after` alignment table `with_region_endings` will build. Past it the
/// region keeps the fallback ending, which is what the old text used; a mixed-ending region that
/// big is a whole-file replacement, not an edit.
pub(crate) const ALIGN_MAX_CELLS: u64 = 4000000;

/// The codepoint at `d[i]` and how many bytes it took, when those bytes are one valid RFC 3629
/// sequence. Anything malformed — a bad continuation byte, an overlong form, a surrogate, a value
/// past U+10FFFF, a truncated tail — is one opaque byte, so both sides of every comparison read it
/// the same way and a span can never move because of it.
pub(crate) fn decode_scalar(d: &[u8], i: u64) -> (u32, u64) {
    let b = d[i as usize];
    let dec: Decoded = match rt::bytes::decode_utf8_at(d, i) {
        Ok(v) => v,
        Err(_) => return (b as u32, 1),
    };
    let cp: u32 = dec.c;
    (cp, dec.len)
}

/// The ASCII twin `normalizeForMatch` rewrites `cp` to: 28 codepoints of typographic quotes,
/// dashes and spaces. Every other codepoint is itself.
pub(crate) fn normalized_cp(cp: u32) -> u32 {
    if cp >= 0x2018 && cp <= 0x201b {
        0x27
    } else if cp >= 0x201c && cp <= 0x201f {
        0x22
    } else if (cp >= 0x2010 && cp <= 0x2015) || cp == 0x2212 {
        0x2d
    } else if (cp >= 0x2002 && cp <= 0x200a)
        || cp == 0xa0
        || cp == 0x202f
        || cp == 0x205f
        || cp == 0x3000
    {
        0x20
    } else {
        cp
    }
}

/// The normalized codepoint at `d[i]` and its byte width.
#[inline]
pub(crate) fn norm_scalar(d: &[u8], i: u64) -> (u32, u64) {
    let (cp, len) = decode_scalar(d, i);
    if len == 1 {
        return (cp, 1);
    }
    (normalized_cp(cp), len)
}

/// How many bytes `d[i]`'s scalar becomes in the normalized buffer: one for a typographic scalar,
/// its own width for everything else (including an opaque malformed byte).
#[inline]
pub(crate) fn norm_width(cp: u32, len: u64) -> u64 {
    if len > 1 && cp < 0x80 { 1 } else { len }
}

/// Whether `cp` is whitespace to JavaScript's `trimEnd` (WhiteSpace + LineTerminator).
pub(crate) fn is_js_space(cp: u32) -> bool {
    cp == 0x20
        || (cp >= 0x09 && cp <= 0x0d)
        || cp == 0xa0
        || cp == 0x1680
        || (cp >= 0x2000 && cp <= 0x200a)
        || cp == 0x2028
        || cp == 0x2029
        || cp == 0x202f
        || cp == 0x205f
        || cp == 0x3000
        || cp == 0xfeff
}

/// The end of `d[from..to]` after `String.prototype.trimEnd`.
pub(crate) fn trim_end_js(d: &[u8], from: u64, to: u64) -> u64 {
    let mut e = to;
    while e > from {
        let b = d[e.wrapping_sub(1) as usize];
        if b < 0x80 {
            if is_js_space(b as u32) {
                e = e.wrapping_sub(1);
            } else {
                return e;
            }
        } else {
            let mut s = e.wrapping_sub(1);
            let mut back: u64 = 0;
            while s > from && back < 3 && (d[s as usize] & 0xc0) == 0x80 {
                s = s.wrapping_sub(1);
                back = back.wrapping_add(1);
            }
            let (cp, len) = decode_scalar(d, s);
            if s.wrapping_add(len) != e {
                return e;
            }
            if len > 1 && is_js_space(cp) {
                e = s;
            } else {
                return e;
            }
        }
    }
    e
}

/// Whether two already-hashed keys hold the same normalized, right-trimmed text.
pub fn key_same(a: &[u8], a0: u64, a1: u64, b: &[u8], b0: u64, b1: u64) -> bool {
    let ae = trim_end_js(a, a0, a1);
    let be = trim_end_js(b, b0, b1);
    if ascii_range(a, a0, ae) && ascii_range(b, b0, be) {
        return ae - a0 == be - b0
            && rt::bytes::eq(&a[a0 as usize..ae as usize], &b[b0 as usize..be as usize]);
    }
    let mut i = a0;
    let mut j = b0;
    while i < ae && j < be {
        let (ca, la) = norm_scalar(&a[..ae as usize], i);
        let (cb, lb) = norm_scalar(&b[..be as usize], j);
        if ca != cb || norm_width(ca, la) != norm_width(cb, lb) {
            return false;
        }
        i += la;
        j += lb;
    }
    i == ae && j == be
}

/// Every non-overlapping occurrence of `needle` in `hay` (`String.prototype.indexOf` at each step).
/// `std.bytes.find` probes the needle's two rarest bytes at their own distance, so a needle whose
/// first byte is everywhere (`"` or `space`) still costs one probe per candidate pair rather
/// than a stop at every one of them.
pub fn find_all(hay: &[u8], needle: &[u8]) -> Vec<MatchSpan> {
    let mut out: Vec<MatchSpan> = Vec::new();
    if needle.is_empty() || hay.len() < needle.len() {
        return out;
    }
    let mut at: u64 = 0;
    while (at + needle.len() as u64) <= hay.len() as u64 {
        let hit = rt::bytes::find(hay, at, hay.len() as u64, needle);
        if hit + needle.len() as u64 > hay.len() as u64 {
            break;
        }
        out.push(MatchSpan {
            start: hit,
            end: hit + needle.len() as u64,
        });
        at = hit + needle.len() as u64;
    }
    out
}

/// `s.replaceAll("\r\n", "\n")`: the runs between carriage returns are copied whole, so a file
/// with no `\r` costs one copy and a CRLF file one copy plus a byte per line.
pub fn lf_view(s: &[u8]) -> Bytes {
    let mut out = Bytes::with_capacity(s.len());
    let mut run: u64 = 0;
    let mut at: u64 = 0;
    while at < s.len() as u64 {
        let cr = rt::bytes::find_byte(s, at, s.len() as u64, 0x0d);
        if cr >= s.len() as u64 {
            break;
        }
        if cr + 1 < s.len() as u64 && s[(cr + 1) as usize] == 0x0a {
            rt::push_bytes(&mut out, &s[run as usize..cr as usize]);
            rt::push_byte(&mut out, b'\n');
            run = cr + 2;
            at = cr + 2;
        } else {
            at = cr + 1;
        }
    }
    rt::push_bytes(&mut out, &s[run as usize..s.len()]);
    out
}

/// `normalizeForMatch`: the typographic quotes, dashes and spaces as their ASCII twins.
pub fn normalize_copy(s: &[u8]) -> Bytes {
    let n: u64 = s.len() as u64;
    let mut out = Bytes::with_capacity(n as usize);
    let v_hi = U8x32::splat(0x80);
    let mut i: u64 = 0;
    while i < n {
        let run: u64 = i;
        if n >= 32 {
            let lim: u64 = n - 32;
            while i <= lim {
                let m: u32 = U8x32::load(s, i as usize).ge(v_hi).bitmask();
                if m != 0 {
                    i += (m as u64).trailing_zeros() as u64;
                    break;
                }
                i += 32;
            }
        }
        while i < n && s[i as usize] < 0x80 {
            i += 1;
        }
        if i > run {
            rt::push_bytes(&mut out, &s[run as usize..i as usize]);
        }
        if i >= n {
            break;
        }
        let (cp, len) = norm_scalar(s, i);
        if len == 1 && cp == s[i as usize] as u32 {
            rt::push_byte(&mut out, s[i as usize]);
        } else if cp < 0x80 {
            rt::push_byte(&mut out, cp as u8);
        } else {
            rt::bytes::bytes_::push_scalar(&mut out, cp);
        }
        i += len;
    }
    out
}

/// Maps view offsets back to the source in one forward pass: each collapsed `\r\n` shifts
/// everything after it by a byte, so a single cursor answers every span in O(source + spans).
/// The spans must ascend, which every finder in this file returns.
#[inline]
pub(crate) fn advance_crlf_cursor(source: &[u8], i: &mut u64, k: &mut u64, target: u64) {
    let slen: u64 = source.len() as u64;
    while *i < slen && *i - *k < target {
        let rem_view: u64 = target - (*i - *k);
        let limit: u64 = if rem_view < slen - *i {
            *i + rem_view
        } else {
            slen
        };
        *i = rt::bytes::find_byte(source, *i, limit, 0x0d);
        if *i >= limit {
            break;
        }
        if *i + 1 < slen && source[(*i + 1) as usize] == 0x0a {
            *k += 1;
            *i += 2;
        } else {
            *i += 1;
        }
    }
}

pub fn remap_crlf(source: &[u8], spans: &Vec<MatchSpan>) -> Vec<MatchSpan> {
    let mut out: Vec<MatchSpan> = Vec::with_capacity(spans.len());
    let mut i: u64 = 0;
    let mut k: u64 = 0;
    for n in 0..spans.len() as u64 {
        let m = spans[n as usize];
        advance_crlf_cursor(source, &mut i, &mut k, m.start);
        let start = m.start + k;
        advance_crlf_cursor(source, &mut i, &mut k, m.end);
        out.push(MatchSpan {
            start,
            end: m.end + k,
        });
    }
    out
}

/// Every line of `view` as its start offset and its key hash: one pass, two vectors, no per-line
/// struct, so a 2,000-line miss allocates 32 KiB and hashes each line once.
pub fn line_keys(view: &[u8]) -> (Vec<u64>, Vec<u64>) {
    let est = estimate_lines(view);
    let mut starts: Vec<u64> = Vec::with_capacity(est.wrapping_add(1) as usize);
    let mut keys: Vec<u64> = Vec::with_capacity(est as usize);
    let mut at: u64 = 0;
    let mut base: u64 = 0;
    let nlv = U8x32::splat(b'\n');
    if view.len() >= 64 {
        let lim = (view.len() as u64).wrapping_sub(64);
        while base <= lim {
            let w0_: &[_; 64] = rt::window(view, base);
            let m0 = U8x32::load(w0_, 0).eq(nlv).bitmask() as u64;
            let m1 = U8x32::load(w0_, 32).eq(nlv).bitmask() as u64;
            let mut mask = m0 | (m1 << 32);
            while mask != 0 {
                let nl = base.wrapping_add(mask.trailing_zeros() as u64);
                starts.push(at);
                let ce = if nl > at && view[nl.wrapping_sub(1) as usize] == 0x0d {
                    nl.wrapping_sub(1)
                } else {
                    nl
                };
                keys.push(key_hash(view, at, ce));
                at = nl.wrapping_add(1);
                mask &= mask.wrapping_sub(1);
            }
            base = base.wrapping_add(64);
        }
    }
    while at < view.len() as u64 {
        let nl = rt::bytes::find_byte(view, at, view.len() as u64, b'\n');
        let text_end = if nl < view.len() as u64 {
            nl
        } else {
            view.len() as u64
        };
        let next = if nl < view.len() as u64 {
            nl.wrapping_add(1)
        } else {
            view.len() as u64
        };
        starts.push(at);
        let ce = if text_end > at && view[text_end.wrapping_sub(1) as usize] == 0x0d {
            text_end.wrapping_sub(1)
        } else {
            text_end
        };
        keys.push(key_hash(view, at, ce));
        at = next;
    }
    starts.push(view.len() as u64);
    (starts, keys)
}

/// The end of a line's text whose next line starts at `next`: a trailing newline and the carriage
/// return before it do not belong to the line.
#[inline]
pub(crate) fn line_text_end(view: &[u8], next: u64) -> u64 {
    if next > 0 && view[(next - 1) as usize] == 0x0a {
        if next >= 2 && view[(next - 2) as usize] == 0x0d {
            next - 2
        } else {
            next - 1
        }
    } else {
        next
    }
}

pub(crate) fn find_line_occurrences_kmp(
    view: &[u8],
    search: &[u8],
    starts: &[u64],
    keys: &[u64],
    exp_starts: &[u64],
    exp_ends: &[u64],
    exp_keys: &[u64],
    lines: u64,
    want: u64,
    trailing: bool,
    out: &mut Vec<MatchSpan>,
) {
    let mut lps: Vec<u64> = vec![0; want as usize];
    let mut len: u64 = 0;
    let mut p: u64 = 1;
    while p < want {
        if exp_keys[p as usize] == exp_keys[len as usize] {
            len += 1;
            lps[p as usize] = len;
            p += 1;
        } else if len > 0 {
            len = lps[(len - 1) as usize];
        } else {
            p += 1;
        }
    }
    let mut ti: u64 = 0;
    let mut pj: u64 = 0;
    while ti < lines {
        if keys[ti as usize] == exp_keys[pj as usize] {
            ti += 1;
            pj += 1;
            if pj == want {
                let i: u64 = ti - want;
                let start = starts[i as usize];
                let last_start = starts[(i + want - 1) as usize];
                let last_end = starts[(i + want) as usize];
                let last_newline = last_end > last_start && view[(last_end - 1) as usize] == 0x0a;
                let overlaps = !out.is_empty() && out[out.len() - 1].end > start;
                if !overlaps && (!trailing || last_newline) {
                    let mut ok = true;
                    let mut c: u64 = 0;
                    while c < want {
                        let ls = starts[(i + c) as usize];
                        let le = line_text_end(view, starts[(i + c + 1) as usize]);
                        if !key_same(
                            view,
                            ls,
                            le,
                            search,
                            exp_starts[c as usize],
                            exp_ends[c as usize],
                        ) {
                            ok = false;
                            break;
                        }
                        c += 1;
                    }
                    if ok {
                        let end = if trailing {
                            last_end
                        } else {
                            line_text_end(view, last_end)
                        };
                        out.push(MatchSpan { start, end });
                        if trailing {
                            pj = 0;
                            continue;
                        }
                    }
                }
                pj = lps[(want - 1) as usize];
            }
        } else if pj > 0 {
            pj = lps[(pj - 1) as usize];
        } else {
            ti += 1;
        }
    }
}

/// `findLineOccurrences`: every line block whose lines match the search's after normalization and
/// right trimming, dropping candidates that overlap one already taken. The keys are hashes, so a
/// miss costs one hash pass and integer compares, never a regex chain per candidate line.
pub fn find_line_occurrences(view: &[u8], search: &[u8]) -> Vec<MatchSpan> {
    let mut out: Vec<MatchSpan> = Vec::new();
    if search.is_empty() {
        return out;
    }
    let trailing = search[search.len() - 1] == 0x0a;
    let mut exp_starts: Vec<u64> = Vec::new();
    let mut exp_ends: Vec<u64> = Vec::new();
    let mut at: u64 = 0;
    while at <= search.len() as u64 {
        let nl = rt::bytes::find_byte(search, at, search.len() as u64, b'\n');
        if nl >= search.len() as u64 {
            exp_starts.push(at);
            exp_ends.push(search.len() as u64);
            at = search.len() as u64 + 1;
        } else {
            exp_starts.push(at);
            exp_ends.push(nl);
            at = nl + 1;
        }
    }
    let mut want = exp_starts.len() as u64;
    if trailing && want > 0 {
        want -= 1;
    }
    if want == 0 {
        return out;
    }
    if !has_mappable(search) && !has_mappable(view) {
        let mut bs: u64 = 0;
        let mut be: u64 = 0;
        for j in 0..want {
            let te = trim_end_js(search, exp_starts[j as usize], exp_ends[j as usize]);
            if te - exp_starts[j as usize] > be - bs {
                bs = exp_starts[j as usize];
                be = te;
            }
        }
        if be > bs
            && rt::bytes::find(
                view,
                0,
                view.len() as u64,
                &search[bs as usize..be as usize],
            ) >= view.len() as u64
        {
            return out;
        }
    }
    let (starts, keys) = line_keys(view);
    let lines = starts.len() as u64 - 1;
    if lines < want {
        return out;
    }
    let mut exp_keys: Vec<u64> = Vec::with_capacity(want as usize);
    for j in 0..want {
        exp_keys.push(key_hash(
            search,
            exp_starts[j as usize],
            exp_ends[j as usize],
        ));
    }
    if want > 4 {
        find_line_occurrences_kmp(
            view,
            search,
            &starts,
            &keys,
            &exp_starts,
            &exp_ends,
            &exp_keys,
            lines,
            want,
            trailing,
            &mut out,
        );
        return out;
    }
    let mut i: u64 = 0;
    while i + want <= lines {
        let mut ok = true;
        let mut j: u64 = 0;
        while j < want {
            if keys[(i + j) as usize] != exp_keys[j as usize] {
                ok = false;
                j = want;
            } else {
                let ls = starts[(i + j) as usize];
                let le = line_text_end(view, starts[(i + j + 1) as usize]);
                if !key_same(
                    view,
                    ls,
                    le,
                    search,
                    exp_starts[j as usize],
                    exp_ends[j as usize],
                ) {
                    ok = false;
                    j = want;
                } else {
                    j += 1;
                }
            }
        }
        if ok {
            let last_start = starts[(i + want - 1) as usize];
            let last_end = starts[(i + want) as usize];
            let last_newline = last_end > last_start && view[(last_end - 1) as usize] == 0x0a;
            let last_content = line_text_end(view, last_end);
            if !trailing || last_newline {
                let start = starts[i as usize];
                let end = if trailing { last_end } else { last_content };
                // Candidates ascend and every span kept so far is disjoint, so the last one is
                // the only span that can overlap this candidate.
                let mut overlaps = false;
                if !out.is_empty() {
                    let last = out[out.len() - 1];
                    if last.end > start {
                        overlaps = true;
                    }
                }
                if !overlaps {
                    out.push(MatchSpan { start, end });
                }
            }
        }
        i += 1;
    }
    out
}

/// Every match of the normalized `needle` in `view`, in the view's own bytes, without ever
/// building the normalized file: one vector pass to the next place a match could start, then a
/// word compare. This is `findOccurrences(normalizeForMatch(view), normalizeForMatch(search))`
/// at one pass over the source instead of a 5 MiB copy, a second search of it, and a walk back.
/// Past a linear compare budget on a valid UTF-8 needle of length at least 2, hands the remainder
/// to `find_normalized_kmp` so repeated prefixes stay linear in `view.len + needle.len`.
pub fn find_normalized(view: &[u8], needle: &[u8]) -> Vec<MatchSpan> {
    let mut out: Vec<MatchSpan> = Vec::new();
    if needle.is_empty() || view.len() < needle.len() {
        return out;
    }
    let first = needle[0];
    let budget: u64 = (view.len() as u64).saturating_mul(2).saturating_add(64);
    let mut work: u64 = 0;
    let mut can_kmp = needle.len() >= 2;
    let mut at: u64 = 0;
    while view.len() as u64 - at >= needle.len() as u64 {
        let hit = next_norm_start(view, at, first);
        if hit >= view.len() as u64 || view.len() as u64 - hit < needle.len() as u64 {
            break;
        }
        match norm_match_end_work(view, hit, needle, &mut work) {
            Some(end) => {
                out.push(MatchSpan { start: hit, end });
                at = end;
            }
            None => {
                at = hit + 1;
            }
        }
        if can_kmp && work > budget && view.len() as u64 - at >= needle.len() as u64 {
            if rt::bytes::is_valid_utf8(needle) {
                find_normalized_kmp(view, at, needle, &mut out);
                return out;
            }
            can_kmp = false;
        }
    }
    out
}

/// Advances the streaming KMP matcher by one normalized byte spanning `src_start..src_end` in
/// `view`, storing active candidate start offsets in the `starts` ring buffer.
#[inline]
pub(crate) fn kmp_feed_norm(
    needle: &[u8],
    lps: &[u64],
    starts: &mut Vec<u64>,
    head: &mut u64,
    matched: &mut u64,
    b: u8,
    src_start: u64,
    src_end: u64,
    out: &mut Vec<MatchSpan>,
) {
    let m = needle.len() as u64;
    while *matched > 0 && needle[*matched as usize] != b {
        let next_m = lps[(*matched - 1) as usize];
        *head += *matched - next_m;
        if *head >= m {
            *head -= m;
        }
        *matched = next_m;
    }
    if needle[*matched as usize] == b {
        let mut slot = *head + *matched;
        if slot >= m {
            slot -= m;
        }
        starts[slot as usize] = src_start;
        *matched += 1;
        if *matched == m {
            out.push(MatchSpan {
                start: starts[*head as usize],
                end: src_end,
            });
            *matched = 0;
            *head = 0;
        }
    }
}

/// Linear-time streaming KMP tail for `find_normalized` over `view[from..]`. Caller guarantees
/// `needle` is valid UTF-8 so a match cannot begin on a continuation byte or end mid-scalar, and
/// any mid-scalar `from` self-synchronizes at the next scalar boundary with `matched == 0`.
#[cold]
pub(crate) fn find_normalized_kmp(view: &[u8], from: u64, needle: &[u8], out: &mut Vec<MatchSpan>) {
    let m = needle.len() as u64;
    if m == 0 || from >= view.len() as u64 || view.len() as u64 - from < m {
        return;
    }
    let mut lps: Vec<u64> = vec![0; m as usize];
    let mut plen: u64 = 0;
    let mut p: u64 = 1;
    while p < m {
        if needle[p as usize] == needle[plen as usize] {
            plen += 1;
            lps[p as usize] = plen;
            p += 1;
        } else if plen > 0 {
            plen = lps[(plen - 1) as usize];
        } else {
            p += 1;
        }
    }
    let mut starts: Vec<u64> = vec![0; m as usize];
    let mut head: u64 = 0;
    let mut matched: u64 = 0;
    let lps_v = &lps[..];
    let mut v = from;
    while v < view.len() as u64 {
        let b = view[v as usize];
        if b < 0x80 {
            kmp_feed_norm(
                needle,
                lps_v,
                &mut starts,
                &mut head,
                &mut matched,
                b,
                v,
                v + 1,
                out,
            );
            v += 1;
        } else {
            let (cp, len) = norm_scalar(view, v);
            if norm_width(cp, len) == 1 {
                kmp_feed_norm(
                    needle,
                    lps_v,
                    &mut starts,
                    &mut head,
                    &mut matched,
                    cp as u8,
                    v,
                    v + len,
                    out,
                );
            } else {
                for k in 0u64..len {
                    let pos = v + k;
                    kmp_feed_norm(
                        needle,
                        lps_v,
                        &mut starts,
                        &mut head,
                        &mut matched,
                        view[pos as usize],
                        pos,
                        pos + 1,
                        out,
                    );
                }
            }
            v += len;
        }
    }
}

/// The next view offset at or after `from` where a normalized match could begin: a byte already
/// equal to the needle's first byte, or a typographic lead whose scalar normalizes to it. Thirty-
/// two bytes are tested per step, so plain ASCII is crossed at vector speed and only a candidate
/// or a mappable byte is looked at one scalar at a time.
pub fn next_norm_start(view: &[u8], from: u64, first: u8) -> u64 {
    // Only the four ASCII bytes the typographic map writes can be reached through a lead byte:
    // `space`, `'`, `"` and `-`. For any other first byte the mask is one compare a lane, which
    // is what a file of typographic quotes needs instead of a decode at every one of them.
    let leads = first == 0x20 || first == 0x27 || first == 0x22 || first == 0x2d;
    let mut at = from;
    while view.len() as u64 - at >= 32 {
        let v: U8x32 = U8x32::load(view, at as usize);
        let mut m: u32 = v.eq(U8x32::splat(first)).bitmask();
        if leads {
            m = m
                | (v.eq(U8x32::splat(0xc2u8))
                    | v.eq(U8x32::splat(0xe2u8))
                    | v.eq(U8x32::splat(0xe3u8)))
                .bitmask();
        }
        let mut bits = m;
        while bits != 0 {
            let lane = bits.trailing_zeros() as u32;
            let hit = at + lane as u64;
            if norm_starts_at(view, hit, first) {
                return hit;
            }
            bits = bits & (bits - 1);
        }
        at += 32;
    }
    while at < view.len() as u64 {
        if norm_starts_at(view, at, first) {
            return at;
        }
        at += 1;
    }
    view.len() as u64
}

/// Whether a normalized match could start at `view[i]`: the byte is already the needle's first
/// byte, or it opens a typographic scalar that normalizes to it.
#[inline]
pub(crate) fn norm_starts_at(view: &[u8], i: u64, first: u8) -> bool {
    let b = view[i as usize];
    if b == first {
        return true;
    }
    if b < 0xc2 || b > 0xe3 {
        return false;
    }
    let (cp, len) = decode_scalar(view, i);
    len > 1 && normalized_cp(cp) == first as u32
}

#[inline]
pub(crate) fn norm_match_end_work(
    view: &[u8],
    at: u64,
    needle: &[u8],
    work: &mut u64,
) -> Option<u64> {
    let mut v = at;
    let mut n: u64 = 0;
    let mut matched = true;
    while n < needle.len() as u64 {
        if v >= view.len() as u64 {
            matched = false;
            break;
        }
        if needle.len() as u64 - n >= 8 && view.len() as u64 - v >= 8 {
            let wv = load_u64_le(view, v);
            let wn = load_u64_le(needle, n);
            if ((wv | wn) & 0x8080_8080_8080_8080) == 0 {
                if wv != wn {
                    matched = false;
                    break;
                }
                v += 8;
                n += 8;
                continue;
            }
        }
        if view[v as usize] < 0x80 {
            if needle[n as usize] != view[v as usize] {
                matched = false;
                break;
            }
            v += 1;
            n += 1;
        } else {
            let (cp, len) = norm_scalar(view, v);
            if norm_width(cp, len) == 1 {
                if needle[n as usize] != cp as u8 {
                    matched = false;
                    break;
                }
                v += len;
                n += 1;
            } else {
                if needle.len() as u64 - n < len {
                    matched = false;
                    break;
                }
                if !rt::bytes::eq(
                    &view[v as usize..(v + len) as usize],
                    &needle[n as usize..(n + len) as usize],
                ) {
                    matched = false;
                    break;
                }
                v += len;
                n += len;
            }
        }
    }
    *work = (*work).saturating_add((v - at) + 1);
    if matched { Some(v) } else { None }
}

/// The view offset just past the match at `at`, when `view[at..]` normalizes to `needle`: eight
/// bytes at a time while both sides are ASCII (which is all of a code line), one scalar at a time
/// where a typographic scalar or a non-ASCII byte interrupts.
pub fn norm_match_end(view: &[u8], at: u64, needle: &[u8]) -> Option<u64> {
    let mut work: u64 = 0;
    norm_match_end_work(view, at, needle, &mut work)
}

/// The three passes over one LF view: exact, typographic, then trailing-whitespace lines. A source
/// with no mappable codepoint skips the middle pass entirely, which is the common case for code
/// and the difference between four regex passes per line and one hash pass over the file.
pub fn cascade(source: &[u8], view: &[u8], needle: &[u8], has_cr: bool) -> MatchSet {
    let empty: Vec<MatchSpan> = Vec::new();
    let mut found = find_all(view, needle);
    let mut tier = MatchTier::None;
    if !found.is_empty() {
        tier = MatchTier::Exact;
    } else {
        if has_mappable(view) || has_mappable(needle) {
            let ns_b = normalize_copy(needle);
            let ns = &ns_b[..];
            let norm_hits = find_normalized(view, ns);
            if !norm_hits.is_empty() {
                tier = MatchTier::Unicode;
                for k in 0..norm_hits.len() as u64 {
                    found.push(norm_hits[k as usize]);
                }
            }
        }
        if found.is_empty() {
            let line_hits = find_line_occurrences(view, needle);
            if !line_hits.is_empty() {
                tier = MatchTier::Trailing;
                for k in 0..line_hits.len() as u64 {
                    found.push(line_hits[k as usize]);
                }
            }
        }
    }
    if found.is_empty() {
        return MatchSet {
            spans: empty,
            tier: MatchTier::None,
        };
    }
    let mapped = if has_cr {
        remap_crlf(source, &found)
    } else {
        found
    };
    MatchSet {
        spans: mapped,
        tier,
    }
}

/// Whether any byte could open a codepoint the typographic map rewrites: U+00A0 opens with C2 and
/// the U+2000 / U+3000 blocks with E2 / E3. A continuation byte is never C2, E2 or E3, so the test
/// is exact, and it is the same 32-lane mask `std.bytes.find_byte3` scans with.
pub fn has_mappable(d: &[u8]) -> bool {
    if d.is_empty() {
        return false;
    }
    rt::bytes::find_byte3(d, 0, d.len() as u64, 0xc2, 0xe2, 0xe3) < d.len() as u64
}

pub(crate) fn edit_matches_cr(source: &[u8], search: &[u8], has_cr: bool) -> MatchSet {
    let s_has_cr = rt::bytes::find_byte(search, 0, search.len() as u64, 0x0d) < search.len() as u64;
    if !has_cr && !s_has_cr {
        return cascade(source, source, search, false);
    }
    let sb = if s_has_cr {
        lf_view(search)
    } else {
        Bytes::new()
    };
    let needle = if s_has_cr { &sb[..] } else { search };
    if has_cr {
        let vb = lf_view(source);
        cascade(source, &vb, needle, true)
    } else {
        cascade(source, source, needle, false)
    }
}

/// `matchView`'s cascade over `source`, answering spans in the source's own byte offsets (CRLF
/// included). Both `blood_edit_find` and `blood_edit_replace` read this.
pub fn edit_matches(source: &[u8], search: &[u8]) -> MatchSet {
    if search.is_empty() {
        return MatchSet {
            spans: Vec::new(),
            tier: MatchTier::None,
        };
    }
    let has_cr = rt::bytes::find_byte(source, 0, source.len() as u64, 0x0d) < source.len() as u64;
    edit_matches_cr(source, search, has_cr)
}

/// Whether every byte in `d[from..to]` is ASCII, so no typographic mapping can apply: the hot
/// case for source code, and eight bytes at a time the cheap one to test.
#[inline]
pub fn ascii_range(d: &[u8], from: u64, to: u64) -> bool {
    let mut i = from;
    if to - from >= 8 {
        while i + 8 <= to {
            if (load_u64_le(d, i) & 0x8080_8080_8080_8080) != 0 {
                return false;
            }
            i += 8;
        }
        if i < to {
            return (load_u64_le(d, to - 8) & 0x8080_8080_8080_8080) == 0;
        }
    }
    while i < to {
        if d[i as usize] >= 0x80 {
            return false;
        }
        i += 1;
    }
    true
}

/// Word-wise FNV-1a over `d[from..to]`, and whether every byte was ASCII: one pass answers both,
/// so the ASCII line — every line of code — needs neither a separate range test nor a second walk.
#[inline]
pub fn hash_words(d: &[u8], from: u64, to: u64) -> (u64, bool) {
    let n = to.wrapping_sub(from);
    let mut h: u64 = FNV_OFFSET ^ n;
    let mut high: u64 = 0;
    let mut i = from;
    if n >= 8 {
        while i.wrapping_add(8) <= to {
            let w = load_u64_le(d, i);
            high = high | w;
            h = (h ^ w).wrapping_mul(FNV_PRIME);
            i = i.wrapping_add(8);
        }
        if i < to {
            let w = load_u64_le(d, to.wrapping_sub(8));
            high = high | w;
            h = (h ^ w).wrapping_mul(FNV_PRIME);
        }
        return (h, (high & 0x8080_8080_8080_8080) == 0);
    }
    while i < to {
        let b = d[i as usize];
        high = high | b as u64;
        h = (h ^ b as u64).wrapping_mul(FNV_PRIME);
        i = i.wrapping_add(1);
    }
    (h, high < 0x80)
}

/// The `findLineOccurrences` key: the normalized, right-trimmed text of `d[from..to]`, hashed.
#[inline]
pub fn key_hash(d: &[u8], from: u64, to: u64) -> u64 {
    let end = if to > from && d[(to - 1) as usize] > 0x20 && d[(to - 1) as usize] < 0x80 {
        to
    } else {
        trim_end_js(d, from, to)
    };
    let (h, ascii) = hash_words(d, from, end);
    if ascii {
        return h;
    }
    // A line with typography hashes the bytes it normalizes to, not its codepoints, so "'x'" and
    // "‘x’" produce one key: the line tier's hash filter and `align_lines` both compare keys, and
    // an ASCII search must still find its typographic twin after trimming.
    // A line of ordinary code fits this scratch, so the typographic tier allocates nothing at all;
    // a longer line falls back to `normalize_copy`.
    let mut scratch: [u8; 160] = [0u8; 160];
    let cap = scratch.len() as u64;
    match normalize_into(d, from, end, &mut scratch, cap) {
        Some(n) => {
            let small = &scratch[..n as usize];
            hash_words(small, 0, n).0
        }
        None => {
            let norm = normalize_copy(&d[from as usize..end as usize]);
            hash_words(&norm, 0, norm.len() as u64).0
        }
    }
}

/// The bytes `d[from..to]` normalizes to, written into `buf`, or `None` when they do not fit
/// `cap`: the same bytes `normalize_copy` would allocate, without the allocation.
pub fn normalize_into(d: &[u8], from: u64, to: u64, buf: &mut [u8], cap: u64) -> Option<u64> {
    let mut at = from;
    let mut n: u64 = 0;
    while at < to {
        // Eight plain bytes at a time, so a code line pays a scalar walk only where its
        // typography begins rather than once per byte.
        while to - at >= 8 && n + 8 <= cap {
            let w = load_u64_le(d, at);
            if (w & 0x8080_8080_8080_8080) != 0 {
                break;
            }
            store_u64_le(buf, n, w);
            at += 8;
            n += 8;
        }
        while at < to && d[at as usize] < 0x80 && n < cap {
            buf[n as usize] = d[at as usize];
            n += 1;
            at += 1;
        }
        if at >= to {
            break;
        }
        let (cp, len) = norm_scalar(&d[..to as usize], at);
        let w = norm_width(cp, len);
        if n + w > cap {
            return None;
        }
        if w == 1 {
            buf[n as usize] = cp as u8;
        } else {
            for k in 0..len {
                buf[(n + k) as usize] = d[(at + k) as usize];
            }
        }
        n += w;
        at += len;
    }
    Some(n)
}

pub fn copy_bytes(d: &[u8]) -> Bytes {
    let mut out = Bytes::with_capacity(d.len());
    rt::push_bytes(&mut out, d);
    out
}

/// `a.replaceAll("\r", "") == b.replaceAll("\r", "")`: the pair that asks `edit.ts` to change the
/// line endings themselves. Nothing is allocated: both sides are walked with carriage returns
/// skipped, which is the whole of the test.
pub fn same_without_cr(a: &[u8], b: &[u8]) -> bool {
    let mut i: u64 = 0;
    let mut j: u64 = 0;
    loop {
        let p = rt::bytes::common_prefix_len(&a[i as usize..a.len()], &b[j as usize..b.len()]);
        i = skip_cr(a, i + p);
        j = skip_cr(b, j + p);
        if i >= a.len() as u64 || j >= b.len() as u64 {
            return i >= a.len() as u64 && j >= b.len() as u64;
        }
        if a[i as usize] != b[j as usize] {
            return false;
        }
    }
}

/// The first offset at or after `at` in `s` that is not a carriage return.
#[inline]
pub(crate) fn skip_cr(s: &[u8], at: u64) -> u64 {
    let mut i = at;
    while i < s.len() as u64 && s[i as usize] == 0x0d {
        i += 1;
    }
    i
}

/// The replaced file, exactly as `edit.ts` builds it: the selected matches only (`all` or the
/// first), and each replaced region keeping the source's own line endings.
///
/// A `search` and `replacement` that differ only in `\r` take the other branch entirely: they ask
/// to change the line endings themselves, so the pair applies to the exact bytes, `oldString` is
/// found in the source as written, and `newString` is written back verbatim.
pub fn edit_apply(source: &[u8], search: &[u8], replacement: &[u8], all: bool) -> Bytes {
    if search.is_empty() {
        return copy_bytes(source);
    }
    if same_without_cr(search, replacement) {
        let hits = find_all(source, search);
        if hits.is_empty() {
            return copy_bytes(source);
        }
        let mut endings_out = Bytes::with_capacity(source.len() + replacement.len() + 64);
        let take: u64 = if all { hits.len() as u64 } else { 1 };
        let mut from: u64 = 0;
        for k in 0..take {
            let m = hits[k as usize];
            rt::push_bytes(&mut endings_out, &source[from as usize..m.start as usize]);
            rt::push_bytes(&mut endings_out, replacement);
            from = m.end;
        }
        rt::push_bytes(&mut endings_out, &source[from as usize..source.len()]);
        return endings_out;
    }
    let has_cr = rt::bytes::find_byte(source, 0, source.len() as u64, 0x0d) < source.len() as u64;
    let found = edit_matches_cr(source, search, has_cr);
    if found.spans.is_empty() {
        return copy_bytes(source);
    }
    let mut out = Bytes::with_capacity(source.len() + replacement.len() + 64);
    let r_has_cr = rt::bytes::find_byte(replacement, 0, replacement.len() as u64, 0x0d)
        < replacement.len() as u64;
    let repl_lf = if r_has_cr {
        lf_view(replacement)
    } else {
        Bytes::new()
    };
    let repl = if r_has_cr { &repl_lf[..] } else { replacement };
    let file_ending = if has_cr {
        ending_of(source, Ending::Lf)
    } else {
        Ending::Lf
    };
    let take: u64 = if all { found.spans.len() as u64 } else { 1 };
    let mut prev: u64 = 0;
    for k in 0..take {
        let m = found.spans[k as usize];
        rt::push_bytes(&mut out, &source[prev as usize..m.start as usize]);
        if !has_cr {
            rt::push_bytes(&mut out, repl);
        } else {
            let reg = &source[m.start as usize..m.end as usize];
            let fallback = ending_of(reg, file_ending);
            let fixed = with_region_endings(reg, repl, fallback);
            rt::push_bytes(&mut out, &fixed);
        }
        prev = m.end;
    }
    rt::push_bytes(&mut out, &source[prev as usize..source.len()]);
    out
}
