//! Translated from `std.sys.fs_lock_tests`.
pub use crate::made::types::*;
use crate::sys::*;
use crate::sys::*;
use crate::*;
use std::sync::{Arc, Mutex};

// std/sys/fs/lock_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn assert_contended(path: &str, kind: Kind) -> Result<(), IoError> {
    let attempt = rt::sys::fs::try_lock_path(path, kind)?;
    match attempt {
        Some(guard) => {
            guard.release();
            assert!(false);
            Ok(())
        }
        None => Ok(()),
    }
}

// std/sys/fs/lock_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn assert_error(got: &Option<IoError>, want_kind: IoKind, want_path: &str) {
    let Some(error) = got else {
        assert!(false);
        return;
    };
    assert!(error.kind == want_kind);
    assert_eq!(&*error.path, AsRef::<str>::as_ref(&want_path));
}

// std/sys/fs/lock_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn host_join(directory: &str, leaf: &str) -> Str {
    rt::path::join_in(rt::path::host_flavor(), directory, leaf)
}

// std/sys/fs/lock_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn lock_within_error(path: &str, timeout: Duration) -> Option<IoError> {
    match 'try_1: {
        let guard = match rt::sys::fs::lock_path_within(path, timeout, Kind::Exclusive) {
            Ok(v) => v,
            Err(e) => break 'try_1 Err(e),
        };
        guard.release();
        Ok(None)
    } {
        Ok(v) => v,
        Err(error) => Some(error),
    }
}

// std/sys/fs/lock_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn lock_error(path: &str) -> Option<IoError> {
    match 'try_1: {
        let guard = match rt::sys::fs::lock_path(path, Kind::Exclusive) {
            Ok(v) => v,
            Err(e) => break 'try_1 Err(e),
        };
        guard.release();
        Ok(None)
    } {
        Ok(v) => v,
        Err(error) => Some(error),
    }
}

// std/sys/fs/lock_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn nonblocking_lock_error(path: &str) -> Option<IoError> {
    match 'try_1: {
        if let Some(guard) = match rt::sys::fs::try_lock_path(path, Kind::Exclusive) {
            Ok(v) => v,
            Err(e) => break 'try_1 Err(e),
        } {
            guard.release();
        }
        Ok(None)
    } {
        Ok(v) => v,
        Err(error) => Some(error),
    }
}
