//! `bgrep`-specific path display formatting and thin wrappers over `pkg/walk`'s raw-dirent
//! directory listing (`walk.list_dir_raw`), hierarchical ignore state (`walk.RootIgnore` /
//! `walk.DirIgnore`), and zero-alloc glob filters (`walk.exclude_verdict_entry` / `walk.allowed_entry`).
use crate::*;

/// Whether walked paths strip a leading `./` emitted by an implicit `.` root.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RootPrefix {
    Keep,
    StripDot,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ListCfg {
    pub has_excludes: bool,
    pub sort_entries: bool,
}

/// Device + inode pair for `-L` / `--follow` ancestor symlink-loop detection.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DevIno {
    pub dev: usize,
    pub ino: usize,
}

#[inline]
pub fn dir_dev_ino(dir: &os::DirFd) -> Option<DevIno> {
    (|| -> Result<Option<DevIno>, os::Errno> {
        let st = dir.borrow().fstat()?;
        Ok(Some(DevIno {
            dev: sys::stat_dev(st),
            ino: sys::stat_ino(st),
        }))
    })()
    .unwrap_or(None)
}

/// Whether `--one-file-system` (`rg -x`) makes `names[off..off + len]` a mount boundary: a
/// child directory whose `st_dev` differs from its parent's is never descended into.
/// Comparing a child with its own parent is the same skip `rg` makes against the walk root,
/// because a walk that never enters a crossing subdirectory can never reach anything below it.
/// `-L` stats the link's target (the directory the walk would enter); every other entry is
/// already a real directory. An unreadable child is not skipped here: opening it reports the error.
pub fn one_fs_crosses(
    opts: &Options,
    dir: &os::DirFd,
    names: &[u8],
    off: usize,
    len: usize,
) -> bool {
    if !opts.one_file_system {
        return false;
    }
    let Some(DevIno {
        dev: parent_dev, ..
    }) = dir_dev_ino(dir)
    else {
        return false;
    };
    let flags: i32 = if opts.follow {
        0
    } else {
        os::AT_SYMLINK_NOFOLLOW
    };
    let mut st = sys::zero_stat();
    match dir.fstatat_in(names, off, len, &mut st, flags) {
        Ok(v) => v,
        Err(os::Errno { .. }) => {
            return false;
        }
    }
    sys::stat_dev(st) != parent_dev
}

#[inline]
pub fn clone_dev_inos(anc: &[DevIno]) -> Vec<DevIno> {
    if anc.is_empty() {
        return Vec::new();
    }
    let mut out = Vec::with_capacity(anc.len());
    for a in anc {
        out.push(*a);
    }
    out
}

#[inline]
pub fn ancestors_contain(anc: &[DevIno], id: DevIno) -> bool {
    for a in anc {
        if a.dev == id.dev && a.ino == id.ino {
            return true;
        }
    }
    false
}

#[inline]
pub fn can_descend_depth(opts: &Options, cur_depth: usize) -> bool {
    match opts.max_depth {
        Some(md) => cur_depth + 1 < md,
        None => true,
    }
}

#[inline]
pub fn gitignore_policy(opts: &Options) -> walker::GitIgnorePolicy {
    if opts.no_ignore_vcs {
        walker::GitIgnorePolicy::Never
    } else if opts.no_require_git {
        walker::GitIgnorePolicy::Always
    } else {
        walker::GitIgnorePolicy::RepoOnly
    }
}

/// Whether the walk treats the root as inside a git repository (`--no-require-git` forces it,
/// so `.gitignore` rules apply outside a repo just like `rg --no-require-git`).
/// Translates `bgrep`'s per-source ignore switches into `pkg/walk`'s `walk.IgnoreOptions`, so
/// every walker (`seq_walk`, `par_walk`, `unsorted_walk`, `--files`, `--sort modified`) reads
/// .ignore/.rgignore, .git/info/exclude, the global gitignore, and --ignore-file rules the way
/// `rg` does. One conversion states each flag once for all walk paths.
pub fn ignore_opts(opts: &Options) -> walker::IgnoreOptions {
    walker::IgnoreOptions {
        no_ignore_dot: opts.no_ignore_dot,
        no_ignore_global: opts.no_ignore_global,
        no_ignore_exclude: opts.no_ignore_exclude,
        no_ignore_files: opts.no_ignore_files,
        ignore_file_case_insensitive: opts.ignore_file_case_insensitive,
        ..walker::IgnoreOptions::default()
    }
}

#[inline]
pub fn ignore_in_repo(opts: &Options, root_in_repo: bool) -> bool {
    root_in_repo || (opts.no_require_git && !opts.no_ignore_vcs)
}

/// An empty root ignore state that still carries the `--ignore-file` switches: rules named by
/// `--ignore-file` outlive `--no-ignore` and `--no-ignore-parent` (only `--no-ignore-files`
/// drops them), and they keep `--ignore-file-case-insensitive`.
pub fn empty_root_ignore(opts: &Options) -> walker::RootIgnore {
    walker::RootIgnore {
        root: walker::Ignore::empty(),
        global: walker::Ignore::empty(),
        custom: walker::Ignore::empty(),
        in_repo: false,
        custom_on: !opts.no_ignore_files,
        custom_fold: opts.ignore_file_case_insensitive,
    }
}

/// Builds a root's ignore state, honouring `--no-ignore-parent` by keeping only the root
/// directory's own rules (the ancestor half lives in the discarded `RootIgnore.root`).
pub fn build_root_ignore_scoped(
    root_path: &[u8],
    root_dir: &os::DirFd,
    dots: walker::DirMeta,
    global_ignore: Option<&Vec<u8>>,
    opts: &Options,
    errors: &mut Vec<String>,
) -> walker::RootIgnore {
    if opts.no_ignore {
        return empty_root_ignore(opts);
    }
    let full = walker::build_root_ignore_options(
        root_path,
        root_dir,
        dots,
        gitignore_policy(opts),
        global_ignore,
        ignore_opts(opts),
        errors,
    );
    if !opts.no_ignore_parent {
        return full;
    }
    walker::RootIgnore {
        root: walker::Ignore::empty(),
        global: full.global,
        custom: full.custom,
        in_repo: full.in_repo,
        custom_on: full.custom_on,
        custom_fold: full.custom_fold,
    }
}

/// The root `DirIgnore`: under `--no-ignore-parent` it carries the root directory's own ignore
/// rules (loaded here instead of from the discarded ancestor chain), else it starts empty.
pub fn root_dir_ignore(
    root_dir: &os::DirFd,
    root_path: &[u8],
    dots: walker::DirMeta,
    opts: &Options,
    in_repo: bool,
    errors: &mut Vec<String>,
) -> walker::DirIgnore {
    let mut dig = walker::DirIgnore::root(in_repo);
    if opts.no_ignore || !opts.no_ignore_parent {
        return dig;
    }
    let _ = dig.extend_in_dir_options(
        root_dir,
        root_path,
        b"",
        &dots,
        gitignore_policy(opts),
        &ignore_opts(opts),
        errors,
    );
    dig
}

/// Returns `true` if the walked entry `names[off..off+len]` strictly exceeds `--max-filesize`.
#[inline]
pub fn file_exceeds_max_size(
    dir: &os::DirFd,
    names: &[u8],
    off: usize,
    len: usize,
    opts: &Options,
) -> bool {
    let max_sz: usize = match opts.max_filesize {
        Some(v) => v,
        None => {
            return false;
        }
    };
    let mut st = sys::zero_stat();
    let flags: i32 = if opts.follow {
        0
    } else {
        os::AT_SYMLINK_NOFOLLOW
    };
    let ok = (|| -> Result<bool, os::Errno> {
        dir.fstatat_in(names, off, len, &mut st, flags)?;
        Ok(true)
    })()
    .unwrap_or(false);
    if !ok {
        return false;
    }
    let sz = sys::stat_size(st);
    sz > 0 && sz as usize > max_sz
}

/// Returns the `errno` for a broken symlink encountered under `-L` / `--follow`.
pub fn broken_symlink_errno(dir: &os::DirFd, names: &[u8], off: usize, len: usize) -> i32 {
    let mut st = sys::zero_stat();
    match (|| -> Result<i32, os::Errno> {
        dir.fstatat_in(names, off, len, &mut st, 0)?;
        Ok(os::ENOENT)
    })() {
        Ok(v) => v,
        Err(os::Errno { code }) => code,
    }
}

/// Formats a symlink loop warning message matching `rg -L`.
pub fn fmt_loop_msg(path: &[u8]) -> String {
    let p = path_lossy(path);
    format!("hgrep: File system loop found: {p} points to an ancestor")
}

/// Formats a walk error (preserving pre-formatted `bgrep: ...` diagnostics).
pub fn fmt_walk_err(bad: &str) -> String {
    if bad.starts_with("hgrep: ") {
        bad.to_string()
    } else {
        format!("hgrep: {bad}: could not be read")
    }
}

/// Resolves raw unreadable ignore-file paths reported by `pkg/walk` into OS `errno` messages.
pub fn resolve_walk_errors(errs: &mut [String]) {
    for err in errs.iter_mut() {
        let bad = err.clone();
        if !bad.starts_with("hgrep: ") {
            match os::open(&bad, os::O_RDONLY, 0) {
                Ok(fd) => {
                    os::close_quiet(fd);
                }
                Err(os::Errno { code }) => {
                    *err = fmt_errno_msg(bad.as_bytes(), code);
                }
            }
        }
    }
}

/// Loads extra `--ignore-file` paths into `root_ig.custom` in CLI order. `root_prefix` is the
/// walked root's path relative to the cwd (empty for `.` or the cwd itself, via
/// `glob_prefix_for`), so a leading `/` pattern anchors where `ripgrep` anchors it: for
/// `--ignore-file ig sub`, `/sub/x.txt` matches and `/x.txt` does not.
pub fn load_custom_ignore_files(
    root_ig: &mut walker::RootIgnore,
    opts: &Options,
    root_prefix: &str,
) {
    if opts.no_ignore_files || (opts.ignore_files.is_empty() && opts.raw_ignore_files.is_empty()) {
        return;
    }
    let use_raw = opts.raw_ignore_files.len() == opts.ignore_files.len();
    let count: usize = if use_raw {
        opts.raw_ignore_files.len()
    } else {
        opts.ignore_files.len()
    };
    for idx in 0..count {
        let os_p = if use_raw {
            opts.raw_ignore_files[idx].clone()
        } else {
            path::OsPath::from_str(&opts.ignore_files[idx])
        };
        let res = match (|| -> Result<Result<Option<Vec<u8>>, i32>, os::Errno> {
            Ok(Ok(walker::read_ignore_path_bytes(os_p.view_of())?))
        })() {
            Ok(v) => v,
            Err(os::Errno { code }) => Err(code),
        };
        match &res {
            Ok(Some(data)) => {
                root_ig.add_custom_ignore_bytes(root_prefix.as_bytes(), &data[..]);
            }
            Ok(None) => {}
            Err(code) => {
                if !opts.no_messages {
                    sys::Stdio::eprintln(&fmt_errno_msg(os_p.display_safe().as_bytes(), *code));
                }
            }
        }
    }
}

/// Canonical path separator byte under `flavor` (`'/'` on POSIX, `'\\'` on Windows).
#[inline]
pub fn path_sep_for(flavor: path::PathFlavor) -> u8 {
    match flavor {
        path::PathFlavor::Posix => b'/',
        path::PathFlavor::Windows => b'\\',
    }
}

/// Whether appending a child segment onto `prefix` requires inserting a separator under `flavor`:
/// skips empty strings, bare Windows drive prefixes (`C:`), and existing trailing separators.
#[inline]
pub fn needs_path_sep_in(flavor: path::PathFlavor, prefix: &[u8]) -> bool {
    let n = prefix.len();
    if n == 0 {
        return false;
    }
    if matches!(flavor, path::PathFlavor::Windows)
        && n == 2
        && is_ascii_alpha(prefix[0])
        && prefix[1] == b':'
    {
        return false;
    }
    !path::is_sep_in(flavor, prefix[n - 1])
}

/// NUL-terminated copy of raw path bytes, for the descriptor-relative walkers.
pub fn make_cstr_bytes(s: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(s.len() + 1);
    out.extend_from_slice(s);
    out.push(0);
    out
}

/// Owned copy of raw path bytes (`std.bytes.Bytes` from a borrowed slice).
pub fn path_bytes(b: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(b.len());
    out.extend_from_slice(b);
    out
}

/// \`p\` as diagnostic text: paths themselves stay bytes end to end, so only messages decode.
pub fn path_lossy(p: &[u8]) -> String {
    from_utf8_lossy(p)
}

/// Lexicographic byte order, the order \`rg --sort path\` and path tie-breaks use.
pub fn path_cmp(a: &[u8], b: &[u8]) -> Ordering {
    let n: usize = if a.len() < b.len() { a.len() } else { b.len() };
    let mut i: usize = 0;
    while i < n {
        let x = a[i];
        let y = b[i];
        if x != y {
            return if x < y {
                Ordering::Less
            } else {
                Ordering::Greater
            };
        }
        i += 1;
    }
    a.len().cmp(&b.len())
}

/// Appends \`source\` to \`out\`, rewriting every \`from\` byte to \`to\`: a byte splice that never
/// decodes UTF-8, so a name like \`a\xffb\` crosses over with its raw 0xFF intact.
pub fn push_replaced(out: &mut Vec<u8>, source: &[u8], from: u8, to: u8) {
    let mut run_start: usize = 0;
    for i in 0..source.len() {
        if source[i] == from {
            if i > run_start {
                out.extend_from_slice(&source[run_start..i]);
            }
            out.push(to);
            run_start = i + 1;
        }
    }
    if run_start < source.len() {
        out.extend_from_slice(&source[run_start..]);
    }
}

pub fn join_rel_bytes_in(flavor: path::PathFlavor, parent: &[u8], leaf: &[u8]) -> Vec<u8> {
    if parent.is_empty() {
        return path_bytes(leaf);
    }
    if leaf.is_empty() {
        return path_bytes(parent);
    }
    let need_sep = needs_path_sep_in(flavor, parent);
    let mut out = Vec::with_capacity(parent.len() + leaf.len() + (if need_sep { 1 } else { 0 }));
    out.extend_from_slice(parent);
    if need_sep {
        out.push(path_sep_for(flavor));
    }
    out.extend_from_slice(leaf);
    out
}

pub fn join_rel_bytes(parent: &[u8], leaf: &[u8]) -> Vec<u8> {
    join_rel_bytes_in(path::host_flavor(), parent, leaf)
}

pub fn join_rel_paths_in(flavor: path::PathFlavor, parent: &[u8], leaf: &[u8]) -> String {
    let b = join_rel_bytes_in(flavor, parent, leaf);
    path_lossy(&b[..])
}

pub fn join_root_rel_bytes_in(flavor: path::PathFlavor, root: &[u8], rel: &[u8]) -> Vec<u8> {
    if rel.is_empty() {
        return path_bytes(root);
    }
    if root.is_empty() {
        return path_bytes(rel);
    }
    let need_sep = needs_path_sep_in(flavor, root);
    let mut out = Vec::with_capacity(root.len() + rel.len() + (if need_sep { 1 } else { 0 }));
    out.extend_from_slice(root);
    if need_sep {
        out.push(path_sep_for(flavor));
    }
    out.extend_from_slice(rel);
    out
}

pub fn join_root_rel_bytes(root: &[u8], rel: &[u8]) -> Vec<u8> {
    join_root_rel_bytes_in(path::host_flavor(), root, rel)
}

pub fn join_root_rel_in(flavor: path::PathFlavor, root: &[u8], rel: &[u8]) -> String {
    let b = join_root_rel_bytes_in(flavor, root, rel);
    path_lossy(&b[..])
}

pub fn join_root_rel(root: &[u8], rel: &[u8]) -> String {
    join_root_rel_in(path::host_flavor(), root, rel)
}

pub fn make_shown_prefix_bytes_in(
    root: &[u8],
    prefix_mode: RootPrefix,
    flavor: path::PathFlavor,
) -> Vec<u8> {
    if matches!(prefix_mode, RootPrefix::StripDot) && root == b"." {
        return Vec::new();
    }
    if !needs_path_sep_in(flavor, root) {
        return path_bytes(root);
    }
    let mut out = Vec::with_capacity(root.len() + 1);
    out.extend_from_slice(root);
    out.push(path_sep_for(flavor));
    out
}

#[inline]
pub fn make_shown_prefix_bytes(root: &[u8], prefix_mode: RootPrefix) -> Vec<u8> {
    make_shown_prefix_bytes_in(root, prefix_mode, path::host_flavor())
}

pub fn format_shown_leaf_bytes_in(
    shown_prefix: &[u8],
    parent_rel: &[u8],
    leaf: &[u8],
    need_path: bool,
    flavor: path::PathFlavor,
) -> Vec<u8> {
    if !need_path {
        return Vec::new();
    }
    let sep = path_sep_for(flavor);
    let mut out = Vec::with_capacity(shown_prefix.len() + parent_rel.len() + leaf.len() + 1);
    out.extend_from_slice(shown_prefix);
    if !parent_rel.is_empty() {
        if matches!(flavor, path::PathFlavor::Windows) {
            push_replaced(&mut out, parent_rel, b'/', sep);
        } else {
            out.extend_from_slice(parent_rel);
        }
        if needs_path_sep_in(flavor, parent_rel) {
            out.push(sep);
        }
    }
    out.extend_from_slice(leaf);
    out
}

#[inline]
pub fn format_shown_leaf(
    shown_prefix: &[u8],
    parent_rel: &[u8],
    leaf: &[u8],
    need_path: bool,
) -> Vec<u8> {
    format_shown_leaf_bytes_in(
        shown_prefix,
        parent_rel,
        leaf,
        need_path,
        path::host_flavor(),
    )
}

/// Formats the directory prefix of a shown path (`shown_prefix + parent_rel + sep`) into reusable
/// `out` so each leaf in the same directory only truncates and appends its own filename.
pub fn format_shown_dir_into(out: &mut Vec<u8>, shown_prefix: &[u8], parent_rel: &[u8]) {
    let flavor = path::host_flavor();
    let sep = path_sep_for(flavor);
    out.clear();
    out.extend_from_slice(shown_prefix);
    if !parent_rel.is_empty() {
        if matches!(flavor, path::PathFlavor::Windows) {
            push_replaced(out, parent_rel, b'/', sep);
        } else {
            out.extend_from_slice(parent_rel);
        }
        if needs_path_sep_in(flavor, parent_rel) {
            out.push(sep);
        }
    }
}

pub fn current_cwd() -> Option<String> {
    sys::cwd().ok()
}

#[inline]
pub fn is_win_tail_sep(verbatim: bool, b: u8) -> bool {
    if verbatim {
        b == b'\\'
    } else {
        path::is_sep_in(path::PathFlavor::Windows, b)
    }
}

#[inline]
pub fn win_trim_floor(p: path::WinPrefix) -> usize {
    match p.kind {
        path::WinPrefixKind::DriveAbs
        | path::WinPrefixKind::VerbatimDrive
        | path::WinPrefixKind::Rooted => p.root_end,
        path::WinPrefixKind::Unc
        | path::WinPrefixKind::VerbatimUnc
        | path::WinPrefixKind::Verbatim
        | path::WinPrefixKind::Device
        | path::WinPrefixKind::DriveRel => p.prefix_end,
        path::WinPrefixKind::Relative => 0,
    }
}

pub fn win_ci_eq_range(
    a: &str,
    alo: usize,
    ahi: usize,
    b: &str,
    blo: usize,
    bhi: usize,
    fold_seps: bool,
) -> bool {
    let n = ahi - alo;
    if n != bhi - blo {
        return false;
    }
    for i in 0..n {
        let ca = a.as_bytes()[alo + i];
        let cb = b.as_bytes()[blo + i];
        if fold_seps
            && path::is_sep_in(path::PathFlavor::Windows, ca)
            && path::is_sep_in(path::PathFlavor::Windows, cb)
        {
            continue;
        }
        if text::ascii_upper(ca) != text::ascii_upper(cb) {
            return false;
        }
    }
    true
}

pub fn win_same_volume(s: &str, sp: path::WinPrefix, c: &str, cp: path::WinPrefix) -> bool {
    match sp.kind {
        path::WinPrefixKind::DriveAbs | path::WinPrefixKind::VerbatimDrive => match cp.kind {
            path::WinPrefixKind::DriveAbs | path::WinPrefixKind::VerbatimDrive => {
                sp.drive == cp.drive
            }
            _ => false,
        },
        path::WinPrefixKind::Unc => match cp.kind {
            path::WinPrefixKind::Unc => {
                win_ci_eq_range(s, 2, sp.prefix_end, c, 2, cp.prefix_end, true)
            }
            path::WinPrefixKind::VerbatimUnc => {
                win_ci_eq_range(s, 2, sp.prefix_end, c, 8, cp.prefix_end, true)
            }
            _ => false,
        },
        path::WinPrefixKind::VerbatimUnc => match cp.kind {
            path::WinPrefixKind::VerbatimUnc => {
                win_ci_eq_range(s, 8, sp.prefix_end, c, 8, cp.prefix_end, false)
            }
            path::WinPrefixKind::Unc => {
                win_ci_eq_range(s, 8, sp.prefix_end, c, 2, cp.prefix_end, true)
            }
            _ => false,
        },
        path::WinPrefixKind::Rooted => matches!(cp.kind, path::WinPrefixKind::Rooted),
        path::WinPrefixKind::Verbatim => {
            matches!(cp.kind, path::WinPrefixKind::Verbatim)
                && win_ci_eq_range(s, 4, sp.prefix_end, c, 4, cp.prefix_end, false)
        }
        path::WinPrefixKind::Device => {
            matches!(cp.kind, path::WinPrefixKind::Device)
                && win_ci_eq_range(s, 2, sp.prefix_end, c, 2, cp.prefix_end, true)
        }
        path::WinPrefixKind::Relative | path::WinPrefixKind::DriveRel => false,
    }
}

pub fn win_strip_tail_prefix(
    s: &str,
    s_lo: usize,
    s_hi: usize,
    s_verb: bool,
    c: &str,
    c_lo: usize,
    c_hi: usize,
    c_verb: bool,
) -> Option<usize> {
    if c_lo >= c_hi {
        return Some(s_lo);
    }
    let mut si = s_lo;
    let mut ci = c_lo;
    while ci < c_hi {
        if si >= s_hi {
            return None;
        }
        let c_start = ci;
        while ci < c_hi && !is_win_tail_sep(c_verb, c.as_bytes()[ci]) {
            ci += 1;
        }
        let s_start = si;
        while si < s_hi && !is_win_tail_sep(s_verb, s.as_bytes()[si]) {
            si += 1;
        }
        let clen = ci - c_start;
        let slen = si - s_start;
        if clen != slen {
            return None;
        }
        for k in 0..clen {
            if text::ascii_upper(s.as_bytes()[s_start + k])
                != text::ascii_upper(c.as_bytes()[c_start + k])
            {
                return None;
            }
        }
        while ci < c_hi && is_win_tail_sep(c_verb, c.as_bytes()[ci]) {
            ci += 1;
        }
        while si < s_hi && is_win_tail_sep(s_verb, s.as_bytes()[si]) {
            si += 1;
        }
    }
    Some(si)
}

/// Converts a Windows relative slice `s[lo..hi]` into `'/'`-separated form for `BaseKind.Ancestor`
/// and glob matching, collapsing any repeated separator runs.
pub fn win_rel_to_posix(s: &str, lo: usize, hi: usize) -> String {
    if hi <= lo {
        return String::new();
    }
    let mut out = String::with_capacity(hi - lo);
    let mut run_start = lo;
    let mut i = lo;
    while i < hi {
        if !path::is_sep_in(path::PathFlavor::Windows, s.as_bytes()[i]) {
            i += 1;
            continue;
        }
        if i > run_start {
            out.push_str(&s[run_start..i]);
        }
        while i < hi && path::is_sep_in(path::PathFlavor::Windows, s.as_bytes()[i]) {
            i += 1;
        }
        out.push(b'/' as char);
        run_start = i;
    }
    if run_start < hi {
        out.push_str(&s[run_start..hi]);
    }
    out
}

/// Rewrites `'\\'` to `'/'` across `s[0..hi]` without collapsing leading UNC `//`.
pub fn win_slashed_prefix(s: &str, hi: usize) -> String {
    let mut out = String::with_capacity(hi);
    let mut run_start: usize = 0;
    for i in 0..hi {
        if s.as_bytes()[i] == b'\\' {
            if i > run_start {
                out.push_str(&s[run_start..i]);
            }
            out.push(b'/' as char);
            run_start = i + 1;
        }
    }
    if run_start < hi {
        out.push_str(&s[run_start..hi]);
    }
    out
}

/// Computes the cwd-relative glob / `--ignore-file` anchor prefix for `shown_prefix` under `flavor`.
/// Under `PathFlavor.Windows`, drive letters and UNC volume names compare ASCII case-insensitively,
/// `'/'` and `'\\'` match interchangeably, `./` and `.\` runs are stripped, and output is
/// `'/'`-separated so `BaseKind.Ancestor` rules match exact gitignore syntax. Under
/// `PathFlavor.Posix`, literal `'\\'` bytes in filenames are preserved untouched.
pub fn glob_prefix_with_cwd_in(shown_prefix: &str, cwd: &str, flavor: path::PathFlavor) -> String {
    match flavor {
        path::PathFlavor::Posix => {
            if path::is_abs_in(path::PathFlavor::Posix, shown_prefix) {
                let mut shi = shown_prefix.len();
                while shi > 1 && shown_prefix.as_bytes()[shi - 1] == b'/' {
                    shi -= 1;
                }
                let s = &shown_prefix[..shi];
                if path::is_abs_in(path::PathFlavor::Posix, cwd) {
                    let mut chi = cwd.len();
                    while chi > 1 && cwd.as_bytes()[chi - 1] == b'/' {
                        chi -= 1;
                    }
                    let c = &cwd[..chi];
                    if s == c {
                        return String::new();
                    }
                    if c == "/" {
                        let mut rlo: usize = 1;
                        while rlo < s.len() && s.as_bytes()[rlo] == b'/' {
                            rlo += 1;
                        }
                        return if rlo < s.len() {
                            s[rlo..].to_string()
                        } else {
                            String::new()
                        };
                    }
                    if s.len() > c.len() && s.starts_with(c) && s.as_bytes()[c.len()] == b'/' {
                        let mut rlo = c.len() + 1;
                        while rlo < s.len() && s.as_bytes()[rlo] == b'/' {
                            rlo += 1;
                        }
                        return if rlo < s.len() {
                            s[rlo..].to_string()
                        } else {
                            String::new()
                        };
                    }
                }
                return s.to_string();
            }
            let mut lo: usize = 0;
            while lo + 2 <= shown_prefix.len()
                && shown_prefix.as_bytes()[lo] == b'.'
                && shown_prefix.as_bytes()[lo + 1] == b'/'
            {
                lo += 2;
                while lo < shown_prefix.len() && shown_prefix.as_bytes()[lo] == b'/' {
                    lo += 1;
                }
            }
            let mut hi = shown_prefix.len();
            while hi > lo && shown_prefix.as_bytes()[hi - 1] == b'/' {
                hi -= 1;
            }
            if hi <= lo || (hi - lo == 1 && shown_prefix.as_bytes()[lo] == b'.') {
                String::new()
            } else {
                shown_prefix[lo..hi].to_string()
            }
        }
        path::PathFlavor::Windows => {
            let sp = path::parse_win_prefix(shown_prefix.as_bytes());
            if path::is_abs_in(path::PathFlavor::Windows, shown_prefix) {
                let s_verb = path::win_kind_seps_literal(sp.kind);
                let s_floor = win_trim_floor(sp);
                let mut shi = shown_prefix.len();
                while shi > s_floor && is_win_tail_sep(s_verb, shown_prefix.as_bytes()[shi - 1]) {
                    shi -= 1;
                }
                if path::is_abs_in(path::PathFlavor::Windows, cwd) {
                    let cp = path::parse_win_prefix(cwd.as_bytes());
                    if win_same_volume(shown_prefix, sp, cwd, cp) {
                        let c_verb = path::win_kind_seps_literal(cp.kind);
                        let c_floor = win_trim_floor(cp);
                        let mut chi = cwd.len();
                        while chi > c_floor && is_win_tail_sep(c_verb, cwd.as_bytes()[chi - 1]) {
                            chi -= 1;
                        }
                        let mut s_lo = sp.root_end;
                        while s_lo < shi && is_win_tail_sep(s_verb, shown_prefix.as_bytes()[s_lo]) {
                            s_lo += 1;
                        }
                        let mut c_lo = cp.root_end;
                        while c_lo < chi && is_win_tail_sep(c_verb, cwd.as_bytes()[c_lo]) {
                            c_lo += 1;
                        }
                        if let Some(rem_lo) = win_strip_tail_prefix(
                            shown_prefix,
                            s_lo,
                            shi,
                            s_verb,
                            cwd,
                            c_lo,
                            chi,
                            c_verb,
                        ) {
                            return win_rel_to_posix(shown_prefix, rem_lo, shi);
                        }
                    }
                }
                return win_slashed_prefix(shown_prefix, shi);
            }
            if matches!(sp.kind, path::WinPrefixKind::DriveRel) {
                let mut hi = shown_prefix.len();
                while hi > 2
                    && path::is_sep_in(path::PathFlavor::Windows, shown_prefix.as_bytes()[hi - 1])
                {
                    hi -= 1;
                }
                if hi <= 2 {
                    return shown_prefix[..hi].to_string();
                }
                let mut out = String::with_capacity(hi);
                out.push_str(&shown_prefix[..2]);
                out.push_str(&win_rel_to_posix(shown_prefix, 2, hi));
                return out;
            }
            let mut lo: usize = 0;
            while lo + 2 <= shown_prefix.len()
                && shown_prefix.as_bytes()[lo] == b'.'
                && path::is_sep_in(path::PathFlavor::Windows, shown_prefix.as_bytes()[lo + 1])
            {
                lo += 2;
                while lo < shown_prefix.len()
                    && path::is_sep_in(path::PathFlavor::Windows, shown_prefix.as_bytes()[lo])
                {
                    lo += 1;
                }
            }
            let mut hi = shown_prefix.len();
            while hi > lo
                && path::is_sep_in(path::PathFlavor::Windows, shown_prefix.as_bytes()[hi - 1])
            {
                hi -= 1;
            }
            if hi <= lo || (hi - lo == 1 && shown_prefix.as_bytes()[lo] == b'.') {
                String::new()
            } else {
                win_rel_to_posix(shown_prefix, lo, hi)
            }
        }
    }
}

pub fn glob_prefix_with_cwd(shown_prefix: &str, cwd: &str) -> String {
    glob_prefix_with_cwd_in(shown_prefix, cwd, path::host_flavor())
}

pub fn glob_prefix_for(shown_prefix: &str) -> String {
    let flavor = path::host_flavor();
    let cwd = if path::is_abs_in(flavor, shown_prefix) {
        current_cwd().unwrap_or_default()
    } else {
        String::new()
    };
    glob_prefix_with_cwd_in(shown_prefix, &cwd, flavor)
}

/// Byte-exact twin of `glob_prefix_with_cwd_in`: preserves arbitrary POSIX directory bytes
/// without `U+FFFD` replacement so `-g` globs never alias non-UTF-8 directories to `U+FFFD` siblings.
pub fn glob_prefix_bytes_with_cwd_in(
    shown_prefix: &[u8],
    cwd: &[u8],
    flavor: path::PathFlavor,
) -> Vec<u8> {
    match flavor {
        path::PathFlavor::Posix => {
            if !shown_prefix.is_empty() && shown_prefix[0] == b'/' {
                let mut shi = shown_prefix.len();
                while shi > 1 && shown_prefix[shi - 1] == b'/' {
                    shi -= 1;
                }
                let s = &shown_prefix[..shi];
                if !cwd.is_empty() && cwd[0] == b'/' {
                    let mut chi = cwd.len();
                    while chi > 1 && cwd[chi - 1] == b'/' {
                        chi -= 1;
                    }
                    let c = &cwd[..chi];
                    if s == c {
                        return Vec::new();
                    }
                    if c == b"/" {
                        let mut rlo: usize = 1;
                        while rlo < s.len() && s[rlo] == b'/' {
                            rlo += 1;
                        }
                        return if rlo < s.len() {
                            path_bytes(&s[rlo..])
                        } else {
                            Vec::new()
                        };
                    }
                    if s.len() > c.len() && &s[..c.len()] == c && s[c.len()] == b'/' {
                        let mut rlo = c.len() + 1;
                        while rlo < s.len() && s[rlo] == b'/' {
                            rlo += 1;
                        }
                        return if rlo < s.len() {
                            path_bytes(&s[rlo..])
                        } else {
                            Vec::new()
                        };
                    }
                }
                return path_bytes(s);
            }
            let mut lo: usize = 0;
            while lo + 2 <= shown_prefix.len()
                && shown_prefix[lo] == b'.'
                && shown_prefix[lo + 1] == b'/'
            {
                lo += 2;
                while lo < shown_prefix.len() && shown_prefix[lo] == b'/' {
                    lo += 1;
                }
            }
            let mut hi = shown_prefix.len();
            while hi > lo && shown_prefix[hi - 1] == b'/' {
                hi -= 1;
            }
            if hi <= lo || (hi - lo == 1 && shown_prefix[lo] == b'.') {
                Vec::new()
            } else {
                path_bytes(&shown_prefix[lo..hi])
            }
        }
        path::PathFlavor::Windows => {
            let win_s = glob_prefix_with_cwd_in(
                &path_lossy(shown_prefix),
                &path_lossy(cwd),
                path::PathFlavor::Windows,
            );
            path_bytes(win_s.as_bytes())
        }
    }
}

pub fn glob_prefix_bytes_with_cwd(shown_prefix: &[u8], cwd: &[u8]) -> Vec<u8> {
    glob_prefix_bytes_with_cwd_in(shown_prefix, cwd, path::host_flavor())
}

pub fn glob_prefix_bytes_for(shown_prefix: &[u8]) -> Vec<u8> {
    let flavor = path::host_flavor();
    let is_abs = match flavor {
        path::PathFlavor::Posix => !shown_prefix.is_empty() && shown_prefix[0] == b'/',
        path::PathFlavor::Windows => {
            path::is_abs_in(path::PathFlavor::Windows, &path_lossy(shown_prefix))
        }
    };
    let cwd = if is_abs {
        current_cwd().unwrap_or_default()
    } else {
        String::new()
    };
    glob_prefix_bytes_with_cwd_in(shown_prefix, cwd.as_bytes(), flavor)
}

pub fn make_glob_parent(glob_prefix: &str, parent_rel: &[u8]) -> String {
    if glob_prefix.is_empty() {
        path_lossy(parent_rel)
    } else if parent_rel.is_empty() {
        glob_prefix.to_string()
    } else {
        join_rel_paths_in(path::PathFlavor::Posix, glob_prefix.as_bytes(), parent_rel)
    }
}

/// Byte-exact glob parent joiner: operates in `[u8]` space without lossy `U+FFFD` conversion.
pub fn make_glob_parent_bytes(glob_prefix: &[u8], parent_rel: &[u8]) -> Vec<u8> {
    if glob_prefix.is_empty() {
        path_bytes(parent_rel)
    } else if parent_rel.is_empty() {
        path_bytes(glob_prefix)
    } else {
        join_rel_bytes_in(path::PathFlavor::Posix, glob_prefix, parent_rel)
    }
}

/// Whether `bgrep_list_dir_raw` discards hidden entries directly during `list_dir_raw`.
/// Ignore files can re-include a dot-entry with a `!` rule, so raw listing drops hidden entries
/// only when no ignore source can whitelist them.
#[inline]
pub fn raw_list_drops_hidden(opts: &Options, has_excludes: bool) -> bool {
    !opts.hidden && !has_excludes && opts.no_ignore && opts.ignore_files.is_empty()
}

/// Lists `dir` via `pkg/walk.list_dir_raw` with `bgrep`'s hidden/`-t`/`-T` pre-filters.
pub fn bgrep_list_dir_raw(
    dir: &os::DirFd,
    opts: &Options,
    lcfg: ListCfg,
    dent_buf: &mut Vec<u8>,
    names: &mut Vec<u8>,
    spans: &mut Vec<walker::RawDirItem>,
) -> Result<walker::DirMeta, os::Errno> {
    let has_pos_glob = walker::has_positive_glob(&opts.globs[..]);
    let pos_type = opts.types.has_inc && !has_pos_glob;
    let has_type = (opts.types.has_inc || opts.types.has_exc) && !has_pos_glob;
    let drop_hidden = raw_list_drops_hidden(opts, lcfg.has_excludes);
    let cfg = walker::RawListConfig {
        scan_ignore_dots: !opts.no_ignore,
        sort_entries: lcfg.sort_entries,
        files_and_dirs_only: true,
        drop_hidden: drop_hidden && !pos_type,
        drop_hidden_dirs: drop_hidden,
        nul_terminate: true,
        filter_files: has_type,
        follow: opts.follow,
        ..walker::RawListConfig::default()
    };
    let meta = walker::list_dir_raw(
        dir,
        cfg,
        &|leaf: &[u8]| type_filter_allows_bytes(&opts.types, leaf),
        dent_buf,
        names,
        spans,
    )?;
    if lcfg.sort_entries && matches!(opts.sort_mode, SortMode::PathRev) && spans.len() > 1 {
        let n = spans.len();
        let half = n / 2;
        for i in 0..half {
            spans.swap(i, n - 1 - i);
        }
    }
    Ok(meta)
}

/// Returns `true` if raw dirent `leaf` under `parent_rel` should be kept (handling hidden, `-g`,
/// `-t`/`-T`, and `pkg/walk` hierarchical ignore) with zero per-entry string allocations.
pub fn keep_dir_entry(
    opts: &Options,
    excludes: &[walker::Glob],
    root_ig: &walker::RootIgnore,
    dig: &walker::DirIgnore,
    glob_parent: &[u8],
    parent_rel: &[u8],
    leaf: &[u8],
    item: walker::RawDirItem,
    ig_scratch: &mut walker::EntryScratch,
    glob_scratch: &mut walker::EntryScratch,
) -> bool {
    let has_pos_glob = !opts.globs.is_empty() && walker::has_positive_glob(&opts.globs[..]);
    keep_dir_entry_with(
        opts,
        excludes,
        root_ig,
        dig,
        glob_parent,
        parent_rel,
        leaf,
        item,
        has_pos_glob,
        ig_scratch,
        glob_scratch,
    )
}

/// `keep_dir_entry` with `has_pos_glob` precomputed once per walk/directory.
pub fn keep_dir_entry_with(
    opts: &Options,
    excludes: &[walker::Glob],
    root_ig: &walker::RootIgnore,
    dig: &walker::DirIgnore,
    glob_parent: &[u8],
    parent_rel: &[u8],
    leaf: &[u8],
    item: walker::RawDirItem,
    has_pos_glob: bool,
    ig_scratch: &mut walker::EntryScratch,
    glob_scratch: &mut walker::EntryScratch,
) -> bool {
    let is_dir = matches!(item.kind, sys::FileKind::Dir);
    let is_hidden = false || (!leaf.is_empty() && leaf[0] == b'.');
    let no_globs = is_dir || opts.globs.is_empty();
    let has_type = !is_dir && (opts.types.has_inc || opts.types.has_exc) && !has_pos_glob;
    if has_type && !type_filter_allows_bytes(&opts.types, leaf) {
        return false;
    }
    let pos_type = !is_dir && opts.types.has_inc && !has_pos_glob;
    let check_ig = !opts.no_ignore || root_ig.custom.has_any_rules();
    if excludes.is_empty()
        && no_globs
        && !pos_type
        && (!check_ig
            || (!root_ig.root.has_any_rules()
                && !root_ig.custom.has_any_rules()
                && !dig.has_rules()
                && (!dig.in_repo || !root_ig.global.has_any_rules())))
    {
        return !is_hidden || opts.hidden;
    }
    glob_scratch.reset();
    let mut whitelisted = false;
    if !excludes.is_empty() {
        match walker::exclude_verdict_entry(
            excludes,
            glob_parent,
            leaf,
            if is_dir {
                walker::EntryKind::Dir
            } else {
                walker::EntryKind::File
            },
            glob_scratch,
        ) {
            Some(true) => {
                return false;
            }
            Some(false) => {
                whitelisted = true;
            }
            None => {}
        }
    }
    let mut verdict: Option<bool> = None;
    if !whitelisted && check_ig {
        ig_scratch.reset();
        verdict = root_ig.entry_verdict(
            dig,
            parent_rel,
            leaf,
            if is_dir {
                walker::EntryKind::Dir
            } else {
                walker::EntryKind::File
            },
            ig_scratch,
        );
    }
    if is_hidden && !opts.hidden && !pos_type && !walker::hidden_allowed(whitelisted, verdict) {
        return false;
    }
    if !whitelisted && matches!(verdict, Some(true)) {
        return false;
    }
    no_globs
        || walker::allowed_entry(
            &opts.globs[..],
            glob_parent,
            leaf,
            walker::EntryKind::File,
            glob_scratch,
        )
}

/// Opens `path` by raw bytes with `flags | O_CLOEXEC`, the lossless twin of `std.os.open`.
pub fn open_bytes(path: &[u8], flags: i32) -> Result<os::Fd, os::Errno> {
    let cwd = os::DirFd::from_raw(os::AT_FDCWD);
    let res = match (|| -> Result<Result<os::Fd, i32>, os::Errno> {
        Ok(Ok(cwd.open_at_bytes(path, flags | os::O_CLOEXEC, 0)?))
    })() {
        Ok(v) => v,
        Err(os::Errno { code }) => Err(code),
    };
    let _ = cwd.into_raw();
    match res {
        Ok(fd) => Ok(fd),
        Err(code) => Err(os::Errno { code }),
    }
}

/// Opens `path` read-only by raw bytes (`O_RDONLY | O_CLOEXEC`).
pub fn open_read_bytes(path: &[u8]) -> Result<os::Fd, os::Errno> {
    open_bytes(path, os::O_RDONLY)
}

/// `fstatat(AT_FDCWD, path)` over raw bytes; `flags` is `0` (follow) or
/// `AT_SYMLINK_NOFOLLOW`. Windows keeps its UTF-16 path API through a lossy decode.
pub fn stat_at_bytes(path: &[u8], flags: i32) -> Result<sys::CStat, os::Errno> {
    let cwd = os::DirFd::from_raw(os::AT_FDCWD);
    let res = match (|| -> Result<Result<sys::CStat, i32>, os::Errno> {
        Ok(Ok(cwd.fstatat_bytes(path, flags)?))
    })() {
        Ok(v) => v,
        Err(os::Errno { code }) => Err(code),
    };
    let _ = cwd.into_raw();
    match &res {
        Ok(s) => Ok(*s),
        Err(code) => Err(os::Errno { code: *code }),
    }
}

/// `st_mode` of `path`, following symlinks exactly as `stat(2)` does.
pub fn stat_root_mode_bytes(path: &[u8]) -> Result<u16, os::Errno> {
    let st = stat_at_bytes(path, 0)?;
    Ok(sys::stat_mode(st))
}

/// `(dev, ino)` of `path` without following a final symlink, or `None` when it cannot be read.
pub fn path_dev_ino_bytes(path: &[u8]) -> Option<DevIno> {
    (|| -> Result<Option<DevIno>, os::Errno> {
        let st = stat_at_bytes(path, os::AT_SYMLINK_NOFOLLOW)?;
        Ok(Some(DevIno {
            dev: sys::stat_dev(st),
            ino: sys::stat_ino(st),
        }))
    })()
    .unwrap_or(None)
}

/// Parent directory of raw path `p`, or `None` at a root or a lone relative component.
/// POSIX decides the boundary on the exact bytes (so non-UTF-8 ancestor names stay intact);
/// Windows keeps its UTF-16 path API through the same lossy decode `stat_at_bytes` uses.
pub fn parent_path_bytes(p: &[u8]) -> Option<Vec<u8>> {
    if os::target_os() == 2 {
        let flavor = path::host_flavor();
        (|| -> Result<Option<Vec<u8>>, NotFound> {
            Ok(Some(path_bytes(
                path::parent_in(flavor, &path_lossy(p))?.as_bytes(),
            )))
        })()
        .unwrap_or(None)
    } else {
        let mut end = p.len();
        while end > 0 && p[end - 1] == 47 {
            end -= 1;
        }
        if end == 0 {
            return None;
        }
        let mut i = end;
        while i > 0 && p[i - 1] != 47 {
            i -= 1;
        }
        if i == 0 {
            return None;
        }
        let mut hi = i;
        while hi > 1 && p[hi - 1] == 47 {
            hi -= 1;
        }
        Some(path_bytes(&p[..hi]))
    }
}

/// Whether raw path `p` is absolute/rooted, decided on the exact bytes on POSIX.
pub fn path_is_abs_bytes(p: &[u8]) -> bool {
    if os::target_os() == 2 {
        path::is_abs_in(path::host_flavor(), &path_lossy(p))
    } else {
        !p.is_empty() && p[0] == 47
    }
}

/// The working directory as canonical raw bytes, or `None` when it cannot be resolved
/// (a non-UTF-8 cwd fails `std.sys.Fs.resolve`'s decode).
pub fn cwd_path_bytes() -> Option<Vec<u8>> {
    (|| -> Result<Option<Vec<u8>>, sys::IoError> {
        Ok(Some(path_bytes(sys::Fs::resolve(".")?.as_bytes())))
    })()
    .unwrap_or(None)
}
