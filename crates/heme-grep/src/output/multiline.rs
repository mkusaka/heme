//! Multiline output emission (`-o`, `--vimgrep`, `-r`, `--json`, human/context) and slice/fd search drivers.
use crate::*;

pub fn clip_span(
    sm: Submatch,
    rel_lo: usize,
    rel_hi: usize,
    include_end_empty: bool,
) -> Option<Submatch> {
    if sm.start == sm.end {
        if sm.start >= rel_lo
            && (if include_end_empty {
                sm.start <= rel_hi
            } else {
                sm.start < rel_hi
            })
        {
            Some(Submatch {
                start: sm.start - rel_lo,
                end: sm.end - rel_lo,
            })
        } else {
            None
        }
    } else if sm.end > rel_lo && sm.start < rel_hi {
        let lo: usize = sm.start.saturating_sub(rel_lo);
        let hi: usize = if sm.end < rel_hi {
            sm.end - rel_lo
        } else {
            rel_hi - rel_lo
        };
        if hi > lo {
            Some(Submatch { start: lo, end: hi })
        } else {
            None
        }
    } else {
        None
    }
}

/// Clips `block_subs` (relative to block start) to physical line `[rel_lo..rel_hi)`, keeping
/// empty matches sitting at `rel_hi`.
pub fn clip_subs_to_line(block_subs: &[Submatch], rel_lo: usize, rel_hi: usize) -> Vec<Submatch> {
    let mut out: Vec<Submatch> = Vec::new();
    for k in 0..block_subs.len() {
        let sm = block_subs[k];
        if sm.end < rel_lo {
            continue;
        }
        if sm.start > rel_hi {
            break;
        }
        if let Some(c) = clip_span(sm, rel_lo, rel_hi, true) {
            out.push(c);
        }
    }
    out
}

/// Whether any block span intersects the physical line `[rel_lo..rel_hi)`.
pub fn line_has_span(block_subs: &[Submatch], rel_lo: usize, rel_hi: usize) -> bool {
    for k in 0..block_subs.len() {
        let sm = block_subs[k];
        if sm.end < rel_lo {
            continue;
        }
        if sm.start > rel_hi {
            break;
        }
        if clip_span(sm, rel_lo, rel_hi, false).is_some() {
            return true;
        }
    }
    false
}

/// The block spans belonging to the physical line range `[rel_lo..rel_hi)` (terminators included),
/// re-based to `rel_lo` and clamped to the range so multi-line matches never underflow `u64`.
pub fn line_spans(block_subs: &[Submatch], rel_lo: usize, rel_hi: usize) -> Vec<Submatch> {
    let mut out: Vec<Submatch> = Vec::new();
    for k in 0..block_subs.len() {
        let sm = block_subs[k];
        if sm.end < rel_lo {
            continue;
        }
        if sm.start > rel_hi {
            break;
        }
        if let Some(c) = clip_span(sm, rel_lo, rel_hi, false) {
            out.push(c);
        }
    }
    out
}

pub fn push_group_sep(out: &mut Vec<u8>, opts: &Options, fmt: Format) {
    push_context_sep(out, opts.context_separator.as_deref(), fmt);
}

#[inline]
pub fn shown_prefix_path(path: &[u8], opts: &Options, fmt: Format) -> Vec<u8> {
    if fmt.show_path {
        shown_path_bytes(path, opts.path_separator)
    } else {
        Vec::new()
    }
}

/// Renders one physical line of a matched or context range.
pub fn emit_multi_physical_line(
    out: &mut Vec<u8>,
    shown: &[u8],
    ln: usize,
    col: Option<usize>,
    offset: usize,
    text: &[u8],
    subs: &[Submatch],
    kind: LineKind,
    opts: &Options,
    fmt: Format,
    e: &Engine,
    block_has_spans: bool,
) {
    push_prefix_at(
        out,
        shown,
        ln,
        col,
        offset,
        kind,
        field_sep_bytes(opts),
        field_context_sep_bytes(opts),
        fmt,
    );
    // With submatches on a multiline match block, `rg` writes its own `--crlf` terminator;
    // zero-span blocks (such as after-`-m` tail fallbacks and `-v`) keep an existing terminator.
    let end: usize = if fmt.crlf
        && matches!(kind, LineKind::Match)
        && block_has_spans
        && needs_spans(opts, fmt.color)
    {
        line_body_len_opt(text, fmt)
    } else {
        text.len()
    };
    push_line_body(out, &text[..end], subs, kind, fmt, None, e);
}

/// Emits a zero-span multiline match block one physical line at a time without rewriting existing
/// LF terminators under `--crlf`, matching `rg -o` and `rg --vimgrep`.
pub fn emit_multi_whole_fallback_lines(
    out: &mut Vec<u8>,
    shown: &[u8],
    chunk: &[u8],
    start_off: usize,
    first_line: usize,
    opts: &Options,
    fmt: Format,
    e: &Engine,
) {
    let mut pos: usize = 0;
    let mut ln = first_line;
    while pos < chunk.len() {
        let nl = find_byte(chunk, pos, chunk.len(), NL);
        let full_end: usize = if nl < chunk.len() {
            nl + 1
        } else {
            chunk.len()
        };
        let no_subs: &[Submatch] = &[];
        emit_multi_physical_line(
            out,
            shown,
            ln,
            None,
            start_off + pos,
            &chunk[pos..full_end],
            no_subs,
            LineKind::Match,
            opts,
            fmt,
            e,
            false,
        );
        if full_end == nl && nl == chunk.len() {
            break;
        }
        pos = full_end;
        ln += 1;
    }
}

/// Emits `-o` output for a multiline block: each submatch (or replaced text) split on `\n` with
/// per-line prefix, column, byte offset, and color (repeating match start col/offset on continuation lines).
pub fn emit_multi_only_block(
    out: &mut Vec<u8>,
    path: &[u8],
    data: &[u8],
    blk: &MultiBlock,
    opts: &Options,
    fmt: Format,
    e: &Engine,
    allow_whole_fallback: bool,
) {
    let chunk = &data[blk.start..blk.full_end];
    let shown = shown_prefix_path(path, opts, fmt);
    if blk.subs.is_empty() {
        if !allow_whole_fallback {
            return;
        }
        // A file whose only match has no submatch (e.g. terminal `\Z` on an unterminated last
        // line) prints its whole matched line, matching `rg -o`; blocks trailing an earlier real
        // match stay silent so `printf 'x\n!' | bgrep -U -o '\w*\s*$'` prints only `x`.
        emit_multi_whole_fallback_lines(
            out,
            &shown[..],
            chunk,
            blk.start,
            blk.first_line,
            opts,
            fmt,
            e,
        );
        return;
    }
    let caps = match &opts.replace {
        Some(tpl) => line_captures_for(chunk, tpl, e),
        None => Vec::new(),
    };
    let mut tmp = Vec::new();
    let mut prev_off: usize = 0;
    let mut cur_ln = blk.first_line;
    let mut pcre_cur = PcreReplayCursor::default();
    for k in 0..blk.subs.len() {
        let sm = blk.subs[k];
        if sm.start >= prev_off {
            cur_ln += count_byte_avx2(&chunk[prev_off..sm.start], NL);
        } else {
            cur_ln = blk.first_line + count_byte_avx2(&chunk[..sm.start], NL);
        }
        prev_off = sm.start;
        let base_ln = cur_ln;
        // Intentional byte-exact ripgrep 16.0.0 parity (9e734ec6e9): only --vimgrep uses line_begin.
        let first_col_val = sm.start + 1;
        let match_off = blk.start + sm.start;
        let span_bytes = match &opts.replace {
            Some(tpl) => {
                tmp.clear();
                push_expanded_match_cur(&mut tmp, chunk, sm, k, &caps, tpl, e, &mut pcre_cur);
                &tmp[..]
            }
            None => &chunk[sm.start..sm.end],
        };
        let mcol = fmt.has_match_color();
        let mut at: usize = 0;
        let mut seg_idx: usize = 0;
        loop {
            let nl = find_byte(span_bytes, at, span_bytes.len(), NL);
            let mut seg_end = nl;
            if opts.crlf && seg_end > at && span_bytes[seg_end - 1] == 13 {
                seg_end -= 1;
            }
            let seg = if fmt.trim {
                ltrim_ascii_ws(&span_bytes[at..seg_end])
            } else {
                &span_bytes[at..seg_end]
            };
            if opts.replace.is_none() && sm.end > sm.start && seg_end == at {
                if nl >= span_bytes.len() {
                    break;
                }
                at = nl + 1;
                seg_idx += 1;
                continue;
            }
            push_match_prefix(
                out,
                &shown[..],
                base_ln + seg_idx,
                Some(first_col_val),
                match_off,
                field_sep_bytes(opts),
                fmt,
            );
            if let Some(max_col) = fmt.max_columns {
                if seg.len() > max_col {
                    if fmt.max_columns_preview {
                        let cut = preview_cut_pos(seg, max_col);
                        if mcol && cut > 0 {
                            push_color_open(out, fmt.colors.matched);
                        }
                        out.extend_from_slice(&seg[..cut]);
                        if mcol && cut > 0 {
                            out.extend_from_slice(ANSI_RESET.as_bytes());
                        }
                        out.extend_from_slice(" [... 0 more matches]".as_bytes());
                    } else {
                        out.extend_from_slice("[Omitted long matching line]".as_bytes());
                    }
                } else if !seg.is_empty() {
                    if mcol {
                        push_color_open(out, fmt.colors.matched);
                    }
                    out.extend_from_slice(seg);
                    if mcol {
                        out.extend_from_slice(ANSI_RESET.as_bytes());
                    }
                }
            } else if !seg.is_empty() {
                if mcol {
                    push_color_open(out, fmt.colors.matched);
                }
                out.extend_from_slice(seg);
                if mcol {
                    out.extend_from_slice(ANSI_RESET.as_bytes());
                }
            }
            push_line_term(out, fmt);
            if nl >= span_bytes.len() {
                break;
            }
            if nl + 1 == span_bytes.len() {
                break;
            }
            at = nl + 1;
            seg_idx += 1;
        }
    }
}

/// Emits `--vimgrep` output for a multiline block: one `path:line:col:first_line_text` row per submatch.
pub fn emit_multi_vimgrep_block(
    out: &mut Vec<u8>,
    path: &[u8],
    data: &[u8],
    blk: &MultiBlock,
    opts: &Options,
    fmt: Format,
    e: &Engine,
    allow_whole_fallback: bool,
) {
    let chunk = &data[blk.start..blk.full_end];
    let shown = shown_prefix_path(path, opts, fmt);
    if blk.subs.is_empty() {
        if allow_whole_fallback {
            emit_multi_whole_fallback_lines(
                out,
                &shown[..],
                chunk,
                blk.start,
                blk.first_line,
                opts,
                fmt,
                e,
            );
        }
        return;
    }
    let mut prev_off: usize = 0;
    let mut cur_ln = blk.first_line;
    for k in 0..blk.subs.len() {
        let sm = blk.subs[k];
        if sm.start >= prev_off {
            cur_ln += count_byte_avx2(&chunk[prev_off..sm.start], NL);
        } else {
            cur_ln = blk.first_line + count_byte_avx2(&chunk[..sm.start], NL);
        }
        prev_off = sm.start;
        let ln = cur_ln;
        let ls = line_begin(chunk, sm.start);
        let nl = find_byte(chunk, ls, chunk.len(), NL);
        let full_le: usize = if nl < chunk.len() {
            nl + 1
        } else {
            chunk.len()
        };
        let line_slice = &chunk[ls..full_le];
        let te = crlf_text_end(chunk, ls, nl, fmt.crlf);
        let rel_lo = sm.start - ls;
        let raw_hi: usize = if sm.end < te { sm.end - ls } else { te - ls };
        let rel_hi: usize = if raw_hi > rel_lo { raw_hi } else { rel_lo };
        let row_sub: Vec<Submatch> = vec![Submatch {
            start: rel_lo,
            end: rel_hi,
        }];
        emit_multi_physical_line(
            out,
            &shown[..],
            ln,
            Some(rel_lo + 1),
            blk.start + sm.start,
            line_slice,
            &row_sub[..],
            LineKind::Match,
            opts,
            fmt,
            e,
            true,
        );
    }
}

/// Emits one physical line of a `-r` block, optionally without its prefix (when it continues a
/// line an earlier replacement left open) and without its terminator (when a replacement consumed
/// the block's final newline; the caller flushes it before the next line). Under `--crlf`,
/// terminated lines only rewrite their terminator when `block_has_spans` is true (matching
/// `emit_multi_physical_line`).
pub fn emit_multi_replace_line(
    out: &mut Vec<u8>,
    shown: &[u8],
    ln: usize,
    col: Option<usize>,
    offset: usize,
    text: &[u8],
    subs: &[Submatch],
    opts: &Options,
    fmt: Format,
    e: &Engine,
    prefix: bool,
    term: bool,
    block_has_spans: bool,
) {
    let mark = out.len();
    if prefix {
        push_prefix_at(
            out,
            shown,
            ln,
            col,
            offset,
            LineKind::Match,
            field_sep_bytes(opts),
            field_context_sep_bytes(opts),
            fmt,
        );
    }
    let end: usize = if fmt.crlf && term && block_has_spans {
        line_body_len_opt(text, fmt)
    } else {
        text.len()
    };
    push_line_body(out, &text[..end], subs, LineKind::Match, fmt, None, e);
    if !term && out.len() > mark {
        let mut n = out.len();
        if out[n - 1] == fmt.term {
            n -= 1;
        }
        if fmt.crlf && n > mark && out[n - 1] == 13 {
            n -= 1;
        }
        out.truncate(n);
    }
}

/// Emits `-r` replacement output for a multiline block (expanding matches across `\n` boundaries).
/// Returns whether the output line is left unterminated (a replacement swallowed the block's final
/// newline) for the next block or context range to continue.
pub fn emit_multi_replace_block(
    out: &mut Vec<u8>,
    path: &[u8],
    data: &[u8],
    blk: &MultiBlock,
    tpl: &str,
    opts: &Options,
    fmt: Format,
    e: &Engine,
    open_line: bool,
) -> bool {
    let chunk = &data[blk.start..blk.full_end];
    let caps = line_captures_for(chunk, tpl, e);
    let mut rendered = Vec::with_capacity(chunk.len() + tpl.len());
    let mut rep_subs = Vec::with_capacity(blk.subs.len());
    let mut at: usize = 0;
    let mut pcre_cur = PcreReplayCursor::default();
    for k in 0..blk.subs.len() {
        let sm = blk.subs[k];
        if sm.start > at {
            rendered.extend_from_slice(&chunk[at..sm.start]);
        }
        let rs = rendered.len();
        push_expanded_match_cur(&mut rendered, chunk, sm, k, &caps, tpl, e, &mut pcre_cur);
        rep_subs.push(Submatch {
            start: rs,
            end: rendered.len(),
        });
        at = sm.end;
    }
    if at < chunk.len() {
        rendered.extend_from_slice(&chunk[at..]);
    }
    let rv = &rendered[..];
    if rv.is_empty() {
        return open_line;
    }
    let first_nl = find_byte(rv, 0, rv.len(), NL);
    // Intentional byte-exact ripgrep 16.0.0 parity (9e734ec6e9): only --vimgrep uses line_begin.
    let rep_col: Option<usize> = if !rep_subs.is_empty() {
        Some(rep_subs[0].start + 1)
    } else {
        None
    };
    let shown = if !open_line || first_nl + 1 < rv.len() {
        shown_prefix_path(path, opts, fmt)
    } else {
        Vec::new()
    };
    let mut pos: usize = 0;
    let mut ln = blk.first_line;
    let mut first = true;
    while pos < rv.len() {
        let nl: usize = if first {
            first_nl
        } else {
            find_byte(rv, pos, rv.len(), NL)
        };
        let full_end: usize = if nl < rv.len() { nl + 1 } else { rv.len() };
        let te = crlf_text_end(rv, pos, nl, fmt.crlf);
        let lsubs = clip_subs_to_line(&rep_subs[..], pos, te);
        let tail_open = full_end == rv.len() && rv[rv.len() - 1] != fmt.term;
        emit_multi_replace_line(
            out,
            &shown[..],
            ln,
            rep_col,
            blk.start + pos,
            &rv[pos..full_end],
            &lsubs[..],
            opts,
            fmt,
            e,
            !(first && open_line),
            !tail_open,
            !blk.subs.is_empty(),
        );
        first = false;
        if full_end == nl && nl == rv.len() {
            break;
        }
        pos = full_end;
        ln += 1;
    }
    rv[rv.len() - 1] != fmt.term
}

/// Emits the `--json` records of one multiline block: a run of adjacent lines holding spans is one
/// record, while a line kept matched by an empty match right after `\n` (no span of its own) gets
/// its own record with `submatches: []`, matching `rg -U --json`.
pub fn emit_multi_json_block(
    out: &mut Vec<u8>,
    path: &[u8],
    data: &[u8],
    blk: &MultiBlock,
    opts: &Options,
    e: &Engine,
) {
    let chunk = &data[blk.start..blk.full_end];
    let jpath = json_path(path, opts);
    let all = &blk.subs[..];
    let no_subs: &[Submatch] = &[];
    let mut pos: usize = 0;
    let mut ln = blk.first_line;
    while pos < chunk.len() {
        let nl = find_byte(chunk, pos, chunk.len(), NL);
        let full_end: usize = if nl < chunk.len() {
            nl + 1
        } else {
            chunk.len()
        };
        if !line_has_span(all, pos, full_end) {
            json_line_record(
                out,
                &jpath[..],
                opts.line_number,
                ln,
                blk.start + pos,
                &chunk[pos..full_end],
                no_subs,
                LineKind::Match,
                opts.replace.as_deref(),
                e,
            );
            ln += 1;
            pos = full_end;
        } else {
            let mut g_end = full_end;
            let mut scan = full_end;
            while scan < chunk.len() {
                let n2 = find_byte(chunk, scan, chunk.len(), NL);
                let f2: usize = if n2 < chunk.len() {
                    n2 + 1
                } else {
                    chunk.len()
                };
                if !line_has_span(all, scan, f2) {
                    break;
                }
                g_end = f2;
                scan = f2;
            }
            let gsubs = line_spans(all, pos, g_end);
            json_line_record_multi(
                out,
                &jpath[..],
                opts.line_number,
                ln,
                blk.start + pos,
                &chunk[pos..g_end],
                &gsubs[..],
                LineKind::Match,
                opts.replace.as_deref(),
                e,
            );
            ln += count_lines(&chunk[pos..g_end]);
            pos = g_end;
        }
        if full_end == nl && nl == chunk.len() {
            break;
        }
    }
}

/// Emits one `MultiBlock`'s matched lines in human/color/`-o`/`--vimgrep`/`-r` format.
/// Returns whether the block left its final output line unterminated (`-r` only).
pub fn emit_multi_block_human(
    out: &mut Vec<u8>,
    path: &[u8],
    data: &[u8],
    blk: &MultiBlock,
    opts: &Options,
    fmt: Format,
    e: &Engine,
    allow_whole_fallback: bool,
    open_line: bool,
) -> bool {
    if opts.only_matching {
        if open_line {
            push_line_term(out, fmt);
        }
        emit_multi_only_block(out, path, data, blk, opts, fmt, e, allow_whole_fallback);
        return false;
    }
    if opts.vimgrep {
        if open_line {
            push_line_term(out, fmt);
        }
        emit_multi_vimgrep_block(out, path, data, blk, opts, fmt, e, allow_whole_fallback);
        return false;
    }
    if let Some(tpl) = &opts.replace {
        return emit_multi_replace_block(out, path, data, blk, tpl, opts, fmt, e, open_line);
    }
    if open_line {
        push_line_term(out, fmt);
    }
    let chunk = &data[blk.start..blk.full_end];
    let blk_col: Option<usize> = if !blk.subs.is_empty() {
        Some(blk.subs[0].start + 1)
    } else {
        None
    };
    let shown = shown_prefix_path(path, opts, fmt);
    let mut pos: usize = 0;
    let mut ln = blk.first_line;
    while pos < chunk.len() {
        let nl = find_byte(chunk, pos, chunk.len(), NL);
        let full_end: usize = if nl < chunk.len() {
            nl + 1
        } else {
            chunk.len()
        };
        let te = crlf_text_end(chunk, pos, nl, fmt.crlf);
        let lsubs = if fmt.color {
            clip_subs_to_line(&blk.subs[..], pos, te)
        } else {
            Vec::new()
        };
        emit_multi_physical_line(
            out,
            &shown[..],
            ln,
            blk_col,
            blk.start + pos,
            &chunk[pos..full_end],
            &lsubs[..],
            LineKind::Match,
            opts,
            fmt,
            e,
            !blk.subs.is_empty(),
        );
        if full_end == nl && nl == chunk.len() {
            break;
        }
        pos = full_end;
        ln += 1;
    }
    false
}

/// Walks backwards `n` physical lines from byte offset `before_off` in `data`, returning `(start_off, count)`.
pub fn walk_back_lines(data: &[u8], before_off: usize, n: usize) -> (usize, usize) {
    if n == 0 || before_off == 0 {
        return (before_off, 0);
    }
    let mut pos = before_off;
    let mut moved: usize = 0;
    while moved < n && pos > 0 {
        let prev_end: usize = if data[pos - 1] == NL { pos - 1 } else { pos };
        pos = line_begin(data, prev_end);
        moved += 1;
    }
    (pos, moved)
}

/// Emits plain context lines covering byte range `data[lo..hi]` starting at 1-based `first_ln`.
pub fn emit_multi_context_range(
    out: &mut Vec<u8>,
    path: &[u8],
    data: &[u8],
    lo: usize,
    hi: usize,
    first_ln: usize,
    opts: &Options,
    fmt: Format,
    e: &Engine,
) {
    if lo >= hi {
        return;
    }
    let empty_subs: &[Submatch] = &[];
    let jpath = if opts.json {
        json_path(path, opts)
    } else {
        Vec::new()
    };
    let shown = if opts.json {
        Vec::new()
    } else {
        shown_prefix_path(path, opts, fmt)
    };
    let mut pos = lo;
    let mut ln = first_ln;
    while pos < hi {
        let nl = find_byte(data, pos, hi, NL);
        let full_end: usize = if nl < hi { nl + 1 } else { hi };
        if opts.json {
            json_line_record(
                out,
                &jpath[..],
                opts.line_number,
                ln,
                pos,
                &data[pos..full_end],
                empty_subs,
                LineKind::Context,
                None,
                e,
            );
        } else {
            emit_multi_physical_line(
                out,
                &shown[..],
                ln,
                None,
                pos,
                &data[pos..full_end],
                empty_subs,
                LineKind::Context,
                opts,
                fmt,
                e,
                false,
            );
        }
        if full_end == nl && nl == hi {
            break;
        }
        pos = full_end;
        ln += 1;
    }
}

/// Count and render paths both re-test the fixed tail one line at a time. If
/// none match, the multiline search reports searching through EOF.
pub fn scan_multi_after_tail(
    data: &[u8],
    lo: usize,
    hi: usize,
    opts: &Options,
    e: &Engine,
    matched_lines: &mut usize,
    matches: &mut usize,
    searched: &mut usize,
) -> Result<Scan, os::Errno> {
    let tail = scan_after_tail(data, lo, hi, opts, e, true)?;
    let n = tail.lines.len();
    *matched_lines += n;
    *matches += submatch_total_for(&tail, suppress_zero_span_floor(opts));
    *searched = if n > 0 {
        lo + tail.lines[n - 1].full_end
    } else {
        data.len()
    };
    Ok(tail)
}

/// After the last budgeted block, each line is a separate haystack. A match here
/// changes its label and counts, but cannot start another context window.
pub fn emit_multi_after_tail(
    out: &mut Vec<u8>,
    path: &[u8],
    data: &[u8],
    lo: usize,
    hi: usize,
    first_ln: usize,
    opts: &Options,
    fmt: Format,
    e: &Engine,
    tail: &mut Scan,
) {
    let mut pos = lo;
    let mut ln = first_ln;
    for line in tail.lines.iter_mut() {
        let start = lo + line.start;
        let first_line = first_ln + line.number - 1;
        emit_multi_context_range(out, path, data, pos, start, ln, opts, fmt, e);
        pos = lo + line.full_end;
        ln = first_line + 1;
        let blk = MultiBlock {
            start,
            full_end: pos,
            first_line,
            line_count: 1,
            subs: std::mem::take(&mut line.matches),
        };
        if opts.json {
            emit_multi_json_block(out, path, data, &blk, opts, e);
        } else if emit_multi_block_human(out, path, data, &blk, opts, fmt, e, true, false) {
            push_line_term(out, fmt);
        }
    }
    emit_multi_context_range(out, path, data, pos, hi, ln, opts, fmt, e);
}

/// Expands `ms.blocks` into one physical `LineMatch` per covered line (with empty submatches)
/// so `-U -v --passthru` marks matched multiline spans as `Context` and uncovered lines as `Match`.
pub fn build_positive_multiline_lines(data: &[u8], ms: &MultiScan, crlf: bool) -> Scan {
    let mut lines: Vec<LineMatch> = Vec::new();
    for bi in 0..ms.blocks.len() {
        let blk = &ms.blocks[bi];
        let mut pos = blk.start;
        let mut ln = blk.first_line;
        while pos < blk.full_end {
            let nl = find_byte(data, pos, blk.full_end, NL);
            let full_end: usize = if nl < blk.full_end {
                nl + 1
            } else {
                blk.full_end
            };
            let te = crlf_text_end(data, pos, nl, crlf);
            lines.push(LineMatch {
                number: ln,
                start: pos,
                text_end: te,
                full_end,
                matches: Vec::new(),
            });
            if full_end == nl && nl == blk.full_end {
                break;
            }
            pos = full_end;
            ln += 1;
        }
    }
    Scan {
        lines,
        binary: false,
    }
}

pub fn build_inverted_multiline_scan(
    data: &[u8],
    ms: &MultiScan,
    limit: Option<usize>,
    crlf: bool,
) -> Scan {
    let mut lines: Vec<LineMatch> = Vec::new();
    if budget_spent(limit) || data.is_empty() {
        return Scan {
            lines,
            binary: false,
        };
    }
    let mut bi: usize = 0;
    let mut at: usize = 0;
    let mut ln: usize = 1;
    while at < data.len() {
        while bi < ms.blocks.len() && ms.blocks[bi].full_end <= at {
            bi += 1;
        }
        if bi < ms.blocks.len() && at >= ms.blocks[bi].start && at < ms.blocks[bi].full_end {
            ln += ms.blocks[bi].line_count;
            at = ms.blocks[bi].full_end;
            bi += 1;
            continue;
        }
        let nl = find_byte(data, at, data.len(), NL);
        let full_end: usize = if nl < data.len() { nl + 1 } else { data.len() };
        let te = crlf_text_end(data, at, nl, crlf);
        lines.push(LineMatch {
            number: ln,
            start: at,
            text_end: te,
            full_end,
            matches: Vec::new(),
        });
        if reached_limit(lines.len(), limit) || (full_end == nl && nl == data.len()) {
            break;
        }
        at = full_end;
        ln += 1;
    }
    Scan {
        lines,
        binary: false,
    }
}

/// Core whole-buffer multiline searcher (`-U` / `--multiline` + `--multiline-dotall`).
pub fn search_multiline_slice(
    path: &[u8],
    opts: &Options,
    e: &Engine,
    color: bool,
    data: &[u8],
    check: BinaryCheck,
    sink: &mut Vec<u8>,
    ctx: &mut Ctx,
    paint: &Paint,
    shape: Shape,
) -> Result<FileHit, SearchError> {
    search_multiline_slice_with(
        path, opts, e, color, data, check, None, sink, ctx, paint, shape,
    )
}

pub fn search_multiline_slice_with(
    path: &[u8],
    opts: &Options,
    e: &Engine,
    color: bool,
    data: &[u8],
    check: BinaryCheck,
    bin_off: Option<usize>,
    sink: &mut Vec<u8>,
    ctx: &mut Ctx,
    paint: &Paint,
    shape: Shape,
) -> Result<FileHit, SearchError> {
    if !opts.text && matches!(check, BinaryCheck::Needed) {
        let head_lim: usize = if data.len() < READ_BLOCK {
            data.len()
        } else {
            READ_BLOCK
        };
        if find_nul_range(data, 0, head_lim) < head_lim {
            return Ok(skipped_binary_hit(opts));
        }
    }
    let track_stats = opts.json || opts.stats;
    let start_ns: usize = if track_stats { perf::now_ns() } else { 0 };
    let limit: Option<usize> = file_limit(opts);
    if !opts.invert
        && !opts.json
        && (matches!(shape, Shape::Quiet)
            || is_count_mode(opts)
            || matches!(opts.mode, Mode::List)
            || matches!(opts.mode, Mode::FilesWithoutMatch))
    {
        let sum = scan_multiline_summary(data, opts, e, shape, limit, track_stats)?;
        let mut matched_lines = sum.total_lines;
        let mut matches = sum.total_matches;
        let mut searched: usize = if sum.budget_hit && sum.blocks > 0 {
            sum.last_full_end
        } else {
            data.len()
        };
        if is_count_mode(opts)
            && !opts.passthru
            && opts.after > 0
            && sum.blocks > 0
            && reached_limit(sum.hits, limit)
            && sum.last_full_end < data.len()
        {
            let end = skip_n_lines(data, sum.last_full_end, opts.after);
            let _ = scan_multi_after_tail(
                data,
                sum.last_full_end,
                end,
                opts,
                e,
                &mut matched_lines,
                &mut matches,
                &mut searched,
            )?;
        }
        let elapsed_ns: usize = if track_stats {
            elapsed_since(start_ns)
        } else {
            0
        };
        if matches!(shape, Shape::Quiet) {
            let m_q = if matches!(opts.mode, Mode::FilesWithoutMatch) {
                sum.blocks == 0 && !budget_spent(opts.limit)
            } else {
                sum.blocks > 0
            };
            return Ok(FileHit {
                matched: m_q,
                matched_lines,
                matches,
                searched,
                bytes_printed: 0,
                elapsed_ns,
            });
        }
        let count_lines_for_c: usize = if matches!(opts.mode, Mode::Count) {
            matches
        } else {
            matched_lines
        };
        let matched = emit_summary_mode(sink, path, opts, shape, count_lines_for_c, matches, color);
        return Ok(FileHit {
            matched,
            matched_lines,
            matches,
            searched,
            bytes_printed: 0,
            elapsed_ns,
        });
    }
    let fmt = fmt_for(opts, color);
    if is_plain_multiline_human(opts, fmt, shape) {
        return Ok(scan_multiline_plain_human(data, opts, e, limit, sink)?);
    }
    let raw_spans = collect_multiline_spans(data, opts, e)?;
    let ms = build_multi_scan(data, &raw_spans[..], limit, !opts.invert);
    if opts.invert {
        let inv = build_inverted_multiline_scan(data, &ms, limit, opts.crlf);
        let mut lines = inv.lines.len();
        let mut matched = lines > 0;
        let searched: usize = match bin_off {
            Some(at) => {
                if opts.json && at < data.len() {
                    at
                } else {
                    data.len()
                }
            }
            None => data.len(),
        };
        let mut bp: usize = 0;
        let mut elapsed_ns: usize = 0;
        if !matches!(shape, Shape::Quiet) {
            if is_count_mode(opts)
                || matches!(opts.mode, Mode::List)
                || matches!(opts.mode, Mode::FilesWithoutMatch)
            {
                let m_res = emit_summary_mode(sink, path, opts, shape, lines, lines, color);
                if track_stats {
                    elapsed_ns = elapsed_since(start_ns);
                }
                return Ok(FileHit {
                    matched: m_res,
                    matched_lines: lines,
                    matches: lines,
                    searched,
                    bytes_printed: 0,
                    elapsed_ns,
                });
            }
            let b0: usize = if track_stats { sink.len() } else { 0 };
            if opts.passthru && (matches!(opts.mode, Mode::Lines) || opts.json) {
                // `-U -v --passthru`: `render_passthru_block` takes the pattern's own positive
                // lines (empty submatches, matching `rg -U -v --passthru`), renders them as
                // `Context` (`-`), and renders every uncovered line as `Match` (`:`).
                // True multiline search in `rg` keeps rendering every uncovered line as `Match`
                // under `-m > 0` (only suppressing output when `-m 0` via `stop_at == 0`).
                let pos_lines = build_positive_multiline_lines(data, &ms, opts.crlf);
                let stop_at: usize = if budget_spent(opts.limit) {
                    0
                } else {
                    data.len()
                };
                let mut pst = PassthruState {
                    started: false,
                    printed_any: ctx.printed_any,
                    remaining: None,
                    matched_lines: 0,
                };
                render_passthru_block(
                    sink, path, data, &pos_lines, 1, 0, opts, e, fmt, stop_at, &mut pst,
                );
                ctx.printed_any = pst.printed_any;
                lines = pst.matched_lines;
                matched = lines > 0;
                if track_stats {
                    bp = stats_visible_len(&sink[b0..sink.len()], color && !opts.json);
                    elapsed_ns = elapsed_since(start_ns);
                    if opts.json && pst.started {
                        let jpath_2 = json_path(path, opts);
                        json_end_stats(
                            sink,
                            &jpath_2[..],
                            searched,
                            lines,
                            0,
                            bin_off,
                            bp,
                            elapsed_ns,
                            true,
                        );
                    }
                }
            } else if matches!(shape, Shape::Context) {
                let win_end = window_end(&inv, limit, opts.after);
                if lines > 0 {
                    feed_lines(ctx, sink, paint, e, data, &inv, 1, 0, win_end)?;
                }
                ctx.finish_with(sink, paint, e)?;
                if track_stats {
                    bp = stats_visible_len(&sink[b0..sink.len()], color && !opts.json);
                    elapsed_ns = elapsed_since(start_ns);
                    if opts.json && ctx.started {
                        let jpath_3 = json_path(path, opts);
                        json_end_stats(
                            sink,
                            &jpath_3[..],
                            searched,
                            ctx.matched_lines,
                            ctx.matches,
                            bin_off,
                            bp,
                            elapsed_ns,
                            true,
                        );
                    }
                }
            } else if opts.json {
                if lines > 0 {
                    let jpath_4 = json_path(path, opts);
                    json_begin(sink, &jpath_4[..]);
                    let jpath_5 = json_path(path, opts);
                    render_json_matches(
                        sink,
                        &jpath_5[..],
                        opts.line_number,
                        data,
                        &inv,
                        1,
                        0,
                        None,
                        e,
                    );
                    bp = sink.len() - b0;
                    elapsed_ns = elapsed_since(start_ns);
                    let jpath_6 = json_path(path, opts);
                    json_end_stats(
                        sink,
                        &jpath_6[..],
                        searched,
                        lines,
                        0,
                        bin_off,
                        bp,
                        elapsed_ns,
                        true,
                    );
                } else {
                    elapsed_ns = elapsed_since(start_ns);
                }
            } else if lines > 0 {
                if use_heading(opts) {
                    push_heading_display(
                        sink,
                        path,
                        opts.path_separator,
                        fmt,
                        opts.with_filename,
                        heading_gap(ctx.printed_any),
                    );
                    ctx.printed_any = true;
                }
                render_scan_block(sink, path, data, &inv, 1, 0, opts, e, color);
                if track_stats {
                    bp = stats_visible_len(&sink[b0..sink.len()], color);
                    elapsed_ns = elapsed_since(start_ns);
                }
            }
        } else if matches!(opts.mode, Mode::FilesWithoutMatch) {
            if track_stats {
                elapsed_ns = elapsed_since(start_ns);
            }
            return Ok(FileHit {
                matched: lines == 0 && !budget_spent(opts.limit),
                matched_lines: lines,
                matches: 0,
                searched,
                bytes_printed: 0,
                elapsed_ns,
            });
        } else if track_stats {
            elapsed_ns = elapsed_since(start_ns);
        }
        return Ok(FileHit {
            matched,
            matched_lines: lines,
            matches: 0,
            searched,
            bytes_printed: bp,
            elapsed_ns,
        });
    }
    let mut matched_lines = ms.total_lines;
    let mut matches = ms.total_matches;
    let raw_searched: usize = if ms.budget_hit && !ms.blocks.is_empty() {
        ms.blocks[ms.blocks.len() - 1].full_end
    } else {
        data.len()
    };
    let mut searched: usize = match bin_off {
        Some(at) => {
            if opts.json && at < raw_searched {
                at
            } else {
                raw_searched
            }
        }
        None => raw_searched,
    };
    if matches!(shape, Shape::Quiet) {
        let m_q = if matches!(opts.mode, Mode::FilesWithoutMatch) {
            ms.blocks.is_empty() && !budget_spent(opts.limit)
        } else {
            !ms.blocks.is_empty()
        };
        let elapsed_ns: usize = if track_stats {
            elapsed_since(start_ns)
        } else {
            0
        };
        return Ok(FileHit {
            matched: m_q,
            matched_lines,
            matches,
            searched,
            bytes_printed: 0,
            elapsed_ns,
        });
    }
    if !opts.json
        && (is_count_mode(opts)
            || matches!(opts.mode, Mode::List)
            || matches!(opts.mode, Mode::FilesWithoutMatch))
    {
        let count_lines_for_c: usize = if matches!(opts.mode, Mode::Count) {
            matches
        } else {
            matched_lines
        };
        let matched = emit_summary_mode(sink, path, opts, shape, count_lines_for_c, matches, color);
        let elapsed_ns: usize = if track_stats {
            elapsed_since(start_ns)
        } else {
            0
        };
        return Ok(FileHit {
            matched,
            matched_lines,
            matches,
            searched,
            bytes_printed: 0,
            elapsed_ns,
        });
    }
    let b0: usize = if track_stats { sink.len() } else { 0 };
    if opts.passthru && (matches!(opts.mode, Mode::Lines) || opts.json) {
        let mut started = false;
        let mut pos: usize = 0;
        let mut ln: usize = 1;
        let mut open_line = false;
        for bi in 0..ms.blocks.len() {
            let blk = &ms.blocks[bi];
            if pos < blk.start {
                if !started {
                    if opts.json {
                        let jpath_7 = json_path(path, opts);
                        json_begin(sink, &jpath_7[..]);
                    } else if use_heading(opts) {
                        push_heading_display(
                            sink,
                            path,
                            opts.path_separator,
                            fmt,
                            opts.with_filename,
                            heading_gap(ctx.printed_any),
                        );
                        ctx.printed_any = true;
                    }
                    started = true;
                }
                if open_line {
                    push_line_term(sink, fmt);
                    open_line = false;
                }
                emit_multi_context_range(sink, path, data, pos, blk.start, ln, opts, fmt, e);
            }
            if !started {
                if opts.json {
                    let jpath_8 = json_path(path, opts);
                    json_begin(sink, &jpath_8[..]);
                } else if use_heading(opts) {
                    push_heading_display(
                        sink,
                        path,
                        opts.path_separator,
                        fmt,
                        opts.with_filename,
                        heading_gap(ctx.printed_any),
                    );
                    ctx.printed_any = true;
                }
                started = true;
            }
            if opts.json {
                emit_multi_json_block(sink, path, data, blk, opts, e);
            } else {
                open_line = emit_multi_block_human(
                    sink,
                    path,
                    data,
                    blk,
                    opts,
                    fmt,
                    e,
                    ms.total_matches == 0,
                    open_line,
                );
            }
            pos = blk.full_end;
            ln = blk.first_line + blk.line_count;
        }
        if pos < data.len() {
            if !started {
                if opts.json {
                    let jpath_9 = json_path(path, opts);
                    json_begin(sink, &jpath_9[..]);
                } else if use_heading(opts) {
                    push_heading_display(
                        sink,
                        path,
                        opts.path_separator,
                        fmt,
                        opts.with_filename,
                        heading_gap(ctx.printed_any),
                    );
                    ctx.printed_any = true;
                }
                started = true;
            }
            if open_line {
                push_line_term(sink, fmt);
                open_line = false;
            }
            emit_multi_context_range(sink, path, data, pos, data.len(), ln, opts, fmt, e);
        }
        if open_line {
            push_line_term(sink, fmt);
        }
        let bp: usize = if track_stats {
            stats_visible_len(&sink[b0..sink.len()], color && !opts.json)
        } else {
            0
        };
        let elapsed_ns: usize = if track_stats {
            elapsed_since(start_ns)
        } else {
            0
        };
        if opts.json && started {
            let jpath_10 = json_path(path, opts);
            json_end_stats(
                sink,
                &jpath_10[..],
                searched,
                matched_lines,
                matches,
                bin_off,
                bp,
                elapsed_ns,
                true,
            );
        }
        return Ok(FileHit {
            matched: !ms.blocks.is_empty(),
            matched_lines,
            matches,
            searched,
            bytes_printed: bp,
            elapsed_ns,
        });
    }
    if ms.blocks.is_empty() {
        let elapsed_ns: usize = if track_stats {
            elapsed_since(start_ns)
        } else {
            0
        };
        return Ok(FileHit {
            matched: false,
            matched_lines: 0,
            matches: 0,
            searched,
            bytes_printed: 0,
            elapsed_ns,
        });
    }
    let has_ctx = matches!(shape, Shape::Context) && (opts.before > 0 || opts.after > 0);
    if opts.json {
        let jpath_11 = json_path(path, opts);
        json_begin(sink, &jpath_11[..]);
    } else if use_heading(opts) {
        push_heading_display(
            sink,
            path,
            opts.path_separator,
            fmt,
            opts.with_filename,
            heading_gap(ctx.printed_any),
        );
        ctx.printed_any = true;
    } else if has_ctx && ctx.printed_any {
        push_group_sep(sink, opts, fmt);
    }
    let mut emitted_end: usize = 0;
    let mut emitted_ln: usize = 1;
    let mut emitted_any_in_file = false;
    let mut open_line = false;
    for bi in 0..ms.blocks.len() {
        let blk = &ms.blocks[bi];
        if has_ctx && opts.before > 0 && blk.start > emitted_end {
            let (b_start, b_cnt) = walk_back_lines(data, blk.start, opts.before);
            let actual_start: usize = if b_start < emitted_end {
                emitted_end
            } else {
                b_start
            };
            let actual_ln: usize = if b_start < emitted_end {
                emitted_ln
            } else {
                blk.first_line - b_cnt
            };
            if !opts.json && emitted_any_in_file && actual_start > emitted_end {
                if open_line {
                    push_line_term(sink, fmt);
                    open_line = false;
                }
                push_group_sep(sink, opts, fmt);
            }
            if actual_start < blk.start {
                if open_line {
                    push_line_term(sink, fmt);
                    open_line = false;
                }
                emit_multi_context_range(
                    sink,
                    path,
                    data,
                    actual_start,
                    blk.start,
                    actual_ln,
                    opts,
                    fmt,
                    e,
                );
                emitted_end = blk.start;
            }
        } else if !opts.json && has_ctx && emitted_any_in_file && blk.start > emitted_end {
            if open_line {
                push_line_term(sink, fmt);
                open_line = false;
            }
            push_group_sep(sink, opts, fmt);
        }
        if opts.json {
            emit_multi_json_block(sink, path, data, blk, opts, e);
        } else {
            if open_line && blk.start > emitted_end {
                push_line_term(sink, fmt);
                open_line = false;
            }
            open_line = emit_multi_block_human(
                sink,
                path,
                data,
                blk,
                opts,
                fmt,
                e,
                ms.total_matches == 0,
                open_line,
            );
        }
        emitted_end = blk.full_end;
        emitted_ln = blk.first_line + blk.line_count;
        emitted_any_in_file = true;
        if has_ctx && opts.after > 0 && emitted_end < data.len() {
            let next_blk_start: usize = if bi + 1 < ms.blocks.len() {
                ms.blocks[bi + 1].start
            } else {
                data.len()
            };
            let after_stop = skip_n_lines(data, emitted_end, opts.after);
            let lim_end: usize = if after_stop < next_blk_start {
                after_stop
            } else {
                next_blk_start
            };
            if lim_end > emitted_end {
                if open_line {
                    push_line_term(sink, fmt);
                    open_line = false;
                }
                if bi + 1 == ms.blocks.len()
                    && (ms.budget_hit || reached_limit(ms.total_matches, limit))
                {
                    let mut tail = scan_multi_after_tail(
                        data,
                        emitted_end,
                        lim_end,
                        opts,
                        e,
                        &mut matched_lines,
                        &mut matches,
                        &mut searched,
                    )?;
                    if let Some(at) = bin_off
                        && opts.json
                        && at < searched
                    {
                        searched = at;
                    }
                    emit_multi_after_tail(
                        sink,
                        path,
                        data,
                        emitted_end,
                        lim_end,
                        emitted_ln,
                        opts,
                        fmt,
                        e,
                        &mut tail,
                    );
                } else {
                    emit_multi_context_range(
                        sink,
                        path,
                        data,
                        emitted_end,
                        lim_end,
                        emitted_ln,
                        opts,
                        fmt,
                        e,
                    );
                }
                emitted_ln += count_lines(&data[emitted_end..lim_end]);
                emitted_end = lim_end;
            }
        }
    }
    if open_line {
        push_line_term(sink, fmt);
    }
    if !opts.json && has_ctx && emitted_any_in_file {
        ctx.printed_any = true;
    }
    let bp: usize = if track_stats {
        stats_visible_len(&sink[b0..sink.len()], color && !opts.json)
    } else {
        0
    };
    let elapsed_ns: usize = if track_stats {
        elapsed_since(start_ns)
    } else {
        0
    };
    if opts.json {
        let jpath_12 = json_path(path, opts);
        json_end_stats(
            sink,
            &jpath_12[..],
            searched,
            matched_lines,
            matches,
            bin_off,
            bp,
            elapsed_ns,
            true,
        );
    }
    Ok(FileHit {
        matched: true,
        matched_lines,
        matches,
        searched,
        bytes_printed: bp,
        elapsed_ns,
    })
}

pub fn open_read_map_fd(fd: &os::Fd, len: usize) -> Result<ReadMap, os::Errno> {
    os::mmap_ro_fd(fd.borrow(), len)
}

pub fn try_map_multiline_fd(fd: &os::Fd, len: usize) -> Option<ReadMap> {
    (|| -> Result<Option<ReadMap>, os::Errno> { Ok(Some(open_read_map_fd(fd, len)?)) })()
        .unwrap_or(None)
}

/// Reads the remainder of `fd` into `carry` (or maps regular BOM/NUL-free files zero-copy),
/// applies binary detection matching `rg`, and runs `search_multiline_slice`.
pub fn search_multiline_fd(
    path: &[u8],
    opts: &Options,
    e: &Engine,
    init_tc: Transcoder,
    fd: &os::Fd,
    origin: PathOrigin,
    carry: &mut Vec<u8>,
    sink: &mut Vec<u8>,
    ctx: &mut Ctx,
    paint: &Paint,
    shape: Shape,
    sink_mode: SinkMode,
) -> Result<FileHit, SearchError> {
    let known = os::regular_file_size(fd);
    if matches!(init_tc.bom, BomKind::None)
        && !init_tc.needs_decode()
        && carry.len() >= READ_BLOCK
        && known > carry.len()
    {
        let head_ok = opts.text || find_nul_range(&carry[..], 0, READ_BLOCK) == READ_BLOCK;
        if head_ok {
            let map_opt: Option<ReadMap> = try_map_multiline_fd(fd, known);
            if let Some(map) = map_opt {
                let mapped = map.view_of();
                if mapped.len() == known {
                    carry.clear();
                    let stop: Option<(usize, usize)> =
                        multiline_nul_stop(mapped, opts, e, origin, shape)?;
                    let hit = search_multiline_until(
                        path,
                        opts,
                        e,
                        paint.fmt.color,
                        mapped,
                        stop,
                        sink,
                        ctx,
                        paint,
                        shape,
                    )?;
                    if should_flush(sink_mode, sink.len()) {
                        flush(sink)?;
                    }
                    return Ok(hit);
                }
            }
        }
    }
    let mut tc = init_tc;
    let mut raw = if tc.needs_decode() {
        Vec::with_capacity(READ_BLOCK)
    } else {
        Vec::new()
    };
    if matches!(tc.bom, BomKind::None) && carry.is_empty() {
        if raw.capacity() < READ_BLOCK {
            reserve(&mut raw, READ_BLOCK);
        }
        let first = read_append(fd, &mut raw, READ_BLOCK, READ_BLOCK)?;
        if first > 0 {
            let (sniffed, bskip) = Transcoder::sniff(opts.encoding, &raw[..]);
            tc = sniffed;
            let rv = &raw[..];
            if !tc.needs_decode() && bskip == 0 && known > rv.len() {
                let more = known - rv.len();
                reserve(&mut raw, more);
                *carry = raw;
                raw = Vec::new();
            } else if rv.len() > bskip {
                if !tc.needs_decode() && known > bskip {
                    reserve(carry, known - bskip);
                }
                tc.decode_chunk(&rv[bskip..], false, carry);
            }
        }
    } else if !tc.needs_decode() && known > carry.len() {
        reserve(carry, known - carry.len());
    }
    let read_step: usize = if !tc.needs_decode() {
        CHUNK
    } else {
        READ_BLOCK
    };
    while !tc.read_decoded(fd, read_step, &mut raw, carry)? {}
    if !opts.text {
        let head_lim: usize = if carry.len() < READ_BLOCK {
            carry.len()
        } else {
            READ_BLOCK
        };
        let nul = find_nul_range(&carry[..], 0, head_lim);
        if nul < head_lim {
            if !treat_as_binary(opts, origin) {
                carry.clear();
                return Ok(skipped_binary_hit(opts));
            }
            let hit = run_multiline_binary_buf(
                path,
                opts,
                e,
                paint.fmt.color,
                shape,
                nul,
                carry,
                sink,
                ctx,
            )?;
            if should_flush(sink_mode, sink.len()) {
                flush(sink)?;
            }
            return Ok(hit);
        }
    }
    let stop: Option<(usize, usize)> = multiline_nul_stop(&carry[..], opts, e, origin, shape)?;
    let hit = search_multiline_until(
        path,
        opts,
        e,
        paint.fmt.color,
        &carry[..],
        stop,
        sink,
        ctx,
        paint,
        shape,
    )?;
    if should_flush(sink_mode, sink.len()) {
        flush(sink)?;
    }
    Ok(hit)
}

/// Where ripgrep ends a named file's multiline output when a NUL lies past its first 64 KiB: the
/// first matched block (whole lines) that holds one is never printed, and the notice ends the
/// output instead. Mapped or read, ripgrep's multiline search NUL-checks each block it prints.
/// Returns that block's first byte and its NUL, or `.None` when no printed block holds one or
/// the search is one bgrep keeps on its plain path (context, `--json`, `--passthru`, `-v`, `-m`).
pub fn multiline_nul_stop(
    data: &[u8],
    opts: &Options,
    e: &Engine,
    origin: PathOrigin,
    shape: Shape,
) -> Result<Option<(usize, usize)>, os::Errno> {
    if opts.text
        || !matches!(origin, PathOrigin::Explicit)
        || !matches!(opts.mode, Mode::Lines)
        || opts.quiet
        || opts.json
        || opts.passthru
        || opts.invert
        || !matches!(shape, Shape::Plain)
        || opts.limit.is_some()
        || data.len() <= READ_BLOCK
        || find_nul_range(data, READ_BLOCK, data.len()) == data.len()
    {
        return Ok(None);
    }
    let spans = collect_multiline_spans(data, opts, e)?;
    for k in 0..spans.len() {
        let lo = line_begin(data, spans[k].start);
        let at = find_nul_range(data, lo, spans[k].block_end);
        if at < spans[k].block_end {
            return Ok(Some((lo, at)));
        }
    }
    Ok(None)
}

/// `search_multiline_slice` over `data`, ended by the notice at `stop` (`multiline_nul_stop`):
/// the stopping block counts as one matched line, searched up to its NUL.
pub fn search_multiline_until(
    path: &[u8],
    opts: &Options,
    e: &Engine,
    color: bool,
    data: &[u8],
    stop: Option<(usize, usize)>,
    sink: &mut Vec<u8>,
    ctx: &mut Ctx,
    paint: &Paint,
    shape: Shape,
) -> Result<FileHit, SearchError> {
    match stop {
        None => search_multiline_slice(
            path,
            opts,
            e,
            color,
            data,
            BinaryCheck::Checked,
            sink,
            ctx,
            paint,
            shape,
        ),
        Some(cut_at) => {
            let (cut, at) = cut_at;
            let pre = search_multiline_slice(
                path,
                opts,
                e,
                color,
                &data[..cut],
                BinaryCheck::Checked,
                sink,
                ctx,
                paint,
                shape,
            )?;
            let note = emit_explicit_binary_hit(path, opts, color, shape, at, at, sink);
            Ok(FileHit {
                matched: true,
                matched_lines: pre.matched_lines + 1,
                matches: pre.matches + 1,
                searched: at,
                bytes_printed: pre.bytes_printed + note.bytes_printed,
                elapsed_ns: pre.elapsed_ns,
            })
        }
    }
}

/// Runs multiline search on an already-buffered explicit/`--binary` file whose first NUL is at `at`.
pub fn run_multiline_binary_buf(
    path: &[u8],
    opts: &Options,
    e: &Engine,
    color: bool,
    shape: Shape,
    at: usize,
    buf: &mut Vec<u8>,
    sink: &mut Vec<u8>,
    ctx: &mut Ctx,
) -> Result<FileHit, SearchError> {
    if binary_scans_full(opts) {
        let paint = make_paint(path, opts, color, shape);
        return search_multiline_slice_with(
            path,
            opts,
            e,
            color,
            &buf[..],
            BinaryCheck::Checked,
            Some(at),
            sink,
            ctx,
            &paint,
            shape,
        );
    }
    let matched = if opts.invert {
        let spans = collect_multiline_spans(&buf[..], opts, e)?;
        let ms = build_multi_scan(&buf[..], &spans[..], None, false);
        !build_inverted_multiline_scan(&buf[..], &ms, Some(1), opts.crlf)
            .lines
            .is_empty()
    } else {
        scan_multiline_summary(&buf[..], opts, e, Shape::Quiet, Some(1), false)?.blocks > 0
    };
    let searched = buf.len();
    buf.clear();
    if matched {
        Ok(emit_explicit_binary_hit(
            path, opts, color, shape, at, searched, sink,
        ))
    } else {
        Ok(emit_explicit_binary_miss(
            path, opts, color, shape, searched, sink,
        ))
    }
}

/// Multiline handler for `search_binary_fd` (explicit or `--binary` files with an early NUL).
pub fn search_multiline_binary_fd(
    path: &[u8],
    opts: &Options,
    e: &Engine,
    color: bool,
    shape: Shape,
    _at: usize,
    fd: &os::Fd,
    scratch: &mut Vec<u8>,
    sink: &mut Vec<u8>,
    ctx: &mut Ctx,
    sink_mode: SinkMode,
) -> Result<FileHit, SearchError> {
    scratch.clear();
    match fd.lseek(0, os::SEEK_SET) {
        Ok(_) => {}
        Err(err) => {
            if err.code != os::ESPIPE {
                return Err(err.into());
            }
        }
    }
    let paint = make_paint(path, opts, color, shape);
    search_multiline_fd(
        path,
        opts,
        e,
        Transcoder::passthrough(),
        fd,
        PathOrigin::Explicit,
        scratch,
        sink,
        ctx,
        &paint,
        shape,
        sink_mode,
    )
}
