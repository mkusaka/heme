//! `apps/bgrep/walk/par_sched.blood`.
use crate::*;

/// Walks and searches `root_path` across `workers` tasks using `walk.compute_fd_plan` for automatic
/// `RLIMIT_NOFILE` safety (`prlimit --nofile=17` included) and `caps` reorder watermarks.
pub fn par_search_dir_with_caps(root_path: &[u8], prefix_mode: RootPrefix, global_ignore: &Option<Str>, excludes: &[heme_walk::Glob], opts: &Options, engine: &Engine, color: bool, workers: u64, raw_caps: ReorderCaps, sink_mode: SinkMode, totals: &mut Totals, sink: &mut Bytes, ctx: &mut Ctx) -> Result<ParDirOutcome, Errno> {
par_search_dir_inner(root_path, prefix_mode, global_ignore, excludes, opts, engine, color, workers, raw_caps, sink_mode, b"", totals, sink, ctx)
}

pub(crate) fn par_search_dir_inner(root_path: &[u8], prefix_mode: RootPrefix, global_ignore: &Option<Str>, excludes: &[heme_walk::Glob], opts: &Options, engine: &Engine, color: bool, workers: u64, raw_caps: ReorderCaps, sink_mode: SinkMode, frag_bytes: &[u8], totals: &mut Totals, sink: &mut Bytes, ctx: &mut Ctx) -> Result<ParDirOutcome, Errno> {
if let Some(md) = opts.max_depth && md == 0 {
return Ok(ParDirOutcome { matched: false, had_error: false, peak_buffered_bytes: 0 });
}
let caps: ReorderCaps = sanitize_caps(raw_caps);
let plan: heme_walk::FdPlan = heme_walk::compute_fd_plan(if workers <= 1 {
1
} else {
workers
});
if !matches!(sink_mode, SinkMode::Buffer) && !sink.is_empty() {
flush(sink)?;
}
let shown_prefix: Bytes = make_shown_prefix_bytes(root_path, prefix_mode);
let sort_entries: bool = opts.is_sorted() && !opts.stop_on_match();
if !opts.is_sorted() && plan.workers > 1 && opts.no_ignore && opts.ignore_files.is_empty() && !opts.follow && matches!(opts.max_filesize, None) && excludes.is_empty() && opts.globs.is_empty() && matches!(opts.max_depth, None) && matches!(opts.fragments, None) && !opts.search_zip && !opts.null_data && !opts.one_file_system && !opts.types.has_inc && !opts.types.has_exc && is_direct_human(opts, color, file_shape(opts)) {
let cap: u64 = if caps.flush_bytes < OUT_CHUNK {
caps.flush_bytes
} else {
OUT_CHUNK
};
let empty_ig: heme_walk::RootIgnore = heme_walk::RootIgnore::empty();
let empty_dig: heme_walk::DirIgnore = heme_walk::DirIgnore::root(false);
return par_walk_direct_unsorted(root_path, &shown_prefix, &empty_ig, empty_dig, opts, engine, color, plan.workers, cap, sink_mode, false, totals, sink);
}
if !opts.is_sorted() && plan.workers > 1 && opts.no_ignore && opts.ignore_files.is_empty() && !opts.follow && matches!(opts.max_filesize, None) {
let flat_w: u64 = if plan.pin_budget == 0 && plan.workers > 4 {
4
} else {
plan.workers
};
if !matches!(sink_mode, SinkMode::LineFlush) && matches!(flat_stripe_mode(opts, color, file_shape(opts), flat_w, 2), Some(_)) {
let f_cstr: Bytes = make_cstr_bytes(root_path);
if let Some(f_dir) = open_dir_cstr(&f_cstr, true).ok() {
let mut f_dent: Bytes = Bytes::new();
let mut f_names: Bytes = Bytes::new();
let mut f_spans: Vec<heme_walk::RawDirItem> = Vec::new();
if matches!(bgrep_list_dir_raw(&f_dir, opts, ListCfg { has_excludes: !excludes.is_empty(), sort_entries: false }, &mut f_dent, &mut f_names, &mut f_spans).ok(), Some(_)) {
let f_ig: heme_walk::RootIgnore = heme_walk::RootIgnore::empty();
let f_dig: heme_walk::DirIgnore = heme_walk::DirIgnore::root(false);
let f_cfg: FlatStripeCfg = FlatStripeCfg { workers: flat_w, color, sink_mode, caps };
let f_res: Result<Option<ParDirOutcome>, Errno> = match 'try_1: {
Ok(Ok(match try_search_flat_striped(&f_dir, &f_names, &f_spans, &shown_prefix, excludes, &f_ig, &f_dig, opts, engine, f_cfg, &[], totals, sink, ctx) { Ok(v) => v, Err(e) => break 'try_1 Err(e) }))
} { Ok(v) => v, Err(Errno { code }) => Err(Errno { code }), };
match f_res {
Err(Errno { code }) => {
rt::DirFd::close_quiet(f_dir);
return Err(Errno { code });
},
Ok(Some(out_f)) => {
rt::DirFd::close_quiet(f_dir);
return Ok(out_f);
},
Ok(None) => {
let dig_mx: Mutex<heme_walk::DigBank> = rt::Mutex::new(heme_walk::DigBank::new());
let res_l: Result<ParDirOutcome, Errno> = match 'try_2: {
Ok(Ok(match par_walk_unsorted_listed(&dig_mx, UnsortedListedRoot { dir: &f_dir, cstr: &f_cstr, shown_prefix, ig: heme_walk::RootIgnore::empty(), dig: heme_walk::DirIgnore::root(false), errors: &[], names: f_names, spans: &f_spans }, UnsortedWalk { excludes, frag_bytes, opts, engine }, UnsortedPoolCfg { workers: plan.workers, flush_cap: caps.flush_bytes, color, sink_mode }, totals, sink, ctx) { Ok(v) => v, Err(e) => break 'try_2 Err(e) }))
} { Ok(v) => v, Err(Errno { code }) => Err(Errno { code }), };
let _bank: heme_walk::DigBank = rt::Mutex::<heme_walk::DigBank>::into_inner(dig_mx);
rt::DirFd::close_quiet(f_dir);
return Ok(match res_l {
Ok(o) => o,
Err(Errno { code }) => return Err(Errno { code }),
});
},
}
}
rt::DirFd::close_quiet(f_dir);
}
}
let uw = UnsortedWalk { excludes, frag_bytes, opts, engine };
let upc: UnsortedPoolCfg = UnsortedPoolCfg { workers: plan.workers, flush_cap: caps.flush_bytes, color, sink_mode };
let dig_mx: Mutex<heme_walk::DigBank> = rt::Mutex::new(heme_walk::DigBank::new());
let res_u: Result<ParDirOutcome, Errno> = match 'try_3: {
Ok(Ok(match par_walk_unsorted(&dig_mx, root_path, UnsortedWalkRoot { shown_prefix, ig: heme_walk::RootIgnore::empty(), in_repo: false, errors: &[] }, uw, upc, totals, sink, ctx) { Ok(v) => v, Err(e) => break 'try_3 Err(e) }))
} { Ok(v) => v, Err(Errno { code }) => Err(Errno { code }), };
let _bank: heme_walk::DigBank = rt::Mutex::<heme_walk::DigBank>::into_inner(dig_mx);
return Ok(match res_u {
Ok(o) => o,
Err(Errno { code }) => return Err(Errno { code }),
});
}
let root_cstr: Bytes = make_cstr_bytes(root_path);
let rdir_res: Result<DirFd, i32> = match 'try_4: {
Ok(Ok(match open_dir_cstr(&root_cstr, true) { Ok(v) => v, Err(e) => break 'try_4 Err(e) }))
} { Ok(v) => v, Err(Errno { code }) => Err(code), };
let root_dir: DirFd = match rdir_res {
Err(code) => {
if !opts.no_messages {
rt::sys::stdio::eprintln(&fmt_errno_msg(root_path, code));
}
return Ok(ParDirOutcome { matched: false, had_error: true, peak_buffered_bytes: 0 });
},
Ok(d) => d,
};
let mut dent_buf: Bytes = Bytes::new();
let mut root_names: Bytes = Bytes::new();
let mut root_spans: Vec<heme_walk::RawDirItem> = Vec::new();
let rdots_res: Result<heme_walk::DirMeta, i32> = match 'try_5: {
Ok(Ok(match bgrep_list_dir_raw(&root_dir, opts, ListCfg { has_excludes: !excludes.is_empty(), sort_entries }, &mut dent_buf, &mut root_names, &mut root_spans) { Ok(v) => v, Err(e) => break 'try_5 Err(e) }))
} { Ok(v) => v, Err(Errno { code }) => Err(code), };
let dots: heme_walk::DirMeta = match rdots_res {
Err(code) => {
rt::DirFd::close_quiet(root_dir);
if !opts.no_messages {
rt::sys::stdio::eprintln(&fmt_errno_msg(root_path, code));
}
return Ok(ParDirOutcome { matched: false, had_error: true, peak_buffered_bytes: 0 });
},
Ok(d) => d,
};
let mut root_errors: Vec<Str> = Vec::new();
let mut root_ig: heme_walk::RootIgnore = build_root_ignore_scoped(root_path, &root_dir, dots, global_ignore, opts, &mut root_errors);
load_custom_ignore_files(&mut root_ig, opts, &glob_prefix_for(&path_lossy(&shown_prefix)));
let in_repo: bool = ignore_in_repo(opts, root_ig.in_repo);
let mut dig_errors: Vec<Str> = Vec::new();
let root_dig: heme_walk::DirIgnore = root_dir_ignore(&root_dir, root_path, dots, opts, in_repo, &mut dig_errors);
for de in dig_errors.iter() {
root_errors.push(rt::owned(&de));
}
resolve_walk_errors(&mut root_errors);
let scfg: SeqCfg = SeqCfg { in_repo, color, sort_entries, sink_mode };
if plan.workers <= 1 {
return seq_search_dir_fd(root_path, &shown_prefix, root_dir, &root_ig, root_dig.clone_state(), &root_errors, root_names, root_spans, excludes, opts, engine, scfg, frag_bytes, totals, sink, ctx);
}
let flat_w2: u64 = if plan.pin_budget == 0 && plan.workers > 4 {
4
} else {
plan.workers
};
let flat_res: Result<Option<ParDirOutcome>, Errno> = match 'try_7: {
Ok(Ok(match try_search_flat_striped(&root_dir, &root_names, &root_spans, &shown_prefix, excludes, &root_ig, &root_dig, opts, engine, FlatStripeCfg { workers: flat_w2, color, sink_mode: scfg.sink_mode, caps }, &root_errors, totals, sink, ctx) { Ok(v) => v, Err(e) => break 'try_7 Err(e) }))
} { Ok(v) => v, Err(Errno { code }) => Err(Errno { code }), };
match flat_res {
Err(Errno { code }) => {
rt::DirFd::close_quiet(root_dir);
return Err(Errno { code });
},
Ok(Some(out_f)) => {
rt::DirFd::close_quiet(root_dir);
return Ok(out_f);
},
Ok(None) => {},
}
if !opts.is_sorted() {
let has_sub: bool = 'find_8: { for &sp in root_spans.iter() {
if matches!(sp.kind, FileKind::Dir) {
break 'find_8 true;
}
}
false
 };
// The serial small-tree fallback is measured in plain batches; under `-z` one batch is
// [[PAR_ZIP_BATCH_FILES]] archives, so a flat compressed tree still reaches the pool.
if !has_sub && (root_spans.len() as u64) <= walk_batch_files(opts, SORT_BATCH_FILES) && !flat_dir_wants_par(&root_dir, &root_names, &root_spans, opts) {
return seq_search_dir_fd(root_path, &shown_prefix, root_dir, &root_ig, root_dig.clone_state(), &root_errors, root_names, root_spans, excludes, opts, engine, scfg, frag_bytes, totals, sink, ctx);
}
if opts.ignore_files.is_empty() && !opts.follow && matches!(opts.max_filesize, None) && excludes.is_empty() && opts.globs.is_empty() && matches!(opts.max_depth, None) && matches!(opts.fragments, None) && !opts.search_zip && !opts.null_data && !opts.one_file_system && !opts.types.has_inc && !opts.types.has_exc && is_direct_human(opts, color, file_shape(opts)) {
let had_err0: bool = !root_errors.is_empty();
for ri in 0..root_errors.len() as u64 {
if !opts.no_messages {
rt::sys::stdio::eprintln(&fmt_walk_err(&root_errors[ri as usize]));
}
}
let cap: u64 = if caps.flush_bytes < OUT_CHUNK {
caps.flush_bytes
} else {
OUT_CHUNK
};
rt::DirFd::close_quiet(root_dir);
let lean_res: Result<ParDirOutcome, Errno> = match 'try_11: {
Ok(Ok(match par_walk_direct_unsorted(root_path, &shown_prefix, &root_ig, root_dig, opts, engine, color, plan.workers, cap, sink_mode, had_err0, totals, sink) { Ok(v) => v, Err(e) => break 'try_11 Err(e) }))
} { Ok(v) => v, Err(Errno { code }) => Err(Errno { code }), };
match lean_res {
Ok(o) => return Ok(o),
Err(Errno { code }) => return Err(Errno { code }),
}
}
let dig_mx: Mutex<heme_walk::DigBank> = rt::Mutex::new(heme_walk::DigBank::new());
let res_u: Result<ParDirOutcome, Errno> = match 'try_12: {
Ok(Ok(match par_walk_unsorted_listed(&dig_mx, UnsortedListedRoot { dir: &root_dir, cstr: &root_cstr, shown_prefix, ig: root_ig, dig: root_dig, errors: &root_errors, names: root_names, spans: &root_spans }, UnsortedWalk { excludes, frag_bytes, opts, engine }, UnsortedPoolCfg { workers: plan.workers, flush_cap: caps.flush_bytes, color, sink_mode: scfg.sink_mode }, totals, sink, ctx) { Ok(v) => v, Err(e) => break 'try_12 Err(e) }))
} { Ok(v) => v, Err(Errno { code }) => Err(Errno { code }), };
let _bank: heme_walk::DigBank = rt::Mutex::<heme_walk::DigBank>::into_inner(dig_mx);
let out_u: ParDirOutcome = match res_u {
Ok(o) => o,
Err(Errno { code }) => {
rt::DirFd::close_quiet(root_dir);
return Err(Errno { code });
},
};
rt::DirFd::close_quiet(root_dir);
return Ok(out_u);
}
let rlen: u64 = root_path.len() as u64;
let child_rel_off: u32 = (rlen + (if needs_path_sep_in(rt::path::host_flavor(), root_path) {
1
} else {
0
})) as u32;
let glob_prefix: Bytes = glob_prefix_bytes_for(&shown_prefix);
let mut part_errors: Vec<Str> = Vec::new();
let root_run = SortedRun { shown_prefix, glob_prefix, opts, engine };
let root_rules = SortedRules { excludes, root_ig: &root_ig };
let (subdirs, batches, total_steps) = partition_sorted_dir(SortedDir { dir: &root_dir, path_cstr: &root_cstr, rel_off: child_rel_off, depth: 0 }, b"", &root_names, &root_spans, &root_run, root_rules, &root_dig.clone_state(), &mut part_errors);
if subdirs.is_empty() && batches.len() <= 1 {
// Dropped dangling links are no longer reported at all, and `part_errors` (kept links) is
// not forwarded here: `seq_search_dir_fd` re-walks this same span list and reports each
// kept dangling link itself, so forwarding them would print every one twice.
return seq_search_dir_fd(root_path, &root_run.shown_prefix, root_dir, &root_ig, root_dig, &root_errors, root_names, root_spans, excludes, opts, engine, scfg, frag_bytes, totals, sink, ctx);
}
for pe in part_errors.iter() {
root_errors.push(rt::owned(&pe));
}
let root_anc: Vec<DevIno> = if opts.follow {
follow_root_ancestors(&root_dir, root_path)
} else {
Vec::new()
};
let mut root_dir_scope = Scoped::new(root_dir, rt::DirFd::close_quiet);
let root_dir = &mut *root_dir_scope;
// Reserve 1 slot for shared `root_dir` when `RLIMIT_NOFILE` is tight (`pin_budget == 0`):
// `3 stdio + 1 root_dir + 5 * 2 worker FDs = 14 <= 17`.
let cap_pin_w: u64 = if plan.pin_budget == 0 && plan.workers > 5 {
5
} else {
plan.workers
};
let eff_w: u64 = if subdirs.is_empty() && (batches.len() as u64) < cap_pin_w {
batches.len() as u64
} else {
cap_pin_w
};
let half_hard: u64 = caps.hard_cap / 2;
let raw_sub: u64 = if half_hard < SUB_BATCH_MAX {
half_hard
} else {
SUB_BATCH_MAX
};
let sub_batch_cap: u64 = if raw_sub < caps.flush_bytes {
caps.flush_bytes
} else {
raw_sub
};
let qtr_soft: u64 = caps.soft_cap / 4;
let unit_reserve: u64 = if qtr_soft == 0 {
256
} else if qtr_soft < IN_FLIGHT_RESERVE_MAX {
qtr_soft
} else {
IN_FLIGHT_RESERVE_MAX
};
let cfg: WalkRunCfg = WalkRunCfg { color, sink_mode, caps, sub_batch_cap, unit_reserve, max_free_bufs: if eff_w > 2 {
eff_w / 2
} else {
eff_w
} };
let mut init_st: WalkState = WalkState { dirs: vec![new_dir_slot(0, 0, 0, ROOT_DFS_HI)], dig_bank: heme_walk::DigBank::new(), work_heap: Vec::new(), frontier: vec![FrontierFrame { dir_id: 0, step_idx: 0 }], coalesce_out: Bytes::new(), spare_out: Bytes::new(), free_bufs: Vec::new(), coalesce_err: Vec::new(), printed_any: ctx.printed_any, buffered_bytes: 0, in_flight_reserved: 0, active_flush_bytes: 0, peak_buffered_bytes: 0, pending_units: 0, parked_waiters: 0, flushing: false, totals: Totals { searches: 0, matched_files: 0, bytes: 0, lines: 0, matches: 0, bytes_printed: 0, elapsed_ns: 0 }, matched: false, had_error: false, epipe: false, write_errno: 0, flushes_done: 0, heap_scan_queue: Vec::new() };
publish_dir_plan(&mut init_st, 0, 0, Bytes::new(), root_cstr, rlen as u32, root_dig, root_anc, root_errors, subdirs, batches, total_steps, None, false, opts, cfg.max_free_bufs);
let walk_mutex: Mutex<WalkState> = rt::Mutex::new(init_st);
let wake_ch: Channel<()> = rt::Channel::<()>::unbounded();
let captured_out: Mutex<Bytes> = rt::Mutex::new(Bytes::new());
let sorted_pool: SortedPool = SortedPool { mutex: walk_mutex, wake: wake_ch, captured: captured_out, cfg };
rt::tasks::scope(|scope_14__| {
let tok: CancelToken = rt::tasks::scope_token();
let n_w: u64 = if eff_w > 1 {
eff_w
} else {
1
};
rt::tasks::parallel_for(n_w, |_wi| run_sorted_worker(root_dir, root_path, &root_run, root_rules, &sorted_pool, &tok));
});
let SortedPool { mutex: walk_mutex, wake: wake_ch, captured: captured_out, cfg: _sort_cfg } = sorted_pool;
wake_ch.close();
let _ = rt::Channel::into_vec(wake_ch);
let cap_bytes: Bytes = rt::Mutex::into_inner(captured_out);
let mut final_st: WalkState = rt::Mutex::into_inner(walk_mutex);
if final_st.write_errno != 0 {
return Err(Errno { code: final_st.write_errno });
}
if final_st.epipe {
return Err(Errno { code: libc::EPIPE });
}
if !(opts.stop_on_match() && final_st.matched) {
drain_frontier_into_coalesce(&mut final_st, opts, u64::MAX, cfg.max_free_bufs);
}
for msg in final_st.coalesce_err.iter() {
rt::sys::stdio::eprintln(msg);
}
if matches!(sink_mode, SinkMode::Buffer) {
if !cap_bytes.is_empty() {
rt::push_bytes(sink, &cap_bytes);
}
if !final_st.coalesce_out.is_empty() {
rt::push_bytes(sink, &final_st.coalesce_out);
}
} else if !final_st.coalesce_out.is_empty() {
rt::os::write_raw_all(1, &final_st.coalesce_out)?;
}
{ let other = final_st.totals; totals.add(other) };
ctx.printed_any = final_st.printed_any;
Ok(ParDirOutcome { matched: final_st.matched, had_error: final_st.had_error, peak_buffered_bytes: final_st.peak_buffered_bytes })
}

/// Shared configuration for the lean direct-human unsorted walker.
#[derive(Clone, Copy, Debug)]
pub(crate) struct LeanWalkCfg<'a> {
pub(crate) opts: &'a Options,
pub(crate) engine: &'a Engine,
pub(crate) color: bool,
pub(crate) shape: Shape,
pub(crate) early_64k: bool,
pub(crate) workers: u64,
pub(crate) flush_cap: u64,
pub(crate) sink_mode: SinkMode,
pub(crate) shown_prefix: &'a [u8],
pub(crate) root_ig: &'a heme_walk::RootIgnore,
}

/// One directory in the lean unsorted walker (`rel` is `path_cstr[rel_off..len - 1]`).
#[derive(Debug)]
pub(crate) struct LeanDirJob {
pub(crate) path_cstr: Bytes,
pub(crate) rel_off: u32,
pub(crate) depth: u32,
pub(crate) dig_id: u64,
}

/// One donated chunk of files from a directory, inheriting its `trust_short` local-FS probe.
#[derive(Debug)]
pub(crate) struct LeanFileJob {
pub(crate) path_cstr: Bytes,
pub(crate) rel_off: u32,
pub(crate) depth: u32,
pub(crate) trust_short: bool,
pub(crate) names: Bytes,
pub(crate) spans: Vec<heme_walk::RawDirItem>,
}

/// Directory metadata forwarded to `lean_process_files` so remaining spans can be donated on demand.
#[derive(Clone, Copy, Debug)]
pub(crate) struct LeanDirCtx<'a> {
pub(crate) path_cstr: &'a [u8],
pub(crate) rel: &'a [u8],
pub(crate) rel_off: u32,
pub(crate) depth: u32,
pub(crate) trust_short: bool,
}

/// One item in the lean unsorted walker's work channel or per-worker LIFO stack.
#[derive(Debug)]
pub(crate) enum LeanWork {
Dir(LeanDirJob),
Files(LeanFileJob),
}

/// Shared worker output/stop state for the lean unsorted walker.
#[derive(Debug)]
pub(crate) struct LeanOut {
pub(crate) captured: Bytes,
pub(crate) errs: Vec<Str>,
pub(crate) epipe: bool,
pub(crate) write_errno: i32,
}

/// Shared work channel, live/idle counters, and output handle for the lean unsorted walker.
#[derive(Debug)]
pub(crate) struct LeanPool {
pub(crate) ch: Channel<LeanWork>,
pub(crate) live: Atomic<u64>,
pub(crate) idle: Atomic<u32>,
pub(crate) stop: Atomic<u32>,
pub(crate) out: Mutex<LeanOut>,
}

/// Per-worker results merged by the lean unsorted walker.
#[derive(Clone, Copy, Debug)]
pub(crate) struct LeanWorkerRes {
pub(crate) totals: Totals,
pub(crate) matched: bool,
pub(crate) had_error: bool,
}

pub(crate) fn lean_finish(pool: &LeanPool) {
if pool.live.fetch_sub(1, rt::sync::Ordering::AcqRel) == 1 {
pool.ch.close();
}
}

pub(crate) fn lean_release_job(dig_mx: &Mutex<heme_walk::DigBank>, job: LeanDirJob) {
if job.dig_id != 0 {
heme_walk::release_dig(dig_mx, job.dig_id);
}
let LeanDirJob { path_cstr: _, rel_off: _, depth: _, dig_id: _ } = job;
}

pub(crate) fn lean_release_work(dig_mx: &Mutex<heme_walk::DigBank>, work: LeanWork) {
match work {
LeanWork::Dir(job) => lean_release_job(dig_mx, job),
LeanWork::Files(job) => {
let LeanFileJob { path_cstr: _, rel_off: _, depth: _, trust_short: _, names: _, spans: _ } = job;
},
}
}

pub(crate) fn lean_release_stack(dig_mx: &Mutex<heme_walk::DigBank>, local_stack: &mut Vec<LeanWork>) {
while !local_stack.is_empty() {
let it: LeanWork = match local_stack.pop().ok_or(NotFound {}) { Ok(v) => v, Err(NotFound {  }) => break, };
lean_release_work(dig_mx, it);
}
}

pub(crate) fn lean_send_counted(pool: &LeanPool, dig_mx: &Mutex<heme_walk::DigBank>, work: LeanWork) -> bool {
match pool.ch.send(work) {
Ok(_) => true,
Err(e) => {
let back: LeanWork = match e {
SendError::Closed(item) => item,
SendError::Full(item) => item,
};
lean_release_work(dig_mx, back);
let _ = pool.live.fetch_sub(1, rt::sync::Ordering::AcqRel);
false
},
}
}

pub(crate) fn lean_send_work(pool: &LeanPool, dig_mx: &Mutex<heme_walk::DigBank>, work: LeanWork) -> bool {
let _ = pool.live.fetch_add(1, rt::sync::Ordering::AcqRel);
lean_send_counted(pool, dig_mx, work)
}

pub(crate) fn lean_donate_half(dig_mx: &Mutex<heme_walk::DigBank>, pool: &LeanPool, workers: u64, force: bool, local_stack: &mut Vec<LeanWork>) -> u64 {
let n: u64 = local_stack.len() as u64;
if workers <= 1 || n == 0 {
return 0;
}
if !force && pool.idle.load(rt::sync::Ordering::Acquire) == 0 {
return 0;
}
let give: u64 = (n + 1) / 2;
let mut sent: u64 = 0;
for _i in 0..give {
let it: LeanWork = match local_stack.pop().ok_or(NotFound {}) { Ok(v) => v, Err(NotFound {  }) => break, };
if lean_send_counted(pool, dig_mx, it) {
sent += 1;
}
}
sent
}

pub(crate) fn lean_publish_children(dig_mx: &Mutex<heme_walk::DigBank>, pool: &LeanPool, workers: u64, local_stack: &mut Vec<LeanWork>, items: &mut Vec<LeanWork>, force_global: bool) {
let k: u64 = items.len() as u64;
if k == 0 {
return;
}
if pool.stop.load(rt::sync::Ordering::Relaxed) != 0 {
lean_release_stack(dig_mx, items);
return;
}
let _ = pool.live.fetch_add(k, rt::sync::Ordering::AcqRel);
let send_global: bool = workers > 1 && (force_global || pool.idle.load(rt::sync::Ordering::Acquire) > 0 || pool.live.load(rt::sync::Ordering::Relaxed) <= workers * 4);
if send_global {
while !items.is_empty() {
let it: LeanWork = match items.pop().ok_or(NotFound {}) { Ok(v) => v, Err(NotFound {  }) => break, };
let _ = lean_send_counted(pool, dig_mx, it);
}
} else {
while !items.is_empty() {
let it: LeanWork = match items.pop().ok_or(NotFound {}) { Ok(v) => v, Err(NotFound {  }) => break, };
local_stack.push(it);
}
}
}

pub(crate) fn lean_send_file_chunk(pool: &LeanPool, dig_mx: &Mutex<heme_walk::DigBank>, dctx: LeanDirCtx<'_>, names: &[u8], spans: &[heme_walk::RawDirItem], start_i: u64, end_i: u64) {
let count: u64 = end_i - start_i;
let mut cnames: Bytes = Bytes::with_capacity((count * 24) as usize);
let mut cspans: Vec<heme_walk::RawDirItem> = Vec::with_capacity(count as usize);
for ci in start_i..end_i {
let sp: heme_walk::RawDirItem = spans[ci as usize];
let off: u64 = sp.off as u64;
let len: u64 = sp.len as u64;
let noff: u32 = cnames.len() as u64 as u32;
rt::push_bytes(&mut cnames, &names[off as usize..(off + len) as usize]);
rt::push_byte(&mut cnames, 0);
cspans.push(heme_walk::RawDirItem { off: noff, len: sp.len, kind: sp.kind, hidden: sp.hidden, ino: sp.ino, meta: sp.meta });
}
let fj: LeanFileJob = LeanFileJob { path_cstr: lean_copy_bytes(dctx.path_cstr), rel_off: dctx.rel_off, depth: dctx.depth, trust_short: dctx.trust_short, names: cnames, spans: cspans };
let _ = lean_send_work(pool, dig_mx, LeanWork::Files(fj));
}

pub(crate) fn lean_maybe_donate_files(cfg: LeanWalkCfg<'_>, dig_mx: &Mutex<heme_walk::DigBank>, pool: &LeanPool, dctx: LeanDirCtx<'_>, names: &[u8], spans: &[heme_walk::RawDirItem], next_fi: u64, end: &mut u64, for_huge: bool, force_huge: bool, local_stack: &mut Vec<LeanWork>) {
if cfg.workers <= 1 || pool.stop.load(rt::sync::Ordering::Relaxed) != 0 {
return;
}
let idle_n: u64 = pool.idle.load(rt::sync::Ordering::Relaxed) as u64;
if idle_n == 0 && !force_huge {
return;
}
let donated_dirs: u64 = lean_donate_half(dig_mx, pool, cfg.workers, force_huge, local_stack);
if *end <= next_fi {
return;
}
let rem: u64 = *end - next_fi;
if !for_huge {
if idle_n <= donated_dirs || rem < 2 {
return;
}
let rem_idle: u64 = idle_n - donated_dirs;
let parts: u64 = if rem < rem_idle + 1 {
rem
} else {
rem_idle + 1
};
let keep: u64 = rem / parts;
let keep_end: u64 = next_fi + (if keep == 0 {
1
} else {
keep
});
let tail: u64 = *end - keep_end;
let chunks: u64 = if tail < rem_idle {
tail
} else {
rem_idle
};
let mut cur: u64 = keep_end;
for ci in 0..chunks {
let left_chunks: u64 = chunks - ci;
let take: u64 = (*end - cur + left_chunks - 1) / left_chunks;
lean_send_file_chunk(pool, dig_mx, dctx, names, spans, cur, cur + take);
cur += take;
}
*end = keep_end;
return;
}
let want: u64 = if idle_n > donated_dirs {
idle_n - donated_dirs
} else if force_huge {
1
} else {
0
};
if want == 0 {
return;
}
let chunks: u64 = if rem < want {
rem
} else {
want
};
let mut cur: u64 = next_fi;
for ci in 0..chunks {
let left_chunks: u64 = chunks - ci;
let take: u64 = (*end - cur + left_chunks - 1) / left_chunks;
lean_send_file_chunk(pool, dig_mx, dctx, names, spans, cur, cur + take);
cur += take;
}
*end = next_fi;
}

pub(crate) fn lean_note_err(pool: &LeanPool, msg: Str) {
let _ = rt::sure(pool.out.with(|lo: &mut LeanOut| -> Result<_, std::convert::Infallible> {
lo.errs.push(msg);
Ok(0)
}));
}

pub(crate) fn lean_flush(pool: &LeanPool, cfg: LeanWalkCfg<'_>, out: &mut Bytes) {
if out.is_empty() {
return;
}
let werr: i32 = rt::sure(pool.out.with(|lo: &mut LeanOut| -> Result<_, std::convert::Infallible> { if lo.epipe || lo.write_errno != 0 {
if lo.epipe {
Ok(libc::EPIPE)
} else {
Ok(lo.write_errno)
}
} else if matches!(cfg.sink_mode, SinkMode::Buffer) {
rt::push_bytes(&mut lo.captured, out);
Ok(0)
} else {
let ec: i32 = match 'try_23: {
match rt::os::write_raw_all(1, out) { Ok(v) => v, Err(e) => break 'try_23 Err(e) };
Ok(0)
} { Ok(v) => v, Err(Errno { code }) => code, };
if ec != 0 {
if ec == libc::EPIPE {
lo.epipe = true;
} else {
lo.write_errno = ec;
}
}
Ok(ec)
} }));
out.clear();
if out.capacity() as u64 > FLUSH_COALESCE_BYTES {
*out = Bytes::new();
}
if werr != 0 {
pool.stop.store(1, rt::sync::Ordering::Release);
pool.ch.close();
}
}

pub(crate) fn lean_make_child_dir(parent: &Bytes, parent_rel_off: u32, parent_depth: u32, leaf: &[u8], dig_id: u64) -> LeanDirJob {
let plen: u64 = if !parent.is_empty() {
parent.len() as u64 - 1
} else {
0
};
let pv = &parent[..plen as usize];
let flavor: PathFlavor = rt::path::host_flavor();
let need_sep: bool = needs_path_sep_in(flavor, pv);
let mut out: Bytes = Bytes::with_capacity((plen + (if need_sep {
1
} else {
0
}) + leaf.len() as u64 + 1) as usize);
rt::push_bytes(&mut out, pv);
if need_sep {
rt::push_byte(&mut out, path_sep_for(flavor));
}
let leaf_off: u32 = out.len() as u64 as u32;
rt::push_bytes(&mut out, leaf);
rt::push_byte(&mut out, 0);
let child_rel_off: u32 = if parent_depth == 0 {
leaf_off
} else {
parent_rel_off
};
LeanDirJob { path_cstr: out, rel_off: child_rel_off, depth: parent_depth + 1, dig_id }
}

pub(crate) fn lean_copy_bytes(src: &[u8]) -> Bytes {
let mut out: Bytes = Bytes::with_capacity(src.len());
rt::push_bytes(&mut out, src);
out
}

pub(crate) fn lean_process_files(cfg: LeanWalkCfg<'_>, dig_mx: &Mutex<heme_walk::DigBank>, dir: &DirFd, dctx: LeanDirCtx<'_>, names: &Bytes, spans: &[heme_walk::RawDirItem], pool: &LeanPool, thresh: u64, local_stack: &mut Vec<LeanWork>, shown_buf: &mut Bytes, scratch: &mut Bytes, out: &mut Bytes, ctx: &mut Ctx, log: &mut FragmentLog, totals: &mut Totals, matched: &mut bool, had_error: &mut bool) {
let shape: Shape = cfg.shape;
let fcfg: WalkFileCfg = WalkFileCfg { color: cfg.color, shape, early_64k: cfg.early_64k, sink_mode: SinkMode::Buffer, expect_reg: false, trust_short: false, allow_mmap: false };
format_shown_dir_into(shown_buf, cfg.shown_prefix, dctx.rel);
let prefix_len: u64 = shown_buf.len() as u64;
let mut fi: u64 = 0;
let mut end: u64 = spans.len() as u64;
while fi < end {
if pool.stop.load(rt::sync::Ordering::Relaxed) != 0 {
break;
}
if cfg.workers > 1 && pool.idle.load(rt::sync::Ordering::Relaxed) > 0 {
lean_maybe_donate_files(cfg, dig_mx, pool, dctx, names, spans, fi, &mut end, false, false, local_stack);
}
let sp: heme_walk::RawDirItem = spans[fi as usize];
let off: u64 = sp.off as u64;
let len: u64 = sp.len as u64;
shown_buf.truncate(prefix_len as usize);
rt::push_bytes(shown_buf, &names[off as usize..(off + len) as usize]);
let step: WalkFileStep = par_walked_step(dir, names, off, len, shown_buf, cfg.opts, cfg.engine, fcfg, dctx.trust_short && matches!(sp.kind, FileKind::File), b"", scratch, out, ctx, log);
let res: Result<FileHit, i32> = match step {
WalkFileStep::Done(r) => r,
WalkFileStep::Huge { fd: hfd, size, .. } => {
if cfg.workers > 1 {
let force_huge: bool = size >= PAR_HUGE_MIN;
if force_huge || pool.idle.load(rt::sync::Ordering::Relaxed) > 0 {
lean_maybe_donate_files(cfg, dig_mx, pool, dctx, names, spans, fi + 1, &mut end, true, force_huge, local_stack);
}
}
let r: Result<FileHit, i32> = match 'try_25: {
let _hfd_guard = Scoped::new(hfd, rt::os::close_quiet);
let shown_v = &*shown_buf;
let paint: Paint = make_paint(shown_v, cfg.opts, cfg.color, shape);
let mapped: Option<FileHit> = if cfg.opts.walk_mmap {
match try_search_walked_huge_mapped(shown_v, cfg.opts, cfg.engine, hfd, size, scratch, out, ctx, &paint, shape, SinkMode::Buffer) { Ok(v) => v, Err(e) => break 'try_25 Err(e) }
} else {
None
};
Ok(match mapped {
Some(hit) => Ok(hit),
None => Ok(match huge_search_serial(shown_v, cfg.opts, cfg.engine, scratch, out, ctx, &paint, shape, hfd, size, PathOrigin::Walked, CHUNK, SinkMode::Buffer) { Ok(v) => v, Err(e) => break 'try_25 Err(e) }),
})
} { Ok(v) => v, Err(rt::OneOf2::A(Errno { code })) => Err(code), Err(rt::OneOf2::B(NotFound {  })) => Err(libc::EINVAL), };
shrink_scratch_if_large(scratch);
r
},
};
match res {
Err(code) => {
if code == libc::EPIPE {
pool.stop.store(1, rt::sync::Ordering::Release);
pool.ch.close();
break;
}
*had_error = true;
if !cfg.opts.no_messages {
lean_note_err(pool, fmt_errno_msg(shown_buf, code));
}
},
Ok(hit) => {
if record_hit(totals, hit) {
*matched = true;
}
},
}
if out.len() as u64 >= thresh {
lean_flush(pool, cfg, out);
}
fi += 1;
}
}

pub(crate) fn run_lean_worker(cfg: LeanWalkCfg<'_>, dig_mx: &Mutex<heme_walk::DigBank>, pool: &LeanPool) -> LeanWorkerRes {
let mut dent_buf: Bytes = Bytes::new();
let mut names: Bytes = Bytes::new();
let mut spans: Vec<heme_walk::RawDirItem> = Vec::new();
let mut kept_dirs: Vec<heme_walk::RawDirItem> = Vec::new();
let mut kept_files: Vec<heme_walk::RawDirItem> = Vec::new();
let mut children: Vec<LeanWork> = Vec::new();
let mut local_stack: Vec<LeanWork> = Vec::new();
let mut ig_scratch: heme_walk::EntryScratch = heme_walk::EntryScratch::new();
let mut glob_scratch: heme_walk::EntryScratch = heme_walk::EntryScratch::new();
let mut shown_buf: Bytes = Bytes::with_capacity(256);
let mut scratch: Bytes = Bytes::with_capacity(READ_BLOCK as usize);
let mut out: Bytes = Bytes::new();
let mut ctx: Ctx = Ctx::new(cfg.opts.before, cfg.opts.after);
let mut log = FragmentLog { rows: Bytes::new(), dir_rows: Bytes::new(), dirty: false };
let mut totals: Totals = Totals { searches: 0, matched_files: 0, bytes: 0, lines: 0, matches: 0, bytes_printed: 0, elapsed_ns: 0 };
let mut matched: bool = false;
let mut had_error: bool = false;
let thresh: u64 = if matches!(cfg.sink_mode, SinkMode::LineFlush) {
1
} else {
cfg.flush_cap
};
loop {
if pool.stop.load(rt::sync::Ordering::Relaxed) != 0 {
lean_release_stack(dig_mx, &mut local_stack);
pool.ch.close();
break;
}
let _ = lean_donate_half(dig_mx, pool, cfg.workers, false, &mut local_stack);
let work: LeanWork = if !local_stack.is_empty() {
match local_stack.pop().ok_or(NotFound {}) { Ok(v) => v, Err(NotFound {  }) => break, }
} else {
if cfg.workers > 1 {
let _ = pool.idle.fetch_add(1, rt::sync::Ordering::AcqRel);
}
let recv_opt: Option<LeanWork> = pool.ch.recv().ok();
if cfg.workers > 1 {
let _ = pool.idle.fetch_sub(1, rt::sync::Ordering::AcqRel);
}
match recv_opt {
Some(j) => j,
None => break,
}
};
if pool.stop.load(rt::sync::Ordering::Relaxed) != 0 {
lean_release_work(dig_mx, work);
lean_release_stack(dig_mx, &mut local_stack);
pool.ch.close();
break;
}
match work {
LeanWork::Dir(job) => {
let path_len: u64 = if !job.path_cstr.is_empty() {
job.path_cstr.len() as u64 - 1
} else {
0
};
let ro: u64 = job.rel_off as u64;
let opened: Result<DirFd, i32> = match 'try_27: {
Ok(Ok(match open_dir_cstr(&job.path_cstr, job.depth == 0) { Ok(v) => v, Err(e) => break 'try_27 Err(e) }))
} { Ok(v) => v, Err(Errno { code }) => Err(code), };
match opened {
Err(code) => {
had_error = true;
if job.dig_id != 0 {
heme_walk::release_dig(dig_mx, job.dig_id);
}
if !cfg.opts.no_messages {
lean_note_err(pool, fmt_errno_msg(rt::text::from_utf8_lossy(&(&job.path_cstr)[..path_len as usize]).as_bytes(), code));
}
if pool.stop.load(rt::sync::Ordering::Relaxed) == 0 {
lean_finish(pool);
} else {
lean_release_stack(dig_mx, &mut local_stack);
break;
}
continue;
},
Ok(dir) => {
let mut dir_scope = Scoped::new(dir, rt::DirFd::close_quiet);
let dir = &mut *dir_scope;
let dots_res: Result<heme_walk::DirMeta, i32> = match 'try_28: {
Ok(Ok(match bgrep_list_dir_raw(dir, cfg.opts, ListCfg { has_excludes: false, sort_entries: false }, &mut dent_buf, &mut names, &mut spans) { Ok(v) => v, Err(e) => break 'try_28 Err(e) }))
} { Ok(v) => v, Err(Errno { code }) => Err(code), };
let dots_opt: Option<heme_walk::DirMeta> = match dots_res {
Err(code) => {
had_error = true;
if job.dig_id != 0 {
heme_walk::release_dig(dig_mx, job.dig_id);
}
if !cfg.opts.no_messages {
lean_note_err(pool, fmt_errno_msg(rt::text::from_utf8_lossy(&(&job.path_cstr)[..path_len as usize]).as_bytes(), code));
}
None
},
Ok(d) => Some(d),
};
match dots_opt {
Some(dots) => {
kept_dirs.clear();
kept_files.clear();
children.clear();
let rel_v = if path_len > ro {
&(&job.path_cstr)[ro as usize..path_len as usize]
} else {
&(&job.path_cstr)[..0]
};
let mut sub_dig: u64 = 0;
if cfg.opts.no_ignore {
for si in 0..spans.len() as u64 {
let sp: heme_walk::RawDirItem = spans[si as usize];
if matches!(sp.kind, FileKind::Dir) {
kept_dirs.push(sp);
} else if matches!(sp.kind, FileKind::File) {
kept_files.push(sp);
}
}
} else {
let mut dig: heme_walk::DirIgnore = heme_walk::resolve_dig(dig_mx, job.dig_id);
let dir_is_clean: bool = !matches!(dots.local_git, Some(_)) && !dots.has_gitignore && !dots.has_ignore && !dots.has_rgignore && !dots.has_fdignore;
if job.depth > 0 && !dir_is_clean {
let mut werrs: Vec<Str> = Vec::new();
let _ = dig.extend_in_dir_options(dir, &(&job.path_cstr)[..path_len as usize], rel_v, dots, gitignore_policy(cfg.opts), ignore_opts(cfg.opts), &mut werrs);
resolve_walk_errors(&mut werrs);
if !werrs.is_empty() {
had_error = true;
if !cfg.opts.no_messages {
for bad in werrs.iter() {
lean_note_err(pool, fmt_walk_err(bad));
}
}
}
}
for si in 0..spans.len() as u64 {
let sp: heme_walk::RawDirItem = spans[si as usize];
let off: u64 = sp.off as u64;
let len: u64 = sp.len as u64;
let leaf = &(&names)[off as usize..(off + len) as usize];
let keep: bool = keep_dir_entry(cfg.opts, &[], cfg.root_ig, &dig, rel_v, rel_v, leaf, sp, &mut ig_scratch, &mut glob_scratch);
if keep {
if matches!(sp.kind, FileKind::Dir) {
kept_dirs.push(sp);
} else {
kept_files.push(sp);
}
}
}
if !kept_dirs.is_empty() && !(job.depth > 0 && job.dig_id == 0 && dir_is_clean) {
sub_dig = heme_walk::publish_dig(dig_mx, dig, kept_dirs.len() as u64);
} else {
let _ = dig;
}
}
for di in 0..kept_dirs.len() as u64 {
let sp: heme_walk::RawDirItem = kept_dirs[di as usize];
let off: u64 = sp.off as u64;
let len: u64 = sp.len as u64;
let leaf = &(&names)[off as usize..(off + len) as usize];
children.push(LeanWork::Dir(lean_make_child_dir(&job.path_cstr, job.rel_off, job.depth, leaf, sub_dig)));
}
lean_publish_children(dig_mx, pool, cfg.workers, &mut local_stack, &mut children, job.depth <= 1);
if !kept_files.is_empty() && pool.stop.load(rt::sync::Ordering::Relaxed) == 0 {
let trust_short: bool = lean_trusts_short_eof(dir, cfg.opts.follow);
let dctx = LeanDirCtx { path_cstr: &job.path_cstr, rel: rel_v, rel_off: if job.depth == 0 {
path_len as u32
} else {
job.rel_off
}, depth: job.depth, trust_short };
if job.depth == 0 && kept_dirs.is_empty() && cfg.workers > 1 && kept_files.len() > 1 && (kept_files.len() as u64) <= PAR_BATCH_FILES && flat_dir_wants_par(dir, &names, &kept_files, cfg.opts) {
let ordered: Vec<heme_walk::RawDirItem> = sort_spans_desc_by_size(dir, &names, &kept_files, cfg.opts);
for ki in 1..ordered.len() as u64 {
lean_send_file_chunk(pool, dig_mx, dctx, &names, &ordered, ki, ki + 1);
}
lean_process_files(cfg, dig_mx, dir, dctx, &names, &(&ordered)[..1], pool, thresh, &mut local_stack, &mut shown_buf, &mut scratch, &mut out, &mut ctx, &mut log, &mut totals, &mut matched, &mut had_error);
} else {
lean_process_files(cfg, dig_mx, dir, dctx, &names, &kept_files, pool, thresh, &mut local_stack, &mut shown_buf, &mut scratch, &mut out, &mut ctx, &mut log, &mut totals, &mut matched, &mut had_error);
}
}
},
None => {},
}
if pool.stop.load(rt::sync::Ordering::Relaxed) == 0 {
lean_finish(pool);
} else {
lean_release_stack(dig_mx, &mut local_stack);
break;
}
},
}
},
LeanWork::Files(job) => {
let path_len: u64 = if !job.path_cstr.is_empty() {
job.path_cstr.len() as u64 - 1
} else {
0
};
let ro: u64 = job.rel_off as u64;
let opened: Result<DirFd, i32> = match 'try_34: {
Ok(Ok(match open_dir_cstr(&job.path_cstr, job.depth == 0) { Ok(v) => v, Err(e) => break 'try_34 Err(e) }))
} { Ok(v) => v, Err(Errno { code }) => Err(code), };
match opened {
Err(code) => {
had_error = true;
if !cfg.opts.no_messages {
lean_note_err(pool, fmt_errno_msg(rt::text::from_utf8_lossy(&(&job.path_cstr)[..path_len as usize]).as_bytes(), code));
}
if pool.stop.load(rt::sync::Ordering::Relaxed) == 0 {
lean_finish(pool);
} else {
lean_release_stack(dig_mx, &mut local_stack);
break;
}
},
Ok(dir) => {
let mut dir_scope = Scoped::new(dir, rt::DirFd::close_quiet);
let dir = &mut *dir_scope;
let rel_v = if path_len > ro {
&(&job.path_cstr)[ro as usize..path_len as usize]
} else {
&(&job.path_cstr)[..0]
};
let dctx = LeanDirCtx { path_cstr: &job.path_cstr, rel: rel_v, rel_off: job.rel_off, depth: job.depth, trust_short: job.trust_short };
lean_process_files(cfg, dig_mx, dir, dctx, &job.names, &job.spans, pool, thresh, &mut local_stack, &mut shown_buf, &mut scratch, &mut out, &mut ctx, &mut log, &mut totals, &mut matched, &mut had_error);
if pool.stop.load(rt::sync::Ordering::Relaxed) == 0 {
lean_finish(pool);
} else {
lean_release_stack(dig_mx, &mut local_stack);
break;
}
},
}
},
}
}
lean_release_stack(dig_mx, &mut local_stack);
lean_flush(pool, cfg, &mut out);
LeanWorkerRes { totals, matched, had_error }
}

/// Fast unordered parallel walk for the common direct-human, small-file shape.
/// Each worker keeps a private LIFO stack and donates queued directories or remaining file spans
/// (and remaining siblings before streaming a huge file) when peer workers are idle, avoiding both
/// global-channel lock traffic and BFS tail stragglers on deep heavy directories.
pub(crate) fn par_walk_direct_unsorted(root_path: &[u8], shown_prefix: &[u8], root_ig: &heme_walk::RootIgnore, root_dig: heme_walk::DirIgnore, opts: &Options, engine: &Engine, color: bool, workers: u64, flush_cap: u64, sink_mode: SinkMode, init_had_error: bool, totals: &mut Totals, sink: &mut Bytes) -> Result<ParDirOutcome, Errno> {
let shape: Shape = file_shape(opts);
let cfg = LeanWalkCfg { opts, engine, color, shape, early_64k: is_early_stream(opts, shape), workers, flush_cap, sink_mode, shown_prefix, root_ig };
let dig_mx: Mutex<heme_walk::DigBank> = rt::Mutex::new(heme_walk::DigBank::new());
let root_dig_id: u64 = if opts.no_ignore {
let _ = root_dig;
0
} else {
heme_walk::publish_dig(&dig_mx, root_dig, 1)
};
let work_ch: Channel<LeanWork> = rt::Channel::<LeanWork>::unbounded();
let seed_cstr: Bytes = make_cstr_bytes(root_path);
let seed_len: u64 = if !seed_cstr.is_empty() {
seed_cstr.len() as u64 - 1
} else {
0
};
let seed: LeanDirJob = LeanDirJob { path_cstr: seed_cstr, rel_off: seed_len as u32, depth: 0, dig_id: root_dig_id };
let _ = work_ch.send(LeanWork::Dir(seed));
let live: Atomic<u64> = rt::Atomic::<u64>::new(1);
let idle: Atomic<u32> = rt::Atomic::<u32>::new(0);
let stop: Atomic<u32> = rt::Atomic::<u32>::new(0);
let out_mx: Mutex<LeanOut> = rt::Mutex::new(LeanOut { captured: Bytes::new(), errs: Vec::new(), epipe: false, write_errno: 0 });
let pool: LeanPool = LeanPool { ch: work_ch, live, idle, stop, out: out_mx };
let n_w: u64 = if workers > 1 {
workers
} else {
1
};
let w_outs: Vec<LeanWorkerRes> = rt::tasks::run_workers::<LeanWorkerRes>(n_w, |_wi| run_lean_worker(cfg, &dig_mx, &pool));
let LeanPool { ch: work_ch, live, idle, stop, out: out_mx } = pool;
let mut rest: Vec<LeanWork> = rt::Channel::<LeanWork>::into_vec(work_ch);
while !rest.is_empty() {
let gone: LeanWork = match rest.pop().ok_or(NotFound {}) { Ok(v) => v, Err(NotFound {  }) => break, };
lean_release_work(&dig_mx, gone);
}
let _bank: heme_walk::DigBank = rt::Mutex::<heme_walk::DigBank>::into_inner(dig_mx);
let _ = rt::Atomic::<u64>::into_inner(live);
let _ = rt::Atomic::<u32>::into_inner(idle);
let _ = rt::Atomic::<u32>::into_inner(stop);
let lo: LeanOut = rt::Mutex::<LeanOut>::into_inner(out_mx);
if lo.write_errno != 0 {
return Err(Errno { code: lo.write_errno });
}
if lo.epipe {
return Err(Errno { code: libc::EPIPE });
}
for msg in lo.errs.iter() {
rt::sys::stdio::eprintln(msg);
}
if matches!(sink_mode, SinkMode::Buffer) && !lo.captured.is_empty() {
rt::push_bytes(sink, &lo.captured);
}
let mut matched: bool = false;
let mut had_error: bool = init_had_error;
for &r in w_outs.iter() {
{ let other = r.totals; totals.add(other) };
if r.matched {
matched = true;
}
if r.had_error {
had_error = true;
}
}
Ok(ParDirOutcome { matched, had_error, peak_buffered_bytes: 0 })
}

/// Production entry point using `default_reorder_caps()` with a zero-copy mmap'd fragment cache view.
pub fn par_search_dir_cached(root_path: &[u8], prefix_mode: RootPrefix, global_ignore: &Option<Str>, excludes: &[heme_walk::Glob], opts: &Options, engine: &Engine, color: bool, workers: u64, sink_mode: SinkMode, frag_bytes: &[u8], totals: &mut Totals, sink: &mut Bytes, ctx: &mut Ctx) -> Result<ParDirOutcome, Errno> {
par_search_dir_inner(root_path, prefix_mode, global_ignore, excludes, opts, engine, color, workers, default_reorder_caps(), sink_mode, frag_bytes, totals, sink, ctx)
}

/// Production entry point using `default_reorder_caps()`.
pub fn par_search_dir(root_path: &[u8], prefix_mode: RootPrefix, global_ignore: &Option<Str>, excludes: &[heme_walk::Glob], opts: &Options, engine: &Engine, color: bool, workers: u64, sink_mode: SinkMode, totals: &mut Totals, sink: &mut Bytes, ctx: &mut Ctx) -> Result<ParDirOutcome, Errno> {
par_search_dir_with_caps(root_path, prefix_mode, global_ignore, excludes, opts, engine, color, workers, default_reorder_caps(), sink_mode, totals, sink, ctx)
}
