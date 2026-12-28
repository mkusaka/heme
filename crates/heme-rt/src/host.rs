//! The calls of the system that a translated program makes itself, one by one, under the names that they have in `raw`. `raw`
//! holds many more, and some of them take an address as a number.
//!
//! What asks something of its caller that the types do not say is an `unsafe fn`.
use crate::Errno;

/// Whether `std.sys.Fs` reaches the files of the system. A layer in front of it, such as `rt::MemFs`, has none that can be mapped.
pub fn fs_is_system() -> bool {
    crate::sys::FS.active().is_none()
}

/// `std.os`.
pub mod os {
    /// `std.os.UnameSys`.
    pub mod uname_sys {
        pub use crate::raw::os::uname_sys::uname;
    }
    /// `std.os.Libc`.
    pub mod libc {
        use super::super::*;
        pub use crate::raw::os::libc::{fstat, open, poll, read, write};

        /// `fcntl` with a command that takes an integer or nothing.
        ///
        /// # Panics
        ///
        /// If the command takes an address, which is not for a safe function.
        pub fn fcntl(fd: i32, cmd: i32, arg: i32) -> Result<i32, Errno> {
            use ::libc::{F_DUPFD, F_DUPFD_CLOEXEC, F_GETFD, F_GETFL, F_SETFD, F_SETFL};
            // The size of the buffer of a pipe is a number.
            #[cfg(target_os = "linux")]
            let pipe_size = [::libc::F_SETPIPE_SZ, ::libc::F_GETPIPE_SZ].contains(&cmd);
            #[cfg(not(target_os = "linux"))]
            let pipe_size = false;
            assert!(
                pipe_size
                    || [F_DUPFD, F_DUPFD_CLOEXEC, F_GETFD, F_GETFL, F_SETFD, F_SETFL]
                        .contains(&cmd),
                "fcntl: command {cmd} may take an address"
            );
            crate::raw::os::libc::fcntl(fd, cmd, arg)
        }
        /// A question about a terminal, or a change of it. `value` is what the request reads and writes.
        ///
        /// # Panics
        ///
        /// If the request is not one of a terminal whose value is plain numbers.
        pub fn ioctl(fd: i32, request: u64, value: &mut crate::SockValue) -> Result<i32, Errno> {
            const TIOCLINUX: u64 = 0x541c;
            const TIOCSSERIAL: u64 = 0x541f;
            let of_terminal = matches!((request >> 8) as u8, b't' | b'T');
            assert!(
                of_terminal && ![TIOCLINUX, TIOCSSERIAL].contains(&request),
                "ioctl: request {request:#x} may take an address"
            );
            crate::raw::os::libc::ioctl(fd, request, value)
        }
        /// Opens the file with this name. It allocates nothing and takes no lock: the child of a `fork` may call it.
        ///
        /// # Panics
        ///
        /// If `path` is not a C string that `heme-rt` made and keeps until the process ends, from `CStr::from_bytes`,
        /// `CStr::from_str` or [`crate::cstr_literal`].
        pub fn open_cstr(path: crate::CStr, flags: i32, mode: u32) -> Result<i32, Errno> {
            assert!(
                crate::ffi::is_kept(path),
                "open: not a C string that is kept"
            );
            crate::raw::os::libc::open_cstr(path, flags, mode)
        }
    }
}
/// `std.sys`.
pub mod sys {
    /// `std.sys.FsSys`.
    pub mod fs_sys {
        pub use crate::raw::sys::fs_sys::readlink;
    }
    /// `std.sys.SleepSys`.
    pub mod sleep_sys {
        pub use crate::raw::sys::sleep_sys::usleep;
    }
    /// `std.sys.ProcSys`.
    pub mod proc_sys {
        use super::super::*;
        pub use crate::raw::sys::proc_sys::actions_init;
        pub use crate::raw::sys::proc_sys::{_exit, kill, pipe, pipe2, sigmask, wait};
        /// What the child opens as `fd`.
        ///
        /// # Safety
        ///
        /// `actions` is what [`actions_init`] or a later one of these calls left. Neither it nor a copy of it is used after
        /// [`actions_destroy`].
        pub unsafe fn actions_open(
            actions: &mut crate::SpawnActions,
            fd: i32,
            path: &str,
            flags: i32,
            mode: u16,
        ) -> i32 {
            crate::raw::sys::proc_sys::actions_open(actions, fd, path, flags, mode)
        }
        /// The child gets `from` as `to`.
        ///
        /// # Safety
        ///
        /// `actions` is what [`actions_init`] or a later one of these calls left. Neither it nor a copy of it is used after
        /// [`actions_destroy`].
        pub unsafe fn actions_dup(actions: &mut crate::SpawnActions, from: i32, to: i32) -> i32 {
            crate::raw::sys::proc_sys::actions_dup(actions, from, to)
        }
        /// Where the child starts.
        ///
        /// # Safety
        ///
        /// `actions` is what [`actions_init`] or a later one of these calls left. Neither it nor a copy of it is used after
        /// [`actions_destroy`].
        pub unsafe fn actions_dir(actions: &mut crate::SpawnActions, path: &str) -> i32 {
            crate::sys::actions_dir(actions, path)
        }
        /// Gives back what the C library holds for `actions`.
        ///
        /// # Safety
        ///
        /// `actions` is what [`actions_init`] or a later one of these calls left. Neither it nor a copy of it is used after
        /// [`actions_destroy`].
        pub unsafe fn actions_destroy(actions: &mut crate::SpawnActions) -> i32 {
            crate::raw::sys::proc_sys::actions_destroy(actions)
        }
        pub use crate::raw::sys::proc_sys::attrs_init;
        /// What the start of the child does besides `actions`: `POSIX_SPAWN_*`.
        ///
        /// # Safety
        ///
        /// `attrs` is what [`attrs_init`] or [`attrs_flags`] left. Neither it nor a copy of it is used after [`attrs_destroy`].
        pub unsafe fn attrs_flags(attrs: &mut crate::SpawnAttrs, flags: i16) -> i32 {
            crate::raw::sys::proc_sys::attrs_flags(attrs, flags)
        }
        /// Gives back what the C library holds for `attrs`.
        ///
        /// # Safety
        ///
        /// `attrs` is what [`attrs_init`] or [`attrs_flags`] left. Neither it nor a copy of it is used after [`attrs_destroy`].
        pub unsafe fn attrs_destroy(attrs: &mut crate::SpawnAttrs) -> i32 {
            crate::raw::sys::proc_sys::attrs_destroy(attrs)
        }
        /// Starts a process.
        ///
        /// # Safety
        ///
        /// `actions` is `None` or what [`actions_init`] or one of the calls after it left, and [`actions_destroy`] has not had it.
        /// `attrs` is `None` or what [`attrs_init`] or [`attrs_flags`] left, and [`attrs_destroy`] has not had it.
        pub unsafe fn spawn_attrs(
            pid: &mut crate::SpawnPid,
            path: &str,
            actions: Option<crate::SpawnActions>,
            attrs: Option<crate::SpawnAttrs>,
            argv: &[crate::Str],
            envp: &[crate::Str],
        ) -> Result<i32, Errno> {
            crate::raw::sys::proc_sys::spawn_attrs(pid, path, actions, attrs, argv, envp)
        }
        use crate::{DarwinSigaction, LinuxSigaction};

        /// Gives a signal its default effect (0) or none (1). The answer is what it had before.
        ///
        /// # Panics
        ///
        /// If `handler` is anything else, which would be the address of a function.
        pub fn signal(sig: i32, handler: u64) -> u64 {
            assert!(handler <= 1, "a handler needs `sigaction`");
            crate::raw::sys::proc_sys::signal(sig, handler)
        }
        /// `sigaction` of macOS. Anywhere else it fails with `ENOSYS`.
        ///
        /// # Safety
        ///
        /// The handler in `act` is 0, 1, an answer of an earlier call, or the address of an `extern "C"` function that takes the
        /// number of the signal and only does what a handler may.
        pub unsafe fn darwin_sigaction(
            sig: i32,
            act: Option<DarwinSigaction>,
            old: &mut DarwinSigaction,
        ) -> Result<i32, Errno> {
            crate::raw::sys::proc_sys::darwin_sigaction(sig, act, old)
        }
        /// `sigaction` of Linux. Anywhere else it fails with `ENOSYS`.
        ///
        /// # Safety
        ///
        /// As for [`darwin_sigaction`].
        pub unsafe fn linux_sigaction(
            sig: i32,
            act: Option<LinuxSigaction>,
            old: &mut LinuxSigaction,
        ) -> Result<i32, Errno> {
            crate::raw::sys::proc_sys::linux_sigaction(sig, act, old)
        }
    }
}
/// `std.rt.term_exit`.
pub mod term_exit {
    /// Wakes the thread that waits for the terminal, when `generation` is the one that it was told. 0 when nobody waits.
    pub fn th_wake(generation: u64) -> i32 {
        crate::term_exit::th_wake(generation)
    }
}
/// `std.test`.
pub mod test {
    /// `std.test.TrapChild`: what ends the process runs in a child.
    pub mod trap_child {
        use super::super::*;
        pub use crate::raw::test::trap_child::{alarm, dup2, pipe, wait};

        /// Splits the process.
        ///
        /// # Safety
        ///
        /// If the process has other threads, the child only does what a signal handler may, until it ends.
        pub unsafe fn fork() -> Result<i32, Errno> {
            crate::raw::test::trap_child::fork()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[should_panic = "may take an address"]
    fn fcntl_refuses_commands_that_take_an_address() {
        assert!(os::libc::fcntl(1, ::libc::F_GETFL, 0).is_ok());
        let _ = os::libc::fcntl(1, ::libc::F_GETLK, 1);
    }
    #[test]
    #[should_panic = "may take an address"]
    fn ioctl_refuses_requests_that_hold_an_address() {
        let mut value = crate::SockValue { bytes: [0; 128] };
        let _ = os::libc::ioctl(-1, 0x541c, &mut value);
    }
    #[test]
    #[should_panic = "a handler needs `sigaction`"]
    fn signal_takes_no_address() {
        sys::proc_sys::signal(::libc::SIGUSR1, 0x1234_5678);
    }
}
