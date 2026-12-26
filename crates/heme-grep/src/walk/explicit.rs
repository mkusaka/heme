//! Parallel fan-out for runs of explicit non-`-` file operands when output order is unconstrained.
//! Uses `walk.compute_fd_plan` to respect `RLIMIT_NOFILE`, admits only non-materializing paths
//! (`is_count_only` or `is_direct_human`) with bounded field separators and no `-z` / `--heading` / `--null-data`,
//! and returns deferred indices sorted in original operand order.
use crate::*;

pub const EXPLICIT_PAR_MIN_ROOTS: usize = 16;

pub const EXPLICIT_PAR_MAX_BYTES: usize = 2_097_152;

pub const EXPLICIT_PAR_LINES_MAX_BYTES: usize = 131_072;

pub const EXPLICIT_PAR_LINES_MAX_OUT: usize = 1_048_576;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ExplicitErr {
    pub path: Vec<u8>,
    pub code: i32,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ExplicitWorkerOut {
    pub totals: Totals,
    pub matched: bool,
    pub had_error: bool,
    pub buf_out: Vec<u8>,
    pub dir_idxs: Vec<usize>,
    pub serial_idxs: Vec<usize>,
    pub errs: Vec<ExplicitErr>,
}

pub fn can_par_explicit_roots(
    opts: &Options,
    color: bool,
    workers: usize,
    sink_mode: SinkMode,
) -> bool {
    !opts.is_sorted()
        && workers > 1
        && opts.roots.len() >= EXPLICIT_PAR_MIN_ROOTS
        && !matches!(opts.mode, Mode::Files)
        && !matches!(sink_mode, SinkMode::LineFlush)
        && !opts.stop_on_match()
        && !opts.heading
        && !opts.search_zip
        && !opts.null_data
        && field_sep_bytes(opts).len() <= 8
        && field_context_sep_bytes(opts).len() <= 8
        && (is_count_only(opts) || is_direct_human(opts, color, file_shape(opts)))
}

pub fn make_explicit_worker_opts(opts: &Options) -> Options {
    let mut w_opts = copy_options(opts);
    w_opts.threads = 1;
    w_opts.roots = Vec::new();
    w_opts
}

pub fn flush_worker_sink(
    local_sink: &mut Vec<u8>,
    stop_flag: &AtomicUsize,
    out_mx: &sync::Mutex<i32>,
) -> bool {
    if local_sink.is_empty() {
        return false;
    }
    let stop = out_mx.with(|first_err: &mut i32| {
        if *first_err != 0 {
            return true;
        }
        match (|| -> Result<bool, os::Errno> {
            flush(local_sink)?;
            Ok(false)
        })() {
            Ok(v) => v,
            Err(os::Errno { code }) => {
                *first_err = code;
                true
            }
        }
    });
    local_sink.clear();
    if stop {
        stop_flag.store(1, sync::Ordering::Release);
    }
    stop
}

pub fn run_explicit_worker(
    roots: &[Vec<u8>],
    w_opts: &Options,
    e: &Engine,
    color: bool,
    sink_mode: SinkMode,
    batch: usize,
    next_idx: &AtomicUsize,
    stop_flag: &AtomicUsize,
    out_mx: &sync::Mutex<i32>,
) -> ExplicitWorkerOut {
    let is_buffered = matches!(sink_mode, SinkMode::Buffer);
    let is_count = is_count_only(w_opts);
    let mut scratch = Vec::new();
    let mut local_sink = Vec::with_capacity(if is_buffered { 4096 } else { OUT_CHUNK });
    let mut ctx = Ctx::new(0, 0);
    let mut w_totals = Totals::default();
    let mut matched = false;
    let mut had_error = false;
    let mut dir_idxs: Vec<usize> = Vec::new();
    let mut serial_idxs: Vec<usize> = Vec::new();
    let mut errs: Vec<ExplicitErr> = Vec::new();
    let mut st = sys::zero_stat();
    loop {
        if stop_flag.load(sync::Ordering::Acquire) != 0 {
            break;
        }
        let lo = next_idx.fetch_add(batch, sync::Ordering::AcqRel);
        if lo >= roots.len() {
            break;
        }
        let hi: usize = if roots.len() - lo < batch {
            roots.len()
        } else {
            lo + batch
        };
        for ri in lo..hi {
            if stop_flag.load(sync::Ordering::Acquire) != 0 {
                break;
            }
            let rv = &roots[ri][..];
            let st_res = match (|| -> Result<Result<i64, i32>, os::Errno> {
                let _ = stat_of(rv, &mut st)?;
                Ok(Ok(sys::stat_size(st)))
            })() {
                Ok(v) => v,
                Err(os::Errno { code }) => Err(code),
            };
            match &st_res {
                Err(code) => {
                    had_error = true;
                    if !w_opts.no_messages {
                        errs.push(ExplicitErr {
                            path: roots[ri].clone(),
                            code: *code,
                        });
                    }
                }
                Ok(fsize_i) => {
                    let kind = sys::stat_mode(st) & 0xF000;
                    let fsize: usize = if *fsize_i < 0 {
                        EXPLICIT_PAR_MAX_BYTES + 1
                    } else {
                        *fsize_i as usize
                    };
                    if kind == 0x4000 {
                        dir_idxs.push(ri);
                    } else if kind != 0x8000
                        || fsize > EXPLICIT_PAR_MAX_BYTES
                        || (!is_count
                            && (fsize > EXPLICIT_PAR_LINES_MAX_BYTES
                                || rv.len() > 4096
                                || fsize * (rv.len() + 64) > EXPLICIT_PAR_LINES_MAX_OUT))
                    {
                        serial_idxs.push(ri);
                    } else {
                        // Call search_file directly (search_zip is excluded) so non-EPIPE unit
                        // diagnostics stay buffered in errs and flush only after workers join.
                        let sres =
                            match (|| -> Result<Result<Option<FileHit>, i32>, SearchError> {
                                Ok(Ok(Some(search_file(
                                    rv,
                                    w_opts,
                                    e,
                                    color,
                                    PathOrigin::Explicit,
                                    &mut scratch,
                                    &mut local_sink,
                                    &mut ctx,
                                    SinkMode::Buffer,
                                )?)))
                            })() {
                                Ok(v) => v,
                                Err(SearchError::Errno(os::Errno { code })) => Err(code),
                                Err(SearchError::NotFound(NotFound)) => Err(os::EINVAL),
                            };
                        match &sres {
                            Ok(Some(hit)) => {
                                if record_hit(&mut w_totals, *hit) {
                                    matched = true;
                                }
                            }
                            Ok(None) => {}
                            Err(code) => {
                                if *code == os::EPIPE {
                                    stop_flag.store(1, sync::Ordering::Release);
                                    out_mx.with(|first_err: &mut i32| {
                                        if *first_err == 0 {
                                            *first_err = *code;
                                        }
                                    });
                                    break;
                                } else {
                                    had_error = true;
                                    if !w_opts.no_messages {
                                        errs.push(ExplicitErr {
                                            path: roots[ri].clone(),
                                            code: *code,
                                        });
                                    }
                                }
                            }
                        }
                        if !is_buffered
                            && local_sink.len() >= OUT_CHUNK
                            && flush_worker_sink(&mut local_sink, stop_flag, out_mx)
                        {
                            break;
                        }
                    }
                }
            }
        }
    }
    if !is_buffered {
        if stop_flag.load(sync::Ordering::Acquire) == 0 {
            let _ = flush_worker_sink(&mut local_sink, stop_flag, out_mx);
        } else {
            local_sink.clear();
        }
    }
    ExplicitWorkerOut {
        totals: w_totals,
        matched,
        had_error,
        buf_out: local_sink,
        dir_idxs,
        serial_idxs,
        errs,
    }
}

/// Searches a run of explicit non-`-` regular files in parallel. Caller supplies single-threaded
/// `w_opts` (built once via `make_explicit_worker_opts`) to avoid cloning `opts.roots` per worker
/// or per `-`-separated run. Returns directory and deferred file indices sorted ascending.
pub fn par_search_explicit_roots(
    roots: &[Vec<u8>],
    w_opts: &Options,
    e: &Engine,
    color: bool,
    workers: usize,
    sink_mode: SinkMode,
    totals: &mut Totals,
    status: &mut RunResult,
    sink: &mut Vec<u8>,
) -> Result<(Vec<usize>, Vec<usize>), os::Errno> {
    if !matches!(sink_mode, SinkMode::Buffer) && !sink.is_empty() {
        flush(sink)?;
    }
    let plan = walker::compute_fd_plan(if os::target_os() == 1 && workers > 8 {
        8
    } else {
        workers
    });
    let w: usize = if plan.workers > roots.len() {
        roots.len()
    } else if plan.workers < 1 {
        1
    } else {
        plan.workers
    };
    let batch: usize = if roots.len() < w * 32 {
        let b = roots.len().div_ceil(w);
        if b < 4 { 4 } else { b }
    } else {
        32
    };
    let next_idx = AtomicUsize::new(0);
    let stop_flag = AtomicUsize::new(0);
    let out_mx = sync::Mutex::new(0);
    let outs = tasks::run_workers(w, |_wi| {
        run_explicit_worker(
            roots, w_opts, e, color, sink_mode, batch, &next_idx, &stop_flag, &out_mx,
        )
    });
    let _ = next_idx.into_inner();
    let _ = stop_flag.into_inner();
    let first_err = out_mx.into_inner();
    let mut all_dirs: Vec<usize> = Vec::new();
    let mut all_serial: Vec<usize> = Vec::new();
    for item in outs {
        let ExplicitWorkerOut {
            totals: wt,
            matched,
            had_error,
            buf_out,
            dir_idxs,
            serial_idxs,
            errs,
        } = item;
        totals.add(wt);
        if matched {
            status.matched = true;
        }
        if had_error {
            status.had_error = true;
        }
        if matches!(sink_mode, SinkMode::Buffer) && !buf_out.is_empty() {
            sink.extend_from_slice(&buf_out[..]);
        }
        for di in dir_idxs {
            all_dirs.push(di);
        }
        for si in serial_idxs {
            all_serial.push(si);
        }
        if !w_opts.no_messages {
            for err in errs {
                sys::Stdio::eprintln(&fmt_errno_msg(&err.path[..], err.code));
            }
        }
    }
    all_dirs.sort();
    all_serial.sort();
    if first_err != 0 {
        return Err(os::Errno { code: first_err });
    }
    Ok((all_dirs, all_serial))
}

/// Drains sorted directory and deferred-file indices in ascending operand order, flushing any
/// preceding batch of directories before each serial operand (e.g. a FIFO waiting on a directory).
pub fn drain_explicit_deferred(
    slice: &[Vec<u8>],
    dir_idxs: &[usize],
    serial_idxs: &[usize],
    opts: &Options,
    e: &Engine,
    color: bool,
    workers: usize,
    sink_mode: SinkMode,
    totals: &mut Totals,
    status: &mut RunResult,
    scratch: &mut Vec<u8>,
    sink: &mut Vec<u8>,
    ctx: &mut Ctx,
) -> Result<(), SearchError> {
    let mut pending_dirs: Vec<Vec<u8>> = Vec::new();
    let mut di: usize = 0;
    let mut si: usize = 0;
    while di < dir_idxs.len() || si < serial_idxs.len() {
        if di < dir_idxs.len() && (si >= serial_idxs.len() || dir_idxs[di] < serial_idxs[si]) {
            pending_dirs.push(slice[dir_idxs[di]].clone());
            di += 1;
        } else {
            if !pending_dirs.is_empty() {
                let dir_out = par_search_dirs_unsorted(
                    &pending_dirs[..],
                    RootPrefix::Keep,
                    opts,
                    e,
                    color,
                    workers,
                    sink_mode,
                    totals,
                    sink,
                    ctx,
                )?;
                pending_dirs.clear();
                if dir_out.had_error {
                    status.had_error = true;
                }
                if dir_out.matched {
                    status.matched = true;
                }
            }
            if search_one_seq(
                &slice[serial_idxs[si]][..],
                opts,
                e,
                color,
                PathOrigin::Explicit,
                totals,
                status,
                scratch,
                sink,
                ctx,
                sink_mode,
            )? {
                status.matched = true;
            }
            if should_flush(sink_mode, sink.len()) {
                flush(sink)?;
            }
            si += 1;
        }
    }
    if !pending_dirs.is_empty() {
        let dir_out = par_search_dirs_unsorted(
            &pending_dirs[..],
            RootPrefix::Keep,
            opts,
            e,
            color,
            workers,
            sink_mode,
            totals,
            sink,
            ctx,
        )?;
        if dir_out.had_error {
            status.had_error = true;
        }
        if dir_out.matched {
            status.matched = true;
        }
    }
    Ok(())
}
