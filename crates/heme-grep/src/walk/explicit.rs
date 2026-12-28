//! `apps/bgrep/walk/explicit.blood`.
use crate::*;

pub(crate) const EXPLICIT_PAR_MIN_ROOTS: u64 = 16;

pub(crate) const EXPLICIT_PAR_MAX_BYTES: u64 = 2_097_152;

pub(crate) const EXPLICIT_PAR_LINES_MAX_BYTES: u64 = 131_072;

pub(crate) const EXPLICIT_PAR_LINES_MAX_OUT: u64 = 1_048_576;

#[derive(Debug)]
pub(crate) struct ExplicitErr {
pub(crate) path: Bytes,
pub(crate) code: i32,
}

#[derive(Debug)]
pub(crate) struct ExplicitWorkerOut {
pub(crate) totals: Totals,
pub(crate) matched: bool,
pub(crate) had_error: bool,
pub(crate) buf_out: Bytes,
pub(crate) dir_idxs: Vec<u64>,
pub(crate) serial_idxs: Vec<u64>,
pub(crate) errs: Vec<ExplicitErr>,
}

pub(crate) fn can_par_explicit_roots(opts: &Options, color: bool, workers: u64, sink_mode: SinkMode) -> bool {
!opts.is_sorted() && workers > 1 && opts.roots.len() as u64 >= EXPLICIT_PAR_MIN_ROOTS && !matches!(opts.mode, Mode::Files) && !matches!(sink_mode, SinkMode::LineFlush) && !opts.stop_on_match() && !opts.heading && !opts.search_zip && !opts.null_data && field_sep_bytes(opts).len() <= 8 && field_context_sep_bytes(opts).len() <= 8 && (is_count_only(opts) || is_direct_human(opts, color, file_shape(opts)))
}

pub(crate) fn make_explicit_worker_opts(opts: &Options) -> Options {
let mut w_opts: Options = copy_options(opts);
w_opts.threads = 1;
w_opts.roots = Vec::new();
w_opts
}

pub(crate) fn flush_worker_sink(local_sink: &mut Bytes, stop_flag: &Atomic<u64>, out_mx: &Mutex<i32>) -> bool {
if local_sink.is_empty() {
return false;
}
let stop: bool = rt::sure(out_mx.with(|first_err| -> Result<_, std::convert::Infallible> {
if *first_err != 0 {
return Ok(true);
}
Ok(match 'try_1: {
match flush(local_sink) { Ok(v) => v, Err(e) => break 'try_1 Err(e) };
Ok(false)
} { Ok(v) => v, Err(Errno { code }) => {
*first_err = code;
true
}, })
}));
local_sink.clear();
if stop {
stop_flag.store(1, rt::sync::Ordering::Release);
}
stop
}

pub(crate) fn run_explicit_worker(roots: &[Bytes], w_opts: &Options, e: &Engine, color: bool, sink_mode: SinkMode, batch: u64, next_idx: &Atomic<u64>, stop_flag: &Atomic<u64>, out_mx: &Mutex<i32>) -> ExplicitWorkerOut {
let is_buffered: bool = matches!(sink_mode, SinkMode::Buffer);
let is_count: bool = is_count_only(w_opts);
let mut scratch: Bytes = Bytes::new();
let mut local_sink: Bytes = Bytes::with_capacity((if is_buffered {
4096
} else {
OUT_CHUNK
}) as usize);
let mut ctx: Ctx = Ctx::new(0, 0);
let mut w_totals: Totals = Totals { searches: 0, matched_files: 0, bytes: 0, lines: 0, matches: 0, bytes_printed: 0, elapsed_ns: 0 };
let mut matched: bool = false;
let mut had_error: bool = false;
let mut dir_idxs: Vec<u64> = Vec::new();
let mut serial_idxs: Vec<u64> = Vec::new();
let mut errs: Vec<ExplicitErr> = Vec::new();
let mut st: CStat = rt::sys::zero_stat();
loop {
if stop_flag.load(rt::sync::Ordering::Acquire) != 0 {
break;
}
let lo: u64 = next_idx.fetch_add(batch, rt::sync::Ordering::AcqRel);
if lo >= roots.len() as u64 {
break;
}
let hi: u64 = if roots.len() as u64 - lo < batch {
roots.len() as u64
} else {
lo + batch
};
for ri in lo..hi {
if stop_flag.load(rt::sync::Ordering::Acquire) != 0 {
break;
}
let rv = &roots[ri as usize];
let st_res: Result<i64, i32> = match 'try_4: {
let _ = match stat_of(rv, &mut st) { Ok(v) => v, Err(e) => break 'try_4 Err(e) };
Ok(Ok(rt::sys::stat_size(st)))
} { Ok(v) => v, Err(Errno { code }) => Err(code), };
match st_res {
Err(code) => {
had_error = true;
if !w_opts.no_messages {
errs.push(ExplicitErr { path: rt::clone_vec(&roots[ri as usize]), code });
}
},
Ok(fsize_i) => {
let kind: u16 = rt::sys::stat_mode(st) & 0xF000;
let fsize: u64 = if fsize_i < 0 {
EXPLICIT_PAR_MAX_BYTES + 1
} else {
fsize_i as u64
};
if kind == 0x4000 {
dir_idxs.push(ri);
} else if kind != 0x8000 || fsize > EXPLICIT_PAR_MAX_BYTES || (!is_count && (fsize > EXPLICIT_PAR_LINES_MAX_BYTES || rv.len() > 4096 || fsize * (rv.len() as u64 + 64) > EXPLICIT_PAR_LINES_MAX_OUT)) {
serial_idxs.push(ri);
} else {
// Call search_file directly (search_zip is excluded) so non-EPIPE unit
// diagnostics stay buffered in errs and flush only after workers join.
let sres: Result<Option<FileHit>, i32> = match 'try_5: {
Ok(Ok(Some(match search_file(rv, w_opts, e, color, PathOrigin::Explicit, &mut scratch, &mut local_sink, &mut ctx, SinkMode::Buffer) { Ok(v) => v, Err(e) => break 'try_5 Err(e) })))
} { Ok(v) => v, Err(rt::OneOf2::A(Errno { code })) => Err(code), Err(rt::OneOf2::B(NotFound {  })) => Err(libc::EINVAL), };
match sres {
Ok(Some(hit)) => if record_hit(&mut w_totals, hit) {
matched = true;
},
Ok(None) => {},
Err(code) => if code == libc::EPIPE {
stop_flag.store(1, rt::sync::Ordering::Release);
rt::sure(out_mx.with(|first_err| -> Result<_, std::convert::Infallible> { { if *first_err == 0 {
*first_err = code;
}; Ok(()) } }));
break;
} else {
had_error = true;
if !w_opts.no_messages {
errs.push(ExplicitErr { path: rt::clone_vec(&roots[ri as usize]), code });
}
},
}
if !is_buffered && local_sink.len() as u64 >= OUT_CHUNK && flush_worker_sink(&mut local_sink, stop_flag, out_mx) {
break;
}
}
},
}
}
}
if !is_buffered {
if stop_flag.load(rt::sync::Ordering::Acquire) == 0 {
let _ = flush_worker_sink(&mut local_sink, stop_flag, out_mx);
} else {
local_sink.clear();
}
}
ExplicitWorkerOut { totals: w_totals, matched, had_error, buf_out: local_sink, dir_idxs, serial_idxs, errs }
}

/// Searches a run of explicit non-`-` regular files in parallel. Caller supplies single-threaded
/// `w_opts` (built once via `make_explicit_worker_opts`) to avoid cloning `opts.roots` per worker
/// or per `-`-separated run. Returns directory and deferred file indices sorted ascending.
pub(crate) fn par_search_explicit_roots(roots: &[Bytes], w_opts: &Options, e: &Engine, color: bool, workers: u64, sink_mode: SinkMode, totals: &mut Totals, status: &mut RunResult, sink: &mut Bytes) -> Result<(Vec<u64>, Vec<u64>), Errno> {
if !matches!(sink_mode, SinkMode::Buffer) && !sink.is_empty() {
flush(sink)?;
}
let plan: heme_walk::FdPlan = heme_walk::compute_fd_plan(if cfg!(target_os = "macos") && workers > 8 {
8
} else {
workers
});
let w: u64 = if plan.workers > roots.len() as u64 {
roots.len() as u64
} else if plan.workers < 1 {
1
} else {
plan.workers
};
let batch: u64 = if (roots.len() as u64) < w * 32 {
let b: u64 = (roots.len() as u64 + w - 1) / w;
if b < 4 {
4
} else {
b
}
} else {
32
};
let next_idx: Atomic<u64> = rt::Atomic::<u64>::new(0);
let stop_flag: Atomic<u64> = rt::Atomic::<u64>::new(0);
let out_mx: Mutex<i32> = rt::Mutex::new(0);
let outs: Vec<ExplicitWorkerOut> = rt::tasks::run_workers::<ExplicitWorkerOut>(w, |_wi| run_explicit_worker(roots, w_opts, e, color, sink_mode, batch, &next_idx, &stop_flag, &out_mx));
let _ = rt::Atomic::<u64>::into_inner(next_idx);
let _ = rt::Atomic::<u64>::into_inner(stop_flag);
let first_err: i32 = rt::Mutex::<i32>::into_inner(out_mx);
let mut all_dirs: Vec<u64> = Vec::new();
let mut all_serial: Vec<u64> = Vec::new();
for item in outs {
let ExplicitWorkerOut { totals: wt, matched, had_error, buf_out, dir_idxs, serial_idxs, errs } = item;
totals.add(wt);
if matched {
status.matched = true;
}
if had_error {
status.had_error = true;
}
if matches!(sink_mode, SinkMode::Buffer) && !buf_out.is_empty() {
rt::push_bytes(sink, &buf_out);
}
for di in dir_idxs {
all_dirs.push(di);
}
for si in serial_idxs {
all_serial.push(si);
}
if !w_opts.no_messages {
for err in errs {
rt::sys::stdio::eprintln(&fmt_errno_msg(&err.path, err.code));
}
}
}
rt::vec_::sort(&mut all_dirs);
rt::vec_::sort(&mut all_serial);
if first_err != 0 {
return Err(Errno { code: first_err });
}
Ok((all_dirs, all_serial))
}

/// Drains sorted directory and deferred-file indices in ascending operand order, flushing any
/// preceding batch of directories before each serial operand (e.g. a FIFO waiting on a directory).
pub(crate) fn drain_explicit_deferred(slice: &[Bytes], dir_idxs: &[u64], serial_idxs: &[u64], opts: &Options, e: &Engine, color: bool, workers: u64, sink_mode: SinkMode, totals: &mut Totals, status: &mut RunResult, scratch: &mut Bytes, sink: &mut Bytes, ctx: &mut Ctx) -> Result<(), rt::OneOf2<Errno, NotFound>> {
let mut pending_dirs: Vec<Bytes> = Vec::new();
let mut di: u64 = 0;
let mut si: u64 = 0;
while di < dir_idxs.len() as u64 || si < serial_idxs.len() as u64 {
if di < dir_idxs.len() as u64 && (si >= serial_idxs.len() as u64 || dir_idxs[di as usize] < serial_idxs[si as usize]) {
pending_dirs.push(rt::clone_vec(&slice[dir_idxs[di as usize] as usize]));
di += 1;
} else {
if !pending_dirs.is_empty() {
let dir_out: ParDirOutcome = par_search_dirs_unsorted(&pending_dirs, RootPrefix::Keep, opts, e, color, workers, sink_mode, totals, sink, ctx).map_err(rt::OneOf2::A)?;
pending_dirs.clear();
if dir_out.had_error {
status.had_error = true;
}
if dir_out.matched {
status.matched = true;
}
}
if search_one_seq(&slice[serial_idxs[si as usize] as usize], opts, e, color, PathOrigin::Explicit, totals, status, scratch, sink, ctx, sink_mode)? {
status.matched = true;
}
if should_flush(sink_mode, sink.len() as u64) {
flush(sink).map_err(rt::OneOf2::A)?;
}
si += 1;
}
}
if !pending_dirs.is_empty() {
let dir_out: ParDirOutcome = par_search_dirs_unsorted(&pending_dirs, RootPrefix::Keep, opts, e, color, workers, sink_mode, totals, sink, ctx).map_err(rt::OneOf2::A)?;
if dir_out.had_error {
status.had_error = true;
}
if dir_out.matched {
status.matched = true;
}
};
Ok(())
}
