//! Translated from `std.fs_ops_tests`.
pub use crate::made::types::*;
use crate::sys::*;
use crate::*;
use std::sync::{Arc, Mutex};

// std/fs_ops_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn file_perm(path: &str) -> Result<u16, Errno> {
    let mut st: CStat = rt::sys::zero_stat();
    {
        let _ = rt::raw::sys::fs_sys::lstat(path, &mut st)?;
    }
    Ok(rt::sys::stat_mode(st) & 511)
}

// std/fs_ops_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn make_file_with_mode(path: &str, mode: u32) -> Result<(), Errno> {
    let fd: Fd = rt::os::open(
        path,
        rt::os::O_WRONLY | rt::os::O_CREAT | rt::os::O_EXCL,
        384,
    )?;
    let err: Option<i32> = match 'try_1: {
        {
            let _ = match rt::raw::sys::fs_sys::fchmod(fd.raw, mode) {
                Ok(v) => v,
                Err(e) => break 'try_1 Err(e),
            };
        }
        Ok(None)
    } {
        Ok(v) => v,
        Err(Errno { code }) => Some(code),
    };
    rt::os::close_quiet(fd);
    if let Some(code) = err {
        return Err(Errno { code });
    };
    Ok(())
}

// std/fs_ops_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn run_sh_ok(script: &str, arg1: &str) -> bool {
    let mut cmd: Command = rt::sys::command("/bin/sh");
    rt::sys::arg(&mut cmd, "-c");
    rt::sys::arg(&mut cmd, script);
    rt::sys::arg(&mut cmd, "sh");
    rt::sys::arg(&mut cmd, arg1);
    match 'try_1: {
        let out: Output = {
            let _layer_2 = rt::sys::SystemProcess::provide();

            match rt::sys::process::run_status(&cmd) {
                Ok(v) => v,
                Err(e) => break 'try_1 Err(e),
            }
        };
        Ok(matches!(out.status, Exit::Code(0)))
    } {
        Ok(v) => v,
        Err(IoError { .. }) => false,
    }
}

// std/fs_ops_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn sort_entries(v: &mut Vec<DirEntry>) {
    rt::sure(rt::vec_::sort_by(
        v,
        |a: &DirEntry, b: &DirEntry| -> Result<_, std::convert::Infallible> {
            Ok(a.name.cmp(&b.name))
        },
    ));
}

// std/fs_ops_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn ensure_parent_warm_zero_alloc(path: &str) -> Result<(), Errno> {
    let _budget = AllocBudget::new(0);
    rt::fs_ops::ensure_parent(path)
}
