//! Translated from `std.sys.fs.Lock`.
pub use crate::made::types::*;
use crate::sys::fs::*;
use crate::sys::*;
use crate::*;
use std::sync::{Arc, Mutex};

// std/sys/fs/lock.blood
#[cfg(test)]
impl Lock {
    /// Unlocks and closes `lock` without unlinking its sibling sentinel file.
    ///
    /// Must run under the same [[std.sys.Fs]] provider chain that acquired `lock`. Secondary errors
    /// from unlocking or closing are ignored so cleanup stays infallible.
    pub fn release(self) {
        let Lock { fd } = self;
        rt::sys::fs::lock(fd, FlockMode::Unlock).unwrap_or_else(|_| ());
        rt::sys::fs::close_quiet(fd);
    }
}

// std/sys/fs/lock.blood
#[cfg(test)]
impl Lock {
    /// Opens `sentinel` without following a final symlink and confirms it is a regular file.
    pub(crate) fn open_sentinel(sentinel: &str) -> Result<Fd, IoError> {
        let fd = rt::sys::fs::open(sentinel, OpenHow::ReadWriteCreateNoFollow)
            .map_err(|error| error.with_path(sentinel))?;
        let end_1__ = 'defer_1: {
            let stat = match rt::sys::fs::stat_fd(fd) {
                Ok(v) => v,
                Err(error) => break 'defer_1 Err(error.with_path(sentinel)),
            };
            match stat.kind {
                FileKind::File => Ok(fd),
                FileKind::Dir => break 'defer_1 Err(rt::sys::io(IoKind::IsDir, sentinel)),
                FileKind::Symlink | FileKind::Other => {
                    break 'defer_1 Err(rt::sys::io(IoKind::Invalid, sentinel));
                }
            }
        };
        if end_1__.is_err() {
            rt::sys::fs::close_quiet(fd);
        }
        end_1__
    }
}

// std/sys/fs/lock.blood
#[cfg(test)]
impl Lock {
    /// Computes the sibling sentinel `<dir>/.<leaf>.lock` under the host path flavor.
    pub(crate) fn sentinel_path(path: &str) -> Result<Str, IoError> {
        if path.is_empty() {
            return Err(rt::sys::io(IoKind::Invalid, path));
        }
        if rt::text::find_byte_in(path, 0, path.len() as u64, 0) < path.len() as u64 {
            return Err(rt::sys::io(IoKind::Invalid, path));
        }
        let flavor = rt::path::host_flavor();
        if rt::path::is_sep_in(flavor, path.as_bytes()[path.len() - 1]) {
            return Err(rt::sys::io(IoKind::Invalid, path));
        }
        let Some(leaf) = rt::path::file_name_view_in(flavor, path) else {
            return Err(rt::sys::io(IoKind::Invalid, path));
        };
        rt::sys::require_sibling_leaf(flavor, leaf.as_bytes(), path)?;
        let parent = match rt::path::parent_in(flavor, path) {
            Ok(v) => v,
            Err(NotFound {}) => return Err(rt::sys::io(IoKind::Invalid, path)),
        };
        Ok(rt::path::join_in(
            flavor,
            &parent,
            &rt::text(&[&".", &leaf, &".lock"]),
        ))
    }
}

// std/sys/fs/lock.blood
#[cfg(test)]
impl Lock {
    /// Probes one non-blocking lock on `fd`, returning `false` only on `IoKind.WouldBlock`.
    pub(crate) fn probe(fd: Fd, kind: Kind, sentinel: &str) -> Result<bool, IoError> {
        match rt::sys::fs::lock(fd, kind.nonblocking_mode()) {
            Ok(_) => Ok(true),
            Err(error) => {
                if matches!(error.kind, IoKind::WouldBlock) {
                    Ok(false)
                } else {
                    Err(error.with_path(sentinel))
                }
            }
        }
    }
}
