//! `apps/bdu/scan/walk.blood`.
use crate::*;

/// Bytes one farm read asks the kernel for. A directory listing larger than this arrives in
/// several chunks; each chunk is split at record boundaries across [[FARM_MAX_WORKERS]] stat
/// helpers, so the one syscall per entry is what parallelizes, not the read.
pub const FARM_BYTES: u64 = 262144;

pub const FARM_MAX_WORKERS: u64 = 8;

/// Smallest slice worth a helper: below this the fork costs more than the stats it saves.
pub const FARM_SLICE_BYTES: u64 = 32768;

#[derive(Clone, Copy, Debug)]
pub(crate) struct FarmEntry {
pub(crate) noff: u32,
pub(crate) raw_len: u32,
pub(crate) take_len: u32,
pub(crate) dtype: u8,
pub(crate) e: RawEntry,
}

/// What a stat helper needs to know: the directory's device and whether the sink prints mtimes.
#[derive(Clone, Copy, Debug)]
pub(crate) struct FarmCfg {
pub(crate) want_mtime: bool,
pub(crate) cur_dev: u64,
}

/// Record-start offsets that cut `buf[0..filled]` into at most `want` nearly equal ranges: a
/// boundary always lands on a record start, so no helper ever sees half a dirent. `false` when
/// the chunk does not decode (the caller then reads it serially, which reports the error once).
pub(crate) fn farm_slices(buf: &Bytes, filled: u64, want: u64, bounds: &mut Vec<u64>) -> bool {
bounds.clear();
bounds.push(0);
if want <= 1 || filled == 0 {
bounds.push(filled);
return true;
}
let slice: u64 = if filled / want > FARM_SLICE_BYTES {
filled / want
} else {
FARM_SLICE_BYTES
};
let mut target: u64 = slice;
if filled > buf.len() as u64 {
return false;
}
let v = &buf[..filled as usize];
let mut at: u64 = 0;
while at < filled {
if filled - at < 19 {
return false;
}
let reclen: u64 = v[(at + 16) as usize] as u64 | ((v[(at + 17) as usize] as u64) << 8u64);
if reclen < 19 || reclen > filled - at {
return false;
}
let nxt: u64 = at + reclen;
at = nxt;
if nxt >= target && nxt < filled && (bounds.len() as u64) < want {
bounds.push(nxt);
target += slice;
}
}
if bounds[bounds.len() - 1] != filled {
bounds.push(filled);
}
true
}

/// Decodes the records of one already-filled chunk in `[from, to)` — `from` and `to` are record
/// starts — and stats each one through `dir`. Nothing is counted or emitted here: the reader
/// keeps one ordered sink stream for the whole directory.
#[derive(Debug)]
pub(crate) struct FarmReq {
pub(crate) seq: u64,
pub(crate) seg: Bytes,
}

#[derive(Debug)]
pub(crate) struct FarmDone {
pub(crate) seq: u64,
pub(crate) seg: Bytes,
pub(crate) entries: Option<Vec<FarmEntry>>,
}

/// Shared mutex-guarded cursor so every stat worker pulls its own segment instead of waiting on a
/// producer that might run the fork inline or sit queued under a tight thread budget.
#[derive(Debug)]
pub(crate) struct FarmPullState {
pub(crate) cur: DirCursor,
pub(crate) rbuf: Bytes,
pub(crate) bounds: Vec<u64>,
pub(crate) bidx: u64,
pub(crate) issue_seq: u64,
pub(crate) want: u64,
pub(crate) req_cap: u64,
pub(crate) done: bool,
pub(crate) err_code: i32,
}

pub(crate) fn farm_pull_next(state: &Mutex<FarmPullState>, dir: &DirFd) -> Option<FarmReq> {
rt::sure(state.with(|st: &mut FarmPullState| -> Result<_, std::convert::Infallible> {
while !st.done && st.bidx + 1 >= st.bounds.len() as u64 {
let more: Result<bool, i32> = match 'try_3: {
Ok(Ok(match { let chunk_cap = st.req_cap; st.cur.read_chunk(dir, &mut st.rbuf, chunk_cap) } { Ok(v) => v, Err(e) => break 'try_3 Err(e) }))
} { Ok(v) => v, Err(Errno { code }) => Err(code), };
match more {
Err(code) => {
st.err_code = code;
st.done = true;
break;
},
Ok(false) => {
st.done = true;
break;
},
Ok(true) => {
if !{ let filled = st.cur.chunk_bytes(); let want = st.want; farm_slices(&st.rbuf, filled, want, &mut st.bounds) } {
st.err_code = libc::EINVAL;
st.done = true;
break;
}
st.bidx = 0;
if st.req_cap < FARM_BYTES {
st.req_cap = FARM_BYTES;
}
},
}
}
if st.bidx + 1 < st.bounds.len() as u64 {
let seq: u64 = st.issue_seq;
st.issue_seq += 1;
let seg: Bytes = farm_slice_range(&st.rbuf, st.bounds[st.bidx as usize], st.bounds[(st.bidx + 1) as usize]);
st.bidx += 1;
Ok(Some(FarmReq { seq, seg }))
} else {
Ok(None)
}
}))
}

pub(crate) fn scan_chunk_range(dir: &DirFd, buf: &Bytes, filled: u64, from: u64, to: u64, cfg: FarmCfg, has_fx: bool, fx: &[FastExcl], out: &mut Vec<FarmEntry>) -> Option<()> {
if filled > buf.len() as u64 || to > filled {
return None;
}
let v = &buf[..filled as usize];
let mut stx: StatxBuf = rt::os::zero_statx();
let mask: u32 = if cfg.want_mtime {
rt::os::STATX_LITE_MTIME
} else {
rt::os::STATX_LITE
};
let bdir: BorrowedDirFd = dir.borrow_dir();
let mut at: u64 = from;
while at < to {
let de: LinuxDirent = match decode_linux_dirent(v, at) {
Some(d) => d,
None => return None,
};
at = de.next_at;
if is_dot_name(v, de.name_off, de.name_len) {
continue;
}
let dt: u8 = de.dtype;
let take_len: u64 = clamp_leaf_len(v, de.name_off, de.name_len);
if has_fx && dt != 0 && fast_excl_matches(fx, &v[de.name_off as usize..(de.name_off + take_len) as usize], dt == 4) {
out.push(FarmEntry { noff: de.name_off as u32, raw_len: de.name_len as u32, take_len: take_len as u32, dtype: dt, e: stub_raw_entry(dtype_to_kind(dt), ExcludeKind::Pattern, cfg.cur_dev, false, 0) });
continue;
}
let code: i32 = match 'try_5: {
match bdir.statx_in(buf, de.name_off, de.name_len, STATX_FLAGS, mask, &mut stx) { Ok(v) => v, Err(e) => break 'try_5 Err(e) };
Ok(0)
} { Ok(v) => v, Err(Errno { code }) => code, };
let we: RawEntry = if code != 0 {
stub_raw_entry(dtype_to_kind(dt), ExcludeKind::None, cfg.cur_dev, true, code)
} else {
let k: EntryKind = mode_to_kind(stx.mode);
let is_dir: bool = matches!(k, EntryKind::Dir);
if has_fx && dt == 0 && fast_excl_matches(fx, &v[de.name_off as usize..(de.name_off + take_len) as usize], is_dir) {
stub_raw_entry(k, ExcludeKind::Pattern, stx.dev(), false, 0)
} else {
RawEntry { name_off: 0, name_len: 0, kind: k, exclude: ExcludeKind::None, dsize: u64_blocks_to_disk_bytes(stx.blocks), asize: if is_dir {
0
} else {
stx.size
}, dev: stx_dev(stx), ino: stx.ino, nlink: if is_dir || stx.nlink == 0 {
1
} else {
stx.nlink
}, mtime: if cfg.want_mtime {
stx.mtime_sec
} else {
0
}, read_err: false, flags_extra: 0, child_ticket: 0, errno_code: 0 }
}
};
out.push(FarmEntry { noff: de.name_off as u32, raw_len: de.name_len as u32, take_len: take_len as u32, dtype: dt, e: we });
}
Some(())
}

pub(crate) fn farm_slice_range(buf: &Bytes, from: u64, to: u64) -> Bytes {
let mut seg: Bytes = Bytes::with_capacity((to - from) as usize);
rt::push_bytes(&mut seg, &buf[from as usize..to as usize]);
seg
}

pub(crate) fn farm_scan_req(dir: &DirFd, cfg: FarmCfg, has_fx: bool, fx: &[FastExcl], req: FarmReq) -> FarmDone {
let FarmReq { seq, seg } = req;
let slen: u64 = seg.len() as u64;
let mut v: Vec<FarmEntry> = Vec::with_capacity((slen / 28 + 8) as usize);
let ok: bool = matches!(scan_chunk_range(dir, &seg, slen, 0, slen, cfg, has_fx, fx, &mut v), Some(_));
FarmDone { seq, seg, entries: if ok {
Some(v)
} else {
None
} }
}

pub(crate) fn farm_pipe_worker(producer_tid: u64, raw_fd: i32, cfg: FarmCfg, has_fx: bool, fx: &[FastExcl], state: &Mutex<FarmPullState>, permits: &Channel<u8>, res_ch: &Channel<Option<FarmDone>>) {
// Inline fork fallback runs before `farm_pipe_run` starts draining; exit immediately so the
// producer runs the loop itself (never blocking on `permits` before draining `pending`).
if rt::perf::thread_id() == producer_tid {
return;
}
let d: DirFd = rt::DirFd::from_raw(raw_fd);
{
loop {
let got: bool = match 'try_8: {
let _ = match permits.recv() { Ok(v) => v, Err(e) => break 'try_8 Err(e) };
Ok(true)
} { Ok(v) => v, Err(ChannelClosed {  }) => false, };
if !got {
break;
}
match farm_pull_next(state, &d) {
None => {
permits.close();
let _ = res_ch.send(None);
break;
},
Some(req) => {
let _ = res_ch.send(Some(farm_scan_req(&d, cfg, has_fx, fx, req)));
},
}
}
}
let _ = rt::DirFd::into_raw(d);
}

pub(crate) fn farm_drain_ready<S: WalkSink>(opts: &ScanOpts, dir: &DirFd, job: &heme_walk::DirJob, root_dev: u64, cur_dev: u64, cfg: FarmCfg, has_fx: bool, fx: &[FastExcl], pending: &mut Vec<FarmDone>, next_seq: &mut u64, entry_ord: &mut u32, dir_reg_files: &mut u64, dir_bytes: &mut u64, ws: &mut WorkerScratch, sink: &mut S) -> u64 {
let fast_sink: bool = !opts.exclude_caches && !opts.exclude_kernfs;
let one_fs: bool = opts.one_file_system;
let mut drained: u64 = 0;
loop {
let mut found: u64 = pending.len() as u64;
for i in 0..pending.len() as u64 {
if pending[i as usize].seq == *next_seq {
found = i;
break;
}
}
if found == pending.len() as u64 {
break;
}
let item: FarmDone = match swap_remove_at(pending, found) { Ok(v) => v, Err(NotFound {  }) => break, };
let FarmDone { seg, entries, .. } = item;
let mine: Vec<FarmEntry> = match entries {
Some(v) => v,
None => {
let mut v: Vec<FarmEntry> = Vec::new();
let _ = scan_chunk_range(dir, &seg, seg.len() as u64, 0, seg.len() as u64, cfg, has_fx, fx, &mut v);
v
},
};
if fast_sink {
let sv = &seg[..];
for k in 0..mine.len() as u64 {
let fe: FarmEntry = mine[k as usize];
let cur_ord: u32 = *entry_ord;
*entry_ord += 1;
let noff: u64 = fe.noff as u64;
let leaf = &sv[noff as usize..(noff + fe.take_len as u64) as usize];
let we: RawEntry = fe.e;
if !matches!(we.exclude, ExcludeKind::None) || we.read_err {
let _ = sink.on_entry(job, cur_ord, leaf, true, we);
continue;
}
let is_dir: bool = matches!(we.kind, EntryKind::Dir);
if one_fs && we.dev != root_dev {
let _ = sink.on_entry(job, cur_ord, leaf, true, stub_raw_entry(we.kind, ExcludeKind::OtherFs, we.dev, false, 0));
continue;
}
if is_dir && we.ino != 0 && job.ancestor_has(we.dev, we.ino) {
let _ = sink.on_entry(job, cur_ord, leaf, true, stub_raw_entry(we.kind, ExcludeKind::Cycle, we.dev, false, 0));
continue;
}
if matches!(we.kind, EntryKind::File) {
*dir_reg_files += 1;
}
*dir_bytes = add_sat(*dir_bytes, we.dsize);
let sink_idx: u64 = sink.on_entry(job, cur_ord, leaf, true, we);
if is_dir {
let soff: u32 = ws.subdir_names.len() as u64 as u32;
rt::push_bytes(&mut ws.subdir_names, leaf);
ws.subdirs.push(DiscoveredSubdir { entry_ord: cur_ord, sink_idx, dev: we.dev, pre_own_dsize: we.dsize, need_own_stat: false, name_off: soff, name_len: fe.take_len as u16, follow_self: false, ino: we.ino });
}
}
} else {
ws.dent_buf = seg;
for k in 0..mine.len() as u64 {
let mut fe: FarmEntry = mine[k as usize];
let cur_ord: u32 = *entry_ord;
*entry_ord += 1;
let known_type: bool = fe.dtype != 0;
{ let rel_off = job.rel_off as u64; let full_len = job.full_len(); let noff = fe.noff as u64; let raw_len = fe.raw_len as u64; let take_len = fe.take_len as u64; let via_symlink = known_type && fe.dtype == 10; finish_scanned_entry::<S>(opts, dir, job, root_dev, cur_dev, false, rel_off, full_len, ChunkSlot::Primary, noff, raw_len, take_len, cur_ord, known_type, 0, via_symlink, &mut fe.e, dir_reg_files, dir_bytes, ws, sink) };
}
}
*next_seq += 1;
drained += 1;
}
drained
}

pub fn walk_dir_into<S: WalkSink>(opts: &ScanOpts, dir: &DirFd, job: &mut heme_walk::DirJob, root_dev: u64, own_meta: RawDirMeta, ws: &mut WorkerScratch, sink: &mut S) -> (u64, u64) {
ws.subdir_names.clear();
ws.subdirs.clear();
sink.begin_dir(job, own_meta);
let cur_dev: u64 = if own_meta.dev != 0 {
own_meta.dev
} else {
root_dev
};
// A directory whose identity is one of its own ancestors is a cycle. The job carries the whole
// root-to-parent chain, so the check is the same whether this worker walked those ancestors or
// stole the job from one that did; the parent detects a mount repeat from the entry's stat
// before the entry is counted, and this second check covers a volume that stated no inode.
if own_meta.ino != 0 && job.ancestor_has(cur_dev, own_meta.ino) {
sink.end_dir(job, 0, 0);
return (0, 0);
}
// This directory joins the chain before its entries are read, so the entry guard below sees the
// same root-to-here lineage the old worker-local stack held — and every child job cloned from
// this one carries it, which is what makes the guard work for a stolen job too.
if own_meta.ino != 0 {
heme_walk::DirJob::push_ancestor(job, cur_dev, own_meta.ino);
}
if opts.deref && !opts.count_links && job.ticket == 0 && own_meta.ino != 0 {
let _ = ws.deref_seen.take(cur_dev, own_meta.ino);
}
let want_mtime: bool = sink.want_mtime();
// A bulk record must carry the mtime when the sink prints one: the TUI, the tree and
// `--export` all read it straight from the record, so an `Identity` request would leave every
// entry at epoch zero.
let bulk_want: heme_walk::BulkWant = if want_mtime {
heme_walk::BulkWant::Metadata
} else {
heme_walk::BulkWant::Identity
};
let mut entry_ord: u32 = 0;
let mut dir_reg_files: u64 = 0;
let mut dir_bytes: u64 = 0;
let walk_res: Result<(), i32> = match 'try_13: {
let mut use_cursor: bool = !cfg!(target_os = "macos") || opts.force_dt_unknown || opts.deref;
if cfg!(target_os = "macos") && !use_cursor {
match match heme_walk::bulk_try_first_chunk(dir, bulk_want, &mut ws.dent_buf, DENT_BUF_BYTES) { Ok(v) => v, Err(e) => break 'try_13 Err(e) } {
heme_walk::BulkFirst::Unsupported => {
use_cursor = true;
},
heme_walk::BulkFirst::Count(c0) => if c0 > 0 {
match process_darwin_bulk_chunk::<S>(opts, dir, job, root_dev, cur_dev, want_mtime, ChunkSlot::Primary, c0, &mut entry_ord, &mut dir_reg_files, &mut dir_bytes, ws, sink) { Ok(v) => v, Err(e) => break 'try_13 Err(e) };
loop {
let cn: i32 = match heme_walk::bulk_read_dir_chunk(dir, bulk_want, &mut ws.dent_buf, DENT_BUF_BYTES) { Ok(v) => v, Err(e) => break 'try_13 Err(e) };
if cn <= 0 {
break;
}
match process_darwin_bulk_chunk::<S>(opts, dir, job, root_dev, cur_dev, want_mtime, ChunkSlot::Primary, cn, &mut entry_ord, &mut dir_reg_files, &mut dir_bytes, ws, sink) { Ok(v) => v, Err(e) => break 'try_13 Err(e) };
}
},
}
}
if use_cursor {
let mut cur: DirCursor = rt::DirCursor::new();
let has_excludes: bool = !opts.excludes.is_empty();
let use_fx: bool = has_excludes && ensure_fast_excl(opts, ws);
let farm: u64 = if cfg!(target_os = "linux") && !opts.deref && !opts.force_dt_unknown && (!has_excludes || use_fx) && opts.stat_workers > 1 {
let tw: u64 = rt::tasks::width();
let cap_w: u64 = if FARM_MAX_WORKERS < tw {
FARM_MAX_WORKERS
} else {
tw
};
if cap_w <= 1 {
1
} else if opts.stat_workers > cap_w {
cap_w
} else {
opts.stat_workers
}
} else {
1
};
let mut bounds: Vec<u64> = Vec::new();
let mut req_cap: u64 = if farm > 1 {
FARM_BYTES
} else {
DENT_BUF_BYTES
};
while match cur.read_chunk(dir, &mut ws.dent_buf, req_cap) { Ok(v) => v, Err(e) => break 'try_13 Err(e) } {
let filled: u64 = cur.chunk_bytes();
if farm > 1 && farm_slices(&ws.dent_buf, filled, farm, &mut bounds) && bounds.len() > 2 {
match farm_pipe_dir::<S>(opts, use_fx, dir, job, root_dev, cur_dev, want_mtime, farm, &mut cur, &mut bounds, &mut entry_ord, &mut dir_reg_files, &mut dir_bytes, ws, sink) { Ok(v) => v, Err(e) => break 'try_13 Err(e) };
break;
}
match process_dirent_chunk::<S>(opts, dir, job, root_dev, cur_dev, want_mtime, ChunkSlot::Primary, &mut cur, &mut entry_ord, &mut dir_reg_files, &mut dir_bytes, ws, sink) { Ok(v) => v, Err(e) => break 'try_13 Err(e) };
if farm == 1 && cfg!(target_os = "linux") && filled + 1024 >= req_cap && req_cap < FARM_BYTES {
req_cap *= 2;
}
}
}
Ok(Ok(()))
} { Ok(v) => v, Err(Errno { code }) => Err(code), };
if let Err(code) = walk_res {
sink.on_dirent_err(job, code);
}
(dir_reg_files, dir_bytes)
}

/// Drains completed segments in strict `seq` order while pulling and statting segments itself
/// whenever `permits` has headroom. A permit is only returned once `farm_drain_ready` advances
/// `next_seq`, so `issue_seq - next_seq <= max_flight` and `pending.len() < max_flight` even when
/// a single segment stalls. Every worker permit emits exactly one item on unbounded `res_ch`
/// (`Some(done)` or `None` at EOF), and only actively executing threads take permits, so the
/// producer completes inline when every fork runs inline or stays queued behind a saturated pool.
pub(crate) fn farm_pipe_run<S: WalkSink>(opts: &ScanOpts, use_fx: bool, fx: &[FastExcl], dir: &DirFd, job: &heme_walk::DirJob, root_dev: u64, cur_dev: u64, cfg: FarmCfg, max_flight: u64, state: &Mutex<FarmPullState>, permits: &Channel<u8>, res_ch: &Channel<Option<FarmDone>>, entry_ord: &mut u32, dir_reg_files: &mut u64, dir_bytes: &mut u64, ws: &mut WorkerScratch, sink: &mut S) {
{
let mut pending: Vec<FarmDone> = Vec::with_capacity(max_flight as usize);
let mut next_seq: u64 = 0;
let mut eof: bool = false;
let mut have_total: bool = false;
let mut total_issued: u64 = 0;
loop {
loop {
match res_ch.try_recv() {
Ok(opt) => match opt {
Some(d) => pending.push(d),
None => {
eof = true;
permits.close();
},
},
Err(_) => break,
}
}
let drained: u64 = farm_drain_ready::<S>(opts, dir, job, root_dev, cur_dev, cfg, use_fx, fx, &mut pending, &mut next_seq, entry_ord, dir_reg_files, dir_bytes, ws, sink);
if !eof {
for _k in 0..drained {
let _ = permits.try_send(0);
}
}
if !eof && matches!(permits.try_recv(), Ok(_)) {
match farm_pull_next(state, dir) {
None => {
eof = true;
permits.close();
},
Some(req) => pending.push(farm_scan_req(dir, cfg, use_fx, fx, req)),
}
continue;
}
if !have_total {
let (is_done, issued): (bool, u64) = rt::sure(state.with(|st: &mut FarmPullState| -> Result<_, std::convert::Infallible> { Ok((st.done, st.issue_seq)) }));
if is_done {
eof = true;
total_issued = issued;
have_total = true;
permits.close();
}
}
if eof && next_seq >= total_issued {
break;
}
let got: Result<Option<FarmDone>, ()> = match 'try_20: {
Ok(Ok(match res_ch.recv() { Ok(v) => v, Err(e) => break 'try_20 Err(e) }))
} { Ok(v) => v, Err(ChannelClosed {  }) => Err(()), };
match got {
Ok(opt) => match opt {
Some(d) => pending.push(d),
None => {
eof = true;
permits.close();
},
},
// Nobody closes `res_ch`: the task was cancelled with segments still open.
Err(()) => {
rt::sure(state.with(|st: &mut FarmPullState| -> Result<_, std::convert::Infallible> { { if st.err_code == 0 {
st.err_code = libc::EINTR;
}; Ok(()) } }));
break;
},
}
}
}
permits.close();
}

pub(crate) fn farm_pipe_fork<S: WalkSink>(wi: u64, producer_tid: u64, opts: &ScanOpts, use_fx: bool, fx: &[FastExcl], raw_fd: i32, dir: &DirFd, job: &heme_walk::DirJob, root_dev: u64, cur_dev: u64, cfg: FarmCfg, max_flight: u64, state: &Mutex<FarmPullState>, permits: &Channel<u8>, res_ch: &Channel<Option<FarmDone>>, entry_ord: &mut u32, dir_reg_files: &mut u64, dir_bytes: &mut u64, ws: &mut WorkerScratch, sink: &mut S) {
if wi == 0 {
farm_pipe_run::<S>(opts, use_fx, fx, dir, job, root_dev, cur_dev, cfg, max_flight, state, permits, res_ch, entry_ord, dir_reg_files, dir_bytes, ws, sink);
return;
}
let wfx: Vec<FastExcl> = if use_fx {
clone_fast_excludes(fx)
} else {
Vec::new()
};
rt::tasks::scope(|scope_21__| {
let t: rt::tasks::Task<'_, Result<(), std::convert::Infallible>> = {
let wfx = &wfx;
scope_21__.fork(move || -> Result<_, std::convert::Infallible> { { farm_pipe_worker(producer_tid, raw_fd, cfg, use_fx, wfx, state, permits, res_ch); Ok(()) } })
};
{
farm_pipe_fork::<S>(wi - 1, producer_tid, opts, use_fx, fx, raw_fd, dir, job, root_dev, cur_dev, cfg, max_flight, state, permits, res_ch, entry_ord, dir_reg_files, dir_bytes, ws, sink);
let _ = t.join();
}
permits.close();
});
}

pub(crate) fn farm_pipe_dir<S: WalkSink>(opts: &ScanOpts, use_fx: bool, dir: &DirFd, job: &heme_walk::DirJob, root_dev: u64, cur_dev: u64, want_mtime: bool, farm: u64, cur: &mut DirCursor, bounds: &mut Vec<u64>, entry_ord: &mut u32, dir_reg_files: &mut u64, dir_bytes: &mut u64, ws: &mut WorkerScratch, sink: &mut S) -> Result<(), Errno> {
let f: u64 = if farm < 1 {
1
} else {
farm
};
let max_flight: u64 = f * 2;
let permits: Channel<u8> = rt::Channel::<u8>::new(max_flight);
for _k in 0..max_flight {
let _ = permits.send(0);
}
let res_ch: Channel<Option<FarmDone>> = rt::Channel::<Option<FarmDone>>::unbounded();
let rbuf: Bytes = std::mem::take(&mut ws.dent_buf);
ws.dent_buf = Bytes::new();
let b0: Vec<u64> = std::mem::take(bounds);
*bounds = Vec::new();
let state: Mutex<FarmPullState> = rt::Mutex::new(FarmPullState { cur: *cur, rbuf, bounds: b0, bidx: 0, issue_seq: 0, want: f, req_cap: FARM_BYTES, done: false, err_code: 0 });
let fx: Vec<FastExcl> = if use_fx {
clone_fast_excludes(&ws.fast_excl)
} else {
Vec::new()
};
let cfg: FarmCfg = FarmCfg { want_mtime, cur_dev };
farm_pipe_fork::<S>(f - 1, rt::perf::thread_id(), opts, use_fx, &fx, dir.raw_fd(), dir, job, root_dev, cur_dev, cfg, max_flight, &state, &permits, &res_ch, entry_ord, dir_reg_files, dir_bytes, ws, sink);
let _ = rt::Channel::<u8>::into_vec(permits);
let _ = rt::Channel::<Option<FarmDone>>::into_vec(res_ch);
let st: FarmPullState = rt::Mutex::<FarmPullState>::into_inner(state);
let FarmPullState { cur: end_cur, rbuf: end_buf, bounds: end_bounds, err_code, .. } = st;
*cur = end_cur;
*bounds = end_bounds;
ws.dent_buf = end_buf;
if err_code != 0 {
return Err(Errno { code: err_code });
};
Ok(())
}

/// Peels a single-seed root (and any single-child wrapper chain) inline on Worker 0 before
/// allocating `StealShared` or waking sibling worker threads. If `seeds` finishes empty (`0`
/// branching subdirectories), the entire tree scan completed in one thread with zero `Channel` or
/// `fork` overhead; otherwise `seeds` holds all `>= 2` branching child `DirJob`s ready to pre-seed
/// `StealShared.new` before any worker thread parks.
pub fn peel_root_chain_into<S: WalkSink, H: OpenHook>(opts: &ScanOpts, root_dev: u64, deadline_ns: u64, prog: &SlowProgress, hook: &H, seeds: &mut Vec<heme_walk::DirJob>, next_ticket: &mut u32, ws: &mut WorkerScratch, sink: &mut S) {
if seeds.len() != 1 {
return;
}
let first_job: heme_walk::DirJob = match seeds.pop().ok_or(NotFound {}) { Ok(v) => v, Err(NotFound {  }) => return, };
let pins: DirPinPool = rt::DirPinPool::new(0);
let want_mtime: bool = sink.want_mtime();
let mut slot_dirty: bool = false;
{
let mut cur: heme_walk::ActiveDirJob = heme_walk::ActiveDirJob { job: first_job, parent_dir: None };
loop {
if SlowProgress::is_cancelled(prog) || (deadline_ns != 0 && now_ns() >= deadline_ns) {
let heme_walk::ActiveDirJob { job, parent_dir } = cur;
if let Some(pd) = parent_dir {
rt::DirFd::close_quiet(pd);
}
seeds.push(job);
break;
}
let fl: u64 = cur.job.full_len();
if prog.cfg.enabled {
SlowProgress::set_active(prog, 0, &cur.job.path_cstr[..fl as usize], now_ns());
slot_dirty = true;
}
hook.before_open(&cur.job.path_cstr[..fl as usize]);
let (mut job, open_res) = open_active_job(opts, cur, root_dev, &pins, &mut ws.st);
ws.child_jobs.clear();
match open_res {
Err(own_err) => {
sink.on_open_err(&job, own_err);
break;
},
Ok(dir) => {
let own_meta: RawDirMeta = if job.need_own_stat {
match stat_open_dir(&dir, &mut ws.stx, want_mtime) { Ok(v) => v, Err(Errno { code }) => RawDirMeta { own_dsize: 0, own_asize: 0, dev: job.known_dev, mtime: 0, read_err: true, errno_code: code, flags_extra: 0, has_own: false, ino: 0 }, }
} else {
RawDirMeta { own_dsize: job.pre_own_dsize, own_asize: 0, dev: job.known_dev, mtime: 0, read_err: false, ino: job.known_ino, flags_extra: 0, has_own: false, errno_code: 0 }
};
let (dir_files, dir_bytes) = walk_dir_into::<S>(opts, &dir, &mut job, root_dev, own_meta, ws, sink);
let sub_count: u64 = ws.subdirs.len() as u64;
let mut first_tk: u32 = 0;
if sub_count > 0 {
let base_tk: u32 = *next_ticket;
*next_ticket += sub_count as u32;
first_tk = base_tk;
buf_reserve(&mut ws.child_jobs, sub_count);
for k in 0..sub_count {
let sd: DiscoveredSubdir = ws.subdirs[k as usize];
let tk: u32 = base_tk + k as u32;
sink.on_child_ticket(sd.sink_idx, tk);
let soff: u64 = sd.name_off as u64;
let mut cj: heme_walk::DirJob = heme_walk::DirJob::child(&job, tk, sd.entry_ord, &ws.subdir_names[soff as usize..(soff + sd.name_len as u64) as usize], sd.dev, sd.pre_own_dsize, sd.need_own_stat);
cj.follow_self = sd.follow_self;
cj.known_ino = sd.ino;
ws.child_jobs.push(cj);
}
}
sink.end_dir(&job, sub_count as u32, first_tk);
SlowProgress::add_dir(prog, dir_files, if job.need_own_stat {
add_sat(dir_bytes, own_meta.own_dsize)
} else {
dir_bytes
});
if sub_count == 0 {
rt::DirFd::close_quiet(dir);
break;
}
if sub_count == 1 {
let only: heme_walk::DirJob = match ws.child_jobs.pop().ok_or(NotFound {}) { Ok(v) => v, Err(NotFound {  }) => {
rt::DirFd::close_quiet(dir);
break;
}, };
{
cur = heme_walk::ActiveDirJob { job: only, parent_dir: Some(dir) };
continue;
};
}
rt::DirFd::close_quiet(dir);
while !ws.child_jobs.is_empty() {
let cj: heme_walk::DirJob = match ws.child_jobs.pop().ok_or(NotFound {}) { Ok(v) => v, Err(NotFound {  }) => break, };
seeds.push(cj);
}
break;
},
}
}
}
if slot_dirty {
SlowProgress::clear_active(prog, 0);
}
rt::DirPinPool::close(pins);
}

pub fn run_walk_worker_with_scratch<S: WalkSink, H: OpenHook>(worker_idx: u64, opts: &ScanOpts, root_dev: u64, pin_budget: u32, sh: &(Channel<heme_walk::DirJob>, Atomic<u64>, Atomic<u32>, Atomic<u32>, heme_walk::StealConfig), prog: &SlowProgress, hook: &H, sink_in: S, ws_in: WorkerScratch) -> (S, Vec<heme_walk::DirJob>) {
let mut sink: S = sink_in;
let mut w: heme_walk::StealWorker = heme_walk::StealWorker::new(pin_budget);
let mut ws: WorkerScratch = ws_in;
let want_mtime: bool = sink.want_mtime();
let mut slot_dirty: bool = false;
let final_active: Option<heme_walk::ActiveDirJob> = {
let mut cur_active: Option<heme_walk::ActiveDirJob> = None;
loop {
if SlowProgress::is_cancelled(prog) {
sh.0.close();
break cur_active;
}
let next_opt: Option<heme_walk::ActiveDirJob> = w.next_job(sh, cur_active, || if slot_dirty {
SlowProgress::clear_active(prog, worker_idx);
slot_dirty = false;
});
let active: heme_walk::ActiveDirJob = match next_opt {
Some(a) => a,
None => break None,
};
let fl: u64 = active.job.full_len();
if prog.cfg.enabled {
SlowProgress::set_active(prog, worker_idx, &active.job.path_cstr[..fl as usize], now_ns());
slot_dirty = true;
}
hook.before_open(&active.job.path_cstr[..fl as usize]);
let (mut job, open_res) = open_active_job(opts, active, root_dev, &w.pins, &mut ws.st);
ws.child_jobs.clear();
match open_res {
Err(own_err) => {
sink.on_open_err(&job, own_err);
if heme_walk::StealWorker::finish_failed_dir(sh) {
break None;
}
{
cur_active = None;
continue;
};
},
Ok(dir) => {
let own_meta: RawDirMeta = if job.need_own_stat {
match stat_open_dir(&dir, &mut ws.stx, want_mtime) { Ok(v) => v, Err(Errno { code }) => RawDirMeta { own_dsize: 0, own_asize: 0, dev: job.known_dev, mtime: 0, read_err: true, errno_code: code, flags_extra: 0, has_own: false, ino: 0 }, }
} else {
RawDirMeta { own_dsize: job.pre_own_dsize, own_asize: 0, dev: job.known_dev, mtime: 0, read_err: false, ino: job.known_ino, flags_extra: 0, has_own: false, errno_code: 0 }
};
let (dir_files, dir_bytes) = walk_dir_into::<S>(opts, &dir, &mut job, root_dev, own_meta, &mut ws, &mut sink);
let sub_count: u64 = ws.subdirs.len() as u64;
let mut first_tk: u32 = 0;
if sub_count > 0 {
let base_tk: u32 = heme_walk::StealShared::alloc_tickets(sh, sub_count as u32);
first_tk = base_tk;
buf_reserve(&mut ws.child_jobs, sub_count);
for k in 0..sub_count {
let sd: DiscoveredSubdir = ws.subdirs[k as usize];
let tk: u32 = base_tk + k as u32;
sink.on_child_ticket(sd.sink_idx, tk);
let soff: u64 = sd.name_off as u64;
let mut cj: heme_walk::DirJob = heme_walk::DirJob::child(&job, tk, sd.entry_ord, &ws.subdir_names[soff as usize..(soff + sd.name_len as u64) as usize], sd.dev, sd.pre_own_dsize, sd.need_own_stat);
cj.follow_self = sd.follow_self;
cj.known_ino = sd.ino;
ws.child_jobs.push(cj);
}
}
sink.end_dir(&job, sub_count as u32, first_tk);
SlowProgress::add_dir(prog, dir_files, if job.need_own_stat {
add_sat(dir_bytes, own_meta.own_dsize)
} else {
dir_bytes
});
let (stop_now, next_act) = w.dispatch_children(sh, job.depth, dir, &mut ws.child_jobs);
if stop_now {
break next_act;
}
{
cur_active = next_act;
continue;
};
},
}
}
};
if slot_dirty {
SlowProgress::clear_active(prog, worker_idx);
}
(sink, w.close(final_active))
}

pub fn run_walk_worker_with_hook<S: WalkSink, H: OpenHook>(worker_idx: u64, opts: &ScanOpts, root_dev: u64, pin_budget: u32, sh: &(Channel<heme_walk::DirJob>, Atomic<u64>, Atomic<u32>, Atomic<u32>, heme_walk::StealConfig), prog: &SlowProgress, hook: &H, sink_in: S) -> (S, Vec<heme_walk::DirJob>) {
run_walk_worker_with_scratch::<S, H>(worker_idx, opts, root_dev, pin_budget, sh, prog, hook, sink_in, WorkerScratch::new())
}

pub fn run_walk_worker<S: WalkSink>(worker_idx: u64, opts: &ScanOpts, root_dev: u64, pin_budget: u32, sh: &(Channel<heme_walk::DirJob>, Atomic<u64>, Atomic<u32>, Atomic<u32>, heme_walk::StealConfig), prog: &SlowProgress, sink_in: S) -> (S, Vec<heme_walk::DirJob>) {
run_walk_worker_with_hook::<S, NoOpenHook>(worker_idx, opts, root_dev, pin_budget, sh, prog, &NoOpenHook {  }, sink_in)
}
