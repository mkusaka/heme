//! Parallel in-memory window scanning (`stream_window_par`) and disjoint `Bytes.read_at` (`pread`)
//! scanning (`par_pread_file`) for single large files (`>= 2 MiB`), built on `std.tasks.run_workers`.
use crate::*;

pub const PREAD_PEEK: usize = 4096;

pub const RENDER_SUB_CHUNK: usize = 16_384;

/// Maximum capacity retained for a single recycled stripe buffer so one giant line cannot pin RAM.
pub const PREAD_MAX_RECYCLE_CAP: usize = 2_097_152;

/// Maximum aggregate capacity retained across one wave buffer pool.
pub const PREAD_MAX_POOL_BYTES: usize = 16_777_216;

/// Bounded LIFO pool of cleared `Bytes` buffers reused across `par_pread_file` waves.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PreadBufPool {
    pub bufs: Vec<Vec<u8>>,
    pub total_cap: usize,
}

impl PreadBufPool {
    pub fn new() -> PreadBufPool {
        PreadBufPool {
            bufs: Vec::new(),
            total_cap: 0,
        }
    }
}

impl Default for PreadBufPool {
    fn default() -> Self {
        Self::new()
    }
}

impl PreadBufPool {
    pub fn len(&self) -> usize {
        self.bufs.len()
    }
}

impl PreadBufPool {
    pub fn clear(&mut self) {
        self.bufs = Vec::new();
        self.total_cap = 0;
    }
}

impl PreadBufPool {
    pub fn take(&mut self) -> Vec<u8> {
        match self.bufs.pop() {
            Some(b) => {
                let c = b.capacity();
                self.total_cap = self.total_cap.saturating_sub(c);
                b
            }
            None => Vec::new(),
        }
    }
}

impl PreadBufPool {
    pub fn give(&mut self, mut b: Vec<u8>) {
        let c = b.capacity();
        if c == 0 || c > PREAD_MAX_RECYCLE_CAP || c > PREAD_MAX_POOL_BYTES - self.total_cap {
            return;
        }
        b.clear();
        self.total_cap += c;
        self.bufs.push(b);
    }
}

#[inline]
pub fn keep_recycled_buf(b: Vec<u8>) -> Vec<u8> {
    if b.capacity() > PREAD_MAX_RECYCLE_CAP {
        Vec::new()
    } else {
        b
    }
}

#[inline]
pub fn split_out_buf(out: Vec<u8>) -> (Vec<u8>, Vec<u8>) {
    if out.is_empty() {
        (Vec::new(), keep_recycled_buf(out))
    } else {
        (out, Vec::new())
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WaveBufPools {
    pub ins: PreadBufPool,
    pub outs: PreadBufPool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SliceRange {
    pub start: usize,
    pub end: usize,
}

/// Splits `window` into up to `workers` line-aligned non-empty sub-ranges.
pub fn split_line_slices(window: &[u8], workers: usize) -> Vec<SliceRange> {
    if window.is_empty() {
        return Vec::new();
    }
    let w: usize = workers.clamp(1, PAR_MAX_WORKERS);
    if w == 1 {
        return vec![SliceRange {
            start: 0,
            end: window.len(),
        }];
    }
    let mut out = Vec::with_capacity(w);
    let mut cur: usize = 0;
    for k in 1..w {
        if cur >= window.len() {
            break;
        }
        let target = (window.len() * k) / w;
        let seek_from: usize = if target > cur { target } else { cur };
        let nl = find_byte(window, seek_from, window.len(), NL);
        let end: usize = if nl < window.len() {
            nl + 1
        } else {
            window.len()
        };
        if end > cur {
            out.push(SliceRange { start: cur, end });
            cur = end;
        }
    }
    if cur < window.len() {
        out.push(SliceRange {
            start: cur,
            end: window.len(),
        });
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
        Engine::Literal {
            needle,
            fold,
            fold_needle,
            ..
        } => {
            *fold
                && !is_ascii(&needle[..])
                && (match fold_needle {
                    Some(fn_) => !fn_.has_anchor,
                    None => true,
                })
        }
        Engine::Literals {
            plan, has_empty, ..
        } => {
            *has_empty
                || (plan.fold && !all_needles_ascii(&plan.needles))
                || (!plan.each
                    && plan.small_pair.is_none()
                    && plan.teddy.is_none()
                    && plan.set_range.is_none()
                    && plan.pair_set.is_none())
        }
        Engine::Regex {
            matcher,
            ascii_matcher,
            hints,
            ..
        } => {
            if hints.len() != 1 {
                return true;
            }
            let hlen = hints[0].len();
            !((matcher.has_flat_dfa() && hlen >= 3)
                || (!opts.only_matching && ascii_matcher.is_none() && hlen >= 4))
        }
        Engine::Pcre { .. } => true,
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SliceScanCfg {
    pub need_lines: bool,
    pub keep_scan: bool,
    pub spans: bool,
    pub limit_one: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SliceOut {
    pub errno_code: i32,
    pub matched_lines: usize,
    pub matches: usize,
    pub nl_count: usize,
    pub first_full_end: usize,
    pub nul_at: usize,
    pub scan: Scan,
}

pub fn scan_one_slice(data: &[u8], opts: &Options, engine: &Engine, cfg: SliceScanCfg) -> SliceOut {
    if !opts.text {
        let nul = find_nul_range(data, 0, data.len());
        if nul < data.len() {
            return SliceOut {
                matched_lines: 0,
                matches: 0,
                nl_count: 0,
                first_full_end: 0,
                nul_at: nul,
                scan: Scan {
                    lines: Vec::new(),
                    binary: true,
                },
                errno_code: 0,
            };
        }
    }
    let limit: Option<usize> = if cfg.limit_one { Some(1) } else { None };
    if !cfg.keep_scan && !cfg.spans && !cfg.need_lines && !cfg.limit_one {
        return match (|| -> Result<SliceOut, os::Errno> {
            Ok(SliceOut {
                matched_lines: count_block(data, opts, engine, limit)?,
                matches: 0,
                nl_count: 0,
                first_full_end: 0,
                nul_at: 0,
                scan: Scan {
                    lines: Vec::new(),
                    binary: false,
                },
                errno_code: 0,
            })
        })() {
            Ok(v) => v,
            Err(os::Errno { code }) => SliceOut {
                errno_code: code,
                matched_lines: 0,
                matches: 0,
                nl_count: 0,
                first_full_end: 0,
                nul_at: 0,
                scan: Scan {
                    lines: Vec::new(),
                    binary: false,
                },
            },
        };
    }
    let found_res = match (|| -> Result<Result<Scan, i32>, os::Errno> {
        Ok(Ok(scan_block(data, opts, engine, limit, cfg.spans)?))
    })() {
        Ok(v) => v,
        Err(os::Errno { code }) => Err(code),
    };
    let found = match found_res {
        Ok(f) => f,
        Err(code) => {
            return SliceOut {
                errno_code: code,
                matched_lines: 0,
                matches: 0,
                nl_count: 0,
                first_full_end: 0,
                nul_at: 0,
                scan: Scan {
                    lines: Vec::new(),
                    binary: false,
                },
            };
        }
    };
    let ml = found.lines.len();
    let mc: usize = if cfg.spans {
        submatch_total_for(&found, suppress_zero_span_floor(opts))
    } else {
        0
    };
    let ffe: usize = if ml > 0 { found.lines[0].full_end } else { 0 };
    let nlc: usize = if cfg.need_lines {
        count_byte_avx2(data, NL)
    } else {
        0
    };
    let kept = if cfg.keep_scan {
        found
    } else {
        Scan {
            lines: Vec::new(),
            binary: false,
        }
    };
    SliceOut {
        matched_lines: ml,
        matches: mc,
        nl_count: nlc,
        first_full_end: ffe,
        nul_at: 0,
        scan: kept,
        errno_code: 0,
    }
}

pub fn ensure_file_header(
    st: &mut StreamState,
    sink: &mut Vec<u8>,
    path: &[u8],
    opts: &Options,
    color: bool,
    gap: HeadingGap,
) -> bool {
    if st.started {
        return false;
    }
    if opts.json {
        let jb = sink.len();
        let jpath_1 = json_path(path, opts);
        json_begin(sink, &jpath_1[..]);
        st.bytes_printed += sink.len() - jb;
        st.started = true;
        false
    } else if use_heading(opts) {
        let jb: usize = if opts.stats { sink.len() } else { 0 };
        let shown = shown_path_bytes(path, opts.path_separator);
        push_heading(
            sink,
            &shown[..],
            fmt_for(opts, color),
            opts.with_filename,
            gap,
        );
        if opts.stats {
            st.bytes_printed += stats_visible_len(&sink[jb..sink.len()], color);
        }
        st.started = true;
        true
    } else {
        false
    }
}

pub fn emit_buf_to_sink(
    sink: &mut Vec<u8>,
    data: &[u8],
    sink_mode: SinkMode,
) -> Result<(), os::Errno> {
    if data.is_empty() {
        return Ok(());
    }
    if matches!(sink_mode, SinkMode::Flush) {
        write_bytes(sink, data)?;
        Ok(())
    } else {
        sink.extend_from_slice(data);
        Ok(())
    }
}

/// Scans a whole-line `window` across `workers` threads, updating `st` (including pre-NUL matches).
pub fn stream_window_par(
    path: &[u8],
    opts: &Options,
    e: &Engine,
    workers: usize,
    st: &mut StreamState,
    sink: &mut Vec<u8>,
    gap: HeadingGap,
    color: bool,
    shape: Shape,
    window: &[u8],
) -> Result<Vec<Vec<u8>>, os::Errno> {
    let ranges = split_line_slices(window, workers);
    if ranges.is_empty() {
        return Ok(Vec::new());
    }
    let limit_one = !opts.stats
        && !opts.json
        && (opts.quiet
            || matches!(opts.mode, Mode::List)
            || matches!(opts.mode, Mode::FilesWithoutMatch));
    let render_lines =
        !matches!(shape, Shape::Quiet) && (matches!(opts.mode, Mode::Lines) || opts.json);
    let spans = needs_spans(opts, color);
    let need_lines = render_lines && (opts.line_number || opts.json);
    let cfg = SliceScanCfg {
        need_lines,
        keep_scan: render_lines,
        spans,
        limit_one,
    };
    let r_view = &ranges[..];
    let outs = tasks::run_workers(ranges.len(), |idx: usize| {
        let r = r_view[idx];
        scan_one_slice(&window[r.start..r.end], opts, e, cfg)
    });
    for k in 0..outs.len() {
        if outs[k].errno_code != 0 {
            return Err(os::Errno {
                code: outs[k].errno_code,
            });
        }
    }
    let mut bin_k = outs.len();
    for k in 0..outs.len() {
        if outs[k].scan.binary {
            bin_k = k;
            break;
        }
    }
    if bin_k < outs.len() {
        st.binary_offset = Some(st.base + ranges[bin_k].start + outs[bin_k].nul_at);
        st.done = true;
        let mut pre_hits: usize = 0;
        for k in 0..bin_k {
            pre_hits += outs[k].matched_lines;
        }
        if st.matched_lines + pre_hits > 0 {
            if render_lines && pre_hits > 0 {
                let _ = ensure_file_header(st, sink, path, opts, color, gap);
            }
            let mut cur_line = st.line_no;
            for k in 0..bin_k {
                if render_lines && outs[k].matched_lines > 0 {
                    let r = ranges[k];
                    let jb: usize = if opts.json || opts.stats {
                        sink.len()
                    } else {
                        0
                    };
                    render_scan_block(
                        sink,
                        path,
                        &window[r.start..r.end],
                        &outs[k].scan,
                        cur_line,
                        st.base + r.start,
                        opts,
                        e,
                        color,
                    );
                    if opts.json || opts.stats {
                        st.bytes_printed +=
                            stats_visible_len(&sink[jb..sink.len()], color && !opts.json);
                    }
                }
                st.matched_lines += outs[k].matched_lines;
                st.matches += outs[k].matches;
                cur_line += outs[k].nl_count;
            }
            st.base += ranges[bin_k].start;
            st.line_no = cur_line;
        }
        return Ok(Vec::new());
    }
    if limit_one {
        for k in 0..outs.len() {
            if outs[k].matched_lines > 0 {
                st.matched_lines += 1;
                st.matches += outs[k].matches;
                st.remaining = Some(0);
                if !is_count_only(opts) {
                    st.stopped = Some(st.base + ranges[k].start + outs[k].first_full_end);
                }
                st.base += window.len();
                st.done = true;
                return Ok(Vec::new());
            }
        }
        st.base += window.len();
        return Ok(Vec::new());
    }
    let mut total_hits: usize = 0;
    let mut total_matches: usize = 0;
    let mut first_lines = Vec::with_capacity(outs.len());
    let mut bases = Vec::with_capacity(outs.len());
    let mut cur_line = st.line_no;
    for k in 0..outs.len() {
        first_lines.push(cur_line);
        bases.push(st.base + ranges[k].start);
        total_hits += outs[k].matched_lines;
        total_matches += outs[k].matches;
        cur_line += outs[k].nl_count;
    }
    let mut parts: Vec<Vec<u8>> = Vec::new();
    if render_lines && total_hits > 0 {
        let _ = ensure_file_header(st, sink, path, opts, color, gap);
        if total_hits >= PAR_RENDER_MIN_LINES && ranges.len() > 1 {
            let o_view = &outs[..];
            let fl_view = &first_lines[..];
            let b_view = &bases[..];
            parts = tasks::run_workers(ranges.len(), |idx: usize| {
                let mut part = Vec::new();
                if o_view[idx].matched_lines > 0 {
                    let r = r_view[idx];
                    render_scan_block(
                        &mut part,
                        path,
                        &window[r.start..r.end],
                        &o_view[idx].scan,
                        fl_view[idx],
                        b_view[idx],
                        opts,
                        e,
                        color,
                    );
                }
                part
            });
        } else {
            for k in 0..outs.len() {
                if outs[k].matched_lines == 0 {
                    continue;
                }
                let r = ranges[k];
                let jb: usize = if opts.json || opts.stats {
                    sink.len()
                } else {
                    0
                };
                render_scan_block(
                    sink,
                    path,
                    &window[r.start..r.end],
                    &outs[k].scan,
                    first_lines[k],
                    bases[k],
                    opts,
                    e,
                    color,
                );
                if opts.json || opts.stats {
                    st.bytes_printed +=
                        stats_visible_len(&sink[jb..sink.len()], color && !opts.json);
                }
            }
        }
    }
    st.matched_lines += total_hits;
    st.matches += total_matches;
    st.base += window.len();
    st.line_no = cur_line;
    Ok(parts)
}

// ---------------------------------------------------------------------------
// Parallel `Bytes.read_at` (`pread`) over disjoint 256 KiB windows (`>= 2 MiB`)
// ---------------------------------------------------------------------------
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PreadJob {
    pub raw_fd: i32,
    pub file_size: usize,
    pub nom_start: usize,
    pub nom_end: usize,
    pub is_first_in_wave: bool,
    pub skip_nul: bool,
    pub direct_human_no_ln: bool,
    pub render_in_worker: bool,
    pub is_context: bool,
    pub count_only: bool,
    pub need_lines: bool,
    pub keep_scan: bool,
    pub spans: bool,
    pub limit_one: bool,
    pub color: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PreadRes {
    pub errno_code: i32,
    pub saw_nul: bool,
    pub real_start: usize,
    pub real_end: usize,
    pub nl_count: usize,
    pub matched_lines: usize,
    pub matches: usize,
    pub first_full_end: usize,
    pub direct_out: Vec<u8>,
    pub buf: Vec<u8>,
    pub local_start: usize,
    pub local_end: usize,
    pub scan: Scan,
}

pub fn pread_empty(real_start: usize, real_end: usize, errno_code: i32, saw_nul: bool) -> PreadRes {
    PreadRes {
        errno_code,
        saw_nul,
        real_start,
        real_end,
        direct_out: Vec::new(),
        buf: Vec::new(),
        scan: Scan {
            lines: Vec::new(),
            binary: saw_nul,
        },
        nl_count: 0,
        matched_lines: 0,
        matches: 0,
        first_full_end: 0,
        local_start: 0,
        local_end: 0,
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RenderedPart {
    pub errno_code: i32,
    pub out: Vec<u8>,
    pub matched_lines: usize,
    pub matches: usize,
    pub first_full_end: usize,
}

/// Shared 16 KiB line-aligned scan+render loop so `Scan` stays L1-hot on dense `--json`/`-o`/`--color`.
pub fn render_subchunks(
    sl: &[u8],
    first_line: usize,
    track_lines: bool,
    real_start: usize,
    path: &[u8],
    opts: &Options,
    engine: &Engine,
    color: bool,
    limit: Option<usize>,
    spans: bool,
    out_in: Vec<u8>,
) -> RenderedPart {
    let mut out = out_in;
    out.clear();
    let mut ml_sum: usize = 0;
    let mut mc_sum: usize = 0;
    let mut ffe: usize = 0;
    let mut cur_ln = first_line;
    let mut pos: usize = 0;
    while pos < sl.len() {
        let sub_end: usize = if sl.len() - pos <= RENDER_SUB_CHUNK {
            sl.len()
        } else {
            let nl = find_byte(sl, pos + RENDER_SUB_CHUNK, sl.len(), NL);
            if nl < sl.len() { nl + 1 } else { sl.len() }
        };
        let sub = &sl[pos..sub_end];
        let found_res = match (|| -> Result<Result<Scan, i32>, os::Errno> {
            Ok(Ok(scan_block(sub, opts, engine, limit, spans)?))
        })() {
            Ok(v) => v,
            Err(os::Errno { code }) => Err(code),
        };
        let found = match found_res {
            Ok(f) => f,
            Err(code) => {
                return RenderedPart {
                    errno_code: code,
                    out: Vec::new(),
                    matched_lines: 0,
                    matches: 0,
                    first_full_end: 0,
                };
            }
        };
        let fl = found.lines.len();
        if fl > 0 {
            if ml_sum == 0 {
                ffe = pos + found.lines[0].full_end;
                if opts.json && fl >= 16 {
                    let mult: usize = if !sub.is_empty() {
                        (sl.len() + sub.len() - 1) / sub.len()
                    } else {
                        1
                    };
                    let est = mult * fl * (path.len() + 200);
                    let cap: usize = if est > 262_144 { 262_144 } else { est };
                    reserve(&mut out, cap);
                }
            }
            ml_sum += fl;
            if spans {
                mc_sum += submatch_total_for(&found, suppress_zero_span_floor(opts));
            }
            render_scan_block(
                &mut out,
                path,
                sub,
                &found,
                cur_ln,
                real_start + pos,
                opts,
                engine,
                color,
            );
        }
        if track_lines && sub_end < sl.len() {
            cur_ln += count_byte_avx2(sub, NL);
        }
        pos = sub_end;
    }
    RenderedPart {
        out,
        matched_lines: ml_sum,
        matches: mc_sum,
        first_full_end: ffe,
        errno_code: 0,
    }
}

pub fn run_one_pread_job(
    job: PreadJob,
    path: &[u8],
    opts: &Options,
    engine: &Engine,
    reuse_buf: Vec<u8>,
    reuse_out: Vec<u8>,
) -> (PreadRes, Vec<u8>, Vec<u8>) {
    let nom_len = job.nom_end - job.nom_start;
    let rem_total = job.file_size - job.nom_start;
    let ask_first: usize = if job.nom_end >= job.file_size {
        nom_len
    } else if rem_total < nom_len + PREAD_PEEK {
        rem_total
    } else {
        nom_len + PREAD_PEEK
    };
    let mut buf = reuse_buf;
    let mut rout = reuse_out;
    buf.clear();
    if buf.capacity() < ask_first {
        reserve(&mut buf, ask_first);
    }
    let rerr = match (|| -> Result<i32, os::Errno> {
        let _ = os::read_at(&mut buf, job.raw_fd, job.nom_start, ask_first)?;
        Ok(0)
    })() {
        Ok(v) => v,
        Err(os::Errno { code }) => code,
    };
    if rerr != 0 {
        return (
            pread_empty(job.nom_start, job.nom_start, rerr, false),
            keep_recycled_buf(buf),
            rout,
        );
    }
    let local_start: usize = if job.is_first_in_wave {
        0
    } else {
        let v0 = &buf[..];
        let nl0 = find_byte(v0, 0, v0.len(), NL);
        if nl0 >= v0.len() {
            let has_nul = !job.skip_nul && find_nul_range(v0, 0, v0.len()) < v0.len();
            return (
                pread_empty(job.nom_end, job.nom_end, 0, has_nul),
                keep_recycled_buf(buf),
                rout,
            );
        }
        nl0 + 1
    };
    let mut local_end = buf.len();
    if job.nom_end < job.file_size && nom_len < buf.len() {
        let nl1 = find_byte(&buf[..], nom_len, buf.len(), NL);
        if nl1 < buf.len() {
            local_end = nl1 + 1;
        } else {
            loop {
                let cur_abs = job.nom_start + buf.len();
                if cur_abs >= job.file_size {
                    local_end = buf.len();
                    break;
                }
                let step: usize = if job.file_size - cur_abs < READ_BLOCK {
                    job.file_size - cur_abs
                } else {
                    READ_BLOCK
                };
                let prev_len = buf.len();
                reserve_rest(&mut buf, step, job.file_size - cur_abs);
                let ext = match (|| -> Result<i32, os::Errno> {
                    if os::read_at(&mut buf, job.raw_fd, cur_abs, step)? == 0 {
                        Ok(-1)
                    } else {
                        Ok(0)
                    }
                })() {
                    Ok(v) => v,
                    Err(os::Errno { code }) => code,
                };
                if ext > 0 {
                    return (
                        pread_empty(job.nom_start, job.nom_start, ext, false),
                        keep_recycled_buf(buf),
                        rout,
                    );
                }
                if ext < 0 {
                    local_end = buf.len();
                    break;
                }
                let nlx = find_byte(&buf[..], prev_len, buf.len(), NL);
                if nlx < buf.len() {
                    local_end = nlx + 1;
                    break;
                }
            }
        }
    }
    let real_start = job.nom_start + local_start;
    let real_end = job.nom_start + local_end;
    if local_start >= local_end {
        return (
            pread_empty(real_start, real_start, 0, false),
            keep_recycled_buf(buf),
            rout,
        );
    }
    let full_view = &buf[..];
    if !job.skip_nul
        && find_nul_range(
            full_view,
            if job.is_first_in_wave { 0 } else { local_start },
            local_end,
        ) < local_end
    {
        return (
            pread_empty(real_start, real_end, 0, true),
            keep_recycled_buf(buf),
            rout,
        );
    }
    let slice = &full_view[local_start..local_end];
    let limit: Option<usize> = if job.limit_one { Some(1) } else { None };
    if job.count_only && !job.need_lines {
        return match count_block(slice, opts, engine, limit) {
            Ok(ml) => {
                let mut r = pread_empty(real_start, real_end, 0, false);
                r.matched_lines = ml;
                (r, keep_recycled_buf(buf), rout)
            }
            Err(os::Errno { code }) => (
                pread_empty(real_start, real_end, code, false),
                keep_recycled_buf(buf),
                rout,
            ),
        };
    }
    if job.direct_human_no_ln {
        rout.clear();
        return match scan_human_block(slice, path, 1, opts, engine, None, rout) {
            Ok((hh, rendered)) => {
                let (dout, kout) = split_out_buf(rendered);
                (
                    PreadRes {
                        real_start,
                        real_end,
                        matched_lines: hh.matched_lines,
                        first_full_end: hh.last_full_end,
                        direct_out: dout,
                        buf: Vec::new(),
                        scan: Scan {
                            lines: Vec::new(),
                            binary: false,
                        },
                        errno_code: 0,
                        saw_nul: false,
                        nl_count: 0,
                        matches: 0,
                        local_start: 0,
                        local_end: 0,
                    },
                    keep_recycled_buf(buf),
                    kout,
                )
            }
            Err(os::Errno { code }) => (
                pread_empty(real_start, real_end, code, false),
                keep_recycled_buf(buf),
                Vec::new(),
            ),
        };
    }
    if job.render_in_worker {
        let rp = render_subchunks(
            slice, 1, false, real_start, path, opts, engine, job.color, limit, job.spans, rout,
        );
        if rp.errno_code != 0 {
            return (
                pread_empty(real_start, real_end, rp.errno_code, false),
                keep_recycled_buf(buf),
                keep_recycled_buf(rp.out),
            );
        }
        let (dout, kout) = split_out_buf(rp.out);
        return (
            PreadRes {
                real_start,
                real_end,
                matched_lines: rp.matched_lines,
                matches: rp.matches,
                first_full_end: rp.first_full_end,
                direct_out: dout,
                buf: Vec::new(),
                scan: Scan {
                    lines: Vec::new(),
                    binary: false,
                },
                errno_code: 0,
                saw_nul: false,
                nl_count: 0,
                local_start: 0,
                local_end: 0,
            },
            keep_recycled_buf(buf),
            kout,
        );
    }
    if job.keep_scan && !job.is_context && !job.limit_one {
        let nl_count: usize = if job.need_lines {
            count_byte_avx2(slice, NL)
        } else {
            0
        };
        let has_one = match count_block(slice, opts, engine, Some(1)) {
            Ok(c) => c > 0,
            Err(os::Errno { code }) => {
                return (
                    pread_empty(real_start, real_end, code, false),
                    keep_recycled_buf(buf),
                    rout,
                );
            }
        };
        if has_one {
            return (
                PreadRes {
                    real_start,
                    real_end,
                    nl_count,
                    matched_lines: 1,
                    direct_out: Vec::new(),
                    buf,
                    local_start,
                    local_end,
                    scan: Scan {
                        lines: Vec::new(),
                        binary: false,
                    },
                    errno_code: 0,
                    saw_nul: false,
                    matches: 0,
                    first_full_end: 0,
                },
                Vec::new(),
                rout,
            );
        }
        let mut r = pread_empty(real_start, real_end, 0, false);
        r.nl_count = nl_count;
        return (r, keep_recycled_buf(buf), rout);
    }
    let found_res = match (|| -> Result<Result<Scan, i32>, os::Errno> {
        Ok(Ok(scan_block(slice, opts, engine, limit, job.spans)?))
    })() {
        Ok(v) => v,
        Err(os::Errno { code }) => Err(code),
    };
    let found = match found_res {
        Ok(f) => f,
        Err(code) => {
            return (
                pread_empty(real_start, real_end, code, false),
                keep_recycled_buf(buf),
                rout,
            );
        }
    };
    let matched_lines = found.lines.len();
    let matches: usize = if job.spans {
        submatch_total_for(&found, suppress_zero_span_floor(opts))
    } else {
        0
    };
    let first_full_end: usize = if matched_lines > 0 {
        found.lines[0].full_end
    } else {
        0
    };
    let nl_count: usize = if job.need_lines {
        count_byte_avx2(slice, NL)
    } else {
        0
    };
    if job.is_context && matched_lines == 0 {
        if opts.before == 0 {
            let mut r = pread_empty(real_start, real_end, 0, false);
            r.nl_count = nl_count;
            return (r, keep_recycled_buf(buf), rout);
        }
        let (fl, tpos) = tail_lines_start(slice, opts.before);
        if fl == opts.before
            && (job.need_lines || tpos > 0)
            && slice.len() - tpos <= RENDER_SUB_CHUNK
        {
            let mut tbuf = Vec::with_capacity(slice.len() - tpos);
            tbuf.extend_from_slice(&slice[tpos..]);
            return (
                PreadRes {
                    real_start,
                    real_end,
                    nl_count,
                    first_full_end: tpos,
                    direct_out: tbuf,
                    buf: Vec::new(),
                    scan: Scan {
                        lines: Vec::new(),
                        binary: false,
                    },
                    errno_code: 0,
                    saw_nul: false,
                    matched_lines: 0,
                    matches: 0,
                    local_start: 0,
                    local_end: 0,
                },
                keep_recycled_buf(buf),
                rout,
            );
        }
        return (
            PreadRes {
                real_start,
                real_end,
                nl_count,
                direct_out: Vec::new(),
                buf,
                local_start,
                local_end,
                scan: Scan {
                    lines: Vec::new(),
                    binary: false,
                },
                errno_code: 0,
                saw_nul: false,
                matched_lines: 0,
                matches: 0,
                first_full_end: 0,
            },
            Vec::new(),
            rout,
        );
    }
    if job.keep_scan && matched_lines > 0 {
        (
            PreadRes {
                real_start,
                real_end,
                nl_count,
                matched_lines,
                matches,
                first_full_end,
                direct_out: Vec::new(),
                buf,
                local_start,
                local_end,
                scan: found,
                errno_code: 0,
                saw_nul: false,
            },
            Vec::new(),
            rout,
        )
    } else {
        let mut r = pread_empty(real_start, real_end, 0, false);
        r.nl_count = nl_count;
        r.matched_lines = matched_lines;
        r.matches = matches;
        r.first_full_end = first_full_end;
        (r, keep_recycled_buf(buf), rout)
    }
}

pub fn take_wave_pair(
    pool_m: &sync::Mutex<WaveBufPools>,
    want_in: bool,
    want_out: bool,
) -> (Vec<u8>, Vec<u8>) {
    if !want_in && !want_out {
        return (Vec::new(), Vec::new());
    }
    pool_m.with(|p: &mut WaveBufPools| {
        (
            if want_in { p.ins.take() } else { Vec::new() },
            if want_out { p.outs.take() } else { Vec::new() },
        )
    })
}

pub fn run_pread_worker(
    jobs: &[PreadJob],
    path: &[u8],
    opts: &Options,
    engine: &Engine,
    next_idx: &AtomicUsize,
    slots: &sync::Mutex<Vec<Option<PreadRes>>>,
    pool_m: &sync::Mutex<WaveBufPools>,
    has_in: bool,
    need_out: bool,
    need_in_refill: bool,
) -> (Vec<u8>, Vec<u8>) {
    let (mut reuse_in, mut reuse_out) = take_wave_pair(pool_m, has_in, need_out);
    let mut ins_avail = need_in_refill;
    let mut outs_avail = need_out;
    loop {
        let idx = next_idx.fetch_add(1, sync::Ordering::AcqRel);
        if idx >= jobs.len() {
            break;
        }
        let wi = ins_avail && reuse_in.capacity() == 0;
        let wo = outs_avail && reuse_out.capacity() == 0;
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
        let (res, rb_in, rb_out) =
            run_one_pread_job(jobs[idx], path, opts, engine, reuse_in, reuse_out);
        reuse_in = rb_in;
        reuse_out = rb_out;
        let mut held: Option<PreadRes> = Some(res);
        slots.with(|s: &mut Vec<Option<PreadRes>>| {
            s[idx] = held.take();
        });
    }
    (reuse_in, reuse_out)
}

pub fn run_render_worker(
    results: &[PreadRes],
    count: usize,
    fl_v: &[usize],
    path: &[u8],
    opts: &Options,
    e: &Engine,
    color: bool,
    shape: Shape,
    next_idx: &AtomicUsize,
    slots: &sync::Mutex<Vec<Option<RenderedPart>>>,
    out_m: &sync::Mutex<PreadBufPool>,
    has_out: bool,
) {
    let mut outs_avail = has_out;
    loop {
        let idx = next_idx.fetch_add(1, sync::Ordering::AcqRel);
        if idx >= count {
            break;
        }
        if results[idx].matched_lines == 0 {
            continue;
        }
        let reuse_out = if outs_avail {
            let b = out_m.with(|p: &mut PreadBufPool| p.take());
            if b.capacity() == 0 {
                outs_avail = false;
            }
            b
        } else {
            Vec::new()
        };
        let sl = &results[idx].buf[results[idx].local_start..results[idx].local_end];
        let mut held: Option<RenderedPart> = Some(render_one_pread_buf(
            sl,
            fl_v[idx],
            results[idx].real_start,
            path,
            opts,
            e,
            color,
            shape,
            reuse_out,
        ));
        slots.with(|s: &mut Vec<Option<RenderedPart>>| {
            s[idx] = held.take();
        });
    }
}

pub fn run_pread_wave(
    jobs: &[PreadJob],
    workers: usize,
    path: &[u8],
    opts: &Options,
    engine: &Engine,
    in_pool: &mut PreadBufPool,
    out_pool: &mut PreadBufPool,
) -> Vec<PreadRes> {
    let n = jobs.len();
    if n == 0 {
        return Vec::new();
    }
    let need_out = jobs[0].direct_human_no_ln || jobs[0].render_in_worker;
    let need_in_refill = jobs[0].keep_scan;
    let w: usize = if workers <= 1 || n == 1 {
        1
    } else if workers < n {
        workers
    } else {
        n
    };
    if w == 1 {
        let mut out = Vec::with_capacity(n);
        let mut reuse_in = in_pool.take();
        let mut reuse_out = if need_out {
            out_pool.take()
        } else {
            Vec::new()
        };
        for k in 0..n {
            if need_in_refill && reuse_in.capacity() == 0 {
                reuse_in = in_pool.take();
            }
            if need_out && reuse_out.capacity() == 0 {
                reuse_out = out_pool.take();
            }
            let (r, rb_in, rb_out) =
                run_one_pread_job(jobs[k], path, opts, engine, reuse_in, reuse_out);
            out.push(r);
            reuse_in = rb_in;
            reuse_out = rb_out;
        }
        in_pool.give(reuse_in);
        out_pool.give(reuse_out);
        return out;
    }
    let has_in = in_pool.len() > 0;
    let has_out = need_out && out_pool.len() > 0;
    let pool_m = sync::Mutex::new(WaveBufPools {
        ins: std::mem::take(in_pool),
        outs: std::mem::take(out_pool),
    });
    if n <= w {
        let pairs = tasks::run_workers(n, |idx: usize| {
            let (ri, ro) = take_wave_pair(&pool_m, has_in, has_out);
            run_one_pread_job(jobs[idx], path, opts, engine, ri, ro)
        });
        let back = pool_m.into_inner();
        *in_pool = back.ins;
        *out_pool = back.outs;
        let mut out = Vec::with_capacity(n);
        for pair in pairs {
            let (r, rb_in, rb_out) = pair;
            out.push(r);
            in_pool.give(rb_in);
            out_pool.give(rb_out);
        }
        return out;
    }
    let mut init = Vec::with_capacity(n);
    for _k in 0..n {
        init.push(None);
    }
    let next_idx = AtomicUsize::new(0);
    let slots = sync::Mutex::new(init);
    let leftover = tasks::run_workers(w, |_wi| {
        run_pread_worker(
            jobs,
            path,
            opts,
            engine,
            &next_idx,
            &slots,
            &pool_m,
            has_in,
            has_out,
            has_in && need_in_refill,
        )
    });
    let _ = next_idx.into_inner();
    let back = pool_m.into_inner();
    *in_pool = back.ins;
    *out_pool = back.outs;
    for pair in leftover {
        let (rb_in, rb_out) = pair;
        in_pool.give(rb_in);
        out_pool.give(rb_out);
    }
    let mut out = Vec::with_capacity(n);
    for v in slots.into_inner().into_iter().flatten() {
        out.push(v);
    }
    out
}

pub fn recycle_pread_results(
    results: Vec<PreadRes>,
    keep_direct_out: bool,
    in_pool: &mut PreadBufPool,
    out_pool: &mut PreadBufPool,
) {
    for r in results {
        in_pool.give(r.buf);
        if keep_direct_out {
            out_pool.give(r.direct_out);
        }
    }
}

pub fn render_one_pread_buf(
    sl: &[u8],
    first_line: usize,
    real_start: usize,
    path: &[u8],
    opts: &Options,
    engine: &Engine,
    color: bool,
    shape: Shape,
    reuse_out: Vec<u8>,
) -> RenderedPart {
    let mut ro = reuse_out;
    ro.clear();
    if is_direct_human(opts, color, shape) {
        return match scan_human_block(sl, path, first_line, opts, engine, None, ro) {
            Ok((hh, out)) => RenderedPart {
                out,
                matched_lines: hh.matched_lines,
                matches: 0,
                first_full_end: 0,
                errno_code: 0,
            },
            Err(os::Errno { code }) => RenderedPart {
                errno_code: code,
                out: Vec::new(),
                matched_lines: 0,
                matches: 0,
                first_full_end: 0,
            },
        };
    }
    render_subchunks(
        sl,
        first_line,
        true,
        real_start,
        path,
        opts,
        engine,
        color,
        None,
        needs_spans(opts, color),
        ro,
    )
}

pub fn emit_pread_context_prefix(
    results: &[PreadRes],
    count: usize,
    raw_fd: i32,
    opts: &Options,
    e: &Engine,
    paint: &Paint,
    st: &mut StreamState,
    carry: &mut Vec<u8>,
    sink: &mut Vec<u8>,
    ctx: &mut Ctx,
    sink_mode: SinkMode,
) -> Result<(usize, usize, usize), SearchError> {
    let exact_ln = opts.line_number || opts.json;
    let mut hits_sum: usize = 0;
    let mut matches_sum: usize = 0;
    let mut cur_line = st.line_no;
    for k in 0..count {
        let len = results[k].real_end - results[k].real_start;
        if len == 0 {
            continue;
        }
        hits_sum += results[k].matched_lines;
        matches_sum += results[k].matches;
        if results[k].matched_lines == 0 && results[k].buf.is_empty() && ctx_is_idle(ctx, cur_line)
        {
            if opts.before == 0 {
                cur_line = if exact_ln {
                    cur_line + results[k].nl_count
                } else {
                    sat_add(cur_line, 2)
                };
            } else {
                let tail = &results[k].direct_out[..];
                let tf: usize = if exact_ln {
                    let nlc = results[k].nl_count;
                    let tl: usize = if !tail.is_empty() && tail[tail.len() - 1] == NL {
                        nlc
                    } else {
                        nlc + 1
                    };
                    let r = cur_line + (tl - opts.before);
                    cur_line += nlc;
                    r
                } else {
                    let r = sat_add(cur_line, 1);
                    cur_line = sat_add(r, opts.before);
                    r
                };
                replace_context_tail(
                    ctx,
                    tail,
                    tf,
                    results[k].real_start + results[k].first_full_end,
                );
            }
            continue;
        }
        let jb: usize = if opts.json || opts.stats {
            sink.len()
        } else {
            0
        };
        if !results[k].buf.is_empty() {
            let sl = &results[k].buf[results[k].local_start..results[k].local_end];
            feed_lines(
                ctx,
                sink,
                paint,
                e,
                sl,
                &results[k].scan,
                cur_line,
                results[k].real_start,
                0,
            )?;
            cur_line += if exact_ln {
                results[k].nl_count
            } else {
                count_byte_avx2(sl, NL)
            };
        } else {
            carry.clear();
            let _ = os::read_at(carry, raw_fd, results[k].real_start, len)?;
            let sl = &carry[..];
            feed_lines(
                ctx,
                sink,
                paint,
                e,
                sl,
                &Scan {
                    lines: Vec::new(),
                    binary: false,
                },
                cur_line,
                results[k].real_start,
                0,
            )?;
            cur_line += if exact_ln {
                results[k].nl_count
            } else {
                count_byte_avx2(sl, NL)
            };
            carry.clear();
        }
        if opts.json || opts.stats {
            st.bytes_printed +=
                stats_visible_len(&sink[jb..sink.len()], paint.fmt.color && !opts.json);
        }
        if should_flush(sink_mode, sink.len()) {
            flush(sink)?;
        }
    }
    Ok((hits_sum, matches_sum, cur_line))
}

pub fn emit_pread_prefix(
    results: &[PreadRes],
    count: usize,
    max_w: usize,
    path: &[u8],
    opts: &Options,
    e: &Engine,
    color: bool,
    shape: Shape,
    render_lines: bool,
    pre_rendered: bool,
    st: &mut StreamState,
    sink: &mut Vec<u8>,
    ctx: &mut Ctx,
    sink_mode: SinkMode,
    out_pool: &mut PreadBufPool,
    first_lines: &mut Vec<usize>,
) -> Result<(usize, usize, usize), os::Errno> {
    let mut wave_hits: usize = 0;
    let mut wave_matches: usize = 0;
    let mut hit_wins: usize = 0;
    let mut cur_line = st.line_no;
    first_lines.clear();
    for k in 0..count {
        first_lines.push(cur_line);
        if results[k].matched_lines > 0 {
            hit_wins += 1;
        }
        wave_hits += results[k].matched_lines;
        wave_matches += results[k].matches;
        cur_line += results[k].nl_count;
    }
    if render_lines && hit_wins > 0 {
        if ensure_file_header(st, sink, path, opts, color, heading_gap(ctx.printed_any)) {
            ctx.printed_any = true;
        }
        if pre_rendered {
            for k in 0..count {
                let d = &results[k].direct_out[..];
                if opts.json || opts.stats {
                    st.bytes_printed += stats_visible_len(d, color && !opts.json);
                }
                emit_buf_to_sink(sink, d, sink_mode)?;
            }
        } else if hit_wins >= 2
            && max_w > 1
            && !(!matches!(sink_mode, SinkMode::Buffer) && (opts.json || opts.vimgrep))
        {
            wave_hits = 0;
            wave_matches = 0;
            let rw: usize = if hit_wins < max_w { hit_wins } else { max_w };
            let fl_v = &first_lines[..];
            let has_out = out_pool.len() > 0;
            let out_m = sync::Mutex::new(std::mem::take(out_pool));
            let parts = if count <= 14 {
                tasks::run_workers(count, |idx: usize| {
                    if results[idx].matched_lines == 0 {
                        return RenderedPart {
                            out: Vec::new(),
                            matched_lines: 0,
                            matches: 0,
                            first_full_end: 0,
                            errno_code: 0,
                        };
                    }
                    let reuse_out = if has_out {
                        out_m.with(|p: &mut PreadBufPool| p.take())
                    } else {
                        Vec::new()
                    };
                    let sl = &results[idx].buf[results[idx].local_start..results[idx].local_end];
                    render_one_pread_buf(
                        sl,
                        fl_v[idx],
                        results[idx].real_start,
                        path,
                        opts,
                        e,
                        color,
                        shape,
                        reuse_out,
                    )
                })
            } else {
                let mut seq_p = Vec::with_capacity(count);
                let mut p_init = Vec::with_capacity(count);
                for _i in 0..count {
                    p_init.push(None);
                }
                let r_next = AtomicUsize::new(0);
                let r_slots = sync::Mutex::new(p_init);
                tasks::parallel_for(rw, |_wi| {
                    run_render_worker(
                        results, count, fl_v, path, opts, e, color, shape, &r_next, &r_slots,
                        &out_m, has_out,
                    )
                });
                let _ = r_next.into_inner();
                for v in r_slots.into_inner().into_iter().flatten() {
                    seq_p.push(v);
                }
                seq_p
            };
            *out_pool = out_m.into_inner();
            for rp in parts {
                if rp.errno_code != 0 {
                    return Err(os::Errno {
                        code: rp.errno_code,
                    });
                }
                wave_hits += rp.matched_lines;
                wave_matches += rp.matches;
                if opts.json || opts.stats {
                    st.bytes_printed += stats_visible_len(&rp.out[..], color && !opts.json);
                }
                emit_buf_to_sink(sink, &rp.out[..], sink_mode)?;
                out_pool.give(rp.out);
            }
        } else {
            wave_hits = 0;
            wave_matches = 0;
            let spans = needs_spans(opts, color);
            let mut reuse_out = out_pool.take();
            for k in 0..count {
                if results[k].matched_lines == 0 {
                    continue;
                }
                let sl = &results[k].buf[results[k].local_start..results[k].local_end];
                if !matches!(sink_mode, SinkMode::Buffer) && (opts.json || opts.vimgrep) {
                    let found = scan_block(sl, opts, e, None, spans)?;
                    let fl = found.lines.len();
                    if fl > 0 {
                        wave_hits += fl;
                        if spans {
                            wave_matches +=
                                submatch_total_for(&found, suppress_zero_span_floor(opts));
                        }
                        let emitted = render_scan_block_live(
                            sink,
                            path,
                            sl,
                            &found,
                            first_lines[k],
                            results[k].real_start,
                            opts,
                            e,
                            color,
                            sink_mode,
                        )?;
                        if opts.json || opts.stats {
                            st.bytes_printed += emitted;
                        }
                    }
                    continue;
                }
                let rp = render_one_pread_buf(
                    sl,
                    first_lines[k],
                    results[k].real_start,
                    path,
                    opts,
                    e,
                    color,
                    shape,
                    reuse_out,
                );
                if rp.errno_code != 0 {
                    return Err(os::Errno {
                        code: rp.errno_code,
                    });
                }
                wave_hits += rp.matched_lines;
                wave_matches += rp.matches;
                if opts.json || opts.stats {
                    st.bytes_printed += stats_visible_len(&rp.out[..], color && !opts.json);
                }
                emit_buf_to_sink(sink, &rp.out[..], sink_mode)?;
                reuse_out = keep_recycled_buf(rp.out);
            }
            out_pool.give(reuse_out);
        }
    }
    Ok((wave_hits, wave_matches, cur_line))
}

pub fn check_limit_one_hit(
    results: &[PreadRes],
    count: usize,
    count_only: bool,
    end_off: usize,
    st: &mut StreamState,
) -> bool {
    for k in 0..count {
        if results[k].matched_lines > 0 {
            st.matched_lines += 1;
            st.matches += results[k].matches;
            st.remaining = Some(0);
            if !count_only {
                st.stopped = Some(results[k].real_start + results[k].first_full_end);
            }
            st.base = end_off;
            st.done = true;
            return true;
        }
    }
    false
}

/// Whether the up to `len` bytes of `raw_fd` from `off` (short of `size`) hold a NUL, read into `buf`.
pub fn has_nul_at(
    raw_fd: i32,
    off: usize,
    len: usize,
    size: usize,
    buf: &mut Vec<u8>,
) -> Result<bool, os::Errno> {
    if off >= size {
        return Ok(false);
    }
    let n: usize = if size - off < len { size - off } else { len };
    buf.clear();
    if buf.capacity() < n {
        reserve(buf, n);
    }
    let _got = os::read_at(buf, raw_fd, off, n)?;
    let hit = find_nul_range(&buf[..], 0, buf.len()) < buf.len();
    buf.clear();
    Ok(hit)
}

pub const COUNT_RANGE_FALLBACK: i32 = -1;

pub fn run_count_range(
    raw_fd: i32,
    start: usize,
    end: usize,
    opts: &Options,
    engine: &Engine,
) -> (usize, i32) {
    if start >= end {
        return (0, 0);
    }
    let cap: usize = if end - start < PAR_WINDOW {
        end - start
    } else {
        PAR_WINDOW
    };
    let mut buf = Vec::with_capacity(cap);
    let mut pos = start;
    let mut total: usize = 0;
    while pos < end {
        let want: usize = if end - pos < cap { end - pos } else { cap };
        buf.clear();
        let got = match os::read_at(&mut buf, raw_fd, pos, want) {
            Ok(v) => v,
            Err(os::Errno { code }) => {
                return (0, code);
            }
        };
        if got == 0 {
            return (0, COUNT_RANGE_FALLBACK);
        }
        let v = &buf[..];
        let use_len: usize = if pos + got < end {
            last_line_end(v, 0)
        } else {
            got
        };
        if use_len == 0 {
            return (0, COUNT_RANGE_FALLBACK);
        }
        let n_res = match (|| -> Result<Result<usize, i32>, os::Errno> {
            Ok(Ok(count_block(&v[..use_len], opts, engine, None)?))
        })() {
            Ok(v) => v,
            Err(os::Errno { code }) => Err(code),
        };
        match &n_res {
            Ok(c) => {
                total += *c;
            }
            Err(code) => {
                return (0, *code);
            }
        }
        pos += use_len;
    }
    (total, 0)
}

/// Merges parallel range outcomes so real errors (e.g. `ERR_PCRE_MATCH_LIMIT`, I/O errors) take
/// precedence over `COUNT_RANGE_FALLBACK`, while keeping the earliest real error in range order.
pub fn merge_count_err(cur: i32, next: i32) -> i32 {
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
pub fn try_par_pread_count_fast(
    raw_fd: i32,
    size: usize,
    workers: usize,
    opts: &Options,
    engine: &Engine,
) -> Result<Option<usize>, os::Errno> {
    if workers <= 1 || size < PAR_HUGE_MIN {
        return Ok(None);
    }
    let w: usize = if workers > PAR_MAX_WORKERS {
        PAR_MAX_WORKERS
    } else {
        workers
    };
    let mut ranges = Vec::with_capacity(w);
    let mut peek = Vec::with_capacity(PREAD_PEEK);
    let mut cur: usize = 0;
    let step = size / w;
    for k in 1..w {
        let target = k * step;
        if target <= cur || target >= size {
            continue;
        }
        let ask: usize = if size - target < PREAD_PEEK {
            size - target
        } else {
            PREAD_PEEK
        };
        peek.clear();
        let got = match os::read_at(&mut peek, raw_fd, target, ask) {
            Ok(v) => v,
            Err(os::Errno { .. }) => {
                return Ok(None);
            }
        };
        let nl = find_byte(&peek[..], 0, got, NL);
        if nl >= got {
            return Ok(None);
        }
        let cut = target + nl + 1;
        ranges.push(SliceRange {
            start: cur,
            end: cut,
        });
        cur = cut;
    }
    if cur < size {
        ranges.push(SliceRange {
            start: cur,
            end: size,
        });
    }
    if ranges.is_empty() {
        return Ok(Some(0));
    }
    let r_view = &ranges[..];
    let pairs = tasks::run_workers(ranges.len(), |wi: usize| {
        let r = r_view[wi];
        run_count_range(raw_fd, r.start, r.end, opts, engine)
    });
    let mut total: usize = 0;
    let mut err: i32 = 0;
    for pair in &pairs {
        total += pair.0;
        err = merge_count_err(err, pair.1);
    }
    if err == COUNT_RANGE_FALLBACK {
        return Ok(None);
    }
    if err != 0 {
        return Err(os::Errno { code: err });
    }
    Ok(Some(total))
}

/// Parallel worker `Bytes.read_at` (`pread`) over disjoint 256 KiB line-aligned windows for single
/// large files `>= PAR_HUGE_MIN` (`2 MiB`), resuming serial 64 KiB streaming on any NUL byte.
pub fn par_pread_file(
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
    carry.clear();
    let color = paint.fmt.color;
    let limit_one = !opts.stats
        && !opts.json
        && (opts.quiet
            || matches!(opts.mode, Mode::List)
            || matches!(opts.mode, Mode::FilesWithoutMatch));
    let count_only = is_count_only(opts);
    let is_context = matches!(shape, Shape::Context);
    let render_lines =
        !matches!(shape, Shape::Quiet) && (matches!(opts.mode, Mode::Lines) || opts.json);
    let direct_human_no_ln =
        !is_context && render_lines && is_direct_human(opts, color, shape) && !opts.line_number;
    let spans = needs_spans(opts, color);
    let live_stream = !matches!(sink_mode, SinkMode::Buffer) && (opts.json || opts.vimgrep);
    let need_lines = render_lines && (opts.line_number || opts.json);
    let render_in_worker =
        !is_context && render_lines && !direct_human_no_ln && !need_lines && !live_stream;
    let pre_rendered = direct_human_no_ln || render_in_worker;
    let keep_scan = is_context || (render_lines && !pre_rendered);
    let adaptive_non_linux = !os::linux() && opts.threads == 0 && !single_file_is_heavy(opts, e);
    // A named file ripgrep reads through its 64 KiB buffer prints a wave only once the next 64 KiB
    // is NUL-free, so a later NUL's buffer never starts inside printed text (`finish_late_nul`).
    let hold = late_nul_hold(opts, origin, shape);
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
        start_ns: if opts.json || opts.stats {
            perf::now_ns()
        } else {
            0
        },
        last_match_end: 0,
        keep_summary_after: false,
    };
    let mut cur_w: usize = if workers > PAR_MAX_WORKERS {
        PAR_MAX_WORKERS
    } else {
        workers
    };
    let mut win_size: usize = if is_context {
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
    let mut wins_per_w: usize = if is_context {
        4
    } else if render_lines {
        1
    } else {
        32
    };
    let mut wave_off: usize = 0;
    let skip_nul = opts.text || !matches!(huge_nul_skip(opts, origin, e), NulSkip::Scan);
    if count_only
        && !need_lines
        && !is_context
        && !limit_one
        && skip_nul
        && !opts.invert
        && !opts.json
        && !opts.stats
        && hold == 0
        && let Some(ml) = try_par_pread_count_fast(raw_fd, size, cur_w, opts, e)?
    {
        st.matched_lines = ml;
        st.base = size;
        return finish_stream_ok(path, opts, e, st, size, sink, ctx, paint, shape, sink_mode);
    }
    let mut in_pool = PreadBufPool::new();
    let mut out_pool = PreadBufPool::new();
    let mut jobs: Vec<PreadJob> = Vec::new();
    let mut first_lines: Vec<usize> = Vec::new();
    while wave_off < size && !st.done {
        let wave_cap = cur_w * wins_per_w * win_size;
        let rem = size - wave_off;
        let wave_span: usize = if rem < wave_cap { rem } else { wave_cap };
        let n_by_win = wave_span.div_ceil(win_size);
        let n_jobs: usize = if n_by_win < cur_w {
            let ms: usize = if win_size < PAR_WINDOW {
                win_size
            } else {
                PAR_WINDOW
            };
            let bm = wave_span.div_ceil(ms);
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
            let ns = wave_off + (wave_span * k) / n_jobs;
            let ne: usize = if k + 1 == n_jobs {
                wave_off + wave_span
            } else {
                wave_off + (wave_span * (k + 1)) / n_jobs
            };
            jobs.push(PreadJob {
                raw_fd,
                file_size: size,
                nom_start: ns,
                nom_end: ne,
                is_first_in_wave: k == 0,
                skip_nul,
                direct_human_no_ln,
                render_in_worker,
                is_context,
                count_only,
                need_lines,
                keep_scan,
                spans,
                limit_one,
                color,
            });
        }
        let wt0: usize = if adaptive_non_linux && cur_w > 1 {
            perf::now_ns()
        } else {
            0
        };
        let results = run_pread_wave(&jobs[..], cur_w, path, opts, e, &mut in_pool, &mut out_pool);
        let mut first_nul_k = results.len();
        for k in 0..results.len() {
            if results[k].errno_code != 0 {
                return Err(os::Errno {
                    code: results[k].errno_code,
                }
                .into());
            }
            if results[k].saw_nul {
                first_nul_k = k;
                break;
            }
        }
        let mut next_off = wave_off + wave_span;
        for k in 0..results.len() {
            if results[k].real_end > next_off {
                next_off = results[k].real_end;
            }
        }
        let nul_ahead = hold > 0
            && first_nul_k == results.len()
            && has_nul_at(raw_fd, next_off, hold, size, carry)?;
        if first_nul_k < results.len() || nul_ahead {
            // A held-back file resumes at the wave's start: the serial stream holds back too.
            let mut commit_n: usize = 0;
            if first_nul_k >= 2 && hold == 0 {
                let floor_64k = (results[first_nul_k - 1].real_end / READ_BLOCK) * READ_BLOCK;
                let mut m = first_nul_k - 1;
                while m > 0 {
                    if results[m - 1].real_end <= floor_64k {
                        commit_n = m;
                        break;
                    }
                    m -= 1;
                }
            }
            let mut resume_off = wave_off;
            if commit_n > 0 {
                if limit_one
                    && check_limit_one_hit(
                        &results[..],
                        commit_n,
                        count_only,
                        results[commit_n - 1].real_end,
                        &mut st,
                    )
                {
                    return finish_stream_ok(
                        path, opts, e, st, size, sink, ctx, paint, shape, sink_mode,
                    );
                }
                if !limit_one {
                    let (ch, cm, cl) = if is_context {
                        emit_pread_context_prefix(
                            &results[..],
                            commit_n,
                            raw_fd,
                            opts,
                            e,
                            paint,
                            &mut st,
                            carry,
                            sink,
                            ctx,
                            sink_mode,
                        )?
                    } else {
                        emit_pread_prefix(
                            &results[..],
                            commit_n,
                            cur_w,
                            path,
                            opts,
                            e,
                            color,
                            shape,
                            render_lines,
                            pre_rendered,
                            &mut st,
                            sink,
                            ctx,
                            sink_mode,
                            &mut out_pool,
                            &mut first_lines,
                        )?
                    };
                    st.matched_lines += ch;
                    st.matches += cm;
                    st.line_no = cl;
                }
                resume_off = results[commit_n - 1].real_end;
            }
            let _ = fd.lseek(resume_off as i64, os::SEEK_SET)?;
            st.base = resume_off;
            carry.clear();
            let rem_blk = resume_off % READ_BLOCK;
            if rem_blk != 0 {
                let align_len = READ_BLOCK - rem_blk;
                let got_a = read_append(fd, carry, align_len, align_len)?;
                if !opts.text && find_nul_range(&carry[..], 0, got_a) < got_a {
                    carry.clear();
                    let _ = fd.lseek(resume_off as i64, os::SEEK_SET)?;
                }
            }
            in_pool.clear();
            out_pool.clear();
            return huge_search_serial_from(
                path, opts, e, st, carry, sink, ctx, paint, shape, fd, size, origin, READ_BLOCK,
                sink_mode,
            );
        }
        if limit_one {
            let _ = check_limit_one_hit(&results[..], results.len(), count_only, next_off, &mut st);
            recycle_pread_results(results, pre_rendered, &mut in_pool, &mut out_pool);
            wave_off = next_off;
            st.base = wave_off;
            continue;
        }
        let (wave_hits, wave_matches, cur_line) = if is_context {
            emit_pread_context_prefix(
                &results[..],
                results.len(),
                raw_fd,
                opts,
                e,
                paint,
                &mut st,
                carry,
                sink,
                ctx,
                sink_mode,
            )?
        } else {
            emit_pread_prefix(
                &results[..],
                results.len(),
                cur_w,
                path,
                opts,
                e,
                color,
                shape,
                render_lines,
                pre_rendered,
                &mut st,
                sink,
                ctx,
                sink_mode,
                &mut out_pool,
                &mut first_lines,
            )?
        };
        recycle_pread_results(results, pre_rendered, &mut in_pool, &mut out_pool);
        st.matched_lines += wave_hits;
        st.matches += wave_matches;
        st.line_no = cur_line;
        wave_off = next_off;
        st.base = wave_off;
        if wt0 != 0 && wave_hits < 128 && wave_span >= 524_288 {
            let dt_ns = perf::now_ns() - wt0;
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
