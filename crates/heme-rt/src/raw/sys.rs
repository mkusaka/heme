//! `std.sys`: files, streams, terminals and processes.
use super::{done, done_long, last_errno, missing, stat_words, with_c_string};
use crate::{CStat, DirSeek, Errno};

use std::ffi::c_char;

type Got<T> = Result<T, Errno>;

pub mod sleep_sys {
    pub fn usleep(us: i32) -> i32 {
        // SAFETY: the call takes an integer.
        unsafe { libc::usleep(us as libc::useconds_t) }
    }
}

pub mod zone_sys {
    use crate::CTm;

    /// The date of `t` in the local zone. 0 when there is none.
    pub fn localtime_r(t: &mut i64, tm: &mut CTm) -> i64 {
        const { assert!(size_of::<libc::tm>() == size_of::<CTm>()) };
        const { assert!(align_of::<libc::tm>() <= align_of::<CTm>()) };
        let secs = *t as libc::time_t;
        // SAFETY: `secs` is readable, and `tm` is writable for as many bytes as a `tm` of C has,
        // which holds integers and a pointer that nobody follows.
        let got = unsafe { libc::localtime_r(&secs, std::ptr::from_mut(tm).cast()) };
        i64::from(!got.is_null())
    }
}

pub mod fs_sys {
    use super::*;

    pub fn mkdir(path: &str, mode: u32) -> Got<i32> {
        with_c_string(path.as_bytes(), |p| {
            // SAFETY: `p` is a C string for the length of the call.
            done(unsafe { libc::mkdir(p, mode as libc::mode_t) })
        })
    }
    pub fn rmdir(path: &str) -> Got<i32> {
        // SAFETY: `p` is a C string for the length of the call.
        with_c_string(path.as_bytes(), |p| done(unsafe { libc::rmdir(p) }))
    }
    pub fn readlink(path: &str, buf: &mut [u8]) -> Got<i64> {
        with_c_string(path.as_bytes(), |p| {
            // SAFETY: `p` is a C string, and `buf` is writable for its whole length.
            done_long(unsafe { libc::readlink(p, buf.as_mut_ptr().cast(), buf.len()) })
        })
    }
    pub fn getpid() -> i32 {
        std::process::id() as i32
    }
    pub fn lstat(path: &str, st: &mut CStat) -> Got<i32> {
        with_c_string(path.as_bytes(), |p| {
            // SAFETY: `p` is a C string, and `at` is writable for a `stat`.
            stat_words(st, |at| unsafe { libc::lstat(p, at) })
        })
    }
    pub fn getdirentries(fd: i32, buf: &mut [u8], base: &mut DirSeek) -> Got<i64> {
        crate::raw::os::fd_at_sys::getdirentries(fd, buf, base)
    }
    /// 0 when it fails.
    pub fn getcwd(buf: &mut [u8]) -> u64 {
        // SAFETY: `buf` is writable for its whole length.
        unsafe { libc::getcwd(buf.as_mut_ptr().cast(), buf.len()) }.addr() as u64
    }
    pub fn link(from: &str, to: &str) -> Got<i32> {
        with_c_string(from.as_bytes(), |a| {
            // SAFETY: both are C strings for the length of the call.
            with_c_string(to.as_bytes(), |b| done(unsafe { libc::link(a, b) }))
        })
    }
    pub fn ftruncate(fd: i32, len: i64) -> Got<i32> {
        // SAFETY: the call takes integers.
        done(unsafe { libc::ftruncate(fd, len) })
    }
    #[cfg(target_os = "linux")]
    pub fn posix_fallocate(fd: i32, from: i64, len: i64) -> i32 {
        // SAFETY: the call takes integers.
        unsafe { libc::posix_fallocate(fd, from, len) }
    }
    #[cfg(not(target_os = "linux"))]
    pub fn posix_fallocate(_fd: i32, _from: i64, _len: i64) -> i32 {
        libc::ENOSYS
    }
    pub fn fchmod(fd: i32, mode: u32) -> Got<i32> {
        // SAFETY: the call takes integers.
        done(unsafe { libc::fchmod(fd, mode as libc::mode_t) })
    }
    #[cfg(target_os = "macos")]
    pub fn fclonefileat(src: i32, dir: i32, dst: &str, flags: u32) -> Got<i32> {
        with_c_string(dst.as_bytes(), |p| {
            // SAFETY: `p` is a C string for the length of the call.
            done(unsafe { libc::fclonefileat(src, dir, p, flags) })
        })
    }
    #[cfg(not(target_os = "macos"))]
    pub fn fclonefileat(_src: i32, _dir: i32, _dst: &str, _flags: u32) -> Got<i32> {
        missing()
    }
    #[cfg(target_os = "linux")]
    pub fn copy_file_range(
        from: i32,
        from_at: &mut i64,
        to: i32,
        to_at: &mut i64,
        len: u64,
        flags: u32,
    ) -> Got<i64> {
        // SAFETY: both positions are writable for the length of the call.
        done_long(unsafe { libc::copy_file_range(from, from_at, to, to_at, len as usize, flags) })
    }
    #[cfg(not(target_os = "linux"))]
    pub fn copy_file_range(
        _from: i32,
        _from_at: &mut i64,
        _to: i32,
        _to_at: &mut i64,
        _len: u64,
        _flags: u32,
    ) -> Got<i64> {
        missing()
    }
}

pub mod cwd_errno_sys {
    use crate::ffi::Ptr;

    #[cfg(target_os = "linux")]
    pub fn errno_location() -> Option<Ptr<i32>> {
        // SAFETY: the call answers the address of this thread's `errno`.
        Some(Ptr::of(unsafe { libc::__errno_location() }))
    }
    #[cfg(target_os = "macos")]
    pub fn darwin_error() -> Option<Ptr<i32>> {
        // SAFETY: the call answers the address of this thread's `errno`.
        Some(Ptr::of(unsafe { libc::__error() }))
    }
    #[cfg(not(target_os = "linux"))]
    pub fn errno_location() -> Option<Ptr<i32>> {
        None
    }
    #[cfg(not(target_os = "macos"))]
    pub fn darwin_error() -> Option<Ptr<i32>> {
        None
    }
}

pub mod stdio_sys {
    pub fn isatty(fd: i32) -> i32 {
        // SAFETY: the call takes an integer.
        unsafe { libc::isatty(fd) }
    }
}

pub(crate) mod tty_sys {
    use super::*;
    use crate::TtyMode;

    /// Blood keeps a `termios` as nine words, which are its 72 bytes on macOS and the 60 bytes on
    /// Linux.
    const _: () = assert!(
        size_of::<libc::termios>() <= size_of::<TtyMode>()
            && align_of::<libc::termios>() <= align_of::<TtyMode>()
    );

    pub fn tcgetattr(fd: i32, mode: &mut TtyMode) -> Got<i32> {
        let at = std::ptr::from_mut(mode).cast();
        // SAFETY: `at` is writable for the integers of a `termios`.
        done(unsafe { libc::tcgetattr(fd, at) })
    }
    pub fn tcsetattr(fd: i32, action: i32, mode: TtyMode) -> Got<i32> {
        let at = std::ptr::from_ref(&mode).cast();
        // SAFETY: `at` is readable for the integers of a `termios`.
        done(unsafe { libc::tcsetattr(fd, action, at) })
    }
    pub fn cfmakeraw(mode: &mut TtyMode) {
        // SAFETY: the words hold a `termios`, and only the call uses them.
        unsafe { libc::cfmakeraw(std::ptr::from_mut(mode).cast()) }
    }
}

/// The address of a set of signals, which Blood keeps as sixteen words.
fn set_of(set: &crate::SigSet) -> *const libc::sigset_t {
    const { assert!(size_of::<libc::sigset_t>() <= size_of::<crate::SigSet>()) };
    const { assert!(align_of::<libc::sigset_t>() <= align_of::<crate::SigSet>()) };
    std::ptr::from_ref(set).cast()
}
fn set_mut(set: &mut crate::SigSet) -> *mut libc::sigset_t {
    std::ptr::from_mut(set).cast()
}

pub(crate) mod tty_pipe_sys {
    use super::*;
    use crate::SigSet;

    pub fn pthread_sigmask(how: i32, set: SigSet, old: &mut SigSet) -> i32 {
        // SAFETY: both are live sets, and `old` is writable.
        unsafe { libc::pthread_sigmask(how, set_of(&set), set_mut(old)) }
    }
    pub fn sigpending(set: &mut SigSet) -> Got<i32> {
        // SAFETY: `set` is writable for a set.
        done(unsafe { libc::sigpending(set_mut(set)) })
    }
    /// `info` is 0: nobody asks what else is known about the signal.
    #[cfg(target_os = "linux")]
    pub fn sigtimedwait(set: SigSet, info: u64, timeout: crate::Timespec) -> Got<i32> {
        const { assert!(size_of::<libc::timespec>() == size_of::<crate::Timespec>()) };
        assert_eq!(info, 0);
        let at = std::ptr::from_ref(&timeout).cast();
        // SAFETY: the set and the time are live and readable. A null `info` is allowed.
        done(unsafe { libc::sigtimedwait(set_of(&set), std::ptr::null_mut(), at) })
    }
    #[cfg(not(target_os = "linux"))]
    pub fn sigtimedwait(_set: SigSet, _info: u64, _timeout: crate::Timespec) -> Got<i32> {
        missing()
    }
}

/// Calls `f` with the words of `list` as a C array of C strings that ends with a null.
fn with_c_list<R>(
    list: &[crate::Str],
    f: impl FnOnce(*const *mut c_char) -> Result<R, Errno>,
) -> Result<R, Errno> {
    let mut text = Vec::with_capacity(list.iter().map(|w| w.len() + 1).sum());
    let mut starts = Vec::with_capacity(list.len());
    for w in list {
        let w = crate::os_bytes(w);
        if w.contains(&0) {
            return Err(Errno { code: libc::EINVAL });
        }
        starts.push(text.len());
        text.extend_from_slice(&w);
        text.push(0);
    }
    let words = starts.iter().map(|s| text[*s..].as_ptr().cast_mut().cast());
    let at: Vec<*mut c_char> = words.chain([std::ptr::null_mut()]).collect();
    f(at.as_ptr())
}

pub mod proc_sys {
    use super::*;
    use crate::{
        DarwinSigaction, LinuxSigaction, PipePair, SigSet, SpawnActions, SpawnAttrs, SpawnPid,
        SpawnStatus, WaitSigInfo,
    };
    use libc::{posix_spawn_file_actions_t as ActionsT, posix_spawnattr_t as AttrsT};

    fn acts(actions: &mut SpawnActions) -> *mut ActionsT {
        const { assert!(size_of::<ActionsT>() <= size_of::<SpawnActions>()) };
        const { assert!(align_of::<ActionsT>() <= align_of::<SpawnActions>()) };
        std::ptr::from_mut(actions).cast()
    }
    fn attr(attrs: &mut SpawnAttrs) -> *mut AttrsT {
        const { assert!(size_of::<AttrsT>() <= size_of::<SpawnAttrs>()) };
        const { assert!(align_of::<AttrsT>() <= align_of::<SpawnAttrs>()) };
        std::ptr::from_mut(attrs).cast()
    }

    pub fn wait(pid: i32, status: &mut SpawnStatus, options: i32) -> Got<i32> {
        // SAFETY: `status` is one writable `int`.
        done(unsafe { libc::waitpid(pid, std::ptr::from_mut(status).cast(), options) })
    }
    // SAFETY of the functions for `SpawnActions` and `SpawnAttrs`: the words are writable and at
    // least as large as the value of the C library. Blood fills them by `_init` before any other
    // call, and gives them up by `_destroy`.
    pub fn actions_init(actions: &mut SpawnActions) -> i32 {
        // SAFETY: see above.
        unsafe { libc::posix_spawn_file_actions_init(acts(actions)) }
    }
    pub fn actions_destroy(actions: &mut SpawnActions) -> i32 {
        // SAFETY: see above.
        unsafe { libc::posix_spawn_file_actions_destroy(acts(actions)) }
    }
    pub fn actions_open(
        actions: &mut SpawnActions,
        fd: i32,
        path: &str,
        flags: i32,
        mode: u16,
    ) -> i32 {
        let got =
            with_c_string(path.as_bytes(), |p| {
                let mode = libc::mode_t::from(mode);
                // SAFETY: see above. The call copies the path.
                Ok(unsafe {
                    libc::posix_spawn_file_actions_addopen(acts(actions), fd, p, flags, mode)
                })
            });
        got.unwrap_or_else(|e| e.code)
    }
    pub fn actions_dup(actions: &mut SpawnActions, from: i32, to: i32) -> i32 {
        // SAFETY: see above.
        unsafe { libc::posix_spawn_file_actions_adddup2(acts(actions), from, to) }
    }
    /// The call is looked up while the program runs: an old C library lacks it.
    pub fn actions_dir(actions: &mut SpawnActions, path: &str) -> Got<i32> {
        type AddDir = unsafe extern "C" fn(*mut ActionsT, *const c_char) -> i32;
        // SAFETY: the name is a C string.
        let at = unsafe {
            libc::dlsym(
                libc::RTLD_DEFAULT,
                c"posix_spawn_file_actions_addchdir_np".as_ptr(),
            )
        };
        if at.is_null() {
            return missing();
        }
        // SAFETY: the function of this name has this type.
        let add = unsafe { std::mem::transmute::<*mut libc::c_void, AddDir>(at) };
        // SAFETY: see above. The call copies the path.
        with_c_string(path.as_bytes(), |p| done(unsafe { add(acts(actions), p) }))
    }
    fn pair(fds: &mut PipePair) -> *mut i32 {
        const { assert!(size_of::<PipePair>() == 8) };
        std::ptr::from_mut(fds).cast()
    }
    pub fn pipe(fds: &mut PipePair) -> Got<i32> {
        // SAFETY: `fds` is two writable `int`s.
        done(unsafe { libc::pipe(pair(fds)) })
    }
    #[cfg(target_os = "linux")]
    pub fn pipe2(fds: &mut PipePair, flags: i32) -> Got<i32> {
        // SAFETY: `fds` is two writable `int`s.
        done(unsafe { libc::pipe2(pair(fds), flags) })
    }
    #[cfg(not(target_os = "linux"))]
    pub fn pipe2(_fds: &mut PipePair, _flags: i32) -> Got<i32> {
        missing()
    }
    pub fn kill(pid: i32, sig: i32) -> i32 {
        // SAFETY: the call takes integers.
        unsafe { libc::kill(pid, sig) }
    }
    pub fn send_signal(pid: i32, sig: i32) -> Got<i32> {
        done(kill(pid, sig))
    }
    /// `handler` is 0 for the default, 1 for nothing, or an answer of an earlier call.
    pub fn signal(sig: i32, handler: u64) -> u64 {
        // SAFETY: see above: such a value is a disposition that the process may have.
        unsafe { libc::signal(sig, handler as libc::sighandler_t) as u64 }
    }
    // SAFETY of the two `sigaction`s: the handler is 0, 1, or the address of a handler that was
    // installed before or that Blood took from a function of this program.
    #[cfg(target_os = "macos")]
    pub fn darwin_sigaction(
        sig: i32,
        act: Option<DarwinSigaction>,
        old: &mut DarwinSigaction,
    ) -> Got<i32> {
        const { assert!(size_of::<DarwinSigaction>() == size_of::<libc::sigaction>()) };
        let act = act.as_ref().map_or(std::ptr::null(), std::ptr::from_ref);
        // SAFETY: see above. The layouts are the same.
        done(unsafe { libc::sigaction(sig, act.cast(), std::ptr::from_mut(old).cast()) })
    }
    #[cfg(not(target_os = "macos"))]
    pub fn darwin_sigaction(
        _sig: i32,
        _act: Option<DarwinSigaction>,
        _old: &mut DarwinSigaction,
    ) -> Got<i32> {
        missing()
    }
    #[cfg(target_os = "linux")]
    pub fn linux_sigaction(
        sig: i32,
        act: Option<LinuxSigaction>,
        old: &mut LinuxSigaction,
    ) -> Got<i32> {
        const { assert!(size_of::<LinuxSigaction>() == size_of::<libc::sigaction>()) };
        let act = act.as_ref().map_or(std::ptr::null(), std::ptr::from_ref);
        // SAFETY: see above. The layouts are the same.
        done(unsafe { libc::sigaction(sig, act.cast(), std::ptr::from_mut(old).cast()) })
    }
    #[cfg(not(target_os = "linux"))]
    pub fn linux_sigaction(
        _sig: i32,
        _act: Option<LinuxSigaction>,
        _old: &mut LinuxSigaction,
    ) -> Got<i32> {
        missing()
    }
    /// It does not return. Its type does not say so, as in Blood, whose callers go on in the text.
    pub fn _exit(status: i32) {
        // SAFETY: the process ends without running anything of it.
        unsafe { libc::_exit(status) }
    }
    pub fn spawn_attrs(
        pid: &mut SpawnPid,
        path: &str,
        actions: Option<SpawnActions>,
        attrs: Option<SpawnAttrs>,
        argv: &[crate::Str],
        envp: &[crate::Str],
    ) -> Got<i32> {
        let actions = actions
            .as_ref()
            .map_or(std::ptr::null(), std::ptr::from_ref);
        let attrs = attrs.as_ref().map_or(std::ptr::null(), std::ptr::from_ref);
        let pid = std::ptr::from_mut(pid).cast();
        with_c_string(&crate::os_bytes(path), |p| {
            with_c_list(argv, |argv| {
                with_c_list(envp, |envp| {
                    // SAFETY: the lists and texts live through the call, which only reads them.
                    // The actions and attributes were filled by their `_init`.
                    let code = unsafe {
                        libc::posix_spawnp(pid, p, actions.cast(), attrs.cast(), argv, envp)
                    };
                    if code == -1 {
                        Err(last_errno())
                    } else {
                        Ok(code)
                    }
                })
            })
        })
    }
    pub fn attrs_init(attrs: &mut SpawnAttrs) -> i32 {
        // SAFETY: see above.
        unsafe { libc::posix_spawnattr_init(attr(attrs)) }
    }
    pub fn attrs_destroy(attrs: &mut SpawnAttrs) -> i32 {
        // SAFETY: see above.
        unsafe { libc::posix_spawnattr_destroy(attr(attrs)) }
    }
    pub fn attrs_flags(attrs: &mut SpawnAttrs, flags: i16) -> i32 {
        // SAFETY: see above.
        unsafe { libc::posix_spawnattr_setflags(attr(attrs), flags) }
    }
    pub fn attrs_pgroup(attrs: &mut SpawnAttrs, group: i32) -> i32 {
        // SAFETY: see above.
        unsafe { libc::posix_spawnattr_setpgroup(attr(attrs), group) }
    }
    pub fn attrs_sigmask(attrs: &mut SpawnAttrs, mask: &mut SigSet) -> i32 {
        // SAFETY: see above. `mask` is a live set.
        unsafe { libc::posix_spawnattr_setsigmask(attr(attrs), set_of(mask)) }
    }
    pub fn attrs_sigdefault(attrs: &mut SpawnAttrs, set: &mut SigSet) -> i32 {
        // SAFETY: see above. `set` is a live set.
        unsafe { libc::posix_spawnattr_setsigdefault(attr(attrs), set_of(set)) }
    }
    pub fn sigmask(how: i32, set: &mut SigSet, old: &mut SigSet) -> i32 {
        // SAFETY: both are live sets, and `old` is writable.
        unsafe { libc::sigprocmask(how, set_of(set), set_mut(old)) }
    }
    pub fn waitid(kind: i32, id: u32, info: &mut WaitSigInfo, options: i32) -> Got<i32> {
        const { assert!(size_of::<libc::siginfo_t>() <= size_of::<WaitSigInfo>()) };
        const { assert!(align_of::<libc::siginfo_t>() <= align_of::<WaitSigInfo>()) };
        let at = std::ptr::from_mut(info).cast();
        // SAFETY: `at` is writable for a `siginfo_t`.
        done(unsafe { libc::waitid(kind as libc::idtype_t, id as libc::id_t, at, options) })
    }
    pub fn sigpending(set: &mut SigSet) -> i32 {
        // SAFETY: `set` is writable for a set.
        unsafe { libc::sigpending(set_mut(set)) }
    }
}

pub(crate) mod pidfd_sys {
    use super::*;

    #[cfg(target_os = "linux")]
    pub fn pidfd_open(nr: i64, pid: i64, flags: i64) -> Got<i64> {
        // SAFETY: the call takes integers.
        done_long(unsafe { libc::syscall(nr as libc::c_long, pid, flags) } as isize)
    }
    #[cfg(not(target_os = "linux"))]
    pub fn pidfd_open(_nr: i64, _pid: i64, _flags: i64) -> Got<i64> {
        missing()
    }
}

/// The cell of each thread that `std.sys` tells threads apart by, for signals on Linux. The value
/// is a number, never an address.
pub(crate) mod linux_sig_pthread {
    use crate::{CFn, LinuxSigTlsVal};

    pub fn key_create(key: &mut u32, dtor: CFn<u64>) -> i32 {
        let mut made: libc::pthread_key_t = 0;
        assert_eq!(dtor.addr, super::linux_sig_pthread_sym::dtor().addr);
        // SAFETY: `made` is writable, and the function takes the value of the cell.
        let rc = unsafe { libc::pthread_key_create(&mut made, Some(super::end_of_thread)) };
        #[allow(clippy::unnecessary_cast, reason = "the size differs by system")]
        if rc == 0 {
            *key = made as u32;
        }
        rc
    }
    pub fn getspecific(key: u32) -> Option<LinuxSigTlsVal> {
        // SAFETY: the caller made the key.
        let at = unsafe { libc::pthread_getspecific(key as libc::pthread_key_t) };
        (!at.is_null()).then(|| LinuxSigTlsVal::Raw(at.addr() as u64))
    }
    pub fn setspecific(key: u32, value: Option<LinuxSigTlsVal>) -> i32 {
        let addr = value.map_or(0, |LinuxSigTlsVal::Raw(addr)| addr);
        let at = std::ptr::without_provenance::<libc::c_void>(addr as usize);
        // SAFETY: the caller made the key. The value is only a number.
        unsafe { libc::pthread_setspecific(key as libc::pthread_key_t, at) }
    }
}

/// What the system calls with the value of the cell when a thread ends.
extern "C" fn end_of_thread(value: *mut libc::c_void) {
    crate::made::sys::linux_sig_tls_dtor(value.addr() as u64);
}

pub(crate) mod linux_sig_pthread_sym {
    pub fn dtor() -> crate::CFn<u64> {
        let addr = super::end_of_thread as *const () as u64;
        // SAFETY: a `CFn` is the address of a function, and has no other field with a size.
        unsafe { std::mem::transmute::<u64, crate::CFn<u64>>(addr) }
    }
}

/// `getenv`, whose answer is only read before anything changes the environment.
pub(crate) mod env_raw_sys {
    use crate::{CStr, EnvKeyPtr};

    pub fn getenv_raw(name: EnvKeyPtr) -> Option<CStr> {
        let name = std::ptr::with_exposed_provenance(name.addr as usize);
        // SAFETY: the caller has just written a C string there.
        let at = unsafe { libc::getenv(name) };
        (!at.is_null()).then(|| CStr::Raw(at.expose_provenance() as u64))
    }
}

pub(crate) mod linux_chdir_sys {
    use super::*;
    use crate::SpawnActions;

    pub fn dlsym(handle: u64, name: &str) -> u64 {
        let handle = std::ptr::with_exposed_provenance_mut(handle as usize);
        let at = with_c_string(name.as_bytes(), |name| {
            // SAFETY: `name` is a C string, and the handle is one that `dlopen` made or 0.
            Ok(unsafe { libc::dlsym(handle, name) }.expose_provenance() as u64)
        });
        at.unwrap_or(0)
    }
    /// Calls `posix_spawn_file_actions_addchdir_np`, whose address `dlsym` said.
    pub fn addchdir(at: u64, actions: &mut SpawnActions, path: &str) -> i32 {
        type AddDir = unsafe extern "C" fn(*mut SpawnActions, *const c_char) -> i32;
        assert_ne!(at, 0);
        let at = std::ptr::with_exposed_provenance::<()>(at as usize);
        // SAFETY: `at` is the address of the function of this type.
        let add = unsafe { std::mem::transmute::<*const (), AddDir>(at) };
        // SAFETY: Blood has initialized `actions`, and the call copies the path.
        let got = with_c_string(path.as_bytes(), |p| Ok(unsafe { add(actions, p) }));
        got.unwrap_or_else(|e| e.code)
    }
}

/// The calls of a child between `fork` and `execve`. They allocate nothing and take no locks. A
/// `ForkPtr` is the address of memory that the parent prepared.
pub(crate) mod linux_fork_sys {
    use crate::{ForkPtr, SigSet, SpawnStatus};

    fn at<T>(p: ForkPtr) -> *mut T {
        std::ptr::with_exposed_provenance_mut(p.addr as usize)
    }
    pub fn fork() -> i32 {
        // SAFETY: the child only calls the functions of this module until it is another program.
        unsafe { libc::fork() }
    }
    pub fn dup2(from: i32, to: i32) -> i32 {
        // SAFETY: the call takes integers.
        unsafe { libc::dup2(from, to) }
    }
    pub fn fcntl(fd: i32, cmd: i32, arg: i32) -> i32 {
        // SAFETY: std only uses this for commands that take an integer.
        unsafe { libc::fcntl(fd, cmd, arg) }
    }
    pub fn close(fd: i32) -> i32 {
        // SAFETY: the call takes an integer.
        unsafe { libc::close(fd) }
    }
    pub fn chdir(path: ForkPtr) -> i32 {
        // SAFETY: `path` is a C string of the parent.
        unsafe { libc::chdir(at(path)) }
    }
    pub fn setsid() -> i32 {
        // SAFETY: the call takes nothing.
        unsafe { libc::setsid() }
    }
    pub fn setpgid(pid: i32, group: i32) -> i32 {
        // SAFETY: the call takes integers.
        unsafe { libc::setpgid(pid, group) }
    }
    pub fn sigprocmask(how: i32, set: SigSet, old: &mut SigSet) -> i32 {
        // SAFETY: both are live sets, and `old` is writable.
        unsafe { libc::sigprocmask(how, super::set_of(&set), super::set_mut(old)) }
    }
    pub fn execve(path: ForkPtr, argv: ForkPtr, envp: ForkPtr) -> i32 {
        // SAFETY: the path is a C string and the lists end with a null, all made by the parent.
        unsafe { libc::execve(at(path), at::<*const _>(argv), at::<*const _>(envp)) }
    }
    pub fn write(fd: i32, buf: ForkPtr, count: u64) -> i64 {
        // SAFETY: `buf` has `count` bytes on the stack of the caller.
        unsafe { libc::write(fd, at(buf), count as usize) as i64 }
    }
    pub fn read(fd: i32, buf: ForkPtr, count: u64) -> i64 {
        // SAFETY: `buf` has room for `count` bytes on the stack of the caller.
        unsafe { libc::read(fd, at(buf), count as usize) as i64 }
    }
    pub fn waitpid(pid: i32, status: &mut SpawnStatus, options: i32) -> i32 {
        // SAFETY: `status` is one writable `int`.
        unsafe { libc::waitpid(pid, std::ptr::from_mut(status).cast(), options) }
    }
    pub fn kill(pid: i32, signal: i32) -> i32 {
        // SAFETY: the call takes integers.
        unsafe { libc::kill(pid, signal) }
    }
    pub fn errno_location() -> Option<ForkPtr> {
        let addr = crate::term_exit::errno_ptr().expose_provenance() as u64;
        Some(ForkPtr { addr })
    }
    pub fn exit_now(code: i32) -> ! {
        // SAFETY: the process ends without running anything of it.
        unsafe { libc::_exit(code) }
    }
}

pub mod unix_sys {
    pub fn geteuid() -> u32 {
        // SAFETY: the call takes nothing.
        unsafe { libc::geteuid() }
    }
}

/// The pipe of the tests of `std.io`.
#[cfg(test)]
pub(crate) mod io_test_pipe_sys {
    pub fn pipe(fds: &mut crate::PipePair) -> super::Got<i32> {
        super::proc_sys::pipe(fds)
    }
}

// ---- what the tests of std declare for themselves ----

/// Calls that several tests declare under names of their own. The tests of programs use some of them.
pub(crate) mod test_calls {
    use super::*;
    use crate::{PipePair, SpawnStatus};

    #[cfg(test)]
    fn with_path(path: &str, f: impl FnOnce(*const c_char) -> i32) -> Got<i32> {
        with_c_string(path.as_bytes(), |p| done(f(p)))
    }
    pub fn pipe(fds: &mut PipePair) -> Got<i32> {
        super::proc_sys::pipe(fds)
    }
    #[cfg(test)]
    pub fn dup(fd: i32) -> Got<i32> {
        // SAFETY: the call takes an integer.
        done(unsafe { libc::dup(fd) })
    }
    pub fn dup2(from: i32, to: i32) -> Got<i32> {
        // SAFETY: the call takes integers.
        done(unsafe { libc::dup2(from, to) })
    }
    #[cfg(test)]
    pub fn lseek(fd: i32, offset: i64, whence: i32) -> Got<i64> {
        // SAFETY: the call takes integers.
        done_long(unsafe { libc::lseek(fd, offset, whence) } as isize)
    }
    #[cfg(test)]
    pub fn ftruncate(fd: i32, len: i64) -> Got<i32> {
        super::fs_sys::ftruncate(fd, len)
    }
    #[cfg(test)]
    pub fn chmod(path: &str, mode: u32) -> Got<i32> {
        // SAFETY: `p` is a C string for the length of the call.
        with_path(path, |p| unsafe { libc::chmod(p, mode as libc::mode_t) })
    }
    #[cfg(test)]
    pub fn mkfifo(path: &str, mode: u32) -> Got<i32> {
        // SAFETY: `p` is a C string for the length of the call.
        with_path(path, |p| unsafe { libc::mkfifo(p, mode as libc::mode_t) })
    }
    #[cfg(test)]
    pub fn symlink(target: &str, link: &str) -> Got<i32> {
        with_c_string(target.as_bytes(), |a| {
            // SAFETY: both are C strings for the length of the call.
            with_path(link, |b| unsafe { libc::symlink(a, b) })
        })
    }
    #[cfg(test)]
    pub fn umask(mask: u32) -> u32 {
        // SAFETY: the call takes an integer.
        u32::from(unsafe { libc::umask(mask as libc::mode_t) })
    }
    pub fn fork() -> i32 {
        // SAFETY: the child of a test only does what Blood's child does, and ends by `_exit`.
        unsafe { libc::fork() }
    }
    #[cfg(test)]
    pub fn close(fd: i32) -> i32 {
        // SAFETY: the call takes an integer.
        unsafe { libc::close(fd) }
    }
    pub fn wait(pid: i32, status: &mut SpawnStatus, options: i32) -> Got<i32> {
        super::proc_sys::wait(pid, status, options)
    }
    pub fn alarm(seconds: u32) -> u32 {
        // SAFETY: the call takes an integer.
        unsafe { libc::alarm(seconds) }
    }
    #[cfg(test)]
    pub fn unsetenv(name: &str) -> i32 {
        let got = with_c_string(name.as_bytes(), |name| {
            // SAFETY: the name is a C string. Only the child of a `fork` calls this.
            done(unsafe { libc::unsetenv(name) })
        });
        got.unwrap_or(-1)
    }
    #[cfg(test)]
    pub fn setenv(name: &str, value: &str, overwrite: i32) -> i32 {
        let got = with_c_string(name.as_bytes(), |name| {
            with_c_string(&crate::os_bytes(value), |value| {
                // SAFETY: both are C strings. Only the child of a `fork` calls this.
                done(unsafe { libc::setenv(name, value, overwrite) })
            })
        });
        got.unwrap_or(-1)
    }
}
#[cfg(test)]
pub(crate) mod fs_pipe_sys {
    use super::test_calls as t;
    pub fn pipe(fds: &mut crate::PipePair) -> super::Got<i32> {
        t::pipe(fds)
    }
    pub fn dup(fd: i32) -> super::Got<i32> {
        t::dup(fd)
    }
    pub fn dup2(from: i32, to: i32) -> super::Got<i32> {
        t::dup2(from, to)
    }
    pub fn lseek(fd: i32, offset: i64, whence: i32) -> super::Got<i64> {
        t::lseek(fd, offset, whence)
    }
    pub fn ftruncate(fd: i32, len: i64) -> super::Got<i32> {
        t::ftruncate(fd, len)
    }
    pub fn chmod(path: &str, mode: u32) -> super::Got<i32> {
        t::chmod(path, mode)
    }
    pub fn symlink(target: &str, link: &str) -> super::Got<i32> {
        t::symlink(target, link)
    }
    pub fn mkfifo(path: &str, mode: u32) -> super::Got<i32> {
        t::mkfifo(path, mode)
    }
    pub fn umask(mask: u32) -> u32 {
        t::umask(mask)
    }
}
#[cfg(test)]
pub(crate) mod posix_fifo {
    pub fn mkfifo(path: &str, mode: u32) -> super::Got<i32> {
        super::test_calls::mkfifo(path, mode)
    }
}
#[cfg(test)]
pub(crate) mod fd_test_pipe_sys {
    pub fn pipe(fds: &mut crate::PipePair) -> super::Got<i32> {
        super::test_calls::pipe(fds)
    }
}
#[cfg(test)]
pub(crate) mod umask_sys {
    pub fn umask(mask: u32) -> u32 {
        super::test_calls::umask(mask)
    }
}
#[cfg(test)]
pub(crate) mod tree_probe_sys {
    use super::test_calls as t;
    pub fn fork() -> i32 {
        t::fork()
    }
    pub fn close(fd: i32) -> i32 {
        t::close(fd)
    }
    pub fn waitpid(pid: i32, status: &mut crate::SpawnStatus, options: i32) -> i32 {
        t::wait(pid, status, options).unwrap_or(-1)
    }
    pub fn alarm(seconds: u32) -> u32 {
        t::alarm(seconds)
    }
    pub fn setenv(name: &str, value: &str, overwrite: i32) -> i32 {
        t::setenv(name, value, overwrite)
    }
}
#[cfg(test)]
pub(crate) mod sigpipe_fork_child {
    use super::test_calls as t;
    pub fn fork() -> i32 {
        t::fork()
    }
    pub fn waitpid(pid: i32, status: &mut crate::SpawnStatus, options: i32) -> super::Got<i32> {
        t::wait(pid, status, options)
    }
    pub fn alarm(seconds: u32) -> u32 {
        t::alarm(seconds)
    }
}
#[cfg(test)]
pub(crate) mod sparse_seek_sys {
    use super::test_calls as t;
    pub fn ftruncate(fd: i32, len: i64) -> super::Got<i32> {
        t::ftruncate(fd, len)
    }
    pub fn lseek(fd: i32, offset: i64, whence: i32) -> super::Got<i64> {
        t::lseek(fd, offset, whence)
    }
    pub fn dup2(from: i32, to: i32) -> super::Got<i32> {
        t::dup2(from, to)
    }
    pub fn dup(fd: i32) -> super::Got<i32> {
        t::dup(fd)
    }
}
#[cfg(test)]
pub(crate) mod pipe_sys {
    use super::test_calls as t;
    pub fn pipe(fds: &mut crate::PipePair) -> super::Got<i32> {
        t::pipe(fds)
    }
}
#[cfg(test)]
pub(crate) mod tty_test_pipe_sys {
    use super::test_calls as t;
    pub fn pipe(fds: &mut crate::PipePair) -> super::Got<i32> {
        t::pipe(fds)
    }
}
#[cfg(test)]
pub(crate) mod snapshot_env_test_sys {
    use super::test_calls as t;
    pub fn setenv(name: &str, value: &str, overwrite: i32) -> i32 {
        t::setenv(name, value, overwrite)
    }
    pub fn unsetenv(name: &str) -> i32 {
        t::unsetenv(name)
    }
}
#[cfg(test)]
pub(crate) mod io_test_session_sys {
    pub fn getsid(pid: i32) -> super::Got<i32> {
        // SAFETY: the call takes an integer.
        super::done(unsafe { libc::getsid(pid) })
    }
    pub fn getpgid(pid: i32) -> super::Got<i32> {
        // SAFETY: the call takes an integer.
        super::done(unsafe { libc::getpgid(pid) })
    }
}
#[cfg(test)]
pub(crate) mod os_raw_env_child {
    use super::test_calls as t;
    pub fn fork() -> i32 {
        t::fork()
    }
    pub fn waitpid(pid: i32, status: &mut crate::SpawnStatus, options: i32) -> super::Got<i32> {
        t::wait(pid, status, options)
    }
    pub fn unsetenv(name: &str) -> i32 {
        t::unsetenv(name)
    }
    pub fn alarm(seconds: u32) -> u32 {
        t::alarm(seconds)
    }
    pub fn setenv_raw(name: &str, value: crate::RawEnvBuf, overwrite: i32) -> i32 {
        let got = super::with_c_string(name.as_bytes(), |name| {
            let value = std::ptr::from_ref(&value).cast();
            // SAFETY: the test ends the bytes with a zero. Only the child of a `fork` calls this.
            super::done(unsafe { libc::setenv(name, value, overwrite) })
        });
        got.unwrap_or(-1)
    }
}
#[cfg(test)]
pub(crate) mod linux_inotify_sys {
    use super::*;
    use crate::raw::os::epoll_sys as ep;
    use crate::{CStr, EpollEntry};

    #[cfg(target_os = "linux")]
    pub fn init1(flags: i32) -> Got<i32> {
        // SAFETY: the call takes an integer.
        done(unsafe { libc::inotify_init1(flags) })
    }
    #[cfg(target_os = "linux")]
    pub fn add_watch(fd: i32, path: CStr, mask: u32) -> Got<i32> {
        let CStr::Raw(path) = path;
        let path = std::ptr::with_exposed_provenance(path as usize);
        // SAFETY: a `CStr` of Blood is the address of a C string that is still there.
        done(unsafe { libc::inotify_add_watch(fd, path, mask) })
    }
    #[cfg(not(target_os = "linux"))]
    pub fn init1(_flags: i32) -> Got<i32> {
        missing()
    }
    #[cfg(not(target_os = "linux"))]
    pub fn add_watch(_fd: i32, _path: CStr, _mask: u32) -> Got<i32> {
        missing()
    }
    pub fn epoll_create1(flags: i32) -> Got<i32> {
        ep::epoll_create1(flags)
    }
    pub fn epoll_ctl(queue: i32, op: i32, fd: i32, event: EpollEntry) -> Got<i32> {
        ep::epoll_ctl(queue, op, fd, event)
    }
    pub fn read(fd: i32, buf: &mut [u8]) -> Got<i64> {
        crate::raw::os::fd_at_sys::read(fd, buf)
    }
    pub fn close(fd: i32) -> Got<i32> {
        crate::raw::os::fd_at_sys::close(fd)
    }
}

/// `extern service PerfSys` of perf.blood: what `std.perf` reads of this process, and the counters of the processor.
pub(crate) mod perf_sys {
    use super::*;
    use crate::{CLoadAvg, CRusage, PerfEventAttr, PerfScaledCount, ProcStatusBuf};

    /// Blood declares the `syscall` of Linux only.
    #[cfg(target_os = "linux")]
    pub fn perf_event_open(
        nr: i64,
        attr: &mut PerfEventAttr,
        pid: i64,
        cpu: i64,
        group: i64,
        flags: u64,
    ) -> i64 {
        // SAFETY: `nr` is the number of `perf_event_open`, and `attr` holds its own size.
        unsafe {
            libc::syscall(
                nr as libc::c_long,
                std::ptr::from_mut(attr),
                pid,
                cpu,
                group,
                flags,
            ) as i64
        }
    }
    #[cfg(not(target_os = "linux"))]
    pub fn perf_event_open(_: i64, _: &mut PerfEventAttr, _: i64, _: i64, _: i64, _: u64) -> i64 {
        -1
    }
    pub fn read_scaled(fd: i32, out: &mut PerfScaledCount, len: u64) -> Got<i64> {
        assert!(len as usize <= size_of::<PerfScaledCount>());
        let at = std::ptr::from_mut(out).cast();
        // SAFETY: `out` is three integers, writable for `len` bytes.
        done_long(unsafe { libc::read(fd, at, len as usize) })
    }
    pub fn open_path(path: &str, flags: i32, mode: u32) -> Got<i32> {
        with_c_string(path.as_bytes(), |p| {
            // SAFETY: `p` is a C string for the length of the call.
            done(unsafe { libc::open(p, flags, mode as libc::c_uint) })
        })
    }
    pub fn read_proc_status(fd: i32, buf: &mut ProcStatusBuf, len: u64) -> Got<i64> {
        let buf = &mut buf.bytes[..len as usize];
        // SAFETY: `buf` is writable for its whole length.
        done_long(unsafe { libc::read(fd, buf.as_mut_ptr().cast(), buf.len()) })
    }
    pub fn close_fd(fd: i32) -> i32 {
        // SAFETY: the call takes an integer.
        unsafe { libc::close(fd) }
    }
    pub fn getrusage(who: i32, out: &mut CRusage) -> i32 {
        // SAFETY: `out` is writable for a `rusage`, see `rusage_at`.
        unsafe { libc::getrusage(who, rusage_at(out)) }
    }
    pub fn getloadavg(out: &mut CLoadAvg, count: i32) -> i32 {
        assert!(count as usize <= out.vals.len());
        // SAFETY: `out` has room for `count` numbers.
        unsafe { libc::getloadavg(out.vals.as_mut_ptr(), count) }
    }
    #[cfg(test)]
    pub fn read_statm(fd: i32, buf: &mut crate::StatmBuf, len: u64) -> Got<i64> {
        assert!(len <= size_of::<crate::StatmBuf>() as u64);
        // SAFETY: `buf` is writable for `len` bytes, and any bytes are integers.
        done_long(unsafe { libc::read(fd, std::ptr::from_mut(buf).cast(), len as usize) })
    }
    #[cfg(test)]
    pub fn getpagesize() -> i32 {
        // SAFETY: a question about the system without pointers.
        unsafe { libc::sysconf(libc::_SC_PAGESIZE) as i32 }
    }
    #[cfg(test)]
    pub fn dlsym(handle: u64, name: &str) -> u64 {
        linux_chdir_sys::dlsym(handle, name)
    }
    #[cfg(test)]
    /// Calls `proc_pid_rusage` of macOS, whose address `dlsym` said.
    pub fn call_proc_pid_rusage(
        at: u64,
        pid: i32,
        kind: i32,
        out: &mut crate::CRusageInfoV4,
    ) -> i32 {
        type Usage = unsafe extern "C" fn(i32, i32, *mut crate::CRusageInfoV4) -> i32;
        assert!(at != 0 && kind == 4);
        let at = std::ptr::with_exposed_provenance::<()>(at as usize);
        // SAFETY: `at` is the address of the function of this type.
        let usage = unsafe { std::mem::transmute::<*const (), Usage>(at) };
        // SAFETY: `out` is writable for the integers of kind 4.
        unsafe { usage(pid, kind, out) }
    }
    /// Blood's `rusage` is 18 words, the same memory as that of C.
    pub(super) fn rusage_at(out: &mut CRusage) -> *mut libc::rusage {
        const { assert!(size_of::<libc::rusage>() == size_of::<CRusage>()) };
        const { assert!(align_of::<libc::rusage>() <= align_of::<CRusage>()) };
        std::ptr::from_mut(out).cast()
    }
}

/// `extern service PerfExecSys` of perf.blood.
pub(crate) mod perf_exec_sys {
    use super::*;
    use crate::{CRusage, SpawnStatus};

    pub fn wait4(pid: i32, status: &mut SpawnStatus, options: i32, out: &mut CRusage) -> Got<i32> {
        let out = super::perf_sys::rusage_at(out);
        // SAFETY: both places are writable for what the call writes.
        done(unsafe { libc::wait4(pid, &mut status.value, options, out) })
    }
}

#[cfg(test)]
pub(crate) mod sig_raise_sys {
    pub fn raise(signal: i32) -> i32 {
        // SAFETY: the test has blocked the signal in this thread.
        unsafe { libc::raise(signal) }
    }
}
/// A function that only the code for one system calls. The test shows that no other code does.
#[cfg(test)]
pub(crate) mod os_prune_linux_only {
    pub fn probe() -> i32 {
        if !cfg!(target_os = "linux") {
            panic!("the code for linux");
        }
        std::process::id() as i32
    }
}
/// A function that only the code for one system calls. The test shows that no other code does.
#[cfg(test)]
pub(crate) mod os_prune_mac_os_only {
    pub fn probe() -> i32 {
        if !cfg!(target_os = "macos") {
            panic!("the code for macos");
        }
        std::process::id() as i32
    }
}
/// A function that only the code for one system calls. The test shows that no other code does.
#[cfg(test)]
pub(crate) mod os_prune_windows_only {
    pub fn probe() -> u32 {
        if !cfg!(target_os = "windows") {
            panic!("the code for windows");
        }
        std::process::id() as u32
    }
}
/// A function that only the code for one system calls. The test shows that no other code does.
#[cfg(test)]
pub(crate) mod os_prune_wasm_only {
    pub fn probe() -> i32 {
        if !cfg!(target_os = "wasi") {
            panic!("the code for wasi");
        }
        std::process::id() as i32
    }
}
#[cfg(test)]
pub(crate) mod temp_dir_link_sys {
    pub fn symlink(target: &str, link: &str) -> super::Got<i32> {
        super::test_calls::symlink(target, link)
    }
}

#[cfg(test)]
pub(crate) mod temp_dir_adopt_link_sys {
    pub fn symlink(target: &str, link: &str) -> super::Got<i32> {
        super::test_calls::symlink(target, link)
    }
}
#[cfg(test)]
pub(crate) mod poll_test_pipe_sys {
    use super::*;
    use crate::{PollTestByte, PollTestFdPair};

    pub fn pipe(ends: &mut PollTestFdPair) -> Got<i32> {
        const { assert!(size_of::<PollTestFdPair>() == 8) };
        // SAFETY: `ends` is two writable `int`s.
        done(unsafe { libc::pipe(std::ptr::from_mut(ends).cast()) })
    }
    pub fn pipe_write(fd: i32, byte: PollTestByte, count: u64) -> Got<i64> {
        assert!(count <= size_of::<PollTestByte>() as u64);
        // SAFETY: `byte` is readable for `count` bytes.
        done_long(unsafe { libc::write(fd, std::ptr::from_ref(&byte).cast(), count as usize) })
    }
    pub fn pipe_read(fd: i32, byte: &mut PollTestByte, count: u64) -> Got<i64> {
        assert!(count <= size_of::<PollTestByte>() as u64);
        // SAFETY: `byte` is writable for `count` bytes.
        done_long(unsafe { libc::read(fd, std::ptr::from_mut(byte).cast(), count as usize) })
    }
    pub fn pipe_close(fd: i32) -> Got<i32> {
        // SAFETY: the call takes an integer.
        done(unsafe { libc::close(fd) })
    }
}
#[cfg(test)]
pub(crate) mod sig_test_pthread {
    use crate::{CFn, LinuxSigTlsVal};

    pub fn create(
        thread: &mut u64,
        attr: Option<LinuxSigTlsVal>,
        start: CFn<u64>,
        arg: LinuxSigTlsVal,
    ) -> i32 {
        assert!(attr.is_none() && start.addr == super::sig_test_pthread_sym::entry().addr);
        let LinuxSigTlsVal::Raw(arg) = arg;
        let mut made = std::mem::MaybeUninit::<libc::pthread_t>::uninit();
        let arg = std::ptr::with_exposed_provenance_mut(arg as usize);
        let entry = super::test_thread;
        // SAFETY: `made` is writable, and the test keeps what `arg` points to until it has joined.
        let rc = unsafe { libc::pthread_create(made.as_mut_ptr(), std::ptr::null(), entry, arg) };
        if rc == 0 {
            // SAFETY: the call wrote it.
            *thread = unsafe { made.assume_init() } as u64;
        }
        rc
    }
    pub fn join(thread: LinuxSigTlsVal, answer: Option<LinuxSigTlsVal>) -> i32 {
        assert!(answer.is_none());
        let LinuxSigTlsVal::Raw(thread) = thread;
        // SAFETY: the test made the thread and joins it once.
        unsafe { libc::pthread_join(thread as libc::pthread_t, std::ptr::null_mut()) }
    }
}
#[cfg(test)]
extern "C" fn test_thread(arg: *mut libc::c_void) -> *mut libc::c_void {
    crate::sys::sig_test_pthread_entry(arg.expose_provenance() as u64);
    std::ptr::null_mut()
}
#[cfg(test)]
pub(crate) mod sig_test_pthread_sym {
    pub fn entry() -> crate::CFn<u64> {
        let addr = super::test_thread as *const () as u64;
        // SAFETY: a `CFn` is the address of a function, and has no other field with a size.
        unsafe { std::mem::transmute::<u64, crate::CFn<u64>>(addr) }
    }
}
