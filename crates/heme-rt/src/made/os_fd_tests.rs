//! Translated from `std.os.fd_tests`.
pub use crate::made::types::*;
use crate::os::*;
use crate::sys::*;
use crate::*;
use std::sync::{Arc, Mutex};

// std/os/fd_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn join_errno<T>(t: rt::tasks::Task<'_, Result<T, Errno>>) -> Result<T, Errno> {
    match t.join() {
        Ok(value) => Ok(value),
        Err(error) => Err(error),
    }
}

// std/os/fd_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn remove_tree_quiet(path: &str) {
    let _ = rt::os::remove_all(path);
}

// std/os/fd_tests.blood
#[cfg(test)]
#[cfg(test)]
pub fn write_bytes(path: &str, text: &str) -> Result<(), Errno> {
    let fd: Fd = rt::os::open(
        path,
        rt::os::O_WRONLY | rt::os::O_CREAT | rt::os::O_TRUNC,
        420,
    )?;
    let _fd_guard = Scoped::new(fd, rt::os::close_quiet);
    rt::os::write_all(fd, text.as_bytes())
}

// std/os/fd_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn read_via_fdatsys(
    raw_dir: i32,
    path: &str,
    name: &str,
) -> Result<(i32, Result<(i64, i64, i64, i64, bool), Errno>), Errno> {
    let mut path_st: CStat = rt::sys::zero_stat();
    rt::raw::os::fd_at_sys::stat(path, &mut path_st)?;
    let mut at_st: CStat = rt::sys::zero_stat();
    let raw_fd: i32 = {
        let cname: CStr = match rt::CStr::from_str(name) {
            Ok(v) => v,
            Err(Malformed { .. }) => return Err(Errno { code: libc::EINVAL }),
        };
        rt::raw::os::fd_at_sys::fstatat(raw_dir, cname, &mut at_st, rt::os::AT_SYMLINK_NOFOLLOW)?;
        rt::raw::os::fd_at_sys::openat(raw_dir, cname, rt::os::O_RDONLY | rt::os::O_CLOEXEC, 0)?
    };
    let outcome: Result<(i64, i64, i64, i64, bool), Errno> = match 'try_1: {
        let mut st: CStat = rt::sys::zero_stat();
        match rt::raw::os::fd_at_sys::fstat(raw_fd, &mut st) {
            Ok(v) => v,
            Err(e) => break 'try_1 Err(e),
        };
        let end_pos: i64 = match rt::raw::os::fd_at_sys::lseek(raw_fd, 0, rt::os::SEEK_END) {
            Ok(v) => v,
            Err(e) => break 'try_1 Err(e),
        };
        let _zero_pos: i64 = match rt::raw::os::fd_at_sys::lseek(raw_fd, 0, rt::os::SEEK_SET) {
            Ok(v) => v,
            Err(e) => break 'try_1 Err(e),
        };
        let (n_read, n_pread, ok): (i64, i64, bool) = {
            let head = &mut rt::filled::<u8>(0, 5)[..];
            let tail = &mut rt::filled::<u8>(0, 7)[..];
            let r1: i64 = match rt::raw::os::fd_at_sys::read(raw_fd, head) {
                Ok(v) => v,
                Err(e) => break 'try_1 Err(e),
            };
            let r2: i64 = match rt::raw::os::fd_at_sys::pread(raw_fd, tail, 6) {
                Ok(v) => v,
                Err(e) => break 'try_1 Err(e),
            };
            let bytes_ok: bool = r1 == 5
                && head[0] == 104
                && head[4] == 111
                && r2 == 7
                && tail[0] == 102
                && tail[6] == 115
                && rt::sys::stat_size(path_st) == rt::sys::stat_size(at_st);
            (r1, r2, bytes_ok)
        };
        Ok(Ok((rt::sys::stat_size(st), end_pos, n_read, n_pread, ok)))
    } {
        Ok(v) => v,
        Err(Errno { code }) => Err(Errno { code }),
    };
    Ok((raw_fd, outcome))
}

// std/os/fd_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn join_i32(t: rt::tasks::Task<'_, Result<i32, std::convert::Infallible>>) -> i32 {
    match t.join() {
        Ok(value) => value,
        Err(..) => -1,
    }
}

// std/os/fd_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn drain_fdatsys_subslice(
    raw_dir: i32,
    total_cap: u64,
    sub_len: u64,
    sentinel: u8,
) -> Result<(u64, u64, bool), Errno> {
    let mut backing: Vec<u8> = vec![sentinel; total_cap as usize];
    let mut base: DirSeek = DirSeek { pos: 0 };
    let (calls, total_bytes, in_bounds): (u64, u64, bool) = {
        let (mut c, mut acc, mut ok): (u64, u64, bool) = (0, 0, true);
        loop {
            let n: i64 = {
                let sub = &mut backing[..sub_len as usize];
                if cfg!(target_os = "linux") {
                    rt::os::getdents64(raw_dir, sub)?
                } else if cfg!(target_os = "macos") {
                    rt::raw::os::fd_at_sys::getdirentries(raw_dir, sub, &mut base)?
                } else {
                    return Err(Errno { code: libc::ENOSYS });
                }
            };
            if n < 0 || n as u64 > sub_len {
                break (c, acc, false);
            }
            if n == 0 {
                break (c, acc, ok);
            }
            {
                (c, acc) = (c + 1, acc + n as u64);
                continue;
            };
        }
    };
    let tail_intact: bool = 'find_2: {
        for i in sub_len..total_cap {
            if backing[i as usize] != sentinel {
                break 'find_2 false;
            }
        }
        true
    };
    Ok((calls, total_bytes, in_bounds && tail_intact))
}

// std/os/fd_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn push_cstr(buf: &mut Bytes, name: &str) -> u64 {
    let off: u64 = buf.len() as u64;
    rt::push_bytes(buf, name.as_bytes());
    rt::push_byte(buf, 0);
    off
}

// std/os/fd_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn is_nofollow_err(code: i32) -> bool {
    code == libc::ELOOP || code == libc::ENOTDIR
}

// std/os/fd_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn make_symlink(target: &str, link: &str) -> Result<(), IoError> {
    let mut cmd: Command = rt::sys::command("ln");
    rt::sys::arg(&mut cmd, "-s");
    rt::sys::arg(&mut cmd, target);
    rt::sys::arg(&mut cmd, link);
    let out: Output = rt::sys::process::run_status(&cmd)?;
    let ok: Exit = Exit::Code(0);
    if out.status != ok {
        return Err(rt::sys::io(IoKind::Invalid, "ln -s failed"));
    };
    Ok(())
}

// std/os/fd_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn borrow_raw_from_view(f: &Fd) -> i32 {
    f.raw
}

// std/os/fd_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn close_map_quiet(m: ReadMap) {
    let _ = rt::ReadMap::close(m);
}

// std/os/fd_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn mmap_fd_errno(fd: BorrowedFd, len: u64) -> i32 {
    match 'try_1: {
        let m: ReadMap = match rt::os::mmap_ro_fd(fd, len) {
            Ok(v) => v,
            Err(e) => break 'try_1 Err(e),
        };
        rt::os::fd_tests::close_map_quiet(m);
        Ok(0)
    } {
        Ok(v) => v,
        Err(Errno { code }) => code,
    }
}

// std/os/fd_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn fd_map_test_err(fd: BorrowedFd, offset: u64, len: u64) -> i32 {
    match 'try_1: {
        let m: ReadMap = match rt::os::mmap_ro_fd_at(fd, offset, len) {
            Ok(v) => v,
            Err(e) => break 'try_1 Err(e),
        };
        rt::os::fd_tests::close_map_quiet(m);
        Ok(0)
    } {
        Ok(v) => v,
        Err(Errno { code }) => code,
    }
}

// std/os/fd_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn fd_map_test_method_err(fd: BorrowedFd, offset: u64, len: u64) -> i32 {
    match 'try_1: {
        let m: ReadMap = match rt::os::mmap_ro_fd_at(fd, offset, len) {
            Ok(v) => v,
            Err(e) => break 'try_1 Err(e),
        };
        rt::os::fd_tests::close_map_quiet(m);
        Ok(0)
    } {
        Ok(v) => v,
        Err(Errno { code }) => code,
    }
}

// std/os/fd_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn fd_map_test_raw_err(fd: i32, offset: u64, bytes: u64) -> i32 {
    match 'try_1: {
        let _raw: (u64, u64) = match rt::rt::read_map_raw_at(fd, offset, bytes) {
            Ok(v) => v,
            Err(e) => break 'try_1 Err(e),
        };
        Ok(0)
    } {
        Ok(v) => v,
        Err(Errno { code }) => code,
    }
}

// std/os/fd_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn cpath_bytes(name: &str) -> Bytes {
    let mut b: Bytes = Bytes::with_capacity(name.len() + 1);
    rt::push_bytes(&mut b, name.as_bytes());
    rt::push_byte(&mut b, 0);
    b
}

// std/os/fd_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn stat_from_view_dir(d: &DirFd, rel: &str) -> Result<i64, Errno> {
    let a: i64 = rt::sys::stat_size(d.fstatat(rel, 0)?);
    let b: i64 = rt::sys::stat_size(d.borrow_dir().fstatat(rel, 0)?);
    assert_eq!(a, b);
    Ok(a)
}

// std/os/fd_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn fork_stat_borrowed_recursive(
    wi: u64,
    dir: BorrowedDirFd,
    names: &Vec<Str>,
    out: &mut Vec<i64>,
) {
    if wi == 0 {
        out.push(rt::os::fd_tests::stat_in_borrowed_worker(dir, &names[0]));
        return;
    }
    rt::tasks::scope(|scope_1__| {
        let t = scope_1__.fork(move || -> Result<_, std::convert::Infallible> {
            Ok(rt::os::fd_tests::stat_in_borrowed_worker(
                dir,
                &names[wi as usize],
            ))
        });
        rt::os::fd_tests::fork_stat_borrowed_recursive(wi - 1, dir, names, out);
        match t.join() {
            Ok(sz) => out.push(sz),
            Err(_) => out.push(-2),
        }
    });
}

// std/os/fd_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn stat_in_borrowed_worker(dir: BorrowedDirFd, name: &str) -> i64 {
    let mut pbuf: Bytes = Bytes::with_capacity(name.len() + 1);
    rt::push_bytes(&mut pbuf, name.as_bytes());
    rt::push_byte(&mut pbuf, 0);
    let mut st: CStat = rt::sys::zero_stat();
    match dir.fstatat_in(
        &pbuf,
        0,
        name.len() as u64,
        &mut st,
        rt::os::AT_SYMLINK_NOFOLLOW,
    ) {
        Ok(_) => rt::sys::stat_size(st),
        Err(_) => -1,
    }
}
