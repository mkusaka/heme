//! Translated from `std.sys.AtomicFile`.
pub use crate::made::types::*;
use crate::sys::*;
use crate::*;
use std::sync::{Arc, Mutex};

// std/sys/fs.blood
impl AtomicFile {
    /// Closes `f`'s descriptor and removes its sibling temp file, ignoring secondary errors.
    pub fn abort(self) {
        match self {
            AtomicFile {
                fd,
                tmp,
                target: _,
                dir: _,
                shown: _,
            } => {
                rt::sys::close_quiet(fd);
                let _ = rt::sys::fs::remove_os(&tmp);
            }
        }
    }
}

// std/sys/fs.blood
impl AtomicFile {
    /// Flushes `f` with `mode`, closes it, atomically renames it over its target, and flushes the
    /// parent directory.
    ///
    /// Collapses pre-rename (`sync`, `close`, `rename`) and post-rename (`sync_dir`) failures into
    /// their underlying [[std.sys.IoError]]. Call [[std.sys.AtomicFile.commit_durable_staged]] when
    /// you need to distinguish whether `rename` already replaced the target.
    pub fn commit_durable(self, mode: SyncMode) -> Result<(), IoError> {
        rt::AtomicFile::commit_durable_staged(self, mode)
            .map_err(|e| rt::AtomicCommitError::into_io_error(e))?;
        Ok(())
    }
}

// std/sys/fs.blood
impl AtomicFile {
    /// Creates an exclusive sibling staging file beside lossless `OsPath` `path` with `mode`
    /// (`OpenHow.CreateNew`, up to 64 seeded attempts via [[std.sys.Fs.temp_seed]]). With
    /// [[std.sys.SystemFs]] on POSIX, the umask applies to `mode`.
    pub fn create_os(path: &OsPath, mode: u32) -> Result<AtomicFile, IoError> {
        let shown: Str = path.display_safe();
        let raw = path.view_of();
        if raw.is_empty() {
            return Err(rt::sys::io(IoKind::NotFound, &shown));
        }
        if rt::bytes::find_byte(raw, 0, raw.len() as u64, 0) < raw.len() as u64 {
            return Err(rt::sys::io(IoKind::Invalid, &shown));
        }
        let flavor: PathFlavor = rt::path::host_flavor();
        if rt::path::is_sep_in(flavor, raw[raw.len() - 1]) {
            let st: Stat = rt::sys::fs::stat_os(path)?;
            if matches!(st.kind, FileKind::Dir) {
                return Err(rt::sys::io(IoKind::IsDir, &shown));
            } else {
                return Err(rt::sys::io(IoKind::NotDir, &shown));
            }
        }
        let Some(leaf) = path.file_name_in(flavor) else {
            return Err(rt::sys::io(IoKind::Invalid, &shown));
        };
        rt::sys::require_sibling_leaf(flavor, leaf, &shown)?;
        let Some(dir) = path.parent_in(flavor) else {
            return Err(rt::sys::io(IoKind::Invalid, &shown));
        };
        let dir_os: OsPath = rt::OsPath::from_bytes(dir);
        let (pid, seed): (i32, u64) =
            rt::sys::fs::temp_seed(&rt::OsPath::from_bytes(leaf).display_safe());
        for attempt in 0u64..64 {
            let tmp: OsPath =
                rt::os::temp_name_bytes_in(flavor, dir, leaf, pid, seed.wrapping_add(attempt));
            let opened: Result<Fd, IoError> = match 'try_2: {
                Ok(Ok(
                    match rt::sys::fs::open_mode_os(&tmp.clone(), OpenHow::CreateNew, mode) {
                        Ok(v) => v,
                        Err(e) => break 'try_2 Err(e),
                    },
                ))
            } {
                Ok(v) => v,
                Err(e) => Err(e),
            };
            match opened {
                Ok(fd) => {
                    return Ok(AtomicFile {
                        fd,
                        tmp,
                        target: path.clone(),
                        dir: dir_os,
                        shown,
                    });
                }
                Err(error) => {
                    if !matches!(error.kind, IoKind::Exists) {
                        return Err(rt::sys::io(error.kind, &shown));
                    }
                }
            }
        }
        Err(rt::sys::io(IoKind::Exists, &shown))
    }
}

// std/sys/fs.blood
impl AtomicFile {
    /// Transfers ownership of the staging `(temp_path, fd)` to callers that manage a custom publish
    /// step (such as exclusive hard-link publication).
    pub fn into_parts(self) -> (OsPath, Fd) {
        match self {
            AtomicFile {
                fd,
                tmp,
                target: _,
                dir: _,
                shown: _,
            } => (tmp, fd),
        }
    }
}

// std/sys/fs.blood
impl AtomicFile {
    /// Writes all of `bytes` to `f`'s staging descriptor, tagging failures with the target path.
    /// The caller still owns `f` and must call [[abort]] on failure.
    pub fn write_all(&self, bytes: &[u8]) -> Result<(), IoError> {
        rt::sys::fs::write_all(self.fd, bytes).map_err(|e| rt::sys::io(e.kind, &self.shown))?;
        Ok(())
    }
}

// std/sys/fs.blood
impl AtomicFile {
    /// Flushes `f` with `mode`, closes it before rename (required on Windows), atomically renames it
    /// over its target, and flushes the parent directory, reporting the failing stage in
    /// [[std.sys.AtomicCommitError]].
    ///
    /// Prefer this over [[std.sys.AtomicFile.commit_durable]] when callers must know whether `rename`
    /// already replaced the target (`SyncDir` means the target is updated and left in place; `Sync`,
    /// `Close`, and `Rename` mean the staging temp was removed and the target was left untouched).
    pub fn commit_durable_staged(self, mode: SyncMode) -> Result<(), AtomicCommitError> {
        rt::AtomicFile::commit_staged(self, Some(mode))
    }
}

// std/sys/fs.blood
impl AtomicFile {
    pub(crate) fn commit_staged(self, sync: Option<SyncMode>) -> Result<(), AtomicCommitError> {
        match self {
            AtomicFile {
                fd,
                tmp,
                target,
                dir,
                shown,
            } => {
                let sync_dir: bool = matches!(sync, Some(_));
                {
                    let end_1__: rt::Flow<
                        _,
                        _,
                        std::convert::Infallible,
                        std::convert::Infallible,
                    > = 'defer_1: {
                        rt::Flow::Value({
                            if let Some(mode) = sync {
                                let sync_err: Option<IoKind> = match 'try_2: {
                                    match rt::sys::fs::sync(fd, mode) {
                                        Ok(v) => v,
                                        Err(e) => break 'try_2 Err(e),
                                    };
                                    Ok(None)
                                } {
                                    Ok(v) => v,
                                    Err(e) => Some(e.kind),
                                };
                                if let Some(kind) = sync_err {
                                    rt::sys::close_quiet(fd);
                                    break 'defer_1 rt::Flow::Return(Err(AtomicCommitError::Sync(
                                        rt::sys::io(kind, &shown),
                                    )));
                                }
                            }
                            if let Err(e) = rt::sys::fs::close(fd) {
                                break 'defer_1 rt::Flow::Return(Err(AtomicCommitError::Close(
                                    rt::sys::io(e.kind, &shown),
                                )));
                            }
                            if let Err(e) = rt::sys::fs::rename_os(&tmp, &target) {
                                break 'defer_1 rt::Flow::Return(Err(AtomicCommitError::Rename(
                                    rt::sys::io(e.kind, &shown),
                                )));
                            }
                        })
                    };

                    match end_1__ {
                        rt::Flow::Value(()) => {}
                        rt::Flow::Return(left_1__) => {
                            if left_1__.is_err() {
                                let _ = rt::sys::fs::remove_os(&tmp);
                            }
                            return left_1__;
                        }
                    }
                }
                if sync_dir {
                    rt::sys::fs::sync_dir_os(&dir).map_err(|e| AtomicCommitError::SyncDir(e))?;
                };
                Ok(())
            }
        }
    }
}

// std/sys/fs.blood
impl AtomicFile {
    /// Optionally flushes `f`'s descriptor, closes it before rename (required on Windows), renames
    /// the temp file over the target, and (when `sync` is `Some`) flushes the parent directory.
    ///
    /// Collapses every failure stage (including a post-rename parent-directory flush failure) into
    /// its underlying [[std.sys.IoError]]; call [[std.sys.AtomicFile.commit_durable_staged]] when you
    /// need to distinguish pre-rename failures from a post-rename `sync_dir` failure.
    pub fn commit_with(self, sync: Option<SyncMode>) -> Result<(), IoError> {
        rt::AtomicFile::commit_staged(self, sync)
            .map_err(|e| rt::AtomicCommitError::into_io_error(e))?;
        Ok(())
    }
}

// std/sys/fs.blood
#[cfg(test)]
impl AtomicFile {
    /// Borrows the staging descriptor without consuming `f` (e.g. for `std.os.fchmod`).
    pub fn borrow_fd(&self) -> BorrowedFd {
        self.fd
    }
}

// std/sys/fs.blood
#[cfg(test)]
impl AtomicFile {
    /// Closes and atomically renames `f` over its target without calling `fsync`.
    pub fn commit(self) -> Result<(), IoError> {
        rt::AtomicFile::commit_with(self, None)
    }
}

// std/sys/fs.blood
#[cfg(test)]
impl AtomicFile {
    /// UTF-8 `str` form of [[std.sys.AtomicFile.create_os]].
    pub fn create(path: &str, mode: u32) -> Result<AtomicFile, IoError> {
        rt::AtomicFile::create_os(&rt::OsPath::from_str(path), mode)
    }
}

// std/sys/fs.blood
#[cfg(test)]
impl AtomicFile {
    /// Returns a clone of the sibling temp file path.
    pub fn temp_path(&self) -> OsPath {
        self.tmp.clone()
    }
}
