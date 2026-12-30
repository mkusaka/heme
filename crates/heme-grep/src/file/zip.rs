//! `apps/bgrep/file/zip.blood`.
use crate::*;

/// How a NUL byte in decoded output is treated: an explicit root takes ripgrep's binary verdict, a
/// walked file stops at its first NUL, and a piped `-z` stream is skipped like `rg -z` does.
#[derive(Clone, Copy, Debug)]
pub enum ZipBinary {
Explicit,
Walked,
Skip,
}

/// One resumable decoded step; a decoder refusal is recorded in `err` as its [[zip_err_code]] so
/// the caller can flush the matches it already found before it reports the failure.
pub(crate) fn zip_next_step(s: &mut DecompressStream, chunk: &mut Vec<u8>, err: &mut Option<i32>) -> Result<Option<u64>, Errno> {
Ok(match stream_next(s, chunk, STREAM_CHUNK) { Ok(v) => v, Err(rt::OneOf2::B(Errno { code })) => return Err(Errno { code }), Err(rt::OneOf2::A(DecompressError::BadMagic)) => {
*err = Some(zip_err_code(DecompressError::BadMagic));
None
}, Err(rt::OneOf2::A(DecompressError::Corrupt)) => {
*err = Some(zip_err_code(DecompressError::Corrupt));
None
}, Err(rt::OneOf2::A(DecompressError::Truncated)) => {
*err = Some(zip_err_code(DecompressError::Truncated));
None
}, Err(rt::OneOf2::A(DecompressError::ChecksumMismatch)) => {
*err = Some(zip_err_code(DecompressError::ChecksumMismatch));
None
}, Err(rt::OneOf2::A(DecompressError::OutputTooLarge)) => {
*err = Some(zip_err_code(DecompressError::OutputTooLarge));
None
}, Err(rt::OneOf2::A(DecompressError::ToolMissing)) => {
*err = Some(zip_err_code(DecompressError::ToolMissing));
None
}, Err(rt::OneOf2::A(DecompressError::ToolFailed)) => {
*err = Some(zip_err_code(DecompressError::ToolFailed));
None
}, Err(rt::OneOf2::A(DecompressError::ToolRequired)) => {
*err = Some(zip_err_code(DecompressError::ToolRequired));
None
}, })
}

/// Searches one decoded stream: complete decoded lines go through [[stream_part]] as they arrive,
/// `carry` holds the incomplete tail, and `tc` applies `-E`/BOM decoding to the decoded bytes.
/// A decode failure after valid output finalizes the prefix first (exit 2 still reports it).
pub fn zip_stream_search(path: &[u8], opts: &Options, e: &Engine, color: bool, shape: Shape, bin_mode: ZipBinary, s: &mut DecompressStream, sink: &mut Bytes, ctx: &mut Ctx, sink_mode: SinkMode, start_ns: u64) -> Result<FileHit, rt::OneOf2<Errno, NotFound>> {
let paint: Paint = make_paint(path, opts, color, shape);
if matches!(shape, Shape::Context) {
Ctx::begin_file(ctx);
}
let full_scan: bool = binary_scans_full(opts);
let mut st: StreamState = StreamState { base: 0, line_no: 1, remaining: file_limit(opts), matched_lines: 0, matches: 0, started: false, stopped: None, stop_line: 0, done: false, binary_offset: None, bytes_printed: 0, start_ns, last_match_end: 0, keep_summary_after: false };
let mut carry: Bytes = Bytes::with_capacity(READ_BLOCK as usize);
let mut chunk: Vec<u8> = Vec::<u8>::with_capacity(STREAM_CHUNK as usize);
let mut tc: Transcoder = Transcoder::passthrough();
let mut sniffed: bool = false;
let mut walked_truncated: bool = false;
let mut binary_at: Option<u64> = None;
let mut decode_err: Option<i32> = None;
let mut from: u64 = 0;
let mut decoded: u64 = 0;
// Once an explicit binary stream hits its first NUL, a human/list/quiet scan keeps counting
// matches but never prints another line: its output goes to this throwaway sink instead.
let mut suppress: bool = false;
let mut drop_sink: Bytes = Bytes::new();
let mut drop_ctx: Ctx = Ctx::new(opts.before, opts.after);
loop {
if let Some(left) = st.remaining {
let passthru_on: bool = opts.passthru && (matches!(opts.mode, Mode::Lines) || opts.json);
if left == 0 && st.stop_line == 0 && (!passthru_on || budget_spent(opts.limit)) {
st.done = true;
}
}
if st.done {
break;
}
let cut: u64 = last_line_end(&carry, from);
if cut > 0 {
if suppress {
{
let part = &carry[..];
stream_part(path, opts, e, &mut st, &mut drop_sink, &mut drop_ctx, &paint, shape, &part[..cut as usize])?;
}
drop_sink.clear();
} else {
{
let part = &carry[..];
stream_part(path, opts, e, &mut st, sink, ctx, &paint, shape, &part[..cut as usize])?;
}
if should_flush(sink_mode, sink.len() as u64) {
flush(sink).map_err(rt::OneOf2::A)?;
}
}
carry.drain(..cut as usize);
}
from = carry.len() as u64;
if st.done {
break;
}
chunk.clear();
let step: Option<u64> = zip_next_step(s, &mut chunk, &mut decode_err).map_err(rt::OneOf2::A)?;
let got: u64 = chunk.len() as u64;
if got > 0 {
decoded = decoded + got;
let prev: u64 = carry.len() as u64;
if !sniffed {
sniffed = true;
let sniff: (Transcoder, u64) = Transcoder::sniff(opts.encoding, &(&chunk)[..got as usize]);
tc = sniff.0;
let skip: u64 = sniff.1;
if skip < got {
tc.decode_chunk(&(&chunk)[skip as usize..got as usize], false, &mut carry);
}
} else {
tc.decode_chunk(&(&chunk)[..got as usize], false, &mut carry);
}
if !opts.text {
if matches!(binary_at, None) {
let nul: u64 = find_nul_range(&carry, prev, carry.len() as u64);
if nul < carry.len() as u64 {
let at: u64 = st.base + nul;
binary_at = Some(at);
st.binary_offset = Some(at);
if matches!(bin_mode, ZipBinary::Skip) {
carry.clear();
return Ok(skipped_binary_hit(opts));
}
if matches!(bin_mode, ZipBinary::Walked) {
// A walked binary file stops at its first NUL (BinaryDetection::quit):
// the complete decoded lines before it are searched, no raw NUL prints.
carry.truncate(nul as usize);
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
if matches!(decode_err, Some(_)) {
break;
}
if matches!(step, None) {
break;
}
} // `-l` stops at its first match, but `-z` still runs the decoder to its end so a late
// checksum/truncation failure is reported (exit 2) after the path was found.
if st.done && matches!(opts.mode, Mode::List) && matches!(decode_err, None) {
loop {
chunk.clear();
let step: Option<u64> = zip_next_step(s, &mut chunk, &mut decode_err).map_err(rt::OneOf2::A)?;
if matches!(decode_err, Some(_)) {
break;
}
if matches!(step, None) {
break;
}
}
}
if sniffed && !walked_truncated {
tc.decode_chunk(&(&chunk)[..0], true, &mut carry);
}
if !carry.is_empty() {
if suppress {
{
let part = &carry[..];
stream_part(path, opts, e, &mut st, &mut drop_sink, &mut drop_ctx, &paint, shape, &part[..part.len()])?;
}
drop_sink.clear();
} else {
{
let part = &carry[..];
stream_part(path, opts, e, &mut st, sink, ctx, &paint, shape, &part[..part.len()])?;
}
if should_flush(sink_mode, sink.len() as u64) {
flush(sink).map_err(rt::OneOf2::A)?;
}
}
carry.clear();
}
// A full binary scan searched the whole decoded document, which is what `rg -z` reports as
// bytes_searched. The plain-file rule reports the first-NUL prefix, so a real budget stop
// wins; otherwise `st.stopped` is the one field [[hit_search]] consults before the NUL offset.
if full_scan && matches!(binary_at, Some(_)) && matches!(st.stopped, None) {
st.stopped = Some(decoded);
}
let size: u64 = if full_scan && matches!(binary_at, Some(_)) {
decoded
} else {
st.base
};
let mut hit: FileHit = finish_stream_ok(path, opts, e, st, size, sink, ctx, &paint, shape, sink_mode)?;
if let Some(at) = binary_at {
if hit.matched_lines > 0 && !opts.json && !opts.quiet && matches!(opts.mode, Mode::Lines) {
let nb0: u64 = if opts.stats {
sink.len() as u64
} else {
0
};
let mut fmt: Format = fmt_for(opts, color);
fmt.show_path = opts.with_filename;
let notice: BinaryNotice = if matches!(bin_mode, ZipBinary::Walked) {
BinaryNotice::StoppedAfterMatch
} else {
BinaryNotice::Matches
};
let notice_path: Bytes = shown_path_bytes(path, opts.path_separator, rt::path::host_flavor());
push_binary_notice(sink, &notice_path, fmt, notice, at);
if opts.stats {
hit.bytes_printed += stats_visible_len(&sink[nb0 as usize..sink.len()], color);
}
if should_flush(sink_mode, sink.len() as u64) {
flush(sink).map_err(rt::OneOf2::A)?;
}
}
}
match decode_err {
Some(code) => Err(rt::OneOf2::A(Errno { code })),
None => Ok(hit),
}
}

/// Hard decoded-output ceiling (128 MiB) for whole-document `-z` modes (`-U` / `--null-data`),
/// matching `std.sys.MAX_CAPTURE_BYTES` so a small high-ratio archive bomb fails cleanly with
/// `OutputTooLarge` instead of exhausting memory.
pub const ZIP_WHOLE_MAX_BYTES: u64 = 134_217_728;

/// `--null-data` and `-U` need the whole decoded document, exactly as a plain file gets it: a
/// record may span any chunk and a multiline match may cross line boundaries, so the decoded bytes
/// are collected once (capped at [[ZIP_WHOLE_MAX_BYTES]]) and handed to [[finish_zip_search]].
pub(crate) fn zip_whole_search(path: &[u8], opts: &Options, e: &Engine, color: bool, shape: Shape, origin: PathOrigin, s: &mut DecompressStream, sink: &mut Bytes, ctx: &mut Ctx, sink_mode: SinkMode, start_ns: u64) -> Result<FileHit, rt::OneOf2<Errno, NotFound>> {
let mut raw: Vec<u8> = Vec::with_capacity(READ_BLOCK as usize);
let mut chunk: Vec<u8> = Vec::<u8>::with_capacity(STREAM_CHUNK as usize);
let mut decode_err: Option<i32> = None;
let too_large_code: i32 = zip_err_code(DecompressError::OutputTooLarge);
loop {
chunk.clear();
let step: Option<u64> = zip_next_step(s, &mut chunk, &mut decode_err).map_err(rt::OneOf2::A)?;
if !chunk.is_empty() {
if chunk.len() as u64 > ZIP_WHOLE_MAX_BYTES || raw.len() as u64 > ZIP_WHOLE_MAX_BYTES - chunk.len() as u64 {
return Err(rt::OneOf2::A(Errno { code: too_large_code }));
}
raw.extend_from_slice(&chunk);
}
if let Some(code) = decode_err {
if code == too_large_code {
return Err(rt::OneOf2::A(Errno { code }));
}
break;
}
if matches!(step, None) {
break;
}
}
let data: Vec<u8> = zip_transcode_all(opts, raw);
let hit: FileHit = finish_zip_search(path, opts, e, color, shape, &data, origin, sink, ctx, sink_mode, start_ns)?;
match decode_err {
Some(code) => Err(rt::OneOf2::A(Errno { code })),
None => Ok(hit),
}
}

/// Applies `-E`/BOM transcoding to a whole decoded buffer: sniff once, decode every chunk, flush.
pub fn zip_transcode_all(opts: &Options, raw: Vec<u8>) -> Vec<u8> {
let total: u64 = raw.len() as u64;
let mut out: Bytes = Bytes::with_capacity(total as usize);
let sniff: (Transcoder, u64) = Transcoder::sniff(opts.encoding, &raw);
let mut tc: Transcoder = sniff.0;
let skip: u64 = sniff.1;
if skip < total {
tc.decode_chunk(&(&raw)[skip as usize..total as usize], false, &mut out);
}
tc.decode_chunk(&(&raw)[..0], true, &mut out);
out
}

/// `-z` on one explicit file: opens it, decodes one streaming pass and searches the decoded chunks.
/// `O_NONBLOCK` is a no-op on a regular file and keeps a planted FIFO from blocking this open
/// forever; the `fstat` below then refuses every non-regular root instead of decoding it.
pub fn search_compressed_path(path: &[u8], opts: &Options, e: &Engine, color: bool, shape: Shape, sink: &mut Bytes, ctx: &mut Ctx, sink_mode: SinkMode) -> Result<FileHit, rt::OneOf2<Errno, NotFound>> {
if budget_spent(opts.limit) {
return Ok(no_hit());
}
let start_ns: u64 = if opts.json || opts.stats {
now_ns()
} else {
0
};
let fd: Fd = open_bytes(path, rt::os::O_RDONLY | rt::os::O_NONBLOCK).map_err(rt::OneOf2::A)?;
let end_4__ = 'defer_4: {
let st: CStat = match fd.fstat() { Ok(v) => v, Err(e) => break 'defer_4 Err(rt::OneOf2::A(e)) };
if (rt::sys::stat_mode(st) & 0xF000) != 0x8000 {
break 'defer_4 Err(rt::OneOf2::A(Errno { code: ZIP_ERR_NOT_REGULAR }));
}
let mut head: Bytes = Bytes::with_capacity(16);
let _got: u64 = match read_append(fd, &mut head, 16, 16) { Ok(v) => v, Err(e) => break 'defer_4 Err(rt::OneOf2::A(e)) };
let _ = fd.lseek(0, rt::os::SEEK_SET).ok();
let whole: bool = opts.null_data || opts.multiline;
let max_out: u64 = if whole {
ZIP_WHOLE_MAX_BYTES
} else {
0
};
let mut s: DecompressStream = match open_zip_stream_fd(fd, &head, &path_lossy(path), max_out) { Ok(v) => v, Err(e) => break 'defer_4 Err(rt::OneOf2::A(e)) };
let end_5__ = 'defer_5: {
if whole {
break 'defer_5 zip_whole_search(path, opts, e, color, shape, PathOrigin::Explicit, &mut s, sink, ctx, sink_mode, start_ns);
}
zip_stream_search(path, opts, e, color, shape, ZipBinary::Explicit, &mut s, sink, ctx, sink_mode, start_ns)
};
zip_stream_close(&mut s);
end_5__
};
rt::os::close_quiet(fd);
end_4__
}

/// The walked variant: gzip/zstd decode in process and a tool-only format forks its tool through
/// the shareable `ProcSys` the worker provides for this call, so `.bz2`/`.xz`/`.lz4`/`.Z` decode
/// inside a walk too instead of being refused.
pub fn search_compressed_in_dir(path: &[u8], name: &[u8], opts: &Options, e: &Engine, color: bool, shape: Shape, fd: Fd, sink: &mut Bytes, ctx: &mut Ctx, sink_mode: SinkMode) -> Result<FileHit, rt::OneOf2<Errno, NotFound>> {
if budget_spent(opts.limit) {
return Ok(no_hit());
}
let start_ns: u64 = if opts.json || opts.stats {
now_ns()
} else {
0
};
let mut head: Bytes = Bytes::with_capacity(16);
let _got: u64 = read_append(fd, &mut head, 16, 16).map_err(rt::OneOf2::A)?;
let _ = fd.lseek(0, rt::os::SEEK_SET).ok();
let whole: bool = opts.null_data || opts.multiline;
let max_out: u64 = if whole {
ZIP_WHOLE_MAX_BYTES
} else {
0
};
let mut s: DecompressStream = open_zip_stream_fd_worker(fd, &head, &path_lossy(name), max_out).map_err(rt::OneOf2::A)?;
let end_6__ = 'defer_6: {
if whole {
break 'defer_6 zip_whole_search(path, opts, e, color, shape, PathOrigin::Walked, &mut s, sink, ctx, sink_mode, start_ns);
}
zip_stream_search(path, opts, e, color, shape, ZipBinary::Walked, &mut s, sink, ctx, sink_mode, start_ns)
};
zip_stream_close(&mut s);
end_6__
}

/// `-z` on standard input: the pipe's bytes are already in memory, so gzip/zstd stream from that
/// cursor and a tool-only format streams its tool over a private temporary file. A binary pipe is
/// skipped, exactly as `rg -z` treats one.
pub fn search_compressed_stdin(path: &[u8], opts: &Options, e: &Engine, color: bool, shape: Shape, bytes: Bytes, head: &[u8], sink: &mut Bytes, ctx: &mut Ctx, sink_mode: SinkMode) -> Result<FileHit, rt::OneOf2<Errno, NotFound>> {
let start_ns: u64 = if opts.json || opts.stats {
now_ns()
} else {
0
};
let whole: bool = opts.null_data || opts.multiline;
let max_out: u64 = if whole {
ZIP_WHOLE_MAX_BYTES
} else {
0
};
let mut s: DecompressStream = open_zip_stream_bytes(bytes, head, &path_lossy(path), max_out).map_err(rt::OneOf2::A)?;
let end_7__ = 'defer_7: {
if whole {
break 'defer_7 zip_whole_search(path, opts, e, color, shape, PathOrigin::Walked, &mut s, sink, ctx, sink_mode, start_ns);
}
zip_stream_search(path, opts, e, color, shape, ZipBinary::Skip, &mut s, sink, ctx, sink_mode, start_ns)
};
zip_stream_close(&mut s);
end_7__
}
