//! Parallel flat-directory stat farm, `walk_dir_into`, root-chain peeling, and walk workers.
use crate::*;

/// Bytes one farm read asks the kernel for. A directory listing larger than this arrives in
/// several chunks; each chunk is split at record boundaries across `FARM_MAX_WORKERS` stat
/// helpers, so the one syscall per entry is what parallelizes, not the read.
pub const FARM_BYTES: usize = 262144;

pub const FARM_MAX_WORKERS: usize = 8;

/// Smallest slice worth a helper: below this the fork costs more than the stats it saves.
pub const FARM_SLICE_BYTES: usize = 32768;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FarmEntry {
    pub noff: u32,
    pub raw_len: u32,
    pub take_len: u32,
    pub dtype: u8,
    pub e: RawEntry,
}

/// What a stat helper needs to know: the directory's device and whether the sink prints mtimes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FarmCfg {
    pub want_mtime: bool,
    pub cur_dev: usize,
}

/// Record-start offsets that cut `buf[0..filled]` into at most `want` nearly equal ranges: a
/// boundary always lands on a record start, so no helper ever sees half a dirent. `false` when
/// the chunk does not decode (the caller then reads it serially, which reports the error once).
pub fn farm_slices(buf: &[u8], filled: usize, want: usize, bounds: &mut Vec<usize>) -> bool {
    bounds.clear();
    bounds.push(0);
    if want <= 1 || filled == 0 {
        bounds.push(filled);
        return true;
    }
    let slice: usize = if filled / want > FARM_SLICE_BYTES {
        filled / want
    } else {
        FARM_SLICE_BYTES
    };
    let mut target = slice;
    if filled > buf.len() {
        return false;
    }
    let v = &buf[0..filled];
    let mut at: usize = 0;
    while at < filled {
        if filled - at < 19 {
            return false;
        }
        let reclen = v[at + 16] as usize | ((v[at + 17] as usize) << 8);
        if reclen < 19 || reclen > filled - at {
            return false;
        }
        let nxt = at + reclen;
        at = nxt;
        if nxt >= target && nxt < filled && bounds.len() < want {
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
pub struct FarmReq {
    pub seq: usize,
    pub seg: Vec<u8>,
}

#[derive(Debug)]
pub struct FarmDone {
    pub seq: usize,
    pub seg: Vec<u8>,
    pub entries: Option<Vec<FarmEntry>>,
}

/// Shared mutex-guarded cursor so every stat worker pulls its own segment instead of waiting on a
/// producer that might run the fork inline or sit queued under a tight thread budget.
#[derive(Clone)]
pub struct FarmPullState {
    pub cur: os::DirCursor,
    pub rbuf: Vec<u8>,
    pub bounds: Vec<usize>,
    pub bidx: usize,
    pub issue_seq: usize,
    pub want: usize,
    pub req_cap: usize,
    pub done: bool,
    pub err_code: i32,
}

/// The next segment for whoever asks, reading another chunk when all of the last one are taken.
pub fn farm_pull_next(state: &sync::Mutex<FarmPullState>, dir: &os::DirFd) -> Option<FarmReq> {
    state.with(|st| {
        while !st.done && st.bidx + 1 >= st.bounds.len() {
            match st.cur.read_chunk(dir, &mut st.rbuf, st.req_cap) {
                Err(e) => {
                    st.err_code = e.0;
                    st.done = true;
                }
                Ok(false) => st.done = true,
                Ok(true) => {
                    if !farm_slices(&st.rbuf, st.cur.chunk_bytes(), st.want, &mut st.bounds) {
                        st.err_code = os::EINVAL;
                        st.done = true;
                        break;
                    }
                    st.bidx = 0;
                    st.req_cap = st.req_cap.max(FARM_BYTES);
                }
            }
        }
        if st.bidx + 1 >= st.bounds.len() {
            return None;
        }
        let seq = st.issue_seq;
        st.issue_seq += 1;
        let seg = st.rbuf[st.bounds[st.bidx]..st.bounds[st.bidx + 1]].to_vec();
        st.bidx += 1;
        Some(FarmReq { seq, seg })
    })
}

pub fn scan_chunk_range(
    dir: &os::DirFd,
    buf: &[u8],
    filled: usize,
    from: usize,
    to: usize,
    cfg: FarmCfg,
    has_fx: bool,
    fx: &[FastExcl],
    out: &mut Vec<FarmEntry>,
) -> Option<()> {
    if filled > buf.len() || to > filled {
        return None;
    }
    let v = &buf[0..filled];
    let mut stx = os::zero_statx();
    let mask: u32 = if cfg.want_mtime {
        os::STATX_LITE_MTIME
    } else {
        os::STATX_LITE
    };
    let bdir = dir.borrow_dir();
    let mut at = from;
    while at < to {
        let de = match decode_linux_dirent(v, at) {
            Some(d) => d,
            None => {
                return None;
            }
        };
        at = de.next_at;
        if is_dot_name(v, de.name_off, de.name_len) {
            continue;
        }
        let dt = de.dtype;
        let take_len = clamp_leaf_len(v, de.name_off, de.name_len);
        if has_fx
            && dt != 0
            && fast_excl_matches(fx, &v[de.name_off..(de.name_off + take_len)], dt == 4)
        {
            out.push(FarmEntry {
                noff: de.name_off as u32,
                raw_len: de.name_len as u32,
                take_len: take_len as u32,
                dtype: dt,
                e: stub_raw_entry(
                    dtype_to_kind(dt),
                    ExcludeKind::Pattern,
                    cfg.cur_dev,
                    false,
                    0,
                ),
            });
            continue;
        }
        let code = match bdir.statx_in(buf, de.name_off, de.name_len, STATX_FLAGS, mask, &mut stx) {
            Ok(()) => 0,
            Err(os::Errno { code }) => code,
        };
        let we = if code != 0 {
            stub_raw_entry(
                dtype_to_kind(dt),
                ExcludeKind::None,
                cfg.cur_dev,
                true,
                code,
            )
        } else {
            let k = mode_to_kind(stx.mode);
            let is_dir = matches!(k, EntryKind::Dir);
            if has_fx
                && dt == 0
                && fast_excl_matches(fx, &v[de.name_off..(de.name_off + take_len)], is_dir)
            {
                stub_raw_entry(k, ExcludeKind::Pattern, stx.dev(), false, 0)
            } else {
                RawEntry {
                    name_off: 0,
                    name_len: 0,
                    kind: k,
                    exclude: ExcludeKind::None,
                    dsize: u64_blocks_to_disk_bytes(stx.blocks),
                    asize: if is_dir { 0 } else { stx.size },
                    dev: stx_dev(stx),
                    ino: stx.ino,
                    nlink: if is_dir || stx.nlink == 0 {
                        1
                    } else {
                        stx.nlink
                    },
                    mtime: if cfg.want_mtime { stx.mtime_sec } else { 0 },
                    read_err: false,
                    flags_extra: 0,
                    child_ticket: 0,
                    errno_code: 0,
                }
            }
        };
        out.push(FarmEntry {
            noff: de.name_off as u32,
            raw_len: de.name_len as u32,
            take_len: take_len as u32,
            dtype: dt,
            e: we,
        });
    }
    Some(())
}

pub fn farm_scan_req(
    dir: &os::DirFd,
    cfg: FarmCfg,
    has_fx: bool,
    fx: &[FastExcl],
    req: FarmReq,
) -> FarmDone {
    let FarmReq { seq, seg } = req;
    let slen = seg.len();
    let mut v = Vec::with_capacity(slen / 28 + 8);
    let ok = scan_chunk_range(dir, &seg, slen, 0, slen, cfg, has_fx, fx, &mut v).is_some();
    FarmDone {
        seq,
        seg,
        entries: ok.then_some(v),
    }
}

/// What the helpers of one flat directory share with the thread that reads it.
pub struct FarmPipe {
    pub state: sync::Mutex<FarmPullState>,
    /// One per segment that may be in work or wait for its turn.
    pub permits: sync::Channel<()>,
    /// The finished segments, and `None` from a helper that found no more.
    pub results: sync::Channel<Option<FarmDone>>,
}

/// Closes the permits when it goes, so that no helper waits for a reader that has ended.
struct ClosePermits<'a>(&'a FarmPipe);
impl Drop for ClosePermits<'_> {
    fn drop(&mut self) {
        self.0.permits.close();
    }
}

pub fn farm_pipe_worker(
    dir: &os::DirFd,
    cfg: FarmCfg,
    has_fx: bool,
    fx: &[FastExcl],
    pipe: &FarmPipe,
) {
    while pipe.permits.recv().is_ok() {
        let Some(req) = farm_pull_next(&pipe.state, dir) else {
            pipe.permits.close();
            pipe.results.send(None);
            break;
        };
        pipe.results
            .send(Some(farm_scan_req(dir, cfg, has_fx, fx, req)));
    }
}

pub fn farm_drain_ready<S: WalkSink>(
    opts: &ScanOpts,
    dir: &os::DirFd,
    job: &heme_walk::DirJob,
    root_dev: usize,
    cur_dev: usize,
    cfg: FarmCfg,
    has_fx: bool,
    fx: &[FastExcl],
    pending: &mut Vec<FarmDone>,
    next_seq: &mut usize,
    entry_ord: &mut u32,
    dir_reg_files: &mut usize,
    dir_bytes: &mut usize,
    ws: &mut WorkerScratch,
    sink: &mut S,
) -> usize {
    let fast_sink = !opts.exclude_caches && !opts.exclude_kernfs;
    let one_fs = opts.one_file_system;
    let mut drained: usize = 0;
    loop {
        let mut found = pending.len();
        for i in 0..pending.len() {
            if pending[i].seq == *next_seq {
                found = i;
                break;
            }
        }
        if found == pending.len() {
            break;
        }
        let FarmDone { seg, entries, .. } = pending.swap_remove(found);
        let mine = entries.unwrap_or_else(|| {
            let mut v = vec![];
            scan_chunk_range(dir, &seg, seg.len(), 0, seg.len(), cfg, has_fx, fx, &mut v);
            v
        });
        if fast_sink {
            let sv = &seg[..];
            for k in 0..mine.len() {
                let fe = mine[k];
                let cur_ord = *entry_ord;
                *entry_ord += 1;
                let noff = fe.noff as usize;
                let leaf = &sv[noff..(noff + fe.take_len as usize)];
                let we = fe.e;
                if !matches!(we.exclude, ExcludeKind::None) || we.read_err {
                    let _ = sink.on_entry(job, cur_ord, leaf, true, we);
                    continue;
                }
                let is_dir = matches!(we.kind, EntryKind::Dir);
                if one_fs && we.dev != root_dev {
                    let _ = sink.on_entry(
                        job,
                        cur_ord,
                        leaf,
                        true,
                        stub_raw_entry(we.kind, ExcludeKind::OtherFs, we.dev, false, 0),
                    );
                    continue;
                }
                if is_dir && we.ino != 0 && job.ancestor_has(we.dev as u64, we.ino as u64) {
                    let _ = sink.on_entry(
                        job,
                        cur_ord,
                        leaf,
                        true,
                        stub_raw_entry(we.kind, ExcludeKind::Cycle, we.dev, false, 0),
                    );
                    continue;
                }
                if matches!(we.kind, EntryKind::File) {
                    *dir_reg_files += 1;
                }
                *dir_bytes = add_sat(*dir_bytes, we.dsize);
                let sink_idx = sink.on_entry(job, cur_ord, leaf, true, we);
                if is_dir {
                    let soff = ws.subdir_names.len() as u32;
                    ws.subdir_names.extend_from_slice(leaf);
                    ws.subdirs.push(DiscoveredSubdir {
                        entry_ord: cur_ord,
                        sink_idx,
                        dev: we.dev,
                        pre_own_dsize: we.dsize,
                        need_own_stat: false,
                        name_off: soff,
                        name_len: fe.take_len as u16,
                        follow_self: false,
                        ino: we.ino,
                    });
                }
            }
        } else {
            ws.dent_buf = seg;
            for k in 0..mine.len() {
                let mut fe = mine[k];
                let cur_ord = *entry_ord;
                *entry_ord += 1;
                let known_type = fe.dtype != 0;
                finish_scanned_entry(
                    opts,
                    dir,
                    job,
                    root_dev,
                    cur_dev,
                    false,
                    job.rel_off as usize,
                    job.full_len(),
                    fe.noff as usize,
                    fe.raw_len as usize,
                    fe.take_len as usize,
                    cur_ord,
                    known_type,
                    0,
                    known_type && fe.dtype == 10,
                    &mut fe.e,
                    dir_reg_files,
                    dir_bytes,
                    ws,
                    sink,
                );
            }
        }
        *next_seq += 1;
        drained += 1;
    }
    drained
}

pub fn walk_dir_into<S: WalkSink>(
    opts: &ScanOpts,
    dir: &os::DirFd,
    job: &mut heme_walk::DirJob,
    root_dev: usize,
    own_meta: RawDirMeta,
    ws: &mut WorkerScratch,
    sink: &mut S,
) -> (usize, usize) {
    ws.subdir_names.clear();
    ws.subdirs.clear();
    sink.begin_dir(job, own_meta);
    let cur_dev: usize = if own_meta.dev != 0 {
        own_meta.dev
    } else {
        root_dev
    };
    // A directory whose identity is one of its own ancestors is a cycle. The job carries the whole
    // root-to-parent chain, so the check is the same whether this worker walked those ancestors or
    // stole the job from one that did; the parent detects a mount repeat from the entry's stat
    // before the entry is counted, and this second check covers a volume that stated no inode.
    if own_meta.ino != 0 && job.ancestor_has(cur_dev as u64, own_meta.ino as u64) {
        sink.end_dir(job, 0, 0);
        return (0, 0);
    }
    // This directory joins the chain before its entries are read, so the entry guard below sees the
    // same root-to-here lineage the old worker-local stack held — and every child job cloned from
    // this one carries it, which is what makes the guard work for a stolen job too.
    if own_meta.ino != 0 {
        job.push_ancestor(cur_dev as u64, own_meta.ino as u64);
    }
    if opts.deref && !opts.count_links && job.ticket == 0 && own_meta.ino != 0 {
        let _ = ws.deref_seen.take(cur_dev, own_meta.ino);
    }
    let want_mtime = sink.want_mtime();
    let mut out = DirSums {
        entry_ord: 0,
        reg_files: 0,
        bytes: 0,
    };
    if let Err(e) = read_dir_into(
        opts, dir, job, root_dev, cur_dev, want_mtime, &mut out, ws, sink,
    ) {
        sink.on_dirent_err(job, e.code);
    }
    (out.reg_files, out.bytes)
}

/// What the entries of one directory add up to.
struct DirSums {
    entry_ord: u32,
    reg_files: usize,
    bytes: usize,
}

/// Reads the entries of `dir` with the cheapest call its volume has.
fn read_dir_into<S: WalkSink>(
    opts: &ScanOpts,
    dir: &os::DirFd,
    job: &heme_walk::DirJob,
    root_dev: usize,
    cur_dev: usize,
    want_mtime: bool,
    out: &mut DirSums,
    ws: &mut WorkerScratch,
    sink: &mut S,
) -> Result<(), os::Errno> {
    let DirSums {
        entry_ord,
        reg_files,
        bytes,
    } = out;
    if os::target_os() == 1 && !opts.force_dt_unknown && !opts.deref {
        // A bulk record must carry the mtime when the sink prints one: the TUI, the tree and
        // `--export` all read it straight from the record, so an `Identity` request would leave
        // every entry at epoch zero.
        let want = if want_mtime {
            heme_walk::BulkWant::Metadata
        } else {
            heme_walk::BulkWant::Identity
        };
        let first = heme_walk::bulk_try_first_chunk(dir, want, &mut ws.dent_buf, DENT_BUF_BYTES)?;
        if let heme_walk::BulkFirst::Count(mut count) = first {
            while count > 0 {
                process_darwin_bulk_chunk(
                    opts, dir, job, root_dev, cur_dev, want_mtime, count, entry_ord, reg_files,
                    bytes, ws, sink,
                )?;
                count =
                    heme_walk::bulk_read_dir_chunk(dir, want, &mut ws.dent_buf, DENT_BUF_BYTES)?;
            }
            return Ok(());
        }
    }
    let mut cur = os::DirCursor::new();
    let has_excludes = !opts.excludes.is_empty();
    let use_fx = has_excludes && ensure_fast_excl(opts, ws);
    let may_farm =
        os::target_os() == 0 && !opts.deref && !opts.force_dt_unknown && (!has_excludes || use_fx);
    let farm = if may_farm {
        let width = task_width().min(FARM_MAX_WORKERS);
        opts.stat_workers.min(width).max(1)
    } else {
        1
    };
    let mut bounds = vec![];
    let mut req_cap = if farm > 1 { FARM_BYTES } else { DENT_BUF_BYTES };
    while cur.read_chunk(dir, &mut ws.dent_buf, req_cap)? {
        let filled = cur.chunk_bytes();
        if farm > 1 && farm_slices(&ws.dent_buf, filled, farm, &mut bounds) && bounds.len() > 2 {
            return farm_pipe_dir(
                opts,
                use_fx,
                dir,
                job,
                root_dev,
                cur_dev,
                want_mtime,
                farm,
                &mut cur,
                &mut bounds,
                entry_ord,
                reg_files,
                bytes,
                ws,
                sink,
            );
        }
        process_dirent_chunk(
            opts, dir, job, root_dev, cur_dev, want_mtime, &mut cur, entry_ord, reg_files, bytes,
            ws, sink,
        )?;
        if farm == 1 && os::target_os() == 0 && filled + 1024 >= req_cap && req_cap < FARM_BYTES {
            req_cap *= 2;
        }
    }
    Ok(())
}

/// Hands the finished segments to the sink in the order of the directory, and takes segments itself
/// whenever a permit is free. A permit only comes back once its segment has had its turn, so no more
/// than the permits are ever held, even while a single segment stalls.
pub fn farm_pipe_run<S: WalkSink>(
    opts: &ScanOpts,
    use_fx: bool,
    fx: &[FastExcl],
    dir: &os::DirFd,
    job: &heme_walk::DirJob,
    root_dev: usize,
    cur_dev: usize,
    cfg: FarmCfg,
    max_flight: usize,
    pipe: &FarmPipe,
    entry_ord: &mut u32,
    dir_reg_files: &mut usize,
    dir_bytes: &mut usize,
    ws: &mut WorkerScratch,
    sink: &mut S,
) {
    let _closer = ClosePermits(pipe);
    let mut pending = Vec::with_capacity(max_flight);
    let mut next_seq = 0;
    let mut eof = false;
    let mut total_issued = None;
    loop {
        while let Ok(done) = pipe.results.try_recv() {
            match done {
                Some(done) => pending.push(done),
                None => eof = true,
            }
        }
        let drained = farm_drain_ready(
            opts,
            dir,
            job,
            root_dev,
            cur_dev,
            cfg,
            use_fx,
            fx,
            &mut pending,
            &mut next_seq,
            entry_ord,
            dir_reg_files,
            dir_bytes,
            ws,
            sink,
        );
        if !eof {
            for _ in 0..drained {
                pipe.permits.send(());
            }
            if pipe.permits.try_recv().is_ok() {
                match farm_pull_next(&pipe.state, dir) {
                    None => {
                        eof = true;
                        pipe.permits.close();
                    }
                    Some(req) => pending.push(farm_scan_req(dir, cfg, use_fx, fx, req)),
                }
                continue;
            }
        }
        if total_issued.is_none() {
            total_issued = pipe.state.with(|st| st.done.then_some(st.issue_seq));
            if total_issued.is_some() {
                eof = true;
                pipe.permits.close();
            }
        }
        if eof && next_seq >= total_issued.unwrap_or(0) {
            break;
        }
        match pipe.results.recv() {
            Ok(Some(done)) => pending.push(done),
            Ok(None) => {
                eof = true;
                pipe.permits.close();
            }
            // Nobody closes `results` while a segment is open.
            Err(sync::ChannelClosed) => break,
        }
    }
}

/// Reads the rest of a flat directory with `farm` threads that stat its entries, this one included.
/// The first chunk is in `ws.dent_buf`, cut at `bounds`.
pub fn farm_pipe_dir<S: WalkSink>(
    opts: &ScanOpts,
    use_fx: bool,
    dir: &os::DirFd,
    job: &heme_walk::DirJob,
    root_dev: usize,
    cur_dev: usize,
    want_mtime: bool,
    farm: usize,
    cur: &mut os::DirCursor,
    bounds: &mut Vec<usize>,
    entry_ord: &mut u32,
    dir_reg_files: &mut usize,
    dir_bytes: &mut usize,
    ws: &mut WorkerScratch,
    sink: &mut S,
) -> Result<(), os::Errno> {
    let f = farm.max(1);
    let max_flight = f * 2;
    let pipe = &FarmPipe {
        state: sync::Mutex::new(FarmPullState {
            cur: std::mem::take(cur),
            rbuf: std::mem::take(&mut ws.dent_buf),
            bounds: std::mem::take(bounds),
            bidx: 0,
            issue_seq: 0,
            want: f,
            req_cap: FARM_BYTES,
            done: false,
            err_code: 0,
        }),
        permits: sync::Channel::unbounded(),
        results: sync::Channel::unbounded(),
    };
    for _ in 0..max_flight {
        pipe.permits.send(());
    }
    let fx = &if use_fx {
        clone_fast_excludes(&ws.fast_excl)
    } else {
        vec![]
    }[..];
    let cfg = FarmCfg {
        want_mtime,
        cur_dev,
    };
    thread::scope(|scope| {
        let _closer = ClosePermits(pipe);
        for _ in 1..f {
            scope.spawn(|| farm_pipe_worker(dir, cfg, use_fx, fx, pipe));
        }
        farm_pipe_run(
            opts,
            use_fx,
            fx,
            dir,
            job,
            root_dev,
            cur_dev,
            cfg,
            max_flight,
            pipe,
            entry_ord,
            dir_reg_files,
            dir_bytes,
            ws,
            sink,
        );
    });
    pipe.state.with(|st| {
        *cur = std::mem::take(&mut st.cur);
        *bounds = std::mem::take(&mut st.bounds);
        ws.dent_buf = std::mem::take(&mut st.rbuf);
        match st.err_code {
            0 => Ok(()),
            code => Err(os::Errno { code }),
        }
    })
}

/// The metadata of a directory that was just opened, from its job unless that asks for a stat.
fn own_meta_of(
    job: &heme_walk::DirJob,
    dir: &os::DirFd,
    stx: &mut os::StatxBuf,
    want_mtime: bool,
) -> RawDirMeta {
    let none = RawDirMeta {
        own_dsize: 0,
        own_asize: 0,
        dev: job.known_dev as usize,
        mtime: 0,
        read_err: false,
        flags_extra: 0,
        has_own: false,
        errno_code: 0,
        ino: 0,
    };
    if !job.need_own_stat {
        return RawDirMeta {
            own_dsize: job.pre_own_dsize as usize,
            ino: job.known_ino as usize,
            ..none
        };
    }
    stat_open_dir(dir, stx, want_mtime).unwrap_or_else(|e| RawDirMeta {
        read_err: true,
        errno_code: e.code,
        ..none
    })
}

/// Walks the open directory `dir` and leaves the jobs of its subdirectories in `ws.child_jobs`.
/// `alloc_tickets` reserves a number of tickets and returns the first.
fn scan_open_dir<S: WalkSink>(
    opts: &ScanOpts,
    dir: &os::DirFd,
    job: &mut heme_walk::DirJob,
    root_dev: usize,
    prog: &SlowProgress,
    ws: &mut WorkerScratch,
    sink: &mut S,
    alloc_tickets: impl FnOnce(u32) -> u32,
) {
    let own_meta = own_meta_of(job, dir, &mut ws.stx, sink.want_mtime());
    let (dir_files, dir_bytes) = walk_dir_into(opts, dir, job, root_dev, own_meta, ws, sink);
    let sub_count = ws.subdirs.len() as u32;
    let mut first_tk = 0;
    if sub_count > 0 {
        first_tk = alloc_tickets(sub_count);
        ws.child_jobs.reserve(ws.subdirs.len());
        for (sd, tk) in ws.subdirs.iter().zip(first_tk..) {
            sink.on_child_ticket(sd.sink_idx, tk);
            let soff = sd.name_off as usize;
            let name = &ws.subdir_names[soff..soff + sd.name_len as usize];
            let (dev, dsize) = (sd.dev as u64, sd.pre_own_dsize as u64);
            let mut cj = job.child(tk, sd.entry_ord, name, dev, dsize, sd.need_own_stat);
            cj.follow_self = sd.follow_self;
            cj.known_ino = sd.ino as u64;
            ws.child_jobs.push(cj);
        }
    }
    sink.end_dir(job, sub_count, first_tk);
    let own = if job.need_own_stat {
        own_meta.own_dsize
    } else {
        0
    };
    prog.add_dir(dir_files, add_sat(dir_bytes, own));
}

/// Peels a single-seed root (and any single-child wrapper chain) inline on worker 0 before
/// `StealShared` exists or a sibling thread starts. If `seeds` finishes empty, the whole scan was
/// done on one thread; otherwise it holds the children of the first directory that branches.
pub fn peel_root_chain_into<S: WalkSink, H: OpenHook>(
    opts: &ScanOpts,
    root_dev: usize,
    deadline_ns: usize,
    prog: &SlowProgress,
    hook: &H,
    seeds: &mut Vec<heme_walk::DirJob>,
    next_ticket: &mut u32,
    ws: &mut WorkerScratch,
    sink: &mut S,
) {
    if seeds.len() != 1 {
        return;
    }
    let mut next = seeds.pop().map(heme_walk::ActiveDirJob::from);
    let mut pins = os::DirPinPool::new(0);
    while let Some(cur) = next.take() {
        if prog.is_cancelled() || (deadline_ns != 0 && now_ns() >= deadline_ns) {
            seeds.push(cur.job);
            break;
        }
        if prog.cfg.enabled {
            prog.set_active(0, cur.job.full_path(), now_ns());
        }
        hook.before_open(cur.job.full_path());
        let (mut job, opened) = open_active_job(opts, cur, root_dev, &mut pins, &mut ws.st);
        ws.child_jobs.clear();
        let dir = match opened {
            Err(own_err) => {
                sink.on_open_err(&job, own_err);
                break;
            }
            Ok(dir) => dir,
        };
        scan_open_dir(opts, &dir, &mut job, root_dev, prog, ws, sink, |count| {
            let base = *next_ticket;
            *next_ticket += count;
            base
        });
        if ws.child_jobs.len() == 1 {
            next = ws.child_jobs.pop().map(|only| heme_walk::ActiveDirJob {
                job: only,
                parent_dir: Some(dir),
            });
        } else {
            seeds.extend(ws.child_jobs.drain(..).rev());
        }
    }
    prog.clear_active(0);
}

/// Runs one worker of a walk to its end. Returns its sink and the jobs nobody did.
pub fn run_walk_worker_with_scratch<S: WalkSink, H: OpenHook>(
    worker_idx: usize,
    opts: &ScanOpts,
    root_dev: usize,
    pin_budget: u32,
    sh: &heme_walk::StealShared,
    prog: &SlowProgress,
    hook: &H,
    sink_in: S,
    ws_in: WorkerScratch,
) -> (S, Vec<heme_walk::DirJob>) {
    let mut sink = sink_in;
    let mut ws = ws_in;
    let mut w = heme_walk::StealWorker::new(pin_budget);
    let mut slot_dirty = false;
    let mut cur_active = None;
    loop {
        if prog.is_cancelled() {
            sh.close();
            break;
        }
        let next = w.next_job(sh, cur_active.take(), || {
            if slot_dirty {
                prog.clear_active(worker_idx);
                slot_dirty = false;
            }
        });
        let Some(active) = next else {
            break;
        };
        if prog.cfg.enabled {
            prog.set_active(worker_idx, active.job.full_path(), now_ns());
            slot_dirty = true;
        }
        hook.before_open(active.job.full_path());
        let (mut job, opened) = open_active_job(opts, active, root_dev, &mut w.pins, &mut ws.st);
        ws.child_jobs.clear();
        match opened {
            Err(own_err) => {
                sink.on_open_err(&job, own_err);
                if sh.finish_dir() {
                    break;
                }
            }
            Ok(dir) => {
                let alloc = |count| sh.alloc_tickets(count);
                scan_open_dir(
                    opts, &dir, &mut job, root_dev, prog, &mut ws, &mut sink, alloc,
                );
                cur_active = w.dispatch_children(sh, job.depth, dir, &mut ws.child_jobs);
            }
        }
    }
    if slot_dirty {
        prog.clear_active(worker_idx);
    }
    (sink, w.close(cur_active))
}

pub fn run_walk_worker_with_hook<S: WalkSink, H: OpenHook>(
    worker_idx: usize,
    opts: &ScanOpts,
    root_dev: usize,
    pin_budget: u32,
    sh: &heme_walk::StealShared,
    prog: &SlowProgress,
    hook: &H,
    sink_in: S,
) -> (S, Vec<heme_walk::DirJob>) {
    run_walk_worker_with_scratch(
        worker_idx,
        opts,
        root_dev,
        pin_budget,
        sh,
        prog,
        hook,
        sink_in,
        WorkerScratch::new(),
    )
}

pub fn run_walk_worker<S: WalkSink>(
    worker_idx: usize,
    opts: &ScanOpts,
    root_dev: usize,
    pin_budget: u32,
    sh: &heme_walk::StealShared,
    prog: &SlowProgress,
    sink_in: S,
) -> (S, Vec<heme_walk::DirJob>) {
    run_walk_worker_with_hook(
        worker_idx,
        opts,
        root_dev,
        pin_budget,
        sh,
        prog,
        &NoOpenHook {},
        sink_in,
    )
}
