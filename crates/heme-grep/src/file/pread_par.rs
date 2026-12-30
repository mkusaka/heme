//! `apps/bgrep/file/pread_par.blood`.
use crate::*;

pub(crate) const PREAD_PEEK: u64 = 4096;

pub(crate) const RENDER_SUB_CHUNK: u64 = 16_384;

/// Maximum capacity retained for a single recycled stripe buffer so one giant line cannot pin RAM.
pub(crate) const PREAD_MAX_RECYCLE_CAP: u64 = 2_097_152;

/// Maximum aggregate capacity retained across one wave buffer pool.
pub(crate) const PREAD_MAX_POOL_BYTES: u64 = 16_777_216;

/// Bounded LIFO pool of cleared `Bytes` buffers reused across `par_pread_file` waves.
#[derive(Debug)]
pub struct PreadBufPool {
pub(crate) bufs: Vec<Bytes>,
pub(crate) total_cap: u64,
}

impl PreadBufPool {
pub fn new() -> PreadBufPool {
PreadBufPool { bufs: Vec::new(), total_cap: 0 }
}
}

impl PreadBufPool {
pub fn len(&self) -> u64 {
self.bufs.len() as u64
}
}

impl PreadBufPool {
pub fn clear(&mut self) {
self.bufs = Vec::new();
self.total_cap = 0;
}
}

impl PreadBufPool {
pub fn take(&mut self) -> Bytes {
match self.bufs.pop().ok_or(NotFound {}) {
Ok(b) => {
let c: u64 = b.capacity() as u64;
self.total_cap = if self.total_cap >= c {
self.total_cap - c
} else {
0
};
b
},
Err(_) => Bytes::new(),
}
}
}

impl PreadBufPool {
pub fn give(&mut self, mut b: Bytes) {
let c: u64 = b.capacity() as u64;
if c == 0 || c > PREAD_MAX_RECYCLE_CAP || c > PREAD_MAX_POOL_BYTES - self.total_cap {
return;
}
b.clear();
self.total_cap += c;
self.bufs.push(b);
}
}

#[inline]
pub(crate) fn keep_recycled_buf(b: Bytes) -> Bytes {
if b.capacity() as u64 > PREAD_MAX_RECYCLE_CAP {
Bytes::new()
} else {
b
}
}

#[inline]
pub(crate) fn split_out_buf(out: Bytes) -> (Bytes, Bytes) {
if out.is_empty() {
(Bytes::new(), keep_recycled_buf(out))
} else {
(out, Bytes::new())
}
}

#[derive(Debug)]
pub(crate) struct WaveBufPools {
pub(crate) ins: PreadBufPool,
pub(crate) outs: PreadBufPool,
}

#[derive(Clone, Copy, Debug)]
pub struct SliceRange {
pub start: u64,
pub end: u64,
}

/// Splits `window` into up to `workers` line-aligned non-empty sub-ranges.
pub fn split_line_slices(window: &[u8], workers: u64) -> Vec<SliceRange> {
if window.is_empty() {
return Vec::new();
}
let w: u64 = if workers <= 1 {
1
} else if workers > PAR_MAX_WORKERS {
PAR_MAX_WORKERS
} else {
workers
};
if w == 1 {
return vec![SliceRange { start: 0, end: window.len() as u64 }];
}
let mut out: Vec<SliceRange> = Vec::with_capacity(w as usize);
let mut cur: u64 = 0;
for k in 1..w {
if cur >= window.len() as u64 {
break;
}
let target: u64 = (window.len() as u64 * k) / w;
let seek_from: u64 = if target > cur {
target
} else {
cur
};
let nl: u64 = rt::bytes::find_byte(window, seek_from, window.len() as u64, NL);
let end: u64 = if nl < window.len() as u64 {
nl + 1
} else {
window.len() as u64
};
if end > cur {
out.push(SliceRange { start: cur, end });
cur = end;
}
}
if cur < window.len() as u64 {
out.push(SliceRange { start: cur, end: window.len() as u64 });
}
out
}

/// Whether a sub-2 MiB buffered medium file is CPU-heavy enough to fan out across workers.
pub fn engine_wants_par(opts: &Options, e: &Engine) -> bool {
if opts.multiline {
return false;
}
if opts.invert || opts.json {
return true;
}
match e {
Engine::Literal { needle, fold, fold_needle, .. } => {
*fold && !rt::bytes::is_ascii(needle) && (match fold_needle {
Some(fn_) => !fn_.has_anchor,
None => true,
})
},
Engine::Literals { plan, has_empty, .. } => {
*has_empty || (plan.fold && !all_needles_ascii(&plan.needles)) || (!plan.each && matches!(plan.small_pair, None) && matches!(plan.teddy, None) && matches!(plan.set_range, None) && matches!(plan.pair_set, None))
},
Engine::Regex { matcher, ascii_matcher, hints, .. } => {
if hints.len() != 1 {
return true;
}
let hlen: u64 = hints[0].len() as u64;
!((matcher.has_flat_dfa() && hlen >= 3) || (!opts.only_matching && matches!(ascii_matcher, None) && hlen >= 4))
},
Engine::Pcre { .. } => true,
}
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct SliceScanCfg {
pub(crate) need_lines: bool,
pub(crate) keep_scan: bool,
pub(crate) spans: bool,
pub(crate) limit_one: bool,
}

#[derive(Debug)]
pub struct SliceOut {
pub errno_code: i32,
pub matched_lines: u64,
pub matches: u64,
pub nl_count: u64,
pub first_full_end: u64,
pub nul_at: u64,
pub scan: Scan,
}

pub(crate) fn scan_one_slice(data: &[u8], opts: &Options, engine: &Engine, cfg: SliceScanCfg) -> SliceOut {
if !opts.text {
let nul: u64 = find_nul_range(data, 0, data.len() as u64);
if nul < data.len() as u64 {
return SliceOut { matched_lines: 0, matches: 0, nl_count: 0, first_full_end: 0, nul_at: nul, scan: Scan { lines: Vec::new(), binary: true }, errno_code: 0 };
}
}
let limit: Option<u64> = if cfg.limit_one {
Some(1)
} else {
None
};
if !cfg.keep_scan && !cfg.spans && !cfg.need_lines && !cfg.limit_one {
return match 'try_2: {
Ok(SliceOut { matched_lines: match count_block(data, opts, engine, limit) { Ok(v) => v, Err(e) => break 'try_2 Err(e) }, matches: 0, nl_count: 0, first_full_end: 0, nul_at: 0, scan: Scan { lines: Vec::new(), binary: false }, errno_code: 0 })
} { Ok(v) => v, Err(Errno { code }) => SliceOut { errno_code: code, matched_lines: 0, matches: 0, nl_count: 0, first_full_end: 0, nul_at: 0, scan: Scan { lines: Vec::new(), binary: false } }, };
}
let found_res: Result<Scan, i32> = match 'try_3: {
Ok(Ok(match scan_block(data, opts, engine, limit, cfg.spans) { Ok(v) => v, Err(e) => break 'try_3 Err(e) }))
} { Ok(v) => v, Err(Errno { code }) => Err(code), };
let found: Scan = match found_res {
Ok(f) => f,
Err(code) => return SliceOut { errno_code: code, matched_lines: 0, matches: 0, nl_count: 0, first_full_end: 0, nul_at: 0, scan: Scan { lines: Vec::new(), binary: false } },
};
let ml: u64 = found.lines.len() as u64;
let mc: u64 = if cfg.spans {
submatch_total_for(&found, suppress_zero_span_floor(opts))
} else {
0
};
let ffe: u64 = if ml > 0 {
found.lines[0].full_end
} else {
0
};
let nlc: u64 = if cfg.need_lines {
count_byte_avx2(data, NL)
} else {
0
};
let kept: Scan = if cfg.keep_scan {
found
} else {
Scan { lines: Vec::new(), binary: false }
};
SliceOut { matched_lines: ml, matches: mc, nl_count: nlc, first_full_end: ffe, nul_at: 0, scan: kept, errno_code: 0 }
}

pub(crate) fn ensure_file_header(st: &mut StreamState, sink: &mut Bytes, path: &[u8], opts: &Options, color: bool, gap: HeadingGap) -> bool {
if st.started {
return false;
}
if opts.json {
let jb: u64 = sink.len() as u64;
let jpath_1: Bytes = json_path(path, opts);
json_begin(sink, &jpath_1);
st.bytes_printed += sink.len() as u64 - jb;
st.started = true;
false
} else if use_heading(opts) {
let jb: u64 = if opts.stats {
sink.len() as u64
} else {
0
};
let shown: Bytes = shown_path_bytes(path, opts.path_separator, rt::path::host_flavor());
push_heading(sink, &shown, fmt_for(opts, color), opts.with_filename, gap);
if opts.stats {
st.bytes_printed += stats_visible_len(&sink[jb as usize..sink.len()], color);
}
st.started = true;
true
} else {
false
}
}

pub(crate) fn emit_buf_to_sink(sink: &mut Bytes, data: &[u8], sink_mode: SinkMode) -> Result<(), Errno> {
if data.is_empty() {
return Ok(());
}
if matches!(sink_mode, SinkMode::Flush) {
write_bytes(sink, data)
} else {
rt::push_bytes(sink, data);
Ok(())
}
}

/// Scans a whole-line `window` across `workers` threads, updating `st` (including pre-NUL matches).
pub fn stream_window_par(path: &[u8], opts: &Options, e: &Engine, workers: u64, st: &mut StreamState, sink: &mut Bytes, gap: HeadingGap, color: bool, shape: Shape, window: &[u8]) -> Result<Vec<Bytes>, Errno> {
let ranges: Vec<SliceRange> = split_line_slices(window, workers);
if ranges.is_empty() {
return Ok(Vec::new());
}
let limit_one: bool = quits_on_first_match(opts);
let render_lines: bool = !matches!(shape, Shape::Quiet) && (matches!(opts.mode, Mode::Lines) || opts.json);
let spans: bool = needs_spans(opts, color);
let need_lines: bool = render_lines && (opts.line_number || opts.json);
let cfg: SliceScanCfg = SliceScanCfg { need_lines, keep_scan: render_lines, spans, limit_one };
let r_view = &ranges[..];
let outs: Vec<SliceOut> = rt::tasks::run_workers::<SliceOut>(ranges.len() as u64, |idx| {
let r: SliceRange = r_view[idx as usize];
scan_one_slice(&window[r.start as usize..r.end as usize], opts, e, cfg)
});
for k in 0..outs.len() as u64 {
if outs[k as usize].errno_code != 0 {
return Err(Errno { code: outs[k as usize].errno_code });
}
}
let mut bin_k: u64 = outs.len() as u64;
for k in 0..outs.len() as u64 {
if outs[k as usize].scan.binary {
bin_k = k;
break;
}
}
if bin_k < outs.len() as u64 {
st.binary_offset = Some(st.base + ranges[bin_k as usize].start + outs[bin_k as usize].nul_at);
st.done = true;
let mut pre_hits: u64 = 0;
for k in 0..bin_k {
pre_hits += outs[k as usize].matched_lines;
}
if st.matched_lines + pre_hits > 0 {
if render_lines && pre_hits > 0 {
let _ = ensure_file_header(st, sink, path, opts, color, gap);
}
let mut cur_line: u64 = st.line_no;
for k in 0..bin_k {
if render_lines && outs[k as usize].matched_lines > 0 {
let r: SliceRange = ranges[k as usize];
let jb: u64 = if opts.json || opts.stats {
sink.len() as u64
} else {
0
};
render_scan_block(sink, path, &window[r.start as usize..r.end as usize], &outs[k as usize].scan, cur_line, st.base + r.start, opts, e, color);
if opts.json || opts.stats {
st.bytes_printed += stats_visible_len(&sink[jb as usize..sink.len()], color && !opts.json);
}
}
st.matched_lines += outs[k as usize].matched_lines;
st.matches += outs[k as usize].matches;
cur_line += outs[k as usize].nl_count;
}
st.base += ranges[bin_k as usize].start;
st.line_no = cur_line;
}
return Ok(Vec::new());
}
if limit_one {
for k in 0..outs.len() as u64 {
if outs[k as usize].matched_lines > 0 {
st.matched_lines += 1;
st.matches += outs[k as usize].matches;
st.remaining = Some(0);
if !is_count_only(opts) {
st.stopped = Some(st.base + ranges[k as usize].start + outs[k as usize].first_full_end);
}
st.base += window.len() as u64;
st.done = true;
return Ok(Vec::new());
}
}
st.base += window.len() as u64;
return Ok(Vec::new());
}
let mut total_hits: u64 = 0;
let mut total_matches: u64 = 0;
let mut first_lines: Vec<u64> = Vec::with_capacity(outs.len());
let mut bases: Vec<u64> = Vec::with_capacity(outs.len());
let mut cur_line: u64 = st.line_no;
for k in 0..outs.len() as u64 {
first_lines.push(cur_line);
bases.push(st.base + ranges[k as usize].start);
total_hits += outs[k as usize].matched_lines;
total_matches += outs[k as usize].matches;
cur_line += outs[k as usize].nl_count;
}
let mut parts: Vec<Bytes> = Vec::new();
if render_lines && total_hits > 0 {
let _ = ensure_file_header(st, sink, path, opts, color, gap);
if total_hits >= PAR_RENDER_MIN_LINES && ranges.len() > 1 {
let o_view = &outs[..];
let fl_view = &first_lines[..];
let b_view = &bases[..];
parts = rt::tasks::run_workers::<Bytes>(ranges.len() as u64, |idx| {
let mut part: Bytes = Bytes::new();
if o_view[idx as usize].matched_lines > 0 {
let r: SliceRange = r_view[idx as usize];
render_scan_block(&mut part, path, &window[r.start as usize..r.end as usize], &o_view[idx as usize].scan, fl_view[idx as usize], b_view[idx as usize], opts, e, color);
}
part
});
} else {
for k in 0..outs.len() as u64 {
if outs[k as usize].matched_lines == 0 {
continue;
}
let r: SliceRange = ranges[k as usize];
let jb: u64 = if opts.json || opts.stats {
sink.len() as u64
} else {
0
};
render_scan_block(sink, path, &window[r.start as usize..r.end as usize], &outs[k as usize].scan, first_lines[k as usize], bases[k as usize], opts, e, color);
if opts.json || opts.stats {
st.bytes_printed += stats_visible_len(&sink[jb as usize..sink.len()], color && !opts.json);
}
}
}
}
st.matched_lines += total_hits;
st.matches += total_matches;
st.base += window.len() as u64;
st.line_no = cur_line;
Ok(parts)
}

// ---------------------------------------------------------------------------
// Parallel `Bytes.read_at` (`pread`) over disjoint 256 KiB windows (`>= 2 MiB`)
// ---------------------------------------------------------------------------
#[derive(Clone, Copy, Debug)]
pub(crate) struct PreadJob {
pub(crate) raw_fd: i32,
pub(crate) file_size: u64,
pub(crate) nom_start: u64,
pub(crate) nom_end: u64,
pub(crate) is_first_in_wave: bool,
pub(crate) skip_nul: bool,
pub(crate) direct_human_no_ln: bool,
pub(crate) render_in_worker: bool,
pub(crate) is_context: bool,
pub(crate) count_only: bool,
pub(crate) need_lines: bool,
pub(crate) keep_scan: bool,
pub(crate) spans: bool,
pub(crate) limit_one: bool,
pub(crate) color: bool,
}

#[derive(Debug)]
pub(crate) struct PreadRes {
pub(crate) errno_code: i32,
pub(crate) saw_nul: bool,
pub(crate) real_start: u64,
pub(crate) real_end: u64,
pub(crate) nl_count: u64,
pub(crate) matched_lines: u64,
pub(crate) matches: u64,
pub(crate) first_full_end: u64,
/// Absolute file offset right after the last matched line in this window, or `0` when none
/// matched, `count_only` skipped line offsets, or scanning is deferred to `emit_pread_prefix`.
pub(crate) last_match_end: u64,
pub(crate) direct_out: Bytes,
pub(crate) buf: Bytes,
pub(crate) local_start: u64,
pub(crate) local_end: u64,
pub(crate) scan: Scan,
}

pub(crate) fn pread_empty(real_start: u64, real_end: u64, errno_code: i32, saw_nul: bool) -> PreadRes {
PreadRes { errno_code, saw_nul, real_start, real_end, last_match_end: 0, direct_out: Bytes::new(), buf: Bytes::new(), scan: Scan { lines: Vec::new(), binary: saw_nul }, nl_count: 0, matched_lines: 0, matches: 0, first_full_end: 0, local_start: 0, local_end: 0 }
}

#[inline]
pub(crate) fn advance_last_match_end(st: &mut StreamState, end: u64) {
if end > st.last_match_end {
st.last_match_end = end;
}
}

#[derive(Debug)]
pub(crate) struct RenderedPart {
pub(crate) errno_code: i32,
pub(crate) out: Bytes,
pub(crate) matched_lines: u64,
pub(crate) matches: u64,
pub(crate) first_full_end: u64,
pub(crate) last_match_end: u64,
}

/// Shared 16 KiB line-aligned scan+render loop so `Scan` stays L1-hot on dense `--json`/`-o`/`--color`.
pub(crate) fn render_subchunks(sl: &[u8], first_line: u64, track_lines: bool, real_start: u64, path: &[u8], opts: &Options, engine: &Engine, color: bool, limit: Option<u64>, spans: bool, out_in: Bytes) -> RenderedPart {
let mut out: Bytes = out_in;
out.clear();
let mut ml_sum: u64 = 0;
let mut mc_sum: u64 = 0;
let mut ffe: u64 = 0;
let mut lfe: u64 = 0;
let mut cur_ln: u64 = first_line;
let mut pos: u64 = 0;
while pos < sl.len() as u64 {
let sub_end: u64 = if sl.len() as u64 - pos <= RENDER_SUB_CHUNK {
sl.len() as u64
} else {
let nl: u64 = rt::bytes::find_byte(sl, pos + RENDER_SUB_CHUNK, sl.len() as u64, NL);
if nl < sl.len() as u64 {
nl + 1
} else {
sl.len() as u64
}
};
let sub = &sl[pos as usize..sub_end as usize];
let found_res: Result<Scan, i32> = match 'try_12: {
Ok(Ok(match scan_block(sub, opts, engine, limit, spans) { Ok(v) => v, Err(e) => break 'try_12 Err(e) }))
} { Ok(v) => v, Err(Errno { code }) => Err(code), };
let found: Scan = match found_res {
Ok(f) => f,
Err(code) => return RenderedPart { errno_code: code, out: Bytes::new(), matched_lines: 0, matches: 0, first_full_end: 0, last_match_end: 0 },
};
let fl: u64 = found.lines.len() as u64;
if fl > 0 {
if ml_sum == 0 {
ffe = pos + found.lines[0].full_end;
if opts.json && fl >= 16 {
let mult: u64 = if !sub.is_empty() {
(sl.len() as u64 + sub.len() as u64 - 1) / sub.len() as u64
} else {
1
};
let est: u64 = mult * fl * (path.len() as u64 + 200);
let cap: u64 = if est > 262_144 {
262_144
} else {
est
};
bytes_reserve(&mut out, cap);
}
}
lfe = pos + found.lines[(fl - 1) as usize].full_end;
ml_sum += fl;
if spans {
mc_sum += submatch_total_for(&found, suppress_zero_span_floor(opts));
}
render_scan_block(&mut out, path, sub, &found, cur_ln, real_start + pos, opts, engine, color);
}
if track_lines && sub_end < sl.len() as u64 {
cur_ln += count_byte_avx2(sub, NL);
}
pos = sub_end;
}
let last_match_end: u64 = if ml_sum > 0 {
real_start + lfe
} else {
0
};
RenderedPart { out, matched_lines: ml_sum, matches: mc_sum, first_full_end: ffe, last_match_end, errno_code: 0 }
}

pub(crate) fn run_one_pread_job(job: PreadJob, path: &[u8], opts: &Options, engine: &Engine, reuse_buf: Bytes, reuse_out: Bytes) -> (PreadRes, Bytes, Bytes) {
let nom_len: u64 = job.nom_end - job.nom_start;
let rem_total: u64 = job.file_size - job.nom_start;
let ask_first: u64 = if job.nom_end >= job.file_size {
nom_len
} else if rem_total < nom_len + PREAD_PEEK {
rem_total
} else {
nom_len + PREAD_PEEK
};
let mut buf: Bytes = reuse_buf;
let mut rout: Bytes = reuse_out;
buf.clear();
if (buf.capacity() as u64) < ask_first {
bytes_reserve(&mut buf, ask_first);
}
let rerr: i32 = match 'try_13: {
let _ = match rt::bytes::bytes_::read_at(&mut buf, job.raw_fd, job.nom_start, ask_first) { Ok(v) => v, Err(e) => break 'try_13 Err(e) };
Ok(0)
} { Ok(v) => v, Err(Errno { code }) => code, };
if rerr != 0 {
return (pread_empty(job.nom_start, job.nom_start, rerr, false), keep_recycled_buf(buf), rout);
}
let local_start: u64 = if job.is_first_in_wave {
0
} else {
let v0 = &buf[..];
let nl0: u64 = rt::bytes::find_byte(v0, 0, v0.len() as u64, NL);
if nl0 >= v0.len() as u64 {
let has_nul: bool = !job.skip_nul && find_nul_range(v0, 0, v0.len() as u64) < v0.len() as u64;
return (pread_empty(job.nom_end, job.nom_end, 0, has_nul), keep_recycled_buf(buf), rout);
}
nl0 + 1
};
let mut local_end: u64 = buf.len() as u64;
if job.nom_end < job.file_size && nom_len < buf.len() as u64 {
let nl1: u64 = rt::bytes::find_byte(&buf, nom_len, buf.len() as u64, NL);
if nl1 < buf.len() as u64 {
local_end = nl1 + 1;
} else {
loop {
let cur_abs: u64 = job.nom_start + buf.len() as u64;
if cur_abs >= job.file_size {
local_end = buf.len() as u64;
break;
}
let step: u64 = if job.file_size - cur_abs < READ_BLOCK {
job.file_size - cur_abs
} else {
READ_BLOCK
};
let prev_len: u64 = buf.len() as u64;
let ext: i32 = match 'try_15: {
Ok(if (match rt::bytes::bytes_::read_at(&mut buf, job.raw_fd, cur_abs, step) { Ok(v) => v, Err(e) => break 'try_15 Err(e) }) == 0 {
-1
} else {
0
})
} { Ok(v) => v, Err(Errno { code }) => code, };
if ext > 0 {
return (pread_empty(job.nom_start, job.nom_start, ext, false), keep_recycled_buf(buf), rout);
}
if ext < 0 {
local_end = buf.len() as u64;
break;
}
let nlx: u64 = rt::bytes::find_byte(&buf, prev_len, buf.len() as u64, NL);
if nlx < buf.len() as u64 {
local_end = nlx + 1;
break;
}
}
}
}
let real_start: u64 = job.nom_start + local_start;
let real_end: u64 = job.nom_start + local_end;
if local_start >= local_end {
return (pread_empty(real_start, real_start, 0, false), keep_recycled_buf(buf), rout);
}
let full_view = &buf[..];
if !job.skip_nul && find_nul_range(full_view, if job.is_first_in_wave {
0
} else {
local_start
}, local_end) < local_end {
return (pread_empty(real_start, real_end, 0, true), keep_recycled_buf(buf), rout);
}
let slice = &full_view[local_start as usize..local_end as usize];
let limit: Option<u64> = if job.limit_one {
Some(1)
} else {
None
};
if job.count_only && !job.need_lines {
return match count_block(slice, opts, engine, limit) {
Ok(ml) => {
let mut r: PreadRes = pread_empty(real_start, real_end, 0, false);
r.matched_lines = ml;
(r, keep_recycled_buf(buf), rout)
},
Err(Errno { code }) => (pread_empty(real_start, real_end, code, false), keep_recycled_buf(buf), rout),
};
}
if job.direct_human_no_ln {
rout.clear();
return match scan_human_block(slice, path, 1, opts, engine, None, rout) {
Ok((hh, rendered)) => {
let (dout, kout) = split_out_buf(rendered);
let last_match_end: u64 = if hh.matched_lines > 0 {
real_start + hh.last_full_end
} else {
0
};
(PreadRes { real_start, real_end, matched_lines: hh.matched_lines, first_full_end: hh.last_full_end, last_match_end, direct_out: dout, buf: Bytes::new(), scan: Scan { lines: Vec::new(), binary: false }, errno_code: 0, saw_nul: false, nl_count: 0, matches: 0, local_start: 0, local_end: 0 }, keep_recycled_buf(buf), kout)
},
Err(Errno { code }) => (pread_empty(real_start, real_end, code, false), keep_recycled_buf(buf), Bytes::new()),
};
}
if job.render_in_worker {
let rp: RenderedPart = render_subchunks(slice, 1, false, real_start, path, opts, engine, job.color, limit, job.spans, rout);
if rp.errno_code != 0 {
return (pread_empty(real_start, real_end, rp.errno_code, false), keep_recycled_buf(buf), keep_recycled_buf(rp.out));
}
let (dout, kout) = split_out_buf(rp.out);
return (PreadRes { real_start, real_end, matched_lines: rp.matched_lines, matches: rp.matches, first_full_end: rp.first_full_end, last_match_end: rp.last_match_end, direct_out: dout, buf: Bytes::new(), scan: Scan { lines: Vec::new(), binary: false }, errno_code: 0, saw_nul: false, nl_count: 0, local_start: 0, local_end: 0 }, keep_recycled_buf(buf), kout);
}
if job.keep_scan && !job.is_context && !job.limit_one {
let nl_count: u64 = if job.need_lines {
count_byte_avx2(slice, NL)
} else {
0
};
let has_one: bool = match count_block(slice, opts, engine, Some(1)) {
Ok(c) => c > 0,
Err(Errno { code }) => return (pread_empty(real_start, real_end, code, false), keep_recycled_buf(buf), rout),
};
if has_one {
return (PreadRes { real_start, real_end, nl_count, matched_lines: 1, last_match_end: 0, direct_out: Bytes::new(), buf, local_start, local_end, scan: Scan { lines: Vec::new(), binary: false }, errno_code: 0, saw_nul: false, matches: 0, first_full_end: 0 }, Bytes::new(), rout);
}
let mut r: PreadRes = pread_empty(real_start, real_end, 0, false);
r.nl_count = nl_count;
return (r, keep_recycled_buf(buf), rout);
}
let found_res: Result<Scan, i32> = match 'try_16: {
Ok(Ok(match scan_block(slice, opts, engine, limit, job.spans) { Ok(v) => v, Err(e) => break 'try_16 Err(e) }))
} { Ok(v) => v, Err(Errno { code }) => Err(code), };
let found: Scan = match found_res {
Ok(f) => f,
Err(code) => return (pread_empty(real_start, real_end, code, false), keep_recycled_buf(buf), rout),
};
let matched_lines: u64 = found.lines.len() as u64;
let matches: u64 = if job.spans {
submatch_total_for(&found, suppress_zero_span_floor(opts))
} else {
0
};
let first_full_end: u64 = if matched_lines > 0 {
found.lines[0].full_end
} else {
0
};
let last_match_end: u64 = if matched_lines > 0 {
real_start + found.lines[(matched_lines - 1) as usize].full_end
} else {
0
};
let nl_count: u64 = if job.need_lines {
count_byte_avx2(slice, NL)
} else {
0
};
if job.is_context && matched_lines == 0 {
if opts.before == 0 {
let mut r: PreadRes = pread_empty(real_start, real_end, 0, false);
r.nl_count = nl_count;
return (r, keep_recycled_buf(buf), rout);
}
let (fl, tpos) = tail_lines_start(slice, opts.before);
if fl == opts.before && (job.need_lines || tpos > 0) && slice.len() as u64 - tpos <= RENDER_SUB_CHUNK {
let mut tbuf: Bytes = Bytes::with_capacity((slice.len() as u64 - tpos) as usize);
rt::push_bytes(&mut tbuf, &slice[tpos as usize..slice.len()]);
return (PreadRes { real_start, real_end, nl_count, first_full_end: tpos, last_match_end: 0, direct_out: tbuf, buf: Bytes::new(), scan: Scan { lines: Vec::new(), binary: false }, errno_code: 0, saw_nul: false, matched_lines: 0, matches: 0, local_start: 0, local_end: 0 }, keep_recycled_buf(buf), rout);
}
return (PreadRes { real_start, real_end, nl_count, last_match_end: 0, direct_out: Bytes::new(), buf, local_start, local_end, scan: Scan { lines: Vec::new(), binary: false }, errno_code: 0, saw_nul: false, matched_lines: 0, matches: 0, first_full_end: 0 }, Bytes::new(), rout);
}
if job.keep_scan && matched_lines > 0 {
(PreadRes { real_start, real_end, nl_count, matched_lines, matches, first_full_end, last_match_end, direct_out: Bytes::new(), buf, local_start, local_end, scan: found, errno_code: 0, saw_nul: false }, Bytes::new(), rout)
} else {
let mut r: PreadRes = pread_empty(real_start, real_end, 0, false);
r.nl_count = nl_count;
r.matched_lines = matched_lines;
r.matches = matches;
r.first_full_end = first_full_end;
r.last_match_end = last_match_end;
(r, keep_recycled_buf(buf), rout)
}
}

pub(crate) fn take_wave_pair(pool_m: &Mutex<WaveBufPools>, want_in: bool, want_out: bool) -> (Bytes, Bytes) {
if !want_in && !want_out {
return (Bytes::new(), Bytes::new());
}
rt::sure(pool_m.with(|p: &mut WaveBufPools| -> Result<_, std::convert::Infallible> { Ok((if want_in {
p.ins.take()
} else {
Bytes::new()
}, if want_out {
p.outs.take()
} else {
Bytes::new()
})) }))
}

pub(crate) fn run_pread_worker(jobs: &[PreadJob], path: &[u8], opts: &Options, engine: &Engine, next_idx: &Atomic<u64>, slots: &Mutex<Vec<Option<PreadRes>>>, pool_m: &Mutex<WaveBufPools>, has_in: bool, need_out: bool, need_in_refill: bool) -> (Bytes, Bytes) {
let (mut reuse_in, mut reuse_out) = take_wave_pair(pool_m, has_in, need_out);
let mut ins_avail: bool = need_in_refill;
let mut outs_avail: bool = need_out;
loop {
let idx: u64 = next_idx.fetch_add(1, rt::sync::Ordering::AcqRel);
if idx >= jobs.len() as u64 {
break;
}
let wi: bool = ins_avail && reuse_in.capacity() == 0;
let wo: bool = outs_avail && reuse_out.capacity() == 0;
if wi || wo {
let (ni, no) = take_wave_pair(pool_m, wi, wo);
if wi {
if ni.capacity() == 0 {
ins_avail = false;
} else {
reuse_in = ni;
}
}
if wo {
if no.capacity() == 0 {
outs_avail = false;
} else {
reuse_out = no;
}
}
}
let (res, rb_in, rb_out) = run_one_pread_job(jobs[idx as usize], path, opts, engine, reuse_in, reuse_out);
reuse_in = rb_in;
reuse_out = rb_out;
let mut held: Option<PreadRes> = Some(res);
rt::sure(slots.with(|s: &mut Vec<Option<PreadRes>>| -> Result<_, std::convert::Infallible> {
s[idx as usize] = std::mem::replace(&mut held, None);
Ok(())
}));
}
(reuse_in, reuse_out)
}

pub(crate) fn run_render_worker(results: &[PreadRes], count: u64, fl_v: &[u64], path: &[u8], opts: &Options, e: &Engine, color: bool, shape: Shape, next_idx: &Atomic<u64>, slots: &Mutex<Vec<Option<RenderedPart>>>, out_m: &Mutex<PreadBufPool>, has_out: bool) {
let mut outs_avail: bool = has_out;
loop {
let idx: u64 = next_idx.fetch_add(1, rt::sync::Ordering::AcqRel);
if idx >= count {
break;
}
if results[idx as usize].matched_lines == 0 {
continue;
}
let reuse_out: Bytes = if outs_avail {
let b: Bytes = rt::sure(out_m.with(|p: &mut PreadBufPool| -> Result<_, std::convert::Infallible> { Ok(p.take()) }));
if b.capacity() == 0 {
outs_avail = false;
}
b
} else {
Bytes::new()
};
let sl = &(&results[idx as usize].buf)[results[idx as usize].local_start as usize..results[idx as usize].local_end as usize];
let mut held: Option<RenderedPart> = Some(render_one_pread_buf(sl, fl_v[idx as usize], results[idx as usize].real_start, path, opts, e, color, shape, reuse_out));
rt::sure(slots.with(|s: &mut Vec<Option<RenderedPart>>| -> Result<_, std::convert::Infallible> {
s[idx as usize] = std::mem::replace(&mut held, None);
Ok(())
}));
}
}

pub(crate) fn run_pread_wave(jobs: &[PreadJob], workers: u64, path: &[u8], opts: &Options, engine: &Engine, in_pool: &mut PreadBufPool, out_pool: &mut PreadBufPool) -> Vec<PreadRes> {
let n: u64 = jobs.len() as u64;
if n == 0 {
return Vec::new();
}
let need_out: bool = jobs[0].direct_human_no_ln || jobs[0].render_in_worker;
let need_in_refill: bool = jobs[0].keep_scan;
let w: u64 = if workers <= 1 || n == 1 {
1
} else if workers < n {
workers
} else {
n
};
if w == 1 {
let mut out: Vec<PreadRes> = Vec::with_capacity(n as usize);
let mut reuse_in: Bytes = in_pool.take();
let mut reuse_out: Bytes = if need_out {
out_pool.take()
} else {
Bytes::new()
};
for k in 0..n {
if need_in_refill && reuse_in.capacity() == 0 {
reuse_in = in_pool.take();
}
if need_out && reuse_out.capacity() == 0 {
reuse_out = out_pool.take();
}
let (r, rb_in, rb_out) = run_one_pread_job(jobs[k as usize], path, opts, engine, reuse_in, reuse_out);
out.push(r);
reuse_in = rb_in;
reuse_out = rb_out;
}
in_pool.give(reuse_in);
out_pool.give(reuse_out);
return out;
}
let has_in: bool = in_pool.len() > 0;
let has_out: bool = need_out && out_pool.len() > 0;
let pool_m: Mutex<WaveBufPools> = rt::Mutex::new(WaveBufPools { ins: std::mem::replace(in_pool, PreadBufPool::new()), outs: std::mem::replace(out_pool, PreadBufPool::new()) });
if n <= w {
let pairs: Vec<(PreadRes, Bytes, Bytes)> = rt::tasks::run_workers::<(PreadRes, Bytes, Bytes)>(n, |idx| {
let (ri, ro) = take_wave_pair(&pool_m, has_in, has_out);
run_one_pread_job(jobs[idx as usize], path, opts, engine, ri, ro)
});
let back: WaveBufPools = rt::Mutex::<WaveBufPools>::into_inner(pool_m);
*in_pool = back.ins;
*out_pool = back.outs;
let mut out: Vec<PreadRes> = Vec::with_capacity(n as usize);
for pair in pairs {
let (r, rb_in, rb_out) = pair;
out.push(r);
in_pool.give(rb_in);
out_pool.give(rb_out);
}
return out;
}
let mut init: Vec<Option<PreadRes>> = Vec::with_capacity(n as usize);
for _k in 0..n {
init.push(None);
}
let next_idx: Atomic<u64> = rt::Atomic::<u64>::new(0);
let slots: Mutex<Vec<Option<PreadRes>>> = rt::Mutex::new(init);
let leftover: Vec<(Bytes, Bytes)> = rt::tasks::run_workers::<(Bytes, Bytes)>(w, |_wi| run_pread_worker(jobs, path, opts, engine, &next_idx, &slots, &pool_m, has_in, has_out, has_in && need_in_refill));
let _ = rt::Atomic::<u64>::into_inner(next_idx);
let back: WaveBufPools = rt::Mutex::<WaveBufPools>::into_inner(pool_m);
*in_pool = back.ins;
*out_pool = back.outs;
for pair in leftover {
let (rb_in, rb_out) = pair;
in_pool.give(rb_in);
out_pool.give(rb_out);
}
let mut out: Vec<PreadRes> = Vec::with_capacity(n as usize);
for item in rt::Mutex::<Vec<Option<PreadRes>>>::into_inner(slots) {
if let Some(v) = item {
out.push(v);
}
}
out
}

pub(crate) fn recycle_pread_results(results: Vec<PreadRes>, keep_direct_out: bool, in_pool: &mut PreadBufPool, out_pool: &mut PreadBufPool) {
for r in results {
in_pool.give(r.buf);
if keep_direct_out {
out_pool.give(r.direct_out);
}
}
}

pub(crate) fn render_one_pread_buf(sl: &[u8], first_line: u64, real_start: u64, path: &[u8], opts: &Options, engine: &Engine, color: bool, shape: Shape, reuse_out: Bytes) -> RenderedPart {
let mut ro: Bytes = reuse_out;
ro.clear();
if is_direct_human(opts, color, shape) {
return match scan_human_block(sl, path, first_line, opts, engine, None, ro) {
Ok((hh, out)) => RenderedPart { out, matched_lines: hh.matched_lines, matches: 0, first_full_end: 0, last_match_end: if hh.matched_lines > 0 {
real_start + hh.last_full_end
} else {
0
}, errno_code: 0 },
Err(Errno { code }) => RenderedPart { errno_code: code, out: Bytes::new(), matched_lines: 0, matches: 0, first_full_end: 0, last_match_end: 0 },
};
}
render_subchunks(sl, first_line, true, real_start, path, opts, engine, color, None, needs_spans(opts, color), ro)
}

pub(crate) fn emit_pread_context_prefix(results: &[PreadRes], count: u64, raw_fd: i32, opts: &Options, e: &Engine, paint: &Paint, st: &mut StreamState, carry: &mut Bytes, sink: &mut Bytes, ctx: &mut Ctx, sink_mode: SinkMode) -> Result<(u64, u64, u64), rt::OneOf2<Errno, NotFound>> {
let exact_ln: bool = opts.line_number || opts.json;
let mut hits_sum: u64 = 0;
let mut matches_sum: u64 = 0;
let mut cur_line: u64 = st.line_no;
for k in 0..count {
let len: u64 = results[k as usize].real_end - results[k as usize].real_start;
if len == 0 {
continue;
}
hits_sum += results[k as usize].matched_lines;
matches_sum += results[k as usize].matches;
advance_last_match_end(st, results[k as usize].last_match_end);
if results[k as usize].matched_lines == 0 && results[k as usize].buf.is_empty() && ctx_is_idle(ctx, cur_line) {
if opts.before == 0 {
cur_line = if exact_ln {
cur_line + results[k as usize].nl_count
} else {
sat_add(cur_line, 2)
};
} else {
let tail = &results[k as usize].direct_out;
let tf: u64 = if exact_ln {
let nlc: u64 = results[k as usize].nl_count;
let tl: u64 = if !tail.is_empty() && tail[tail.len() - 1] == NL {
nlc
} else {
nlc + 1
};
let r: u64 = cur_line + (tl - opts.before);
cur_line += nlc;
r
} else {
let r: u64 = sat_add(cur_line, 1);
cur_line = sat_add(r, opts.before);
r
};
replace_context_tail(ctx, tail, tf, results[k as usize].real_start + results[k as usize].first_full_end);
}
continue;
}
let jb: u64 = if opts.json || opts.stats {
sink.len() as u64
} else {
0
};
if !results[k as usize].buf.is_empty() {
let sl = &(&results[k as usize].buf)[results[k as usize].local_start as usize..results[k as usize].local_end as usize];
feed_lines(ctx, sink, paint, e, sl, &results[k as usize].scan, cur_line, results[k as usize].real_start, 0).map_err(rt::OneOf2::B)?;
cur_line += if exact_ln {
results[k as usize].nl_count
} else {
count_byte_avx2(sl, NL)
};
} else {
carry.clear();
let _ = rt::bytes::bytes_::read_at(carry, raw_fd, results[k as usize].real_start, len).map_err(rt::OneOf2::A)?;
let sl = &*carry;
feed_lines(ctx, sink, paint, e, sl, &Scan { lines: Vec::new(), binary: false }, cur_line, results[k as usize].real_start, 0).map_err(rt::OneOf2::B)?;
cur_line += if exact_ln {
results[k as usize].nl_count
} else {
count_byte_avx2(sl, NL)
};
carry.clear();
}
if opts.json || opts.stats {
st.bytes_printed += stats_visible_len(&sink[jb as usize..sink.len()], paint.fmt.color && !opts.json);
}
if should_flush(sink_mode, sink.len() as u64) {
flush(sink).map_err(rt::OneOf2::A)?;
}
}
Ok((hits_sum, matches_sum, cur_line))
}

pub(crate) fn emit_pread_prefix(results: &[PreadRes], count: u64, max_w: u64, path: &[u8], opts: &Options, e: &Engine, color: bool, shape: Shape, render_lines: bool, pre_rendered: bool, st: &mut StreamState, sink: &mut Bytes, ctx: &mut Ctx, sink_mode: SinkMode, out_pool: &mut PreadBufPool, first_lines: &mut Vec<u64>) -> Result<(u64, u64, u64), Errno> {
let mut wave_hits: u64 = 0;
let mut wave_matches: u64 = 0;
let mut hit_wins: u64 = 0;
let mut cur_line: u64 = st.line_no;
first_lines.clear();
for k in 0..count {
first_lines.push(cur_line);
if results[k as usize].matched_lines > 0 {
hit_wins += 1;
}
if !render_lines || pre_rendered {
advance_last_match_end(st, results[k as usize].last_match_end);
}
wave_hits += results[k as usize].matched_lines;
wave_matches += results[k as usize].matches;
cur_line += results[k as usize].nl_count;
}
if render_lines && hit_wins > 0 {
if ensure_file_header(st, sink, path, opts, color, heading_gap(ctx.printed_any)) {
ctx.printed_any = true;
}
if pre_rendered {
for k in 0..count {
let d = &results[k as usize].direct_out;
if opts.json || opts.stats {
st.bytes_printed += stats_visible_len(d, color && !opts.json);
}
emit_buf_to_sink(sink, d, sink_mode)?;
}
} else if hit_wins >= 2 && max_w > 1 && !(!matches!(sink_mode, SinkMode::Buffer) && (opts.json || opts.vimgrep)) {
wave_hits = 0;
wave_matches = 0;
let rw: u64 = if hit_wins < max_w {
hit_wins
} else {
max_w
};
let fl_v = &*first_lines;
let has_out: bool = out_pool.len() > 0;
let out_m: Mutex<PreadBufPool> = rt::Mutex::new(std::mem::replace(out_pool, PreadBufPool::new()));
let parts: Vec<RenderedPart> = if count <= 14 {
rt::tasks::run_workers::<RenderedPart>(count, |idx| {
if results[idx as usize].matched_lines == 0 {
return RenderedPart { out: Bytes::new(), matched_lines: 0, matches: 0, first_full_end: 0, last_match_end: 0, errno_code: 0 };
}
let reuse_out: Bytes = if has_out {
rt::sure(out_m.with(|p: &mut PreadBufPool| -> Result<_, std::convert::Infallible> { Ok(p.take()) }))
} else {
Bytes::new()
};
let sl = &(&results[idx as usize].buf)[results[idx as usize].local_start as usize..results[idx as usize].local_end as usize];
render_one_pread_buf(sl, fl_v[idx as usize], results[idx as usize].real_start, path, opts, e, color, shape, reuse_out)
})
} else {
let mut seq_p: Vec<RenderedPart> = Vec::with_capacity(count as usize);
let mut p_init: Vec<Option<RenderedPart>> = Vec::with_capacity(count as usize);
for _i in 0..count {
p_init.push(None);
}
let r_next: Atomic<u64> = rt::Atomic::<u64>::new(0);
let r_slots: Mutex<Vec<Option<RenderedPart>>> = rt::Mutex::new(p_init);
rt::tasks::parallel_for(rw, |_wi| run_render_worker(results, count, fl_v, path, opts, e, color, shape, &r_next, &r_slots, &out_m, has_out));
let _ = rt::Atomic::<u64>::into_inner(r_next);
for item in rt::Mutex::<Vec<Option<RenderedPart>>>::into_inner(r_slots) {
if let Some(v) = item {
seq_p.push(v);
}
}
seq_p
};
*out_pool = rt::Mutex::<PreadBufPool>::into_inner(out_m);
for rp in parts {
if rp.errno_code != 0 {
return Err(Errno { code: rp.errno_code });
}
wave_hits += rp.matched_lines;
wave_matches += rp.matches;
advance_last_match_end(st, rp.last_match_end);
if opts.json || opts.stats {
st.bytes_printed += stats_visible_len(&rp.out, color && !opts.json);
}
emit_buf_to_sink(sink, &rp.out, sink_mode)?;
out_pool.give(rp.out);
}
} else {
wave_hits = 0;
wave_matches = 0;
let spans: bool = needs_spans(opts, color);
let mut reuse_out: Bytes = out_pool.take();
for k in 0..count {
if results[k as usize].matched_lines == 0 {
continue;
}
let sl = &(&results[k as usize].buf)[results[k as usize].local_start as usize..results[k as usize].local_end as usize];
if !matches!(sink_mode, SinkMode::Buffer) && (opts.json || opts.vimgrep) {
let found: Scan = scan_block(sl, opts, e, None, spans)?;
let fl: u64 = found.lines.len() as u64;
if fl > 0 {
wave_hits += fl;
advance_last_match_end(st, results[k as usize].real_start + found.lines[(fl - 1) as usize].full_end);
if spans {
wave_matches += submatch_total_for(&found, suppress_zero_span_floor(opts));
}
let emitted: u64 = render_scan_block_live(sink, path, sl, &found, first_lines[k as usize], results[k as usize].real_start, opts, e, color, sink_mode)?;
if opts.json || opts.stats {
st.bytes_printed += emitted;
}
}
continue;
}
let rp: RenderedPart = render_one_pread_buf(sl, first_lines[k as usize], results[k as usize].real_start, path, opts, e, color, shape, reuse_out);
if rp.errno_code != 0 {
return Err(Errno { code: rp.errno_code });
}
wave_hits += rp.matched_lines;
wave_matches += rp.matches;
advance_last_match_end(st, rp.last_match_end);
if opts.json || opts.stats {
st.bytes_printed += stats_visible_len(&rp.out, color && !opts.json);
}
emit_buf_to_sink(sink, &rp.out, sink_mode)?;
reuse_out = keep_recycled_buf(rp.out);
}
out_pool.give(reuse_out);
}
}
Ok((wave_hits, wave_matches, cur_line))
}

pub(crate) fn check_limit_one_hit(results: &[PreadRes], count: u64, count_only: bool, end_off: u64, st: &mut StreamState) -> bool {
for k in 0..count {
if results[k as usize].matched_lines > 0 {
st.matched_lines += 1;
st.matches += results[k as usize].matches;
st.remaining = Some(0);
if !count_only {
st.stopped = Some(results[k as usize].real_start + results[k as usize].first_full_end);
}
st.base = end_off;
st.done = true;
return true;
}
}
false
}

/// Whether the up to `len` bytes of `raw_fd` from `off` (short of `size`) hold a NUL, read into `buf`.
pub(crate) fn has_nul_at(raw_fd: i32, off: u64, len: u64, size: u64, buf: &mut Bytes) -> Result<bool, Errno> {
if off >= size {
return Ok(false);
}
let n: u64 = if size - off < len {
size - off
} else {
len
};
buf.clear();
if (buf.capacity() as u64) < n {
bytes_reserve(buf, n);
}
let _got: u64 = rt::bytes::bytes_::read_at(buf, raw_fd, off, n)?;
let hit: bool = { let to = buf.len() as u64; find_nul_range(buf, 0, to) } < buf.len() as u64;
buf.clear();
Ok(hit)
}

pub(crate) const COUNT_RANGE_FALLBACK: i32 = -1;

pub(crate) fn run_count_range(raw_fd: i32, start: u64, end: u64, opts: &Options, engine: &Engine) -> (u64, i32) {
if start >= end {
return (0, 0);
}
let cap: u64 = if end - start < PAR_WINDOW {
end - start
} else {
PAR_WINDOW
};
let mut buf: Bytes = Bytes::with_capacity(cap as usize);
let mut pos: u64 = start;
let mut total: u64 = 0;
while pos < end {
let want: u64 = if end - pos < cap {
end - pos
} else {
cap
};
buf.clear();
let got: u64 = match rt::bytes::bytes_::read_at(&mut buf, raw_fd, pos, want) { Ok(v) => v, Err(Errno { code }) => return (0, code), };
if got == 0 {
return (0, COUNT_RANGE_FALLBACK);
}
let v = &buf[..];
let use_len: u64 = if pos + got < end {
last_line_end(v, 0)
} else {
got
};
if use_len == 0 {
return (0, COUNT_RANGE_FALLBACK);
}
let n_res: Result<u64, i32> = match 'try_34: {
Ok(Ok(match count_block(&v[..use_len as usize], opts, engine, None) { Ok(v) => v, Err(e) => break 'try_34 Err(e) }))
} { Ok(v) => v, Err(Errno { code }) => Err(code), };
match n_res {
Ok(c) => { total += c; },
Err(code) => return (0, code),
}
pos += use_len;
}
(total, 0)
}

/// Merges parallel range outcomes so real errors (e.g. `ERR_PCRE_MATCH_LIMIT`, I/O errors) take
/// precedence over `COUNT_RANGE_FALLBACK`, while keeping the earliest real error in range order.
pub(crate) fn merge_count_err(cur: i32, next: i32) -> i32 {
if next == 0 {
return cur;
}
if cur == 0 || cur == COUNT_RANGE_FALLBACK {
return next;
}
cur
}

/// Lock-free parallel line counter for unbounded count-only regular-file scans without eager NUL
/// checks. Splits `0..size` into `w` disjoint line-aligned ranges via `PREAD_PEEK` and falls back
/// (`None`) if any boundary line exceeds `PREAD_PEEK` or any interior line exceeds `PAR_WINDOW`.
/// Negative error codes other than `COUNT_RANGE_FALLBACK` (e.g. `ERR_PCRE_MATCH_LIMIT`) propagate.
pub(crate) fn try_par_pread_count_fast(raw_fd: i32, size: u64, workers: u64, opts: &Options, engine: &Engine) -> Result<Option<u64>, Errno> {
if workers <= 1 || size < PAR_HUGE_MIN {
return Ok(None);
}
let w: u64 = if workers > PAR_MAX_WORKERS {
PAR_MAX_WORKERS
} else {
workers
};
let mut ranges: Vec<SliceRange> = Vec::with_capacity(w as usize);
let mut peek: Bytes = Bytes::with_capacity(PREAD_PEEK as usize);
let mut cur: u64 = 0;
let step: u64 = size / w;
for k in 1u64..w {
let target: u64 = k * step;
if target <= cur || target >= size {
continue;
}
let ask: u64 = if size - target < PREAD_PEEK {
size - target
} else {
PREAD_PEEK
};
peek.clear();
let got: u64 = match rt::bytes::bytes_::read_at(&mut peek, raw_fd, target, ask) { Ok(v) => v, Err(Errno { .. }) => return Ok(None), };
let nl: u64 = rt::bytes::find_byte(&peek, 0, got, NL);
if nl >= got {
return Ok(None);
}
let cut: u64 = target + nl + 1;
ranges.push(SliceRange { start: cur, end: cut });
cur = cut;
}
if cur < size {
ranges.push(SliceRange { start: cur, end: size });
}
if ranges.is_empty() {
return Ok(Some(0));
}
let r_view = &ranges[..];
let pairs: Vec<(u64, i32)> = rt::tasks::run_workers::<(u64, i32)>(ranges.len() as u64, |wi| {
let r: SliceRange = r_view[wi as usize];
run_count_range(raw_fd, r.start, r.end, opts, engine)
});
let mut total: u64 = 0;
let mut err: i32 = 0;
for &pair in pairs.iter() {
total += pair.0;
err = merge_count_err(err, pair.1);
}
if err == COUNT_RANGE_FALLBACK {
return Ok(None);
}
if err != 0 {
return Err(Errno { code: err });
}
Ok(Some(total))
}

/// Parallel worker `Bytes.read_at` (`pread`) over disjoint 256 KiB line-aligned windows for single
/// large files `>= PAR_HUGE_MIN` (`2 MiB`), resuming serial 64 KiB streaming on any NUL byte.
pub fn par_pread_file(path: &[u8], opts: &Options, e: &Engine, workers: u64, origin: PathOrigin, carry: &mut Bytes, sink: &mut Bytes, ctx: &mut Ctx, paint: &Paint, shape: Shape, fd: Fd, raw_fd: i32, size: u64, sink_mode: SinkMode) -> Result<FileHit, rt::OneOf2<Errno, NotFound>> {
carry.clear();
let color: bool = paint.fmt.color;
let limit_one: bool = quits_on_first_match(opts);
let count_only: bool = is_count_only(opts);
let is_context: bool = matches!(shape, Shape::Context);
let render_lines: bool = !matches!(shape, Shape::Quiet) && (matches!(opts.mode, Mode::Lines) || opts.json);
let direct_human_no_ln: bool = !is_context && render_lines && is_direct_human(opts, color, shape) && !opts.line_number;
let spans: bool = needs_spans(opts, color);
let live_stream: bool = !matches!(sink_mode, SinkMode::Buffer) && (opts.json || opts.vimgrep);
let need_lines: bool = render_lines && (opts.line_number || opts.json);
let render_in_worker: bool = !is_context && render_lines && !direct_human_no_ln && !need_lines && !live_stream;
let pre_rendered: bool = direct_human_no_ln || render_in_worker;
let keep_scan: bool = is_context || (render_lines && !pre_rendered);
let adaptive_non_linux: bool = !cfg!(target_os = "linux") && opts.threads == 0 && !single_file_is_heavy(opts, e);
// A named file ripgrep reads through its 64 KiB buffer prints a wave only once the next 64 KiB
// is NUL-free, so a later NUL's buffer never starts inside printed text ([[finish_late_nul]]).
let hold: u64 = late_nul_hold(opts, origin, shape);
let mut st: StreamState = StreamState { base: 0, line_no: 1, remaining: file_limit(opts), matched_lines: 0, matches: 0, started: false, stopped: None, stop_line: 0, done: false, binary_offset: None, bytes_printed: 0, start_ns: if opts.json || opts.stats {
now_ns()
} else {
0
}, last_match_end: 0, keep_summary_after: false };
let mut cur_w: u64 = if workers > PAR_MAX_WORKERS {
PAR_MAX_WORKERS
} else {
workers
};
let mut win_size: u64 = if is_context {
PAR_WINDOW
} else if opts.json {
32_768
} else if render_lines && spans {
65_536
} else if render_lines && !pre_rendered {
131_072
} else {
PAR_WINDOW
};
let mut wins_per_w: u64 = if is_context {
4
} else if render_lines {
1
} else {
32
};
let mut wave_off: u64 = 0;
let skip_nul: bool = opts.text || !matches!(huge_nul_skip(opts, origin, e), NulSkip::Scan);
if count_only && !need_lines && !is_context && !limit_one && skip_nul && !opts.invert && !opts.json && !opts.stats && hold == 0 {
if let Some(ml) = try_par_pread_count_fast(raw_fd, size, cur_w, opts, e).map_err(rt::OneOf2::A)? {
st.matched_lines = ml;
st.base = size;
return finish_stream_ok(path, opts, e, st, size, sink, ctx, paint, shape, sink_mode);
}
}
let mut in_pool: PreadBufPool = PreadBufPool::new();
let mut out_pool: PreadBufPool = PreadBufPool::new();
let mut jobs: Vec<PreadJob> = Vec::new();
let mut first_lines: Vec<u64> = Vec::new();
while wave_off < size && !st.done {
let wave_cap: u64 = cur_w * wins_per_w * win_size;
let rem: u64 = size - wave_off;
let wave_span: u64 = if rem < wave_cap {
rem
} else {
wave_cap
};
let n_by_win: u64 = (wave_span + win_size - 1) / win_size;
let n_jobs: u64 = if n_by_win < cur_w {
let ms: u64 = if win_size < PAR_WINDOW {
win_size
} else {
PAR_WINDOW
};
let bm: u64 = (wave_span + ms - 1) / ms;
if bm == 0 {
1
} else if bm < cur_w {
bm
} else {
cur_w
}
} else {
n_by_win
};
jobs.clear();
for k in 0..n_jobs {
let ns: u64 = wave_off + (wave_span * k) / n_jobs;
let ne: u64 = if k + 1 == n_jobs {
wave_off + wave_span
} else {
wave_off + (wave_span * (k + 1)) / n_jobs
};
jobs.push(PreadJob { raw_fd, file_size: size, nom_start: ns, nom_end: ne, is_first_in_wave: k == 0, skip_nul, direct_human_no_ln, render_in_worker, is_context, count_only, need_lines, keep_scan, spans, limit_one, color });
}
let wt0: u64 = if adaptive_non_linux && cur_w > 1 {
now_ns()
} else {
0
};
let results: Vec<PreadRes> = run_pread_wave(&jobs, cur_w, path, opts, e, &mut in_pool, &mut out_pool);
let mut first_nul_k: u64 = results.len() as u64;
for k in 0..results.len() as u64 {
if results[k as usize].errno_code != 0 {
return Err(rt::OneOf2::A(Errno { code: results[k as usize].errno_code }));
}
if results[k as usize].saw_nul {
first_nul_k = k;
break;
}
}
let mut next_off: u64 = wave_off + wave_span;
for k in 0..results.len() as u64 {
if results[k as usize].real_end > next_off {
next_off = results[k as usize].real_end;
}
}
// Even with `hold == 0`, an unaligned `next_off` enters the next `READ_BLOCK`; peek its
// remainder so a NUL in that same 64 KiB block is seen before committing (matching `-j1`).
let rem_next: u64 = next_off % READ_BLOCK;
let peek_len: u64 = if hold > 0 {
hold
} else if !skip_nul && rem_next != 0 {
READ_BLOCK - rem_next
} else {
0
};
let nul_ahead: bool = peek_len > 0 && first_nul_k == results.len() as u64 && has_nul_at(raw_fd, next_off, peek_len, size, carry).map_err(rt::OneOf2::A)?;
if first_nul_k < results.len() as u64 || nul_ahead {
// A held-back file resumes at the wave's start: the serial stream holds back too.
let mut commit_n: u64 = 0;
let mut resume_off: u64 = wave_off;
if first_nul_k >= 2 && hold == 0 {
// A skipped non-first window (line spanning the whole window) reports
// `real_end == nom_end`, which can precede an earlier window's `real_end`.
let mut clean_end: u64 = wave_off;
for k in 0..first_nul_k {
if results[k as usize].real_end > clean_end {
clean_end = results[k as usize].real_end;
}
}
let floor_64k: u64 = (clean_end / READ_BLOCK) * READ_BLOCK;
let mut prefix_end: u64 = wave_off;
for k in 0..(first_nul_k - 1) {
if results[k as usize].real_end > prefix_end {
prefix_end = results[k as usize].real_end;
}
if prefix_end > floor_64k {
break;
}
commit_n = k + 1;
resume_off = prefix_end;
}
}
if commit_n > 0 {
if limit_one && check_limit_one_hit(&results, commit_n, count_only, resume_off, &mut st) {
return finish_stream_ok(path, opts, e, st, size, sink, ctx, paint, shape, sink_mode);
}
if !limit_one {
let (ch, cm, cl) = if is_context {
emit_pread_context_prefix(&results, commit_n, raw_fd, opts, e, paint, &mut st, carry, sink, ctx, sink_mode)?
} else {
emit_pread_prefix(&results, commit_n, cur_w, path, opts, e, color, shape, render_lines, pre_rendered, &mut st, sink, ctx, sink_mode, &mut out_pool, &mut first_lines).map_err(rt::OneOf2::A)?
};
st.matched_lines += ch;
st.matches += cm;
st.line_no = cl;
}
}
let _ = fd.lseek(resume_off as i64, rt::os::SEEK_SET).map_err(rt::OneOf2::A)?;
st.base = resume_off;
carry.clear();
let rem_blk: u64 = resume_off % READ_BLOCK;
if rem_blk != 0 {
let align_len: u64 = READ_BLOCK - rem_blk;
let got_a: u64 = read_append(fd, carry, align_len, align_len).map_err(rt::OneOf2::A)?;
if !opts.text && find_nul_range(carry, 0, got_a) < got_a {
carry.clear();
let _ = fd.lseek(resume_off as i64, rt::os::SEEK_SET).map_err(rt::OneOf2::A)?;
}
}
in_pool.clear();
out_pool.clear();
return huge_search_serial_from(path, opts, e, st, carry, sink, ctx, paint, shape, fd, size, origin, READ_BLOCK, sink_mode);
}
if limit_one {
let _ = check_limit_one_hit(&results, results.len() as u64, count_only, next_off, &mut st);
recycle_pread_results(results, pre_rendered, &mut in_pool, &mut out_pool);
wave_off = next_off;
st.base = wave_off;
continue;
}
let (wave_hits, wave_matches, cur_line) = if is_context {
emit_pread_context_prefix(&results, results.len() as u64, raw_fd, opts, e, paint, &mut st, carry, sink, ctx, sink_mode)?
} else {
emit_pread_prefix(&results, results.len() as u64, cur_w, path, opts, e, color, shape, render_lines, pre_rendered, &mut st, sink, ctx, sink_mode, &mut out_pool, &mut first_lines).map_err(rt::OneOf2::A)?
};
recycle_pread_results(results, pre_rendered, &mut in_pool, &mut out_pool);
st.matched_lines += wave_hits;
st.matches += wave_matches;
st.line_no = cur_line;
wave_off = next_off;
st.base = wave_off;
if wt0 != 0 && wave_hits < 128 && wave_span >= 524_288 {
let dt_ns: u64 = now_ns() - wt0;
// Portable preemption guard on non-Linux hosts: > 12 ms/MiB on a sparse fast wave signals heavy load.
if dt_ns > (wave_span / 1024) * 12_000 {
cur_w = 1;
}
}
if render_lines {
if wave_hits < 128 {
if win_size < PAR_WINDOW {
win_size = if win_size * 2 > PAR_WINDOW {
PAR_WINDOW
} else {
win_size * 2
};
} else if wins_per_w < 4 {
wins_per_w *= 2;
}
} else if wave_hits >= 512 {
wins_per_w = 1;
win_size = if opts.json {
32_768
} else if spans && wave_matches >= 4096 {
65_536
} else {
131_072
};
}
}
}
finish_stream_ok(path, opts, e, st, size, sink, ctx, paint, shape, sink_mode)
}
