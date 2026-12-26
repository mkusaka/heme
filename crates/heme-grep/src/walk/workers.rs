//! Shared parallel sizing, host-load backoff, and work-stealing wave fan-out over `std.tasks.run_workers`.
use crate::*;

/// Maximum worker count returned by `par_threads` for explicit `-j N`.
pub const PAR_MAX_WORKERS: usize = 32;

/// Automatic (`-j 0`) worker cap: 16 saturates NVMe queue depth and 16+ core CPUs.
pub const PAR_AUTO_MAX_WORKERS: usize = 16;

/// Maximum workers for auto (`-j 0`) or memory-bandwidth-bound single-file scans.
pub const PAR_SINGLE_AUTO_MAX: usize = 4;

/// Minimum single-file size for auto (`-j 0`) parallelization on compute-heavy regex / JSON / `-o`.
pub const PAR_SINGLE_AUTO_MIN_HEAVY: usize = 4_194_304;

/// Minimum single-file size for auto (`-j 0`) parallelization on fast literal / alternation scans.
pub const PAR_SINGLE_AUTO_MIN_FAST: usize = 8_388_608;

/// Consecutive files grouped into one work-stealing mini-batch for locality and low lock traffic.
/// Larger batches cut the number of per-batch name/span allocations (a kernel tree holds thousands
/// queued at once, each its own `Bytes` + `Vec`); the unsorted walker donates half of its local
/// stack when other workers idle, so 64 keeps `--sort none` load-balanced without smaller batches.
pub const PAR_BATCH_FILES: usize = 64;

/// Mini-batch size for the `--sort path` DFS reorder frontier, which must finish a whole batch before
/// the frontier may advance: 16 keeps the earliest unfinished directory's latency low (a 2122-file
/// repo walks measurably faster than with 64-file batches) while still amortizing task dispatch.
pub const SORT_BATCH_FILES: usize = 16;

/// Files one work item searches under `-z`. A plain batch amortizes task dispatch over 64 (or 16
/// sorted) fast searches, but a compressed file pays a whole decode inside that one search: with
/// 40 archives in one directory, a 64-file batch is ONE work item, so the pool starts ONE worker
/// and `-j 8` measures the same wall time as `-j 1`. Two archives per item keep the queue a
/// handful of nodes per directory while giving any realistic worker count several items from a
/// flat compressed tree.
pub const PAR_ZIP_BATCH_FILES: usize = 2;

/// Single files at or above this byte size (2 MiB) fan out across parallel `pread` workers (explicit `-j > 1`).
pub const PAR_HUGE_MIN: usize = 2_097_152;

/// Disjoint per-worker `pread` window size (256 KiB) keeping RSS flat and stealing fine-grained.
pub const PAR_WINDOW: usize = 262_144;

/// Soft admission gate (192 KiB): above this only frontier / under-frontier tasks admit.
pub const REORDER_SOFT_CAP: usize = 196_608;

/// Hard reorder ceiling (384 KiB): above this only the exact frontier unit admits.
pub const REORDER_HARD_CAP: usize = 393_216;

/// Coalesced stdout write threshold (32 KiB) flushed outside locks.
pub const FLUSH_COALESCE_BYTES: usize = 32_768;

/// Sub-batch output split ceiling (32 KiB) so dense matches never buffer unboundedly.
pub const SUB_BATCH_MAX: usize = 32_768;

/// Per-worker speculative output reservation (16 KiB) against `soft_cap`.
pub const IN_FLIGHT_RESERVE_MAX: usize = 16_384;

/// Minimum matched lines in an in-memory window before rendering in a second parallel wave.
pub const PAR_RENDER_MIN_LINES: usize = 1024;

/// Minimum total regular-file bytes in a flat root directory before fanning out per file.
pub const FLAT_PAR_MIN_TOTAL: usize = 1_048_576;

/// Minimum non-largest regular-file bytes in a flat root directory so one huge file plus tiny
/// siblings stays serial instead of spawning idle workers.
pub const FLAT_PAR_MIN_REST: usize = 262_144;

/// Maximum entries probed when checking whether a flat root directory holds large files.
pub const FLAT_PAR_MAX_FILES: usize = 64;

/// Minimum largest-file size (16 MiB) in a flat directory before splitting files into stripes.
pub const FLAT_STRIPE_MIN: usize = 16_777_216;

/// Target byte span (8 MiB) per line-aligned intra-file stripe in a flat parallel directory.
pub const FLAT_STRIPE_BYTES: usize = 8_388_608;

/// Maximum bytes scanned past a stripe cut target while searching for a newline boundary.
pub const FLAT_STRIPE_PEEK_MAX: usize = 4_194_304;

/// Maximum single-line buffer size (4 MiB) inside a flat-stripe worker before file fallback.
pub const FLAT_STRIPE_LINE_MAX: usize = 4_194_304;

/// Maximum total stripes planned for one flat directory (falls back to normal walk above this).
pub const FLAT_MAX_STRIPES: usize = 512;

/// Per-stripe buffered output cap (1 MiB) in human mode before falling back to serial streaming.
pub const FLAT_STRIPE_OUT_CAP: usize = 1_048_576;

/// Aggregate mapped-byte cap (256 MiB) held concurrently across files in `try_search_flat_striped`.
pub const FLAT_MMAP_TOTAL_MAX: usize = 268_435_456;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FlatStripeMode {
    Count,
    Human,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FlatStripe {
    pub file_idx: usize,
    pub start: usize,
    pub end: usize,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FlatStripeOut {
    pub count: usize,
    pub err: i32,
    pub out: Vec<u8>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FlatStripeDone {
    pub idx: usize,
    pub res: FlatStripeOut,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FlatStripeCfg {
    pub workers: usize,
    pub color: bool,
    pub sink_mode: SinkMode,
    pub caps: ReorderCaps,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SizedSpan {
    pub size: usize,
    pub idx: usize,
}

/// Files one work item should search for this run: `plain` (`PAR_BATCH_FILES` unsorted or
/// `SORT_BATCH_FILES` sorted) normally, and `PAR_ZIP_BATCH_FILES` under `-z` so decompressing
/// one directory fans out across the pool instead of riding a single worker.
pub fn walk_batch_files(opts: &Options, plain: usize) -> usize {
    if opts.search_zip {
        PAR_ZIP_BATCH_FILES
    } else {
        plain
    }
}

pub fn flat_entry_size(dir: &os::DirFd, names: &[u8], sp: walker::RawDirItem, flags: i32) -> usize {
    if sp.meta.present {
        return if (sp.meta.mode & 0xF000) == 0x8000 {
            sp.meta.size as usize
        } else {
            0
        };
    }
    if matches!(sp.kind, sys::FileKind::Dir) {
        return 0;
    }
    if flags != 0 && matches!(sp.kind, sys::FileKind::Symlink) {
        return 0;
    }
    let mut st = sys::zero_stat();
    let ok = (|| -> Result<bool, os::Errno> {
        dir.fstatat_in(names, sp.off as usize, sp.len as usize, &mut st, flags)?;
        Ok(true)
    })()
    .unwrap_or(false);
    if !ok || (sys::stat_mode(st) & 0xF000) != 0x8000 {
        return 0;
    }
    let sz = sys::stat_size(st);
    if sz > 0 { sz as usize } else { 0 }
}

/// Returns `true` when a flat directory with `2..=FLAT_PAR_MAX_FILES` entries holds enough bytes
/// across at least two files to amortize per-file parallel dispatch.
pub fn flat_dir_wants_par(
    dir: &os::DirFd,
    names: &[u8],
    spans: &[walker::RawDirItem],
    opts: &Options,
) -> bool {
    let n = spans.len();
    if n <= 1 || n > FLAT_PAR_MAX_FILES || matches!(opts.mode, Mode::Files) {
        return false;
    }
    let flags: i32 = if opts.follow {
        0
    } else {
        os::AT_SYMLINK_NOFOLLOW
    };
    let mut total: usize = 0;
    let mut max_sz: usize = 0;
    for i in 0..n {
        let sz = flat_entry_size(dir, names, spans[i], flags);
        if let Some(lim) = opts.max_filesize
            && sz > lim
        {
            continue;
        }
        // Cap after max_filesize so n <= 64 entries cannot overflow total even for [2, i64::MAX, i64::MAX];
        // exact because FLAT_PAR_MIN_REST <= FLAT_PAR_MIN_TOTAL.
        let capped: usize = if sz > FLAT_PAR_MIN_TOTAL {
            FLAT_PAR_MIN_TOTAL
        } else {
            sz
        };
        if capped > max_sz {
            max_sz = capped;
        }
        total += capped;
        if total >= FLAT_PAR_MIN_TOTAL && total - max_sz >= FLAT_PAR_MIN_REST {
            return true;
        }
    }
    false
}

/// Returns `spans` ordered largest regular file first (LPT) so workers start stragglers immediately.
pub fn sort_spans_desc_by_size(
    dir: &os::DirFd,
    names: &[u8],
    spans: &[walker::RawDirItem],
    opts: &Options,
) -> Vec<walker::RawDirItem> {
    let n = spans.len();
    let flags: i32 = if opts.follow {
        0
    } else {
        os::AT_SYMLINK_NOFOLLOW
    };
    let mut tagged = Vec::with_capacity(n);
    for i in 0..n {
        let sp = spans[i];
        tagged.push(SizedSpan {
            size: flat_entry_size(dir, names, sp, flags),
            idx: i,
        });
    }
    tagged.sort_by(|a, b| {
        if a.size > b.size {
            Ordering::Less
        } else if a.size < b.size {
            Ordering::Greater
        } else {
            Ordering::Equal
        }
    });
    let mut out = Vec::with_capacity(n);
    for i in 0..n {
        out.push(spans[tagged[i].idx]);
    }
    out
}

/// Reads `(load1_int, nr_running)` from Linux `/proc/loadavg`, where `nr_running` is the
/// instantaneous runnable task count across all CPUs (including this calling thread), or `(0, 0)`.
pub fn linux_load_and_running() -> (usize, usize) {
    if !os::linux() {
        return (0, 0);
    }
    let fd = match os::open("/proc/loadavg", os::O_RDONLY, 0) {
        Ok(v) => v,
        Err(os::Errno { .. }) => {
            return (0, 0);
        }
    };

    let mut buf = Vec::with_capacity(96);
    let got = os::read_from_fd(&mut buf, &fd, 96).unwrap_or_default();
    if got == 0 {
        return (0, 0);
    }
    let v = &buf[..];
    let mut i: usize = 0;
    let mut load1: usize = 0;
    while i < v.len() && v[i] >= b'0' && v[i] <= b'9' {
        load1 = load1 * 10 + (v[i] - b'0') as usize;
        i += 1;
    }
    let mut spaces: usize = 0;
    while i < v.len() && spaces < 3 {
        if v[i] == b' ' {
            spaces += 1;
            while i < v.len() && v[i] == b' ' {
                i += 1;
            }
        } else {
            i += 1;
        }
    }
    if spaces < 3 {
        return (load1, 0);
    }
    let mut running: usize = 0;
    while i < v.len() && v[i] >= b'0' && v[i] <= b'9' {
        running = running * 10 + (v[i] - b'0') as usize;
        i += 1;
    }
    (load1, running)
}

/// Returns `true` on Linux when `/proc/loadavg` shows a currently saturated CPU runqueue
/// (`nr_running > cpus`, falling back to `load1 >= cpus` only if `nr_running` is unavailable).
pub fn host_is_overloaded(cpus: usize) -> bool {
    if !os::linux() || cpus == 0 {
        return false;
    }
    let (load1, running) = linux_load_and_running();
    if running > 0 {
        return running > cpus;
    }
    load1 >= cpus
}

/// Whether single-file matching is CPU-bound (general regex, `--json`, `-o`, `-r`, or Unicode `-i`).
pub fn single_file_is_heavy(opts: &Options, e: &Engine) -> bool {
    if opts.json || opts.only_matching || opts.replace.is_some() {
        return true;
    }
    match e {
        Engine::Regex { lit_anchor, .. } => lit_anchor.is_none(),
        Engine::Pcre { .. } => !opts.multiline,
        _ => engine_wants_par(opts, e),
    }
}

/// Selects the worker count for a single regular file of `size` bytes.
pub fn single_file_workers(opts: &Options, workers: usize, size: usize, e: &Engine) -> usize {
    if workers <= 1 || size < PAR_HUGE_MIN {
        return 1;
    }
    let heavy = single_file_is_heavy(opts, e);
    let mac_count = os::target_os() == 1
        && matches!(opts.mode, Mode::Count)
        && !opts.only_matching
        && !opts.invert;
    let auto_cap: usize = if mac_count && size >= 8_388_608 {
        8
    } else {
        PAR_SINGLE_AUTO_MAX
    };
    if opts.threads == 0 {
        let min_sz: usize = if mac_count {
            PAR_HUGE_MIN
        } else if heavy {
            PAR_SINGLE_AUTO_MIN_HEAVY
        } else {
            PAR_SINGLE_AUTO_MIN_FAST
        };
        if size < min_sz {
            return 1;
        }
        if host_is_overloaded(os::cpu_count()) {
            return if heavy && size >= 16_777_216 { 2 } else { 1 };
        }
        return if workers > auto_cap {
            auto_cap
        } else {
            workers
        };
    }
    let cap: usize =
        if heavy || (mac_count && size >= 8_388_608) || (os::linux() && size >= 16_777_216) {
            8
        } else {
            PAR_SINGLE_AUTO_MAX
        };
    if workers > cap { cap } else { workers }
}

/// Returns the stripe mode if a flat directory with `n_files` entries is eligible for intra-file
/// striping across `workers` threads, or `None` otherwise.
pub fn flat_stripe_mode(
    opts: &Options,
    color: bool,
    shape: Shape,
    workers: usize,
    n_files: usize,
) -> Option<FlatStripeMode> {
    if workers < 2 || !(2..=FLAT_PAR_MAX_FILES).contains(&n_files) {
        return None;
    }
    if opts.search_zip
        || opts.multiline
        || opts.null_data
        || opts.passthru
        || opts.json
        || opts.stats
        || opts.follow
        || opts.one_file_system
        || opts.invert
        || opts.only_matching
        || opts.quiet
        || opts.limit.is_some()
        || opts.fragments.is_some()
    {
        return None;
    }
    if !(matches!(opts.encoding, Encoding::Auto) || matches!(opts.encoding, Encoding::None)) {
        return None;
    }
    if !(matches!(opts.sort_mode, SortMode::None) || matches!(opts.sort_mode, SortMode::Path)) {
        return None;
    }
    if matches!(opts.mode, Mode::Count) && matches!(shape, Shape::Plain) {
        return Some(FlatStripeMode::Count);
    }
    if is_direct_human(opts, color, shape) && !opts.line_number {
        return Some(FlatStripeMode::Human);
    }
    None
}

/// Releases `reserved` bytes back to `used_bytes` and returns a fallback result carrying an empty buffer.
pub fn flat_stripe_fail(used_bytes: &AtomicUsize, reserved: usize, err: i32) -> FlatStripeOut {
    if reserved > 0 {
        let _ = used_bytes.fetch_sub(reserved, sync::Ordering::Release);
    }
    FlatStripeOut {
        count: 0,
        err,
        out: Vec::new(),
    }
}

/// Atomically reserves `delta` bytes against `agg_cap` and raises `peak_bytes` to match.
pub fn flat_stripe_reserve(
    used_bytes: &AtomicUsize,
    peak_bytes: &AtomicUsize,
    agg_cap: usize,
    delta: usize,
) -> bool {
    if delta == 0 {
        return true;
    }
    let next_val: usize;
    let mut cur = used_bytes.load(sync::Ordering::Acquire);
    loop {
        if delta > agg_cap || cur > agg_cap - delta {
            return false;
        }
        let want = cur + delta;
        let (prev, ok) = sync::cas(
            used_bytes,
            cur,
            want,
            sync::Ordering::AcqRel,
            sync::Ordering::Acquire,
        );
        if ok {
            next_val = want;
            break;
        }
        cur = prev;
    }
    let mut pk = peak_bytes.load(sync::Ordering::Relaxed);
    while next_val > pk {
        let (prev_pk, ok_pk) = sync::cas(
            peak_bytes,
            pk,
            next_val,
            sync::Ordering::AcqRel,
            sync::Ordering::Relaxed,
        );
        if ok_pk {
            break;
        }
        pk = prev_pk;
    }
    true
}

/// Returns the remaining human-mode byte headroom under both `stripe_cap` and `agg_cap`.
pub fn flat_stripe_human_rem(
    out_len: usize,
    stripe_cap: usize,
    agg_cap: usize,
    used_bytes: &AtomicUsize,
) -> usize {
    if out_len >= stripe_cap {
        return 0;
    }
    let cur_used = used_bytes.load(sync::Ordering::Acquire);
    if cur_used >= agg_cap {
        return 0;
    }
    let s_rem = stripe_cap - out_len;
    let a_rem = agg_cap - cur_used;
    if s_rem < a_rem { s_rem } else { a_rem }
}

/// Formats matching lines of one line-aligned slice `sub` into `out_buf` and reserves its exact byte
/// growth against `stripe_cap` and `used_bytes`.
pub fn emit_flat_stripe_sub(
    sub: &[u8],
    opts: &Options,
    engine: &Engine,
    stripe_cap: usize,
    agg_cap: usize,
    used_bytes: &AtomicUsize,
    peak_bytes: &AtomicUsize,
    path_buf: &mut Vec<u8>,
    out_buf: &mut Vec<u8>,
    reserved: &mut usize,
) -> Result<usize, i32> {
    let before = out_buf.len();
    let hr = match (|| -> Result<Result<HumanHit, i32>, os::Errno> {
        Ok(Ok(scan_human_block_reuse(
            sub, path_buf, 1, opts, engine, None, out_buf,
        )?))
    })() {
        Ok(v) => v,
        Err(os::Errno { .. }) => Err(COUNT_RANGE_FALLBACK),
    };
    let hh = match &hr {
        Ok(h) => *h,
        Err(c) => {
            return Err(*c);
        }
    };
    let after = out_buf.len();
    let delta: usize = after.saturating_sub(before);
    if after > stripe_cap
        || delta > usize::MAX - *reserved
        || !flat_stripe_reserve(used_bytes, peak_bytes, agg_cap, delta)
    {
        return Err(COUNT_RANGE_FALLBACK);
    }
    *reserved += delta;
    Ok(hh.matched_lines)
}

/// Scans one line-aligned chunk `seg` in human mode while bounding both single-call formatting
/// expansion and aggregate concurrent buffered output (`used_bytes <= agg_cap`).
pub fn scan_flat_stripe_human(
    seg: &[u8],
    opts: &Options,
    engine: &Engine,
    stripe_cap: usize,
    agg_cap: usize,
    line_prefix: usize,
    used_bytes: &AtomicUsize,
    peak_bytes: &AtomicUsize,
    path_buf: &mut Vec<u8>,
    out_buf: &mut Vec<u8>,
    reserved: &mut usize,
) -> Result<usize, i32> {
    let n = seg.len();
    if n == 0 {
        return Ok(0);
    }
    if opts.invert || opts.crlf || opts.limit.is_some() || opts.line_number {
        return Err(COUNT_RANGE_FALLBACK);
    }
    if stripe_cap == 0 || agg_cap == 0 || line_prefix >= stripe_cap {
        return Err(COUNT_RANGE_FALLBACK);
    }
    let per_line = line_prefix + 1;
    let rem_cap = flat_stripe_human_rem(out_buf.len(), stripe_cap, agg_cap, used_bytes);
    if rem_cap == 0 {
        return Err(COUNT_RANGE_FALLBACK);
    }
    if n <= (rem_cap - 1) / per_line {
        return emit_flat_stripe_sub(
            seg, opts, engine, stripe_cap, agg_cap, used_bytes, peak_bytes, path_buf, out_buf,
            reserved,
        );
    }
    let cr = match (|| -> Result<Result<usize, i32>, os::Errno> {
        Ok(Ok(count_block(seg, opts, engine, None)?))
    })() {
        Ok(v) => v,
        Err(os::Errno { .. }) => Err(COUNT_RANGE_FALLBACK),
    };
    let mc: usize = match &cr {
        Ok(c) => *c,
        Err(c) => {
            return Err(*c);
        }
    };
    if mc == 0 {
        return Ok(0);
    }
    if mc > rem_cap / per_line {
        return Err(COUNT_RANGE_FALLBACK);
    }
    let prefix_total = mc * line_prefix;
    if n < rem_cap - prefix_total {
        return emit_flat_stripe_sub(
            seg, opts, engine, stripe_cap, agg_cap, used_bytes, peak_bytes, path_buf, out_buf,
            reserved,
        );
    }
    let mut sub_pos: usize = 0;
    let mut rem_mc = mc;
    let mut hits: usize = 0;
    while sub_pos < n && rem_mc > 0 {
        let rem_sub = flat_stripe_human_rem(out_buf.len(), stripe_cap, agg_cap, used_bytes);
        if rem_sub < per_line || rem_mc > rem_sub / per_line {
            return Err(COUNT_RANGE_FALLBACK);
        }
        let rem_prefix = rem_mc * line_prefix;
        let slack = rem_sub - rem_prefix;
        let sub_step: usize = slack.saturating_sub(1);
        let nl_pos = find_byte(seg, sub_pos, n, NL);
        let first_end: usize = if nl_pos < n { nl_pos + 1 } else { n };
        let first_len = first_end - sub_pos;
        let mut sub_end = first_end;
        if first_len > sub_step {
            let need_nl: usize = if nl_pos == n { 1 } else { 0 };
            let line_room = rem_sub - line_prefix;
            if first_len > line_room || need_nl > line_room - first_len {
                let lr = match (|| -> Result<Result<usize, i32>, os::Errno> {
                    Ok(Ok(count_block(
                        &seg[sub_pos..first_end],
                        opts,
                        engine,
                        Some(1),
                    )?))
                })() {
                    Ok(v) => v,
                    Err(os::Errno { .. }) => Err(COUNT_RANGE_FALLBACK),
                };
                match &lr {
                    Ok(0) => {
                        sub_pos = first_end;
                        continue;
                    }
                    Ok(_) => {
                        return Err(COUNT_RANGE_FALLBACK);
                    }
                    Err(c) => {
                        return Err(*c);
                    }
                }
            }
        } else if n - sub_pos <= sub_step {
            sub_end = n;
        } else {
            let cut = last_line_end(&seg[..sub_pos + sub_step], sub_pos);
            if cut > sub_pos {
                sub_end = cut;
            }
        }
        match emit_flat_stripe_sub(
            &seg[sub_pos..sub_end],
            opts,
            engine,
            stripe_cap,
            agg_cap,
            used_bytes,
            peak_bytes,
            path_buf,
            out_buf,
            reserved,
        ) {
            Err(c) => {
                return Err(c);
            }
            Ok(got_h) => {
                if got_h > rem_mc {
                    return Err(COUNT_RANGE_FALLBACK);
                }
                hits += got_h;
                rem_mc -= got_h;
            }
        }
        sub_pos = sub_end;
    }
    Ok(hits)
}

pub fn init_flat_stripe_human(
    names: &[u8],
    off: usize,
    len: usize,
    shown_prefix: &[u8],
    used_bytes: &AtomicUsize,
    agg_cap: usize,
    opts: &Options,
    path_buf: &mut Vec<u8>,
) -> Option<(usize, usize)> {
    let stripe_cap: usize = if agg_cap < FLAT_STRIPE_OUT_CAP {
        agg_cap
    } else {
        FLAT_STRIPE_OUT_CAP
    };
    if stripe_cap == 0
        || used_bytes.load(sync::Ordering::Relaxed) >= agg_cap
        || opts.invert
        || opts.crlf
        || opts.limit.is_some()
        || opts.line_number
    {
        return None;
    }
    let mut line_prefix: usize = 0;
    path_buf.clear();
    if opts.with_filename {
        format_shown_dir_into(path_buf, shown_prefix, b"");
        path_buf.extend_from_slice(&names[off..off + len]);
        let fsep_len = field_sep_bytes(opts).len();
        if fsep_len >= stripe_cap || path_buf.len() >= stripe_cap - fsep_len {
            return None;
        }
        line_prefix = path_buf.len() + fsep_len;
    }
    Some((stripe_cap, line_prefix))
}

pub fn scan_flat_stripe_seg(
    seg: &[u8],
    check_nul: bool,
    is_human: bool,
    opts: &Options,
    engine: &Engine,
    stripe_cap: usize,
    agg_cap: usize,
    line_prefix: usize,
    used_bytes: &AtomicUsize,
    peak_bytes: &AtomicUsize,
    path_buf: &mut Vec<u8>,
    out_buf: &mut Vec<u8>,
    reserved: &mut usize,
) -> Result<usize, i32> {
    if check_nul && find_nul_range(seg, 0, seg.len()) < seg.len() {
        return Err(COUNT_RANGE_FALLBACK);
    }
    if is_human {
        return scan_flat_stripe_human(
            seg,
            opts,
            engine,
            stripe_cap,
            agg_cap,
            line_prefix,
            used_bytes,
            peak_bytes,
            path_buf,
            out_buf,
            reserved,
        );
    }
    match (|| -> Result<Result<usize, i32>, os::Errno> {
        Ok(Ok(count_block(seg, opts, engine, None)?))
    })() {
        Ok(v) => v,
        Err(os::Errno { .. }) => Err(COUNT_RANGE_FALLBACK),
    }
}

/// Executes one line-aligned stripe `[st.start, st.end)` using the caller's reusable `buf` and
/// `path_buf`, opening and closing the file descriptor locally so concurrent open FDs stay `<= workers`.
pub fn run_flat_stripe_one(
    dir: &os::DirFd,
    names: &[u8],
    sp: walker::RawDirItem,
    st: FlatStripe,
    used_bytes: &AtomicUsize,
    peak_bytes: &AtomicUsize,
    agg_cap: usize,
    shown_prefix: &[u8],
    mode: FlatStripeMode,
    opts: &Options,
    engine: &Engine,
    buf: &mut Vec<u8>,
    path_buf: &mut Vec<u8>,
) -> FlatStripeOut {
    let off = sp.off as usize;
    let len = sp.len as usize;
    if off > names.len() || len > names.len() - off || st.start > st.end {
        return flat_stripe_fail(used_bytes, 0, COUNT_RANGE_FALLBACK);
    }
    if st.start == st.end {
        return flat_stripe_fail(used_bytes, 0, 0);
    }
    let is_human = matches!(mode, FlatStripeMode::Human);
    let mut stripe_cap: usize = 0;
    let mut line_prefix: usize = 0;
    if is_human {
        let Some((sc, lp)) = init_flat_stripe_human(
            names,
            off,
            len,
            shown_prefix,
            used_bytes,
            agg_cap,
            opts,
            path_buf,
        ) else {
            return flat_stripe_fail(used_bytes, 0, COUNT_RANGE_FALLBACK);
        };
        stripe_cap = sc;
        line_prefix = lp;
    }
    let fd_res = match (|| -> Result<Result<os::Fd, i32>, os::Errno> {
        Ok(Ok(dir.open_file_at_in(names, off, len)?))
    })() {
        Ok(v) => v,
        Err(os::Errno { code }) => Err(code),
    };
    let fd = match fd_res {
        Ok(f) => f,
        Err(_) => {
            return FlatStripeOut {
                count: 0,
                err: COUNT_RANGE_FALLBACK,
                out: Vec::new(),
            };
        }
    };

    let raw_fd = fd.borrow().raw_fd();
    let mut check_bom = st.start == 0 && !matches!(opts.encoding, Encoding::None);
    let check_nul = !opts.text;
    let mut pos = st.start;
    let mut total: usize = 0;
    let mut reserved: usize = 0;
    let mut out_buf = Vec::new();
    while pos < st.end {
        if is_human
            && (out_buf.len() >= stripe_cap || used_bytes.load(sync::Ordering::Relaxed) >= agg_cap)
        {
            return flat_stripe_fail(used_bytes, reserved, COUNT_RANGE_FALLBACK);
        }
        let rem = st.end - pos;
        let want: usize = if rem < CHUNK { rem } else { CHUNK };
        buf.clear();
        let got = match os::read_at(buf, raw_fd, pos, want) {
            Ok(v) => v,
            Err(os::Errno { .. }) => {
                return flat_stripe_fail(used_bytes, reserved, COUNT_RANGE_FALLBACK);
            }
        };
        if got == 0 {
            return flat_stripe_fail(used_bytes, reserved, COUNT_RANGE_FALLBACK);
        }
        if check_bom {
            check_bom = false;
            if !matches!(detect_bom(&buf[..]), BomKind::None) {
                return flat_stripe_fail(used_bytes, reserved, COUNT_RANGE_FALLBACK);
            }
        }
        let mut use_len: usize = if pos + got < st.end {
            last_line_end(&buf[..], 0)
        } else {
            got
        };
        while use_len == 0 && pos + buf.len() < st.end {
            let have = buf.len();
            if have >= FLAT_STRIPE_LINE_MAX {
                break;
            }
            let left_r = rem - have;
            let left_c = FLAT_STRIPE_LINE_MAX - have;
            let mut step: usize = if left_r < left_c { left_r } else { left_c };
            if step > CHUNK {
                step = CHUNK;
            }
            let ext = match os::read_at(buf, raw_fd, pos + have, step) {
                Ok(v) => v,
                Err(os::Errno { .. }) => {
                    return flat_stripe_fail(used_bytes, reserved, COUNT_RANGE_FALLBACK);
                }
            };
            if ext == 0 {
                return flat_stripe_fail(used_bytes, reserved, COUNT_RANGE_FALLBACK);
            }
            let now_len = buf.len();
            if pos + now_len >= st.end {
                use_len = now_len;
            } else {
                let nl = find_byte(&buf[..], have, now_len, NL);
                if nl < now_len {
                    use_len = nl + 1;
                }
            }
        }
        if use_len == 0 {
            return flat_stripe_fail(used_bytes, reserved, COUNT_RANGE_FALLBACK);
        }
        match scan_flat_stripe_seg(
            &buf[..use_len],
            check_nul,
            is_human,
            opts,
            engine,
            stripe_cap,
            agg_cap,
            line_prefix,
            used_bytes,
            peak_bytes,
            path_buf,
            &mut out_buf,
            &mut reserved,
        ) {
            Ok(c) => {
                total += c;
            }
            Err(c) => {
                return flat_stripe_fail(used_bytes, reserved, c);
            }
        }
        pos += use_len;
    }
    FlatStripeOut {
        count: total,
        err: 0,
        out: out_buf,
    }
}

pub fn run_flat_stripe_mapped(
    data: &[u8],
    names: &[u8],
    sp: walker::RawDirItem,
    st: FlatStripe,
    used_bytes: &AtomicUsize,
    peak_bytes: &AtomicUsize,
    agg_cap: usize,
    shown_prefix: &[u8],
    mode: FlatStripeMode,
    opts: &Options,
    engine: &Engine,
    path_buf: &mut Vec<u8>,
) -> FlatStripeOut {
    let off = sp.off as usize;
    let len = sp.len as usize;
    if off > names.len() || len > names.len() - off || st.start > st.end || st.end > data.len() {
        return flat_stripe_fail(used_bytes, 0, COUNT_RANGE_FALLBACK);
    }
    if st.start == st.end {
        return flat_stripe_fail(used_bytes, 0, 0);
    }
    let is_human = matches!(mode, FlatStripeMode::Human);
    let mut stripe_cap: usize = 0;
    let mut line_prefix: usize = 0;
    if is_human {
        let Some((sc, lp)) = init_flat_stripe_human(
            names,
            off,
            len,
            shown_prefix,
            used_bytes,
            agg_cap,
            opts,
            path_buf,
        ) else {
            return flat_stripe_fail(used_bytes, 0, COUNT_RANGE_FALLBACK);
        };
        stripe_cap = sc;
        line_prefix = lp;
    }
    let slice = &data[st.start..st.end];
    let mut pos: usize = 0;
    let mut total: usize = 0;
    let mut reserved: usize = 0;
    let mut out_buf = Vec::new();
    while pos < slice.len() {
        if is_human
            && (out_buf.len() >= stripe_cap || used_bytes.load(sync::Ordering::Relaxed) >= agg_cap)
        {
            return flat_stripe_fail(used_bytes, reserved, COUNT_RANGE_FALLBACK);
        }
        let hi = lines_end(slice, pos, CHUNK);
        if hi <= pos || hi - pos > FLAT_STRIPE_LINE_MAX {
            return flat_stripe_fail(used_bytes, reserved, COUNT_RANGE_FALLBACK);
        }
        match scan_flat_stripe_seg(
            &slice[pos..hi],
            !opts.text,
            is_human,
            opts,
            engine,
            stripe_cap,
            agg_cap,
            line_prefix,
            used_bytes,
            peak_bytes,
            path_buf,
            &mut out_buf,
            &mut reserved,
        ) {
            Ok(c) => {
                total += c;
            }
            Err(c) => {
                return flat_stripe_fail(used_bytes, reserved, c);
            }
        }
        pos = hi;
    }
    FlatStripeOut {
        count: total,
        err: 0,
        out: out_buf,
    }
}

pub fn flat_stripe_worker_maps(
    dir: &os::DirFd,
    names: &[u8],
    kept: &[walker::RawDirItem],
    views: &[&[u8]],
    stripes: &[FlatStripe],
    order: &[usize],
    next: &AtomicUsize,
    used_bytes: &AtomicUsize,
    peak_bytes: &AtomicUsize,
    agg_cap: usize,
    shown_prefix: &[u8],
    mode: FlatStripeMode,
    opts: &Options,
    engine: &Engine,
) -> Vec<FlatStripeDone> {
    let mut buf = if views.is_empty() {
        Vec::with_capacity(CHUNK)
    } else {
        Vec::new()
    };
    let mut path_buf = Vec::with_capacity(if matches!(mode, FlatStripeMode::Human) {
        256
    } else {
        0
    });
    let mut done: Vec<FlatStripeDone> = Vec::new();
    let is_human = matches!(mode, FlatStripeMode::Human);
    let n = order.len();
    loop {
        let slot = next.fetch_add(1, sync::Ordering::Relaxed);
        if slot >= n {
            break;
        }
        let idx = order[slot];
        if idx >= stripes.len() {
            continue;
        }
        let st = stripes[idx];
        if st.file_idx >= kept.len() {
            continue;
        }
        if is_human && (agg_cap == 0 || used_bytes.load(sync::Ordering::Relaxed) >= agg_cap) {
            done.push(FlatStripeDone {
                idx,
                res: flat_stripe_fail(used_bytes, 0, COUNT_RANGE_FALLBACK),
            });
            continue;
        }
        let res = if st.file_idx < views.len() && !views[st.file_idx].is_empty() {
            run_flat_stripe_mapped(
                views[st.file_idx],
                names,
                kept[st.file_idx],
                st,
                used_bytes,
                peak_bytes,
                agg_cap,
                shown_prefix,
                mode,
                opts,
                engine,
                &mut path_buf,
            )
        } else {
            if buf.capacity() < CHUNK {
                buf = Vec::with_capacity(CHUNK);
            }
            run_flat_stripe_one(
                dir,
                names,
                kept[st.file_idx],
                st,
                used_bytes,
                peak_bytes,
                agg_cap,
                shown_prefix,
                mode,
                opts,
                engine,
                &mut buf,
                &mut path_buf,
            )
        };
        done.push(FlatStripeDone { idx, res });
    }
    done
}

pub fn fork_flat_stripes_maps(
    wi: usize,
    dir: &os::DirFd,
    names: &[u8],
    kept: &[walker::RawDirItem],
    views: &[&[u8]],
    stripes: &[FlatStripe],
    order: &[usize],
    next: &AtomicUsize,
    used_bytes: &AtomicUsize,
    peak_bytes: &AtomicUsize,
    agg_cap: usize,
    shown_prefix: &[u8],
    mode: FlatStripeMode,
    opts: &Options,
    engine: &Engine,
    all: &mut Vec<Vec<FlatStripeDone>>,
) {
    let rem_w: usize = if wi >= PAR_MAX_WORKERS {
        PAR_MAX_WORKERS - 1
    } else {
        wi
    };
    if rem_w == 0 {
        all.push(flat_stripe_worker_maps(
            dir,
            names,
            kept,
            views,
            stripes,
            order,
            next,
            used_bytes,
            peak_bytes,
            agg_cap,
            shown_prefix,
            mode,
            opts,
            engine,
        ));
        return;
    }
    let parts = tasks::run_workers(rem_w + 1, |_wi| {
        flat_stripe_worker_maps(
            dir,
            names,
            kept,
            views,
            stripes,
            order,
            next,
            used_bytes,
            peak_bytes,
            agg_cap,
            shown_prefix,
            mode,
            opts,
            engine,
        )
    });
    for part in parts {
        all.push(part);
    }
}

pub fn fork_flat_stripes(
    wi: usize,
    dir: &os::DirFd,
    names: &[u8],
    kept: &[walker::RawDirItem],
    stripes: &[FlatStripe],
    order: &[usize],
    next: &AtomicUsize,
    used_bytes: &AtomicUsize,
    peak_bytes: &AtomicUsize,
    agg_cap: usize,
    shown_prefix: &[u8],
    mode: FlatStripeMode,
    opts: &Options,
    engine: &Engine,
    all: &mut Vec<Vec<FlatStripeDone>>,
) {
    fork_flat_stripes_maps(
        wi,
        dir,
        names,
        kept,
        &[],
        stripes,
        order,
        next,
        used_bytes,
        peak_bytes,
        agg_cap,
        shown_prefix,
        mode,
        opts,
        engine,
        all,
    );
}

/// Scans forward from `from` in `raw_fd` (up to `max_scan` bytes and `file_sz`) for the first
/// `\n`, returning the byte offset immediately after it, or `None` if none is found.
pub fn find_next_nl_fd(
    raw_fd: i32,
    from: usize,
    file_sz: usize,
    max_scan: usize,
    peek: &mut Vec<u8>,
) -> Option<usize> {
    if from >= file_sz || max_scan == 0 {
        return None;
    }
    let avail = file_sz - from;
    let limit: usize = if avail < max_scan { avail } else { max_scan };
    let mut scanned: usize = 0;
    let mut step = PREAD_PEEK;
    while scanned < limit {
        let rem = limit - scanned;
        let ask: usize = if rem < step { rem } else { step };
        peek.clear();
        let got = match os::read_at(peek, raw_fd, from + scanned, ask) {
            Ok(v) => v,
            Err(os::Errno { .. }) => {
                return None;
            }
        };
        if got == 0 {
            return None;
        }
        let nl = find_byte(&peek[..], 0, got, NL);
        if nl < got {
            return Some(from + scanned + nl + 1);
        }
        scanned += got;
        step = CHUNK;
    }
    None
}

/// Plans line-aligned 8 MiB stripes for one already-filtered flat root directory and runs them
/// in largest-first (LPT) order across `cfg.workers` tasks when at least one file reaches
/// `FLAT_STRIPE_MIN`. Returns `None` without emitting output when the directory is ineligible
/// (has subdirectories, too few/many files, no `>= 16 MiB` file, or too many stripes). Any file
/// with a BOM, late NUL, non-regular entry, overlong line, or oversized human stripe output falls
/// back cleanly to `search_walked_direct_reuse`.
pub fn try_search_flat_striped(
    dir: &os::DirFd,
    names: &[u8],
    spans: &[walker::RawDirItem],
    shown_prefix: &[u8],
    excludes: &[walker::Glob],
    root_ig: &walker::RootIgnore,
    dig: &walker::DirIgnore,
    opts: &Options,
    engine: &Engine,
    cfg: FlatStripeCfg,
    root_errors: &[String],
    totals: &mut Totals,
    sink: &mut Vec<u8>,
    ctx: &mut Ctx,
) -> Result<Option<ParDirOutcome>, os::Errno> {
    if matches!(cfg.sink_mode, SinkMode::LineFlush) {
        return Ok(None);
    }
    let shape = file_shape(opts);
    let mode = match flat_stripe_mode(opts, cfg.color, shape, cfg.workers, spans.len()) {
        Some(v) => v,
        None => return Ok(None),
    };
    let agg_cap = sanitize_caps(cfg.caps).hard_cap;
    if matches!(mode, FlatStripeMode::Human) && agg_cap == 0 {
        return Ok(None);
    }
    let has_sub = 'scan: {
        for i in 0..spans.len() {
            if matches!(spans[i].kind, sys::FileKind::Dir) {
                break 'scan true;
            }
        }
        false
    };
    if has_sub {
        return Ok(None);
    }
    let glob_prefix = glob_prefix_bytes_for(shown_prefix);
    let glob_parent = make_glob_parent_bytes(&glob_prefix[..], b"");
    let mut ig_scratch = walker::EntryScratch::new();
    let mut glob_scratch = walker::EntryScratch::new();
    let empty_rel = &names[..0];
    let mut kept = Vec::with_capacity(spans.len());
    let nlen = names.len();
    for i in 0..spans.len() {
        let sp = spans[i];
        let off = sp.off as usize;
        let len = sp.len as usize;
        if off > nlen || len > nlen - off {
            return Ok(None);
        }
        let leaf = &names[off..off + len];
        if keep_dir_entry(
            opts,
            excludes,
            root_ig,
            dig,
            &glob_parent[..],
            empty_rel,
            leaf,
            sp,
            &mut ig_scratch,
            &mut glob_scratch,
        ) {
            kept.push(sp);
        }
    }
    let nf = kept.len();
    if !(2..=FLAT_PAR_MAX_FILES).contains(&nf) {
        return Ok(None);
    }
    let mut sizes = Vec::with_capacity(nf);
    let mut skipped = Vec::with_capacity(nf);
    let mut fallback = Vec::with_capacity(nf);
    let mut max_sz: usize = 0;
    let mut active_files: usize = 0;
    for fi in 0..nf {
        let sp = kept[fi];
        let is_reg = matches!(sp.kind, sys::FileKind::File);
        let sz: usize = if is_reg {
            flat_entry_size(dir, names, sp, os::AT_SYMLINK_NOFOLLOW)
        } else {
            0
        };
        let mut skip = false;
        if let Some(lim) = opts.max_filesize
            && sz > lim
        {
            skip = true;
        }
        sizes.push(sz);
        skipped.push(skip);
        fallback.push(!is_reg && !skip);
        if !skip && is_reg {
            active_files += 1;
            if sz > max_sz {
                max_sz = sz;
            }
        }
    }
    if active_files < 2 || max_sz < FLAT_STRIPE_MIN {
        return Ok(None);
    }
    let mut stripes = Vec::with_capacity(nf * 2);
    let mut file_first = Vec::with_capacity(nf);
    let mut file_count = Vec::with_capacity(nf);
    let mut maps = Vec::with_capacity(nf);

    let use_mmap = os::linux() && opts.walk_mmap;
    let mut mapped_total: usize = 0;
    let mut peek = Vec::new();
    for fi in 0..nf {
        let first_s = stripes.len();
        file_first.push(first_s);
        let sz = sizes[fi];
        if skipped[fi] || fallback[fi] || sz == 0 || sz <= FLAT_STRIPE_BYTES {
            maps.push(ReadMap::empty());
            if skipped[fi] || fallback[fi] {
                file_count.push(0);
            } else if sz == 0 {
                fallback[fi] = true;
                file_count.push(0);
            } else {
                if stripes.len() >= FLAT_MAX_STRIPES {
                    return Ok(None);
                }
                stripes.push(FlatStripe {
                    file_idx: fi,
                    start: 0,
                    end: sz,
                });
                file_count.push(1);
            }
            continue;
        }
        let sp = kept[fi];
        let fd_res = match (|| -> Result<Result<os::Fd, i32>, os::Errno> {
            Ok(Ok(dir.open_file_at_in(
                names,
                sp.off as usize,
                sp.len as usize,
            )?))
        })() {
            Ok(v) => v,
            Err(os::Errno { code }) => Err(code),
        };
        let mut planned_ok = false;
        let mut too_many = false;
        let mut pushed_map = false;
        match fd_res {
            Err(_) => {}
            Ok(fd) => {
                let live_sz = os::regular_file_size(&fd);
                if live_sz == sz
                    && use_mmap
                    && (HUGE..=WALK_MMAP_MAX).contains(&sz)
                    && sz <= FLAT_MMAP_TOTAL_MAX - mapped_total
                    && let Some(m) = os::mmap_ro_fd(fd.borrow(), sz).ok()
                {
                    if m.len() == sz {
                        maps.push(m);
                        pushed_map = true;
                    } else {
                        let _closed = (|| -> Result<bool, os::Errno> {
                            drop(m);
                            Ok(true)
                        })()
                        .unwrap_or(false);
                    }
                }
                let raw_fd = fd.borrow().raw_fd();
                let mut bom_ok = true;
                if !matches!(opts.encoding, Encoding::None) && live_sz >= 2 {
                    if pushed_map {
                        bom_ok = matches!(
                            detect_bom(&maps[fi].view_of()[..if sz < 4 { sz } else { 4 }]),
                            BomKind::None
                        );
                    } else {
                        if peek.capacity() < PREAD_PEEK {
                            peek = Vec::with_capacity(PREAD_PEEK);
                        }
                        peek.clear();
                        let pg = os::read_at(&mut peek, raw_fd, 0, 4).unwrap_or_default();
                        bom_ok = pg >= 2 && matches!(detect_bom(&peek[..]), BomKind::None);
                    }
                }
                if bom_ok && live_sz == sz {
                    let mut cur: usize = 0;
                    let mut cuts_ok = true;
                    while sz - cur > FLAT_STRIPE_BYTES {
                        if stripes.len() >= FLAT_MAX_STRIPES {
                            too_many = true;
                            cuts_ok = false;
                            break;
                        }
                        let target = cur + FLAT_STRIPE_BYTES;
                        let cut_opt: Option<usize> = if pushed_map {
                            let lim: usize = if sz - target < FLAT_STRIPE_PEEK_MAX {
                                sz
                            } else {
                                target + FLAT_STRIPE_PEEK_MAX
                            };
                            let nl = find_byte(maps[fi].view_of(), target, lim, NL);
                            if nl < lim { Some(nl + 1) } else { None }
                        } else {
                            if peek.capacity() < PREAD_PEEK {
                                peek = Vec::with_capacity(PREAD_PEEK);
                            }
                            find_next_nl_fd(raw_fd, target, sz, FLAT_STRIPE_PEEK_MAX, &mut peek)
                        };
                        let Some(cut) = cut_opt else {
                            cuts_ok = false;
                            break;
                        };
                        stripes.push(FlatStripe {
                            file_idx: fi,
                            start: cur,
                            end: cut,
                        });
                        cur = cut;
                    }
                    if cuts_ok {
                        if cur < sz && stripes.len() >= FLAT_MAX_STRIPES {
                            too_many = true;
                        } else {
                            if cur < sz {
                                stripes.push(FlatStripe {
                                    file_idx: fi,
                                    start: cur,
                                    end: sz,
                                });
                            }
                            planned_ok = true;
                        }
                    }
                }
            }
        }
        if too_many {
            return Ok(None);
        }
        if !pushed_map {
            maps.push(ReadMap::empty());
        } else if planned_ok {
            mapped_total += sz;
        } else {
            if let Some(m) = maps.pop() {
                let _closed = (|| -> Result<bool, os::Errno> {
                    drop(m);
                    Ok(true)
                })()
                .unwrap_or(false);
            }
            maps.push(ReadMap::empty());
        }
        if !planned_ok {
            if sz >= FLAT_STRIPE_MIN {
                return Ok(None);
            }
            while stripes.len() > first_s {
                if stripes.pop().is_none() {
                    break;
                }
            }
            fallback[fi] = true;
            file_count.push(0);
        } else {
            file_count.push(stripes.len() - first_s);
        }
    }
    let ns = stripes.len();
    if ns <= 1 {
        return Ok(None);
    }
    let mut had_error = !root_errors.is_empty();
    for ri in 0..root_errors.len() {
        if !opts.no_messages {
            sys::Stdio::eprintln(&fmt_walk_err(&root_errors[ri]));
        }
    }
    let mut order = Vec::with_capacity(ns);
    for si in 0..ns {
        order.push(si);
    }
    order.sort_by(|a, b| {
        let la = stripes[*a].end - stripes[*a].start;
        let lb = stripes[*b].end - stripes[*b].start;
        if la > lb {
            Ordering::Less
        } else if la < lb {
            Ordering::Greater
        } else {
            Ordering::Equal
        }
    });
    let capped_w: usize = if cfg.workers > PAR_MAX_WORKERS {
        PAR_MAX_WORKERS
    } else {
        cfg.workers
    };
    let eff_w: usize = if capped_w > ns { ns } else { capped_w };
    let next = AtomicUsize::new(0);
    let used_bytes = AtomicUsize::new(0);
    let peak_bytes = AtomicUsize::new(0);
    let mut all_done = Vec::with_capacity(eff_w);
    if mapped_total > 0 {
        let mut views = Vec::with_capacity(nf);
        for fi in 0..nf {
            views.push(maps[fi].view_of());
        }
        fork_flat_stripes_maps(
            eff_w - 1,
            dir,
            names,
            &kept[..],
            &views[..],
            &stripes[..],
            &order[..],
            &next,
            &used_bytes,
            &peak_bytes,
            agg_cap,
            shown_prefix,
            mode,
            opts,
            engine,
            &mut all_done,
        );
    } else {
        fork_flat_stripes(
            eff_w - 1,
            dir,
            names,
            &kept[..],
            &stripes[..],
            &order[..],
            &next,
            &used_bytes,
            &peak_bytes,
            agg_cap,
            shown_prefix,
            mode,
            opts,
            engine,
            &mut all_done,
        );
    }
    let _ = next.into_inner();
    let _ = used_bytes.into_inner();
    let peak_buffered_bytes = peak_bytes.into_inner();
    let mut results = Vec::with_capacity(ns);
    for _si in 0..ns {
        results.push(FlatStripeOut {
            count: 0,
            err: COUNT_RANGE_FALLBACK,
            out: Vec::new(),
        });
    }
    while !all_done.is_empty() {
        let mut part = match all_done.pop() {
            Some(v) => v,
            None => {
                break;
            }
        };
        while !part.is_empty() {
            let item = match part.pop() {
                Some(v) => v,
                None => {
                    break;
                }
            };
            if item.idx < ns {
                results[item.idx] = item.res;
            }
        }
    }
    let mut matched = false;
    let mut shown_buf = Vec::with_capacity(256);
    let mut scratch = Vec::new();
    let mut log = FragmentLog::default();
    let fcfg = WalkFileCfg {
        color: cfg.color,
        shape,
        early_64k: is_early_stream(opts, shape),
        sink_mode: cfg.sink_mode,
        trust_short: lean_trusts_short_eof(dir, false),
        expect_reg: false,
        allow_mmap: false,
    };
    for fi in 0..nf {
        if skipped[fi] {
            continue;
        }
        let sp = kept[fi];
        let off = sp.off as usize;
        let len = sp.len as usize;
        shown_buf.clear();
        format_shown_dir_into(&mut shown_buf, shown_prefix, b"");
        shown_buf.extend_from_slice(&names[off..off + len]);
        let first_s = file_first[fi];
        let cnt_s = file_count[fi];
        let mut need_fb = fallback[fi] || cnt_s == 0;
        if !need_fb {
            for k in 0..cnt_s {
                if results[first_s + k].err != 0 {
                    need_fb = true;
                    break;
                }
            }
        }
        if need_fb {
            for k in 0..cnt_s {
                results[first_s + k].out = Vec::new();
            }
            match search_walked_direct_reuse(
                dir,
                names,
                off,
                len,
                &mut shown_buf,
                opts,
                engine,
                fcfg,
                b"",
                &mut scratch,
                sink,
                ctx,
                &mut log,
            ) {
                Err(code) => {
                    if code == os::EPIPE {
                        return Err(os::Errno { code });
                    }
                    had_error = true;
                    if !opts.no_messages {
                        sys::Stdio::eprintln(&fmt_errno_msg(&shown_buf[..], code));
                    }
                }
                Ok(hit) => {
                    if record_hit(totals, hit) {
                        matched = true;
                    }
                }
            }
            if should_flush(cfg.sink_mode, sink.len()) {
                flush(sink)?;
            }
            continue;
        }
        let mut sum: usize = 0;
        for k in 0..cnt_s {
            sum += results[first_s + k].count;
        }
        if matches!(mode, FlatStripeMode::Count) {
            let is_hit = emit_summary_mode(sink, &shown_buf[..], opts, shape, sum, 0, cfg.color);
            if should_flush(cfg.sink_mode, sink.len()) {
                flush(sink)?;
            }
            if record_hit(
                totals,
                FileHit {
                    matched: is_hit,
                    matched_lines: sum,
                    matches: 0,
                    searched: sizes[fi],
                    bytes_printed: 0,
                    elapsed_ns: 0,
                },
            ) {
                matched = true;
            }
        } else {
            for k in 0..cnt_s {
                let ov = &results[first_s + k].out[..];
                if !ov.is_empty() {
                    if matches!(cfg.sink_mode, SinkMode::Flush) {
                        write_bytes(sink, ov)?;
                    } else {
                        sink.extend_from_slice(ov);
                    }
                }
                results[first_s + k].out = Vec::new();
            }
            if should_flush(cfg.sink_mode, sink.len()) {
                flush(sink)?;
            }
            if record_hit(
                totals,
                FileHit {
                    matched: sum > 0,
                    matched_lines: sum,
                    matches: 0,
                    searched: sizes[fi],
                    bytes_printed: 0,
                    elapsed_ns: 0,
                },
            ) {
                matched = true;
            }
        }
    }
    if !matches!(cfg.sink_mode, SinkMode::Buffer) && !sink.is_empty() {
        flush(sink)?;
    }
    Ok(Some(ParDirOutcome {
        matched,
        had_error,
        peak_buffered_bytes,
    }))
}

/// Resolves `-j N` (`0` = auto) to the requested worker count in `1..=PAR_MAX_WORKERS`, capping
/// default auto workers at `min(cpus, PAR_AUTO_MAX_WORKERS)` (`16`).
pub fn par_threads(requested: usize) -> usize {
    if requested == 1 {
        return 1;
    }
    if requested == 0 {
        let cpus = os::cpu_count();
        if cpus <= 1 {
            return 1;
        }
        return if cpus > PAR_AUTO_MAX_WORKERS {
            PAR_AUTO_MAX_WORKERS
        } else {
            cpus
        };
    }
    if requested > PAR_MAX_WORKERS {
        PAR_MAX_WORKERS
    } else {
        requested
    }
}
