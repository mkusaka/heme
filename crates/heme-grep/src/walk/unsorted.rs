//! `apps/bgrep/walk/unsorted.blood`.
use crate::*;

/// Settings shared by every worker of one unsorted work-stealing pool.
#[derive(Clone, Copy, Debug)]
pub(crate) struct UnsortedWalk<'a> {
pub(crate) excludes: &'a [heme_walk::Glob],
pub(crate) frag_bytes: &'a [u8],
pub(crate) opts: &'a Options,
pub(crate) engine: &'a Engine,
}

/// The pool's shape: worker count, flush size, and what the sink expects.
#[derive(Clone, Copy, Debug)]
pub(crate) struct UnsortedPoolCfg {
pub(crate) workers: u64,
pub(crate) flush_cap: u64,
pub(crate) color: bool,
pub(crate) sink_mode: SinkMode,
}

/// The shared handles of the unsorted pool: work channel, live/idle counters, stop and output.
#[derive(Debug)]
pub(crate) struct UnsortedPool {
pub(crate) ch: Channel<UnsortedWork>,
pub(crate) live: Atomic<u64>,
pub(crate) idle: Atomic<u32>,
pub(crate) stop: Atomic<u32>,
pub(crate) out: Mutex<UnsortedOut>,
}

/// How one worker searches and flushes each listed file.
#[derive(Clone, Copy, Debug)]
pub(crate) struct UnsortedFiles<'a> {
pub(crate) opts: &'a Options,
pub(crate) engine: &'a Engine,
pub(crate) frag_bytes: &'a [u8],
pub(crate) fcfg: WalkFileCfg,
pub(crate) flush_cap: u64,
pub(crate) sink_mode: SinkMode,
}

/// One file span inside a listing: its name slice in the listing's names buffer.
#[derive(Clone, Copy, Debug)]
pub(crate) struct UnsortedSpan {
pub(crate) off: u64,
pub(crate) len: u64,
}

/// The span range of one listing a worker searches right now.
#[derive(Clone, Copy, Debug)]
pub(crate) struct UnsortedRange {
pub(crate) start: u64,
pub(crate) end: u64,
}

/// The root a seed listing belongs to.
#[derive(Clone, Copy, Debug)]
pub(crate) struct UnsortedSeedRoot<'a> {
pub(crate) id: u32,
pub(crate) dir: &'a DirFd,
pub(crate) cstr: &'a Bytes,
pub(crate) dig: &'a heme_walk::DirIgnore,
pub(crate) ig: &'a heme_walk::RootIgnore,
}

/// One unlisted root to open, list and walk.
#[derive(Debug)]
pub(crate) struct UnsortedWalkRoot<'a> {
pub(crate) shown_prefix: Bytes,
pub(crate) ig: heme_walk::RootIgnore,
pub(crate) in_repo: bool,
pub(crate) errors: &'a [Str],
}

/// A listed root ready to seed an unsorted pool.
#[derive(Debug)]
pub(crate) struct UnsortedListedRoot<'a> {
pub(crate) dir: &'a DirFd,
pub(crate) cstr: &'a Bytes,
pub(crate) shown_prefix: Bytes,
pub(crate) ig: heme_walk::RootIgnore,
pub(crate) dig: heme_walk::DirIgnore,
pub(crate) errors: &'a [Str],
pub(crate) names: Bytes,
pub(crate) spans: &'a [heme_walk::RawDirItem],
}

#[derive(Debug)]
pub(crate) struct UnsortedDirJob {
pub(crate) root_id: u32,
pub(crate) depth: u32,
pub(crate) rel_off: u32,
pub(crate) follow_self: bool,
pub(crate) snap_ok: bool,
pub(crate) dig_sig: u64,
pub(crate) path_cstr: Bytes,
/// Refcounted ignore snapshot (`dig_bank`, `0` = no inherited rules).
pub(crate) dig_id: u64,
pub(crate) ancestors: Vec<FileId>,
}

#[derive(Debug)]
pub(crate) struct UnsortedFileBatch {
pub(crate) root_id: u32,
pub(crate) dir_cstr: Bytes,
pub(crate) rel_off: u32,
pub(crate) follow_self: bool,
pub(crate) names: Bytes,
pub(crate) spans: Vec<heme_walk::RawDirItem>,
}

#[derive(Debug)]
pub(crate) enum UnsortedWork {
Dir(UnsortedDirJob),
Files(UnsortedFileBatch),
}

#[derive(Debug)]
pub(crate) struct UnsortedRoot {
pub(crate) shown_prefix: Bytes,
pub(crate) glob_prefix: Bytes,
pub(crate) root_ig: heme_walk::RootIgnore,
pub(crate) fast_no_ig: bool,
}

#[derive(Debug)]
pub(crate) struct UnsortedOut {
pub(crate) captured: Bytes,
pub(crate) printed_any: bool,
pub(crate) epipe: bool,
pub(crate) write_errno: i32,
}

#[derive(Debug)]
pub(crate) struct UnsortedWorkerRes {
pub(crate) log: FragmentLog,
pub(crate) totals: Totals,
pub(crate) matched: bool,
pub(crate) had_error: bool,
}

#[derive(Debug)]
pub(crate) struct UnsortedBuf {
pub(crate) log: FragmentLog,
pub(crate) scratch: Bytes,
pub(crate) shown: Bytes,
pub(crate) out: Bytes,
pub(crate) errs: Vec<Str>,
pub(crate) ctx: Ctx,
pub(crate) totals: Totals,
pub(crate) matched: bool,
pub(crate) had_error: bool,
pub(crate) starts_sep: bool,
pub(crate) first_seen: bool,
pub(crate) flushes: u64,
}

#[inline]
pub(crate) fn can_use_fast_no_ig(opts: &Options, root_ig: &heme_walk::RootIgnore, excludes: &[heme_walk::Glob]) -> bool {
!opts.follow && opts.no_ignore && !root_ig.custom.has_any_rules() && (opts.hidden || raw_list_drops_hidden(opts, !excludes.is_empty())) && excludes.is_empty() && opts.globs.is_empty() && matches!(opts.max_filesize, None)
}

#[inline]
pub fn shrink_scratch_if_large(scratch: &mut Bytes) {
if scratch.capacity() as u64 > WALKED_WHOLE_MAX {
*scratch = Bytes::with_capacity(READ_BLOCK as usize);
}
}

#[inline]
pub fn shrink_dir_buf_if_large(b: &mut Bytes) {
if b.capacity() as u64 > WALKED_WHOLE_MAX {
*b = Bytes::new();
}
}

pub(crate) fn make_child_dir_job(root_id: u32, depth: u32, parent_cstr: &Bytes, parent_rel_off: u32, leaf: &[u8], dig_id: u64, snap_ok: bool, dig_sig: u64, ancestors: Vec<FileId>) -> UnsortedDirJob {
let flavor: PathFlavor = rt::path::host_flavor();
let plen: u64 = if !parent_cstr.is_empty() {
parent_cstr.len() as u64 - 1
} else {
0
};
let need_sep: bool = needs_path_sep_in(flavor, &parent_cstr[..plen as usize]);
let cap: u64 = plen + (if need_sep {
1
} else {
0
}) + leaf.len() as u64 + 1;
let mut pc: Bytes = Bytes::with_capacity(cap as usize);
if plen > 0 {
rt::push_bytes(&mut pc, &parent_cstr[..plen as usize]);
}
if need_sep {
rt::push_byte(&mut pc, path_sep_for(flavor));
}
let child_leaf_off: u32 = pc.len() as u64 as u32;
rt::push_bytes(&mut pc, leaf);
rt::push_byte(&mut pc, 0);
let child_rel_off: u32 = if depth == 0 {
child_leaf_off
} else {
parent_rel_off
};
UnsortedDirJob { root_id, depth: depth + 1, rel_off: child_rel_off, follow_self: false, snap_ok, dig_sig, path_cstr: pc, dig_id, ancestors }
}

pub(crate) fn flush_unsorted(pool: &UnsortedPool, opts: &Options, sink_mode: SinkMode, ub: &mut UnsortedBuf) {
if ub.out.is_empty() && ub.errs.is_empty() {
return;
}
let set_printed: bool = ub.ctx.printed_any || (matches!(opts.mode, Mode::Files) && ub.matched);
let starts_sep: bool = ub.starts_sep;
let werr: i32 = rt::sure(pool.out.with(|uo: &mut UnsortedOut| -> Result<_, std::convert::Infallible> {
for msg in ub.errs.iter() {
rt::sys::stdio::eprintln(msg);
}
if uo.epipe || uo.write_errno != 0 {
if uo.epipe {
Ok(libc::EPIPE)
} else {
Ok(uo.write_errno)
}
} else {
let mut ec: i32 = 0;
if !opts.quiet && !ub.out.is_empty() {
let need_sep: bool = uo.printed_any && starts_sep && (use_heading(opts) || (matches!(file_shape(opts), Shape::Context) && !opts.json));
if matches!(sink_mode, SinkMode::Buffer) {
if need_sep {
let _ = push_group_sep_if_needed(&mut uo.captured, opts);
}
rt::push_bytes(&mut uo.captured, &ub.out);
} else {
ec = match 'try_2: {
if need_sep {
// Same gap the buffered path writes: NUL under `--null-data`, else `\n`.
let mut sep_buf: Bytes = Bytes::with_capacity(16);
let _ = push_group_sep_if_needed(&mut sep_buf, opts);
if !sep_buf.is_empty() {
match rt::os::write_raw_all(1, &sep_buf) { Ok(v) => v, Err(e) => break 'try_2 Err(e) };
}
}
match rt::os::write_raw_all(1, &ub.out) { Ok(v) => v, Err(e) => break 'try_2 Err(e) };
Ok(0)
} { Ok(v) => v, Err(Errno { code }) => code, };
if ec != 0 {
if ec == libc::EPIPE {
uo.epipe = true;
} else {
uo.write_errno = ec;
}
}
}
}
if ec == 0 && set_printed {
uo.printed_any = true;
}
Ok(ec)
}
}));
ub.out.clear();
if ub.out.capacity() as u64 > FLUSH_COALESCE_BYTES {
ub.out = Bytes::new();
}
ub.errs.clear();
ub.starts_sep = false;
ub.first_seen = false;
ub.ctx.printed_any = false;
ub.flushes += 1;
if werr != 0 {
pool.stop.store(1, rt::sync::Ordering::Release);
pool.ch.close();
}
}

pub(crate) fn handle_unsorted_file(dir: &DirFd, buf: &Bytes, at: UnsortedSpan, expect_reg: bool, shown_prefix: &[u8], parent_rel: &[u8], need_path: bool, files: UnsortedFiles<'_>, pool: &UnsortedPool, ub: &mut UnsortedBuf) -> bool {
if matches!(files.opts.mode, Mode::Files) {
if !files.opts.quiet {
push_path(&mut ub.out, &ub.shown, files.opts, files.fcfg.color);
}
ub.matched = true;
if files.opts.stop_on_match() {
pool.stop.store(1, rt::sync::Ordering::Release);
pool.ch.close();
return true;
}
} else {
let lb: u64 = ub.out.len() as u64;
let pb: bool = ub.ctx.printed_any;
let fcfg: WalkFileCfg = WalkFileCfg { expect_reg, ..files.fcfg };
match search_walked_direct_reuse(dir, buf, at.off, at.len, &mut ub.shown, files.opts, files.engine, fcfg, files.frag_bytes, &mut ub.scratch, &mut ub.out, &mut ub.ctx, &mut ub.log) {
Err(code) => {
ub.had_error = true;
if !files.opts.no_messages {
if need_path {
ub.errs.push(fmt_errno_msg(&ub.shown, code));
} else {
let ep: Bytes = format_shown_leaf(shown_prefix, parent_rel, &buf[at.off as usize..(at.off + at.len) as usize], true, rt::path::host_flavor());
ub.errs.push(fmt_errno_msg(&ep, code));
}
}
},
Ok(hit) => {
if record_hit(&mut ub.totals, hit) {
ub.matched = true;
if files.opts.stop_on_match() {
pool.stop.store(1, rt::sync::Ordering::Release);
pool.ch.close();
return true;
}
}
if !ub.first_seen && ub.out.len() as u64 > lb {
ub.first_seen = true;
if !pb && ub.ctx.printed_any {
ub.starts_sep = true;
}
}
},
}
shrink_scratch_if_large(&mut ub.scratch);
}
let thresh: u64 = if matches!(files.sink_mode, SinkMode::LineFlush) {
1
} else {
progressive_flush_threshold(ub.flushes, files.flush_cap, files.sink_mode)
};
if ub.out.len() as u64 >= thresh {
flush_unsorted(pool, files.opts, files.sink_mode, ub);
}
false
}

/// Ignore snapshot held by a queued work item (`0` for file batches, which own none).
pub(crate) fn unsorted_work_dig(it: UnsortedWork) -> u64 {
match it {
UnsortedWork::Dir(j) => j.dig_id,
UnsortedWork::Files(_) => 0,
}
}

/// Queues one work item, releasing its ignore snapshot if the channel is already closed so an
/// early stop never strands a refcount.
pub(crate) fn send_unsorted_work(dig_mx: &Mutex<heme_walk::DigBank>, work_ch: &Channel<UnsortedWork>, it: UnsortedWork) -> bool {
match work_ch.send(it) {
Ok(_) => true,
Err(e) => {
let back: UnsortedWork = match e {
SendError::Closed(item) => item,
SendError::Full(item) => item,
};
heme_walk::release_dig(dig_mx, unsorted_work_dig(back));
false
},
}
}

/// Drops every queued snapshot on a worker's private stack before an early exit.
pub(crate) fn release_unsorted_stack(dig_mx: &Mutex<heme_walk::DigBank>, local_stack: &mut Vec<UnsortedWork>) {
while !local_stack.is_empty() {
let it: UnsortedWork = match local_stack.pop().ok_or(NotFound {}) { Ok(v) => v, Err(NotFound {  }) => break, };
heme_walk::release_dig(dig_mx, unsorted_work_dig(it));
}
}

pub(crate) fn publish_unsorted_children(dig_mx: &Mutex<heme_walk::DigBank>, pool: &UnsortedPool, workers: u64, local_stack: &mut Vec<UnsortedWork>, items: &mut Vec<UnsortedWork>, force_global: bool) {
let k: u64 = items.len() as u64;
if k == 0 {
return;
}
let _ = pool.live.fetch_add(k, rt::sync::Ordering::AcqRel);
let send_global: bool = workers > 1 && (force_global || pool.idle.load(rt::sync::Ordering::Acquire) > 0 || pool.live.load(rt::sync::Ordering::Relaxed) <= workers * 4);
if send_global {
while !items.is_empty() {
let it: UnsortedWork = match items.pop().ok_or(NotFound {}) { Ok(v) => v, Err(NotFound {  }) => break, };
if !send_unsorted_work(dig_mx, &pool.ch, it) {
let _ = pool.live.fetch_sub(1, rt::sync::Ordering::AcqRel);
}
}
} else {
while !items.is_empty() {
let it: UnsortedWork = match items.pop().ok_or(NotFound {}) { Ok(v) => v, Err(NotFound {  }) => break, };
local_stack.push(it);
}
}
}

pub(crate) fn donate_unsorted_half(dig_mx: &Mutex<heme_walk::DigBank>, pool: &UnsortedPool, workers: u64, local_stack: &mut Vec<UnsortedWork>) {
let n: u64 = local_stack.len() as u64;
if workers <= 1 || n == 0 || pool.idle.load(rt::sync::Ordering::Acquire) == 0 {
return;
}
let give: u64 = (n + 1) / 2;
for _i in 0..give {
let it: UnsortedWork = match local_stack.pop().ok_or(NotFound {}) { Ok(v) => v, Err(NotFound {  }) => break, };
if !send_unsorted_work(dig_mx, &pool.ch, it) {
let _ = pool.live.fetch_sub(1, rt::sync::Ordering::AcqRel);
}
}
}

pub(crate) fn finish_unsorted_item(pool: &UnsortedPool) {
if pool.live.fetch_sub(1, rt::sync::Ordering::AcqRel) == 1 {
pool.ch.close();
}
}

pub(crate) fn run_unsorted_file_spans(dir: &DirFd, names: &Bytes, spans: &[heme_walk::RawDirItem], rng: UnsortedRange, shown_prefix: &[u8], parent_rel: &[u8], need_path: bool, files: UnsortedFiles<'_>, pool: &UnsortedPool, ub: &mut UnsortedBuf) {
let mut base_len: u64 = 0;
if need_path {
format_shown_dir_into(&mut ub.shown, shown_prefix, parent_rel);
base_len = ub.shown.len() as u64;
} else {
ub.shown.clear();
}
let has_max_sz: bool = matches!(files.opts.max_filesize, Some(_));
for i in rng.start..rng.end {
if pool.stop.load(rt::sync::Ordering::Relaxed) != 0 {
break;
}
let sp: heme_walk::RawDirItem = spans[i as usize];
let at: UnsortedSpan = UnsortedSpan { off: sp.off as u64, len: sp.len as u64 };
if has_max_sz && file_exceeds_max_size(dir, names, at.off, at.len, files.opts) {
continue;
}
if need_path {
ub.shown.truncate(base_len as usize);
rt::push_bytes(&mut ub.shown, &names[at.off as usize..(at.off + at.len) as usize]);
}
let expect_reg: bool = matches!(sp.kind, FileKind::File);
if handle_unsorted_file(dir, names, at, expect_reg, shown_prefix, parent_rel, need_path, files, pool, ub) {
break;
}
}
}

pub(crate) fn split_unsorted_batches(root_id: u32, dir_cstr: &Bytes, rel_off: u32, follow_self: bool, names: &Bytes, files: &[heme_walk::RawDirItem], start_i: u64, batch_files: u64, out_items: &mut Vec<UnsortedWork>) {
let dc_view = dir_cstr;
let mut i: u64 = start_i;
while i < files.len() as u64 {
let mut end_i: u64 = i + batch_files;
if end_i > files.len() as u64 {
end_i = files.len() as u64;
}
let count: u64 = end_i - i;
let mut b_names: Bytes = Bytes::with_capacity((count * 24) as usize);
let mut b_spans: Vec<heme_walk::RawDirItem> = Vec::with_capacity(count as usize);
for k in i..end_i {
let sp: heme_walk::RawDirItem = files[k as usize];
let off: u64 = sp.off as u64;
let len: u64 = sp.len as u64;
let noff: u32 = b_names.len() as u64 as u32;
rt::push_bytes(&mut b_names, &names[off as usize..(off + len) as usize]);
rt::push_byte(&mut b_names, 0);
b_spans.push(heme_walk::RawDirItem { off: noff, len: sp.len, kind: sp.kind, hidden: sp.hidden, ino: sp.ino, meta: heme_walk::BulkMeta { present: false, size: 0, disk: 0, mtime_ns: 0, mode: 0 } });
}
let mut dc_copy: Bytes = Bytes::with_capacity(dc_view.len());
rt::push_bytes(&mut dc_copy, dc_view);
out_items.push(UnsortedWork::Files(UnsortedFileBatch { root_id, dir_cstr: dc_copy, rel_off, follow_self, names: b_names, spans: b_spans }));
i = end_i;
}
}

/// Records an `-L` dangling-symlink error for a kept entry (matching `seq_walk` and `rg 16.0.0`).
/// Returns `Some(msg)` when `!opts.no_messages`.
pub(crate) fn broken_symlink_err_msg(opts: &Options, dir: &DirFd, shown_prefix: &[u8], rel_bytes: &[u8], names: &Bytes, off: u64, len: u64, had_error: &mut bool) -> Option<Str> {
let leaf = &names[off as usize..(off + len) as usize];
*had_error = true;
if opts.no_messages {
return None;
}
let ep: Bytes = format_shown_leaf(shown_prefix, rel_bytes, leaf, true, rt::path::host_flavor());
Some(fmt_errno_msg(&ep, broken_symlink_errno(dir, names, off, len)))
}

pub(crate) fn run_unsorted_worker(dig_mx: &Mutex<heme_walk::DigBank>, roots: &[UnsortedRoot], wcfg: UnsortedWalk<'_>, pc: UnsortedPoolCfg, pool: &UnsortedPool) -> UnsortedWorkerRes {
let shape: Shape = file_shape(wcfg.opts);
let fcfg: WalkFileCfg = WalkFileCfg { color: pc.color, shape, early_64k: is_early_stream(wcfg.opts, shape), sink_mode: SinkMode::Buffer, allow_mmap: wcfg.opts.walk_mmap, expect_reg: false, trust_short: false };
let mut files = UnsortedFiles { opts: wcfg.opts, engine: wcfg.engine, frag_bytes: wcfg.frag_bytes, fcfg, flush_cap: pc.flush_cap, sink_mode: pc.sink_mode };
let lcfg: ListCfg = ListCfg { has_excludes: !wcfg.excludes.is_empty(), sort_entries: false };
let need_path: bool = !(wcfg.opts.quiet && !wcfg.opts.json) || matches!(wcfg.opts.mode, Mode::Files);
let mut dent_buf: Bytes = Bytes::new();
let mut names: Bytes = Bytes::new();
let mut spans: Vec<heme_walk::RawDirItem> = Vec::new();
let mut kept_files: Vec<heme_walk::RawDirItem> = Vec::new();
let mut subs: Vec<heme_walk::RawDirItem> = Vec::new();
let mut child_work: Vec<UnsortedWork> = Vec::new();
let mut local_stack: Vec<UnsortedWork> = Vec::new();
let mut ig_scratch: heme_walk::EntryScratch = heme_walk::EntryScratch::new();
let mut glob_scratch: heme_walk::EntryScratch = heme_walk::EntryScratch::new();
let mut ub: UnsortedBuf = UnsortedBuf { scratch: Bytes::with_capacity(READ_BLOCK as usize), shown: Bytes::with_capacity(256), out: Bytes::new(), errs: Vec::new(), ctx: Ctx::new(wcfg.opts.before, wcfg.opts.after), totals: Totals { searches: 0, matched_files: 0, bytes: 0, lines: 0, matches: 0, bytes_printed: 0, elapsed_ns: 0 }, log: FragmentLog { rows: Bytes::new(), dir_rows: Bytes::new(), dirty: false }, matched: false, had_error: false, starts_sep: false, first_seen: false, flushes: 0 };
loop {
if pool.stop.load(rt::sync::Ordering::Relaxed) != 0 {
release_unsorted_stack(dig_mx, &mut local_stack);
pool.ch.close();
break;
}
donate_unsorted_half(dig_mx, pool, pc.workers, &mut local_stack);
let item: UnsortedWork = if !local_stack.is_empty() {
match local_stack.pop().ok_or(NotFound {}) { Ok(v) => v, Err(NotFound {  }) => break, }
} else {
if pc.workers > 1 {
let _ = pool.idle.fetch_add(1, rt::sync::Ordering::AcqRel);
}
let recv_opt: Option<UnsortedWork> = pool.ch.recv().ok();
if pc.workers > 1 {
let _ = pool.idle.fetch_sub(1, rt::sync::Ordering::AcqRel);
}
if matches!(recv_opt, None) {
release_unsorted_stack(dig_mx, &mut local_stack);
}
match recv_opt {
Some(it) => it,
None => break,
}
};
if pool.stop.load(rt::sync::Ordering::Relaxed) != 0 {
heme_walk::release_dig(dig_mx, unsorted_work_dig(item));
release_unsorted_stack(dig_mx, &mut local_stack);
finish_unsorted_item(pool);
pool.ch.close();
break;
}
match item {
UnsortedWork::Files(fb) => {
let rmeta = &roots[fb.root_id as u64 as usize];
let flen: u64 = if !fb.dir_cstr.is_empty() {
fb.dir_cstr.len() as u64 - 1
} else {
0
};
let ro: u64 = fb.rel_off as u64;
let parent_rel: Bytes = if flen > ro {
path_bytes(&(&fb.dir_cstr)[ro as usize..flen as usize])
} else {
Bytes::new()
};
let opened: Result<DirFd, i32> = match 'try_11: {
Ok(Ok(match open_dir_cstr(&fb.dir_cstr, fb.follow_self || wcfg.opts.follow) { Ok(v) => v, Err(e) => break 'try_11 Err(e) }))
} { Ok(v) => v, Err(Errno { code }) => Err(code), };
match opened {
Err(code) => {
ub.had_error = true;
if !wcfg.opts.no_messages && !fb.spans.is_empty() {
let sp0: heme_walk::RawDirItem = fb.spans[0];
let sh0: Bytes = format_shown_leaf(&rmeta.shown_prefix, &parent_rel, &(&fb.names)[sp0.off as u64 as usize..(sp0.off + sp0.len) as u64 as usize], true, rt::path::host_flavor());
ub.errs.push(fmt_errno_msg(&sh0, code));
}
},
Ok(dir) => {
let mut dir_scope = Scoped::new(dir, rt::DirFd::close_quiet);
let dir = &mut *dir_scope;
files.fcfg.trust_short = !fb.spans.is_empty() && !matches!(wcfg.opts.mode, Mode::Files) && lean_trusts_short_eof(dir, wcfg.opts.follow);
run_unsorted_file_spans(dir, &fb.names, &fb.spans, UnsortedRange { start: 0, end: fb.spans.len() as u64 }, &rmeta.shown_prefix, &parent_rel, need_path, files, pool, &mut ub);
},
}
finish_unsorted_item(pool);
},
UnsortedWork::Dir(job) => {
let rmeta = &roots[job.root_id as u64 as usize];
let flen: u64 = if !job.path_cstr.is_empty() {
job.path_cstr.len() as u64 - 1
} else {
0
};
let open_res: Result<DirFd, i32> = match 'try_12: {
Ok(Ok(match open_dir_cstr(&job.path_cstr, job.follow_self || wcfg.opts.follow) { Ok(v) => v, Err(e) => break 'try_12 Err(e) }))
} { Ok(v) => v, Err(Errno { code }) => Err(code), };
let dir: DirFd = match open_res {
Err(code) => {
ub.had_error = true;
if !wcfg.opts.no_messages {
ub.errs.push(fmt_errno_msg(&(&job.path_cstr)[..flen as usize], code));
}
heme_walk::release_dig(dig_mx, job.dig_id);
finish_unsorted_item(pool);
continue;
},
Ok(d) => d,
};
let mut dir_scope = Scoped::new(dir, rt::DirFd::close_quiet);
let dir = &mut *dir_scope;
let mut cur_anc: Vec<FileId> = job.ancestors;
if wcfg.opts.follow {
if job.depth == 0 {
let did: Option<FileId> = match heme_walk::dir_file_id(dir) { Ok(v) => v, Err(Errno { .. }) => None, };
if let Some(cid) = did {
cur_anc.push(cid);
}
} else {
match follow_dir_check(&cur_anc, dir) {
Ok(cid) => cur_anc.push(cid),
Err(reason) => {
ub.had_error = true;
if !wcfg.opts.no_messages {
ub.errs.push(fmt_follow_refusal(reason, &(&job.path_cstr)[..flen as usize]));
}
heme_walk::release_dig(dig_mx, job.dig_id);
finish_unsorted_item(pool);
continue;
},
}
}
}
let ro: u64 = job.rel_off as u64;
kept_files.clear();
subs.clear();
child_work.clear();
let mut snap_hit: bool = false;
if job.snap_ok && job.depth > 0 {
if let Some(c) = &wcfg.opts.fragments {
snap_hit = probe_dir_snap(c, wcfg.frag_bytes, dir, job.dig_sig, &mut names, &mut subs, &mut kept_files);
}
}
let mut child_snap_ok: bool = job.snap_ok;
let mut child_dig_sig: u64 = job.dig_sig;
let mut sub_dig: u64 = 0;
if snap_hit {
// DirSnap hit: ignore state is unchanged, so pass `job.dig_id` straight through
// without cloning `DirIgnore` or allocating a new `DigBank` slot.
if subs.is_empty() {
heme_walk::release_dig(dig_mx, job.dig_id);
} else if subs.len() == 1 {
sub_dig = job.dig_id;
} else {
heme_walk::retain_dig(dig_mx, job.dig_id, subs.len() as u64 - 1);
sub_dig = job.dig_id;
}
} else {
let dots_res: Result<heme_walk::DirMeta, i32> = match 'try_13: {
Ok(Ok(match bgrep_list_dir_raw(dir, wcfg.opts, lcfg, &mut dent_buf, &mut names, &mut spans) { Ok(v) => v, Err(e) => break 'try_13 Err(e) }))
} { Ok(v) => v, Err(Errno { code }) => Err(code), };
let dots: heme_walk::DirMeta = match dots_res {
Err(code) => {
ub.had_error = true;
if !wcfg.opts.no_messages {
ub.errs.push(fmt_errno_msg(&(&job.path_cstr)[..flen as usize], code));
}
heme_walk::release_dig(dig_mx, job.dig_id);
finish_unsorted_item(pool);
continue;
},
Ok(d) => d,
};
let mut dig: heme_walk::DirIgnore = heme_walk::resolve_dig(dig_mx, job.dig_id);
let dir_is_clean: bool = !matches!(dots.local_git, Some(_)) && !dots.has_gitignore && !dots.has_ignore && !dots.has_rgignore && !dots.has_fdignore;
if !wcfg.opts.no_ignore && job.depth > 0 {
let mut werrs: Vec<Str> = Vec::new();
let _ = dig.extend_in_dir_options(dir, &(&job.path_cstr)[..flen as usize], &(&job.path_cstr)[ro as usize..flen as usize], dots, gitignore_policy(wcfg.opts), ignore_opts(wcfg.opts), &mut werrs);
resolve_walk_errors(&mut werrs);
for bad in werrs.iter() {
ub.had_error = true;
if !wcfg.opts.no_messages {
ub.errs.push(fmt_walk_err(bad));
}
}
}
let descend: bool = can_descend_depth(wcfg.opts, job.depth as u64);
let rel_bytes = if flen > ro {
&(&job.path_cstr)[ro as usize..flen as usize]
} else {
&(&job.path_cstr)[..0]
};
if rmeta.fast_no_ig {
for &sp in spans.iter() {
if matches!(sp.kind, FileKind::Dir) {
if descend && !one_fs_crosses(wcfg.opts, dir, &names, sp.off as u64, sp.len as u64) {
subs.push(sp);
}
} else if matches!(sp.kind, FileKind::File) {
kept_files.push(sp);
}
}
} else {
let glob_parent: Bytes = make_glob_parent_bytes(&rmeta.glob_prefix, rel_bytes);
for &sp in spans.iter() {
let off: u64 = sp.off as u64;
let len: u64 = sp.len as u64;
let is_dir: bool = matches!(sp.kind, FileKind::Dir);
let is_broken_sym: bool = wcfg.opts.follow && matches!(sp.kind, FileKind::Symlink);
let keep: bool = keep_dir_entry(wcfg.opts, wcfg.excludes, &rmeta.root_ig, &dig, &glob_parent, rel_bytes, &(&names)[off as usize..(off + len) as usize], sp, &mut ig_scratch, &mut glob_scratch);
if !keep {
continue;
}
if is_broken_sym {
if let Some(msg) = broken_symlink_err_msg(wcfg.opts, dir, &rmeta.shown_prefix, rel_bytes, &names, off, len, &mut ub.had_error) {
ub.errs.push(msg);
}
continue;
}
if is_dir {
if descend && !one_fs_crosses(wcfg.opts, dir, &names, off, len) {
subs.push(sp);
}
} else {
kept_files.push(sp);
}
}
}
if kept_files.len() > 1 && kept_files[0].ino != 0 {
rt::sure(rt::vec_::sort_by(&mut kept_files, |&a, &b| -> Result<_, std::convert::Infallible> { if a.ino < b.ino {
Ok(Ordering::Less)
} else if a.ino > b.ino {
Ok(Ordering::Greater)
} else {
Ok(Ordering::Equal)
} }));
}
if job.snap_ok && job.depth > 0 {
if dir_is_clean {
if let Some(c) = &wcfg.opts.fragments {
record_dir_snap(c, &mut ub.log, dir, job.dig_sig, &names, &subs, &kept_files);
}
} else if let Some(c) = &wcfg.opts.fragments {
let (ok_sub, next_sig) = mix_dir_local_ignores_sig(c, job.dig_sig, &(&job.path_cstr)[..flen as usize], dots);
child_snap_ok = ok_sub;
child_dig_sig = next_sig;
} else {
child_snap_ok = false;
}
}
if !subs.is_empty() {
sub_dig = heme_walk::publish_dig(dig_mx, dig, subs.len() as u64);
} else {
let _ = dig;
}
}
for si in 0..subs.len() as u64 {
let sp: heme_walk::RawDirItem = subs[si as usize];
let off: u64 = sp.off as u64;
let len: u64 = sp.len as u64;
let canc: Vec<FileId> = clone_dev_inos(&cur_anc);
child_work.push(UnsortedWork::Dir(make_child_dir_job(job.root_id, job.depth, &job.path_cstr, job.rel_off, &(&names)[off as usize..(off + len) as usize], sub_dig, child_snap_ok, child_dig_sig, canc)));
}
// One batch's search decides how many workers a directory's files reach, so
// `-z` splits at [[PAR_ZIP_BATCH_FILES]]: a flat tree of archives must not ride
// the single worker that happened to list it.
let batch_files: u64 = walk_batch_files(wcfg.opts, PAR_BATCH_FILES);
let flat_big: bool = job.depth == 0 && subs.is_empty() && pc.workers > 1 && kept_files.len() > 1 && (kept_files.len() as u64) <= batch_files && flat_dir_wants_par(dir, &names, &kept_files, wcfg.opts);
let do_split: bool = flat_big || (kept_files.len() as u64 > batch_files && (kept_files.len() as u64 >= batch_files * 2 || pool.idle.load(rt::sync::Ordering::Relaxed) > 0));
let inline_end: u64 = if flat_big {
1
} else if do_split {
batch_files
} else {
kept_files.len() as u64
};
if flat_big {
kept_files = sort_spans_desc_by_size(dir, &names, &kept_files, wcfg.opts);
let batch_rel_off: u32 = flen as u32;
let mut ki: u64 = kept_files.len() as u64;
// Push ascending so publish_unsorted_children's LIFO pop enqueues largest files first.
while ki > 1 {
ki -= 1;
split_unsorted_batches(job.root_id, &job.path_cstr, batch_rel_off, true, &names, &(&kept_files)[ki as usize..(ki + 1) as usize], 0, 1, &mut child_work);
}
} else if do_split {
let batch_rel_off: u32 = if job.depth == 0 {
flen as u32
} else {
job.rel_off
};
split_unsorted_batches(job.root_id, &job.path_cstr, batch_rel_off, job.depth == 0, &names, &kept_files, inline_end, batch_files, &mut child_work);
}
let force_global: bool = job.depth <= 1 || do_split;
publish_unsorted_children(dig_mx, pool, pc.workers, &mut local_stack, &mut child_work, force_global);
if inline_end > 0 && pool.stop.load(rt::sync::Ordering::Relaxed) == 0 {
let pr_view = if flen > ro {
&(&job.path_cstr)[ro as usize..flen as usize]
} else {
&(&job.path_cstr)[..0]
};
files.fcfg.trust_short = !matches!(wcfg.opts.mode, Mode::Files) && lean_trusts_short_eof(dir, wcfg.opts.follow);
run_unsorted_file_spans(dir, &names, &kept_files, UnsortedRange { start: 0, end: inline_end }, &rmeta.shown_prefix, pr_view, need_path, files, pool, &mut ub);
}
shrink_dir_buf_if_large(&mut dent_buf);
shrink_dir_buf_if_large(&mut names);
finish_unsorted_item(pool);
},
}
}
flush_unsorted(pool, wcfg.opts, pc.sink_mode, &mut ub);
UnsortedWorkerRes { log: ub.log, totals: ub.totals, matched: ub.matched, had_error: ub.had_error }
}

pub(crate) fn seed_listed_root(dig_mx: &Mutex<heme_walk::DigBank>, sroot: UnsortedSeedRoot<'_>, root: &UnsortedRoot, names: &Bytes, spans: &[heme_walk::RawDirItem], wcfg: UnsortedWalk<'_>, workers: u64, seeds: &mut Vec<UnsortedWork>, had_error: &mut bool) {
let flen: u64 = if !sroot.cstr.is_empty() {
sroot.cstr.len() as u64 - 1
} else {
0
};
let root_anc: Vec<FileId> = if wcfg.opts.follow {
follow_root_ancestors(sroot.dir, &sroot.cstr[..flen as usize])
} else {
Vec::new()
};
let dig: heme_walk::DirIgnore = sroot.dig.clone_state();
let descend: bool = can_descend_depth(wcfg.opts, 0);
let mut ig_scratch: heme_walk::EntryScratch = heme_walk::EntryScratch::new();
let mut glob_scratch: heme_walk::EntryScratch = heme_walk::EntryScratch::new();
let mut kept_files: Vec<heme_walk::RawDirItem> = Vec::new();
let mut subs: Vec<heme_walk::RawDirItem> = Vec::new();
let glob_parent: Bytes = make_glob_parent_bytes(&root.glob_prefix, b"");
let empty_rel = &sroot.cstr[..0];
for &sp in spans.iter() {
let off: u64 = sp.off as u64;
let len: u64 = sp.len as u64;
let is_dir: bool = matches!(sp.kind, FileKind::Dir);
let is_broken_sym: bool = wcfg.opts.follow && matches!(sp.kind, FileKind::Symlink);
let keep: bool = keep_dir_entry(wcfg.opts, wcfg.excludes, sroot.ig, &dig, &glob_parent, empty_rel, &names[off as usize..(off + len) as usize], sp, &mut ig_scratch, &mut glob_scratch);
if !keep {
continue;
}
if is_broken_sym {
if let Some(msg) = broken_symlink_err_msg(wcfg.opts, sroot.dir, &root.shown_prefix, b"", names, off, len, had_error) {
rt::sys::stdio::eprintln(&msg);
}
continue;
}
if is_dir {
if descend && !one_fs_crosses(wcfg.opts, sroot.dir, names, off, len) {
subs.push(sp);
}
} else {
kept_files.push(sp);
}
}
let seed_dig: u64 = if !subs.is_empty() {
heme_walk::publish_dig(dig_mx, sroot.dig.clone_state(), subs.len() as u64)
} else {
0
};
for &sp in subs.iter() {
let off: u64 = sp.off as u64;
let len: u64 = sp.len as u64;
let root_sig: u64 = match &wcfg.opts.fragments {
Some(c) => c.dir_filter_sig,
None => 0,
};
seeds.push(UnsortedWork::Dir(make_child_dir_job(sroot.id, 0, sroot.cstr, flen as u32, &names[off as usize..(off + len) as usize], seed_dig, true, root_sig, clone_dev_inos(&root_anc))));
}
if !kept_files.is_empty() {
let batch_files: u64 = walk_batch_files(wcfg.opts, PAR_BATCH_FILES);
if subs.is_empty() && workers > 1 && kept_files.len() > 1 && (kept_files.len() as u64) <= batch_files && flat_dir_wants_par(sroot.dir, names, &kept_files, wcfg.opts) {
let ordered: Vec<heme_walk::RawDirItem> = sort_spans_desc_by_size(sroot.dir, names, &kept_files, wcfg.opts);
let mut ki: u64 = ordered.len() as u64;
// Push ascending so run_unsorted_pool's LIFO pop enqueues largest files first.
while ki > 0 {
ki -= 1;
split_unsorted_batches(sroot.id, sroot.cstr, flen as u32, true, names, &(&ordered)[ki as usize..(ki + 1) as usize], 0, 1, seeds);
}
} else {
split_unsorted_batches(sroot.id, sroot.cstr, flen as u32, true, names, &kept_files, 0, batch_files, seeds);
}
}
}

pub(crate) fn run_unsorted_pool(dig_mx: &Mutex<heme_walk::DigBank>, roots: &[UnsortedRoot], seeds: &mut Vec<UnsortedWork>, init_had_error: bool, wcfg: UnsortedWalk<'_>, pc: UnsortedPoolCfg, totals: &mut Totals, sink: &mut Bytes, ctx: &mut Ctx) -> Result<ParDirOutcome, Errno> {
if seeds.is_empty() {
return Ok(ParDirOutcome { matched: false, had_error: init_had_error, peak_buffered_bytes: 0 });
}
let has_dir_seed: bool = 'find_22: { for s in seeds.iter() {
if matches!(s, UnsortedWork::Dir(_)) {
break 'find_22 true;
}
}
false
 };
let eff_w: u64 = if pc.workers <= 1 {
1
} else if !has_dir_seed && (seeds.len() as u64) < pc.workers {
seeds.len() as u64
} else {
pc.workers
};
let work_ch: Channel<UnsortedWork> = rt::Channel::<UnsortedWork>::unbounded();
let seed_n: u64 = seeds.len() as u64;
while !seeds.is_empty() {
let it: UnsortedWork = match seeds.pop().ok_or(NotFound {}) { Ok(v) => v, Err(NotFound {  }) => break, };
let _ = work_ch.send(it);
}
let live: Atomic<u64> = rt::Atomic::<u64>::new(seed_n);
let idle: Atomic<u32> = rt::Atomic::<u32>::new(0);
let stop: Atomic<u32> = rt::Atomic::<u32>::new(0);
let out_mx: Mutex<UnsortedOut> = rt::Mutex::new(UnsortedOut { captured: Bytes::new(), printed_any: ctx.printed_any, epipe: false, write_errno: 0 });
let cap: u64 = if pc.flush_cap < OUT_CHUNK {
pc.flush_cap
} else {
OUT_CHUNK
};
let wpc: UnsortedPoolCfg = UnsortedPoolCfg { workers: eff_w, flush_cap: cap, color: pc.color, sink_mode: pc.sink_mode };
let pool: UnsortedPool = UnsortedPool { ch: work_ch, live, idle, stop, out: out_mx };
let w_outs: Vec<UnsortedWorkerRes> = rt::tasks::run_workers::<UnsortedWorkerRes>(eff_w, |_wi| run_unsorted_worker(dig_mx, roots, wcfg, wpc, &pool));
let UnsortedPool { ch: work_ch, live, idle, stop, out: out_mx } = pool;
let mut rest: Vec<UnsortedWork> = rt::Channel::<UnsortedWork>::into_vec(work_ch);
while !rest.is_empty() {
let it: UnsortedWork = match rest.pop().ok_or(NotFound {}) { Ok(v) => v, Err(NotFound {  }) => break, };
heme_walk::release_dig(dig_mx, unsorted_work_dig(it));
}
let _ = rt::Atomic::<u64>::into_inner(live);
let _ = rt::Atomic::<u32>::into_inner(idle);
let _ = rt::Atomic::<u32>::into_inner(stop);
let uo: UnsortedOut = rt::Mutex::<UnsortedOut>::into_inner(out_mx);
if uo.write_errno != 0 {
return Err(Errno { code: uo.write_errno });
}
if uo.epipe {
return Err(Errno { code: libc::EPIPE });
}
if matches!(pc.sink_mode, SinkMode::Buffer) && !uo.captured.is_empty() {
rt::push_bytes(sink, &uo.captured);
}
ctx.printed_any = uo.printed_any;
let mut matched: bool = false;
let mut had_error: bool = init_had_error;
if let Some(c) = &wcfg.opts.fragments {
let dirty = 'find_26: { for r in w_outs.iter() {
if r.log.dirty {
break 'find_26 true;
}
}
false
 };
if dirty {
let mut log = FragmentLog { dirty: true, rows: Bytes::new(), dir_rows: Bytes::new() };
for r in w_outs.iter() {
rt::push_bytes(&mut log.rows, &r.log.rows);
rt::push_bytes(&mut log.dir_rows, &r.log.dir_rows);
}
save_fragments(c, wcfg.frag_bytes, &log);
}
}
for r in w_outs.iter() {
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

pub fn par_walk_unsorted_listed(dig_mx: &Mutex<heme_walk::DigBank>, lr: UnsortedListedRoot<'_>, wcfg: UnsortedWalk<'_>, pc: UnsortedPoolCfg, totals: &mut Totals, sink: &mut Bytes, ctx: &mut Ctx) -> Result<ParDirOutcome, Errno> {
let UnsortedListedRoot { dir, cstr, shown_prefix, ig, dig, errors, names, spans } = lr;
let mut had_error: bool = false;
for bad in errors.iter() {
had_error = true;
if !wcfg.opts.no_messages {
rt::sys::stdio::eprintln(&fmt_walk_err(bad));
}
}
let glob_prefix: Bytes = glob_prefix_bytes_for(&shown_prefix);
let fast_no_ig: bool = can_use_fast_no_ig(wcfg.opts, &ig, wcfg.excludes);
let mut seeds: Vec<UnsortedWork> = Vec::new();
let root: UnsortedRoot = UnsortedRoot { shown_prefix, glob_prefix, root_ig: ig, fast_no_ig };
seed_listed_root(dig_mx, UnsortedSeedRoot { id: 0, dir, cstr, dig: &dig, ig: &root.root_ig }, &root, &names, spans, wcfg, pc.workers, &mut seeds, &mut had_error);
let roots: Vec<UnsortedRoot> = vec![root];
run_unsorted_pool(dig_mx, &roots, &mut seeds, had_error, wcfg, pc, totals, sink, ctx)
}

pub fn par_walk_unsorted(dig_mx: &Mutex<heme_walk::DigBank>, root_path: &[u8], wr: UnsortedWalkRoot<'_>, wcfg: UnsortedWalk<'_>, pc: UnsortedPoolCfg, totals: &mut Totals, sink: &mut Bytes, ctx: &mut Ctx) -> Result<ParDirOutcome, Errno> {
let UnsortedWalkRoot { shown_prefix, ig, in_repo, errors } = wr;
let mut had_error: bool = false;
for bad in errors.iter() {
had_error = true;
if !wcfg.opts.no_messages {
rt::sys::stdio::eprintln(&fmt_walk_err(bad));
}
}
let glob_prefix: Bytes = glob_prefix_bytes_for(&shown_prefix);
let fast_no_ig: bool = can_use_fast_no_ig(wcfg.opts, &ig, wcfg.excludes);
let root_cstr: Bytes = make_cstr_bytes(root_path);
let flen: u64 = root_path.len() as u64;
let root_dig_id: u64 = heme_walk::publish_dig(dig_mx, heme_walk::DirIgnore::root(in_repo), 1);
let root_anc: Vec<FileId> = if wcfg.opts.follow {
follow_ancestor_ids(root_path)
} else {
Vec::new()
};
let root_sig: u64 = match &wcfg.opts.fragments {
Some(c) => c.dir_filter_sig,
None => 0,
};
let mut seeds: Vec<UnsortedWork> = vec![UnsortedWork::Dir(UnsortedDirJob { root_id: 0, depth: 0, rel_off: flen as u32, follow_self: true, snap_ok: true, dig_sig: root_sig, path_cstr: root_cstr, dig_id: root_dig_id, ancestors: root_anc })];
let roots: Vec<UnsortedRoot> = vec![UnsortedRoot { shown_prefix, glob_prefix, root_ig: ig, fast_no_ig }];
run_unsorted_pool(dig_mx, &roots, &mut seeds, had_error, wcfg, pc, totals, sink, ctx)
}

/// Runs multiple directory roots (e.g. `bgrep --sort none PAT compiler/ std/ pkg/ apps/`) in ONE
/// unified parallel work-stealing pool instead of serializing a fork/join barrier per root.
pub fn par_search_dirs_unsorted(root_paths: &[Bytes], prefix_mode: RootPrefix, opts: &Options, engine: &Engine, color: bool, workers: u64, sink_mode: SinkMode, totals: &mut Totals, sink: &mut Bytes, ctx: &mut Ctx) -> Result<ParDirOutcome, Errno> {
if let Some(md) = opts.max_depth && md == 0 {
return Ok(ParDirOutcome { matched: false, had_error: false, peak_buffered_bytes: 0 });
}
let plan: heme_walk::FdPlan = heme_walk::compute_fd_plan(if workers <= 1 {
1
} else {
workers
});
if !matches!(sink_mode, SinkMode::Buffer) && !sink.is_empty() {
flush(sink)?;
}
let dig_mx: Mutex<heme_walk::DigBank> = rt::Mutex::new(heme_walk::DigBank::new());
let mut r_list: Vec<Str> = Vec::with_capacity(root_paths.len());
for rp in root_paths.iter() {
r_list.push(path_lossy(rp));
}
let wo: heme_walk::Options = walk_opts(&r_list, opts, gitignore_policy(opts));
let excludes = &wo.excludes[..];
let walk_cfg = UnsortedWalk { excludes, frag_bytes: b"", opts, engine };
let pc: UnsortedPoolCfg = UnsortedPoolCfg { workers: plan.workers, flush_cap: OUT_CHUNK, color, sink_mode };
let lcfg: ListCfg = ListCfg { has_excludes: !excludes.is_empty(), sort_entries: false };
let mut roots: Vec<UnsortedRoot> = Vec::with_capacity(root_paths.len());
let mut seeds: Vec<UnsortedWork> = Vec::new();
let mut had_error: bool = false;
let mut dent_buf: Bytes = Bytes::new();
let mut names: Bytes = Bytes::new();
let mut spans: Vec<heme_walk::RawDirItem> = Vec::new();
let cwd: Str = current_cwd().unwrap_or_default();
for ri in 0..root_paths.len() as u64 {
let root_path: Bytes = rt::clone_vec(&root_paths[ri as usize]);
let shown_prefix: Bytes = make_shown_prefix_bytes(&root_path, prefix_mode, rt::path::host_flavor());
let glob_prefix: Bytes = glob_prefix_bytes_with_cwd(&shown_prefix, &cwd.as_bytes().to_vec(), rt::path::host_flavor());
let root_cstr: Bytes = make_cstr_bytes(&root_path);
let rdir_res: Result<DirFd, i32> = match 'try_34: {
Ok(Ok(match open_dir_cstr(&root_cstr, true) { Ok(v) => v, Err(e) => break 'try_34 Err(e) }))
} { Ok(v) => v, Err(Errno { code }) => Err(code), };
let root_dir: DirFd = match rdir_res {
Err(code) => {
had_error = true;
if !opts.no_messages {
rt::sys::stdio::eprintln(&fmt_errno_msg(&root_path, code));
}
continue;
},
Ok(d) => d,
};
let mut root_dir_scope = Scoped::new(root_dir, rt::DirFd::close_quiet);
let root_dir = &mut *root_dir_scope;
let rdots_res: Result<heme_walk::DirMeta, i32> = match 'try_35: {
Ok(Ok(match bgrep_list_dir_raw(root_dir, opts, lcfg, &mut dent_buf, &mut names, &mut spans) { Ok(v) => v, Err(e) => break 'try_35 Err(e) }))
} { Ok(v) => v, Err(Errno { code }) => Err(code), };
let dots: heme_walk::DirMeta = match rdots_res {
Err(code) => {
had_error = true;
if !opts.no_messages {
rt::sys::stdio::eprintln(&fmt_errno_msg(&root_path, code));
}
continue;
},
Ok(d) => d,
};
let mut root_errors: Vec<Str> = Vec::new();
let mut root_ig: heme_walk::RootIgnore = build_root_ignore_scoped(&root_path, root_dir, dots, &wo.global_ignore, opts, &mut root_errors);
load_custom_ignore_files(&mut root_ig, opts, &glob_prefix_with_cwd(&path_lossy(&shown_prefix), &cwd, rt::path::host_flavor()));
let in_repo: bool = ignore_in_repo(opts, root_ig.in_repo);
let mut dig_errors: Vec<Str> = Vec::new();
let root_dig: heme_walk::DirIgnore = root_dir_ignore(root_dir, &root_path, dots, opts, in_repo, &mut dig_errors);
for de in dig_errors.iter() {
root_errors.push(rt::owned(&de));
}
resolve_walk_errors(&mut root_errors);
for bad in root_errors.iter() {
had_error = true;
if !opts.no_messages {
rt::sys::stdio::eprintln(&fmt_walk_err(bad));
}
}
let fast_no_ig: bool = can_use_fast_no_ig(opts, &root_ig, excludes);
let rid: u32 = roots.len() as u64 as u32;
let rroot: UnsortedRoot = UnsortedRoot { shown_prefix, glob_prefix, root_ig, fast_no_ig };
seed_listed_root(&dig_mx, UnsortedSeedRoot { id: rid, dir: root_dir, cstr: &root_cstr, dig: &root_dig, ig: &rroot.root_ig }, &rroot, &names, &spans, walk_cfg, pc.workers, &mut seeds, &mut had_error);
roots.push(rroot);
}
let res_u: Result<ParDirOutcome, Errno> = match 'try_38: {
Ok(Ok(match run_unsorted_pool(&dig_mx, &roots, &mut seeds, had_error, walk_cfg, pc, totals, sink, ctx) { Ok(v) => v, Err(e) => break 'try_38 Err(e) }))
} { Ok(v) => v, Err(Errno { code }) => Err(Errno { code }), };
let _bank: heme_walk::DigBank = rt::Mutex::<heme_walk::DigBank>::into_inner(dig_mx);
match res_u {
Ok(o) => Ok(o),
Err(Errno { code }) => Err(Errno { code }),
}
}
