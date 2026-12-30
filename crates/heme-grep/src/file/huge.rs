//! `apps/bgrep/file/huge.blood`.
use crate::*;

/// Which eager NUL scan a huge explicit search may skip. A literal without NUL cannot change a
/// `-l`/`-q`/`--files-without-match` verdict; explicit `-c` keeps NUL as raw content (`binary_scans_full`).
#[derive(Clone, Copy, Debug)]
pub enum NulSkip {
Scan,
Verdict,
Count,
}

pub fn huge_nul_skip(opts: &Options, origin: PathOrigin, e: &Engine) -> NulSkip {
if opts.json || opts.stats {
return NulSkip::Scan;
}
let literal: bool = matches!(origin, PathOrigin::Explicit) && !opts.invert;
if !opts.passthru && (opts.quiet || matches!(opts.mode, Mode::List) || matches!(opts.mode, Mode::FilesWithoutMatch)) && (opts.text || (literal && engine_literal_no_nul(e))) {
return NulSkip::Verdict;
}
if matches!(opts.mode, Mode::Count) && !opts.only_matching && !opts.passthru && (opts.text || matches!(origin, PathOrigin::Explicit)) {
return NulSkip::Count;
}
NulSkip::Scan
}

/// Zero-copy `std.ReadMap` (`std.os.mmap_ro`) path for regular files whose first line exceeds `READ_BLOCK`
/// (64 KiB): eliminates `read()` copying, `carry` `mremap` chains, and `sink` double-copying on
/// huge single-line files while falling back to exact 64 KiB streaming if any NUL byte appears.
pub(crate) fn try_search_huge_mapped(path: &[u8], opts: &Options, e: &Engine, _raw_fd: i32, size: u64, checked: u64, sink: &mut Bytes, ctx: &mut Ctx, paint: &Paint, shape: Shape, sink_mode: SinkMode) -> Result<Option<FileHit>, rt::OneOf2<Errno, NotFound>> {
let map_opt: Option<ReadMap> = open_read_map(path).ok();
let map: ReadMap = match map_opt {
Some(m) => m,
None => return Ok(None),
};
let end_1__ = 'defer_1: {
let data = rt::ReadMap::view_of(&map);
if data.len() as u64 != size {
break 'defer_1 Ok(None);
}
if !opts.text && checked < data.len() as u64 && find_nul_range(data, checked, data.len() as u64) < data.len() as u64 {
break 'defer_1 Ok(None);
}
let limit: Option<u64> = file_limit(opts);
let color: bool = paint.fmt.color;
if is_count_only(opts) {
let lines: u64 = match count_block(data, opts, e, limit) { Ok(v) => v, Err(e) => break 'defer_1 Err(rt::OneOf2::A(e)) };
let matched: bool = emit_summary_mode(sink, path, opts, shape, lines, 0, paint.fmt.color);
if should_flush(sink_mode, sink.len() as u64) {
match flush(sink) { Ok(v) => v, Err(e) => break 'defer_1 Err(rt::OneOf2::A(e)) };
}
break 'defer_1 Ok(Some(FileHit { matched, matched_lines: lines, matches: 0, searched: data.len() as u64, bytes_printed: 0, elapsed_ns: 0 }));
}
if matches!(sink_mode, SinkMode::Flush) && is_plain_human_layout(opts, color, shape) {
let hit: FileHit = match stream_human_mapped(path, opts, e, data, limit, sink) { Ok(v) => v, Err(e) => break 'defer_1 Err(rt::OneOf2::A(e)) };
if should_flush(sink_mode, sink.len() as u64) {
match flush(sink) { Ok(v) => v, Err(e) => break 'defer_1 Err(rt::OneOf2::A(e)) };
}
break 'defer_1 Ok(Some(hit));
}
if matches!(sink_mode, SinkMode::Flush) && opts.json && !matches!(shape, Shape::Quiet) && !matches!(shape, Shape::Context) {
let start_ns: u64 = now_ns();
let found: Scan = match scan_block(data, opts, e, limit, true) { Ok(v) => v, Err(e) => break 'defer_1 Err(rt::OneOf2::A(e)) };
let lines: u64 = found.lines.len() as u64;
let matches: u64 = submatch_total_for(&found, true);
let budget_hit: bool = lines > 0 && reached_limit(lines, limit);
let searched: u64 = if budget_hit {
found.lines[(lines - 1) as usize].full_end
} else {
data.len() as u64
};
let mut bp: u64 = 0;
if lines > 0 {
let jb: u64 = sink.len() as u64;
let jpath_1: Bytes = json_path(path, opts);
json_begin(sink, &jpath_1);
bp += sink.len() as u64 - jb;
for i in 0..lines {
let lm = &found.lines[i as usize];
let subs = &found.lines[i as usize].matches[..found.lines[i as usize].matches.len()];
let jpath_2: Bytes = json_path(path, opts);
bp += match stream_json_line_record(sink, &jpath_2, opts.line_number, lm.number, lm.start, &data[lm.start as usize..lm.full_end as usize], subs, &opts.replace, e) { Ok(v) => v, Err(e) => break 'defer_1 Err(rt::OneOf2::A(e)) };
}
let elapsed_ns: u64 = elapsed_since(start_ns);
let jpath_3: Bytes = json_path(path, opts);
json_end_stats(sink, &jpath_3, searched, lines, matches, None, bp, elapsed_ns, true);
if should_flush(sink_mode, sink.len() as u64) {
match flush(sink) { Ok(v) => v, Err(e) => break 'defer_1 Err(rt::OneOf2::A(e)) };
}
break 'defer_1 Ok(Some(FileHit { matched: true, matched_lines: lines, matches, searched, bytes_printed: bp, elapsed_ns }));
}
let elapsed_ns: u64 = elapsed_since(start_ns);
break 'defer_1 Ok(Some(FileHit { matched: false, matched_lines: 0, matches: 0, searched, bytes_printed: 0, elapsed_ns }));
}
let hit: FileHit = match search_slice_live(path, opts, e, color, data, BinaryCheck::Checked, sink, ctx, paint, shape, sink_mode) { Ok(v) => v, Err(e) => break 'defer_1 Err(e) };
if should_flush(sink_mode, sink.len() as u64) {
match flush(sink) { Ok(v) => v, Err(e) => break 'defer_1 Err(rt::OneOf2::A(e)) };
}
Ok(Some(hit))
};
{
let _ = rt::ReadMap::close(map);

}
end_1__
}

/// Maximum regular-file size (128 MiB) mapped read-only for one serial walked `-a` file on Linux
/// when `--no-mmap` was not passed. Each mapping closes before the next file opens, keeping peak
/// file-backed RSS bounded to at most one mapped file.
pub const WALK_MMAP_MAX: u64 = 134_217_728;

/// Zero-copy `std.os.mmap_ro_fd` line-chunked scanner for serial explicit regular files
/// (`>= HUGE`) under `MmapMode.Always`. Walks `CHUNK` whole-line slices so NUL, match, and
/// line-number passes stay L2-resident; delegates to [[search_mapped_rest]] on any late NUL past
/// `checked` so `rg`'s mapped-file binary semantics hold identically. Mapping failures (such as
/// `ENOMEM` or sizes past `i64::MAX`) return `.None` to fall back to streaming, matching
/// [[finish_late_nul]] and [[search_multiline_fd]].
pub fn try_search_huge_mapped_lines(path: &[u8], opts: &Options, e: &Engine, fd: Fd, size: u64, origin: PathOrigin, carry: &mut Bytes, sink: &mut Bytes, ctx: &mut Ctx, paint: &Paint, shape: Shape, sink_mode: SinkMode) -> Result<Option<FileHit>, rt::OneOf2<Errno, NotFound>> {
if size < HUGE || opts.binary || opts.multiline || opts.null_data || opts.json || opts.stats || matches!(sink_mode, SinkMode::LineFlush) {
return Ok(None);
}
if !matches!(opts.mmap, MmapMode::Always) || !matches!(origin, PathOrigin::Explicit) {
return Ok(None);
}
if !(matches!(opts.encoding, Encoding::Auto) || matches!(opts.encoding, Encoding::None)) {
return Ok(None);
}
search_mapped_lines_inner(path, opts, e, fd, size, origin, carry, sink, ctx, paint, shape, sink_mode)
}

/// Zero-copy `std.os.mmap_ro_fd` scanner for one serial walked regular file (`HUGE..=WALK_MMAP_MAX`)
/// on Linux under `-a` (`opts.text`) when `--no-mmap` was not passed (`opts.walk_mmap`). Falls back
/// cleanly to streaming on non-regular descriptors, shrunk files, or unsupported modes.
pub fn try_search_walked_mapped(path: &[u8], opts: &Options, e: &Engine, fd: Fd, size: u64, carry: &mut Bytes, sink: &mut Bytes, ctx: &mut Ctx, paint: &Paint, shape: Shape, sink_mode: SinkMode) -> Result<Option<FileHit>, rt::OneOf2<Errno, NotFound>> {
if !cfg!(target_os = "linux") || !opts.walk_mmap || !opts.text {
return Ok(None);
}
if size < HUGE || size > WALK_MMAP_MAX || opts.binary || opts.multiline || opts.null_data || opts.json || opts.stats || matches!(sink_mode, SinkMode::LineFlush) {
return Ok(None);
}
if !matches!(opts.fragments, None) {
return Ok(None);
}
if !(matches!(opts.encoding, Encoding::Auto) || matches!(opts.encoding, Encoding::None)) {
return Ok(None);
}
search_mapped_lines_inner(path, opts, e, fd, size, PathOrigin::Walked, carry, sink, ctx, paint, shape, sink_mode)
}

#[inline]
pub(crate) fn align_up_read_block(pos: u64, size: u64) -> u64 {
if pos >= size {
return size;
}
let r: u64 = ((pos + READ_BLOCK - 1) / READ_BLOCK) * READ_BLOCK;
if r < size {
r
} else {
size
}
}

/// Whether a `read_step > READ_BLOCK` regular-file stream must keep reads and pre-EOF commits on
/// `READ_BLOCK` boundaries so a later NUL in the same 64 KiB block matches [[finish_huge_nul]].
#[inline]
pub(crate) fn chunk_aligns_nul(opts: &Options, origin: PathOrigin, skip_nul: bool, read_step: u64, size: u64) -> bool {
size > 0 && read_step > READ_BLOCK && !skip_nul && !(treat_as_binary(opts, origin) && binary_scans_full(opts))
}

/// Largest `n <= len` such that `base + n` is a `READ_BLOCK` multiple (or `0` when none fits),
/// computed modulo `READ_BLOCK` to avoid overflow.
#[inline]
pub(crate) fn aligned_read_block_len(base: u64, len: u64) -> u64 {
let rem: u64 = ((base % READ_BLOCK) + (len % READ_BLOCK)) % READ_BLOCK;
if len > rem {
len - rem
} else {
0
}
}

/// Reads once from `fd` into `buf`'s spare tail without zero-filling, capping the request so a full
/// read ends on a `READ_BLOCK` boundary relative to `stream_pos`.
pub(crate) fn read_chunk_aligned(fd: Fd, buf: &mut Bytes, stream_pos: u64, min_spare: u64) -> Result<u64, Errno> {
let need: u64 = if min_spare < READ_BLOCK {
READ_BLOCK
} else {
min_spare
};
bytes_reserve(buf, need);
let free: u64 = rt::os::io_end(0, buf.capacity() as u64 - buf.len() as u64);
let want: u64 = aligned_read_block_len(stream_pos, free);
rt::bytes::bytes_::read_from_fd_upto(buf, fd, want)
}

/// Zero-copy `std.os.mmap_ro_fd` scanner for a walked BOM-less regular file (`HUGE..=WALK_MMAP_MAX`)
/// on Linux when `--no-mmap` is unset, including non-`-a` runs via `READ_BLOCK`-aligned NUL checks.
pub(crate) fn try_search_walked_huge_mapped(path: &[u8], opts: &Options, e: &Engine, fd: Fd, size: u64, carry: &mut Bytes, sink: &mut Bytes, ctx: &mut Ctx, paint: &Paint, shape: Shape, sink_mode: SinkMode) -> Result<Option<FileHit>, rt::OneOf2<Errno, NotFound>> {
if opts.text {
return try_search_walked_mapped(path, opts, e, fd, size, carry, sink, ctx, paint, shape, sink_mode);
}
search_mapped_lines_core(path, opts, e, fd, size, PathOrigin::Walked, true, carry, sink, ctx, paint, shape, sink_mode)
}

/// Shared map-and-scan body for [[try_search_huge_mapped_lines]] and [[try_search_walked_mapped]].
pub fn search_mapped_lines_inner(path: &[u8], opts: &Options, e: &Engine, fd: Fd, size: u64, origin: PathOrigin, carry: &mut Bytes, sink: &mut Bytes, ctx: &mut Ctx, paint: &Paint, shape: Shape, sink_mode: SinkMode) -> Result<Option<FileHit>, rt::OneOf2<Errno, NotFound>> {
search_mapped_lines_core(path, opts, e, fd, size, origin, false, carry, sink, ctx, paint, shape, sink_mode)
}

pub(crate) fn search_mapped_lines_core(path: &[u8], opts: &Options, e: &Engine, fd: Fd, size: u64, origin: PathOrigin, check_walked_nul: bool, carry: &mut Bytes, sink: &mut Bytes, ctx: &mut Ctx, paint: &Paint, shape: Shape, sink_mode: SinkMode) -> Result<Option<FileHit>, rt::OneOf2<Errno, NotFound>> {
if size < HUGE || opts.binary || opts.multiline || opts.null_data || opts.json || opts.stats || matches!(sink_mode, SinkMode::LineFlush) {
return Ok(None);
}
if !(matches!(opts.encoding, Encoding::Auto) || matches!(opts.encoding, Encoding::None)) {
return Ok(None);
}
if matches!(origin, PathOrigin::Walked) && (!cfg!(target_os = "linux") || !opts.walk_mmap || (!opts.text && !check_walked_nul) || size > WALK_MMAP_MAX || !matches!(opts.fragments, None)) {
return Ok(None);
}
if matches!(origin, PathOrigin::Explicit) && !matches!(opts.mmap, MmapMode::Always) {
return Ok(None);
}
let nul_skip: NulSkip = huge_nul_skip(opts, origin, e);
let skip_nul: bool = opts.text || !matches!(nul_skip, NulSkip::Scan);
let walked_nul: bool = check_walked_nul && !skip_nul;
let direct_count: bool = is_count_only(opts);
let direct_human: bool = !direct_count && (is_direct_human(opts, paint.fmt.color, shape) || is_direct_only_match(opts, paint.fmt.color, shape, e));
if !(direct_count && (skip_nul || walked_nul)) && !(direct_human && (!opts.only_matching || matches!(origin, PathOrigin::Explicit))) {
return Ok(None);
}
let map_opt: Option<ReadMap> = rt::os::mmap_ro_fd(fd, size).ok();
let map: ReadMap = match map_opt {
Some(m) => m,
None => return Ok(None),
};
let end_3__ = 'defer_3: {
let data = rt::ReadMap::view_of(&map);
if data.len() as u64 != size {
break 'defer_3 Ok(None);
}
let mut checked: u64 = carry.len() as u64;
if walked_nul {
if checked > size {
break 'defer_3 Ok(None);
}
let head_lim: u64 = if checked < READ_BLOCK {
READ_BLOCK
} else {
align_up_read_block(checked, size)
};
if head_lim > checked {
if find_nul_range(data, checked, head_lim) < head_lim {
break 'defer_3 Ok(None);
}
checked = head_lim;
}
}
let mut st: StreamState = StreamState { base: 0, line_no: 1, remaining: file_limit(opts), matched_lines: 0, matches: 0, started: false, stopped: None, stop_line: 0, done: false, binary_offset: None, bytes_printed: 0, start_ns: 0, last_match_end: 0, keep_summary_after: false };
if direct_count {
if !walked_nul {
let n: u64 = match count_part(data, opts, e, st.remaining) { Ok(v) => v, Err(e) => break 'defer_3 Err(rt::OneOf2::A(e)) };
st.matched_lines = n;
spend_budget(&mut st, n, false, 0, 0);
st.base = size;
} else {
while st.base < size && !st.done {
if let Some(left) = st.remaining && left == 0 {
st.done = true;
break;
}
let lo: u64 = st.base;
let hi: u64 = lines_end(data, lo, CHUNK);
if hi <= lo {
break;
}
let nul_hi: u64 = align_up_read_block(hi, size);
if nul_hi > checked {
if find_nul_range(data, checked, nul_hi) < nul_hi {
break 'defer_3 Ok(None);
}
checked = nul_hi;
}
let n: u64 = match count_part(&data[lo as usize..hi as usize], opts, e, st.remaining) { Ok(v) => v, Err(e) => break 'defer_3 Err(rt::OneOf2::A(e)) };
st.matched_lines += n;
spend_budget(&mut st, n, false, 0, 0);
st.base = hi;
}
}
} else {
let mut direct_path: Bytes = display_path(path, opts.with_filename);
let passthru_on: bool = opts.passthru && matches!(opts.mode, Mode::Lines);
let sink_mark_file: u64 = sink.len() as u64;
if !skip_nul && !walked_nul {
let head_lim: u64 = if READ_BLOCK < size {
READ_BLOCK
} else {
size
};
if checked < head_lim && find_nul_range(data, checked, head_lim) < head_lim {
break 'defer_3 Ok(Some(match search_mapped_rest(path, opts, e, data, &mut st, carry, sink, ctx, paint, shape, fd, sink_mode, origin) { Ok(v) => v, Err(e) => break 'defer_3 Err(e) }));
}
if head_lim > checked {
checked = head_lim;
}
}
let mut counted_abs: u64 = 0;
while st.base < size && !st.done {
if let Some(left) = st.remaining {
if left == 0 && st.stop_line == 0 && (!passthru_on || budget_spent(opts.limit)) {
st.done = true;
break;
}
}
let lo: u64 = st.base;
let hi: u64 = lines_end(data, lo, CHUNK);
if hi <= lo {
break;
}
if walked_nul {
let nul_hi: u64 = align_up_read_block(hi, size);
if nul_hi > checked {
if find_nul_range(data, checked, nul_hi) < nul_hi {
sink.truncate(sink_mark_file as usize);
break 'defer_3 Ok(None);
}
checked = nul_hi;
}
}
let seg = &data[lo as usize..hi as usize];
let sink_mark: u64 = sink.len() as u64;
let need_reline: bool = opts.line_number && counted_abs < lo;
let scan_res: Result<HumanHit, i32> = match 'try_6: {
Ok(Ok(match scan_human_block_reuse(seg, &mut direct_path, st.line_no, opts, e, st.remaining, sink) { Ok(v) => v, Err(e) => break 'try_6 Err(e) }))
} { Ok(v) => v, Err(Errno { code }) => Err(code), };
let mut scan_err: Option<i32> = None;
let mut hh: HumanHit = match scan_res {
Ok(h) => h,
Err(code) => {
scan_err = Some(code);
HumanHit { matched_lines: 0, last_full_end: 0, counted_at: 0, number: st.line_no, matches: 0 }
},
};
// Catch up NUL/line state on scan error too (e.g. PCRE2 match limit) before returning partial sink bytes.
if !matches!(scan_err, None) || hh.matched_lines > 0 {
if !skip_nul && !walked_nul && hi > checked {
let chk_lo: u64 = if lo > checked {
lo
} else {
checked
};
if find_nul_range(data, chk_lo, hi) < hi {
sink.truncate(sink_mark as usize);
if need_reline {
st.line_no = st.line_no + count_byte_avx2(&data[counted_abs as usize..lo as usize], NL);
}
break 'defer_3 Ok(Some(match search_mapped_rest(path, opts, e, data, &mut st, carry, sink, ctx, paint, shape, fd, sink_mode, origin) { Ok(v) => v, Err(e) => break 'defer_3 Err(e) }));
}
}
if need_reline && (matches!(scan_err, None) || sink.len() as u64 > sink_mark) {
sink.truncate(sink_mark as usize);
st.line_no = st.line_no + count_byte_avx2(&data[counted_abs as usize..lo as usize], NL);
counted_abs = lo;
hh = match scan_human_block_reuse(seg, &mut direct_path, st.line_no, opts, e, st.remaining, sink) { Ok(v) => v, Err(e) => break 'defer_3 Err(rt::OneOf2::A(e)) };
}
if let Some(code) = scan_err {
break 'defer_3 Err(rt::OneOf2::A(Errno { code }));
}
}
let n: u64 = hh.matched_lines;
st.matched_lines += n;
st.matches += hh.matches;
spend_budget(&mut st, n, true, lo + hh.last_full_end, 0);
st.base = hi;
if opts.line_number && !st.done && n > 0 && hh.counted_at <= seg.len() as u64 {
st.line_no = hh.number + count_byte_avx2(&seg[hh.counted_at as usize..seg.len()], NL);
counted_abs = hi;
}
if should_flush(sink_mode, sink.len() as u64) {
if walked_nul && checked < size {
if find_nul_range(data, checked, size) < size {
sink.truncate(sink_mark_file as usize);
break 'defer_3 Ok(None);
}
checked = size;
}
match flush(sink) { Ok(v) => v, Err(e) => break 'defer_3 Err(rt::OneOf2::A(e)) };
}
}
}
carry.clear();
let hit: FileHit = match finish_stream_ok(path, opts, e, st, size, sink, ctx, paint, shape, sink_mode) { Ok(v) => v, Err(e) => break 'defer_3 Err(e) };
if should_flush(sink_mode, sink.len() as u64) {
match flush(sink) { Ok(v) => v, Err(e) => break 'defer_3 Err(rt::OneOf2::A(e)) };
}
Ok(Some(hit))
};
{
let _closed: bool = match 'try_7: {
match rt::ReadMap::close(map) { Ok(v) => v, Err(e) => break 'try_7 Err(e) };
Ok(true)
} { Ok(v) => v, Err(Errno { .. }) => false, };

}
end_3__
}

/// Sniffs `carry` for a BOM or configured encoding when `size == 0` (decoding any prefix into a
/// fresh buffer) and streams `fd` through `search_multiline_fd`.
pub(crate) fn search_multiline_raw_carry(path: &[u8], opts: &Options, e: &Engine, carry: &mut Bytes, sink: &mut Bytes, ctx: &mut Ctx, paint: &Paint, shape: Shape, fd: Fd, size: u64, origin: PathOrigin, sink_mode: SinkMode) -> Result<FileHit, rt::OneOf2<Errno, NotFound>> {
if size == 0 && !carry.is_empty() && !matches!(opts.encoding, Encoding::None) {
let (mut tc0, bskip) = Transcoder::sniff(opts.encoding, carry);
if tc0.needs_decode() {
let mut decoded: Bytes = Bytes::with_capacity(READ_BLOCK as usize);
let rv = &*carry;
if rv.len() as u64 > bskip {
tc0.decode_chunk(&rv[bskip as usize..rv.len()], false, &mut decoded);
}
carry.clear();
return search_multiline_fd(path, opts, e, tc0, fd, origin, &mut decoded, sink, ctx, paint, shape, sink_mode);
}
}
search_multiline_fd(path, opts, e, Transcoder::passthrough(), fd, origin, carry, sink, ctx, paint, shape, sink_mode)
}

/// Dispatches huge files (`>= PAR_HUGE_MIN = 2 MiB`) to the zero-copy single-huge-line `read_map`
/// path when line 1 has no newline in the first 64 KiB, to `huge_search_par` across all `workers`
/// when `workers > 1` without context/`-m`, to chunked `std.ReadMap` scanning on explicit files
/// under `MmapMode.Always`, or to serial `CHUNK` streaming otherwise.
pub(crate) fn huge_search_step(path: &[u8], opts: &Options, e: &Engine, carry: &mut Bytes, sink: &mut Bytes, ctx: &mut Ctx, paint: &Paint, shape: Shape, fd: Fd, raw_fd: i32, size: u64, origin: PathOrigin, read_step: u64, sink_mode: SinkMode) -> Result<FileHit, rt::OneOf2<Errno, NotFound>> {
if opts.multiline {
return search_multiline_raw_carry(path, opts, e, carry, sink, ctx, paint, shape, fd, size, origin, sink_mode);
}
let huge_line: bool = carry.len() as u64 >= READ_BLOCK && last_line_end(carry, 0) == 0;
if size >= HUGE && size <= MMAP_LONGLINE_MAX && huge_line && !matches!(sink_mode, SinkMode::LineFlush) && !opts.null_data {
let checked: u64 = carry.len() as u64;
if let Some(hit) = try_search_huge_mapped(path, opts, e, raw_fd, size, checked, sink, ctx, paint, shape, sink_mode)? {
carry.clear();
return Ok(hit);
}
}
let workers: u64 = single_file_workers(opts, par_threads(opts.threads), size, e);
let ctx_ok: bool = !matches!(shape, Shape::Context) || (opts.before <= 64 && opts.after <= 64);
if workers > 1 && !opts.passthru && !(huge_line && (opts.json || opts.vimgrep)) && size >= PAR_HUGE_MIN && ctx_ok && !matches!(sink_mode, SinkMode::LineFlush) && matches!(opts.limit, None) {
return huge_search_par(path, opts, e, workers, origin, carry, sink, ctx, paint, shape, fd, raw_fd, size, sink_mode);
}
if let Some(hit) = try_search_huge_mapped_lines(path, opts, e, fd, size, origin, carry, sink, ctx, paint, shape, sink_mode)? {
return Ok(hit);
}
huge_search_serial(path, opts, e, carry, sink, ctx, paint, shape, fd, size, origin, read_step, sink_mode)
}

/// Serial streaming loop behind `search_stdin`, `stream_file_64k`, `-j 1` huge files, and worker `search_file_at`.
/// Uses zero-memset `carry.read_from_fd` for `read_step > READ_BLOCK` (`CHUNK`) in a warm L2 buffer.
pub fn huge_search_serial(path: &[u8], opts: &Options, e: &Engine, carry: &mut Bytes, sink: &mut Bytes, ctx: &mut Ctx, paint: &Paint, shape: Shape, fd: Fd, size: u64, origin: PathOrigin, read_step: u64, sink_mode: SinkMode) -> Result<FileHit, rt::OneOf2<Errno, NotFound>> {
let mut acc: FragmentAccum = FragmentAccum { active: false, valid: 0, need_mask: 0, bits: [0u32; 8] };
let (hit, _) = huge_search_serial_core(path, opts, e, carry, sink, ctx, paint, shape, fd, size, origin, read_step, sink_mode, &mut acc)?;
Ok(hit)
}

/// Streams a huge file and, when `key` is `Some` and `acc.active` is true, accumulates required
/// fragment trigrams across every line-bounded chunk and commits the row on clean EOF.
pub fn huge_search_serial_learn(path: &[u8], opts: &Options, e: &Engine, carry: &mut Bytes, sink: &mut Bytes, ctx: &mut Ctx, paint: &Paint, shape: Shape, fd: Fd, size: u64, origin: PathOrigin, read_step: u64, sink_mode: SinkMode, acc: &mut FragmentAccum, key: Option<FragmentKey>, log: &mut FragmentLog) -> Result<FileHit, rt::OneOf2<Errno, NotFound>> {
let (hit, clean_eof) = huge_search_serial_core(path, opts, e, carry, sink, ctx, paint, shape, fd, size, origin, read_step, sink_mode, acc)?;
if clean_eof && acc.active {
if let Some(k) = key {
acc.commit(log, k);
}
}
Ok(hit)
}

pub(crate) fn huge_search_serial_core(path: &[u8], opts: &Options, e: &Engine, carry: &mut Bytes, sink: &mut Bytes, ctx: &mut Ctx, paint: &Paint, shape: Shape, fd: Fd, size: u64, origin: PathOrigin, read_step: u64, sink_mode: SinkMode, acc: &mut FragmentAccum) -> Result<(FileHit, bool), rt::OneOf2<Errno, NotFound>> {
if opts.multiline {
return Ok((search_multiline_raw_carry(path, opts, e, carry, sink, ctx, paint, shape, fd, size, origin, sink_mode)?, false));
}
let limit: Option<u64> = file_limit(opts);
let start_ns: u64 = if opts.json || opts.stats {
now_ns()
} else {
0
};
let init_st: StreamState = StreamState { base: 0, line_no: 1, remaining: limit, matched_lines: 0, matches: 0, started: false, stopped: None, stop_line: 0, done: false, binary_offset: None, bytes_printed: 0, start_ns, last_match_end: 0, keep_summary_after: false };
huge_search_serial_from_core(path, opts, e, init_st, carry, sink, ctx, paint, shape, fd, size, origin, read_step, sink_mode, size == 0, false, acc)
}

/// Streams a BOM-prefixed or `-E`-transcoded file (`carry` holds any already-decoded prefix, and
/// `tc` carries the live streaming decoder state).
pub fn search_huge_bom(path: &[u8], opts: &Options, e: &Engine, tc: Transcoder, fd: Fd, size: u64, origin: PathOrigin, carry: &mut Bytes, sink: &mut Bytes, ctx: &mut Ctx, paint: &Paint, shape: Shape, sink_mode: SinkMode) -> Result<FileHit, rt::OneOf2<Errno, NotFound>> {
if opts.multiline {
return search_multiline_fd(path, opts, e, tc, fd, origin, carry, sink, ctx, paint, shape, sink_mode);
}
let start_ns: u64 = if opts.json || opts.stats {
now_ns()
} else {
0
};
let init_st: StreamState = StreamState { base: 0, line_no: 1, remaining: file_limit(opts), matched_lines: 0, matches: 0, started: false, stopped: None, stop_line: 0, done: false, binary_offset: None, bytes_printed: 0, start_ns, last_match_end: 0, keep_summary_after: false };
if !tc.needs_decode() {
let step: u64 = if size == 0 {
READ_BLOCK
} else {
CHUNK
};
let mut acc: FragmentAccum = FragmentAccum { active: false, valid: 0, need_mask: 0, bits: [0u32; 8] };
let (hit, _) = huge_search_serial_from_core(path, opts, e, init_st, carry, sink, ctx, paint, shape, fd, size, origin, step, sink_mode, false, matches!(tc.bom, BomKind::Utf8), &mut acc)?;
return Ok(hit);
}
// Text and full binary-scanning modes read in `CHUNK` steps; every other transcoded stream
// keeps the 8 KiB step so a late NUL preserves its chunk cutoff.
let step_tc: u64 = if opts.text || (treat_as_binary(opts, origin) && binary_scans_full(opts)) {
CHUNK
} else {
HEAD_MAX
};
huge_search_transcoded_from(path, opts, e, init_st, tc, carry, sink, ctx, paint, shape, fd, origin, step_tc, sink_mode)
}

/// Unified streaming transcoded search loop (`Utf8Strict`, `Utf16Le`/`Utf16Be`, `Latin1`/`Windows1252`).
pub(crate) fn huge_search_transcoded_from(path: &[u8], opts: &Options, e: &Engine, init_st: StreamState, init_tc: Transcoder, carry: &mut Bytes, sink: &mut Bytes, ctx: &mut Ctx, paint: &Paint, shape: Shape, fd: Fd, origin: PathOrigin, read_step: u64, sink_mode: SinkMode) -> Result<FileHit, rt::OneOf2<Errno, NotFound>> {
let mut st: StreamState = init_st;
let mut tc: Transcoder = init_tc;
let term: u8 = record_term(opts);
let mut raw: Bytes = Bytes::with_capacity(read_step as usize);
let mut from: u64 = 0;
if let Some(left) = st.remaining {
let passthru_on: bool = opts.passthru && (matches!(opts.mode, Mode::Lines) || opts.json);
if left == 0 && st.stop_line == 0 && (!passthru_on || budget_spent(opts.limit)) {
st.done = true;
}
}
if st.done {
carry.clear();
return finish_stream_ok(path, opts, e, st, st.base, sink, ctx, paint, shape, sink_mode);
}
if !carry.is_empty() && !opts.text {
let nul_rel0: u64 = { let to = carry.len() as u64; find_nul_range(carry, 0, to) };
if nul_rel0 < carry.len() as u64 {
let nul_abs: u64 = st.base + nul_rel0;
if treat_as_binary(opts, origin) && binary_scans_full(opts) {
if matches!(st.binary_offset, None) {
st.binary_offset = Some(nul_abs);
}
replace_nul_with_nl(carry, 0);
} else {
st.binary_offset = Some(nul_abs);
return finish_stream_binary(path, opts, e, origin, nul_abs, &mut tc, &mut st, carry, sink, ctx, paint, shape, fd, sink_mode);
}
}
}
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
let cut: u64 = last_term_end(carry, from, term);
if cut > 0 {
{
let part = &*carry;
stream_part_live(path, opts, e, &mut st, sink, ctx, paint, shape, &part[..cut as usize], sink_mode)?;
}
if should_flush(sink_mode, sink.len() as u64) {
flush(sink).map_err(rt::OneOf2::A)?;
}
carry.drain(..cut as usize);
}
from = carry.len() as u64;
if st.done {
break;
}
let prev: u64 = carry.len() as u64;
raw.clear();
let got: u64 = rt::bytes::bytes_::read_from_fd(&mut raw, fd, read_step).map_err(rt::OneOf2::A)?;
let eof: bool = got == 0;
tc.decode_chunk(&raw, eof, carry);
if !opts.text && carry.len() as u64 > prev {
let nul_rel: u64 = { let to = carry.len() as u64; find_nul_range(carry, prev, to) };
if nul_rel < carry.len() as u64 {
let nul_abs: u64 = st.base + nul_rel;
if treat_as_binary(opts, origin) && binary_scans_full(opts) {
if matches!(st.binary_offset, None) {
st.binary_offset = Some(nul_abs);
}
replace_nul_with_nl(carry, prev);
} else {
st.binary_offset = Some(nul_abs);
return finish_stream_binary(path, opts, e, origin, nul_abs, &mut tc, &mut st, carry, sink, ctx, paint, shape, fd, sink_mode);
}
}
}
if eof {
if !carry.is_empty() {
let part = &*carry;
stream_part_live(path, opts, e, &mut st, sink, ctx, paint, shape, &part[..part.len()], sink_mode)?;
if should_flush(sink_mode, sink.len() as u64) {
flush(sink).map_err(rt::OneOf2::A)?;
}
carry.clear();
}
break;
}
}
carry.clear();
finish_stream_ok(path, opts, e, st, st.base, sink, ctx, paint, shape, sink_mode)
}

/// Steps the already-read raw prefix of a transcoded non-regular stream in `step_tc` raw slices
/// (matching `search_stdin`/`stream_file_64k`), then continues through `huge_search_transcoded_from`.
pub(crate) fn stream_transcoded_raw_prefix(path: &[u8], opts: &Options, e: &Engine, init_st: StreamState, init_tc: Transcoder, bskip: u64, raw_init: Bytes, sink: &mut Bytes, ctx: &mut Ctx, paint: &Paint, shape: Shape, fd: Fd, origin: PathOrigin, sink_mode: SinkMode) -> Result<FileHit, rt::OneOf2<Errno, NotFound>> {
let mut st: StreamState = init_st;
let mut tc: Transcoder = init_tc;
let term: u8 = record_term(opts);
let mut carry: Bytes = Bytes::with_capacity(READ_BLOCK as usize);
let step_tc: u64 = if opts.text || (treat_as_binary(opts, origin) && binary_scans_full(opts)) {
CHUNK
} else {
HEAD_MAX
};
let rv = &raw_init[..];
let mut rpos: u64 = 0;
let mut dfrom: u64 = 0;
while rpos < rv.len() as u64 {
if rpos > 0 {
if let Some(left) = st.remaining {
let passthru_on: bool = opts.passthru && (matches!(opts.mode, Mode::Lines) || opts.json);
if left == 0 && st.stop_line == 0 && (!passthru_on || budget_spent(opts.limit)) {
st.done = true;
}
}
if st.done {
break;
}
let cut0: u64 = last_term_end(&carry, dfrom, term);
if cut0 > 0 {
{
let part0 = &carry[..];
stream_part_live(path, opts, e, &mut st, sink, ctx, paint, shape, &part0[..cut0 as usize], sink_mode)?;
}
if should_flush(sink_mode, sink.len() as u64) {
flush(sink).map_err(rt::OneOf2::A)?;
}
carry.drain(..cut0 as usize);
}
dfrom = carry.len() as u64;
if st.done {
break;
}
}
let hi: u64 = if rpos + step_tc < rv.len() as u64 {
rpos + step_tc
} else {
rv.len() as u64
};
let prev_d: u64 = carry.len() as u64;
if rpos == 0 {
decode_head(&mut tc, &rv[..hi as usize], bskip, false, &mut carry);
} else {
tc.decode_chunk(&rv[rpos as usize..hi as usize], false, &mut carry);
}
rpos = hi;
if !opts.text && carry.len() as u64 > prev_d {
let nul_rel0: u64 = find_nul_range(&carry, prev_d, carry.len() as u64);
if nul_rel0 < carry.len() as u64 {
let nul_abs0: u64 = st.base + nul_rel0;
if treat_as_binary(opts, origin) && binary_scans_full(opts) {
if matches!(st.binary_offset, None) {
st.binary_offset = Some(nul_abs0);
}
replace_nul_with_nl(&mut carry, prev_d);
} else {
st.binary_offset = Some(nul_abs0);
let prefix_only: bool = !opts.quiet && matches!(opts.mode, Mode::Lines) && (opts.before > 0 || opts.passthru);
if rpos < rv.len() as u64 && treat_as_binary(opts, origin) && st.matched_lines == 0 && !prefix_only {
tc.decode_chunk(&rv[rpos as usize..rv.len()], false, &mut carry);
}
return finish_stream_binary(path, opts, e, origin, nul_abs0, &mut tc, &mut st, &mut carry, sink, ctx, paint, shape, fd, sink_mode);
}
}
}
}
huge_search_transcoded_from(path, opts, e, st, tc, &mut carry, sink, ctx, paint, shape, fd, origin, step_tc, sink_mode)
}

pub fn huge_search_serial_from(path: &[u8], opts: &Options, e: &Engine, init_st: StreamState, carry: &mut Bytes, sink: &mut Bytes, ctx: &mut Ctx, paint: &Paint, shape: Shape, fd: Fd, size: u64, origin: PathOrigin, read_step: u64, sink_mode: SinkMode) -> Result<FileHit, rt::OneOf2<Errno, NotFound>> {
let mut acc: FragmentAccum = FragmentAccum { active: false, valid: 0, need_mask: 0, bits: [0u32; 8] };
let (hit, _) = huge_search_serial_from_core(path, opts, e, init_st, carry, sink, ctx, paint, shape, fd, size, origin, read_step, sink_mode, false, false, &mut acc)?;
Ok(hit)
}

pub(crate) fn huge_search_serial_from_core(path: &[u8], opts: &Options, e: &Engine, init_st: StreamState, carry: &mut Bytes, sink: &mut Bytes, ctx: &mut Ctx, paint: &Paint, shape: Shape, fd: Fd, size: u64, origin: PathOrigin, read_step: u64, sink_mode: SinkMode, sniff_carry: bool, init_utf8_bom: bool, acc: &mut FragmentAccum) -> Result<(FileHit, bool), rt::OneOf2<Errno, NotFound>> {
let mut st: StreamState = init_st;
let mut reached_eof: bool = false;
let mut from: u64 = 0;
let term: u8 = record_term(opts);
let mut check_first_bom: bool = !matches!(opts.encoding, Encoding::None) && st.base == 0 && carry.is_empty() && !init_utf8_bom;
let mut utf8_bom: bool = init_utf8_bom;
let nul_skip: NulSkip = if read_step > READ_BLOCK {
huge_nul_skip(opts, origin, e)
} else {
NulSkip::Scan
};
let skip_nul: bool = opts.text || !matches!(nul_skip, NulSkip::Scan);
// A named regular file holds back its last searched 64 KiB from printing, so a NUL past it
// still finds every line of ripgrep's read buffer unprinted ([[finish_late_nul]]).
let late: bool = size > 0 && late_nul_named(opts, origin);
let hold: u64 = if size > 0 {
late_nul_hold(opts, origin, shape)
} else {
0
};
let align_nul: bool = hold == 0 && chunk_aligns_nul(opts, origin, skip_nul, read_step, size);
// For hold > 0 the searched prefix ends at len - hold; remember how far the prefix is known
// to contain no terminator so an unbroken huge line never rescans its whole body per read.
let mut no_term_before: u64 = 0;
let mut head: u64 = 0;
let direct_count: bool = is_count_only(opts);
let direct_human: bool = !direct_count && (is_direct_human(opts, paint.fmt.color, shape) || is_direct_only_match(opts, paint.fmt.color, shape, e));
let mut direct_path: Bytes = if direct_human {
display_path(path, opts.with_filename)
} else {
Bytes::new()
};
let want_cap: u64 = if hold > 0 {
read_step * 4
} else {
read_step
};
if read_step > READ_BLOCK && carry.capacity() as u64 != want_cap {
if (carry.len() as u64) < want_cap {
let mut next_carry: Bytes = Bytes::with_capacity(want_cap as usize);
if !carry.is_empty() {
rt::push_bytes(&mut next_carry, carry);
}
*carry = next_carry;
}
}
if let Some(left) = st.remaining {
let passthru_on: bool = opts.passthru && (matches!(opts.mode, Mode::Lines) || opts.json);
if left == 0 && st.stop_line == 0 && (!passthru_on || budget_spent(opts.limit)) {
carry.clear();
return Ok((finish_stream_ok(path, opts, e, st, size, sink, ctx, paint, shape, sink_mode)?, false));
}
}
if sniff_carry && !carry.is_empty() && st.base == 0 && !matches!(opts.encoding, Encoding::None) {
let (tc0, bskip) = Transcoder::sniff(opts.encoding, carry);
if tc0.needs_decode() {
let raw_init: Bytes = std::mem::take(carry);
*carry = Bytes::new();
return Ok((stream_transcoded_raw_prefix(path, opts, e, st, tc0, bskip, raw_init, sink, ctx, paint, shape, fd, origin, sink_mode)?, false));
}
}
if !carry.is_empty() && !skip_nul {
let init_nul: u64 = { let to = carry.len() as u64; find_nul_range(carry, 0, to) };
if init_nul < carry.len() as u64 {
let nul_abs: u64 = st.base + init_nul;
if treat_as_binary(opts, origin) && binary_scans_full(opts) {
if matches!(st.binary_offset, None) {
st.binary_offset = Some(nul_abs);
}
} else if nul_abs >= READ_BLOCK && (read_step > READ_BLOCK || carry.len() as u64 > READ_BLOCK) {
return Ok((finish_huge_nul(path, opts, e, origin, nul_abs, from, &mut st, carry, sink, ctx, paint, shape, fd, size, sink_mode)?, false));
} else {
st.binary_offset = Some(nul_abs);
let mut raw_tc: Transcoder = if utf8_bom {
Transcoder::from_bom(BomKind::Utf8)
} else {
Transcoder::passthrough()
};
return Ok((finish_stream_binary(path, opts, e, origin, nul_abs, &mut raw_tc, &mut st, carry, sink, ctx, paint, shape, fd, sink_mode)?, false));
}
}
}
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
let avail: u64 = carry.len() as u64 - head;
let scan_len: u64 = if align_nul {
aligned_read_block_len(st.base, avail)
} else {
avail
};
let cut: u64 = if hold == 0 {
last_term_end(&carry[..scan_len as usize], from, term)
} else if avail > hold {
let limit: u64 = avail - hold;
if limit <= no_term_before {
0
} else {
let c: u64 = last_term_end(&carry[head as usize..(head + limit) as usize], no_term_before, term);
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
if acc.active {
if let Some(c) = &opts.fragments {
acc.feed(c, &carry[head as usize..(head + cut) as usize]);
}
}
if direct_count {
let n: u64 = count_part(&carry[head as usize..(head + cut) as usize], opts, e, st.remaining).map_err(rt::OneOf2::A)?;
st.matched_lines = st.matched_lines + n;
spend_budget(&mut st, n, false, 0, 0);
st.base = st.base + cut;
} else if direct_human {
{
let seg = &carry[head as usize..(head + cut) as usize];
let hh: HumanHit = scan_human_block_reuse(seg, &mut direct_path, st.line_no, opts, e, st.remaining, sink).map_err(rt::OneOf2::A)?;
let n: u64 = hh.matched_lines;
st.matched_lines = st.matched_lines + n;
st.matches += hh.matches;
{ let stop_off = st.base + hh.last_full_end; spend_budget(&mut st, n, true, stop_off, 0) };
st.base = st.base + cut;
if opts.line_number && !st.done {
st.line_no = hh.number + count_byte_avx2(&seg[hh.counted_at as usize..seg.len()], NL);
}
}
if should_flush(sink_mode, sink.len() as u64) {
flush(sink).map_err(rt::OneOf2::A)?;
}
} else {
{
let part = &*carry;
stream_part_live(path, opts, e, &mut st, sink, ctx, paint, shape, &part[head as usize..(head + cut) as usize], sink_mode)?;
}
if should_flush(sink_mode, sink.len() as u64) {
flush(sink).map_err(rt::OneOf2::A)?;
}
}
if hold > 0 {
head = head + cut;
} else {
carry.drain(..cut as usize);
}
}
from = if hold == 0 {
scan_len - cut
} else {
0
};
if st.done {
break;
}
if head > 0 && (carry.capacity() as u64 - carry.len() as u64) < read_step {
carry.drain(..head as usize);
head = 0;
}
let mut prev: u64 = carry.len() as u64;
let avail_pre: u64 = prev - head;
let got: u64 = if read_step > READ_BLOCK {
let spare: u64 = if carry.capacity() as u64 > prev && carry.capacity() as u64 - prev >= READ_BLOCK {
1
} else if avail_pre >= read_step {
// Unbroken huge line: grow geometrically (up to remaining regular file size, cap 16 MiB)
// to avoid repeated `mremap` copies.
let mut g: u64 = if avail_pre < 4194304 {
avail_pre
} else {
4194304
};
if size > st.base + avail_pre {
let rem_sz: u64 = size - st.base - avail_pre;
g = if rem_sz <= 16777216 {
rem_sz
} else if g < rem_sz {
g
} else {
rem_sz
};
}
if g < read_step {
read_step
} else {
g
}
} else {
read_step
};
if align_nul {
read_chunk_aligned(fd, carry, st.base + avail_pre, spare).map_err(rt::OneOf2::A)?
} else {
rt::bytes::bytes_::read_from_fd(carry, fd, spare).map_err(rt::OneOf2::A)?
}
} else {
read_append(fd, carry, read_step, read_step).map_err(rt::OneOf2::A)?
};
if got == 0 {
if head > 0 {
carry.drain(..head as usize);
head = 0;
}
if !carry.is_empty() {
if acc.active {
if let Some(c) = &opts.fragments {
acc.feed(c, carry);
}
}
if direct_count {
let n: u64 = count_part(carry, opts, e, st.remaining).map_err(rt::OneOf2::A)?;
st.matched_lines = st.matched_lines + n;
spend_budget(&mut st, n, false, 0, 0);
st.base = st.base + carry.len() as u64;
} else if direct_human {
{
let seg = &*carry;
let hh: HumanHit = scan_human_block_reuse(seg, &mut direct_path, st.line_no, opts, e, st.remaining, sink).map_err(rt::OneOf2::A)?;
let n: u64 = hh.matched_lines;
st.matched_lines = st.matched_lines + n;
st.matches += hh.matches;
{ let stop_off = st.base + hh.last_full_end; spend_budget(&mut st, n, true, stop_off, 0) };
st.base = st.base + seg.len() as u64;
}
if should_flush(sink_mode, sink.len() as u64) {
flush(sink).map_err(rt::OneOf2::A)?;
}
} else {
let part = &*carry;
stream_part_live(path, opts, e, &mut st, sink, ctx, paint, shape, &part[..part.len()], sink_mode)?;
if should_flush(sink_mode, sink.len() as u64) {
flush(sink).map_err(rt::OneOf2::A)?;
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
carry.drain(..head as usize);
prev = prev - head;
head = 0;
}
let (tc0, bskip) = Transcoder::sniff(opts.encoding, carry);
let tc: Transcoder = tc0;
if matches!(tc.bom, BomKind::Utf8) {
carry.drain(..bskip as usize);
utf8_bom = true;
} else if tc.needs_decode() {
let raw_init: Bytes = std::mem::take(carry);
*carry = Bytes::with_capacity(READ_BLOCK as usize);
return Ok((stream_transcoded_raw_prefix(path, opts, e, st, tc, bskip, raw_init, sink, ctx, paint, shape, fd, origin, sink_mode)?, false));
}
}
if !skip_nul {
let mut nul_rel: u64 = { let to = carry.len() as u64; find_nul_range(carry, prev, to) };
if nul_rel < carry.len() as u64 {
if head > 0 {
nul_rel = nul_rel - head;
carry.drain(..head as usize);
head = 0;
}
let nul_abs: u64 = st.base + nul_rel;
if late {
if let Some(hit) = finish_late_nul(path, opts, e, nul_abs, &mut st, carry, sink, ctx, paint, shape, fd, sink_mode, origin)? {
return Ok((hit, false));
}
}
if treat_as_binary(opts, origin) && binary_scans_full(opts) {
// Raw NUL bytes stay line content in `--json`/count: only `\n` breaks a line.
if matches!(st.binary_offset, None) {
st.binary_offset = Some(nul_abs);
}
} else if nul_abs >= READ_BLOCK && (read_step > READ_BLOCK || hold > 0) {
return Ok((finish_huge_nul(path, opts, e, origin, nul_abs, from, &mut st, carry, sink, ctx, paint, shape, fd, size, sink_mode)?, false));
} else {
st.binary_offset = Some(nul_abs);
let mut raw_tc: Transcoder = if utf8_bom {
Transcoder::from_bom(BomKind::Utf8)
} else {
Transcoder::passthrough()
};
return Ok((finish_stream_binary(path, opts, e, origin, nul_abs, &mut raw_tc, &mut st, carry, sink, ctx, paint, shape, fd, sink_mode)?, false));
}
}
}
}
if head > 0 {
carry.drain(..head as usize);
}
let clean_eof: bool = reached_eof && matches!(st.binary_offset, None);
carry.clear();
Ok((finish_stream_ok(path, opts, e, st, size, sink, ctx, paint, shape, sink_mode)?, clean_eof))
}

/// Parallel `Fd.pread` range search for single large files `>= PAR_HUGE_MIN` (`2 MiB`): partitions
/// `[0..size)` into `workers` disjoint whole-line segments, each streamed into a private 512 KiB
/// buffer with flat RSS; falls back to exact 64 KiB `huge_search_serial` if any NUL byte appears.
pub fn huge_search_par(path: &[u8], opts: &Options, e: &Engine, workers: u64, origin: PathOrigin, carry: &mut Bytes, sink: &mut Bytes, ctx: &mut Ctx, paint: &Paint, shape: Shape, fd: Fd, raw_fd: i32, size: u64, sink_mode: SinkMode) -> Result<FileHit, rt::OneOf2<Errno, NotFound>> {
if size < PAR_HUGE_MIN || workers <= 1 {
return huge_search_serial(path, opts, e, carry, sink, ctx, paint, shape, fd, size, origin, CHUNK, sink_mode);
}
par_pread_file(path, opts, e, workers, origin, carry, sink, ctx, paint, shape, fd, raw_fd, size, sink_mode)
}

/// `a + b`, clamped at `std.u64.MAX` so huge `-A`/`-C` counts never overflow-trap.
#[inline]
pub fn sat_add(a: u64, b: u64) -> u64 {
a.saturating_add(b)
}

/// The last line a budget's `-A` window may print: the line the budget was met on plus `after`,
/// or the last reported line plus `after` when the block held fewer matches than the budget.
pub fn window_end(found: &Scan, limit: Option<u64>, after: u64) -> u64 {
let n: u64 = found.lines.len() as u64;
if n == 0 {
return 0;
}
match limit {
Some(lim) => if lim > 0 && lim <= n {
sat_add(found.lines[(lim - 1) as usize].number, after)
} else {
sat_add(found.lines[(n - 1) as usize].number, after)
},
None => sat_add(found.lines[(n - 1) as usize].number, after),
}
}

/// How much of a streamed file was searched: through the last matched line when a `-m` budget
/// stopped the read, otherwise the binary stop offset or the whole file / pipe byte count.
pub fn hit_search(st: StreamState, size: u64) -> u64 {
match st.stopped {
Some(at) => at,
// A binary scan searched only up to its first NUL, however far the line/count scan read.
None => match st.binary_offset {
Some(at) => at,
None => if size == 0 {
st.base
} else {
size
},
},
}
}
