//! Whole-file slice scanning and the streaming cursor behind every file path:
//! StreamState, block scanning, NUL finishes, and 64/128 KiB streaming.
use crate::*;

/// Whether `search_slice` still needs to scan the full slice for a NUL byte.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BinaryCheck {
    Needed,
    Checked,
}

/// Returns the byte offset immediately after `n` records starting at `from` (or `data.len`).
pub fn skip_n_terms(data: &[u8], from: usize, n: usize, term: u8) -> usize {
    let mut at = from;
    let mut left = n;
    while left > 0 && at < data.len() {
        let end = find_byte(data, at, data.len(), term);
        at = if end < data.len() {
            end + 1
        } else {
            data.len()
        };
        left -= 1;
    }
    at
}

/// Returns the byte offset immediately after `n` lines starting at `from` (`skip_n_terms` at `\n`).
pub fn skip_n_lines(data: &[u8], from: usize, n: usize) -> usize {
    skip_n_terms(data, from, n, NL)
}

/// Records in `data` under `term` (an empty slice has 0; a trailing unterminated record counts 1).
#[inline]
pub fn count_terms(data: &[u8], term: u8) -> usize {
    if data.is_empty() {
        return 0;
    }
    let n = count_byte_avx2(data, term);
    if data[data.len() - 1] == term {
        n
    } else {
        n + 1
    }
}

/// Non-matching record count (`total - hits`) capped to the remaining `-m` budget.
#[inline]
pub fn inverted_count_capped(total: usize, hits: usize, limit: Option<usize>) -> usize {
    let inv: usize = total.saturating_sub(hits);
    clamp_limit(inv, limit)
}

/// `needs_spans` for `positive_opts` without copying it: the spans `-o`, `-r`, `--json`,
/// `--vimgrep`, `--stats`, colour and `--count-matches` ask for, read across `-v`.
#[inline]
pub fn positive_spans(opts: &Options, color: bool) -> bool {
    opts.json
        || opts.only_matching
        || opts.vimgrep
        || opts.stats
        || color
        || opts.column
        || opts.replace.is_some()
        || matches!(opts.mode, Mode::CountMatches)
}

/// Classify each line on its own, but find printable spans at its real file offset.
/// A tail starting at chunk offset zero follows the previous chunk's terminator.
pub fn scan_after_tail(
    data: &[u8],
    lo: usize,
    hi: usize,
    opts: &Options,
    e: &Engine,
    spans: bool,
) -> Result<Scan, os::Errno> {
    // Without -U, ordinary ^ and $ are record boundaries; only explicit text
    // anchors need the surrounding file. Literals already have exact local spans.
    let locate = spans
        && !opts.invert
        && (matches!(e, Engine::Regex { .. }) || matches!(e, Engine::Pcre { .. }))
        && (opts.multiline
            || opts.multiline_requested
            || (opts.null_data && has_text_anchor(opts)));
    let mut tail = scan_part(&data[lo..hi], opts, e, None, spans && !locate)?;
    if !locate || tail.lines.is_empty() {
        return Ok(tail);
    }
    let mut prefix = Vec::new();
    if lo == 0 {
        prefix.push(record_term(opts));
        prefix.extend_from_slice(data);
    }
    let hay = if lo == 0 { &prefix[..] } else { data };
    let base: usize = if lo == 0 { 1 } else { lo };
    // The default engine sees the NUL record's end but keeps the file prefix
    // for start anchors. PCRE2 and newline searches see the full buffer.
    let record_end = opts.null_data && line_extends_after_matches(opts);
    for line in tail.lines.iter_mut() {
        let te = base + line.text_end;
        let subject = if record_end { &hay[..te] } else { hay };
        line.matches = tail_line_spans(subject, base + line.start, te, hay.len(), e)?;
    }
    Ok(tail)
}

/// Scans the trailing `after` lines inside `data` after a `-m` budget was reached so subsequent
/// matches inside the after-context window are labelled `:` (match) rather than `-` (context),
/// without extending the after-context window itself.
pub fn extend_after_matches(
    data: &[u8],
    found: &mut Scan,
    opts: &Options,
    e: &Engine,
    spans: bool,
    after: usize,
) -> Result<(), os::Errno> {
    let n = found.lines.len();
    if n == 0 || after == 0 {
        return Ok(());
    }
    let term = record_term(opts);
    let base_line = found.lines[n - 1].number;
    let tail_start = found.lines[n - 1].full_end;
    if tail_start >= data.len() {
        return Ok(());
    }
    let tail_end = skip_n_terms(data, tail_start, after, term);
    if tail_end <= tail_start {
        return Ok(());
    }
    let extra = scan_after_tail(data, tail_start, tail_end, opts, e, spans)?;
    for i in 0..extra.lines.len() {
        let em = &extra.lines[i];
        let mut subs = Vec::with_capacity(extra.lines[i].matches.len());
        for k in 0..extra.lines[i].matches.len() {
            subs.push(extra.lines[i].matches[k]);
        }
        found.lines.push(LineMatch {
            number: base_line + em.number,
            start: tail_start + em.start,
            text_end: tail_start + em.text_end,
            full_end: tail_start + em.full_end,
            matches: subs,
        });
    }
    Ok(())
}

/// Searches a whole-file byte slice, giving `--null-data` its NUL-terminated record semantics.
pub fn search_slice(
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
    if opts.null_data {
        // `--null-data` splits records on NUL, so `-E`/BOM transcoding runs first and the decoded
        // UTF-8 is what NUL-splitting sees (rg's ordering): a UTF-16LE file's NULs vanish into its
        // own text and the records are the text's.
        let (mut tc, skip) = Transcoder::sniff(opts.encoding, data);
        let mut decoded = Vec::new();
        let body = if tc.needs_decode() {
            if data.len() > skip {
                tc.decode_chunk(&data[skip..], true, &mut decoded);
            }
            &decoded[..]
        } else if matches!(tc.bom, BomKind::Utf8) {
            &data[skip..]
        } else {
            data
        };
        return search_slice_null_data(path, opts, e, color, body, sink, ctx, paint, shape);
    }
    search_slice_direct(path, opts, e, color, data, check, sink, ctx, paint, shape)
}

/// `--null-data`: records end at NUL and may hold newlines. Every record is searched as its own
/// haystack ([scan_records]), so a record's inner newlines are real bytes the pattern may cross
/// (`foo\nbar`, `foo\s+bar`) while `.` still refuses them and `^`/`$` see them; printed bytes are
/// the record's own bytes plus one NUL, and `-0`'s filename NULs are never touched.
pub fn emit_scanned_slice(
    path: &[u8],
    opts: &Options,
    e: &Engine,
    color: bool,
    data: &[u8],
    found: &mut Scan,
    limit: Option<usize>,
    passthru_on: bool,
    pos: bool,
    spans: bool,
    track_stats: bool,
    start_ns: usize,
    null_data: bool,
    sink: &mut Vec<u8>,
    ctx: &mut Ctx,
    paint: &Paint,
    shape: Shape,
) -> Result<FileHit, SearchError> {
    let budget_hit = !found.lines.is_empty() && reached_limit(found.lines.len(), limit);
    let win_end: usize = if matches!(shape, Shape::Context) {
        window_end(found, limit, opts.after)
    } else {
        0
    };
    let has_after_ctx = matches!(shape, Shape::Context) || (is_count_mode(opts) && !opts.passthru);
    let mut context_end: usize = 0;
    if has_after_ctx && budget_hit && opts.after > 0 {
        if opts_extends_after_matches(opts) {
            extend_after_matches(data, found, opts, e, spans, opts.after)?;
        } else if track_stats {
            context_end = skip_n_terms(
                data,
                found.lines[found.lines.len() - 1].full_end,
                opts.after,
                record_term(opts),
            );
        }
    }
    let mut lines = found.lines.len();
    let mut matches: usize = if spans {
        submatch_total_for(found, suppress_zero_span_floor(opts))
    } else {
        0
    };
    if pos {
        lines = if matches!(shape, Shape::Quiet) {
            inverted_count_capped(
                count_terms(data, record_term(opts)),
                found.lines.len(),
                limit,
            )
        } else {
            0
        };
        matches = 0;
    }
    let searched: usize = if context_end > 0 {
        context_end
    } else if !passthru_on && !opts.invert && lines > 0 && budget_hit {
        found.lines[lines - 1].full_end
    } else {
        data.len()
    };
    let mut matched = lines > 0;
    let mut bytes_printed: usize = 0;
    let mut elapsed_ns: usize = 0;
    if !matches!(shape, Shape::Quiet) {
        if passthru_on {
            let stop_at: usize = if budget_spent(opts.limit) {
                0
            } else {
                data.len()
            };
            let j_before: usize = if track_stats { sink.len() } else { 0 };
            let mut pst = PassthruState {
                started: false,
                printed_any: ctx.printed_any,
                remaining: limit,
                matched_lines: 0,
            };
            render_passthru_block(
                sink,
                path,
                data,
                found,
                1,
                0,
                opts,
                e,
                fmt_for(opts, color),
                stop_at,
                &mut pst,
            );
            ctx.printed_any = pst.printed_any;
            if pos {
                lines = pst.matched_lines;
                matched = lines > 0;
            }
            if track_stats {
                bytes_printed = stats_visible_len(&sink[j_before..sink.len()], color && !opts.json);
                elapsed_ns = elapsed_since(start_ns);
                if opts.json && pst.started {
                    let jpath_5 = json_path(path, opts);
                    json_end_stats(
                        sink,
                        &jpath_5[..],
                        searched,
                        lines,
                        matches,
                        None,
                        bytes_printed,
                        elapsed_ns,
                        true,
                    );
                }
            }
        } else if matches!(shape, Shape::Context) {
            let j_before: usize = if track_stats { sink.len() } else { 0 };
            if lines > 0 {
                if null_data {
                    feed_records(ctx, sink, paint, e, data, found, 1, 0, win_end)?;
                } else {
                    feed_lines(ctx, sink, paint, e, data, found, 1, 0, win_end)?;
                }
            }
            ctx.finish_with(sink, paint, e)?;
            if track_stats {
                bytes_printed = stats_visible_len(&sink[j_before..sink.len()], color && !opts.json);
                elapsed_ns = elapsed_since(start_ns);
                if opts.json && ctx.started {
                    let jpath_6 = json_path(path, opts);
                    json_end_stats(
                        sink,
                        &jpath_6[..],
                        searched,
                        ctx.matched_lines,
                        ctx.matches,
                        None,
                        bytes_printed,
                        elapsed_ns,
                        true,
                    );
                }
            }
        } else if opts.json {
            elapsed_ns = elapsed_since(start_ns);
            if lines > 0 {
                let j_before = sink.len();
                let jpath_7 = json_path(path, opts);
                json_begin(sink, &jpath_7[..]);
                render_scan_block(sink, path, data, found, 1, 0, opts, e, color);
                bytes_printed = sink.len() - j_before;
                elapsed_ns = elapsed_since(start_ns);
                let jpath_8 = json_path(path, opts);
                json_end_stats(
                    sink,
                    &jpath_8[..],
                    searched,
                    lines,
                    matches,
                    None,
                    bytes_printed,
                    elapsed_ns,
                    true,
                );
            }
        } else if is_count_mode(opts)
            || matches!(opts.mode, Mode::List)
            || matches!(opts.mode, Mode::FilesWithoutMatch)
        {
            matched = emit_summary_mode(sink, path, opts, shape, lines, matches, color);
            if opts.stats {
                elapsed_ns = elapsed_since(start_ns);
            }
        } else if lines > 0 {
            let b_before: usize = if opts.stats { sink.len() } else { 0 };
            if use_heading(opts) {
                let shown = shown_path_bytes(path, opts.path_separator);
                push_heading(
                    sink,
                    &shown[..],
                    fmt_for(opts, color),
                    opts.with_filename,
                    heading_gap(ctx.printed_any),
                );
                ctx.printed_any = true;
            }
            render_scan_block(sink, path, data, found, 1, 0, opts, e, color);
            if opts.stats {
                bytes_printed = stats_visible_len(&sink[b_before..sink.len()], color);
                elapsed_ns = elapsed_since(start_ns);
            }
        } else if opts.stats {
            elapsed_ns = elapsed_since(start_ns);
        }
    } else if matches!(opts.mode, Mode::FilesWithoutMatch) {
        matched = lines == 0 && !budget_spent(opts.limit);
        if track_stats {
            elapsed_ns = elapsed_since(start_ns);
        }
    } else if track_stats {
        elapsed_ns = elapsed_since(start_ns);
    }
    Ok(FileHit {
        matched,
        matched_lines: lines,
        matches,
        searched,
        bytes_printed,
        elapsed_ns,
    })
}

pub fn search_slice_null_data(
    path: &[u8],
    opts: &Options,
    e: &Engine,
    color: bool,
    data: &[u8],
    sink: &mut Vec<u8>,
    ctx: &mut Ctx,
    paint: &Paint,
    shape: Shape,
) -> Result<FileHit, SearchError> {
    // A record's NUL is a terminator, never a binary marker; `\r` and `-U` mean nothing across records.
    let mut o = copy_options(opts);
    o.crlf = false;
    o.text = true;
    let limit: Option<usize> = file_limit(&o);
    if is_count_only(&o) {
        let found = scan_records(data, &o, e, limit, false)?;
        let lines = found.lines.len();
        let matched = emit_summary_mode(sink, path, &o, shape, lines, 0, color);
        return Ok(FileHit {
            matched,
            matched_lines: lines,
            matches: 0,
            searched: data.len(),
            bytes_printed: 0,
            elapsed_ns: 0,
        });
    }
    let track_stats = o.json || o.stats;
    let start_ns: usize = if track_stats { perf::now_ns() } else { 0 };
    let passthru_on = o.passthru && (matches!(o.mode, Mode::Lines) || o.json);
    // `--passthru -v` scans for the pattern's own records so each one keeps its `-o`/`-r` spans.
    let pos = passthru_on && o.invert;
    let spans = if pos {
        positive_spans(&o, color)
    } else {
        needs_spans(&o, color)
    };
    let mut found = if pos {
        scan_records_positive(data, &o, e, None, spans)?
    } else {
        scan_records(data, &o, e, limit, spans)?
    };
    emit_scanned_slice(
        path,
        &o,
        e,
        color,
        data,
        &mut found,
        limit,
        passthru_on,
        pos,
        spans,
        track_stats,
        start_ns,
        true,
        sink,
        ctx,
        paint,
        shape,
    )
}

/// Searches a whole-file byte slice (`BinaryCheck.Checked` skips the redundant NUL scan).
pub fn search_slice_direct(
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
    if opts.multiline {
        return search_multiline_slice(path, opts, e, color, data, check, sink, ctx, paint, shape);
    }
    let limit: Option<usize> = file_limit(opts);
    if is_count_only(opts) {
        if !opts.text && matches!(check, BinaryCheck::Needed) && is_binary(data) {
            return Ok(skipped_binary_hit(opts));
        }
        let lines = count_block(data, opts, e, limit)?;
        let matched = emit_summary_mode(sink, path, opts, shape, lines, 0, color);
        return Ok(FileHit {
            matched,
            matched_lines: lines,
            matches: 0,
            searched: data.len(),
            bytes_printed: 0,
            elapsed_ns: 0,
        });
    }
    if is_direct_human(opts, color, shape) || is_direct_only_match(opts, color, shape, e) {
        if !opts.text && matches!(check, BinaryCheck::Needed) && is_binary(data) {
            return Ok(no_hit());
        }
        let mut path_buf = display_path(path, opts.with_filename);
        let hh = scan_human_block_reuse(data, &mut path_buf, 1, opts, e, limit, sink)?;
        let searched: usize = if hh.matched_lines > 0 && reached_limit(hh.matched_lines, limit) {
            hh.last_full_end
        } else {
            data.len()
        };
        return Ok(FileHit {
            matched: hh.matched_lines > 0,
            matched_lines: hh.matched_lines,
            matches: hh.matches,
            searched,
            bytes_printed: 0,
            elapsed_ns: 0,
        });
    }
    let track_stats = opts.json || opts.stats;
    let start_ns: usize = if track_stats { perf::now_ns() } else { 0 };
    let passthru_on = opts.passthru && (matches!(opts.mode, Mode::Lines) || opts.json);
    // `--passthru -v` scans for the pattern's own matches so each line keeps its `-o`/`-r` spans;
    // the renderer prints the scanned lines as context and other lines as matches while budget lasts.
    let pos = passthru_on && opts.invert;
    let spans = if pos {
        positive_spans(opts, color)
    } else {
        needs_spans(opts, color)
    };
    let mut found = if pos {
        if !matches!(check, BinaryCheck::Checked) && !opts.text && is_binary(data) {
            Scan {
                lines: Vec::new(),
                binary: true,
            }
        } else {
            scan_block_positive(data, opts, e, None, spans)?
        }
    } else if matches!(check, BinaryCheck::Checked) {
        scan_block(data, opts, e, limit, spans)?
    } else {
        scan_whole(data, opts, e, limit, spans)?
    };
    if found.binary {
        return Ok(skipped_binary_hit(opts));
    }
    emit_scanned_slice(
        path,
        opts,
        e,
        color,
        data,
        &mut found,
        limit,
        passthru_on,
        pos,
        spans,
        track_stats,
        start_ns,
        false,
        sink,
        ctx,
        paint,
        shape,
    )
}

/// `search_slice` for the file paths that flush `sink` as it grows: `--json` and `--vimgrep`
/// stream one row at a time, so a line with 32k matches costs O(chunk) RAM instead of
/// O(line * matches). Every other shape keeps the whole-slice renderer unchanged.
pub fn search_slice_live(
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
    sink_mode: SinkMode,
) -> Result<FileHit, SearchError> {
    let live = !matches!(sink_mode, SinkMode::Buffer)
        && (opts.json || opts.vimgrep)
        && !opts.multiline
        && !opts.passthru
        && !matches!(shape, Shape::Context)
        && !matches!(shape, Shape::Quiet)
        && !is_count_mode(opts)
        && !matches!(opts.mode, Mode::List)
        && !matches!(opts.mode, Mode::FilesWithoutMatch);
    if !live {
        let hit = search_slice(path, opts, e, color, data, check, sink, ctx, paint, shape)?;
        if should_flush(sink_mode, sink.len()) {
            flush(sink)?;
        }
        return Ok(hit);
    }
    let mut decoded = Vec::new();
    let slice_data = if opts.null_data {
        let (mut tc, skip) = Transcoder::sniff(opts.encoding, data);
        if tc.needs_decode() {
            if data.len() > skip {
                tc.decode_chunk(&data[skip..], true, &mut decoded);
            }
            &decoded[..]
        } else if matches!(tc.bom, BomKind::Utf8) {
            &data[skip..]
        } else {
            data
        }
    } else {
        data
    };
    let o = if opts.null_data {
        let mut n_o = copy_options(opts);
        n_o.crlf = false;
        n_o.text = true;
        n_o
    } else {
        opts.clone()
    };
    let limit: Option<usize> = file_limit(&o);
    let start_ns = perf::now_ns();
    let spans = needs_spans(&o, color);
    let found = if o.null_data {
        scan_records(slice_data, &o, e, limit, spans)?
    } else if matches!(check, BinaryCheck::Checked) {
        scan_block(slice_data, &o, e, limit, spans)?
    } else {
        scan_whole(slice_data, &o, e, limit, spans)?
    };
    if found.binary {
        return Ok(skipped_binary_hit(&o));
    }
    let budget_hit = !found.lines.is_empty() && reached_limit(found.lines.len(), limit);
    let lines = found.lines.len();
    let matches: usize = if spans {
        submatch_total_for(&found, suppress_zero_span_floor(&o))
    } else {
        0
    };
    let searched: usize = if !o.invert && lines > 0 && budget_hit {
        found.lines[lines - 1].full_end
    } else {
        slice_data.len()
    };
    let mut bytes_printed: usize = 0;
    let mut elapsed_ns: usize = 0;
    if o.json {
        if lines > 0 {
            let jb = sink.len();
            let jpath_9 = json_path(path, &o);
            json_begin(sink, &jpath_9[..]);
            let head = sink.len() - jb;
            let body = render_scan_block_live(
                sink, path, slice_data, &found, 1, 0, &o, e, color, sink_mode,
            )?;
            bytes_printed = head + body;
            elapsed_ns = elapsed_since(start_ns);
            let jpath_10 = json_path(path, &o);
            json_end_stats(
                sink,
                &jpath_10[..],
                searched,
                lines,
                matches,
                None,
                bytes_printed,
                elapsed_ns,
                true,
            );
        } else {
            elapsed_ns = elapsed_since(start_ns);
        }
    } else if lines > 0 {
        let emitted = render_scan_block_live(
            sink, path, slice_data, &found, 1, 0, &o, e, color, sink_mode,
        )?;
        if o.stats {
            bytes_printed = emitted;
            elapsed_ns = elapsed_since(start_ns);
        }
    } else if o.stats {
        elapsed_ns = elapsed_since(start_ns);
    }
    if should_flush(sink_mode, sink.len()) {
        flush(sink)?;
    }
    Ok(FileHit {
        matched: lines > 0,
        matched_lines: lines,
        matches,
        searched,
        bytes_printed,
        elapsed_ns,
    })
}

/// The streaming cursor: where the carry sits in the file, which line starts it, and the budget
/// and counters that outlive one block.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StreamState {
    pub base: usize,
    pub line_no: usize,
    pub remaining: Option<usize>,
    pub matched_lines: usize,
    pub matches: usize,
    pub started: bool,
    pub stopped: Option<usize>,
    /// The last line a spent budget still owes as `-A` context, or 0 when it owes none.
    pub stop_line: usize,
    pub done: bool,
    /// First NUL byte offset seen during streaming when `!opts.text`, or `None`.
    pub binary_offset: Option<usize>,
    /// Cumulative JSON bytes emitted for `begin`/`match`/`context` records of this file.
    pub bytes_printed: usize,
    /// Monotonic start timestamp in nanoseconds when `opts.json` is enabled (else 0).
    pub start_ns: usize,
    /// File offset right after the last matching line seen by `stream_part` (for mapped
    /// context-NUL `bytes_searched` in `mapped_quit_searched`; 0 when none matched yet).
    pub last_match_end: usize,
    /// Latched `summary_keeps_after_context` from the original `opts` before `step_mapped_chunk`
    /// passes its `text.text = true` copy into `stream_part`.
    pub keep_summary_after: bool,
}

/// Decrements `st.remaining` by `n`, recording `stopped` offset and `stop_line`/`done` when the
/// `-m` budget is exhausted.
pub fn spend_budget(
    st: &mut StreamState,
    n: usize,
    record_stop: bool,
    stop_off: usize,
    stop_line: usize,
) {
    if n == 0 {
        return;
    }
    if let Some(left) = st.remaining {
        let now: usize = left.saturating_sub(n);
        st.remaining = Some(now);
        if now == 0 {
            if record_stop {
                st.stopped = Some(stop_off);
            }
            if stop_line > 0 {
                st.stop_line = stop_line;
            } else {
                st.done = true;
            }
        }
    }
}

/// Scans and prints one block of a streamed file: `part` is whole lines (whole records under
/// `--null-data`), `st.base` their first byte and `st.line_no` their first line number.
pub fn stream_part(
    path: &[u8],
    opts: &Options,
    e: &Engine,
    st: &mut StreamState,
    sink: &mut Vec<u8>,
    ctx: &mut Ctx,
    paint: &Paint,
    shape: Shape,
    part: &[u8],
) -> Result<(), SearchError> {
    let term = record_term(opts);
    let keep_summary_after = st.keep_summary_after || summary_keeps_after_context(opts, shape);
    if is_count_only(opts) && !keep_summary_after {
        let n = count_part(part, opts, e, st.remaining)?;
        st.matched_lines += n;
        spend_budget(st, n, false, 0, 0);
        st.base += part.len();
        return Ok(());
    }
    if is_direct_human(opts, paint.fmt.color, shape)
        || is_direct_only_match(opts, paint.fmt.color, shape, e)
    {
        let mut path_buf = display_path(path, opts.with_filename);
        let hh =
            scan_human_block_reuse(part, &mut path_buf, st.line_no, opts, e, st.remaining, sink)?;
        let n = hh.matched_lines;
        st.matched_lines += n;
        st.matches += hh.matches;
        spend_budget(st, n, true, st.base + hh.last_full_end, 0);
        st.base += part.len();
        if opts.line_number && !st.done {
            st.line_no = hh.number + count_byte_avx2(&part[hh.counted_at..], NL);
        }
        return Ok(());
    }
    let passthru_on = opts.passthru && (matches!(opts.mode, Mode::Lines) || opts.json);
    // `--passthru -v` scans for the pattern's own matches so each line keeps its `-o`/`-r` spans.
    let pos = passthru_on && opts.invert;
    let spans = if pos {
        positive_spans(opts, paint.fmt.color)
    } else {
        needs_spans(opts, paint.fmt.color)
    };
    let track_stats = opts.json || opts.stats;
    let extend_after = opts.after > 0
        && !opts.passthru
        && opts.limit.is_some()
        && opts_extends_after_matches(opts);
    // Even context-only rows contribute to bytes searched under `--stats`.
    let has_after_ctx = matches!(shape, Shape::Context)
        || ((extend_after || track_stats) && is_count_mode(opts) && !opts.passthru)
        || keep_summary_after;
    let in_after_tail = has_after_ctx && st.stop_line > 0;
    if in_after_tail {
        if st.line_no <= st.stop_line {
            let tail_end: usize = if st.stop_line == usize::MAX {
                part.len()
            } else {
                skip_n_terms(part, 0, st.stop_line - st.line_no + 1, term)
            };
            let sub = &part[..tail_end];
            let found = if extend_after {
                scan_after_tail(part, 0, tail_end, opts, e, spans)?
            } else {
                Scan {
                    lines: Vec::new(),
                    binary: false,
                }
            };
            let n = found.lines.len();
            let matches: usize = if spans {
                submatch_total_for(&found, suppress_zero_span_floor(opts))
            } else {
                0
            };
            if matches!(shape, Shape::Context) {
                let jb: usize = if opts.json || opts.stats {
                    sink.len()
                } else {
                    0
                };
                if opts.null_data {
                    feed_records(
                        ctx,
                        sink,
                        paint,
                        e,
                        sub,
                        &found,
                        st.line_no,
                        st.base,
                        st.stop_line,
                    )?;
                } else {
                    feed_lines(
                        ctx,
                        sink,
                        paint,
                        e,
                        sub,
                        &found,
                        st.line_no,
                        st.base,
                        st.stop_line,
                    )?;
                }
                if opts.json || opts.stats {
                    st.bytes_printed +=
                        stats_visible_len(&sink[jb..sink.len()], paint.fmt.color && !opts.json);
                }
            }
            st.matched_lines += n;
            st.matches += matches;
            if n > 0 {
                st.last_match_end = st.base + found.lines[n - 1].full_end;
            }
            if !extend_after {
                st.stopped = Some(st.base + tail_end);
            } else if n > 0 {
                st.stopped = Some(st.base + found.lines[n - 1].full_end);
            }
        }
        st.base += part.len();
        st.line_no += count_byte_avx2(part, term);
        if st.line_no > st.stop_line {
            st.done = true;
        }
        return Ok(());
    }
    let mut found = if pos {
        scan_part_positive(part, opts, e, None, spans)?
    } else {
        scan_part(part, opts, e, st.remaining, spans)?
    };
    let raw_n = found.lines.len();
    let mut stop = st.stop_line;
    let mut hit_now = false;
    let keep_passthru = keep_summary_after && opts.passthru;
    if has_after_ctx
        && (opts.after > 0 || keep_passthru)
        && let Some(left) = st.remaining
        && left > 0
        && left <= raw_n
    {
        stop = if keep_passthru {
            usize::MAX
        } else {
            sat_add(st.line_no - 1, window_end(&found, Some(left), opts.after))
        };
        hit_now = true;
    }
    if hit_now && extend_after {
        extend_after_matches(part, &mut found, opts, e, spans, opts.after)?;
    }
    let mut n = found.lines.len();
    let mut matches: usize = if spans {
        submatch_total_for(&found, suppress_zero_span_floor(opts))
    } else {
        0
    };
    let need_line_no = opts.line_number
        || opts.json
        || passthru_on
        || matches!(shape, Shape::Context)
        || (has_after_ctx && opts.after > 0);
    let term_bytes: usize = if need_line_no || (pos && matches!(shape, Shape::Quiet)) {
        count_byte_avx2(part, term)
    } else {
        0
    };
    if pos {
        n = if matches!(shape, Shape::Quiet) {
            let total: usize = if part.is_empty() {
                0
            } else if part[part.len() - 1] == term {
                term_bytes
            } else {
                term_bytes + 1
            };
            inverted_count_capped(total, raw_n, st.remaining)
        } else {
            0
        };
        matches = 0;
    }
    let mut line_no_done = false;
    if !matches!(shape, Shape::Quiet) {
        if passthru_on {
            let stop_at: usize = if budget_spent(opts.limit) {
                0
            } else {
                part.len()
            };
            let jb: usize = if track_stats { sink.len() } else { 0 };
            let mut pst = PassthruState {
                started: st.started,
                printed_any: ctx.printed_any,
                remaining: st.remaining,
                matched_lines: 0,
            };
            render_passthru_block(
                sink, path, part, &found, st.line_no, st.base, opts, e, paint.fmt, stop_at,
                &mut pst,
            );
            st.started = pst.started;
            ctx.printed_any = pst.printed_any;
            if pos {
                st.remaining = pst.remaining;
                n = pst.matched_lines;
            }
            if track_stats {
                st.bytes_printed +=
                    stats_visible_len(&sink[jb..sink.len()], paint.fmt.color && !opts.json);
            }
        } else if matches!(shape, Shape::Context) {
            if n == 0 && stop == 0 && opts.limit.is_none() && !opts.null_data {
                let exact_ln = opts.line_number || opts.json;
                let mut next_ln = st.line_no;
                if skip_zero_hit_context(ctx, part, &mut next_ln, st.base, exact_ln) {
                    st.line_no = next_ln;
                    line_no_done = true;
                }
            }
            if !line_no_done {
                let jb: usize = if track_stats { sink.len() } else { 0 };
                // A record's own newlines stay inside one printed unit.
                if opts.null_data {
                    feed_records(ctx, sink, paint, e, part, &found, st.line_no, st.base, stop)?;
                } else {
                    feed_lines(ctx, sink, paint, e, part, &found, st.line_no, st.base, stop)?;
                }
                if track_stats {
                    st.bytes_printed +=
                        stats_visible_len(&sink[jb..sink.len()], paint.fmt.color && !opts.json);
                }
            }
        } else if opts.json {
            if n > 0 {
                let jb = sink.len();
                if !st.started {
                    let jpath_11 = json_path(path, opts);
                    json_begin(sink, &jpath_11[..]);
                    st.started = true;
                }
                render_scan_block(
                    sink,
                    path,
                    part,
                    &found,
                    st.line_no,
                    st.base,
                    opts,
                    e,
                    paint.fmt.color,
                );
                st.bytes_printed += sink.len() - jb;
            }
        } else if is_count_mode(opts)
            || matches!(opts.mode, Mode::List)
            || matches!(opts.mode, Mode::FilesWithoutMatch)
        {
        } else if n > 0 {
            let jb: usize = if opts.stats { sink.len() } else { 0 };
            if use_heading(opts) && !st.started {
                let shown = shown_path_bytes(path, opts.path_separator);
                push_heading(
                    sink,
                    &shown[..],
                    paint.fmt,
                    paint.with_filename,
                    heading_gap(ctx.printed_any),
                );
                st.started = true;
                ctx.printed_any = true;
            }
            render_scan_block(
                sink,
                path,
                part,
                &found,
                st.line_no,
                st.base,
                opts,
                e,
                paint.fmt.color,
            );
            if opts.stats {
                st.bytes_printed += stats_visible_len(&sink[jb..sink.len()], paint.fmt.color);
            }
        }
    }
    st.matched_lines += n;
    st.matches += matches;
    if n > 0 {
        if passthru_on {
            // Rendered `--passthru -v` blocks already debited `st.remaining` inside `render_passthru_block`.
            if !pos || matches!(shape, Shape::Quiet) {
                let spent: usize = if pos { n } else { raw_n };
                if let Some(left) = st.remaining {
                    st.remaining = Some(left.saturating_sub(spent));
                }
            }
        } else {
            let mut end = found.lines[n - 1].full_end;
            st.last_match_end = st.base + end;
            if hit_now && !extend_after && track_stats {
                end = if keep_passthru {
                    part.len()
                } else {
                    skip_n_terms(part, end, opts.after, term)
                };
            }
            spend_budget(st, raw_n, true, st.base + end, stop);
        }
    }
    st.base += part.len();
    if !line_no_done && need_line_no {
        st.line_no += term_bytes;
    }
    if st.stop_line > 0 && st.line_no > st.stop_line {
        st.done = true;
    }
    Ok(())
}

/// `stream_part` for the file paths that flush `sink` as it grows: `--json` and `--vimgrep`
/// stream one row at a time, so a huge line with 32k matches costs O(chunk) RAM instead of
/// O(line * matches). Every other shape streams through `stream_part` unchanged.
pub fn stream_part_live(
    path: &[u8],
    opts: &Options,
    e: &Engine,
    st: &mut StreamState,
    sink: &mut Vec<u8>,
    ctx: &mut Ctx,
    paint: &Paint,
    shape: Shape,
    part: &[u8],
    sink_mode: SinkMode,
) -> Result<(), SearchError> {
    let live = !matches!(sink_mode, SinkMode::Buffer)
        && (opts.json || opts.vimgrep)
        && !opts.multiline
        && !opts.passthru
        && !matches!(shape, Shape::Context)
        && !matches!(shape, Shape::Quiet)
        && !is_count_mode(opts)
        && !matches!(opts.mode, Mode::List)
        && !matches!(opts.mode, Mode::FilesWithoutMatch);
    if !live {
        stream_part(path, opts, e, st, sink, ctx, paint, shape, part)?;
        return Ok(());
    }
    let spans = needs_spans(opts, paint.fmt.color);
    let found = scan_part(part, opts, e, st.remaining, spans)?;
    let n = found.lines.len();
    let matches: usize = if spans {
        submatch_total_for(&found, suppress_zero_span_floor(opts))
    } else {
        0
    };
    if opts.json {
        if n > 0 {
            let mut head: usize = 0;
            if !st.started {
                let jb = sink.len();
                let jpath_12 = json_path(path, opts);
                json_begin(sink, &jpath_12[..]);
                head = sink.len() - jb;
                st.started = true;
            }
            let body = render_scan_block_live(
                sink,
                path,
                part,
                &found,
                st.line_no,
                st.base,
                opts,
                e,
                paint.fmt.color,
                sink_mode,
            )?;
            st.bytes_printed += head + body;
        }
    } else if n > 0 {
        let emitted = render_scan_block_live(
            sink,
            path,
            part,
            &found,
            st.line_no,
            st.base,
            opts,
            e,
            paint.fmt.color,
            sink_mode,
        )?;
        if opts.stats {
            st.bytes_printed += emitted;
        }
    }
    st.matched_lines += n;
    st.matches += matches;
    let stop = st.stop_line;
    if n > 0 {
        spend_budget(st, n, true, st.base + found.lines[n - 1].full_end, stop);
    }
    st.base += part.len();
    if opts.line_number || opts.json {
        st.line_no += count_byte_avx2(part, record_term(opts));
    }
    if st.stop_line > 0 && st.line_no > st.stop_line {
        st.done = true;
    }
    Ok(())
}

/// Finalizes a non-binary streamed search (context drain, JSON `end`, or summary mode output).
pub fn finish_stream_ok(
    path: &[u8],
    opts: &Options,
    e: &Engine,
    st: StreamState,
    size: usize,
    sink: &mut Vec<u8>,
    ctx: &mut Ctx,
    paint: &Paint,
    shape: Shape,
    sink_mode: SinkMode,
) -> Result<FileHit, SearchError> {
    let searched = hit_search(st, size);
    let mut matched = st.matched_lines > 0;
    let mut bp = st.bytes_printed;
    let mut elapsed_ns: usize = 0;
    let track_stats = opts.json || opts.stats;
    if !matches!(shape, Shape::Quiet) {
        if matches!(shape, Shape::Context) {
            let jb: usize = if track_stats { sink.len() } else { 0 };
            ctx.finish_with(sink, paint, e)?;
            if track_stats {
                bp += stats_visible_len(&sink[jb..sink.len()], paint.fmt.color && !opts.json);
                elapsed_ns = elapsed_since(st.start_ns);
                if opts.json && ctx.started {
                    let jpath_13 = json_path(path, opts);
                    json_end_stats(
                        sink,
                        &jpath_13[..],
                        searched,
                        ctx.matched_lines,
                        ctx.matches,
                        st.binary_offset,
                        bp,
                        elapsed_ns,
                        true,
                    );
                }
            }
        } else if opts.json {
            elapsed_ns = elapsed_since(st.start_ns);
            if st.started {
                let jpath_14 = json_path(path, opts);
                json_end_stats(
                    sink,
                    &jpath_14[..],
                    searched,
                    st.matched_lines,
                    st.matches,
                    st.binary_offset,
                    bp,
                    elapsed_ns,
                    true,
                );
            }
        } else if is_count_mode(opts)
            || matches!(opts.mode, Mode::List)
            || matches!(opts.mode, Mode::FilesWithoutMatch)
        {
            matched = emit_summary_mode(
                sink,
                path,
                opts,
                shape,
                st.matched_lines,
                st.matches,
                paint.fmt.color,
            );
            if opts.stats {
                elapsed_ns = elapsed_since(st.start_ns);
            }
        } else if opts.stats {
            elapsed_ns = elapsed_since(st.start_ns);
        }
    } else if matches!(opts.mode, Mode::FilesWithoutMatch) {
        matched = st.matched_lines == 0 && !budget_spent(opts.limit);
        if track_stats {
            elapsed_ns = elapsed_since(st.start_ns);
        }
    } else if track_stats {
        elapsed_ns = elapsed_since(st.start_ns);
    }
    if should_flush(sink_mode, sink.len()) {
        flush(sink)?;
    }
    Ok(FileHit {
        matched,
        matched_lines: st.matched_lines,
        matches: st.matches,
        searched,
        bytes_printed: bp,
        elapsed_ns,
    })
}

/// Finalizes streaming output when a NUL byte stopped the scan at `nul_abs`.
pub fn finish_stream_binary(
    path: &[u8],
    opts: &Options,
    e: &Engine,
    origin: PathOrigin,
    nul_abs: usize,
    tc: &mut Transcoder,
    st: &mut StreamState,
    carry: &mut Vec<u8>,
    sink: &mut Vec<u8>,
    ctx: &mut Ctx,
    paint: &Paint,
    shape: Shape,
    fd: &os::Fd,
    sink_mode: SinkMode,
) -> Result<FileHit, SearchError> {
    let explicit = treat_as_binary(opts, origin);
    if !explicit
        && (matches!(opts.mode, Mode::FilesWithoutMatch)
            || (matches!(opts.mode, Mode::List) && opts.invert))
    {
        carry.clear();
        return Ok(walked_binary_quit_hit(opts, *st, st.base));
    }
    // Earlier clean 64 KiB blocks were already drained by the streaming loop (or `finish_huge_nul`),
    // so `carry` holds the buffer that received the NUL. Only a walked file's complete lines inside
    // its unstripped `BOM_PEEK` read precede that buffer and still print as text; an explicit stream
    // treats the entire NUL-bearing buffer as binary and emits only the notice on a match.
    let drain_prefix = !matches!(origin, PathOrigin::Explicit)
        && reports_walked_binary_prefix(opts, nul_abs, tc.peek_len);
    if drain_prefix && nul_abs > st.base && !st.done {
        let nul_rel = nul_abs - st.base;
        let stop = nul_rel.min(tc.peek_len.saturating_sub(st.base));
        let lim: usize = if stop <= carry.len() {
            stop
        } else {
            carry.len()
        };
        let pre_cut = last_line_end(&carry[..lim], 0);
        if pre_cut > 0 {
            {
                let part = &carry[..];
                stream_part(path, opts, e, st, sink, ctx, paint, shape, &part[..pre_cut])?;
            }
            if should_flush(sink_mode, sink.len()) {
                flush(sink)?;
            }
            carry.drain(..pre_cut);
        }
        if let Some(left) = st.remaining {
            let passthru_on = opts.passthru && (matches!(opts.mode, Mode::Lines) || opts.json);
            if left == 0 && st.stop_line == 0 && (!passthru_on || budget_spent(opts.limit)) {
                st.done = true;
            }
        }
        if st.done {
            carry.clear();
            st.binary_offset = None;
            return finish_stream_ok(
                path, opts, e, *st, st.base, sink, ctx, paint, shape, sink_mode,
            );
        }
    }
    if st.matched_lines > 0 {
        if matches!(opts.mode, Mode::FilesWithoutMatch) {
            carry.clear();
            return Ok(FileHit {
                matched: false,
                matched_lines: st.matched_lines,
                matches: st.matches,
                searched: st.base,
                bytes_printed: 0,
                elapsed_ns: 0,
            });
        }
        // On a walked binary quit, count modes (and `-l`/`-q` when `--stats` disables early exit)
        // suppress summary output and clear `matched` while retaining collected `--stats` counts.
        if !explicit && walked_summary_quits(opts, shape) {
            carry.clear();
            return Ok(walked_binary_quit_hit(opts, *st, st.base));
        }
        carry.clear();
        let mut bp = st.bytes_printed;
        let mut elapsed_ns: usize = 0;
        if !matches!(shape, Shape::Quiet) {
            if matches!(shape, Shape::Context) {
                let jb: usize = if opts.json { sink.len() } else { 0 };
                ctx.finish_with(sink, paint, e)?;
                if opts.json {
                    bp += sink.len() - jb;
                    elapsed_ns = elapsed_since(st.start_ns);
                    if ctx.started {
                        let jpath_15 = json_path(path, opts);
                        json_end_stats(
                            sink,
                            &jpath_15[..],
                            st.base,
                            ctx.matched_lines,
                            ctx.matches,
                            st.binary_offset,
                            bp,
                            elapsed_ns,
                            true,
                        );
                    }
                }
            } else if opts.json {
                elapsed_ns = elapsed_since(st.start_ns);
                if st.started {
                    let jpath_16 = json_path(path, opts);
                    json_end_stats(
                        sink,
                        &jpath_16[..],
                        st.base,
                        st.matched_lines,
                        st.matches,
                        st.binary_offset,
                        bp,
                        elapsed_ns,
                        true,
                    );
                }
            } else if is_count_mode(opts) {
                push_count(
                    sink,
                    path,
                    count_value_for(opts, st.matched_lines, st.matches),
                    opts,
                    paint.fmt.color,
                );
            } else if matches!(opts.mode, Mode::List) {
                push_path(sink, path, opts, paint.fmt.color);
            }
            if !opts.json && matches!(opts.mode, Mode::Lines) {
                let nb0: usize = if opts.stats { sink.len() } else { 0 };
                let mut fmt = fmt_for(opts, paint.fmt.color);
                fmt.show_path = opts.with_filename;
                let notice = if explicit {
                    BinaryNotice::Matches
                } else {
                    BinaryNotice::StoppedAfterMatch
                };
                let shown = shown_path_bytes(path, opts.path_separator);
                push_binary_notice(sink, &shown[..], fmt, notice, nul_abs);
                if opts.stats {
                    bp += stats_visible_len(&sink[nb0..sink.len()], paint.fmt.color);
                    elapsed_ns = elapsed_since(st.start_ns);
                }
            } else if opts.stats && !opts.json {
                elapsed_ns = elapsed_since(st.start_ns);
            }
        } else if opts.json || opts.stats {
            elapsed_ns = elapsed_since(st.start_ns);
        }
        if should_flush(sink_mode, sink.len()) {
            flush(sink)?;
        }
        return Ok(FileHit {
            matched: true,
            matched_lines: st.matched_lines,
            matches: st.matches,
            searched: st.base,
            bytes_printed: bp,
            elapsed_ns,
        });
    }
    if !explicit || budget_spent(opts.limit) {
        carry.clear();
        let elapsed_ns: usize = if opts.json || opts.stats {
            elapsed_since(st.start_ns)
        } else {
            0
        };
        // Ripgrep counts the pre-NUL prefix it did search, even for a walked file it abandons here.
        return Ok(FileHit {
            matched: false,
            matched_lines: 0,
            matches: 0,
            searched: st.base,
            bytes_printed: 0,
            elapsed_ns,
        });
    }
    if !opts.quiet && matches!(opts.mode, Mode::Lines) && (opts.before > 0 || opts.passthru) {
        let lim: usize = if nul_abs <= st.base {
            0
        } else if nul_abs - st.base < carry.len() {
            nul_abs - st.base
        } else {
            carry.len()
        };
        let hit = binary_first_line_matches(
            &carry[..],
            st.base,
            BinaryFirstLine::Buffered { nul_lim: lim },
            opts,
            e,
        )?;
        let searched = st.base + lim;
        carry.clear();
        let out_hit = if hit {
            emit_explicit_binary_hit(path, opts, paint.fmt.color, shape, nul_abs, searched, sink)
        } else {
            emit_explicit_binary_miss(path, opts, paint.fmt.color, shape, searched, sink)
        };
        if should_flush(sink_mode, sink.len()) {
            flush(sink)?;
        }
        return Ok(out_hit);
    }
    let res = fd_has_match_tc(opts, e, fd, tc, carry)?;
    let hit = if res.0 {
        emit_explicit_binary_hit(path, opts, paint.fmt.color, shape, nul_abs, nul_abs, sink)
    } else {
        emit_explicit_binary_miss(path, opts, paint.fmt.color, shape, nul_abs, sink)
    };
    if should_flush(sink_mode, sink.len()) {
        flush(sink)?;
    }
    Ok(hit)
}

/// Drains complete 64 KiB (`READ_BLOCK`) blocks strictly preceding the 64 KiB block holding
/// `nul_abs` before stopping on binary NUL, matching `rg 15.2.0`'s 64 KiB streaming cutoff.
pub fn finish_huge_nul(
    path: &[u8],
    opts: &Options,
    e: &Engine,
    origin: PathOrigin,
    nul_abs: usize,
    from_in: usize,
    st: &mut StreamState,
    carry: &mut Vec<u8>,
    sink: &mut Vec<u8>,
    ctx: &mut Ctx,
    paint: &Paint,
    shape: Shape,
    fd: &os::Fd,
    size: usize,
    sink_mode: SinkMode,
) -> Result<FileHit, SearchError> {
    let mut from = from_in;
    let clean_abs = (nul_abs / READ_BLOCK) * READ_BLOCK;
    let mut blk_abs = ((st.base / READ_BLOCK) + 1) * READ_BLOCK;
    while !st.done && blk_abs <= clean_abs {
        let blk_end = blk_abs - st.base;
        let bcut = last_line_end(&carry[..blk_end], from);
        if bcut > 0 {
            {
                let part = &carry[..];
                stream_part(path, opts, e, st, sink, ctx, paint, shape, &part[..bcut])?;
            }
            if should_flush(sink_mode, sink.len()) {
                flush(sink)?;
            }
            carry.drain(..bcut);
        }
        from = blk_abs - st.base;
        blk_abs += READ_BLOCK;
    }
    if let Some(left) = st.remaining
        && left == 0
        && st.stop_line == 0
    {
        st.done = true;
    }
    if st.done {
        return finish_stream_ok(path, opts, e, *st, size, sink, ctx, paint, shape, sink_mode);
    }
    st.binary_offset = Some(nul_abs);
    let mut tc = Transcoder::passthrough();
    finish_stream_binary(
        path, opts, e, origin, nul_abs, &mut tc, st, carry, sink, ctx, paint, shape, fd, sink_mode,
    )
}

/// Searches a file over `HUGE`, reading `CHUNK` at a time or fanning out across parallel `pread`
/// workers when `-j > 1`. Always closes `fd` on return or failure.
pub fn search_huge(
    path: &[u8],
    opts: &Options,
    e: &Engine,
    fd: os::Fd,
    size: usize,
    origin: PathOrigin,
    carry: &mut Vec<u8>,
    sink: &mut Vec<u8>,
    ctx: &mut Ctx,
    paint: &Paint,
    shape: Shape,
    sink_mode: SinkMode,
) -> Result<FileHit, SearchError> {
    let raw_fd = os::into_raw(fd);
    let owned_fd = os::from_raw(raw_fd);

    let step: usize = if size == 0 { READ_BLOCK } else { CHUNK };
    huge_search_step(
        path, opts, e, carry, sink, ctx, paint, shape, &owned_fd, raw_fd, size, origin, step,
        sink_mode,
    )
}

/// Maximum regular-file size (64 MiB) eligible for the zero-copy `read_map` single-huge-line path.
pub const MMAP_LONGLINE_MAX: usize = 67108864;

/// Direct zero-copy human line streaming for a mapped buffer containing huge (`>= OUT_CHUNK`)
/// lines: emits prefixes through `sink` and writes long lines straight from `data` to fd 1.
pub fn stream_human_mapped(
    path: &[u8],
    opts: &Options,
    e: &Engine,
    data: &[u8],
    limit: Option<usize>,
    sink: &mut Vec<u8>,
) -> Result<FileHit, os::Errno> {
    let found = scan_block(data, opts, e, limit, false)?;
    let n = found.lines.len();
    let fmt = fmt_for(opts, false);
    for i in 0..n {
        let lm = &found.lines[i];
        let mut line = &data[lm.start..lm.full_end];
        if fmt.trim {
            let body_end: usize = if !line.is_empty() && line[line.len() - 1] == NL {
                line.len() - 1
            } else {
                line.len()
            };
            let mut start: usize = 0;
            while start < body_end && is_trim_ws(line[start]) {
                start += 1;
            }
            line = &line[start..];
        }
        let fsep = field_sep_bytes(opts);
        if line.len() >= OUT_CHUNK {
            if fmt.show_path {
                sink.extend_from_slice(path);
                sink.extend_from_slice(fsep);
            }
            if fmt.show_line {
                push_u64(sink, lm.number);
                sink.extend_from_slice(fsep);
            }
            flush(sink)?;
            os::write_raw_all(1, line)?;
            if line[line.len() - 1] != NL {
                sink.push(NL);
            }
        } else {
            emit_human_line(
                sink,
                path,
                fsep,
                fmt.show_path,
                fmt.show_line,
                lm.number,
                line,
                fmt.trim,
            );
            if sink.len() >= OUT_CHUNK {
                flush(sink)?;
            }
        }
    }
    let budget_hit = n > 0 && reached_limit(n, limit);
    let searched: usize = if budget_hit {
        found.lines[n - 1].full_end
    } else {
        data.len()
    };
    Ok(FileHit {
        matched: n > 0,
        matched_lines: n,
        matches: 0,
        searched,
        bytes_printed: 0,
        elapsed_ns: 0,
    })
}

/// Whether `e` is a literal/alternation whose needles contain no NUL byte (so NULs in an explicit
/// file cannot create or destroy boolean match existence under `-l`/`-q`/`--files-without-match`).
pub fn engine_literal_no_nul(e: &Engine) -> bool {
    match e {
        Engine::Literal { needle, .. } => {
            !needle.is_empty() && find_nul_range(&needle[..], 0, needle.len()) == needle.len()
        }
        Engine::Literals {
            plan, has_empty, ..
        } => {
            !*has_empty
                && ('scan: {
                    for i in 0..plan.needles.len() {
                        let n = &plan.needles[i][..];
                        if n.is_empty() || find_nul_range(n, 0, n.len()) < n.len() {
                            break 'scan false;
                        }
                    }
                    true
                })
        }
        Engine::Regex { .. } | Engine::Pcre { .. } => false,
    }
}

/// Opens a read-only `std.ReadMap` for `path`.
pub fn open_read_map(path: &[u8]) -> Result<ReadMap, os::Errno> {
    let fd = open_read_bytes(path)?;

    os::mmap_ro_fd(fd.borrow(), os::regular_file_size(&fd))
}
