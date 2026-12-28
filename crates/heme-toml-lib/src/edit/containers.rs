//! `pkg/toml/edit/containers.blood`.
use crate::*;

/// Start of the line containing byte offset `pos`.
pub(crate) fn line_start_of(src: &[u8], pos: u64) -> u64 {
    let mut i: u64 = pos;
    let lo: u64 = if i > 16 { i - 16 } else { 0 };
    while i > lo {
        if src[(i - 1) as usize] == b'\n' {
            return i;
        }
        i -= 1;
    }
    if i == 0 {
        return 0;
    }
    match rt::bytes::rfind_byte(&src[..i as usize], b'\n') {
        Some(k) => k + 1,
        None => 0,
    }
}

/// End of the line containing byte offset `pos` (including its `\n` or `\r\n`).
pub(crate) fn line_end_of(src: &[u8], pos: u64) -> u64 {
    let n: u64 = src.len() as u64;
    let mut i: u64 = pos;
    if i >= n {
        return i;
    }
    let hi: u64 = if n - i > 16 { i + 16 } else { n };
    while i < hi {
        if src[i as usize] == b'\n' {
            return i + 1;
        }
        i += 1;
    }
    if i >= n {
        return n;
    }
    let hit: u64 = rt::bytes::find_byte(src, i, n, b'\n');
    if hit < n { hit + 1 } else { n }
}

/// True if `src[from..to]` contains only horizontal spaces/tabs.
pub(crate) const HWS_SET: ByteSet = rt::ByteSet::from_bitmap([0x0000000100000200, 0, 0, 0]);

pub(crate) fn only_hws(src: &[u8], from: u64, to: u64) -> bool {
    if from >= to {
        return true;
    }
    let n: u64 = to - from;
    if n >= 24 {
        return matches!(
            HWS_SET.find_first_not(&src[from as usize..to as usize], 0),
            None
        );
    }
    for i in from..to {
        if src[i as usize] != b' ' && src[i as usize] != b'\t' {
            return false;
        }
    }
    true
}

pub(crate) fn strip_line_ending(src: &[u8], end: u64) -> u64 {
    if end >= 2 && src[(end - 2) as usize] == b'\r' && src[(end - 1) as usize] == b'\n' {
        end - 2
    } else if end >= 1 && src[(end - 1) as usize] == b'\n' {
        end - 1
    } else {
        end
    }
}

pub(crate) fn prev_blank_line_start(src: &[u8], end: u64) -> Option<u64> {
    let ce = strip_line_ending(src, end);
    let ps = if ce < end {
        line_start_of(src, ce)
    } else {
        end
    };
    if ps < end && only_hws(src, ps, ce) {
        Some(ps)
    } else {
        None
    }
}

/// Check if deleting a line range `[start..end)` leaves a double blank line, and if so expand the
/// deletion to absorb one redundant blank line without touching comments.
pub(crate) fn expand_blank_around_line(src: &[u8], start: u64, end: u64) -> ByteRange {
    // If the line immediately before `start` is blank AND the line at `end` is also blank,
    // absorb the blank line at `end` so we don't leave two consecutive blank lines.
    if start > 0 && end < src.len() as u64 {
        let next_end: u64 = line_end_of(src, end);
        if matches!(prev_blank_line_start(src, start), Some(_))
            && end < next_end
            && only_hws(src, end, strip_line_ending(src, next_end))
        {
            return ByteRange {
                start,
                end: next_end,
            };
        }
    }
    ByteRange { start, end }
}

/// Determine end of an array/inline-table item (including its comma and inline comment on the same line).
pub(crate) fn container_item_line_end(
    src: &[u8],
    value_end: u64,
    comma_span: Option<Span>,
    inline_comment: Option<Span>,
) -> u64 {
    let mut tail: u64 = value_end;
    if let Some(sp) = comma_span
        && sp.end > tail
    {
        tail = sp.end;
    }
    if let Some(sp) = inline_comment
        && sp.end > tail
    {
        tail = sp.end;
    }
    line_end_of(src, tail)
}

/// End of the content of the line containing `pos`, before its `\n` or `\r\n`.
pub(crate) fn line_content_end(src: &[u8], pos: u64) -> u64 {
    let le: u64 = line_end_of(src, pos);
    if le >= 2 && src[(le - 2) as usize] == b'\r' && src[(le - 1) as usize] == b'\n' {
        le - 2
    } else if le >= 1 && src[(le - 1) as usize] == b'\n' {
        le - 1
    } else {
        le
    }
}

/// Byte length of the horizontal indentation of the line containing `pos`.
pub(crate) fn line_indent_len(src: &[u8], pos: u64) -> u64 {
    let ls: u64 = line_start_of(src, pos);
    let mut i: u64 = ls;
    while i < src.len() as u64 && (src[i as usize] == b' ' || src[i as usize] == b'\t') {
        i += 1;
    }
    i - ls
}

pub(crate) fn max_end(at: u64, sp: Option<Span>) -> u64 {
    match sp {
        Some(s) => {
            if s.end > at {
                s.end
            } else {
                at
            }
        }
        None => at,
    }
}

/// Bytes to remove so the run `[from..to)` of a multiline container (an element, or its comma)
/// disappears cleanly: its whole line(s) when it owns them, otherwise the run plus the horizontal
/// whitespace it would leave dangling. A run sitting right before the closing delimiter keeps only
/// the indentation of the line holding the opening delimiter (`close_indent` bytes) in front of it.
pub(crate) fn container_run_range(
    src: &[u8],
    from: u64,
    to: u64,
    close_pos: u64,
    close_indent: u64,
) -> ByteRange {
    let ls: u64 = line_start_of(src, from);
    let ce: u64 = line_content_end(src, to);
    let owns_start: bool = only_hws(src, ls, from);
    if only_hws(src, to, ce) {
        if owns_start {
            return ByteRange {
                start: ls,
                end: line_end_of(src, to),
            };
        }
        let mut s: u64 = from;
        while s > ls && (src[(s - 1) as usize] == b' ' || src[(s - 1) as usize] == b'\t') {
            s -= 1;
        }
        return ByteRange { start: s, end: ce };
    }
    let mut e: u64 = to;
    while e < ce && (src[e as usize] == b' ' || src[e as usize] == b'\t') {
        e += 1;
    }
    if owns_start && e == close_pos {
        let keep: u64 = if from - ls < close_indent {
            from - ls
        } else {
            close_indent
        };
        return ByteRange {
            start: ls + keep,
            end: e,
        };
    }
    ByteRange {
        start: from,
        end: e,
    }
}

/// Spans of one array element or inline-table entry, from its value (or key) to its inline comment.
#[derive(Clone, Debug)]
pub(crate) struct ElemSpans {
    pub(crate) start: u64,
    pub(crate) value_end: u64,
    pub(crate) same_line_pre_comma: Option<Span>,
    pub(crate) pre_comma_comment: bool,
    pub(crate) comma: Option<Span>,
    pub(crate) inline_comment: Option<Span>,
}

pub(crate) fn array_item_spans(item: &CstArrayItem) -> ElemSpans {
    ElemSpans {
        start: item.value_span.start,
        value_end: item.value_span.end,
        same_line_pre_comma: item.same_line_pre_comma,
        pre_comma_comment: trivia_has_comment(&item.pre_comma_trivia),
        comma: item.comma_span,
        inline_comment: item.inline_comment,
    }
}

pub(crate) fn inline_entry_spans(entry: &CstInlineEntry) -> ElemSpans {
    ElemSpans {
        start: entry.key_span.start,
        value_end: entry.value_span.end,
        same_line_pre_comma: entry.same_line_pre_comma,
        pre_comma_comment: trivia_has_comment(&entry.pre_comma_trivia),
        comma: entry.comma_span,
        inline_comment: entry.inline_comment,
    }
}

/// Remove element `idx` of `n` from an array or inline table. Multiline containers only ever lose
/// the element's own bytes (value, its comma and same-line comments): sibling inline comments,
/// standalone comment lines, and comments between the value and its comma all survive.
pub(crate) fn delete_container_elem(
    src: &[u8],
    container_span: Span,
    multiline: bool,
    n: u64,
    idx: u64,
    elem: &ElemSpans,
    prev_comma: Option<Span>,
    next_start: Option<u64>,
    has_other_comments: bool,
) -> Bytes {
    let value_tail: u64 = max_end(elem.value_end, elem.same_line_pre_comma);
    let tail: u64 = max_end(max_end(value_tail, elem.comma), elem.inline_comment);
    if !multiline {
        if n == 1 {
            return splice_one(src, container_span.start + 1, container_span.end - 1, b"");
        }
        if idx + 1 < n {
            if let Some(ns) = next_start {
                return splice_one(src, elem.start, ns, b"");
            }
            return splice_one(src, elem.start, tail, b"");
        }
        // Last element: remove from the previous element's comma through this element.
        let del_start: u64 = match prev_comma {
            Some(sp) => sp.start,
            None => elem.start,
        };
        return splice_one(src, del_start, tail, b"");
    }
    let close_pos: u64 = container_span.end - 1;
    let close_indent: u64 = line_indent_len(src, container_span.start);
    // Comments between the value and its comma belong to the container: drop the value and the
    // comma as two separate runs so those comment lines survive.
    if elem.pre_comma_comment {
        if let Some(csp) = elem.comma {
            let ranges: Vec<ByteRange> = vec![
                container_run_range(src, elem.start, value_tail, close_pos, close_indent),
                container_run_range(
                    src,
                    csp.start,
                    max_end(csp.end, elem.inline_comment),
                    close_pos,
                    close_indent,
                ),
            ];
            return delete_ranges(src, ranges);
        }
    }
    if n == 1 && !has_other_comments {
        return splice_one(src, container_span.start + 1, close_pos, b"");
    }
    // Last element on the same line as the previous comma (`1, 2]`): drop that comma with it.
    // When the comma owns the start of its line (`  , 2]`), route through `container_run_range`
    // so the whole line disappears (or a shared closing delimiter aligns to `close_indent`).
    if n > 1 && idx + 1 == n {
        if let Some(pc) = prev_comma {
            if only_hws(src, pc.end, elem.start) {
                if only_hws(src, line_start_of(src, pc.start), pc.start) {
                    let r: ByteRange =
                        container_run_range(src, pc.start, tail, close_pos, close_indent);
                    return splice_one(src, r.start, r.end, b"");
                }
                return splice_one(src, pc.start, tail, b"");
            }
        }
    }
    let r: ByteRange = container_run_range(src, elem.start, tail, close_pos, close_indent);
    splice_one(src, r.start, r.end, b"")
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct LineSpan {
    pub(crate) start: u64,
    pub(crate) first_non_hws: u64,
    pub(crate) last_non_hws: u64,
    pub(crate) content_end: u64,
    pub(crate) end: u64,
}

/// Resolve the line span containing `pos`, caching the previous line so left-to-right scans stay
/// linear even when many inline-table entries share one line.
pub(crate) fn line_span_at(src: &[u8], pos: u64, cache: &mut LineSpan) -> LineSpan {
    if cache.end > 0 && pos >= cache.start && pos < cache.end {
        return *cache;
    }
    let ls: u64 = if cache.end > 0 && pos == cache.end {
        cache.end
    } else {
        line_start_of(src, pos)
    };
    let le: u64 = line_end_of(src, pos);
    let ce: u64 = if le >= 2 && src[(le - 2) as usize] == b'\r' && src[(le - 1) as usize] == b'\n' {
        le - 2
    } else if le >= 1 && src[(le - 1) as usize] == b'\n' {
        le - 1
    } else {
        le
    };
    let mut first: u64 = ls;
    while first < ce && (src[first as usize] == b' ' || src[first as usize] == b'\t') {
        first += 1;
    }
    let mut last: u64 = ce;
    while last > first && (src[(last - 1) as usize] == b' ' || src[(last - 1) as usize] == b'\t') {
        last -= 1;
    }
    *cache = LineSpan {
        start: ls,
        first_non_hws: first,
        last_non_hws: last,
        content_end: ce,
        end: le,
    };
    *cache
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct RawRun {
    pub(crate) start: u64,
    pub(crate) end: u64,
    pub(crate) keep_after_ws: bool,
}

/// Append `[start..end)` to `runs`, coalescing adjacent runs separated only by horizontal
/// whitespace so consecutive deleted siblings on one line clean up as a single run.
pub(crate) fn push_raw_run(
    src: &[u8],
    runs: &mut Vec<RawRun>,
    start: u64,
    end: u64,
    keep_after_ws: bool,
) {
    if start >= end {
        return;
    }
    let count: u64 = runs.len() as u64;
    if count > 0 {
        let last: u64 = count - 1;
        let prev: RawRun = runs[last as usize];
        if start >= prev.end && only_hws(src, prev.end, start) {
            if end > prev.end {
                runs[last as usize].end = end;
            }
            return;
        }
    }
    runs.push_grown(RawRun {
        start,
        end,
        keep_after_ws,
    });
}

/// Expand a coalesced deleted run using cached `LineSpan`s for its endpoints.
pub(crate) fn container_run_range_at(
    src: &[u8],
    from: u64,
    to: u64,
    keep_after_ws: bool,
    start_line: LineSpan,
    end_line: LineSpan,
    close_pos: u64,
    close_indent: u64,
) -> ByteRange {
    let ls: u64 = start_line.start;
    let ce: u64 = end_line.content_end;
    let owns_start: bool = from <= start_line.first_non_hws;
    if keep_after_ws && !owns_start {
        return ByteRange {
            start: from,
            end: to,
        };
    }
    if to >= end_line.last_non_hws {
        if owns_start {
            return ByteRange {
                start: ls,
                end: end_line.end,
            };
        }
        let mut s: u64 = from;
        while s > ls && (src[(s - 1) as usize] == b' ' || src[(s - 1) as usize] == b'\t') {
            s -= 1;
        }
        return ByteRange { start: s, end: ce };
    }
    let mut e: u64 = to;
    while e < ce && (src[e as usize] == b' ' || src[e as usize] == b'\t') {
        e += 1;
    }
    if owns_start && e == close_pos {
        let keep: u64 = if from - ls < close_indent {
            from - ls
        } else {
            close_indent
        };
        return ByteRange {
            start: ls + keep,
            end: e,
        };
    }
    ByteRange {
        start: from,
        end: e,
    }
}

/// Largest entry index in `0..n` absent from strictly increasing `match_idxs`.
pub(crate) fn last_kept_index(n: u64, match_idxs: &[u64]) -> Option<u64> {
    let k: u64 = match_idxs.len() as u64;
    if k >= n {
        return None;
    }
    let mut j: u64 = n - 1;
    let mut mi: u64 = k;
    while mi > 0 && match_idxs[(mi - 1) as usize] == j {
        mi -= 1;
        j -= 1;
    }
    Some(j)
}

/// Remove every entry listed in strictly increasing `match_idxs` from `tbl` in one splice,
/// preserving unrelated entries, whitespace, line endings, and standalone or pre-comma comments.
pub(crate) fn delete_inline_entries(src: &[u8], tbl: &CstInlineTable, match_idxs: &[u64]) -> Bytes {
    let n: u64 = tbl.entries.len() as u64;
    let k: u64 = match_idxs.len() as u64;
    if tbl.span.end == 0
        || tbl.span.end > src.len() as u64
        || tbl.span.start >= tbl.span.end - 1
        || k == 0
    {
        return delete_ranges(src, Vec::new());
    }
    for mi in 0..k {
        if match_idxs[mi as usize] >= n {
            return delete_ranges(src, Vec::new());
        }
    }
    let close_pos: u64 = tbl.span.end - 1;
    let last_kept: Option<u64> = last_kept_index(n, match_idxs);
    if !tbl.multiline {
        let Some(lk) = last_kept else {
            return splice_one(src, tbl.span.start + 1, close_pos, b"");
        };
        let mut ranges: Vec<ByteRange> = Vec::with_capacity(k as usize);
        for mi in 0..k {
            let idx: u64 = match_idxs[mi as usize];
            if idx < lk {
                ranges.push_grown(ByteRange {
                    start: tbl.entries[idx as usize].key_span.start,
                    end: tbl.entries[(idx + 1) as usize].key_span.start,
                });
            }
        }
        if lk + 1 < n {
            let del_start: u64 = match tbl.entries[lk as usize].comma_span {
                Some(sp) => sp.start,
                None => tbl.entries[(lk + 1) as usize].key_span.start,
            };
            let last_elem: ElemSpans = inline_entry_spans(&tbl.entries[(n - 1) as usize]);
            let last_tail: u64 = max_end(
                max_end(
                    max_end(last_elem.value_end, last_elem.same_line_pre_comma),
                    last_elem.comma,
                ),
                last_elem.inline_comment,
            );
            ranges.push_grown(ByteRange {
                start: del_start,
                end: last_tail,
            });
        }
        return delete_ranges(src, ranges);
    }
    if matches!(last_kept, None) {
        let mut has_comments: bool = trivia_has_comment(&tbl.trailing);
        if !has_comments {
            for i in 0..n {
                if trivia_has_comment(&tbl.entries[i as usize].leading)
                    || trivia_has_comment(&tbl.entries[i as usize].pre_comma_trivia)
                {
                    has_comments = true;
                    break;
                }
            }
        }
        if !has_comments {
            return splice_one(src, tbl.span.start + 1, close_pos, b"");
        }
    }
    let trailing_prev_idx: Option<u64> = match last_kept {
        Some(lk) => {
            if lk + 1 < n {
                Some(lk)
            } else {
                None
            }
        }
        None => None,
    };
    let mut runs: Vec<RawRun> = Vec::with_capacity(k as usize);
    for mi in 0..k {
        let idx: u64 = match_idxs[mi as usize];
        let elem: ElemSpans = inline_entry_spans(&tbl.entries[idx as usize]);
        let value_tail: u64 = max_end(elem.value_end, elem.same_line_pre_comma);
        if elem.pre_comma_comment {
            if let Some(csp) = elem.comma {
                push_raw_run(src, &mut runs, elem.start, value_tail, false);
                push_raw_run(
                    src,
                    &mut runs,
                    csp.start,
                    max_end(csp.end, elem.inline_comment),
                    false,
                );
                continue;
            }
        }
        if let Some(lk) = trailing_prev_idx
            && idx == lk + 1
        {
            if let Some(pc) = tbl.entries[lk as usize].comma_span {
                if only_hws(src, pc.end, elem.start) {
                    push_raw_run(src, &mut runs, pc.start, pc.end, true);
                }
            }
        }
        let tail: u64 = max_end(max_end(value_tail, elem.comma), elem.inline_comment);
        push_raw_run(src, &mut runs, elem.start, tail, false);
    }
    let close_indent: u64 = line_indent_len(src, tbl.span.start);
    let mut cache = LineSpan {
        start: 0,
        first_non_hws: 0,
        last_non_hws: 0,
        content_end: 0,
        end: 0,
    };
    let mut ranges: Vec<ByteRange> = Vec::with_capacity(runs.len());
    for ri in 0..runs.len() as u64 {
        let run: RawRun = runs[ri as usize];
        let start_line: LineSpan = line_span_at(src, run.start, &mut cache);
        let end_line: LineSpan = line_span_at(src, run.end, &mut cache);
        ranges.push_grown(container_run_range_at(
            src,
            run.start,
            run.end,
            run.keep_after_ws,
            start_line,
            end_line,
            close_pos,
            close_indent,
        ));
    }
    delete_ranges(src, ranges)
}

// ── Recursive value-level SET and DEL (arrays & inline tables) ──────────────────────────────
pub(crate) fn collect_key_names(segs: &[PathSeg], path: &str) -> Result<Vec<Str>, EditError> {
    let mut names: Vec<Str> = Vec::with_capacity(segs.len());
    for seg in segs.iter() {
        match seg {
            PathSeg::Key(name) => names.push_grown(rt::owned(&name)),
            PathSeg::Index(idx) => {
                return Err(EditError::Conflict {
                    path: rt::owned(&path),
                    msg: rt::text(&[
                        &"cannot create array element [",
                        &idx,
                        &"] under non-existent container",
                    ]),
                });
            }
        }
    }
    Ok(names)
}

pub(crate) fn insert_into_inline_table(
    src: &[u8],
    tbl: &CstInlineTable,
    rem: &[PathSeg],
    val_bytes: &[u8],
    crlf: bool,
    path: &str,
) -> Result<Bytes, EditError> {
    let names: Vec<Str> = collect_key_names(rem, path)?;
    let mut kv = Bytes::with_capacity(val_bytes.len() + 32);
    write_toml_key_path(&mut kv, &names);
    rt::push_bytes(&mut kv, " = ".as_bytes());
    rt::push_bytes(&mut kv, val_bytes);
    let eol = eol_bytes(crlf);
    if tbl.entries.is_empty() {
        if !tbl.multiline {
            let mut repl = Bytes::with_capacity(kv.len() + 2);
            rt::push_byte(&mut repl, b' ');
            rt::push_bytes(&mut repl, &kv);
            rt::push_byte(&mut repl, b' ');
            return Ok(splice_one(src, tbl.span.start + 1, tbl.span.end - 1, &repl));
        }
        // Multiline empty inline table (may contain comments): insert line right before closing '}' line,
        // indented one level past the line holding `{` (matching the non-empty branch below).
        let open_ls: u64 = line_start_of(src, tbl.span.start);
        let open_indent_len: u64 = line_indent_len(src, tbl.span.start);
        let close_ls: u64 = line_start_of(src, tbl.span.end - 1);
        let mut line = Bytes::with_capacity((kv.len() as u64 + open_indent_len + 8) as usize);
        if open_indent_len > 0 {
            rt::push_bytes(
                &mut line,
                &src[open_ls as usize..(open_ls + open_indent_len) as usize],
            );
        }
        rt::push_bytes(&mut line, "  ".as_bytes());
        rt::push_bytes(&mut line, &kv);
        rt::push_byte(&mut line, b',');
        rt::push_bytes(&mut line, eol);
        return Ok(splice_one(src, close_ls, close_ls, &line));
    }
    let last_idx: u64 = tbl.entries.len() as u64 - 1;
    let last_val_end: u64 = tbl.entries[last_idx as usize].value_span.end;
    let last_comma: Option<Span> = tbl.entries[last_idx as usize].comma_span;
    let last_inline: Option<Span> = tbl.entries[last_idx as usize].inline_comment;
    if !tbl.multiline {
        match last_comma {
            Some(csp) => {
                let mut repl = Bytes::with_capacity(kv.len() + 2);
                rt::push_byte(&mut repl, b' ');
                rt::push_bytes(&mut repl, &kv);
                rt::push_byte(&mut repl, b',');
                return Ok(splice_one(src, csp.end, csp.end, &repl));
            }
            None => {
                let mut repl = Bytes::with_capacity(kv.len() + 2);
                rt::push_bytes(&mut repl, ", ".as_bytes());
                rt::push_bytes(&mut repl, &kv);
                return Ok(splice_one(src, last_val_end, last_val_end, &repl));
            }
        }
    }
    // Multiline TOML 1.1 inline table: match previous entry's indent, add comma if missing.
    let last_kstart: u64 = tbl.entries[last_idx as usize].key_span.start;
    let last_ls: u64 = line_start_of(src, last_kstart);
    let open_ls: u64 = line_start_of(src, tbl.span.start);
    let open_indent_end: u64 = open_ls + line_indent_len(src, tbl.span.start);
    let mut indent_end: u64 = last_ls;
    while indent_end < last_kstart
        && (src[indent_end as usize] == b' ' || src[indent_end as usize] == b'\t')
    {
        indent_end += 1;
    }
    let mut entry_line = Bytes::with_capacity(kv.len() + 16);
    if last_ls == open_ls {
        // The last entry shares the `{` line: indent one level past that line.
        rt::push_bytes(
            &mut entry_line,
            &src[open_ls as usize..open_indent_end as usize],
        );
        rt::push_bytes(&mut entry_line, "  ".as_bytes());
    } else if indent_end > last_ls {
        rt::push_bytes(&mut entry_line, &src[last_ls as usize..indent_end as usize]);
    } else {
        rt::push_bytes(&mut entry_line, "  ".as_bytes());
    }
    rt::push_bytes(&mut entry_line, &kv);
    rt::push_byte(&mut entry_line, b',');
    let close_brace: u64 = tbl.span.end - 1;
    let insert_at: u64 = container_item_line_end(src, last_val_end, last_comma, last_inline);
    let mut out = Bytes::with_capacity(src.len() + entry_line.len() + 16);
    rt::push_bytes(&mut out, &src[..last_val_end as usize]);
    if matches!(last_comma, None) {
        rt::push_byte(&mut out, b',');
    }
    if insert_at > close_brace {
        // `}` shares the last entry's line (`  a = 1 }`): splicing after that line would land
        // outside the table. Put the new entry on its own line before `}`, and move `}` onto
        // its own line at the indentation of the line holding `{`.
        let mut ws: u64 = close_brace;
        while ws > last_val_end
            && (src[(ws - 1) as usize] == b' ' || src[(ws - 1) as usize] == b'\t')
        {
            ws -= 1;
        }
        rt::push_bytes(&mut out, &src[last_val_end as usize..ws as usize]);
        rt::push_bytes(&mut out, eol);
        rt::push_bytes(&mut out, &entry_line);
        rt::push_bytes(&mut out, eol);
        rt::push_bytes(&mut out, &src[open_ls as usize..open_indent_end as usize]);
        rt::push_bytes(&mut out, &src[close_brace as usize..src.len()]);
        return Ok(out);
    }
    rt::push_bytes(&mut out, &src[last_val_end as usize..insert_at as usize]);
    rt::push_bytes(&mut out, &entry_line);
    rt::push_bytes(&mut out, eol);
    if insert_at < src.len() as u64 {
        rt::push_bytes(&mut out, &src[insert_at as usize..src.len()]);
    }
    Ok(out)
}

/// How an individual edit op is resolved against the currently parsed CST.
#[derive(Clone, Copy, Debug)]
pub(crate) enum ApplyMode {
    /// Materialize the splice immediately (single-op, final op with empty batch, or sequential replay).
    Immediate,
    /// Defer batch-safe edits while executing structural edits and missing `if_exists` deletes immediately.
    BatchFresh,
    /// Defer batch-safe edits; return `.Fallback` for structural edits so the caller flushes pending splices first.
    Batch,
}

#[derive(Clone, Debug)]
pub(crate) enum ValueSet {
    Replace(Span),
    Applied(Bytes),
    Fallback,
}

pub(crate) fn set_in_value(
    src: &[u8],
    val: &CstValue,
    rem: &[PathSeg],
    val_bytes: &[u8],
    crlf: bool,
    path: &str,
    mode: ApplyMode,
) -> Result<ValueSet, EditError> {
    match val {
        CstValue::Scalar(..) => Err(EditError::Conflict {
            path: rt::owned(&path),
            msg: Str::lit("cannot traverse through scalar value"),
        }),
        CstValue::Array(arr) => {
            let idx: u64 = seg_as_array_index(&rem[0], arr.items.len() as u64, path)?;
            if rem.len() == 1 {
                return Ok(ValueSet::Replace(arr.items[idx as usize].value_span));
            }
            set_in_value(
                src,
                &arr.items[idx as usize].value,
                &rem[1..rem.len()],
                val_bytes,
                crlf,
                path,
                mode,
            )
        }
        CstValue::InlineTable(tbl) => {
            if matches!(rem[0], PathSeg::Index(..)) {
                return Err(EditError::Conflict {
                    path: rt::owned(&path),
                    msg: Str::lit("cannot index inline table as an array"),
                });
            }
            for i in 0..tbl.entries.len() as u64 {
                let ek = &tbl.entries[i as usize].keys;
                if ek.len() == rem.len() && keys_match_prefix(ek, rem) {
                    return Ok(ValueSet::Replace(tbl.entries[i as usize].value_span));
                }
                if ek.len() < rem.len() && keys_match_prefix(ek, rem) {
                    return set_in_value(
                        src,
                        &tbl.entries[i as usize].value,
                        &rem[ek.len()..rem.len()],
                        val_bytes,
                        crlf,
                        path,
                        mode,
                    );
                }
                if rem.len() < ek.len() && segs_match_key_prefix(rem, ek) {
                    return Err(EditError::Conflict {
                        path: rt::owned(&path),
                        msg: Str::lit(
                            "cannot overwrite dotted sub-table inside an inline table directly",
                        ),
                    });
                }
            }
            if matches!(mode, ApplyMode::Batch) {
                return Ok(ValueSet::Fallback);
            }
            Ok(ValueSet::Applied(insert_into_inline_table(
                src, tbl, rem, val_bytes, crlf, path,
            )?))
        }
    }
}

pub(crate) fn del_in_value(
    src: &[u8],
    val: &CstValue,
    rem: &[PathSeg],
    path: &str,
) -> Option<Bytes> {
    match val {
        CstValue::Scalar(..) => None,
        CstValue::Array(arr) => {
            let idx: u64 = match try_seg_as_array_index(&rem[0], arr.items.len() as u64) {
                Some(v) => v,
                None => return None,
            };
            if rem.len() == 1 {
                let n: u64 = arr.items.len() as u64;
                let prev_comma: Option<Span> = if idx > 0 {
                    arr.items[(idx - 1) as usize].comma_span
                } else {
                    None
                };
                let next_start: Option<u64> = if idx + 1 < n {
                    Some(arr.items[(idx + 1) as usize].value_span.start)
                } else {
                    None
                };
                let has_comments: bool = trivia_has_comment(&arr.trailing)
                    || trivia_has_comment(&arr.items[idx as usize].leading)
                    || trivia_has_comment(&arr.items[idx as usize].pre_comma_trivia);
                return Some(delete_container_elem(
                    src,
                    arr.span,
                    arr.multiline,
                    n,
                    idx,
                    &array_item_spans(&arr.items[idx as usize]),
                    prev_comma,
                    next_start,
                    has_comments,
                ));
            }
            del_in_value(
                src,
                &arr.items[idx as usize].value,
                &rem[1..rem.len()],
                path,
            )
        }
        CstValue::InlineTable(tbl) => {
            if matches!(rem[0], PathSeg::Index(..)) {
                return None;
            }
            let n: u64 = tbl.entries.len() as u64;
            let mut match_idxs: Vec<u64> = Vec::new();
            for i in 0..n {
                let ek = &tbl.entries[i as usize].keys;
                if ek.len() == rem.len() && keys_match_prefix(ek, rem) {
                    let prev_comma: Option<Span> = if i > 0 {
                        tbl.entries[(i - 1) as usize].comma_span
                    } else {
                        None
                    };
                    let next_start: Option<u64> = if i + 1 < n {
                        Some(tbl.entries[(i + 1) as usize].key_span.start)
                    } else {
                        None
                    };
                    let has_comments: bool = trivia_has_comment(&tbl.trailing)
                        || trivia_has_comment(&tbl.entries[i as usize].leading)
                        || trivia_has_comment(&tbl.entries[i as usize].pre_comma_trivia);
                    return Some(delete_container_elem(
                        src,
                        tbl.span,
                        tbl.multiline,
                        n,
                        i,
                        &inline_entry_spans(&tbl.entries[i as usize]),
                        prev_comma,
                        next_start,
                        has_comments,
                    ));
                }
                if ek.len() < rem.len() && keys_match_prefix(ek, rem) {
                    return del_in_value(
                        src,
                        &tbl.entries[i as usize].value,
                        &rem[ek.len()..rem.len()],
                        path,
                    );
                }
                if rem.len() < ek.len() && segs_match_key_prefix(rem, ek) {
                    match_idxs.push_grown(i);
                }
            }
            if !match_idxs.is_empty() {
                return Some(delete_inline_entries(src, tbl, &match_idxs));
            }
            None
        }
    }
}
