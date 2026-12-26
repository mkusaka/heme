//! Searching one file: whole buffer for small/medium files (`< 2 MiB`), 64 KiB chunked early-exit
//! streaming for `-q`/`-l`/`--files-without-match`/`-m1`, serial zero-memset 256–512 KiB streaming
//! for `-j 1` / context / budgeted huge files, and parallel `Fd.pread` range scanning across
//! `PoolTasks` workers for single large files `>= 2 MiB` (`-j > 1`) with flat RSS.
use crate::*;

mod decompress;
mod huge;
mod pread_par;
mod read;
mod stream;
mod zip;

pub use decompress::*;
pub use huge::*;
pub use pread_par::*;
pub use read::*;
pub use stream::*;
pub use zip::*;

/// Whether a file came from walking a directory (`Walked`) or directly from CLI args (`Explicit`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PathOrigin {
    Walked,
    Explicit,
}

/// How `sink` flushes to stdout: buffered in memory, 64 KiB block-flushed, or line-flushed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SinkMode {
    Buffer,
    Flush,
    LineFlush,
}

#[inline]
pub fn should_flush(sink_mode: SinkMode, len: usize) -> bool {
    match sink_mode {
        SinkMode::Buffer => false,
        SinkMode::Flush => len >= OUT_CHUNK,
        SinkMode::LineFlush => len > 0,
    }
}

/// What a file's output is: nothing (`-q`), matching lines only, or lines with their context.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shape {
    Quiet,
    Plain,
    Context,
}

/// What searching one file found, and how much of it was actually searched (which `--json`
/// reports and a `-m` budget cuts short).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FileHit {
    pub matched: bool,
    pub matched_lines: usize,
    pub matches: usize,
    pub searched: usize,
    pub bytes_printed: usize,
    pub elapsed_ns: usize,
}

pub fn no_hit() -> FileHit {
    FileHit {
        matched: false,
        matched_lines: 0,
        matches: 0,
        searched: 0,
        bytes_printed: 0,
        elapsed_ns: 0,
    }
}

/// Whether binary files should be searched with `binary file matches` / full `-c` / JSON match
/// semantics (explicit CLI files, `--binary`, or `-uuu`), rather than skipped like walked files.
#[inline]
pub fn treat_as_binary(opts: &Options, origin: PathOrigin) -> bool {
    matches!(origin, PathOrigin::Explicit) || opts.binary
}

/// Whether `opts.encoding` allows searching a raw memory-mapped slice without a transcoder
/// (subject to BOM inspection via `named_read` when `Encoding.Auto`).
#[inline]
pub fn can_map_encoding(opts: &Options) -> bool {
    matches!(opts.encoding, Encoding::Auto) || matches!(opts.encoding, Encoding::None)
}

/// Whether ripgrep's verdict on a NUL past a named file's first 64 KiB can differ from bgrep's own
/// 64 KiB streaming, so the stream hands that NUL to `finish_late_nul`: a search that neither
/// `-a`, `--null-data`, an `-E` decoder nor `-U` already settles. Explicit files follow ripgrep's
/// map choice when printing lines (their summary modes already scan or stop on binary). Walked
/// files without `--binary` map under explicit `--mmap` in every mode, including `-c`,
/// `--count-matches`, `-l`, `-q`, and `--files-without-match`, so only the first 64 KiB and
/// delivered match/context lines are NUL-checked. The caller also needs a regular file: stdin and
/// pipes stream as they arrive.
pub fn late_nul_named(opts: &Options, origin: PathOrigin) -> bool {
    let mapped = matches!(opts.mmap, MmapMode::Always);
    let lines = matches!(opts.mode, Mode::Lines) && !opts.quiet;
    let mode_ok = lines || (mapped && !treat_as_binary(opts, origin));
    (matches!(origin, PathOrigin::Explicit) || mapped)
        && mode_ok
        && !opts.text
        && !opts.null_data
        && !opts.multiline
        && can_map_encoding(opts)
}

/// Whether ripgrep's read buffer decides what a named file prints (`read_window_start`), which
/// bgrep models for a plain line search: kept context lines change where a buffer rolls.
pub fn late_nul_buffered(opts: &Options, shape: Shape) -> bool {
    matches!(shape, Shape::Plain) && !opts.passthru && !binary_scans_full(opts)
}

/// How many searched bytes a stream of a named regular file holds back from printing, so a NUL
/// found later still lands in a read buffer that starts at or after the printed text: ripgrep's
/// buffer is `READ_BLOCK` long until a longer line triples it.
pub fn late_nul_hold(opts: &Options, origin: PathOrigin, shape: Shape) -> usize {
    if matches!(origin, PathOrigin::Explicit)
        && late_nul_named(opts, origin)
        && late_nul_buffered(opts, shape)
    {
        READ_BLOCK
    } else {
        0
    }
}

/// How ripgrep reads a named file past its first 64 KiB: as one memory-mapped slice
/// (`mmap_for_run`), or through its 64 KiB read buffer, whose first read is the 3-byte
/// byte-order-mark peek unless a stripped UTF-8 mark took it (`peek`). A UTF-16 mark sends it to a
/// decoder, and context lines move a buffer's roll; bgrep's own stream keeps those (`Streamed`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NamedRead {
    Mapped,
    Buffered { peek: bool },
    Streamed,
}

/// `NamedRead` for a file that starts with `head` (its first 4 bytes).
pub fn named_read(opts: &Options, origin: PathOrigin, shape: Shape, head: &[u8]) -> NamedRead {
    let bom = if matches!(opts.encoding, Encoding::None) {
        BomKind::None
    } else {
        detect_bom(head)
    };
    let buffered = late_nul_buffered(opts, shape);
    match bom {
        BomKind::None => {
            if matches!(opts.mmap, MmapMode::Always) {
                NamedRead::Mapped
            } else if matches!(origin, PathOrigin::Explicit) && buffered {
                NamedRead::Buffered { peek: true }
            } else {
                NamedRead::Streamed
            }
        }
        BomKind::Utf8 => {
            if matches!(origin, PathOrigin::Explicit) && buffered {
                NamedRead::Buffered { peek: false }
            } else {
                NamedRead::Streamed
            }
        }
        _ => NamedRead::Streamed,
    }
}

/// Finishes a named file at its first NUL, `nul` (past 64 KiB), the way ripgrep reads it
/// (`named_read`), through one read-only map of the file at any size. `st` has printed
/// `[0, st.base)` and `fd` is the open file. `.None` leaves the NUL to bgrep's own stream: the
/// file is no regular file (a FIFO, `/dev/fd/N`) or ripgrep decodes it.
pub fn finish_late_nul(
    path: &[u8],
    opts: &Options,
    e: &Engine,
    nul: usize,
    st: &mut StreamState,
    carry: &mut Vec<u8>,
    sink: &mut Vec<u8>,
    ctx: &mut Ctx,
    paint: &Paint,
    shape: Shape,
    fd: &os::Fd,
    sink_mode: SinkMode,
    origin: PathOrigin,
) -> Result<Option<FileHit>, SearchError> {
    let size = os::regular_file_size(fd);
    if nul < READ_BLOCK || size <= nul {
        return Ok(None);
    }
    let mapped: Option<ReadMap> = (|| -> Result<Option<ReadMap>, os::Errno> {
        Ok(Some(os::mmap_ro_fd(fd.borrow(), size)?))
    })()
    .unwrap_or(None);
    let map = match mapped {
        Some(m) => m,
        None => {
            return Ok(None);
        }
    };

    let raw = map.view_of();
    match named_read(opts, origin, shape, &raw[..4]) {
        NamedRead::Mapped => Ok(Some(search_mapped_rest(
            path, opts, e, raw, st, carry, sink, ctx, paint, shape, fd, sink_mode, origin,
        )?)),
        NamedRead::Buffered { peek } => {
            // A stripped UTF-8 mark is not part of the searched text, and the descriptor counts it.
            let skip: usize = if peek { 0 } else { 3 };
            Ok(Some(search_buffered_rest(
                path,
                opts,
                e,
                &raw[skip..],
                skip,
                peek,
                nul,
                st,
                carry,
                sink,
                ctx,
                paint,
                shape,
                fd,
                sink_mode,
            )?))
        }
        NamedRead::Streamed => Ok(None),
    }
}

/// Opens a read-only mapping for chunked mapped late-NUL walks (paired with `step_mapped_chunk`)
/// when `fd` is a regular file with a NUL past `READ_BLOCK` that selects `NamedRead.Mapped` (and `st_base <= raw.len`).
pub fn open_late_nul_map(
    opts: &Options,
    origin: PathOrigin,
    shape: Shape,
    nul: usize,
    st_base: usize,
    fd: &os::Fd,
) -> Option<ReadMap> {
    let size = os::regular_file_size(fd);
    if nul < READ_BLOCK || size <= nul {
        return None;
    }
    let mapped: Option<ReadMap> = (|| -> Result<Option<ReadMap>, os::Errno> {
        Ok(Some(os::mmap_ro_fd(fd.borrow(), size)?))
    })()
    .unwrap_or(None);
    let map = match mapped {
        Some(m) => m,
        None => {
            return None;
        }
    };
    let ok = {
        let raw = map.view_of();
        raw.len() >= 4
            && raw.len() > nul
            && st_base <= raw.len()
            && matches!(
                named_read(opts, origin, shape, &raw[..4]),
                NamedRead::Mapped
            )
    };
    if !ok {
        drop(map);
        return None;
    }
    Some(map)
}

/// The first line ripgrep prints from a mapped file that holds a NUL past its 64 KiB check: the
/// slice searcher NUL-checks every line it hands the printer, match or context (grep-searcher
/// `Core::sink_matched` / `sink_context`). `start` is that line's first byte, `at` its first NUL,
/// and `owed` the first `-B` line the match that prints it is owed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PrintedNul {
    pub start: usize,
    pub at: usize,
    pub is_match: bool,
    pub owed: usize,
}

/// The start of the line `lines` lines before the line that starts at `pos`.
pub fn lines_back(data: &[u8], pos: usize, lines: usize) -> usize {
    let mut s = pos;
    for _k in 0..lines {
        if s == 0 {
            break;
        }
        s = line_begin(data, s - 1);
    }
    s
}

/// The end of the `lines` lines that follow `pos` (a line start).
pub fn lines_ahead(data: &[u8], pos: usize, lines: usize) -> usize {
    let mut e = pos;
    for _k in 0..lines {
        if e >= data.len() {
            break;
        }
        let nl = find_byte(data, e, data.len(), NL);
        e = if nl < data.len() { nl + 1 } else { data.len() };
    }
    e
}

/// The end of the whole lines from `lo` (a line start) that fit in `step` bytes of `data`, or of
/// the one line at `lo` when it is longer.
pub fn lines_end(data: &[u8], lo: usize, step: usize) -> usize {
    if data.len() - lo <= step {
        return data.len();
    }
    let cut = last_line_end(&data[..lo + step], lo);
    if cut > lo {
        return cut;
    }
    let nl = find_byte(data, lo + step, data.len(), NL);
    if nl < data.len() { nl + 1 } else { data.len() }
}

/// The first NUL line in `data[lo..hi)` (whole lines) that ripgrep prints from a mapped file: a
/// match within the `-m` budget `remaining` (spent by matches from `lo` on), one of its `-B`/`-A`
/// lines, or any line under `--passthru`. The scan reaches `-A` lines before `lo` and `-B` lines
/// past `hi`, so a context window that crosses the range is seen whole.
pub fn first_printed_nul(
    data: &[u8],
    opts: &Options,
    e: &Engine,
    lo: usize,
    hi: usize,
    remaining: Option<usize>,
) -> Result<Option<PrintedNul>, os::Errno> {
    let from = lines_back(data, lo, opts.after);
    let to = lines_ahead(data, hi, opts.before);
    let found = scan_block(&data[from..to], opts, e, None, false)?;
    let n = found.lines.len();
    if opts.passthru {
        let at = find_nul_range(data, lo, hi);
        if at >= hi {
            return Ok(None);
        }
        let start = line_begin(data, at);
        let is_match = 'scan: {
            for j in 0..n {
                if from + found.lines[j].start == start {
                    break 'scan true;
                }
            }
            false
        };
        return Ok(Some(PrintedNul {
            start,
            at,
            is_match,
            owed: start,
        }));
    }
    let budget: usize = match remaining {
        Some(left) => left,
        None => usize::MAX,
    };
    let mut spent: usize = 0;
    let mut seen = lo;
    for k in 0..n {
        let ms = from + found.lines[k].start;
        if ms >= lo {
            if spent == budget {
                break;
            }
            spent += 1;
        }
        let owed = lines_back(data, ms, opts.before);
        let whi = lines_ahead(data, from + found.lines[k].full_end, opts.after);
        let a: usize = if owed > seen { owed } else { seen };
        let b: usize = if whi < hi { whi } else { hi };
        if a < b {
            let at = find_nul_range(data, a, b);
            if at < b {
                let start = line_begin(data, at);
                let is_match = 'scan2: {
                    for j in 0..n {
                        if from + found.lines[j].start == start {
                            break 'scan2 true;
                        }
                    }
                    false
                };
                return Ok(Some(PrintedNul {
                    start,
                    at,
                    is_match,
                    owed,
                }));
            }
        }
        if whi > seen {
            seen = whi;
        }
    }
    Ok(None)
}

/// Advances a mapped late-NUL search by one `CHUNK` of whole lines, returning `.Some(hit)`
/// when a printed NUL ends the file or `.None` to continue on the next chunk.
pub fn step_mapped_chunk(
    path: &[u8],
    opts: &Options,
    text: &Options,
    e: &Engine,
    data: &[u8],
    st: &mut StreamState,
    carry: &mut Vec<u8>,
    sink: &mut Vec<u8>,
    ctx: &mut Ctx,
    paint: &Paint,
    shape: Shape,
    fd: &os::Fd,
    sink_mode: SinkMode,
    origin: PathOrigin,
) -> Result<Option<FileHit>, SearchError> {
    // Preserve the original `opts` summary-context policy before passing `text` (`text.text = true`,
    // which would make `late_nul_named(text, .Walked)` false) into `stream_part`.
    st.keep_summary_after = summary_keeps_after_context(opts, shape);
    let lo = st.base;
    let hi = lines_end(data, lo, CHUNK);
    // When finishing an owed `-A` tail after `-m` was spent in an earlier chunk, cap the NUL scan
    // at `st.stop_line` so an incidental matching context line before `lo` cannot re-anchor a fresh
    // `-A` window past the exhausted budget.
    let nul_hi: usize = if st.stop_line > 0 && st.stop_line < usize::MAX {
        if st.line_no <= st.stop_line {
            lines_ahead(&data[..hi], lo, st.stop_line - st.line_no + 1)
        } else {
            lo
        }
    } else {
        hi
    };
    if st.binary_offset.is_none() && find_nul_range(data, lo, nul_hi) < nul_hi {
        let stop: Option<PrintedNul> = first_printed_nul(data, text, e, lo, nul_hi, st.remaining)?;
        if let Some(p) = stop {
            let explicit = treat_as_binary(opts, origin);
            if !opts.json || !explicit {
                stream_part(
                    path,
                    text,
                    e,
                    st,
                    sink,
                    ctx,
                    paint,
                    shape,
                    &data[lo..p.start],
                )?;
                // A delivered NUL in a walked summary search that does not quit early (including
                // `--files-without-match`, count modes, and `-l`/`-q` under `--stats`, even when
                // `-m` was just spent on the match whose `-A` context holds the NUL) clears the
                // official match and keeps collected `--stats` counts.
                if !explicit && walked_summary_quits(opts, shape) {
                    let searched = mapped_quit_searched(opts, p, *st);
                    if should_flush(sink_mode, sink.len()) {
                        flush(sink)?;
                    }
                    return Ok(Some(walked_binary_quit_hit(opts, *st, searched)));
                }
                return Ok(Some(stop_mapped(
                    path, opts, e, p, st, carry, sink, ctx, paint, shape, fd, sink_mode, origin,
                )?));
            }
            st.binary_offset = Some(p.at);
        }
    }
    stream_part_live(
        path,
        text,
        e,
        st,
        sink,
        ctx,
        paint,
        shape,
        &data[lo..hi],
        sink_mode,
    )?;
    Ok(None)
}

/// ripgrep's search of a mapped named file (`NamedRead`): only the slice's first 64 KiB was
/// NUL-checked, so every later line is text until a printed one holds a NUL (`first_printed_nul`),
/// which ends the output (`stop_mapped`). `--json` prints on and reports that NUL as
/// `binary_offset`. Searches `data` from `st.base` a `CHUNK` of whole lines at a time.
pub fn search_mapped_rest(
    path: &[u8],
    opts: &Options,
    e: &Engine,
    data: &[u8],
    st: &mut StreamState,
    carry: &mut Vec<u8>,
    sink: &mut Vec<u8>,
    ctx: &mut Ctx,
    paint: &Paint,
    shape: Shape,
    fd: &os::Fd,
    sink_mode: SinkMode,
    origin: PathOrigin,
) -> Result<FileHit, SearchError> {
    carry.clear();
    let mut text = copy_options(opts);
    text.text = true;
    text.binary = false;
    st.binary_offset = None;
    while st.base < data.len() && !st.done {
        if let Some(hit) = step_mapped_chunk(
            path, opts, &text, e, data, st, carry, sink, ctx, paint, shape, fd, sink_mode, origin,
        )? {
            return Ok(hit);
        }
        if should_flush(sink_mode, sink.len()) {
            flush(sink)?;
        }
    }
    finish_stream_ok(
        path,
        &text,
        e,
        *st,
        data.len(),
        sink,
        ctx,
        paint,
        shape,
        sink_mode,
    )
}

/// Ends a mapped file's output at `p`, ripgrep's first printed NUL line, after the lines before
/// it: the `-B` lines owed to the match there still print, and a match on that line counts for
/// `--stats` (searched up to its NUL) and earns the notice, as one printed before it does.
pub fn stop_mapped(
    path: &[u8],
    opts: &Options,
    e: &Engine,
    p: PrintedNul,
    st: &mut StreamState,
    carry: &mut Vec<u8>,
    sink: &mut Vec<u8>,
    ctx: &mut Ctx,
    paint: &Paint,
    shape: Shape,
    fd: &os::Fd,
    sink_mode: SinkMode,
    origin: PathOrigin,
) -> Result<FileHit, SearchError> {
    if let Some(hit) = finish_before_binary(path, opts, e, st, sink, ctx, paint, shape, sink_mode)?
    {
        return Ok(hit);
    }
    if matches!(shape, Shape::Context) {
        let jb = sink.len();
        ctx.stop_at(sink, paint, e, p.owed)?;
        if opts.json || opts.stats {
            st.bytes_printed +=
                stats_visible_len(&sink[jb..sink.len()], paint.fmt.color && !opts.json);
        }
    }
    let explicit = treat_as_binary(opts, origin);
    st.binary_offset = Some(p.at);
    if !explicit || p.is_match {
        st.base = p.at;
    }
    if p.is_match && explicit {
        st.matched_lines += 1;
        st.matches += 1;
    }
    if st.matched_lines == 0 {
        if !explicit {
            let elapsed_ns: usize = if opts.json || opts.stats {
                elapsed_since(st.start_ns)
            } else {
                0
            };
            if opts.json {
                let started = if matches!(shape, Shape::Context) {
                    ctx.started
                } else {
                    st.started
                };
                if started {
                    let jpath = json_path(path, opts);
                    json_end_stats(
                        sink,
                        &jpath[..],
                        st.base,
                        0,
                        0,
                        st.binary_offset,
                        st.bytes_printed,
                        elapsed_ns,
                        false,
                    );
                }
            }
            if should_flush(sink_mode, sink.len()) {
                flush(sink)?;
            }
            return Ok(FileHit {
                matched: false,
                matched_lines: 0,
                matches: 0,
                searched: st.base,
                bytes_printed: st.bytes_printed,
                elapsed_ns,
            });
        }
        let miss = emit_explicit_binary_miss(path, opts, paint.fmt.color, shape, st.base, sink);
        if should_flush(sink_mode, sink.len()) {
            flush(sink)?;
        }
        return Ok(miss);
    }
    let mut tc = Transcoder::passthrough();
    finish_stream_binary(
        path, opts, e, origin, p.at, &mut tc, st, carry, sink, ctx, paint, shape, fd, sink_mode,
    )
}

/// ripgrep's search of a named file through its read buffer (`read_window_start`): the lines
/// before the buffer that receives the NUL at `nul` print as text, and that buffer is binary
/// before any of it is searched, so a match from it on earns only the notice (and one `--stats`
/// line). `data` is the file past a stripped byte-order mark of `skip` bytes; `[0, st.base)` of
/// it has printed already.
pub fn search_buffered_rest(
    path: &[u8],
    opts: &Options,
    e: &Engine,
    data: &[u8],
    skip: usize,
    peek: bool,
    nul: usize,
    st: &mut StreamState,
    carry: &mut Vec<u8>,
    sink: &mut Vec<u8>,
    ctx: &mut Ctx,
    paint: &Paint,
    shape: Shape,
    fd: &os::Fd,
    sink_mode: SinkMode,
) -> Result<FileHit, SearchError> {
    carry.clear();
    let start = read_window_start(data, nul, peek);
    if start > st.base {
        stream_part(
            path,
            opts,
            e,
            st,
            sink,
            ctx,
            paint,
            shape,
            &data[st.base..start],
        )?;
        if should_flush(sink_mode, sink.len()) {
            flush(sink)?;
        }
    }
    if let Some(hit) = finish_before_binary(path, opts, e, st, sink, ctx, paint, shape, sink_mode)?
    {
        return Ok(hit);
    }
    st.binary_offset = Some(nul);
    // The binary buffer is checked for a match from its own start, never re-searched as text.
    let _ = fd.lseek((st.base + skip) as i64, os::SEEK_SET)?;
    let mut tc = Transcoder::passthrough();
    if st.matched_lines == 0 && !budget_spent(opts.limit) {
        // Nothing printed: a later match earns the notice, and the search reads up to the buffer.
        let (later, _searched) = fd_has_match_tc(opts, e, fd, &mut tc, carry)?;
        let hit = if later {
            emit_explicit_binary_hit(path, opts, paint.fmt.color, shape, nul, st.base, sink)
        } else {
            emit_explicit_binary_miss(path, opts, paint.fmt.color, shape, st.base, sink)
        };
        if should_flush(sink_mode, sink.len()) {
            flush(sink)?;
        }
        return Ok(hit);
    }
    if opts.stats {
        let (later, _searched) = fd_has_match_tc(opts, e, fd, &mut tc, carry)?;
        if later {
            st.matched_lines += 1;
            st.matches += 1;
        }
    }
    finish_stream_binary(
        path,
        opts,
        e,
        PathOrigin::Explicit,
        nul,
        &mut tc,
        st,
        carry,
        sink,
        ctx,
        paint,
        shape,
        fd,
        sink_mode,
    )
}

/// Result when a walked binary file is skipped: under `--files-without-match`, ripgrep prints
/// nothing yet exits `0` (marking the run matched).
#[inline]
pub fn skipped_binary_hit(opts: &Options) -> FileHit {
    FileHit {
        matched: matches!(opts.mode, Mode::FilesWithoutMatch),
        matched_lines: 0,
        matches: 0,
        searched: 0,
        bytes_printed: 0,
        elapsed_ns: 0,
    }
}

/// Whether a walked (non-`--binary`) binary quit suppresses summary output and clears the official
/// match (inverting to `true` under `--files-without-match`), rather than keeping an earlier
/// `-l`/`-q` hit from early exit.
#[inline]
pub fn walked_summary_quits(opts: &Options, shape: Shape) -> bool {
    if matches!(opts.mode, Mode::FilesWithoutMatch) {
        return true;
    }
    // Quiet selects ripgrep's summary printer ahead of `-c`/`-l`; `--json` enables stats on it.
    if matches!(shape, Shape::Quiet) {
        return opts.stats || opts.json;
    }
    !opts.json && (is_count_mode(opts) || (opts.stats && matches!(opts.mode, Mode::List)))
}

/// Whether a summary search with `-m` (non-zero) and `-A` or `--passthru` must keep its owed
/// trailing context lines open across read and mapped chunk boundaries so a NUL on one of them
/// still triggers a walked binary quit under `--mmap` (matching `walked_summary_quits`).
/// Callers that pass a `text.text = true` copy into `stream_part` record this on
/// `StreamState.keep_summary_after` from the original `opts` (see `step_mapped_chunk`).
#[inline]
pub fn summary_keeps_after_context(opts: &Options, shape: Shape) -> bool {
    (opts.after > 0 || opts.passthru)
        && opts.limit.is_some()
        && !budget_spent(opts.limit)
        && late_nul_named(opts, PathOrigin::Walked)
        && walked_summary_quits(opts, shape)
}

/// `bytes_searched` reported when a mapped walked summary search quits on `p`: ripgrep's slice
/// searcher caps its cursor at `p.at` on a matching NUL line and whenever it uses its slow
/// line-by-line matcher (`-v`, `--passthru`, or `!line_extends_after_matches(opts)` such as PCRE2
/// and text anchors), which advances the cursor before delivering context. Fast forward context
/// NULs report `st.last_match_end`, the end of the last matching line recorded during the forward
/// scan (`0` when none matched).
#[inline]
pub fn mapped_quit_searched(opts: &Options, p: PrintedNul, st: StreamState) -> usize {
    if p.is_match || opts.invert || opts.passthru || !line_extends_after_matches(opts) {
        p.at
    } else {
        st.last_match_end
    }
}

/// Result when a walked (non-`--binary`) summary search quits on a NUL byte: clears the official
/// match (inverting to `true` under `--files-without-match`, matching `skipped_binary_hit`).
/// Retains `matched_lines` and `matches` accumulated before the quit when `--stats` or `--json` is
/// active; otherwise zeroes them so non-stats totals treat the abandoned file as skipped (matching
/// `no_hit` and `skipped_binary_hit`).
pub fn walked_binary_quit_hit(opts: &Options, st: StreamState, searched: usize) -> FileHit {
    let keep_stats = opts.json || opts.stats;
    let elapsed_ns: usize = if keep_stats {
        elapsed_since(st.start_ns)
    } else {
        0
    };
    FileHit {
        matched: skipped_binary_hit(opts).matched,
        matched_lines: if keep_stats { st.matched_lines } else { 0 },
        matches: if keep_stats { st.matches } else { 0 },
        searched,
        bytes_printed: st.bytes_printed,
        elapsed_ns,
    }
}

/// What this file should print: quiet, matching lines, or context lines. Only a line search has
/// context: `-c`, `--count-matches`, `-l`, and `--files-without-match` never print context.
pub fn file_shape(opts: &Options) -> Shape {
    if opts.quiet {
        Shape::Quiet
    } else if opts.passthru && (matches!(opts.mode, Mode::Lines) || opts.json) {
        Shape::Plain
    } else if (opts.before > 0 || opts.after > 0) && (matches!(opts.mode, Mode::Lines) || opts.json)
    {
        Shape::Context
    } else {
        Shape::Plain
    }
}

/// Whether this invocation needs only a matched-line count or 1-hit boolean, enabling the
/// zero-allocation `count_block` fast path. A full scan is required instead when `-c`/
/// `--count-matches` counts matches inside a `-m` after-context window (`opts_count_keeps_window`),
/// or when a mapped summary search with `-m` must keep owed `-A`/`--passthru` context open to
/// detect a delivered NUL byte even when those lines do not count (`summary_keeps_after_context`).
#[inline]
pub fn is_count_only(opts: &Options) -> bool {
    !opts_count_keeps_window(opts)
        && !summary_keeps_after_context(opts, file_shape(opts))
        && !opts.multiline
        && !opts.json
        && !opts.stats
        && !(opts.passthru && matches!(opts.mode, Mode::Lines))
        && (opts.quiet
            || matches!(opts.mode, Mode::List)
            || matches!(opts.mode, Mode::FilesWithoutMatch)
            || (matches!(opts.mode, Mode::Count) && (!opts.only_matching || opts.invert))
            || (matches!(opts.mode, Mode::CountMatches) && opts.invert))
}

/// Whether the count includes matches in the after-context window past `-m`.
#[inline]
pub fn opts_count_keeps_window(opts: &Options) -> bool {
    is_count_mode(opts)
        && opts.after > 0
        && !opts.passthru
        && opts.limit.is_some()
        && opts_extends_after_matches(opts)
}

/// Whether submatch byte spans must be collected during scanning.
#[inline]
pub fn needs_spans(opts: &Options, color: bool) -> bool {
    opts.json
        || opts.only_matching
        || opts.vimgrep
        || (opts.stats && !opts.invert)
        || color
        || opts.column
        || opts.replace.is_some()
        || (matches!(opts.mode, Mode::CountMatches) && !opts.invert)
}

/// Whether matching lines can stream straight into `sink` without allocating `Vec<LineMatch>`.
#[inline]
pub fn is_plain_human_layout(opts: &Options, color: bool, shape: Shape) -> bool {
    !opts.null_data
        && !opts.multiline
        && matches!(shape, Shape::Plain)
        && opts.path_separator.is_none()
        && matches!(opts.hyperlink, HyperlinkFormat::None)
        && !opts.json
        && !opts.vimgrep
        && !opts.stats
        && !opts.passthru
        && !opts.crlf
        && !color
        && !opts.only_matching
        && !use_heading(opts)
        && !opts.null_sep
        && !opts.column
        && !opts.byte_offset
        && opts.replace.is_none()
        && opts.max_columns.is_none()
        && matches!(opts.mode, Mode::Lines)
}

pub fn is_direct_human(opts: &Options, color: bool, shape: Shape) -> bool {
    is_plain_human_layout(opts, color, shape)
}

/// Whether plain `-o` (non-empty, non-PCRE, non-inverted, no color/replace/trim/col/offset) can
/// emit each submatch straight into `sink` without allocating `Vec<LineMatch>` or `Vec<Submatch>`.
pub fn is_direct_only_match(opts: &Options, color: bool, shape: Shape, e: &Engine) -> bool {
    if !opts.only_matching
        || opts.invert
        || opts.trim
        || opts.null_data
        || opts.multiline
        || !matches!(shape, Shape::Plain)
    {
        return false;
    }
    if opts.path_separator.is_some()
        || !matches!(opts.hyperlink, HyperlinkFormat::None)
        || opts.json
        || opts.vimgrep
        || opts.stats
        || opts.passthru
        || opts.crlf
        || color
        || use_heading(opts)
        || opts.null_sep
        || opts.column
        || opts.byte_offset
        || opts.replace.is_some()
        || opts.max_columns.is_some()
        || !matches!(opts.mode, Mode::Lines)
    {
        return false;
    }
    match e {
        Engine::Literal { needle, .. } => !needle.is_empty(),
        Engine::Literals {
            has_empty, plan, ..
        } => !*has_empty && plan.min_len > 0,
        Engine::Regex { min_one, .. } => *min_one,
        Engine::Pcre { .. } => false,
    }
}

/// Whether `search_file` should stream 64 KiB chunks immediately instead of buffering up to `HUGE`
/// before checking for the first match (matching ripgrep's 64 KiB read/NUL buffer).
#[inline]
pub fn is_early_stream(opts: &Options, shape: Shape) -> bool {
    let passthru_on = opts.passthru && (matches!(opts.mode, Mode::Lines) || opts.json);
    // `--null-data` records can hold newlines, so no 64 KiB line block is a record: it reads whole.
    if opts.null_data
        || opts.multiline
        || opts.json
        || opts.stats
        || passthru_on
        || matches!(shape, Shape::Context)
    {
        return false;
    }
    if opts.quiet || matches!(opts.mode, Mode::List) || matches!(opts.mode, Mode::FilesWithoutMatch)
    {
        return true;
    }
    if matches!(opts.mode, Mode::Lines) {
        match opts.limit {
            Some(lim) => lim == 1,
            None => false,
        }
    } else {
        false
    }
}

/// Whether `opts` prints a total count per file (`-c` or `--count-matches`).
#[inline]
pub fn is_count_mode(opts: &Options) -> bool {
    matches!(opts.mode, Mode::Count) || matches!(opts.mode, Mode::CountMatches)
}

/// Whether binary files converted via NUL-to-NL must scan the whole file for accurate counts/records.
#[inline]
pub fn binary_scans_full(opts: &Options) -> bool {
    opts.json
        || is_count_mode(opts)
        || (opts.stats
            && (matches!(opts.mode, Mode::List) || matches!(opts.mode, Mode::FilesWithoutMatch)))
}

/// The count printed for `-c` (`matched_lines`, or `matches` with `-o`) or `--count-matches`
/// (`matches`, or `matched_lines` under `-v` where each inverted line counts as 1).
#[inline]
pub fn count_value_for(opts: &Options, matched_lines: usize, matches: usize) -> usize {
    if opts.invert {
        matched_lines
    } else if matches!(opts.mode, Mode::CountMatches) || opts.only_matching {
        matches
    } else {
        matched_lines
    }
}

/// Emits the summary line for `-c`, `--count-matches`, `-l`, or `--files-without-match`, returning
/// whether the file counts as a match for exit-code purposes.
pub fn emit_summary_mode(
    sink: &mut Vec<u8>,
    path: &[u8],
    opts: &Options,
    shape: Shape,
    matched_lines: usize,
    matches: usize,
    color: bool,
) -> bool {
    if matches!(opts.mode, Mode::FilesWithoutMatch) {
        if matched_lines == 0 && !budget_spent(opts.limit) {
            if !matches!(shape, Shape::Quiet) {
                push_path(sink, path, opts, color);
            }
            return true;
        }
        return false;
    }
    if !matches!(shape, Shape::Quiet) {
        if is_count_mode(opts) && (matched_lines > 0 || opts.include_zero) {
            push_count(
                sink,
                path,
                count_value_for(opts, matched_lines, matches),
                opts,
                color,
            );
        } else if matched_lines > 0 && matches!(opts.mode, Mode::List) {
            push_path(sink, path, opts, color);
        }
    }
    matched_lines > 0
}

/// The `-m` budget a file is scanned under: `-q`, `-l`, and `--files-without-match` need only the
/// first hit, except `--files-without-match` (including `-q`) when `late_nul_named(opts, .Walked)`
/// holds (so a later NUL-bearing delivered line in a walked file still triggers a binary quit and
/// flips the exit code to 0, keeping the caller's `-m` limit). Because `file_limit` takes only
/// `opts`, that exception also applies to explicit files and stdin under the same flags (same
/// output, matching ripgrep's `SummaryKind::quit_early`, which excludes `--files-without-match`
/// regardless of origin). `--files` never reaches this.
pub fn file_limit(opts: &Options) -> Option<usize> {
    if budget_spent(opts.limit) {
        Some(0)
    } else if !opts.stats
        && !opts.json
        && (opts.quiet
            || matches!(opts.mode, Mode::List)
            || matches!(opts.mode, Mode::FilesWithoutMatch))
        && !(matches!(opts.mode, Mode::FilesWithoutMatch)
            && late_nul_named(opts, PathOrigin::Walked))
    {
        Some(1)
    } else {
        opts.limit
    }
}

/// Replaces every NUL byte in `buf[from..]` with `\n`, matching ripgrep's `BinaryDetection::convert(0)`.
/// A fully zero-filled 32-byte block is rewritten in one pass, so the NUL runs that fill a large
/// binary file's tail cost one `find_nul_range` round trip per run instead of per byte.
pub fn replace_nul_with_nl(buf: &mut [u8], from: usize) {
    let n = buf.len();
    let mut at = from;
    while at < n {
        if at + 32 <= n {
            let blk = U8x32::load(&buf[..], at);
            if blk.eq(0).bitmask() == 0xffff_ffff {
                let mut _run = &mut buf[at..at + 32];
                let mut k: usize = 0;
                while k < 32 {
                    _run[k] = NL;
                    k += 1;
                }
                at += 32;
                continue;
            }
        }
        let pos = find_nul_range(&buf[..], at, n);
        if pos >= n {
            break;
        }
        let mut _sl = &mut buf[pos..pos + 1];
        _sl[0] = NL;
        at = pos + 1;
    }
}

/// Checks whether any line in the already-decoded `carry` prefix or the remainder of `fd`
/// (decoded through `tc`) matches `e` under ripgrep's `BinaryDetection::convert(0)`.
pub fn fd_has_match_tc(
    opts: &Options,
    e: &Engine,
    fd: &os::Fd,
    tc: &mut Transcoder,
    carry: &mut Vec<u8>,
) -> Result<(bool, usize), os::Errno> {
    let one: Option<usize> = Some(1);
    let mut raw = if tc.needs_decode() {
        Vec::with_capacity(READ_BLOCK)
    } else {
        Vec::new()
    };
    let mut searched: usize = 0;
    let mut from: usize = 0;
    if !carry.is_empty() {
        replace_nul_with_nl(carry, 0);
    }
    loop {
        let cut = last_line_end(&carry[..], from);
        if cut > 0 {
            searched += cut;
            if count_block(&carry[..cut], opts, e, one)? > 0 {
                carry.clear();
                return Ok((true, searched));
            }
            carry.drain(..cut);
        }
        from = carry.len();
        let prev = carry.len();
        let eof = tc.read_decoded(fd, READ_BLOCK, &mut raw, carry)?;
        if carry.len() > prev {
            replace_nul_with_nl(carry, prev);
        }
        if eof {
            if !carry.is_empty() {
                searched += carry.len();
                let hit = count_block(&carry[..], opts, e, one)? > 0;
                carry.clear();
                return Ok((hit, searched));
            }
            return Ok((false, searched));
        }
    }
}

/// Emits the binary-file match record for an explicit CLI binary file when a match is found.
pub fn emit_explicit_binary_hit(
    path: &[u8],
    opts: &Options,
    color: bool,
    shape: Shape,
    at: usize,
    searched: usize,
    sink: &mut Vec<u8>,
) -> FileHit {
    if matches!(opts.mode, Mode::FilesWithoutMatch) {
        return FileHit {
            matched: false,
            matched_lines: 1,
            matches: 1,
            searched,
            bytes_printed: 0,
            elapsed_ns: 0,
        };
    }
    let mut bp: usize = 0;
    if !matches!(shape, Shape::Quiet) {
        if opts.json {
            let jpath_1 = json_path(path, opts);
            json_begin(sink, &jpath_1[..]);
            let jpath_2 = json_path(path, opts);
            json_end_stats(sink, &jpath_2[..], searched, 0, 0, Some(at), 0, 0, true);
        } else if matches!(opts.mode, Mode::List) {
            push_path(sink, path, opts, color);
        } else if is_count_mode(opts) {
            push_count(sink, path, 1, opts, color);
        } else {
            let b0: usize = if opts.stats { sink.len() } else { 0 };
            let mut fmt = fmt_for(opts, color);
            fmt.show_path = opts.with_filename;
            let shown = shown_path_bytes(path, opts.path_separator);
            push_binary_notice(sink, &shown[..], fmt, BinaryNotice::Matches, at);
            if opts.stats {
                bp = stats_visible_len(&sink[b0..sink.len()], color);
            }
        }
    }
    FileHit {
        matched: true,
        matched_lines: 1,
        matches: 1,
        searched,
        bytes_printed: bp,
        elapsed_ns: 0,
    }
}

/// Emits `path` for an explicit binary file that had no matches under `--files-without-match`.
pub fn emit_explicit_binary_miss(
    path: &[u8],
    opts: &Options,
    color: bool,
    shape: Shape,
    searched: usize,
    sink: &mut Vec<u8>,
) -> FileHit {
    if matches!(opts.mode, Mode::FilesWithoutMatch) {
        if !matches!(shape, Shape::Quiet) {
            push_path(sink, path, opts, color);
        }
        return FileHit {
            matched: true,
            matched_lines: 0,
            matches: 0,
            searched,
            bytes_printed: 0,
            elapsed_ns: 0,
        };
    }
    FileHit {
        matched: false,
        matched_lines: 0,
        matches: 0,
        searched,
        bytes_printed: 0,
        elapsed_ns: 0,
    }
}

/// Searches an already-opened explicit or `--binary`/`-uuu` file whose first NUL lies at `at`.
/// In `--json` and `-c`/`--count-matches` modes, scans the whole file past NUL (recording
/// `binary_offset: Some(at)`) to match `rg 15.2.0`. In human/list/quiet modes, emits no raw NUL bytes.
/// Checks whether any line in `fd` (starting at byte 0, transcoding BOM / `-E` encodings) matches
/// `e` under ripgrep's `BinaryDetection::convert(0)` without emitting raw binary bytes.
pub fn fd_has_match_from_start(
    opts: &Options,
    e: &Engine,
    fd: &os::Fd,
    carry: &mut Vec<u8>,
) -> Result<(bool, usize), os::Errno> {
    carry.clear();
    let mut raw = Vec::with_capacity(READ_BLOCK);
    let first = read_append(fd, &mut raw, READ_BLOCK, READ_BLOCK)?;
    if first == 0 {
        return Ok((false, 0));
    }
    let (tc0, bskip) = Transcoder::sniff(opts.encoding, &raw[..]);
    let mut tc = tc0;
    let rv = &raw[..];
    if rv.len() > bskip {
        tc.decode_chunk(&rv[bskip..], false, carry);
    }
    fd_has_match_tc(opts, e, fd, &mut tc, carry)
}

/// How an explicit binary buffer treats NUL bytes when checking its first line under
/// `-B`/`-C`/`--passthru`: mapped slices search the raw first line up to `\n`, while buffered
/// reads convert NUL to `\n` (so a leading NUL forms an empty first line).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BinaryFirstLine {
    Mapped,
    Buffered { nul_lim: usize },
}

/// Whether an explicit binary buffer starting at file offset `base` matches on its first line
/// before `-B`/`-C`/`--passthru` emits a preceding context line and stops without a notice.
/// For `.Buffered`, `nul_lim` is the first NUL offset within `buf`, clamped to `buf.len()`.
pub fn binary_first_line_matches(
    buf: &[u8],
    base: usize,
    mode: BinaryFirstLine,
    opts: &Options,
    e: &Engine,
) -> Result<bool, os::Errno> {
    if opts.before > 0 && base > 0 {
        return Ok(false);
    }
    match mode {
        BinaryFirstLine::Mapped => {
            if buf.is_empty() {
                return Ok(false);
            }
            let nl = find_byte(buf, 0, buf.len(), NL);
            let end: usize = if nl < buf.len() { nl + 1 } else { buf.len() };
            Ok(count_block(&buf[..end], opts, e, Some(1))? > 0)
        }
        BinaryFirstLine::Buffered { nul_lim } => {
            if nul_lim == 0 {
                return Ok(!buf.is_empty()
                    && buf[0] == 0
                    && count_block(b"\n", opts, e, Some(1))? > 0);
            }
            let nl = find_byte(buf, 0, nul_lim, NL);
            let end: usize = if nl < nul_lim { nl + 1 } else { nul_lim };
            Ok(count_block(&buf[..end], opts, e, Some(1))? > 0)
        }
    }
}

/// Checks line 1 of an explicit binary `fd` via `binary_first_line_matches`, reusing
/// `can_map_encoding` and `named_read` on the raw 4-byte file head (not `scratch`, which may
/// already have a UTF-8 BOM stripped or UTF-16 decoded) so BOM-bearing and `-E` files stay on the
/// buffered path. When mapped and `scratch` does not yet hold `\n`, maps the full file (falling
/// back to `.Buffered` if mapping fails).
pub fn binary_fd_first_line_matches(
    fd: &os::Fd,
    scratch: &[u8],
    lim: usize,
    shape: Shape,
    opts: &Options,
    e: &Engine,
) -> Result<bool, os::Errno> {
    let reg_size: usize = if matches!(opts.mmap, MmapMode::Always) && can_map_encoding(opts) {
        os::regular_file_size(fd)
    } else {
        0
    };
    let use_mapped = if reg_size > 0 && fd.lseek(0, os::SEEK_SET).is_ok() {
        let mut head = Vec::with_capacity(4);
        let _ = read_append(fd, &mut head, 4, 4)?;
        matches!(
            named_read(opts, PathOrigin::Explicit, shape, &head[..]),
            NamedRead::Mapped
        )
    } else {
        false
    };
    if use_mapped
        && reg_size > scratch.len()
        && find_byte(scratch, 0, scratch.len(), NL) == scratch.len()
    {
        let mapped: Option<ReadMap> = (|| -> Result<Option<ReadMap>, os::Errno> {
            Ok(Some(os::mmap_ro_fd(fd.borrow(), reg_size)?))
        })()
        .unwrap_or(None);
        if let Some(map) = mapped {
            return binary_first_line_matches(map.view_of(), 0, BinaryFirstLine::Mapped, opts, e);
        }
        return binary_first_line_matches(
            scratch,
            0,
            BinaryFirstLine::Buffered { nul_lim: lim },
            opts,
            e,
        );
    }
    let line_mode = if use_mapped {
        BinaryFirstLine::Mapped
    } else {
        BinaryFirstLine::Buffered { nul_lim: lim }
    };
    binary_first_line_matches(scratch, 0, line_mode, opts, e)
}

pub fn search_binary_fd(
    path: &[u8],
    opts: &Options,
    e: &Engine,
    color: bool,
    shape: Shape,
    at: usize,
    fd: &os::Fd,
    scratch: &mut Vec<u8>,
    sink: &mut Vec<u8>,
    ctx: &mut Ctx,
    sink_mode: SinkMode,
) -> Result<FileHit, SearchError> {
    if budget_spent(opts.limit) {
        scratch.clear();
        return Ok(no_hit());
    }
    if opts.multiline {
        return search_multiline_binary_fd(
            path, opts, e, color, shape, at, fd, scratch, sink, ctx, sink_mode,
        );
    }
    if binary_scans_full(opts) {
        scratch.clear();
        let _ = fd.lseek(0, os::SEEK_SET).ok();
        let start_ns: usize = if opts.json || opts.stats {
            perf::now_ns()
        } else {
            0
        };
        let paint = make_paint(path, opts, color, shape);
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
            binary_offset: Some(at),
            bytes_printed: 0,
            start_ns,
            last_match_end: 0,
            keep_summary_after: false,
        };
        return huge_search_serial_from(
            path,
            opts,
            e,
            init_st,
            scratch,
            sink,
            ctx,
            &paint,
            shape,
            fd,
            0,
            PathOrigin::Explicit,
            CHUNK,
            sink_mode,
        );
    }
    if !opts.quiet && matches!(opts.mode, Mode::Lines) && (opts.before > 0 || opts.passthru) {
        // `-B`/`-C`/`--passthru` on an explicit binary buffer stops on the first context line
        // before any match: only line 1 can report `binary file matches`. Mapped regular files
        // search the raw first line up to `\n` (so `a\x00HIT\n` matches `HIT`); buffered reads
        // convert NUL to `\n` (so `\x00HIT\n` matches `^$` and misses `HIT`). Summary modes emit
        // no context.
        let lim: usize = if at < scratch.len() {
            at
        } else {
            scratch.len()
        };
        let hit = binary_fd_first_line_matches(fd, &scratch[..], lim, shape, opts, e)?;
        scratch.clear();
        if hit {
            return Ok(emit_explicit_binary_hit(
                path, opts, color, shape, at, lim, sink,
            ));
        }
        return Ok(emit_explicit_binary_miss(
            path, opts, color, shape, lim, sink,
        ));
    }
    if !scratch.is_empty() {
        replace_nul_with_nl(scratch, 0);
        let one: Option<usize> = Some(1);
        let cut = last_line_end(&scratch[..], 0);
        if cut > 0 && count_block(&scratch[..cut], opts, e, one)? > 0 {
            scratch.clear();
            let searched: usize = if cut > at { at } else { cut };
            return Ok(emit_explicit_binary_hit(
                path, opts, color, shape, at, searched, sink,
            ));
        }
    }
    scratch.clear();
    let _ = fd.lseek(0, os::SEEK_SET).ok();
    let res = fd_has_match_from_start(opts, e, fd, scratch)?;
    // ripgrep reports the pre-NUL prefix as searched: the scan stops at the first NUL.
    let searched: usize = if res.1 > at { at } else { res.1 };
    if res.0 {
        Ok(emit_explicit_binary_hit(
            path, opts, color, shape, at, searched, sink,
        ))
    } else {
        Ok(emit_explicit_binary_miss(
            path, opts, color, shape, searched, sink,
        ))
    }
}

/// Whether a walked file with a NUL at `at` may still have complete lines to report before
/// ripgrep skips the first 64 KiB buffer. Streamed files begin with a `BOM_PEEK`-byte read to
/// inspect for a BOM. Only lines inside its decoded output (`peek_len`) precede the next read.
/// `--mmap` skips that initial read, later NULs keep the 64 KiB cutoff
/// (`finish_huge_nul`), and `-c`/`--count-matches`, `--passthru`, `-U`, and `--files-without-match`
/// stay skipped.
#[inline]
pub fn reports_walked_binary_prefix(opts: &Options, at: usize, peek_len: usize) -> bool {
    peek_len > 0
        && at >= peek_len
        && at < READ_BLOCK
        && !matches!(opts.mmap, MmapMode::Always)
        && !opts.multiline
        && !opts.passthru
        && !is_count_mode(opts)
        && !matches!(opts.mode, Mode::FilesWithoutMatch)
}

/// Searches the complete lines in a walked file's decoded BOM probe before stopping on
/// the NUL at `at` with `WARNING: stopped searching binary file after match`. `--json` reports the
/// searched prefix as `bytes_searched` and `binary_offset: at`. `fd` stays owned by the caller.
pub fn search_walked_binary_prefix_fd(
    path: &[u8],
    opts: &Options,
    e: &Engine,
    color: bool,
    shape: Shape,
    at: usize,
    peek_len: usize,
    fd: &os::Fd,
    scratch: &mut Vec<u8>,
    sink: &mut Vec<u8>,
    ctx: &mut Ctx,
    sink_mode: SinkMode,
) -> Result<FileHit, SearchError> {
    if line_begin(&scratch[..], peek_len) == 0 {
        scratch.clear();
        return Ok(no_hit());
    }
    let paint = make_paint(path, opts, color, shape);
    let start_ns: usize = if opts.json || opts.stats {
        perf::now_ns()
    } else {
        0
    };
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
        binary_offset: Some(at),
        bytes_printed: 0,
        start_ns,
        last_match_end: 0,
        keep_summary_after: false,
    };
    let mut tc = Transcoder::passthrough();
    tc.peek_len = peek_len;
    finish_stream_binary(
        path,
        opts,
        e,
        PathOrigin::Walked,
        at,
        &mut tc,
        &mut st,
        scratch,
        sink,
        ctx,
        &paint,
        shape,
        fd,
        sink_mode,
    )
}

/// Ends a named file's search before its binary part when the `-m` budget ran out in the text
/// before it: ripgrep stops there, never reaching the NUL, so no notice prints.
pub fn finish_before_binary(
    path: &[u8],
    opts: &Options,
    e: &Engine,
    st: &mut StreamState,
    sink: &mut Vec<u8>,
    ctx: &mut Ctx,
    paint: &Paint,
    shape: Shape,
    sink_mode: SinkMode,
) -> Result<Option<FileHit>, SearchError> {
    if let Some(left) = st.remaining {
        let passthru_on = opts.passthru && (matches!(opts.mode, Mode::Lines) || opts.json);
        if left == 0 && st.stop_line == 0 && (!passthru_on || budget_spent(opts.limit)) {
            st.done = true;
        }
    }
    if !st.done {
        return Ok(None);
    }
    st.binary_offset = None;
    Ok(Some(finish_stream_ok(
        path, opts, e, *st, st.base, sink, ctx, paint, shape, sink_mode,
    )?))
}

/// Opens `path` and searches its decoded BOM probe (see `search_walked_binary_prefix_fd`).
pub fn search_walked_binary_prefix(
    path: &[u8],
    opts: &Options,
    e: &Engine,
    color: bool,
    shape: Shape,
    at: usize,
    peek_len: usize,
    scratch: &mut Vec<u8>,
    sink: &mut Vec<u8>,
    ctx: &mut Ctx,
    sink_mode: SinkMode,
) -> Result<FileHit, SearchError> {
    let fd = open_read_bytes(path)?;

    search_walked_binary_prefix_fd(
        path, opts, e, color, shape, at, peek_len, &fd, scratch, sink, ctx, sink_mode,
    )
}

/// Searches an explicit CLI file that contained a NUL at `at`: reports full counts/`--json` match
/// records past NUL, or ripgrep's `binary file matches` notice without dumping raw binary bytes.
pub fn search_binary_explicit(
    path: &[u8],
    opts: &Options,
    e: &Engine,
    color: bool,
    shape: Shape,
    at: usize,
    scratch: &mut Vec<u8>,
    sink: &mut Vec<u8>,
    ctx: &mut Ctx,
    sink_mode: SinkMode,
) -> Result<FileHit, SearchError> {
    if budget_spent(opts.limit) {
        scratch.clear();
        return Ok(no_hit());
    }
    let fd = open_read_bytes(path)?;

    search_binary_fd(
        path, opts, e, color, shape, at, &fd, scratch, sink, ctx, sink_mode,
    )
}

/// Streams `path` in 64 KiB (`READ_BLOCK`) chunks with ripgrep's NUL-after-match semantics.
/// When the first 64 KiB block has neither a match nor a NUL and `size >= PAR_HUGE_MIN` with
/// `-j > 1`, upgrades cleanly to parallel `pread` range scanning.
pub fn stream_file_64k(
    path: &[u8],
    opts: &Options,
    e: &Engine,
    color: bool,
    origin: PathOrigin,
    shape: Shape,
    scratch: &mut Vec<u8>,
    sink: &mut Vec<u8>,
    ctx: &mut Ctx,
    sink_mode: SinkMode,
) -> Result<FileHit, SearchError> {
    if budget_spent(opts.limit) {
        scratch.clear();
        return Ok(no_hit());
    }
    if scratch.capacity() > READ_BLOCK {
        *scratch = Vec::with_capacity(READ_BLOCK);
    } else {
        scratch.clear();
    }
    let raw_fd = os::into_raw(open_read_bytes(path)?);
    let fd = os::from_raw(raw_fd);

    let paint = make_paint(path, opts, color, shape);
    let workers = par_threads(opts.threads);
    if !matches!(sink_mode, SinkMode::LineFlush) {
        let size = os::regular_file_size(&fd);
        if size >= PAR_HUGE_MIN {
            let sf_w = single_file_workers(opts, workers, size, e);
            let bool_skip_nul = matches!(huge_nul_skip(opts, origin, e), NulSkip::Verdict);
            let got = read_append(&fd, scratch, READ_BLOCK, READ_BLOCK)?;
            let has_bom = !matches!(
                resolve_head_encoding(opts.encoding, &scratch[..]).0,
                BomKind::None
            );
            let has_nul = has_bom || (!opts.text && find_nul_range(&scratch[..], 0, got) < got);
            if !has_nul {
                let cut = last_line_end(&scratch[..], 0);
                if cut == 0
                    && got == READ_BLOCK
                    && size <= MMAP_LONGLINE_MAX
                    && let Some(hit) = try_search_huge_mapped(
                        path, opts, e, raw_fd, size, got, sink, ctx, &paint, shape, sink_mode,
                    )?
                {
                    scratch.clear();
                    return Ok(hit);
                }
                if sf_w > 1
                    && !opts.passthru
                    && !matches!(shape, Shape::Context)
                    && opts.limit.is_none()
                {
                    let early_hit = cut > 0 && count_block(&scratch[..cut], opts, e, Some(1))? > 0;
                    if !early_hit {
                        scratch.clear();
                        return huge_search_par(
                            path, opts, e, sf_w, origin, scratch, sink, ctx, &paint, shape, &fd,
                            raw_fd, size, sink_mode,
                        );
                    }
                }
            }
            if sf_w <= 1 && bool_skip_nul && !has_bom {
                return huge_search_serial(
                    path, opts, e, scratch, sink, ctx, &paint, shape, &fd, size, origin, CHUNK,
                    sink_mode,
                );
            }
            let _ = fd.lseek(0, os::SEEK_SET)?;
            scratch.clear();
        }
    }
    // A named regular file's size lets a NUL past 64 KiB take ripgrep's verdict (`finish_late_nul`).
    let late_size: usize = if late_nul_named(opts, origin) {
        os::regular_file_size(&fd)
    } else {
        0
    };
    huge_search_serial(
        path, opts, e, scratch, sink, ctx, &paint, shape, &fd, late_size, origin, READ_BLOCK,
        sink_mode,
    )
}

/// Searches explicit medium whole-buffered file (`512 KiB .. HUGE`) across `workers` when `engine_wants_par`.
pub fn search_medium_par(
    path: &[u8],
    opts: &Options,
    e: &Engine,
    workers: usize,
    color: bool,
    data: &[u8],
    sink: &mut Vec<u8>,
    ctx: &mut Ctx,
    paint: &Paint,
    shape: Shape,
    sink_mode: SinkMode,
) -> Result<FileHit, SearchError> {
    let start_ns: usize = if opts.json || opts.stats {
        perf::now_ns()
    } else {
        0
    };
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
        start_ns,
        last_match_end: 0,
        keep_summary_after: false,
    };
    let prev_started = st.started;
    let parts = stream_window_par(
        path,
        opts,
        e,
        workers,
        &mut st,
        sink,
        heading_gap(ctx.printed_any),
        color,
        shape,
        data,
    )?;
    if !prev_started && st.started && use_heading(opts) {
        ctx.printed_any = true;
    }
    for k in 0..parts.len() {
        if parts[k].is_empty() {
            continue;
        }
        if opts.json || opts.stats {
            st.bytes_printed += stats_visible_len(&parts[k][..], color && !opts.json);
        }
        if matches!(sink_mode, SinkMode::Flush) {
            write_bytes(sink, &parts[k][..])?;
        } else {
            sink.extend_from_slice(&parts[k][..]);
        }
    }
    finish_stream_ok(
        path,
        opts,
        e,
        st,
        data.len(),
        sink,
        ctx,
        paint,
        shape,
        sink_mode,
    )
}

/// Appends everything `fd` still holds to `into` (one `READ_BLOCK` read per round trip).
pub fn read_to_eof(fd: &os::Fd, into: &mut Vec<u8>) -> Result<(), os::Errno> {
    loop {
        if os::read_from_fd(into, fd, READ_BLOCK)? == 0 {
            return Ok(());
        }
    }
}

/// One `--null-data` file: NUL ends a record, so a record may hold any number of newlines and no
/// 64 KiB block is a record boundary. `huge_search_serial`'s record-aware scan holds an
/// unterminated record in `carry` and streams every finished one, so `/dev/zero`, a pipe or a
/// multi-gigabyte file never grows memory to the file's size, while each record's own bytes print
/// unchanged and its inner newlines stay inside the record.
pub fn search_file_null_data(
    path: &[u8],
    opts: &Options,
    e: &Engine,
    color: bool,
    scratch: &mut Vec<u8>,
    sink: &mut Vec<u8>,
    ctx: &mut Ctx,
    sink_mode: SinkMode,
) -> Result<FileHit, SearchError> {
    if budget_spent(opts.limit) {
        return Ok(no_hit());
    }
    // A record's NUL is a terminator, never a binary marker; `\r` and `-U` mean nothing across records.
    let mut o = copy_options(opts);
    o.crlf = false;
    o.text = true;
    let shape = file_shape(&o);
    let paint = make_paint(path, &o, color, shape);
    scratch.clear();
    let fd = open_read_bytes(path)?;

    huge_search_serial(
        path,
        &o,
        e,
        scratch,
        sink,
        ctx,
        &paint,
        shape,
        &fd,
        os::regular_file_size(&fd),
        PathOrigin::Explicit,
        READ_BLOCK,
        sink_mode,
    )
}

/// The binary verdict for bytes nobody NUL-scanned (`-z` decodes into memory, not through
/// `read_lean`): an explicit file reports ripgrep's `binary file matches` notice — or its counts,
/// `-l` path, JSON records — and never its raw NULs; a walked file and `-z` stdin are skipped,
/// exactly as `rg -z` treats them.
pub fn finish_zip_binary(
    path: &[u8],
    opts: &Options,
    e: &Engine,
    color: bool,
    shape: Shape,
    data: &[u8],
    origin: PathOrigin,
    sink: &mut Vec<u8>,
    ctx: &mut Ctx,
    sink_mode: SinkMode,
    start_ns: usize,
) -> Result<FileHit, SearchError> {
    if !matches!(origin, PathOrigin::Explicit) {
        return Ok(skipped_binary_hit(opts));
    }
    let at = find_nul(data);
    if binary_scans_full(opts) {
        // A full `-c`/`--count-matches`/`--json` scan keeps raw NULs as line content, exactly like
        // `huge_search_serial_from` for a plain explicit binary file: only `\n` breaks a line,
        // `binary_offset` reports the first NUL, and every match past it is counted.
        let paint = make_paint(path, opts, color, shape);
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
            binary_offset: Some(at),
            bytes_printed: 0,
            start_ns,
            last_match_end: 0,
            keep_summary_after: false,
        };
        stream_part(path, opts, e, &mut st, sink, ctx, &paint, shape, data)?;
        return finish_stream_ok(
            path,
            opts,
            e,
            st,
            data.len(),
            sink,
            ctx,
            &paint,
            shape,
            sink_mode,
        );
    }
    // `BinaryDetection::convert(0)` reads the first NUL as a line break, so one match still answers
    // `-l`/`-q`/the human notice without ever printing the raw bytes.
    let mut buf = Vec::with_capacity(data.len());
    buf.extend_from_slice(data);
    replace_nul_with_nl(&mut buf, 0);
    let one: Option<usize> = Some(1);
    if count_block(&buf[..], opts, e, one)? > 0 {
        Ok(emit_explicit_binary_hit(
            path,
            opts,
            color,
            shape,
            at,
            buf.len(),
            sink,
        ))
    } else {
        Ok(emit_explicit_binary_miss(
            path,
            opts,
            color,
            shape,
            buf.len(),
            sink,
        ))
    }
}

/// The search half of `-z`: the decoded bytes go through the plain slice matcher, so `-n`, `-l`,
/// `-c`, `--json`, `--stats`, `-v`, `-A/-B/-C`, `--null-data` and `-P` apply unchanged.
pub fn finish_zip_search(
    path: &[u8],
    opts: &Options,
    e: &Engine,
    color: bool,
    shape: Shape,
    data: &[u8],
    origin: PathOrigin,
    sink: &mut Vec<u8>,
    ctx: &mut Ctx,
    sink_mode: SinkMode,
    start_ns: usize,
) -> Result<FileHit, SearchError> {
    let paint = make_paint(path, opts, color, shape);
    // Explicit roots bypass `search_file`'s per-file reset, so a compressed file must start its
    // own `-A/-B/-C` window or the previous file's context leaks into it.
    if matches!(shape, Shape::Context) {
        ctx.begin_file();
    }
    // The decoded bytes were never NUL-scanned the way `read_lean` scans a plain file, so the
    // binary verdict is taken here: no raw NUL dump from `-z`.
    if !opts.text && is_binary(data) {
        return finish_zip_binary(
            path, opts, e, color, shape, data, origin, sink, ctx, sink_mode, start_ns,
        );
    }
    let mut hit = search_slice_live(
        path,
        opts,
        e,
        color,
        data,
        BinaryCheck::Needed,
        sink,
        ctx,
        &paint,
        shape,
        sink_mode,
    )?;
    if opts.json || opts.stats {
        hit.elapsed_ns = perf::now_ns() - start_ns;
    }
    if should_flush(sink_mode, sink.len()) {
        flush(sink)?;
    }
    Ok(hit)
}

/// Searches `path` without double-opening on `EACCES`/`ENOENT`. Streams 64 KiB chunks directly
/// for `-q`, `-l`, `--files-without-match`, and `-m1` (and any file whose first NUL byte falls
/// at or after `READ_BLOCK`) so binary NUL-after-match semantics match `rg 15.2.0` across modes.
/// A named file's NUL past 64 KiB follows how ripgrep reads that file (`finish_late_nul`).
pub fn search_file(
    path: &[u8],
    opts: &Options,
    e: &Engine,
    color: bool,
    origin: PathOrigin,
    scratch: &mut Vec<u8>,
    sink: &mut Vec<u8>,
    ctx: &mut Ctx,
    sink_mode: SinkMode,
) -> Result<FileHit, SearchError> {
    let shape = file_shape(opts);
    // A new file always starts a fresh context window. `--null-data` records can hold newlines, so
    // they are searched record by record inside `search_file_null_data`; this reset must happen
    // before that call, or `-A`/`-B`/`-C` carries the previous file's `last_match`/`last_printed`
    // into it (a missing or duplicated `--` between files).
    if matches!(shape, Shape::Context) {
        ctx.begin_file();
    }
    if opts.null_data {
        return search_file_null_data(path, opts, e, color, scratch, sink, ctx, sink_mode);
    }
    if is_early_stream(opts, shape) {
        return stream_file_64k(
            path, opts, e, color, origin, shape, scratch, sink, ctx, sink_mode,
        );
    }
    if scratch.capacity() < READ_BLOCK {
        *scratch = Vec::with_capacity(READ_BLOCK);
    }
    let load = read_lean(path, scratch, read_policy(opts));
    match load {
        Load::Binary {
            at,
            stream,
            peek_len,
        } => {
            let can_stream = stream || at >= READ_BLOCK;
            if at >= READ_BLOCK && late_nul_named(opts, origin) {
                let fd = open_read_bytes(path)?;

                let paint = make_paint(path, opts, color, shape);
                let start_ns: usize = if opts.json || opts.stats {
                    perf::now_ns()
                } else {
                    0
                };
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
                    start_ns,
                    last_match_end: 0,
                    keep_summary_after: false,
                };
                if let Some(hit) = finish_late_nul(
                    path, opts, e, at, &mut st, scratch, sink, ctx, &paint, shape, &fd, sink_mode,
                    origin,
                )? {
                    return Ok(hit);
                }
            }
            if treat_as_binary(opts, origin) {
                if can_stream && (!binary_scans_full(opts) || opts.multiline) {
                    stream_file_64k(
                        path, opts, e, color, origin, shape, scratch, sink, ctx, sink_mode,
                    )
                } else {
                    search_binary_explicit(
                        path, opts, e, color, shape, at, scratch, sink, ctx, sink_mode,
                    )
                }
            } else if matches!(opts.mode, Mode::FilesWithoutMatch) {
                Ok(skipped_binary_hit(opts))
            } else if can_stream {
                stream_file_64k(
                    path, opts, e, color, origin, shape, scratch, sink, ctx, sink_mode,
                )
            } else if reports_walked_binary_prefix(opts, at, peek_len) {
                search_walked_binary_prefix(
                    path, opts, e, color, shape, at, peek_len, scratch, sink, ctx, sink_mode,
                )
            } else {
                Ok(no_hit())
            }
        }
        Load::Failed { code } => Err(os::Errno { code }.into()),
        Load::Whole => {
            let workers = par_threads(opts.threads);
            if matches!(origin, PathOrigin::Explicit)
                && !opts.passthru
                && !(!matches!(sink_mode, SinkMode::Buffer) && (opts.json || opts.vimgrep))
                && workers > 1
                && scratch.len() >= 524288
                && !matches!(shape, Shape::Context)
                && !matches!(sink_mode, SinkMode::LineFlush)
                && opts.limit.is_none()
                && engine_wants_par(opts, e)
            {
                let paint = make_paint(path, opts, color, shape);
                return search_medium_par(
                    path,
                    opts,
                    e,
                    workers,
                    color,
                    &scratch[..],
                    sink,
                    ctx,
                    &paint,
                    shape,
                    sink_mode,
                );
            }
            if is_direct_human(opts, color, shape) || is_direct_only_match(opts, color, shape, e) {
                let data = &scratch[..];
                let limit: Option<usize> = file_limit(opts);
                let mut path_buf = display_path(path, opts.with_filename);
                let hh = scan_human_block_reuse(data, &mut path_buf, 1, opts, e, limit, sink)?;
                let searched: usize =
                    if hh.matched_lines > 0 && reached_limit(hh.matched_lines, limit) {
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
            let paint = make_paint(path, opts, color, shape);
            search_slice_live(
                path,
                opts,
                e,
                color,
                &scratch[..],
                BinaryCheck::Checked,
                sink,
                ctx,
                &paint,
                shape,
                sink_mode,
            )
        }
        Load::Huge { fd, size } => {
            let paint = make_paint(path, opts, color, shape);
            search_huge(
                path, opts, e, fd, size, origin, scratch, sink, ctx, &paint, shape, sink_mode,
            )
        }
        Load::HugeBom { fd, size, tc } => {
            let paint = make_paint(path, opts, color, shape);
            search_huge_bom(
                path, opts, e, tc, &fd, size, origin, scratch, sink, ctx, &paint, shape, sink_mode,
            )
        }
    }
}

/// Streams standard input (fd 0, never closed) as `<stdin>` with full-buffer NUL checking.
pub fn search_stdin(
    opts: &Options,
    e: &Engine,
    color: bool,
    scratch: &mut Vec<u8>,
    sink: &mut Vec<u8>,
    ctx: &mut Ctx,
    sink_mode: SinkMode,
) -> Result<FileHit, SearchError> {
    let path = "<stdin>".as_bytes();
    let shape = file_shape(opts);
    let paint = make_paint(path, opts, color, shape);
    if matches!(shape, Shape::Context) {
        ctx.begin_file();
    }
    scratch.clear();
    let fd0 = os::stdin_fd();
    if opts.null_data && !opts.search_zip {
        // `--null-data` on stdin streams through the record-aware serial loop: stdin may be
        // `/dev/zero` or a pipe, so reading it whole would grow memory without bound.
        let mut o = copy_options(opts);
        o.crlf = false;
        o.text = true;
        return huge_search_serial(
            path,
            &o,
            e,
            scratch,
            sink,
            ctx,
            &paint,
            shape,
            &fd0,
            0,
            PathOrigin::Explicit,
            READ_BLOCK,
            sink_mode,
        );
    }
    if opts.search_zip {
        // `-z` on stdin: stdin is not seekable, so it is read once and classified by magic alone.
        // gzip and zstd stream from that in-memory cursor and a tool-only format decodes through a
        // private temporary file, so the decoded output never has to fit in memory as one buffer.
        read_to_eof(&fd0, scratch)?;
        let mut head = Vec::with_capacity(16);
        let probe = scratch.len().min(16);
        for i in 0..probe {
            head.push(scratch[i]);
        }
        let kind = detect_compression(&head[..], b"-");
        if matches!(kind, Compression::None) {
            // `-z` stdin is binary-skipped, not noticed: that is what `rg -z` answers for a pipe.
            // Under `--null-data` a NUL is a record terminator, never a binary marker.
            if !opts.text && !opts.null_data && is_binary(&scratch[..]) {
                return Ok(skipped_binary_hit(opts));
            }
            let hit = search_slice_live(
                path,
                opts,
                e,
                color,
                &scratch[..],
                BinaryCheck::Needed,
                sink,
                ctx,
                &paint,
                shape,
                sink_mode,
            )?;
            if should_flush(sink_mode, sink.len()) {
                flush(sink)?;
            }
            return Ok(hit);
        }
        let bytes = std::mem::take(scratch);
        *scratch = Vec::new();
        return search_compressed_stdin(
            path,
            opts,
            e,
            color,
            shape,
            bytes,
            &head[..],
            sink,
            ctx,
            sink_mode,
        );
    }
    huge_search_serial(
        path,
        opts,
        e,
        scratch,
        sink,
        ctx,
        &paint,
        shape,
        &fd0,
        0,
        PathOrigin::Explicit,
        65536,
        sink_mode,
    )
}
