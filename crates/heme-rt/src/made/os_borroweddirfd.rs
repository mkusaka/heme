//! Translated from `std.os.BorrowedDirFd`.
pub use crate::made::types::*;
use crate::os::*;
use crate::*;
use std::sync::{Arc, Mutex};

// std/os/fd/dir.blood
impl BorrowedDirFd {
    /// Whether `dir` resides on a Linux virtual kernel pseudo-filesystem (`fstatfs` `f_type`).
    pub fn is_linux_kernfs(self) -> bool {
        if !cfg!(target_os = "linux") {
            return false;
        }
        match 'try_1: {
            Ok(rt::os::is_linux_kernfs_magic(match self.linux_fs_magic() {
                Ok(v) => v,
                Err(e) => break 'try_1 Err(e),
            }))
        } {
            Ok(v) => v,
            Err(Errno { .. }) => false,
        }
    }
}

// std/os/fd/dir.blood
impl BorrowedDirFd {
    /// Queries Linux `fstatfs(2)` `f_type` magic for open directory `dir` (`0` on non-Linux).
    pub fn linux_fs_magic(self) -> Result<u64, Errno> {
        if !cfg!(target_os = "linux") {
            return Ok(0);
        }
        let nr: i64 = rt::nr_fstatfs();
        let raw: i64 = self.raw_fd() as i64;
        let mut sfs: LinuxStatfsBuf = LinuxStatfsBuf {
            f_type: 0,
            rest: [0i64; 19],
        };
        loop {
            let got: Attempt<()> = match 'try_2: {
                match rt::fstatfs_once(nr, raw, &mut sfs) {
                    Ok(v) => v,
                    Err(e) => break 'try_2 Err(e),
                };
                Ok(Attempt::Done(()))
            } {
                Ok(v) => v,
                Err(Errno { code }) => rt::os::interrupted(code),
            };
            if matches!(rt::os::settle(got)?, Some(..)) {
                break;
            }
        }
        Ok(sfs.f_type as u64)
    }
}

// std/os/fd/dir.blood
impl BorrowedDirFd {
    /// The underlying OS descriptor number while the borrowed `DirFd` owner remains open.
    /// Intended for stdlib-internal syscall wrappers.
    pub fn raw_fd(self) -> i32 {
        self.inner.raw_fd()
    }
}

// std/os/fd/dir.blood
impl BorrowedDirFd {
    /// Unlinks `rel` (raw non-NUL bytes, arbitrary non-UTF-8) under `dir` (`unlinkat(2)`).
    pub fn unlink_at_bytes(self, rel: &[u8], flags: i32) -> Result<(), Errno> {
        rt::unlinkat_slice_raw(self.raw_fd(), rel, flags)
    }
}

// std/os/fd/dir.blood
impl BorrowedDirFd {
    /// Opens subdirectory `rel` (raw non-NUL bytes, arbitrary non-UTF-8) under `dir` with
    /// `O_RDONLY | O_DIRECTORY | O_NOFOLLOW | O_CLOEXEC`.
    pub fn open_dir_at_nofollow_bytes(self, rel: &[u8]) -> Result<DirFd, Errno> {
        Ok(rt::os::wrap_dir_fd(rt::openat_slice_raw(
            self.raw_fd(),
            rel,
            rt::os::O_RDONLY | rt::os::o_directory() | rt::os::o_nofollow(),
            0,
        )?))
    }
}

// std/os/fd/dir.blood
impl BorrowedDirFd {
    /// Stats `rel` (raw non-NUL bytes, arbitrary non-UTF-8) under `dir` (`fstatat(2)`).
    pub fn fstatat_bytes(self, rel: &[u8], flags: i32) -> Result<CStat, Errno> {
        let mut st: CStat = rt::sys::zero_stat();
        rt::fstatat_slice_raw(self.raw_fd(), rel, &mut st, flags)?;
        Ok(st)
    }
}

// std/os/fd/dir.blood
#[cfg(test)]
impl BorrowedDirFd {
    /// Whether the current *effective* user/group may access `rel` under `dir` with `mode` (use
    /// [[std.os.X_OK]] for `-t x`). A POSIX `faccessat(AT_EACCESS)` probe, so a mode bit another
    /// identity owns is never mistaken for this user's permission; Windows answers `false`.
    pub fn access_bytes(self, rel: &[u8], mode: i32) -> bool {
        let raw_dir: i32 = self.raw_fd();
        match rt::with_cpath_bytes::<_, bool>(rel, |p| -> Result<_, Errno> {
            let _ = rt::faccessat_cpath_raw(raw_dir, p, mode, rt::os::AT_EACCESS)?;
            Ok(true)
        }) {
            Ok(v) => v,
            Err(_) => false,
        }
    }
}

// std/os/fd/dir.blood
#[cfg(test)]
impl BorrowedDirFd {
    /// Widens `dir` to a non-owning [[std.os.BorrowedFd]], preserving its scoped borrow origin.
    pub fn as_fd(self) -> BorrowedFd {
        self.inner
    }
}

// std/os/fd/dir.blood
#[cfg(test)]
impl BorrowedDirFd {
    /// Stats `rel` under `dir` (`fstatat(2)`) with `flags` (e.g. `std.os.AT_SYMLINK_NOFOLLOW`),
    /// rejecting embedded NUL bytes with `EINVAL` and retrying `EINTR`.
    pub fn fstatat(self, rel: &str, flags: i32) -> Result<CStat, Errno> {
        let mut st: CStat = rt::sys::zero_stat();
        rt::fstatat_raw(self.raw_fd(), rel, &mut st, flags)?;
        Ok(st)
    }
}

// std/os/fd/dir.blood
#[cfg(test)]
impl BorrowedDirFd {
    /// Zero-copy `fstatat(2)` directly out of NUL-terminated `buf[off..off + len]` into `st`.
    pub fn fstatat_in(
        self,
        buf: &Bytes,
        off: u64,
        len: u64,
        st: &mut CStat,
        flags: i32,
    ) -> Result<(), Errno> {
        let raw_dir: i32 = self.raw_fd();
        let p: RawCPath = rt::cpath_in_bytes(buf, off, len)?;
        rt::fstatat_cpath_raw(raw_dir, p, st, flags)?;
        rt::check_cpath_nul(buf, off, len)
    }
}

// std/os/fd/dir.blood
#[cfg(test)]
impl BorrowedDirFd {
    /// Hard-links `old_rel` under `old_dir` to `new_rel` under `new_dir` (`linkat(2)`).
    pub fn link_at_bytes(
        self,
        old_rel: &[u8],
        new_dir: BorrowedDirFd,
        new_rel: &[u8],
        flags: i32,
    ) -> Result<(), Errno> {
        let old_raw: i32 = self.raw_fd();
        let new_raw: i32 = new_dir.raw_fd();
        let b1: Bytes = rt::heap_cpath_buf(old_rel)?;
        let b2: Bytes = rt::heap_cpath_buf(new_rel)?;
        rt::linkat_cpath_raw(
            old_raw,
            rt::cpath_in_bytes(&b1, 0, old_rel.len() as u64)?,
            new_raw,
            rt::cpath_in_bytes(&b2, 0, new_rel.len() as u64)?,
            flags,
        )?;
        if b1[old_rel.len()] != 0 || b2[new_rel.len()] != 0 {
            return Err(Errno { code: libc::EINVAL });
        };
        Ok(())
    }
}

// std/os/fd/dirent.blood
#[cfg(test)]
impl BorrowedDirFd {
    /// Lists the entries of `dir` without sorting, skipping `.`, `..`, and non-UTF-8 names; see
    /// [[std.os.BorrowedDirFd.list_dir_into]] for cursor and `DT_UNKNOWN` semantics.
    pub fn list_dir(self) -> Result<Vec<DirEntry>, Errno> {
        let mut out: Vec<DirEntry> = Vec::new();
        self.list_dir_into(&mut out)?;
        Ok(out)
    }
}

// std/os/fd/dir.blood
#[cfg(test)]
impl BorrowedDirFd {
    /// Creates directory `rel` (raw non-NUL bytes, arbitrary non-UTF-8) under `dir` (`mkdirat(2)`).
    pub fn mkdir_at_bytes(self, rel: &[u8], mode: u32) -> Result<(), Errno> {
        let raw_dir: i32 = self.raw_fd();
        rt::with_cpath_bytes::<_, ()>(rel, |p| -> Result<_, Errno> {
            {
                rt::mkdirat_cpath_raw(raw_dir, p, mode)?;
                Ok(())
            }
        })
        .map_err(|e| match e {
            rt::OneOf2::A(e) => e,
            rt::OneOf2::B(e) => e,
        })?;
        Ok(())
    }
}

// std/os/fd/dir.blood
#[cfg(test)]
impl BorrowedDirFd {
    /// Opens or creates file `rel` (raw non-NUL bytes, arbitrary non-UTF-8) under `dir` (`openat(2)`).
    /// It adds no [[std.os.o_nofollow]], so a plain open follows a symlink at `rel`.
    pub fn open_at_bytes(self, rel: &[u8], flags: i32, mode: u32) -> Result<Fd, Errno> {
        Ok(rt::wrap_fd_raw(rt::openat_slice_raw(
            self.raw_fd(),
            rel,
            flags,
            mode,
        )?))
    }
}

// std/os/fd/dir.blood
#[cfg(test)]
impl BorrowedDirFd {
    /// Opens subdirectory `rel` relative to `dir` (`openat(2)`) with
    /// `O_RDONLY | O_DIRECTORY | O_CLOEXEC`, failing `ENOTDIR` on non-directories and `EINVAL` on
    /// embedded NUL bytes.
    pub fn open_dir_at(self, rel: &str) -> Result<DirFd, Errno> {
        Ok(rt::os::wrap_dir_fd(rt::openat_raw(
            self.raw_fd(),
            rel,
            rt::os::O_RDONLY | rt::os::o_directory(),
            0,
        )?))
    }
}

// std/os/fd/dir.blood
#[cfg(test)]
impl BorrowedDirFd {
    /// Opens subdirectory `rel` (raw non-NUL bytes, arbitrary non-UTF-8) under `dir` with
    /// `O_RDONLY | O_DIRECTORY | O_CLOEXEC`.
    pub fn open_dir_at_bytes(self, rel: &[u8]) -> Result<DirFd, Errno> {
        Ok(rt::os::wrap_dir_fd(rt::openat_slice_raw(
            self.raw_fd(),
            rel,
            rt::os::O_RDONLY | rt::os::o_directory(),
            0,
        )?))
    }
}

// std/os/fd/dir.blood
#[cfg(test)]
impl BorrowedDirFd {
    pub fn open_dir_at_in(self, buf: &Bytes, off: u64, len: u64) -> Result<DirFd, Errno> {
        Ok(rt::os::wrap_dir_fd(rt::open_raw_at(
            self,
            buf,
            off,
            len,
            rt::os::O_RDONLY | rt::os::o_directory(),
        )?))
    }
}

// std/os/fd/dir.blood
#[cfg(test)]
impl BorrowedDirFd {
    /// Opens subdirectory `rel` under `dir` (`openat(2)`) with `O_NOFOLLOW | O_DIRECTORY | O_CLOEXEC`.
    pub fn open_dir_at_nofollow(self, rel: &str) -> Result<DirFd, Errno> {
        Ok(rt::os::wrap_dir_fd(rt::openat_raw(
            self.raw_fd(),
            rel,
            rt::os::O_RDONLY | rt::os::o_directory() | rt::os::o_nofollow(),
            0,
        )?))
    }
}

// std/os/fd/dir.blood
#[cfg(test)]
impl BorrowedDirFd {
    /// Zero-copy `openat(2)` (`O_NOFOLLOW | O_DIRECTORY | O_CLOEXEC`) directly out of NUL-terminated
    /// `buf[off..off + len]` (`buf[off + len] == 0u8`), supporting arbitrary non-UTF-8 names.
    pub fn open_dir_at_nofollow_in(self, buf: &Bytes, off: u64, len: u64) -> Result<DirFd, Errno> {
        Ok(rt::os::wrap_dir_fd(rt::open_raw_at(
            self,
            buf,
            off,
            len,
            rt::os::O_RDONLY | rt::os::o_directory() | rt::os::o_nofollow(),
        )?))
    }
}

// std/os/fd/dir.blood
#[cfg(test)]
impl BorrowedDirFd {
    /// Opens file `rel` relative to `dir` (`openat(2)`) with `O_RDONLY | O_CLOEXEC`, failing `EINVAL`
    /// on embedded NUL bytes.
    pub fn open_file_at(self, rel: &str) -> Result<Fd, Errno> {
        Ok(rt::wrap_fd_raw(rt::openat_raw(
            self.raw_fd(),
            rel,
            rt::os::O_RDONLY,
            0,
        )?))
    }
}

// std/os/fd/dir.blood
#[cfg(test)]
impl BorrowedDirFd {
    /// Zero-copy `openat(2)` (`O_RDONLY | O_CLOEXEC`) directly out of NUL-terminated `buf[off..off + len]`.
    pub fn open_file_at_in(self, buf: &Bytes, off: u64, len: u64) -> Result<Fd, Errno> {
        Ok(rt::wrap_fd_raw(rt::open_raw_at(
            self,
            buf,
            off,
            len,
            rt::os::O_RDONLY,
        )?))
    }
}

// std/os/fd/paths.blood
#[cfg(test)]
impl BorrowedDirFd {
    /// Reads the target of symbolic link `name` relative to `dir` (`readlinkat(2)`) into `buf`,
    /// returning the byte count written (not NUL-terminated). Rejects empty `name` with `ENOENT`,
    /// embedded NULs or empty `buf` with `EINVAL`, retries `EINTR`, and fails `ENOSYS` on Windows
    /// and WASM.
    pub fn readlinkat(self, name: &str, buf: &mut [u8]) -> Result<u64, Errno> {
        if name.is_empty() {
            return Err(Errno { code: libc::ENOENT });
        }
        if buf.is_empty() {
            return Err(Errno { code: libc::EINVAL });
        }
        let raw_dir: i32 = self.raw_fd();
        Ok(
            rt::with_cpath_bytes::<_, u64>(name.as_bytes(), |p| -> Result<_, Errno> {
                Ok(rt::readlinkat_cpath_raw(raw_dir, p, buf)?)
            })
            .map_err(|e| match e {
                rt::OneOf2::A(e) => e,
                rt::OneOf2::B(e) => e,
            })?,
        )
    }
}

// std/os/fd/dirent.blood
#[cfg(test)]
impl BorrowedDirFd {
    /// Recursively removes directory subtree `leaf` (raw single-component leaf bytes, arbitrary
    /// non-UTF-8, safe past `PATH_MAX`) relative to `parent` without ever following symlinks. A leaf
    /// that is more than one component under this host's rules (`..\victim`, `C:\victim`,
    /// `\\server\share` on Windows) fails `EINVAL` before the first call.
    /// Holds at most `RM_TREE_MAX_OPEN_DIRS` (64) open directory descriptors and one shared 8 KiB
    /// dirent scratch buffer, unwinding and re-descending iteratively on deep trees or `EMFILE`.
    pub fn remove_tree_at_bytes(self, leaf: &[u8]) -> Result<(), Errno> {
        rt::validate_single_leaf_bytes(leaf)?;
        let fast_rm: i32 = match 'try_1: {
            match self.unlink_at_bytes(leaf, rt::os::AT_REMOVEDIR) {
                Ok(v) => v,
                Err(e) => break 'try_1 Err(e),
            };
            Ok(0)
        } {
            Ok(v) => v,
            Err(Errno { code }) => code,
        };
        if fast_rm == 0 || fast_rm == libc::ENOENT {
            return Ok(());
        }
        if fast_rm != libc::ENOTEMPTY && fast_rm != libc::EEXIST {
            return Err(Errno { code: fast_rm });
        }
        let mut dent_buf: Bytes = vec![0; 8192];
        let mut deep: Vec<Vec<Vec<u8>>> = Vec::new();
        let mut leaf_v: Vec<u8> = Vec::with_capacity(leaf.len());
        leaf_v.extend_from_slice(leaf);
        let mut rel: Vec<Vec<u8>> = vec![leaf_v];
        let mut hit_emfile: bool = false;
        let sub: DirFd = self.open_dir_at_nofollow_bytes(leaf)?;
        let deferred: bool =
            rt::rm_clear_dir_fd_bytes(sub, 1, &mut dent_buf, &mut rel, &mut deep, &mut hit_emfile)?;
        if deferred {
            rt::rm_drain_deferred_bytes_borrowed(self, leaf, &mut dent_buf, deep)
        } else {
            rt::unlink_at_bytes_ok_borrowed(self, leaf, rt::os::AT_REMOVEDIR)
        }
    }
}

// std/os/fd/dir.blood
#[cfg(test)]
impl BorrowedDirFd {
    /// Atomically renames `old_rel` under `old_dir` to `new_rel` under `new_dir` (`renameat(2)`).
    pub fn rename_at_bytes(
        self,
        old_rel: &[u8],
        new_dir: BorrowedDirFd,
        new_rel: &[u8],
    ) -> Result<(), Errno> {
        let b1: Bytes = rt::heap_cpath_buf(old_rel)?;
        let b2: Bytes = rt::heap_cpath_buf(new_rel)?;
        rt::renameat_cpath_raw(
            self.raw_fd(),
            rt::cpath_in_bytes(&b1, 0, old_rel.len() as u64)?,
            new_dir.raw_fd(),
            rt::cpath_in_bytes(&b2, 0, new_rel.len() as u64)?,
        )?;
        if b1[old_rel.len()] != 0 || b2[new_rel.len()] != 0 {
            return Err(Errno { code: libc::EINVAL });
        };
        Ok(())
    }
}

// std/os/fd/dir.blood
#[cfg(test)]
impl BorrowedDirFd {
    /// Zero-copy Linux `statx(2)` directly out of NUL-terminated `buf[off..off + len]` into `stx`.
    pub fn statx_in(
        self,
        buf: &Bytes,
        off: u64,
        len: u64,
        flags: i32,
        mask: u32,
        stx: &mut StatxBuf,
    ) -> Result<(), Errno> {
        let p: RawCPath = rt::cpath_in_bytes(buf, off, len)?;
        rt::statx_cpath_raw(self.raw_fd(), p, flags, mask, stx)?;
        rt::check_cpath_nul(buf, off, len)
    }
}

// std/os/fd/dir.blood
#[cfg(test)]
impl BorrowedDirFd {
    /// Linux `statx(2)` on open directory `dir` itself (`AT_EMPTY_PATH | AT_STATX_DONT_SYNC`).
    pub fn statx_self(self, mask: u32, stx: &mut StatxBuf) -> Result<(), Errno> {
        let stk: CNameStack256 = CNameStack256 { bytes: [0u8; 256] };
        rt::statx_cpath_raw(
            self.raw_fd(),
            rt::stack_cpath(&stk.bytes),
            rt::os::AT_EMPTY_PATH | rt::os::AT_STATX_DONT_SYNC,
            mask,
            stx,
        )?;
        if stk.bytes[0] != 0 {
            return Err(Errno { code: libc::EINVAL });
        };
        Ok(())
    }
}

// std/os/fd/paths.blood
#[cfg(test)]
impl BorrowedDirFd {
    /// Creates a symbolic link `name` under `dir` pointing to `target` (`symlinkat(2)`). Rejects
    /// empty paths with `ENOENT`, embedded NULs with `EINVAL`, retries `EINTR`, and fails `ENOSYS`
    /// on Windows and WASM.
    pub fn symlinkat(self, target: &str, name: &str) -> Result<(), Errno> {
        if target.is_empty() || name.is_empty() {
            return Err(Errno { code: libc::ENOENT });
        }
        let b1: Bytes = rt::heap_cpath_buf(target.as_bytes())?;
        let b2: Bytes = rt::heap_cpath_buf(name.as_bytes())?;
        rt::symlinkat_cpath_raw(
            rt::cpath_in_bytes(&b1, 0, target.len() as u64)?,
            self.raw_fd(),
            rt::cpath_in_bytes(&b2, 0, name.len() as u64)?,
        )?;
        if b1[target.len()] != 0 || b2[name.len()] != 0 {
            return Err(Errno { code: libc::EINVAL });
        };
        Ok(())
    }
}

// std/os/fd/dir.blood
#[cfg(test)]
impl BorrowedDirFd {
    /// Flushes an open directory with the same full-sync and unsupported-filesystem rules as
    /// `std.os.sync_dir`, but without reopening its path. On Windows `std.rt.win_sync` validates
    /// the descriptor and returns without issuing a directory flush.
    pub fn sync(self) -> Result<(), Errno> {
        let raw: i32 = self.raw_fd();
        let err: Option<i32> = match 'try_1: {
            if cfg!(target_os = "linux") {
                loop {
                    let got: Attempt<()> = match 'try_3: {
                        match rt::raw::os::libc::fsync(raw) {
                            Ok(v) => v,
                            Err(e) => break 'try_3 Err(e),
                        };
                        Ok(Attempt::Done(()))
                    } {
                        Ok(v) => v,
                        Err(Errno { code }) => rt::os::interrupted(code),
                    };
                    if matches!(
                        match rt::os::settle(got) {
                            Ok(v) => v,
                            Err(e) => break 'try_1 Err(e),
                        },
                        Some(..)
                    ) {
                        break;
                    }
                }
            } else {
                let code: i32 = loop {
                    let got: Attempt<i32> = match 'try_5: {
                        match rt::raw::os::libc::fcntl(raw, rt::os::F_FULLFSYNC, 0) {
                            Ok(v) => v,
                            Err(e) => break 'try_5 Err(e),
                        };
                        Ok(Attempt::Done(0))
                    } {
                        Ok(v) => v,
                        Err(Errno { code }) => rt::os::interrupted(code),
                    };
                    match got {
                        Attempt::Done(value) => break value,
                        Attempt::Again => continue,
                        Attempt::Err(code) => break code,
                    }
                };
                if code != 0 && !rt::os::full_sync_unsupported(code) {
                    break 'try_1 Err(Errno { code });
                }
                if code != 0 {
                    loop {
                        let got: Attempt<()> = match 'try_7: {
                            match rt::raw::os::libc::fsync(raw) {
                                Ok(v) => v,
                                Err(e) => break 'try_7 Err(e),
                            };
                            Ok(Attempt::Done(()))
                        } {
                            Ok(v) => v,
                            Err(Errno { code }) => rt::os::interrupted(code),
                        };
                        if matches!(
                            match rt::os::settle(got) {
                                Ok(v) => v,
                                Err(e) => break 'try_1 Err(e),
                            },
                            Some(..)
                        ) {
                            break;
                        }
                    }
                }
            }
            Ok(None)
        } {
            Ok(v) => v,
            Err(Errno { code }) => {
                if rt::os::full_sync_unsupported(code) {
                    None
                } else {
                    Some(code)
                }
            }
        };
        if let Some(code) = err {
            return Err(Errno { code });
        };
        Ok(())
    }
}

// std/os/fd/dir.blood
#[cfg(test)]
impl BorrowedDirFd {
    /// Unlinks `rel` under `dir` (`unlinkat(2)`), retrying `EINTR`; never follows symlinks.
    pub fn unlink_at(self, rel: &str, flags: i32) -> Result<(), Errno> {
        rt::unlinkat_slice_raw(self.raw_fd(), rel.as_bytes(), flags)
    }
}

// std/os/fd/dir.blood
#[cfg(test)]
impl BorrowedDirFd {
    /// Zero-copy `unlinkat(2)` directly out of NUL-terminated `buf[off..off + len]`.
    pub fn unlink_at_in(self, buf: &Bytes, off: u64, len: u64, flags: i32) -> Result<(), Errno> {
        let raw_dir: i32 = self.raw_fd();
        let p: RawCPath = rt::cpath_in_bytes(buf, off, len)?;
        rt::unlinkat_cpath_raw(raw_dir, p, flags)?;
        rt::check_cpath_nul(buf, off, len)
    }
}

// std/os/fd/paths.blood
#[cfg(test)]
impl BorrowedDirFd {
    /// Sets access and modification timestamps on `name` relative to `dir` (`utimensat(2)`) with
    /// `flags` (e.g. `0` or `std.os.AT_SYMLINK_NOFOLLOW`). Rejects empty `name` with `ENOENT`,
    /// embedded NULs with `EINVAL`, retries `EINTR`, and fails `ENOSYS` on Windows and WASM.
    pub fn utimensat(self, name: &str, times: FileTimes, flags: i32) -> Result<(), Errno> {
        if name.is_empty() {
            return Err(Errno { code: libc::ENOENT });
        }
        let raw_dir: i32 = self.raw_fd();
        rt::with_cpath_bytes::<_, ()>(name.as_bytes(), |p| -> Result<_, Errno> {
            {
                rt::utimensat_cpath_raw(raw_dir, p, times, flags)?;
                Ok(())
            }
        })
        .map_err(|e| match e {
            rt::OneOf2::A(e) => e,
            rt::OneOf2::B(e) => e,
        })?;
        Ok(())
    }
}

// std/os/fd/dirent.blood
#[cfg(test)]
impl BorrowedDirFd {
    /// Appends the entries of `dir` to `out` without sorting, skipping `.`, `..`, and non-UTF-8
    /// names, reading directly from `dir` (`getdents64` / `getdirentries`) with zero extra
    /// `open`/`close`. Reads from `dir`'s current cursor (call once right after opening; relative
    /// `*at` calls leave the cursor untouched). `DT_UNKNOWN` entries are classified via
    /// `fstatat(AT_SYMLINK_NOFOLLOW)`. A failure leaves `out` at its prior length.
    pub fn list_dir_into(self, out: &mut Vec<DirEntry>) -> Result<(), Errno> {
        let base: u64 = out.len() as u64;
        let code: i32 = rt::list_dir_fd_raw(self.raw_fd(), out);
        if code != 0 {
            out.truncate(base as usize);
            return Err(Errno { code });
        };
        Ok(())
    }
}
