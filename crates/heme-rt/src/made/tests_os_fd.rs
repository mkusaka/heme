//! Translated from `std.tests.os_fd`.
pub use crate::made::types::*;
use crate::*;
use std::sync::{Arc, Mutex};

// std/os/fd_tests.blood
#[test]
#[cfg(test)]
fn dirfd_list_dir_into_fstatat_open_dir_at_nofollow_open_file_at_fd_read_pread_fstat_lseek_and_close_work_inside_scope_fork()
 {
    rt::testing::check(|| {
        {
            let _layer_9 = rt::tasks::deterministic();

            let root: Str = rt::os::temp_dir("/tmp", "b2_fdatsys_scope")?;
            let end_1__ = 'defer_1: {
                let sub_path: Str = rt::path::join(&root, "sub");
                match rt::os::mkdir_all(&sub_path) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                };
                match rt::os::fd_tests::write_bytes(
                    &rt::path::join(&root, "alpha.txt"),
                    "hello-alpha",
                ) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                };
                match rt::os::fd_tests::write_bytes(
                    &rt::path::join(&root, "scratch.txt"),
                    "drop-me",
                ) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                };
                match rt::os::fd_tests::write_bytes(
                    &rt::path::join(&sub_path, "nested.txt"),
                    "nested-ok",
                ) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                };
                let dir: DirFd = match rt::DirFd::open_dir_nofollow(&root) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                };
                let mut dir_scope = Scoped::new(dir, rt::DirFd::close_quiet);
                let dir = &mut *dir_scope;
                let (listed, alpha_sz, sub_cnt, nested_sz, fd_ok, reopened_sz) = match rt::tasks::scope(|scope_2__| -> rt::Flow<_, _, std::convert::Infallible, std::convert::Infallible> { 'scope_2__: {
rt::Flow::Value({
let t_list: rt::tasks::Task<'_, Result<(u64, i64), Errno>> = {
let dir = &*dir;
scope_2__.fork(move || -> Result<_, Errno> {
let mut out: Vec<DirEntry> = Vec::new();
dir.list_dir_into(&mut out)?;
let st: CStat = dir.fstatat("alpha.txt", rt::os::AT_SYMLINK_NOFOLLOW)?;
Ok((out.len() as u64, rt::sys::stat_size(st)))
})
};
let t_sub = {
let dir = &*dir;
scope_2__.fork(move || -> Result<_, Errno> {
let sub: DirFd = dir.open_dir_at_nofollow("sub")?;
let entries: Vec<DirEntry> = match sub.list_dir() { Ok(v) => v, Err(Errno { code }) => {
rt::DirFd::close_quiet(sub);
return Err(Errno { code });
}, };
let nst: CStat = match sub.fstatat("nested.txt", rt::os::AT_SYMLINK_NOFOLLOW) { Ok(v) => v, Err(Errno { code }) => {
rt::DirFd::close_quiet(sub);
return Err(Errno { code });
}, };
let nfd: Fd = match sub.open_file_at("nested.txt") { Ok(v) => v, Err(Errno { code }) => {
rt::DirFd::close_quiet(sub);
return Err(Errno { code });
}, };
let ok_io: bool = match 'try_3: {
let fst: CStat = match nfd.fstat() { Ok(v) => v, Err(e) => break 'try_3 Err(e) };
let eof_off: u64 = match nfd.lseek(0, rt::os::SEEK_END) { Ok(v) => v, Err(e) => break 'try_3 Err(e) };
let zero_off: u64 = match nfd.lseek(0, rt::os::SEEK_SET) { Ok(v) => v, Err(e) => break 'try_3 Err(e) };
Ok({
let a = &mut rt::filled::<u8>(0, 6)[..];
let b = &mut rt::filled::<u8>(0, 2)[..];
let empty = &mut rt::filled::<u8>(0, 0)[..];
let na: u64 = match nfd.read(a) { Ok(v) => v, Err(e) => break 'try_3 Err(e) };
let nb: u64 = match nfd.pread(b, 7) { Ok(v) => v, Err(e) => break 'try_3 Err(e) };
let ne: u64 = match nfd.pread(empty, 0) { Ok(v) => v, Err(e) => break 'try_3 Err(e) };
let cur_off: u64 = match nfd.lseek(0, rt::os::SEEK_CUR) { Ok(v) => v, Err(e) => break 'try_3 Err(e) };
rt::sys::stat_size(fst) == 9 && eof_off == 9 && zero_off == 0 && cur_off == 6 && na == 6 && a[0] == b'n' && a[5] == b'd' && nb == 2 && b[0] == b'o' && b[1] == b'k' && ne == 0
})
} { Ok(v) => v, Err(Errno { code }) => {
rt::os::close_quiet(nfd);
rt::DirFd::close_quiet(sub);
return Err(Errno { code });
}, };
let close_err: i32 = match 'try_4: {
match rt::os::close(nfd) { Ok(v) => v, Err(e) => break 'try_4 Err(e) };
Ok(0)
} { Ok(v) => v, Err(Errno { code }) => code, };
rt::DirFd::close(sub)?;
if close_err != 0 {
return Err(Errno { code: close_err });
}
Ok((entries.len() as u64, rt::sys::stat_size(nst), ok_io))
})
};
let t_reopen = {
let root = &root;
scope_2__.fork(move || -> Result<_, Errno> {
let fresh: DirFd = rt::DirFd::open_dir_nofollow(root)?;
let mut fresh_scope = Scoped::new(fresh, rt::DirFd::close_quiet);
let fresh = &mut *fresh_scope;
let st: CStat = fresh.fstatat("alpha.txt", rt::os::AT_SYMLINK_NOFOLLOW)?;
Ok(rt::sys::stat_size(st))
})
};
let r_list = t_list.join();
let r_sub = t_sub.join();
let r_reopen = t_reopen.join();
let (l, asz) = match r_list {
Ok(value) => value,
Err(error) => break 'scope_2__ rt::Flow::Return(Err(error.into())),
};
let (sc, nsz, ok_io) = match r_sub {
Ok(value) => value,
Err(error) => break 'scope_2__ rt::Flow::Return(Err(error.into())),
};
let rsz = match r_reopen {
Ok(value) => value,
Err(error) => break 'scope_2__ rt::Flow::Return(Err(error.into())),
};
(l, asz, sc, nsz, ok_io, rsz)
})
} }) {
rt::Flow::Value(v) => v,
rt::Flow::Return(v) => break 'defer_1 v,
};
                assert_eq!(listed, 3);
                assert_eq!(alpha_sz, 11);
                assert_eq!(sub_cnt, 1);
                assert_eq!(nested_sz, 9);
                assert!(fd_ok);
                assert_eq!(reopened_sz, 11);
                // Concurrent borrowed pread across sibling forks on a shared linear Fd.
                // Concurrent borrowed pread across sibling forks on a shared linear Fd.
                let shared_fd: Fd = match dir.open_file_at("alpha.txt") {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                };
                let end_5__ = 'defer_5: {
                    let (p0, p1) =
                        match rt::tasks::scope(
                            |scope_6__| -> rt::Flow<
                                _,
                                _,
                                std::convert::Infallible,
                                std::convert::Infallible,
                            > {
                                'scope_6__: {
                                    rt::Flow::Value({
                                        let ta = scope_6__.fork(move || -> Result<_, Errno> {
                                            {
                                                let s = &mut rt::filled::<u8>(0, 5)[..];
                                                let n: u64 = shared_fd.pread(s, 0)?;
                                                Ok(n == 5 && s[0] == b'h' && s[4] == b'o')
                                            }
                                        });
                                        let tb = scope_6__.fork(move || -> Result<_, Errno> {
                                            {
                                                let s = &mut rt::filled::<u8>(0, 5)[..];
                                                let n: u64 = shared_fd.pread(s, 6)?;
                                                Ok(n == 5 && s[0] == b'a' && s[4] == b'a')
                                            }
                                        });
                                        let ra = ta.join();
                                        let rb = tb.join();
                                        let va = match ra {
                                            Ok(value) => value,
                                            Err(error) => {
                                                break 'scope_6__ rt::Flow::Return(Err(
                                                    error.into()
                                                ));
                                            }
                                        };
                                        let vb = match rb {
                                            Ok(value) => value,
                                            Err(error) => {
                                                break 'scope_6__ rt::Flow::Return(Err(
                                                    error.into()
                                                ));
                                            }
                                        };
                                        (va, vb)
                                    })
                                }
                            },
                        ) {
                            rt::Flow::Value(v) => v,
                            rt::Flow::Return(v) => break 'defer_5 v,
                        };
                    assert!(p0 && p1);
                    // Unlink relative to DirFd inside a separate fork after listing completes.
                    // Unlink relative to DirFd inside a separate fork after listing completes.
                    match rt::tasks::scope(|scope_7__| -> rt::Flow<_, _, std::convert::Infallible, std::convert::Infallible> { 'scope_7__: {
rt::Flow::Value({
let t_rm = {
let dir = &*dir;
scope_7__.fork(move || -> Result<_, Errno> { { dir.unlink_at("scratch.txt", 0)?; Ok(()) } })
};
match rt::os::fd_tests::join_errno(t_rm) { Ok(v) => v, Err(e) => break 'scope_7__ rt::Flow::Return(Err(e.into())) }
})
} }) {
rt::Flow::Value(v) => v,
rt::Flow::Return(v) => break 'defer_5 v,
};
                    let gone: i32 = match 'try_8: {
                        let _ = match dir.fstatat("scratch.txt", rt::os::AT_SYMLINK_NOFOLLOW) {
                            Ok(v) => v,
                            Err(e) => break 'try_8 Err(e),
                        };
                        Ok(0)
                    } {
                        Ok(v) => v,
                        Err(Errno { code }) => code,
                    };
                    assert_eq!(gone, libc::ENOENT);
                    Ok(())
                };
                rt::os::close_quiet(shared_fd);
                end_5__
            };
            rt::os::fd_tests::remove_tree_quiet(&root);
            end_1__
        }
    });
}

// std/os/fd_tests.blood
#[test]
#[cfg(test)]
fn fdatsys_open_openat_stat_fstat_fstatat_lseek_read_and_pread_run_inside_scope_fork_without_libc()
{
    rt::testing::check(|| {
        let _layer_5 = rt::tasks::deterministic();

        let root: Str = rt::os::temp_dir("/tmp", "b2_fdatsys_raw")?;
        let end_1__ = 'defer_1: {
            let msg_path: Str = rt::path::join(&root, "msg.txt");
            match rt::os::fd_tests::write_bytes(&msg_path, "hello fdatsys") {
                Ok(v) => v,
                Err(e) => break 'defer_1 Err(e.into()),
            };
            let dir_raw: i32 = match rt::raw::os::fd_at_sys::open(
                &root,
                rt::os::O_RDONLY | rt::os::o_directory() | rt::os::O_CLOEXEC,
                0,
            ) {
                Ok(v) => v,
                Err(e) => break 'defer_1 Err(e.into()),
            };
            let end_2__ = 'defer_2: {
                let probe0: i32 = match rt::raw::os::fd_at_sys::open(
                    &msg_path,
                    rt::os::O_RDONLY | rt::os::O_CLOEXEC,
                    0,
                ) {
                    Ok(v) => v,
                    Err(e) => break 'defer_2 Err(e.into()),
                };
                match rt::os::close(rt::os::from_raw(probe0)) {
                    Ok(v) => v,
                    Err(e) => break 'defer_2 Err(e.into()),
                };
                let (raw_fd, outcome) = match rt::tasks::scope(|scope_3__| -> rt::Flow<_, _, std::convert::Infallible, std::convert::Infallible> { 'scope_3__: {
rt::Flow::Value({
let t = {
let msg_path = &msg_path;
scope_3__.fork(move || -> Result<_, Errno> { Ok(rt::os::fd_tests::read_via_fdatsys(dir_raw, msg_path, "msg.txt")?) })
};
match rt::os::fd_tests::join_errno(t) { Ok(v) => v, Err(e) => break 'scope_3__ rt::Flow::Return(Err(e.into())) }
})
} }) {
rt::Flow::Value(v) => v,
rt::Flow::Return(v) => break 'defer_2 v,
};
                let closed: Result<(), Errno> = rt::os::close(rt::os::from_raw(raw_fd));
                let (sz, end_pos, n_read, n_pread, bytes_ok) = match outcome {
                    Ok(v) => v,
                    Err(e) => break 'defer_2 Err(e.into()),
                };
                if let Err(e) = closed {
                    break 'defer_2 Err(e.into());
                }
                assert!(sz == 13 && end_pos == 13 && n_read == 5 && n_pread == 7 && bytes_ok);
                let dir_only: Str = rt::path::join(&root, "sub_only");
                match rt::os::mkdir_all(&dir_only) {
                    Ok(v) => v,
                    Err(e) => break 'defer_2 Err(e.into()),
                };
                let (dir_fd_raw, dir_read_outcome) = match rt::tasks::scope(|scope_4__| -> rt::Flow<_, _, std::convert::Infallible, std::convert::Infallible> { 'scope_4__: {
rt::Flow::Value({
let t = {
let dir_only = &dir_only;
scope_4__.fork(move || -> Result<_, Errno> { Ok(rt::os::fd_tests::read_via_fdatsys(dir_raw, dir_only, "sub_only")?) })
};
match rt::os::fd_tests::join_errno(t) { Ok(v) => v, Err(e) => break 'scope_4__ rt::Flow::Return(Err(e.into())) }
})
} }) {
rt::Flow::Value(v) => v,
rt::Flow::Return(v) => break 'defer_2 v,
};
                match rt::os::close(rt::os::from_raw(dir_fd_raw)) {
                    Ok(v) => v,
                    Err(e) => break 'defer_2 Err(e.into()),
                };
                assert!(matches!(dir_read_outcome, Err(_)));
                let probe1: i32 = match rt::raw::os::fd_at_sys::open(
                    &msg_path,
                    rt::os::O_RDONLY | rt::os::O_CLOEXEC,
                    0,
                ) {
                    Ok(v) => v,
                    Err(e) => break 'defer_2 Err(e.into()),
                };
                match rt::os::close(rt::os::from_raw(probe1)) {
                    Ok(v) => v,
                    Err(e) => break 'defer_2 Err(e.into()),
                };
                assert_eq!(probe1, probe0);
                Ok(())
            };
            rt::os::close_quiet(rt::os::from_raw(dir_raw));
            end_2__
        };
        rt::os::fd_tests::remove_tree_quiet(&root);
        end_1__
    });
}

// std/os/fd_tests.blood
#[test]
#[cfg(test)]
fn dirfd_and_fd_pread_inside_scope_fork_propagate_tls_errno_cleanly_for_enoent_enotdir_and_einval()
{
    rt::testing::check(|| {
        let _layer_8 = rt::tasks::deterministic();

        let root: Str = rt::os::temp_dir("/tmp", "b2_fdatsys_err")?;
        let end_1__ = 'defer_1: {
            let plain: Str = rt::path::join(&root, "plain.txt");
            match rt::os::fd_tests::write_bytes(&plain, "x") {
                Ok(v) => v,
                Err(e) => break 'defer_1 Err(e.into()),
            };
            let dir: DirFd = match rt::DirFd::open_dir(&root) {
                Ok(v) => v,
                Err(e) => break 'defer_1 Err(e.into()),
            };
            let mut dir_scope = Scoped::new(dir, rt::DirFd::close_quiet);
            let dir = &mut *dir_scope;
            let f: Fd = match dir.open_file_at("plain.txt") {
                Ok(v) => v,
                Err(e) => break 'defer_1 Err(e.into()),
            };
            let end_2__ = {
                let (e_noent, e_notdir, e_inval, e_off) = rt::tasks::scope(|scope_3__| {
                    let t1 = {
                        let dir = &*dir;
                        scope_3__.fork(move || -> Result<_, std::convert::Infallible> {
                            Ok(
                                match 'try_4: {
                                    let _ =
                                        match dir.fstatat("missing", rt::os::AT_SYMLINK_NOFOLLOW) {
                                            Ok(v) => v,
                                            Err(e) => break 'try_4 Err(e),
                                        };
                                    Ok(0)
                                } {
                                    Ok(v) => v,
                                    Err(Errno { code }) => code,
                                },
                            )
                        })
                    };
                    let t2 = {
                        let dir = &*dir;
                        scope_3__.fork(move || -> Result<_, std::convert::Infallible> {
                            Ok(
                                match 'try_5: {
                                    let bad: DirFd = match dir.open_dir_at("plain.txt") {
                                        Ok(v) => v,
                                        Err(e) => break 'try_5 Err(e),
                                    };
                                    rt::DirFd::close_quiet(bad);
                                    Ok(0)
                                } {
                                    Ok(v) => v,
                                    Err(Errno { code }) => code,
                                },
                            )
                        })
                    };
                    let t3 = {
                        let dir = &*dir;
                        scope_3__.fork(move || -> Result<_, std::convert::Infallible> {
                            Ok(
                                match 'try_6: {
                                    let _ = match dir.fstatat("bad\0name", 0) {
                                        Ok(v) => v,
                                        Err(e) => break 'try_6 Err(e),
                                    };
                                    Ok(0)
                                } {
                                    Ok(v) => v,
                                    Err(Errno { code }) => code,
                                },
                            )
                        })
                    };
                    let t4 = scope_3__.fork(move || -> Result<_, std::convert::Infallible> {
                        {
                            let b = &mut rt::filled::<u8>(0, 1)[..];
                            Ok(
                                match 'try_7: {
                                    let _ = match f.pread(b, rt::sys::MAX_FILE_LEN + 1) {
                                        Ok(v) => v,
                                        Err(e) => break 'try_7 Err(e),
                                    };
                                    Ok(0)
                                } {
                                    Ok(v) => v,
                                    Err(Errno { code }) => code,
                                },
                            )
                        }
                    });
                    (
                        rt::os::fd_tests::join_i32(t1),
                        rt::os::fd_tests::join_i32(t2),
                        rt::os::fd_tests::join_i32(t3),
                        rt::os::fd_tests::join_i32(t4),
                    )
                });
                assert_eq!(e_noent, libc::ENOENT);
                assert_eq!(e_notdir, libc::ENOTDIR);
                assert_eq!(e_inval, libc::EINVAL);
                assert_eq!(e_off, libc::EINVAL);
                Ok(())
            };
            rt::os::close_quiet(f);
            end_2__
        };
        rt::os::fd_tests::remove_tree_quiet(&root);
        end_1__
    });
}

// std/os/fd_tests.blood
#[test]
#[cfg(test)]
fn getdents64_sub_slice_obeys_slice_length_without_overrunning_tail_sentinel_bytes() {
    rt::testing::check(|| {
        let _layer_6 = rt::tasks::deterministic();

        let root: Str = rt::os::temp_dir("/tmp", "b2_getdents_subslice")?;
        let end_1__ = 'defer_1: {
            for i in 0u64..64 {
                match rt::os::fd_tests::write_bytes(
                    &rt::path::join(
                        &root,
                        &rt::text(&[&"entry_padding_for_dirent_record_", &i, &".txt"]),
                    ),
                    "x",
                ) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                };
            }
            let sentinel: u8 = 165;
            let total_cap: u64 = 8192;
            let sub_len: u64 = 2048;
            let dir: DirFd = match rt::DirFd::open_dir_nofollow(&root) {
                Ok(v) => v,
                Err(e) => break 'defer_1 Err(e.into()),
            };
            let mut dir_scope = Scoped::new(dir, rt::DirFd::close_quiet);
            let dir = &mut *dir_scope;
            let raw1: i32 = dir.raw_fd();
            let (calls, total_bytes, tail_intact) = match rt::tasks::scope(
                |scope_3__| -> rt::Flow<_, _, std::convert::Infallible, std::convert::Infallible> {
                    'scope_3__: {
                        rt::Flow::Value({
                            let t = scope_3__.fork(move || -> Result<_, Errno> {
                                Ok(rt::os::fd_tests::drain_fdatsys_subslice(
                                    raw1, total_cap, sub_len, sentinel,
                                )?)
                            });
                            match rt::os::fd_tests::join_errno(t) {
                                Ok(v) => v,
                                Err(e) => break 'scope_3__ rt::Flow::Return(Err(e.into())),
                            }
                        })
                    }
                },
            ) {
                rt::Flow::Value(v) => v,
                rt::Flow::Return(v) => break 'defer_1 v,
            };
            assert!(calls >= 2 && total_bytes > sub_len && tail_intact);
            if cfg!(target_os = "linux") {
                let dir2: DirFd = match rt::DirFd::open_dir_nofollow(&root) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                };
                let mut dir2_scope = Scoped::new(dir2, rt::DirFd::close_quiet);
                let dir2 = &mut *dir2_scope;
                let mut backing2: Vec<u8> = vec![sentinel; total_cap as usize];
                let (calls2, total2): (u64, u64) = {
                    let (mut c, mut acc): (u64, u64) = (0, 0);
                    loop {
                        let n: i64 = {
                            let sub = &mut backing2[..sub_len as usize];
                            match rt::os::getdents64(dir2.raw_fd(), sub) {
                                Ok(v) => v,
                                Err(e) => break 'defer_1 Err(e.into()),
                            }
                        };
                        assert!(n >= 0 && (n as u64) <= sub_len);
                        if n == 0 {
                            break (c, acc);
                        }
                        {
                            (c, acc) = (c + 1, acc + n as u64);
                            continue;
                        };
                    }
                };
                for i in sub_len..total_cap {
                    assert_eq!(backing2[i as usize], sentinel);
                }
                assert!(calls2 >= 2 && total2 == total_bytes);
            };
            Ok(())
        };
        rt::os::fd_tests::remove_tree_quiet(&root);
        end_1__
    });
}

// std/os/fd_tests.blood
#[test]
#[cfg(test)]
fn fd_read_and_fd_pread_clamp_buffers_larger_than_io_max_without_darwin_einval() {
    rt::testing::check(|| {
        let root: Str = rt::os::temp_dir("/tmp", "b2_fd_iomax")?;
        let end_1__ = 'defer_1: {
            let path: Str = rt::path::join(&root, "sample.bin");
            match rt::os::fd_tests::write_bytes(&path, "clamped-read-ok") {
                Ok(v) => v,
                Err(e) => break 'defer_1 Err(e.into()),
            };
            let dir: DirFd = match rt::DirFd::open_dir_nofollow(&root) {
                Ok(v) => v,
                Err(e) => break 'defer_1 Err(e.into()),
            };
            let mut dir_scope = Scoped::new(dir, rt::DirFd::close_quiet);
            let dir = &mut *dir_scope;
            let f: Fd = match dir.open_file_at("sample.bin") {
                Ok(v) => v,
                Err(e) => break 'defer_1 Err(e.into()),
            };
            let end_2__ = 'defer_2: {
                let huge_len: u64 = if cfg!(target_os = "linux") {
                    rt::os::IO_MAX + 1
                } else {
                    2_147_483_648
                };
                let mut huge: Vec<u8> = vec![0; huge_len as usize];
                let (nr, first_b0, np, cur_off): (u64, u8, u64, u64) = {
                    let s1 = &mut huge[..huge_len as usize];
                    let allocs_before_r: u64 = heap_allocs();
                    let got_r: u64 = match f.read(s1) {
                        Ok(v) => v,
                        Err(e) => break 'defer_2 Err(e.into()),
                    };
                    assert_eq!(heap_allocs(), allocs_before_r);
                    let b0: u8 = s1[0];
                    let cur: u64 = match f.lseek(0, rt::os::SEEK_CUR) {
                        Ok(v) => v,
                        Err(e) => break 'defer_2 Err(e.into()),
                    };
                    let s2 = &mut huge[..huge_len as usize];
                    let allocs_before_p: u64 = heap_allocs();
                    let got_p: u64 = match f.pread(s2, 8) {
                        Ok(v) => v,
                        Err(e) => break 'defer_2 Err(e.into()),
                    };
                    assert_eq!(heap_allocs(), allocs_before_p);
                    (got_r, b0, got_p, cur)
                };
                let after_pread: u64 = match f.lseek(0, rt::os::SEEK_CUR) {
                    Ok(v) => v,
                    Err(e) => break 'defer_2 Err(e.into()),
                };
                assert!(nr == 15 && first_b0 == b'c' && cur_off == 15 && after_pread == 15);
                assert!(np == 7 && huge[0] == b'r' && huge[6] == b'k');
                assert!(huge[7] == b'-' && huge[14] == b'k');
                let bad: Fd = rt::os::from_raw(-1);
                let bad_err: i32 = {
                    let sb = &mut huge[..huge_len as usize];
                    match 'try_3: {
                        let _ = match bad.read(sb) {
                            Ok(v) => v,
                            Err(e) => break 'try_3 Err(e),
                        };
                        Ok(0)
                    } {
                        Ok(v) => v,
                        Err(Errno { code }) => code,
                    }
                };
                let _ = rt::os::into_raw(bad);
                assert_eq!(bad_err, libc::EBADF);
                Ok(())
            };
            rt::os::close_quiet(f);
            end_2__
        };
        rt::os::fd_tests::remove_tree_quiet(&root);
        end_1__
    });
}

// std/os/fd_tests.blood
#[test]
#[cfg(test)]
fn raise_stack_limit_reports_a_soft_stack_limit_and_never_lowers_it() {
    rt::testing::check(|| {
        let before: u64 = rt::os::raise_stack_limit(0);
        if before == 0 {
            return Ok(());
        } // no stack rlimit on this platform (Windows)
        assert_eq!(rt::os::raise_stack_limit(0), before);
        assert_eq!(rt::os::raise_stack_limit(1), before);
        // Asking for what is already the limit is a no-op on every platform.
        // Asking for what is already the limit is a no-op on every platform.
        assert_eq!(rt::os::raise_stack_limit(before), before);
        Ok(())
    });
}

// std/os/fd_tests.blood
#[test]
#[cfg(test)]
fn direct_libc_in_and_bytes_work_on_utf_8_across_linux_and_darwin_plus_linux_statx_and_non_utf_8() {
    rt::testing::check(|| {
        {
            let _layer_6 = rt::tasks::deterministic();

            assert_eq!(std::mem::size_of::<StatxBuf>() as u64, 256);
            assert_eq!(
                rt::os::STATX_LITE,
                (rt::os::STATX_TYPE
                    | rt::os::STATX_NLINK
                    | rt::os::STATX_INO
                    | rt::os::STATX_SIZE
                    | rt::os::STATX_BLOCKS)
            );
            assert_eq!(rt::os::linux_makedev(253, 1), 0xFD01);
            assert!(rt::os::nofile_soft_limit() >= 16);
            assert!(rt::os::is_linux_kernfs_magic(0x9FA0));
            assert!(rt::os::is_linux_kernfs_magic(0x6265_6572));
            assert!(!rt::os::is_linux_kernfs_magic(0xEF53));
            assert!(!rt::os::is_linux_kernfs_magic(0x0102_1994));
            let root: Str = rt::os::temp_dir("/tmp", "b2_fd_utf8_both")?;
            let end_1__ = 'defer_1: {
                let dir: DirFd = match rt::DirFd::open_dir_nofollow(&root) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                };
                let mut dir_scope = Scoped::new(dir, rt::DirFd::close_quiet);
                let dir = &mut *dir_scope;
                assert!(!dir.is_linux_kernfs());
                // Cross-platform UTF-8 (multi-byte UTF-8 names) exercising direct libc openat/mkdirat/fstatat/linkat/unlinkat on BOTH Linux and Darwin!
                // Cross-platform UTF-8 (multi-byte UTF-8 names) exercising direct libc openat/mkdirat/fstatat/linkat/unlinkat on BOTH Linux and Darwin!
                let utf8_dir: Str = Str::lit("dir_αβ_🚀");
                let utf8_file: Str = Str::lit("file_λ.bin");
                let utf8_link: Str = Str::lit("link_λ.bin");
                match dir.mkdir_at_bytes(utf8_dir.as_bytes(), 493) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                };
                let mut ubuf: Bytes = Bytes::with_capacity(64);
                rt::push_byte(&mut ubuf, b'X');
                let ud_off: u64 = ubuf.len() as u64;
                rt::push_bytes(&mut ubuf, utf8_dir.as_bytes());
                rt::push_byte(&mut ubuf, 0);
                let uf_off: u64 = ubuf.len() as u64;
                rt::push_bytes(&mut ubuf, utf8_file.as_bytes());
                rt::push_byte(&mut ubuf, 0);
                {
                    let sub_u: DirFd =
                        match dir.open_dir_at_nofollow_in(&ubuf, ud_off, utf8_dir.len() as u64) {
                            Ok(v) => v,
                            Err(e) => break 'defer_1 Err(e.into()),
                        };
                    let mut sub_u_scope = Scoped::new(sub_u, rt::DirFd::close_quiet);
                    let sub_u = &mut *sub_u_scope;
                    {
                        let fu: Fd = match sub_u.open_at_bytes(
                            utf8_file.as_bytes(),
                            rt::os::O_WRONLY | rt::os::O_CREAT | rt::os::O_TRUNC,
                            420,
                        ) {
                            Ok(v) => v,
                            Err(e) => break 'defer_1 Err(e.into()),
                        };
                        let _fu_guard = Scoped::new(fu, rt::os::close_quiet);
                        match rt::os::write_all(fu, b"darwin+linux") {
                            Ok(v) => v,
                            Err(e) => break 'defer_1 Err(e.into()),
                        };
                    }
                    {
                        let fu_ro: Fd =
                            match sub_u.open_file_at_in(&ubuf, uf_off, utf8_file.len() as u64) {
                                Ok(v) => v,
                                Err(e) => break 'defer_1 Err(e.into()),
                            };
                        let end_2__: rt::Flow<
                            _,
                            _,
                            std::convert::Infallible,
                            std::convert::Infallible,
                        > = 'defer_2: {
                            rt::Flow::Value({
                                let fst_u: CStat = match fu_ro.fstat() {
                                    Ok(v) => v,
                                    Err(e) => break 'defer_2 rt::Flow::Return(Err(e.into())),
                                };
                                assert_eq!(rt::sys::stat_size(fst_u), 12);
                            })
                        };
                        rt::os::close_quiet(fu_ro);
                        match end_2__ {
                            rt::Flow::Value(()) => {}
                            rt::Flow::Return(v) => break 'defer_1 v,
                        }
                    }
                    match sub_u.link_at_bytes(utf8_file.as_bytes(), sub_u, utf8_link.as_bytes(), 0)
                    {
                        Ok(v) => v,
                        Err(e) => break 'defer_1 Err(e.into()),
                    };
                    let mut st_u: CStat = rt::sys::zero_stat();
                    match sub_u.fstatat_in(
                        &ubuf,
                        uf_off,
                        utf8_file.len() as u64,
                        &mut st_u,
                        rt::os::AT_SYMLINK_NOFOLLOW,
                    ) {
                        Ok(v) => v,
                        Err(e) => break 'defer_1 Err(e.into()),
                    };
                    assert_eq!(rt::sys::stat_size(st_u), 12);
                    assert_eq!(rt::sys::stat_nlink(st_u), 2);
                    // Verify >= 256-byte relative path via heap_cpath_buf on both Linux and Darwin.
                    // Verify >= 256-byte relative path via heap_cpath_buf on both Linux and Darwin.
                    let mut long_rel_u: Bytes = Bytes::with_capacity(300);
                    for _k in 0..140u64 {
                        rt::push_bytes(&mut long_rel_u, "./".as_bytes());
                    }
                    rt::push_bytes(&mut long_rel_u, utf8_file.as_bytes());
                    let long_st_u: CStat =
                        match sub_u.fstatat_bytes(&long_rel_u, rt::os::AT_SYMLINK_NOFOLLOW) {
                            Ok(v) => v,
                            Err(e) => break 'defer_1 Err(e.into()),
                        };
                    assert_eq!(rt::sys::stat_size(long_st_u), 12);
                    // Missing trailing NUL and embedded NUL must fail EINVAL on both Linux and Darwin.
                    // Missing trailing NUL and embedded NUL must fail EINVAL on both Linux and Darwin.
                    let mut bad_nul: Bytes = Bytes::new();
                    rt::push_bytes(&mut bad_nul, "abc".as_bytes());
                    let e_nonul: i32 = match 'try_4: {
                        match sub_u.fstatat_in(&bad_nul, 0, 2, &mut st_u, 0) {
                            Ok(v) => v,
                            Err(e) => break 'try_4 Err(e),
                        };
                        Ok(0)
                    } {
                        Ok(v) => v,
                        Err(Errno { code }) => code,
                    };
                    assert_eq!(e_nonul, libc::EINVAL);
                    let mut emb_nul: Bytes = Bytes::new();
                    rt::push_byte(&mut emb_nul, b'a');
                    rt::push_byte(&mut emb_nul, 0);
                    rt::push_byte(&mut emb_nul, b'b');
                    rt::push_byte(&mut emb_nul, 0);
                    let e_emb: i32 = match 'try_5: {
                        match sub_u.fstatat_in(&emb_nul, 0, 3, &mut st_u, 0) {
                            Ok(v) => v,
                            Err(e) => break 'try_5 Err(e),
                        };
                        Ok(0)
                    } {
                        Ok(v) => v,
                        Err(Errno { code }) => code,
                    };
                    assert_eq!(e_emb, libc::EINVAL);
                    match sub_u.unlink_at_in(&ubuf, uf_off, utf8_file.len() as u64, 0) {
                        Ok(v) => v,
                        Err(e) => break 'defer_1 Err(e.into()),
                    };
                    match sub_u.unlink_at_bytes(utf8_link.as_bytes(), 0) {
                        Ok(v) => v,
                        Err(e) => break 'defer_1 Err(e.into()),
                    };
                }
                match dir.unlink_at_in(&ubuf, ud_off, utf8_dir.len() as u64, rt::os::AT_REMOVEDIR) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                };
                if cfg!(target_os = "linux") {
                    assert!(
                        (match dir.linux_fs_magic() {
                            Ok(v) => v,
                            Err(e) => break 'defer_1 Err(e.into()),
                        }) != 0
                    );
                    let pdir: DirFd = match rt::DirFd::open_dir("/proc") {
                        Ok(v) => v,
                        Err(e) => break 'defer_1 Err(e.into()),
                    };
                    let is_k: bool = pdir.is_linux_kernfs();
                    rt::DirFd::close_quiet(pdir);
                    assert!(is_k);
                    let bad_dir: [u8; 5] = [100, 0xFF, 0xFE, 0x80, 97];
                    let bad_file: [u8; 6] = [102, 0xFF, 0x80, 46, 98, 105];
                    let link_file: [u8; 7] = [108, 0xFE, 0x80, 46, 98, 105, 110];
                    match dir.mkdir_at_bytes(&bad_dir, 493) {
                        Ok(v) => v,
                        Err(e) => break 'defer_1 Err(e.into()),
                    };
                    let mut cbuf: Bytes = Bytes::with_capacity(64);
                    rt::push_byte(&mut cbuf, b'M');
                    let d_off: u64 = cbuf.len() as u64;
                    rt::push_bytes(&mut cbuf, &bad_dir);
                    rt::push_byte(&mut cbuf, 0);
                    let f_off: u64 = cbuf.len() as u64;
                    rt::push_bytes(&mut cbuf, &bad_file);
                    rt::push_byte(&mut cbuf, 0);
                    {
                        let sub: DirFd = match dir.open_dir_at_nofollow_in(&cbuf, d_off, 5) {
                            Ok(v) => v,
                            Err(e) => break 'defer_1 Err(e.into()),
                        };
                        let mut sub_scope = Scoped::new(sub, rt::DirFd::close_quiet);
                        let sub = &mut *sub_scope;
                        {
                            let f: Fd = match sub.open_at_bytes(
                                &bad_file,
                                rt::os::O_WRONLY | rt::os::O_CREAT | rt::os::O_TRUNC,
                                420,
                            ) {
                                Ok(v) => v,
                                Err(e) => break 'defer_1 Err(e.into()),
                            };
                            let _f_guard = Scoped::new(f, rt::os::close_quiet);
                            let payload: [u8; 7] = [1, 2, 3, 4, 5, 6, 7];
                            match rt::os::write_all(f, &payload) {
                                Ok(v) => v,
                                Err(e) => break 'defer_1 Err(e.into()),
                            };
                        }
                        match sub.link_at_bytes(&bad_file, sub, &link_file, 0) {
                            Ok(v) => v,
                            Err(e) => break 'defer_1 Err(e.into()),
                        };
                        let mut stx: StatxBuf = rt::os::zero_statx();
                        match sub.statx_in(
                            &cbuf,
                            f_off,
                            6,
                            rt::os::AT_SYMLINK_NOFOLLOW | rt::os::AT_STATX_DONT_SYNC,
                            rt::os::STATX_LITE_MTIME,
                            &mut stx,
                        ) {
                            Ok(v) => v,
                            Err(e) => break 'defer_1 Err(e.into()),
                        };
                        let mut st: CStat = rt::sys::zero_stat();
                        match sub.fstatat_in(&cbuf, f_off, 6, &mut st, rt::os::AT_SYMLINK_NOFOLLOW)
                        {
                            Ok(v) => v,
                            Err(e) => break 'defer_1 Err(e.into()),
                        };
                        assert!(stx.size == 7 && rt::sys::stat_size(st) == 7);
                        assert_eq!(stx.nlink, 2);
                        assert_eq!(stx.ino, rt::sys::stat_ino(st));
                        assert_eq!(stx.dev(), rt::sys::stat_dev(st));
                        let mut dir_stx: StatxBuf = rt::os::zero_statx();
                        match sub.statx_self(rt::os::STATX_LITE, &mut dir_stx) {
                            Ok(v) => v,
                            Err(e) => break 'defer_1 Err(e.into()),
                        };
                        assert_eq!((dir_stx.mode & 0xF000), 0x4000);
                        match sub.unlink_at_in(&cbuf, f_off, 6, 0) {
                            Ok(v) => v,
                            Err(e) => break 'defer_1 Err(e.into()),
                        };
                        match sub.unlink_at_bytes(&link_file, 0) {
                            Ok(v) => v,
                            Err(e) => break 'defer_1 Err(e.into()),
                        };
                    }
                    match dir.unlink_at_in(&cbuf, d_off, 5, rt::os::AT_REMOVEDIR) {
                        Ok(v) => v,
                        Err(e) => break 'defer_1 Err(e.into()),
                    };
                };
                Ok(())
            };
            rt::os::fd_tests::remove_tree_quiet(&root);
            end_1__
        }
    });
}

// std/os/fd_tests.blood
#[test]
#[cfg(test)]
fn dircursor_chunk_has_name_dirpinpool_refcounting_open_path_bytes_path_max_and_remove_tree_at_bytes()
 {
    rt::testing::check(|| {
        let root: Str = rt::os::temp_dir("/tmp", "b2_fd_cursor_pin")?;
        let end_1__ = 'defer_1: {
            match rt::os::mkdir_all(&rt::path::join(&root, "sub_a")) {
                Ok(v) => v,
                Err(e) => break 'defer_1 Err(e.into()),
            };
            match rt::os::mkdir_all(&rt::path::join(&root, "sub_b/nested")) {
                Ok(v) => v,
                Err(e) => break 'defer_1 Err(e.into()),
            };
            match rt::os::fd_tests::write_bytes(
                &rt::path::join(&root, "CACHEDIR.TAG"),
                "Signature: 8a477f597d28d172789f06886806bc55\n",
            ) {
                Ok(v) => v,
                Err(e) => break 'defer_1 Err(e.into()),
            };
            match rt::os::fd_tests::write_bytes(&rt::path::join(&root, "sub_a/one.txt"), "hello") {
                Ok(v) => v,
                Err(e) => break 'defer_1 Err(e.into()),
            };
            match rt::os::fd_tests::write_bytes(
                &rt::path::join(&root, "sub_b/nested/two.txt"),
                "world!",
            ) {
                Ok(v) => v,
                Err(e) => break 'defer_1 Err(e.into()),
            };
            // 1. DirCursor read_chunk + chunk_has_name + next_in_chunk.
            // 1. DirCursor read_chunk + chunk_has_name + next_in_chunk.
            {
                let rdir1: DirFd = match rt::DirFd::open_dir_nofollow(&root) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                };
                let mut rdir1_scope = Scoped::new(rdir1, rt::DirFd::close_quiet);
                let rdir1 = &mut *rdir1_scope;
                let mut cur: DirCursor = rt::DirCursor::new();
                let mut dbuf: Bytes = Bytes::new();
                assert!(
                    (match cur.read_chunk(rdir1, &mut dbuf, 8192) {
                        Ok(v) => v,
                        Err(e) => break 'defer_1 Err(e.into()),
                    })
                );
                assert!(cur.chunk_bytes() > 0);
                assert!(cur.chunk_has_name(&dbuf, "CACHEDIR.TAG"));
                assert!(cur.chunk_has_name(&dbuf, "sub_a"));
                assert!(!cur.chunk_has_name(&dbuf, "CACHEDIR.TA"));
                assert!(!cur.chunk_has_name(&dbuf, "CACHEDIR.TAGX"));
                let mut count: u64 = 0;
                while let Some(d) = match cur.next_in_chunk(&dbuf) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                } {
                    assert_eq!(dbuf[(d.name_off + d.name_len) as usize], 0);
                    count += 1;
                }
                assert_eq!(count, 3);
            }
            // 2. DirPinPool pinning, open_dir_at_nofollow_in, fstatat_in, ABA gen safety, and budget=0 close.
            // 2. DirPinPool pinning, open_dir_at_nofollow_in, fstatat_in, ABA gen safety, and budget=0 close.
            {
                let pool0: DirPinPool = rt::DirPinPool::new(0);
                let mut pool0_scope = Scoped::new(pool0, rt::DirPinPool::close);
                let pool0 = &mut *pool0_scope;
                let dup_r: DirFd = match rt::DirFd::open_dir_nofollow(&root) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                };
                assert!(matches!(pool0.pin_or_close(dup_r, 1), None));
                assert_eq!(pool0.pinned_count(), 0);
            }
            {
                let rdir_pin: DirFd = match rt::DirFd::open_dir_nofollow(&root) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                };
                let pool: DirPinPool = rt::DirPinPool::new(2);
                let mut pool_scope = Scoped::new(pool, rt::DirPinPool::close);
                let pool = &mut *pool_scope;
                let pin_opt: Option<DirPin> = pool.pin_or_close(rdir_pin, 2);
                let Some(pin) = pin_opt else {
                    break 'defer_1 Err(Errno { code: libc::EBADF }.into());
                };
                assert_eq!(pool.pinned_count(), 1);
                let mut cnames: Bytes = Bytes::new();
                rt::push_bytes(&mut cnames, "sub_a".as_bytes());
                rt::push_byte(&mut cnames, 0);
                let tag_off: u64 = cnames.len() as u64;
                rt::push_bytes(&mut cnames, "CACHEDIR.TAG".as_bytes());
                rt::push_byte(&mut cnames, 0);
                let sub_a_fd: DirFd = match pool.open_dir_at_nofollow_in(pin, &cnames, 0, 5) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                };
                match rt::DirFd::close(sub_a_fd) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                };
                let mut tag_st: CStat = rt::sys::zero_stat();
                match pool.fstatat_in(
                    pin,
                    &cnames,
                    tag_off,
                    12,
                    &mut tag_st,
                    rt::os::AT_SYMLINK_NOFOLLOW,
                ) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                };
                assert_eq!(rt::sys::stat_size(tag_st), 44);
                pool.release(pin);
                assert_eq!(pool.pinned_count(), 1);
                pool.release(pin);
                assert_eq!(pool.pinned_count(), 0);
                // Stale pin after refcount hit 0 must fail EBADF.
                // Stale pin after refcount hit 0 must fail EBADF.
                let stale_err: i32 = match 'try_3: {
                    let bad_fd: DirFd = match pool.open_dir_at_nofollow_in(pin, &cnames, 0, 5) {
                        Ok(v) => v,
                        Err(e) => break 'try_3 Err(e),
                    };
                    rt::DirFd::close_quiet(bad_fd);
                    Ok(0)
                } {
                    Ok(v) => v,
                    Err(Errno { code }) => code,
                };
                assert_eq!(stale_err, libc::EBADF);
            }
            // 3. DirFd.open_path_bytes (> PATH_MAX 5500+ byte path) & DirFd.remove_tree_at_bytes.
            // 3. DirFd.open_path_bytes (> PATH_MAX 5500+ byte path) & DirFd.remove_tree_at_bytes.
            let seg: Str = Str::lit("segment_twenty_two_chr");
            {
                let deep_start: DirFd = {
                    let top: DirFd = match rt::DirFd::open_dir_nofollow(&root) {
                        Ok(v) => v,
                        Err(e) => break 'defer_1 Err(e.into()),
                    };
                    let mut top_scope = Scoped::new(top, rt::DirFd::close_quiet);
                    let top = &mut *top_scope;
                    match top.mkdir_at_bytes(b"deep_root", 493) {
                        Ok(v) => v,
                        Err(e) => break 'defer_1 Err(e.into()),
                    };
                    match top.open_dir_at_nofollow_bytes(b"deep_root") {
                        Ok(v) => v,
                        Err(e) => break 'defer_1 Err(e.into()),
                    }
                };
                let leaf_d: DirFd = {
                    let (mut c, mut d): (DirFd, u64) = (deep_start, 0);
                    loop {
                        if d == 250 {
                            break c;
                        }
                        let nxt: DirFd = match 'try_5: {
                            match c.mkdir_at_bytes(seg.as_bytes(), 493) {
                                Ok(v) => v,
                                Err(e) => break 'try_5 Err(e),
                            };
                            Ok(match c.open_dir_at_nofollow_bytes(seg.as_bytes()) {
                                Ok(v) => v,
                                Err(e) => break 'try_5 Err(e),
                            })
                        } {
                            Ok(v) => v,
                            Err(Errno { code }) => {
                                rt::DirFd::close_quiet(c);
                                break 'defer_1 Err(Errno { code }.into());
                            }
                        };
                        rt::DirFd::close_quiet(c);
                        {
                            (c, d) = (nxt, d + 1);
                            continue;
                        };
                    }
                };
                let mut leaf_d_scope = Scoped::new(leaf_d, rt::DirFd::close_quiet);
                let leaf_d = &mut *leaf_d_scope;
                let lf: Fd = match leaf_d.open_at_bytes(
                    b"leaf.bin",
                    rt::os::O_WRONLY | rt::os::O_CREAT | rt::os::O_TRUNC,
                    420,
                ) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                };
                let _lf_guard = Scoped::new(lf, rt::os::close_quiet);
                match rt::os::write_all(lf, b"deep-ok") {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                };
            }
            let mut long_path: Bytes = Bytes::with_capacity(6000);
            rt::push_bytes(&mut long_path, root.as_bytes());
            rt::push_bytes(&mut long_path, "/deep_root".as_bytes());
            for _d in 0..250u64 {
                rt::push_byte(&mut long_path, b'/');
                rt::push_bytes(&mut long_path, seg.as_bytes());
            }
            assert!(long_path.len() > 5500);
            {
                let opened_deep: DirFd = match rt::DirFd::open_path_bytes(&long_path, false) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                };
                let mut opened_deep_scope = Scoped::new(opened_deep, rt::DirFd::close_quiet);
                let opened_deep = &mut *opened_deep_scope;
                let deep_st: CStat =
                    match opened_deep.fstatat("leaf.bin", rt::os::AT_SYMLINK_NOFOLLOW) {
                        Ok(v) => v,
                        Err(e) => break 'defer_1 Err(e.into()),
                    };
                assert_eq!(rt::sys::stat_size(deep_st), 7);
            }
            let rdir2: DirFd = match rt::DirFd::open_dir_nofollow(&root) {
                Ok(v) => v,
                Err(e) => break 'defer_1 Err(e.into()),
            };
            let mut rdir2_scope = Scoped::new(rdir2, rt::DirFd::close_quiet);
            let rdir2 = &mut *rdir2_scope;
            let dot_err: i32 = match 'try_7: {
                match rdir2.remove_tree_at_bytes(b"..") {
                    Ok(v) => v,
                    Err(e) => break 'try_7 Err(e),
                };
                Ok(0)
            } {
                Ok(v) => v,
                Err(Errno { code }) => code,
            };
            assert_eq!(dot_err, libc::EINVAL);
            let slash_err: i32 = match 'try_8: {
                match rdir2.remove_tree_at_bytes(b"sub_b/nested") {
                    Ok(v) => v,
                    Err(e) => break 'try_8 Err(e),
                };
                Ok(0)
            } {
                Ok(v) => v,
                Err(Errno { code }) => code,
            };
            assert_eq!(slash_err, libc::EINVAL);
            match rdir2.remove_tree_at_bytes(b"sub_b") {
                Ok(v) => v,
                Err(e) => break 'defer_1 Err(e.into()),
            };
            match rdir2.remove_tree_at_bytes(b"deep_root") {
                Ok(v) => v,
                Err(e) => break 'defer_1 Err(e.into()),
            };
            let gone_b: i32 = match 'try_9: {
                let _ = match rdir2.fstatat("sub_b", rt::os::AT_SYMLINK_NOFOLLOW) {
                    Ok(v) => v,
                    Err(e) => break 'try_9 Err(e),
                };
                Ok(0)
            } {
                Ok(v) => v,
                Err(Errno { code }) => code,
            };
            let gone_d: i32 = match 'try_10: {
                let _ = match rdir2.fstatat("deep_root", rt::os::AT_SYMLINK_NOFOLLOW) {
                    Ok(v) => v,
                    Err(e) => break 'try_10 Err(e),
                };
                Ok(0)
            } {
                Ok(v) => v,
                Err(Errno { code }) => code,
            };
            assert!(gone_b == libc::ENOENT && gone_d == libc::ENOENT);
            Ok(())
        };
        rt::os::fd_tests::remove_tree_quiet(&root);
        end_1__
    });
}

// std/os/fd_tests.blood
#[test]
#[cfg(test)]
fn dircursor_chunk_has_name_rejects_target_with_embedded_nul_against_zero_padded_record() {
    rt::testing::check(|| {
        let dl: DirentLayout = rt::sys::dirent_layout();
        let mut bs: Vec<u8> = vec![0; 64];
        bs[dl.rec_at as usize] = 32;
        bs[dl.name_at as usize] = b'a';
        if let Some(len_at) = dl.namlen_at {
            bs[len_at as usize] = 1;
        }
        let buf: Bytes = bs;
        let rec: DirCursor = rt::DirCursor::over(32, 0);
        assert!(rec.chunk_has_name(&buf, "a"));
        assert!(!rec.chunk_has_name(&buf, "a\0"));
        assert!(!rec.chunk_has_name(&buf, "a\0\0"));
        assert!(!rec.chunk_has_name(&buf, "\0"));
        Ok(())
    });
}

// std/os/fd_tests.blood
#[test]
#[cfg(test)]
fn dirpinpool_saturated_refs_double_release_aba_reuse_and_error_path_lease_cleanup() {
    rt::testing::check(|| {
        {
            let root: Str = rt::os::temp_dir("/tmp", "b2_pin_lease")?;
            let end_1__ = 'defer_1: {
                let dir_a: Str = rt::path::join(&root, "dir_a");
                let dir_b: Str = rt::path::join(&root, "dir_b");
                match rt::os::mkdir_all(&rt::path::join(&dir_a, "sub_a")) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                };
                match rt::os::mkdir_all(&rt::path::join(&dir_b, "sub_b")) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                };
                match rt::os::fd_tests::write_bytes(
                    &rt::path::join(&dir_a, "only_a.txt"),
                    "alpha-111",
                ) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                };
                match rt::os::fd_tests::write_bytes(
                    &rt::path::join(&dir_b, "only_b.txt"),
                    "beta-22222222",
                ) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                };
                let mut names: Bytes = Bytes::new();
                let sub_a_off: u64 = rt::os::fd_tests::push_cstr(&mut names, "sub_a");
                let sub_b_off: u64 = rt::os::fd_tests::push_cstr(&mut names, "sub_b");
                let only_a_off: u64 = rt::os::fd_tests::push_cstr(&mut names, "only_a.txt");
                let only_b_off: u64 = rt::os::fd_tests::push_cstr(&mut names, "only_b.txt");
                let nonul_off: u64 = names.len() as u64;
                rt::push_bytes(&mut names, "sub_aX".as_bytes());
                // 1. Saturated external refs (u32.MAX) must not overflow when acquiring an in-flight lease.
                // 1. Saturated external refs (u32.MAX) must not overflow when acquiring an in-flight lease.
                {
                    let max_pool: DirPinPool = rt::DirPinPool::new(1);
                    let mut max_pool_scope = Scoped::new(max_pool, rt::DirPinPool::close);
                    let max_pool = &mut *max_pool_scope;
                    let fd_a: DirFd = match rt::DirFd::open_dir_nofollow(&dir_a) {
                        Ok(v) => v,
                        Err(e) => break 'defer_1 Err(e.into()),
                    };
                    let Some(mpin) = max_pool.pin_or_close(fd_a, 0xFFFF_FFFF) else {
                        break 'defer_1 Err(Errno { code: libc::EBADF }.into());
                    };
                    let sa: DirFd =
                        match max_pool.open_dir_at_nofollow_in(mpin, &names, sub_a_off, 5) {
                            Ok(v) => v,
                            Err(e) => break 'defer_1 Err(e.into()),
                        };
                    rt::DirFd::close_quiet(sa);
                    let mut st: CStat = rt::sys::zero_stat();
                    match max_pool.fstatat_in(
                        mpin,
                        &names,
                        only_a_off,
                        10,
                        &mut st,
                        rt::os::AT_SYMLINK_NOFOLLOW,
                    ) {
                        Ok(v) => v,
                        Err(e) => break 'defer_1 Err(e.into()),
                    };
                    assert_eq!(rt::sys::stat_size(st), 9);
                    if cfg!(target_os = "linux") {
                        let mut stx: StatxBuf = rt::os::zero_statx();
                        match max_pool.statx_in(
                            mpin,
                            &names,
                            only_a_off,
                            10,
                            rt::os::AT_SYMLINK_NOFOLLOW | rt::os::AT_STATX_DONT_SYNC,
                            rt::os::STATX_LITE_MTIME,
                            &mut stx,
                        ) {
                            Ok(v) => v,
                            Err(e) => break 'defer_1 Err(e.into()),
                        };
                        assert_eq!(stx.size, 9);
                    }
                }
                // 2. Ok and Err paths (ENOENT, ENOTDIR, EINVAL) across all three *_in methods must drop
                //    their in-flight lease so release() closes the descriptor and frees the budget slot.
                // 2. Ok and Err paths (ENOENT, ENOTDIR, EINVAL) across all three *_in methods must drop
                //    their in-flight lease so release() closes the descriptor and frees the budget slot.
                let pool: DirPinPool = rt::DirPinPool::new(1);
                let mut pool_scope = Scoped::new(pool, rt::DirPinPool::close);
                let pool = &mut *pool_scope;
                let fd_a: DirFd = match rt::DirFd::open_dir_nofollow(&dir_a) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                };
                let raw_a: i32 = fd_a.raw_fd();
                let Some(pin1) = pool.pin_or_close(fd_a, 2) else {
                    break 'defer_1 Err(Errno { code: libc::EBADF }.into());
                };
                assert_eq!(pool.pinned_count(), 1);
                let miss_open: i32 = match 'try_2: {
                    let d: DirFd = match pool.open_dir_at_nofollow_in(pin1, &names, sub_b_off, 5) {
                        Ok(v) => v,
                        Err(e) => break 'try_2 Err(e),
                    };
                    rt::DirFd::close_quiet(d);
                    Ok(0)
                } {
                    Ok(v) => v,
                    Err(Errno { code }) => code,
                };
                assert_eq!(miss_open, libc::ENOENT);
                let notdir_open: i32 = match 'try_3: {
                    let d: DirFd = match pool.open_dir_at_nofollow_in(pin1, &names, only_a_off, 10)
                    {
                        Ok(v) => v,
                        Err(e) => break 'try_3 Err(e),
                    };
                    rt::DirFd::close_quiet(d);
                    Ok(0)
                } {
                    Ok(v) => v,
                    Err(Errno { code }) => code,
                };
                assert_eq!(notdir_open, libc::ENOTDIR);
                let bad_nul: i32 = match 'try_4: {
                    let d: DirFd = match pool.open_dir_at_nofollow_in(pin1, &names, nonul_off, 5) {
                        Ok(v) => v,
                        Err(e) => break 'try_4 Err(e),
                    };
                    rt::DirFd::close_quiet(d);
                    Ok(0)
                } {
                    Ok(v) => v,
                    Err(Errno { code }) => code,
                };
                assert_eq!(bad_nul, libc::EINVAL);
                let mut st: CStat = rt::sys::zero_stat();
                let miss_stat: i32 = match 'try_5: {
                    match pool.fstatat_in(
                        pin1,
                        &names,
                        only_b_off,
                        10,
                        &mut st,
                        rt::os::AT_SYMLINK_NOFOLLOW,
                    ) {
                        Ok(v) => v,
                        Err(e) => break 'try_5 Err(e),
                    };
                    Ok(0)
                } {
                    Ok(v) => v,
                    Err(Errno { code }) => code,
                };
                assert_eq!(miss_stat, libc::ENOENT);
                match pool.fstatat_in(
                    pin1,
                    &names,
                    only_a_off,
                    10,
                    &mut st,
                    rt::os::AT_SYMLINK_NOFOLLOW,
                ) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                };
                assert_eq!(rt::sys::stat_size(st), 9);
                if cfg!(target_os = "linux") {
                    let mut stx: StatxBuf = rt::os::zero_statx();
                    let miss_x: i32 = match 'try_6: {
                        match pool.statx_in(
                            pin1,
                            &names,
                            only_b_off,
                            10,
                            rt::os::AT_SYMLINK_NOFOLLOW | rt::os::AT_STATX_DONT_SYNC,
                            rt::os::STATX_LITE_MTIME,
                            &mut stx,
                        ) {
                            Ok(v) => v,
                            Err(e) => break 'try_6 Err(e),
                        };
                        Ok(0)
                    } {
                        Ok(v) => v,
                        Err(Errno { code }) => code,
                    };
                    assert_eq!(miss_x, libc::ENOENT);
                    match pool.statx_in(
                        pin1,
                        &names,
                        only_a_off,
                        10,
                        rt::os::AT_SYMLINK_NOFOLLOW | rt::os::AT_STATX_DONT_SYNC,
                        rt::os::STATX_LITE_MTIME,
                        &mut stx,
                    ) {
                        Ok(v) => v,
                        Err(e) => break 'defer_1 Err(e.into()),
                    };
                    assert_eq!(stx.size, 9);
                }
                // First release keeps pin1 alive; second closes raw_a; extra redundant release is a no-op.
                // First release keeps pin1 alive; second closes raw_a; extra redundant release is a no-op.
                pool.release(pin1);
                assert_eq!(pool.pinned_count(), 1);
                pool.release(pin1);
                pool.release(pin1);
                assert_eq!(pool.pinned_count(), 0);
                {
                    let closed_err: i32 = {
                        let ca: CStr = match rt::CStr::from_str("only_a.txt") {
                            Ok(v) => v,
                            Err(Malformed { .. }) => {
                                break 'defer_1 Err(Errno { code: libc::EINVAL }.into());
                            }
                        };
                        match 'try_7: {
                            let mut st_z: CStat = rt::sys::zero_stat();
                            match rt::raw::os::fd_at_sys::fstatat(
                                raw_a,
                                ca,
                                &mut st_z,
                                rt::os::AT_SYMLINK_NOFOLLOW,
                            ) {
                                Ok(v) => v,
                                Err(e) => break 'try_7 Err(e),
                            };
                            Ok(0)
                        } {
                            Ok(v) => v,
                            Err(Errno { code }) => code,
                        }
                    };
                    assert_eq!(closed_err, libc::EBADF);
                }
                // 3. Reusing slot 0 for dir_b must reject stale pin1 with EBADF on every *_in op.
                // 3. Reusing slot 0 for dir_b must reject stale pin1 with EBADF on every *_in op.
                let fd_b: DirFd = match rt::DirFd::open_dir_nofollow(&dir_b) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                };
                let Some(pin2) = pool.pin_or_close(fd_b, 1) else {
                    break 'defer_1 Err(Errno { code: libc::EBADF }.into());
                };
                let aba_open: i32 = match 'try_8: {
                    let d: DirFd = match pool.open_dir_at_nofollow_in(pin1, &names, sub_b_off, 5) {
                        Ok(v) => v,
                        Err(e) => break 'try_8 Err(e),
                    };
                    rt::DirFd::close_quiet(d);
                    Ok(0)
                } {
                    Ok(v) => v,
                    Err(Errno { code }) => code,
                };
                let aba_stat: i32 = match 'try_9: {
                    match pool.fstatat_in(
                        pin1,
                        &names,
                        only_b_off,
                        10,
                        &mut st,
                        rt::os::AT_SYMLINK_NOFOLLOW,
                    ) {
                        Ok(v) => v,
                        Err(e) => break 'try_9 Err(e),
                    };
                    Ok(0)
                } {
                    Ok(v) => v,
                    Err(Errno { code }) => code,
                };
                assert!(aba_open == libc::EBADF && aba_stat == libc::EBADF);
                if cfg!(target_os = "linux") {
                    let mut stx: StatxBuf = rt::os::zero_statx();
                    let aba_x: i32 = match 'try_10: {
                        match pool.statx_in(
                            pin1,
                            &names,
                            only_b_off,
                            10,
                            rt::os::AT_SYMLINK_NOFOLLOW | rt::os::AT_STATX_DONT_SYNC,
                            rt::os::STATX_LITE_MTIME,
                            &mut stx,
                        ) {
                            Ok(v) => v,
                            Err(e) => break 'try_10 Err(e),
                        };
                        Ok(0)
                    } {
                        Ok(v) => v,
                        Err(Errno { code }) => code,
                    };
                    assert_eq!(aba_x, libc::EBADF);
                }
                // Stale release on pin1 must not touch pin2.
                // Stale release on pin1 must not touch pin2.
                pool.release(pin1);
                assert_eq!(pool.pinned_count(), 1);
                match pool.fstatat_in(
                    pin2,
                    &names,
                    only_b_off,
                    10,
                    &mut st,
                    rt::os::AT_SYMLINK_NOFOLLOW,
                ) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                };
                assert_eq!(rt::sys::stat_size(st), 13);
                pool.release(pin2);
                assert_eq!(pool.pinned_count(), 0);
                Ok(())
            };
            rt::os::fd_tests::remove_tree_quiet(&root);
            end_1__
        }
    });
}

// std/os/fd_tests.blood
#[test]
#[cfg(test)]
fn dirfd_open_path_bytes_handles_intermediate_and_trailing_symlinks_identically_across_short_and_4096_b_paths()
 {
    rt::testing::check(|| {
        {
            let _layer_10 = rt::sys::SystemProcess::provide();

            let root: Str = rt::os::temp_dir("/tmp", "b2_open_path_sym")?;
            let end_1__ = 'defer_1: {
                let chunk_limit: u64 = if cfg!(target_os = "linux") { 3000 } else { 768 };
                let leaf_parent: Str = rt::path::join(&root, "tail_after_cut_twenty_two");
                let leaf_real: Str = rt::path::join(&leaf_parent, "leaf_real");
                let leaf_link: Str = rt::path::join(&leaf_parent, "leaf_link");
                match rt::os::mkdir_all(&leaf_real) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                };
                match rt::os::fd_tests::write_bytes(
                    &rt::path::join(&leaf_real, "marker.txt"),
                    "ok-mark",
                ) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                };
                match rt::os::fd_tests::make_symlink("leaf_real", &leaf_link) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                };
                let sym_mid: Str = rt::path::join(&root, "sym_mid");
                match rt::os::fd_tests::make_symlink("tail_after_cut_twenty_two", &sym_mid) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                };
                // 1. Short path (< fast_limit): intermediate symlink followed, final symlink follows only when allowed or trailing '/'.
                // 1. Short path (< fast_limit): intermediate symlink followed, final symlink follows only when allowed or trailing '/'.
                let short_inter: Str = rt::path::join(&sym_mid, "leaf_real");
                for &follow in [false, true].iter() {
                    let d: DirFd = match rt::DirFd::open_path_bytes(short_inter.as_bytes(), follow)
                    {
                        Ok(v) => v,
                        Err(e) => break 'defer_1 Err(e.into()),
                    };
                    let mut d_scope = Scoped::new(d, rt::DirFd::close_quiet);
                    let d = &mut *d_scope;
                    let st: CStat = match d.fstatat("marker.txt", rt::os::AT_SYMLINK_NOFOLLOW) {
                        Ok(v) => v,
                        Err(e) => break 'defer_1 Err(e.into()),
                    };
                    assert_eq!(rt::sys::stat_size(st), 7);
                }
                let short_no: i32 = match 'try_3: {
                    let d: DirFd = match rt::DirFd::open_path_bytes(leaf_link.as_bytes(), false) {
                        Ok(v) => v,
                        Err(e) => break 'try_3 Err(e),
                    };
                    rt::DirFd::close_quiet(d);
                    Ok(0)
                } {
                    Ok(v) => v,
                    Err(Errno { code }) => code,
                };
                assert!(rt::os::fd_tests::is_nofollow_err(short_no));
                {
                    let d: DirFd = match rt::DirFd::open_path_bytes(leaf_link.as_bytes(), true) {
                        Ok(v) => v,
                        Err(e) => break 'defer_1 Err(e.into()),
                    };
                    let mut d_scope = Scoped::new(d, rt::DirFd::close_quiet);
                    let d = &mut *d_scope;
                    assert_eq!(
                        rt::sys::stat_size(
                            match d.fstatat("marker.txt", rt::os::AT_SYMLINK_NOFOLLOW) {
                                Ok(v) => v,
                                Err(e) => break 'defer_1 Err(e.into()),
                            }
                        ),
                        7
                    );
                }
                {
                    let link_slash: Str = rt::text(&[&leaf_link, &"/"]);
                    let d: DirFd = match rt::DirFd::open_path_bytes(link_slash.as_bytes(), false) {
                        Ok(v) => v,
                        Err(e) => break 'defer_1 Err(e.into()),
                    };
                    let mut d_scope = Scoped::new(d, rt::DirFd::close_quiet);
                    let d = &mut *d_scope;
                    assert_eq!(
                        rt::sys::stat_size(
                            match d.fstatat("marker.txt", rt::os::AT_SYMLINK_NOFOLLOW) {
                                Ok(v) => v,
                                Err(e) => break 'defer_1 Err(e.into()),
                            }
                        ),
                        7
                    );
                }
                // 2. Build a directory chain so `sym_cut` lands strictly on chunk 0's cut boundary.
                //    Path starts with '/' so open_path_bytes starts scanning at index 1 and stops at 1 + chunk_limit.
                // 2. Build a directory chain so `sym_cut` lands strictly on chunk 0's cut boundary.
                //    Path starts with '/' so open_path_bytes starts scanning at index 1 and stops at 1 + chunk_limit.
                let mut pad: Bytes = Bytes::with_capacity((chunk_limit + 64) as usize);
                rt::push_bytes(&mut pad, root.as_bytes());
                let mut hop_rel: Bytes = Bytes::with_capacity((chunk_limit + 64) as usize);
                let seg: Str = Str::lit("pad_seg_twenty_bytes");
                // Reserve room for "/sym_cut" (8 B) inside chunk 0 while the next "/tail_after_cut_twenty_two" (26 B) crosses chunk_limit.
                // Reserve room for "/sym_cut" (8 B) inside chunk 0 while the next "/tail_after_cut_twenty_two" (26 B) crosses chunk_limit.
                while pad.len() as u64 + 1 + seg.len() as u64 + 8 <= chunk_limit {
                    rt::push_byte(&mut pad, b'/');
                    rt::push_bytes(&mut pad, seg.as_bytes());
                    if !hop_rel.is_empty() {
                        rt::push_byte(&mut hop_rel, b'/');
                    }
                    rt::push_bytes(&mut hop_rel, seg.as_bytes());
                }
                let need_fill: u64 = if pad.len() as u64 + 8 + 20 < 1 + chunk_limit {
                    (1 + chunk_limit) - (pad.len() as u64 + 8 + 6)
                } else {
                    0
                };
                if need_fill > 1 {
                    rt::push_byte(&mut pad, b'/');
                    if !hop_rel.is_empty() {
                        rt::push_byte(&mut hop_rel, b'/');
                    }
                    for _f in 0..(need_fill - 1) {
                        rt::push_byte(&mut pad, b'x');
                        rt::push_byte(&mut hop_rel, b'x');
                    }
                }
                let pad_str: Str = match bytes_to_str(&pad) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                };
                let hop_rel_str: Str = match bytes_to_str(&hop_rel) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                };
                match rt::os::mkdir_all(&pad_str) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                };
                // Hop chain under root: `pad/sym_cut` -> `root`, letting us assemble a >4500 B path across
                // repeated hops (2 on Linux, 6 on Darwin; well under SYMLOOP_MAX) with `sym_cut` directly at chunk 0's cut.
                // Hop chain under root: `pad/sym_cut` -> `root`, letting us assemble a >4500 B path across
                // repeated hops (2 on Linux, 6 on Darwin; well under SYMLOOP_MAX) with `sym_cut` directly at chunk 0's cut.
                let sym_cut_path: Str = rt::path::join(&pad_str, "sym_cut");
                match rt::os::fd_tests::make_symlink(&root, &sym_cut_path) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                };
                let sym_slash_idx: u64 = sym_cut_path.len() as u64;
                let next_slash_idx: u64 = sym_slash_idx + 1 + seg.len() as u64;
                assert!(sym_slash_idx - 1 < chunk_limit && next_slash_idx - 1 >= chunk_limit);
                let mut long_base: Bytes = Bytes::with_capacity(6000);
                rt::push_bytes(&mut long_base, sym_cut_path.as_bytes());
                while long_base.len() < 4400 {
                    rt::push_byte(&mut long_base, b'/');
                    rt::push_bytes(&mut long_base, hop_rel_str.as_bytes());
                    rt::push_bytes(&mut long_base, "/sym_cut".as_bytes());
                }
                let mut long_real: Bytes = Bytes::with_capacity(long_base.len() + 64);
                rt::push_bytes(&mut long_real, &long_base);
                rt::push_bytes(
                    &mut long_real,
                    "/tail_after_cut_twenty_two/leaf_real".as_bytes(),
                );
                assert!(long_real.len() > 4500);
                // Intermediate symlink strictly at chunk boundary MUST succeed for both follow_final values.
                // Intermediate symlink strictly at chunk boundary MUST succeed for both follow_final values.
                for &follow in [false, true].iter() {
                    let d: DirFd = match rt::DirFd::open_path_bytes(&long_real, follow) {
                        Ok(v) => v,
                        Err(e) => break 'defer_1 Err(e.into()),
                    };
                    let mut d_scope = Scoped::new(d, rt::DirFd::close_quiet);
                    let d = &mut *d_scope;
                    assert_eq!(
                        rt::sys::stat_size(
                            match d.fstatat("marker.txt", rt::os::AT_SYMLINK_NOFOLLOW) {
                                Ok(v) => v,
                                Err(e) => break 'defer_1 Err(e.into()),
                            }
                        ),
                        7
                    );
                }
                // Intermediate symlink strictly inside chunk 0 on a >4500 B path also succeeds deterministically.
                // Intermediate symlink strictly inside chunk 0 on a >4500 B path also succeeds deterministically.
                let sym_root_link: Str = rt::path::join(&root, "sr");
                match rt::os::fd_tests::make_symlink(&root, &sym_root_link) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                };
                let mut long_mid: Bytes = Bytes::with_capacity(long_real.len() + 8);
                rt::push_bytes(&mut long_mid, sym_root_link.as_bytes());
                rt::push_byte(&mut long_mid, b'/');
                rt::push_bytes(&mut long_mid, hop_rel_str.as_bytes());
                rt::push_bytes(&mut long_mid, "/sym_cut".as_bytes());
                while long_mid.len() < 4400 {
                    rt::push_byte(&mut long_mid, b'/');
                    rt::push_bytes(&mut long_mid, hop_rel_str.as_bytes());
                    rt::push_bytes(&mut long_mid, "/sym_cut".as_bytes());
                }
                rt::push_bytes(
                    &mut long_mid,
                    "/tail_after_cut_twenty_two/leaf_real".as_bytes(),
                );
                assert!(long_mid.len() > 4500);
                {
                    let d: DirFd = match rt::DirFd::open_path_bytes(&long_mid, false) {
                        Ok(v) => v,
                        Err(e) => break 'defer_1 Err(e.into()),
                    };
                    let mut d_scope = Scoped::new(d, rt::DirFd::close_quiet);
                    let d = &mut *d_scope;
                    assert_eq!(
                        rt::sys::stat_size(
                            match d.fstatat("marker.txt", rt::os::AT_SYMLINK_NOFOLLOW) {
                                Ok(v) => v,
                                Err(e) => break 'defer_1 Err(e.into()),
                            }
                        ),
                        7
                    );
                }
                // Trailing symlink on a >4500 B path matches short-path semantics (false -> ELOOP/ENOTDIR, true -> ok, trailing '/' -> ok).
                // Trailing symlink on a >4500 B path matches short-path semantics (false -> ELOOP/ENOTDIR, true -> ok, trailing '/' -> ok).
                let mut long_link: Bytes = Bytes::with_capacity(long_base.len() + 64);
                rt::push_bytes(&mut long_link, &long_base);
                rt::push_bytes(
                    &mut long_link,
                    "/tail_after_cut_twenty_two/leaf_link".as_bytes(),
                );
                assert!(long_link.len() > 4500);
                let long_no: i32 = match 'try_9: {
                    let d: DirFd = match rt::DirFd::open_path_bytes(&long_link, false) {
                        Ok(v) => v,
                        Err(e) => break 'try_9 Err(e),
                    };
                    rt::DirFd::close_quiet(d);
                    Ok(0)
                } {
                    Ok(v) => v,
                    Err(Errno { code }) => code,
                };
                assert!(rt::os::fd_tests::is_nofollow_err(long_no));
                {
                    let d: DirFd = match rt::DirFd::open_path_bytes(&long_link, true) {
                        Ok(v) => v,
                        Err(e) => break 'defer_1 Err(e.into()),
                    };
                    let mut d_scope = Scoped::new(d, rt::DirFd::close_quiet);
                    let d = &mut *d_scope;
                    assert_eq!(
                        rt::sys::stat_size(
                            match d.fstatat("marker.txt", rt::os::AT_SYMLINK_NOFOLLOW) {
                                Ok(v) => v,
                                Err(e) => break 'defer_1 Err(e.into()),
                            }
                        ),
                        7
                    );
                }
                rt::push_byte(&mut long_link, b'/');
                {
                    let d: DirFd = match rt::DirFd::open_path_bytes(&long_link, false) {
                        Ok(v) => v,
                        Err(e) => break 'defer_1 Err(e.into()),
                    };
                    let mut d_scope = Scoped::new(d, rt::DirFd::close_quiet);
                    let d = &mut *d_scope;
                    assert_eq!(
                        rt::sys::stat_size(
                            match d.fstatat("marker.txt", rt::os::AT_SYMLINK_NOFOLLOW) {
                                Ok(v) => v,
                                Err(e) => break 'defer_1 Err(e.into()),
                            }
                        ),
                        7
                    );
                    Ok(())
                }
            };
            rt::os::fd_tests::remove_tree_quiet(&root);
            end_1__
        }
    });
}

// std/os/fd_tests.blood
#[test]
#[cfg(test)]
fn borrowedfd_borrows_fd_and_dirfd_without_dismantling_linearity_and_reads_preads_fstats() {
    rt::testing::check(|| {
        let dir_path: Str = rt::os::temp_dir("/tmp", "b2_bfd")?;
        let end_1__ = 'defer_1: {
            let file_path: Str = rt::path::join(&dir_path, "sample.txt");
            match rt::os::fd_tests::write_bytes(&file_path, "0123456789abcdef") {
                Ok(v) => v,
                Err(e) => break 'defer_1 Err(e.into()),
            };
            let fd: Fd = match rt::os::open(&file_path, rt::os::O_RDONLY, 0) {
                Ok(v) => v,
                Err(e) => break 'defer_1 Err(e.into()),
            };
            let end_2__ = 'defer_2: {
                let b1: BorrowedFd = fd;
                let b2: BorrowedFd = fd;
                assert!(b1 == b2);
                assert!(b1.raw_fd() == fd.raw && b1.raw_fd() >= 0);
                assert_eq!(rt::os::fd_tests::borrow_raw_from_view(&fd), b1.raw_fd());
                let dir: DirFd = match rt::DirFd::open_dir(&dir_path) {
                    Ok(v) => v,
                    Err(e) => break 'defer_2 Err(e.into()),
                };
                let mut dir_scope = Scoped::new(dir, rt::DirFd::close_quiet);
                let dir = &mut *dir_scope;
                let db1: BorrowedFd = dir.borrow();
                let db2: BorrowedFd = rt::DirFd::borrow(dir);
                assert!(db1 == db2 && db1.raw_fd() == dir.raw_fd() && db1 != b1);
                let fst: CStat = match b1.fstat() {
                    Ok(v) => v,
                    Err(e) => break 'defer_2 Err(e.into()),
                };
                let ost: CStat = match fd.fstat() {
                    Ok(v) => v,
                    Err(e) => break 'defer_2 Err(e.into()),
                };
                assert_eq!(rt::sys::stat_size(fst), 16);
                assert_eq!(rt::sys::stat_ino(fst), rt::sys::stat_ino(ost));
                assert!(matches!(rt::sys::stat_meta(fst).kind, FileKind::File));
                assert!(matches!(
                    rt::sys::stat_meta(match db1.fstat() {
                        Ok(v) => v,
                        Err(e) => break 'defer_2 Err(e.into()),
                    })
                    .kind,
                    FileKind::Dir
                ));
                {
                    let head = &mut rt::filled::<u8>(0, 4)[..];
                    assert_eq!(
                        match b1.read(head) {
                            Ok(v) => v,
                            Err(e) => break 'defer_2 Err(e.into()),
                        },
                        4
                    );
                    assert_eq!(
                        &*(match bytes_to_str(head) {
                            Ok(v) => v,
                            Err(e) => break 'defer_2 Err(e.into()),
                        }),
                        "0123"
                    );
                    // pread leaves file cursor at offset 4.
                    // pread leaves file cursor at offset 4.
                    let mid = &mut rt::filled::<u8>(0, 4)[..];
                    assert_eq!(
                        match b1.pread(mid, 10) {
                            Ok(v) => v,
                            Err(e) => break 'defer_2 Err(e.into()),
                        },
                        4
                    );
                    assert_eq!(
                        &*(match bytes_to_str(mid) {
                            Ok(v) => v,
                            Err(e) => break 'defer_2 Err(e.into()),
                        }),
                        "abcd"
                    );
                    let next = &mut rt::filled::<u8>(0, 4)[..];
                    assert_eq!(
                        match b1.read(next) {
                            Ok(v) => v,
                            Err(e) => break 'defer_2 Err(e.into()),
                        },
                        4
                    );
                    assert_eq!(
                        &*(match bytes_to_str(next) {
                            Ok(v) => v,
                            Err(e) => break 'defer_2 Err(e.into()),
                        }),
                        "4567"
                    );
                    let empty = &mut rt::filled::<u8>(0, 0)[..];
                    assert_eq!(
                        match b1.read(empty) {
                            Ok(v) => v,
                            Err(e) => break 'defer_2 Err(e.into()),
                        },
                        0
                    );
                    assert_eq!(
                        match b1.pread(empty, 0) {
                            Ok(v) => v,
                            Err(e) => break 'defer_2 Err(e.into()),
                        },
                        0
                    );
                    let oob_err: i32 = match 'try_3: {
                        let _ = match b1.pread(mid, rt::sys::MAX_FILE_LEN + 1) {
                            Ok(v) => v,
                            Err(e) => break 'try_3 Err(e),
                        };
                        Ok(0)
                    } {
                        Ok(v) => v,
                        Err(Errno { code }) => code,
                    };
                    assert_eq!(oob_err, libc::EINVAL);
                    // Negative descriptor fails EBADF across BorrowedFd ops.
                    // Negative descriptor fails EBADF across BorrowedFd ops.
                    let neg: Fd = rt::os::from_raw(-1);
                    let nb: BorrowedFd = neg;
                    assert_eq!(nb.raw_fd(), -1);
                    let st_err: i32 = match 'try_4: {
                        let _ = match nb.fstat() {
                            Ok(v) => v,
                            Err(e) => break 'try_4 Err(e),
                        };
                        Ok(0)
                    } {
                        Ok(v) => v,
                        Err(Errno { code }) => code,
                    };
                    let rd_err: i32 = match 'try_5: {
                        let _ = match nb.read(head) {
                            Ok(v) => v,
                            Err(e) => break 'try_5 Err(e),
                        };
                        Ok(0)
                    } {
                        Ok(v) => v,
                        Err(Errno { code }) => code,
                    };
                    let pr_err: i32 = match 'try_6: {
                        let _ = match nb.pread(head, 0) {
                            Ok(v) => v,
                            Err(e) => break 'try_6 Err(e),
                        };
                        Ok(0)
                    } {
                        Ok(v) => v,
                        Err(Errno { code }) => code,
                    };
                    assert!(
                        st_err == libc::EBADF && rd_err == libc::EBADF && pr_err == libc::EBADF
                    );
                    Ok(())
                }
            };
            rt::os::close_quiet(fd);
            end_2__
        };
        rt::os::fd_tests::remove_tree_quiet(&dir_path);
        end_1__
    });
}

// std/os/fd_tests.blood
#[test]
#[cfg(test)]
fn mmap_ro_fd_maps_open_regular_files_toctou_free_and_validates_empty_prefix_oob_and_bad_descriptors()
 {
    rt::testing::check(|| {
        {
            let _layer_6 = rt::sys::SystemProcess::provide();

            let dir_path: Str = rt::os::temp_dir("/tmp", "b2_mmap_fd")?;
            let end_1__ = 'defer_1: {
                let orig_path: Str = rt::path::join(&dir_path, "orig.bin");
                let evil_path: Str = rt::path::join(&dir_path, "evil.bin");
                let empty_path: Str = rt::path::join(&dir_path, "empty.bin");
                match rt::os::fd_tests::write_bytes(&orig_path, "ORIGINAL_INODE_PAYLOAD_42") {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                };
                match rt::os::fd_tests::write_bytes(&evil_path, "SWAPPED_SYMLINK_PAYLOAD!!") {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                };
                match rt::os::fd_tests::write_bytes(&empty_path, "") {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                };
                // Empty regular file: len 0 -> empty view, len 1 -> EINVAL.
                // Empty regular file: len 0 -> empty view, len 1 -> EINVAL.
                {
                    let efd: Fd = match rt::os::open(&empty_path, rt::os::O_RDONLY, 0) {
                        Ok(v) => v,
                        Err(e) => break 'defer_1 Err(e.into()),
                    };
                    let end_2__: rt::Flow<
                        _,
                        _,
                        std::convert::Infallible,
                        std::convert::Infallible,
                    > = 'defer_2: {
                        rt::Flow::Value({
                            let em: ReadMap = match rt::os::mmap_ro_fd(efd, 0) {
                                Ok(v) => v,
                                Err(e) => break 'defer_2 rt::Flow::Return(Err(e.into())),
                            };
                            assert_eq!(em.len(), 0);
                            assert!(matches!(em.byte(0), None));
                            match rt::ReadMap::close(em) {
                                Ok(v) => v,
                                Err(e) => break 'defer_2 rt::Flow::Return(Err(e.into())),
                            };
                            assert_eq!(rt::os::fd_tests::mmap_fd_errno(efd, 1), libc::EINVAL);
                        })
                    };
                    rt::os::close_quiet(efd);
                    match end_2__ {
                        rt::Flow::Value(()) => {}
                        rt::Flow::Return(v) => break 'defer_1 v,
                    }
                }
                // Non-regular directory descriptor: EINVAL even for len 0.
                // Non-regular directory descriptor: EINVAL even for len 0.
                {
                    let dir: DirFd = match rt::DirFd::open_dir(&dir_path) {
                        Ok(v) => v,
                        Err(e) => break 'defer_1 Err(e.into()),
                    };
                    let mut dir_scope = Scoped::new(dir, rt::DirFd::close_quiet);
                    let dir = &mut *dir_scope;
                    assert_eq!(
                        rt::os::fd_tests::mmap_fd_errno(dir.borrow(), 0),
                        libc::EINVAL
                    );
                    assert_eq!(
                        rt::os::fd_tests::mmap_fd_errno(dir.borrow(), 1),
                        libc::EINVAL
                    );
                }
                // Non-regular pipe descriptor: EINVAL even for len 0 (POSIX pipe).
                // Non-regular pipe descriptor: EINVAL even for len 0 (POSIX pipe).
                {
                    {
                        let mut pfds: PipePair = PipePair {
                            read: -1,
                            write: -1,
                        };
                        let _ = match rt::raw::sys::fd_test_pipe_sys::pipe(&mut pfds) {
                            Ok(v) => v,
                            Err(e) => break 'defer_1 Err(e.into()),
                        };
                        let pr: Fd = rt::os::from_raw(pfds.read);
                        {
                            let pw: Fd = rt::os::from_raw(pfds.write);
                            let _pw_guard = Scoped::new(pw, rt::os::close_quiet);
                            assert_eq!(rt::os::fd_tests::mmap_fd_errno(pr, 0), libc::EINVAL);
                            assert_eq!(rt::os::fd_tests::mmap_fd_errno(pr, 1), libc::EINVAL);
                        }
                        rt::os::close_quiet(pr);
                    }
                }
                // Negative descriptor: EBADF even for len 0.
                // Negative descriptor: EBADF even for len 0.
                {
                    let neg: Fd = rt::os::from_raw(-1);
                    assert_eq!(rt::os::fd_tests::mmap_fd_errno(neg, 0), libc::EBADF);
                    assert_eq!(rt::os::fd_tests::mmap_fd_errno(neg, 1), libc::EBADF);
                }
                // Write-only descriptor: PROT_READ mmap refused with EACCES.
                // Write-only descriptor: PROT_READ mmap refused with EACCES.
                {
                    let wfd: Fd = match rt::os::open(&evil_path, rt::os::O_WRONLY, 0) {
                        Ok(v) => v,
                        Err(e) => break 'defer_1 Err(e.into()),
                    };
                    {
                        assert_eq!(rt::os::fd_tests::mmap_fd_errno(wfd, 1), libc::EACCES);
                    }
                    rt::os::close_quiet(wfd);
                }
                // Open orig.bin, unlink it and replace path with symlink to evil.bin before mmap_ro_fd;
                // mapping must bind the original inode and outlive closing the descriptor.
                // Open orig.bin, unlink it and replace path with symlink to evil.bin before mmap_ro_fd;
                // mapping must bind the original inode and outlive closing the descriptor.
                let survivor: ReadMap = {
                    let fd: Fd = match rt::os::open(
                        &orig_path,
                        rt::os::O_RDONLY | rt::os::o_nofollow(),
                        0,
                    ) {
                        Ok(v) => v,
                        Err(e) => break 'defer_1 Err(e.into()),
                    };
                    let end_5__: rt::Flow<
                        _,
                        _,
                        std::convert::Infallible,
                        std::convert::Infallible,
                    > = 'defer_5: {
                        rt::Flow::Value({
                            let z: ReadMap = match rt::os::mmap_ro_fd(fd, 0) {
                                Ok(v) => v,
                                Err(e) => break 'defer_5 rt::Flow::Return(Err(e.into())),
                            };
                            assert_eq!(z.len(), 0);
                            match rt::ReadMap::close(z) {
                                Ok(v) => v,
                                Err(e) => break 'defer_5 rt::Flow::Return(Err(e.into())),
                            };
                            let pref: ReadMap = match rt::os::mmap_ro_fd(fd, 8) {
                                Ok(v) => v,
                                Err(e) => break 'defer_5 rt::Flow::Return(Err(e.into())),
                            };
                            assert_eq!(pref.len(), 8);
                            assert!(matches!(pref.byte(0), Some(b'O')));
                            assert!(matches!(pref.byte(7), Some(b'L')));
                            assert!(matches!(pref.byte(8), None));
                            match rt::ReadMap::close(pref) {
                                Ok(v) => v,
                                Err(e) => break 'defer_5 rt::Flow::Return(Err(e.into())),
                            };
                            assert_eq!(rt::os::fd_tests::mmap_fd_errno(fd, 26), libc::EINVAL);
                            assert_eq!(rt::os::fd_tests::mmap_fd_errno(fd, u64::MAX), libc::EINVAL);
                            {
                                match rt::os::unlink(&orig_path) {
                                    Ok(v) => v,
                                    Err(e) => break 'defer_5 rt::Flow::Return(Err(e.into())),
                                };
                                match rt::os::fd_tests::make_symlink(&evil_path, &orig_path) {
                                    Ok(v) => v,
                                    Err(e) => break 'defer_5 rt::Flow::Return(Err(e.into())),
                                };
                            }
                            let full: ReadMap = match rt::os::mmap_ro_fd(fd, 25) {
                                Ok(v) => v,
                                Err(e) => break 'defer_5 rt::Flow::Return(Err(e.into())),
                            };
                            let mut full = Scoped::new(full, rt::os::fd_tests::close_map_quiet);
                            // fd itself remains open and readable after mmap_ro_fd returns.
                            // fd itself remains open and readable after mmap_ro_fd returns.
                            {
                                let probe = &mut rt::filled::<u8>(0, 4)[..];
                                assert_eq!(
                                    match fd.pread(probe, 0) {
                                        Ok(v) => v,
                                        Err(e) => break 'defer_5 rt::Flow::Return(Err(e.into())),
                                    },
                                    4
                                );
                                assert_eq!(
                                    &*(match bytes_to_str(probe) {
                                        Ok(v) => v,
                                        Err(e) => break 'defer_5 rt::Flow::Return(Err(e.into())),
                                    }),
                                    "ORIG"
                                );
                            }
                            full.release()
                        })
                    };
                    rt::os::close_quiet(fd);
                    match end_5__ {
                        rt::Flow::Value(v) => v,
                        rt::Flow::Return(v) => break 'defer_1 v,
                    }
                };
                let mut survivor_scope = Scoped::new(survivor, rt::os::fd_tests::close_map_quiet);
                let survivor = &mut *survivor_scope;
                assert_eq!(survivor.len(), 25);
                {
                    let out = &mut rt::filled::<u8>(0, 25)[..];
                    assert_eq!(survivor.read_slice(0, 25, out), 25);
                    assert_eq!(
                        &*(match bytes_to_str(out) {
                            Ok(v) => v,
                            Err(e) => break 'defer_1 Err(e.into()),
                        }),
                        "ORIGINAL_INODE_PAYLOAD_42"
                    );
                }
                // Path-based mmap_ro / mmap_ro_prefix share mmap_ro_fd_range (on POSIX, seeing evil_path via symlink).
                // Path-based mmap_ro / mmap_ro_prefix share mmap_ro_fd_range (on POSIX, seeing evil_path via symlink).
                let want0: u8 = { b'S' };
                let want6: u8 = { b'D' };
                let pm: ReadMap = match rt::os::mmap_ro(&orig_path) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                };
                let mut pm_scope = Scoped::new(pm, rt::os::fd_tests::close_map_quiet);
                let pm = &mut *pm_scope;
                assert!(pm.len() == 25 && matches!(pm.byte(0), Some(b) if b == want0));
                let pp: ReadMap = match rt::os::mmap_ro_prefix(&orig_path, 7) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                };
                let mut pp_scope = Scoped::new(pp, rt::os::fd_tests::close_map_quiet);
                let pp = &mut *pp_scope;
                assert!(pp.len() == 7 && matches!(pp.byte(6), Some(b) if b == want6));
                assert!(matches!(pp.byte(7), None));
                Ok(())
            };
            rt::os::fd_tests::remove_tree_quiet(&dir_path);
            end_1__
        }
    });
}

// std/os/fd_tests.blood
#[test]
#[cfg(test)]
fn mmap_ro_fd_at_maps_page_aligned_offsets_and_rejects_invalid_bounds_and_descriptors() {
    rt::testing::check(|| {
        let page: u64 = 65536;
        let total: u64 = 131072;
        // Raw validation runs before any host filesystem setup.
        // Raw validation runs before any host filesystem setup.
        assert_eq!(rt::os::fd_tests::fd_map_test_raw_err(-1, 0, 4), libc::EBADF);
        assert_eq!(
            rt::os::fd_tests::fd_map_test_raw_err(0, 0x8000_0000_0000_0000, 4),
            libc::EINVAL
        );
        assert_eq!(
            rt::os::fd_tests::fd_map_test_raw_err(0, 0x8000_0000_0000_0000, 0),
            libc::EINVAL
        );
        assert_eq!(
            rt::os::fd_tests::fd_map_test_raw_err(0, 0x7fff_ffff_ffff_ffff, 1),
            libc::EINVAL
        );
        assert_eq!(
            rt::os::fd_tests::fd_map_test_raw_err(0, 0x7fff_ffff_ffff_ffff, 4),
            libc::EINVAL
        );
        let raw_empty: (u64, u64) = rt::rt::read_map_raw_at(0, 0, 0)?;
        assert!(raw_empty.0 == 0 && raw_empty.1 == 0);
        let root: Str = rt::os::temp_dir("/tmp", "b2_mmap_fd_at")?;
        let end_1__ = 'defer_1: {
            let path: Str = rt::path::join(&root, "data.bin");
            let mut payload: Vec<u8> = Vec::with_capacity(total as usize);
            for i in 0..total {
                payload.push((48 + (i % 10)) as u8);
            }
            {
                let wfd: Fd = match rt::os::open(
                    &path,
                    rt::os::O_WRONLY | rt::os::O_CREAT | rt::os::O_TRUNC,
                    420,
                ) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                };
                let _wfd_guard = Scoped::new(wfd, rt::os::close_quiet);
                match rt::os::write_all(wfd, &payload) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                };
            }
            let rfd: Fd = match rt::os::open(&path, rt::os::O_RDONLY, 0) {
                Ok(v) => v,
                Err(e) => break 'defer_1 Err(e.into()),
            };
            let end_3__ = 'defer_3: {
                let expected = &(&payload)[page as usize..(page + 4) as usize];
                let expected0 = &(&payload)[..4];
                {
                    let shifted: ReadMap = match rt::os::mmap_ro_fd_at(rfd, page, 4) {
                        Ok(v) => v,
                        Err(e) => break 'defer_3 Err(e.into()),
                    };
                    assert!(
                        rt::ReadMap::len(&shifted) == 4
                            && rt::ReadMap::view_of(&shifted) == expected
                    );
                    match rt::ReadMap::close(shifted) {
                        Ok(v) => v,
                        Err(e) => break 'defer_3 Err(e.into()),
                    };
                    let method_shifted: ReadMap = match rt::os::mmap_ro_fd_at(rfd, page, 4) {
                        Ok(v) => v,
                        Err(e) => break 'defer_3 Err(e.into()),
                    };
                    assert!(
                        rt::ReadMap::len(&method_shifted) == 4
                            && rt::ReadMap::view_of(&method_shifted) == expected
                    );
                    match rt::ReadMap::close(method_shifted) {
                        Ok(v) => v,
                        Err(e) => break 'defer_3 Err(e.into()),
                    };
                    let at_zero: ReadMap = match rt::os::mmap_ro_fd_at(rfd, 0, 4) {
                        Ok(v) => v,
                        Err(e) => break 'defer_3 Err(e.into()),
                    };
                    assert!(
                        rt::ReadMap::len(&at_zero) == 4
                            && rt::ReadMap::view_of(&at_zero) == expected0
                    );
                    match rt::ReadMap::close(at_zero) {
                        Ok(v) => v,
                        Err(e) => break 'defer_3 Err(e.into()),
                    };
                    assert_eq!(rt::os::fd_tests::fd_map_test_err(rfd, 1, 4), libc::EINVAL);
                    assert_eq!(
                        rt::os::fd_tests::fd_map_test_err(rfd, total + 1, 0),
                        libc::EINVAL
                    );
                    assert_eq!(
                        rt::os::fd_tests::fd_map_test_err(rfd, 0, total + 1),
                        libc::EINVAL
                    );
                    assert_eq!(
                        rt::os::fd_tests::fd_map_test_err(rfd, page, total - page + 1),
                        libc::EINVAL
                    );
                    assert_eq!(
                        rt::os::fd_tests::fd_map_test_err(rfd, page, u64::MAX),
                        libc::EINVAL
                    );
                    assert_eq!(
                        rt::os::fd_tests::fd_map_test_err(rfd, 0x8000_0000_0000_0000, 1),
                        libc::EINVAL
                    );
                    // Zero-length views succeed at EOF (and at unaligned offsets) without mapping.
                    // Zero-length views succeed at EOF (and at unaligned offsets) without mapping.
                    let at_end: ReadMap = match rt::os::mmap_ro_fd_at(rfd, total, 0) {
                        Ok(v) => v,
                        Err(e) => break 'defer_3 Err(e.into()),
                    };
                    assert_eq!(rt::ReadMap::len(&at_end), 0);
                    match rt::ReadMap::close(at_end) {
                        Ok(v) => v,
                        Err(e) => break 'defer_3 Err(e.into()),
                    };
                    let unaligned_empty: ReadMap = match rt::os::mmap_ro_fd_at(rfd, 7, 0) {
                        Ok(v) => v,
                        Err(e) => break 'defer_3 Err(e.into()),
                    };
                    assert_eq!(rt::ReadMap::len(&unaligned_empty), 0);
                    match rt::ReadMap::close(unaligned_empty) {
                        Ok(v) => v,
                        Err(e) => break 'defer_3 Err(e.into()),
                    };
                    // Closed descriptor fails EBADF.
                    // Closed descriptor fails EBADF.
                    let tmpfd: Fd = match rt::os::open(&path, rt::os::O_RDONLY, 0) {
                        Ok(v) => v,
                        Err(e) => break 'defer_3 Err(e.into()),
                    };
                    let closed_raw: i32 = rt::os::into_raw(tmpfd);
                    match rt::os::close(rt::os::from_raw(closed_raw)) {
                        Ok(v) => v,
                        Err(e) => break 'defer_3 Err(e.into()),
                    };
                    let closed_fd: Fd = rt::os::from_raw(closed_raw);
                    assert_eq!(
                        rt::os::fd_tests::fd_map_test_err(closed_fd, 0, 4),
                        libc::EBADF
                    );
                    // Negative BorrowedFd fails EBADF.
                    // Negative BorrowedFd fails EBADF.
                    let neg_fd: Fd = rt::os::from_raw(-1);
                    assert_eq!(rt::os::fd_tests::fd_map_test_err(neg_fd, 0, 4), libc::EBADF);
                    assert_eq!(
                        rt::os::fd_tests::fd_map_test_method_err(neg_fd, page, 4),
                        libc::EBADF
                    );
                    // Non-regular directory descriptor fails EINVAL.
                    // Non-regular directory descriptor fails EINVAL.
                    let dfd: Fd = match rt::os::open(&root, rt::os::O_RDONLY, 0) {
                        Ok(v) => v,
                        Err(e) => break 'defer_3 Err(e.into()),
                    };
                    let end_4__ = {
                        assert_eq!(rt::os::fd_tests::fd_map_test_err(dfd, 0, 4), libc::EINVAL);
                        Ok(())
                    };
                    rt::os::close_quiet(dfd);
                    end_4__
                }
            };
            rt::os::close_quiet(rfd);
            end_3__
        };
        rt::os::fd_tests::remove_tree_quiet(&root);
        end_1__
    });
}

// std/os/fd_tests.blood
#[test]
#[cfg(test)]
fn borrowedfd_scoped_borrow_allows_sequential_reads_before_explicit_close_move_fd_and_dirfd_close_move_dir()
 {
    rt::testing::check(|| {
        let dir_path: Str = rt::os::temp_dir("/tmp", "b2_bfd_scope")?;
        let end_1__ = 'defer_1: {
            let file_path: Str = rt::path::join(&dir_path, "payload.txt");
            match rt::os::fd_tests::write_bytes(&file_path, "scoped-fd-ok") {
                Ok(v) => v,
                Err(e) => break 'defer_1 Err(e.into()),
            };
            let fd: Fd = match rt::os::open(&file_path, rt::os::O_RDONLY, 0) {
                Ok(v) => v,
                Err(e) => break 'defer_1 Err(e.into()),
            };
            let b: BorrowedFd = fd;
            let rfd: i32 = b.raw_fd();
            let st_res = b.fstat();
            match rt::os::close(fd) {
                Ok(v) => v,
                Err(e) => break 'defer_1 Err(e.into()),
            };
            assert!(rfd >= 0);
            match st_res {
                Ok(st) => {
                    assert_eq!(rt::sys::stat_size(st), 12);
                }
                Err(..) => {
                    assert!(false);
                }
            }
            let dir: DirFd = match rt::DirFd::open_dir(&dir_path) {
                Ok(v) => v,
                Err(e) => break 'defer_1 Err(e.into()),
            };
            let db: BorrowedFd = dir.borrow();
            let drfd: i32 = db.raw_fd();
            let owner_raw: i32 = dir.raw_fd();
            let dst_res = dir.fstatat("payload.txt", 0);
            match rt::DirFd::close(dir) {
                Ok(v) => v,
                Err(e) => break 'defer_1 Err(e.into()),
            };
            assert_eq!(drfd, owner_raw);
            match dst_res {
                Ok(st) => {
                    {
                        assert_eq!(rt::sys::stat_size(st), 12);
                    };
                    Ok(())
                }
                Err(..) => {
                    {
                        assert!(false);
                    };
                    Ok(())
                }
            }
        };
        rt::os::fd_tests::remove_tree_quiet(&dir_path);
        end_1__
    });
}

// std/os/fd_tests.blood
#[test]
#[cfg(test)]
fn borroweddirfd_borrows_dirfd_without_dismantling_linearity_and_matches_at_ops() {
    rt::testing::check(|| {
        let root: Str = rt::os::temp_dir("/tmp", "b2_bdirfd")?;
        let end_1__ = 'defer_1: {
            let sub_path: Str = rt::path::join(&root, "sub");
            match rt::os::mkdir_all(&sub_path) {
                Ok(v) => v,
                Err(e) => break 'defer_1 Err(e.into()),
            };
            match rt::os::fd_tests::write_bytes(&rt::path::join(&root, "alpha.txt"), "hello-alpha")
            {
                Ok(v) => v,
                Err(e) => break 'defer_1 Err(e.into()),
            };
            match rt::os::fd_tests::write_bytes(
                &rt::path::join(&sub_path, "nested.txt"),
                "nested-123",
            ) {
                Ok(v) => v,
                Err(e) => break 'defer_1 Err(e.into()),
            };
            let dir: DirFd = match rt::DirFd::open_dir_nofollow(&root) {
                Ok(v) => v,
                Err(e) => break 'defer_1 Err(e.into()),
            };
            let mut dir_scope = Scoped::new(dir, rt::DirFd::close_quiet);
            let dir = &mut *dir_scope;
            let bd1: BorrowedDirFd = dir.borrow_dir();
            let bd2: BorrowedDirFd = rt::DirFd::borrow_dir(dir);
            assert!(bd1 == bd2);
            assert!(bd1.raw_fd() == dir.raw_fd() && bd1.raw_fd() >= 0);
            assert!(bd1.as_fd() == dir.borrow());
            assert!(matches!(
                rt::sys::stat_meta(match bd1.as_fd().fstat() {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                })
                .kind,
                FileKind::Dir
            ));
            assert_eq!(
                match rt::os::fd_tests::stat_from_view_dir(dir, "alpha.txt") {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                },
                11
            );
            // fstatat / fstatat_in / fstatat_bytes match DirFd.
            // fstatat / fstatat_in / fstatat_bytes match DirFd.
            let st_owned: CStat = match dir.fstatat("alpha.txt", rt::os::AT_SYMLINK_NOFOLLOW) {
                Ok(v) => v,
                Err(e) => break 'defer_1 Err(e.into()),
            };
            let st_borrowed: CStat = match bd1.fstatat("alpha.txt", rt::os::AT_SYMLINK_NOFOLLOW) {
                Ok(v) => v,
                Err(e) => break 'defer_1 Err(e.into()),
            };
            assert_eq!(rt::sys::stat_size(st_borrowed), 11);
            assert_eq!(rt::sys::stat_ino(st_borrowed), rt::sys::stat_ino(st_owned));
            let st_bytes: CStat = match bd1.fstatat_bytes(b"alpha.txt", rt::os::AT_SYMLINK_NOFOLLOW)
            {
                Ok(v) => v,
                Err(e) => break 'defer_1 Err(e.into()),
            };
            assert_eq!(rt::sys::stat_ino(st_bytes), rt::sys::stat_ino(st_owned));
            let alpha_c: Bytes = rt::os::fd_tests::cpath_bytes("alpha.txt");
            let mut st_in: CStat = rt::sys::zero_stat();
            match bd1.fstatat_in(&alpha_c, 0, 9, &mut st_in, rt::os::AT_SYMLINK_NOFOLLOW) {
                Ok(v) => v,
                Err(e) => break 'defer_1 Err(e.into()),
            };
            assert_eq!(rt::sys::stat_ino(st_in), rt::sys::stat_ino(st_owned));
            // open_file_at / open_file_at_in / open_at_bytes.
            // open_file_at / open_file_at_in / open_at_bytes.
            let f1: Fd = match bd1.open_file_at("alpha.txt") {
                Ok(v) => v,
                Err(e) => break 'defer_1 Err(e.into()),
            };
            let end_2__ = 'defer_2: {
                let f2: Fd = match bd1.open_file_at_in(&alpha_c, 0, 9) {
                    Ok(v) => v,
                    Err(e) => break 'defer_2 Err(e.into()),
                };
                let end_3__ = 'defer_3: {
                    let f3: Fd = match bd1.open_at_bytes(
                        b"alpha.txt",
                        rt::os::O_RDONLY | rt::os::o_nofollow(),
                        0,
                    ) {
                        Ok(v) => v,
                        Err(e) => break 'defer_3 Err(e.into()),
                    };
                    let end_4__ = 'defer_4: {
                        assert_eq!(
                            rt::sys::stat_size(match f1.fstat() {
                                Ok(v) => v,
                                Err(e) => break 'defer_4 Err(e.into()),
                            }),
                            11
                        );
                        assert_eq!(
                            rt::sys::stat_size(match f2.fstat() {
                                Ok(v) => v,
                                Err(e) => break 'defer_4 Err(e.into()),
                            }),
                            11
                        );
                        assert_eq!(
                            rt::sys::stat_size(match f3.fstat() {
                                Ok(v) => v,
                                Err(e) => break 'defer_4 Err(e.into()),
                            }),
                            11
                        );
                        // open_dir_at / open_dir_at_nofollow / _in / _bytes.
                        // open_dir_at / open_dir_at_nofollow / _in / _bytes.
                        let sub_c: Bytes = rt::os::fd_tests::cpath_bytes("sub");
                        {
                            let s1: DirFd = match bd1.open_dir_at("sub") {
                                Ok(v) => v,
                                Err(e) => break 'defer_4 Err(e.into()),
                            };
                            let mut s1_scope = Scoped::new(s1, rt::DirFd::close_quiet);
                            let s1 = &mut *s1_scope;
                            let s2: DirFd = match bd1.open_dir_at_nofollow("sub") {
                                Ok(v) => v,
                                Err(e) => break 'defer_4 Err(e.into()),
                            };
                            let mut s2_scope = Scoped::new(s2, rt::DirFd::close_quiet);
                            let s2 = &mut *s2_scope;
                            let s3: DirFd = match bd1.open_dir_at_in(&sub_c, 0, 3) {
                                Ok(v) => v,
                                Err(e) => break 'defer_4 Err(e.into()),
                            };
                            let mut s3_scope = Scoped::new(s3, rt::DirFd::close_quiet);
                            let s3 = &mut *s3_scope;
                            let s4: DirFd = match bd1.open_dir_at_nofollow_in(&sub_c, 0, 3) {
                                Ok(v) => v,
                                Err(e) => break 'defer_4 Err(e.into()),
                            };
                            let mut s4_scope = Scoped::new(s4, rt::DirFd::close_quiet);
                            let s4 = &mut *s4_scope;
                            let s5: DirFd = match bd1.open_dir_at_bytes(b"sub") {
                                Ok(v) => v,
                                Err(e) => break 'defer_4 Err(e.into()),
                            };
                            let mut s5_scope = Scoped::new(s5, rt::DirFd::close_quiet);
                            let s5 = &mut *s5_scope;
                            let s6: DirFd = match bd1.open_dir_at_nofollow_bytes(b"sub") {
                                Ok(v) => v,
                                Err(e) => break 'defer_4 Err(e.into()),
                            };
                            let mut s6_scope = Scoped::new(s6, rt::DirFd::close_quiet);
                            let s6 = &mut *s6_scope;
                            assert!(s1.borrow_dir() != bd1);
                            assert_eq!(
                                rt::sys::stat_size(
                                    match s6.borrow_dir().fstatat("nested.txt", 0) {
                                        Ok(v) => v,
                                        Err(e) => break 'defer_4 Err(e.into()),
                                    }
                                ),
                                10
                            );
                            let entries: Vec<DirEntry> = match s2.borrow_dir().list_dir() {
                                Ok(v) => v,
                                Err(e) => break 'defer_4 Err(e.into()),
                            };
                            assert_eq!(entries.len() as u64, 1);
                        }
                        // mkdir_at_bytes / link_at_bytes / rename_at_bytes / unlink_at* / remove_tree_at_bytes / sync.
                        // mkdir_at_bytes / link_at_bytes / rename_at_bytes / unlink_at* / remove_tree_at_bytes / sync.
                        match bd1.mkdir_at_bytes(b"mk", 493) {
                            Ok(v) => v,
                            Err(e) => break 'defer_4 Err(e.into()),
                        };
                        let mk_c: Bytes = rt::os::fd_tests::cpath_bytes("mk");
                        {
                            let mk_dir: DirFd = match bd1.open_dir_at("mk") {
                                Ok(v) => v,
                                Err(e) => break 'defer_4 Err(e.into()),
                            };
                            let mut mk_dir_scope = Scoped::new(mk_dir, rt::DirFd::close_quiet);
                            let mk_dir = &mut *mk_dir_scope;
                            let bmk: BorrowedDirFd = mk_dir.borrow_dir();
                            match bd1.link_at_bytes(b"alpha.txt", bmk, b"alpha_link.txt", 0) {
                                Ok(v) => v,
                                Err(e) => break 'defer_4 Err(e.into()),
                            };
                            let st_link: CStat = match bmk.fstatat("alpha_link.txt", 0) {
                                Ok(v) => v,
                                Err(e) => break 'defer_4 Err(e.into()),
                            };
                            assert_eq!(rt::sys::stat_ino(st_link), rt::sys::stat_ino(st_owned));
                            {
                                match bmk.rename_at_bytes(
                                    b"alpha_link.txt",
                                    bd1,
                                    b"alpha_moved.txt",
                                ) {
                                    Ok(v) => v,
                                    Err(e) => break 'defer_4 Err(e.into()),
                                };
                                let st_moved: CStat = match bd1.fstatat("alpha_moved.txt", 0) {
                                    Ok(v) => v,
                                    Err(e) => break 'defer_4 Err(e.into()),
                                };
                                assert_eq!(
                                    rt::sys::stat_ino(st_moved),
                                    rt::sys::stat_ino(st_owned)
                                );
                                let src_gone: i32 = match 'try_5: {
                                    let _ = match bmk.fstatat("alpha_link.txt", 0) {
                                        Ok(v) => v,
                                        Err(e) => break 'try_5 Err(e),
                                    };
                                    Ok(0)
                                } {
                                    Ok(v) => v,
                                    Err(Errno { code }) => code,
                                };
                                assert_eq!(src_gone, libc::ENOENT);
                                match bd1.unlink_at("alpha_moved.txt", 0) {
                                    Ok(v) => v,
                                    Err(e) => break 'defer_4 Err(e.into()),
                                };
                            }
                        }
                        {
                            // symlinkat / readlinkat / O_NOFOLLOW refusal / utimensat.
                            // symlinkat / readlinkat / O_NOFOLLOW refusal / utimensat.
                            match bd1.symlinkat("sub", "sub_link") {
                                Ok(v) => v,
                                Err(e) => break 'defer_4 Err(e.into()),
                            };
                            {
                                let target_buf = &mut rt::filled::<u8>(0, 16)[..];
                                let tn: u64 = match bd1.readlinkat("sub_link", target_buf) {
                                    Ok(v) => v,
                                    Err(e) => break 'defer_4 Err(e.into()),
                                };
                                assert_eq!(
                                    &*(match bytes_to_str(&target_buf[..tn as usize]) {
                                        Ok(v) => v,
                                        Err(e) => break 'defer_4 Err(e.into()),
                                    }),
                                    "sub"
                                );
                            }
                            let nofollow_err: i32 = match 'try_6: {
                                let bad_d: DirFd = match bd1.open_dir_at_nofollow("sub_link") {
                                    Ok(v) => v,
                                    Err(e) => break 'try_6 Err(e),
                                };
                                rt::DirFd::close_quiet(bad_d);
                                Ok(0)
                            } {
                                Ok(v) => v,
                                Err(Errno { code }) => code,
                            };
                            assert!((nofollow_err == libc::ELOOP || nofollow_err == libc::ENOTDIR));
                            match bd1.unlink_at_bytes(b"sub_link", 0) {
                                Ok(v) => v,
                                Err(e) => break 'defer_4 Err(e.into()),
                            };
                            let times: FileTimes = FileTimes {
                                access: Timespec {
                                    sec: 0,
                                    nsec: rt::os::UTIME_OMIT,
                                },
                                modified: Timespec {
                                    sec: 1700000000,
                                    nsec: 0,
                                },
                            };
                            match bd1.utimensat("alpha.txt", times, 0) {
                                Ok(v) => v,
                                Err(e) => break 'defer_4 Err(e.into()),
                            };
                            assert_eq!(
                                rt::sys::stat_mtime(match bd1.fstatat("alpha.txt", 0) {
                                    Ok(v) => v,
                                    Err(e) => break 'defer_4 Err(e.into()),
                                })
                                .sec,
                                1700000000
                            );
                        }
                        match bd1.unlink_at_in(&mk_c, 0, 2, rt::os::AT_REMOVEDIR) {
                            Ok(v) => v,
                            Err(e) => break 'defer_4 Err(e.into()),
                        };
                        match bd1.mkdir_at_bytes(b"tree", 493) {
                            Ok(v) => v,
                            Err(e) => break 'defer_4 Err(e.into()),
                        };
                        match rt::os::fd_tests::write_bytes(
                            &rt::path::join(&rt::path::join(&root, "tree"), "leaf.txt"),
                            "x",
                        ) {
                            Ok(v) => v,
                            Err(e) => break 'defer_4 Err(e.into()),
                        };
                        match bd1.remove_tree_at_bytes(b"tree") {
                            Ok(v) => v,
                            Err(e) => break 'defer_4 Err(e.into()),
                        };
                        let tree_gone: i32 = match 'try_7: {
                            let _ = match bd1.fstatat("tree", rt::os::AT_SYMLINK_NOFOLLOW) {
                                Ok(v) => v,
                                Err(e) => break 'try_7 Err(e),
                            };
                            Ok(0)
                        } {
                            Ok(v) => v,
                            Err(Errno { code }) => code,
                        };
                        assert_eq!(tree_gone, libc::ENOENT);
                        match bd1.sync() {
                            Ok(v) => v,
                            Err(e) => break 'defer_4 Err(e.into()),
                        };
                        assert!(!bd1.access_bytes(b"missing.txt", rt::os::X_OK));
                        // Linux statx and fstatfs helpers match DirFd.
                        // Linux statx and fstatfs helpers match DirFd.
                        if cfg!(target_os = "linux") {
                            assert_eq!(
                                match bd1.linux_fs_magic() {
                                    Ok(v) => v,
                                    Err(e) => break 'defer_4 Err(e.into()),
                                },
                                match dir.linux_fs_magic() {
                                    Ok(v) => v,
                                    Err(e) => break 'defer_4 Err(e.into()),
                                }
                            );
                            assert!(bd1.is_linux_kernfs() == dir.is_linux_kernfs());
                            let mut stx_self_b: StatxBuf = rt::os::zero_statx();
                            let mut stx_self_o: StatxBuf = rt::os::zero_statx();
                            match bd1.statx_self(rt::os::STATX_INO, &mut stx_self_b) {
                                Ok(v) => v,
                                Err(e) => break 'defer_4 Err(e.into()),
                            };
                            match dir.statx_self(rt::os::STATX_INO, &mut stx_self_o) {
                                Ok(v) => v,
                                Err(e) => break 'defer_4 Err(e.into()),
                            };
                            assert_eq!(stx_self_b.ino, stx_self_o.ino);
                            let mut stx_f: StatxBuf = rt::os::zero_statx();
                            match bd1.statx_in(
                                &alpha_c,
                                0,
                                9,
                                rt::os::AT_SYMLINK_NOFOLLOW,
                                rt::os::STATX_SIZE,
                                &mut stx_f,
                            ) {
                                Ok(v) => v,
                                Err(e) => break 'defer_4 Err(e.into()),
                            };
                            assert_eq!(stx_f.size, 11);
                        }
                        // Error handling: missing path -> ENOENT, embedded NUL -> EINVAL, negative fd -> EBADF.
                        // Error handling: missing path -> ENOENT, embedded NUL -> EINVAL, negative fd -> EBADF.
                        let miss_err: i32 = match 'try_8: {
                            let _ = match bd1.fstatat("does-not-exist", 0) {
                                Ok(v) => v,
                                Err(e) => break 'try_8 Err(e),
                            };
                            Ok(0)
                        } {
                            Ok(v) => v,
                            Err(Errno { code }) => code,
                        };
                        assert_eq!(miss_err, libc::ENOENT);
                        let nul_err: i32 = match 'try_9: {
                            let _ = match bd1.fstatat_bytes(b"a\0b", 0) {
                                Ok(v) => v,
                                Err(e) => break 'try_9 Err(e),
                            };
                            Ok(0)
                        } {
                            Ok(v) => v,
                            Err(Errno { code }) => code,
                        };
                        assert_eq!(nul_err, libc::EINVAL);
                        let neg: DirFd = rt::DirFd::from_raw(-1);
                        let end_10__ = {
                            let nbd: BorrowedDirFd = neg.borrow_dir();
                            assert_eq!(nbd.raw_fd(), -1);
                            let bad_err: i32 = match 'try_11: {
                                let _ = match nbd.fstatat("alpha.txt", 0) {
                                    Ok(v) => v,
                                    Err(e) => break 'try_11 Err(e),
                                };
                                Ok(0)
                            } {
                                Ok(v) => v,
                                Err(Errno { code }) => code,
                            };
                            assert_eq!(bad_err, libc::EBADF);
                            Ok(())
                        };
                        let _ = rt::DirFd::into_raw(neg);
                        end_10__
                    };
                    rt::os::close_quiet(f3);
                    end_4__
                };
                rt::os::close_quiet(f2);
                end_3__
            };
            rt::os::close_quiet(f1);
            end_2__
        };
        rt::os::fd_tests::remove_tree_quiet(&root);
        end_1__
    });
}

// std/os/fd_tests.blood
#[test]
#[cfg(test)]
fn borroweddirfd_shares_a_dirfd_across_scoped_pooltasks_fork_and_par_map_workers() {
    rt::testing::check(|| {
        let root: Str = rt::os::temp_dir("/tmp", "b2_bdirfd_pool")?;
        let end_1__ = 'defer_1: {
            match rt::os::fd_tests::write_bytes(&rt::path::join(&root, "f0.txt"), "1") {
                Ok(v) => v,
                Err(e) => break 'defer_1 Err(e.into()),
            };
            match rt::os::fd_tests::write_bytes(&rt::path::join(&root, "f1.txt"), "22") {
                Ok(v) => v,
                Err(e) => break 'defer_1 Err(e.into()),
            };
            match rt::os::fd_tests::write_bytes(&rt::path::join(&root, "f2.txt"), "333") {
                Ok(v) => v,
                Err(e) => break 'defer_1 Err(e.into()),
            };
            match rt::os::fd_tests::write_bytes(&rt::path::join(&root, "f3.txt"), "4444") {
                Ok(v) => v,
                Err(e) => break 'defer_1 Err(e.into()),
            };
            let dir: DirFd = match rt::DirFd::open_dir_nofollow(&root) {
                Ok(v) => v,
                Err(e) => break 'defer_1 Err(e.into()),
            };
            let bdir: BorrowedDirFd = dir.borrow_dir();
            let names: Vec<Str> = vec![
                Str::lit("f0.txt"),
                Str::lit("f1.txt"),
                Str::lit("f2.txt"),
                Str::lit("f3.txt"),
            ];
            // 1. Recursive scoped fork passing BorrowedDirFd (no raw_fd / from_raw / into_raw).
            // 1. Recursive scoped fork passing BorrowedDirFd (no raw_fd / from_raw / into_raw).
            let mut fork_sizes: Vec<i64> = Vec::with_capacity(4);
            rt::os::fd_tests::fork_stat_borrowed_recursive(3, bdir, &names, &mut fork_sizes);
            // 2. PoolTasks par_map capturing BorrowedDirFd directly.
            // 2. PoolTasks par_map capturing BorrowedDirFd directly.
            let idxs: Vec<u64> = vec![0, 1, 2, 3];
            let map_sizes: Vec<i64> = rt::tasks::par_map(&idxs, |&i| {
                rt::os::fd_tests::stat_in_borrowed_worker(bdir, &names[i as usize])
            });
            // 3. After all borrows end, explicit close consumes the linear DirFd cleanly.
            // 3. After all borrows end, explicit close consumes the linear DirFd cleanly.
            match rt::DirFd::close(dir) {
                Ok(v) => v,
                Err(e) => break 'defer_1 Err(e.into()),
            };
            assert_eq!(fork_sizes.len() as u64, 4);
            assert!(
                fork_sizes[0] == 1
                    && fork_sizes[1] == 2
                    && fork_sizes[2] == 3
                    && fork_sizes[3] == 4
            );
            assert_eq!(map_sizes.len() as u64, 4);
            assert!(
                map_sizes[0] == 1 && map_sizes[1] == 2 && map_sizes[2] == 3 && map_sizes[3] == 4
            );
            Ok(())
        };
        rt::os::fd_tests::remove_tree_quiet(&root);
        end_1__
    });
}

// std/os/fd_tests.blood
#[test]
#[cfg(test)]
fn fd_pwrite_and_borrowedfd_pwrite_write_at_offset_without_moving_cursor_and_enforce_ebadf_einval_pread_pwrite_symmetry()
 {
    rt::testing::check(|| {
        let dir: Str = rt::os::temp_dir("/tmp", "b2_fd_pwrite")?;
        let end_1__ = 'defer_1: {
            let p: Str = rt::path::join(&dir, "rw.bin");
            // Open O_RDWR | O_CREAT | O_TRUNC, seed via write_all, move cursor to 3.
            // Open O_RDWR | O_CREAT | O_TRUNC, seed via write_all, move cursor to 3.
            let fd: Fd =
                match rt::os::open(&p, rt::os::O_RDWR | rt::os::O_CREAT | rt::os::O_TRUNC, 420) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                };
            let end_2__ = 'defer_2: {
                match rt::os::write_all(fd, b"0123456789") {
                    Ok(v) => v,
                    Err(e) => break 'defer_2 Err(e.into()),
                };
                let pos0: u64 = match fd.lseek(3, rt::os::SEEK_SET) {
                    Ok(v) => v,
                    Err(e) => break 'defer_2 Err(e.into()),
                };
                assert_eq!(pos0, 3);
                // pread first, then BorrowedFd.pwrite & Fd.pwrite (tests Windows unified overlapped aux handle).
                // pread first, then BorrowedFd.pwrite & Fd.pwrite (tests Windows unified overlapped aux handle).
                let mut probe: [u8; 4] = [0u8; 4];
                assert_eq!(
                    match fd.pread(&mut probe, 0) {
                        Ok(v) => v,
                        Err(e) => break 'defer_2 Err(e.into()),
                    },
                    4
                );
                assert_eq!(
                    match fd.pwrite(b"XY", 5) {
                        Ok(v) => v,
                        Err(e) => break 'defer_2 Err(e.into()),
                    },
                    2
                );
                assert_eq!(
                    match fd.pwrite(b"Z", 9) {
                        Ok(v) => v,
                        Err(e) => break 'defer_2 Err(e.into()),
                    },
                    1
                );
                // Cursor must still be 3.
                // Cursor must still be 3.
                assert_eq!(
                    match fd.lseek(0, rt::os::SEEK_CUR) {
                        Ok(v) => v,
                        Err(e) => break 'defer_2 Err(e.into()),
                    },
                    3
                );
                let mut full: [u8; 10] = [0u8; 10];
                assert_eq!(
                    match fd.pread(&mut full, 0) {
                        Ok(v) => v,
                        Err(e) => break 'defer_2 Err(e.into()),
                    },
                    10
                );
                assert!(full[0] == b'0' && full[5] == b'X' && full[6] == b'Y' && full[9] == b'Z');
                // Offset > MAX_FILE_LEN fails EINVAL.
                // Offset > MAX_FILE_LEN fails EINVAL.
                let bad_off: i32 = match 'try_3: {
                    let _ = match fd.pwrite(b"a", rt::sys::MAX_FILE_LEN + 1) {
                        Ok(v) => v,
                        Err(e) => break 'try_3 Err(e),
                    };
                    Ok(0)
                } {
                    Ok(v) => v,
                    Err(Errno { code }) => code,
                };
                assert_eq!(bad_off, libc::EINVAL);
                // O_RDONLY fails EBADF even on 0-byte slice.
                // O_RDONLY fails EBADF even on 0-byte slice.
                let ro: Fd = match rt::os::open(&p, rt::os::O_RDONLY, 0) {
                    Ok(v) => v,
                    Err(e) => break 'defer_2 Err(e.into()),
                };
                let end_4__ = 'defer_4: {
                    let ro_e1: i32 = match 'try_5: {
                        let _ = match ro.pwrite(b"a", 0) {
                            Ok(v) => v,
                            Err(e) => break 'try_5 Err(e),
                        };
                        Ok(0)
                    } {
                        Ok(v) => v,
                        Err(Errno { code }) => code,
                    };
                    let ro_e0: i32 = match 'try_6: {
                        let _ = match ro.pwrite(b"", 0) {
                            Ok(v) => v,
                            Err(e) => break 'try_6 Err(e),
                        };
                        Ok(0)
                    } {
                        Ok(v) => v,
                        Err(Errno { code }) => code,
                    };
                    assert!(ro_e1 == libc::EBADF && ro_e0 == libc::EBADF);
                    // O_APPEND fails EINVAL even on 0-byte slice.
                    // O_APPEND fails EINVAL even on 0-byte slice.
                    let ap: Fd = match rt::os::open(&p, rt::os::O_WRONLY | rt::os::O_APPEND, 0) {
                        Ok(v) => v,
                        Err(e) => break 'defer_4 Err(e.into()),
                    };
                    let end_7__ = {
                        let ap_e1: i32 = match 'try_8: {
                            let _ = match ap.pwrite(b"a", 0) {
                                Ok(v) => v,
                                Err(e) => break 'try_8 Err(e),
                            };
                            Ok(0)
                        } {
                            Ok(v) => v,
                            Err(Errno { code }) => code,
                        };
                        let ap_e0: i32 = match 'try_9: {
                            let _ = match ap.pwrite(b"", 0) {
                                Ok(v) => v,
                                Err(e) => break 'try_9 Err(e),
                            };
                            Ok(0)
                        } {
                            Ok(v) => v,
                            Err(Errno { code }) => code,
                        };
                        assert!(ap_e1 == libc::EINVAL && ap_e0 == libc::EINVAL);
                        Ok(())
                    };
                    rt::os::close_quiet(ap);
                    end_7__
                };
                rt::os::close_quiet(ro);
                end_4__
            };
            rt::os::close_quiet(fd);
            end_2__
        };
        let _ = rt::os::remove_all(&dir).ok();
        end_1__
    });
}

// std/os/fd_tests.blood
#[test]
#[cfg(test)]
fn pwrite_non_append_writes_at_offset_without_moving_cursor_and_keeps_the_unchecked_contract() {
    rt::testing::check(|| {
        let dir: Str = rt::os::temp_dir("/tmp", "b2_fd_pwrite_non_append")?;
        let end_1__ = 'defer_1: {
            let p: Str = rt::path::join(&dir, "rw.bin");
            let fd: Fd =
                match rt::os::open(&p, rt::os::O_RDWR | rt::os::O_CREAT | rt::os::O_TRUNC, 420) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                };
            let end_2__ = 'defer_2: {
                match rt::os::write_all(fd, b"0123456789") {
                    Ok(v) => v,
                    Err(e) => break 'defer_2 Err(e.into()),
                };
                assert_eq!(
                    match fd.lseek(3, rt::os::SEEK_SET) {
                        Ok(v) => v,
                        Err(e) => break 'defer_2 Err(e.into()),
                    },
                    3
                );
                assert_eq!(
                    match fd.pwrite_non_append(b"XY", 5) {
                        Ok(v) => v,
                        Err(e) => break 'defer_2 Err(e.into()),
                    },
                    2
                );
                assert_eq!(
                    match fd.pwrite_non_append(b"Z", 9) {
                        Ok(v) => v,
                        Err(e) => break 'defer_2 Err(e.into()),
                    },
                    1
                );
                assert_eq!(
                    match fd.lseek(0, rt::os::SEEK_CUR) {
                        Ok(v) => v,
                        Err(e) => break 'defer_2 Err(e.into()),
                    },
                    3
                );
                let mut full: [u8; 10] = [0u8; 10];
                assert_eq!(
                    match fd.pread(&mut full, 0) {
                        Ok(v) => v,
                        Err(e) => break 'defer_2 Err(e.into()),
                    },
                    10
                );
                assert!(full[0] == b'0' && full[5] == b'X' && full[6] == b'Y' && full[9] == b'Z');
                let bad_off: i32 = match 'try_3: {
                    let _ = match fd.pwrite_non_append(b"a", rt::sys::MAX_FILE_LEN + 1) {
                        Ok(v) => v,
                        Err(e) => break 'try_3 Err(e),
                    };
                    Ok(0)
                } {
                    Ok(v) => v,
                    Err(Errno { code }) => code,
                };
                assert_eq!(bad_off, libc::EINVAL);
                let ro: Fd = match rt::os::open(&p, rt::os::O_RDONLY, 0) {
                    Ok(v) => v,
                    Err(e) => break 'defer_2 Err(e.into()),
                };
                let end_4__ = {
                    let ro_code: i32 = match 'try_5: {
                        let _ = match ro.pwrite_non_append(b"a", 0) {
                            Ok(v) => v,
                            Err(e) => break 'try_5 Err(e),
                        };
                        Ok(0)
                    } {
                        Ok(v) => v,
                        Err(Errno { code }) => code,
                    };
                    assert_eq!(ro_code, libc::EBADF);
                    let ro_empty: i32 = match 'try_6: {
                        let _ = match ro.pwrite_non_append(b"", 0) {
                            Ok(v) => v,
                            Err(e) => break 'try_6 Err(e),
                        };
                        Ok(0)
                    } {
                        Ok(v) => v,
                        Err(Errno { code }) => code,
                    };
                    assert_eq!(ro_empty, libc::EBADF);
                    Ok(())
                };
                rt::os::close_quiet(ro);
                end_4__
            };
            rt::os::close_quiet(fd);
            end_2__
        };
        let _ = rt::os::remove_all(&dir).ok();
        end_1__
    });
}

// std/os/fd_tests.blood
#[test]
#[cfg(test)]
fn dirfd_remove_tree_at_bytes_removes_1500_level_deep_tree_without_hitting_emfile_or_following_symlinks()
 {
    rt::testing::check(|| {
        {
            let _layer_5 = rt::sys::SystemProcess::provide();

            let root: Str = rt::os::temp_dir("/tmp", "b2_fd_rm_deep")?;
            let end_1__ = 'defer_1: {
                // Create an outside directory + file that a symlink inside the deep tree points to.
                // Create an outside directory + file that a symlink inside the deep tree points to.
                let outside_dir: Str = rt::path::join(&root, "outside_dir");
                match rt::os::mkdir_all(&outside_dir) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                };
                let outside: Str = rt::path::join(&outside_dir, "keep.txt");
                {
                    let ofd: Fd = match rt::os::open(
                        &outside,
                        rt::os::O_WRONLY | rt::os::O_CREAT | rt::os::O_TRUNC,
                        420,
                    ) {
                        Ok(v) => v,
                        Err(e) => break 'defer_1 Err(e.into()),
                    };
                    let _ofd_guard = Scoped::new(ofd, rt::os::close_quiet);
                    match rt::os::write_all(ofd, b"keep-me") {
                        Ok(v) => v,
                        Err(e) => break 'defer_1 Err(e.into()),
                    };
                }
                let top: DirFd = match rt::DirFd::open_dir_nofollow(&root) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                };
                let mut top_scope = Scoped::new(top, rt::DirFd::close_quiet);
                let top = &mut *top_scope;
                match top.mkdir_at_bytes(b"deep", 493) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                };
                let mut ln_cmd: Command = rt::sys::command("ln");
                rt::sys::arg(&mut ln_cmd, "-s");
                rt::sys::arg(&mut ln_cmd, &outside_dir);
                rt::sys::arg(&mut ln_cmd, &rt::path::join(&root, "deep/out_link"));
                let _ = match rt::sys::process::run_status(&ln_cmd) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                };
                let first: DirFd = match top.open_dir_at_nofollow_bytes(b"deep") {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                };
                let depth: u64 = 1500;
                let leaf_dir: DirFd = {
                    let (mut cur, mut i): (DirFd, u64) = (first, 0);
                    loop {
                        if i >= depth {
                            break cur;
                        }
                        let next: DirFd = match 'try_3: {
                            match cur.mkdir_at_bytes(b"d", 493) {
                                Ok(v) => v,
                                Err(e) => break 'try_3 Err(e),
                            };
                            Ok(match cur.open_dir_at_nofollow_bytes(b"d") {
                                Ok(v) => v,
                                Err(e) => break 'try_3 Err(e),
                            })
                        } {
                            Ok(v) => v,
                            Err(Errno { code }) => {
                                rt::DirFd::close_quiet(cur);
                                break 'defer_1 Err(Errno { code }.into());
                            }
                        };
                        rt::DirFd::close_quiet(cur);
                        {
                            (cur, i) = (next, i + 1);
                            continue;
                        };
                    }
                };
                {
                    let mut leaf_dir_scope = Scoped::new(leaf_dir, rt::DirFd::close_quiet);
                    let leaf_dir = &mut *leaf_dir_scope;
                    let lf: Fd = match leaf_dir.open_at_bytes(
                        b"leaf.txt",
                        rt::os::O_WRONLY | rt::os::O_CREAT | rt::os::O_TRUNC,
                        420,
                    ) {
                        Ok(v) => v,
                        Err(e) => break 'defer_1 Err(e.into()),
                    };
                    let _lf_guard = Scoped::new(lf, rt::os::close_quiet);
                    match rt::os::write_all(lf, b"deep-leaf") {
                        Ok(v) => v,
                        Err(e) => break 'defer_1 Err(e.into()),
                    };
                }
                match top.remove_tree_at_bytes(b"deep") {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                };
                let gone: i32 = match 'try_4: {
                    let _ = match top.fstatat_bytes(b"deep", rt::os::AT_SYMLINK_NOFOLLOW) {
                        Ok(v) => v,
                        Err(e) => break 'try_4 Err(e),
                    };
                    Ok(0)
                } {
                    Ok(v) => v,
                    Err(Errno { code }) => code,
                };
                assert_eq!(gone, libc::ENOENT);
                let out_dir_fd: DirFd = match top.open_dir_at_nofollow_bytes(b"outside_dir") {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                };
                let mut out_dir_fd_scope = Scoped::new(out_dir_fd, rt::DirFd::close_quiet);
                let out_dir_fd = &mut *out_dir_fd_scope;
                let kept_st: CStat =
                    match out_dir_fd.fstatat_bytes(b"keep.txt", rt::os::AT_SYMLINK_NOFOLLOW) {
                        Ok(v) => v,
                        Err(e) => break 'defer_1 Err(e.into()),
                    };
                assert_eq!(rt::sys::stat_size(kept_st), 7);
                Ok(())
            };
            let _ = rt::os::remove_all(&root).ok();
            end_1__
        }
    });
}

// std/os/fd_tests.blood
#[test]
#[cfg(test)]
fn write_step_preserves_progress_across_eintr_errors_and_zero_writes_and_caps_each_step() {
    rt::testing::check(|| {
        let mut written: u64 = 0;
        rt::write_step(Attempt::Done(3), 5, &mut written)?;
        assert_eq!(written, 3);
        rt::write_step(rt::os::interrupted(libc::EINTR), 2, &mut written)?;
        assert_eq!(written, 3);
        let blocked = rt::write_step(rt::os::interrupted(libc::EAGAIN), 2, &mut written);
        assert!(matches!(blocked, Err(e) if e.code == libc::EAGAIN && written == 3));
        let zero = rt::write_step(Attempt::Done(0), 2, &mut written);
        assert!(matches!(zero, Err(e) if e.code == libc::EPIPE && written == 3));
        rt::write_step(Attempt::Done(99), 2, &mut written)?;
        assert_eq!(written, 5);
        Ok(())
    });
}

// std/os/fd_tests.blood
#[test]
#[cfg(test)]
fn write_stderr_writes_empty_and_non_empty_slices_and_breaks_cleanly_on_closed_fd_2() {
    rt::testing::check(|| {
        let (status, out) = rt::test::child_report(|| {
            rt::os::write_stderr(&[]);
            rt::os::write_stderr(b"stderr-ok");
            rt::os::close_quiet(rt::os::from_raw(2));
            rt::os::write_stderr(b"ignored-after-close");
        })?;
        assert!((status & 127) == 0 && ((status >> 8) & 255) == 0);
        assert_eq!(&*out, "stderr-ok");
        Ok(())
    });
}

// std/os/fd_tests.blood
#[test]
#[cfg(test)]
fn write_at_non_append_fd_writes_every_byte_at_its_offset_on_a_host_descriptor_and_through_fs_write_at_on_memfs()
 {
    rt::testing::check(|| {
        if !cfg!(target_os = "linux") && !cfg!(target_os = "macos") {
            return Ok(());
        }
        {
            let _layer_2 = rt::sys::SystemFs::provide();

            let dir: Str = rt::os::temp_dir("/tmp", "b2_pwrite_na")?;
            let end_1__: rt::Flow<_, _, std::convert::Infallible, std::convert::Infallible> = 'defer_1: {
                rt::Flow::Value({
                    let path: Str = rt::path::join(&dir, "f");
                    let fd: Fd = match rt::sys::fs::open(&path, OpenHow::ReadWriteCreate) {
                        Ok(v) => v,
                        Err(e) => break 'defer_1 rt::Flow::Return(Err(e.into())),
                    };
                    let _fd_guard = Scoped::new(fd, rt::sys::close_quiet);
                    assert_eq!(
                        match rt::sys::write_at_non_append_fd(fd, 4, &[1, 2, 3]) {
                            Ok(v) => v,
                            Err(e) => break 'defer_1 rt::Flow::Return(Err(e.into())),
                        },
                        3
                    );
                    assert_eq!(
                        match rt::sys::write_at_non_append_fd(fd, 0, &[9]) {
                            Ok(v) => v,
                            Err(e) => break 'defer_1 rt::Flow::Return(Err(e.into())),
                        },
                        1
                    );
                    assert_eq!(
                        match rt::sys::write_at_non_append_fd(fd, 2, &[]) {
                            Ok(v) => v,
                            Err(e) => break 'defer_1 rt::Flow::Return(Err(e.into())),
                        },
                        0
                    );
                    let mut back: Bytes = Bytes::new();
                    assert_eq!(
                        match rt::sys::fs::read_at(fd, 0, 16, &mut back) {
                            Ok(v) => v,
                            Err(e) => break 'defer_1 rt::Flow::Return(Err(e.into())),
                        },
                        7
                    );
                    assert!(back[0] == 9 && back[1] == 0 && back[4] == 1 && back[6] == 3);
                    assert!(
                        matches!(rt::non_append_refusal(fd, rt::sys::MAX_FILE_LEN), Some(kind) if matches!(kind, IoKind::Invalid))
                    );
                    // A read-only descriptor refuses even an empty write, as Fs.write_at does.
                    // A read-only descriptor refuses even an empty write, as Fs.write_at does.
                    let ro: Fd = match rt::sys::fs::open(&path, OpenHow::Read) {
                        Ok(v) => v,
                        Err(e) => break 'defer_1 rt::Flow::Return(Err(e.into())),
                    };
                    let _ro_guard = Scoped::new(ro, rt::sys::close_quiet);
                    assert!(
                        rt::is_ebadf(rt::non_append_refusal_of(ro, 0, &[5]))
                            && rt::is_ebadf(rt::non_append_refusal_of(ro, 0, &[]))
                    );
                    assert!(rt::is_ebadf(rt::write_at_refusal_of(ro, 0, &[])));
                })
            };
            let _ = rt::os::remove_all(&dir).ok();
            match end_1__ {
                rt::Flow::Value(()) => {}
                rt::Flow::Return(v) => return v,
            }
        }
        {
            let _layer_3 = rt::sys::MemFs::provide();

            let fd: Fd = rt::sys::fs::open("/m", OpenHow::ReadWriteCreate)?;
            let _fd_guard = Scoped::new(fd, rt::sys::close_quiet);
            assert_eq!(rt::sys::write_at_non_append_fd(fd, 2, &[7, 8])?, 2);
            let mut back: Bytes = Bytes::new();
            assert_eq!(rt::sys::fs::read_at(fd, 0, 8, &mut back)?, 4);
            assert!(back[2] == 7 && back[3] == 8);
            assert!(
                matches!(rt::non_append_refusal(fd, rt::sys::MAX_FILE_LEN), Some(kind) if matches!(kind, IoKind::Invalid))
            );
            let ro: Fd = rt::sys::fs::open("/m", OpenHow::Read)?;
            let _ro_guard = Scoped::new(ro, rt::sys::close_quiet);
            assert!(rt::same_refusal(
                rt::non_append_refusal_of(ro, 0, &[5]),
                rt::write_at_refusal_of(ro, 0, &[5])
            ));
            assert!(rt::same_refusal(
                rt::non_append_refusal_of(ro, 0, &[]),
                rt::write_at_refusal_of(ro, 0, &[])
            ));
            Ok(())
        }
    });
}

// std/os/fd_tests.blood
#[test]
#[cfg(test)]
fn std_os_preallocate_reserves_and_extends_files_without_moving_cursor_or_shrinking() {
    rt::testing::check(|| {
        let dir: Str = rt::os::temp_dir("/tmp", "b2_prealloc")?;
        let end_1__ = 'defer_1: {
            let path: Str = rt::path::join(&dir, "data.bin");
            let fd: Fd = match rt::os::open(
                &path,
                rt::os::O_RDWR | rt::os::O_CREAT | rt::os::O_EXCL,
                420,
            ) {
                Ok(v) => v,
                Err(e) => break 'defer_1 Err(e.into()),
            };
            let end_2__ = 'defer_2: {
                match rt::os::preallocate(fd, 0) {
                    Ok(v) => v,
                    Err(e) => break 'defer_2 Err(e.into()),
                };
                assert_eq!(
                    rt::sys::stat_size(match fd.fstat() {
                        Ok(v) => v,
                        Err(e) => break 'defer_2 Err(e.into()),
                    }),
                    0
                );
                match rt::os::write_all(fd, b"ABCD") {
                    Ok(v) => v,
                    Err(e) => break 'defer_2 Err(e.into()),
                };
                assert_eq!(
                    match fd.lseek(0, rt::os::SEEK_CUR) {
                        Ok(v) => v,
                        Err(e) => break 'defer_2 Err(e.into()),
                    },
                    4
                );
                match rt::os::preallocate(fd, 16384) {
                    Ok(v) => v,
                    Err(e) => break 'defer_2 Err(e.into()),
                };
                assert_eq!(
                    rt::sys::stat_size(match fd.fstat() {
                        Ok(v) => v,
                        Err(e) => break 'defer_2 Err(e.into()),
                    }),
                    16384
                );
                assert_eq!(
                    match fd.lseek(0, rt::os::SEEK_CUR) {
                        Ok(v) => v,
                        Err(e) => break 'defer_2 Err(e.into()),
                    },
                    4
                );
                // Smaller request must never shrink or clobber existing bytes.
                // Smaller request must never shrink or clobber existing bytes.
                match rt::os::preallocate(fd, 4096) {
                    Ok(v) => v,
                    Err(e) => break 'defer_2 Err(e.into()),
                };
                assert_eq!(
                    rt::sys::stat_size(match fd.fstat() {
                        Ok(v) => v,
                        Err(e) => break 'defer_2 Err(e.into()),
                    }),
                    16384
                );
                let mut head: [u8; 8] = [0u8; 8];
                assert_eq!(
                    match fd.pread(&mut head, 0) {
                        Ok(v) => v,
                        Err(e) => break 'defer_2 Err(e.into()),
                    },
                    8
                );
                assert!(rt::bytes::eq(&head[..4], b"ABCD") && head[4] == 0 && head[7] == 0);
                assert_eq!(
                    rt::preallocate_code(fd, rt::sys::MAX_FILE_LEN + 1),
                    libc::EINVAL
                );
                // len == 0 on a non-empty writable file succeeds without shrinking.
                // len == 0 on a non-empty writable file succeeds without shrinking.
                match rt::os::preallocate(fd, 0) {
                    Ok(v) => v,
                    Err(e) => break 'defer_2 Err(e.into()),
                };
                assert_eq!(
                    rt::sys::stat_size(match fd.fstat() {
                        Ok(v) => v,
                        Err(e) => break 'defer_2 Err(e.into()),
                    }),
                    16384
                );
                // len == 0 still validates descriptor access mode and validity.
                // len == 0 still validates descriptor access mode and validity.
                let ro: Fd = match rt::os::open(&path, rt::os::O_RDONLY, 0) {
                    Ok(v) => v,
                    Err(e) => break 'defer_2 Err(e.into()),
                };
                let _ro_guard = Scoped::new(ro, rt::os::close_quiet);
                assert_eq!(rt::preallocate_code(ro, 0), libc::EBADF);
                assert_eq!(rt::preallocate_code(ro, 4096), libc::EBADF);
                let neg: Fd = rt::os::from_raw(-1);
                assert_eq!(rt::preallocate_code(neg, 0), libc::EBADF);
                let dir_fd: Fd =
                    match rt::os::open(&dir, rt::os::O_RDONLY | rt::os::o_directory(), 0) {
                        Ok(v) => v,
                        Err(e) => break 'defer_2 Err(e.into()),
                    };
                let _dir_fd_guard = Scoped::new(dir_fd, rt::os::close_quiet);
                assert_eq!(rt::preallocate_code(dir_fd, 0), libc::EBADF);
                // Writable non-regular descriptor (/dev/null) fails EINVAL even for len == 0.
                // Writable non-regular descriptor (/dev/null) fails EINVAL even for len == 0.
                let devnull: Fd = match rt::os::open("/dev/null", rt::os::O_WRONLY, 0) {
                    Ok(v) => v,
                    Err(e) => break 'defer_2 Err(e.into()),
                };
                let _devnull_guard = Scoped::new(devnull, rt::os::close_quiet);
                assert_eq!(rt::preallocate_code(devnull, 0), libc::EINVAL);
                assert_eq!(rt::preallocate_code(devnull, 4096), libc::EINVAL);
                Ok(())
            };
            rt::os::close_quiet(fd);
            end_2__
        };
        let _ = rt::os::remove_all(&dir);
        end_1__
    });
}

// std/os/fd_tests.blood
#[test]
#[cfg(test)]
fn std_os_preallocate_on_sparse_file_preserves_size_and_macos_blocks_without_overshoot() {
    rt::testing::check(|| {
        let dir: Str = rt::os::temp_dir("/tmp", "b2_prealloc_sparse")?;
        let end_1__ = 'defer_1: {
            let path: Str = rt::path::join(&dir, "sparse.bin");
            let fd: Fd = match rt::os::open(
                &path,
                rt::os::O_RDWR | rt::os::O_CREAT | rt::os::O_EXCL,
                420,
            ) {
                Ok(v) => v,
                Err(e) => break 'defer_1 Err(e.into()),
            };
            let end_2__ = 'defer_2: {
                // 128 KiB sparse file (no written pages, so st_blocks stays deterministic on macOS).
                // 128 KiB sparse file (no written pages, so st_blocks stays deterministic on macOS).
                {
                    let _ = match rt::raw::sys::fs_sys::ftruncate(fd.raw, 131072) {
                        Ok(v) => v,
                        Err(e) => break 'defer_2 Err(e.into()),
                    };
                }
                let st0: CStat = match fd.fstat() {
                    Ok(v) => v,
                    Err(e) => break 'defer_2 Err(e.into()),
                };
                assert_eq!(rt::sys::stat_size(st0), 131072);
                let blocks0: i64 = rt::sys::stat_blocks(st0);
                // Non-extending requests (len < cur and len == cur) keep size and cursor unchanged,
                // and on macOS do not allocate ephemeral blocks past EOF.
                // Non-extending requests (len < cur and len == cur) keep size and cursor unchanged,
                // and on macOS do not allocate ephemeral blocks past EOF.
                match rt::os::preallocate(fd, 65536) {
                    Ok(v) => v,
                    Err(e) => break 'defer_2 Err(e.into()),
                };
                assert_eq!(
                    rt::sys::stat_size(match fd.fstat() {
                        Ok(v) => v,
                        Err(e) => break 'defer_2 Err(e.into()),
                    }),
                    131072
                );
                match rt::os::preallocate(fd, 131072) {
                    Ok(v) => v,
                    Err(e) => break 'defer_2 Err(e.into()),
                };
                let st1: CStat = match fd.fstat() {
                    Ok(v) => v,
                    Err(e) => break 'defer_2 Err(e.into()),
                };
                assert_eq!(rt::sys::stat_size(st1), 131072);
                assert_eq!(
                    match fd.lseek(0, rt::os::SEEK_CUR) {
                        Ok(v) => v,
                        Err(e) => break 'defer_2 Err(e.into()),
                    },
                    0
                );
                if cfg!(target_os = "macos") {
                    assert_eq!(rt::sys::stat_blocks(st1), blocks0);
                }
                // Extending (cur < len) sets size to exactly len without overshoot past len.
                // Extending (cur < len) sets size to exactly len without overshoot past len.
                match rt::os::preallocate(fd, 196608) {
                    Ok(v) => v,
                    Err(e) => break 'defer_2 Err(e.into()),
                };
                let st2: CStat = match fd.fstat() {
                    Ok(v) => v,
                    Err(e) => break 'defer_2 Err(e.into()),
                };
                assert_eq!(rt::sys::stat_size(st2), 196608);
                assert_eq!(
                    match fd.lseek(0, rt::os::SEEK_CUR) {
                        Ok(v) => v,
                        Err(e) => break 'defer_2 Err(e.into()),
                    },
                    0
                );
                if cfg!(target_os = "macos") && blocks0 == 0 {
                    assert!(rt::sys::stat_blocks(st2) * 512 <= 196608);
                };
                Ok(())
            };
            rt::os::close_quiet(fd);
            end_2__
        };
        let _ = rt::os::remove_all(&dir);
        end_1__
    });
}

// std/os/fd_tests.blood
#[test]
#[cfg(test)]
fn std_os_symlinkat_readlinkat_futimens_and_utimensat_round_trip_with_utime_omit_and_nofollow() {
    rt::testing::check(|| {
        if cfg!(target_os = "linux") {
            assert!(rt::os::UTIME_NOW == 1073741823 && rt::os::UTIME_OMIT == 1073741822);
        } else {
            assert!(rt::os::UTIME_NOW == -1 && rt::os::UTIME_OMIT == -2);
        }
        {
            let dir_path: Str = rt::os::temp_dir("/tmp", "b2_utimens")?;
            let end_1__ = 'defer_1: {
                let dir: DirFd = match rt::DirFd::open_dir(&dir_path) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                };
                let mut dir_scope = Scoped::new(dir, rt::DirFd::close_quiet);
                let dir = &mut *dir_scope;
                let target_path: Str = rt::path::join(&dir_path, "target.txt");
                match rt::os::replace_file(&target_path.clone(), b"payload", Durability::RenameOnly)
                {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                };
                // symlinkat + readlinkat round trip and validation.
                // symlinkat + readlinkat round trip and validation.
                match rt::os::symlinkat("target.txt", dir, "link.txt") {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                };
                let mut buf: [u8; 64] = [0u8; 64];
                let n: u64 = match rt::os::readlinkat(dir, "link.txt", &mut buf) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                };
                assert!(n == 10 && rt::bytes::eq(&buf[..n as usize], b"target.txt"));
                let mut empty_buf: [u8; 0] = [];
                let e_buf: i32 = match 'try_2: {
                    let _ = match rt::os::readlinkat(dir, "link.txt", &mut empty_buf) {
                        Ok(v) => v,
                        Err(e) => break 'try_2 Err(e),
                    };
                    Ok(0)
                } {
                    Ok(v) => v,
                    Err(Errno { code }) => code,
                };
                assert_eq!(e_buf, libc::EINVAL);
                let e_empty: i32 = match 'try_3: {
                    let _ = match rt::os::readlinkat(dir, "", &mut buf) {
                        Ok(v) => v,
                        Err(e) => break 'try_3 Err(e),
                    };
                    Ok(0)
                } {
                    Ok(v) => v,
                    Err(Errno { code }) => code,
                };
                assert_eq!(e_empty, libc::ENOENT);
                let e_reg: i32 = match 'try_4: {
                    let _ = match rt::os::readlinkat(dir, "target.txt", &mut buf) {
                        Ok(v) => v,
                        Err(e) => break 'try_4 Err(e),
                    };
                    Ok(0)
                } {
                    Ok(v) => v,
                    Err(Errno { code }) => code,
                };
                assert_eq!(e_reg, libc::EINVAL);
                let e_badfd: i32 = match 'try_5: {
                    match rt::os::futimens(
                        -1,
                        FileTimes {
                            access: Timespec {
                                sec: 0,
                                nsec: rt::os::UTIME_OMIT,
                            },
                            modified: Timespec {
                                sec: 0,
                                nsec: rt::os::UTIME_OMIT,
                            },
                        },
                    ) {
                        Ok(v) => v,
                        Err(e) => break 'try_5 Err(e),
                    };
                    Ok(0)
                } {
                    Ok(v) => v,
                    Err(Errno { code }) => code,
                };
                assert_eq!(e_badfd, libc::EBADF);
                // futimens sets explicit timestamps, then UTIME_OMIT preserves atime and UTIME_NOW refreshes mtime.
                // futimens sets explicit timestamps, then UTIME_OMIT preserves atime and UTIME_NOW refreshes mtime.
                let fd: Fd = match rt::os::open(&target_path, rt::os::O_RDWR, 0) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                };
                let end_6__ = 'defer_6: {
                    match rt::os::futimens(
                        fd.raw,
                        FileTimes {
                            access: Timespec {
                                sec: 1_500_000_001,
                                nsec: 123_000,
                            },
                            modified: Timespec {
                                sec: 1_500_000_002,
                                nsec: 456_000,
                            },
                        },
                    ) {
                        Ok(v) => v,
                        Err(e) => break 'defer_6 Err(e.into()),
                    };
                    let st1: CStat = match fd.fstat() {
                        Ok(v) => v,
                        Err(e) => break 'defer_6 Err(e.into()),
                    };
                    assert!(
                        rt::sys::stat_atime(st1).sec == 1_500_000_001
                            && rt::sys::stat_mtime(st1).sec == 1_500_000_002
                    );
                    match rt::os::futimens(
                        fd.raw,
                        FileTimes {
                            access: Timespec {
                                sec: 0,
                                nsec: rt::os::UTIME_OMIT,
                            },
                            modified: Timespec {
                                sec: 1_600_000_003,
                                nsec: 789_000,
                            },
                        },
                    ) {
                        Ok(v) => v,
                        Err(e) => break 'defer_6 Err(e.into()),
                    };
                    let st2: CStat = match fd.fstat() {
                        Ok(v) => v,
                        Err(e) => break 'defer_6 Err(e.into()),
                    };
                    assert!(
                        rt::sys::stat_atime(st2).sec == 1_500_000_001
                            && rt::sys::stat_mtime(st2).sec == 1_600_000_003
                    );
                    match rt::os::futimens(
                        fd.raw,
                        FileTimes {
                            access: Timespec {
                                sec: 0,
                                nsec: rt::os::UTIME_OMIT,
                            },
                            modified: Timespec {
                                sec: 0,
                                nsec: rt::os::UTIME_NOW,
                            },
                        },
                    ) {
                        Ok(v) => v,
                        Err(e) => break 'defer_6 Err(e.into()),
                    };
                    let st_now: CStat = match fd.fstat() {
                        Ok(v) => v,
                        Err(e) => break 'defer_6 Err(e.into()),
                    };
                    assert!(
                        rt::sys::stat_atime(st_now).sec == 1_500_000_001
                            && rt::sys::stat_mtime(st_now).sec > 1_700_000_000
                    );
                    // utimensat with AT_SYMLINK_NOFOLLOW updates the symlink itself without altering its target.
                    // utimensat with AT_SYMLINK_NOFOLLOW updates the symlink itself without altering its target.
                    let target_mtime_before: i64 = rt::sys::stat_mtime(st_now).sec;
                    match rt::os::utimensat(
                        dir,
                        "link.txt",
                        FileTimes {
                            access: Timespec {
                                sec: 1_400_000_010,
                                nsec: 0,
                            },
                            modified: Timespec {
                                sec: 1_400_000_020,
                                nsec: 0,
                            },
                        },
                        rt::os::AT_SYMLINK_NOFOLLOW,
                    ) {
                        Ok(v) => v,
                        Err(e) => break 'defer_6 Err(e.into()),
                    };
                    let lst: CStat = match dir.fstatat("link.txt", rt::os::AT_SYMLINK_NOFOLLOW) {
                        Ok(v) => v,
                        Err(e) => break 'defer_6 Err(e.into()),
                    };
                    assert_eq!(rt::sys::stat_mtime(lst).sec, 1_400_000_020);
                    assert_eq!(
                        rt::sys::stat_mtime(match fd.fstat() {
                            Ok(v) => v,
                            Err(e) => break 'defer_6 Err(e.into()),
                        })
                        .sec,
                        target_mtime_before
                    );
                    Ok(())
                };
                rt::os::close_quiet(fd);
                end_6__
            };
            let _ = rt::os::remove_all(&dir_path);
            end_1__
        }
    });
}

// std/os/fd_tests.blood
#[test]
#[cfg(test)]
fn byte_path_apis_match_across_stack_heap_boundary_254_255_256_512_embedded_nul_and_empty_path() {
    rt::testing::check(|| {
        let root: Str = rt::os::temp_dir("/tmp", "b2_cpath_bnd")?;
        let err: Str = rt::check_cpath_boundary(&root);
        rt::os::fd_tests::remove_tree_quiet(&root);
        assert_eq!(&*err, "");
        Ok(())
    });
}

// std/os/fd_tests.blood
#[test]
#[cfg(test)]
fn dirpin_rejects_cross_pool_tokens_across_acquire_release_and_release_inflight_pin() {
    rt::testing::check(|| {
        {
            let root: Str = rt::os::temp_dir("/tmp", "b2_pin_owner")?;
            let end_1__ = 'defer_1: {
                let dir_a: Str = rt::path::join(&root, "a");
                let dir_b: Str = rt::path::join(&root, "b");
                match rt::os::mkdir_all(&rt::path::join(&dir_a, "sa")) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                };
                match rt::os::mkdir_all(&rt::path::join(&dir_b, "sb")) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                };
                let mut names: Bytes = Bytes::new();
                rt::push_bytes(&mut names, "sb".as_bytes());
                rt::push_byte(&mut names, 0);
                let pool_a: DirPinPool = rt::DirPinPool::new(1);
                let mut pool_a_scope = Scoped::new(pool_a, rt::DirPinPool::close);
                let pool_a = &mut *pool_a_scope;
                let pool_b: DirPinPool = rt::DirPinPool::new(1);
                let mut pool_b_scope = Scoped::new(pool_b, rt::DirPinPool::close);
                let pool_b = &mut *pool_b_scope;
                let fd_a: DirFd = match rt::DirFd::open_dir_nofollow(&dir_a) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                };
                let Some(pin_a) = pool_a.pin_or_close(fd_a, 1) else {
                    break 'defer_1 Err(Errno { code: libc::EBADF }.into());
                };
                let fd_b: DirFd = match rt::DirFd::open_dir_nofollow(&dir_b) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                };
                let Some(pin_b) = pool_b.pin_or_close(fd_b, 1) else {
                    break 'defer_1 Err(Errno { code: libc::EBADF }.into());
                };
                assert!(pin_a != pin_b);
                let bad_open: i32 = match 'try_2: {
                    let d: DirFd = match pool_b.open_dir_at_nofollow_in(pin_a, &names, 0, 2) {
                        Ok(v) => v,
                        Err(e) => break 'try_2 Err(e),
                    };
                    rt::DirFd::close_quiet(d);
                    Ok(0)
                } {
                    Ok(v) => v,
                    Err(Errno { code }) => code,
                };
                assert_eq!(bad_open, libc::EBADF);
                let mut st: CStat = rt::sys::zero_stat();
                let bad_stat: i32 = match 'try_3: {
                    match pool_b.fstatat_in(
                        pin_a,
                        &names,
                        0,
                        2,
                        &mut st,
                        rt::os::AT_SYMLINK_NOFOLLOW,
                    ) {
                        Ok(v) => v,
                        Err(e) => break 'try_3 Err(e),
                    };
                    Ok(0)
                } {
                    Ok(v) => v,
                    Err(Errno { code }) => code,
                };
                assert_eq!(bad_stat, libc::EBADF);
                pool_b.release(pin_a);
                assert!(pool_b.pinned_count() == 1 && pool_a.pinned_count() == 1);
                // Hold an in-flight lease on pin_b; releasing inflight with pin_a must be a no-op.
                // Hold an in-flight lease on pin_b; releasing inflight with pin_a must be a no-op.
                let _raw: i32 = match rt::acquire_pin_raw(pool_b, pin_b) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                };
                rt::release_inflight_pin(pool_b, pin_a);
                pool_b.release(pin_b);
                assert_eq!(pool_b.pinned_count(), 1);
                rt::release_inflight_pin(pool_b, pin_b);
                assert_eq!(pool_b.pinned_count(), 0);
                pool_a.release(pin_a);
                assert_eq!(pool_a.pinned_count(), 0);
                Ok(())
            };
            let _ = rt::os::remove_all(&root).ok();
            end_1__
        }
    });
}

// std/os/fd_tests.blood
#[test]
#[cfg(test)]
fn rmchildspan_holds_64_bit_offsets_and_dir_cursor_chunk_cap_clamps_to_4096_int_max() {
    rt::testing::check(|| {
        let span: RmChildSpan = RmChildSpan {
            off: 0x1_0000_0001,
            len: 7,
            dtype: 8,
        };
        assert!(span.off == 0x1_0000_0001 && span.len == 7 && span.dtype == 8);
        assert_eq!(rt::dir_cursor_chunk_cap(0), 4096);
        assert_eq!(rt::dir_cursor_chunk_cap(4095), 4096);
        assert_eq!(rt::dir_cursor_chunk_cap(4096), 4096);
        assert_eq!(rt::dir_cursor_chunk_cap(8192), 8192);
        assert_eq!(rt::dir_cursor_chunk_cap(2_147_483_647), 2_147_483_647);
        assert_eq!(rt::dir_cursor_chunk_cap(2_147_483_648), 2_147_483_647);
        assert_eq!(rt::dir_cursor_chunk_cap(u64::MAX), 2_147_483_647);
        Ok(())
    });
}

// std/os/fd_tests.blood
#[test]
#[cfg(test)]
fn dirpin_with_zero_pool_id_is_rejected_by_acquire_and_release() {
    rt::testing::check(|| {
        let root: Str = rt::os::temp_dir("/tmp", "b2_pin_zero")?;
        let end_1__ = 'defer_1: {
            let pool: DirPinPool = rt::DirPinPool::new(1);
            let mut pool_scope = Scoped::new(pool, rt::DirPinPool::close);
            let pool = &mut *pool_scope;
            let dir: DirFd = match rt::DirFd::open_dir_nofollow(&root) {
                Ok(v) => v,
                Err(e) => break 'defer_1 Err(e.into()),
            };
            let Some(pin) = pool.pin_or_close(dir, 1) else {
                break 'defer_1 Err(Errno { code: libc::EBADF }.into());
            };
            let zero_pin: DirPin = DirPin {
                pool_id: 0,
                slot: 0,
                gen_: 1,
            };
            assert!(zero_pin != pin);
            let mut names: Bytes = Bytes::new();
            rt::push_byte(&mut names, b'x');
            rt::push_byte(&mut names, 0);
            let err: i32 = match 'try_2: {
                let d: DirFd = match pool.open_dir_at_nofollow_in(zero_pin, &names, 0, 1) {
                    Ok(v) => v,
                    Err(e) => break 'try_2 Err(e),
                };
                rt::DirFd::close_quiet(d);
                Ok(0)
            } {
                Ok(v) => v,
                Err(Errno { code }) => code,
            };
            assert_eq!(err, libc::EBADF);
            pool.release(zero_pin);
            assert_eq!(pool.pinned_count(), 1);
            pool.release(pin);
            assert_eq!(pool.pinned_count(), 0);
            Ok(())
        };
        let _ = rt::os::remove_all(&root).ok();
        end_1__
    });
}
