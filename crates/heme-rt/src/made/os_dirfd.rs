//! Translated from `std.os.DirFd`.
pub use crate::made::types::*;
use crate::os::*;
use crate::*;
use std::sync::{Arc, Mutex};

// std/os/fd/dir.blood
impl DirFd {
    /// Whether the current *effective* user/group may access `rel` under `dir` with `mode` (use
    /// [[std.os.X_OK]] for `-t x`). A POSIX `faccessat(AT_EACCESS)` probe, so a mode bit another
    /// identity owns is never mistaken for this user's permission; Windows answers `false`.
    pub fn access_bytes(&self, rel: &[u8], mode: i32) -> bool {
        self.borrow_dir().access_bytes(rel, mode)
    }
}

// std/os/fd/dir.blood
impl DirFd {
    /// Borrows `d` as a non-owning [[std.os.BorrowedFd]] without consuming or dismantling `d`.
    pub fn borrow(&self) -> BorrowedFd {
        rt::wrap_borrowed_fd_raw(self.raw)
    }
}

// std/os/fd/dir.blood
impl DirFd {
    /// Borrows `d` as a non-owning [[std.os.BorrowedDirFd]] without consuming or dismantling `d`.
    pub fn borrow_dir(&self) -> BorrowedDirFd {
        rt::os::wrap_borrowed_dir_fd(self.raw)
    }
}

// std/os/fd/dir.blood
impl DirFd {
    /// Closes `dir` on an error cleanup path, ignoring any secondary `close(2)` `Errno`.
    pub fn close_quiet(self) {
        match self {
            DirFd { raw } => rt::os::close_quiet(rt::wrap_fd_raw(raw)),
        }
    }
}

// std/os/fd/dir.blood
impl DirFd {
    /// Adopts an open directory descriptor previously yielded by `DirFd.into_raw`.
    pub fn from_raw(raw: i32) -> DirFd {
        DirFd { raw }
    }
}

// std/os/fd/dir.blood
impl DirFd {
    /// Stats `rel` under `dir` (`fstatat(2)`) with `flags` (e.g. `std.os.AT_SYMLINK_NOFOLLOW`),
    /// rejecting embedded NUL bytes with `EINVAL` and retrying `EINTR`.
    pub fn fstatat(&self, rel: &str, flags: i32) -> Result<CStat, Errno> {
        self.borrow_dir().fstatat(rel, flags)
    }
}

// std/os/fd/dir.blood
impl DirFd {
    /// Stats `rel` (raw non-NUL bytes, arbitrary non-UTF-8) under `dir` (`fstatat(2)`).
    pub fn fstatat_bytes(&self, rel: &[u8], flags: i32) -> Result<CStat, Errno> {
        self.borrow_dir().fstatat_bytes(rel, flags)
    }
}

// std/os/fd/dir.blood
impl DirFd {
    /// Zero-copy `fstatat(2)` directly out of NUL-terminated `buf[off..off + len]` into `st`.
    pub fn fstatat_in(
        &self,
        buf: &Bytes,
        off: u64,
        len: u64,
        st: &mut CStat,
        flags: i32,
    ) -> Result<(), Errno> {
        self.borrow_dir().fstatat_in(buf, off, len, st, flags)
    }
}

// std/os/fd/dir.blood
impl DirFd {
    /// Releases linear ownership of `dir` into its raw descriptor (pair with `DirFd.from_raw` to close).
    pub fn into_raw(self) -> i32 {
        match self {
            DirFd { raw } => raw,
        }
    }
}

// std/os/fd/dir.blood
impl DirFd {
    /// Whether `dir` resides on a Linux virtual kernel pseudo-filesystem (`fstatfs` `f_type`).
    pub fn is_linux_kernfs(&self) -> bool {
        self.borrow_dir().is_linux_kernfs()
    }
}

// std/os/fd/dir.blood
impl DirFd {
    /// Hard-links `old_rel` under `old_dir` to `new_rel` under `new_dir` (`linkat(2)`).
    pub fn link_at_bytes(
        &self,
        old_rel: &[u8],
        new_dir: &DirFd,
        new_rel: &[u8],
        flags: i32,
    ) -> Result<(), Errno> {
        self.borrow_dir()
            .link_at_bytes(old_rel, new_dir.borrow_dir(), new_rel, flags)
    }
}

// std/os/fd/dir.blood
impl DirFd {
    /// Queries Linux `fstatfs(2)` `f_type` magic for open directory `dir` (`0` on non-Linux).
    pub fn linux_fs_magic(&self) -> Result<u64, Errno> {
        self.borrow_dir().linux_fs_magic()
    }
}

// std/os/fd/dir.blood
impl DirFd {
    /// Creates directory `rel` (raw non-NUL bytes, arbitrary non-UTF-8) under `dir` (`mkdirat(2)`).
    pub fn mkdir_at_bytes(&self, rel: &[u8], mode: u32) -> Result<(), Errno> {
        self.borrow_dir().mkdir_at_bytes(rel, mode)
    }
}

// std/os/fd/dir.blood
impl DirFd {
    /// Opens or creates file `rel` (raw non-NUL bytes, arbitrary non-UTF-8) under `dir` (`openat(2)`).
    /// It adds no [[std.os.o_nofollow]], so a plain open follows a symlink at `rel`.
    pub fn open_at_bytes(&self, rel: &[u8], flags: i32, mode: u32) -> Result<Fd, Errno> {
        self.borrow_dir().open_at_bytes(rel, flags, mode)
    }
}

// std/os/fd/dir.blood
impl DirFd {
    /// Opens directory `path` with `O_RDONLY | O_DIRECTORY | O_CLOEXEC`, failing `ENOTDIR` on
    /// non-directories and `EINVAL` on embedded NUL bytes.
    pub fn open_dir(path: &str) -> Result<DirFd, Errno> {
        rt::os::open_dir_flags(path, 0)
    }
}

// std/os/fd/dir.blood
impl DirFd {
    /// Opens subdirectory `rel` relative to `dir` (`openat(2)`) with
    /// `O_RDONLY | O_DIRECTORY | O_CLOEXEC`, failing `ENOTDIR` on non-directories and `EINVAL` on
    /// embedded NUL bytes.
    pub fn open_dir_at(&self, rel: &str) -> Result<DirFd, Errno> {
        self.borrow_dir().open_dir_at(rel)
    }
}

// std/os/fd/dir.blood
impl DirFd {
    /// Opens subdirectory `rel` (raw non-NUL bytes, arbitrary non-UTF-8) under `dir` with
    /// `O_RDONLY | O_DIRECTORY | O_CLOEXEC`.
    pub fn open_dir_at_bytes(&self, rel: &[u8]) -> Result<DirFd, Errno> {
        self.borrow_dir().open_dir_at_bytes(rel)
    }
}

// std/os/fd/dir.blood
impl DirFd {
    /// Zero-copy `openat(2)` directory open directly out of NUL-terminated `buf[off..off + len]`
    /// (`buf[off + len] == 0u8`), supporting arbitrary non-UTF-8 directory names.
    pub fn open_dir_at_in(&self, buf: &Bytes, off: u64, len: u64) -> Result<DirFd, Errno> {
        self.borrow_dir().open_dir_at_in(buf, off, len)
    }
}

// std/os/fd/dir.blood
impl DirFd {
    /// Opens subdirectory `rel` (raw non-NUL bytes, arbitrary non-UTF-8) under `dir` with
    /// `O_RDONLY | O_DIRECTORY | O_NOFOLLOW | O_CLOEXEC`.
    pub fn open_dir_at_nofollow_bytes(&self, rel: &[u8]) -> Result<DirFd, Errno> {
        self.borrow_dir().open_dir_at_nofollow_bytes(rel)
    }
}

// std/os/fd/dir.blood
impl DirFd {
    /// Zero-copy `openat(2)` (`O_NOFOLLOW | O_DIRECTORY | O_CLOEXEC`) directly out of NUL-terminated
    /// `buf[off..off + len]` (`buf[off + len] == 0u8`), supporting arbitrary non-UTF-8 names.
    pub fn open_dir_at_nofollow_in(&self, buf: &Bytes, off: u64, len: u64) -> Result<DirFd, Errno> {
        self.borrow_dir().open_dir_at_nofollow_in(buf, off, len)
    }
}

// std/os/fd/dir.blood
impl DirFd {
    /// Opens directory `path` (raw non-NUL bytes, arbitrary non-UTF-8) with `O_RDONLY | O_DIRECTORY | O_CLOEXEC`.
    pub fn open_dir_bytes(path: &[u8]) -> Result<DirFd, Errno> {
        Ok(DirFd {
            raw: rt::openat_slice_raw(
                rt::os::AT_FDCWD,
                path,
                rt::os::O_RDONLY | rt::os::o_directory(),
                0,
            )?,
        })
    }
}

// std/os/fd/dir.blood
impl DirFd {
    /// Opens `path` with `O_RDONLY | O_DIRECTORY | O_NOFOLLOW | O_CLOEXEC`, never following symlinks.
    pub fn open_dir_nofollow(path: &str) -> Result<DirFd, Errno> {
        rt::os::open_dir_flags(path, rt::os::o_nofollow())
    }
}

// std/os/fd/dir.blood
impl DirFd {
    /// Opens directory `path` (raw non-NUL bytes, arbitrary non-UTF-8) with
    /// `O_RDONLY | O_DIRECTORY | O_NOFOLLOW | O_CLOEXEC`.
    pub fn open_dir_nofollow_bytes(path: &[u8]) -> Result<DirFd, Errno> {
        Ok(DirFd {
            raw: rt::openat_slice_raw(
                rt::os::AT_FDCWD,
                path,
                rt::os::O_RDONLY | rt::os::o_directory() | rt::os::o_nofollow(),
                0,
            )?,
        })
    }
}

// std/os/fd/dir.blood
impl DirFd {
    /// Zero-copy `openat(2)` (`O_RDONLY | O_CLOEXEC`) directly out of NUL-terminated `buf[off..off + len]`.
    pub fn open_file_at_in(&self, buf: &Bytes, off: u64, len: u64) -> Result<Fd, Errno> {
        self.borrow_dir().open_file_at_in(buf, off, len)
    }
}

// std/os/fd/dir.blood
impl DirFd {
    /// Opens a raw byte directory path of arbitrary length (`> PATH_MAX` safe) by splitting paths
    /// `>= 900` B (Darwin) or `>= 3500` B (Linux) into `<= 768` B / `<= 3000` B `openat` hops.
    /// Matches POSIX `open(2)` semantics identically across fast and chunked paths: intermediate
    /// segments follow symlinks (e.g. macOS `/tmp -> /private/tmp` and symlinked walk roots), while
    /// the final segment follows a symlink only when `follow_final` is `true` or `path` ends with
    /// `'/'` (otherwise failing with `ELOOP` or `ENOTDIR` via `O_DIRECTORY | O_NOFOLLOW`).
    pub fn open_path_bytes(path: &[u8], follow_final: bool) -> Result<DirFd, Errno> {
        if path.is_empty() {
            return Err(Errno { code: libc::ENOENT });
        }
        let fast_limit: u64 = if cfg!(target_os = "linux") { 3500 } else { 900 };
        let chunk_limit: u64 = if cfg!(target_os = "linux") { 3000 } else { 768 };
        if (path.len() as u64) < fast_limit {
            return Ok(if follow_final {
                rt::DirFd::open_dir_bytes(path)?
            } else {
                rt::DirFd::open_dir_nofollow_bytes(path)?
            });
        }
        let follow_last: bool = follow_final || path[path.len() - 1] == b'/';
        let is_abs: bool = path[0] == b'/';
        let mut cur: DirFd = if is_abs {
            rt::DirFd::open_dir_bytes(b"/")?
        } else {
            rt::DirFd::open_dir_bytes(b".")?
        };
        let mut at: u64 = 0;
        while at < path.len() as u64 && path[at as usize] == b'/' {
            at += 1;
        }
        while at < path.len() as u64 {
            let mut end: u64 = at;
            let mut last_slash: u64 = at;
            while end < path.len() as u64 && end - at < chunk_limit {
                if path[end as usize] == b'/' {
                    last_slash = end;
                }
                end += 1;
            }
            let cut: u64 = if end == path.len() as u64 {
                path.len() as u64
            } else if last_slash > at {
                last_slash
            } else {
                rt::bytes::find_byte(path, end, path.len() as u64, b'/')
            };
            let mut next_at: u64 = cut;
            while next_at < path.len() as u64 && path[next_at as usize] == b'/' {
                next_at += 1;
            }
            let is_last: bool = next_at >= path.len() as u64;
            let chunk = &path[at as usize..cut as usize];
            let next_fd: DirFd = match 'try_5: {
                Ok(if !is_last || follow_last {
                    match cur.open_dir_at_bytes(chunk) {
                        Ok(v) => v,
                        Err(e) => break 'try_5 Err(e),
                    }
                } else {
                    match cur.open_dir_at_nofollow_bytes(chunk) {
                        Ok(v) => v,
                        Err(e) => break 'try_5 Err(e),
                    }
                })
            } {
                Ok(v) => v,
                Err(Errno { code }) => {
                    rt::DirFd::close_quiet(cur);
                    return Err(Errno { code });
                }
            };
            rt::DirFd::close_quiet(cur);
            cur = next_fd;
            at = next_at;
        }
        Ok(cur)
    }
}

// std/os/fd/dir.blood
impl DirFd {
    /// The underlying OS descriptor number while `dir` remains open.
    pub fn raw_fd(&self) -> i32 {
        self.raw
    }
}

// std/os/fd/dirent.blood
impl DirFd {
    /// Recursively removes directory subtree `leaf` relative to `parent` without following symlinks.
    /// See [[std.os.BorrowedDirFd.remove_tree_at_bytes]].
    pub fn remove_tree_at_bytes(&self, leaf: &[u8]) -> Result<(), Errno> {
        self.borrow_dir().remove_tree_at_bytes(leaf)
    }
}

// std/os/fd/dir.blood
impl DirFd {
    /// Zero-copy Linux `statx(2)` directly out of NUL-terminated `buf[off..off + len]` into `stx`.
    pub fn statx_in(
        &self,
        buf: &Bytes,
        off: u64,
        len: u64,
        flags: i32,
        mask: u32,
        stx: &mut StatxBuf,
    ) -> Result<(), Errno> {
        self.borrow_dir().statx_in(buf, off, len, flags, mask, stx)
    }
}

// std/os/fd/dir.blood
impl DirFd {
    /// Linux `statx(2)` on open directory `dir` itself (`AT_EMPTY_PATH | AT_STATX_DONT_SYNC`).
    pub fn statx_self(&self, mask: u32, stx: &mut StatxBuf) -> Result<(), Errno> {
        self.borrow_dir().statx_self(mask, stx)
    }
}

// std/os/fd/dir.blood
impl DirFd {
    /// Unlinks `rel` (raw non-NUL bytes, arbitrary non-UTF-8) under `dir` (`unlinkat(2)`).
    pub fn unlink_at_bytes(&self, rel: &[u8], flags: i32) -> Result<(), Errno> {
        self.borrow_dir().unlink_at_bytes(rel, flags)
    }
}

// std/os/fd/dir.blood
#[cfg(test)]
impl DirFd {
    /// Closes `dir`, reporting any `close(2)` `Errno`.
    pub fn close(self) -> Result<(), Errno> {
        match self {
            DirFd { raw } => rt::os::close(rt::wrap_fd_raw(raw)),
        }
    }
}

// std/os/fd/dir.blood
#[cfg(test)]
impl DirFd {
    /// Opens subdirectory `rel` under `dir` (`openat(2)`) with `O_NOFOLLOW | O_DIRECTORY | O_CLOEXEC`.
    pub fn open_dir_at_nofollow(&self, rel: &str) -> Result<DirFd, Errno> {
        self.borrow_dir().open_dir_at_nofollow(rel)
    }
}

// std/os/fd/dir.blood
#[cfg(test)]
impl DirFd {
    /// Unlinks `rel` under `dir` (`unlinkat(2)`), retrying `EINTR`; never follows symlinks.
    pub fn unlink_at(&self, rel: &str, flags: i32) -> Result<(), Errno> {
        self.borrow_dir().unlink_at(rel, flags)
    }
}

// std/os/fd/dirent.blood
#[cfg(test)]
impl DirFd {
    /// Lists the entries of `dir` without sorting, skipping `.`, `..`, and non-UTF-8 names; see
    /// `std.os.DirFd.list_dir_into` for cursor and `DT_UNKNOWN` semantics.
    pub fn list_dir(&self) -> Result<Vec<DirEntry>, Errno> {
        self.borrow_dir().list_dir()
    }
}

// std/os/fd/dirent.blood
#[cfg(test)]
impl DirFd {
    /// Appends the entries of `dir` to `out` without sorting, skipping `.`, `..`, and non-UTF-8
    /// names; see [[std.os.BorrowedDirFd.list_dir_into]] for cursor and `DT_UNKNOWN` semantics.
    pub fn list_dir_into(&self, out: &mut Vec<DirEntry>) -> Result<(), Errno> {
        self.borrow_dir().list_dir_into(out)
    }
}

// std/os/fd/dir.blood
#[cfg(test)]
impl DirFd {
    /// Opens file `rel` relative to `dir` (`openat(2)`) with `O_RDONLY | O_CLOEXEC`, failing `EINVAL`
    /// on embedded NUL bytes.
    pub fn open_file_at(&self, rel: &str) -> Result<Fd, Errno> {
        self.borrow_dir().open_file_at(rel)
    }
}

// std/os/fd/dir.blood
#[cfg(test)]
impl DirFd {
    /// Flushes an open directory with the same full-sync and unsupported-filesystem rules as
    /// `std.os.sync_dir`, but without reopening its path. On Windows `std.rt.win_sync` validates
    /// the descriptor and returns without issuing a directory flush.
    pub fn sync(&self) -> Result<(), Errno> {
        self.borrow_dir().sync()
    }
}

// std/os/fd/dir.blood
#[cfg(test)]
impl DirFd {
    /// Zero-copy `unlinkat(2)` directly out of NUL-terminated `buf[off..off + len]`.
    pub fn unlink_at_in(&self, buf: &Bytes, off: u64, len: u64, flags: i32) -> Result<(), Errno> {
        self.borrow_dir().unlink_at_in(buf, off, len, flags)
    }
}

// std/sys/fs/tree.blood
#[cfg(test)]
impl DirFd {
    /// Removes every entry inside the already-open directory `dir` via descriptor-relative
    /// `openat(O_NOFOLLOW)` / `unlinkat` without reopening `dir` by path and without following
    /// symlinks. Scans through a fresh handle opened relative to `dir` (`"."`) so `dir`'s own
    /// directory cursor stays untouched and callers can invoke `clear_tree` after `list_dir` or
    /// repeatedly on the same `DirFd`. Leaves `dir` itself open and empty.
    pub fn clear_tree(&self) -> Result<(), Errno> {
        let scan = self.open_dir_at_nofollow(".")?;
        let mut scan_scope = Scoped::new(scan, rt::DirFd::close_quiet);
        let scan = &mut *scan_scope;
        let mut failed_rel: Vec<Vec<u8>> = Vec::new();
        rt::clear_tree_root(scan, &mut failed_rel)
    }
}
