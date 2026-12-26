//! Streaming `-z`: every decoded 64 KiB chunk feeds the same `stream_part` / `finish_stream_ok`
//! loop a plain file uses, so a decompression bomb costs one chunk of memory instead of its whole
//! output, a late checksum/truncation failure still reports every match decoded before it, and
//! `-E`/BOM transcoding applies to the decoded bytes exactly as it does to a plain file.
use crate::*;

/// How a NUL byte in decoded output is treated: an explicit root takes ripgrep's binary verdict, a
/// walked file stops at its first NUL, and a piped `-z` stream is skipped like `rg -z` does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ZipBinary {
    Explicit,
    Walked,
    Skip,
}

/// One resumable decoded step; a decoder refusal is recorded in `err` as its `zip_err_code` so
/// the caller can flush the matches it already found before it reports the failure.
pub fn zip_next_step(
    s: &mut DecompressStream,
    chunk: &mut Vec<u8>,
    err: &mut Option<i32>,
) -> Result<Option<usize>, os::Errno> {
    Ok(match stream_next(s, chunk, STREAM_CHUNK) {
        Ok(v) => v,
        Err(StreamError::Errno(os::Errno { code })) => {
            return Err(os::Errno { code });
        }
        Err(StreamError::Decompress(DecompressError::BadMagic)) => {
            *err = Some(zip_err_code(DecompressError::BadMagic));
            None
        }
        Err(StreamError::Decompress(DecompressError::Corrupt)) => {
            *err = Some(zip_err_code(DecompressError::Corrupt));
            None
        }
        Err(StreamError::Decompress(DecompressError::Truncated)) => {
            *err = Some(zip_err_code(DecompressError::Truncated));
            None
        }
        Err(StreamError::Decompress(DecompressError::ChecksumMismatch)) => {
            *err = Some(zip_err_code(DecompressError::ChecksumMismatch));
            None
        }
        Err(StreamError::Decompress(DecompressError::OutputTooLarge)) => {
            *err = Some(zip_err_code(DecompressError::OutputTooLarge));
            None
        }
        Err(StreamError::Decompress(DecompressError::ToolMissing)) => {
            *err = Some(zip_err_code(DecompressError::ToolMissing));
            None
        }
        Err(StreamError::Decompress(DecompressError::ToolFailed)) => {
            *err = Some(zip_err_code(DecompressError::ToolFailed));
            None
        }
        Err(StreamError::Decompress(DecompressError::ToolRequired)) => {
            *err = Some(zip_err_code(DecompressError::ToolRequired));
            None
        }
    })
}

/// Searches one decoded stream: complete decoded lines go through `stream_part` as they arrive,
/// `carry` holds the incomplete tail, and `tc` applies `-E`/BOM decoding to the decoded bytes.
/// A decode failure after valid output finalizes the prefix first (exit 2 still reports it).
pub fn zip_stream_search(
    path: &[u8],
    opts: &Options,
    e: &Engine,
    color: bool,
    shape: Shape,
    bin_mode: ZipBinary,
    s: &mut DecompressStream,
    sink: &mut Vec<u8>,
    ctx: &mut Ctx,
    sink_mode: SinkMode,
    start_ns: usize,
) -> Result<FileHit, SearchError> {
    let paint = make_paint(path, opts, color, shape);
    if matches!(shape, Shape::Context) {
        ctx.begin_file();
    }
    let full_scan = binary_scans_full(opts);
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
    let mut carry = Vec::with_capacity(READ_BLOCK);
    let mut chunk = Vec::with_capacity(STREAM_CHUNK);
    let mut tc = Transcoder::passthrough();
    let mut sniffed = false;
    let mut walked_truncated = false;
    let mut binary_at: Option<usize> = None;
    let mut decode_err: Option<i32> = None;
    let mut from: usize = 0;
    let mut decoded: usize = 0;
    // Once an explicit binary stream hits its first NUL, a human/list/quiet scan keeps counting
    // matches but never prints another line: its output goes to this throwaway sink instead.
    let mut suppress = false;
    let mut drop_sink = Vec::new();
    let mut drop_ctx = Ctx::new(opts.before, opts.after);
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
        let cut = last_line_end(&carry[..], from);
        if cut > 0 {
            if suppress {
                {
                    let part = &carry[..];
                    stream_part(
                        path,
                        opts,
                        e,
                        &mut st,
                        &mut drop_sink,
                        &mut drop_ctx,
                        &paint,
                        shape,
                        &part[..cut],
                    )?;
                }
                drop_sink.clear();
            } else {
                {
                    let part = &carry[..];
                    stream_part(
                        path,
                        opts,
                        e,
                        &mut st,
                        sink,
                        ctx,
                        &paint,
                        shape,
                        &part[..cut],
                    )?;
                }
                if should_flush(sink_mode, sink.len()) {
                    flush(sink)?;
                }
            }
            carry.drain(..cut);
        }
        from = carry.len();
        if st.done {
            break;
        }
        chunk.clear();
        let step: Option<usize> = zip_next_step(s, &mut chunk, &mut decode_err)?;
        let got = chunk.len();
        if got > 0 {
            decoded += got;
            let prev = carry.len();
            if !sniffed {
                sniffed = true;
                let sniff = Transcoder::sniff(opts.encoding, &chunk[..got]);
                tc = sniff.0;
                let skip = sniff.1;
                if skip < got {
                    tc.decode_chunk(&chunk[skip..got], false, &mut carry);
                }
            } else {
                tc.decode_chunk(&chunk[..got], false, &mut carry);
            }
            if !opts.text {
                if binary_at.is_none() {
                    let nul = find_nul_range(&carry[..], prev, carry.len());
                    if nul < carry.len() {
                        let at = st.base + nul;
                        binary_at = Some(at);
                        st.binary_offset = Some(at);
                        if matches!(bin_mode, ZipBinary::Skip) {
                            carry.clear();
                            return Ok(skipped_binary_hit(opts));
                        }
                        if matches!(bin_mode, ZipBinary::Walked) {
                            // A walked binary file stops at its first NUL (BinaryDetection::quit):
                            // the complete decoded lines before it are searched, no raw NUL prints.
                            carry.truncate(nul);
                            walked_truncated = true;
                            break;
                        }
                        // An explicit full `-c`/`--count-matches`/`--json` scan keeps raw NULs
                        // as line content, exactly like a plain explicit binary file: only a
                        // newline breaks a line and every match past the first NUL counts. A
                        // human line/context, -l or -q scan never prints a post-NUL line: it keeps
                        // counting matches (NUL reads as a line break) so -l and the binary notice
                        // answer exactly as the plain-file path does.
                        if !full_scan {
                            suppress = true;
                            replace_nul_with_nl(&mut carry, prev);
                        }
                    }
                } else if !full_scan {
                    replace_nul_with_nl(&mut carry, prev);
                }
            }
        }
        if decode_err.is_some() {
            break;
        }
        if step.is_none() {
            break;
        }
    }
    // `-l` stops at its first match, but `-z` still runs the decoder to its end so a late
    // checksum/truncation failure is reported (exit 2) after the path was found.
    if st.done && matches!(opts.mode, Mode::List) && decode_err.is_none() {
        loop {
            chunk.clear();
            let step: Option<usize> = zip_next_step(s, &mut chunk, &mut decode_err)?;
            if decode_err.is_some() {
                break;
            }
            if step.is_none() {
                break;
            }
        }
    }
    if sniffed && !walked_truncated {
        tc.decode_chunk(&chunk[..0], true, &mut carry);
    }
    if !carry.is_empty() {
        if suppress {
            {
                let part = &carry[..];
                stream_part(
                    path,
                    opts,
                    e,
                    &mut st,
                    &mut drop_sink,
                    &mut drop_ctx,
                    &paint,
                    shape,
                    part,
                )?;
            }
            drop_sink.clear();
        } else {
            {
                let part = &carry[..];
                stream_part(path, opts, e, &mut st, sink, ctx, &paint, shape, part)?;
            }
            if should_flush(sink_mode, sink.len()) {
                flush(sink)?;
            }
        }
        carry.clear();
    }
    // A full binary scan searched the whole decoded document, which is what `rg -z` reports as
    // bytes_searched. The plain-file rule reports the first-NUL prefix, so a real budget stop
    // wins; otherwise `st.stopped` is the one field `hit_search` consults before the NUL offset.
    if full_scan && binary_at.is_some() && st.stopped.is_none() {
        st.stopped = Some(decoded);
    }
    let size: usize = if full_scan && binary_at.is_some() {
        decoded
    } else {
        st.base
    };
    let mut hit = finish_stream_ok(path, opts, e, st, size, sink, ctx, &paint, shape, sink_mode)?;
    if let Some(at) = binary_at
        && hit.matched_lines > 0
        && !opts.json
        && !opts.quiet
        && matches!(opts.mode, Mode::Lines)
    {
        let nb0: usize = if opts.stats { sink.len() } else { 0 };
        let mut fmt = fmt_for(opts, color);
        fmt.show_path = opts.with_filename;
        let notice = if matches!(bin_mode, ZipBinary::Walked) {
            BinaryNotice::StoppedAfterMatch
        } else {
            BinaryNotice::Matches
        };
        let notice_path = shown_path_bytes(path, opts.path_separator);
        push_binary_notice(sink, &notice_path[..], fmt, notice, at);
        if opts.stats {
            hit.bytes_printed += stats_visible_len(&sink[nb0..sink.len()], color);
        }
        if should_flush(sink_mode, sink.len()) {
            flush(sink)?;
        }
    }
    match decode_err {
        Some(code) => Err(os::Errno { code }.into()),
        None => Ok(hit),
    }
}

/// Hard decoded-output ceiling (128 MiB) for whole-document `-z` modes (`-U` / `--null-data`),
/// matching `std.sys.MAX_CAPTURE_BYTES` so a small high-ratio archive bomb fails cleanly with
/// `OutputTooLarge` instead of exhausting memory.
pub const ZIP_WHOLE_MAX_BYTES: usize = 134_217_728;

/// `--null-data` and `-U` need the whole decoded document, exactly as a plain file gets it: a
/// record may span any chunk and a multiline match may cross line boundaries, so the decoded bytes
/// are collected once (capped at `ZIP_WHOLE_MAX_BYTES`) and handed to `finish_zip_search`.
pub fn zip_whole_search(
    path: &[u8],
    opts: &Options,
    e: &Engine,
    color: bool,
    shape: Shape,
    origin: PathOrigin,
    s: &mut DecompressStream,
    sink: &mut Vec<u8>,
    ctx: &mut Ctx,
    sink_mode: SinkMode,
    start_ns: usize,
) -> Result<FileHit, SearchError> {
    let mut raw = Vec::with_capacity(READ_BLOCK);
    let mut chunk = Vec::with_capacity(STREAM_CHUNK);
    let mut decode_err: Option<i32> = None;
    let too_large_code = zip_err_code(DecompressError::OutputTooLarge);
    loop {
        chunk.clear();
        let step: Option<usize> = zip_next_step(s, &mut chunk, &mut decode_err)?;
        if !chunk.is_empty() {
            if chunk.len() > ZIP_WHOLE_MAX_BYTES || raw.len() > ZIP_WHOLE_MAX_BYTES - chunk.len() {
                return Err(os::Errno {
                    code: too_large_code,
                }
                .into());
            }
            raw.extend_from_slice(&chunk[..]);
        }
        if let Some(code) = decode_err {
            if code == too_large_code {
                return Err(os::Errno { code }.into());
            }
            break;
        }
        if step.is_none() {
            break;
        }
    }
    let data = zip_transcode_all(opts, raw);
    let hit = finish_zip_search(
        path,
        opts,
        e,
        color,
        shape,
        &data[..],
        origin,
        sink,
        ctx,
        sink_mode,
        start_ns,
    )?;
    match decode_err {
        Some(code) => Err(os::Errno { code }.into()),
        None => Ok(hit),
    }
}

/// Applies `-E`/BOM transcoding to a whole decoded buffer: sniff once, decode every chunk, flush.
pub fn zip_transcode_all(opts: &Options, raw: Vec<u8>) -> Vec<u8> {
    let total = raw.len();
    let mut out = Vec::with_capacity(total);
    let sniff = Transcoder::sniff(opts.encoding, &raw[..]);
    let mut tc = sniff.0;
    let skip = sniff.1;
    if skip < total {
        tc.decode_chunk(&raw[skip..total], false, &mut out);
    }
    tc.decode_chunk(&raw[..0], true, &mut out);
    out
}

/// `-z` on one explicit file: opens it, decodes one streaming pass and searches the decoded chunks.
/// `O_NONBLOCK` is a no-op on a regular file and keeps a planted FIFO from blocking this open
/// forever; the `fstat` below then refuses every non-regular root instead of decoding it.
pub fn search_compressed_path(
    path: &[u8],
    opts: &Options,
    e: &Engine,
    color: bool,
    shape: Shape,
    sink: &mut Vec<u8>,
    ctx: &mut Ctx,
    sink_mode: SinkMode,
) -> Result<FileHit, SearchError> {
    if budget_spent(opts.limit) {
        return Ok(no_hit());
    }
    let start_ns: usize = if opts.json || opts.stats {
        perf::now_ns()
    } else {
        0
    };
    let fd = open_bytes(path, os::O_RDONLY | os::O_NONBLOCK)?;

    let st = fd.fstat()?;
    if (sys::stat_mode(st) & 0xF000) != 0x8000 {
        return Err(os::Errno {
            code: ZIP_ERR_NOT_REGULAR,
        }
        .into());
    }
    let mut head = Vec::with_capacity(16);
    let _got = read_append(&fd, &mut head, 16, 16)?;
    let _ = fd.lseek(0, os::SEEK_SET).ok();
    let whole = opts.null_data || opts.multiline;
    let max_out: usize = if whole { ZIP_WHOLE_MAX_BYTES } else { 0 };
    let mut s = open_zip_stream_fd(fd.borrow(), &head[..], &path_lossy(path), max_out)?;

    if whole {
        return zip_whole_search(
            path,
            opts,
            e,
            color,
            shape,
            PathOrigin::Explicit,
            &mut s,
            sink,
            ctx,
            sink_mode,
            start_ns,
        );
    }
    zip_stream_search(
        path,
        opts,
        e,
        color,
        shape,
        ZipBinary::Explicit,
        &mut s,
        sink,
        ctx,
        sink_mode,
        start_ns,
    )
}

/// The walked variant: gzip/zstd decode in process and a tool-only format forks its tool through
/// the shareable `ProcSys` the worker provides for this call, so `.bz2`/`.xz`/`.lz4`/`.Z` decode
/// inside a walk too instead of being refused.
pub fn search_compressed_in_dir(
    path: &[u8],
    name: &[u8],
    opts: &Options,
    e: &Engine,
    color: bool,
    shape: Shape,
    fd: &os::Fd,
    sink: &mut Vec<u8>,
    ctx: &mut Ctx,
    sink_mode: SinkMode,
) -> Result<FileHit, SearchError> {
    if budget_spent(opts.limit) {
        return Ok(no_hit());
    }
    let start_ns: usize = if opts.json || opts.stats {
        perf::now_ns()
    } else {
        0
    };
    let mut head = Vec::with_capacity(16);
    let _got = read_append(fd, &mut head, 16, 16)?;
    let _ = fd.lseek(0, os::SEEK_SET).ok();
    let whole = opts.null_data || opts.multiline;
    let max_out: usize = if whole { ZIP_WHOLE_MAX_BYTES } else { 0 };
    let mut s = open_zip_stream_fd_worker(fd.borrow(), &head[..], &path_lossy(name), max_out)?;

    if whole {
        return zip_whole_search(
            path,
            opts,
            e,
            color,
            shape,
            PathOrigin::Walked,
            &mut s,
            sink,
            ctx,
            sink_mode,
            start_ns,
        );
    }
    zip_stream_search(
        path,
        opts,
        e,
        color,
        shape,
        ZipBinary::Walked,
        &mut s,
        sink,
        ctx,
        sink_mode,
        start_ns,
    )
}

/// `-z` on standard input: the pipe's bytes are already in memory, so gzip/zstd stream from that
/// cursor and a tool-only format streams its tool over a private temporary file. A binary pipe is
/// skipped, exactly as `rg -z` treats one.
pub fn search_compressed_stdin(
    path: &[u8],
    opts: &Options,
    e: &Engine,
    color: bool,
    shape: Shape,
    bytes: Vec<u8>,
    head: &[u8],
    sink: &mut Vec<u8>,
    ctx: &mut Ctx,
    sink_mode: SinkMode,
) -> Result<FileHit, SearchError> {
    let start_ns: usize = if opts.json || opts.stats {
        perf::now_ns()
    } else {
        0
    };
    let whole = opts.null_data || opts.multiline;
    let max_out: usize = if whole { ZIP_WHOLE_MAX_BYTES } else { 0 };
    let mut s = open_zip_stream_bytes(bytes, head, &path_lossy(path), max_out)?;

    if whole {
        return zip_whole_search(
            path,
            opts,
            e,
            color,
            shape,
            PathOrigin::Walked,
            &mut s,
            sink,
            ctx,
            sink_mode,
            start_ns,
        );
    }
    zip_stream_search(
        path,
        opts,
        e,
        color,
        shape,
        ZipBinary::Skip,
        &mut s,
        sink,
        ctx,
        sink_mode,
        start_ns,
    )
}
