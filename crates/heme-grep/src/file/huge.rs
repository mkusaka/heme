//! Zero-copy ReadMap scans for huge files and the serial/parallel huge-file loops.
use crate::*;

/// Which eager NUL scan a huge explicit search may skip. A literal without NUL cannot change a
/// `-l`/`-q`/`--files-without-match` verdict; explicit `-c` keeps NUL as raw content (`binary_scans_full`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NulSkip {
    Scan,
    Verdict,
    Count,
}

pub fn huge_nul_skip(opts: &Options, origin: PathOrigin, e: &Engine) -> NulSkip {
    if opts.json || opts.stats {
        return NulSkip::Scan;
    }
    let literal = matches!(origin, PathOrigin::Explicit) && !opts.invert;
    if !opts.passthru
        && (opts.quiet
            || matches!(opts.mode, Mode::List)
            || matches!(opts.mode, Mode::FilesWithoutMatch))
        && (opts.text || (literal && engine_literal_no_nul(e)))
    {
        return NulSkip::Verdict;
    }
    if matches!(opts.mode, Mode::Count)
        && !opts.only_matching
        && !opts.passthru
        && (opts.text || matches!(origin, PathOrigin::Explicit))
    {
        return NulSkip::Count;
    }
    NulSkip::Scan
}

/// Zero-copy `std.ReadMap` (`std.os.mmap_ro`) path for regular files whose first line exceeds `READ_BLOCK`
/// (64 KiB): eliminates `read()` copying, `carry` `mremap` chains, and `sink` double-copying on
/// huge single-line files while falling back to exact 64 KiB streaming if any NUL byte appears.
pub fn try_search_huge_mapped(
    path: &[u8],
    opts: &Options,
    e: &Engine,
    _raw_fd: i32,
    size: usize,
    checked: usize,
    sink: &mut Vec<u8>,
    ctx: &mut Ctx,
    paint: &Paint,
    shape: Shape,
    sink_mode: SinkMode,
) -> Result<Option<FileHit>, SearchError> {
    let map_opt: Option<ReadMap> =
        (|| -> Result<Option<ReadMap>, os::Errno> { Ok(Some(open_read_map(path)?)) })()
            .unwrap_or(None);
    let map = match map_opt {
        Some(m) => m,
        None => {
            return Ok(None);
        }
    };

    let data = map.view_of();
    if data.len() != size {
        return Ok(None);
    }
    if !opts.text && checked < data.len() && find_nul_range(data, checked, data.len()) < data.len()
    {
        return Ok(None);
    }
    let limit: Option<usize> = file_limit(opts);
    let color = paint.fmt.color;
    if is_count_only(opts) {
        let lines = count_block(data, opts, e, limit)?;
        let matched = emit_summary_mode(sink, path, opts, shape, lines, 0, paint.fmt.color);
        if should_flush(sink_mode, sink.len()) {
            flush(sink)?;
        }
        return Ok(Some(FileHit {
            matched,
            matched_lines: lines,
            matches: 0,
            searched: data.len(),
            bytes_printed: 0,
            elapsed_ns: 0,
        }));
    }
    if matches!(sink_mode, SinkMode::Flush) && is_plain_human_layout(opts, color, shape) {
        let hit = stream_human_mapped(path, opts, e, data, limit, sink)?;
        if should_flush(sink_mode, sink.len()) {
            flush(sink)?;
        }
        return Ok(Some(hit));
    }
    if matches!(sink_mode, SinkMode::Flush)
        && opts.json
        && !matches!(shape, Shape::Quiet)
        && !matches!(shape, Shape::Context)
    {
        let start_ns = perf::now_ns();
        let found = scan_block(data, opts, e, limit, true)?;
        let lines = found.lines.len();
        let matches = submatch_total_for(&found, true);
        let budget_hit = lines > 0 && reached_limit(lines, limit);
        let searched: usize = if budget_hit {
            found.lines[lines - 1].full_end
        } else {
            data.len()
        };
        let mut bp: usize = 0;
        if lines > 0 {
            let jb = sink.len();
            let jpath_1 = json_path(path, opts);
            json_begin(sink, &jpath_1[..]);
            bp += sink.len() - jb;
            for i in 0..lines {
                let lm = &found.lines[i];
                let subs = &found.lines[i].matches[..];
                let jpath_2 = json_path(path, opts);
                bp += stream_json_line_record(
                    sink,
                    &jpath_2[..],
                    opts.line_number,
                    lm.number,
                    lm.start,
                    &data[lm.start..lm.full_end],
                    subs,
                    opts.replace.as_deref(),
                    e,
                )?;
            }
            let elapsed_ns = elapsed_since(start_ns);
            let jpath_3 = json_path(path, opts);
            json_end_stats(
                sink,
                &jpath_3[..],
                searched,
                lines,
                matches,
                None,
                bp,
                elapsed_ns,
                true,
            );
            if should_flush(sink_mode, sink.len()) {
                flush(sink)?;
            }
            return Ok(Some(FileHit {
                matched: true,
                matched_lines: lines,
                matches,
                searched,
                bytes_printed: bp,
                elapsed_ns,
            }));
        }
        let elapsed_ns = elapsed_since(start_ns);
        return Ok(Some(FileHit {
            matched: false,
            matched_lines: 0,
            matches: 0,
            searched,
            bytes_printed: 0,
            elapsed_ns,
        }));
    }
    let hit = search_slice_live(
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
        sink_mode,
    )?;
    if should_flush(sink_mode, sink.len()) {
        flush(sink)?;
    }
    Ok(Some(hit))
}

/// Maximum regular-file size (128 MiB) mapped read-only for one serial walked `-a` file on Linux
/// when `--no-mmap` was not passed. Each mapping closes before the next file opens, keeping peak
/// file-backed RSS bounded to at most one mapped file.
pub const WALK_MMAP_MAX: usize = 134_217_728;

/// Zero-copy `std.os.mmap_ro_fd` line-chunked scanner for serial explicit regular files
/// (`>= HUGE`) under `MmapMode.Always`. Walks `CHUNK` whole-line slices so NUL, match, and
/// line-number passes stay L2-resident; delegates to `search_mapped_rest` on any late NUL past
/// `checked` so `rg`'s mapped-file binary semantics hold identically. Mapping failures (such as
/// `ENOMEM` or sizes past `i64::MAX`) return `.None` to fall back to streaming, matching
/// `finish_late_nul` and `search_multiline_fd`.
pub fn try_search_huge_mapped_lines(
    path: &[u8],
    opts: &Options,
    e: &Engine,
    fd: &os::Fd,
    size: usize,
    origin: PathOrigin,
    carry: &mut Vec<u8>,
    sink: &mut Vec<u8>,
    ctx: &mut Ctx,
    paint: &Paint,
    shape: Shape,
    sink_mode: SinkMode,
) -> Result<Option<FileHit>, SearchError> {
    if size < HUGE
        || opts.binary
        || opts.multiline
        || opts.null_data
        || opts.json
        || opts.stats
        || matches!(sink_mode, SinkMode::LineFlush)
    {
        return Ok(None);
    }
    if !matches!(opts.mmap, MmapMode::Always) || !matches!(origin, PathOrigin::Explicit) {
        return Ok(None);
    }
    if !(matches!(opts.encoding, Encoding::Auto) || matches!(opts.encoding, Encoding::None)) {
        return Ok(None);
    }
    search_mapped_lines_inner(
        path, opts, e, fd, size, origin, carry, sink, ctx, paint, shape, sink_mode,
    )
}

/// Zero-copy `std.os.mmap_ro_fd` scanner for one serial walked regular file (`HUGE..=WALK_MMAP_MAX`)
/// on Linux under `-a` (`opts.text`) when `--no-mmap` was not passed (`opts.walk_mmap`). Falls back
/// cleanly to streaming on non-regular descriptors, shrunk files, or unsupported modes.
pub fn try_search_walked_mapped(
    path: &[u8],
    opts: &Options,
    e: &Engine,
    fd: &os::Fd,
    size: usize,
    carry: &mut Vec<u8>,
    sink: &mut Vec<u8>,
    ctx: &mut Ctx,
    paint: &Paint,
    shape: Shape,
    sink_mode: SinkMode,
) -> Result<Option<FileHit>, SearchError> {
    if !os::linux() || !opts.walk_mmap || !opts.text {
        return Ok(None);
    }
    if !(HUGE..=WALK_MMAP_MAX).contains(&size)
        || opts.binary
        || opts.multiline
        || opts.null_data
        || opts.json
        || opts.stats
        || matches!(sink_mode, SinkMode::LineFlush)
    {
        return Ok(None);
    }
    if opts.fragments.is_some() {
        return Ok(None);
    }
    if !(matches!(opts.encoding, Encoding::Auto) || matches!(opts.encoding, Encoding::None)) {
        return Ok(None);
    }
    search_mapped_lines_inner(
        path,
        opts,
        e,
        fd,
        size,
        PathOrigin::Walked,
        carry,
        sink,
        ctx,
        paint,
        shape,
        sink_mode,
    )
}

#[inline]
pub fn align_up_read_block(pos: usize, size: usize) -> usize {
    if pos >= size {
        return size;
    }
    let r = pos.div_ceil(READ_BLOCK) * READ_BLOCK;
    if r < size { r } else { size }
}

/// Zero-copy `std.os.mmap_ro_fd` scanner for a walked BOM-less regular file (`HUGE..=WALK_MMAP_MAX`)
/// on Linux when `--no-mmap` is unset, including non-`-a` runs via `READ_BLOCK`-aligned NUL checks.
pub fn try_search_walked_huge_mapped(
    path: &[u8],
    opts: &Options,
    e: &Engine,
    fd: &os::Fd,
    size: usize,
    carry: &mut Vec<u8>,
    sink: &mut Vec<u8>,
    ctx: &mut Ctx,
    paint: &Paint,
    shape: Shape,
    sink_mode: SinkMode,
) -> Result<Option<FileHit>, SearchError> {
    if opts.text {
        return try_search_walked_mapped(
            path, opts, e, fd, size, carry, sink, ctx, paint, shape, sink_mode,
        );
    }
    search_mapped_lines_core(
        path,
        opts,
        e,
        fd,
        size,
        PathOrigin::Walked,
        true,
        carry,
        sink,
        ctx,
        paint,
        shape,
        sink_mode,
    )
}

/// Shared map-and-scan body for `try_search_huge_mapped_lines` and `try_search_walked_mapped`.
pub fn search_mapped_lines_inner(
    path: &[u8],
    opts: &Options,
    e: &Engine,
    fd: &os::Fd,
    size: usize,
    origin: PathOrigin,
    carry: &mut Vec<u8>,
    sink: &mut Vec<u8>,
    ctx: &mut Ctx,
    paint: &Paint,
    shape: Shape,
    sink_mode: SinkMode,
) -> Result<Option<FileHit>, SearchError> {
    search_mapped_lines_core(
        path, opts, e, fd, size, origin, false, carry, sink, ctx, paint, shape, sink_mode,
    )
}

pub fn search_mapped_lines_core(
    path: &[u8],
    opts: &Options,
    e: &Engine,
    fd: &os::Fd,
    size: usize,
    origin: PathOrigin,
    check_walked_nul: bool,
    carry: &mut Vec<u8>,
    sink: &mut Vec<u8>,
    ctx: &mut Ctx,
    paint: &Paint,
    shape: Shape,
    sink_mode: SinkMode,
) -> Result<Option<FileHit>, SearchError> {
    if size < HUGE
        || opts.binary
        || opts.multiline
        || opts.null_data
        || opts.json
        || opts.stats
        || matches!(sink_mode, SinkMode::LineFlush)
    {
        return Ok(None);
    }
    if !(matches!(opts.encoding, Encoding::Auto) || matches!(opts.encoding, Encoding::None)) {
        return Ok(None);
    }
    if matches!(origin, PathOrigin::Walked)
        && (!os::linux()
            || !opts.walk_mmap
            || (!opts.text && !check_walked_nul)
            || size > WALK_MMAP_MAX
            || opts.fragments.is_some())
    {
        return Ok(None);
    }
    if matches!(origin, PathOrigin::Explicit) && !matches!(opts.mmap, MmapMode::Always) {
        return Ok(None);
    }
    let nul_skip = huge_nul_skip(opts, origin, e);
    let skip_nul = opts.text || !matches!(nul_skip, NulSkip::Scan);
    let walked_nul = check_walked_nul && !skip_nul;
    let direct_count = is_count_only(opts);
    let direct_human = !direct_count
        && (is_direct_human(opts, paint.fmt.color, shape)
            || is_direct_only_match(opts, paint.fmt.color, shape, e));
    if !(direct_count && (skip_nul || walked_nul))
        && !(direct_human && (!opts.only_matching || matches!(origin, PathOrigin::Explicit)))
    {
        return Ok(None);
    }
    let map_opt: Option<ReadMap> = (|| -> Result<Option<ReadMap>, os::Errno> {
        Ok(Some(os::mmap_ro_fd(fd.borrow(), size)?))
    })()
    .unwrap_or(None);
    let map = match map_opt {
        Some(m) => m,
        None => {
            return Ok(None);
        }
    };

    let data = map.view_of();
    if data.len() != size {
        return Ok(None);
    }
    let mut checked = carry.len();
    if walked_nul {
        if checked > size {
            return Ok(None);
        }
        let head_lim: usize = if checked < READ_BLOCK {
            READ_BLOCK
        } else {
            align_up_read_block(checked, size)
        };
        if head_lim > checked {
            if find_nul_range(data, checked, head_lim) < head_lim {
                return Ok(None);
            }
            checked = head_lim;
        }
    }
    let mut st = StreamState {
        base: 0,
        line_no: 1,
        remaining: file_limit(opts),
        matched_lines: 0,
        matches: 0,
        started: false,
        stopped: None,
        stop_line: 0,
        done: false,
        binary_offset: None,
        bytes_printed: 0,
        start_ns: 0,
        last_match_end: 0,
        keep_summary_after: false,
    };
    if direct_count {
        if !walked_nul {
            let n = count_part(data, opts, e, st.remaining)?;
            st.matched_lines = n;
            spend_budget(&mut st, n, false, 0, 0);
            st.base = size;
        } else {
            while st.base < size && !st.done {
                if let Some(left) = st.remaining
                    && left == 0
                {
                    st.done = true;
                    break;
                }
                let lo = st.base;
                let hi = lines_end(data, lo, CHUNK);
                if hi <= lo {
                    break;
                }
                let nul_hi = align_up_read_block(hi, size);
                if nul_hi > checked {
                    if find_nul_range(data, checked, nul_hi) < nul_hi {
                        return Ok(None);
                    }
                    checked = nul_hi;
                }
                let n = count_part(&data[lo..hi], opts, e, st.remaining)?;
                st.matched_lines += n;
                spend_budget(&mut st, n, false, 0, 0);
                st.base = hi;
            }
        }
    } else {
        let mut direct_path = display_path(path, opts.with_filename);
        let passthru_on = opts.passthru && matches!(opts.mode, Mode::Lines);
        let sink_mark_file = sink.len();
        if !skip_nul && !walked_nul {
            let head_lim: usize = if READ_BLOCK < size { READ_BLOCK } else { size };
            if checked < head_lim && find_nul_range(data, checked, head_lim) < head_lim {
                return Ok(Some(search_mapped_rest(
                    path, opts, e, data, &mut st, carry, sink, ctx, paint, shape, fd, sink_mode,
                    origin,
                )?));
            }
            if head_lim > checked {
                checked = head_lim;
            }
        }
        let mut counted_abs: usize = 0;
        while st.base < size && !st.done {
            if let Some(left) = st.remaining
                && left == 0
                && st.stop_line == 0
                && (!passthru_on || budget_spent(opts.limit))
            {
                st.done = true;
                break;
            }
            let lo = st.base;
            let hi = lines_end(data, lo, CHUNK);
            if hi <= lo {
                break;
            }
            if walked_nul {
                let nul_hi = align_up_read_block(hi, size);
                if nul_hi > checked {
                    if find_nul_range(data, checked, nul_hi) < nul_hi {
                        sink.truncate(sink_mark_file);
                        return Ok(None);
                    }
                    checked = nul_hi;
                }
            }
            let seg = &data[lo..hi];
            let sink_mark = sink.len();
            let need_reline = opts.line_number && counted_abs < lo;
            let scan_res = match (|| -> Result<Result<HumanHit, i32>, os::Errno> {
                Ok(Ok(scan_human_block_reuse(
                    seg,
                    &mut direct_path,
                    st.line_no,
                    opts,
                    e,
                    st.remaining,
                    sink,
                )?))
            })() {
                Ok(v) => v,
                Err(os::Errno { code }) => Err(code),
            };
            let mut scan_err: Option<i32> = None;
            let mut hh = match scan_res {
                Ok(h) => h,
                Err(code) => {
                    scan_err = Some(code);
                    HumanHit {
                        matched_lines: 0,
                        last_full_end: 0,
                        counted_at: 0,
                        number: st.line_no,
                        matches: 0,
                    }
                }
            };
            // Catch up NUL/line state on scan error too (e.g. PCRE2 match limit) before returning partial sink bytes.
            if scan_err.is_some() || hh.matched_lines > 0 {
                if !skip_nul && !walked_nul && hi > checked {
                    let chk_lo: usize = if lo > checked { lo } else { checked };
                    if find_nul_range(data, chk_lo, hi) < hi {
                        sink.truncate(sink_mark);
                        if need_reline {
                            st.line_no += count_byte_avx2(&data[counted_abs..lo], NL);
                        }
                        return Ok(Some(search_mapped_rest(
                            path, opts, e, data, &mut st, carry, sink, ctx, paint, shape, fd,
                            sink_mode, origin,
                        )?));
                    }
                }
                if need_reline && (scan_err.is_none() || sink.len() > sink_mark) {
                    sink.truncate(sink_mark);
                    st.line_no += count_byte_avx2(&data[counted_abs..lo], NL);
                    counted_abs = lo;
                    hh = scan_human_block_reuse(
                        seg,
                        &mut direct_path,
                        st.line_no,
                        opts,
                        e,
                        st.remaining,
                        sink,
                    )?;
                }
                if let Some(code) = scan_err {
                    return Err(os::Errno { code }.into());
                }
            }
            let n = hh.matched_lines;
            st.matched_lines += n;
            st.matches += hh.matches;
            spend_budget(&mut st, n, true, lo + hh.last_full_end, 0);
            st.base = hi;
            if opts.line_number && !st.done && n > 0 && hh.counted_at <= seg.len() {
                st.line_no = hh.number + count_byte_avx2(&seg[hh.counted_at..], NL);
                counted_abs = hi;
            }
            if should_flush(sink_mode, sink.len()) {
                if walked_nul && checked < size {
                    if find_nul_range(data, checked, size) < size {
                        sink.truncate(sink_mark_file);
                        return Ok(None);
                    }
                    checked = size;
                }
                flush(sink)?;
            }
        }
    }
    carry.clear();
    let hit = finish_stream_ok(path, opts, e, st, size, sink, ctx, paint, shape, sink_mode)?;
    if should_flush(sink_mode, sink.len()) {
        flush(sink)?;
    }
    Ok(Some(hit))
}

/// Sniffs `carry` for a BOM or configured encoding when `size == 0` (decoding any prefix into a
/// fresh buffer) and streams `fd` through `search_multiline_fd`.
pub fn search_multiline_raw_carry(
    path: &[u8],
    opts: &Options,
    e: &Engine,
    carry: &mut Vec<u8>,
    sink: &mut Vec<u8>,
    ctx: &mut Ctx,
    paint: &Paint,
    shape: Shape,
    fd: &os::Fd,
    size: usize,
    origin: PathOrigin,
    sink_mode: SinkMode,
) -> Result<FileHit, SearchError> {
    if size == 0 && !carry.is_empty() && !matches!(opts.encoding, Encoding::None) {
        let (mut tc0, bskip) = Transcoder::sniff(opts.encoding, &carry[..]);
        if tc0.needs_decode() {
            let mut decoded = Vec::with_capacity(READ_BLOCK);
            let rv = &carry[..];
            if rv.len() > bskip {
                tc0.decode_chunk(&rv[bskip..], false, &mut decoded);
            }
            carry.clear();
            return search_multiline_fd(
                path,
                opts,
                e,
                tc0,
                fd,
                origin,
                &mut decoded,
                sink,
                ctx,
                paint,
                shape,
                sink_mode,
            );
        }
    }
    search_multiline_fd(
        path,
        opts,
        e,
        Transcoder::passthrough(),
        fd,
        origin,
        carry,
        sink,
        ctx,
        paint,
        shape,
        sink_mode,
    )
}

/// Dispatches huge files (`>= PAR_HUGE_MIN = 2 MiB`) to the zero-copy single-huge-line `read_map`
/// path when line 1 has no newline in the first 64 KiB, to `huge_search_par` across all `workers`
/// when `workers > 1` without context/`-m`, to chunked `std.ReadMap` scanning on explicit files
/// under `MmapMode.Always`, or to serial `CHUNK` streaming otherwise.
pub fn huge_search_step(
    path: &[u8],
    opts: &Options,
    e: &Engine,
    carry: &mut Vec<u8>,
    sink: &mut Vec<u8>,
    ctx: &mut Ctx,
    paint: &Paint,
    shape: Shape,
    fd: &os::Fd,
    raw_fd: i32,
    size: usize,
    origin: PathOrigin,
    read_step: usize,
    sink_mode: SinkMode,
) -> Result<FileHit, SearchError> {
    if opts.multiline {
        return search_multiline_raw_carry(
            path, opts, e, carry, sink, ctx, paint, shape, fd, size, origin, sink_mode,
        );
    }
    let huge_line = carry.len() >= READ_BLOCK && last_line_end(&carry[..], 0) == 0;
    if (HUGE..=MMAP_LONGLINE_MAX).contains(&size)
        && huge_line
        && !matches!(sink_mode, SinkMode::LineFlush)
        && !opts.null_data
    {
        let checked = carry.len();
        if let Some(hit) = try_search_huge_mapped(
            path, opts, e, raw_fd, size, checked, sink, ctx, paint, shape, sink_mode,
        )? {
            carry.clear();
            return Ok(hit);
        }
    }
    let workers = single_file_workers(opts, par_threads(opts.threads), size, e);
    let ctx_ok = !matches!(shape, Shape::Context) || (opts.before <= 64 && opts.after <= 64);
    if workers > 1
        && !opts.passthru
        && !(huge_line && (opts.json || opts.vimgrep))
        && size >= PAR_HUGE_MIN
        && ctx_ok
        && !matches!(sink_mode, SinkMode::LineFlush)
        && opts.limit.is_none()
    {
        return huge_search_par(
            path, opts, e, workers, origin, carry, sink, ctx, paint, shape, fd, raw_fd, size,
            sink_mode,
        );
    }
    if let Some(hit) = try_search_huge_mapped_lines(
        path, opts, e, fd, size, origin, carry, sink, ctx, paint, shape, sink_mode,
    )? {
        return Ok(hit);
    }
    huge_search_serial(
        path, opts, e, carry, sink, ctx, paint, shape, fd, size, origin, read_step, sink_mode,
    )
}

/// Serial streaming loop behind `search_stdin`, `stream_file_64k`, `-j 1` huge files, and worker `search_file_at`.
/// Uses zero-memset `carry.read_from_fd` for `read_step > READ_BLOCK` (`CHUNK`) in a warm L2 buffer.
pub fn huge_search_serial(
    path: &[u8],
    opts: &Options,
    e: &Engine,
    carry: &mut Vec<u8>,
    sink: &mut Vec<u8>,
    ctx: &mut Ctx,
    paint: &Paint,
    shape: Shape,
    fd: &os::Fd,
    size: usize,
    origin: PathOrigin,
    read_step: usize,
    sink_mode: SinkMode,
) -> Result<FileHit, SearchError> {
    let mut acc = FragmentAccum::default();
    let (hit, _) = huge_search_serial_core(
        path, opts, e, carry, sink, ctx, paint, shape, fd, size, origin, read_step, sink_mode,
        &mut acc,
    )?;
    Ok(hit)
}

/// Streams a huge file and, when `key` is `Some` and `acc.active` is true, accumulates required
/// fragment trigrams across every line-bounded chunk and commits the row on clean EOF.
pub fn huge_search_serial_learn(
    path: &[u8],
    opts: &Options,
    e: &Engine,
    carry: &mut Vec<u8>,
    sink: &mut Vec<u8>,
    ctx: &mut Ctx,
    paint: &Paint,
    shape: Shape,
    fd: &os::Fd,
    size: usize,
    origin: PathOrigin,
    read_step: usize,
    sink_mode: SinkMode,
    acc: &mut FragmentAccum,
    key: Option<FragmentKey>,
    log: &mut FragmentLog,
) -> Result<FileHit, SearchError> {
    let (hit, clean_eof) = huge_search_serial_core(
        path, opts, e, carry, sink, ctx, paint, shape, fd, size, origin, read_step, sink_mode, acc,
    )?;
    if clean_eof
        && acc.active
        && let Some(k) = key
    {
        acc.commit(log, k);
    }
    Ok(hit)
}

pub fn huge_search_serial_core(
    path: &[u8],
    opts: &Options,
    e: &Engine,
    carry: &mut Vec<u8>,
    sink: &mut Vec<u8>,
    ctx: &mut Ctx,
    paint: &Paint,
    shape: Shape,
    fd: &os::Fd,
    size: usize,
    origin: PathOrigin,
    read_step: usize,
    sink_mode: SinkMode,
    acc: &mut FragmentAccum,
) -> Result<(FileHit, bool), SearchError> {
    if opts.multiline {
        return Ok((
            search_multiline_raw_carry(
                path, opts, e, carry, sink, ctx, paint, shape, fd, size, origin, sink_mode,
            )?,
            false,
        ));
    }
    let limit: Option<usize> = file_limit(opts);
    let start_ns: usize = if opts.json || opts.stats {
        perf::now_ns()
    } else {
        0
    };
    let init_st = StreamState {
        base: 0,
        line_no: 1,
        remaining: limit,
        matched_lines: 0,
        matches: 0,
        started: false,
        stopped: None,
        stop_line: 0,
        done: false,
        binary_offset: None,
        bytes_printed: 0,
        start_ns,
        last_match_end: 0,
        keep_summary_after: false,
    };
    huge_search_serial_from_core(
        path,
        opts,
        e,
        init_st,
        carry,
        sink,
        ctx,
        paint,
        shape,
        fd,
        size,
        origin,
        read_step,
        sink_mode,
        size == 0,
        acc,
    )
}

/// Streams a BOM-prefixed or `-E`-transcoded file (`carry` holds any already-decoded prefix, and
/// `tc` carries the live streaming decoder state).
pub fn search_huge_bom(
    path: &[u8],
    opts: &Options,
    e: &Engine,
    tc: Transcoder,
    fd: &os::Fd,
    size: usize,
    origin: PathOrigin,
    carry: &mut Vec<u8>,
    sink: &mut Vec<u8>,
    ctx: &mut Ctx,
    paint: &Paint,
    shape: Shape,
    sink_mode: SinkMode,
) -> Result<FileHit, SearchError> {
    if opts.multiline {
        return search_multiline_fd(
            path, opts, e, tc, fd, origin, carry, sink, ctx, paint, shape, sink_mode,
        );
    }
    let start_ns: usize = if opts.json || opts.stats {
        perf::now_ns()
    } else {
        0
    };
    let init_st = StreamState {
        base: 0,
        line_no: 1,
        remaining: file_limit(opts),
        matched_lines: 0,
        matches: 0,
        started: false,
        stopped: None,
        stop_line: 0,
        done: false,
        binary_offset: None,
        bytes_printed: 0,
        start_ns,
        last_match_end: 0,
        keep_summary_after: false,
    };
    if !tc.needs_decode() {
        let step: usize = if size == 0 { READ_BLOCK } else { CHUNK };
        return huge_search_serial_from(
            path, opts, e, init_st, carry, sink, ctx, paint, shape, fd, size, origin, step,
            sink_mode,
        );
    }
    // Text and full binary-scanning modes read in `CHUNK` steps; every other transcoded stream
    // keeps the 8 KiB step so a late NUL preserves its chunk cutoff.
    let step_tc: usize = if opts.text || (treat_as_binary(opts, origin) && binary_scans_full(opts))
    {
        CHUNK
    } else {
        HEAD_MAX
    };
    huge_search_transcoded_from(
        path, opts, e, init_st, tc, carry, sink, ctx, paint, shape, fd, origin, step_tc, sink_mode,
    )
}

/// Unified streaming transcoded search loop (`Utf8Strict`, `Utf16Le`/`Utf16Be`, `Latin1`/`Windows1252`).
pub fn huge_search_transcoded_from(
    path: &[u8],
    opts: &Options,
    e: &Engine,
    init_st: StreamState,
    init_tc: Transcoder,
    carry: &mut Vec<u8>,
    sink: &mut Vec<u8>,
    ctx: &mut Ctx,
    paint: &Paint,
    shape: Shape,
    fd: &os::Fd,
    origin: PathOrigin,
    read_step: usize,
    sink_mode: SinkMode,
) -> Result<FileHit, SearchError> {
    let mut st = init_st;
    let mut tc = init_tc;
    let term = record_term(opts);
    let mut raw = Vec::with_capacity(read_step);
    let mut from: usize = 0;
    if let Some(left) = st.remaining {
        let passthru_on = opts.passthru && (matches!(opts.mode, Mode::Lines) || opts.json);
        if left == 0 && st.stop_line == 0 && (!passthru_on || budget_spent(opts.limit)) {
            st.done = true;
        }
    }
    if st.done {
        carry.clear();
        return finish_stream_ok(
            path, opts, e, st, st.base, sink, ctx, paint, shape, sink_mode,
        );
    }
    if !carry.is_empty() && !opts.text {
        let nul_rel0 = find_nul_range(&carry[..], 0, carry.len());
        if nul_rel0 < carry.len() {
            let nul_abs = st.base + nul_rel0;
            if treat_as_binary(opts, origin) && binary_scans_full(opts) {
                if st.binary_offset.is_none() {
                    st.binary_offset = Some(nul_abs);
                }
                replace_nul_with_nl(carry, 0);
            } else {
                st.binary_offset = Some(nul_abs);
                return finish_stream_binary(
                    path, opts, e, origin, nul_abs, &mut tc, &mut st, carry, sink, ctx, paint,
                    shape, fd, sink_mode,
                );
            }
        }
    }
    loop {
        if let Some(left) = st.remaining {
            let passthru_on = opts.passthru && (matches!(opts.mode, Mode::Lines) || opts.json);
            if left == 0 && st.stop_line == 0 && (!passthru_on || budget_spent(opts.limit)) {
                st.done = true;
            }
        }
        if st.done {
            break;
        }
        let cut = last_term_end(&carry[..], from, term);
        if cut > 0 {
            {
                let part = &carry[..];
                stream_part_live(
                    path,
                    opts,
                    e,
                    &mut st,
                    sink,
                    ctx,
                    paint,
                    shape,
                    &part[..cut],
                    sink_mode,
                )?;
            }
            if should_flush(sink_mode, sink.len()) {
                flush(sink)?;
            }
            carry.drain(..cut);
        }
        from = carry.len();
        if st.done {
            break;
        }
        let prev = carry.len();
        raw.clear();
        let got = os::read_from_fd(&mut raw, fd, read_step)?;
        let eof = got == 0;
        tc.decode_chunk(&raw[..], eof, carry);
        if !opts.text && carry.len() > prev {
            let nul_rel = find_nul_range(&carry[..], prev, carry.len());
            if nul_rel < carry.len() {
                let nul_abs = st.base + nul_rel;
                if treat_as_binary(opts, origin) && binary_scans_full(opts) {
                    if st.binary_offset.is_none() {
                        st.binary_offset = Some(nul_abs);
                    }
                    replace_nul_with_nl(carry, prev);
                } else {
                    st.binary_offset = Some(nul_abs);
                    return finish_stream_binary(
                        path, opts, e, origin, nul_abs, &mut tc, &mut st, carry, sink, ctx, paint,
                        shape, fd, sink_mode,
                    );
                }
            }
        }
        if eof {
            if !carry.is_empty() {
                let part = &carry[..];
                stream_part_live(
                    path, opts, e, &mut st, sink, ctx, paint, shape, part, sink_mode,
                )?;
                if should_flush(sink_mode, sink.len()) {
                    flush(sink)?;
                }
                carry.clear();
            }
            break;
        }
    }
    carry.clear();
    finish_stream_ok(
        path, opts, e, st, st.base, sink, ctx, paint, shape, sink_mode,
    )
}

/// Steps the already-read raw prefix of a transcoded non-regular stream in `step_tc` raw slices
/// (matching `search_stdin`/`stream_file_64k`), then continues through `huge_search_transcoded_from`.
pub fn stream_transcoded_raw_prefix(
    path: &[u8],
    opts: &Options,
    e: &Engine,
    init_st: StreamState,
    init_tc: Transcoder,
    bskip: usize,
    raw_init: Vec<u8>,
    sink: &mut Vec<u8>,
    ctx: &mut Ctx,
    paint: &Paint,
    shape: Shape,
    fd: &os::Fd,
    origin: PathOrigin,
    sink_mode: SinkMode,
) -> Result<FileHit, SearchError> {
    let mut st = init_st;
    let mut tc = init_tc;
    let term = record_term(opts);
    let mut carry = Vec::with_capacity(READ_BLOCK);
    let step_tc: usize = if opts.text || (treat_as_binary(opts, origin) && binary_scans_full(opts))
    {
        CHUNK
    } else {
        HEAD_MAX
    };
    let rv = &raw_init[..];
    let mut rpos: usize = 0;
    let mut dfrom: usize = 0;
    while rpos < rv.len() {
        if rpos > 0 {
            if let Some(left) = st.remaining {
                let passthru_on = opts.passthru && (matches!(opts.mode, Mode::Lines) || opts.json);
                if left == 0 && st.stop_line == 0 && (!passthru_on || budget_spent(opts.limit)) {
                    st.done = true;
                }
            }
            if st.done {
                break;
            }
            let cut0 = last_term_end(&carry[..], dfrom, term);
            if cut0 > 0 {
                {
                    let part0 = &carry[..];
                    stream_part_live(
                        path,
                        opts,
                        e,
                        &mut st,
                        sink,
                        ctx,
                        paint,
                        shape,
                        &part0[..cut0],
                        sink_mode,
                    )?;
                }
                if should_flush(sink_mode, sink.len()) {
                    flush(sink)?;
                }
                carry.drain(..cut0);
            }
            dfrom = carry.len();
            if st.done {
                break;
            }
        }
        let hi: usize = if rpos + step_tc < rv.len() {
            rpos + step_tc
        } else {
            rv.len()
        };
        let prev_d = carry.len();
        if rpos == 0 {
            decode_head(&mut tc, &rv[..hi], bskip, false, &mut carry);
        } else {
            tc.decode_chunk(&rv[rpos..hi], false, &mut carry);
        }
        rpos = hi;
        if !opts.text && carry.len() > prev_d {
            let nul_rel0 = find_nul_range(&carry[..], prev_d, carry.len());
            if nul_rel0 < carry.len() {
                let nul_abs0 = st.base + nul_rel0;
                if treat_as_binary(opts, origin) && binary_scans_full(opts) {
                    if st.binary_offset.is_none() {
                        st.binary_offset = Some(nul_abs0);
                    }
                    replace_nul_with_nl(&mut carry, prev_d);
                } else {
                    st.binary_offset = Some(nul_abs0);
                    let prefix_only = !opts.quiet
                        && matches!(opts.mode, Mode::Lines)
                        && (opts.before > 0 || opts.passthru);
                    if rpos < rv.len()
                        && treat_as_binary(opts, origin)
                        && st.matched_lines == 0
                        && !prefix_only
                    {
                        tc.decode_chunk(&rv[rpos..], false, &mut carry);
                    }
                    return finish_stream_binary(
                        path, opts, e, origin, nul_abs0, &mut tc, &mut st, &mut carry, sink, ctx,
                        paint, shape, fd, sink_mode,
                    );
                }
            }
        }
    }
    huge_search_transcoded_from(
        path, opts, e, st, tc, &mut carry, sink, ctx, paint, shape, fd, origin, step_tc, sink_mode,
    )
}

pub fn huge_search_serial_from(
    path: &[u8],
    opts: &Options,
    e: &Engine,
    init_st: StreamState,
    carry: &mut Vec<u8>,
    sink: &mut Vec<u8>,
    ctx: &mut Ctx,
    paint: &Paint,
    shape: Shape,
    fd: &os::Fd,
    size: usize,
    origin: PathOrigin,
    read_step: usize,
    sink_mode: SinkMode,
) -> Result<FileHit, SearchError> {
    let mut acc = FragmentAccum::default();
    let (hit, _) = huge_search_serial_from_core(
        path, opts, e, init_st, carry, sink, ctx, paint, shape, fd, size, origin, read_step,
        sink_mode, false, &mut acc,
    )?;
    Ok(hit)
}

pub fn huge_search_serial_from_core(
    path: &[u8],
    opts: &Options,
    e: &Engine,
    init_st: StreamState,
    carry: &mut Vec<u8>,
    sink: &mut Vec<u8>,
    ctx: &mut Ctx,
    paint: &Paint,
    shape: Shape,
    fd: &os::Fd,
    size: usize,
    origin: PathOrigin,
    read_step: usize,
    sink_mode: SinkMode,
    sniff_carry: bool,
    acc: &mut FragmentAccum,
) -> Result<(FileHit, bool), SearchError> {
    let mut st = init_st;
    let mut reached_eof = false;
    let mut from: usize = 0;
    let term = record_term(opts);
    let mut check_first_bom =
        !matches!(opts.encoding, Encoding::None) && st.base == 0 && carry.is_empty();
    let mut utf8_bom = false;
    let nul_skip = if read_step > READ_BLOCK {
        huge_nul_skip(opts, origin, e)
    } else {
        NulSkip::Scan
    };
    let skip_nul = opts.text || !matches!(nul_skip, NulSkip::Scan);
    // A named regular file holds back its last searched 64 KiB from printing, so a NUL past it
    // still finds every line of ripgrep's read buffer unprinted (`finish_late_nul`).
    let late = size > 0 && late_nul_named(opts, origin);
    let hold: usize = if size > 0 {
        late_nul_hold(opts, origin, shape)
    } else {
        0
    };
    // For hold > 0 the searched prefix ends at len - hold; remember how far the prefix is known
    // to contain no terminator so an unbroken huge line never rescans its whole body per read.
    let mut no_term_before: usize = 0;
    let mut head: usize = 0;
    let direct_count = is_count_only(opts);
    let direct_human = !direct_count
        && (is_direct_human(opts, paint.fmt.color, shape)
            || is_direct_only_match(opts, paint.fmt.color, shape, e));
    let mut direct_path = if direct_human {
        display_path(path, opts.with_filename)
    } else {
        Vec::new()
    };
    let want_cap: usize = if hold > 0 { read_step * 4 } else { read_step };
    if read_step > READ_BLOCK && carry.capacity() != want_cap && carry.len() < want_cap {
        let mut next_carry = Vec::with_capacity(want_cap);
        if !carry.is_empty() {
            next_carry.extend_from_slice(&carry[..]);
        }
        *carry = next_carry;
    }
    if let Some(left) = st.remaining {
        let passthru_on = opts.passthru && (matches!(opts.mode, Mode::Lines) || opts.json);
        if left == 0 && st.stop_line == 0 && (!passthru_on || budget_spent(opts.limit)) {
            carry.clear();
            return Ok((
                finish_stream_ok(path, opts, e, st, size, sink, ctx, paint, shape, sink_mode)?,
                false,
            ));
        }
    }
    if sniff_carry && !carry.is_empty() && st.base == 0 && !matches!(opts.encoding, Encoding::None)
    {
        let (tc0, bskip) = Transcoder::sniff(opts.encoding, &carry[..]);
        if tc0.needs_decode() {
            let raw_init = std::mem::take(carry);
            *carry = Vec::new();
            return Ok((
                stream_transcoded_raw_prefix(
                    path, opts, e, st, tc0, bskip, raw_init, sink, ctx, paint, shape, fd, origin,
                    sink_mode,
                )?,
                false,
            ));
        }
    }
    if !carry.is_empty() && !skip_nul {
        let init_nul = find_nul_range(&carry[..], 0, carry.len());
        if init_nul < carry.len() {
            let nul_abs = st.base + init_nul;
            if treat_as_binary(opts, origin) && binary_scans_full(opts) {
                if st.binary_offset.is_none() {
                    st.binary_offset = Some(nul_abs);
                }
            } else if read_step > READ_BLOCK || carry.len() > READ_BLOCK {
                return Ok((
                    finish_huge_nul(
                        path, opts, e, origin, nul_abs, from, &mut st, carry, sink, ctx, paint,
                        shape, fd, size, sink_mode,
                    )?,
                    false,
                ));
            } else {
                st.binary_offset = Some(nul_abs);
                let mut raw_tc = Transcoder::passthrough();
                return Ok((
                    finish_stream_binary(
                        path,
                        opts,
                        e,
                        origin,
                        nul_abs,
                        &mut raw_tc,
                        &mut st,
                        carry,
                        sink,
                        ctx,
                        paint,
                        shape,
                        fd,
                        sink_mode,
                    )?,
                    false,
                ));
            }
        }
    }
    // The capacity `carry` has in Blood. A line that outgrows it moves to a block for the rest of
    // the file, whose unread part takes no memory; Blood copies the line at every doubling.
    let mut cap = carry.capacity();
    loop {
        if let Some(left) = st.remaining {
            let passthru_on = opts.passthru && (matches!(opts.mode, Mode::Lines) || opts.json);
            if left == 0 && st.stop_line == 0 && (!passthru_on || budget_spent(opts.limit)) {
                st.done = true;
            }
        }
        if st.done {
            break;
        }
        let avail = carry.len() - head;
        let cut: usize = if hold == 0 {
            last_term_end(&carry[..], from, term)
        } else if avail > hold {
            let limit = avail - hold;
            if limit <= no_term_before {
                0
            } else {
                let c = last_term_end(&carry[head..head + limit], no_term_before, term);
                if c == 0 {
                    no_term_before = limit;
                } else {
                    no_term_before = limit - c;
                }
                c
            }
        } else {
            0
        };
        if cut > 0 {
            if acc.active
                && let Some(c) = &opts.fragments
            {
                acc.feed(c, &carry[head..head + cut]);
            }
            if direct_count {
                let n = count_part(&carry[head..head + cut], opts, e, st.remaining)?;
                st.matched_lines += n;
                spend_budget(&mut st, n, false, 0, 0);
                st.base += cut;
            } else if direct_human {
                {
                    let seg = &carry[head..head + cut];
                    let hh = scan_human_block_reuse(
                        seg,
                        &mut direct_path,
                        st.line_no,
                        opts,
                        e,
                        st.remaining,
                        sink,
                    )?;
                    let n = hh.matched_lines;
                    st.matched_lines += n;
                    st.matches += hh.matches;
                    let last_end = st.base + hh.last_full_end;
                    spend_budget(&mut st, n, true, last_end, 0);
                    st.base += cut;
                    if opts.line_number && !st.done {
                        st.line_no = hh.number + count_byte_avx2(&seg[hh.counted_at..], NL);
                    }
                }
                if should_flush(sink_mode, sink.len()) {
                    flush(sink)?;
                }
            } else {
                {
                    let part = &carry[..];
                    stream_part_live(
                        path,
                        opts,
                        e,
                        &mut st,
                        sink,
                        ctx,
                        paint,
                        shape,
                        &part[head..head + cut],
                        sink_mode,
                    )?;
                }
                if should_flush(sink_mode, sink.len()) {
                    flush(sink)?;
                }
            }
            if hold > 0 {
                head += cut;
            } else {
                carry.drain(..cut);
            }
        }
        from = if hold == 0 { carry.len() } else { 0 };
        if st.done {
            break;
        }
        if head > 0 && cap - carry.len() < read_step {
            carry.drain(..head);
            head = 0;
        }
        let mut prev = carry.len();
        let avail_pre = prev - head;
        let got: usize = if read_step > READ_BLOCK {
            let spare: usize = if cap > prev && cap - prev >= READ_BLOCK {
                1
            } else if avail_pre >= read_step {
                // Unbroken huge line: grow geometrically (up to remaining regular file size, cap 16 MiB)
                // to avoid repeated `mremap` copies.
                let mut g: usize = if avail_pre < 4194304 {
                    avail_pre
                } else {
                    4194304
                };
                if size > st.base + avail_pre {
                    let rem_sz = size - st.base - avail_pre;
                    g = if rem_sz <= 16777216 {
                        rem_sz
                    } else if g < rem_sz {
                        g
                    } else {
                        rem_sz
                    };
                }
                if g < read_step { read_step } else { g }
            } else {
                read_step
            };
            if prev + spare > cap {
                cap = grow_cap(cap, prev + spare);
                let more = cap - prev;
                // One byte more than the rest of a regular file finds its end.
                let rest = if size > 0 {
                    size.saturating_sub(st.base + avail_pre) + 1
                } else {
                    more
                };
                if carry.capacity() - prev < rest.min(more)
                    && (rest <= more || carry.try_reserve_exact(rest).is_err())
                {
                    carry.reserve_exact(more);
                }
            }
            os::read_from_fd_upto(carry, fd, cap.min(carry.capacity()) - prev)?
        } else {
            let got = read_append(fd, carry, read_step, read_step)?;
            cap = cap.max(carry.capacity());
            got
        };
        if got == 0 {
            if head > 0 {
                carry.drain(..head);
                head = 0;
            }
            if !carry.is_empty() {
                if acc.active
                    && let Some(c) = &opts.fragments
                {
                    acc.feed(c, &carry[..]);
                }
                if direct_count {
                    let n = count_part(&carry[..], opts, e, st.remaining)?;
                    st.matched_lines += n;
                    spend_budget(&mut st, n, false, 0, 0);
                    st.base += carry.len();
                } else if direct_human {
                    {
                        let seg = &carry[..];
                        let hh = scan_human_block_reuse(
                            seg,
                            &mut direct_path,
                            st.line_no,
                            opts,
                            e,
                            st.remaining,
                            sink,
                        )?;
                        let n = hh.matched_lines;
                        st.matched_lines += n;
                        st.matches += hh.matches;
                        let last_end = st.base + hh.last_full_end;
                        spend_budget(&mut st, n, true, last_end, 0);
                        st.base += seg.len();
                    }
                    if should_flush(sink_mode, sink.len()) {
                        flush(sink)?;
                    }
                } else {
                    let part = &carry[..];
                    stream_part_live(
                        path, opts, e, &mut st, sink, ctx, paint, shape, part, sink_mode,
                    )?;
                    if should_flush(sink_mode, sink.len()) {
                        flush(sink)?;
                    }
                }
                carry.clear();
            }
            reached_eof = true;
            break;
        }
        if check_first_bom {
            check_first_bom = false;
            if head > 0 {
                carry.drain(..head);
                prev -= head;
                head = 0;
            }
            let (tc0, bskip) = Transcoder::sniff(opts.encoding, &carry[..]);
            let tc = tc0;
            if matches!(tc.bom, BomKind::Utf8) {
                carry.drain(..bskip);
                utf8_bom = true;
            } else if tc.needs_decode() {
                let raw_init = std::mem::take(carry);
                *carry = Vec::with_capacity(READ_BLOCK);
                return Ok((
                    stream_transcoded_raw_prefix(
                        path, opts, e, st, tc, bskip, raw_init, sink, ctx, paint, shape, fd,
                        origin, sink_mode,
                    )?,
                    false,
                ));
            }
        }
        if !skip_nul {
            let mut nul_rel = find_nul_range(&carry[..], prev, carry.len());
            if nul_rel < carry.len() {
                if head > 0 {
                    nul_rel -= head;
                    carry.drain(..head);
                    head = 0;
                }
                let nul_abs = st.base + nul_rel;
                if late
                    && let Some(hit) = finish_late_nul(
                        path, opts, e, nul_abs, &mut st, carry, sink, ctx, paint, shape, fd,
                        sink_mode, origin,
                    )?
                {
                    return Ok((hit, false));
                }
                if treat_as_binary(opts, origin) && binary_scans_full(opts) {
                    // Raw NUL bytes stay line content in `--json`/count: only `\n` breaks a line.
                    if st.binary_offset.is_none() {
                        st.binary_offset = Some(nul_abs);
                    }
                } else if read_step > READ_BLOCK {
                    return Ok((
                        finish_huge_nul(
                            path, opts, e, origin, nul_abs, from, &mut st, carry, sink, ctx, paint,
                            shape, fd, size, sink_mode,
                        )?,
                        false,
                    ));
                } else {
                    st.binary_offset = Some(nul_abs);
                    let mut raw_tc = if utf8_bom {
                        Transcoder::from_bom(BomKind::Utf8)
                    } else {
                        Transcoder::passthrough()
                    };
                    return Ok((
                        finish_stream_binary(
                            path,
                            opts,
                            e,
                            origin,
                            nul_abs,
                            &mut raw_tc,
                            &mut st,
                            carry,
                            sink,
                            ctx,
                            paint,
                            shape,
                            fd,
                            sink_mode,
                        )?,
                        false,
                    ));
                }
            }
        }
    }
    if head > 0 {
        carry.drain(..head);
    }
    let clean_eof = reached_eof && st.binary_offset.is_none();
    carry.clear();
    Ok((
        finish_stream_ok(path, opts, e, st, size, sink, ctx, paint, shape, sink_mode)?,
        clean_eof,
    ))
}

/// Parallel `Fd.pread` range search for single large files `>= PAR_HUGE_MIN` (`2 MiB`): partitions
/// `[0..size)` into `workers` disjoint whole-line segments, each streamed into a private 512 KiB
/// buffer with flat RSS; falls back to exact 64 KiB `huge_search_serial` if any NUL byte appears.
pub fn huge_search_par(
    path: &[u8],
    opts: &Options,
    e: &Engine,
    workers: usize,
    origin: PathOrigin,
    carry: &mut Vec<u8>,
    sink: &mut Vec<u8>,
    ctx: &mut Ctx,
    paint: &Paint,
    shape: Shape,
    fd: &os::Fd,
    raw_fd: i32,
    size: usize,
    sink_mode: SinkMode,
) -> Result<FileHit, SearchError> {
    if size < PAR_HUGE_MIN || workers <= 1 {
        return huge_search_serial(
            path, opts, e, carry, sink, ctx, paint, shape, fd, size, origin, CHUNK, sink_mode,
        );
    }
    par_pread_file(
        path, opts, e, workers, origin, carry, sink, ctx, paint, shape, fd, raw_fd, size, sink_mode,
    )
}

/// `a + b`, clamped at `std.u64.MAX` so huge `-A`/`-C` counts never overflow-trap.
#[inline]
pub fn sat_add(a: usize, b: usize) -> usize {
    a.saturating_add(b)
}

/// The last line a budget's `-A` window may print: the line the budget was met on plus `after`,
/// or the last reported line plus `after` when the block held fewer matches than the budget.
pub fn window_end(found: &Scan, limit: Option<usize>, after: usize) -> usize {
    let n = found.lines.len();
    if n == 0 {
        return 0;
    }
    match limit {
        Some(lim) => {
            if lim > 0 && lim <= n {
                sat_add(found.lines[lim - 1].number, after)
            } else {
                sat_add(found.lines[n - 1].number, after)
            }
        }
        None => sat_add(found.lines[n - 1].number, after),
    }
}

/// How much of a streamed file was searched: through the last matched line when a `-m` budget
/// stopped the read, otherwise the binary stop offset or the whole file / pipe byte count.
pub fn hit_search(st: StreamState, size: usize) -> usize {
    match st.stopped {
        Some(at) => at,
        // A binary scan searched only up to its first NUL, however far the line/count scan read.
        None => match st.binary_offset {
            Some(at) => at,
            None => {
                if size == 0 {
                    st.base
                } else {
                    size
                }
            }
        },
    }
}
