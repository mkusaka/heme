//! Names of Blood that Rust has under others, for the tests of the pool.
pub(crate) use crate::threads::translated::over::{OffPool, off_pool, on_pool};
pub use crate::threads::translated::tests::shim::*;
pub mod rt {
    pub use crate::threads::translated::tests::shim::rt::*;
    pub mod test {
        use crate as rt;
        pub use crate::threads::translated::tests::shim::rt::test::*;
        use rt::os::Errno;
        /// The status of a process that runs `f` and ends with 0, or with 101 after a panic. What it says on stderr comes with it.
        pub fn child_report(f: impl FnOnce()) -> Result<(i32, rt::Str), Errno> {
            use std::io::Read;
            use std::os::fd::{AsRawFd, FromRawFd};
            let mut ends = [0; 2];
            // SAFETY: there is room for two descriptors.
            assert_eq!(unsafe { libc::pipe(ends.as_mut_ptr()) }, 0);
            // SAFETY: both are new and nobody else has them.
            let (mut from, to) = unsafe {
                (
                    std::fs::File::from_raw_fd(ends[0]),
                    std::fs::File::from_raw_fd(ends[1]),
                )
            };
            // SAFETY: nextest gives each test a process of its own.
            let child = unsafe { libc::fork() };
            if child == 0 {
                // SAFETY: plain calls on descriptors of this process.
                unsafe { libc::dup2(to.as_raw_fd(), 2) };
                let fine = std::panic::catch_unwind(std::panic::AssertUnwindSafe(f)).is_ok();
                // SAFETY: the child ends here.
                unsafe { libc::_exit(if fine { 0 } else { 101 }) };
            }
            drop(to);
            let mut text = String::new();
            let _ = from.read_to_string(&mut text);
            let mut status = 0;
            // SAFETY: `status` is writable, and the child is ours.
            assert_eq!(unsafe { libc::waitpid(child, &raw mut status, 0) }, child);
            eprint!("{text}");
            if status != 0 {
                eprintln!(
                    "child ended with {} and signal {}",
                    status >> 8 & 255,
                    status & 127
                );
            }
            Ok((status, text.into()))
        }
        pub fn run_child(f: impl FnOnce()) -> Result<i32, Errno> {
            child_report(f).map(|r| r.0)
        }
        pub fn expect_clean(f: impl FnOnce()) {
            assert_eq!(run_child(f).ok(), Some(0));
        }
    }
    pub mod raw {
        pub use crate::threads::translated::tests::shim::rt::raw::*;
        pub mod rt {
            pub mod rt_sys {
                pub fn mmap(
                    _at: u64,
                    bytes: u64,
                    prot: i32,
                    flags: i32,
                    _fd: i32,
                    _offset: u64,
                ) -> u64 {
                    // SAFETY: a new mapping of its own.
                    unsafe { libc::mmap(std::ptr::null_mut(), bytes as usize, prot, flags, -1, 0) }
                        .expose_provenance() as u64
                }
                pub fn munmap(at: u64, bytes: u64) -> i32 {
                    crate::threads::translated::os::os_unmap(at, bytes)
                }
                pub fn mprotect(at: u64, bytes: u64, prot: i32) -> i32 {
                    // SAFETY: a mapping of the test.
                    unsafe {
                        libc::mprotect(
                            std::ptr::with_exposed_provenance_mut(at as usize),
                            bytes as usize,
                            prot,
                        )
                    }
                }
            }
        }
    }
    /// `std.fs`: the files of a test.
    pub mod fs_ops {
        use crate::sys::IoError;
        pub fn ensure_parent(path: &str) -> Result<(), IoError> {
            std::fs::create_dir_all(std::path::Path::new(path).parent().unwrap()).unwrap();
            Ok(())
        }
        pub fn write_atomic(path: &str, bytes: impl AsRef<[u8]>) -> Result<(), IoError> {
            std::fs::write(path, bytes).unwrap();
            Ok(())
        }
    }
    pub mod os {
        pub use crate::os::*;
        pub fn cpu_count() -> u64 {
            crate::threads::translated::cpu_count()
        }
    }
    pub mod json {
        pub use crate::json::*;
        /// Only whether the text is JSON is of interest where this is called.
        pub fn format_pretty(text: &str) -> Result<crate::Str, crate::Str> {
            crate::json::format_pretty_with(
                text,
                crate::PrettyOptions {
                    indent: 2,
                    max_output: 0,
                    escape_non_ascii: false,
                },
            )
            .map_err(|e| crate::Str::from(e.to_string()))
        }
    }
    #[allow(clippy::module_inception)]
    pub mod rt {
        pub use libc::{MAP_ANON, MAP_PRIVATE, MAP_SHARED, PROT_NONE, PROT_READ, PROT_WRITE};
    }
}
/// The calls of the tests that fork by themselves.
pub mod a17_wait_unwind_child {
    use crate::os::Errno;
    pub fn fork() -> i32 {
        // SAFETY: nextest gives each test a process of its own.
        unsafe { libc::fork() }
    }
    pub fn waitpid(
        pid: i32,
        status: &mut crate::sys::SpawnStatus,
        options: i32,
    ) -> Result<i32, Errno> {
        // SAFETY: the status is writable.
        let got = unsafe { libc::waitpid(pid, &mut status.value, options) };
        eprintln!(
            "child ended with {} and signal {}",
            status.value >> 8 & 255,
            status.value & 127
        );
        if got < 0 {
            Err(Errno {
                code: crate::threads::translated::os::errno(0),
            })
        } else {
            Ok(got)
        }
    }
    pub fn alarm(seconds: u32) -> u32 {
        // SAFETY: takes a number.
        unsafe { libc::alarm(seconds) }
    }
    pub fn exit_now(code: i32) {
        // SAFETY: ends the process.
        unsafe { libc::_exit(code) }
    }
}
/// `std.sys.Poll`: the wait tells the translated pool, as Blood's does, and not the hand-written one of heme-rt.
pub mod poll {
    pub use crate::sys::poll::{Live, close, open};
    use crate::sys::{IoError, PollEvent, Poller};
    pub fn wait(
        p: &mut Poller,
        out: &mut Vec<PollEvent>,
        timeout_ns: Option<u64>,
    ) -> Result<u64, IoError> {
        let token = crate::threads::translated::enter_blocking(
            crate::threads::translated::BlockKind::Syscall,
        );
        let r = crate::sys::poll::wait(p, out, timeout_ns);
        crate::threads::translated::exit_blocking(token);
        r
    }
}
pub mod cgroup_fifo_sys {
    use crate::os::Errno;
    pub fn mkfifo(path: &str, mode: u32) -> Result<i32, Errno> {
        let path = std::ffi::CString::new(path).unwrap();
        // SAFETY: the path ends with a zero.
        if unsafe { libc::mkfifo(path.as_ptr(), mode as libc::mode_t) } == 0 {
            Ok(0)
        } else {
            Err(Errno {
                code: crate::threads::translated::os::errno(0),
            })
        }
    }
}

pub fn eprint(text: &str) {
    eprint!("{text}");
}
/// A job as Blood's compiler hands it to `pool_fork_id`. The test keeps what it borrows until the scope has closed.
/// The words of an environment are copied as numbers, so it holds the address of the closure and not its references.
fn job_of<F: FnMut()>(run: F) -> crate::threads::translated::JobParts {
    let at = Box::into_raw(Box::new(run)).expose_provenance();
    let again = move || {
        // SAFETY: the closure above, which is never freed, and each job runs once.
        unsafe { (*std::ptr::with_exposed_provenance_mut::<F>(at))() }
    };
    let (code, env, pay) = crate::threads::translated::os::parts(Box::leak(Box::new(again)));
    crate::threads::translated::JobParts { code, env, pay }
}
pub(crate) fn pool_fork_id<'a>(
    frame: &crate::threads::translated::ScopeFrame,
    run: impl FnMut() + 'a,
) -> u64 {
    crate::threads::translated::pool_fork_id(frame, job_of(run))
}
pub(crate) fn blocking_fork_id<'a>(
    frame: &crate::threads::translated::ScopeFrame,
    run: impl FnMut() + 'a,
) -> u64 {
    crate::threads::translated::blocking_fork_id(frame, job_of(run))
}
