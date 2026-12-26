//! Line-body lengths, capture/PCRE replacement expansion, max-column preview, and `--trim` rendering.
use crate::*;

pub fn line_body_len(text: &[u8]) -> usize {
    if !text.is_empty() && text[text.len() - 1] == NL {
        text.len() - 1
    } else {
        text.len()
    }
}

/// Length of `text` without its record terminator (`fmt.term`, else `\n`; and `\r` under `--crlf`).
pub fn line_body_len_opt(text: &[u8], fmt: Format) -> usize {
    let mut n = text.len();
    if n > 0 && text[n - 1] == fmt.term {
        n -= 1;
    }
    if fmt.crlf && n > 0 && text[n - 1] == 13 {
        n -= 1;
    }
    n
}

pub fn exceeds_max_cols(text: &[u8], max_columns: Option<usize>) -> bool {
    match max_columns {
        Some(cap) => text.len() > cap,
        None => false,
    }
}

/// Collects leftmost-first byte `Captures` across `body` once per line when `tpl` names group > 0.
pub fn line_captures_for(body: &[u8], tpl: &str, e: &Engine) -> Vec<heme_regex::Captures> {
    if heme_regex::template_needs_captures(tpl)
        && let Engine::Regex { matcher, .. } = e
    {
        return heme_regex::pike_captures_all_bytes_raw(matcher, body);
    }
    Vec::new()
}

#[inline]
pub fn pcre_tpl_is_ident(b: u8) -> bool {
    b.is_ascii_lowercase() || b.is_ascii_uppercase() || b.is_ascii_digit() || b == b'_'
}

pub fn pcre_tpl_parse_index(key: &str) -> Option<usize> {
    if key.is_empty() {
        return None;
    }
    let mut val: usize = 0;
    for i in 0..key.len() {
        let b = key.as_bytes()[i];
        if !b.is_ascii_digit() {
            return None;
        }
        let d = (b - b'0') as usize;
        if val > (usize::MAX - d) / 10 {
            return None;
        }
        val = val * 10 + d;
    }
    Some(val)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct PcreReplayCursor {
    pub pos: usize,
    pub has_last_ne: bool,
    pub last_ne_end: usize,
}

pub fn pcre_replay_from(
    m: &heme_regex::PcreMatcher,
    body: &[u8],
    sm: Submatch,
    cur: &mut PcreReplayCursor,
) -> Option<Vec<Option<heme_regex::Span>>> {
    while cur.pos <= sm.start {
        match m.captures_at(body, cur.pos) {
            None => {
                break;
            }
            Some(cv) => {
                if cv.is_empty() {
                    break;
                }
                let Some(sp0) = cv[0] else {
                    break;
                };
                let hi: usize = if sp0.hi < sp0.lo { sp0.lo } else { sp0.hi };
                if sp0.lo == hi {
                    if cur.has_last_ne && sp0.lo == cur.last_ne_end {
                        if cur.pos >= body.len() {
                            break;
                        }
                        cur.pos += 1;
                        continue;
                    }
                    let matched = sp0.lo == sm.start && hi == sm.end;
                    let base: usize = if hi > cur.pos { hi } else { cur.pos };
                    cur.pos = if base < body.len() {
                        base + 1
                    } else {
                        body.len() + 1
                    };
                    if matched {
                        return Some(cv);
                    }
                } else {
                    let matched = sp0.lo == sm.start && hi == sm.end;
                    cur.has_last_ne = true;
                    cur.last_ne_end = hi;
                    if hi > cur.pos {
                        cur.pos = hi;
                    } else if cur.pos < body.len() {
                        cur.pos += 1;
                    } else {
                        cur.pos = body.len() + 1;
                    }
                    if matched {
                        return Some(cv);
                    }
                }
            }
        }
    }
    None
}

pub fn pcre_captures_for_span(
    m: &heme_regex::PcreMatcher,
    body: &[u8],
    sm: Submatch,
    cur: &mut PcreReplayCursor,
) -> Option<Vec<Option<heme_regex::Span>>> {
    if !m.has_reset_start() {
        let direct: Option<Vec<Option<heme_regex::Span>>> = m.captures_at(body, sm.start);
        if let Some(cv) = direct
            && !cv.is_empty()
            && let Some(sp0) = cv[0]
            && sp0.lo == sm.start
            && sp0.hi == sm.end
        {
            return Some(cv);
        }
    }
    // Exact scan-order replay for `\K` matches whose pre-reset prefix starts before `sm.start`.
    // Resumes from `cur` in O(L) across ascending matches; falls back to `0` on any miss/reset.
    let from_zero = cur.pos == 0 || cur.pos > sm.start;
    if from_zero {
        *cur = PcreReplayCursor::default();
    }
    if let Some(cv) = pcre_replay_from(m, body, sm, cur) {
        return Some(cv);
    }
    if !from_zero {
        *cur = PcreReplayCursor::default();
        return pcre_replay_from(m, body, sm, cur);
    }
    None
}

pub fn pcre_push_cap_ref(
    out: &mut Vec<u8>,
    body: &[u8],
    sm: Submatch,
    m: &heme_regex::PcreMatcher,
    caps_opt: Option<&[Option<heme_regex::Span>]>,
    key: &str,
) {
    let idx_opt: Option<usize> = match pcre_tpl_parse_index(key) {
        Some(n) => Some(n),
        None => m.capture_index(key).map(|g| g as usize),
    };
    if let Some(idx) = idx_opt {
        if idx == 0 {
            if sm.end <= body.len() {
                out.extend_from_slice(&body[sm.start..sm.end]);
            }
        } else if let Some(cv) = caps_opt
            && idx < cv.len()
            && let Some(sp) = &cv[idx]
            && sp.hi <= body.len()
            && sp.lo <= sp.hi
        {
            out.extend_from_slice(&body[sp.lo..sp.hi]);
        }
    }
}

/// Expands `tpl` for one PCRE match using `PcreMatcher.captures_at` + named capture map,
/// handling `$$`, `$0`, `$N`, `$name`, `${N}`, and `${name}` identically to `pkg/regex`.
pub fn push_expanded_pcre_match(
    out: &mut Vec<u8>,
    body: &[u8],
    sm: Submatch,
    m: &heme_regex::PcreMatcher,
    tpl: &str,
    cur: &mut PcreReplayCursor,
) {
    let caps_opt: Option<Vec<Option<heme_regex::Span>>> = pcre_captures_for_span(m, body, sm, cur);
    let mut i: usize = 0;
    while i < tpl.len() {
        let c = tpl.as_bytes()[i];
        if c != b'$' {
            let start = i;
            while i < tpl.len() && tpl.as_bytes()[i] != b'$' {
                i += 1;
            }
            out.extend_from_slice(&tpl.as_bytes()[start..i]);
            continue;
        }
        if i + 1 >= tpl.len() {
            out.push(b'$');
            break;
        }
        let nxt = tpl.as_bytes()[i + 1];
        if nxt == b'$' {
            out.push(b'$');
            i += 2;
            continue;
        }
        if nxt == b'{' {
            let mut k = i + 2;
            while k < tpl.len() && pcre_tpl_is_ident(tpl.as_bytes()[k]) {
                k += 1;
            }
            if k > i + 2 && k < tpl.len() && tpl.as_bytes()[k] == b'}' {
                pcre_push_cap_ref(out, body, sm, m, caps_opt.as_deref(), &tpl[i + 2..k]);
                i = k + 1;
                continue;
            }
            out.push(b'$');
            i += 1;
            continue;
        }
        if pcre_tpl_is_ident(nxt) {
            let mut k = i + 2;
            while k < tpl.len() && pcre_tpl_is_ident(tpl.as_bytes()[k]) {
                k += 1;
            }
            pcre_push_cap_ref(out, body, sm, m, caps_opt.as_deref(), &tpl[i + 1..k]);
            i = k;
            continue;
        }
        out.push(b'$');
        i += 1;
    }
}

/// Expands `tpl` for submatch `idx` (`sm`) over raw `body` bytes via `pkg/regex` or `PcreMatcher`,
/// reusing `cur` across ascending matches so `\\K` replay stays linear.
pub fn push_expanded_match_cur(
    out: &mut Vec<u8>,
    body: &[u8],
    sm: Submatch,
    idx: usize,
    caps: &[heme_regex::Captures],
    tpl: &str,
    e: &Engine,
    cur: &mut PcreReplayCursor,
) {
    if idx < caps.len() {
        heme_regex::expand_template_into(tpl, body, &caps[idx], out);
    } else if let Engine::Pcre { matcher, .. } = e {
        if heme_regex::template_needs_captures(tpl) {
            push_expanded_pcre_match(out, body, sm, matcher, tpl, cur);
        } else {
            heme_regex::expand_template_into(
                tpl,
                body,
                &heme_regex::Captures::span(sm.start, sm.end),
                out,
            );
        }
    } else {
        heme_regex::expand_template_into(
            tpl,
            body,
            &heme_regex::Captures::span(sm.start, sm.end),
            out,
        );
    }
}

pub fn push_line_term(out: &mut Vec<u8>, fmt: Format) {
    if fmt.crlf {
        out.push(13);
    }
    out.push(fmt.term);
}

pub fn finish_line_nl(out: &mut Vec<u8>, text: &[u8], fmt: Format) {
    if text.is_empty() || text[text.len() - 1] != fmt.term {
        push_line_term(out, fmt);
    }
}

pub fn push_omitted_line(out: &mut Vec<u8>, kind: LineKind, match_count: usize, fmt: Format) {
    if matches!(kind, LineKind::Match) {
        if match_count > 0 {
            out.extend_from_slice("[Omitted long line with ".as_bytes());
            push_num(out, match_count);
            out.extend_from_slice(" matches]".as_bytes());
        } else {
            out.extend_from_slice("[Omitted long matching line]".as_bytes());
        }
    } else {
        out.extend_from_slice("[Omitted long context line]".as_bytes());
    }
    push_line_term(out, fmt);
}

/// Byte offset of at most `max_col` UTF-8 scalars in `body`, always landing on a UTF-8 boundary
/// (matching ripgrep's `--max-columns-preview` truncation semantics).
pub fn preview_cut_pos(body: &[u8], max_col: usize) -> usize {
    let mut pos: usize = 0;
    let mut chars: usize = 0;
    while pos < body.len() && chars < max_col {
        let b = body[pos];
        if b < 128 {
            pos += 1;
        } else {
            let dec = decode_utf8_at(body, pos);
            pos += if dec.width > 0 { dec.width } else { 1 };
            if pos > body.len() {
                pos = body.len();
            }
        }
        chars += 1;
    }
    pos
}

pub fn push_preview_suffix(out: &mut Vec<u8>, omitted_matches: Option<usize>, fmt: Format) {
    match omitted_matches {
        Some(rem) => {
            out.extend_from_slice(" [... ".as_bytes());
            push_num(out, rem);
            if rem == 1 {
                out.extend_from_slice(" more match]".as_bytes());
            } else {
                out.extend_from_slice(" more matches]".as_bytes());
            }
        }
        None => {
            out.extend_from_slice(" [... omitted end of long line]".as_bytes());
        }
    }
    push_line_term(out, fmt);
}

/// Renders a truncated `--max-columns-preview` line body with clipped ANSI highlights and exact
/// ripgrep suffix (`[... omitted end of long line]` or `[... N more match(es)]`).
pub fn push_preview_body(
    out: &mut Vec<u8>,
    body: &[u8],
    subs: &[Submatch],
    kind: LineKind,
    fmt: Format,
    max_col: usize,
) {
    let cut = preview_cut_pos(body, max_col);
    let head = &body[..cut];
    if matches!(kind, LineKind::Context) || subs.is_empty() {
        out.extend_from_slice(head);
        push_preview_suffix(out, None, fmt);
        return;
    }
    let mut rem: usize = 0;
    for k in 0..subs.len() {
        if subs[k].start >= cut {
            rem += 1;
        }
    }
    if fmt.has_match_color() {
        let mut at: usize = 0;
        let mut k: usize = 0;
        while k < subs.len() {
            let sm = subs[k];
            if sm.start >= cut {
                break;
            }
            let hi: usize = if sm.end > cut { cut } else { sm.end };
            if hi <= sm.start {
                k += 1;
                continue;
            }
            if sm.start > at {
                out.extend_from_slice(&head[at..sm.start]);
            }
            let run_start = sm.start;
            let mut run_end = hi;
            k += 1;
            while k < subs.len() {
                let nxt = subs[k];
                if nxt.start >= cut {
                    break;
                }
                let nhi: usize = if nxt.end > cut { cut } else { nxt.end };
                if nhi <= nxt.start {
                    k += 1;
                    continue;
                }
                if nxt.start == run_end {
                    run_end = nhi;
                    k += 1;
                } else {
                    break;
                }
            }
            push_color_open(out, fmt.colors.matched);
            out.extend_from_slice(&head[run_start..run_end]);
            out.extend_from_slice(ANSI_RESET.as_bytes());
            at = run_end;
        }
        if at < cut {
            out.extend_from_slice(&head[at..cut]);
        }
    } else {
        out.extend_from_slice(head);
    }
    push_preview_suffix(out, Some(rem), fmt);
}

#[inline]
pub fn is_trim_ws(b: u8) -> bool {
    b == b' ' || (b'\t'..=b'\r').contains(&b)
}

/// `v` without leading ASCII whitespace (`--trim`, applied to one printed span).
pub fn ltrim_ascii_ws(v: &[u8]) -> &[u8] {
    let mut i: usize = 0;
    while i < v.len() && is_trim_ws(v[i]) {
        i += 1;
    }
    &v[i..]
}

/// Writes a line body, trimming leading ASCII whitespace first under `--trim` (submatch spans
/// shift with the text so highlighting stays aligned).
pub fn push_line_body(
    out: &mut Vec<u8>,
    text: &[u8],
    subs: &[Submatch],
    kind: LineKind,
    fmt: Format,
    replace: Option<&str>,
    e: &Engine,
) {
    if !fmt.trim {
        return push_line_body_trimmed(out, text, subs, kind, fmt, replace, e);
    }
    if let Some(tpl) = replace
        && !subs.is_empty()
    {
        return push_replaced_line_trimmed(out, text, subs, kind, fmt, tpl, e);
    }
    let body_end = line_body_len_opt(text, fmt);
    let mut cut: usize = 0;
    while cut < body_end && is_trim_ws(text[cut]) {
        cut += 1;
    }
    if cut == 0 {
        return push_line_body_trimmed(out, text, subs, kind, fmt, replace, e);
    }
    let shifted = shift_submatches(subs, cut);
    push_line_body_trimmed(out, &text[cut..], &shifted[..], kind, fmt, replace, e);
}

pub fn replace_line_with_spans(
    body: &[u8],
    subs: &[Submatch],
    caps: &[heme_regex::Captures],
    tpl: &str,
    e: &Engine,
) -> (Vec<u8>, Vec<Submatch>) {
    let mut plain = Vec::with_capacity(body.len() + tpl.len());
    let mut rep_subs = Vec::with_capacity(subs.len());
    let mut at: usize = 0;
    let mut pcre_cur = PcreReplayCursor::default();
    for k in 0..subs.len() {
        let sm = subs[k];
        if sm.start > at {
            plain.extend_from_slice(&body[at..sm.start]);
        }
        let rs = plain.len();
        push_expanded_match_cur(&mut plain, body, sm, k, caps, tpl, e, &mut pcre_cur);
        rep_subs.push(Submatch {
            start: rs,
            end: plain.len(),
        });
        at = sm.end;
    }
    if at < body.len() {
        plain.extend_from_slice(&body[at..]);
    }
    (plain, rep_subs)
}

/// Appends `body` with each non-empty `subs` range highlighted when match color is enabled.
/// `subs` must be sorted, non-overlapping, and bounded by `body.len`.
pub fn push_colored_spans(out: &mut Vec<u8>, body: &[u8], subs: &[Submatch], fmt: Format) {
    if !fmt.has_match_color() {
        out.extend_from_slice(body);
        return;
    }
    let mut at: usize = 0;
    for k in 0..subs.len() {
        let sm = subs[k];
        if sm.start > at {
            out.extend_from_slice(&body[at..sm.start]);
        }
        if sm.end > sm.start {
            push_color_open(out, fmt.colors.matched);
            out.extend_from_slice(&body[sm.start..sm.end]);
            out.extend_from_slice(ANSI_RESET.as_bytes());
        }
        at = sm.end;
    }
    if at < body.len() {
        out.extend_from_slice(&body[at..]);
    }
}

/// Writes a `-r` replaced line under `--trim`: replacement runs over the original untrimmed body
/// (so `^\s+(\w+)` captures still see the indentation), then leading ASCII whitespace is removed
/// from the result, matching `rg --trim -r`.
pub fn push_replaced_line_trimmed(
    out: &mut Vec<u8>,
    text: &[u8],
    subs: &[Submatch],
    kind: LineKind,
    fmt: Format,
    tpl: &str,
    e: &Engine,
) {
    let body = &text[..line_body_len_opt(text, fmt)];
    let suffix = &text[body.len()..];
    let caps = line_captures_for(body, tpl, e);
    let (plain, rep_subs) = replace_line_with_spans(body, subs, &caps, tpl, e);
    let pv_all = &plain[..];
    let mut cut: usize = 0;
    while cut < pv_all.len() && is_trim_ws(pv_all[cut]) {
        cut += 1;
    }
    let pv = &pv_all[cut..];
    let adj = shift_submatches(&rep_subs[..], cut);
    if let Some(max_col) = fmt.max_columns
        && pv.len() + suffix.len() > max_col
    {
        if fmt.max_columns_preview {
            push_preview_body(out, pv, &adj[..], kind, fmt, max_col);
        } else {
            push_omitted_line(out, kind, subs.len(), fmt);
        }
        return;
    }
    push_colored_spans(out, pv, &adj[..], fmt);
    if !suffix.is_empty() {
        out.extend_from_slice(suffix);
    }
    finish_line_nl(out, suffix, fmt);
}

/// Writes a line's bytes with optional `-M` omission, optional `-r` replacement, and optional
/// bold-red match highlighting, ending with a newline (or `\r\n` under `--crlf`) when needed.
pub fn push_line_body_trimmed(
    out: &mut Vec<u8>,
    text: &[u8],
    subs: &[Submatch],
    kind: LineKind,
    fmt: Format,
    replace: Option<&str>,
    e: &Engine,
) {
    match replace {
        Some(tpl) => {
            if subs.is_empty() {
                if let Some(max_col) = fmt.max_columns
                    && text.len() > max_col
                {
                    if fmt.max_columns_preview {
                        push_preview_body(
                            out,
                            &text[..line_body_len_opt(text, fmt)],
                            subs,
                            kind,
                            fmt,
                            max_col,
                        );
                    } else {
                        push_omitted_line(out, kind, 0, fmt);
                    }
                    return;
                }
                out.extend_from_slice(text);
                finish_line_nl(out, text, fmt);
                return;
            }
            let body = &text[..line_body_len_opt(text, fmt)];
            let suffix = &text[body.len()..];
            let nl_len = suffix.len();
            let caps = line_captures_for(body, tpl, e);
            let mut tmp = Vec::new();
            if let Some(max_col) = fmt.max_columns {
                let (plain, rep_subs) = replace_line_with_spans(body, subs, &caps, tpl, e);
                if plain.len() + nl_len > max_col {
                    if fmt.max_columns_preview {
                        push_preview_body(out, &plain[..], &rep_subs[..], kind, fmt, max_col);
                    } else {
                        push_omitted_line(out, kind, subs.len(), fmt);
                    }
                } else {
                    push_colored_spans(out, &plain[..], &rep_subs[..], fmt);
                    if !suffix.is_empty() {
                        out.extend_from_slice(suffix);
                    }
                    finish_line_nl(out, suffix, fmt);
                }
                return;
            }
            let mcol = fmt.has_match_color();
            let mut at: usize = 0;
            let mut in_color = false;
            let mut pcre_cur = PcreReplayCursor::default();
            for k in 0..subs.len() {
                let sm = subs[k];
                if sm.start > at {
                    if in_color {
                        out.extend_from_slice(ANSI_RESET.as_bytes());
                        in_color = false;
                    }
                    out.extend_from_slice(&body[at..sm.start]);
                }
                if mcol {
                    tmp.clear();
                    push_expanded_match_cur(&mut tmp, body, sm, k, &caps, tpl, e, &mut pcre_cur);
                    if !tmp.is_empty() {
                        if !in_color {
                            push_color_open(out, fmt.colors.matched);
                            in_color = true;
                        }
                        out.extend_from_slice(&tmp[..]);
                    }
                } else {
                    push_expanded_match_cur(out, body, sm, k, &caps, tpl, e, &mut pcre_cur);
                }
                at = sm.end;
            }
            if in_color {
                out.extend_from_slice(ANSI_RESET.as_bytes());
            }
            if at < body.len() {
                out.extend_from_slice(&body[at..]);
            }
            if !suffix.is_empty() {
                out.extend_from_slice(suffix);
            }
            finish_line_nl(out, suffix, fmt);
        }
        None => {
            if let Some(max_col) = fmt.max_columns
                && text.len() > max_col
            {
                if fmt.max_columns_preview {
                    let body = &text[..line_body_len_opt(text, fmt)];
                    push_preview_body(out, body, subs, kind, fmt, max_col);
                } else {
                    push_omitted_line(out, kind, subs.len(), fmt);
                }
                return;
            }
            let hcol = matches!(kind, LineKind::Match) && fmt.has_highlight_color();
            let mcol = fmt.has_match_color();
            if (mcol && !subs.is_empty()) || hcol {
                let body_end: usize = if hcol {
                    line_body_len_opt(text, fmt)
                } else {
                    text.len()
                };
                if hcol {
                    push_color_open(out, fmt.colors.highlight);
                }
                let mut at: usize = 0;
                let mut k: usize = 0;
                while mcol && k < subs.len() {
                    let sm = subs[k];
                    if sm.end <= sm.start || sm.end > body_end {
                        k += 1;
                        continue;
                    }
                    if sm.start > at {
                        out.extend_from_slice(&text[at..sm.start]);
                    }
                    let run_start = sm.start;
                    let mut run_end = sm.end;
                    k += 1;
                    while k < subs.len() {
                        let nxt = subs[k];
                        if nxt.end <= nxt.start || nxt.end > body_end {
                            k += 1;
                            continue;
                        }
                        if nxt.start == run_end {
                            run_end = nxt.end;
                            k += 1;
                        } else {
                            break;
                        }
                    }
                    push_color_open(out, fmt.colors.matched);
                    out.extend_from_slice(&text[run_start..run_end]);
                    if hcol {
                        push_color_open(out, fmt.colors.highlight);
                    } else {
                        out.extend_from_slice(ANSI_RESET.as_bytes());
                    }
                    at = run_end;
                }
                if at < body_end {
                    out.extend_from_slice(&text[at..body_end]);
                }
                if hcol {
                    out.extend_from_slice(ANSI_RESET.as_bytes());
                    if body_end < text.len() {
                        out.extend_from_slice(&text[body_end..]);
                    }
                }
            } else {
                out.extend_from_slice(text);
            }
            finish_line_nl(out, text, fmt);
        }
    }
}
