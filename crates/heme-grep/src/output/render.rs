//! JSON records and stats, `--only-matching` and `--vimgrep` rows, and scan-block/`--passthru` rendering.
use crate::*;

/// Appends the JSON `begin` record for a file that has at least one record to print.
pub fn json_begin(out: &mut Vec<u8>, path: &[u8]) {
    reserve_record(out, 0);
    out.extend_from_slice("{\"type\":\"begin\",\"data\":{\"path\":".as_bytes());
    json_data(out, path);
    out.extend_from_slice("}}\n".as_bytes());
}

pub fn json_line_record_impl(
    out: &mut Vec<u8>,
    path: &[u8],
    show_line: bool,
    number: usize,
    offset: usize,
    text: &[u8],
    subs: &[Submatch],
    kind: LineKind,
    replace: Option<&str>,
    e: &Engine,
    whole_text: bool,
) {
    reserve_record(out, 0);
    out.extend_from_slice("{\"type\":".as_bytes());
    let tag = if matches!(kind, LineKind::Match) {
        "\"match\"".to_string()
    } else {
        "\"context\"".to_string()
    };
    out.extend_from_slice(tag.as_bytes());
    out.extend_from_slice(",\"data\":{\"path\":".as_bytes());
    json_data(out, path);
    out.extend_from_slice(",\"lines\":".as_bytes());
    json_data(out, text);
    out.extend_from_slice(",\"line_number\":".as_bytes());
    if show_line {
        push_num(out, number);
    } else {
        out.extend_from_slice("null".as_bytes());
    }
    out.extend_from_slice(",\"absolute_offset\":".as_bytes());
    push_num(out, offset);
    out.extend_from_slice(",\"submatches\":[".as_bytes());
    let body = if whole_text {
        text
    } else {
        &text[..line_body_len(text)]
    };
    let caps = match replace {
        Some(tpl) => {
            if !subs.is_empty() {
                line_captures_for(body, tpl, e)
            } else {
                Vec::new()
            }
        }
        None => Vec::new(),
    };
    let mut rep = Vec::new();
    let mut pcre_cur = PcreReplayCursor::default();
    for k in 0..subs.len() {
        let sm = subs[k];
        if k > 0 {
            out.push(b',');
        }
        out.extend_from_slice("{\"match\":".as_bytes());
        json_data(out, &text[sm.start..sm.end]);
        if let Some(tpl) = replace {
            rep.clear();
            push_expanded_match_cur(&mut rep, body, sm, k, &caps, tpl, e, &mut pcre_cur);
            out.extend_from_slice(",\"replacement\":".as_bytes());
            json_data(out, &rep[..]);
        }
        out.extend_from_slice(",\"start\":".as_bytes());
        push_num(out, sm.start);
        out.extend_from_slice(",\"end\":".as_bytes());
        push_num(out, sm.end);
        out.push(125);
    }
    out.extend_from_slice("]}}\n".as_bytes());
}

/// Appends one `match` or `context` JSON record for a buffered line (body without its terminator).
pub fn json_line_record(
    out: &mut Vec<u8>,
    path: &[u8],
    show_line: bool,
    number: usize,
    offset: usize,
    text: &[u8],
    subs: &[Submatch],
    kind: LineKind,
    replace: Option<&str>,
    e: &Engine,
) {
    json_line_record_impl(
        out, path, show_line, number, offset, text, subs, kind, replace, e, false,
    );
}

/// Appends one `match` or `context` JSON record for a multiline `-U` block, expanding `-r`
/// templates against the full block text so matches consuming `\n` keep `$0` in bounds.
pub fn json_line_record_multi(
    out: &mut Vec<u8>,
    path: &[u8],
    show_line: bool,
    number: usize,
    offset: usize,
    text: &[u8],
    subs: &[Submatch],
    kind: LineKind,
    replace: Option<&str>,
    e: &Engine,
) {
    json_line_record_impl(
        out, path, show_line, number, offset, text, subs, kind, replace, e, true,
    );
}

/// Formats a monotonic nanosecond duration in ripgrep's JSON `Duration` shape.
pub fn push_json_duration(out: &mut Vec<u8>, total_ns: usize, human_first: bool) {
    let secs = total_ns / 1_000_000_000;
    let nanos = total_ns % 1_000_000_000;
    if human_first {
        out.extend_from_slice("{\"human\":\"".as_bytes());
        push_stats_secs(out, total_ns);
        out.extend_from_slice("s\",\"nanos\":".as_bytes());
        push_num(out, nanos);
        out.extend_from_slice(",\"secs\":".as_bytes());
        push_num(out, secs);
        out.push(125);
    } else {
        out.extend_from_slice("{\"secs\":".as_bytes());
        push_num(out, secs);
        out.extend_from_slice(",\"nanos\":".as_bytes());
        push_num(out, nanos);
        out.extend_from_slice(",\"human\":\"".as_bytes());
        push_stats_secs(out, total_ns);
        out.extend_from_slice("s\"}".as_bytes());
    }
}

/// Formats a nanosecond duration as `S.UUUUUU` (6 decimal places, matching `rg --stats`).
pub fn push_stats_secs(out: &mut Vec<u8>, total_ns: usize) {
    let secs = total_ns / 1_000_000_000;
    let nanos = total_ns % 1_000_000_000;
    let usec_raw = (nanos + 500) / 1000;
    let h_secs: usize = if usec_raw >= 1_000_000 {
        secs + 1
    } else {
        secs
    };
    let h_usec: usize = if usec_raw >= 1_000_000 { 0 } else { usec_raw };
    push_num(out, h_secs);
    out.push(46);
    let mut d: usize = 100_000;
    while d >= 1 {
        out.push((48 + (h_usec / d) % 10) as u8);
        d /= 10;
    }
}

/// Appends the human `--stats` footer matching `rg --stats` format.
pub fn push_human_stats(out: &mut Vec<u8>, totals: Totals, total_ns: usize) {
    out.push(NL);
    push_num(out, totals.matches);
    out.extend_from_slice(" matches\n".as_bytes());
    push_num(out, totals.lines);
    out.extend_from_slice(" matched lines\n".as_bytes());
    push_num(out, totals.matched_files);
    out.extend_from_slice(" files contained matches\n".as_bytes());
    push_num(out, totals.searches);
    out.extend_from_slice(" files searched\n".as_bytes());
    push_num(out, totals.bytes_printed);
    out.extend_from_slice(" bytes printed\n".as_bytes());
    push_num(out, totals.bytes);
    out.extend_from_slice(" bytes searched\n".as_bytes());
    push_stats_secs(out, totals.elapsed_ns);
    out.extend_from_slice(" seconds spent searching\n".as_bytes());
    push_stats_secs(out, total_ns);
    out.extend_from_slice(" seconds total\n".as_bytes());
}

/// Computes elapsed monotonic nanoseconds since `start_ns`, returning 0 when `start_ns == 0`.
#[inline]
pub fn elapsed_since(start_ns: usize) -> usize {
    if start_ns == 0 {
        return 0;
    }
    let now = perf::now_ns();
    now.saturating_sub(start_ns)
}

/// Appends the JSON `end` record with full file statistics, `bytes_printed`, and `elapsed_ns`.
pub fn json_end_stats(
    out: &mut Vec<u8>,
    path: &[u8],
    searched: usize,
    matched_lines: usize,
    matches: usize,
    binary_offset: Option<usize>,
    bytes_printed: usize,
    elapsed_ns: usize,
    with_match: bool,
) {
    out.extend_from_slice("{\"type\":\"end\",\"data\":{\"path\":".as_bytes());
    json_data(out, path);
    out.extend_from_slice(",\"binary_offset\":".as_bytes());
    match binary_offset {
        Some(off) => {
            push_num(out, off);
        }
        None => {
            out.extend_from_slice("null".as_bytes());
        }
    }
    out.extend_from_slice(",\"stats\":{\"elapsed\":".as_bytes());
    push_json_duration(out, elapsed_ns, false);
    out.extend_from_slice(
        (if with_match {
            ",\"searches\":1,\"searches_with_match\":1,\"bytes_searched\":".to_string()
        } else {
            ",\"searches\":1,\"searches_with_match\":0,\"bytes_searched\":".to_string()
        })
        .as_bytes(),
    );
    push_num(out, searched);
    out.extend_from_slice(",\"bytes_printed\":".as_bytes());
    push_num(out, bytes_printed);
    out.extend_from_slice(",\"matched_lines\":".as_bytes());
    push_num(out, matched_lines);
    out.extend_from_slice(",\"matches\":".as_bytes());
    push_num(out, matches);
    out.extend_from_slice("}}}\n".as_bytes());
}

/// Writes one matching line under `-o`/`--only-matching`: each non-overlapping match span on
/// its own line (with optional `-r` replacement, per-span `--column`, and per-span `-b`).
pub fn push_only_matching(
    out: &mut Vec<u8>,
    path: &[u8],
    number: usize,
    offset: usize,
    text: &[u8],
    subs: &[Submatch],
    kind: LineKind,
    field_sep: &[u8],
    fmt: Format,
    replace: Option<&str>,
    e: &Engine,
) {
    if subs.is_empty() {
        push_prefix_at(
            out, path, number, None, offset, kind, field_sep, field_sep, fmt,
        );
        push_line_body(out, text, subs, kind, fmt, None, e);
        return;
    }
    let body = &text[..line_body_len_opt(text, fmt)];
    let caps = match replace {
        Some(tpl) => line_captures_for(body, tpl, e),
        None => Vec::new(),
    };
    let mut tmp = Vec::new();
    // Under `-r` every span's printed column and offset follow the *replaced* text (`rg` lays the
    // rewritten line out left to right), so track that layout instead of the original `sm.start`.
    let mut rep_pos: usize = 0;
    let mut prev_end: usize = 0;
    let mut pcre_cur = PcreReplayCursor::default();
    for k in 0..subs.len() {
        let sm = subs[k];
        let mcol = fmt.has_match_color();
        match replace {
            Some(tpl) => {
                if sm.start > prev_end {
                    rep_pos += sm.start - prev_end;
                }
                let start_pos = rep_pos;
                tmp.clear();
                push_expanded_match_cur(&mut tmp, body, sm, k, &caps, tpl, e, &mut pcre_cur);
                rep_pos += tmp.len();
                prev_end = sm.end;
                push_prefix_at(
                    out,
                    path,
                    number,
                    Some(start_pos + 1),
                    offset + start_pos,
                    kind,
                    field_sep,
                    field_sep,
                    fmt,
                );
                let tout = if fmt.trim {
                    ltrim_ascii_ws(&tmp[..])
                } else {
                    &tmp[..]
                };
                if let Some(max_col) = fmt.max_columns {
                    if tout.len() > max_col {
                        if fmt.max_columns_preview {
                            let tv = tout;
                            let cut = preview_cut_pos(tv, max_col);
                            if mcol && cut > 0 {
                                push_color_open(out, fmt.colors.matched);
                            }
                            out.extend_from_slice(&tv[..cut]);
                            if mcol && cut > 0 {
                                out.extend_from_slice(ANSI_RESET.as_bytes());
                            }
                            out.extend_from_slice(" [... 0 more matches]".as_bytes());
                        } else {
                            out.extend_from_slice("[Omitted long matching line]".as_bytes());
                        }
                    } else if !tout.is_empty() {
                        if mcol {
                            push_color_open(out, fmt.colors.matched);
                        }
                        out.extend_from_slice(tout);
                        if mcol {
                            out.extend_from_slice(ANSI_RESET.as_bytes());
                        }
                    }
                } else if !tout.is_empty() {
                    if mcol {
                        push_color_open(out, fmt.colors.matched);
                    }
                    out.extend_from_slice(tout);
                    if mcol {
                        out.extend_from_slice(ANSI_RESET.as_bytes());
                    }
                }
            }
            None => {
                push_prefix_at(
                    out,
                    path,
                    number,
                    Some(sm.start + 1),
                    offset + sm.start,
                    kind,
                    field_sep,
                    field_sep,
                    fmt,
                );
                let span = if fmt.trim {
                    ltrim_ascii_ws(&text[sm.start..sm.end])
                } else {
                    &text[sm.start..sm.end]
                };
                if let Some(max_col) = fmt.max_columns {
                    if span.len() > max_col {
                        if fmt.max_columns_preview {
                            let cut = preview_cut_pos(span, max_col);
                            if mcol && cut > 0 {
                                push_color_open(out, fmt.colors.matched);
                            }
                            out.extend_from_slice(&span[..cut]);
                            if mcol && cut > 0 {
                                out.extend_from_slice(ANSI_RESET.as_bytes());
                            }
                            out.extend_from_slice(" [... 0 more matches]".as_bytes());
                        } else {
                            out.extend_from_slice("[Omitted long matching line]".as_bytes());
                        }
                    } else if !span.is_empty() {
                        if mcol {
                            push_color_open(out, fmt.colors.matched);
                        }
                        out.extend_from_slice(span);
                        if mcol {
                            out.extend_from_slice(ANSI_RESET.as_bytes());
                        }
                    }
                } else if !span.is_empty() {
                    if mcol {
                        push_color_open(out, fmt.colors.matched);
                    }
                    out.extend_from_slice(span);
                    if mcol {
                        out.extend_from_slice(ANSI_RESET.as_bytes());
                    }
                }
            }
        }
        push_line_term(out, fmt);
    }
}

pub fn first_col(subs: &[Submatch]) -> Option<usize> {
    if !subs.is_empty() {
        Some(subs[0].start + 1)
    } else {
        None
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct VimgrepReplaced {
    pub rendered: Vec<u8>,
    pub rep_subs: Vec<Submatch>,
    pub adj_subs: Vec<Submatch>,
    pub cut: usize,
    pub omitted: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct VimgrepPlain {
    pub cut: usize,
    pub omitted: bool,
    pub vshift: Vec<Submatch>,
}

pub fn vimgrep_trim_cut(text: &[u8], fmt: Format) -> usize {
    let body_end = line_body_len_opt(text, fmt);
    let mut cut: usize = 0;
    if fmt.trim {
        while cut < body_end && is_trim_ws(text[cut]) {
            cut += 1;
        }
    }
    cut
}

pub fn shift_submatches(subs: &[Submatch], cut: usize) -> Vec<Submatch> {
    let mut shifted = Vec::with_capacity(subs.len());
    for k in 0..subs.len() {
        let s: usize = subs[k].start.saturating_sub(cut);
        let e2: usize = subs[k].end.saturating_sub(cut);
        shifted.push(Submatch { start: s, end: e2 });
    }
    shifted
}

pub fn prep_vimgrep_replaced(
    body: &[u8],
    suffix: &[u8],
    subs: &[Submatch],
    fmt: Format,
    tpl: &str,
    e: &Engine,
) -> VimgrepReplaced {
    let caps = line_captures_for(body, tpl, e);
    let (mut rendered, rep_subs) = replace_line_with_spans(body, subs, &caps, tpl, e);
    if !suffix.is_empty() {
        rendered.extend_from_slice(suffix);
    }
    let rv_all = &rendered[..];
    let cut = vimgrep_trim_cut(rv_all, fmt);
    let adj_subs = shift_submatches(&rep_subs[..], cut);
    let omitted = exceeds_max_cols(&rv_all[cut..], fmt.max_columns);
    VimgrepReplaced {
        rendered,
        rep_subs,
        adj_subs,
        cut,
        omitted,
    }
}

pub fn prep_vimgrep_plain(text: &[u8], subs: &[Submatch], fmt: Format) -> VimgrepPlain {
    // `--trim` shortens the body before `--max-columns` decides omission, like `rg`.
    let cut = vimgrep_trim_cut(text, fmt);
    let omitted = exceeds_max_cols(&text[cut..], fmt.max_columns);
    // Only the preview path reads shifted spans; plain rows reuse `text` and `subs`.
    let vshift = if omitted && fmt.max_columns_preview {
        shift_submatches(subs, cut)
    } else {
        Vec::new()
    };
    VimgrepPlain {
        cut,
        omitted,
        vshift,
    }
}

pub fn push_vimgrep_omitted(
    out: &mut Vec<u8>,
    vtext: &[u8],
    vsubs: &[Submatch],
    match_count: usize,
    kind: LineKind,
    fmt: Format,
) {
    if fmt.max_columns_preview {
        if let Some(max_col) = fmt.max_columns {
            let body = &vtext[..line_body_len_opt(vtext, fmt)];
            push_preview_body(out, body, vsubs, kind, fmt, max_col);
        }
    } else {
        push_omitted_line(out, kind, match_count, fmt);
    }
}

pub fn push_vimgrep_replaced_body(
    out: &mut Vec<u8>,
    rv: &[u8],
    suffix: &[u8],
    asm: Submatch,
    adj_subs: &[Submatch],
    omitted: bool,
    kind: LineKind,
    fmt: Format,
) {
    if omitted {
        push_vimgrep_omitted(out, rv, adj_subs, adj_subs.len(), kind, fmt);
    } else if fmt.has_match_color() && asm.end > asm.start {
        if asm.start > 0 {
            out.extend_from_slice(&rv[..asm.start]);
        }
        push_color_open(out, fmt.colors.matched);
        out.extend_from_slice(&rv[asm.start..asm.end]);
        out.extend_from_slice(ANSI_RESET.as_bytes());
        if asm.end < rv.len() {
            out.extend_from_slice(&rv[asm.end..]);
        }
        finish_line_nl(out, suffix, fmt);
    } else {
        out.extend_from_slice(rv);
        finish_line_nl(out, suffix, fmt);
    }
}

pub fn push_vimgrep_plain_body(
    out: &mut Vec<u8>,
    text: &[u8],
    vtext: &[u8],
    subs: &[Submatch],
    k: usize,
    vsubs: &[Submatch],
    omitted: bool,
    kind: LineKind,
    fmt: Format,
    e: &Engine,
) {
    if omitted {
        push_vimgrep_omitted(out, vtext, vsubs, subs.len(), kind, fmt);
    } else {
        push_line_body(out, text, &subs[k..k + 1], kind, fmt, None, e);
    }
}

/// Writes one matching line under `--vimgrep`: emits one full `path:line:col:text` line per
/// submatch on the line (matching `rg --vimgrep`, highlighting only that row's submatch).
pub fn push_vimgrep_line(
    out: &mut Vec<u8>,
    path: &[u8],
    number: usize,
    offset: usize,
    text: &[u8],
    subs: &[Submatch],
    kind: LineKind,
    field_sep: &[u8],
    fmt: Format,
    replace: Option<&str>,
    e: &Engine,
) {
    if subs.is_empty() {
        push_prefix_at(
            out, path, number, None, offset, kind, field_sep, field_sep, fmt,
        );
        push_line_body(out, text, subs, kind, fmt, replace, e);
        return;
    }
    match replace {
        Some(tpl) => {
            let body = &text[..line_body_len_opt(text, fmt)];
            let suffix = &text[body.len()..];
            let prep = prep_vimgrep_replaced(body, suffix, subs, fmt, tpl, e);
            let rv_all = &prep.rendered[..];
            let rv = &rv_all[prep.cut..];
            let adj_subs = &prep.adj_subs[..];
            for k in 0..subs.len() {
                let rsm = prep.rep_subs[k];
                push_prefix_at(
                    out,
                    path,
                    number,
                    Some(rsm.start + 1),
                    offset + rsm.start,
                    kind,
                    field_sep,
                    field_sep,
                    fmt,
                );
                push_vimgrep_replaced_body(
                    out,
                    rv,
                    suffix,
                    adj_subs[k],
                    adj_subs,
                    prep.omitted,
                    kind,
                    fmt,
                );
            }
        }
        None => {
            let prep = prep_vimgrep_plain(text, subs, fmt);
            let vtext = &text[prep.cut..];
            let vsubs = &prep.vshift[..];
            for k in 0..subs.len() {
                let sm = subs[k];
                push_prefix_at(
                    out,
                    path,
                    number,
                    Some(sm.start + 1),
                    offset + sm.start,
                    kind,
                    field_sep,
                    field_sep,
                    fmt,
                );
                push_vimgrep_plain_body(
                    out,
                    text,
                    vtext,
                    subs,
                    k,
                    vsubs,
                    prep.omitted,
                    kind,
                    fmt,
                    e,
                );
            }
        }
    }
}

/// Visible bytes of one freshly pushed segment: SGR escapes vanish under `--stats`, everything
/// else counts exactly as written.
#[inline]
pub fn seg_visible(seg: &[u8], vis: bool) -> usize {
    if vis {
        stats_visible_len(seg, true)
    } else {
        seg.len()
    }
}

/// `push_vimgrep_line` for a sink that streams to fd 1: the same bytes, but every row flushes
/// once the buffer fills, so a line with 32k matches never holds 32k rendered rows of RAM.
/// Returns exact bytes emitted (visible bytes under `--stats` with colour, else raw bytes).
pub fn push_vimgrep_line_live(
    sink: &mut Vec<u8>,
    path: &[u8],
    number: usize,
    offset: usize,
    text: &[u8],
    subs: &[Submatch],
    kind: LineKind,
    field_sep: &[u8],
    fmt: Format,
    replace: Option<&str>,
    e: &Engine,
    track_visible: bool,
) -> Result<usize, os::Errno> {
    let vis = track_visible && fmt.color;
    let mut emitted: usize = 0;
    if subs.is_empty() {
        let bp = sink.len();
        push_prefix_at(
            sink, path, number, None, offset, kind, field_sep, field_sep, fmt,
        );
        emitted += seg_visible(&sink[bp..sink.len()], vis);
        let bb = sink.len();
        push_line_body(sink, text, subs, kind, fmt, replace, e);
        emitted += seg_visible(&sink[bb..sink.len()], vis);
        if sink.len() >= OUT_CHUNK {
            flush(sink)?;
        }
        return Ok(emitted);
    }
    match replace {
        Some(tpl) => {
            let body = &text[..line_body_len_opt(text, fmt)];
            let suffix = &text[body.len()..];
            let prep = prep_vimgrep_replaced(body, suffix, subs, fmt, tpl, e);
            let rv_all = &prep.rendered[..];
            let rv = &rv_all[prep.cut..];
            let adj_subs = &prep.adj_subs[..];
            for k in 0..subs.len() {
                let rsm = prep.rep_subs[k];
                let bp = sink.len();
                push_prefix_at(
                    sink,
                    path,
                    number,
                    Some(rsm.start + 1),
                    offset + rsm.start,
                    kind,
                    field_sep,
                    field_sep,
                    fmt,
                );
                emitted += seg_visible(&sink[bp..sink.len()], vis);
                let bb = sink.len();
                push_vimgrep_replaced_body(
                    sink,
                    rv,
                    suffix,
                    adj_subs[k],
                    adj_subs,
                    prep.omitted,
                    kind,
                    fmt,
                );
                emitted += seg_visible(&sink[bb..sink.len()], vis);
                if sink.len() >= OUT_CHUNK {
                    flush(sink)?;
                }
            }
        }
        None => {
            // Plain rows (no colour, no trim, no `-M`) are the 32k-match hot path: copy `text`
            // straight into the sink, one row per match, flushing at every chunk boundary.
            if fmt.max_columns.is_none() && !fmt.color && !fmt.trim && !fmt.crlf && fmt.term == NL {
                let needs_nl = text.is_empty() || text[text.len() - 1] != NL;
                for k in 0..subs.len() {
                    let sm = subs[k];
                    let bp = sink.len();
                    push_prefix_at(
                        sink,
                        path,
                        number,
                        Some(sm.start + 1),
                        offset + sm.start,
                        kind,
                        field_sep,
                        field_sep,
                        fmt,
                    );
                    emitted += sink.len() - bp;
                    if text.len() >= OUT_CHUNK {
                        write_bytes(sink, text)?;
                    } else {
                        sink.extend_from_slice(text);
                    }
                    emitted += text.len();
                    if needs_nl {
                        sink.push(NL);
                        emitted += 1;
                    }
                    if sink.len() >= OUT_CHUNK {
                        flush(sink)?;
                    }
                }
                return Ok(emitted);
            }
            let prep = prep_vimgrep_plain(text, subs, fmt);
            let vtext = &text[prep.cut..];
            let vsubs = &prep.vshift[..];
            for k in 0..subs.len() {
                let sm = subs[k];
                let bp = sink.len();
                push_prefix_at(
                    sink,
                    path,
                    number,
                    Some(sm.start + 1),
                    offset + sm.start,
                    kind,
                    field_sep,
                    field_sep,
                    fmt,
                );
                emitted += seg_visible(&sink[bp..sink.len()], vis);
                let bb = sink.len();
                push_vimgrep_plain_body(
                    sink,
                    text,
                    vtext,
                    subs,
                    k,
                    vsubs,
                    prep.omitted,
                    kind,
                    fmt,
                    e,
                );
                emitted += seg_visible(&sink[bb..sink.len()], vis);
                if sink.len() >= OUT_CHUNK {
                    flush(sink)?;
                }
            }
        }
    }
    Ok(emitted)
}

/// Appends matching lines of a block in `--vimgrep` format (one output line per submatch).
pub fn render_vimgrep(
    out: &mut Vec<u8>,
    path: &[u8],
    data: &[u8],
    scan: &Scan,
    first_line: usize,
    base: usize,
    field_sep: &[u8],
    fmt: Format,
    replace: Option<&str>,
    e: &Engine,
) {
    for i in 0..scan.lines.len() {
        let lm = &scan.lines[i];
        let subs = &scan.lines[i].matches[..];
        push_vimgrep_line(
            out,
            path,
            first_line - 1 + lm.number,
            base + lm.start,
            &data[lm.start..lm.full_end],
            subs,
            LineKind::Match,
            field_sep,
            fmt,
            replace,
            e,
        );
    }
}

/// Appends matching lines of a block using `fmt` prefix/colour settings and optional replacement.
pub fn render_human(
    out: &mut Vec<u8>,
    path: &[u8],
    data: &[u8],
    scan: &Scan,
    first_line: usize,
    base: usize,
    field_sep: &[u8],
    fmt: Format,
    replace: Option<&str>,
    e: &Engine,
) {
    if !fmt.color
        && !fmt.null_sep
        && !fmt.show_col
        && !fmt.show_offset
        && !fmt.crlf
        && (fmt.term == NL)
        && !fmt.trim
        && fmt.max_columns.is_none()
        && replace.is_none()
    {
        let base_ln = first_line - 1;
        for i in 0..scan.lines.len() {
            let lm = &scan.lines[i];
            emit_human_line(
                out,
                path,
                field_sep,
                fmt.show_path,
                fmt.show_line,
                base_ln + lm.number,
                &data[lm.start..lm.full_end],
                fmt.trim,
            );
        }
        return;
    }
    for i in 0..scan.lines.len() {
        let lm = &scan.lines[i];
        let subs = &scan.lines[i].matches[..];
        push_match_prefix(
            out,
            path,
            first_line - 1 + lm.number,
            first_col(subs),
            base + lm.start,
            field_sep,
            fmt,
        );
        push_line_body(
            out,
            &data[lm.start..lm.full_end],
            subs,
            LineKind::Match,
            fmt,
            replace,
            e,
        );
    }
}

/// Appends match spans in a block (`-o`/`--only-matching`) using `fmt`.
pub fn render_only_at(
    out: &mut Vec<u8>,
    path: &[u8],
    data: &[u8],
    scan: &Scan,
    first_line: usize,
    base: usize,
    field_sep: &[u8],
    fmt: Format,
    replace: Option<&str>,
    e: &Engine,
) {
    for i in 0..scan.lines.len() {
        let lm = &scan.lines[i];
        let subs = &scan.lines[i].matches[..];
        push_only_matching(
            out,
            path,
            first_line - 1 + lm.number,
            base + lm.start,
            &data[lm.start..lm.full_end],
            subs,
            LineKind::Match,
            field_sep,
            fmt,
            replace,
            e,
        );
    }
}

/// Appends one `match` JSON record per matching line of a block; `base` is the block's byte offset.
pub fn render_json_matches(
    out: &mut Vec<u8>,
    path: &[u8],
    show_line: bool,
    data: &[u8],
    scan: &Scan,
    first_line: usize,
    base: usize,
    replace: Option<&str>,
    e: &Engine,
) {
    for i in 0..scan.lines.len() {
        let lm = &scan.lines[i];
        json_line_record(
            out,
            path,
            show_line,
            first_line - 1 + lm.number,
            base + lm.start,
            &data[lm.start..lm.full_end],
            &scan.lines[i].matches[..],
            LineKind::Match,
            replace,
            e,
        );
    }
}

/// Single shared render dispatch for JSON, `-o`, `--vimgrep`, and human lines across whole-file,
/// streaming, and parallel workers.
pub fn render_scan_block(
    out: &mut Vec<u8>,
    path: &[u8],
    data: &[u8],
    scan: &Scan,
    first_line: usize,
    base: usize,
    opts: &Options,
    e: &Engine,
    color: bool,
) {
    let shown = shown_path_bytes(path, opts.path_separator);
    if opts.json {
        // `--json` names the real path; `--path-separator` rewrites displayed paths only.
        render_json_matches(
            out,
            path,
            opts.line_number,
            data,
            scan,
            first_line,
            base,
            opts.replace.as_deref(),
            e,
        );
    } else if opts.only_matching {
        render_only_at(
            out,
            &shown[..],
            data,
            scan,
            first_line,
            base,
            field_sep_bytes(opts),
            fmt_for(opts, color),
            opts.replace.as_deref(),
            e,
        );
    } else if opts.vimgrep {
        render_vimgrep(
            out,
            &shown[..],
            data,
            scan,
            first_line,
            base,
            field_sep_bytes(opts),
            fmt_for(opts, color),
            opts.replace.as_deref(),
            e,
        );
    } else {
        render_human(
            out,
            &shown[..],
            data,
            scan,
            first_line,
            base,
            field_sep_bytes(opts),
            fmt_for(opts, color),
            opts.replace.as_deref(),
            e,
        );
    }
}

/// `render_scan_block` for the streaming file path, which hands it a sink that is flushed to
/// fd 1 as it grows: `--json` and `--vimgrep` stream one row at a time (so a line with 32k
/// matches costs O(chunk) RAM instead of O(line x matches)), everything else renders the block as
/// usual. Returns exact bytes emitted (visible bytes under `--stats` with colour, else raw).
pub fn render_scan_block_live(
    sink: &mut Vec<u8>,
    path: &[u8],
    data: &[u8],
    scan: &Scan,
    first_line: usize,
    base: usize,
    opts: &Options,
    e: &Engine,
    color: bool,
    sink_mode: SinkMode,
) -> Result<usize, os::Errno> {
    if matches!(sink_mode, SinkMode::Buffer) {
        let b0 = sink.len();
        render_scan_block(sink, path, data, scan, first_line, base, opts, e, color);
        return Ok(if opts.stats && !opts.json {
            stats_visible_len(&sink[b0..sink.len()], color)
        } else {
            sink.len() - b0
        });
    }
    if opts.json {
        let mut emitted: usize = 0;
        for i in 0..scan.lines.len() {
            let lm = &scan.lines[i];
            let subs = &scan.lines[i].matches[..];
            emitted += stream_json_line_record(
                sink,
                path,
                opts.line_number,
                first_line - 1 + lm.number,
                base + lm.start,
                &data[lm.start..lm.full_end],
                subs,
                opts.replace.as_deref(),
                e,
            )?;
            if matches!(sink_mode, SinkMode::LineFlush) && !sink.is_empty() {
                flush(sink)?;
            }
        }
        return Ok(emitted);
    }
    if !opts.only_matching && opts.vimgrep {
        let shown = shown_path_bytes(path, opts.path_separator);
        let fmt = fmt_for(opts, color);
        let mut emitted: usize = 0;
        for i in 0..scan.lines.len() {
            let lm = &scan.lines[i];
            let subs = &scan.lines[i].matches[..];
            emitted += push_vimgrep_line_live(
                sink,
                &shown[..],
                first_line - 1 + lm.number,
                base + lm.start,
                &data[lm.start..lm.full_end],
                subs,
                LineKind::Match,
                field_sep_bytes(opts),
                fmt,
                opts.replace.as_deref(),
                e,
                opts.stats,
            )?;
            if matches!(sink_mode, SinkMode::LineFlush) && !sink.is_empty() {
                flush(sink)?;
            }
        }
        return Ok(emitted);
    }
    let b0 = sink.len();
    render_scan_block(sink, path, data, scan, first_line, base, opts, e, color);
    let emitted: usize = if opts.stats {
        stats_visible_len(&sink[b0..sink.len()], color)
    } else {
        sink.len() - b0
    };
    if should_flush(sink_mode, sink.len()) {
        flush(sink)?;
    }
    Ok(emitted)
}

/// Tracks file-begin, heading-separator, and inverted-match budget state across streamed
/// `--passthru` blocks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PassthruState {
    pub started: bool,
    pub printed_any: bool,
    pub remaining: Option<usize>,
    pub matched_lines: usize,
}

/// Claims one slot from `pst.remaining` for a non-matching `--passthru -v` record, returning
/// `Match` (and counting it in `pst.matched_lines`) while budget remains or `Context` once spent.
#[inline]
pub fn take_invert_kind(pst: &mut PassthruState) -> LineKind {
    if let Some(left) = pst.remaining {
        if left == 0 {
            return LineKind::Context;
        }
        pst.remaining = Some(left - 1);
    }
    pst.matched_lines += 1;
    LineKind::Match
}

/// Renders all lines in `data[0..stop_at]` under `--passthru` (with no `--` separators).
/// Under `-v` `scan` holds the *pattern* matches, so the lines it lists are printed as
/// `LineKind.Context` (with `-` separators); each other line claims one slot from
/// `pst.remaining`, counting into `pst.matched_lines` as `LineKind.Match` until spent and
/// rendering as `LineKind.Context` thereafter.
pub fn render_passthru_block(
    out: &mut Vec<u8>,
    path: &[u8],
    data: &[u8],
    scan: &Scan,
    first_line: usize,
    base: usize,
    opts: &Options,
    e: &Engine,
    fmt: Format,
    stop_at: usize,
    pst: &mut PassthruState,
) {
    let shown = shown_path_bytes(path, opts.path_separator);
    let lim: usize = if stop_at < data.len() {
        stop_at
    } else {
        data.len()
    };
    if lim == 0 {
        return;
    }
    let mut k: usize = 0;
    let mut at: usize = 0;
    let mut number = first_line;
    let empty_subs: &[Submatch] = &[];
    while at < lim {
        let end = find_byte(data, at, lim, fmt.term);
        let full_end: usize = if end < lim { end + 1 } else { end };
        let local = number - first_line + 1;
        let text = &data[at..full_end];
        let has_pat = k < scan.lines.len() && scan.lines[k].number == local;
        let kind = if opts.invert {
            if has_pat {
                LineKind::Context
            } else {
                take_invert_kind(pst)
            }
        } else {
            if has_pat {
                LineKind::Match
            } else {
                LineKind::Context
            }
        };
        let msep = field_sep_bytes(opts);
        let csep = field_context_sep_bytes(opts);
        let sep = if matches!(kind, LineKind::Match) {
            msep
        } else {
            csep
        };
        if opts.json {
            // `--json` names the real path; `--path-separator` rewrites displayed paths only.
            if !pst.started {
                json_begin(out, path);
                pst.started = true;
            }
            if has_pat {
                let subs = &scan.lines[k].matches[..];
                json_line_record(
                    out,
                    path,
                    opts.line_number,
                    number,
                    base + at,
                    text,
                    subs,
                    kind,
                    opts.replace.as_deref(),
                    e,
                );
                k += 1;
            } else {
                json_line_record(
                    out,
                    path,
                    opts.line_number,
                    number,
                    base + at,
                    text,
                    empty_subs,
                    kind,
                    None,
                    e,
                );
            }
        } else {
            if use_heading(opts) && !pst.started {
                push_heading(
                    out,
                    &shown[..],
                    fmt,
                    opts.with_filename,
                    heading_gap(pst.printed_any),
                );
                pst.started = true;
                pst.printed_any = true;
            }
            if has_pat {
                let subs = &scan.lines[k].matches[..];
                if opts.only_matching {
                    push_only_matching(
                        out,
                        &shown[..],
                        number,
                        base + at,
                        text,
                        subs,
                        kind,
                        sep,
                        fmt,
                        opts.replace.as_deref(),
                        e,
                    );
                } else if opts.vimgrep {
                    push_vimgrep_line(
                        out,
                        &shown[..],
                        number,
                        base + at,
                        text,
                        subs,
                        kind,
                        sep,
                        fmt,
                        opts.replace.as_deref(),
                        e,
                    );
                } else {
                    push_prefix_at(
                        out,
                        &shown[..],
                        number,
                        first_col(subs),
                        base + at,
                        kind,
                        msep,
                        csep,
                        fmt,
                    );
                    push_line_body(out, text, subs, kind, fmt, opts.replace.as_deref(), e);
                }
                k += 1;
            } else {
                push_prefix_at(
                    out,
                    &shown[..],
                    number,
                    None,
                    base + at,
                    kind,
                    msep,
                    csep,
                    fmt,
                );
                push_line_body(out, text, empty_subs, kind, fmt, None, e);
            }
        }
        if full_end == end && end == lim {
            break;
        }
        at = full_end;
        number += 1;
    }
}
