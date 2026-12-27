//! Translated from `std.tests.os_sys_soundness`.
pub use crate::made::types::*;
use crate::*;
use std::sync::{Arc, Mutex};

// std/os_sys_soundness_tests.blood
#[test]
#[cfg(test)]
fn recursive_removal_requires_a_real_leaf_before_making_any_filesystem_call() {
    rt::testing::check(|| {
        // Exercise only the pure guard on dangerous inputs per flavor, keeping legal POSIX paths intact.
        // Exercise only the pure guard on dangerous inputs per flavor, keeping legal POSIX paths intact.
        let posix_bad: Vec<Str> = vec![
            Str::new(),
            Str::lit("/"),
            Str::lit("///"),
            Str::lit("."),
            Str::lit(".."),
            Str::lit("./"),
            Str::lit("../"),
            Str::lit("dir/."),
            Str::lit("dir/..//"),
        ];
        for path in posix_bad.iter() {
            let code = match 'try_2: {
                let _ = match rt::remove_tree_target_in(PathFlavor::Posix, path) {
                    Ok(v) => v,
                    Err(e) => break 'try_2 Err(e),
                };
                Ok(0i32)
            } {
                Ok(v) => v,
                Err(Errno { code }) => code,
            };
            assert_eq!(code, libc::EINVAL);
        }
        assert_eq!(
            &*rt::remove_tree_target_in(PathFlavor::Posix, "dir/leaf///")?,
            "dir/leaf"
        );
        assert_eq!(
            &*rt::remove_tree_target_in(PathFlavor::Posix, "//tmp/leaf///")?,
            "//tmp/leaf"
        );
        assert_eq!(&*rt::remove_tree_target_in(PathFlavor::Posix, "\\")?, "\\");
        assert_eq!(
            &*rt::remove_tree_target_in(PathFlavor::Posix, "C:\\")?,
            "C:\\"
        );
        let win_bad: Vec<Str> = vec![
            Str::new(),
            Str::lit("/"),
            Str::lit("\\"),
            Str::lit("C:"),
            Str::lit("C:."),
            Str::lit("C:.."),
            Str::lit("C:\\"),
            Str::lit("C:/"),
            Str::lit("\\\\host\\share\\"),
            Str::lit("\\\\?\\C:\\"),
            Str::lit("\\\\.\\COM1"),
            Str::lit("dir\\.."),
        ];
        for path in win_bad.iter() {
            let code = match 'try_4: {
                let _ = match rt::remove_tree_target_in(PathFlavor::Windows, path) {
                    Ok(v) => v,
                    Err(e) => break 'try_4 Err(e),
                };
                Ok(0i32)
            } {
                Ok(v) => v,
                Err(Errno { code }) => code,
            };
            assert_eq!(code, libc::EINVAL);
        }
        assert_eq!(
            &*rt::remove_tree_target_in(PathFlavor::Windows, "C:\\dir\\leaf\\\\\\")?,
            "C:\\dir\\leaf"
        );
        {
            let _layer_6 = rt::sys::SystemFs::provide();

            let invalid = match 'try_5: {
                match rt::sys::fs::make_dir_all("") {
                    Ok(v) => v,
                    Err(e) => break 'try_5 Err(e),
                };
                Ok(false)
            } {
                Ok(v) => v,
                Err(IoError { kind, .. }) => matches!(kind, IoKind::Invalid),
            };
            assert!(invalid);
            Ok(())
        }
    });
}

// std/os_sys_soundness_tests.blood
#[test]
#[cfg(test)]
fn system_and_winsock_timeouts_map_to_the_same_typed_io_failure() {
    rt::testing::check(|| {
        assert!(matches!(
            rt::sys::io_of(libc::ETIMEDOUT, "socket").kind,
            IoKind::TimedOut
        ));
        assert!(matches!(
            rt::sys::io_of(rt::sys::wsa_err_to_errno(10060), "socket").kind,
            IoKind::TimedOut
        ));
        Ok(())
    });
}

// std/os_sys_soundness_tests.blood
#[test]
#[cfg(test)]
fn closing_a_pipe_child_reports_the_first_fcntl_error_and_still_closes_and_reaps() {
    rt::testing::check(|| {
        {
            let _layer_4 = rt::sys::SystemProcess::provide();

            let mut c = rt::sys::spawn_stdin(&rt::sys::command("/bin/cat"))?;
            let pid = c.pid() as i32;
            let out_fd = match c.child.out.read {
                PipeEnd::Open(raw) => raw,
                PipeEnd::Closed => -1,
            };
            // Use an impossible descriptor rather than one another thread could have recycled.
            // Use an impossible descriptor rather than one another thread could have recycled.
            if let PipeEnd::Open(raw) = c.child.err.read {
                rt::sys::close_raw(raw);
            }
            c.child.err.read = PipeEnd::Open(i32::MAX);
            let failed = match 'try_1: {
                let _ = match rt::PipeChild::close(c) {
                    Ok(v) => v,
                    Err(e) => break 'try_1 Err(e),
                };
                Ok(false)
            } {
                Ok(v) => v,
                Err(IoError { kind, path }) => {
                    path == "/bin/cat" && matches!(kind, IoKind::Other(code) if code == libc::EBADF)
                }
            };
            assert!(failed);
            let closed = match 'try_2: {
                let _ = match rt::raw::os::libc::fcntl(out_fd, rt::os::F_GETFL, 0) {
                    Ok(v) => v,
                    Err(e) => break 'try_2 Err(e),
                };
                Ok(false)
            } {
                Ok(v) => v,
                Err(Errno { code }) => code == libc::EBADF,
            };
            assert!(closed);
            let mut status = SpawnStatus { value: 0 };
            let reaped = match 'try_3: {
                let _ = match rt::raw::sys::proc_sys::wait(pid, &mut status, rt::sys::WNOHANG) {
                    Ok(v) => v,
                    Err(e) => break 'try_3 Err(e),
                };
                Ok(false)
            } {
                Ok(v) => v,
                Err(Errno { code }) => code == libc::ECHILD,
            };
            assert!(reaped);
            Ok(())
        }
    });
}
