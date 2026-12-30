//! `apps/blood-loc/workers.blood`.
use crate::*;

#[derive(Clone, Copy, Debug)]
pub struct Selection {
    pub mask: u64,
    pub hidden: bool,
    pub files: bool,
    pub relative: bool,
}

#[derive(Debug)]
pub struct Diagnostic {
    pub message: Str,
}

#[derive(Debug)]
pub struct Results {
    pub totals: Vec<Counts>,
    pub rows: Vec<FileRow>,
    pub diagnostics: Vec<Diagnostic>,
}

impl Results {
    pub fn empty() -> Results {
        Results {
            totals: vec![Counts::zero(); LANG_COUNT as usize],
            rows: Vec::new(),
            diagnostics: Vec::new(),
        }
    }
}

impl Results {
    pub(crate) fn merge(&mut self, part: Results) {
        let Results {
            totals,
            rows,
            diagnostics,
        } = part;
        for id in 0..LANG_COUNT {
            let mut acc = self.totals[id as usize];
            acc.add(totals[id as usize]);
            self.totals[id as usize] = acc;
        }
        for row in rows {
            self.rows.push(row);
        }
        for d in diagnostics {
            self.diagnostics.push(d);
        }
    }
}

pub fn sort_diagnostics(errors: &mut Vec<Diagnostic>) {
    rt::sure(rt::vec_::sort_by(
        errors,
        |a: &Diagnostic, b: &Diagnostic| -> Result<_, std::convert::Infallible> {
            Ok(a.message.cmp(&b.message))
        },
    ));
}

impl Selection {
    /// The language `leaf` counts as, when it has one and the `-t` mask selects it.
    pub fn pick_bytes(self, leaf: &[u8]) -> Option<LangId> {
        let hit = detect_lang(leaf);
        if let Some(id) = hit {
            if ((self.mask >> id.index()) & 1) != 0 {
                return hit;
            }
        }
        None
    }
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct KeptFile {
    pub off: u32,
    pub len: u32,
    pub idx: u8,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct WalkCfg {
    pub sel: Selection,
    pub no_ignore: bool,
    pub rel_off: u32,
    pub lcfg: heme_walk::RawListConfig,
    pub iopts: heme_walk::IgnoreOptions,
}

#[derive(Debug)]
pub(crate) struct RawDirJob {
    pub path_cstr: Bytes,
    pub depth: u64,
    pub dig_id: u64,
}

#[derive(Debug)]
pub(crate) struct Pool {
    pub ch: Channel<RawDirJob>,
    pub live: Atomic<u64>,
    pub dig_mx: Mutex<heme_walk::DigBank>,
}

#[derive(Debug)]
pub(crate) struct WorkerBuf {
    pub dent: Bytes,
    pub names: Bytes,
    pub items: Vec<heme_walk::RawDirItem>,
    pub read_buf: Bytes,
    pub ig_scratch: heme_walk::EntryScratch,
    pub subs: Vec<Bytes>,
    pub kept: Vec<KeptFile>,
}

impl WorkerBuf {
    pub(crate) fn new() -> WorkerBuf {
        WorkerBuf {
            dent: Bytes::new(),
            names: Bytes::new(),
            items: Vec::new(),
            read_buf: Bytes::new(),
            ig_scratch: heme_walk::EntryScratch::new(),
            subs: Vec::new(),
            kept: Vec::new(),
        }
    }
}

#[inline]
pub(crate) fn cstr_slice(b: &Bytes) -> &[u8] {
    &b[..(if !b.is_empty() { b.len() as u64 - 1 } else { 0 }) as usize]
}

pub(crate) fn display_path_bytes_posix(raw: &[u8]) -> Str {
    if rt::bytes::find_byte(raw, 0, raw.len() as u64, 92) >= raw.len() as u64 {
        return match bytes_to_str(raw) {
            Ok(v) => v,
            Err(Malformed { .. }) => rt::OsPath::from_bytes(raw).display_safe(),
        };
    }
    let mut out: Bytes = Bytes::with_capacity(raw.len() + 8);
    let hex: Str = Str::lit("0123456789abcdef");
    let mut i: u64 = 0;
    while i < raw.len() as u64 {
        let b: u8 = raw[i as usize];
        if b == 92 {
            rt::push_byte(&mut out, 92);
            rt::push_byte(&mut out, 92);
            i = i + 1;
        } else if b < 128 {
            rt::push_byte(&mut out, b);
            i = i + 1;
        } else {
            let w: Option<u64> = match 'try_5: {
                Ok(Some(match rt::bytes::utf8_step(raw, i) {
                    Ok(v) => v,
                    Err(e) => break 'try_5 Err(e),
                }))
            } {
                Ok(v) => v,
                Err(Malformed { .. }) => None,
            };
            match w {
                Some(step) => {
                    rt::push_bytes(&mut out, &raw[i as usize..(i + step) as usize]);
                    i = i + step;
                }
                None => {
                    rt::push_byte(&mut out, 92);
                    rt::push_byte(&mut out, 120);
                    rt::push_byte(&mut out, hex.as_bytes()[(b >> 4u8) as u64 as usize]);
                    rt::push_byte(&mut out, hex.as_bytes()[(b & 15) as u64 as usize]);
                    i = i + 1;
                }
            }
        }
    }
    rt::text::from_utf8_lossy(&out)
}

/// Formats raw path bytes injectively on POSIX (escaping literal `\` as `\\` and ill-formed
/// UTF-8 bytes as `\xHH` so raw `0x80` never collides with literal `\x80`), keeping valid UTF-8
/// and `\` separators verbatim on Windows.
pub fn display_path_bytes(raw: &[u8]) -> Str {
    display_path_bytes_posix(raw)
}

pub(crate) fn fmt_child(parent: &Bytes, leaf: &[u8], start: u64, relative: bool) -> Str {
    let f: Bytes = heme_walk::join_path_cstr(parent, leaf);
    let s: Str = display_path_bytes(&f[start as usize..f.len() - 1]);
    { s }
}

pub(crate) fn push_errno(out: &mut Vec<Diagnostic>, path: &str, code: i32) {
    let k: IoKind = rt::sys::io_of(code, "").kind;
    out.push(Diagnostic {
        message: rt::text(&[&path, &": ", &k]),
    });
}

pub(crate) fn record_counts(out: &mut Results, id: LangId, c: Counts, files: bool, label: Str) {
    let mut acc: Counts = out.totals[id.index() as usize];
    acc.add(c);
    out.totals[id.index() as usize] = acc;
    if files {
        out.rows.push(FileRow {
            path: label,
            lang: id,
            counts: c,
        });
    }
}

pub(crate) fn open_list(
    root_dir: &DirFd,
    path_cstr: &Bytes,
    cfg: WalkCfg,
    w: &mut WorkerBuf,
) -> Result<(DirFd, heme_walk::DirMeta), i32> {
    let d: DirFd = match heme_walk::open_dir_under(root_dir, path_cstr, cfg.rel_off) {
        Ok(v) => v,
        Err(Errno { code }) => return Err(code),
    };
    let dm: heme_walk::DirMeta = match heme_walk::list_dir_raw(
        &d,
        cfg.lcfg,
        |leaf| matches!(cfg.sel.pick_bytes(leaf), Some(_)),
        &mut w.dent,
        &mut w.names,
        &mut w.items,
    ) {
        Ok(v) => v,
        Err(Errno { code }) => {
            rt::DirFd::close_quiet(d);
            return Err(code);
        }
    };
    Ok((d, dm))
}

/// Extends `dig` for `dir` and splits listed entries into `w.kept` and `w.subs`; returns `true` iff `dig` changed.
pub(crate) fn prep_dir(
    cfg: WalkCfg,
    rig: &heme_walk::RootIgnore,
    excludes: &[heme_walk::Glob],
    dir: &DirFd,
    p: &Bytes,
    depth: u64,
    dots: heme_walk::DirMeta,
    is_sub: bool,
    dig: &mut heme_walk::DirIgnore,
    w: &mut WorkerBuf,
    diags: &mut Vec<Diagnostic>,
) -> bool {
    let pv = cstr_slice(p);
    let dir_rel: &[u8] = if (cfg.rel_off as u64) < pv.len() as u64 {
        &pv[cfg.rel_off as u64 as usize..pv.len()]
    } else {
        &b""[..]
    };
    let mut dig_changed: bool = false;
    if is_sub && !cfg.no_ignore {
        let mut werrs: Vec<Str> = Vec::new();
        dig_changed = heme_walk::extend_dir_ignore_with_tool_options(
            dig,
            dir,
            pv,
            dir_rel,
            dots,
            heme_walk::GitIgnorePolicy::ForceRepo,
            heme_walk::ToolIgnore::Rgignore,
            cfg.iopts,
            &mut werrs,
        );
        for e in werrs {
            diags.push(Diagnostic {
                message: rt::text(&[&e, &": could not be read"]),
            });
        }
    }
    w.subs.clear();
    w.kept.clear();
    let fast: bool = cfg.no_ignore && excludes.is_empty();
    for i in 0u64..w.items.len() as u64 {
        let it: heme_walk::RawDirItem = w.items[i as usize];
        let leaf = &w.names[it.off as u64 as usize..(it.off as u64 + it.len as u64) as usize];
        let is_dir: bool = matches!(it.kind, FileKind::Dir);
        let fid: u8 = if is_dir {
            0
        } else {
            match cfg.sel.pick_bytes(leaf) {
                Some(id) => id.index() as u8,
                None => continue,
            }
        };
        let is_dot: bool = !leaf.is_empty() && leaf[0] == 46;
        let is_git: bool = is_dot && leaf.len() == 4 && rt::bytes::eq(leaf, b".git");
        if fast {
            if is_git || ((is_dot || it.hidden) && !cfg.sel.hidden) {
                continue;
            }
        } else {
            let mut wl: bool = false;
            if !excludes.is_empty() {
                w.ig_scratch.reset();
                match heme_walk::exclude_verdict_entry(
                    excludes,
                    dir_rel,
                    leaf,
                    if is_dir {
                        heme_walk::EntryKind::Dir
                    } else {
                        heme_walk::EntryKind::File
                    },
                    &mut w.ig_scratch,
                ) {
                    Some(true) => continue,
                    Some(false) => {
                        wl = true;
                    }
                    None => {}
                }
            }
            let mut ver: Option<bool> = None;
            if (!wl || is_git) && !cfg.no_ignore {
                w.ig_scratch.reset();
                ver = rig.entry_verdict(
                    dig,
                    dir_rel,
                    leaf,
                    if is_dir {
                        heme_walk::EntryKind::Dir
                    } else {
                        heme_walk::EntryKind::File
                    },
                    &mut w.ig_scratch,
                );
            }
            if is_git && !matches!(ver, Some(false)) {
                continue;
            }
            if (is_dot || it.hidden) && !cfg.sel.hidden && !heme_walk::hidden_allowed(wl, ver) {
                continue;
            }
            if !wl && matches!(ver, Some(true)) {
                continue;
            }
        }
        if !is_dir {
            w.kept.push(KeptFile {
                off: it.off,
                len: it.len,
                idx: fid,
            });
        } else if depth + 1 < heme_walk::MAX_DEPTH {
            w.subs.push(heme_walk::join_path_cstr(p, leaf));
        } else {
            diags.push(Diagnostic {
                message: rt::text(&[&fmt_child(p, leaf, 0, false), &": could not be read"]),
            });
        }
    }
    dig_changed
}

pub(crate) fn local_eof_dev(dir: &DirFd) -> Option<u64> {
    if !cfg!(target_os = "linux") {
        return None;
    }
    let magic: u64 = match dir.linux_fs_magic() {
        Ok(v) => v,
        Err(Errno { .. }) => return None,
    };
    let is_local: bool = magic == 0xEF53
        || magic == 0x5846_5342
        || magic == 0x9123_683E
        || magic == 0x0102_1994
        || magic == 0x2FC1_2FC1;
    if !is_local {
        return None;
    }
    let cst: CStat = match dir.fstatat(".", 0) {
        Ok(v) => v,
        Err(Errno { .. }) => return None,
    };
    Some(rt::sys::stat_dev(cst))
}

pub(crate) fn count_kept(
    cfg: WalkCfg,
    dir: &DirFd,
    path_cstr: &Bytes,
    names: &Bytes,
    kept: &[KeptFile],
    read_buf: &mut Bytes,
    out: &mut Results,
) {
    count_kept_with(cfg, dir, path_cstr, names, kept, None, read_buf, out);
}

pub(crate) fn count_kept_with(
    cfg: WalkCfg,
    dir: &DirFd,
    path_cstr: &Bytes,
    names: &Bytes,
    kept: &[KeptFile],
    trust_dev: Option<u64>,
    read_buf: &mut Bytes,
    out: &mut Results,
) {
    if kept.is_empty() {
        return;
    }
    let open_flags: i32 = rt::os::O_RDONLY | rt::os::O_NONBLOCK | rt::os::o_nofollow();
    let st_off: u64 = if cfg.sel.relative {
        cfg.rel_off as u64
    } else {
        0
    };
    let posix_files: bool = cfg.sel.files;
    let mut pbuf: Bytes = Bytes::new();
    let mut pfx_len: u64 = 0;
    if posix_files {
        let pv = cstr_slice(path_cstr);
        if st_off < pv.len() as u64 {
            bytes_reserve(&mut pbuf, pv.len() as u64 - st_off + 64);
            rt::push_bytes(&mut pbuf, &pv[st_off as usize..pv.len()]);
            if pv[pv.len() - 1] != 47 {
                rt::push_byte(&mut pbuf, 47);
            }
            pfx_len = pbuf.len() as u64;
        }
    }
    let has_tdev: bool = matches!(trust_dev, Some(_));
    let tdev: u64 = match trust_dev {
        Some(value) => value,
        None => 0,
    };
    for i in 0u64..kept.len() as u64 {
        let kf: KeptFile = kept[i as usize];
        let (off, len): (u64, u64) = (kf.off as u64, kf.len as u64);
        let lidx: u64 = kf.idx as u64;
        let id: LangId = LANGS[lidx as usize].id;
        let leaf = &names[off as usize..(off + len) as usize];
        let got: Option<Counts> = match 'try_9: {
            let fd: Fd = match dir.open_at_bytes(leaf, open_flags, 0) {
                Ok(v) => v,
                Err(e) => break 'try_9 Err(e),
            };
            let end_10__: rt::Flow<_, std::convert::Infallible, _, std::convert::Infallible> = 'defer_10: {
                rt::Flow::Value({
                    let cst: CStat = match fd.fstat() {
                        Ok(v) => v,
                        Err(e) => break 'defer_10 rt::Flow::Fail(e),
                    };
                    let ftype: u16 = rt::sys::stat_mode(cst) & 61440;
                    if ftype == 16384 {
                        break 'defer_10 rt::Flow::Fail(Errno { code: libc::EISDIR });
                    }
                    Ok(if ftype != 32768 {
                        None
                    } else if has_tdev && rt::sys::stat_dev(cst) == tdev {
                        match count_fd_sized(fd, id.spec(), read_buf, rt::sys::stat_size(cst)) {
                            Ok(v) => v,
                            Err(e) => break 'defer_10 rt::Flow::Fail(e),
                        }
                    } else {
                        match count_fd(fd, id.spec(), read_buf) {
                            Ok(v) => v,
                            Err(e) => break 'defer_10 rt::Flow::Fail(e),
                        }
                    })
                })
            };
            rt::os::close_quiet(fd);
            match end_10__ {
                rt::Flow::Value(v) => v,
                rt::Flow::Fail(e) => Err(e),
            }
        } {
            Ok(v) => v,
            Err(Errno { code }) => {
                push_errno(
                    &mut out.diagnostics,
                    &fmt_child(path_cstr, leaf, 0, false),
                    code,
                );
                continue;
            }
        };
        if let Some(c) = got {
            if cfg.sel.files {
                let label: Str = if posix_files {
                    if pfx_len == 0 {
                        display_path_bytes_posix(leaf)
                    } else {
                        pbuf.truncate(pfx_len as usize);
                        rt::push_bytes(&mut pbuf, leaf);
                        display_path_bytes_posix(&pbuf)
                    }
                } else {
                    fmt_child(path_cstr, leaf, st_off, cfg.sel.relative)
                };
                record_counts(out, id, c, true, label);
            } else {
                let mut acc: Counts = out.totals[lidx as usize];
                acc.add(c);
                out.totals[lidx as usize] = acc;
            }
        }
    }
}

pub fn count_root_file(path: &OsPath, id: LangId, files: bool, buf: &mut Bytes, out: &mut Results) {
    if buf.capacity() == 0 {
        *buf = Bytes::with_capacity(READ_CHUNK as usize);
    }
    let got: Option<Counts> = match count_file(path, id.spec(), buf) {
        Ok(v) => v,
        Err(IoError { kind, .. }) => {
            return out.diagnostics.push(Diagnostic {
                message: rt::text(&[&display_path_bytes(path.view_of()), &": ", &kind]),
            });
        }
    };
    if let Some(c) = got {
        record_counts(
            out,
            id,
            c,
            files,
            if files {
                display_path_bytes(path.view_of())
            } else {
                Str::new()
            },
        );
    }
}

pub(crate) fn send_subs(subs: &mut Vec<Bytes>, ch: &Channel<RawDirJob>, depth: u64, dig_id: u64) {
    while !subs.is_empty() {
        let sp: Bytes = match subs.pop().ok_or(NotFound {}) {
            Ok(v) => v,
            Err(NotFound {}) => break,
        };
        let _ = ch.send(RawDirJob {
            path_cstr: sp,
            depth,
            dig_id,
        });
    }
}

pub(crate) fn run_worker(
    cfg: WalkCfg,
    root_dir: &DirFd,
    root_ig: &heme_walk::RootIgnore,
    excludes: &[heme_walk::Glob],
    pool: &Pool,
    w: WorkerBuf,
) -> Results {
    run_worker_with(cfg, root_dir, root_ig, excludes, pool, None, w)
}

pub(crate) fn run_worker_with(
    cfg: WalkCfg,
    root_dir: &DirFd,
    root_ig: &heme_walk::RootIgnore,
    excludes: &[heme_walk::Glob],
    pool: &Pool,
    trust_dev: Option<u64>,
    mut w: WorkerBuf,
) -> Results {
    let mut out: Results = Results::empty();
    loop {
        let RawDirJob {
            path_cstr,
            depth,
            dig_id,
        } = match pool.ch.recv() {
            Ok(v) => v,
            Err(ChannelClosed {}) => break,
        };
        let opened = open_list(root_dir, &path_cstr, cfg, &mut w);
        match opened {
            Err(code) => {
                if dig_id != 0 {
                    heme_walk::release_dig(&pool.dig_mx, dig_id);
                }
                push_errno(
                    &mut out.diagnostics,
                    &display_path_bytes(cstr_slice(&path_cstr)),
                    code,
                );
            }
            Ok((dir, dots)) => {
                let mut dir_scope = Scoped::new(dir, rt::DirFd::close_quiet);
                let dir = &mut *dir_scope;
                let mut dig: heme_walk::DirIgnore = if dig_id != 0 {
                    rt::sure(pool.dig_mx.with(
                        |bank: &mut heme_walk::DigBank| -> Result<_, std::convert::Infallible> {
                            Ok(bank.snapshot(dig_id))
                        },
                    ))
                } else {
                    heme_walk::DirIgnore::root(root_ig.in_repo)
                };
                let changed: bool = prep_dir(
                    cfg,
                    root_ig,
                    excludes,
                    dir,
                    &path_cstr,
                    depth,
                    dots,
                    true,
                    &mut dig,
                    &mut w,
                    &mut out.diagnostics,
                );
                let n_subs: u64 = w.subs.len() as u64;
                let sub_dig: u64 = if changed {
                    if n_subs > 0
                        && (dig.has_rules() || dig.in_repo != root_ig.in_repo || dig.hide_root_git)
                    {
                        heme_walk::publish_and_release_dig(&pool.dig_mx, dig, n_subs, dig_id)
                    } else {
                        let _ = dig;
                        if dig_id != 0 {
                            heme_walk::release_dig(&pool.dig_mx, dig_id);
                        }
                        0
                    }
                } else {
                    let _ = dig;
                    if dig_id != 0 {
                        if n_subs == 0 {
                            heme_walk::release_dig(&pool.dig_mx, dig_id);
                        } else if n_subs > 1 {
                            heme_walk::retain_dig(&pool.dig_mx, dig_id, n_subs - 1);
                        }
                    }
                    dig_id
                };
                if !w.subs.is_empty() {
                    let _ = pool
                        .live
                        .fetch_add(w.subs.len() as u64, rt::sync::Ordering::AcqRel);
                    send_subs(&mut w.subs, &pool.ch, depth + 1, sub_dig);
                }
                count_kept_with(
                    cfg,
                    dir,
                    &path_cstr,
                    &w.names,
                    &w.kept,
                    trust_dev,
                    &mut w.read_buf,
                    &mut out,
                );
            }
        }
        if pool.live.fetch_sub(1, rt::sync::Ordering::AcqRel) == 1 {
            pool.ch.close();
        }
    }
    out
}

pub(crate) fn fork_down(
    wi: u64,
    cfg: WalkCfg,
    root_dir: &DirFd,
    root_ig: &heme_walk::RootIgnore,
    excludes: &[heme_walk::Glob],
    pool: &Pool,
    trust_dev: Option<u64>,
    mut w0: WorkerBuf,
    root_cstr: &Bytes,
    out: &mut Results,
) {
    if wi == 0 {
        count_kept_with(
            cfg,
            root_dir,
            root_cstr,
            &w0.names,
            &w0.kept,
            trust_dev,
            &mut w0.read_buf,
            out,
        );
        return out.merge(run_worker_with(
            cfg, root_dir, root_ig, excludes, pool, trust_dev, w0,
        ));
    }
    rt::tasks::scope(|scope_13__| {
        let rest_t: rt::tasks::Task<'_, Result<Vec<Results>, std::convert::Infallible>> =
            scope_13__.fork(move || -> Result<_, std::convert::Infallible> {
                Ok(rt::tasks::run_workers::<Results>(wi, |_k| {
                    run_worker_with(
                        cfg,
                        root_dir,
                        root_ig,
                        excludes,
                        pool,
                        trust_dev,
                        WorkerBuf::new(),
                    )
                }))
            });
        count_kept_with(
            cfg,
            root_dir,
            root_cstr,
            &w0.names,
            &w0.kept,
            trust_dev,
            &mut w0.read_buf,
            out,
        );
        out.merge(run_worker_with(
            cfg, root_dir, root_ig, excludes, pool, trust_dev, w0,
        ));
        for part in rt::sure(rest_t.join()) {
            out.merge(part);
        }
    });
}

pub(crate) fn make_root_cstr(root: &OsPath) -> Bytes {
    let b = root.view_of();
    let mut out: Bytes = Bytes::with_capacity(b.len() + 1);
    rt::push_bytes(&mut out, b);
    rt::push_byte(&mut out, 0);
    out
}

pub fn walk_root(
    root: &OsPath,
    root_depth: u64,
    sel: Selection,
    no_ignore: bool,
    excludes: &[heme_walk::Glob],
    global_ig: &Option<Str>,
    workers: u64,
    out: &mut Results,
) {
    let root_cstr: Bytes = make_root_cstr(root);
    let root_dir: DirFd = match rt::DirFd::open_path_bytes(cstr_slice(&root_cstr), true) {
        Ok(v) => v,
        Err(Errno { code }) => {
            return push_errno(
                &mut out.diagnostics,
                &display_path_bytes(root.view_of()),
                code,
            );
        }
    };
    let mut root_dir_scope = Scoped::new(root_dir, rt::DirFd::close_quiet);
    let root_dir = &mut *root_dir_scope;
    let trust_dev: Option<u64> = local_eof_dev(root_dir);
    let lcfg: heme_walk::RawListConfig = heme_walk::RawListConfig {
        scan_ignore_dots: !no_ignore,
        sort_entries: false,
        files_and_dirs_only: true,
        drop_hidden: !sel.hidden && no_ignore && excludes.is_empty(),
        nul_terminate: true,
        filter_files: true,
        drop_hidden_dirs: false,
        follow: false,
        want_meta: false,
    };
    let mut w: WorkerBuf = WorkerBuf::new();
    let dots: heme_walk::DirMeta = match heme_walk::list_dir_raw(
        root_dir,
        lcfg,
        |leaf| matches!(sel.pick_bytes(leaf), Some(_)),
        &mut w.dent,
        &mut w.names,
        &mut w.items,
    ) {
        Ok(v) => v,
        Err(Errno { code }) => {
            return push_errno(
                &mut out.diagnostics,
                &display_path_bytes(root.view_of()),
                code,
            );
        }
    };
    let iopts: heme_walk::IgnoreOptions = heme_walk::IgnoreOptions {
        report_non_utf8: true,
        no_ignore_dot: false,
        no_ignore_global: false,
        no_ignore_exclude: false,
        no_ignore_files: false,
        ignore_file_case_insensitive: false,
        no_ignore_parent: false,
    };
    let root_ig: heme_walk::RootIgnore = if no_ignore {
        heme_walk::RootIgnore::empty()
    } else {
        let mut werrs: Vec<Str> = Vec::new();
        let rig: heme_walk::RootIgnore = heme_walk::build_root_ignore_with_tool_options(
            cstr_slice(&root_cstr),
            root_dir,
            dots,
            heme_walk::GitIgnorePolicy::ForceRepo,
            global_ig,
            heme_walk::ToolIgnore::Rgignore,
            iopts,
            &mut werrs,
        );
        for e in werrs {
            out.diagnostics.push(Diagnostic {
                message: rt::text(&[&e, &": could not be read"]),
            });
        }
        rig
    };
    let ro: u32 = (heme_walk::join_path_cstr(&root_cstr, b"x").len() as u64 - 2) as u32;
    let cfg: WalkCfg = WalkCfg {
        sel,
        no_ignore,
        rel_off: ro,
        lcfg,
        iopts,
    };
    let mut dig0: heme_walk::DirIgnore = heme_walk::DirIgnore::root(root_ig.in_repo);
    let _ = prep_dir(
        cfg,
        &root_ig,
        excludes,
        root_dir,
        &root_cstr,
        root_depth,
        dots,
        false,
        &mut dig0,
        &mut w,
        &mut out.diagnostics,
    );
    if w.subs.is_empty() {
        return count_kept_with(
            cfg,
            root_dir,
            &root_cstr,
            &w.names,
            &w.kept,
            trust_dev,
            &mut w.read_buf,
            out,
        );
    }
    let pool: Pool = Pool {
        ch: rt::Channel::<RawDirJob>::unbounded(),
        live: rt::Atomic::<u64>::new(w.subs.len() as u64),
        dig_mx: rt::Mutex::new(heme_walk::DigBank::new()),
    };
    send_subs(&mut w.subs, &pool.ch, root_depth + 1, 0);
    fork_down(
        if workers > 1 { workers - 1 } else { 0 },
        cfg,
        root_dir,
        &root_ig,
        excludes,
        &pool,
        trust_dev,
        w,
        &root_cstr,
        out,
    );
    let Pool {
        ch: c2,
        live: l2,
        dig_mx: d2,
    } = pool;
    let _ = rt::Channel::<RawDirJob>::into_vec(c2);
    let _ = rt::Atomic::<u64>::into_inner(l2);
    let _ = rt::Mutex::<heme_walk::DigBank>::into_inner(d2);
}
