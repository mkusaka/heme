//! Sorted parallel directory walk (`--sort=path`) with bounded DFS reorder frontier, inline leaf
//! batch search, `root_dir`-relative `openat` (`DirFd.open_path_bytes` fallback past `PATH_MAX`),
//! and unified `par_search_dir` / `par_search_dir_with_caps` entry points.
use crate::*;

/// Sorted walk: the bank rides on `WalkState`, so resolving is one more step of the walk lock.
/// The operations themselves are `walk.DigBank`'s (one implementation, shared with `bfd`).
pub fn take_dig(walk_mutex: &sync::Mutex<WalkState>, dig_id: usize) -> walker::DirIgnore {
    if dig_id == 0 {
        return walker::DirIgnore::root(false);
    }
    walk_mutex.with(|st: &mut WalkState| st.dig_bank.take(dig_id))
}

/// Stores `ig` owned by `init_refs` queued sorted jobs (bgrep's name for `walk.DigBank.publish`).
pub fn bank_publish(bank: &mut walker::DigBank, dig: walker::DirIgnore, init_refs: usize) -> usize {
    bank.publish(dig, init_refs)
}

/// Sorted walk cancel path: drop the queued job's reference without materializing a clone.
pub fn release_sorted_dig(walk_mutex: &sync::Mutex<WalkState>, dig_id: usize) {
    if dig_id == 0 {
        return;
    }
    walk_mutex.with(|st: &mut WalkState| {
        st.dig_bank.release(dig_id);
    });
}

/// Releases the ignore snapshot of every queued directory job before a stopped walk drops them.
pub fn release_heap_digs(st: &mut WalkState) {
    let n = st.work_heap.len();
    let mut i: usize = 0;
    while i < n {
        match st.work_heap.pop() {
            Some(it) => match it {
                WorkItem::Dir(dt) => {
                    st.dig_bank.release(dt.dig_id);
                }
                WorkItem::Files(_) => {}
            },
            None => {
                break;
            }
        }
        i += 1;
    }
}

/// Immutable per-run settings every worker of one sorted pool shares.
#[derive(Clone, Debug)]
pub struct SortedRun<'a> {
    pub shown_prefix: Vec<u8>,
    pub glob_prefix: Vec<u8>,
    pub opts: &'a Options,
    pub engine: &'a Engine,
}

/// The skip rules of one walk root: its exclude globs and inherited ignore state.
#[derive(Clone, Copy)]
pub struct SortedRules<'a> {
    pub excludes: &'a [walker::Glob],
    pub root_ig: &'a walker::RootIgnore,
}

/// Shared handles and sizing of one sorted worker pool.
#[derive()]
pub struct SortedPool {
    pub mutex: sync::Mutex<WalkState>,
    pub wake: sync::Channel<()>,
    pub captured: sync::Mutex<Vec<u8>>,
    pub cfg: WalkRunCfg,
}

/// One sorted worker's reusable buffers: its directory listing, match scratch and context ring.
#[derive(Clone, Debug)]
pub struct SortedWorker {
    pub log: FragmentLog,
    pub list: SortedListBufs,
    pub scratch: Vec<u8>,
    pub ctx: Ctx,
}

/// The raw listing scratch one worker fills before splitting a directory into work.
#[derive(Clone, Debug)]
pub struct SortedListBufs {
    pub dent: Vec<u8>,
    pub names: Vec<u8>,
    pub spans: Vec<walker::RawDirItem>,
}

/// Where a queued file batch's directory lives, for reopening it under the walk root.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SortedDirRef {
    pub rel: Vec<u8>,
    pub cstr: Vec<u8>,
    pub off: u32,
}

/// The directory handle and tree position whose listing partition_sorted_dir splits.
#[derive(Clone, Copy, Debug)]
pub struct SortedDir<'a> {
    pub dir: &'a os::DirFd,
    pub path_cstr: &'a [u8],
    pub rel_off: u32,
    pub depth: u32,
}

/// One file batch of a listed directory: its slot in the sorted plan plus the buffers it fills.
#[derive(Clone, Debug)]
pub struct SortedBatchJob {
    pub dir_id: u32,
    pub dfs_key: usize,
    pub step_idx: u32,
    pub batch_idx: u32,
    pub start_i: usize,
    pub total_n: usize,
    pub reserved: usize,
    pub names: Vec<u8>,
    pub spans: Vec<walker::RawDirItem>,
    pub out: Vec<u8>,
}

/// A walked file too large to search inline, plus the batch slot its chunked output belongs to.
#[derive(Debug)]
pub struct SortedHugeJob {
    pub fd: os::Fd,
    pub size: usize,
    pub dir_id: u32,
    pub batch_idx: u32,
}

/// Batch-wide output state a chunked huge file carries across its chunks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SortedStreamProg {
    pub first_seen: bool,
    pub starts_sep: bool,
}

pub fn partition_sorted_dir(
    sd: SortedDir<'_>,
    rel: &[u8],
    names: &[u8],
    spans: &[walker::RawDirItem],
    run: &SortedRun<'_>,
    rules: SortedRules<'_>,
    dig: &walker::DirIgnore,
    walk_errors: &mut Vec<String>,
) -> (Vec<PendingChildDir>, Vec<FileBatch>, u32) {
    let mut subdirs: Vec<PendingChildDir> = Vec::new();
    let mut batches: Vec<FileBatch> = Vec::new();
    let mut cur_names = Vec::new();
    let mut cur_spans: Vec<walker::RawDirItem> = Vec::new();
    let glob_parent = make_glob_parent_bytes(&run.glob_prefix[..], rel);
    let mut ig_scratch = walker::EntryScratch::new();
    let mut glob_scratch = walker::EntryScratch::new();
    let descend = can_descend_depth(run.opts, sd.depth as usize);
    // A directory with no subdirectories (the common leaf package dir) keeps its plain files in
    // one large sorted batch so the worker that listed it can search the whole directory inline
    // with the open DirFd and reusable path buffer, avoiding per-batch task dispatch, directory
    // reopen and duplicate shown-path allocation. Directories with children keep the small
    // frontier batch size; `-z` keeps archive-extension files in tiny batches.
    let has_dirs = 'scan: {
        for sp in spans {
            if matches!(sp.kind, sys::FileKind::Dir) {
                break 'scan true;
            }
        }
        false
    };
    let plain_batch_files: usize = if sd.depth > 0 && !has_dirs && !run.opts.search_zip {
        256
    } else if sd.depth == 0
        && !has_dirs
        && !run.opts.search_zip
        && flat_dir_wants_par(sd.dir, names, spans, run.opts)
    {
        1
    } else {
        SORT_BATCH_FILES
    };
    let mut cur_zip = false;
    let mut order_pos: u32 = 0;
    for sp in spans {
        let is_dir = matches!(sp.kind, sys::FileKind::Dir);
        let is_broken_sym = run.opts.follow && matches!(sp.kind, sys::FileKind::Symlink);
        let off = sp.off as usize;
        let len = sp.len as usize;
        let leaf = &names[off..off + len];
        let keep = keep_dir_entry(
            run.opts,
            rules.excludes,
            rules.root_ig,
            dig,
            &glob_parent[..],
            rel,
            leaf,
            *sp,
            &mut ig_scratch,
            &mut glob_scratch,
        );
        if !keep {
            continue;
        }
        if is_broken_sym {
            // A *kept* dangling link is diagnosed here too: `--files` never opens the file, so
            // leaving it in a `FileBatch` would print the broken target and exit 0 instead of
            // diagnosing it (`rg -L --files` reports it and exits 2). It never enters a batch, so
            // the file-open path cannot report it a second time.
            let eshown = format_shown_leaf(&run.shown_prefix[..], rel, leaf, true);
            walk_errors.push(fmt_errno_msg(
                &eshown[..],
                broken_symlink_errno(sd.dir, names, off, len),
            ));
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
                batches.push(FileBatch {
                    names: cur_names,
                    spans: cur_spans,
                    order_pos,
                });
                cur_names = Vec::new();
                cur_spans = Vec::new();
                cur_zip = false;
                order_pos += 1;
            }
            let lf = &names[off..off + len];
            let (crel, ccstr) = (
                join_rel_bytes(rel, lf),
                walker::join_path_cstr(sd.path_cstr, lf),
            );
            subdirs.push(PendingChildDir {
                rel: crel,
                path_cstr: ccstr,
                rel_off: sd.rel_off,
                order_pos,
            });
            order_pos += 1;
        } else {
            let is_zip = run.opts.search_zip && name_is_compressed(leaf);
            if !cur_spans.is_empty() && run.opts.search_zip && is_zip != cur_zip {
                batches.push(FileBatch {
                    names: cur_names,
                    spans: cur_spans,
                    order_pos,
                });
                cur_names = Vec::new();
                cur_spans = Vec::new();
                cur_zip = false;
                order_pos += 1;
            }
            let noff = cur_names.len() as u32;
            cur_names.extend_from_slice(&names[off..off + len]);
            cur_names.push(0);
            cur_spans.push(walker::RawDirItem {
                off: noff,
                len: sp.len,
                kind: sp.kind,
                ino: 0,
                meta: walker::BulkMeta::default(),
            });
            if cur_spans.len() == 1 {
                cur_zip = is_zip;
            }
            let batch_limit: usize = if run.opts.search_zip && cur_zip {
                PAR_ZIP_BATCH_FILES
            } else {
                plain_batch_files
            };
            if cur_spans.len() >= batch_limit {
                batches.push(FileBatch {
                    names: cur_names,
                    spans: cur_spans,
                    order_pos,
                });
                cur_names = Vec::new();
                cur_spans = Vec::new();
                cur_zip = false;
                order_pos += 1;
            }
        }
    }
    if !cur_spans.is_empty() {
        batches.push(FileBatch {
            names: cur_names,
            spans: cur_spans,
            order_pos,
        });
        order_pos += 1;
    }
    (subdirs, batches, order_pos)
}

pub fn flush_sorted_stream_out(
    run: &SortedRun<'_>,
    pool: &SortedPool,
    tok: tasks::CancelToken,
    cfg: WalkRunCfg,
    dir_id: u32,
    batch_idx: u32,
    has_match: bool,
    printed_before: bool,
    w: &mut SortedWorker,
    out: &mut Vec<u8>,
    prog: &mut SortedStreamProg,
) {
    if !prog.first_seen && !out.is_empty() {
        prog.first_seen = true;
        if !printed_before && (w.ctx.printed_any || has_match) {
            prog.starts_sep = true;
        }
    }
    if out.len() >= cfg.sub_batch_cap {
        let chunk_out = std::mem::take(out);
        *out = take_worker_out_buf(&pool.mutex, run.opts.quiet);
        let cb = BatchResult {
            out: chunk_out,
            errs: Vec::new(),
            totals: Totals::default(),
            matched: false,
            had_error: false,
            starts_with_sep: prog.starts_sep,
            set_printed_any: true,
        };
        prog.starts_sep = false;
        w.ctx.printed_any = true;
        post_batch_chunk(
            &pool.mutex,
            &pool.wake,
            &pool.captured,
            tok,
            run.opts,
            cfg,
            dir_id,
            batch_idx,
            cb,
            false,
            0,
            None,
        );
    }
}

pub fn stream_huge_preflight(
    shown: &[u8],
    opts: &Options,
    engine: &Engine,
    paint: &Paint,
    shape: Shape,
    st: &mut StreamState,
    from: usize,
    size: usize,
    read_step: usize,
    scratch: &mut Vec<u8>,
    out: &mut Vec<u8>,
    ctx: &mut Ctx,
    fd: &os::Fd,
    sink_mode: SinkMode,
) -> Result<Option<FileHit>, SearchError> {
    if opts.multiline {
        return Ok(Some(search_multiline_raw_carry(
            shown,
            opts,
            engine,
            scratch,
            out,
            ctx,
            paint,
            shape,
            fd,
            size,
            PathOrigin::Walked,
            sink_mode,
        )?));
    }
    if let Some(left) = st.remaining {
        let passthru_on = opts.passthru && (matches!(opts.mode, Mode::Lines) || opts.json);
        if left == 0 && st.stop_line == 0 && (!passthru_on || budget_spent(opts.limit)) {
            scratch.clear();
            return Ok(Some(finish_stream_ok(
                shown, opts, engine, *st, size, out, ctx, paint, shape, sink_mode,
            )?));
        }
    }
    if size == 0 && !scratch.is_empty() && !matches!(opts.encoding, Encoding::None) {
        let (tc0, bskip) = Transcoder::sniff(opts.encoding, &scratch[..]);
        if tc0.needs_decode() {
            let raw_init = std::mem::take(scratch);
            *scratch = Vec::new();
            return Ok(Some(stream_transcoded_raw_prefix(
                shown,
                opts,
                engine,
                *st,
                tc0,
                bskip,
                raw_init,
                out,
                ctx,
                paint,
                shape,
                fd,
                PathOrigin::Walked,
                sink_mode,
            )?));
        }
    }
    if !opts.text && !scratch.is_empty() {
        let init_nul = find_nul_range(&scratch[..], 0, scratch.len());
        if init_nul < scratch.len() {
            let nul_abs = st.base + init_nul;
            if treat_as_binary(opts, PathOrigin::Walked) && binary_scans_full(opts) {
                if st.binary_offset.is_none() {
                    st.binary_offset = Some(nul_abs);
                }
            } else if read_step > READ_BLOCK || scratch.len() > READ_BLOCK {
                return Ok(Some(finish_huge_nul(
                    shown,
                    opts,
                    engine,
                    PathOrigin::Walked,
                    nul_abs,
                    from,
                    st,
                    scratch,
                    out,
                    ctx,
                    paint,
                    shape,
                    fd,
                    size,
                    sink_mode,
                )?));
            } else {
                st.binary_offset = Some(nul_abs);
                let mut raw_tc = Transcoder::passthrough();
                return Ok(Some(finish_stream_binary(
                    shown,
                    opts,
                    engine,
                    PathOrigin::Walked,
                    nul_abs,
                    &mut raw_tc,
                    st,
                    scratch,
                    out,
                    ctx,
                    paint,
                    shape,
                    fd,
                    sink_mode,
                )?));
            }
        }
    }
    Ok(None)
}

pub fn read_stream_step(fd: &os::Fd, buf: &mut Vec<u8>, step: usize) -> Result<usize, os::Errno> {
    if step > READ_BLOCK {
        os::read_from_fd(buf, fd, step)
    } else {
        read_append(fd, buf, step, step)
    }
}

pub fn finish_stream_hit_nul(
    shown: &[u8],
    opts: &Options,
    engine: &Engine,
    nul_abs: usize,
    from: usize,
    size: usize,
    read_step: usize,
    st: &mut StreamState,
    scratch: &mut Vec<u8>,
    out: &mut Vec<u8>,
    ctx: &mut Ctx,
    paint: &Paint,
    shape: Shape,
    fd: &os::Fd,
    sink_mode: SinkMode,
) -> Result<FileHit, SearchError> {
    if read_step > READ_BLOCK {
        finish_huge_nul(
            shown,
            opts,
            engine,
            PathOrigin::Walked,
            nul_abs,
            from,
            st,
            scratch,
            out,
            ctx,
            paint,
            shape,
            fd,
            size,
            sink_mode,
        )
    } else {
        st.binary_offset = Some(nul_abs);
        let mut raw_tc = Transcoder::passthrough();
        finish_stream_binary(
            shown,
            opts,
            engine,
            PathOrigin::Walked,
            nul_abs,
            &mut raw_tc,
            st,
            scratch,
            out,
            ctx,
            paint,
            shape,
            fd,
            sink_mode,
        )
    }
}

pub fn stream_walked_huge_sorted(
    shown: &[u8],
    job: SortedHugeJob,
    run: &SortedRun<'_>,
    pool: &SortedPool,
    tok: tasks::CancelToken,
    w: &mut SortedWorker,
    out: &mut Vec<u8>,
    prog: &mut SortedStreamProg,
    printed_before: bool,
) -> Result<FileHit, SearchError> {
    let SortedHugeJob {
        fd,
        size,
        dir_id,
        batch_idx,
    } = job;
    let cfg = pool.cfg;

    if tok.is_cancelled() {
        return Ok(no_hit());
    }
    let shape = file_shape(run.opts);
    let paint = make_paint(shown, run.opts, cfg.color, shape);
    let mut st = StreamState {
        base: 0,
        line_no: 1,
        remaining: file_limit(run.opts),
        matched_lines: 0,
        matches: 0,
        started: false,
        stopped: None,
        stop_line: 0,
        done: false,
        binary_offset: None,
        bytes_printed: 0,
        start_ns: if run.opts.json || run.opts.stats {
            perf::now_ns()
        } else {
            0
        },
        last_match_end: 0,
        keep_summary_after: false,
    };
    let mut from: usize = 0;
    let read_step: usize = if size == 0 { READ_BLOCK } else { CHUNK };
    if w.scratch.capacity() < read_step {
        let more = read_step - w.scratch.len();
        reserve(&mut w.scratch, more);
    }
    let pre: Option<FileHit> = stream_huge_preflight(
        shown,
        run.opts,
        run.engine,
        &paint,
        shape,
        &mut st,
        from,
        size,
        read_step,
        &mut w.scratch,
        out,
        &mut w.ctx,
        &fd,
        SinkMode::Buffer,
    )?;
    if let Some(hit) = pre {
        return Ok(hit);
    }
    let mut hit_nul: Option<usize> = None;
    loop {
        if tok.is_cancelled() {
            return Ok(no_hit());
        }
        if let Some(left) = st.remaining {
            let passthru_on =
                run.opts.passthru && (matches!(run.opts.mode, Mode::Lines) || run.opts.json);
            if left == 0 && st.stop_line == 0 && (!passthru_on || budget_spent(run.opts.limit)) {
                st.done = true;
            }
        }
        if st.done {
            break;
        }
        let cut = last_line_end(&w.scratch[..], from);
        if cut > 0 {
            stream_part(
                shown,
                run.opts,
                run.engine,
                &mut st,
                out,
                &mut w.ctx,
                &paint,
                shape,
                &w.scratch[..cut],
            )?;
            w.scratch.drain(..cut);
            flush_sorted_stream_out(
                run,
                pool,
                tok,
                cfg,
                dir_id,
                batch_idx,
                st.matched_lines > 0,
                printed_before,
                w,
                out,
                prog,
            );
        }
        from = w.scratch.len();
        if st.done {
            break;
        }
        if tok.is_cancelled() {
            return Ok(no_hit());
        }
        let prev = w.scratch.len();
        let got = read_stream_step(&fd, &mut w.scratch, read_step)?;
        if got == 0 {
            if !w.scratch.is_empty() {
                stream_part(
                    shown,
                    run.opts,
                    run.engine,
                    &mut st,
                    out,
                    &mut w.ctx,
                    &paint,
                    shape,
                    &w.scratch[..],
                )?;
                w.scratch.clear();
            }
            break;
        }
        if !run.opts.text {
            let nul_rel = find_nul_range(&w.scratch[..], prev, w.scratch.len());
            if nul_rel < w.scratch.len() {
                let nul_abs = st.base + nul_rel;
                if size > 0
                    && late_nul_named(run.opts, PathOrigin::Walked)
                    && let Some(map) = open_late_nul_map(
                        run.opts,
                        PathOrigin::Walked,
                        shape,
                        nul_abs,
                        st.base,
                        &fd,
                    )
                {
                    let raw = map.view_of();
                    w.scratch.clear();
                    let mut text = copy_options(run.opts);
                    text.text = true;
                    text.binary = false;
                    st.binary_offset = None;
                    while st.base < raw.len() && !st.done && !tok.is_cancelled() {
                        if let Some(hit) = step_mapped_chunk(
                            shown,
                            run.opts,
                            &text,
                            run.engine,
                            raw,
                            &mut st,
                            &mut w.scratch,
                            out,
                            &mut w.ctx,
                            &paint,
                            shape,
                            &fd,
                            SinkMode::Buffer,
                            PathOrigin::Walked,
                        )? {
                            return Ok(hit);
                        }
                        flush_sorted_stream_out(
                            run,
                            pool,
                            tok,
                            cfg,
                            dir_id,
                            batch_idx,
                            st.matched_lines > 0,
                            printed_before,
                            w,
                            out,
                            prog,
                        );
                    }
                    if tok.is_cancelled() {
                        return Ok(no_hit());
                    }
                    return finish_stream_ok(
                        shown,
                        &text,
                        run.engine,
                        st,
                        raw.len(),
                        out,
                        &mut w.ctx,
                        &paint,
                        shape,
                        SinkMode::Buffer,
                    );
                }
                if treat_as_binary(run.opts, PathOrigin::Walked) && binary_scans_full(run.opts) {
                    // Raw NUL bytes stay line content in `--json`/count: only `\n` breaks a line.
                    if st.binary_offset.is_none() {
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
        Some(nul_abs) => finish_stream_hit_nul(
            shown,
            run.opts,
            run.engine,
            nul_abs,
            from,
            size,
            read_step,
            &mut st,
            &mut w.scratch,
            out,
            &mut w.ctx,
            &paint,
            shape,
            &fd,
            SinkMode::Buffer,
        ),
        None => finish_stream_ok(
            shown,
            run.opts,
            run.engine,
            st,
            size,
            out,
            &mut w.ctx,
            &paint,
            shape,
            SinkMode::Buffer,
        ),
    }
}

/// Whether a directory lives on a local Linux filesystem where a short read of a regular file
/// is proof of EOF (local disk/tmpfs/overlay, not proc/sys/FUSE/NFS). Always `false` when
/// `follow` is set so symlinks into `/proc`, `/sys`, FUSE, or NFS never inherit the parent's magic.
pub fn lean_trusts_short_eof(dir: &os::DirFd, follow: bool) -> bool {
    if follow || !os::linux() {
        return false;
    }
    let magic = match dir.linux_fs_magic() {
        Ok(v) => v,
        Err(os::Errno { .. }) => {
            return false;
        }
    };
    magic == 0xEF53
        || magic == 0x5846_5342
        || magic == 0x9123_683E
        || magic == 0x0102_1994
        || magic == 0x794C_7630
        || magic == 0x2FC1_2FC1
}

/// Single-open walked-file reader: on local Linux filesystems where a short read of a regular file
/// proves EOF (`trust_short`), finishes `< cap_now` non-BOM files in one `read` without `fstat` or
/// a trailing `read -> 0`. Full buffers (`>= cap_now`) and potential BOM bytes continue on the same
/// already-open descriptor via `read_lean_fd_from_head` without closing, reopening, or rereading.
pub fn lean_read_in_dir(
    dir: &os::DirFd,
    names: &[u8],
    off: usize,
    len: usize,
    scratch: &mut Vec<u8>,
    policy: ReadPolicy,
    trust_short: bool,
) -> Load {
    if !trust_short
        || policy.known_size.is_some()
        || !(matches!(policy.encoding, Encoding::Auto) || matches!(policy.encoding, Encoding::None))
    {
        return read_lean_in_dir(dir, names, off, len, scratch, policy);
    }
    if scratch.capacity() < READ_BLOCK || scratch.capacity() > WALKED_WHOLE_MAX {
        *scratch = Vec::with_capacity(READ_BLOCK);
    } else {
        scratch.clear();
    }
    let cap_now = scratch.capacity();
    let opened = match (|| -> Result<Result<os::Fd, i32>, os::Errno> {
        Ok(Ok(dir.open_file_at_in(names, off, len)?))
    })() {
        Ok(v) => v,
        Err(os::Errno { code }) => Err(code),
    };
    match opened {
        Err(code) => Load::Failed { code },
        Ok(fd) => {
            let got_res = match (|| -> Result<Result<usize, i32>, os::Errno> {
                Ok(Ok(os::read_from_fd(scratch, &fd, READ_BLOCK)?))
            })() {
                Ok(v) => v,
                Err(os::Errno { code }) => Err(code),
            };
            let got: usize = match got_res {
                Err(code) => {
                    os::close_quiet(fd);
                    return Load::Failed { code };
                }
                Ok(n) => n,
            };
            let short_read = got < cap_now;
            let needs_bom =
                matches!(policy.encoding, Encoding::Auto) && got > 0 && scratch[0] >= 0xEF;
            if short_read && !needs_bom {
                os::close_quiet(fd);
                if matches!(policy.binary, BinaryScan::Check) {
                    let nul = find_nul_range(&scratch[..], 0, got);
                    if nul < got {
                        return Load::Binary {
                            at: nul,
                            stream: nul >= READ_BLOCK,
                            peek_len: BOM_PEEK,
                        };
                    }
                }
                return Load::Whole;
            }
            read_lean_fd_from_head(
                fd,
                scratch,
                cap_now,
                got,
                got == 0,
                WALKED_WHOLE_MAX,
                policy,
            )
        }
    }
}

/// Whether `opts`/`fcfg` use the sorted-walk direct fast path.
pub fn is_par_direct_step(opts: &Options, fcfg: WalkFileCfg) -> bool {
    !opts.search_zip
        && !opts.null_data
        && !fcfg.early_64k
        && opts.fragments.is_none()
        && is_direct_human(opts, fcfg.color, fcfg.shape)
}

/// Sorted-walk fast path: reuses the caller's `shown_buf` for direct-human whole-buffer files
/// via `scan_human_block_reuse` (zero per-file path allocation), and otherwise falls back to
/// the shared walked-file reader. Mirrors `search_walked_direct_reuse`'s common branch while
/// preserving `WalkFileStep.Huge` for sorted frontier deferral.
pub fn par_walked_step(
    dir: &os::DirFd,
    names: &[u8],
    off: usize,
    len: usize,
    shown_buf: &mut Vec<u8>,
    opts: &Options,
    engine: &Engine,
    fcfg: WalkFileCfg,
    trust_short_eof: bool,
    frag_bytes: &[u8],
    scratch: &mut Vec<u8>,
    out: &mut Vec<u8>,
    ctx: &mut Ctx,
    log: &mut FragmentLog,
) -> WalkFileStep {
    let mut nr = false;
    par_walked_step_in(
        dir,
        names,
        off,
        len,
        shown_buf,
        opts,
        engine,
        fcfg,
        trust_short_eof,
        frag_bytes,
        scratch,
        out,
        ctx,
        log,
        &mut nr,
    )
}

pub fn par_walked_step_in(
    dir: &os::DirFd,
    names: &[u8],
    off: usize,
    len: usize,
    shown_buf: &mut Vec<u8>,
    opts: &Options,
    engine: &Engine,
    fcfg: WalkFileCfg,
    trust_short_eof: bool,
    frag_bytes: &[u8],
    scratch: &mut Vec<u8>,
    out: &mut Vec<u8>,
    ctx: &mut Ctx,
    log: &mut FragmentLog,
    non_replayable: &mut bool,
) -> WalkFileStep {
    if is_par_direct_step(opts, fcfg) {
        let mut policy = read_policy(opts);
        policy.expect_reg = fcfg.expect_reg;
        let loaded = lean_read_in_dir(dir, names, off, len, scratch, policy, trust_short_eof);
        match loaded {
            Load::Whole => {
                let data = &scratch[..];
                let limit: Option<usize> = file_limit(opts);
                let res = match (|| -> Result<Result<FileHit, i32>, os::Errno> {
                    let hh = scan_human_block_reuse(data, shown_buf, 1, opts, engine, limit, out)?;
                    let searched: usize =
                        if hh.matched_lines > 0 && reached_limit(hh.matched_lines, limit) {
                            hh.last_full_end
                        } else {
                            data.len()
                        };
                    Ok(Ok(FileHit {
                        matched: hh.matched_lines > 0,
                        matched_lines: hh.matched_lines,
                        matches: 0,
                        searched,
                        bytes_printed: 0,
                        elapsed_ns: 0,
                    }))
                })() {
                    Ok(v) => v,
                    Err(os::Errno { code }) => Err(code),
                };
                return WalkFileStep::Done { res };
            }
            Load::Huge { fd: hfd, size } => {
                if size == 0 {
                    *non_replayable = true;
                }
                return WalkFileStep::Huge {
                    fd: hfd,
                    size,
                    key: None,
                    existing_pos: 0,
                };
            }
            Load::Failed { code } => {
                return WalkFileStep::Done { res: Err(code) };
            }
            Load::Binary {
                at,
                stream,
                peek_len,
            } => {
                // Mirror `load_walked_in_dir` without re-reading the file: skip immediately when
                // no complete line sits inside `BOM_PEEK`, reuse `scratch` for prefix / `--binary`
                // checks, and jump straight into 64 KiB streaming when `can_stream` holds.
                let can_stream = stream || at >= READ_BLOCK;
                if !opts.binary && !can_stream {
                    if !reports_walked_binary_prefix(opts, at, peek_len)
                        || line_begin(&scratch[..], peek_len) == 0
                    {
                        return WalkFileStep::Done { res: Ok(no_hit()) };
                    }
                    let shown = &shown_buf[..];
                    let res = match (|| -> Result<Result<FileHit, i32>, SearchError> {
                        let fd2 = dir.open_file_at_in(names, off, len)?;

                        Ok(Ok(search_walked_binary_prefix_fd(
                            shown,
                            opts,
                            engine,
                            fcfg.color,
                            fcfg.shape,
                            at,
                            peek_len,
                            &fd2,
                            scratch,
                            out,
                            ctx,
                            fcfg.sink_mode,
                        )?))
                    })() {
                        Ok(v) => v,
                        Err(SearchError::Errno(os::Errno { code })) => Err(code),
                        Err(SearchError::NotFound(NotFound)) => Err(os::EINVAL),
                    };
                    return WalkFileStep::Done { res };
                }
                if opts.binary
                    && (!can_stream
                        || (binary_scans_full(opts)
                            && !(at >= READ_BLOCK && late_nul_named(opts, PathOrigin::Walked))))
                {
                    let shown = &shown_buf[..];
                    let res = match (|| -> Result<Result<FileHit, i32>, SearchError> {
                        let fd2 = dir.open_file_at_in(names, off, len)?;

                        Ok(Ok(search_binary_fd(
                            shown,
                            opts,
                            engine,
                            fcfg.color,
                            fcfg.shape,
                            at,
                            &fd2,
                            scratch,
                            out,
                            ctx,
                            fcfg.sink_mode,
                        )?))
                    })() {
                        Ok(v) => v,
                        Err(SearchError::Errno(os::Errno { code })) => Err(code),
                        Err(SearchError::NotFound(NotFound)) => Err(os::EINVAL),
                    };
                    return WalkFileStep::Done { res };
                }
                let shown = &shown_buf[..];
                let mut sfcfg = fcfg;
                sfcfg.early_64k = true;
                *non_replayable = true;
                return search_walked_in_dir(
                    dir, names, off, len, shown, opts, engine, sfcfg, frag_bytes, scratch, out,
                    ctx, log,
                );
            }
            Load::HugeBom { fd: bfd, size, tc } => {
                if size == 0 {
                    *non_replayable = true;
                }

                let shown = &shown_buf[..];
                let paint = make_paint(shown, opts, fcfg.color, fcfg.shape);
                let res = match (|| -> Result<Result<FileHit, i32>, SearchError> {
                    Ok(Ok(search_huge_bom(
                        shown,
                        opts,
                        engine,
                        tc,
                        &bfd,
                        size,
                        PathOrigin::Walked,
                        scratch,
                        out,
                        ctx,
                        &paint,
                        fcfg.shape,
                        fcfg.sink_mode,
                    )?))
                })() {
                    Ok(v) => v,
                    Err(SearchError::Errno(os::Errno { code })) => Err(code),
                    Err(SearchError::NotFound(NotFound)) => Err(os::EINVAL),
                };
                return WalkFileStep::Done { res };
            }
        }
    }
    let shown = &shown_buf[..];
    *non_replayable = true;
    search_walked_in_dir(
        dir, names, off, len, shown, opts, engine, fcfg, frag_bytes, scratch, out, ctx, log,
    )
}

pub fn inline_huge_fd_search(
    shown: &[u8],
    opts: &Options,
    engine: &Engine,
    fcfg: WalkFileCfg,
    hfd: &os::Fd,
    size: usize,
    tok: tasks::CancelToken,
    scratch: &mut Vec<u8>,
    out: &mut Vec<u8>,
    ctx: &mut Ctx,
) -> Result<FileHit, SearchError> {
    let shape = fcfg.shape;
    let paint = make_paint(shown, opts, fcfg.color, shape);
    let step: usize = if size == 0 { READ_BLOCK } else { CHUNK };
    if scratch.capacity() < step {
        reserve(scratch, step - scratch.len());
    }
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
    let mut from: usize = 0;
    let pre: Option<FileHit> = stream_huge_preflight(
        shown,
        opts,
        engine,
        &paint,
        shape,
        &mut st,
        from,
        size,
        step,
        scratch,
        out,
        ctx,
        hfd,
        fcfg.sink_mode,
    )?;
    if let Some(hit) = pre {
        return Ok(hit);
    }
    let mut hit_nul: Option<usize> = None;
    loop {
        if tok.is_cancelled() {
            return Ok(no_hit());
        }
        if let Some(left) = st.remaining {
            let passthru_on = opts.passthru && (matches!(opts.mode, Mode::Lines) || opts.json);
            if left == 0 && st.stop_line == 0 && (!passthru_on || budget_spent(opts.limit)) {
                st.done = true;
            }
        }
        if st.done {
            break;
        }
        let cut = last_line_end(&scratch[..], from);
        if cut > 0 {
            stream_part(
                shown,
                opts,
                engine,
                &mut st,
                out,
                ctx,
                &paint,
                shape,
                &scratch[..cut],
            )?;
            scratch.drain(..cut);
        }
        from = scratch.len();
        if st.done {
            break;
        }
        if tok.is_cancelled() {
            return Ok(no_hit());
        }
        let prev = scratch.len();
        let got = read_stream_step(hfd, scratch, step)?;
        if got == 0 {
            if !scratch.is_empty() {
                stream_part(
                    shown,
                    opts,
                    engine,
                    &mut st,
                    out,
                    ctx,
                    &paint,
                    shape,
                    &scratch[..],
                )?;
                scratch.clear();
            }
            break;
        }
        if !opts.text {
            let nul_rel = find_nul_range(&scratch[..], prev, scratch.len());
            if nul_rel < scratch.len() {
                let nul_abs = st.base + nul_rel;
                if size > 0
                    && late_nul_named(opts, PathOrigin::Walked)
                    && let Some(hit) = finish_late_nul(
                        shown,
                        opts,
                        engine,
                        nul_abs,
                        &mut st,
                        scratch,
                        out,
                        ctx,
                        &paint,
                        shape,
                        hfd,
                        fcfg.sink_mode,
                        PathOrigin::Walked,
                    )?
                {
                    return Ok(hit);
                }
                if treat_as_binary(opts, PathOrigin::Walked) && binary_scans_full(opts) {
                    if st.binary_offset.is_none() {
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
        Some(nul_abs) => finish_stream_hit_nul(
            shown,
            opts,
            engine,
            nul_abs,
            from,
            size,
            step,
            &mut st,
            scratch,
            out,
            ctx,
            &paint,
            shape,
            hfd,
            fcfg.sink_mode,
        ),
        None => finish_stream_ok(
            shown,
            opts,
            engine,
            st,
            size,
            out,
            ctx,
            &paint,
            shape,
            fcfg.sink_mode,
        ),
    }
}

pub fn run_inline_huge_fd(
    shown: &[u8],
    opts: &Options,
    engine: &Engine,
    fcfg: WalkFileCfg,
    hfd: os::Fd,
    size: usize,
    tok: tasks::CancelToken,
    scratch: &mut Vec<u8>,
    out: &mut Vec<u8>,
    ctx: &mut Ctx,
) -> Result<FileHit, i32> {
    if tok.is_cancelled() {
        return Ok(no_hit());
    }
    match (|| -> Result<Result<FileHit, i32>, SearchError> {
        Ok(Ok(inline_huge_fd_search(
            shown, opts, engine, fcfg, &hfd, size, tok, scratch, out, ctx,
        )?))
    })() {
        Ok(v) => v,
        Err(SearchError::Errno(os::Errno { code })) => Err(code),
        Err(SearchError::NotFound(NotFound)) => Err(os::EINVAL),
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum InlineBatch {
    Bail,
    Done { res: BatchResult },
    Partial { res: BatchResult, next_idx: usize },
}

pub fn try_inline_batch(
    dir: &os::DirFd,
    dir_rel: &[u8],
    fb: &FileBatch,
    init_out: Vec<u8>,
    run: &SortedRun<'_>,
    pool: &SortedPool,
    tok: tasks::CancelToken,
    w: &mut SortedWorker,
) -> InlineBatch {
    if matches!(run.opts.mode, Mode::Files) {
        return InlineBatch::Bail;
    }
    let cfg = pool.cfg;
    let shape = file_shape(run.opts);
    let fcfg = WalkFileCfg {
        color: cfg.color,
        shape,
        early_64k: is_early_stream(run.opts, shape),
        sink_mode: SinkMode::Buffer,
        expect_reg: false,
        trust_short: false,
        allow_mmap: false,
    };
    // Decline speculative inline processing outside the direct fast path because
    // `search_walked_in_dir` does not report whether a `.Done` step drained a one-shot stream.
    if !is_par_direct_step(run.opts, fcfg) {
        return InlineBatch::Bail;
    }
    let trust_short = lean_trusts_short_eof(dir, run.opts.follow);
    let need_path = !(run.opts.quiet && !run.opts.json);
    let mut out = init_out;
    out.clear();
    let mut errs: Vec<String> = Vec::new();
    let mut totals = Totals::default();
    let mut matched = false;
    let mut had_error = false;
    let mut starts_sep = false;
    let mut first_seen = false;
    let mut consumed_stream = false;
    let mut shown_buf = Vec::with_capacity(if need_path { 128 } else { 0 });
    let mut shown_prefix_len: usize = 0;
    if need_path {
        format_shown_dir_into(&mut shown_buf, &run.shown_prefix[..], dir_rel);
        shown_prefix_len = shown_buf.len();
    }
    w.ctx.printed_any = false;
    for i in 0..fb.spans.len() {
        if tok.is_cancelled() {
            break;
        }
        let sp = fb.spans[i];
        let off = sp.off as usize;
        let len = sp.len as usize;
        if file_exceeds_max_size(dir, &fb.names, off, len, run.opts) {
            continue;
        }
        if need_path {
            shown_buf.truncate(shown_prefix_len);
            shown_buf.extend_from_slice(&fb.names[off..off + len]);
        }
        let lb = out.len();
        let pb = w.ctx.printed_any;
        // A FileKind.File swapped to a FIFO returned as Load.Whole (plain UTF-8 under scratch.cap(),
        // up to WALKED_WHOLE_MAX, or UTF-8 BOM up to READ_BLOCK + 2) or a short-read Load.Binary is
        // closed without replayability metadata; Load.Huge and Load.HugeBom with size == 0 set
        // step_nr (size == 0 also covers huge regular transcoded files).
        let mut step_nr = !matches!(sp.kind, sys::FileKind::File);
        let res = match par_walked_step_in(
            dir,
            &fb.names,
            off,
            len,
            &mut shown_buf,
            run.opts,
            run.engine,
            fcfg,
            trust_short && matches!(sp.kind, sys::FileKind::File),
            b"",
            &mut w.scratch,
            &mut out,
            &mut w.ctx,
            &mut w.log,
            &mut step_nr,
        ) {
            WalkFileStep::Huge { fd: hfd, size, .. } => {
                if size == 0 {
                    consumed_stream = true;
                    run_inline_huge_fd(
                        &shown_buf[..],
                        run.opts,
                        run.engine,
                        fcfg,
                        hfd,
                        size,
                        tok,
                        &mut w.scratch,
                        &mut out,
                        &mut w.ctx,
                    )
                } else {
                    // Never stream a huge regular file to EOF into the reorder buffer inline: close
                    // it and queue the remaining spans after preserving any completed prefix.
                    os::close_quiet(hfd);
                    shrink_scratch_if_large(&mut w.scratch);
                    if consumed_stream && i > 0 {
                        return InlineBatch::Partial {
                            res: BatchResult {
                                out,
                                errs,
                                totals,
                                matched,
                                had_error,
                                starts_with_sep: starts_sep,
                                set_printed_any: w.ctx.printed_any,
                            },
                            next_idx: i,
                        };
                    }
                    return InlineBatch::Bail;
                }
            }
            WalkFileStep::Done { res: r } => {
                if step_nr {
                    consumed_stream = true;
                }
                r
            }
        };
        match &res {
            Err(code) => {
                had_error = true;
                if !run.opts.no_messages {
                    let ep = format_shown_leaf(
                        &run.shown_prefix[..],
                        dir_rel,
                        &fb.names[off..off + len],
                        true,
                    );
                    errs.push(fmt_errno_msg(&ep[..], *code));
                }
            }
            Ok(hit) => {
                if record_hit(&mut totals, *hit) {
                    matched = true;
                    if run.opts.stop_on_match() {
                        tok.cancel();
                        break;
                    }
                }
                if !first_seen && out.len() > lb {
                    first_seen = true;
                    if !pb && w.ctx.printed_any {
                        starts_sep = true;
                    }
                }
            }
        }
        shrink_scratch_if_large(&mut w.scratch);
        if i + 1 < fb.spans.len() && out.len() >= cfg.sub_batch_cap {
            if consumed_stream {
                return InlineBatch::Partial {
                    res: BatchResult {
                        out,
                        errs,
                        totals,
                        matched,
                        had_error,
                        starts_with_sep: starts_sep,
                        set_printed_any: w.ctx.printed_any,
                    },
                    next_idx: i + 1,
                };
            }
            return InlineBatch::Bail;
        }
    }
    InlineBatch::Done {
        res: BatchResult {
            out,
            errs,
            totals,
            matched,
            had_error,
            starts_with_sep: starts_sep,
            set_printed_any: w.ctx.printed_any,
        },
    }
}

/// Split the inline head of a batch at `split_idx` so the unprocessed spans and later batches are
/// re-queued behind the already-completed prefix; every position after `p0` shifts up by one.
pub fn split_inline_batch_head(
    subdirs: &mut [PendingChildDir],
    batches: Vec<FileBatch>,
    total_steps: u32,
    split_idx: usize,
) -> (Vec<FileBatch>, u32) {
    debug_assert!(
        !batches.is_empty()
            && split_idx > 0
            && split_idx < batches[0].spans.len()
            && total_steps < u32::MAX
    );
    let mut b_in = batches;
    let mut rev = Vec::with_capacity(b_in.len());
    while let Some(item) = b_in.pop() {
        rev.push(item);
    }
    let b0 = match rev.pop() {
        Some(v) => v,
        None => {
            return (Vec::new(), total_steps);
        }
    };
    let p0 = b0.order_pos;
    let mut tail_spans = Vec::with_capacity(b0.spans.len() - split_idx);
    let mut ti = split_idx;
    while ti < b0.spans.len() {
        tail_spans.push(b0.spans[ti]);
        ti += 1;
    }
    let mut out_batches = Vec::with_capacity(rev.len() + 2);
    out_batches.push(FileBatch {
        names: Vec::new(),
        spans: Vec::new(),
        order_pos: p0,
    });
    out_batches.push(FileBatch {
        names: b0.names,
        spans: tail_spans,
        order_pos: p0 + 1,
    });
    while let Some(rest) = rev.pop() {
        let rp = rest.order_pos + 1;
        out_batches.push(FileBatch {
            names: rest.names,
            spans: rest.spans,
            order_pos: rp,
        });
    }
    for si in 0..subdirs.len() {
        if subdirs[si].order_pos > p0 {
            subdirs[si].order_pos += 1;
        }
    }
    (out_batches, total_steps + 1)
}

pub fn publish_failed_dir(
    walk_mutex: &sync::Mutex<WalkState>,
    wake_ch: &sync::Channel<()>,
    captured_out: &sync::Mutex<Vec<u8>>,
    tok: tasks::CancelToken,
    opts: &Options,
    cfg: WalkRunCfg,
    dir_id: u32,
    disp_dir: &str,
) {
    let mut we_h: Vec<Vec<String>> = vec![vec![disp_dir.to_string()]];
    let lease = walk_mutex.with(|st: &mut WalkState| {
        let we = we_h.pop().unwrap_or_default();
        publish_dir_plan(
            st,
            dir_id,
            0,
            Vec::new(),
            Vec::new(),
            0,
            walker::DirIgnore::root(false),
            Vec::new(),
            we,
            Vec::new(),
            Vec::new(),
            0,
            None,
            true,
            opts,
            cfg.max_free_bufs,
        );
        claim_flush_and_wakes(st, opts, cfg)
    });
    run_flush_lease(lease, walk_mutex, wake_ch, captured_out, tok, opts, cfg);
}

#[derive()]
pub struct DirPlanBox {
    pub depth: u32,
    pub rel: Vec<u8>,
    pub path_cstr: Vec<u8>,
    pub ig: walker::DirIgnore,
    pub ancestors: Vec<DevIno>,
    pub walk_errors: Vec<String>,
    pub subdirs: Vec<PendingChildDir>,
    pub batches: Vec<FileBatch>,
    pub inline_b0: Option<BatchResult>,
}

pub fn process_sorted_dir(
    dt: DirTask,
    init_out: Vec<u8>,
    root_dir: &os::DirFd,
    root_path: &[u8],
    run: &SortedRun<'_>,
    rules: SortedRules<'_>,
    pool: &SortedPool,
    tok: tasks::CancelToken,
    w: &mut SortedWorker,
) {
    let DirTask {
        dir_id,
        depth: dt_depth,
        rel,
        path_cstr,
        rel_off,
        dig_id: dt_dig,
        ancestors: dt_anc_in,
        inline_ok,
        ..
    } = dt;
    let cfg = pool.cfg;
    let mut dt_anc = dt_anc_in;
    if tok.is_cancelled() {
        release_sorted_dig(&pool.mutex, dt_dig);
        let lease = pool.mutex.with(|st: &mut WalkState| {
            if st.pending_units > 0 {
                st.pending_units -= 1;
            }
            claim_flush_and_wakes(st, run.opts, cfg)
        });
        run_flush_lease(
            lease,
            &pool.mutex,
            &pool.wake,
            &pool.captured,
            tok,
            run.opts,
            cfg,
        );
        return;
    }
    let disp_dir = join_root_rel(root_path, &rel[..]);
    let mut ig = take_dig(&pool.mutex, dt_dig);
    let opened = match (|| -> Result<Result<os::DirFd, i32>, os::Errno> {
        Ok(Ok(walker::open_dir_under_opt(
            root_dir,
            &path_cstr,
            rel_off,
            run.opts.follow,
        )?))
    })() {
        Ok(v) => v,
        Err(os::Errno { code }) => Err(code),
    };
    let sub_dir = match opened {
        Err(code) => {
            publish_failed_dir(
                &pool.mutex,
                &pool.wake,
                &pool.captured,
                tok,
                run.opts,
                cfg,
                dir_id,
                &fmt_errno_msg(disp_dir.as_bytes(), code),
            );
            return;
        }
        Ok(d) => d,
    };

    if run.opts.follow
        && let Some(cid) = dir_dev_ino(&sub_dir)
    {
        if ancestors_contain(&dt_anc[..], cid) {
            publish_failed_dir(
                &pool.mutex,
                &pool.wake,
                &pool.captured,
                tok,
                run.opts,
                cfg,
                dir_id,
                &fmt_loop_msg(disp_dir.as_bytes()),
            );
            return;
        }
        dt_anc.push(cid);
    }
    let dots_res = match (|| -> Result<Result<walker::DirMeta, i32>, os::Errno> {
        Ok(Ok(bgrep_list_dir_raw(
            &sub_dir,
            run.opts,
            ListCfg {
                has_excludes: !rules.excludes.is_empty(),
                sort_entries: !run.opts.stop_on_match(),
            },
            &mut w.list.dent,
            &mut w.list.names,
            &mut w.list.spans,
        )?))
    })() {
        Ok(v) => v,
        Err(os::Errno { code }) => Err(code),
    };
    let dots = match dots_res {
        Err(code) => {
            publish_failed_dir(
                &pool.mutex,
                &pool.wake,
                &pool.captured,
                tok,
                run.opts,
                cfg,
                dir_id,
                &fmt_errno_msg(disp_dir.as_bytes(), code),
            );
            return;
        }
        Ok(d) => d,
    };
    let mut walk_errors: Vec<String> = Vec::new();
    if !run.opts.no_ignore {
        let _ = ig.extend_in_dir_options(
            &sub_dir,
            disp_dir.as_bytes(),
            &rel[..],
            &dots,
            gitignore_policy(run.opts),
            &ignore_opts(run.opts),
            &mut walk_errors,
        );
        resolve_walk_errors(&mut walk_errors);
    }
    let split = SortedDir {
        dir: &sub_dir,
        path_cstr: &path_cstr,
        rel_off,
        depth: dt_depth,
    };
    let (mut subdirs, batches, total_steps) = partition_sorted_dir(
        split,
        &rel[..],
        &w.list.names,
        &w.list.spans[..],
        run,
        rules,
        &ig,
        &mut walk_errors,
    );
    shrink_dir_buf_if_large(&mut w.list.dent);
    shrink_dir_buf_if_large(&mut w.list.names);
    let do_inline = inline_ok
        && !batches.is_empty()
        && ((subdirs.is_empty() && batches.len() == 1) || batches[0].spans.len() <= 8)
        && !tok.is_cancelled()
        && total_steps < u32::MAX;
    let (inline_b0, batches, total_steps, spare_buf) = if do_inline {
        let ib = try_inline_batch(&sub_dir, &rel[..], &batches[0], init_out, run, pool, tok, w);
        match ib {
            InlineBatch::Bail => (None, batches, total_steps, Vec::new()),
            InlineBatch::Done { res } => (Some(res), batches, total_steps, Vec::new()),
            InlineBatch::Partial { res, next_idx } => {
                let (nb, ns) =
                    split_inline_batch_head(&mut subdirs, batches, total_steps, next_idx);
                (Some(res), nb, ns, Vec::new())
            }
        }
    } else {
        (None, batches, total_steps, init_out)
    };
    let mut plan_h: Vec<DirPlanBox> = vec![DirPlanBox {
        depth: dt_depth,
        rel,
        path_cstr,
        ig,
        ancestors: dt_anc,
        walk_errors,
        subdirs,
        batches,
        inline_b0,
    }];
    let mut rec_h = if spare_buf.capacity() > 0 {
        vec![spare_buf]
    } else {
        Vec::new()
    };
    let lease = pool.mutex.with(|st: &mut WalkState| {
        if st.free_bufs.len() < cfg.max_free_bufs
            && let Some(b) = rec_h.pop()
        {
            st.free_bufs.push(b);
        }
        if let Some(p) = plan_h.pop() {
            publish_dir_plan(
                st,
                dir_id,
                p.depth,
                p.rel,
                p.path_cstr,
                rel_off,
                p.ig,
                p.ancestors,
                p.walk_errors,
                p.subdirs,
                p.batches,
                total_steps,
                p.inline_b0,
                true,
                run.opts,
                cfg.max_free_bufs,
            );
        }
        claim_flush_and_wakes(st, run.opts, cfg)
    });
    run_flush_lease(
        lease,
        &pool.mutex,
        &pool.wake,
        &pool.captured,
        tok,
        run.opts,
        cfg,
    );
}

pub fn post_dir_reopen_error(
    code: i32,
    job: SortedBatchJob,
    dir_rel: &[u8],
    run: &SortedRun<'_>,
    pool: &SortedPool,
    tok: tasks::CancelToken,
) {
    let SortedBatchJob {
        dir_id,
        batch_idx,
        start_i,
        total_n,
        reserved,
        names,
        spans,
        out,
        ..
    } = job;
    let mut errs: Vec<String> = Vec::new();
    if !run.opts.no_messages && start_i < total_n {
        let sp0 = spans[start_i];
        let sh0 = format_shown_leaf(
            &run.shown_prefix[..],
            dir_rel,
            &names[sp0.off as usize..(sp0.off + sp0.len) as usize],
            true,
        );
        errs.push(fmt_errno_msg(&sh0[..], code));
    }
    let eb = BatchResult {
        out,
        errs,
        totals: Totals::default(),
        matched: false,
        had_error: true,
        starts_with_sep: false,
        set_printed_any: false,
    };
    post_batch_chunk(
        &pool.mutex,
        &pool.wake,
        &pool.captured,
        tok,
        run.opts,
        pool.cfg,
        dir_id,
        batch_idx,
        eb,
        true,
        reserved,
        None,
    );
}

pub fn process_sorted_files(
    ft: FileTask,
    init_out: Vec<u8>,
    dref: &SortedDirRef,
    root_dir: &os::DirFd,
    run: &SortedRun<'_>,
    pool: &SortedPool,
    tok: tasks::CancelToken,
    w: &mut SortedWorker,
) {
    let FileTask {
        dir_id,
        dfs_key,
        step_idx,
        batch_idx,
        at,
        names,
        spans,
        reserved,
        ..
    } = ft;
    let mut out = init_out;
    out.clear();
    w.ctx.printed_any = false;
    let start_i = at as usize;
    let total_n = spans.len();
    if matches!(run.opts.mode, Mode::Files) {
        if run.opts.max_filesize.is_some() && !dref.rel.is_empty() {
            let fdir_res = match (|| -> Result<Result<os::DirFd, i32>, os::Errno> {
                Ok(Ok(walker::open_dir_under_opt(
                    root_dir,
                    &dref.cstr,
                    dref.off,
                    run.opts.follow,
                )?))
            })() {
                Ok(v) => v,
                Err(os::Errno { code }) => Err(code),
            };
            match fdir_res {
                Ok(fdir) => {
                    emit_files_batch(
                        &fdir,
                        true,
                        SortedBatchJob {
                            dir_id,
                            dfs_key,
                            step_idx,
                            batch_idx,
                            start_i,
                            total_n,
                            reserved,
                            names,
                            spans,
                            out,
                        },
                        &dref.rel[..],
                        run,
                        pool,
                        tok,
                    );
                }
                Err(code) => {
                    post_dir_reopen_error(
                        code,
                        SortedBatchJob {
                            dir_id,
                            dfs_key,
                            step_idx,
                            batch_idx,
                            start_i,
                            total_n,
                            reserved,
                            names,
                            spans,
                            out,
                        },
                        &dref.rel[..],
                        run,
                        pool,
                        tok,
                    );
                }
            }
        } else {
            emit_files_batch(
                root_dir,
                dref.rel.is_empty(),
                SortedBatchJob {
                    dir_id,
                    dfs_key,
                    step_idx,
                    batch_idx,
                    start_i,
                    total_n,
                    reserved,
                    names,
                    spans,
                    out,
                },
                &dref.rel[..],
                run,
                pool,
                tok,
            );
        }
        return;
    }
    if dref.rel.is_empty() {
        search_sorted_batch(
            root_dir,
            SortedBatchJob {
                dir_id,
                dfs_key,
                step_idx,
                batch_idx,
                start_i,
                total_n,
                reserved,
                names,
                spans,
                out,
            },
            &dref.rel[..],
            run,
            pool,
            tok,
            w,
        );
        return;
    }
    let bdir_res = match (|| -> Result<Result<os::DirFd, i32>, os::Errno> {
        Ok(Ok(walker::open_dir_under_opt(
            root_dir,
            &dref.cstr,
            dref.off,
            run.opts.follow,
        )?))
    })() {
        Ok(v) => v,
        Err(os::Errno { code }) => Err(code),
    };
    let bdir = match bdir_res {
        Ok(d) => d,
        Err(code) => {
            post_dir_reopen_error(
                code,
                SortedBatchJob {
                    dir_id,
                    dfs_key,
                    step_idx,
                    batch_idx,
                    start_i,
                    total_n,
                    reserved,
                    names,
                    spans,
                    out,
                },
                &dref.rel[..],
                run,
                pool,
                tok,
            );
            return;
        }
    };

    search_sorted_batch(
        &bdir,
        SortedBatchJob {
            dir_id,
            dfs_key,
            step_idx,
            batch_idx,
            start_i,
            total_n,
            reserved,
            names,
            spans,
            out,
        },
        &dref.rel[..],
        run,
        pool,
        tok,
        w,
    );
}

pub fn emit_files_batch(
    fdir: &os::DirFd,
    can_stat: bool,
    job: SortedBatchJob,
    dir_rel: &[u8],
    run: &SortedRun<'_>,
    pool: &SortedPool,
    tok: tasks::CancelToken,
) {
    let SortedBatchJob {
        dir_id,
        dfs_key,
        step_idx,
        batch_idx,
        start_i,
        total_n,
        reserved,
        names,
        spans,
        out: out_in,
    } = job;
    let cfg = pool.cfg;
    let mut out = out_in;
    let errs: Vec<String> = Vec::new();
    let totals = Totals::default();
    let mut matched = false;
    let mut shown_buf = Vec::with_capacity(if !run.opts.quiet { 128 } else { 0 });
    let mut shown_prefix_len: usize = 0;
    if !run.opts.quiet {
        format_shown_dir_into(&mut shown_buf, &run.shown_prefix[..], dir_rel);
        shown_prefix_len = shown_buf.len();
    }
    for i in start_i..total_n {
        if tok.is_cancelled() {
            break;
        }
        let sp = spans[i];
        if can_stat
            && file_exceeds_max_size(fdir, &names, sp.off as usize, sp.len as usize, run.opts)
        {
            continue;
        }
        if !run.opts.quiet {
            shown_buf.truncate(shown_prefix_len);
            shown_buf.extend_from_slice(&names[sp.off as usize..(sp.off + sp.len) as usize]);
            push_path(&mut out, &shown_buf[..], run.opts, cfg.color);
        }
        matched = true;
        if run.opts.stop_on_match() {
            tok.cancel();
            break;
        }
        if i + 1 < total_n && out.len() >= cfg.sub_batch_cap {
            let pb = BatchResult {
                out,
                errs,
                totals,
                matched,
                had_error: false,
                starts_with_sep: false,
                set_printed_any: true,
            };
            let cont = FileTask {
                dir_id,
                dfs_key,
                step_idx,
                batch_idx,
                at: (i + 1) as u32,
                names,
                spans,
                reserved: 0,
                deferred_huge: false,
            };
            post_batch_chunk(
                &pool.mutex,
                &pool.wake,
                &pool.captured,
                tok,
                run.opts,
                cfg,
                dir_id,
                batch_idx,
                pb,
                false,
                reserved,
                Some(cont),
            );
            return;
        }
    }
    let db = BatchResult {
        out,
        errs,
        totals,
        matched,
        had_error: false,
        starts_with_sep: false,
        set_printed_any: matched && !run.opts.quiet,
    };
    post_batch_chunk(
        &pool.mutex,
        &pool.wake,
        &pool.captured,
        tok,
        run.opts,
        cfg,
        dir_id,
        batch_idx,
        db,
        true,
        reserved,
        None,
    );
}

pub fn search_sorted_batch(
    bdir: &os::DirFd,
    job: SortedBatchJob,
    dir_rel: &[u8],
    run: &SortedRun<'_>,
    pool: &SortedPool,
    tok: tasks::CancelToken,
    w: &mut SortedWorker,
) {
    let SortedBatchJob {
        dir_id,
        dfs_key,
        step_idx,
        batch_idx,
        start_i,
        total_n,
        reserved,
        names,
        spans,
        out: init_out,
    } = job;
    let cfg = pool.cfg;
    let mut out = init_out;
    let mut errs: Vec<String> = Vec::new();
    let mut totals = Totals::default();
    let mut matched = false;
    let mut had_error = false;
    let mut prog = SortedStreamProg {
        first_seen: false,
        starts_sep: false,
    };
    let need_path = !(run.opts.quiet && !run.opts.json);
    let shape = file_shape(run.opts);
    let fcfg = WalkFileCfg {
        color: cfg.color,
        shape,
        early_64k: is_early_stream(run.opts, shape),
        sink_mode: SinkMode::Buffer,
        expect_reg: false,
        trust_short: false,
        allow_mmap: false,
    };
    let trust_short = lean_trusts_short_eof(bdir, run.opts.follow);
    let mut shown_buf = Vec::with_capacity(if need_path { 128 } else { 0 });
    let mut shown_prefix_len: usize = 0;
    if need_path {
        format_shown_dir_into(&mut shown_buf, &run.shown_prefix[..], dir_rel);
        shown_prefix_len = shown_buf.len();
    }
    for i in start_i..total_n {
        if tok.is_cancelled() {
            break;
        }
        let sp = spans[i];
        let off = sp.off as usize;
        let len = sp.len as usize;
        if file_exceeds_max_size(bdir, &names, off, len, run.opts) {
            continue;
        }
        if need_path {
            shown_buf.truncate(shown_prefix_len);
            shown_buf.extend_from_slice(&names[off..off + len]);
        }
        let lb = out.len();
        let pb = w.ctx.printed_any;
        let mut defer_huge = false;
        let res = match par_walked_step(
            bdir,
            &names,
            off,
            len,
            &mut shown_buf,
            run.opts,
            run.engine,
            fcfg,
            trust_short && matches!(sp.kind, sys::FileKind::File),
            b"",
            &mut w.scratch,
            &mut out,
            &mut w.ctx,
            &mut w.log,
        ) {
            WalkFileStep::Done { res: r } => r,
            WalkFileStep::Huge { fd: hfd, size, .. } => {
                // A size == 0 non-regular or unknown-size fd cannot be closed and reopened safely:
                // that would lose its already-read prefix or break a one-shot writer.
                let can_now = size == 0
                    || (i == start_i
                        && pool.mutex.with(|st: &mut WalkState| {
                            is_exact_frontier_step(st, dir_id, step_idx)
                                || live_reorder_bytes(st) < cfg.caps.soft_cap
                        }));
                if !can_now {
                    os::close_quiet(hfd);
                    defer_huge = true;
                    Ok(no_hit())
                } else {
                    match (|| -> Result<Result<FileHit, i32>, SearchError> {
                        Ok(Ok(stream_walked_huge_sorted(
                            &shown_buf[..],
                            SortedHugeJob {
                                fd: hfd,
                                size,
                                dir_id,
                                batch_idx,
                            },
                            run,
                            pool,
                            tok,
                            w,
                            &mut out,
                            &mut prog,
                            pb,
                        )?))
                    })() {
                        Ok(v) => v,
                        Err(SearchError::Errno(os::Errno { code })) => Err(code),
                        Err(SearchError::NotFound(NotFound)) => Err(os::EINVAL),
                    }
                }
            }
        };
        if defer_huge {
            let partial = BatchResult {
                out,
                errs,
                totals,
                matched,
                had_error,
                starts_with_sep: prog.starts_sep,
                set_printed_any: w.ctx.printed_any,
            };
            let cont = FileTask {
                dir_id,
                dfs_key,
                step_idx,
                batch_idx,
                at: i as u32,
                names,
                spans,
                reserved: 0,
                deferred_huge: i == start_i,
            };
            post_batch_chunk(
                &pool.mutex,
                &pool.wake,
                &pool.captured,
                tok,
                run.opts,
                cfg,
                dir_id,
                batch_idx,
                partial,
                false,
                reserved,
                Some(cont),
            );
            return;
        }
        match &res {
            Err(code) => {
                if *code == os::EPIPE {
                    pool.mutex.with(|st: &mut WalkState| {
                        st.epipe = true;
                        release_heap_digs(st);
                        st.work_heap.clear();
                        st.pending_units = 0;
                    });
                    tok.cancel();
                    pool.wake.close();
                    break;
                }
                had_error = true;
                if !run.opts.no_messages {
                    let ep = format_shown_leaf(
                        &run.shown_prefix[..],
                        dir_rel,
                        &names[off..off + len],
                        true,
                    );
                    errs.push(fmt_errno_msg(&ep[..], *code));
                }
            }
            Ok(hit) => {
                if record_hit(&mut totals, *hit) {
                    matched = true;
                    if run.opts.stop_on_match() {
                        tok.cancel();
                        break;
                    }
                }
                if !prog.first_seen && out.len() > lb {
                    prog.first_seen = true;
                    if !pb && w.ctx.printed_any {
                        prog.starts_sep = true;
                    }
                }
            }
        }
        shrink_scratch_if_large(&mut w.scratch);
        if i + 1 < total_n && out.len() >= cfg.sub_batch_cap && !tok.is_cancelled() {
            let partial = BatchResult {
                out,
                errs,
                totals,
                matched,
                had_error,
                starts_with_sep: prog.starts_sep,
                set_printed_any: w.ctx.printed_any,
            };
            let cont = FileTask {
                dir_id,
                dfs_key,
                step_idx,
                batch_idx,
                at: (i + 1) as u32,
                names,
                spans,
                reserved: 0,
                deferred_huge: false,
            };
            post_batch_chunk(
                &pool.mutex,
                &pool.wake,
                &pool.captured,
                tok,
                run.opts,
                cfg,
                dir_id,
                batch_idx,
                partial,
                false,
                reserved,
                Some(cont),
            );
            return;
        }
    }
    let fb = BatchResult {
        out,
        errs,
        totals,
        matched,
        had_error,
        starts_with_sep: prog.starts_sep,
        set_printed_any: w.ctx.printed_any,
    };
    post_batch_chunk(
        &pool.mutex,
        &pool.wake,
        &pool.captured,
        tok,
        run.opts,
        cfg,
        dir_id,
        batch_idx,
        fb,
        true,
        reserved,
        None,
    );
}

pub fn run_sorted_worker(
    root_dir: &os::DirFd,
    root_path: &[u8],
    run: &SortedRun<'_>,
    rules: SortedRules<'_>,
    pool: &SortedPool,
    tok: tasks::CancelToken,
) {
    let cfg = pool.cfg;
    let mut w = SortedWorker {
        list: SortedListBufs {
            dent: Vec::new(),
            names: Vec::new(),
            spans: Vec::new(),
        },
        scratch: Vec::new(),
        ctx: Ctx::new(run.opts.before, run.opts.after),
        log: FragmentLog::default(),
    };
    loop {
        let cancelled_now = tok.is_cancelled();
        let pop = pool.mutex.with(|st: &mut WalkState| {
            pop_work_item(
                st,
                cfg,
                PopCfg {
                    cancelled: cancelled_now,
                    quiet: run.opts.quiet,
                },
            )
        });
        match pop {
            PopOutcome::Done => {
                pool.wake.close();
                break;
            }
            PopOutcome::Wait => {
                if pool.wake.recv().is_err() {
                    let cancelled_wait = tok.is_cancelled();
                    let done_now = pool.mutex.with(|st: &mut WalkState| {
                        if st.parked_waiters > 0 {
                            st.parked_waiters -= 1;
                        }
                        st.pending_units == 0 || cancelled_wait || st.epipe || st.write_errno != 0
                    });
                    if done_now {
                        break;
                    }
                }
            }
            PopOutcome::Work {
                item,
                out_buf,
                dir_rel,
                dir_cstr,
                rel_off,
            } => match item {
                WorkItem::Dir(dt) => {
                    process_sorted_dir(
                        dt, out_buf, root_dir, root_path, run, rules, pool, tok, &mut w,
                    );
                }
                WorkItem::Files(ft) => {
                    process_sorted_files(
                        ft,
                        out_buf,
                        &SortedDirRef {
                            rel: dir_rel,
                            cstr: dir_cstr,
                            off: rel_off,
                        },
                        root_dir,
                        run,
                        pool,
                        tok,
                        &mut w,
                    );
                }
            },
        }
    }
}
