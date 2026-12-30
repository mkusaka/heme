//! `apps/bgrep/walk/par.blood`.
use crate::*;

/// Sorted walk: the bank rides on `WalkState`, so resolving is one more step of the walk lock.
/// The operations themselves are `walk.DigBank`'s (one implementation, shared with `bfd`).
pub fn take_dig(walk_mutex: &Mutex<WalkState>, dig_id: u64) -> heme_walk::DirIgnore {
if dig_id == 0 {
return heme_walk::DirIgnore::root(false);
}
rt::sure(walk_mutex.with(|st: &mut WalkState| -> Result<_, std::convert::Infallible> { Ok(heme_walk::DigBank::take(&mut st.dig_bank, dig_id)) }))
}

/// Stores `ig` owned by `init_refs` queued sorted jobs (bgrep's name for `walk.DigBank.publish`).
pub fn bank_publish(bank: &mut heme_walk::DigBank, dig: heme_walk::DirIgnore, init_refs: u64) -> u64 {
heme_walk::DigBank::publish(bank, dig, init_refs)
}

/// Sorted walk cancel path: drop the queued job's reference without materializing a clone.
pub fn release_sorted_dig(walk_mutex: &Mutex<WalkState>, dig_id: u64) {
if dig_id == 0 {
return;
}
rt::sure(walk_mutex.with(|st: &mut WalkState| -> Result<_, std::convert::Infallible> { { heme_walk::DigBank::release(&mut st.dig_bank, dig_id); Ok(()) } }));
}

/// Releases the ignore snapshot of every queued directory job before a stopped walk drops them.
pub fn release_heap_digs(st: &mut WalkState) {
let n: u64 = st.work_heap.len() as u64;
let mut i: u64 = 0;
while i < n {
match st.work_heap.pop().ok_or(NotFound {}) {
Ok(it) => match it {
WorkItem::Dir(dt) => heme_walk::DigBank::release(&mut st.dig_bank, dt.dig_id),
WorkItem::Files(_) => {},
},
Err(NotFound {  }) => break,
}
i += 1;
}
}

/// Immutable per-run settings every worker of one sorted pool shares.
#[derive(Debug)]
pub(crate) struct SortedRun<'a> {
pub(crate) shown_prefix: Bytes,
pub(crate) glob_prefix: Bytes,
pub(crate) opts: &'a Options,
pub(crate) engine: &'a Engine,
}

/// The skip rules of one walk root: its exclude globs and inherited ignore state.
#[derive(Clone, Copy, Debug)]
pub(crate) struct SortedRules<'a> {
pub(crate) excludes: &'a [heme_walk::Glob],
pub(crate) root_ig: &'a heme_walk::RootIgnore,
}

/// Shared handles and sizing of one sorted worker pool.
#[derive(Debug)]
pub(crate) struct SortedPool {
pub(crate) mutex: Mutex<WalkState>,
pub(crate) wake: Channel<()>,
pub(crate) captured: Mutex<Bytes>,
pub(crate) cfg: WalkRunCfg,
}

/// One sorted worker's reusable buffers: its directory listing, match scratch and context ring.
#[derive(Debug)]
pub(crate) struct SortedWorker {
pub(crate) log: FragmentLog,
pub(crate) list: SortedListBufs,
pub(crate) scratch: Bytes,
pub(crate) ctx: Ctx,
}

/// The raw listing scratch one worker fills before splitting a directory into work.
#[derive(Debug)]
pub(crate) struct SortedListBufs {
pub(crate) dent: Bytes,
pub(crate) names: Bytes,
pub(crate) spans: Vec<heme_walk::RawDirItem>,
}

/// Where a queued file batch's directory lives, for reopening it under the walk root.
#[derive(Debug)]
pub(crate) struct SortedDirRef {
pub(crate) rel: Bytes,
pub(crate) cstr: Bytes,
pub(crate) off: u32,
}

/// The directory handle and tree position whose listing partition_sorted_dir splits.
#[derive(Clone, Copy, Debug)]
pub(crate) struct SortedDir<'a> {
pub(crate) dir: &'a DirFd,
pub(crate) path_cstr: &'a Bytes,
pub(crate) rel_off: u32,
pub(crate) depth: u32,
}

/// One file batch of a listed directory: its slot in the sorted plan plus the buffers it fills.
#[derive(Debug)]
pub(crate) struct SortedBatchJob {
pub(crate) dir_id: u32,
pub(crate) dfs_key: u64,
pub(crate) step_idx: u32,
pub(crate) batch_idx: u32,
pub(crate) start_i: u64,
pub(crate) total_n: u64,
pub(crate) reserved: u64,
pub(crate) names: Bytes,
pub(crate) spans: Vec<heme_walk::RawDirItem>,
pub(crate) out: Bytes,
}

/// A walked file too large to search inline, plus the batch slot its chunked output belongs to.
#[derive(Debug)]
pub(crate) struct SortedHugeJob {
pub(crate) fd: Fd,
pub(crate) size: u64,
pub(crate) dir_id: u32,
pub(crate) batch_idx: u32,
}

/// Batch-wide output state a chunked huge file carries across its chunks.
#[derive(Clone, Copy, Debug)]
pub(crate) struct SortedStreamProg {
pub(crate) first_seen: bool,
pub(crate) starts_sep: bool,
}

pub(crate) fn partition_sorted_dir(sd: SortedDir<'_>, rel: &[u8], names: &Bytes, spans: &[heme_walk::RawDirItem], run: &SortedRun<'_>, rules: SortedRules<'_>, dig: &heme_walk::DirIgnore, walk_errors: &mut Vec<Str>) -> (Vec<PendingChildDir>, Vec<FileBatch>, u32) {
let mut subdirs: Vec<PendingChildDir> = Vec::new();
let mut batches: Vec<FileBatch> = Vec::new();
let mut cur_names: Bytes = Bytes::new();
let mut cur_spans: Vec<heme_walk::RawDirItem> = Vec::new();
let glob_parent: Bytes = make_glob_parent_bytes(&run.glob_prefix, rel);
let mut ig_scratch: heme_walk::EntryScratch = heme_walk::EntryScratch::new();
let mut glob_scratch: heme_walk::EntryScratch = heme_walk::EntryScratch::new();
let descend: bool = can_descend_depth(run.opts, sd.depth as u64);
// A directory with no subdirectories (the common leaf package dir) keeps its plain files in
// one large sorted batch so the worker that listed it can search the whole directory inline
// with the open DirFd and reusable path buffer, avoiding per-batch task dispatch, directory
// reopen and duplicate shown-path allocation. Directories with children keep the small
// frontier batch size; `-z` keeps archive-extension files in tiny batches.
let has_dirs: bool = 'find_2: { for &sp in spans.iter() {
if matches!(sp.kind, FileKind::Dir) {
break 'find_2 true;
}
}
false
 };
let plain_batch_files: u64 = if sd.depth > 0 && !has_dirs && !run.opts.search_zip {
256
} else if sd.depth == 0 && !has_dirs && !run.opts.search_zip && flat_dir_wants_par(sd.dir, names, spans, run.opts) {
1
} else {
SORT_BATCH_FILES
};
let mut cur_zip: bool = false;
let mut order_pos: u32 = 0;
for &sp in spans.iter() {
let is_dir: bool = matches!(sp.kind, FileKind::Dir);
let is_broken_sym: bool = run.opts.follow && matches!(sp.kind, FileKind::Symlink);
let off: u64 = sp.off as u64;
let len: u64 = sp.len as u64;
let leaf = &names[off as usize..(off + len) as usize];
let keep: bool = keep_dir_entry(run.opts, rules.excludes, rules.root_ig, dig, &glob_parent, rel, leaf, sp, &mut ig_scratch, &mut glob_scratch);
if !keep {
continue;
}
if is_broken_sym {
// A *kept* dangling link is diagnosed here too: `--files` never opens the file, so
// leaving it in a `FileBatch` would print the broken target and exit 0 instead of
// diagnosing it (`rg -L --files` reports it and exits 2). It never enters a batch, so
// the file-open path cannot report it a second time.
let eshown: Bytes = format_shown_leaf(&run.shown_prefix, rel, leaf, true, rt::path::host_flavor());
walk_errors.push(fmt_errno_msg(&eshown, broken_symlink_errno(sd.dir, names, off, len)));
continue;
}
if is_dir {
if !descend {
continue;
}
if one_fs_crosses(run.opts, sd.dir, names, off, len) {
continue;
}
if !cur_spans.is_empty() {
batches.push(FileBatch { names: cur_names, spans: cur_spans, order_pos });
cur_names = Bytes::new();
cur_spans = Vec::new();
cur_zip = false;
order_pos += 1;
}
let lf = &names[off as usize..(off + len) as usize];
let (crel, ccstr) = (join_rel_bytes(rel, lf, rt::path::host_flavor()), heme_walk::join_path_cstr(sd.path_cstr, lf));
subdirs.push(PendingChildDir { rel: crel, path_cstr: ccstr, rel_off: sd.rel_off, order_pos });
order_pos += 1;
} else {
let is_zip: bool = run.opts.search_zip && name_is_compressed(leaf);
if !cur_spans.is_empty() && run.opts.search_zip && is_zip != cur_zip {
batches.push(FileBatch { names: cur_names, spans: cur_spans, order_pos });
cur_names = Bytes::new();
cur_spans = Vec::new();
cur_zip = false;
order_pos += 1;
}
let noff: u32 = cur_names.len() as u64 as u32;
rt::push_bytes(&mut cur_names, &names[off as usize..(off + len) as usize]);
rt::push_byte(&mut cur_names, 0);
cur_spans.push(heme_walk::RawDirItem { off: noff, len: sp.len, kind: sp.kind, hidden: sp.hidden, ino: 0, meta: heme_walk::BulkMeta { present: false, size: 0, disk: 0, mtime_ns: 0, mode: 0 } });
if cur_spans.len() == 1 {
cur_zip = is_zip;
}
let batch_limit: u64 = if run.opts.search_zip && cur_zip {
PAR_ZIP_BATCH_FILES
} else {
plain_batch_files
};
if cur_spans.len() as u64 >= batch_limit {
batches.push(FileBatch { names: cur_names, spans: cur_spans, order_pos });
cur_names = Bytes::new();
cur_spans = Vec::new();
cur_zip = false;
order_pos += 1;
}
}
}
if !cur_spans.is_empty() {
batches.push(FileBatch { names: cur_names, spans: cur_spans, order_pos });
order_pos += 1;
}
(subdirs, batches, order_pos)
}

pub(crate) fn flush_sorted_stream_out(run: &SortedRun<'_>, pool: &SortedPool, tok: &CancelToken, cfg: WalkRunCfg, dir_id: u32, batch_idx: u32, has_match: bool, printed_before: bool, w: &mut SortedWorker, out: &mut Bytes, prog: &mut SortedStreamProg) {
if !prog.first_seen && !out.is_empty() {
prog.first_seen = true;
if !printed_before && (w.ctx.printed_any || has_match) {
prog.starts_sep = true;
}
}
if out.len() as u64 >= cfg.sub_batch_cap {
let chunk_out: Bytes = std::mem::take(out);
*out = take_worker_out_buf(&pool.mutex, run.opts.quiet);
let cb: BatchResult = BatchResult { out: chunk_out, errs: Vec::new(), totals: Totals { searches: 0, matched_files: 0, bytes: 0, lines: 0, matches: 0, bytes_printed: 0, elapsed_ns: 0 }, matched: false, had_error: false, starts_with_sep: prog.starts_sep, set_printed_any: true };
prog.starts_sep = false;
w.ctx.printed_any = true;
post_batch_chunk(&pool.mutex, &pool.wake, &pool.captured, tok, run.opts, cfg, dir_id, batch_idx, cb, false, 0, None);
}
}

pub(crate) fn stream_huge_preflight(shown: &[u8], opts: &Options, engine: &Engine, paint: &Paint, shape: Shape, st: &mut StreamState, from: u64, size: u64, read_step: u64, scratch: &mut Bytes, out: &mut Bytes, ctx: &mut Ctx, fd: Fd, sink_mode: SinkMode) -> Result<Option<FileHit>, rt::OneOf2<Errno, NotFound>> {
if opts.multiline {
return Ok(Some(search_multiline_raw_carry(shown, opts, engine, scratch, out, ctx, paint, shape, fd, size, PathOrigin::Walked, sink_mode)?));
}
if let Some(left) = st.remaining {
let passthru_on: bool = opts.passthru && (matches!(opts.mode, Mode::Lines) || opts.json);
if left == 0 && st.stop_line == 0 && (!passthru_on || budget_spent(opts.limit)) {
scratch.clear();
return Ok(Some(finish_stream_ok(shown, opts, engine, *st, size, out, ctx, paint, shape, sink_mode)?));
}
}
if size == 0 && !scratch.is_empty() && !matches!(opts.encoding, Encoding::None) {
let (tc0, bskip) = Transcoder::sniff(opts.encoding, scratch);
if tc0.needs_decode() {
let raw_init: Bytes = std::mem::take(scratch);
*scratch = Bytes::new();
return Ok(Some(stream_transcoded_raw_prefix(shown, opts, engine, *st, tc0, bskip, raw_init, out, ctx, paint, shape, fd, PathOrigin::Walked, sink_mode)?));
}
}
if !opts.text && !scratch.is_empty() {
let init_nul: u64 = { let to = scratch.len() as u64; find_nul_range(scratch, 0, to) };
if init_nul < scratch.len() as u64 {
let nul_abs: u64 = st.base + init_nul;
if treat_as_binary(opts, PathOrigin::Walked) && binary_scans_full(opts) {
if matches!(st.binary_offset, None) {
st.binary_offset = Some(nul_abs);
}
} else if read_step > READ_BLOCK || scratch.len() as u64 > READ_BLOCK {
return Ok(Some(finish_huge_nul(shown, opts, engine, PathOrigin::Walked, nul_abs, from, st, scratch, out, ctx, paint, shape, fd, size, sink_mode)?));
} else {
st.binary_offset = Some(nul_abs);
let mut raw_tc: Transcoder = Transcoder::passthrough();
return Ok(Some(finish_stream_binary(shown, opts, engine, PathOrigin::Walked, nul_abs, &mut raw_tc, st, scratch, out, ctx, paint, shape, fd, sink_mode)?));
}
}
}
Ok(None)
}

pub(crate) fn read_stream_step(fd: Fd, buf: &mut Bytes, step: u64, align_pos: Option<u64>) -> Result<u64, Errno> {
if step > READ_BLOCK {
if let Some(pos) = align_pos {
read_chunk_aligned(fd, buf, pos, step)
} else {
rt::bytes::bytes_::read_from_fd(buf, fd, step)
}
} else {
read_append(fd, buf, step, step)
}
}

pub(crate) fn finish_stream_hit_nul(shown: &[u8], opts: &Options, engine: &Engine, nul_abs: u64, from: u64, size: u64, read_step: u64, st: &mut StreamState, scratch: &mut Bytes, out: &mut Bytes, ctx: &mut Ctx, paint: &Paint, shape: Shape, fd: Fd, sink_mode: SinkMode) -> Result<FileHit, rt::OneOf2<Errno, NotFound>> {
if read_step > READ_BLOCK {
finish_huge_nul(shown, opts, engine, PathOrigin::Walked, nul_abs, from, st, scratch, out, ctx, paint, shape, fd, size, sink_mode)
} else {
st.binary_offset = Some(nul_abs);
let mut raw_tc: Transcoder = Transcoder::passthrough();
finish_stream_binary(shown, opts, engine, PathOrigin::Walked, nul_abs, &mut raw_tc, st, scratch, out, ctx, paint, shape, fd, sink_mode)
}
}

pub(crate) fn stream_walked_huge_sorted(shown: &[u8], job: SortedHugeJob, run: &SortedRun<'_>, pool: &SortedPool, tok: &CancelToken, w: &mut SortedWorker, out: &mut Bytes, prog: &mut SortedStreamProg, printed_before: bool) -> Result<FileHit, rt::OneOf2<Errno, NotFound>> {
let SortedHugeJob { fd, size, dir_id, batch_idx } = job;
let cfg: WalkRunCfg = pool.cfg;
let _fd_guard = Scoped::new(fd, rt::os::close_quiet);
if tok.is_cancelled() {
return Ok(no_hit());
}
let shape: Shape = file_shape(run.opts);
let paint: Paint = make_paint(shown, run.opts, cfg.color, shape);
let mut st: StreamState = StreamState { base: 0, line_no: 1, remaining: file_limit(run.opts), matched_lines: 0, matches: 0, started: false, stopped: None, stop_line: 0, done: false, binary_offset: None, bytes_printed: 0, start_ns: if run.opts.json || run.opts.stats {
now_ns()
} else {
0
}, last_match_end: 0, keep_summary_after: false };
let mut from: u64 = 0;
let read_step: u64 = if size == 0 {
READ_BLOCK
} else {
CHUNK
};
let align_nul: bool = chunk_aligns_nul(run.opts, PathOrigin::Walked, run.opts.text, read_step, size);
if (w.scratch.capacity() as u64) < read_step {
{ let spare__ = read_step - w.scratch.len() as u64; bytes_reserve(&mut w.scratch, spare__) };
}
let pre: Option<FileHit> = stream_huge_preflight(shown, run.opts, run.engine, &paint, shape, &mut st, from, size, read_step, &mut w.scratch, out, &mut w.ctx, fd, SinkMode::Buffer)?;
match pre {
Some(hit) => return Ok(hit),
None => {},
}
let mut hit_nul: Option<u64> = None;
loop {
if tok.is_cancelled() {
return Ok(no_hit());
}
if let Some(left) = st.remaining {
let passthru_on: bool = run.opts.passthru && (matches!(run.opts.mode, Mode::Lines) || run.opts.json);
if left == 0 && st.stop_line == 0 && (!passthru_on || budget_spent(run.opts.limit)) {
st.done = true;
}
}
if st.done {
break;
}
let scan_len: u64 = if align_nul {
aligned_read_block_len(st.base, w.scratch.len() as u64)
} else {
w.scratch.len() as u64
};
let cut: u64 = last_line_end(&(&w.scratch)[..scan_len as usize], from);
if cut > 0 {
stream_part(shown, run.opts, run.engine, &mut st, out, &mut w.ctx, &paint, shape, &(&w.scratch)[..cut as usize])?;
w.scratch.drain(..cut as usize);
flush_sorted_stream_out(run, pool, tok, cfg, dir_id, batch_idx, st.matched_lines > 0, printed_before, w, out, prog);
}
from = scan_len - cut;
if st.done {
break;
}
if tok.is_cancelled() {
return Ok(no_hit());
}
let prev: u64 = w.scratch.len() as u64;
let align_pos: Option<u64> = if align_nul {
Some(st.base + prev)
} else {
None
};
let got: u64 = read_stream_step(fd, &mut w.scratch, read_step, align_pos).map_err(rt::OneOf2::A)?;
if got == 0 {
if !w.scratch.is_empty() {
stream_part(shown, run.opts, run.engine, &mut st, out, &mut w.ctx, &paint, shape, &w.scratch)?;
w.scratch.clear();
}
break;
}
if !run.opts.text {
let nul_rel: u64 = find_nul_range(&w.scratch, prev, w.scratch.len() as u64);
if nul_rel < w.scratch.len() as u64 {
let nul_abs: u64 = st.base + nul_rel;
if size > 0 && late_nul_named(run.opts, PathOrigin::Walked) {
match open_late_nul_map(run.opts, PathOrigin::Walked, shape, nul_abs, st.base, fd) {
Some(map) => {
let end_6__: rt::Flow<std::convert::Infallible, _, std::convert::Infallible, std::convert::Infallible> = 'defer_6: {
let raw = rt::ReadMap::view_of(&map);
w.scratch.clear();
let mut text: Options = copy_options(run.opts);
text.text = true;
text.binary = false;
st.binary_offset = None;
while st.base < raw.len() as u64 && !st.done && !tok.is_cancelled() {
if let Some(hit) = match step_mapped_chunk(shown, run.opts, &text, run.engine, raw, &mut st, &mut w.scratch, out, &mut w.ctx, &paint, shape, fd, SinkMode::Buffer, PathOrigin::Walked) { Ok(v) => v, Err(e) => break 'defer_6 rt::Flow::Return(Err(e)) } {
break 'defer_6 rt::Flow::Return(Ok(hit));
}
flush_sorted_stream_out(run, pool, tok, cfg, dir_id, batch_idx, st.matched_lines > 0, printed_before, w, out, prog);
}
if tok.is_cancelled() {
break 'defer_6 rt::Flow::Return(Ok(no_hit()));
}
break 'defer_6 rt::Flow::Return(finish_stream_ok(shown, &text, run.engine, st, raw.len() as u64, out, &mut w.ctx, &paint, shape, SinkMode::Buffer));
};
{
let _ = rt::ReadMap::close(map);

}
match end_6__ {
rt::Flow::Return(v) => return v,
}
},
None => {},
}
}
if treat_as_binary(run.opts, PathOrigin::Walked) && binary_scans_full(run.opts) {
// Raw NUL bytes stay line content in `--json`/count: only `\n` breaks a line.
if matches!(st.binary_offset, None) {
st.binary_offset = Some(nul_abs);
}
} else {
hit_nul = Some(nul_abs);
break;
}
}
}
}
match hit_nul {
Some(nul_abs) => finish_stream_hit_nul(shown, run.opts, run.engine, nul_abs, from, size, read_step, &mut st, &mut w.scratch, out, &mut w.ctx, &paint, shape, fd, SinkMode::Buffer),
None => {
finish_stream_ok(shown, run.opts, run.engine, st, size, out, &mut w.ctx, &paint, shape, SinkMode::Buffer)
},
}
}

/// Whether a directory lives on a local Linux filesystem where a short read of a regular file
/// is proof of EOF (local disk/tmpfs/overlay, not proc/sys/FUSE/NFS). Always `false` when
/// `follow` is set so symlinks into `/proc`, `/sys`, FUSE, or NFS never inherit the parent's magic.
pub fn lean_trusts_short_eof(dir: &DirFd, follow: bool) -> bool {
if follow || !cfg!(target_os = "linux") {
return false;
}
let magic: u64 = match dir.linux_fs_magic() { Ok(v) => v, Err(Errno { .. }) => return false, };
magic == 0xEF53 || magic == 0x5846_5342 || magic == 0x9123_683E || magic == 0x0102_1994 || magic == 0x794C_7630 || magic == 0x2FC1_2FC1
}

/// Single-open walked-file reader: on local Linux filesystems where a short read of a regular file
/// proves EOF (`trust_short`), finishes `< cap_now` non-BOM files in one `read` without `fstat` or
/// a trailing `read -> 0`. Full buffers (`>= cap_now`) and potential BOM bytes continue on the same
/// already-open descriptor via `read_lean_fd_from_head` without closing, reopening, or rereading.
pub fn lean_read_in_dir(dir: &DirFd, names: &Bytes, off: u64, len: u64, scratch: &mut Bytes, policy: ReadPolicy, trust_short: bool) -> Load {
if !trust_short || !matches!(policy.known_size, None) || !(matches!(policy.encoding, Encoding::Auto) || matches!(policy.encoding, Encoding::None)) {
return read_lean_in_dir(dir, names, off, len, scratch, policy);
}
if (scratch.capacity() as u64) < READ_BLOCK || scratch.capacity() as u64 > WALKED_WHOLE_MAX {
*scratch = Bytes::with_capacity(READ_BLOCK as usize);
} else {
scratch.clear();
}
let cap_now: u64 = scratch.capacity() as u64;
let opened: Result<Fd, i32> = match 'try_8: {
Ok(Ok(match dir.open_file_at_in(names, off, len) { Ok(v) => v, Err(e) => break 'try_8 Err(e) }))
} { Ok(v) => v, Err(Errno { code }) => Err(code), };
match opened {
Err(code) => Load::Failed(code),
Ok(fd) => {
let got_res: Result<u64, i32> = match 'try_9: {
Ok(Ok(match rt::bytes::bytes_::read_from_fd(scratch, fd, READ_BLOCK) { Ok(v) => v, Err(e) => break 'try_9 Err(e) }))
} { Ok(v) => v, Err(Errno { code }) => Err(code), };
let got: u64 = match got_res {
Err(code) => {
rt::os::close_quiet(fd);
return Load::Failed(code);
},
Ok(n) => n,
};
let short_read: bool = got < cap_now;
let needs_bom: bool = matches!(policy.encoding, Encoding::Auto) && got > 0 && scratch[0] >= 0xEF;
if short_read && !needs_bom {
rt::os::close_quiet(fd);
if matches!(policy.binary, BinaryScan::Check) {
let nul: u64 = find_nul_range(scratch, 0, got);
if nul < got {
return Load::Binary { at: nul, stream: nul >= READ_BLOCK, peek_len: BOM_PEEK };
}
}
return Load::Whole;
}
read_lean_fd_from_head(fd, scratch, cap_now, got, got == 0, WALKED_WHOLE_MAX, policy)
},
}
}

/// Whether `opts`/`fcfg` use the sorted-walk direct fast path.
pub(crate) fn is_par_direct_step(opts: &Options, fcfg: WalkFileCfg) -> bool {
!opts.search_zip && !opts.null_data && !fcfg.early_64k && matches!(opts.fragments, None) && is_direct_human(opts, fcfg.color, fcfg.shape)
}

/// Sorted-walk fast path: reuses the caller's `shown_buf` for direct-human whole-buffer files
/// via `scan_human_block_reuse` (zero per-file path allocation), and otherwise falls back to
/// the shared walked-file reader. Mirrors `search_walked_direct_reuse`'s common branch while
/// preserving `WalkFileStep.Huge` for sorted frontier deferral.
pub(crate) fn par_walked_step(dir: &DirFd, names: &Bytes, off: u64, len: u64, shown_buf: &mut Bytes, opts: &Options, engine: &Engine, fcfg: WalkFileCfg, trust_short_eof: bool, frag_bytes: &[u8], scratch: &mut Bytes, out: &mut Bytes, ctx: &mut Ctx, log: &mut FragmentLog) -> WalkFileStep {
let mut nr: bool = false;
par_walked_step_in(dir, names, off, len, shown_buf, opts, engine, fcfg, trust_short_eof, frag_bytes, scratch, out, ctx, log, &mut nr)
}

pub(crate) fn par_walked_step_in(dir: &DirFd, names: &Bytes, off: u64, len: u64, shown_buf: &mut Bytes, opts: &Options, engine: &Engine, fcfg: WalkFileCfg, trust_short_eof: bool, frag_bytes: &[u8], scratch: &mut Bytes, out: &mut Bytes, ctx: &mut Ctx, log: &mut FragmentLog, non_replayable: &mut bool) -> WalkFileStep {
if is_par_direct_step(opts, fcfg) {
let mut policy = read_policy(opts);
policy.expect_reg = fcfg.expect_reg;
let loaded: Load = lean_read_in_dir(dir, names, off, len, scratch, policy, trust_short_eof);
match loaded {
Load::Whole => {
let data = &*scratch;
let limit: Option<u64> = file_limit(opts);
let res: Result<FileHit, i32> = match 'try_10: {
let hh: HumanHit = match scan_human_block_reuse(data, shown_buf, 1, opts, engine, limit, out) { Ok(v) => v, Err(e) => break 'try_10 Err(e) };
let searched: u64 = if hh.matched_lines > 0 && reached_limit(hh.matched_lines, limit) {
hh.last_full_end
} else {
data.len() as u64
};
Ok(Ok(FileHit { matched: hh.matched_lines > 0, matched_lines: hh.matched_lines, matches: 0, searched, bytes_printed: 0, elapsed_ns: 0 }))
} { Ok(v) => v, Err(Errno { code }) => Err(code), };
return WalkFileStep::Done(res);
},
Load::Huge { fd: hfd, size } => {
if size == 0 {
*non_replayable = true;
}
return WalkFileStep::Huge { fd: hfd, size, key: None, existing_pos: 0 };
},
Load::Failed(code) => return WalkFileStep::Done(Err(code)),
Load::Binary { at, stream, peek_len } => {
// Mirror `load_walked_in_dir` without re-reading the file: skip immediately when
// no complete line sits inside `BOM_PEEK`, reuse `scratch` for prefix / `--binary`
// checks, and jump straight into 64 KiB streaming when `can_stream` holds.
let can_stream: bool = stream || at >= READ_BLOCK;
let peek_prefix: bool = !can_stream && has_binary_peek_prefix(opts, at, peek_len, scratch);
if !opts.binary && !can_stream {
if !peek_prefix {
return WalkFileStep::Done(Ok(no_hit()));
}
let shown = &*shown_buf;
let res: Result<FileHit, i32> = match 'try_11: {
let fd2: Fd = match dir.open_file_at_in(names, off, len) { Ok(v) => v, Err(e) => break 'try_11 Err(rt::OneOf2::A(e)) };
let _fd2_guard = Scoped::new(fd2, rt::os::close_quiet);
Ok(Ok(match search_walked_binary_prefix_fd(shown, opts, engine, fcfg.color, fcfg.shape, at, peek_len, fd2, scratch, out, ctx, fcfg.sink_mode) { Ok(v) => v, Err(e) => break 'try_11 Err(e) }))
} { Ok(v) => v, Err(rt::OneOf2::A(Errno { code })) => Err(code), Err(rt::OneOf2::B(NotFound {  })) => Err(libc::EINVAL), };
return WalkFileStep::Done(res);
}
if opts.binary && (!(can_stream || peek_prefix) || (binary_scans_full(opts) && !(at >= READ_BLOCK && late_nul_named(opts, PathOrigin::Walked)))) {
let shown = &*shown_buf;
let res: Result<FileHit, i32> = match 'try_12: {
let fd2: Fd = match dir.open_file_at_in(names, off, len) { Ok(v) => v, Err(e) => break 'try_12 Err(rt::OneOf2::A(e)) };
let _fd2_guard = Scoped::new(fd2, rt::os::close_quiet);
Ok(Ok(match search_binary_fd(shown, opts, engine, fcfg.color, fcfg.shape, at, fd2, scratch, out, ctx, fcfg.sink_mode) { Ok(v) => v, Err(e) => break 'try_12 Err(e) }))
} { Ok(v) => v, Err(rt::OneOf2::A(Errno { code })) => Err(code), Err(rt::OneOf2::B(NotFound {  })) => Err(libc::EINVAL), };
return WalkFileStep::Done(res);
}
let shown = &*shown_buf;
let mut sfcfg: WalkFileCfg = fcfg;
sfcfg.early_64k = true;
*non_replayable = true;
return search_walked_in_dir(dir, names, off, len, shown, opts, engine, sfcfg, frag_bytes, scratch, out, ctx, log);
},
Load::HugeBom { fd: bfd, size, tc } => {
if size == 0 {
*non_replayable = true;
}
let _bfd_guard = Scoped::new(bfd, rt::os::close_quiet);
let shown = &*shown_buf;
let paint: Paint = make_paint(shown, opts, fcfg.color, fcfg.shape);
let res: Result<FileHit, i32> = match 'try_13: {
Ok(Ok(match search_huge_bom(shown, opts, engine, tc, bfd, size, PathOrigin::Walked, scratch, out, ctx, &paint, fcfg.shape, fcfg.sink_mode) { Ok(v) => v, Err(e) => break 'try_13 Err(e) }))
} { Ok(v) => v, Err(rt::OneOf2::A(Errno { code })) => Err(code), Err(rt::OneOf2::B(NotFound {  })) => Err(libc::EINVAL), };
return WalkFileStep::Done(res);
},
}
}
let shown = &*shown_buf;
*non_replayable = true;
search_walked_in_dir(dir, names, off, len, shown, opts, engine, fcfg, frag_bytes, scratch, out, ctx, log)
}

pub(crate) fn inline_huge_fd_search(shown: &[u8], opts: &Options, engine: &Engine, fcfg: WalkFileCfg, hfd: Fd, size: u64, tok: &CancelToken, scratch: &mut Bytes, out: &mut Bytes, ctx: &mut Ctx) -> Result<FileHit, rt::OneOf2<Errno, NotFound>> {
let shape: Shape = fcfg.shape;
let paint: Paint = make_paint(shown, opts, fcfg.color, shape);
let step: u64 = if size == 0 {
READ_BLOCK
} else {
CHUNK
};
let align_nul: bool = chunk_aligns_nul(opts, PathOrigin::Walked, opts.text, step, size);
if (scratch.capacity() as u64) < step {
{ let spare__ = step - scratch.len() as u64; bytes_reserve(scratch, spare__) };
}
let mut st: StreamState = StreamState { base: 0, line_no: 1, remaining: file_limit(opts), matched_lines: 0, matches: 0, started: false, stopped: None, stop_line: 0, done: false, binary_offset: None, bytes_printed: 0, start_ns: if opts.json || opts.stats {
now_ns()
} else {
0
}, last_match_end: 0, keep_summary_after: false };
let mut from: u64 = 0;
let pre: Option<FileHit> = stream_huge_preflight(shown, opts, engine, &paint, shape, &mut st, from, size, step, scratch, out, ctx, hfd, fcfg.sink_mode)?;
match pre {
Some(hit) => return Ok(hit),
None => {},
}
let mut hit_nul: Option<u64> = None;
loop {
if tok.is_cancelled() {
return Ok(no_hit());
}
if let Some(left) = st.remaining {
let passthru_on: bool = opts.passthru && (matches!(opts.mode, Mode::Lines) || opts.json);
if left == 0 && st.stop_line == 0 && (!passthru_on || budget_spent(opts.limit)) {
st.done = true;
}
}
if st.done {
break;
}
let scan_len: u64 = if align_nul {
aligned_read_block_len(st.base, scratch.len() as u64)
} else {
scratch.len() as u64
};
let cut: u64 = last_line_end(&scratch[..scan_len as usize], from);
if cut > 0 {
stream_part(shown, opts, engine, &mut st, out, ctx, &paint, shape, &scratch[..cut as usize])?;
scratch.drain(..cut as usize);
}
from = scan_len - cut;
if st.done {
break;
}
if tok.is_cancelled() {
return Ok(no_hit());
}
let prev: u64 = scratch.len() as u64;
let align_pos: Option<u64> = if align_nul {
Some(st.base + prev)
} else {
None
};
let got: u64 = read_stream_step(hfd, scratch, step, align_pos).map_err(rt::OneOf2::A)?;
if got == 0 {
if !scratch.is_empty() {
stream_part(shown, opts, engine, &mut st, out, ctx, &paint, shape, scratch)?;
scratch.clear();
}
break;
}
if !opts.text {
let nul_rel: u64 = { let to = scratch.len() as u64; find_nul_range(scratch, prev, to) };
if nul_rel < scratch.len() as u64 {
let nul_abs: u64 = st.base + nul_rel;
if size > 0 && late_nul_named(opts, PathOrigin::Walked) {
if let Some(hit) = finish_late_nul(shown, opts, engine, nul_abs, &mut st, scratch, out, ctx, &paint, shape, hfd, fcfg.sink_mode, PathOrigin::Walked)? {
return Ok(hit);
}
}
if treat_as_binary(opts, PathOrigin::Walked) && binary_scans_full(opts) {
if matches!(st.binary_offset, None) {
st.binary_offset = Some(nul_abs);
}
} else {
hit_nul = Some(nul_abs);
break;
}
}
}
}
match hit_nul {
Some(nul_abs) => finish_stream_hit_nul(shown, opts, engine, nul_abs, from, size, step, &mut st, scratch, out, ctx, &paint, shape, hfd, fcfg.sink_mode),
None => finish_stream_ok(shown, opts, engine, st, size, out, ctx, &paint, shape, fcfg.sink_mode),
}
}

pub(crate) fn run_inline_huge_fd(shown: &[u8], opts: &Options, engine: &Engine, fcfg: WalkFileCfg, hfd: Fd, size: u64, tok: &CancelToken, scratch: &mut Bytes, out: &mut Bytes, ctx: &mut Ctx) -> Result<FileHit, i32> {
let _hfd_guard = Scoped::new(hfd, rt::os::close_quiet);
if tok.is_cancelled() {
return Ok(no_hit());
}
match 'try_15: {
Ok(Ok(match inline_huge_fd_search(shown, opts, engine, fcfg, hfd, size, tok, scratch, out, ctx) { Ok(v) => v, Err(e) => break 'try_15 Err(e) }))
} { Ok(v) => v, Err(rt::OneOf2::A(Errno { code })) => Err(code), Err(rt::OneOf2::B(NotFound {  })) => Err(libc::EINVAL), }
}

#[derive(Debug)]
pub(crate) enum InlineBatch {
Bail,
Done(BatchResult),
Partial { res: BatchResult, next_idx: u64 },
}

pub(crate) fn try_inline_batch(dir: &DirFd, dir_rel: &[u8], fb: &FileBatch, init_out: Bytes, run: &SortedRun<'_>, pool: &SortedPool, tok: &CancelToken, w: &mut SortedWorker) -> InlineBatch {
if matches!(run.opts.mode, Mode::Files) {
return InlineBatch::Bail;
}
let cfg: WalkRunCfg = pool.cfg;
let shape: Shape = file_shape(run.opts);
let fcfg: WalkFileCfg = WalkFileCfg { color: cfg.color, shape, early_64k: is_early_stream(run.opts, shape), sink_mode: SinkMode::Buffer, expect_reg: false, trust_short: false, allow_mmap: false };
// Decline speculative inline processing outside the direct fast path because
// `search_walked_in_dir` does not report whether a `.Done` step drained a one-shot stream.
if !is_par_direct_step(run.opts, fcfg) {
return InlineBatch::Bail;
}
let trust_short: bool = lean_trusts_short_eof(dir, run.opts.follow);
let need_path: bool = !(run.opts.quiet && !run.opts.json);
let mut out: Bytes = init_out;
out.clear();
let mut errs: Vec<Str> = Vec::new();
let mut totals: Totals = Totals { searches: 0, matched_files: 0, bytes: 0, lines: 0, matches: 0, bytes_printed: 0, elapsed_ns: 0 };
let mut matched: bool = false;
let mut had_error: bool = false;
let mut starts_sep: bool = false;
let mut first_seen: bool = false;
let mut consumed_stream: bool = false;
let mut shown_buf: Bytes = Bytes::with_capacity((if need_path {
128
} else {
0
}) as usize);
let mut shown_prefix_len: u64 = 0;
if need_path {
format_shown_dir_into(&mut shown_buf, &run.shown_prefix, dir_rel);
shown_prefix_len = shown_buf.len() as u64;
}
w.ctx.printed_any = false;
for i in 0..fb.spans.len() as u64 {
if tok.is_cancelled() {
break;
}
let sp: heme_walk::RawDirItem = fb.spans[i as usize];
let off: u64 = sp.off as u64;
let len: u64 = sp.len as u64;
if file_exceeds_max_size(dir, &fb.names, off, len, run.opts) {
continue;
}
if need_path {
shown_buf.truncate(shown_prefix_len as usize);
rt::push_bytes(&mut shown_buf, &(&fb.names)[off as usize..(off + len) as usize]);
}
let lb: u64 = out.len() as u64;
let pb: bool = w.ctx.printed_any;
// A FileKind.File swapped to a FIFO returned as Load.Whole (plain UTF-8 under scratch.cap(),
// up to WALKED_WHOLE_MAX, or UTF-8 BOM up to READ_BLOCK + 2) or a short-read Load.Binary is
// closed without replayability metadata; Load.Huge and Load.HugeBom with size == 0 set
// step_nr (size == 0 also covers huge regular transcoded files).
let mut step_nr: bool = !matches!(sp.kind, FileKind::File);
let res: Result<FileHit, i32> = match par_walked_step_in(dir, &fb.names, off, len, &mut shown_buf, run.opts, run.engine, fcfg, trust_short && matches!(sp.kind, FileKind::File), b"", &mut w.scratch, &mut out, &mut w.ctx, &mut w.log, &mut step_nr) {
WalkFileStep::Huge { fd: hfd, size, .. } => {
if size == 0 {
consumed_stream = true;
run_inline_huge_fd(&shown_buf, run.opts, run.engine, fcfg, hfd, size, tok, &mut w.scratch, &mut out, &mut w.ctx)
} else {
// Never stream a huge regular file to EOF into the reorder buffer inline: close
// it and queue the remaining spans after preserving any completed prefix.
rt::os::close_quiet(hfd);
shrink_scratch_if_large(&mut w.scratch);
if consumed_stream && i > 0 {
return InlineBatch::Partial { res: BatchResult { out, errs, totals, matched, had_error, starts_with_sep: starts_sep, set_printed_any: w.ctx.printed_any }, next_idx: i };
}
return InlineBatch::Bail;
}
},
WalkFileStep::Done(r) => {
if step_nr {
consumed_stream = true;
}
r
},
};
match res {
Err(code) => {
had_error = true;
if !run.opts.no_messages {
let ep: Bytes = format_shown_leaf(&run.shown_prefix, dir_rel, &(&fb.names)[off as usize..(off + len) as usize], true, rt::path::host_flavor());
errs.push(fmt_errno_msg(&ep, code));
}
},
Ok(hit) => {
if record_hit(&mut totals, hit) {
matched = true;
if run.opts.stop_on_match() {
tok.cancel();
break;
}
}
if !first_seen && out.len() as u64 > lb {
first_seen = true;
if !pb && w.ctx.printed_any {
starts_sep = true;
}
}
},
}
shrink_scratch_if_large(&mut w.scratch);
if i + 1 < fb.spans.len() as u64 && out.len() as u64 >= cfg.sub_batch_cap {
if consumed_stream {
return InlineBatch::Partial { res: BatchResult { out, errs, totals, matched, had_error, starts_with_sep: starts_sep, set_printed_any: w.ctx.printed_any }, next_idx: i + 1 };
}
return InlineBatch::Bail;
}
}
InlineBatch::Done(BatchResult { out, errs, totals, matched, had_error, starts_with_sep: starts_sep, set_printed_any: w.ctx.printed_any })
}

/// Split the inline head of a batch at `split_idx` so the unprocessed spans and later batches are
/// re-queued behind the already-completed prefix; every position after `p0` shifts up by one.
pub(crate) fn split_inline_batch_head(subdirs: &mut Vec<PendingChildDir>, batches: Vec<FileBatch>, total_steps: u32, split_idx: u64) -> (Vec<FileBatch>, u32) {
assert!(!batches.is_empty() && split_idx > 0 && split_idx < batches[0].spans.len() as u64 && total_steps < u32::MAX);
let mut b_in: Vec<FileBatch> = batches;
let mut rev: Vec<FileBatch> = Vec::with_capacity(b_in.len());
while let Ok(item) = b_in.pop().ok_or(NotFound {}) {
rev.push(item);
}
let b0: FileBatch = match rev.pop().ok_or(NotFound {}) { Ok(v) => v, Err(NotFound {  }) => return (Vec::new(), total_steps), };
let p0: u32 = b0.order_pos;
let mut tail_spans: Vec<heme_walk::RawDirItem> = Vec::with_capacity((b0.spans.len() as u64 - split_idx) as usize);
let mut ti: u64 = split_idx;
while ti < b0.spans.len() as u64 {
tail_spans.push(b0.spans[ti as usize]);
ti += 1;
}
let mut out_batches: Vec<FileBatch> = Vec::with_capacity(rev.len() + 2);
out_batches.push(FileBatch { names: Bytes::new(), spans: Vec::new(), order_pos: p0 });
out_batches.push(FileBatch { names: b0.names, spans: tail_spans, order_pos: p0 + 1 });
while let Ok(rest) = rev.pop().ok_or(NotFound {}) {
let rp: u32 = rest.order_pos + 1;
out_batches.push(FileBatch { names: rest.names, spans: rest.spans, order_pos: rp });
}
for si in 0..subdirs.len() as u64 {
if subdirs[si as usize].order_pos > p0 {
subdirs[si as usize].order_pos += 1;
}
}
(out_batches, total_steps + 1)
}

pub(crate) fn publish_failed_dir(walk_mutex: &Mutex<WalkState>, wake_ch: &Channel<()>, captured_out: &Mutex<Bytes>, tok: &CancelToken, opts: &Options, cfg: WalkRunCfg, dir_id: u32, disp_dir: &str) {
let mut we_h: Vec<Vec<Str>> = vec![vec![rt::owned(&disp_dir)]];
let lease: FlushLease = rt::sure(walk_mutex.with(|st: &mut WalkState| -> Result<_, std::convert::Infallible> {
let we: Vec<Str> = match we_h.pop().ok_or(NotFound {}) { Ok(v) => v, Err(NotFound {  }) => Vec::new(), };
publish_dir_plan(st, dir_id, 0, Bytes::new(), Bytes::new(), 0, heme_walk::DirIgnore::root(false), Vec::new(), we, Vec::new(), Vec::new(), 0, None, true, opts, cfg.max_free_bufs);
Ok(claim_flush_and_wakes(st, opts, cfg))
}));
run_flush_lease(lease, walk_mutex, wake_ch, captured_out, tok, opts, cfg);
}

#[derive(Debug)]
pub(crate) struct DirPlanBox {
pub(crate) depth: u32,
pub(crate) rel: Bytes,
pub(crate) path_cstr: Bytes,
pub(crate) ig: heme_walk::DirIgnore,
pub(crate) ancestors: Vec<FileId>,
pub(crate) walk_errors: Vec<Str>,
pub(crate) subdirs: Vec<PendingChildDir>,
pub(crate) batches: Vec<FileBatch>,
pub(crate) inline_b0: Option<BatchResult>,
}

pub(crate) fn process_sorted_dir(dt: DirTask, init_out: Bytes, root_dir: &DirFd, root_path: &[u8], run: &SortedRun<'_>, rules: SortedRules<'_>, pool: &SortedPool, tok: &CancelToken, w: &mut SortedWorker) {
let DirTask { dir_id, depth: dt_depth, rel, path_cstr, rel_off, dig_id: dt_dig, ancestors: dt_anc_in, inline_ok, .. } = dt;
let cfg: WalkRunCfg = pool.cfg;
let mut dt_anc: Vec<FileId> = dt_anc_in;
if tok.is_cancelled() {
release_sorted_dig(&pool.mutex, dt_dig);
let lease: FlushLease = rt::sure(pool.mutex.with(|st: &mut WalkState| -> Result<_, std::convert::Infallible> {
if st.pending_units > 0 {
st.pending_units -= 1;
}
Ok(claim_flush_and_wakes(st, run.opts, cfg))
}));
run_flush_lease(lease, &pool.mutex, &pool.wake, &pool.captured, tok, run.opts, cfg);
return;
}
let disp_dir: Bytes = join_rel_bytes(root_path, &rel, rt::path::host_flavor());
let mut ig: heme_walk::DirIgnore = take_dig(&pool.mutex, dt_dig);
let opened: Result<DirFd, i32> = match 'try_21: {
Ok(Ok(match heme_walk::open_dir_under_opt(root_dir, &path_cstr, rel_off, run.opts.follow) { Ok(v) => v, Err(e) => break 'try_21 Err(e) }))
} { Ok(v) => v, Err(Errno { code }) => Err(code), };
let sub_dir: DirFd = match opened {
Err(code) => {
publish_failed_dir(&pool.mutex, &pool.wake, &pool.captured, tok, run.opts, cfg, dir_id, &fmt_errno_msg(&disp_dir, code));
return;
},
Ok(d) => d,
};
let mut sub_dir_scope = Scoped::new(sub_dir, rt::DirFd::close_quiet);
let sub_dir = &mut *sub_dir_scope;
if run.opts.follow {
match follow_dir_check(&dt_anc, sub_dir) {
Ok(cid) => dt_anc.push(cid),
Err(reason) => {
publish_failed_dir(&pool.mutex, &pool.wake, &pool.captured, tok, run.opts, cfg, dir_id, &fmt_follow_refusal(reason, &disp_dir));
return;
},
}
}
let dots_res: Result<heme_walk::DirMeta, i32> = match 'try_22: {
Ok(Ok(match bgrep_list_dir_raw(sub_dir, run.opts, ListCfg { has_excludes: !rules.excludes.is_empty(), sort_entries: !run.opts.stop_on_match() }, &mut w.list.dent, &mut w.list.names, &mut w.list.spans) { Ok(v) => v, Err(e) => break 'try_22 Err(e) }))
} { Ok(v) => v, Err(Errno { code }) => Err(code), };
let dots: heme_walk::DirMeta = match dots_res {
Err(code) => {
publish_failed_dir(&pool.mutex, &pool.wake, &pool.captured, tok, run.opts, cfg, dir_id, &fmt_errno_msg(&disp_dir, code));
return;
},
Ok(d) => d,
};
let mut walk_errors: Vec<Str> = Vec::new();
if !run.opts.no_ignore {
let _ = ig.extend_in_dir_options(sub_dir, &disp_dir, &rel, dots, gitignore_policy(run.opts), ignore_opts(run.opts), &mut walk_errors);
resolve_walk_errors(&mut walk_errors);
}
let split = SortedDir { dir: sub_dir, path_cstr: &path_cstr, rel_off, depth: dt_depth };
let (mut subdirs, batches, total_steps) = partition_sorted_dir(split, &rel, &w.list.names, &w.list.spans, run, rules, &ig, &mut walk_errors);
shrink_dir_buf_if_large(&mut w.list.dent);
shrink_dir_buf_if_large(&mut w.list.names);
let do_inline: bool = inline_ok && !batches.is_empty() && ((subdirs.is_empty() && batches.len() == 1) || batches[0].spans.len() <= 8) && !tok.is_cancelled() && total_steps < u32::MAX;
let (inline_b0, batches, total_steps, spare_buf) = if do_inline {
let ib: InlineBatch = try_inline_batch(sub_dir, &rel, &batches[0], init_out, run, pool, tok, w);
match ib {
InlineBatch::Bail => (None, batches, total_steps, Bytes::new()),
InlineBatch::Done(res) => (Some(res), batches, total_steps, Bytes::new()),
InlineBatch::Partial { res, next_idx } => {
let (nb, ns) = split_inline_batch_head(&mut subdirs, batches, total_steps, next_idx);
(Some(res), nb, ns, Bytes::new())
},
}
} else {
(None, batches, total_steps, init_out)
};
let mut plan_h: Vec<DirPlanBox> = vec![DirPlanBox { depth: dt_depth, rel, path_cstr, ig, ancestors: dt_anc, walk_errors, subdirs, batches, inline_b0 }];
let mut rec_h: Vec<Bytes> = if spare_buf.capacity() > 0 {
vec![spare_buf]
} else {
Vec::new()
};
let lease: FlushLease = rt::sure(pool.mutex.with(|st: &mut WalkState| -> Result<_, std::convert::Infallible> {
if (st.free_bufs.len() as u64) < cfg.max_free_bufs {
if let Ok(b) = rec_h.pop().ok_or(NotFound {}) {
st.free_bufs.push(b);
}
}
if let Ok(p) = plan_h.pop().ok_or(NotFound {}) {
publish_dir_plan(st, dir_id, p.depth, p.rel, p.path_cstr, rel_off, p.ig, p.ancestors, p.walk_errors, p.subdirs, p.batches, total_steps, p.inline_b0, true, run.opts, cfg.max_free_bufs);
}
Ok(claim_flush_and_wakes(st, run.opts, cfg))
}));
run_flush_lease(lease, &pool.mutex, &pool.wake, &pool.captured, tok, run.opts, cfg);
}

pub(crate) fn post_dir_reopen_error(code: i32, job: SortedBatchJob, dir_rel: &[u8], run: &SortedRun<'_>, pool: &SortedPool, tok: &CancelToken) {
let SortedBatchJob { dir_id, batch_idx, start_i, total_n, reserved, names, spans, out, .. } = job;
let mut errs: Vec<Str> = Vec::new();
if !run.opts.no_messages && start_i < total_n {
let sp0: heme_walk::RawDirItem = spans[start_i as usize];
let sh0: Bytes = format_shown_leaf(&run.shown_prefix, dir_rel, &(&names)[sp0.off as u64 as usize..(sp0.off + sp0.len) as u64 as usize], true, rt::path::host_flavor());
errs.push(fmt_errno_msg(&sh0, code));
}
let eb: BatchResult = BatchResult { out, errs, totals: Totals { searches: 0, matched_files: 0, bytes: 0, lines: 0, matches: 0, bytes_printed: 0, elapsed_ns: 0 }, matched: false, had_error: true, starts_with_sep: false, set_printed_any: false };
post_batch_chunk(&pool.mutex, &pool.wake, &pool.captured, tok, run.opts, pool.cfg, dir_id, batch_idx, eb, true, reserved, None);
}

pub(crate) fn process_sorted_files(ft: FileTask, init_out: Bytes, dref: &SortedDirRef, root_dir: &DirFd, run: &SortedRun<'_>, pool: &SortedPool, tok: &CancelToken, w: &mut SortedWorker) {
let FileTask { dir_id, dfs_key, step_idx, batch_idx, at, names, spans, reserved, .. } = ft;
let mut out: Bytes = init_out;
out.clear();
w.ctx.printed_any = false;
let start_i: u64 = at as u64;
let total_n: u64 = spans.len() as u64;
if matches!(run.opts.mode, Mode::Files) {
if matches!(run.opts.max_filesize, Some(_)) && !dref.rel.is_empty() {
let fdir_res: Result<DirFd, i32> = match 'try_23: {
Ok(Ok(match heme_walk::open_dir_under_opt(root_dir, &dref.cstr, dref.off, run.opts.follow) { Ok(v) => v, Err(e) => break 'try_23 Err(e) }))
} { Ok(v) => v, Err(Errno { code }) => Err(code), };
match fdir_res {
Ok(fdir) => {
let mut fdir_scope = Scoped::new(fdir, rt::DirFd::close_quiet);
let fdir = &mut *fdir_scope;
emit_files_batch(fdir, true, SortedBatchJob { dir_id, dfs_key, step_idx, batch_idx, start_i, total_n, reserved, names, spans, out }, &dref.rel, run, pool, tok);
},
Err(code) => post_dir_reopen_error(code, SortedBatchJob { dir_id, dfs_key, step_idx, batch_idx, start_i, total_n, reserved, names, spans, out }, &dref.rel, run, pool, tok),
}
} else {
emit_files_batch(root_dir, dref.rel.is_empty(), SortedBatchJob { dir_id, dfs_key, step_idx, batch_idx, start_i, total_n, reserved, names, spans, out }, &dref.rel, run, pool, tok);
}
return;
}
if dref.rel.is_empty() {
search_sorted_batch(root_dir, SortedBatchJob { dir_id, dfs_key, step_idx, batch_idx, start_i, total_n, reserved, names, spans, out }, &dref.rel, run, pool, tok, w);
return;
}
let bdir_res: Result<DirFd, i32> = match 'try_24: {
Ok(Ok(match heme_walk::open_dir_under_opt(root_dir, &dref.cstr, dref.off, run.opts.follow) { Ok(v) => v, Err(e) => break 'try_24 Err(e) }))
} { Ok(v) => v, Err(Errno { code }) => Err(code), };
let bdir: DirFd = match bdir_res {
Ok(d) => d,
Err(code) => {
post_dir_reopen_error(code, SortedBatchJob { dir_id, dfs_key, step_idx, batch_idx, start_i, total_n, reserved, names, spans, out }, &dref.rel, run, pool, tok);
return;
},
};
let mut bdir_scope = Scoped::new(bdir, rt::DirFd::close_quiet);
let bdir = &mut *bdir_scope;
search_sorted_batch(bdir, SortedBatchJob { dir_id, dfs_key, step_idx, batch_idx, start_i, total_n, reserved, names, spans, out }, &dref.rel, run, pool, tok, w);
}

pub(crate) fn emit_files_batch(fdir: &DirFd, can_stat: bool, job: SortedBatchJob, dir_rel: &[u8], run: &SortedRun<'_>, pool: &SortedPool, tok: &CancelToken) {
let SortedBatchJob { dir_id, dfs_key, step_idx, batch_idx, start_i, total_n, reserved, names, spans, out: out_in } = job;
let cfg: WalkRunCfg = pool.cfg;
let mut out: Bytes = out_in;
let errs: Vec<Str> = Vec::new();
let totals: Totals = Totals { searches: 0, matched_files: 0, bytes: 0, lines: 0, matches: 0, bytes_printed: 0, elapsed_ns: 0 };
let mut matched: bool = false;
let mut shown_buf: Bytes = Bytes::with_capacity((if !run.opts.quiet {
128
} else {
0
}) as usize);
let mut shown_prefix_len: u64 = 0;
if !run.opts.quiet {
format_shown_dir_into(&mut shown_buf, &run.shown_prefix, dir_rel);
shown_prefix_len = shown_buf.len() as u64;
}
for i in start_i..total_n {
if tok.is_cancelled() {
break;
}
let sp: heme_walk::RawDirItem = spans[i as usize];
if can_stat && file_exceeds_max_size(fdir, &names, sp.off as u64, sp.len as u64, run.opts) {
continue;
}
if !run.opts.quiet {
shown_buf.truncate(shown_prefix_len as usize);
rt::push_bytes(&mut shown_buf, &(&names)[sp.off as u64 as usize..(sp.off + sp.len) as u64 as usize]);
push_path(&mut out, &shown_buf, run.opts, cfg.color);
}
matched = true;
if run.opts.stop_on_match() {
tok.cancel();
break;
}
if i + 1 < total_n && out.len() as u64 >= cfg.sub_batch_cap {
let pb: BatchResult = BatchResult { out, errs, totals, matched, had_error: false, starts_with_sep: false, set_printed_any: true };
let cont: FileTask = FileTask { dir_id, dfs_key, step_idx, batch_idx, at: (i + 1) as u32, names, spans, reserved: 0, deferred_huge: false };
post_batch_chunk(&pool.mutex, &pool.wake, &pool.captured, tok, run.opts, cfg, dir_id, batch_idx, pb, false, reserved, Some(cont));
return;
}
}
let db: BatchResult = BatchResult { out, errs, totals, matched, had_error: false, starts_with_sep: false, set_printed_any: matched && !run.opts.quiet };
post_batch_chunk(&pool.mutex, &pool.wake, &pool.captured, tok, run.opts, cfg, dir_id, batch_idx, db, true, reserved, None);
}

pub(crate) fn search_sorted_batch(bdir: &DirFd, job: SortedBatchJob, dir_rel: &[u8], run: &SortedRun<'_>, pool: &SortedPool, tok: &CancelToken, w: &mut SortedWorker) {
let SortedBatchJob { dir_id, dfs_key, step_idx, batch_idx, start_i, total_n, reserved, names, spans, out: init_out } = job;
let cfg: WalkRunCfg = pool.cfg;
let mut out: Bytes = init_out;
let mut errs: Vec<Str> = Vec::new();
let mut totals: Totals = Totals { searches: 0, matched_files: 0, bytes: 0, lines: 0, matches: 0, bytes_printed: 0, elapsed_ns: 0 };
let mut matched: bool = false;
let mut had_error: bool = false;
let mut prog: SortedStreamProg = SortedStreamProg { first_seen: false, starts_sep: false };
let need_path: bool = !(run.opts.quiet && !run.opts.json);
let shape: Shape = file_shape(run.opts);
let fcfg: WalkFileCfg = WalkFileCfg { color: cfg.color, shape, early_64k: is_early_stream(run.opts, shape), sink_mode: SinkMode::Buffer, expect_reg: false, trust_short: false, allow_mmap: false };
let trust_short: bool = lean_trusts_short_eof(bdir, run.opts.follow);
let mut shown_buf: Bytes = Bytes::with_capacity((if need_path {
128
} else {
0
}) as usize);
let mut shown_prefix_len: u64 = 0;
if need_path {
format_shown_dir_into(&mut shown_buf, &run.shown_prefix, dir_rel);
shown_prefix_len = shown_buf.len() as u64;
}
for i in start_i..total_n {
if tok.is_cancelled() {
break;
}
let sp: heme_walk::RawDirItem = spans[i as usize];
let off: u64 = sp.off as u64;
let len: u64 = sp.len as u64;
if file_exceeds_max_size(bdir, &names, off, len, run.opts) {
continue;
}
if need_path {
shown_buf.truncate(shown_prefix_len as usize);
rt::push_bytes(&mut shown_buf, &(&names)[off as usize..(off + len) as usize]);
}
let lb: u64 = out.len() as u64;
let pb: bool = w.ctx.printed_any;
let mut defer_huge: bool = false;
let res: Result<FileHit, i32> = match par_walked_step(bdir, &names, off, len, &mut shown_buf, run.opts, run.engine, fcfg, trust_short && matches!(sp.kind, FileKind::File), b"", &mut w.scratch, &mut out, &mut w.ctx, &mut w.log) {
WalkFileStep::Done(r) => r,
WalkFileStep::Huge { fd: hfd, size, key: _, existing_pos: _ } => {
// A size == 0 non-regular or unknown-size fd cannot be closed and reopened safely:
// that would lose its already-read prefix or break a one-shot writer.
let can_now: bool = size == 0 || (i == start_i && rt::sure(pool.mutex.with(|st: &mut WalkState| -> Result<_, std::convert::Infallible> { Ok(is_exact_frontier_step(st, dir_id, step_idx) || live_reorder_bytes(st) < cfg.caps.soft_cap) })));
if !can_now {
rt::os::close_quiet(hfd);
defer_huge = true;
Ok(no_hit())
} else {
match 'try_27: {
Ok(Ok(match stream_walked_huge_sorted(&shown_buf, SortedHugeJob { fd: hfd, size, dir_id, batch_idx }, run, pool, tok, w, &mut out, &mut prog, pb) { Ok(v) => v, Err(e) => break 'try_27 Err(e) }))
} { Ok(v) => v, Err(rt::OneOf2::A(Errno { code })) => Err(code), Err(rt::OneOf2::B(NotFound {  })) => Err(libc::EINVAL), }
}
},
};
if defer_huge {
let partial: BatchResult = BatchResult { out, errs, totals, matched, had_error, starts_with_sep: prog.starts_sep, set_printed_any: w.ctx.printed_any };
let cont: FileTask = FileTask { dir_id, dfs_key, step_idx, batch_idx, at: i as u32, names, spans, reserved: 0, deferred_huge: i == start_i };
post_batch_chunk(&pool.mutex, &pool.wake, &pool.captured, tok, run.opts, cfg, dir_id, batch_idx, partial, false, reserved, Some(cont));
return;
}
match res {
Err(code) => {
if code == libc::EPIPE {
rt::sure(pool.mutex.with(|st: &mut WalkState| -> Result<_, std::convert::Infallible> {
st.epipe = true;
release_heap_digs(st);
st.work_heap.clear();
st.pending_units = 0;
Ok(())
}));
tok.cancel();
pool.wake.close();
break;
}
had_error = true;
if !run.opts.no_messages {
let ep: Bytes = format_shown_leaf(&run.shown_prefix, dir_rel, &(&names)[off as usize..(off + len) as usize], true, rt::path::host_flavor());
errs.push(fmt_errno_msg(&ep, code));
}
},
Ok(hit) => {
if record_hit(&mut totals, hit) {
matched = true;
if run.opts.stop_on_match() {
tok.cancel();
break;
}
}
if !prog.first_seen && out.len() as u64 > lb {
prog.first_seen = true;
if !pb && w.ctx.printed_any {
prog.starts_sep = true;
}
}
},
}
shrink_scratch_if_large(&mut w.scratch);
if i + 1 < total_n && out.len() as u64 >= cfg.sub_batch_cap && !tok.is_cancelled() {
let partial: BatchResult = BatchResult { out, errs, totals, matched, had_error, starts_with_sep: prog.starts_sep, set_printed_any: w.ctx.printed_any };
let cont: FileTask = FileTask { dir_id, dfs_key, step_idx, batch_idx, at: (i + 1) as u32, names, spans, reserved: 0, deferred_huge: false };
post_batch_chunk(&pool.mutex, &pool.wake, &pool.captured, tok, run.opts, cfg, dir_id, batch_idx, partial, false, reserved, Some(cont));
return;
}
}
let fb: BatchResult = BatchResult { out, errs, totals, matched, had_error, starts_with_sep: prog.starts_sep, set_printed_any: w.ctx.printed_any };
post_batch_chunk(&pool.mutex, &pool.wake, &pool.captured, tok, run.opts, cfg, dir_id, batch_idx, fb, true, reserved, None);
}

pub(crate) fn run_sorted_worker(root_dir: &DirFd, root_path: &[u8], run: &SortedRun<'_>, rules: SortedRules<'_>, pool: &SortedPool, tok: &CancelToken) {
let cfg: WalkRunCfg = pool.cfg;
let mut w: SortedWorker = SortedWorker { list: SortedListBufs { dent: Bytes::new(), names: Bytes::new(), spans: Vec::new() }, scratch: Bytes::new(), ctx: Ctx::new(run.opts.before, run.opts.after), log: FragmentLog { rows: Bytes::new(), dir_rows: Bytes::new(), dirty: false } };
loop {
let cancelled_now: bool = tok.is_cancelled();
let pop: PopOutcome = rt::sure(pool.mutex.with(|st: &mut WalkState| -> Result<_, std::convert::Infallible> { Ok(pop_work_item(st, cfg, PopCfg { cancelled: cancelled_now, quiet: run.opts.quiet })) }));
match pop {
PopOutcome::Done => {
pool.wake.close();
break;
},
PopOutcome::Wait => {
if matches!(pool.wake.recv(), Err(_)) {
let cancelled_wait: bool = tok.is_cancelled();
let done_now: bool = rt::sure(pool.mutex.with(|st: &mut WalkState| -> Result<_, std::convert::Infallible> {
if st.parked_waiters > 0 {
st.parked_waiters -= 1;
}
Ok(st.pending_units == 0 || cancelled_wait || st.epipe || st.write_errno != 0)
}));
if done_now {
break;
}
}
},
PopOutcome::Work { item, out_buf, dir_rel, dir_cstr, rel_off } => match item {
WorkItem::Dir(dt) => process_sorted_dir(dt, out_buf, root_dir, root_path, run, rules, pool, tok, &mut w),
WorkItem::Files(ft) => process_sorted_files(ft, out_buf, &SortedDirRef { rel: dir_rel, cstr: dir_cstr, off: rel_off }, root_dir, run, pool, tok, &mut w),
},
}
}
}
