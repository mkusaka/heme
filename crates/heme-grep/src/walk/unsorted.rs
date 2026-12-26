//! Unsorted parallel directory walk (`--sort=none`) with zero-lock per-worker LIFO stacks,
//! work-stealable mini-batches (`PAR_BATCH_FILES = 64`, `PAR_ZIP_BATCH_FILES = 2`), immediate subdirectory fan-out before inline file search,
//! pre-seeded multi-root support, and bounded 64 KiB per-worker output/scratch buffers.
use crate::*;

/// Settings shared by every worker of one unsorted work-stealing pool.
#[derive(Clone, Copy, Debug)]
pub struct UnsortedWalk<'a> {
    pub excludes: &'a [walker::Glob],
    pub frag_bytes: &'a [u8],
    pub opts: &'a Options,
    pub engine: &'a Engine,
}

/// The pool's shape: worker count, flush size, and what the sink expects.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct UnsortedPoolCfg {
    pub workers: usize,
    pub flush_cap: usize,
    pub color: bool,
    pub sink_mode: SinkMode,
}

/// The shared handles of the unsorted pool: work channel, live/idle counters, stop and output.
#[derive()]
pub struct UnsortedPool {
    pub ch: sync::Channel<UnsortedWork>,
    pub live: AtomicUsize,
    pub idle: AtomicU32,
    pub stop: AtomicU32,
    pub out: sync::Mutex<UnsortedOut>,
}

/// How one worker searches and flushes each listed file.
#[derive(Clone, Copy, Debug)]
pub struct UnsortedFiles<'a> {
    pub opts: &'a Options,
    pub engine: &'a Engine,
    pub frag_bytes: &'a [u8],
    pub fcfg: WalkFileCfg,
    pub flush_cap: usize,
    pub sink_mode: SinkMode,
}

/// One file span inside a listing: its name slice in the listing's names buffer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct UnsortedSpan {
    pub off: usize,
    pub len: usize,
}

/// The span range of one listing a worker searches right now.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct UnsortedRange {
    pub start: usize,
    pub end: usize,
}

/// The root a seed listing belongs to.
#[derive(Clone, Copy)]
pub struct UnsortedSeedRoot<'a> {
    pub id: u32,
    pub dir: &'a os::DirFd,
    pub cstr: &'a [u8],
    pub dig: &'a walker::DirIgnore,
    pub ig: &'a walker::RootIgnore,
}

/// One unlisted root to open, list and walk.
#[derive()]
pub struct UnsortedWalkRoot<'a> {
    pub shown_prefix: Vec<u8>,
    pub ig: walker::RootIgnore,
    pub in_repo: bool,
    pub errors: &'a [String],
}

/// A listed root ready to seed an unsorted pool.
#[derive()]
pub struct UnsortedListedRoot<'a> {
    pub dir: &'a os::DirFd,
    pub cstr: &'a [u8],
    pub shown_prefix: Vec<u8>,
    pub ig: walker::RootIgnore,
    pub dig: walker::DirIgnore,
    pub errors: &'a [String],
    pub names: Vec<u8>,
    pub spans: &'a [walker::RawDirItem],
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UnsortedDirJob {
    pub root_id: u32,
    pub depth: u32,
    pub rel_off: u32,
    pub follow_self: bool,
    pub snap_ok: bool,
    pub dig_sig: usize,
    pub path_cstr: Vec<u8>,
    /// Refcounted ignore snapshot (`dig_bank`, `0` = no inherited rules).
    pub dig_id: usize,
    pub ancestors: Vec<DevIno>,
}

#[derive(Clone, Debug)]
pub struct UnsortedFileBatch {
    pub root_id: u32,
    pub dir_cstr: Vec<u8>,
    pub rel_off: u32,
    pub follow_self: bool,
    pub names: Vec<u8>,
    pub spans: Vec<walker::RawDirItem>,
}

#[derive(Clone, Debug)]
pub enum UnsortedWork {
    Dir(UnsortedDirJob),
    Files(UnsortedFileBatch),
}

#[derive()]
pub struct UnsortedRoot {
    pub shown_prefix: Vec<u8>,
    pub glob_prefix: Vec<u8>,
    pub root_ig: walker::RootIgnore,
    pub fast_no_ig: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UnsortedOut {
    pub captured: Vec<u8>,
    pub printed_any: bool,
    pub epipe: bool,
    pub write_errno: i32,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UnsortedWorkerRes {
    pub log: FragmentLog,
    pub totals: Totals,
    pub matched: bool,
    pub had_error: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UnsortedBuf {
    pub log: FragmentLog,
    pub scratch: Vec<u8>,
    pub shown: Vec<u8>,
    pub out: Vec<u8>,
    pub errs: Vec<String>,
    pub ctx: Ctx,
    pub totals: Totals,
    pub matched: bool,
    pub had_error: bool,
    pub starts_sep: bool,
    pub first_seen: bool,
    pub flushes: usize,
}

#[inline]
pub fn can_use_fast_no_ig(
    opts: &Options,
    root_ig: &walker::RootIgnore,
    excludes: &[walker::Glob],
) -> bool {
    !opts.follow
        && opts.no_ignore
        && !root_ig.custom.has_any_rules()
        && (opts.hidden || raw_list_drops_hidden(opts, !excludes.is_empty()))
        && excludes.is_empty()
        && opts.globs.is_empty()
        && opts.max_filesize.is_none()
}

#[inline]
pub fn shrink_scratch_if_large(scratch: &mut Vec<u8>) {
    if scratch.capacity() > WALKED_WHOLE_MAX {
        *scratch = Vec::with_capacity(READ_BLOCK);
    }
}

#[inline]
pub fn shrink_dir_buf_if_large(b: &mut Vec<u8>) {
    if b.capacity() > WALKED_WHOLE_MAX {
        *b = Vec::new();
    }
}

pub fn make_child_dir_job(
    root_id: u32,
    depth: u32,
    parent_cstr: &[u8],
    parent_rel_off: u32,
    leaf: &[u8],
    dig_id: usize,
    snap_ok: bool,
    dig_sig: usize,
    ancestors: Vec<DevIno>,
) -> UnsortedDirJob {
    let flavor = path::host_flavor();
    let plen: usize = if !parent_cstr.is_empty() {
        parent_cstr.len() - 1
    } else {
        0
    };
    let need_sep = needs_path_sep_in(flavor, &parent_cstr[..plen]);
    let cap = plen + (if need_sep { 1 } else { 0 }) + leaf.len() + 1;
    let mut pc = Vec::with_capacity(cap);
    if plen > 0 {
        pc.extend_from_slice(&parent_cstr[..plen]);
    }
    if need_sep {
        pc.push(path_sep_for(flavor));
    }
    let child_leaf_off = pc.len() as u32;
    pc.extend_from_slice(leaf);
    pc.push(0);
    let child_rel_off: u32 = if depth == 0 {
        child_leaf_off
    } else {
        parent_rel_off
    };
    UnsortedDirJob {
        root_id,
        depth: depth + 1,
        rel_off: child_rel_off,
        follow_self: false,
        snap_ok,
        dig_sig,
        path_cstr: pc,
        dig_id,
        ancestors,
    }
}

pub fn flush_unsorted(
    pool: &UnsortedPool,
    opts: &Options,
    sink_mode: SinkMode,
    ub: &mut UnsortedBuf,
) {
    if ub.out.is_empty() && ub.errs.is_empty() {
        return;
    }
    let set_printed = ub.ctx.printed_any || (matches!(opts.mode, Mode::Files) && ub.matched);
    let starts_sep = ub.starts_sep;
    let werr = pool.out.with(|uo: &mut UnsortedOut| {
        for msg in &ub.errs {
            sys::Stdio::eprintln(msg);
        }
        if uo.epipe || uo.write_errno != 0 {
            if uo.epipe { os::EPIPE } else { uo.write_errno }
        } else {
            let mut ec: i32 = 0;
            if !opts.quiet && !ub.out.is_empty() {
                let need_sep = uo.printed_any
                    && starts_sep
                    && (use_heading(opts)
                        || (matches!(file_shape(opts), Shape::Context) && !opts.json));
                if matches!(sink_mode, SinkMode::Buffer) {
                    if need_sep {
                        let _ = push_group_sep_if_needed(&mut uo.captured, opts);
                    }
                    uo.captured.extend_from_slice(&ub.out[..]);
                } else {
                    ec = match (|| -> Result<i32, os::Errno> {
                        if need_sep {
                            // Same gap the buffered path writes: NUL under `--null-data`, else `\n`.
                            let mut sep_buf = Vec::with_capacity(16);
                            let _ = push_group_sep_if_needed(&mut sep_buf, opts);
                            if !sep_buf.is_empty() {
                                os::write_raw_all(1, &sep_buf[..])?;
                            }
                        }
                        os::write_raw_all(1, &ub.out[..])?;
                        Ok(0)
                    })() {
                        Ok(v) => v,
                        Err(os::Errno { code }) => code,
                    };
                    if ec != 0 {
                        if ec == os::EPIPE {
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
            ec
        }
    });
    ub.out.clear();
    if ub.out.capacity() > FLUSH_COALESCE_BYTES {
        ub.out = Vec::new();
    }
    ub.errs.clear();
    ub.starts_sep = false;
    ub.first_seen = false;
    ub.ctx.printed_any = false;
    ub.flushes += 1;
    if werr != 0 {
        pool.stop.store(1, sync::Ordering::Release);
        pool.ch.close();
    }
}

pub fn handle_unsorted_file(
    dir: &os::DirFd,
    buf: &[u8],
    at: UnsortedSpan,
    expect_reg: bool,
    shown_prefix: &[u8],
    parent_rel: &[u8],
    need_path: bool,
    files: UnsortedFiles<'_>,
    pool: &UnsortedPool,
    ub: &mut UnsortedBuf,
) -> bool {
    if matches!(files.opts.mode, Mode::Files) {
        if !files.opts.quiet {
            push_path(&mut ub.out, &ub.shown[..], files.opts, files.fcfg.color);
        }
        ub.matched = true;
        if files.opts.stop_on_match() {
            pool.stop.store(1, sync::Ordering::Release);
            pool.ch.close();
            return true;
        }
    } else {
        let lb = ub.out.len();
        let pb = ub.ctx.printed_any;
        let fcfg = WalkFileCfg {
            expect_reg,
            ..files.fcfg
        };
        match search_walked_direct_reuse(
            dir,
            buf,
            at.off,
            at.len,
            &mut ub.shown,
            files.opts,
            files.engine,
            fcfg,
            files.frag_bytes,
            &mut ub.scratch,
            &mut ub.out,
            &mut ub.ctx,
            &mut ub.log,
        ) {
            Err(code) => {
                ub.had_error = true;
                if !files.opts.no_messages {
                    if need_path {
                        ub.errs.push(fmt_errno_msg(&ub.shown[..], code));
                    } else {
                        let ep = format_shown_leaf(
                            shown_prefix,
                            parent_rel,
                            &buf[at.off..at.off + at.len],
                            true,
                        );
                        ub.errs.push(fmt_errno_msg(&ep[..], code));
                    }
                }
            }
            Ok(hit) => {
                if record_hit(&mut ub.totals, hit) {
                    ub.matched = true;
                    if files.opts.stop_on_match() {
                        pool.stop.store(1, sync::Ordering::Release);
                        pool.ch.close();
                        return true;
                    }
                }
                if !ub.first_seen && ub.out.len() > lb {
                    ub.first_seen = true;
                    if !pb && ub.ctx.printed_any {
                        ub.starts_sep = true;
                    }
                }
            }
        }
        shrink_scratch_if_large(&mut ub.scratch);
    }
    let thresh: usize = if matches!(files.sink_mode, SinkMode::LineFlush) {
        1
    } else {
        progressive_flush_threshold(ub.flushes, files.flush_cap, files.sink_mode)
    };
    if ub.out.len() >= thresh {
        flush_unsorted(pool, files.opts, files.sink_mode, ub);
    }
    false
}

/// Ignore snapshot held by a queued work item (`0` for file batches, which own none).
pub fn unsorted_work_dig(it: UnsortedWork) -> usize {
    match it {
        UnsortedWork::Dir(j) => j.dig_id,
        UnsortedWork::Files(_) => 0,
    }
}

/// Queues one work item, releasing its ignore snapshot if the channel is already closed so an
/// early stop never strands a refcount.
pub fn send_unsorted_work(
    dig_mx: &sync::Mutex<walker::DigBank>,
    work_ch: &sync::Channel<UnsortedWork>,
    it: UnsortedWork,
) -> bool {
    match work_ch.send(it) {
        Ok(_) => true,
        Err(e) => {
            let back = match e {
                sync::SendError::Closed { item } => item,
                sync::SendError::Full { item } => item,
            };
            walker::release_dig(dig_mx, unsorted_work_dig(back));
            false
        }
    }
}

/// Drops every queued snapshot on a worker's private stack before an early exit.
pub fn release_unsorted_stack(
    dig_mx: &sync::Mutex<walker::DigBank>,
    local_stack: &mut Vec<UnsortedWork>,
) {
    while !local_stack.is_empty() {
        let it = match local_stack.pop() {
            Some(v) => v,
            None => {
                break;
            }
        };
        walker::release_dig(dig_mx, unsorted_work_dig(it));
    }
}

pub fn publish_unsorted_children(
    dig_mx: &sync::Mutex<walker::DigBank>,
    pool: &UnsortedPool,
    workers: usize,
    local_stack: &mut Vec<UnsortedWork>,
    items: &mut Vec<UnsortedWork>,
    force_global: bool,
) {
    let k = items.len();
    if k == 0 {
        return;
    }
    let _ = pool.live.fetch_add(k, sync::Ordering::AcqRel);
    let send_global = workers > 1
        && (force_global
            || pool.idle.load(sync::Ordering::Acquire) > 0
            || pool.live.load(sync::Ordering::Relaxed) <= workers * 4);
    if send_global {
        while !items.is_empty() {
            let it = match items.pop() {
                Some(v) => v,
                None => {
                    break;
                }
            };
            if !send_unsorted_work(dig_mx, &pool.ch, it) {
                let _ = pool.live.fetch_sub(1, sync::Ordering::AcqRel);
            }
        }
    } else {
        while !items.is_empty() {
            let it = match items.pop() {
                Some(v) => v,
                None => {
                    break;
                }
            };
            local_stack.push(it);
        }
    }
}

pub fn donate_unsorted_half(
    dig_mx: &sync::Mutex<walker::DigBank>,
    pool: &UnsortedPool,
    workers: usize,
    local_stack: &mut Vec<UnsortedWork>,
) {
    let n = local_stack.len();
    if workers <= 1 || n == 0 || pool.idle.load(sync::Ordering::Acquire) == 0 {
        return;
    }
    let give = n.div_ceil(2);
    for _i in 0..give {
        let it = match local_stack.pop() {
            Some(v) => v,
            None => {
                break;
            }
        };
        if !send_unsorted_work(dig_mx, &pool.ch, it) {
            let _ = pool.live.fetch_sub(1, sync::Ordering::AcqRel);
        }
    }
}

pub fn finish_unsorted_item(pool: &UnsortedPool) {
    if pool.live.fetch_sub(1, sync::Ordering::AcqRel) == 1 {
        pool.ch.close();
    }
}

pub fn run_unsorted_file_spans(
    dir: &os::DirFd,
    names: &[u8],
    spans: &[walker::RawDirItem],
    rng: UnsortedRange,
    shown_prefix: &[u8],
    parent_rel: &[u8],
    need_path: bool,
    files: UnsortedFiles<'_>,
    pool: &UnsortedPool,
    ub: &mut UnsortedBuf,
) {
    let mut base_len: usize = 0;
    if need_path {
        format_shown_dir_into(&mut ub.shown, shown_prefix, parent_rel);
        base_len = ub.shown.len();
    } else {
        ub.shown.clear();
    }
    let has_max_sz = files.opts.max_filesize.is_some();
    for i in rng.start..rng.end {
        if pool.stop.load(sync::Ordering::Relaxed) != 0 {
            break;
        }
        let sp = spans[i];
        let at = UnsortedSpan {
            off: sp.off as usize,
            len: sp.len as usize,
        };
        if has_max_sz && file_exceeds_max_size(dir, names, at.off, at.len, files.opts) {
            continue;
        }
        if need_path {
            ub.shown.truncate(base_len);
            ub.shown.extend_from_slice(&names[at.off..at.off + at.len]);
        }
        let expect_reg = matches!(sp.kind, sys::FileKind::File);
        if handle_unsorted_file(
            dir,
            names,
            at,
            expect_reg,
            shown_prefix,
            parent_rel,
            need_path,
            files,
            pool,
            ub,
        ) {
            break;
        }
    }
}

pub fn split_unsorted_batches(
    root_id: u32,
    dir_cstr: &[u8],
    rel_off: u32,
    follow_self: bool,
    names: &[u8],
    files: &[walker::RawDirItem],
    start_i: usize,
    batch_files: usize,
    out_items: &mut Vec<UnsortedWork>,
) {
    let dc_view = dir_cstr;
    let mut i = start_i;
    while i < files.len() {
        let mut end_i = i + batch_files;
        if end_i > files.len() {
            end_i = files.len();
        }
        let count = end_i - i;
        let mut b_names = Vec::with_capacity(count * 24);
        let mut b_spans = Vec::with_capacity(count);
        for k in i..end_i {
            let sp = files[k];
            let off = sp.off as usize;
            let len = sp.len as usize;
            let noff = b_names.len() as u32;
            b_names.extend_from_slice(&names[off..off + len]);
            b_names.push(0);
            b_spans.push(walker::RawDirItem {
                off: noff,
                len: sp.len,
                kind: sp.kind,
                ino: sp.ino,
                meta: walker::BulkMeta::default(),
            });
        }
        let mut dc_copy = Vec::with_capacity(dc_view.len());
        dc_copy.extend_from_slice(dc_view);
        out_items.push(UnsortedWork::Files(UnsortedFileBatch {
            root_id,
            dir_cstr: dc_copy,
            rel_off,
            follow_self,
            names: b_names,
            spans: b_spans,
        }));
        i = end_i;
    }
}

/// Records an `-L` dangling-symlink error for a kept entry (matching `seq_walk` and `rg 16.0.0`).
/// Returns `Some(msg)` when `!opts.no_messages`.
pub fn broken_symlink_err_msg(
    opts: &Options,
    dir: &os::DirFd,
    shown_prefix: &[u8],
    rel_bytes: &[u8],
    names: &[u8],
    off: usize,
    len: usize,
    had_error: &mut bool,
) -> Option<String> {
    let leaf = &names[off..off + len];
    *had_error = true;
    if opts.no_messages {
        return None;
    }
    let ep = format_shown_leaf(shown_prefix, rel_bytes, leaf, true);
    Some(fmt_errno_msg(
        &ep[..],
        broken_symlink_errno(dir, names, off, len),
    ))
}

pub fn run_unsorted_worker(
    dig_mx: &sync::Mutex<walker::DigBank>,
    roots: &[UnsortedRoot],
    wcfg: UnsortedWalk<'_>,
    pc: UnsortedPoolCfg,
    pool: &UnsortedPool,
) -> UnsortedWorkerRes {
    let shape = file_shape(wcfg.opts);
    let fcfg = WalkFileCfg {
        color: pc.color,
        shape,
        early_64k: is_early_stream(wcfg.opts, shape),
        sink_mode: SinkMode::Buffer,
        allow_mmap: wcfg.opts.walk_mmap,
        expect_reg: false,
        trust_short: false,
    };
    let mut files = UnsortedFiles {
        opts: wcfg.opts,
        engine: wcfg.engine,
        frag_bytes: wcfg.frag_bytes,
        fcfg,
        flush_cap: pc.flush_cap,
        sink_mode: pc.sink_mode,
    };
    let lcfg = ListCfg {
        has_excludes: !wcfg.excludes.is_empty(),
        sort_entries: false,
    };
    let need_path = !(wcfg.opts.quiet && !wcfg.opts.json) || matches!(wcfg.opts.mode, Mode::Files);
    let mut dent_buf = Vec::new();
    let mut names = Vec::new();
    let mut spans: Vec<walker::RawDirItem> = Vec::new();
    let mut kept_files: Vec<walker::RawDirItem> = Vec::new();
    let mut subs: Vec<walker::RawDirItem> = Vec::new();
    let mut child_work: Vec<UnsortedWork> = Vec::new();
    let mut local_stack: Vec<UnsortedWork> = Vec::new();
    let mut ig_scratch = walker::EntryScratch::new();
    let mut glob_scratch = walker::EntryScratch::new();
    let mut ub = UnsortedBuf {
        scratch: Vec::with_capacity(READ_BLOCK),
        shown: Vec::with_capacity(256),
        out: Vec::new(),
        errs: Vec::new(),
        ctx: Ctx::new(wcfg.opts.before, wcfg.opts.after),
        totals: Totals::default(),
        log: FragmentLog::default(),
        matched: false,
        had_error: false,
        starts_sep: false,
        first_seen: false,
        flushes: 0,
    };
    loop {
        if pool.stop.load(sync::Ordering::Relaxed) != 0 {
            release_unsorted_stack(dig_mx, &mut local_stack);
            pool.ch.close();
            break;
        }
        donate_unsorted_half(dig_mx, pool, pc.workers, &mut local_stack);
        let item = if !local_stack.is_empty() {
            match local_stack.pop() {
                Some(v) => v,
                None => {
                    break;
                }
            }
        } else {
            if pc.workers > 1 {
                let _ = pool.idle.fetch_add(1, sync::Ordering::AcqRel);
            }
            let recv_opt: Option<UnsortedWork> = pool.ch.recv().ok();
            if pc.workers > 1 {
                let _ = pool.idle.fetch_sub(1, sync::Ordering::AcqRel);
            }
            if recv_opt.is_none() {
                release_unsorted_stack(dig_mx, &mut local_stack);
            }
            match recv_opt {
                Some(it) => it,
                None => {
                    break;
                }
            }
        };
        if pool.stop.load(sync::Ordering::Relaxed) != 0 {
            walker::release_dig(dig_mx, unsorted_work_dig(item));
            release_unsorted_stack(dig_mx, &mut local_stack);
            finish_unsorted_item(pool);
            pool.ch.close();
            break;
        }
        match item {
            UnsortedWork::Files(fb) => {
                let rmeta = &roots[fb.root_id as usize];
                let flen: usize = if !fb.dir_cstr.is_empty() {
                    fb.dir_cstr.len() - 1
                } else {
                    0
                };
                let ro = fb.rel_off as usize;
                let parent_rel = if flen > ro {
                    path_bytes(&fb.dir_cstr[ro..flen])
                } else {
                    Vec::new()
                };
                let opened = match (|| -> Result<Result<os::DirFd, i32>, os::Errno> {
                    Ok(Ok(open_dir_cstr(
                        &fb.dir_cstr,
                        fb.follow_self || wcfg.opts.follow,
                    )?))
                })() {
                    Ok(v) => v,
                    Err(os::Errno { code }) => Err(code),
                };
                match opened {
                    Err(code) => {
                        ub.had_error = true;
                        if !wcfg.opts.no_messages && !fb.spans.is_empty() {
                            let sp0 = fb.spans[0];
                            let sh0 = format_shown_leaf(
                                &rmeta.shown_prefix[..],
                                &parent_rel[..],
                                &fb.names[sp0.off as usize..(sp0.off + sp0.len) as usize],
                                true,
                            );
                            ub.errs.push(fmt_errno_msg(&sh0[..], code));
                        }
                    }
                    Ok(dir) => {
                        files.fcfg.trust_short = !fb.spans.is_empty()
                            && !matches!(wcfg.opts.mode, Mode::Files)
                            && lean_trusts_short_eof(&dir, wcfg.opts.follow);
                        run_unsorted_file_spans(
                            &dir,
                            &fb.names,
                            &fb.spans[..],
                            UnsortedRange {
                                start: 0,
                                end: fb.spans.len(),
                            },
                            &rmeta.shown_prefix[..],
                            &parent_rel[..],
                            need_path,
                            files,
                            pool,
                            &mut ub,
                        );
                    }
                }
                finish_unsorted_item(pool);
            }
            UnsortedWork::Dir(job) => {
                let rmeta = &roots[job.root_id as usize];
                let flen: usize = if !job.path_cstr.is_empty() {
                    job.path_cstr.len() - 1
                } else {
                    0
                };
                let open_res = match (|| -> Result<Result<os::DirFd, i32>, os::Errno> {
                    Ok(Ok(open_dir_cstr(
                        &job.path_cstr,
                        job.follow_self || wcfg.opts.follow,
                    )?))
                })() {
                    Ok(v) => v,
                    Err(os::Errno { code }) => Err(code),
                };
                let dir = match open_res {
                    Err(code) => {
                        ub.had_error = true;
                        if !wcfg.opts.no_messages {
                            ub.errs.push(fmt_errno_msg(
                                from_utf8_lossy(&job.path_cstr[..flen]).as_bytes(),
                                code,
                            ));
                        }
                        walker::release_dig(dig_mx, job.dig_id);
                        finish_unsorted_item(pool);
                        continue;
                    }
                    Ok(d) => d,
                };

                let mut cur_anc = job.ancestors;
                if wcfg.opts.follow
                    && let Some(cid) = dir_dev_ino(&dir)
                {
                    if job.depth > 0 && ancestors_contain(&cur_anc[..], cid) {
                        ub.had_error = true;
                        if !wcfg.opts.no_messages {
                            ub.errs.push(fmt_loop_msg(
                                from_utf8_lossy(&job.path_cstr[..flen]).as_bytes(),
                            ));
                        }
                        walker::release_dig(dig_mx, job.dig_id);
                        finish_unsorted_item(pool);
                        continue;
                    }
                    cur_anc.push(cid);
                }
                let ro = job.rel_off as usize;
                kept_files.clear();
                subs.clear();
                child_work.clear();
                let mut snap_hit = false;
                if job.snap_ok
                    && job.depth > 0
                    && let Some(c) = &wcfg.opts.fragments
                {
                    snap_hit = probe_dir_snap(
                        c,
                        wcfg.frag_bytes,
                        &dir,
                        job.dig_sig,
                        &mut names,
                        &mut subs,
                        &mut kept_files,
                    );
                }
                let mut child_snap_ok = job.snap_ok;
                let mut child_dig_sig = job.dig_sig;
                let mut sub_dig: usize = 0;
                if snap_hit {
                    // DirSnap hit: ignore state is unchanged, so pass `job.dig_id` straight through
                    // without cloning `DirIgnore` or allocating a new `DigBank` slot.
                    if subs.is_empty() {
                        walker::release_dig(dig_mx, job.dig_id);
                    } else if subs.len() == 1 {
                        sub_dig = job.dig_id;
                    } else {
                        walker::retain_dig(dig_mx, job.dig_id, subs.len() - 1);
                        sub_dig = job.dig_id;
                    }
                } else {
                    let dots_res = match (|| -> Result<Result<walker::DirMeta, i32>, os::Errno> {
                        Ok(Ok(bgrep_list_dir_raw(
                            &dir,
                            wcfg.opts,
                            lcfg,
                            &mut dent_buf,
                            &mut names,
                            &mut spans,
                        )?))
                    })() {
                        Ok(v) => v,
                        Err(os::Errno { code }) => Err(code),
                    };
                    let dots = match dots_res {
                        Err(code) => {
                            ub.had_error = true;
                            if !wcfg.opts.no_messages {
                                ub.errs.push(fmt_errno_msg(
                                    from_utf8_lossy(&job.path_cstr[..flen]).as_bytes(),
                                    code,
                                ));
                            }
                            walker::release_dig(dig_mx, job.dig_id);
                            finish_unsorted_item(pool);
                            continue;
                        }
                        Ok(d) => d,
                    };
                    let mut dig = walker::resolve_dig(dig_mx, job.dig_id);
                    let dir_is_clean = dots.local_git.is_none()
                        && !dots.has_gitignore
                        && !dots.has_ignore
                        && !dots.has_rgignore
                        && !dots.has_fdignore;
                    if !wcfg.opts.no_ignore && job.depth > 0 {
                        let mut werrs: Vec<String> = Vec::new();
                        let _ = dig.extend_in_dir_options(
                            &dir,
                            &job.path_cstr[..flen],
                            &job.path_cstr[ro..flen],
                            &dots,
                            gitignore_policy(wcfg.opts),
                            &ignore_opts(wcfg.opts),
                            &mut werrs,
                        );
                        resolve_walk_errors(&mut werrs);
                        for bad in &werrs {
                            ub.had_error = true;
                            if !wcfg.opts.no_messages {
                                ub.errs.push(fmt_walk_err(bad));
                            }
                        }
                    }
                    let descend = can_descend_depth(wcfg.opts, job.depth as usize);
                    let rel_bytes = if flen > ro {
                        &job.path_cstr[ro..flen]
                    } else {
                        &job.path_cstr[..0]
                    };
                    if rmeta.fast_no_ig {
                        for sp in &spans {
                            if matches!(sp.kind, sys::FileKind::Dir) {
                                if descend
                                    && !one_fs_crosses(
                                        wcfg.opts,
                                        &dir,
                                        &names,
                                        sp.off as usize,
                                        sp.len as usize,
                                    )
                                {
                                    subs.push(*sp);
                                }
                            } else if matches!(sp.kind, sys::FileKind::File) {
                                kept_files.push(*sp);
                            }
                        }
                    } else {
                        let glob_parent = make_glob_parent_bytes(&rmeta.glob_prefix[..], rel_bytes);
                        for sp in &spans {
                            let off = sp.off as usize;
                            let len = sp.len as usize;
                            let is_dir = matches!(sp.kind, sys::FileKind::Dir);
                            let is_broken_sym =
                                wcfg.opts.follow && matches!(sp.kind, sys::FileKind::Symlink);
                            let keep = keep_dir_entry(
                                wcfg.opts,
                                wcfg.excludes,
                                &rmeta.root_ig,
                                &dig,
                                &glob_parent[..],
                                rel_bytes,
                                &names[off..off + len],
                                *sp,
                                &mut ig_scratch,
                                &mut glob_scratch,
                            );
                            if !keep {
                                continue;
                            }
                            if is_broken_sym {
                                if let Some(msg) = broken_symlink_err_msg(
                                    wcfg.opts,
                                    &dir,
                                    &rmeta.shown_prefix[..],
                                    rel_bytes,
                                    &names,
                                    off,
                                    len,
                                    &mut ub.had_error,
                                ) {
                                    ub.errs.push(msg);
                                }
                                continue;
                            }
                            if is_dir {
                                if descend && !one_fs_crosses(wcfg.opts, &dir, &names, off, len) {
                                    subs.push(*sp);
                                }
                            } else {
                                kept_files.push(*sp);
                            }
                        }
                    }
                    if kept_files.len() > 1 && kept_files[0].ino as usize != 0 {
                        kept_files.sort_by(|a, b| {
                            if (a.ino as usize) < b.ino as usize {
                                Ordering::Less
                            } else if a.ino as usize > b.ino as usize {
                                Ordering::Greater
                            } else {
                                Ordering::Equal
                            }
                        });
                    }
                    if job.snap_ok && job.depth > 0 {
                        if dir_is_clean {
                            if let Some(c) = &wcfg.opts.fragments {
                                record_dir_snap(
                                    c,
                                    &mut ub.log,
                                    &dir,
                                    job.dig_sig,
                                    &names,
                                    &subs[..],
                                    &kept_files[..],
                                );
                            }
                        } else if let Some(c) = &wcfg.opts.fragments {
                            let (ok_sub, next_sig) = mix_dir_local_ignores_sig(
                                c,
                                job.dig_sig,
                                &job.path_cstr[..flen],
                                dots,
                            );
                            child_snap_ok = ok_sub;
                            child_dig_sig = next_sig;
                        } else {
                            child_snap_ok = false;
                        }
                    }
                    if !subs.is_empty() {
                        sub_dig = walker::publish_dig(dig_mx, dig, subs.len());
                    } else {
                        let _ = dig;
                    }
                }
                for si in 0..subs.len() {
                    let sp = subs[si];
                    let off = sp.off as usize;
                    let len = sp.len as usize;
                    let canc = clone_dev_inos(&cur_anc[..]);
                    child_work.push(UnsortedWork::Dir(make_child_dir_job(
                        job.root_id,
                        job.depth,
                        &job.path_cstr,
                        job.rel_off,
                        &names[off..off + len],
                        sub_dig,
                        child_snap_ok,
                        child_dig_sig,
                        canc,
                    )));
                }
                // One batch's search decides how many workers a directory's files reach, so
                // `-z` splits at `PAR_ZIP_BATCH_FILES`: a flat tree of archives must not ride
                // the single worker that happened to list it.
                let batch_files = walk_batch_files(wcfg.opts, PAR_BATCH_FILES);
                let flat_big = job.depth == 0
                    && subs.is_empty()
                    && pc.workers > 1
                    && kept_files.len() > 1
                    && kept_files.len() <= batch_files
                    && flat_dir_wants_par(&dir, &names, &kept_files[..], wcfg.opts);
                let do_split = flat_big
                    || (kept_files.len() > batch_files
                        && (kept_files.len() >= batch_files * 2
                            || pool.idle.load(sync::Ordering::Relaxed) > 0));
                let inline_end: usize = if flat_big {
                    1
                } else if do_split {
                    batch_files
                } else {
                    kept_files.len()
                };
                if flat_big {
                    kept_files = sort_spans_desc_by_size(&dir, &names, &kept_files[..], wcfg.opts);
                    let batch_rel_off = flen as u32;
                    let mut ki = kept_files.len();
                    // Push ascending so publish_unsorted_children's LIFO pop enqueues largest files first.
                    while ki > 1 {
                        ki -= 1;
                        split_unsorted_batches(
                            job.root_id,
                            &job.path_cstr,
                            batch_rel_off,
                            true,
                            &names,
                            &kept_files[ki..ki + 1],
                            0,
                            1,
                            &mut child_work,
                        );
                    }
                } else if do_split {
                    let batch_rel_off: u32 = if job.depth == 0 {
                        flen as u32
                    } else {
                        job.rel_off
                    };
                    split_unsorted_batches(
                        job.root_id,
                        &job.path_cstr,
                        batch_rel_off,
                        job.depth == 0,
                        &names,
                        &kept_files[..],
                        inline_end,
                        batch_files,
                        &mut child_work,
                    );
                }
                let force_global = job.depth <= 1 || do_split;
                publish_unsorted_children(
                    dig_mx,
                    pool,
                    pc.workers,
                    &mut local_stack,
                    &mut child_work,
                    force_global,
                );
                if inline_end > 0 && pool.stop.load(sync::Ordering::Relaxed) == 0 {
                    let pr_view = if flen > ro {
                        &job.path_cstr[ro..flen]
                    } else {
                        &job.path_cstr[..0]
                    };
                    files.fcfg.trust_short = !matches!(wcfg.opts.mode, Mode::Files)
                        && lean_trusts_short_eof(&dir, wcfg.opts.follow);
                    run_unsorted_file_spans(
                        &dir,
                        &names,
                        &kept_files[..],
                        UnsortedRange {
                            start: 0,
                            end: inline_end,
                        },
                        &rmeta.shown_prefix[..],
                        pr_view,
                        need_path,
                        files,
                        pool,
                        &mut ub,
                    );
                }
                shrink_dir_buf_if_large(&mut dent_buf);
                shrink_dir_buf_if_large(&mut names);
                finish_unsorted_item(pool);
            }
        }
    }
    flush_unsorted(pool, wcfg.opts, pc.sink_mode, &mut ub);
    UnsortedWorkerRes {
        log: ub.log,
        totals: ub.totals,
        matched: ub.matched,
        had_error: ub.had_error,
    }
}

pub fn seed_listed_root(
    dig_mx: &sync::Mutex<walker::DigBank>,
    sroot: UnsortedSeedRoot<'_>,
    root: &UnsortedRoot,
    names: &[u8],
    spans: &[walker::RawDirItem],
    wcfg: UnsortedWalk<'_>,
    workers: usize,
    seeds: &mut Vec<UnsortedWork>,
    had_error: &mut bool,
) {
    let flen: usize = if !sroot.cstr.is_empty() {
        sroot.cstr.len() - 1
    } else {
        0
    };
    let root_anc = if wcfg.opts.follow {
        follow_root_ancestors(sroot.dir, &sroot.cstr[..flen])
    } else {
        Vec::new()
    };
    let dig = sroot.dig.clone_state();
    let descend = can_descend_depth(wcfg.opts, 0);
    let mut ig_scratch = walker::EntryScratch::new();
    let mut glob_scratch = walker::EntryScratch::new();
    let mut kept_files: Vec<walker::RawDirItem> = Vec::new();
    let mut subs: Vec<walker::RawDirItem> = Vec::new();
    let glob_parent = make_glob_parent_bytes(&root.glob_prefix[..], b"");
    let empty_rel = &sroot.cstr[..0];
    for sp in spans {
        let off = sp.off as usize;
        let len = sp.len as usize;
        let is_dir = matches!(sp.kind, sys::FileKind::Dir);
        let is_broken_sym = wcfg.opts.follow && matches!(sp.kind, sys::FileKind::Symlink);
        let keep = keep_dir_entry(
            wcfg.opts,
            wcfg.excludes,
            sroot.ig,
            &dig,
            &glob_parent[..],
            empty_rel,
            &names[off..off + len],
            *sp,
            &mut ig_scratch,
            &mut glob_scratch,
        );
        if !keep {
            continue;
        }
        if is_broken_sym {
            if let Some(msg) = broken_symlink_err_msg(
                wcfg.opts,
                sroot.dir,
                &root.shown_prefix[..],
                b"",
                names,
                off,
                len,
                had_error,
            ) {
                sys::Stdio::eprintln(&msg);
            }
            continue;
        }
        if is_dir {
            if descend && !one_fs_crosses(wcfg.opts, sroot.dir, names, off, len) {
                subs.push(*sp);
            }
        } else {
            kept_files.push(*sp);
        }
    }
    let seed_dig: usize = if !subs.is_empty() {
        walker::publish_dig(dig_mx, sroot.dig.clone_state(), subs.len())
    } else {
        0
    };
    for sp in &subs {
        let off = sp.off as usize;
        let len = sp.len as usize;
        let root_sig: usize = match &wcfg.opts.fragments {
            Some(c) => c.dir_filter_sig,
            None => 0,
        };
        seeds.push(UnsortedWork::Dir(make_child_dir_job(
            sroot.id,
            0,
            sroot.cstr,
            flen as u32,
            &names[off..off + len],
            seed_dig,
            true,
            root_sig,
            clone_dev_inos(&root_anc[..]),
        )));
    }
    if !kept_files.is_empty() {
        let batch_files = walk_batch_files(wcfg.opts, PAR_BATCH_FILES);
        if subs.is_empty()
            && workers > 1
            && kept_files.len() > 1
            && kept_files.len() <= batch_files
            && flat_dir_wants_par(sroot.dir, names, &kept_files[..], wcfg.opts)
        {
            let ordered = sort_spans_desc_by_size(sroot.dir, names, &kept_files[..], wcfg.opts);
            let mut ki = ordered.len();
            // Push ascending so run_unsorted_pool's LIFO pop enqueues largest files first.
            while ki > 0 {
                ki -= 1;
                split_unsorted_batches(
                    sroot.id,
                    sroot.cstr,
                    flen as u32,
                    true,
                    names,
                    &ordered[ki..ki + 1],
                    0,
                    1,
                    seeds,
                );
            }
        } else {
            split_unsorted_batches(
                sroot.id,
                sroot.cstr,
                flen as u32,
                true,
                names,
                &kept_files[..],
                0,
                batch_files,
                seeds,
            );
        }
    }
}

pub fn run_unsorted_pool(
    dig_mx: &sync::Mutex<walker::DigBank>,
    roots: &[UnsortedRoot],
    seeds: &mut Vec<UnsortedWork>,
    init_had_error: bool,
    wcfg: UnsortedWalk<'_>,
    pc: UnsortedPoolCfg,
    totals: &mut Totals,
    sink: &mut Vec<u8>,
    ctx: &mut Ctx,
) -> Result<ParDirOutcome, os::Errno> {
    if seeds.is_empty() {
        return Ok(ParDirOutcome {
            matched: false,
            had_error: init_had_error,
            peak_buffered_bytes: 0,
        });
    }
    let has_dir_seed = 'scan: {
        for s in seeds.iter() {
            if matches!(s, UnsortedWork::Dir(_)) {
                break 'scan true;
            }
        }
        false
    };
    let eff_w: usize = if pc.workers <= 1 {
        1
    } else if !has_dir_seed && seeds.len() < pc.workers {
        seeds.len()
    } else {
        pc.workers
    };
    let work_ch = sync::Channel::unbounded();
    let seed_n = seeds.len();
    while !seeds.is_empty() {
        let it = match seeds.pop() {
            Some(v) => v,
            None => {
                break;
            }
        };
        let _ = work_ch.send(it);
    }
    let live = AtomicUsize::new(seed_n);
    let idle = AtomicU32::new(0);
    let stop = AtomicU32::new(0);
    let out_mx = sync::Mutex::new(UnsortedOut {
        captured: Vec::new(),
        printed_any: ctx.printed_any,
        epipe: false,
        write_errno: 0,
    });
    let cap: usize = if pc.flush_cap < OUT_CHUNK {
        pc.flush_cap
    } else {
        OUT_CHUNK
    };
    let wpc = UnsortedPoolCfg {
        workers: eff_w,
        flush_cap: cap,
        color: pc.color,
        sink_mode: pc.sink_mode,
    };
    let pool = UnsortedPool {
        ch: work_ch,
        live,
        idle,
        stop,
        out: out_mx,
    };
    let w_outs = tasks::run_workers(eff_w, |_wi| {
        run_unsorted_worker(dig_mx, roots, wcfg, wpc, &pool)
    });
    let UnsortedPool {
        ch: work_ch,
        live,
        idle,
        stop,
        out: out_mx,
    } = pool;
    let mut rest = work_ch.into_vec();
    while !rest.is_empty() {
        let it = match rest.pop() {
            Some(v) => v,
            None => {
                break;
            }
        };
        walker::release_dig(dig_mx, unsorted_work_dig(it));
    }
    let _ = live.into_inner();
    let _ = idle.into_inner();
    let _ = stop.into_inner();
    let uo = out_mx.into_inner();
    if uo.write_errno != 0 {
        return Err(os::Errno {
            code: uo.write_errno,
        });
    }
    if uo.epipe {
        return Err(os::Errno { code: os::EPIPE });
    }
    if matches!(pc.sink_mode, SinkMode::Buffer) && !uo.captured.is_empty() {
        sink.extend_from_slice(&uo.captured[..]);
    }
    ctx.printed_any = uo.printed_any;
    let mut matched = false;
    let mut had_error = init_had_error;
    if let Some(c) = &wcfg.opts.fragments {
        let dirty = 'scan2: {
            for r in &w_outs {
                if r.log.dirty {
                    break 'scan2 true;
                }
            }
            false
        };
        if dirty {
            let mut log = FragmentLog {
                dirty: true,
                ..FragmentLog::default()
            };
            for r in &w_outs {
                log.rows.extend_from_slice(&r.log.rows[..]);
                log.dir_rows.extend_from_slice(&r.log.dir_rows[..]);
            }
            save_fragments(c, wcfg.frag_bytes, &log);
        }
    }
    for r in &w_outs {
        totals.add(r.totals);
        if r.matched {
            matched = true;
        }
        if r.had_error {
            had_error = true;
        }
    }
    Ok(ParDirOutcome {
        matched,
        had_error,
        peak_buffered_bytes: 0,
    })
}

pub fn par_walk_unsorted_listed(
    dig_mx: &sync::Mutex<walker::DigBank>,
    lr: UnsortedListedRoot<'_>,
    wcfg: UnsortedWalk<'_>,
    pc: UnsortedPoolCfg,
    totals: &mut Totals,
    sink: &mut Vec<u8>,
    ctx: &mut Ctx,
) -> Result<ParDirOutcome, os::Errno> {
    let UnsortedListedRoot {
        dir,
        cstr,
        shown_prefix,
        ig,
        dig,
        errors,
        names,
        spans,
    } = lr;
    let mut had_error = false;
    for bad in errors {
        had_error = true;
        if !wcfg.opts.no_messages {
            sys::Stdio::eprintln(&fmt_walk_err(bad));
        }
    }
    let glob_prefix = glob_prefix_bytes_for(&shown_prefix[..]);
    let fast_no_ig = can_use_fast_no_ig(wcfg.opts, &ig, wcfg.excludes);
    let mut seeds: Vec<UnsortedWork> = Vec::new();
    let root = UnsortedRoot {
        shown_prefix,
        glob_prefix,
        root_ig: ig,
        fast_no_ig,
    };
    seed_listed_root(
        dig_mx,
        UnsortedSeedRoot {
            id: 0,
            dir,
            cstr,
            dig: &dig,
            ig: &root.root_ig,
        },
        &root,
        &names,
        spans,
        wcfg,
        pc.workers,
        &mut seeds,
        &mut had_error,
    );
    let roots: Vec<UnsortedRoot> = vec![root];
    run_unsorted_pool(
        dig_mx,
        &roots[..],
        &mut seeds,
        had_error,
        wcfg,
        pc,
        totals,
        sink,
        ctx,
    )
}

pub fn par_walk_unsorted(
    dig_mx: &sync::Mutex<walker::DigBank>,
    root_path: &[u8],
    wr: UnsortedWalkRoot<'_>,
    wcfg: UnsortedWalk<'_>,
    pc: UnsortedPoolCfg,
    totals: &mut Totals,
    sink: &mut Vec<u8>,
    ctx: &mut Ctx,
) -> Result<ParDirOutcome, os::Errno> {
    let UnsortedWalkRoot {
        shown_prefix,
        ig,
        in_repo,
        errors,
    } = wr;
    let mut had_error = false;
    for bad in errors {
        had_error = true;
        if !wcfg.opts.no_messages {
            sys::Stdio::eprintln(&fmt_walk_err(bad));
        }
    }
    let glob_prefix = glob_prefix_bytes_for(&shown_prefix[..]);
    let fast_no_ig = can_use_fast_no_ig(wcfg.opts, &ig, wcfg.excludes);
    let root_cstr = make_cstr_bytes(root_path);
    let flen = root_path.len();
    let root_dig_id = walker::publish_dig(dig_mx, walker::DirIgnore::root(in_repo), 1);
    let root_anc = if wcfg.opts.follow {
        follow_ancestor_ids(root_path)
    } else {
        Vec::new()
    };
    let root_sig: usize = match &wcfg.opts.fragments {
        Some(c) => c.dir_filter_sig,
        None => 0,
    };
    let mut seeds: Vec<UnsortedWork> = vec![UnsortedWork::Dir(UnsortedDirJob {
        root_id: 0,
        depth: 0,
        rel_off: flen as u32,
        follow_self: true,
        snap_ok: true,
        dig_sig: root_sig,
        path_cstr: root_cstr,
        dig_id: root_dig_id,
        ancestors: root_anc,
    })];
    let roots: Vec<UnsortedRoot> = vec![UnsortedRoot {
        shown_prefix,
        glob_prefix,
        root_ig: ig,
        fast_no_ig,
    }];
    run_unsorted_pool(
        dig_mx,
        &roots[..],
        &mut seeds,
        had_error,
        wcfg,
        pc,
        totals,
        sink,
        ctx,
    )
}

/// Runs multiple directory roots (e.g. `bgrep --sort none PAT compiler/ std/ pkg/ apps/`) in ONE
/// unified parallel work-stealing pool instead of serializing a fork/join barrier per root.
pub fn par_search_dirs_unsorted(
    root_paths: &[Vec<u8>],
    prefix_mode: RootPrefix,
    opts: &Options,
    engine: &Engine,
    color: bool,
    workers: usize,
    sink_mode: SinkMode,
    totals: &mut Totals,
    sink: &mut Vec<u8>,
    ctx: &mut Ctx,
) -> Result<ParDirOutcome, os::Errno> {
    if let Some(md) = opts.max_depth
        && md == 0
    {
        return Ok(ParDirOutcome {
            matched: false,
            had_error: false,
            peak_buffered_bytes: 0,
        });
    }
    let plan = walker::compute_fd_plan(if workers <= 1 { 1 } else { workers });
    if !matches!(sink_mode, SinkMode::Buffer) && !sink.is_empty() {
        flush(sink)?;
    }
    let dig_mx = sync::Mutex::new(walker::DigBank::new());
    let mut r_list = Vec::with_capacity(root_paths.len());
    for rp in root_paths {
        r_list.push(path_lossy(&rp[..]));
    }
    let wo = walk_opts(&r_list, opts, gitignore_policy(opts));
    let excludes = &wo.excludes[..];
    let walk_cfg = UnsortedWalk {
        excludes,
        frag_bytes: b"",
        opts,
        engine,
    };
    let pc = UnsortedPoolCfg {
        workers: plan.workers,
        flush_cap: OUT_CHUNK,
        color,
        sink_mode,
    };
    let lcfg = ListCfg {
        has_excludes: !excludes.is_empty(),
        sort_entries: false,
    };
    let mut roots = Vec::with_capacity(root_paths.len());
    let mut seeds: Vec<UnsortedWork> = Vec::new();
    let mut had_error = false;
    let mut dent_buf = Vec::new();
    let mut names = Vec::new();
    let mut spans: Vec<walker::RawDirItem> = Vec::new();
    let cwd = current_cwd().unwrap_or_default();
    for ri in 0..root_paths.len() {
        let root_path = root_paths[ri].clone();
        let shown_prefix = make_shown_prefix_bytes(&root_path[..], prefix_mode);
        let glob_prefix = glob_prefix_bytes_with_cwd(&shown_prefix[..], cwd.as_bytes());
        let root_cstr = make_cstr_bytes(&root_path[..]);
        let rdir_res = match (|| -> Result<Result<os::DirFd, i32>, os::Errno> {
            Ok(Ok(open_dir_cstr(&root_cstr, true)?))
        })() {
            Ok(v) => v,
            Err(os::Errno { code }) => Err(code),
        };
        let root_dir = match rdir_res {
            Err(code) => {
                had_error = true;
                if !opts.no_messages {
                    sys::Stdio::eprintln(&fmt_errno_msg(&root_path[..], code));
                }
                continue;
            }
            Ok(d) => d,
        };

        let rdots_res = match (|| -> Result<Result<walker::DirMeta, i32>, os::Errno> {
            Ok(Ok(bgrep_list_dir_raw(
                &root_dir,
                opts,
                lcfg,
                &mut dent_buf,
                &mut names,
                &mut spans,
            )?))
        })() {
            Ok(v) => v,
            Err(os::Errno { code }) => Err(code),
        };
        let dots = match rdots_res {
            Err(code) => {
                had_error = true;
                if !opts.no_messages {
                    sys::Stdio::eprintln(&fmt_errno_msg(&root_path[..], code));
                }
                continue;
            }
            Ok(d) => d,
        };
        let mut root_errors: Vec<String> = Vec::new();
        let mut root_ig = build_root_ignore_scoped(
            &root_path[..],
            &root_dir,
            dots,
            wo.global_ignore.as_ref(),
            opts,
            &mut root_errors,
        );
        load_custom_ignore_files(
            &mut root_ig,
            opts,
            &glob_prefix_with_cwd(&path_lossy(&shown_prefix[..]), &cwd),
        );
        let in_repo = ignore_in_repo(opts, root_ig.in_repo);
        let mut dig_errors: Vec<String> = Vec::new();
        let root_dig = root_dir_ignore(
            &root_dir,
            &root_path[..],
            dots,
            opts,
            in_repo,
            &mut dig_errors,
        );
        for de in &dig_errors {
            root_errors.push(de.to_string());
        }
        resolve_walk_errors(&mut root_errors);
        for bad in &root_errors {
            had_error = true;
            if !opts.no_messages {
                sys::Stdio::eprintln(&fmt_walk_err(bad));
            }
        }
        let fast_no_ig = can_use_fast_no_ig(opts, &root_ig, excludes);
        let rid = roots.len() as u32;
        let rroot = UnsortedRoot {
            shown_prefix,
            glob_prefix,
            root_ig,
            fast_no_ig,
        };
        seed_listed_root(
            &dig_mx,
            UnsortedSeedRoot {
                id: rid,
                dir: &root_dir,
                cstr: &root_cstr,
                dig: &root_dig,
                ig: &rroot.root_ig,
            },
            &rroot,
            &names,
            &spans[..],
            walk_cfg,
            pc.workers,
            &mut seeds,
            &mut had_error,
        );
        roots.push(rroot);
    }
    let res_u = match (|| -> Result<Result<ParDirOutcome, os::Errno>, os::Errno> {
        Ok(Ok(run_unsorted_pool(
            &dig_mx,
            &roots[..],
            &mut seeds,
            had_error,
            walk_cfg,
            pc,
            totals,
            sink,
            ctx,
        )?))
    })() {
        Ok(v) => v,
        Err(os::Errno { code }) => Err(os::Errno { code }),
    };
    let _bank = dig_mx.into_inner();
    match res_u {
        Ok(o) => Ok(o),
        Err(os::Errno { code }) => Err(os::Errno { code }),
    }
}
