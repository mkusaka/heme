//! Translated from `std.fs_ops`.
pub use crate::made::types::*;
use crate::*;
use std::sync::{Arc, Mutex};

// std/fs_ops.blood
/// Creates every missing parent directory of `path` via `std.os.mkdir_all`, fast-pathing an
/// already-existing real directory with a single `lstat`. Rejects paths containing embedded NUL
/// with `EINVAL`. Paths with no parent to create (`"file.txt"`, `"./file.txt"`, `"/"`, `""`,
/// `"C:\\top.txt"`, `"C:\\"`) are a no-op.
pub fn ensure_parent(path: &str) -> Result<(), Errno> {
    if rt::text::find_byte_in(path, 0, path.len() as u64, 0) < path.len() as u64 {
        return Err(Errno { code: libc::EINVAL });
    }
    let flavor: PathFlavor = rt::path::host_flavor();
    match rt::path::parent_view_in(flavor, path) {
        None => Ok(()),
        Some(dir) => {
            if dir.is_empty() || dir == "." || rt::path::is_root_in(flavor, dir) {
                return Ok(());
            }
            let mut st: CStat = rt::sys::zero_stat();
            let already_dir: bool = rt::os::lstat_bytes_code(dir.as_bytes(), &mut st) == 0
                && (rt::sys::stat_mode(st) & 61440) == 16384;
            if !already_dir {
                rt::os::mkdir_all(dir)?;
            };
            Ok(())
        }
    }
}

// std/fs_ops.blood
/// Atomically writes `bytes` to `path` via a sibling `O_EXCL` temp file, flush, and rename
/// (`std.os.save_atomic`), so readers see either the old contents or the complete new contents.
pub fn write_atomic(path: &str, bytes: &[u8]) -> Result<(), Errno> {
    rt::os::save_atomic(path, bytes)
}

// std/fs_ops.blood
/// Every entry below the directory at `root`, depth first and deterministic: a directory's
/// children come in name order, and each directory is listed before its contents, so two walks
/// of one tree answer the same vector. `root` itself is not an entry; its children have depth 1.
/// Symbolic links are listed and never followed. A `root` that cannot be listed fails
/// `IoError`; a child directory the walk cannot list is skipped, and
/// [[std.fs_ops.walk_dir_report]] names the ones it was.
#[cfg(test)]
pub fn walk_dir(root: &str) -> Result<Vec<WalkEntry>, IoError> {
    let report = rt::fs_ops::walk_dir_report(root)?;
    Ok(report.entries)
}

// std/fs_ops.blood
/// [[std.fs_ops.walk_dir]] and the child directories it could not list, so a caller reporting a
/// walk of a whole tree names the parts it never saw instead of guessing why entries are
/// missing. A `root` that cannot be listed still fails `IoError`.
#[cfg(test)]
pub fn walk_dir_report(root: &str) -> Result<WalkReport, IoError> {
    let mut skipped: Vec<Str> = Vec::new();
    let entries = rt::fs_ops::walk_entries(root, &mut skipped)?;
    Ok(WalkReport { entries, skipped })
}

// std/fs_ops.blood
#[cfg(test)]
pub(crate) fn temp_prefix_valid(prefix: &str) -> bool {
    if prefix == "." || prefix == ".." {
        return false;
    }
    for i in 0..prefix.len() as u64 {
        let b: u8 = prefix.as_bytes()[i as usize];
        if b == b'/' || b == b'\\' || b == 0 {
            return false;
        }
    }
    true
}

// std/fs_ops.blood
/// One walk over `std.sys.Fs`, appending every child directory it stepped past to `skipped`.
#[cfg(test)]
pub(crate) fn walk_entries(root: &str, skipped: &mut Vec<Str>) -> Result<Vec<WalkEntry>, IoError> {
    let flavor: PathFlavor = rt::path::host_flavor();
    let mut out: Vec<WalkEntry> = Vec::new();
    let mut steps: Vec<rt::fs_ops::Step> = Vec::new();
    steps.push(rt::fs_ops::Step::List {
        dir: rt::owned(&root),
        depth: 1,
    });
    loop {
        let step: rt::fs_ops::Step = match steps.pop().ok_or(NotFound {}) {
            Ok(v) => v,
            Err(NotFound {}) => break,
        };
        match &step {
            rt::fs_ops::Step::List { dir, depth } => {
                let listed: Option<Vec<DirEntry>> = match 'try_2: {
                    Ok(Some(match rt::sys::fs::list(dir) {
                        Ok(v) => v,
                        Err(e) => break 'try_2 Err(e),
                    }))
                } {
                    Ok(v) => v,
                    Err(IoError { kind, .. }) => {
                        // The directory the walk tried to list, never the path the failed call
                        // happened to name: `skipped` says which part of the walk was not seen.
                        // The directory the walk tried to list, never the path the failed call
                        // happened to name: `skipped` says which part of the walk was not seen.
                        if *depth == 1 || !rt::fs_ops::walk_skippable(kind) {
                            return Err(IoError {
                                kind,
                                path: rt::owned(&dir),
                            });
                        }
                        skipped.push(rt::owned(&dir));
                        None
                    }
                };
                let mut entries: Vec<DirEntry> = match listed {
                    Some(value) => value,
                    None => Vec::new(),
                };
                let n: u64 = entries.len() as u64;
                if n > 0 {
                    rt::fs_ops::walk_sort(&mut entries);
                    match rt::fs_ops::dir_prefix(flavor, dir) {
                        Some(prefix) => rt::fs_ops::push_walk_entries(
                            flavor, dir, &prefix, &entries, *depth, &mut steps,
                        ),
                        None => rt::fs_ops::push_walk_entries(
                            flavor, dir, dir, &entries, *depth, &mut steps,
                        ),
                    }
                }
            }
            rt::fs_ops::Step::Take {
                path,
                is_dir,
                depth,
            } => {
                if *is_dir {
                    out.push(WalkEntry {
                        path: rt::owned(&path),
                        is_dir: *is_dir,
                        depth: *depth,
                    });
                    steps.push(rt::fs_ops::Step::List {
                        dir: rt::owned(&path),
                        depth: *depth + 1,
                    });
                } else {
                    out.push(WalkEntry {
                        path: rt::owned(&path),
                        is_dir: *is_dir,
                        depth: *depth,
                    });
                }
            }
        }
        continue;
    }
    Ok(out)
}

// std/fs_ops.blood
/// Appends one trailing host separator to non-empty `dir` when absent, returning `None` when
/// `dir` already needs no separator so the caller can borrow `dir` without cloning it.
#[cfg(test)]
pub(crate) fn dir_prefix(flavor: PathFlavor, dir: &str) -> Option<Str> {
    if dir.is_empty() || rt::path::is_sep_in(flavor, dir.as_bytes()[dir.len() - 1]) {
        return None;
    }
    match flavor {
        PathFlavor::Posix => Some(rt::str_concat(dir, "/")),
        PathFlavor::Windows => {
            let wp: WinPrefix = rt::path::parse_win_prefix(dir.as_bytes());
            if matches!(wp.kind, WinPrefixKind::DriveRel) && dir.len() == 2 {
                None
            } else {
                Some(rt::str_concat(dir, "\\"))
            }
        }
    }
}

// std/fs_ops.blood
/// Pushes sorted directory entries in reverse onto `steps` so LIFO traversal visits them in order.
#[cfg(test)]
pub(crate) fn push_walk_entries(
    flavor: PathFlavor,
    dir: &str,
    prefix: &str,
    entries: &Vec<DirEntry>,
    depth: u32,
    steps: &mut Vec<rt::fs_ops::Step>,
) {
    let mut k: u64 = entries.len() as u64;
    while k > 0 {
        k = k - 1;
        let name = &entries[k as usize].name;
        if name != "." && name != ".." {
            steps.push(rt::fs_ops::Step::Take {
                path: rt::fs_ops::join_entry(flavor, dir, prefix, name),
                is_dir: matches!(entries[k as usize].kind, FileKind::Dir),
                depth,
            });
        }
    }
}

// std/fs_ops.blood
/// Whether a walk steps past a directory it cannot list: permission denied, or a directory that
/// vanished between its parent's listing and the read that would have entered it. A walk of a
/// whole system meets both (`/proc`, another user's home), and one of them must never cost the
/// entries the walk already found.
#[cfg(test)]
pub(crate) fn walk_skippable(kind: IoKind) -> bool {
    match kind {
        IoKind::Denied => true,
        IoKind::NotFound => true,
        _ => false,
    }
}

// std/fs_ops.blood
/// Orders one directory's entries by leaf name, so a walk's order never depends on the
/// filesystem's own answer.
#[cfg(test)]
pub(crate) fn walk_sort(v: &mut Vec<DirEntry>) {
    if !rt::fs_ops::entries_sorted(v) {
        rt::sure(rt::vec_::sort_by(
            v,
            |a: &DirEntry, b: &DirEntry| -> Result<_, std::convert::Infallible> {
                Ok(a.name.cmp(&b.name))
            },
        ));
    }
}

// std/fs_ops.blood
/// Joins `dir` (with precomputed trailing-separator `prefix`) and `name` identically to
/// `std.path.join_in(flavor, dir, name)` in at most one allocation (inline SSO up to 23 bytes).
#[inline]
#[cfg(test)]
pub(crate) fn join_entry(flavor: PathFlavor, dir: &str, prefix: &str, name: &str) -> Str {
    if name.is_empty() {
        return rt::owned(&dir);
    }
    if prefix.is_empty() || rt::path::is_abs_in(flavor, name) {
        return rt::owned(&name);
    }
    let total: u64 = prefix.len() as u64 + name.len() as u64;
    if total <= rt::fs_ops::SSO_MAX {
        return rt::str_concat(prefix, name);
    }
    let mut out: Str = Str::with_capacity(total as usize);
    out.push_str(prefix);
    out.push_str(name);
    out
}

// std/fs_ops.blood
/// Whether `v` is already sorted ascending by entry name (true for `SystemFs.list`).
#[cfg(test)]
pub(crate) fn entries_sorted(v: &Vec<DirEntry>) -> bool {
    let n: u64 = v.len() as u64;
    let mut i: u64 = 1;
    while i < n {
        if matches!(
            v[(i - 1) as usize].name.cmp(&v[i as usize].name),
            Ordering::Greater
        ) {
            return false;
        }
        i = i + 1;
    }
    true
}

// std/fs_ops.blood
/// Maximum UTF-8 byte length that fits inline inside Blood's SSO `str` representation without
/// allocating a heap block.
#[cfg(test)]
pub const SSO_MAX: u64 = 23;

// std/fs_ops.blood
/// The next thing a walk does: list a directory, or take one entry it already saw. Keeping the
/// work on a stack instead of the call stack lets a deep tree walk without growing one.
#[derive(Clone, Debug)]
pub enum Step {
    List { dir: Str, depth: u32 },
    Take { path: Str, is_dir: bool, depth: u32 },
}
