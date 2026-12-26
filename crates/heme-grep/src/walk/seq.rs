//! Shared walked-file matcher (`search_walked_in_dir`) and zero-lock `-j 1` sequential tree walk
//! built on `std.os.DirCursor`, `std.os.DirFd.open_path_bytes`, and `DirFd.open_file_at_in`.
use crate::*;

/// Bundled per-walk file-matching configuration (avoids positional `bool` flag parameters).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WalkFileCfg {
    pub color: bool,
    pub shape: Shape,
    pub early_64k: bool,
    pub sink_mode: SinkMode,
    pub expect_reg: bool,
    pub trust_short: bool,
    pub allow_mmap: bool,
}

/// Bundled sequential walk flags.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SeqCfg {
    pub in_repo: bool,
    pub color: bool,
    pub sort_entries: bool,
    pub sink_mode: SinkMode,
}

/// Outcome of `search_walked_in_dir`: either finished (`Done`) or deferred `Load.Huge` fd.
#[derive(Debug)]
pub enum WalkFileStep {
    Done {
        res: Result<FileHit, i32>,
    },
    Huge {
        fd: os::Fd,
        size: usize,
        key: Option<FragmentKey>,
        existing_pos: usize,
    },
}

pub fn stream_64k_in_dir(
    dir: &os::DirFd,
    names: &[u8],
    off: usize,
    len: usize,
    shown: &[u8],
    opts: &Options,
    engine: &Engine,
    fcfg: WalkFileCfg,
    scratch: &mut Vec<u8>,
    out: &mut Vec<u8>,
    ctx: &mut Ctx,
) -> Result<FileHit, i32> {
    match (|| -> Result<Result<FileHit, i32>, SearchError> {
        let fd = dir.open_file_at_in(names, off, len)?;

        if scratch.capacity() > READ_BLOCK {
            *scratch = Vec::with_capacity(READ_BLOCK);
        } else {
            scratch.clear();
        }
        let paint = make_paint(shown, opts, fcfg.color, fcfg.shape);
        let known_sz: usize;
        if fcfg.allow_mmap
            && fcfg.expect_reg
            && os::linux()
            && opts.walk_mmap
            && !opts.binary
            && !opts.null_data
            && !opts.multiline
            && opts.fragments.is_none()
            && is_count_only(opts)
            && (matches!(opts.encoding, Encoding::Auto) || matches!(opts.encoding, Encoding::None))
            && ((|| -> Result<bool, os::Errno> {
                let _ = fd.lseek(0, os::SEEK_CUR)?;
                Ok(true)
            })()
            .unwrap_or(false))
        {
            if scratch.capacity() < READ_BLOCK {
                *scratch = Vec::with_capacity(READ_BLOCK);
            }
            let got = os::read_from_fd(scratch, &fd, READ_BLOCK)?;
            let has_bom = matches!(opts.encoding, Encoding::Auto)
                && !matches!(detect_bom(&scratch[..]), BomKind::None);
            let has_nul = !opts.text && got > 0 && find_nul_range(&scratch[..], 0, got) < got;
            if has_bom || has_nul {
                scratch.clear();
                let _ = fd.lseek(0, os::SEEK_SET)?;
            } else if got == READ_BLOCK {
                let cut = last_line_end(&scratch[..], 0);
                let early_hit =
                    cut > 0 && count_part(&scratch[..cut], opts, engine, file_limit(opts))? > 0;
                if !early_hit {
                    known_sz = os::regular_file_size(&fd);
                    if (HUGE..=WALK_MMAP_MAX).contains(&known_sz)
                        && let Some(hit) = try_search_walked_huge_mapped(
                            shown,
                            opts,
                            engine,
                            &fd,
                            known_sz,
                            scratch,
                            out,
                            ctx,
                            &paint,
                            fcfg.shape,
                            fcfg.sink_mode,
                        )?
                    {
                        return Ok(Ok(hit));
                    }
                }
            }
        }
        let late_size: usize = if late_nul_named(opts, PathOrigin::Walked) {
            os::regular_file_size(&fd)
        } else {
            0
        };
        Ok(Ok(huge_search_serial(
            shown,
            opts,
            engine,
            scratch,
            out,
            ctx,
            &paint,
            fcfg.shape,
            &fd,
            late_size,
            PathOrigin::Walked,
            READ_BLOCK,
            fcfg.sink_mode,
        )?))
    })() {
        Ok(v) => v,
        Err(SearchError::Errno(os::Errno { code })) => Err(code),
        Err(SearchError::NotFound(NotFound)) => Err(os::EINVAL),
    }
}

/// Shared walked-file reader/matcher opening `names[off..off + len]` (NUL-terminated) directly via
/// `dir.open_file_at_in`. Handles `early_64k`, `Binary`, `Whole`, and `HugeBom` in one place.
#[derive(Debug)]
pub enum WalkLoaded {
    Whole,
    Step { step: WalkFileStep },
}

pub fn load_walked_in_dir(
    dir: &os::DirFd,
    names: &[u8],
    off: usize,
    len: usize,
    shown: &[u8],
    opts: &Options,
    engine: &Engine,
    fcfg: WalkFileCfg,
    frag_bytes: &[u8],
    scratch: &mut Vec<u8>,
    out: &mut Vec<u8>,
    ctx: &mut Ctx,
    log: &mut FragmentLog,
) -> WalkLoaded {
    let mut learn = false;
    let mut existing_pos: usize = 0;
    if let Some(c) = &opts.fragments {
        match probe_fragments(c, frag_bytes, dir, names, off, len) {
            FragmentProbe::Skip => {
                return WalkLoaded::Step {
                    step: WalkFileStep::Done { res: Ok(no_hit()) },
                };
            }
            FragmentProbe::Search => {}
            FragmentProbe::Learn { existing_pos: ep } => {
                learn = true;
                existing_pos = ep;
            }
        }
    }
    let mut key: Option<FragmentKey> = None;
    let loaded = if learn {
        let fd = match dir.open_file_at_in(names, off, len) {
            Ok(v) => v,
            Err(os::Errno { code }) => {
                return WalkLoaded::Step {
                    step: WalkFileStep::Done { res: Err(code) },
                };
            }
        };
        let mut policy = read_policy(opts);
        policy.expect_reg = fcfg.expect_reg;
        if let Some(c) = &opts.fragments {
            if let Ok(st) = fd.fstat() {
                key = fragment_key(c, st);
            }
            if let Some(k) = key {
                policy.known_size = Some(k.size as usize);
            }
        }
        read_lean_fd64(fd, scratch, policy, WALKED_WHOLE_MAX)
    } else {
        let mut policy = read_policy(opts);
        policy.expect_reg = fcfg.expect_reg;
        lean_read_in_dir(
            dir,
            names,
            off,
            len,
            scratch,
            policy,
            fcfg.trust_short && fcfg.expect_reg,
        )
    };
    match loaded {
        Load::Failed { code } => WalkLoaded::Step {
            step: WalkFileStep::Done { res: Err(code) },
        },
        Load::Binary {
            at,
            stream,
            peek_len,
        } => {
            let can_stream = stream || at >= READ_BLOCK;
            // No complete line within an unstripped BOM_PEEK before the NUL: skip reopening.
            if !can_stream
                && !opts.binary
                && !matches!(opts.mode, Mode::FilesWithoutMatch)
                && (at < peek_len || line_begin(&scratch[..], peek_len) == 0)
            {
                if let Some(k) = key
                    && let Some(c) = &opts.fragments
                {
                    learn_fragment_row(c, frag_bytes, log, k, existing_pos, &scratch[..], true);
                }
                return WalkLoaded::Step {
                    step: WalkFileStep::Done { res: Ok(no_hit()) },
                };
            }
            let late_nul = at >= READ_BLOCK && late_nul_named(opts, PathOrigin::Walked);
            let r = if late_nul {
                stream_64k_in_dir(
                    dir, names, off, len, shown, opts, engine, fcfg, scratch, out, ctx,
                )
            } else if opts.binary {
                if can_stream && !binary_scans_full(opts) {
                    stream_64k_in_dir(
                        dir, names, off, len, shown, opts, engine, fcfg, scratch, out, ctx,
                    )
                } else {
                    match (|| -> Result<Result<FileHit, i32>, SearchError> {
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
                    }
                }
            } else if matches!(opts.mode, Mode::List) && opts.invert {
                Ok(no_hit())
            } else if matches!(opts.mode, Mode::FilesWithoutMatch) {
                Ok(skipped_binary_hit(opts))
            } else if can_stream {
                stream_64k_in_dir(
                    dir, names, off, len, shown, opts, engine, fcfg, scratch, out, ctx,
                )
            } else if reports_walked_binary_prefix(opts, at, peek_len) {
                match (|| -> Result<Result<FileHit, i32>, SearchError> {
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
                }
            } else {
                Ok(no_hit())
            };
            WalkLoaded::Step {
                step: WalkFileStep::Done { res: r },
            }
        }
        Load::Whole => {
            if let Some(k) = key
                && let Some(c) = &opts.fragments
            {
                learn_fragment_row(c, frag_bytes, log, k, existing_pos, &scratch[..], false);
            }
            WalkLoaded::Whole
        }
        Load::Huge { fd: hfd, size } => WalkLoaded::Step {
            step: WalkFileStep::Huge {
                fd: hfd,
                size,
                key,
                existing_pos,
            },
        },
        Load::HugeBom { fd: bfd, size, tc } => {
            let paint = make_paint(shown, opts, fcfg.color, fcfg.shape);
            let r = match (|| -> Result<Result<FileHit, i32>, SearchError> {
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
            WalkLoaded::Step {
                step: WalkFileStep::Done { res: r },
            }
        }
    }
}

pub fn finish_walked_huge(
    shown: &[u8],
    opts: &Options,
    engine: &Engine,
    fcfg: WalkFileCfg,
    frag_bytes: &[u8],
    hfd: os::Fd,
    size: usize,
    key: Option<FragmentKey>,
    existing_pos: usize,
    scratch: &mut Vec<u8>,
    out: &mut Vec<u8>,
    ctx: &mut Ctx,
    log: &mut FragmentLog,
) -> Result<FileHit, i32> {
    let paint = make_paint(shown, opts, fcfg.color, fcfg.shape);
    let mut acc = if key.is_some() {
        if let Some(c) = &opts.fragments {
            FragmentAccum::begin(c, frag_bytes, existing_pos)
        } else {
            FragmentAccum::default()
        }
    } else {
        FragmentAccum::default()
    };
    match (|| -> Result<Result<FileHit, i32>, SearchError> {
        let mapped: Option<FileHit> = if fcfg.allow_mmap && key.is_none() {
            try_search_walked_huge_mapped(
                shown,
                opts,
                engine,
                &hfd,
                size,
                scratch,
                out,
                ctx,
                &paint,
                fcfg.shape,
                fcfg.sink_mode,
            )?
        } else {
            None
        };
        match mapped {
            Some(hit) => Ok(Ok(hit)),
            None => Ok(Ok(huge_search_serial_learn(
                shown,
                opts,
                engine,
                scratch,
                out,
                ctx,
                &paint,
                fcfg.shape,
                &hfd,
                size,
                PathOrigin::Walked,
                CHUNK,
                fcfg.sink_mode,
                &mut acc,
                key,
                log,
            )?)),
        }
    })() {
        Ok(v) => v,
        Err(SearchError::Errno(os::Errno { code })) => Err(code),
        Err(SearchError::NotFound(NotFound)) => Err(os::EINVAL),
    }
}

pub fn search_walked_in_dir(
    dir: &os::DirFd,
    names: &[u8],
    off: usize,
    len: usize,
    shown: &[u8],
    opts: &Options,
    engine: &Engine,
    fcfg: WalkFileCfg,
    frag_bytes: &[u8],
    scratch: &mut Vec<u8>,
    out: &mut Vec<u8>,
    ctx: &mut Ctx,
    log: &mut FragmentLog,
) -> WalkFileStep {
    if matches!(fcfg.shape, Shape::Context) {
        ctx.begin_file();
    }
    // `-z`: a compressed file (by case-insensitive suffix, or by magic in its first bytes) decodes
    // into the same streaming search every walker already shares. A tool-only format runs its tool
    // through the process layer this worker provides for the call, so a walked `.bz2` decodes too.
    if opts.search_zip {
        let entry_name = &names[off..off + len];
        if zip_dir_file_is_compressed(dir, names, off, len, entry_name) {
            let r = match (|| -> Result<Result<FileHit, i32>, SearchError> {
                let fd = dir.open_file_at_in(names, off, len)?;

                Ok({
                    Ok(search_compressed_in_dir(
                        shown,
                        entry_name,
                        opts,
                        engine,
                        fcfg.color,
                        fcfg.shape,
                        &fd,
                        out,
                        ctx,
                        fcfg.sink_mode,
                    )?)
                })
            })() {
                Ok(v) => v,
                Err(SearchError::Errno(os::Errno { code })) => Err(code),
                Err(SearchError::NotFound(NotFound)) => Err(os::EINVAL),
            };
            return WalkFileStep::Done { res: r };
        }
    }
    // `--null-data` records end at NUL and may hold newlines, so a walked file streams record by
    // record at every size: the serial loop holds an unterminated record in `carry` and hands each
    // finished one to the record-aware scan, so a NUL run or a multi-gigabyte file never reads whole.
    if opts.null_data {
        let r = match (|| -> Result<Result<FileHit, i32>, SearchError> {
            let fd = dir.open_file_at_in(names, off, len)?;

            // A record's NUL is a terminator, never a binary marker; `\r` means nothing across records.
            let mut o = copy_options(opts);
            o.crlf = false;
            o.text = true;
            scratch.clear();
            let paint = make_paint(shown, &o, fcfg.color, fcfg.shape);
            Ok(Ok(huge_search_serial(
                shown,
                &o,
                engine,
                scratch,
                out,
                ctx,
                &paint,
                fcfg.shape,
                &fd,
                os::regular_file_size(&fd),
                PathOrigin::Walked,
                CHUNK,
                fcfg.sink_mode,
            )?))
        })() {
            Ok(v) => v,
            Err(SearchError::Errno(os::Errno { code })) => Err(code),
            Err(SearchError::NotFound(NotFound)) => Err(os::EINVAL),
        };
        return WalkFileStep::Done { res: r };
    }
    if fcfg.early_64k {
        return WalkFileStep::Done {
            res: stream_64k_in_dir(
                dir, names, off, len, shown, opts, engine, fcfg, scratch, out, ctx,
            ),
        };
    }
    match load_walked_in_dir(
        dir, names, off, len, shown, opts, engine, fcfg, frag_bytes, scratch, out, ctx, log,
    ) {
        WalkLoaded::Step { step } => step,
        WalkLoaded::Whole => {
            let r = match (|| -> Result<Result<FileHit, i32>, SearchError> {
                if is_direct_human(opts, fcfg.color, fcfg.shape) {
                    let data = &scratch[..];
                    let limit: Option<usize> = file_limit(opts);
                    let taken = std::mem::take(out);
                    *out = Vec::new();
                    let (hh, returned) =
                        scan_human_block(data, shown, 1, opts, engine, limit, taken)?;
                    *out = returned;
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
                } else {
                    let paint = make_paint(shown, opts, fcfg.color, fcfg.shape);
                    Ok(Ok(search_slice_live(
                        shown,
                        opts,
                        engine,
                        fcfg.color,
                        &scratch[..],
                        BinaryCheck::Checked,
                        out,
                        ctx,
                        &paint,
                        fcfg.shape,
                        fcfg.sink_mode,
                    )?))
                }
            })() {
                Ok(v) => v,
                Err(SearchError::Errno(os::Errno { code })) => Err(code),
                Err(SearchError::NotFound(NotFound)) => Err(os::EINVAL),
            };
            WalkFileStep::Done { res: r }
        }
    }
}

/// Runs `search_walked_in_dir` and handles `Load.Huge` serially via `huge_search_serial`.
/// Zero-alloc direct walked-file searcher taking a reusable `shown_buf` so the common human-output
/// path moves `shown_buf` into `HumanSink` and returns it without copying the path per file.
pub fn search_walked_direct_reuse(
    dir: &os::DirFd,
    names: &[u8],
    off: usize,
    len: usize,
    shown_buf: &mut Vec<u8>,
    opts: &Options,
    engine: &Engine,
    fcfg: WalkFileCfg,
    frag_bytes: &[u8],
    scratch: &mut Vec<u8>,
    out: &mut Vec<u8>,
    ctx: &mut Ctx,
    log: &mut FragmentLog,
) -> Result<FileHit, i32> {
    let step = if !opts.search_zip
        && !opts.null_data
        && !fcfg.early_64k
        && is_direct_human(opts, fcfg.color, fcfg.shape)
    {
        match load_walked_in_dir(
            dir,
            names,
            off,
            len,
            &shown_buf[..],
            opts,
            engine,
            fcfg,
            frag_bytes,
            scratch,
            out,
            ctx,
            log,
        ) {
            WalkLoaded::Whole => {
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
                WalkFileStep::Done { res }
            }
            WalkLoaded::Step { step } => step,
        }
    } else {
        search_walked_in_dir(
            dir,
            names,
            off,
            len,
            &shown_buf[..],
            opts,
            engine,
            fcfg,
            frag_bytes,
            scratch,
            out,
            ctx,
            log,
        )
    };
    match step {
        WalkFileStep::Done { res } => res,
        WalkFileStep::Huge {
            fd: hfd,
            size,
            key,
            existing_pos,
        } => finish_walked_huge(
            &shown_buf[..],
            opts,
            engine,
            fcfg,
            frag_bytes,
            hfd,
            size,
            key,
            existing_pos,
            scratch,
            out,
            ctx,
            log,
        ),
    }
}

pub fn open_dir_cstr(path_cstr: &[u8], follow_final: bool) -> Result<os::DirFd, os::Errno> {
    let flen: usize = if !path_cstr.is_empty() {
        path_cstr.len() - 1
    } else {
        0
    };
    os::open_dir_path(&path_cstr[..flen], follow_final)
}

/// The `(dev, ino)` chain of `root_path`'s canonicalized self and every parent up to `/`.
/// The path stays raw bytes: a non-UTF-8 root walks its exact parent names, while a UTF-8 root
/// is canonicalized first so symlinked ancestors compare by target inode. A non-UTF-8 root that
/// is relative stops at its first component, so it continues from the cwd it is nested under and
/// walks that to `/`; otherwise a symlink inside a relative `pear\xff` could point above it.
/// This is the half of `rg`'s `-L` loop detection that lives *above* the search root: without it
/// `par/pear/up -> ..` (a symlink to `par`) is only caught one hop too late, after files outside
/// `par/pear` have already been searched and printed.
pub fn follow_ancestor_ids(root_path: &[u8]) -> Vec<DevIno> {
    let mut out: Vec<DevIno> = Vec::new();
    let flavor = path::host_flavor();
    let mut cur = path_bytes(root_path);
    if std::str::from_utf8(root_path).is_ok() {
        let text = path_lossy(root_path);
        let canon = match sys::Fs::resolve(&text) {
            Ok(v) => v,
            Err(sys::IoError { .. }) => path::normalize_in(flavor, &text),
        };
        cur = path_bytes(canon.as_bytes());
    }
    let mut chained_cwd = false;
    let mut go = true;
    while go {
        if let Some(id) = path_dev_ino_bytes(&cur[..])
            && !ancestors_contain(&out[..], id)
        {
            out.push(id);
        }
        let up: Option<Vec<u8>> = parent_path_bytes(&cur[..]);
        match up {
            Some(p) => {
                if p.is_empty() || p[..] == cur[..] {
                    go = false;
                } else {
                    cur = p;
                }
            }
            None => {
                // A relative root has no absolute parent of its own: whatever it is nested
                // under is reached through the cwd, so chain there and keep walking to `/`.
                let under: Option<Vec<u8>> = if chained_cwd || path_is_abs_bytes(&cur[..]) {
                    None
                } else {
                    chained_cwd = true;
                    cwd_path_bytes()
                };
                match under {
                    Some(c) => {
                        if c[..] == cur[..] {
                            go = false;
                        } else {
                            cur = c;
                        }
                    }
                    None => {
                        go = false;
                    }
                }
            }
        }
    }
    out
}

/// The `-L` loop-detection seed for a walk root: the open root directory's own `(dev, ino)` plus
/// every canonical ancestor from `follow_ancestor_ids`. A symlinked directory whose target is
/// any of these is an ancestor loop and is reported instead of descended into.
pub fn follow_root_ancestors(root_dir: &os::DirFd, root_path: &[u8]) -> Vec<DevIno> {
    let mut out = if let Some(id) = dir_dev_ino(root_dir) {
        vec![id]
    } else {
        Vec::new()
    };
    for id in &follow_ancestor_ids(root_path) {
        if !ancestors_contain(&out[..], *id) {
            out.push(*id);
        }
    }
    out
}

pub const SEQ_MAX_KEPT_DIRS: usize = 16;

#[derive()]
pub struct SeqFrame {
    pub depth: usize,
    pub rel: Vec<u8>,
    pub path_cstr: Vec<u8>,
    pub names: Vec<u8>,
    pub spans: Vec<walker::RawDirItem>,
    pub next_i: usize,
    pub ig: walker::DirIgnore,
    pub ancestors: Vec<DevIno>,
    pub trust_short: Option<bool>,
    pub kept_fd: i32,
}

impl Drop for SeqFrame {
    fn drop(&mut self) {
        if self.kept_fd >= 0 {
            sys::close_raw(self.kept_fd);
        }
    }
}

pub fn close_kept_seq_dirs(stack: &mut [SeqFrame], open_dirs: &mut usize) {
    for item in stack.iter_mut() {
        let raw = item.kept_fd;
        if raw >= 0 {
            item.kept_fd = -1;
            os::DirFd::from_raw(raw).close_quiet();
        }
    }
    *open_dirs = 0;
}

pub fn open_seq_child_dir(
    dir: &os::DirFd,
    names: &[u8],
    off: usize,
    len: usize,
    follow: bool,
) -> Result<os::DirFd, i32> {
    match (|| -> Result<Result<os::DirFd, i32>, os::Errno> {
        if follow {
            Ok(Ok(dir.open_dir_at_in(names, off, len)?))
        } else {
            Ok(Ok(dir.open_dir_at_nofollow_in(names, off, len)?))
        }
    })() {
        Ok(v) => v,
        Err(os::Errno { code }) => Err(code),
    }
}

pub fn open_seq_frame_dir(path_cstr: &[u8], follow: bool) -> Result<os::DirFd, i32> {
    match (|| -> Result<Result<os::DirFd, i32>, os::Errno> {
        Ok(Ok(open_dir_cstr(path_cstr, follow)?))
    })() {
        Ok(v) => v,
        Err(os::Errno { code }) => Err(code),
    }
}

pub fn seq_search_dir_fd(
    root_path: &[u8],
    shown_prefix: &[u8],
    root_dir: os::DirFd,
    root_ig: &walker::RootIgnore,
    root_dig: walker::DirIgnore,
    root_errors: &[String],
    root_names: Vec<u8>,
    root_spans: Vec<walker::RawDirItem>,
    excludes: &[walker::Glob],
    opts: &Options,
    engine: &Engine,
    scfg: SeqCfg,
    frag_bytes: &[u8],
    totals: &mut Totals,
    sink: &mut Vec<u8>,
    ctx: &mut Ctx,
) -> Result<ParDirOutcome, os::Errno> {
    let mut matched = false;
    let mut had_error = false;
    for bad in root_errors {
        had_error = true;
        if !opts.no_messages {
            sys::Stdio::eprintln(&fmt_walk_err(bad));
        }
    }
    let shape = file_shape(opts);
    let fcfg = WalkFileCfg {
        color: scfg.color,
        shape,
        early_64k: is_early_stream(opts, shape),
        sink_mode: scfg.sink_mode,
        allow_mmap: opts.walk_mmap,
        expect_reg: false,
        trust_short: false,
    };
    let lcfg = ListCfg {
        has_excludes: !excludes.is_empty(),
        sort_entries: scfg.sort_entries,
    };
    let has_glob_or_exc = !opts.globs.is_empty() || !excludes.is_empty();
    let has_pos_glob = !opts.globs.is_empty() && walker::has_positive_glob(&opts.globs[..]);
    let no_entry_filters = !has_glob_or_exc
        && !opts.types.has_inc
        && !opts.types.has_exc
        && opts.no_ignore
        && !root_ig.custom.has_any_rules();
    let glob_prefix = if has_glob_or_exc {
        glob_prefix_bytes_for(shown_prefix)
    } else {
        Vec::new()
    };
    let need_path = !(opts.quiet && !opts.json);
    let is_files_mode = matches!(opts.mode, Mode::Files);
    let plain_files = is_files_mode && !scfg.color && opts.path_separator.is_none();
    let files_term: u8 = if opts.null_sep { 0 } else { NL };
    let mut shown_buf = Vec::new();
    let mut dent_buf = Vec::new();
    let mut ig_scratch = walker::EntryScratch::new();
    let mut glob_scratch = walker::EntryScratch::new();
    let mut log = FragmentLog::default();
    let mut scratch = Vec::with_capacity(READ_BLOCK);
    let root_anc = if opts.follow {
        follow_root_ancestors(&root_dir, root_path)
    } else {
        Vec::new()
    };
    let mut stack: Vec<SeqFrame> = vec![SeqFrame {
        depth: 0,
        rel: Vec::new(),
        path_cstr: make_cstr_bytes(root_path),
        names: root_names,
        spans: root_spans,
        next_i: 0,
        ig: root_dig,
        ancestors: root_anc,
        trust_short: None,
        kept_fd: -1,
    }];
    let mut open_dirs: usize = 0;

    let rem_dir: Option<os::DirFd> = {
        let mut cur_pre = Some(root_dir);
        loop {
            let mut fr = match stack.pop() {
                Some(v) => v,
                None => {
                    break cur_pre;
                }
            };
            let kept_raw = fr.kept_fd;
            fr.kept_fd = -1;
            if kept_raw >= 0 {
                open_dirs -= 1;
            }
            let dir_res = match cur_pre {
                Some(d) => {
                    if kept_raw >= 0 {
                        os::DirFd::from_raw(kept_raw).close_quiet();
                    }
                    Ok(d)
                }
                None => {
                    if kept_raw >= 0 {
                        Ok(os::DirFd::from_raw(kept_raw))
                    } else {
                        match open_seq_frame_dir(&fr.path_cstr, fr.rel.is_empty() || opts.follow) {
                            Err(code) => {
                                if code == os::EMFILE && open_dirs > 0 {
                                    close_kept_seq_dirs(&mut stack, &mut open_dirs);
                                    open_seq_frame_dir(
                                        &fr.path_cstr,
                                        fr.rel.is_empty() || opts.follow,
                                    )
                                } else {
                                    Err(code)
                                }
                            }
                            Ok(d) => Ok(d),
                        }
                    }
                }
            };
            let dir = match dir_res {
                Ok(d) => d,
                Err(code) => {
                    had_error = true;
                    if !opts.no_messages {
                        sys::Stdio::eprintln(&fmt_errno_msg(
                            join_root_rel(root_path, &fr.rel[..]).as_bytes(),
                            code,
                        ));
                    }
                    cur_pre = None;
                    continue;
                }
            };
            let glob_parent = if has_glob_or_exc {
                make_glob_parent_bytes(&glob_prefix[..], &fr.rel[..])
            } else {
                Vec::new()
            };
            if need_path || (is_files_mode && !opts.quiet) {
                format_shown_dir_into(&mut shown_buf, shown_prefix, &fr.rel[..]);
            } else {
                shown_buf.clear();
            }
            let dir_shown_len = shown_buf.len();
            let next_pre: Option<os::DirFd> = {
                loop {
                    if fr.next_i >= fr.spans.len() {
                        break None;
                    }
                    let sp = fr.spans[fr.next_i];
                    fr.next_i += 1;
                    let off = sp.off as usize;
                    let len = sp.len as usize;
                    let is_dir = matches!(sp.kind, sys::FileKind::Dir);
                    let is_broken_sym = opts.follow && matches!(sp.kind, sys::FileKind::Symlink);
                    let keep = if no_entry_filters {
                        opts.hidden || !(false || (len > 0 && fr.names[off] == b'.'))
                    } else {
                        keep_dir_entry_with(
                            opts,
                            excludes,
                            root_ig,
                            &fr.ig,
                            &glob_parent[..],
                            &fr.rel[..],
                            &fr.names[off..off + len],
                            sp,
                            has_pos_glob,
                            &mut ig_scratch,
                            &mut glob_scratch,
                        )
                    };
                    if !keep {
                        continue;
                    }
                    if is_broken_sym {
                        had_error = true;
                        if !opts.no_messages {
                            let eshown = format_shown_leaf(
                                shown_prefix,
                                &fr.rel[..],
                                &fr.names[off..off + len],
                                true,
                            );
                            let code = broken_symlink_errno(&dir, &fr.names, off, len);
                            sys::Stdio::eprintln(&fmt_errno_msg(&eshown[..], code));
                        }
                        continue;
                    }
                    if is_dir {
                        if !can_descend_depth(opts, fr.depth) {
                            continue;
                        }
                        if one_fs_crosses(opts, &dir, &fr.names, off, len) {
                            continue;
                        }
                        let lf = &fr.names[off..off + len];
                        let (crel, ccstr) = (
                            join_rel_bytes(&fr.rel[..], lf),
                            walker::join_path_cstr(&fr.path_cstr, lf),
                        );
                        let opened_c =
                            match open_seq_child_dir(&dir, &fr.names, off, len, opts.follow) {
                                Err(code) => {
                                    if code == os::EMFILE && open_dirs > 0 {
                                        close_kept_seq_dirs(&mut stack, &mut open_dirs);
                                        open_seq_child_dir(&dir, &fr.names, off, len, opts.follow)
                                    } else {
                                        Err(code)
                                    }
                                }
                                Ok(d) => Ok(d),
                            };
                        match opened_c {
                            Err(code) => {
                                had_error = true;
                                if !opts.no_messages {
                                    sys::Stdio::eprintln(&fmt_errno_msg(
                                        join_root_rel(root_path, &crel[..]).as_bytes(),
                                        code,
                                    ));
                                }
                            }
                            Ok(cdir) => {
                                let mut canc: Vec<DevIno> = Vec::new();
                                if opts.follow {
                                    if let Some(cid) = dir_dev_ino(&cdir) {
                                        if ancestors_contain(&fr.ancestors[..], cid) {
                                            cdir.close_quiet();
                                            had_error = true;
                                            if !opts.no_messages {
                                                sys::Stdio::eprintln(&fmt_loop_msg(
                                                    join_root_rel(root_path, &crel[..]).as_bytes(),
                                                ));
                                            }
                                            continue;
                                        }
                                        canc = fr.ancestors.clone();
                                        canc.push(cid);
                                    } else {
                                        canc = fr.ancestors.clone();
                                    }
                                }
                                let mut cnames = Vec::new();
                                let mut cspans: Vec<walker::RawDirItem> = Vec::new();
                                let dots_res =
                                    match (|| -> Result<Result<walker::DirMeta, i32>, os::Errno> {
                                        Ok(Ok(bgrep_list_dir_raw(
                                            &cdir,
                                            opts,
                                            lcfg,
                                            &mut dent_buf,
                                            &mut cnames,
                                            &mut cspans,
                                        )?))
                                    })() {
                                        Ok(v) => v,
                                        Err(os::Errno { code }) => Err(code),
                                    };
                                match &dots_res {
                                    Err(code) => {
                                        cdir.close_quiet();
                                        had_error = true;
                                        if !opts.no_messages {
                                            sys::Stdio::eprintln(&fmt_errno_msg(
                                                join_root_rel(root_path, &crel[..]).as_bytes(),
                                                *code,
                                            ));
                                        }
                                    }
                                    Ok(cdots) => {
                                        let mut cig = fr.ig.clone_state();
                                        if !opts.no_ignore {
                                            let may_open_ig = cdots.local_git.is_some()
                                                || cdots.has_gitignore
                                                || cdots.has_ignore
                                                || cdots.has_rgignore;
                                            if may_open_ig && open_dirs > 0 {
                                                close_kept_seq_dirs(&mut stack, &mut open_dirs);
                                            }
                                            let mut werrs: Vec<String> = Vec::new();
                                            let cdisp = join_root_rel_bytes(root_path, &crel[..]);
                                            let _ = cig.extend_in_dir_options(
                                                &cdir,
                                                &cdisp[..],
                                                &crel[..],
                                                cdots,
                                                gitignore_policy(opts),
                                                &ignore_opts(opts),
                                                &mut werrs,
                                            );
                                            resolve_walk_errors(&mut werrs);
                                            for bad in &werrs {
                                                had_error = true;
                                                if !opts.no_messages {
                                                    sys::Stdio::eprintln(&fmt_walk_err(bad));
                                                }
                                            }
                                        }
                                        let cdepth = fr.depth + 1;
                                        if fr.next_i < fr.spans.len() {
                                            if !opts.search_zip && open_dirs < SEQ_MAX_KEPT_DIRS {
                                                fr.kept_fd = dir.into_raw();
                                                open_dirs += 1;
                                            }
                                            stack.push(fr);
                                        }
                                        stack.push(SeqFrame {
                                            depth: cdepth,
                                            rel: crel,
                                            path_cstr: ccstr,
                                            names: cnames,
                                            spans: cspans,
                                            next_i: 0,
                                            ig: cig,
                                            ancestors: canc,
                                            trust_short: None,
                                            kept_fd: -1,
                                        });
                                        break Some(cdir);
                                    }
                                }
                            }
                        }
                    } else if file_exceeds_max_size(&dir, &fr.names, off, len, opts) {
                        continue;
                    } else if is_files_mode {
                        if !opts.quiet {
                            shown_buf.truncate(dir_shown_len);
                            shown_buf.extend_from_slice(&fr.names[off..off + len]);
                            if plain_files {
                                shown_buf.push(files_term);
                                sink.extend_from_slice(&shown_buf[..]);
                            } else {
                                push_path(sink, &shown_buf[..], opts, scfg.color);
                            }
                        }
                        matched = true;
                        if opts.stop_on_match() {
                            close_kept_seq_dirs(&mut stack, &mut open_dirs);
                            stack.clear();
                            break None;
                        }
                        if should_flush(scfg.sink_mode, sink.len()) {
                            flush(sink)?;
                        }
                    } else {
                        shown_buf.truncate(dir_shown_len);
                        if need_path {
                            shown_buf.extend_from_slice(&fr.names[off..off + len]);
                        }
                        let cur_ts: Option<bool> = fr.trust_short;
                        let trust_short = match cur_ts {
                            Some(v) => v,
                            None => {
                                let v = lean_trusts_short_eof(&dir, opts.follow);
                                fr.trust_short = Some(v);
                                v
                            }
                        };
                        let fcfg_file = WalkFileCfg {
                            expect_reg: matches!(sp.kind, sys::FileKind::File),
                            trust_short,
                            ..fcfg
                        };
                        let file_res = match search_walked_direct_reuse(
                            &dir,
                            &fr.names,
                            off,
                            len,
                            &mut shown_buf,
                            opts,
                            engine,
                            fcfg_file,
                            frag_bytes,
                            &mut scratch,
                            sink,
                            ctx,
                            &mut log,
                        ) {
                            Err(code) => {
                                if code == os::EMFILE && open_dirs > 0 {
                                    close_kept_seq_dirs(&mut stack, &mut open_dirs);
                                    shown_buf.truncate(dir_shown_len);
                                    if need_path {
                                        shown_buf.extend_from_slice(&fr.names[off..off + len]);
                                    }
                                    search_walked_direct_reuse(
                                        &dir,
                                        &fr.names,
                                        off,
                                        len,
                                        &mut shown_buf,
                                        opts,
                                        engine,
                                        fcfg_file,
                                        frag_bytes,
                                        &mut scratch,
                                        sink,
                                        ctx,
                                        &mut log,
                                    )
                                } else {
                                    Err(code)
                                }
                            }
                            Ok(hit) => Ok(hit),
                        };
                        match &file_res {
                            Err(code) => {
                                if *code == os::EPIPE {
                                    return Err(os::Errno { code: *code });
                                }
                                had_error = true;
                                if !opts.no_messages {
                                    if need_path && !shown_buf.is_empty() {
                                        sys::Stdio::eprintln(&fmt_errno_msg(&shown_buf[..], *code));
                                    } else {
                                        let eshown = format_shown_leaf(
                                            shown_prefix,
                                            &fr.rel[..],
                                            &fr.names[off..off + len],
                                            true,
                                        );
                                        sys::Stdio::eprintln(&fmt_errno_msg(&eshown[..], *code));
                                    }
                                }
                            }
                            Ok(hit) => {
                                if record_hit(totals, *hit) {
                                    matched = true;
                                    if opts.stop_on_match() {
                                        close_kept_seq_dirs(&mut stack, &mut open_dirs);
                                        stack.clear();
                                        break None;
                                    }
                                }
                            }
                        }
                        shrink_scratch_if_large(&mut scratch);
                        if should_flush(scfg.sink_mode, sink.len()) {
                            flush(sink)?;
                        }
                    }
                }
            };
            cur_pre = next_pre;
            continue;
        }
    };
    if let Some(d) = rem_dir {
        d.close_quiet();
    }
    if !matches!(scfg.sink_mode, SinkMode::Buffer) && !sink.is_empty() {
        flush(sink)?;
    }
    if let Some(c) = &opts.fragments {
        save_fragments(c, frag_bytes, &log);
    }
    Ok(ParDirOutcome {
        matched,
        had_error,
        peak_buffered_bytes: 0,
    })
}
