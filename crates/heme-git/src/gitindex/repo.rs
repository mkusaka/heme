//! `pkg/gitindex/repo.blood`.
use super::*;

/// Upper bound on a `.git/index` read (256 MiB), rejecting multi-GiB sparse files and device
/// streams before allocating a read buffer.
pub(crate) const MAX_INDEX_BYTES: u64 = 268_435_456;

/// Upper bound on a `.git` or `commondir` pointer file (64 KiB).
pub(crate) const MAX_POINTER_BYTES: u64 = 65_536;

/// Reads one regular file at `path` up to `max_bytes` without blocking on a FIFO or device.
pub(crate) fn read_bounded(path: &str, max_bytes: u64) -> Result<Bytes, IoError> {
    rt::sys::fs::read_regular_bounded(path, max_bytes)
}

// Repository location lives in `git.Repo` (shared across all `pkg/git` modules).
/// Queries `F_GETPATH` on Darwin only when `Fs` yields a real host descriptor pointing to a
/// directory, so virtual layers such as `MemFs` or `SimFs` are never bypassed via host `Libc` and
/// non-directories are rejected before the second open inside `pal_watch_darwin_canonical`.
pub(crate) fn darwin_canonical_dir(path: &str) -> Option<Str> {
    if !cfg!(target_os = "macos") {
        return None;
    }
    let is_native_dir: bool = match 'try_1: {
        let fd: Fd = match rt::sys::fs::open(path, OpenHow::ReadNonBlock) {
            Ok(v) => v,
            Err(e) => break 'try_1 Err(e),
        };
        let _fd_guard = Scoped::new(fd, rt::sys::fs::close_quiet);
        Ok(if !matches!(rt::sys::fs::native_fd(fd), Some(_)) {
            false
        } else {
            matches!(
                (match rt::sys::fs::stat_fd(fd) {
                    Ok(v) => v,
                    Err(e) => break 'try_1 Err(e),
                })
                .kind,
                FileKind::Dir
            )
        })
    } {
        Ok(v) => v,
        Err(IoError { .. }) => false,
    };
    if !is_native_dir {
        return None;
    }
    rt::sys::pal_watch_darwin_canonical(path)
}

/// Whether every `/`-separated segment of `rel` below `root` is a non-empty real directory
/// (`lstat` is `Dir`, never a symlink, empty, `.`, or `..`), so Darwin prefix alignment never
/// matches a tracked directory replaced by a symlink pointing at `target`.
pub(crate) fn is_real_dir_below(root: &str, rel: &str) -> bool {
    if rel.is_empty() {
        return false;
    }
    let flavor: PathFlavor = path_flavor();
    let mut cur: Str = rt::owned(&root);
    let mut start: u64 = 0;
    let mut i: u64 = 0;
    while i <= rel.len() as u64 {
        if i == rel.len() as u64 || rel.as_bytes()[i as usize] == b'/' {
            if i == start {
                return false;
            }
            let seg: Str = Str::from(&rel[start as usize..i as usize]);
            if seg == "." || seg == ".." {
                return false;
            }
            cur = rt::path::join_in(flavor, &cur, &seg);
            let is_dir: bool = match 'try_3: {
                Ok(matches!(
                    (match rt::sys::fs::lstat(&cur) {
                        Ok(v) => v,
                        Err(e) => break 'try_3 Err(e),
                    })
                    .kind,
                    FileKind::Dir
                ))
            } {
                Ok(v) => v,
                Err(IoError { .. }) => false,
            };
            if !is_dir {
                return false;
            }
            start = i + 1;
        }
        i += 1;
    }
    true
}

/// Canonicalizes a directory path to the filesystem's own case and Unicode spelling on Darwin
/// (`F_GETPATH`), falling back to [[std.path.resolve]] on other hosts or non-OS `Fs` layers.
pub(crate) fn canonical_dir(start: &str) -> Result<Str, IoError> {
    if let Some(canon) = darwin_canonical_dir(start) {
        return Ok(canon);
    }
    rt::path::resolve(start)
}

/// Resolves the repository that contains `start` (a directory), walking up until an ancestor holds
/// a `.git` directory or a `.git` file, and reads its `gitdir` and `commondir` pointers.
pub fn resolve(start: &str) -> Result<crate::git::Repo, rt::OneOf2<Error, IoError>> {
    let abs: Str = canonical_dir(start).map_err(rt::OneOf2::B)?;
    resolve_from(&abs, &abs)
}

/// Resolves and reads in one call.
pub fn open_with(
    start: &str,
    options: Options,
) -> Result<(crate::git::Repo, Index), rt::OneOf2<Error, IoError>> {
    let mut repo: crate::git::Repo = resolve(start)?;
    let ix: Index = read_with(&repo.git_dir, options)?;
    if cfg!(target_os = "macos") && !repo.prefix.is_empty() {
        if let Some(aligned) = darwin_align_prefix(&repo, &ix) {
            repo.prefix = aligned;
        }
    }
    Ok((repo, ix))
}

/// Byte offset just past the `k`-th `'/'` in `path` (1-based), or `None` when `path` has fewer
/// than `k` slashes or ends right at that slash (no leaf byte after it).
pub(crate) fn nth_slash_after(path: &[u8], k: u64) -> Option<u64> {
    let mut seen: u64 = 0;
    let mut i: u64 = 0;
    while i < path.len() as u64 {
        if path[i as usize] == b'/' {
            seen += 1;
            if seen == k {
                if i + 1 < path.len() as u64 {
                    return Some(i + 1);
                }
                return None;
            }
        }
        i += 1;
    }
    None
}

pub(crate) fn find_dir_prefix_lo(entries: &[Entry], slab: &[u8], base: &[u8]) -> u64 {
    let mut lo: u64 = 0;
    let mut hi: u64 = entries.len() as u64;
    while lo < hi {
        let mid: u64 = lo + ((hi - lo) >> 1u64);
        if cmp_dir_prefix(slab, entries[mid as usize], base) < 0 {
            lo = mid + 1;
        } else {
            hi = mid;
        }
    }
    lo
}

/// On Darwin APFS, `.git/index` can spell a tracked directory differently from the on-disk
/// `F_GETPATH` name — notably when a directory is physically NFD (`Re\u0301sume\u0301`) while macOS
/// Git's default `core.precomposeUnicode = true` records NFC (`Résumé`) in the index, or when a
/// directory's on-disk case differs from the index on a case-insensitive volume. When `repo.prefix`
/// already matches an index entry byte-for-byte, this returns immediately; otherwise it asks
/// `F_GETPATH` to reconcile candidate index prefixes of the same depth against the canonical target
/// directory so `Index.list` and `tracked_under` match `git -C <dir> ls-files`.
pub(crate) fn darwin_align_prefix(repo: &crate::git::Repo, ix: &Index) -> Option<Str> {
    let depth: u64 = rt::bytes::count_byte(repo.prefix.as_bytes(), b'/');
    if depth == 0 {
        return None;
    }
    let plen: u64 = repo.prefix.len() as u64;
    if ix.sorted && plen > 0 && repo.prefix.as_bytes()[(plen - 1) as usize] == b'/' {
        let entries = &ix.entries[..];
        let slab = &ix.paths[..];
        let base = (&repo.prefix[..(plen - 1) as usize]).as_bytes();
        let lo: u64 = find_dir_prefix_lo(entries, slab, base);
        if (lo < entries.len() as u64 && cmp_dir_prefix(slab, entries[lo as usize], base) == 0)
            || (lo > 0
                && matches!(
                    strip_prefix(entries[(lo - 1) as usize].path(ix), &repo.prefix),
                    Some(_)
                ))
        {
            return None;
        }
    } else {
        for &e in ix.entries.iter() {
            if matches!(strip_prefix(e.path(ix), &repo.prefix), Some(_)) {
                return None;
            }
        }
    }
    let flavor: PathFlavor = path_flavor();
    let target_rel: Str = Str::from(&repo.prefix[..(plen - 1) as usize]);
    let target_abs: Str = rt::path::join_in(flavor, &repo.root, &target_rel);
    let Some(target_canon) = darwin_canonical_dir(&target_abs) else {
        return None;
    };
    let prefix_non_ascii: bool = !rt::bytes::is_ascii(repo.prefix.as_bytes());
    let mut last_cand: Str = Str::new();
    let mut seen: Set<Str> = rt::Set::new();
    for &e in ix.entries.iter() {
        let path = e.path(ix);
        if let Some(end_slash) = nth_slash_after(path, depth) {
            let cand_bytes = &path[..end_slash as usize];
            let eligible: bool = if prefix_non_ascii {
                !rt::bytes::is_ascii(cand_bytes)
            } else {
                rt::bytes::eq_ignore_ascii_case(
                    cand_bytes,
                    0,
                    cand_bytes.len() as u64,
                    &repo.prefix,
                )
            };
            if !eligible {
                continue;
            }
            let last_b = last_cand.as_bytes();
            if !last_b.is_empty() && rt::bytes::eq(cand_bytes, last_b) {
                continue;
            }
            let cand_str: Option<Str> = bytes_to_str(cand_bytes).ok();
            if let Some(cand) = &cand_str {
                if !ix.sorted && !seen.insert(rt::owned(&cand)) {
                    continue;
                }
                last_cand = rt::owned(&cand);
                if is_real_dir_below(&repo.root, &cand[..cand.len() - 1]) {
                    let cand_abs: Str =
                        rt::path::join_in(flavor, &repo.root, &Str::from(&cand[..cand.len() - 1]));
                    if let Some(cand_canon) = darwin_canonical_dir(&cand_abs) {
                        if cand_canon == target_canon {
                            return Some(rt::owned(&cand));
                        }
                    }
                }
            }
        }
    }
    None
}

/// Reads `<git_dir>/index` (bounded to [[MAX_INDEX_BYTES]]); a repository that has never staged
/// anything has no index and answers an empty [[Index]] (matching `opts.object` when not `Auto`).
pub fn read_with(git_dir: &str, options: Options) -> Result<Index, rt::OneOf2<Error, IoError>> {
    let path: Str = rt::path::join_in(path_flavor(), git_dir, "index");
    let bytes: Bytes = match read_bounded(&path, MAX_INDEX_BYTES) {
        Ok(v) => v,
        Err(IoError {
            kind: IoKind::NotFound,
            ..
        }) => {
            let mut empty: Index = Index::empty();
            if matches!(options.object, crate::git::ObjectFormat::Sha256) {
                empty.object = crate::git::ObjectFormat::Sha256;
            }
            return Ok(empty);
        }
        Err(e) => return Err(rt::OneOf2::B(e)),
    };
    Ok(parse_with(&bytes, options).map_err(rt::OneOf2::A)?)
}

/// Lists every tracked path under `start`, relative to `start`, as `git ls-files` prints them.
/// Paths that are not valid UTF-8 fail [[std.Malformed]]; a byte-level consumer such as
/// `bfd --tracked` uses [[open_with]] and [[Index.list]] instead.
pub fn tracked_under(
    start: &str,
    options: Options,
) -> Result<Vec<Str>, rt::OneOf3<Error, IoError, Malformed>> {
    let opened: (crate::git::Repo, Index) = open_with(start, options).map_err(|e| match e {
        rt::OneOf2::A(e) => rt::OneOf3::A(e),
        rt::OneOf2::B(e) => rt::OneOf3::B(e),
    })?;
    let repo = &opened.0;
    let ix = &opened.1;
    let listed: Vec<Listed> = ix.list(&repo.prefix, options);
    let mut out: Vec<Str> = Vec::with_capacity(listed.len());
    for &l in listed.iter() {
        out.push(bytes_to_str(l.path(ix)).map_err(rt::OneOf3::C)?);
    }
    Ok(out)
}

impl Index {
    /// Selects the entries under `prefix` (repo-relative, with or without a trailing `/`, or `""`
    /// for the whole repository) in index order, with each path already stripped of that directory
    /// prefix. A non-empty `prefix` without a trailing `/` matches only at a `/` segment boundary.
    pub fn list(&self, prefix: &str, options: Options) -> Vec<Listed> {
        let entries = &self.entries[..];
        let n: u64 = entries.len() as u64;
        if n == 0 {
            return Vec::new();
        }
        let reject_stage: bool = matches!(options.stages, StagePolicy::Stage0);
        let reject_ext: u16 = opts_reject_ext(options);
        let keep_all: bool = !reject_stage && reject_ext == 0;
        if prefix.is_empty() {
            return collect_listed(entries, 0, n, 0, keep_all, reject_stage, reject_ext);
        }
        let raw_len: u64 = prefix.len() as u64;
        let base_len: u64 = if prefix.as_bytes()[raw_len.wrapping_sub(1) as usize] == b'/' {
            raw_len.wrapping_sub(1)
        } else {
            raw_len
        };
        if base_len >= MAX_PATH {
            return Vec::new();
        }
        let slab = &self.paths[..];
        let base = (&prefix[..base_len as usize]).as_bytes();
        let p32: u32 = base_len.wrapping_add(1) as u32;
        if !self.sorted {
            return list_prefixed_unsorted(
                entries,
                slab,
                base,
                p32,
                keep_all,
                reject_stage,
                reject_ext,
            );
        }
        let lo: u64 = find_dir_prefix_lo(entries, slab, base);
        if lo == n || cmp_dir_prefix(slab, entries[lo as usize], base) > 0 {
            return Vec::new();
        }
        let mut rlo: u64 = lo.wrapping_add(1);
        let mut rhi: u64 = n;
        while rlo < rhi {
            let mid: u64 = rlo.wrapping_add((rhi.wrapping_sub(rlo) >> 1u64));
            if cmp_dir_prefix(slab, entries[mid as usize], base) <= 0 {
                rlo = mid.wrapping_add(1);
            } else {
                rhi = mid;
            }
        }
        collect_listed(entries, lo, rlo, p32, keep_all, reject_stage, reject_ext)
    }
}

#[inline(always)]
pub(crate) fn collect_listed(
    entries: &[Entry],
    lo: u64,
    hi: u64,
    strip: u32,
    keep_all: bool,
    reject_stage: bool,
    reject_ext: u16,
) -> Vec<Listed> {
    let mut out: Vec<Listed> = Vec::with_capacity(hi.wrapping_sub(lo) as usize);
    if keep_all {
        for i in lo..hi {
            let e: Entry = entries[i as usize];
            out.push(Listed {
                entry: e,
                off: e.path_off.wrapping_add(strip),
                len: e.path_len.wrapping_sub(strip),
            });
        }
    } else if reject_stage && reject_ext == 0 {
        for i in lo..hi {
            let e: Entry = entries[i as usize];
            if e.stage == 0 {
                out.push(Listed {
                    entry: e,
                    off: e.path_off.wrapping_add(strip),
                    len: e.path_len.wrapping_sub(strip),
                });
            }
        }
    } else {
        for i in lo..hi {
            let e: Entry = entries[i as usize];
            if (!reject_stage || e.stage == 0) && (e.extended & reject_ext) == 0 {
                out.push(Listed {
                    entry: e,
                    off: e.path_off.wrapping_add(strip),
                    len: e.path_len.wrapping_sub(strip),
                });
            }
        }
    }
    out
}

/// Compares `e`'s path against the directory prefix `base + "/"` in unsigned byte order: `-1`
/// when `path <= base + "/"`, `0` when `base + "/"` is a proper prefix of `path`, `+1` when
/// `path >= base + "0"`.
#[inline]
pub(crate) fn cmp_dir_prefix(slab: &[u8], e: Entry, base: &[u8]) -> i32 {
    let off: u64 = e.path_off as u64;
    let elen: u64 = e.path_len as u64;
    let blen: u64 = base.len() as u64;
    let m: u64 = if elen < blen { elen } else { blen };
    if m > 0 {
        match rt::bytes::cmp(
            &slab[off as usize..off.wrapping_add(m) as usize],
            &base[..m as usize],
        ) {
            Ordering::Less => return -1,
            Ordering::Greater => return 1,
            Ordering::Equal => {}
        }
    }
    if elen <= blen {
        return -1;
    }
    let sep: u8 = slab[off.wrapping_add(blen) as usize];
    if sep < 47 {
        return -1;
    }
    if sep > 47 {
        return 1;
    }
    if elen == blen.wrapping_add(1) { -1 } else { 0 }
}

/// Cold linear fallback for `Index.list` on an unsorted index buffer.
#[cold]
pub(crate) fn list_prefixed_unsorted(
    entries: &[Entry],
    slab: &[u8],
    base: &[u8],
    p32: u32,
    keep_all: bool,
    reject_stage: bool,
    reject_ext: u16,
) -> Vec<Listed> {
    let mut out: Vec<Listed> = Vec::new();
    let blen: u64 = base.len() as u64;
    let plen: u64 = blen.wrapping_add(1);
    for i in 0u64..entries.len() as u64 {
        let e: Entry = entries[i as usize];
        if !keep_all && ((reject_stage && e.stage != 0) || (e.extended & reject_ext) != 0) {
            continue;
        }
        let off: u64 = e.path_off as u64;
        let elen: u64 = e.path_len as u64;
        if elen > plen
            && slab[off.wrapping_add(blen) as usize] == 47
            && (blen == 0
                || rt::bytes::eq(&slab[off as usize..off.wrapping_add(blen) as usize], base))
        {
            out.push(Listed {
                entry: e,
                off: e.path_off.wrapping_add(p32),
                len: e.path_len.wrapping_sub(p32),
            });
        }
    }
    out
}

/// How many bytes of `path` sit after `prefix`, or `None` when the path is outside it. An empty
/// prefix matches every path; any other prefix must be followed by at least one leaf byte, so a
/// prefix naming a directory never lists the directory itself.
pub(crate) fn strip_prefix(path: &[u8], prefix: &str) -> Option<u64> {
    if prefix.is_empty() {
        return Some(0);
    }
    if path.len() <= prefix.len() {
        return None;
    }
    if !rt::bytes::eq(&path[..prefix.len()], prefix.as_bytes()) {
        return None;
    }
    Some(prefix.len() as u64)
}

// ---------------------------------------------------------------------------------------------
// Resolution
// ---------------------------------------------------------------------------------------------
/// Walks up from `dir` looking for a `.git` entry; a found one becomes the repository, and the
/// filesystem root without one is [[Error.NotARepo]].
pub(crate) fn resolve_from(
    dir: &str,
    start: &str,
) -> Result<crate::git::Repo, rt::OneOf2<Error, IoError>> {
    let dot_git: Str = rt::path::join_in(path_flavor(), dir, ".git");
    let found: Option<Stat> = stat_opt(&dot_git).map_err(rt::OneOf2::B)?;
    if let Some(st) = found {
        match st.kind {
            FileKind::Dir => {
                let common_dir: Str = read_commondir(&dot_git)?.unwrap_or_else(|| dot_git.clone());
                return Ok(crate::git::Repo {
                    root: rt::owned(&dir),
                    git_dir: dot_git,
                    common_dir,
                    prefix: prefix_below(dir, start),
                    bare: false,
                });
            }
            FileKind::File => {
                let raw_git_dir: Str = read_gitfile(dir, &dot_git)?;
                let git_dir: Str = resolve_git_dir(&raw_git_dir).map_err(rt::OneOf2::A)?;
                let common_dir: Str = read_commondir(&git_dir)?.unwrap_or_else(|| git_dir.clone());
                return Ok(crate::git::Repo {
                    root: rt::owned(&dir),
                    git_dir,
                    common_dir,
                    prefix: prefix_below(dir, start),
                    bare: false,
                });
            }
            FileKind::Symlink => {
                // A `.git` symlink to a directory is a real repository layout (dotfiles managers and
                // some worktree setups write one). Follow it and require a directory; a relative
                // `commondir` anchors to the resolved directory the link names, not the link path,
                // while a plain symlink without `commondir` keeps `common_dir == git_dir`.
                let target: Str = resolve_git_dir(&dot_git).map_err(rt::OneOf2::A)?;
                let common_dir: Str = read_commondir(&target)?.unwrap_or_else(|| dot_git.clone());
                return Ok(crate::git::Repo {
                    root: rt::owned(&dir),
                    git_dir: dot_git,
                    common_dir,
                    prefix: prefix_below(dir, start),
                    bare: false,
                });
            }
            FileKind::Other => return Err(rt::OneOf2::A(Error::BadGitFile)),
        }
    }
    let parent: Option<Str> = parent_dir(dir);
    match &parent {
        Some(up) => resolve_from(up, start),
        None => Err(rt::OneOf2::A(Error::NotARepo)),
    }
}

/// The native path flavor: Windows syntax when compiling for Win32, POSIX everywhere else.
pub(crate) fn path_flavor() -> PathFlavor {
    rt::path::host_flavor()
}

/// `p`'s parent directory under `flavor`, or `None` at a filesystem root. Separator-aware, so
/// `C:\a\b` climbs through `C:\a` and `C:\` and a lone `C:` has no parent.
pub(crate) fn parent_dir_in(flavor: PathFlavor, p: &str) -> Option<Str> {
    rt::path::parent_in(flavor, p).ok()
}

/// [[parent_dir_in]] under the host's path flavor.
pub(crate) fn parent_dir(p: &str) -> Option<Str> {
    parent_dir_in(path_flavor(), p)
}

/// `start` relative to `root` under `flavor`, as the prefix [[Index.list]] matches: always
/// `/`-separated and ending in `/` on Windows (where `\` is a separator), while preserving literal
/// `\` filename bytes on POSIX.
pub(crate) fn prefix_below_in(flavor: PathFlavor, root: &str, start: &str) -> Str {
    let rel: Str = rt::path::relative_in(flavor, root, start);
    if rel == "." {
        return Str::new();
    }
    let norm_own__;
    let norm: &str = if matches!(flavor, PathFlavor::Windows) {
        norm_own__ = rt::text::replace(&rel, "\\", "/");
        &*norm_own__
    } else {
        &rel
    };
    rt::str_concat(norm, "/")
}

/// [[prefix_below_in]] under the host's path flavor.
pub(crate) fn prefix_below(root: &str, start: &str) -> Str {
    prefix_below_in(path_flavor(), root, start)
}

/// Anchors `raw` against `base` without collapsing `..`, so [[std.sys.Fs.resolve]] expands symlinks
/// ahead of `..` first (and preserving `base`'s drive prefix for bare-rooted Windows paths).
pub(crate) fn join_anchored_in(flavor: PathFlavor, base: &str, raw: &str) -> Str {
    rt::path::join_in(flavor, base, raw)
}

/// A path written inside a `.git` or `commondir` file under `flavor`: absolute stays as written,
/// a relative one is joined to `base`, and either is lexically normalized (`C:\a\..\b` -> `C:\b`).
pub(crate) fn anchored_path_in(flavor: PathFlavor, base: &str, raw: &str) -> Str {
    rt::path::normalize_in(flavor, &join_anchored_in(flavor, base, raw))
}

/// Resolves `path` through symbolic links (catching symlink cycles and anchoring any relative
/// `commondir` to the real target) and requires an existing directory. `Fs.resolve` rejects
/// missing and non-directory components before `..`, while still leaving missing trailing
/// components folded; statting the original `path` with `stat_follow_os` first checks the raw
/// path traverses and names an existing directory (including through symlink targets), and the
/// post-resolve `stat` confirms the resolved entry itself is a directory.
pub(crate) fn resolve_git_dir(path: &str) -> Result<Str, Error> {
    let raw_st: Stat = match rt::sys::fs::stat_follow_os(&rt::OsPath::from_str(path)) {
        Ok(v) => v,
        Err(IoError { .. }) => return Err(Error::BadGitFile),
    };
    if !matches!(raw_st.kind, FileKind::Dir) {
        return Err(Error::BadGitFile);
    }
    let target: Str = match rt::sys::fs::resolve(path) {
        Ok(v) => v,
        Err(IoError { .. }) => return Err(Error::BadGitFile),
    };
    let st: Stat = match rt::sys::fs::stat(&target) {
        Ok(v) => v,
        Err(IoError { .. }) => return Err(Error::BadGitFile),
    };
    if !matches!(st.kind, FileKind::Dir) {
        return Err(Error::BadGitFile);
    }
    Ok(target)
}

/// `Fs.stat` as an `Option`: `NotFound` and `NotDir` answer `None` so the climb keeps looking in
/// the next ancestor, while permission and I/O errors propagate instead of climbing silently into
/// an ancestor repository.
pub(crate) fn stat_opt(path: &str) -> Result<Option<Stat>, IoError> {
    Ok(
        match 'try_14: {
            Ok(Some(match rt::sys::fs::stat(path) {
                Ok(v) => v,
                Err(e) => break 'try_14 Err(e),
            }))
        } {
            Ok(v) => v,
            Err(IoError {
                kind: IoKind::NotFound,
                ..
            }) => None,
            Err(IoError {
                kind: IoKind::NotDir,
                ..
            }) => None,
            Err(e) => return Err(e),
        },
    )
}

/// Length of `b` excluding trailing CR and LF bytes, preserving spaces or tabs that are legal in
/// directory names.
pub(crate) fn eol_trimmed_len(b: &[u8]) -> u64 {
    let mut end: u64 = b.len() as u64;
    while end > 0 && (b[(end - 1) as usize] == b'\n' || b[(end - 1) as usize] == b'\r') {
        end -= 1;
    }
    end
}

/// Reads a single-line pointer file (`.git` or `commondir`) bounded to [[MAX_POINTER_BYTES]],
/// mapping `IoKind.Invalid` (oversized or non-regular files such as a FIFO or device) to
/// [[Error.BadGitFile]] while propagating other `std.sys.IoError` failures (such as `IsDir` or
/// `Denied`), and rejecting invalid UTF-8, NUL bytes, embedded line breaks, and empty values
/// while stripping only trailing CR/LF (preserving spaces).
pub(crate) fn read_pointer_line(path: &str) -> Result<Str, rt::OneOf2<Error, IoError>> {
    let bytes: Bytes = match read_bounded(path, MAX_POINTER_BYTES) {
        Ok(v) => v,
        Err(IoError {
            kind: IoKind::Invalid,
            ..
        }) => return Err(rt::OneOf2::A(Error::BadGitFile)),
        Err(e) => return Err(rt::OneOf2::B(e)),
    };
    let raw = &bytes[..];
    if rt::bytes::find_byte(raw, 0, raw.len() as u64, 0) < raw.len() as u64 {
        return Err(rt::OneOf2::A(Error::BadGitFile));
    }
    let text: Str = match bytes_to_str(raw) {
        Ok(v) => v,
        Err(Malformed { .. }) => return Err(rt::OneOf2::A(Error::BadGitFile)),
    };
    let end: u64 = eol_trimmed_len(text.as_bytes());
    if end == 0 {
        return Err(rt::OneOf2::A(Error::BadGitFile));
    }
    let line: Str = Str::from(&text[..end as usize]);
    if rt::bytes::find_byte2(line.as_bytes(), 0, line.len() as u64, b'\n', b'\r')
        < line.len() as u64
    {
        return Err(rt::OneOf2::A(Error::BadGitFile));
    }
    Ok(line)
}

/// Reads the `gitdir: <path>` pointer of a linked-worktree or separate-git-dir `.git` file,
/// matching Git's exact `gitdir: ` prefix.
pub(crate) fn read_gitfile(root: &str, path: &str) -> Result<Str, rt::OneOf2<Error, IoError>> {
    let line: Str = read_pointer_line(path)?;
    if line.len() <= 8 || !rt::text::starts_with(&line, "gitdir: ") {
        return Err(rt::OneOf2::A(Error::BadGitFile));
    }
    let raw: Str = Str::from(&line[8..line.len()]);
    Ok(join_anchored_in(path_flavor(), root, &raw))
}

/// Reads and resolves `<git_dir>/commondir` (anchored to `git_dir` before expanding symlinks)
/// when present, and answers `None` when the file is absent.
pub(crate) fn read_commondir(git_dir: &str) -> Result<Option<Str>, rt::OneOf2<Error, IoError>> {
    let path: Str = rt::path::join_in(path_flavor(), git_dir, "commondir");
    let raw: Str = match read_pointer_line(&path) {
        Ok(v) => v,
        Err(rt::OneOf2::B(IoError {
            kind: IoKind::NotFound,
            ..
        })) => return Ok(None),
        Err(e) => return Err(e),
    };
    Ok(Some(
        resolve_git_dir(&join_anchored_in(path_flavor(), git_dir, &raw)).map_err(rt::OneOf2::A)?,
    ))
}
