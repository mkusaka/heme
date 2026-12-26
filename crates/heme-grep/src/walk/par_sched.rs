//! Parallel walk worker spawning, `par_search_dir` entry points, and the lean direct-human unsorted walker.
use crate::*;

/// Walks and searches `root_path` across `workers` tasks using `walk.compute_fd_plan` for automatic
/// `RLIMIT_NOFILE` safety (`prlimit --nofile=17` included) and `caps` reorder watermarks.
pub fn par_search_dir_with_caps(
    root_path: &[u8],
    prefix_mode: RootPrefix,
    global_ignore: Option<&Vec<u8>>,
    excludes: &[walker::Glob],
    opts: &Options,
    engine: &Engine,
    color: bool,
    workers: usize,
    raw_caps: ReorderCaps,
    sink_mode: SinkMode,
    totals: &mut Totals,
    sink: &mut Vec<u8>,
    ctx: &mut Ctx,
) -> Result<ParDirOutcome, os::Errno> {
    par_search_dir_inner(
        root_path,
        prefix_mode,
        global_ignore,
        excludes,
        opts,
        engine,
        color,
        workers,
        raw_caps,
        sink_mode,
        b"",
        totals,
        sink,
        ctx,
    )
}

pub fn par_search_dir_inner(
    root_path: &[u8],
    prefix_mode: RootPrefix,
    global_ignore: Option<&Vec<u8>>,
    excludes: &[walker::Glob],
    opts: &Options,
    engine: &Engine,
    color: bool,
    workers: usize,
    raw_caps: ReorderCaps,
    sink_mode: SinkMode,
    frag_bytes: &[u8],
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
    let caps = sanitize_caps(raw_caps);
    let plan = walker::compute_fd_plan(if workers <= 1 { 1 } else { workers });
    if !matches!(sink_mode, SinkMode::Buffer) && !sink.is_empty() {
        flush(sink)?;
    }
    let shown_prefix = make_shown_prefix_bytes(root_path, prefix_mode);
    let sort_entries = opts.is_sorted() && !opts.stop_on_match();
    if !opts.is_sorted()
        && plan.workers > 1
        && opts.no_ignore
        && opts.ignore_files.is_empty()
        && !opts.follow
        && opts.max_filesize.is_none()
        && excludes.is_empty()
        && opts.globs.is_empty()
        && opts.max_depth.is_none()
        && opts.fragments.is_none()
        && !opts.search_zip
        && !opts.null_data
        && !opts.one_file_system
        && !opts.types.has_inc
        && !opts.types.has_exc
        && is_direct_human(opts, color, file_shape(opts))
    {
        let cap: usize = if caps.flush_bytes < OUT_CHUNK {
            caps.flush_bytes
        } else {
            OUT_CHUNK
        };
        let empty_ig = walker::RootIgnore::empty();
        let empty_dig = walker::DirIgnore::root(false);
        return par_walk_direct_unsorted(
            root_path,
            &shown_prefix[..],
            &empty_ig,
            empty_dig,
            opts,
            engine,
            color,
            plan.workers,
            cap,
            sink_mode,
            false,
            totals,
            sink,
        );
    }
    if !opts.is_sorted()
        && plan.workers > 1
        && opts.no_ignore
        && opts.ignore_files.is_empty()
        && !opts.follow
        && opts.max_filesize.is_none()
    {
        let flat_w: usize = if plan.pin_budget == 0 && plan.workers > 4 {
            4
        } else {
            plan.workers
        };
        if !matches!(sink_mode, SinkMode::LineFlush)
            && flat_stripe_mode(opts, color, file_shape(opts), flat_w, 2).is_some()
        {
            let f_cstr = make_cstr_bytes(root_path);
            if let Ok(f_dir) = open_dir_cstr(&f_cstr, true) {
                let mut f_dent = Vec::new();
                let mut f_names = Vec::new();
                let mut f_spans: Vec<walker::RawDirItem> = Vec::new();
                if bgrep_list_dir_raw(
                    &f_dir,
                    opts,
                    ListCfg {
                        has_excludes: !excludes.is_empty(),
                        sort_entries: false,
                    },
                    &mut f_dent,
                    &mut f_names,
                    &mut f_spans,
                )
                .ok()
                .is_some()
                {
                    let f_ig = walker::RootIgnore::empty();
                    let f_dig = walker::DirIgnore::root(false);
                    let f_cfg = FlatStripeCfg {
                        workers: flat_w,
                        color,
                        sink_mode,
                        caps,
                    };
                    let f_res =
                        match (|| -> Result<Result<Option<ParDirOutcome>, os::Errno>, os::Errno> {
                            Ok(Ok(try_search_flat_striped(
                                &f_dir,
                                &f_names,
                                &f_spans[..],
                                &shown_prefix[..],
                                excludes,
                                &f_ig,
                                &f_dig,
                                opts,
                                engine,
                                f_cfg,
                                &[],
                                totals,
                                sink,
                                ctx,
                            )?))
                        })() {
                            Ok(v) => v,
                            Err(os::Errno { code }) => Err(os::Errno { code }),
                        };
                    match f_res {
                        Err(os::Errno { code }) => {
                            f_dir.close_quiet();
                            return Err(os::Errno { code });
                        }
                        Ok(Some(out_f)) => {
                            f_dir.close_quiet();
                            return Ok(out_f);
                        }
                        Ok(None) => {
                            let dig_mx = sync::Mutex::new(walker::DigBank::new());
                            let res_l =
                                match (|| -> Result<Result<ParDirOutcome, os::Errno>, os::Errno> {
                                    Ok(Ok(par_walk_unsorted_listed(
                                        &dig_mx,
                                        UnsortedListedRoot {
                                            dir: &f_dir,
                                            cstr: &f_cstr,
                                            shown_prefix,
                                            ig: walker::RootIgnore::empty(),
                                            dig: walker::DirIgnore::root(false),
                                            errors: &[],
                                            names: f_names,
                                            spans: &f_spans[..],
                                        },
                                        UnsortedWalk {
                                            excludes,
                                            frag_bytes,
                                            opts,
                                            engine,
                                        },
                                        UnsortedPoolCfg {
                                            workers: plan.workers,
                                            flush_cap: caps.flush_bytes,
                                            color,
                                            sink_mode,
                                        },
                                        totals,
                                        sink,
                                        ctx,
                                    )?))
                                })() {
                                    Ok(v) => v,
                                    Err(os::Errno { code }) => Err(os::Errno { code }),
                                };
                            let _bank = dig_mx.into_inner();
                            f_dir.close_quiet();
                            return Ok(match res_l {
                                Ok(o) => o,
                                Err(os::Errno { code }) => {
                                    return Err(os::Errno { code });
                                }
                            });
                        }
                    }
                }
                f_dir.close_quiet();
            }
        }
        let uw = UnsortedWalk {
            excludes,
            frag_bytes,
            opts,
            engine,
        };
        let upc = UnsortedPoolCfg {
            workers: plan.workers,
            flush_cap: caps.flush_bytes,
            color,
            sink_mode,
        };
        let dig_mx = sync::Mutex::new(walker::DigBank::new());
        let res_u = match (|| -> Result<Result<ParDirOutcome, os::Errno>, os::Errno> {
            Ok(Ok(par_walk_unsorted(
                &dig_mx,
                root_path,
                UnsortedWalkRoot {
                    shown_prefix,
                    ig: walker::RootIgnore::empty(),
                    in_repo: false,
                    errors: &[],
                },
                uw,
                upc,
                totals,
                sink,
                ctx,
            )?))
        })() {
            Ok(v) => v,
            Err(os::Errno { code }) => Err(os::Errno { code }),
        };
        let _bank = dig_mx.into_inner();
        return Ok(match res_u {
            Ok(o) => o,
            Err(os::Errno { code }) => {
                return Err(os::Errno { code });
            }
        });
    }
    let root_cstr = make_cstr_bytes(root_path);
    let rdir_res = match (|| -> Result<Result<os::DirFd, i32>, os::Errno> {
        Ok(Ok(open_dir_cstr(&root_cstr, true)?))
    })() {
        Ok(v) => v,
        Err(os::Errno { code }) => Err(code),
    };
    let root_dir = match rdir_res {
        Err(code) => {
            if !opts.no_messages {
                sys::Stdio::eprintln(&fmt_errno_msg(root_path, code));
            }
            return Ok(ParDirOutcome {
                matched: false,
                had_error: true,
                peak_buffered_bytes: 0,
            });
        }
        Ok(d) => d,
    };
    let mut dent_buf = Vec::new();
    let mut root_names = Vec::new();
    let mut root_spans: Vec<walker::RawDirItem> = Vec::new();
    let rdots_res = match (|| -> Result<Result<walker::DirMeta, i32>, os::Errno> {
        Ok(Ok(bgrep_list_dir_raw(
            &root_dir,
            opts,
            ListCfg {
                has_excludes: !excludes.is_empty(),
                sort_entries,
            },
            &mut dent_buf,
            &mut root_names,
            &mut root_spans,
        )?))
    })() {
        Ok(v) => v,
        Err(os::Errno { code }) => Err(code),
    };
    let dots = match rdots_res {
        Err(code) => {
            root_dir.close_quiet();
            if !opts.no_messages {
                sys::Stdio::eprintln(&fmt_errno_msg(root_path, code));
            }
            return Ok(ParDirOutcome {
                matched: false,
                had_error: true,
                peak_buffered_bytes: 0,
            });
        }
        Ok(d) => d,
    };
    let mut root_errors: Vec<String> = Vec::new();
    let mut root_ig = build_root_ignore_scoped(
        root_path,
        &root_dir,
        dots,
        global_ignore,
        opts,
        &mut root_errors,
    );
    load_custom_ignore_files(
        &mut root_ig,
        opts,
        &glob_prefix_for(&path_lossy(&shown_prefix[..])),
    );
    let in_repo = ignore_in_repo(opts, root_ig.in_repo);
    let mut dig_errors: Vec<String> = Vec::new();
    let root_dig = root_dir_ignore(&root_dir, root_path, dots, opts, in_repo, &mut dig_errors);
    for de in &dig_errors {
        root_errors.push(de.to_string());
    }
    resolve_walk_errors(&mut root_errors);
    let scfg = SeqCfg {
        in_repo,
        color,
        sort_entries,
        sink_mode,
    };
    if plan.workers <= 1 {
        return seq_search_dir_fd(
            root_path,
            &shown_prefix[..],
            root_dir,
            &root_ig,
            root_dig.clone_state(),
            &root_errors[..],
            root_names,
            root_spans,
            excludes,
            opts,
            engine,
            scfg,
            frag_bytes,
            totals,
            sink,
            ctx,
        );
    }
    let flat_w2: usize = if plan.pin_budget == 0 && plan.workers > 4 {
        4
    } else {
        plan.workers
    };
    let flat_res = match (|| -> Result<Result<Option<ParDirOutcome>, os::Errno>, os::Errno> {
        Ok(Ok(try_search_flat_striped(
            &root_dir,
            &root_names,
            &root_spans[..],
            &shown_prefix[..],
            excludes,
            &root_ig,
            &root_dig,
            opts,
            engine,
            FlatStripeCfg {
                workers: flat_w2,
                color,
                sink_mode: scfg.sink_mode,
                caps,
            },
            &root_errors[..],
            totals,
            sink,
            ctx,
        )?))
    })() {
        Ok(v) => v,
        Err(os::Errno { code }) => Err(os::Errno { code }),
    };
    match flat_res {
        Err(os::Errno { code }) => {
            root_dir.close_quiet();
            return Err(os::Errno { code });
        }
        Ok(Some(out_f)) => {
            root_dir.close_quiet();
            return Ok(out_f);
        }
        Ok(None) => {}
    }
    if !opts.is_sorted() {
        let has_sub = 'scan: {
            for sp in &root_spans {
                if matches!(sp.kind, sys::FileKind::Dir) {
                    break 'scan true;
                }
            }
            false
        };
        // The serial small-tree fallback is measured in plain batches; under `-z` one batch is
        // `PAR_ZIP_BATCH_FILES` archives, so a flat compressed tree still reaches the pool.
        if !has_sub
            && root_spans.len() <= walk_batch_files(opts, SORT_BATCH_FILES)
            && !flat_dir_wants_par(&root_dir, &root_names, &root_spans[..], opts)
        {
            return seq_search_dir_fd(
                root_path,
                &shown_prefix[..],
                root_dir,
                &root_ig,
                root_dig.clone_state(),
                &root_errors[..],
                root_names,
                root_spans,
                excludes,
                opts,
                engine,
                scfg,
                frag_bytes,
                totals,
                sink,
                ctx,
            );
        }
        if opts.ignore_files.is_empty()
            && !opts.follow
            && opts.max_filesize.is_none()
            && excludes.is_empty()
            && opts.globs.is_empty()
            && opts.max_depth.is_none()
            && opts.fragments.is_none()
            && !opts.search_zip
            && !opts.null_data
            && !opts.one_file_system
            && !opts.types.has_inc
            && !opts.types.has_exc
            && is_direct_human(opts, color, file_shape(opts))
        {
            let had_err0 = !root_errors.is_empty();
            for ri in 0..root_errors.len() {
                if !opts.no_messages {
                    sys::Stdio::eprintln(&fmt_walk_err(&root_errors[ri]));
                }
            }
            let cap: usize = if caps.flush_bytes < OUT_CHUNK {
                caps.flush_bytes
            } else {
                OUT_CHUNK
            };
            root_dir.close_quiet();
            let lean_res = match (|| -> Result<Result<ParDirOutcome, os::Errno>, os::Errno> {
                Ok(Ok(par_walk_direct_unsorted(
                    root_path,
                    &shown_prefix[..],
                    &root_ig,
                    root_dig,
                    opts,
                    engine,
                    color,
                    plan.workers,
                    cap,
                    sink_mode,
                    had_err0,
                    totals,
                    sink,
                )?))
            })() {
                Ok(v) => v,
                Err(os::Errno { code }) => Err(os::Errno { code }),
            };
            match lean_res {
                Ok(o) => {
                    return Ok(o);
                }
                Err(os::Errno { code }) => {
                    return Err(os::Errno { code });
                }
            }
        }
        let dig_mx = sync::Mutex::new(walker::DigBank::new());
        let res_u = match (|| -> Result<Result<ParDirOutcome, os::Errno>, os::Errno> {
            Ok(Ok(par_walk_unsorted_listed(
                &dig_mx,
                UnsortedListedRoot {
                    dir: &root_dir,
                    cstr: &root_cstr,
                    shown_prefix,
                    ig: root_ig,
                    dig: root_dig,
                    errors: &root_errors[..],
                    names: root_names,
                    spans: &root_spans[..],
                },
                UnsortedWalk {
                    excludes,
                    frag_bytes,
                    opts,
                    engine,
                },
                UnsortedPoolCfg {
                    workers: plan.workers,
                    flush_cap: caps.flush_bytes,
                    color,
                    sink_mode: scfg.sink_mode,
                },
                totals,
                sink,
                ctx,
            )?))
        })() {
            Ok(v) => v,
            Err(os::Errno { code }) => Err(os::Errno { code }),
        };
        let _bank = dig_mx.into_inner();
        let out_u = match res_u {
            Ok(o) => o,
            Err(os::Errno { code }) => {
                root_dir.close_quiet();
                return Err(os::Errno { code });
            }
        };
        root_dir.close_quiet();
        return Ok(out_u);
    }
    let rlen = root_path.len();
    let child_rel_off = (rlen
        + (if needs_path_sep_in(path::host_flavor(), root_path) {
            1
        } else {
            0
        })) as u32;
    let glob_prefix = glob_prefix_bytes_for(&shown_prefix[..]);
    let mut part_errors: Vec<String> = Vec::new();
    let root_run = SortedRun {
        shown_prefix,
        glob_prefix,
        opts,
        engine,
    };
    let root_rules = SortedRules {
        excludes,
        root_ig: &root_ig,
    };
    let (subdirs, batches, total_steps) = partition_sorted_dir(
        SortedDir {
            dir: &root_dir,
            path_cstr: &root_cstr,
            rel_off: child_rel_off,
            depth: 0,
        },
        "".as_bytes(),
        &root_names,
        &root_spans[..],
        &root_run,
        root_rules,
        &root_dig.clone_state(),
        &mut part_errors,
    );
    if subdirs.is_empty() && batches.len() <= 1 {
        // Dropped dangling links are no longer reported at all, and `part_errors` (kept links) is
        // not forwarded here: `seq_search_dir_fd` re-walks this same span list and reports each
        // kept dangling link itself, so forwarding them would print every one twice.
        return seq_search_dir_fd(
            root_path,
            &root_run.shown_prefix[..],
            root_dir,
            &root_ig,
            root_dig,
            &root_errors[..],
            root_names,
            root_spans,
            excludes,
            opts,
            engine,
            scfg,
            frag_bytes,
            totals,
            sink,
            ctx,
        );
    }
    for pe in &part_errors {
        root_errors.push(pe.to_string());
    }
    let root_anc = if opts.follow {
        follow_root_ancestors(&root_dir, root_path)
    } else {
        Vec::new()
    };

    // Reserve 1 slot for shared `root_dir` when `RLIMIT_NOFILE` is tight (`pin_budget == 0`):
    // `3 stdio + 1 root_dir + 5 * 2 worker FDs = 14 <= 17`.
    let cap_pin_w: usize = if plan.pin_budget == 0 && plan.workers > 5 {
        5
    } else {
        plan.workers
    };
    let eff_w: usize = if subdirs.is_empty() && batches.len() < cap_pin_w {
        batches.len()
    } else {
        cap_pin_w
    };
    let half_hard = caps.hard_cap / 2;
    let raw_sub: usize = if half_hard < SUB_BATCH_MAX {
        half_hard
    } else {
        SUB_BATCH_MAX
    };
    let sub_batch_cap: usize = if raw_sub < caps.flush_bytes {
        caps.flush_bytes
    } else {
        raw_sub
    };
    let qtr_soft = caps.soft_cap / 4;
    let unit_reserve: usize = if qtr_soft == 0 {
        256
    } else if qtr_soft < IN_FLIGHT_RESERVE_MAX {
        qtr_soft
    } else {
        IN_FLIGHT_RESERVE_MAX
    };
    let cfg = WalkRunCfg {
        color,
        sink_mode,
        caps,
        sub_batch_cap,
        unit_reserve,
        max_free_bufs: if eff_w > 2 { eff_w / 2 } else { eff_w },
    };
    let mut init_st = WalkState {
        dirs: vec![new_dir_slot(0, 0, 0, ROOT_DFS_HI)],
        dig_bank: walker::DigBank::new(),
        work_heap: Vec::new(),
        frontier: vec![FrontierFrame {
            dir_id: 0,
            step_idx: 0,
        }],
        coalesce_out: Vec::new(),
        spare_out: Vec::new(),
        free_bufs: Vec::new(),
        coalesce_err: Vec::new(),
        printed_any: ctx.printed_any,
        buffered_bytes: 0,
        in_flight_reserved: 0,
        active_flush_bytes: 0,
        peak_buffered_bytes: 0,
        pending_units: 0,
        parked_waiters: 0,
        flushing: false,
        totals: Totals::default(),
        matched: false,
        had_error: false,
        epipe: false,
        write_errno: 0,
        flushes_done: 0,
        heap_scan_queue: Vec::new(),
    };
    publish_dir_plan(
        &mut init_st,
        0,
        0,
        Vec::new(),
        root_cstr,
        rlen as u32,
        root_dig,
        root_anc,
        root_errors,
        subdirs,
        batches,
        total_steps,
        None,
        false,
        opts,
        cfg.max_free_bufs,
    );
    let walk_mutex = sync::Mutex::new(init_st);
    let wake_ch = sync::Channel::unbounded();
    let captured_out = sync::Mutex::new(Vec::new());
    let sorted_pool = SortedPool {
        mutex: walk_mutex,
        wake: wake_ch,
        captured: captured_out,
        cfg,
    };
    {
        let tok = tasks::scope_token();
        let n_w: usize = if eff_w > 1 { eff_w } else { 1 };
        tasks::parallel_for(n_w, |_wi| {
            run_sorted_worker(
                &root_dir,
                root_path,
                &root_run,
                root_rules,
                &sorted_pool,
                tok,
            )
        })
    };
    let SortedPool {
        mutex: walk_mutex,
        wake: wake_ch,
        captured: captured_out,
        cfg: _sort_cfg,
    } = sorted_pool;
    wake_ch.close();
    let _ = wake_ch.into_vec();
    let cap_bytes = captured_out.into_inner();
    let mut final_st = walk_mutex.into_inner();
    if final_st.write_errno != 0 {
        return Err(os::Errno {
            code: final_st.write_errno,
        });
    }
    if final_st.epipe {
        return Err(os::Errno { code: os::EPIPE });
    }
    if !(opts.stop_on_match() && final_st.matched) {
        drain_frontier_into_coalesce(&mut final_st, opts, usize::MAX, cfg.max_free_bufs);
    }
    for msg in &final_st.coalesce_err {
        sys::Stdio::eprintln(msg);
    }
    if matches!(sink_mode, SinkMode::Buffer) {
        if !cap_bytes.is_empty() {
            sink.extend_from_slice(&cap_bytes[..]);
        }
        if !final_st.coalesce_out.is_empty() {
            sink.extend_from_slice(&final_st.coalesce_out[..]);
        }
    } else if !final_st.coalesce_out.is_empty() {
        os::write_raw_all(1, &final_st.coalesce_out[..])?;
    }
    totals.add(final_st.totals);
    ctx.printed_any = final_st.printed_any;
    Ok(ParDirOutcome {
        matched: final_st.matched,
        had_error: final_st.had_error,
        peak_buffered_bytes: final_st.peak_buffered_bytes,
    })
}

/// Shared configuration for the lean direct-human unsorted walker.
#[derive(Clone, Copy)]
pub struct LeanWalkCfg<'a> {
    pub opts: &'a Options,
    pub engine: &'a Engine,
    pub color: bool,
    pub shape: Shape,
    pub early_64k: bool,
    pub workers: usize,
    pub flush_cap: usize,
    pub sink_mode: SinkMode,
    pub shown_prefix: &'a [u8],
    pub root_ig: &'a walker::RootIgnore,
}

/// One directory in the lean unsorted walker (`rel` is `path_cstr[rel_off..len - 1]`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LeanDirJob {
    pub path_cstr: Vec<u8>,
    pub rel_off: u32,
    pub depth: u32,
    pub dig_id: usize,
}

/// One donated chunk of files from a directory, inheriting its `trust_short` local-FS probe.
#[derive(Clone, Debug)]
pub struct LeanFileJob {
    pub path_cstr: Vec<u8>,
    pub rel_off: u32,
    pub depth: u32,
    pub trust_short: bool,
    pub names: Vec<u8>,
    pub spans: Vec<walker::RawDirItem>,
}

/// Directory metadata forwarded to `lean_process_files` so remaining spans can be donated on demand.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LeanDirCtx<'a> {
    pub path_cstr: &'a [u8],
    pub rel: &'a [u8],
    pub rel_off: u32,
    pub depth: u32,
    pub trust_short: bool,
}

/// One item in the lean unsorted walker's work channel or per-worker LIFO stack.
#[derive(Clone, Debug)]
pub enum LeanWork {
    Dir(LeanDirJob),
    Files(LeanFileJob),
}

/// Shared worker output/stop state for the lean unsorted walker.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LeanOut {
    pub captured: Vec<u8>,
    pub errs: Vec<String>,
    pub epipe: bool,
    pub write_errno: i32,
}

/// Shared work channel, live/idle counters, and output handle for the lean unsorted walker.
#[derive()]
pub struct LeanPool {
    pub ch: sync::Channel<LeanWork>,
    pub live: AtomicUsize,
    pub idle: AtomicU32,
    pub stop: AtomicU32,
    pub out: sync::Mutex<LeanOut>,
}

/// Per-worker results merged by the lean unsorted walker.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LeanWorkerRes {
    pub totals: Totals,
    pub matched: bool,
    pub had_error: bool,
}

pub fn lean_finish(pool: &LeanPool) {
    if pool.live.fetch_sub(1, sync::Ordering::AcqRel) == 1 {
        pool.ch.close();
    }
}

pub fn lean_release_job(dig_mx: &sync::Mutex<walker::DigBank>, job: LeanDirJob) {
    if job.dig_id != 0 {
        walker::release_dig(dig_mx, job.dig_id);
    }
    let LeanDirJob { .. } = job;
}

pub fn lean_release_work(dig_mx: &sync::Mutex<walker::DigBank>, work: LeanWork) {
    match work {
        LeanWork::Dir(job) => {
            lean_release_job(dig_mx, job);
        }
        LeanWork::Files(job) => {
            let LeanFileJob { .. } = job;
        }
    }
}

pub fn lean_release_stack(dig_mx: &sync::Mutex<walker::DigBank>, local_stack: &mut Vec<LeanWork>) {
    while !local_stack.is_empty() {
        let it = match local_stack.pop() {
            Some(v) => v,
            None => {
                break;
            }
        };
        lean_release_work(dig_mx, it);
    }
}

pub fn lean_send_counted(
    pool: &LeanPool,
    dig_mx: &sync::Mutex<walker::DigBank>,
    work: LeanWork,
) -> bool {
    match pool.ch.send(work) {
        Ok(_) => true,
        Err(e) => {
            let back = match e {
                sync::SendError::Closed { item } => item,
                sync::SendError::Full { item } => item,
            };
            lean_release_work(dig_mx, back);
            let _ = pool.live.fetch_sub(1, sync::Ordering::AcqRel);
            false
        }
    }
}

pub fn lean_send_work(
    pool: &LeanPool,
    dig_mx: &sync::Mutex<walker::DigBank>,
    work: LeanWork,
) -> bool {
    let _ = pool.live.fetch_add(1, sync::Ordering::AcqRel);
    lean_send_counted(pool, dig_mx, work)
}

pub fn lean_donate_half(
    dig_mx: &sync::Mutex<walker::DigBank>,
    pool: &LeanPool,
    workers: usize,
    force: bool,
    local_stack: &mut Vec<LeanWork>,
) -> usize {
    let n = local_stack.len();
    if workers <= 1 || n == 0 {
        return 0;
    }
    if !force && pool.idle.load(sync::Ordering::Acquire) == 0 {
        return 0;
    }
    let give = n.div_ceil(2);
    let mut sent: usize = 0;
    for _i in 0..give {
        let it = match local_stack.pop() {
            Some(v) => v,
            None => {
                break;
            }
        };
        if lean_send_counted(pool, dig_mx, it) {
            sent += 1;
        }
    }
    sent
}

pub fn lean_publish_children(
    dig_mx: &sync::Mutex<walker::DigBank>,
    pool: &LeanPool,
    workers: usize,
    local_stack: &mut Vec<LeanWork>,
    items: &mut Vec<LeanWork>,
    force_global: bool,
) {
    let k = items.len();
    if k == 0 {
        return;
    }
    if pool.stop.load(sync::Ordering::Relaxed) != 0 {
        lean_release_stack(dig_mx, items);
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
            let _ = lean_send_counted(pool, dig_mx, it);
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

pub fn lean_send_file_chunk(
    pool: &LeanPool,
    dig_mx: &sync::Mutex<walker::DigBank>,
    dctx: LeanDirCtx<'_>,
    names: &[u8],
    spans: &[walker::RawDirItem],
    start_i: usize,
    end_i: usize,
) {
    let count = end_i - start_i;
    let mut cnames = Vec::with_capacity(count * 24);
    let mut cspans = Vec::with_capacity(count);
    for ci in start_i..end_i {
        let sp = spans[ci];
        let off = sp.off as usize;
        let len = sp.len as usize;
        let noff = cnames.len() as u32;
        cnames.extend_from_slice(&names[off..off + len]);
        cnames.push(0);
        cspans.push(walker::RawDirItem {
            off: noff,
            len: sp.len,
            kind: sp.kind,
            ino: sp.ino,
            meta: sp.meta,
        });
    }
    let fj = LeanFileJob {
        path_cstr: lean_copy_bytes(dctx.path_cstr),
        rel_off: dctx.rel_off,
        depth: dctx.depth,
        trust_short: dctx.trust_short,
        names: cnames,
        spans: cspans,
    };
    let _ = lean_send_work(pool, dig_mx, LeanWork::Files(fj));
}

pub fn lean_maybe_donate_files(
    cfg: LeanWalkCfg<'_>,
    dig_mx: &sync::Mutex<walker::DigBank>,
    pool: &LeanPool,
    dctx: LeanDirCtx<'_>,
    names: &[u8],
    spans: &[walker::RawDirItem],
    next_fi: usize,
    end: &mut usize,
    for_huge: bool,
    force_huge: bool,
    local_stack: &mut Vec<LeanWork>,
) {
    if cfg.workers <= 1 || pool.stop.load(sync::Ordering::Relaxed) != 0 {
        return;
    }
    let idle_n = pool.idle.load(sync::Ordering::Relaxed) as usize;
    if idle_n == 0 && !force_huge {
        return;
    }
    let donated_dirs = lean_donate_half(dig_mx, pool, cfg.workers, force_huge, local_stack);
    if *end <= next_fi {
        return;
    }
    let rem = *end - next_fi;
    if !for_huge {
        if idle_n <= donated_dirs || rem < 2 {
            return;
        }
        let rem_idle = idle_n - donated_dirs;
        let parts: usize = if rem < rem_idle + 1 {
            rem
        } else {
            rem_idle + 1
        };
        let keep = rem / parts;
        let keep_end = next_fi + (if keep == 0 { 1 } else { keep });
        let tail = *end - keep_end;
        let chunks: usize = if tail < rem_idle { tail } else { rem_idle };
        let mut cur = keep_end;
        for ci in 0..chunks {
            let left_chunks = chunks - ci;
            let take = (*end - cur).div_ceil(left_chunks);
            lean_send_file_chunk(pool, dig_mx, dctx, names, spans, cur, cur + take);
            cur += take;
        }
        *end = keep_end;
        return;
    }
    let want: usize = if idle_n > donated_dirs {
        idle_n - donated_dirs
    } else if force_huge {
        1
    } else {
        0
    };
    if want == 0 {
        return;
    }
    let chunks: usize = if rem < want { rem } else { want };
    let mut cur = next_fi;
    for ci in 0..chunks {
        let left_chunks = chunks - ci;
        let take = (*end - cur).div_ceil(left_chunks);
        lean_send_file_chunk(pool, dig_mx, dctx, names, spans, cur, cur + take);
        cur += take;
    }
    *end = next_fi;
}

pub fn lean_note_err(pool: &LeanPool, msg: String) {
    let _ = pool.out.with(|lo: &mut LeanOut| {
        lo.errs.push(msg);
        0
    });
}

pub fn lean_flush(pool: &LeanPool, cfg: LeanWalkCfg<'_>, out: &mut Vec<u8>) {
    if out.is_empty() {
        return;
    }
    let werr = pool.out.with(|lo: &mut LeanOut| {
        if lo.epipe || lo.write_errno != 0 {
            if lo.epipe { os::EPIPE } else { lo.write_errno }
        } else if matches!(cfg.sink_mode, SinkMode::Buffer) {
            lo.captured.extend_from_slice(&out[..]);
            0
        } else {
            let ec = match (|| -> Result<i32, os::Errno> {
                os::write_raw_all(1, &out[..])?;
                Ok(0)
            })() {
                Ok(v) => v,
                Err(os::Errno { code }) => code,
            };
            if ec != 0 {
                if ec == os::EPIPE {
                    lo.epipe = true;
                } else {
                    lo.write_errno = ec;
                }
            }
            ec
        }
    });
    out.clear();
    if out.capacity() > FLUSH_COALESCE_BYTES {
        *out = Vec::new();
    }
    if werr != 0 {
        pool.stop.store(1, sync::Ordering::Release);
        pool.ch.close();
    }
}

pub fn lean_make_child_dir(
    parent: &[u8],
    parent_rel_off: u32,
    parent_depth: u32,
    leaf: &[u8],
    dig_id: usize,
) -> LeanDirJob {
    let plen: usize = if !parent.is_empty() {
        parent.len() - 1
    } else {
        0
    };
    let pv = &parent[..plen];
    let flavor = path::host_flavor();
    let need_sep = needs_path_sep_in(flavor, pv);
    let mut out = Vec::with_capacity(plen + (if need_sep { 1 } else { 0 }) + leaf.len() + 1);
    out.extend_from_slice(pv);
    if need_sep {
        out.push(path_sep_for(flavor));
    }
    let leaf_off = out.len() as u32;
    out.extend_from_slice(leaf);
    out.push(0);
    let child_rel_off: u32 = if parent_depth == 0 {
        leaf_off
    } else {
        parent_rel_off
    };
    LeanDirJob {
        path_cstr: out,
        rel_off: child_rel_off,
        depth: parent_depth + 1,
        dig_id,
    }
}

pub fn lean_copy_bytes(src: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(src.len());
    out.extend_from_slice(src);
    out
}

pub fn lean_process_files(
    cfg: LeanWalkCfg<'_>,
    dig_mx: &sync::Mutex<walker::DigBank>,
    dir: &os::DirFd,
    dctx: LeanDirCtx<'_>,
    names: &[u8],
    spans: &[walker::RawDirItem],
    pool: &LeanPool,
    thresh: usize,
    local_stack: &mut Vec<LeanWork>,
    shown_buf: &mut Vec<u8>,
    scratch: &mut Vec<u8>,
    out: &mut Vec<u8>,
    ctx: &mut Ctx,
    log: &mut FragmentLog,
    totals: &mut Totals,
    matched: &mut bool,
    had_error: &mut bool,
) {
    let shape = cfg.shape;
    let fcfg = WalkFileCfg {
        color: cfg.color,
        shape,
        early_64k: cfg.early_64k,
        sink_mode: SinkMode::Buffer,
        expect_reg: false,
        trust_short: false,
        allow_mmap: false,
    };
    format_shown_dir_into(shown_buf, cfg.shown_prefix, dctx.rel);
    let prefix_len = shown_buf.len();
    let mut fi: usize = 0;
    let mut end = spans.len();
    while fi < end {
        if pool.stop.load(sync::Ordering::Relaxed) != 0 {
            break;
        }
        if cfg.workers > 1 && pool.idle.load(sync::Ordering::Relaxed) > 0 {
            lean_maybe_donate_files(
                cfg,
                dig_mx,
                pool,
                dctx,
                names,
                spans,
                fi,
                &mut end,
                false,
                false,
                local_stack,
            );
        }
        let sp = spans[fi];
        let off = sp.off as usize;
        let len = sp.len as usize;
        shown_buf.truncate(prefix_len);
        shown_buf.extend_from_slice(&names[off..off + len]);
        let step = par_walked_step(
            dir,
            names,
            off,
            len,
            shown_buf,
            cfg.opts,
            cfg.engine,
            fcfg,
            dctx.trust_short && matches!(sp.kind, sys::FileKind::File),
            b"",
            scratch,
            out,
            ctx,
            log,
        );
        let res = match step {
            WalkFileStep::Done { res: r } => r,
            WalkFileStep::Huge { fd: hfd, size, .. } => {
                if cfg.workers > 1 {
                    let force_huge = size >= PAR_HUGE_MIN;
                    if force_huge || pool.idle.load(sync::Ordering::Relaxed) > 0 {
                        lean_maybe_donate_files(
                            cfg,
                            dig_mx,
                            pool,
                            dctx,
                            names,
                            spans,
                            fi + 1,
                            &mut end,
                            true,
                            force_huge,
                            local_stack,
                        );
                    }
                }
                let r = match (|| -> Result<Result<FileHit, i32>, SearchError> {
                    let shown_v = &shown_buf[..];
                    let paint = make_paint(shown_v, cfg.opts, cfg.color, shape);
                    let mapped: Option<FileHit> = if cfg.opts.walk_mmap {
                        try_search_walked_huge_mapped(
                            shown_v,
                            cfg.opts,
                            cfg.engine,
                            &hfd,
                            size,
                            scratch,
                            out,
                            ctx,
                            &paint,
                            shape,
                            SinkMode::Buffer,
                        )?
                    } else {
                        None
                    };
                    match mapped {
                        Some(hit) => Ok(Ok(hit)),
                        None => Ok(Ok(huge_search_serial(
                            shown_v,
                            cfg.opts,
                            cfg.engine,
                            scratch,
                            out,
                            ctx,
                            &paint,
                            shape,
                            &hfd,
                            size,
                            PathOrigin::Walked,
                            CHUNK,
                            SinkMode::Buffer,
                        )?)),
                    }
                })() {
                    Ok(v) => v,
                    Err(SearchError::Errno(os::Errno { code })) => Err(code),
                    Err(SearchError::NotFound(NotFound)) => Err(os::EINVAL),
                };
                shrink_scratch_if_large(scratch);
                r
            }
        };
        match res {
            Err(code) => {
                if code == os::EPIPE {
                    pool.stop.store(1, sync::Ordering::Release);
                    pool.ch.close();
                    break;
                }
                *had_error = true;
                if !cfg.opts.no_messages {
                    lean_note_err(pool, fmt_errno_msg(&shown_buf[..], code));
                }
            }
            Ok(hit) => {
                if record_hit(totals, hit) {
                    *matched = true;
                }
            }
        }
        if out.len() >= thresh {
            lean_flush(pool, cfg, out);
        }
        fi += 1;
    }
}

pub fn run_lean_worker(
    cfg: LeanWalkCfg<'_>,
    dig_mx: &sync::Mutex<walker::DigBank>,
    pool: &LeanPool,
) -> LeanWorkerRes {
    let mut dent_buf = Vec::new();
    let mut names = Vec::new();
    let mut spans: Vec<walker::RawDirItem> = Vec::new();
    let mut kept_dirs: Vec<walker::RawDirItem> = Vec::new();
    let mut kept_files: Vec<walker::RawDirItem> = Vec::new();
    let mut children: Vec<LeanWork> = Vec::new();
    let mut local_stack: Vec<LeanWork> = Vec::new();
    let mut ig_scratch = walker::EntryScratch::new();
    let mut glob_scratch = walker::EntryScratch::new();
    let mut shown_buf = Vec::with_capacity(256);
    let mut scratch = Vec::with_capacity(READ_BLOCK);
    let mut out = Vec::new();
    let mut ctx = Ctx::new(cfg.opts.before, cfg.opts.after);
    let mut log = FragmentLog::default();
    let mut totals = Totals::default();
    let mut matched = false;
    let mut had_error = false;
    let thresh: usize = if matches!(cfg.sink_mode, SinkMode::LineFlush) {
        1
    } else {
        cfg.flush_cap
    };
    loop {
        if pool.stop.load(sync::Ordering::Relaxed) != 0 {
            lean_release_stack(dig_mx, &mut local_stack);
            pool.ch.close();
            break;
        }
        let _ = lean_donate_half(dig_mx, pool, cfg.workers, false, &mut local_stack);
        let work = if !local_stack.is_empty() {
            match local_stack.pop() {
                Some(v) => v,
                None => {
                    break;
                }
            }
        } else {
            if cfg.workers > 1 {
                let _ = pool.idle.fetch_add(1, sync::Ordering::AcqRel);
            }
            let recv_opt: Option<LeanWork> = pool.ch.recv().ok();
            if cfg.workers > 1 {
                let _ = pool.idle.fetch_sub(1, sync::Ordering::AcqRel);
            }
            match recv_opt {
                Some(j) => j,
                None => {
                    break;
                }
            }
        };
        if pool.stop.load(sync::Ordering::Relaxed) != 0 {
            lean_release_work(dig_mx, work);
            lean_release_stack(dig_mx, &mut local_stack);
            pool.ch.close();
            break;
        }
        match work {
            LeanWork::Dir(job) => {
                let path_len: usize = if !job.path_cstr.is_empty() {
                    job.path_cstr.len() - 1
                } else {
                    0
                };
                let ro = job.rel_off as usize;
                let opened = match (|| -> Result<Result<os::DirFd, i32>, os::Errno> {
                    Ok(Ok(open_dir_cstr(&job.path_cstr, job.depth == 0)?))
                })() {
                    Ok(v) => v,
                    Err(os::Errno { code }) => Err(code),
                };
                match opened {
                    Err(code) => {
                        had_error = true;
                        if job.dig_id != 0 {
                            walker::release_dig(dig_mx, job.dig_id);
                        }
                        if !cfg.opts.no_messages {
                            lean_note_err(
                                pool,
                                fmt_errno_msg(
                                    from_utf8_lossy(&job.path_cstr[..path_len]).as_bytes(),
                                    code,
                                ),
                            );
                        }
                        if pool.stop.load(sync::Ordering::Relaxed) == 0 {
                            lean_finish(pool);
                        } else {
                            lean_release_stack(dig_mx, &mut local_stack);
                            break;
                        }
                        continue;
                    }
                    Ok(dir) => {
                        let dots_res =
                            match (|| -> Result<Result<walker::DirMeta, i32>, os::Errno> {
                                Ok(Ok(bgrep_list_dir_raw(
                                    &dir,
                                    cfg.opts,
                                    ListCfg {
                                        has_excludes: false,
                                        sort_entries: false,
                                    },
                                    &mut dent_buf,
                                    &mut names,
                                    &mut spans,
                                )?))
                            })() {
                                Ok(v) => v,
                                Err(os::Errno { code }) => Err(code),
                            };
                        let dots_opt: Option<walker::DirMeta> = match dots_res {
                            Err(code) => {
                                had_error = true;
                                if job.dig_id != 0 {
                                    walker::release_dig(dig_mx, job.dig_id);
                                }
                                if !cfg.opts.no_messages {
                                    lean_note_err(
                                        pool,
                                        fmt_errno_msg(
                                            from_utf8_lossy(&job.path_cstr[..path_len]).as_bytes(),
                                            code,
                                        ),
                                    );
                                }
                                None
                            }
                            Ok(d) => Some(d),
                        };
                        if let Some(dots) = dots_opt {
                            kept_dirs.clear();
                            kept_files.clear();
                            children.clear();
                            let rel_v = if path_len > ro {
                                &job.path_cstr[ro..path_len]
                            } else {
                                &job.path_cstr[..0]
                            };
                            let mut sub_dig: usize = 0;
                            if cfg.opts.no_ignore {
                                for si in 0..spans.len() {
                                    let sp = spans[si];
                                    if matches!(sp.kind, sys::FileKind::Dir) {
                                        kept_dirs.push(sp);
                                    } else if matches!(sp.kind, sys::FileKind::File) {
                                        kept_files.push(sp);
                                    }
                                }
                            } else {
                                let mut dig = walker::resolve_dig(dig_mx, job.dig_id);
                                let dir_is_clean = dots.local_git.is_none()
                                    && !dots.has_gitignore
                                    && !dots.has_ignore
                                    && !dots.has_rgignore
                                    && !dots.has_fdignore;
                                if job.depth > 0 && !dir_is_clean {
                                    let mut werrs: Vec<String> = Vec::new();
                                    let _ = dig.extend_in_dir_options(
                                        &dir,
                                        &job.path_cstr[..path_len],
                                        rel_v,
                                        &dots,
                                        gitignore_policy(cfg.opts),
                                        &ignore_opts(cfg.opts),
                                        &mut werrs,
                                    );
                                    resolve_walk_errors(&mut werrs);
                                    if !werrs.is_empty() {
                                        had_error = true;
                                        if !cfg.opts.no_messages {
                                            for bad in &werrs {
                                                lean_note_err(pool, fmt_walk_err(bad));
                                            }
                                        }
                                    }
                                }
                                for si in 0..spans.len() {
                                    let sp = spans[si];
                                    let off = sp.off as usize;
                                    let len = sp.len as usize;
                                    let leaf = &names[off..off + len];
                                    let keep = keep_dir_entry(
                                        cfg.opts,
                                        &[],
                                        cfg.root_ig,
                                        &dig,
                                        rel_v,
                                        rel_v,
                                        leaf,
                                        sp,
                                        &mut ig_scratch,
                                        &mut glob_scratch,
                                    );
                                    if keep {
                                        if matches!(sp.kind, sys::FileKind::Dir) {
                                            kept_dirs.push(sp);
                                        } else {
                                            kept_files.push(sp);
                                        }
                                    }
                                }
                                if !kept_dirs.is_empty()
                                    && !(job.depth > 0 && job.dig_id == 0 && dir_is_clean)
                                {
                                    sub_dig = walker::publish_dig(dig_mx, dig, kept_dirs.len());
                                } else {
                                    let _ = dig;
                                }
                            }
                            for di in 0..kept_dirs.len() {
                                let sp = kept_dirs[di];
                                let off = sp.off as usize;
                                let len = sp.len as usize;
                                let leaf = &names[off..off + len];
                                children.push(LeanWork::Dir(lean_make_child_dir(
                                    &job.path_cstr,
                                    job.rel_off,
                                    job.depth,
                                    leaf,
                                    sub_dig,
                                )));
                            }
                            lean_publish_children(
                                dig_mx,
                                pool,
                                cfg.workers,
                                &mut local_stack,
                                &mut children,
                                job.depth <= 1,
                            );
                            if !kept_files.is_empty()
                                && pool.stop.load(sync::Ordering::Relaxed) == 0
                            {
                                let trust_short = lean_trusts_short_eof(&dir, cfg.opts.follow);
                                let dctx = LeanDirCtx {
                                    path_cstr: &job.path_cstr[..],
                                    rel: rel_v,
                                    rel_off: if job.depth == 0 {
                                        path_len as u32
                                    } else {
                                        job.rel_off
                                    },
                                    depth: job.depth,
                                    trust_short,
                                };
                                if job.depth == 0
                                    && kept_dirs.is_empty()
                                    && cfg.workers > 1
                                    && kept_files.len() > 1
                                    && kept_files.len() <= PAR_BATCH_FILES
                                    && flat_dir_wants_par(&dir, &names, &kept_files[..], cfg.opts)
                                {
                                    let ordered = sort_spans_desc_by_size(
                                        &dir,
                                        &names,
                                        &kept_files[..],
                                        cfg.opts,
                                    );
                                    for ki in 1..ordered.len() {
                                        lean_send_file_chunk(
                                            pool,
                                            dig_mx,
                                            dctx,
                                            &names[..],
                                            &ordered[..],
                                            ki,
                                            ki + 1,
                                        );
                                    }
                                    lean_process_files(
                                        cfg,
                                        dig_mx,
                                        &dir,
                                        dctx,
                                        &names,
                                        &ordered[..1],
                                        pool,
                                        thresh,
                                        &mut local_stack,
                                        &mut shown_buf,
                                        &mut scratch,
                                        &mut out,
                                        &mut ctx,
                                        &mut log,
                                        &mut totals,
                                        &mut matched,
                                        &mut had_error,
                                    );
                                } else {
                                    lean_process_files(
                                        cfg,
                                        dig_mx,
                                        &dir,
                                        dctx,
                                        &names,
                                        &kept_files[..],
                                        pool,
                                        thresh,
                                        &mut local_stack,
                                        &mut shown_buf,
                                        &mut scratch,
                                        &mut out,
                                        &mut ctx,
                                        &mut log,
                                        &mut totals,
                                        &mut matched,
                                        &mut had_error,
                                    );
                                }
                            }
                        }
                        if pool.stop.load(sync::Ordering::Relaxed) == 0 {
                            lean_finish(pool);
                        } else {
                            lean_release_stack(dig_mx, &mut local_stack);
                            break;
                        }
                    }
                }
            }
            LeanWork::Files(job) => {
                let path_len: usize = if !job.path_cstr.is_empty() {
                    job.path_cstr.len() - 1
                } else {
                    0
                };
                let ro = job.rel_off as usize;
                let opened = match (|| -> Result<Result<os::DirFd, i32>, os::Errno> {
                    Ok(Ok(open_dir_cstr(&job.path_cstr, job.depth == 0)?))
                })() {
                    Ok(v) => v,
                    Err(os::Errno { code }) => Err(code),
                };
                match opened {
                    Err(code) => {
                        had_error = true;
                        if !cfg.opts.no_messages {
                            lean_note_err(
                                pool,
                                fmt_errno_msg(
                                    from_utf8_lossy(&job.path_cstr[..path_len]).as_bytes(),
                                    code,
                                ),
                            );
                        }
                        if pool.stop.load(sync::Ordering::Relaxed) == 0 {
                            lean_finish(pool);
                        } else {
                            lean_release_stack(dig_mx, &mut local_stack);
                            break;
                        }
                    }
                    Ok(dir) => {
                        let rel_v = if path_len > ro {
                            &job.path_cstr[ro..path_len]
                        } else {
                            &job.path_cstr[..0]
                        };
                        let dctx = LeanDirCtx {
                            path_cstr: &job.path_cstr[..],
                            rel: rel_v,
                            rel_off: job.rel_off,
                            depth: job.depth,
                            trust_short: job.trust_short,
                        };
                        lean_process_files(
                            cfg,
                            dig_mx,
                            &dir,
                            dctx,
                            &job.names,
                            &job.spans[..],
                            pool,
                            thresh,
                            &mut local_stack,
                            &mut shown_buf,
                            &mut scratch,
                            &mut out,
                            &mut ctx,
                            &mut log,
                            &mut totals,
                            &mut matched,
                            &mut had_error,
                        );
                        if pool.stop.load(sync::Ordering::Relaxed) == 0 {
                            lean_finish(pool);
                        } else {
                            lean_release_stack(dig_mx, &mut local_stack);
                            break;
                        }
                    }
                }
            }
        }
    }
    lean_release_stack(dig_mx, &mut local_stack);
    lean_flush(pool, cfg, &mut out);
    LeanWorkerRes {
        totals,
        matched,
        had_error,
    }
}

/// Fast unordered parallel walk for the common direct-human, small-file shape.
/// Each worker keeps a private LIFO stack and donates queued directories or remaining file spans
/// (and remaining siblings before streaming a huge file) when peer workers are idle, avoiding both
/// global-channel lock traffic and BFS tail stragglers on deep heavy directories.
pub fn par_walk_direct_unsorted(
    root_path: &[u8],
    shown_prefix: &[u8],
    root_ig: &walker::RootIgnore,
    root_dig: walker::DirIgnore,
    opts: &Options,
    engine: &Engine,
    color: bool,
    workers: usize,
    flush_cap: usize,
    sink_mode: SinkMode,
    init_had_error: bool,
    totals: &mut Totals,
    sink: &mut Vec<u8>,
) -> Result<ParDirOutcome, os::Errno> {
    let shape = file_shape(opts);
    let cfg = LeanWalkCfg {
        opts,
        engine,
        color,
        shape,
        early_64k: is_early_stream(opts, shape),
        workers,
        flush_cap,
        sink_mode,
        shown_prefix,
        root_ig,
    };
    let dig_mx = sync::Mutex::new(walker::DigBank::new());
    let root_dig_id: usize = if opts.no_ignore {
        let _ = root_dig;
        0
    } else {
        walker::publish_dig(&dig_mx, root_dig, 1)
    };
    let work_ch = sync::Channel::unbounded();
    let seed_cstr = make_cstr_bytes(root_path);
    let seed_len: usize = if !seed_cstr.is_empty() {
        seed_cstr.len() - 1
    } else {
        0
    };
    let seed = LeanDirJob {
        path_cstr: seed_cstr,
        rel_off: seed_len as u32,
        depth: 0,
        dig_id: root_dig_id,
    };
    let _ = work_ch.send(LeanWork::Dir(seed));
    let live = AtomicUsize::new(1);
    let idle = AtomicU32::new(0);
    let stop = AtomicU32::new(0);
    let out_mx = sync::Mutex::new(LeanOut {
        captured: Vec::new(),
        errs: Vec::new(),
        epipe: false,
        write_errno: 0,
    });
    let pool = LeanPool {
        ch: work_ch,
        live,
        idle,
        stop,
        out: out_mx,
    };
    let n_w: usize = if workers > 1 { workers } else { 1 };
    let w_outs = tasks::run_workers(n_w, |_wi| run_lean_worker(cfg, &dig_mx, &pool));
    let LeanPool {
        ch: work_ch,
        live,
        idle,
        stop,
        out: out_mx,
    } = pool;
    let mut rest = work_ch.into_vec();
    while !rest.is_empty() {
        let gone = match rest.pop() {
            Some(v) => v,
            None => {
                break;
            }
        };
        lean_release_work(&dig_mx, gone);
    }
    let _bank = dig_mx.into_inner();
    let _ = live.into_inner();
    let _ = idle.into_inner();
    let _ = stop.into_inner();
    let lo = out_mx.into_inner();
    if lo.write_errno != 0 {
        return Err(os::Errno {
            code: lo.write_errno,
        });
    }
    if lo.epipe {
        return Err(os::Errno { code: os::EPIPE });
    }
    for msg in &lo.errs {
        sys::Stdio::eprintln(msg);
    }
    if matches!(sink_mode, SinkMode::Buffer) && !lo.captured.is_empty() {
        sink.extend_from_slice(&lo.captured[..]);
    }
    let mut matched = false;
    let mut had_error = init_had_error;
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

/// Production entry point using `default_reorder_caps()` with a zero-copy mmap'd fragment cache view.
pub fn par_search_dir_cached(
    root_path: &[u8],
    prefix_mode: RootPrefix,
    global_ignore: Option<&Vec<u8>>,
    excludes: &[walker::Glob],
    opts: &Options,
    engine: &Engine,
    color: bool,
    workers: usize,
    sink_mode: SinkMode,
    frag_bytes: &[u8],
    totals: &mut Totals,
    sink: &mut Vec<u8>,
    ctx: &mut Ctx,
) -> Result<ParDirOutcome, os::Errno> {
    par_search_dir_inner(
        root_path,
        prefix_mode,
        global_ignore,
        excludes,
        opts,
        engine,
        color,
        workers,
        default_reorder_caps(),
        sink_mode,
        frag_bytes,
        totals,
        sink,
        ctx,
    )
}

/// Production entry point using `default_reorder_caps()`.
pub fn par_search_dir(
    root_path: &[u8],
    prefix_mode: RootPrefix,
    global_ignore: Option<&Vec<u8>>,
    excludes: &[walker::Glob],
    opts: &Options,
    engine: &Engine,
    color: bool,
    workers: usize,
    sink_mode: SinkMode,
    totals: &mut Totals,
    sink: &mut Vec<u8>,
    ctx: &mut Ctx,
) -> Result<ParDirOutcome, os::Errno> {
    par_search_dir_with_caps(
        root_path,
        prefix_mode,
        global_ignore,
        excludes,
        opts,
        engine,
        color,
        workers,
        default_reorder_caps(),
        sink_mode,
        totals,
        sink,
        ctx,
    )
}
