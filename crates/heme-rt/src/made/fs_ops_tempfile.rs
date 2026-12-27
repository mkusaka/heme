//! Translated from `std.fs_ops.TempFile`.
use crate::fs_ops::*;
pub use crate::made::types::*;
use crate::*;
use std::sync::{Arc, Mutex};

// std/fs_ops.blood
#[cfg(test)]
impl TempFile {
    /// Consumes the temp file, closing its descriptor via `std.sys.Fs.close` and keeping it on disk at
    /// `path` for the owner to read or remove; any close error propagates as `std.sys.IoError`. Because
    /// `TempFile` is `linear`, double-close and write-after-close cannot compile.
    pub fn close(self) -> Result<(), IoError> {
        let TempFile { path: _, fd } = self;
        rt::sys::fs::close(fd)
    }
}

// std/fs_ops.blood
#[cfg(test)]
impl TempFile {
    /// Creates an empty scratch file under `std.sys.temp_dir_for` (POSIX `TMPDIR` or `/tmp`; Windows
    /// `TEMP`/`TMP`/`TMPDIR` or `%SystemRoot%\Temp`), opened exclusively through
    /// `std.sys.Fs.open_mode_os` with `std.sys.OpenHow.CreateNew` and mode `0o600` (`O_CLOEXEC` on
    /// POSIX), seeded via `std.sys.Fs.temp_seed`. `prefix` must be a single leaf name (no `/`, `\\`,
    /// NUL, `.`, or `..`), else fails `std.sys.IoError` with kind `Invalid`; exhausting 64 seeded
    /// attempts fails `std.sys.IoError` with kind `Exists`.
    pub fn create(prefix: &str) -> Result<TempFile, IoError> {
        if !rt::fs_ops::temp_prefix_valid(prefix) {
            return Err(rt::sys::io(IoKind::Invalid, prefix));
        }
        let flavor: PathFlavor = rt::path::host_flavor();
        let base: Str = rt::sys::temp_dir_for(flavor);
        let (pid, seed): (i32, u64) = rt::sys::fs::temp_seed(prefix);
        Ok({
            let mut n: u64 = 0;
            loop {
                if n == 64 {
                    return Err(rt::sys::io(IoKind::Exists, &base));
                }
                let leaf: Str = rt::os::temp_name("", prefix, pid, seed.wrapping_add(n));
                let full: Str = rt::path::join_in(flavor, &base, &leaf);
                let opened: Result<Fd, IoError> = rt::sys::fs::open_mode_os(
                    &rt::OsPath::from_str(&full),
                    OpenHow::CreateNew,
                    384,
                );
                match &opened {
                    Ok(fd) => {
                        break TempFile {
                            path: full,
                            fd: *fd,
                        };
                    }
                    Err(err) => {
                        if matches!(err.kind, IoKind::Exists) {
                            {
                                n = n + 1;
                                continue;
                            };
                        } else {
                            return Err(err.clone());
                        }
                    }
                }
            }
        })
    }
}

// std/fs_ops.blood
#[cfg(test)]
impl TempFile {
    /// The path of the file this temp file created.
    pub fn path(&self) -> Str {
        self.path.clone()
    }
}

// std/fs_ops.blood
#[cfg(test)]
impl TempFile {
    /// Consumes the temp file, closing its descriptor and unlinking `path` via `std.sys.Fs`; close and
    /// remove failures are swallowed so cleanup never leaves the `linear` value unconsumed.
    pub fn remove(self) {
        let TempFile { path, fd } = self;
        let _ = match 'try_1: {
            match rt::sys::fs::close(fd) {
                Ok(v) => v,
                Err(e) => break 'try_1 Err(e),
            };
            Ok(true)
        } {
            Ok(v) => v,
            Err(IoError { .. }) => false,
        };
        let _ = match 'try_2: {
            match rt::sys::fs::remove(&path) {
                Ok(v) => v,
                Err(e) => break 'try_2 Err(e),
            };
            Ok(true)
        } {
            Ok(v) => v,
            Err(IoError { .. }) => false,
        };
    }
}

// std/fs_ops.blood
#[cfg(test)]
impl TempFile {
    /// Appends `bytes` to the temp file's descriptor via `std.sys.Fs.write_all`, failing `std.sys.IoError`.
    pub fn write_all(&self, bytes: &[u8]) -> Result<(), IoError> {
        rt::sys::fs::write_all(self.fd, bytes)
    }
}
