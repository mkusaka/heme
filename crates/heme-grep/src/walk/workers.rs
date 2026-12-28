//! `apps/bgrep/walk/workers.blood`.
use crate::*;

/// Maximum worker count returned by `par_threads` for explicit `-j N`.
pub const PAR_MAX_WORKERS: u64 = 32;

/// Automatic (`-j 0`) worker cap: 16 saturates NVMe queue depth and 16+ core CPUs.
pub const PAR_AUTO_MAX_WORKERS: u64 = 16;

/// Maximum workers for auto (`-j 0`) or memory-bandwidth-bound single-file scans.
pub const PAR_SINGLE_AUTO_MAX: u64 = 4;

/// Minimum single-file size for auto (`-j 0`) parallelization on compute-heavy regex / JSON / `-o`.
pub const PAR_SINGLE_AUTO_MIN_HEAVY: u64 = 4_194_304;

/// Minimum single-file size for auto (`-j 0`) parallelization on fast literal / alternation scans.
pub const PAR_SINGLE_AUTO_MIN_FAST: u64 = 8_388_608;

/// Consecutive files grouped into one work-stealing mini-batch for locality and low lock traffic.
/// Larger batches cut the number of per-batch name/span allocations (a kernel tree holds thousands
/// queued at once, each its own `Bytes` + `Vec`); the unsorted walker donates half of its local
/// stack when other workers idle, so 64 keeps `--sort none` load-balanced without smaller batches.
pub const PAR_BATCH_FILES: u64 = 64;

/// Mini-batch size for the `--sort path` DFS reorder frontier, which must finish a whole batch before
/// the frontier may advance: 16 keeps the earliest unfinished directory's latency low (a 2122-file
/// repo walks measurably faster than with 64-file batches) while still amortizing task dispatch.
pub const SORT_BATCH_FILES: u64 = 16;

/// Files one work item searches under `-z`. A plain batch amortizes task dispatch over 64 (or 16
/// sorted) fast searches, but a compressed file pays a whole decode inside that one search: with
/// 40 archives in one directory, a 64-file batch is ONE work item, so the pool starts ONE worker
/// and `-j 8` measures the same wall time as `-j 1`. Two archives per item keep the queue a
/// handful of nodes per directory while giving any realistic worker count several items from a
/// flat compressed tree.
pub const PAR_ZIP_BATCH_FILES: u64 = 2;

/// Single files at or above this byte size (2 MiB) fan out across parallel `pread` workers (explicit `-j > 1`).
pub const PAR_HUGE_MIN: u64 = 2_097_152;

/// Disjoint per-worker `pread` window size (256 KiB) keeping RSS flat and stealing fine-grained.
pub const PAR_WINDOW: u64 = 262_144;

/// Soft admission gate (192 KiB): above this only frontier / under-frontier tasks admit.
pub const REORDER_SOFT_CAP: u64 = 196_608;

/// Hard reorder ceiling (384 KiB): above this only the exact frontier unit admits.
pub const REORDER_HARD_CAP: u64 = 393_216;

/// Coalesced stdout write threshold (32 KiB) flushed outside locks.
pub const FLUSH_COALESCE_BYTES: u64 = 32_768;

/// Sub-batch output split ceiling (32 KiB) so dense matches never buffer unboundedly.
pub const SUB_BATCH_MAX: u64 = 32_768;

/// Per-worker speculative output reservation (16 KiB) against `soft_cap`.
pub const IN_FLIGHT_RESERVE_MAX: u64 = 16_384;

/// Minimum matched lines in an in-memory window before rendering in a second parallel wave.
pub const PAR_RENDER_MIN_LINES: u64 = 1024;

/// Minimum total regular-file bytes in a flat root directory before fanning out per file.
pub(crate) const FLAT_PAR_MIN_TOTAL: u64 = 1_048_576;

/// Minimum non-largest regular-file bytes in a flat root directory so one huge file plus tiny
/// siblings stays serial instead of spawning idle workers.
pub(crate) const FLAT_PAR_MIN_REST: u64 = 262_144;

/// Maximum entries probed when checking whether a flat root directory holds large files.
pub(crate) const FLAT_PAR_MAX_FILES: u64 = 64;

/// Minimum largest-file size (16 MiB) in a flat directory before splitting files into stripes.
pub(crate) const FLAT_STRIPE_MIN: u64 = 16_777_216;

/// Target byte span (8 MiB) per line-aligned intra-file stripe in a flat parallel directory.
pub(crate) const FLAT_STRIPE_BYTES: u64 = 8_388_608;

/// Maximum bytes scanned past a stripe cut target while searching for a newline boundary.
pub(crate) const FLAT_STRIPE_PEEK_MAX: u64 = 4_194_304;

/// Maximum single-line buffer size (4 MiB) inside a flat-stripe worker before file fallback.
pub(crate) const FLAT_STRIPE_LINE_MAX: u64 = 4_194_304;

/// Maximum total stripes planned for one flat directory (falls back to normal walk above this).
pub(crate) const FLAT_MAX_STRIPES: u64 = 512;

/// Per-stripe buffered output cap (1 MiB) in human mode before falling back to serial streaming.
pub(crate) const FLAT_STRIPE_OUT_CAP: u64 = 1_048_576;

/// Aggregate mapped-byte cap (256 MiB) held concurrently across files in [[try_search_flat_striped]].
pub(crate) const FLAT_MMAP_TOTAL_MAX: u64 = 268_435_456;

#[derive(Clone, Copy, Debug)]
pub(crate) enum FlatStripeMode {
Count,
Human,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct FlatStripe {
pub(crate) file_idx: u64,
pub(crate) start: u64,
pub(crate) end: u64,
}

#[derive(Debug)]
pub(crate) struct FlatStripeOut {
pub(crate) count: u64,
pub(crate) err: i32,
pub(crate) out: Bytes,
}

#[derive(Debug)]
pub(crate) struct FlatStripeDone {
pub(crate) idx: u64,
pub(crate) res: FlatStripeOut,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct FlatStripeCfg {
pub(crate) workers: u64,
pub(crate) color: bool,
pub(crate) sink_mode: SinkMode,
pub(crate) caps: ReorderCaps,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct SizedSpan {
pub(crate) size: u64,
pub(crate) idx: u64,
}

/// Files one work item should search for this run: `plain` ([[PAR_BATCH_FILES]] unsorted or
/// [[SORT_BATCH_FILES]] sorted) normally, and [[PAR_ZIP_BATCH_FILES]] under `-z` so decompressing
/// one directory fans out across the pool instead of riding a single worker.
pub fn walk_batch_files(opts: &Options, plain: u64) -> u64 {
if opts.search_zip {
PAR_ZIP_BATCH_FILES
} else {
plain
}
}

pub(crate) fn flat_entry_size(dir: &DirFd, names: &Bytes, sp: heme_walk::RawDirItem, flags: i32) -> u64 {
if sp.meta.present {
return if (sp.meta.mode & 0xF000) == 0x8000 {
sp.meta.size
} else {
0
};
}
if matches!(sp.kind, FileKind::Dir) {
return 0;
}
if flags != 0 && matches!(sp.kind, FileKind::Symlink) {
return 0;
}
let mut st: CStat = rt::sys::zero_stat();
let ok: bool = match 'try_1: {
match dir.fstatat_in(names, sp.off as u64, sp.len as u64, &mut st, flags) { Ok(v) => v, Err(e) => break 'try_1 Err(e) };
Ok(true)
} { Ok(v) => v, Err(Errno { .. }) => false, };
if !ok || (rt::sys::stat_mode(st) & 0xF000) != 0x8000 {
return 0;
}
let sz: i64 = rt::sys::stat_size(st);
if sz > 0 {
sz as u64
} else {
0
}
}

/// Returns `true` when a flat directory with `2..=FLAT_PAR_MAX_FILES` entries holds enough bytes
/// across at least two files to amortize per-file parallel dispatch.
pub(crate) fn flat_dir_wants_par(dir: &DirFd, names: &Bytes, spans: &[heme_walk::RawDirItem], opts: &Options) -> bool {
let n: u64 = spans.len() as u64;
if n <= 1 || n > FLAT_PAR_MAX_FILES || matches!(opts.mode, Mode::Files) {
return false;
}
let flags: i32 = if opts.follow {
0
} else {
rt::os::AT_SYMLINK_NOFOLLOW
};
let mut total: u64 = 0;
let mut max_sz: u64 = 0;
for i in 0..n {
let sz: u64 = flat_entry_size(dir, names, spans[i as usize], flags);
if let Some(lim) = opts.max_filesize && sz > lim {
continue;
}
// Cap after max_filesize so n <= 64 entries cannot overflow total even for [2, i64::MAX, i64::MAX];
// exact because FLAT_PAR_MIN_REST <= FLAT_PAR_MIN_TOTAL.
let capped: u64 = if sz > FLAT_PAR_MIN_TOTAL {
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
pub(crate) fn sort_spans_desc_by_size(dir: &DirFd, names: &Bytes, spans: &[heme_walk::RawDirItem], opts: &Options) -> Vec<heme_walk::RawDirItem> {
let n: u64 = spans.len() as u64;
let flags: i32 = if opts.follow {
0
} else {
rt::os::AT_SYMLINK_NOFOLLOW
};
let mut tagged: Vec<SizedSpan> = Vec::with_capacity(n as usize);
for i in 0..n {
let sp: heme_walk::RawDirItem = spans[i as usize];
tagged.push(SizedSpan { size: flat_entry_size(dir, names, sp, flags), idx: i });
}
rt::sure(rt::vec_::sort_by(&mut tagged, |&a, &b| -> Result<_, std::convert::Infallible> { if a.size > b.size {
Ok(Ordering::Less)
} else if a.size < b.size {
Ok(Ordering::Greater)
} else {
Ok(Ordering::Equal)
} }));
let mut out: Vec<heme_walk::RawDirItem> = Vec::with_capacity(n as usize);
for i in 0..n {
out.push(spans[tagged[i as usize].idx as usize]);
}
out
}

/// Reads `(load1_int, nr_running)` from Linux `/proc/loadavg`, where `nr_running` is the
/// instantaneous runnable task count across all CPUs (including this calling thread), or `(0, 0)`.
pub(crate) fn linux_load_and_running() -> (u64, u64) {
if !cfg!(target_os = "linux") {
return (0, 0);
}
let fd: Fd = match rt::os::open("/proc/loadavg", rt::os::O_RDONLY, 0) { Ok(v) => v, Err(Errno { .. }) => return (0, 0), };
let _fd_guard = Scoped::new(fd, rt::os::close_quiet);
let mut buf: Bytes = Bytes::with_capacity(96);
let got: u64 = match rt::bytes::bytes_::read_from_fd(&mut buf, fd, 96) { Ok(v) => v, Err(Errno { .. }) => 0, };
if got == 0 {
return (0, 0);
}
let v = &buf[..];
let mut i: u64 = 0;
let mut load1: u64 = 0;
while i < v.len() as u64 && v[i as usize] >= b'0' && v[i as usize] <= b'9' {
load1 = load1 * 10 + (v[i as usize] - b'0') as u64;
i += 1;
}
let mut spaces: u64 = 0;
while i < v.len() as u64 && spaces < 3 {
if v[i as usize] == b' ' {
spaces += 1;
while i < v.len() as u64 && v[i as usize] == b' ' {
i += 1;
}
} else {
i += 1;
}
}
if spaces < 3 {
return (load1, 0);
}
let mut running: u64 = 0;
while i < v.len() as u64 && v[i as usize] >= b'0' && v[i as usize] <= b'9' {
running = running * 10 + (v[i as usize] - b'0') as u64;
i += 1;
}
(load1, running)
}

/// Returns `true` on Linux when `/proc/loadavg` shows a currently saturated CPU runqueue
/// (`nr_running > cpus`, falling back to `load1 >= cpus` only if `nr_running` is unavailable).
pub(crate) fn host_is_overloaded(cpus: u64) -> bool {
if !cfg!(target_os = "linux") || cpus == 0 {
return false;
}
let (load1, running) = linux_load_and_running();
if running > 0 {
return running > cpus;
}
load1 >= cpus
}

/// Whether single-file matching is CPU-bound (general regex, `--json`, `-o`, `-r`, or Unicode `-i`).
pub(crate) fn single_file_is_heavy(opts: &Options, e: &Engine) -> bool {
if opts.json || opts.only_matching || matches!(opts.replace, Some(_)) {
return true;
}
match e {
Engine::Regex { lit_anchor, .. } => matches!(lit_anchor, None),
Engine::Pcre { .. } => !opts.multiline,
_ => engine_wants_par(opts, e),
}
}

/// Selects the worker count for a single regular file of `size` bytes.
pub fn single_file_workers(opts: &Options, workers: u64, size: u64, e: &Engine) -> u64 {
if workers <= 1 || size < PAR_HUGE_MIN {
return 1;
}
let heavy: bool = single_file_is_heavy(opts, e);
let mac_count: bool = cfg!(target_os = "macos") && matches!(opts.mode, Mode::Count) && !opts.only_matching && !opts.invert;
let auto_cap: u64 = if mac_count && size >= 8_388_608 {
8
} else {
PAR_SINGLE_AUTO_MAX
};
if opts.threads == 0 {
let min_sz: u64 = if mac_count {
PAR_HUGE_MIN
} else if heavy {
PAR_SINGLE_AUTO_MIN_HEAVY
} else {
PAR_SINGLE_AUTO_MIN_FAST
};
if size < min_sz {
return 1;
}
if host_is_overloaded(rt::os::cpu_count()) {
return if heavy && size >= 16_777_216 {
2
} else {
1
};
}
return if workers > auto_cap {
auto_cap
} else {
workers
};
}
let cap: u64 = if heavy || (mac_count && size >= 8_388_608) || (cfg!(target_os = "linux") && size >= 16_777_216) {
8
} else {
PAR_SINGLE_AUTO_MAX
};
if workers > cap {
cap
} else {
workers
}
}

/// Returns the stripe mode if a flat directory with `n_files` entries is eligible for intra-file
/// striping across `workers` threads, or `None` otherwise.
pub(crate) fn flat_stripe_mode(opts: &Options, color: bool, shape: Shape, workers: u64, n_files: u64) -> Option<FlatStripeMode> {
if workers < 2 || n_files < 2 || n_files > FLAT_PAR_MAX_FILES {
return None;
}
if opts.search_zip || opts.multiline || opts.null_data || opts.passthru || opts.json || opts.stats || opts.follow || opts.one_file_system || opts.invert || opts.only_matching || opts.quiet || !matches!(opts.limit, None) || !matches!(opts.fragments, None) {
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
pub(crate) fn flat_stripe_fail(used_bytes: &Atomic<u64>, reserved: u64, err: i32) -> FlatStripeOut {
if reserved > 0 {
let _ = used_bytes.fetch_sub(reserved, rt::sync::Ordering::Release);
}
FlatStripeOut { count: 0, err, out: Bytes::new() }
}

/// Atomically reserves `delta` bytes against `agg_cap` and raises `peak_bytes` to match.
pub(crate) fn flat_stripe_reserve(used_bytes: &Atomic<u64>, peak_bytes: &Atomic<u64>, agg_cap: u64, delta: u64) -> bool {
if delta == 0 {
return true;
}
let mut next_val: u64 = 0;
let mut cur: u64 = used_bytes.load(rt::sync::Ordering::Acquire);
loop {
if delta > agg_cap || cur > agg_cap - delta {
return false;
}
let want: u64 = cur + delta;
let (prev, ok) = used_bytes.compare_exchange(cur, want, rt::sync::Ordering::AcqRel, rt::sync::Ordering::Acquire);
if ok {
next_val = want;
break;
}
cur = prev;
}
let mut pk: u64 = peak_bytes.load(rt::sync::Ordering::Relaxed);
while next_val > pk {
let (prev_pk, ok_pk) = peak_bytes.compare_exchange(pk, next_val, rt::sync::Ordering::AcqRel, rt::sync::Ordering::Relaxed);
if ok_pk {
break;
}
pk = prev_pk;
}
true
}

/// Returns the remaining human-mode byte headroom under both `stripe_cap` and `agg_cap`.
pub(crate) fn flat_stripe_human_rem(out_len: u64, stripe_cap: u64, agg_cap: u64, used_bytes: &Atomic<u64>) -> u64 {
if out_len >= stripe_cap {
return 0;
}
let cur_used: u64 = used_bytes.load(rt::sync::Ordering::Acquire);
if cur_used >= agg_cap {
return 0;
}
let s_rem: u64 = stripe_cap - out_len;
let a_rem: u64 = agg_cap - cur_used;
if s_rem < a_rem {
s_rem
} else {
a_rem
}
}

/// Formats matching lines of one line-aligned slice `sub` into `out_buf` and reserves its exact byte
/// growth against `stripe_cap` and `used_bytes`.
pub(crate) fn emit_flat_stripe_sub(sub: &[u8], opts: &Options, engine: &Engine, stripe_cap: u64, agg_cap: u64, used_bytes: &Atomic<u64>, peak_bytes: &Atomic<u64>, path_buf: &mut Bytes, out_buf: &mut Bytes, reserved: &mut u64) -> Result<u64, i32> {
let before: u64 = out_buf.len() as u64;
let hr: Result<HumanHit, i32> = match 'try_11: {
Ok(Ok(match scan_human_block_reuse(sub, path_buf, 1, opts, engine, None, out_buf) { Ok(v) => v, Err(e) => break 'try_11 Err(e) }))
} { Ok(v) => v, Err(Errno { .. }) => Err(COUNT_RANGE_FALLBACK), };
let hh: HumanHit = match hr {
Ok(h) => h,
Err(c) => return Err(c),
};
let after: u64 = out_buf.len() as u64;
let delta: u64 = if after > before {
after - before
} else {
0
};
if after > stripe_cap || delta > u64::MAX - *reserved || !flat_stripe_reserve(used_bytes, peak_bytes, agg_cap, delta) {
return Err(COUNT_RANGE_FALLBACK);
}
*reserved += delta;
Ok(hh.matched_lines)
}

/// Scans one line-aligned chunk `seg` in human mode while bounding both single-call formatting
/// expansion and aggregate concurrent buffered output (`used_bytes <= agg_cap`).
pub(crate) fn scan_flat_stripe_human(seg: &[u8], opts: &Options, engine: &Engine, stripe_cap: u64, agg_cap: u64, line_prefix: u64, used_bytes: &Atomic<u64>, peak_bytes: &Atomic<u64>, path_buf: &mut Bytes, out_buf: &mut Bytes, reserved: &mut u64) -> Result<u64, i32> {
let n: u64 = seg.len() as u64;
if n == 0 {
return Ok(0);
}
if opts.invert || opts.crlf || !matches!(opts.limit, None) || opts.line_number {
return Err(COUNT_RANGE_FALLBACK);
}
if stripe_cap == 0 || agg_cap == 0 || line_prefix >= stripe_cap {
return Err(COUNT_RANGE_FALLBACK);
}
let per_line: u64 = line_prefix + 1;
let rem_cap: u64 = flat_stripe_human_rem(out_buf.len() as u64, stripe_cap, agg_cap, used_bytes);
if rem_cap == 0 {
return Err(COUNT_RANGE_FALLBACK);
}
if n <= (rem_cap - 1) / per_line {
return emit_flat_stripe_sub(seg, opts, engine, stripe_cap, agg_cap, used_bytes, peak_bytes, path_buf, out_buf, reserved);
}
let cr: Result<u64, i32> = match 'try_12: {
Ok(Ok(match count_block(seg, opts, engine, None) { Ok(v) => v, Err(e) => break 'try_12 Err(e) }))
} { Ok(v) => v, Err(Errno { .. }) => Err(COUNT_RANGE_FALLBACK), };
let mc: u64 = match cr {
Ok(c) => c,
Err(c) => return Err(c),
};
if mc == 0 {
return Ok(0);
}
if mc > rem_cap / per_line {
return Err(COUNT_RANGE_FALLBACK);
}
let prefix_total: u64 = mc * line_prefix;
if n < rem_cap - prefix_total {
return emit_flat_stripe_sub(seg, opts, engine, stripe_cap, agg_cap, used_bytes, peak_bytes, path_buf, out_buf, reserved);
}
let mut sub_pos: u64 = 0;
let mut rem_mc: u64 = mc;
let mut hits: u64 = 0;
while sub_pos < n && rem_mc > 0 {
let rem_sub: u64 = flat_stripe_human_rem(out_buf.len() as u64, stripe_cap, agg_cap, used_bytes);
if rem_sub < per_line || rem_mc > rem_sub / per_line {
return Err(COUNT_RANGE_FALLBACK);
}
let rem_prefix: u64 = rem_mc * line_prefix;
let slack: u64 = rem_sub - rem_prefix;
let sub_step: u64 = if slack > 1 {
slack - 1
} else {
0
};
let nl_pos: u64 = rt::bytes::find_byte(seg, sub_pos, n, NL);
let first_end: u64 = if nl_pos < n {
nl_pos + 1
} else {
n
};
let first_len: u64 = first_end - sub_pos;
let mut sub_end: u64 = first_end;
if first_len > sub_step {
let need_nl: u64 = if nl_pos == n {
1
} else {
0
};
let line_room: u64 = rem_sub - line_prefix;
if first_len > line_room || need_nl > line_room - first_len {
let lr: Result<u64, i32> = match 'try_14: {
Ok(Ok(match count_block(&seg[sub_pos as usize..first_end as usize], opts, engine, Some(1)) { Ok(v) => v, Err(e) => break 'try_14 Err(e) }))
} { Ok(v) => v, Err(Errno { .. }) => Err(COUNT_RANGE_FALLBACK), };
match lr {
Ok(0) => {
sub_pos = first_end;
continue;
},
Ok(_) => return Err(COUNT_RANGE_FALLBACK),
Err(c) => return Err(c),
}
}
} else if n - sub_pos <= sub_step {
sub_end = n;
} else {
let cut: u64 = last_line_end(&seg[..(sub_pos + sub_step) as usize], sub_pos);
if cut > sub_pos {
sub_end = cut;
}
}
match emit_flat_stripe_sub(&seg[sub_pos as usize..sub_end as usize], opts, engine, stripe_cap, agg_cap, used_bytes, peak_bytes, path_buf, out_buf, reserved) {
Err(c) => return Err(c),
Ok(got_h) => {
if got_h > rem_mc {
return Err(COUNT_RANGE_FALLBACK);
}
hits += got_h;
rem_mc -= got_h;
},
}
sub_pos = sub_end;
}
Ok(hits)
}

pub(crate) fn init_flat_stripe_human(names: &Bytes, off: u64, len: u64, shown_prefix: &[u8], used_bytes: &Atomic<u64>, agg_cap: u64, opts: &Options, path_buf: &mut Bytes) -> Option<(u64, u64)> {
let stripe_cap: u64 = if agg_cap < FLAT_STRIPE_OUT_CAP {
agg_cap
} else {
FLAT_STRIPE_OUT_CAP
};
if stripe_cap == 0 || used_bytes.load(rt::sync::Ordering::Relaxed) >= agg_cap || opts.invert || opts.crlf || !matches!(opts.limit, None) || opts.line_number {
return None;
}
let mut line_prefix: u64 = 0;
path_buf.clear();
if opts.with_filename {
format_shown_dir_into(path_buf, shown_prefix, b"");
rt::push_bytes(path_buf, &names[off as usize..(off + len) as usize]);
let fsep_len: u64 = field_sep_bytes(opts).len() as u64;
if fsep_len >= stripe_cap || path_buf.len() as u64 >= stripe_cap - fsep_len {
return None;
}
line_prefix = path_buf.len() as u64 + fsep_len;
}
Some((stripe_cap, line_prefix))
}

pub(crate) fn scan_flat_stripe_seg(seg: &[u8], check_nul: bool, is_human: bool, opts: &Options, engine: &Engine, stripe_cap: u64, agg_cap: u64, line_prefix: u64, used_bytes: &Atomic<u64>, peak_bytes: &Atomic<u64>, path_buf: &mut Bytes, out_buf: &mut Bytes, reserved: &mut u64) -> Result<u64, i32> {
if check_nul && find_nul_range(seg, 0, seg.len() as u64) < seg.len() as u64 {
return Err(COUNT_RANGE_FALLBACK);
}
if is_human {
return scan_flat_stripe_human(seg, opts, engine, stripe_cap, agg_cap, line_prefix, used_bytes, peak_bytes, path_buf, out_buf, reserved);
}
match 'try_15: {
Ok(Ok(match count_block(seg, opts, engine, None) { Ok(v) => v, Err(e) => break 'try_15 Err(e) }))
} { Ok(v) => v, Err(Errno { .. }) => Err(COUNT_RANGE_FALLBACK), }
}

/// Executes one line-aligned stripe `[st.start, st.end)` using the caller's reusable `buf` and
/// `path_buf`, opening and closing the file descriptor locally so concurrent open FDs stay `<= workers`.
pub(crate) fn run_flat_stripe_one(dir: &DirFd, names: &Bytes, sp: heme_walk::RawDirItem, st: FlatStripe, used_bytes: &Atomic<u64>, peak_bytes: &Atomic<u64>, agg_cap: u64, shown_prefix: &[u8], mode: FlatStripeMode, opts: &Options, engine: &Engine, buf: &mut Bytes, path_buf: &mut Bytes) -> FlatStripeOut {
let off: u64 = sp.off as u64;
let len: u64 = sp.len as u64;
if off > names.len() as u64 || len > names.len() as u64 - off || st.start > st.end {
return flat_stripe_fail(used_bytes, 0, COUNT_RANGE_FALLBACK);
}
if st.start == st.end {
return flat_stripe_fail(used_bytes, 0, 0);
}
let is_human: bool = matches!(mode, FlatStripeMode::Human);
let mut stripe_cap: u64 = 0;
let mut line_prefix: u64 = 0;
if is_human {
let Some((sc, lp)) = init_flat_stripe_human(names, off, len, shown_prefix, used_bytes, agg_cap, opts, path_buf) else {
return flat_stripe_fail(used_bytes, 0, COUNT_RANGE_FALLBACK);
};
stripe_cap = sc;
line_prefix = lp;
}
let fd_res: Result<Fd, i32> = match 'try_16: {
Ok(Ok(match dir.open_file_at_in(names, off, len) { Ok(v) => v, Err(e) => break 'try_16 Err(e) }))
} { Ok(v) => v, Err(Errno { code }) => Err(code), };
let fd: Fd = match fd_res {
Ok(f) => f,
Err(_) => return FlatStripeOut { count: 0, err: COUNT_RANGE_FALLBACK, out: Bytes::new() },
};
let end_17__ = 'defer_17: {
let raw_fd: i32 = fd.raw;
let mut check_bom: bool = st.start == 0 && !matches!(opts.encoding, Encoding::None);
let check_nul: bool = !opts.text;
let mut pos: u64 = st.start;
let mut total: u64 = 0;
let mut reserved: u64 = 0;
let mut out_buf: Bytes = Bytes::new();
while pos < st.end {
if is_human && (out_buf.len() as u64 >= stripe_cap || used_bytes.load(rt::sync::Ordering::Relaxed) >= agg_cap) {
break 'defer_17 flat_stripe_fail(used_bytes, reserved, COUNT_RANGE_FALLBACK);
}
let rem: u64 = st.end - pos;
let want: u64 = if rem < CHUNK {
rem
} else {
CHUNK
};
buf.clear();
let got: u64 = match rt::bytes::bytes_::read_at(buf, raw_fd, pos, want) { Ok(v) => v, Err(Errno { .. }) => break 'defer_17 flat_stripe_fail(used_bytes, reserved, COUNT_RANGE_FALLBACK), };
if got == 0 {
break 'defer_17 flat_stripe_fail(used_bytes, reserved, COUNT_RANGE_FALLBACK);
}
if check_bom {
check_bom = false;
if !matches!(detect_bom(buf), BomKind::None) {
break 'defer_17 flat_stripe_fail(used_bytes, reserved, COUNT_RANGE_FALLBACK);
}
}
let mut use_len: u64 = if pos + got < st.end {
last_line_end(buf, 0)
} else {
got
};
while use_len == 0 && (pos + buf.len() as u64) < st.end {
let have: u64 = buf.len() as u64;
if have >= FLAT_STRIPE_LINE_MAX {
break;
}
let left_r: u64 = rem - have;
let left_c: u64 = FLAT_STRIPE_LINE_MAX - have;
let mut step: u64 = if left_r < left_c {
left_r
} else {
left_c
};
if step > CHUNK {
step = CHUNK;
}
let ext: u64 = match rt::bytes::bytes_::read_at(buf, raw_fd, pos + have, step) { Ok(v) => v, Err(Errno { .. }) => break 'defer_17 flat_stripe_fail(used_bytes, reserved, COUNT_RANGE_FALLBACK), };
if ext == 0 {
break 'defer_17 flat_stripe_fail(used_bytes, reserved, COUNT_RANGE_FALLBACK);
}
let now_len: u64 = buf.len() as u64;
if pos + now_len >= st.end {
use_len = now_len;
} else {
let nl: u64 = rt::bytes::find_byte(buf, have, now_len, NL);
if nl < now_len {
use_len = nl + 1;
}
}
}
if use_len == 0 {
break 'defer_17 flat_stripe_fail(used_bytes, reserved, COUNT_RANGE_FALLBACK);
}
match scan_flat_stripe_seg(&buf[..use_len as usize], check_nul, is_human, opts, engine, stripe_cap, agg_cap, line_prefix, used_bytes, peak_bytes, path_buf, &mut out_buf, &mut reserved) {
Ok(c) => { total += c; },
Err(c) => break 'defer_17 flat_stripe_fail(used_bytes, reserved, c),
}
pos += use_len;
}
FlatStripeOut { count: total, err: 0, out: out_buf }
};
rt::os::close_quiet(fd);
end_17__
}

pub(crate) fn run_flat_stripe_mapped(data: &[u8], names: &Bytes, sp: heme_walk::RawDirItem, st: FlatStripe, used_bytes: &Atomic<u64>, peak_bytes: &Atomic<u64>, agg_cap: u64, shown_prefix: &[u8], mode: FlatStripeMode, opts: &Options, engine: &Engine, path_buf: &mut Bytes) -> FlatStripeOut {
let off: u64 = sp.off as u64;
let len: u64 = sp.len as u64;
if off > names.len() as u64 || len > names.len() as u64 - off || st.start > st.end || st.end > data.len() as u64 {
return flat_stripe_fail(used_bytes, 0, COUNT_RANGE_FALLBACK);
}
if st.start == st.end {
return flat_stripe_fail(used_bytes, 0, 0);
}
let is_human: bool = matches!(mode, FlatStripeMode::Human);
let mut stripe_cap: u64 = 0;
let mut line_prefix: u64 = 0;
if is_human {
let Some((sc, lp)) = init_flat_stripe_human(names, off, len, shown_prefix, used_bytes, agg_cap, opts, path_buf) else {
return flat_stripe_fail(used_bytes, 0, COUNT_RANGE_FALLBACK);
};
stripe_cap = sc;
line_prefix = lp;
}
let slice = &data[st.start as usize..st.end as usize];
let mut pos: u64 = 0;
let mut total: u64 = 0;
let mut reserved: u64 = 0;
let mut out_buf: Bytes = Bytes::new();
while pos < slice.len() as u64 {
if is_human && (out_buf.len() as u64 >= stripe_cap || used_bytes.load(rt::sync::Ordering::Relaxed) >= agg_cap) {
return flat_stripe_fail(used_bytes, reserved, COUNT_RANGE_FALLBACK);
}
let hi: u64 = lines_end(slice, pos, CHUNK);
if hi <= pos || hi - pos > FLAT_STRIPE_LINE_MAX {
return flat_stripe_fail(used_bytes, reserved, COUNT_RANGE_FALLBACK);
}
match scan_flat_stripe_seg(&slice[pos as usize..hi as usize], !opts.text, is_human, opts, engine, stripe_cap, agg_cap, line_prefix, used_bytes, peak_bytes, path_buf, &mut out_buf, &mut reserved) {
Ok(c) => { total += c; },
Err(c) => return flat_stripe_fail(used_bytes, reserved, c),
}
pos = hi;
}
FlatStripeOut { count: total, err: 0, out: out_buf }
}

pub(crate) fn flat_stripe_worker_maps(dir: &DirFd, names: &Bytes, kept: &[heme_walk::RawDirItem], views: &[&[u8]], stripes: &[FlatStripe], order: &[u64], next: &Atomic<u64>, used_bytes: &Atomic<u64>, peak_bytes: &Atomic<u64>, agg_cap: u64, shown_prefix: &[u8], mode: FlatStripeMode, opts: &Options, engine: &Engine) -> Vec<FlatStripeDone> {
let mut buf: Bytes = if views.is_empty() {
Bytes::with_capacity(CHUNK as usize)
} else {
Bytes::new()
};
let mut path_buf: Bytes = Bytes::with_capacity((if matches!(mode, FlatStripeMode::Human) {
256
} else {
0
}) as usize);
let mut done: Vec<FlatStripeDone> = Vec::new();
let is_human: bool = matches!(mode, FlatStripeMode::Human);
let n: u64 = order.len() as u64;
loop {
let slot: u64 = next.fetch_add(1, rt::sync::Ordering::Relaxed);
if slot >= n {
break;
}
let idx: u64 = order[slot as usize];
if idx >= stripes.len() as u64 {
continue;
}
let st: FlatStripe = stripes[idx as usize];
if st.file_idx >= kept.len() as u64 {
continue;
}
if is_human && (agg_cap == 0 || used_bytes.load(rt::sync::Ordering::Relaxed) >= agg_cap) {
done.push(FlatStripeDone { idx, res: flat_stripe_fail(used_bytes, 0, COUNT_RANGE_FALLBACK) });
continue;
}
let res: FlatStripeOut = if st.file_idx < views.len() as u64 && !views[st.file_idx as usize].is_empty() {
run_flat_stripe_mapped(views[st.file_idx as usize], names, kept[st.file_idx as usize], st, used_bytes, peak_bytes, agg_cap, shown_prefix, mode, opts, engine, &mut path_buf)
} else {
if (buf.capacity() as u64) < CHUNK {
buf = Bytes::with_capacity(CHUNK as usize);
}
run_flat_stripe_one(dir, names, kept[st.file_idx as usize], st, used_bytes, peak_bytes, agg_cap, shown_prefix, mode, opts, engine, &mut buf, &mut path_buf)
};
done.push(FlatStripeDone { idx, res });
}
done
}

pub(crate) fn fork_flat_stripes_maps(wi: u64, dir: &DirFd, names: &Bytes, kept: &[heme_walk::RawDirItem], views: &[&[u8]], stripes: &[FlatStripe], order: &[u64], next: &Atomic<u64>, used_bytes: &Atomic<u64>, peak_bytes: &Atomic<u64>, agg_cap: u64, shown_prefix: &[u8], mode: FlatStripeMode, opts: &Options, engine: &Engine, all: &mut Vec<Vec<FlatStripeDone>>) {
let rem_w: u64 = if wi >= PAR_MAX_WORKERS {
PAR_MAX_WORKERS - 1
} else {
wi
};
if rem_w == 0 {
all.push(flat_stripe_worker_maps(dir, names, kept, views, stripes, order, next, used_bytes, peak_bytes, agg_cap, shown_prefix, mode, opts, engine));
return;
}
let parts: Vec<Vec<FlatStripeDone>> = rt::tasks::run_workers::<Vec<FlatStripeDone>>(rem_w + 1, |_wi| flat_stripe_worker_maps(dir, names, kept, views, stripes, order, next, used_bytes, peak_bytes, agg_cap, shown_prefix, mode, opts, engine));
for part in parts {
all.push(part);
}
}

pub(crate) fn fork_flat_stripes(wi: u64, dir: &DirFd, names: &Bytes, kept: &[heme_walk::RawDirItem], stripes: &[FlatStripe], order: &[u64], next: &Atomic<u64>, used_bytes: &Atomic<u64>, peak_bytes: &Atomic<u64>, agg_cap: u64, shown_prefix: &[u8], mode: FlatStripeMode, opts: &Options, engine: &Engine, all: &mut Vec<Vec<FlatStripeDone>>) {
fork_flat_stripes_maps(wi, dir, names, kept, &[], stripes, order, next, used_bytes, peak_bytes, agg_cap, shown_prefix, mode, opts, engine, all);
}

/// Scans forward from `from` in `raw_fd` (up to `max_scan` bytes and `file_sz`) for the first
/// `\n`, returning the byte offset immediately after it, or `None` if none is found.
pub(crate) fn find_next_nl_fd(raw_fd: i32, from: u64, file_sz: u64, max_scan: u64, peek: &mut Bytes) -> Option<u64> {
if from >= file_sz || max_scan == 0 {
return None;
}
let avail: u64 = file_sz - from;
let limit: u64 = if avail < max_scan {
avail
} else {
max_scan
};
let mut scanned: u64 = 0;
let mut step: u64 = PREAD_PEEK;
while scanned < limit {
let rem: u64 = limit - scanned;
let ask: u64 = if rem < step {
rem
} else {
step
};
peek.clear();
let got: u64 = match rt::bytes::bytes_::read_at(peek, raw_fd, from + scanned, ask) { Ok(v) => v, Err(Errno { .. }) => return None, };
if got == 0 {
return None;
}
let nl: u64 = rt::bytes::find_byte(peek, 0, got, NL);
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
/// back cleanly to [[search_walked_direct_reuse]].
pub(crate) fn try_search_flat_striped(dir: &DirFd, names: &Bytes, spans: &[heme_walk::RawDirItem], shown_prefix: &[u8], excludes: &[heme_walk::Glob], root_ig: &heme_walk::RootIgnore, dig: &heme_walk::DirIgnore, opts: &Options, engine: &Engine, cfg: FlatStripeCfg, root_errors: &[Str], totals: &mut Totals, sink: &mut Bytes, ctx: &mut Ctx) -> Result<Option<ParDirOutcome>, Errno> {
if matches!(cfg.sink_mode, SinkMode::LineFlush) {
return Ok(None);
}
let shape: Shape = file_shape(opts);
let mode: FlatStripeMode = match flat_stripe_mode(opts, cfg.color, shape, cfg.workers, spans.len() as u64) { Some(v) => v, None => return Ok(None) };
let agg_cap: u64 = sanitize_caps(cfg.caps).hard_cap;
if matches!(mode, FlatStripeMode::Human) && agg_cap == 0 {
return Ok(None);
}
let has_sub: bool = 'find_24: { for i in 0u64..spans.len() as u64 {
if matches!(spans[i as usize].kind, FileKind::Dir) {
break 'find_24 true;
}
}
false
 };
if has_sub {
return Ok(None);
}
let glob_prefix: Bytes = glob_prefix_bytes_for(shown_prefix);
let glob_parent: Bytes = make_glob_parent_bytes(&glob_prefix, b"");
let mut ig_scratch: heme_walk::EntryScratch = heme_walk::EntryScratch::new();
let mut glob_scratch: heme_walk::EntryScratch = heme_walk::EntryScratch::new();
let empty_rel = &names[..0];
let mut kept: Vec<heme_walk::RawDirItem> = Vec::with_capacity(spans.len());
let nlen: u64 = names.len() as u64;
for i in 0u64..spans.len() as u64 {
let sp: heme_walk::RawDirItem = spans[i as usize];
let off: u64 = sp.off as u64;
let len: u64 = sp.len as u64;
if off > nlen || len > nlen - off {
return Ok(None);
}
let leaf = &names[off as usize..(off + len) as usize];
if keep_dir_entry(opts, excludes, root_ig, dig, &glob_parent, empty_rel, leaf, sp, &mut ig_scratch, &mut glob_scratch) {
kept.push(sp);
}
}
let nf: u64 = kept.len() as u64;
if nf < 2 || nf > FLAT_PAR_MAX_FILES {
return Ok(None);
}
let mut sizes: Vec<u64> = Vec::with_capacity(nf as usize);
let mut skipped: Vec<bool> = Vec::with_capacity(nf as usize);
let mut fallback: Vec<bool> = Vec::with_capacity(nf as usize);
let mut max_sz: u64 = 0;
let mut active_files: u64 = 0;
for fi in 0u64..nf {
let sp: heme_walk::RawDirItem = kept[fi as usize];
let is_reg: bool = matches!(sp.kind, FileKind::File);
let sz: u64 = if is_reg {
flat_entry_size(dir, names, sp, rt::os::AT_SYMLINK_NOFOLLOW)
} else {
0
};
let mut skip: bool = false;
if let Some(lim) = opts.max_filesize && sz > lim {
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
let mut stripes: Vec<FlatStripe> = Vec::with_capacity((nf * 2) as usize);
let mut file_first: Vec<u64> = Vec::with_capacity(nf as usize);
let mut file_count: Vec<u64> = Vec::with_capacity(nf as usize);
let mut maps: Vec<ReadMap> = Vec::with_capacity(nf as usize);
let end_28__ = 'defer_28: {
let use_mmap: bool = cfg!(target_os = "linux") && opts.walk_mmap;
let mut mapped_total: u64 = 0;
let mut peek: Bytes = Bytes::new();
for fi in 0u64..nf {
let first_s: u64 = stripes.len() as u64;
file_first.push(first_s);
let sz: u64 = sizes[fi as usize];
if skipped[fi as usize] || fallback[fi as usize] || sz == 0 || sz <= FLAT_STRIPE_BYTES {
maps.push(rt::ReadMap::empty());
if skipped[fi as usize] || fallback[fi as usize] {
file_count.push(0);
} else if sz == 0 {
fallback[fi as usize] = true;
file_count.push(0);
} else {
if stripes.len() as u64 >= FLAT_MAX_STRIPES {
break 'defer_28 Ok(None);
}
stripes.push(FlatStripe { file_idx: fi, start: 0, end: sz });
file_count.push(1);
}
continue;
}
let sp: heme_walk::RawDirItem = kept[fi as usize];
let fd_res: Result<Fd, i32> = match 'try_30: {
Ok(Ok(match dir.open_file_at_in(names, sp.off as u64, sp.len as u64) { Ok(v) => v, Err(e) => break 'try_30 Err(e) }))
} { Ok(v) => v, Err(Errno { code }) => Err(code), };
let mut planned_ok: bool = false;
let mut too_many: bool = false;
let mut pushed_map: bool = false;
match fd_res {
Err(_) => {},
Ok(fd) => {
{
let live_sz: u64 = rt::os::regular_file_size(fd);
if live_sz == sz && use_mmap && sz >= HUGE && sz <= WALK_MMAP_MAX && sz <= FLAT_MMAP_TOTAL_MAX - mapped_total {
if let Some(m) = rt::os::mmap_ro_fd(fd, sz).ok() {
if rt::ReadMap::len(&m) == sz {
maps.push(m);
pushed_map = true;
} else {
let _closed: bool = match 'try_32: {
match rt::ReadMap::close(m) { Ok(v) => v, Err(e) => break 'try_32 Err(e) };
Ok(true)
} { Ok(v) => v, Err(Errno { .. }) => false, };
}
}
}
let raw_fd: i32 = fd.raw;
let mut bom_ok: bool = true;
if !matches!(opts.encoding, Encoding::None) && live_sz >= 2 {
if pushed_map {
bom_ok = matches!(detect_bom(&rt::ReadMap::view_of(&maps[fi as usize])[..(if sz < 4 {
sz
} else {
4
}) as usize]), BomKind::None);
} else {
if (peek.capacity() as u64) < PREAD_PEEK {
peek = Bytes::with_capacity(PREAD_PEEK as usize);
}
peek.clear();
let pg: u64 = match rt::bytes::bytes_::read_at(&mut peek, raw_fd, 0, 4) { Ok(v) => v, Err(Errno { .. }) => 0, };
bom_ok = pg >= 2 && matches!(detect_bom(&peek), BomKind::None);
}
}
if bom_ok && live_sz == sz {
let mut cur: u64 = 0;
let mut cuts_ok: bool = true;
while sz - cur > FLAT_STRIPE_BYTES {
if stripes.len() as u64 >= FLAT_MAX_STRIPES {
too_many = true;
cuts_ok = false;
break;
}
let target: u64 = cur + FLAT_STRIPE_BYTES;
let cut_opt: Option<u64> = if pushed_map {
let lim: u64 = if sz - target < FLAT_STRIPE_PEEK_MAX {
sz
} else {
target + FLAT_STRIPE_PEEK_MAX
};
let nl: u64 = rt::bytes::find_byte(rt::ReadMap::view_of(&maps[fi as usize]), target, lim, NL);
if nl < lim {
Some(nl + 1)
} else {
None
}
} else {
if (peek.capacity() as u64) < PREAD_PEEK {
peek = Bytes::with_capacity(PREAD_PEEK as usize);
}
find_next_nl_fd(raw_fd, target, sz, FLAT_STRIPE_PEEK_MAX, &mut peek)
};
let Some(cut) = cut_opt else {
cuts_ok = false;
break;
};
stripes.push(FlatStripe { file_idx: fi, start: cur, end: cut });
cur = cut;
}
if cuts_ok {
if cur < sz && stripes.len() as u64 >= FLAT_MAX_STRIPES {
too_many = true;
} else {
if cur < sz {
stripes.push(FlatStripe { file_idx: fi, start: cur, end: sz });
}
planned_ok = true;
}
}
}
}
rt::os::close_quiet(fd);
},
}
if too_many {
break 'defer_28 Ok(None);
}
if !pushed_map {
maps.push(rt::ReadMap::empty());
} else if planned_ok {
mapped_total += sz;
} else {
if let Some(m) = maps.pop().ok_or(NotFound {}).ok() {
let _closed: bool = match 'try_34: {
match rt::ReadMap::close(m) { Ok(v) => v, Err(e) => break 'try_34 Err(e) };
Ok(true)
} { Ok(v) => v, Err(Errno { .. }) => false, };
}
maps.push(rt::ReadMap::empty());
}
if !planned_ok {
if sz >= FLAT_STRIPE_MIN {
break 'defer_28 Ok(None);
}
while stripes.len() as u64 > first_s {
if stripes.pop().ok_or(NotFound {}).is_err() {
break;
}
}
fallback[fi as usize] = true;
file_count.push(0);
} else {
file_count.push(stripes.len() as u64 - first_s);
}
}
let ns: u64 = stripes.len() as u64;
if ns <= 1 {
break 'defer_28 Ok(None);
}
let mut had_error: bool = !root_errors.is_empty();
for ri in 0u64..root_errors.len() as u64 {
if !opts.no_messages {
rt::sys::stdio::eprintln(&fmt_walk_err(&root_errors[ri as usize]));
}
}
let mut order: Vec<u64> = Vec::with_capacity(ns as usize);
for si in 0u64..ns {
order.push(si);
}
rt::sure(rt::vec_::sort_by(&mut order, |&a, &b| -> Result<_, std::convert::Infallible> {
let la: u64 = stripes[a as usize].end - stripes[a as usize].start;
let lb: u64 = stripes[b as usize].end - stripes[b as usize].start;
if la > lb {
Ok(Ordering::Less)
} else if la < lb {
Ok(Ordering::Greater)
} else {
Ok(Ordering::Equal)
}
}));
let capped_w: u64 = if cfg.workers > PAR_MAX_WORKERS {
PAR_MAX_WORKERS
} else {
cfg.workers
};
let eff_w: u64 = if capped_w > ns {
ns
} else {
capped_w
};
let next: Atomic<u64> = rt::Atomic::<u64>::new(0);
let used_bytes: Atomic<u64> = rt::Atomic::<u64>::new(0);
let peak_bytes: Atomic<u64> = rt::Atomic::<u64>::new(0);
let mut all_done: Vec<Vec<FlatStripeDone>> = Vec::with_capacity(eff_w as usize);
if mapped_total > 0 {
let mut views = Vec::with_capacity(nf as usize);
for fi in 0u64..nf {
views.push(rt::ReadMap::view_of(&maps[fi as usize]));
}
fork_flat_stripes_maps(eff_w - 1, dir, names, &kept, &views, &stripes, &order, &next, &used_bytes, &peak_bytes, agg_cap, shown_prefix, mode, opts, engine, &mut all_done);
} else {
fork_flat_stripes(eff_w - 1, dir, names, &kept, &stripes, &order, &next, &used_bytes, &peak_bytes, agg_cap, shown_prefix, mode, opts, engine, &mut all_done);
}
let _ = rt::Atomic::<u64>::into_inner(next);
let _ = rt::Atomic::<u64>::into_inner(used_bytes);
let peak_buffered_bytes: u64 = rt::Atomic::<u64>::into_inner(peak_bytes);
let mut results: Vec<FlatStripeOut> = Vec::with_capacity(ns as usize);
for _si in 0u64..ns {
results.push(FlatStripeOut { count: 0, err: COUNT_RANGE_FALLBACK, out: Bytes::new() });
}
while !all_done.is_empty() {
let mut part: Vec<FlatStripeDone> = match all_done.pop().ok_or(NotFound {}) { Ok(v) => v, Err(NotFound {  }) => break, };
while !part.is_empty() {
let item: FlatStripeDone = match part.pop().ok_or(NotFound {}) { Ok(v) => v, Err(NotFound {  }) => break, };
if item.idx < ns {
results[item.idx as usize] = item.res;
}
}
}
let mut matched: bool = false;
let mut shown_buf: Bytes = Bytes::with_capacity(256);
let mut scratch: Bytes = Bytes::new();
let mut log: FragmentLog = FragmentLog { rows: Bytes::new(), dir_rows: Bytes::new(), dirty: false };
let fcfg: WalkFileCfg = WalkFileCfg { color: cfg.color, shape, early_64k: is_early_stream(opts, shape), sink_mode: cfg.sink_mode, trust_short: lean_trusts_short_eof(dir, false), expect_reg: false, allow_mmap: false };
for fi in 0u64..nf {
if skipped[fi as usize] {
continue;
}
let sp: heme_walk::RawDirItem = kept[fi as usize];
let off: u64 = sp.off as u64;
let len: u64 = sp.len as u64;
shown_buf.clear();
format_shown_dir_into(&mut shown_buf, shown_prefix, b"");
rt::push_bytes(&mut shown_buf, &names[off as usize..(off + len) as usize]);
let first_s: u64 = file_first[fi as usize];
let cnt_s: u64 = file_count[fi as usize];
let mut need_fb: bool = fallback[fi as usize] || cnt_s == 0;
if !need_fb {
for k in 0u64..cnt_s {
if results[(first_s + k) as usize].err != 0 {
need_fb = true;
break;
}
}
}
if need_fb {
for k in 0u64..cnt_s {
results[(first_s + k) as usize].out = Bytes::new();
}
match search_walked_direct_reuse(dir, names, off, len, &mut shown_buf, opts, engine, fcfg, b"", &mut scratch, sink, ctx, &mut log) {
Err(code) => {
if code == libc::EPIPE {
break 'defer_28 Err(Errno { code });
}
had_error = true;
if !opts.no_messages {
rt::sys::stdio::eprintln(&fmt_errno_msg(&shown_buf, code));
}
},
Ok(hit) => {
if record_hit(totals, hit) {
matched = true;
}
},
}
if should_flush(cfg.sink_mode, sink.len() as u64) {
match flush(sink) { Ok(v) => v, Err(e) => break 'defer_28 Err(e) };
}
continue;
}
let mut sum: u64 = 0;
for k in 0u64..cnt_s {
sum += results[(first_s + k) as usize].count;
}
if matches!(mode, FlatStripeMode::Count) {
let is_hit: bool = emit_summary_mode(sink, &shown_buf, opts, shape, sum, 0, cfg.color);
if should_flush(cfg.sink_mode, sink.len() as u64) {
match flush(sink) { Ok(v) => v, Err(e) => break 'defer_28 Err(e) };
}
if record_hit(totals, FileHit { matched: is_hit, matched_lines: sum, matches: 0, searched: sizes[fi as usize], bytes_printed: 0, elapsed_ns: 0 }) {
matched = true;
}
} else {
for k in 0u64..cnt_s {
let ov = &results[(first_s + k) as usize].out;
if !ov.is_empty() {
if matches!(cfg.sink_mode, SinkMode::Flush) {
match write_bytes(sink, ov) { Ok(v) => v, Err(e) => break 'defer_28 Err(e) };
} else {
rt::push_bytes(sink, ov);
}
}
results[(first_s + k) as usize].out = Bytes::new();
}
if should_flush(cfg.sink_mode, sink.len() as u64) {
match flush(sink) { Ok(v) => v, Err(e) => break 'defer_28 Err(e) };
}
if record_hit(totals, FileHit { matched: sum > 0, matched_lines: sum, matches: 0, searched: sizes[fi as usize], bytes_printed: 0, elapsed_ns: 0 }) {
matched = true;
}
}
}
if !matches!(cfg.sink_mode, SinkMode::Buffer) && !sink.is_empty() {
match flush(sink) { Ok(v) => v, Err(e) => break 'defer_28 Err(e) };
}
Ok(Some(ParDirOutcome { matched, had_error, peak_buffered_bytes }))
};
maps.into_iter().for_each(|m: ReadMap| {
let _closed: bool = match 'try_47: {
match rt::ReadMap::close(m) { Ok(v) => v, Err(e) => break 'try_47 Err(e) };
Ok(true)
} { Ok(v) => v, Err(Errno { .. }) => false, };
});
end_28__
}

/// Resolves `-j N` (`0` = auto) to the requested worker count in `1..=PAR_MAX_WORKERS`, capping
/// default auto workers at `min(cpus, PAR_AUTO_MAX_WORKERS)` (`16`).
pub fn par_threads(requested: u64) -> u64 {
if requested == 1 {
return 1;
}
if requested == 0 {
let cpus: u64 = rt::os::cpu_count();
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
