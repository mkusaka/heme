//! Restores the terminal however the process ends or stops.
//!
//! Every step into the interactive state is published together with the bytes that undo it, so
//! that a signal at any moment leaves a usable terminal behind.
use std::os::fd::RawFd;
use std::sync::atomic::{AtomicBool, AtomicI32, AtomicPtr, Ordering::SeqCst};

#[cfg(test)]
thread_local! {
    /// The descriptors that a test uses in place of standard input and output.
    pub static FDS: std::cell::Cell<(RawFd, RawFd)> = const { std::cell::Cell::new((0, 1)) };
}

fn input_fd() -> RawFd {
    #[cfg(test)]
    return FDS.get().0;
    #[cfg(not(test))]
    0
}

fn output_fd() -> RawFd {
    #[cfg(test)]
    return FDS.get().1;
    #[cfg(not(test))]
    1
}

/// Signals that end the process after the terminal is restored.
const FATAL: [libc::c_int; 10] = [
    libc::SIGHUP,
    libc::SIGINT,
    libc::SIGQUIT,
    libc::SIGTERM,
    // Crashes. A panic aborts in release builds.
    libc::SIGSEGV,
    libc::SIGBUS,
    libc::SIGILL,
    libc::SIGFPE,
    libc::SIGTRAP,
    libc::SIGABRT,
];

#[derive(Clone)]
struct Snapshot {
    saved: libc::termios,
    /// What was written to get here, for coming back after a stop.
    on: Vec<u8>,
    /// What undoes it, the last step first.
    off: Vec<u8>,
}

/// The current snapshot, or null while the terminal is in its normal state. Replaced snapshots
/// are never freed, because a handler on another thread may still read them.
static CURRENT: AtomicPtr<Snapshot> = AtomicPtr::new(std::ptr::null_mut());
/// Set while a handler has the terminal, so that other threads do not write to it.
static HELD: AtomicBool = AtomicBool::new(false);
static RESUMED: AtomicBool = AtomicBool::new(false);
/// The session is ending, so coming back from a stop does not enter it again.
static LEAVING: AtomicBool = AtomicBool::new(false);
/// The terminal took nothing when the process came back from a stop, so it was left restored.
static LOST: AtomicBool = AtomicBool::new(false);
static WAKE_READ: AtomicI32 = AtomicI32::new(-1);
static WAKE_WRITE: AtomicI32 = AtomicI32::new(-1);

pub fn errno() -> i32 {
    std::io::Error::last_os_error().raw_os_error().unwrap_or(0)
}

fn set_errno(code: i32) {
    #[cfg(target_os = "macos")]
    // SAFETY: __error returns the calling thread's errno location.
    unsafe {
        *libc::__error() = code
    };
    #[cfg(target_os = "linux")]
    // SAFETY: __errno_location returns the calling thread's errno location.
    unsafe {
        *libc::__errno_location() = code
    };
    #[cfg(not(any(target_os = "macos", target_os = "linux")))]
    let _ = code;
}

/// Nanoseconds on a clock that never goes back. Async-signal-safe.
pub fn now() -> u64 {
    let mut t = libc::timespec {
        tv_sec: 0,
        tv_nsec: 0,
    };
    // SAFETY: `t` is a valid timespec that the call only fills.
    unsafe { libc::clock_gettime(libc::CLOCK_MONOTONIC, &mut t) };
    t.tv_sec as u64 * 1_000_000_000 + t.tv_nsec as u64
}

fn poll_one(fd: RawFd, events: i16, ms: i32) -> i32 {
    let mut p = libc::pollfd {
        fd,
        events,
        revents: 0,
    };
    // SAFETY: `p` is one valid pollfd.
    unsafe { libc::poll(&mut p, 1, ms) }
}

/// Writes all of `b`, but gives up on a terminal that takes nothing for `ms` milliseconds.
/// Returns an errno. Async-signal-safe.
pub(crate) fn write_within(mut b: &[u8], ms: u64) -> i32 {
    let deadline = now() + ms * 1_000_000;
    // SAFETY: fcntl without pointers.
    let flags = unsafe { libc::fcntl(output_fd(), libc::F_GETFL) };
    if flags < 0 {
        return errno();
    }
    // SAFETY: as above.
    unsafe { libc::fcntl(output_fd(), libc::F_SETFL, flags | libc::O_NONBLOCK) };
    let mut code = 0;
    while !b.is_empty() {
        // SAFETY: `b` is a live buffer of `b.len()` bytes.
        let n = unsafe { libc::write(output_fd(), b.as_ptr().cast(), b.len()) };
        if n > 0 {
            b = &b[n as usize..];
            continue;
        }
        code = match errno() {
            _ if n == 0 => libc::EIO,
            libc::EINTR | libc::EAGAIN if now() >= deadline => libc::ETIMEDOUT,
            libc::EINTR => continue,
            libc::EAGAIN => {
                poll_one(output_fd(), libc::POLLOUT, 5);
                continue;
            }
            e => e,
        };
        break;
    }
    // SAFETY: as above.
    unsafe { libc::fcntl(output_fd(), libc::F_SETFL, flags) };
    code
}

/// Restores the terminal from a signal handler. Async-signal-safe.
fn restore(s: &Snapshot) {
    // SAFETY: `saved` is what the terminal had at startup.
    unsafe {
        libc::tcsetattr(input_fd(), libc::TCSANOW, &s.saved);
        libc::tcflush(input_fd(), libc::TCIFLUSH);
    }
    // A frame may have been cut off inside a hyperlink.
    if write_within(b"\x1b]8;;\x1b\\", 25) == 0 {
        write_within(&s.off, 25);
    }
}

fn raw_mode(saved: &libc::termios) -> bool {
    let mut raw = *saved;
    // SAFETY: `raw` is a valid termios copied from tcgetattr.
    unsafe {
        libc::cfmakeraw(&mut raw);
        libc::tcsetattr(input_fd(), libc::TCSANOW, &raw) == 0
    }
}

fn install(sig: libc::c_int, handler: libc::sighandler_t) {
    // SAFETY: the action is fully initialized, and `on_signal` only does async-signal-safe work.
    unsafe {
        let mut act: libc::sigaction = std::mem::zeroed();
        act.sa_sigaction = handler;
        act.sa_flags = libc::SA_ONSTACK;
        libc::sigfillset(&mut act.sa_mask);
        libc::sigaction(sig, &act, std::ptr::null_mut());
    }
}

fn handler() -> libc::sighandler_t {
    on_signal as extern "C" fn(libc::c_int) as libc::sighandler_t
}

/// Takes the default action of `sig`, which the running handler blocks.
fn default_action(sig: libc::c_int) {
    install(sig, libc::SIG_DFL);
    // SAFETY: all calls are async-signal-safe and `set` is initialized by sigemptyset.
    unsafe {
        let mut set: libc::sigset_t = std::mem::zeroed();
        libc::sigemptyset(&mut set);
        libc::sigaddset(&mut set, sig);
        libc::raise(sig);
        libc::pthread_sigmask(libc::SIG_UNBLOCK, &set, std::ptr::null_mut());
        libc::pthread_sigmask(libc::SIG_BLOCK, &set, std::ptr::null_mut());
    }
}

extern "C" fn on_signal(sig: libc::c_int) {
    let code = errno();
    // SAFETY: a published snapshot is never changed or freed.
    let current = unsafe { CURRENT.load(SeqCst).as_ref() };
    if sig != libc::SIGWINCH {
        HELD.store(true, SeqCst);
        if let Some(s) = current {
            restore(s);
        }
        default_action(sig);
        // Only a stop comes back.
        if sig != libc::SIGTSTP {
            // SAFETY: _exit is async-signal-safe.
            unsafe { libc::_exit(128 + sig) };
        }
        install(sig, handler());
        if let Some(s) = current.filter(|_| !LEAVING.load(SeqCst)) {
            if raw_mode(&s.saved) && write_within(&s.on, 150) == 0 {
                RESUMED.store(true, SeqCst);
            } else {
                restore(s);
                LOST.store(true, SeqCst);
            }
        }
        HELD.store(false, SeqCst);
    }
    // SAFETY: writes one byte to our own non-blocking pipe. A full pipe already wakes the reader.
    unsafe { libc::write(WAKE_WRITE.load(SeqCst), b"w".as_ptr().cast(), 1) };
    set_errno(code);
}

/// Puts the terminal into raw mode and arranges for its restoration. Returns an errno.
pub fn enter() -> Result<(), i32> {
    let mut pipe = [0; 2];
    // SAFETY: the calls only fill the local buffers passed to them.
    let saved = unsafe {
        if libc::isatty(input_fd()) == 0 || libc::isatty(output_fd()) == 0 {
            return Err(libc::ENOTTY);
        }
        let mut t: libc::termios = std::mem::zeroed();
        if libc::tcgetattr(input_fd(), &mut t) != 0 || libc::pipe(pipe.as_mut_ptr()) != 0 {
            return Err(errno());
        }
        for fd in pipe {
            libc::fcntl(fd, libc::F_SETFL, libc::O_NONBLOCK);
            libc::fcntl(fd, libc::F_SETFD, libc::FD_CLOEXEC);
        }
        t
    };
    LOST.store(false, SeqCst);
    LEAVING.store(false, SeqCst);
    WAKE_READ.store(pipe[0], SeqCst);
    WAKE_WRITE.store(pipe[1], SeqCst);
    publish(Snapshot {
        saved,
        on: vec![],
        off: vec![],
    });
    for sig in FATAL.into_iter().chain([libc::SIGTSTP, libc::SIGWINCH]) {
        install(sig, handler());
    }
    if raw_mode(&saved) {
        Ok(())
    } else {
        let code = errno();
        leave();
        Err(code)
    }
}

fn publish(s: Snapshot) {
    CURRENT.store(Box::into_raw(Box::new(s)), SeqCst);
}

/// Writes `on` after making sure that `off` will undo it. Returns whether that worked.
pub fn step(on: &[u8], off: &[u8]) -> bool {
    // SAFETY: a published snapshot is never changed or freed.
    let Some(s) = (unsafe { CURRENT.load(SeqCst).as_ref() }) else {
        return false;
    };
    let mut next = s.clone();
    next.off.splice(0..0, off.iter().copied());
    publish(next.clone());
    if !write_bounded(on) {
        return false;
    }
    next.on.extend_from_slice(on);
    publish(next);
    true
}

/// Writes a few bytes to a terminal that should take them at once.
pub fn write_bounded(b: &[u8]) -> bool {
    wait_for_handler();
    !LOST.load(SeqCst) && write_within(b, if b.len() > 256 { 150 } else { 25 }) == 0
}

/// Restores the terminal at the end of a normal session.
pub fn leave() {
    LEAVING.store(true, SeqCst);
    // SAFETY: a published snapshot is never changed or freed.
    if let Some(s) = unsafe { CURRENT.load(SeqCst).as_ref() } {
        // SAFETY: `saved` is what the terminal had at startup.
        unsafe {
            libc::tcflush(input_fd(), libc::TCIFLUSH);
            write_within(&s.off, if s.off.len() > 256 { 1000 } else { 250 });
            libc::tcsetattr(input_fd(), libc::TCSANOW, &s.saved);
        }
        // Only now, because a signal that interrupts this restores the rest.
        CURRENT.store(std::ptr::null_mut(), SeqCst);
        for sig in FATAL.into_iter().chain([libc::SIGTSTP]) {
            install(sig, libc::SIG_DFL);
        }
    }
}

fn wait_for_handler() {
    while HELD.load(SeqCst) {
        std::thread::sleep(std::time::Duration::from_millis(1));
    }
}

/// Writes a whole frame, waiting as long as the terminal needs. Returns whether that worked.
pub fn write_all(mut b: &[u8]) -> bool {
    while !b.is_empty() {
        wait_for_handler();
        if LOST.load(SeqCst) {
            return false;
        }
        // SAFETY: `b` is a live buffer of `b.len()` bytes.
        let n = unsafe { libc::write(output_fd(), b.as_ptr().cast(), b.len()) };
        if n > 0 {
            b = &b[n as usize..];
            continue;
        }
        match errno() {
            _ if n == 0 => return false,
            libc::EINTR => {}
            libc::EAGAIN => drop(poll_one(output_fd(), libc::POLLOUT, 25)),
            _ => return false,
        }
    }
    true
}

pub fn read(b: &mut [u8]) -> Result<usize, i32> {
    // SAFETY: the read is bounded by the buffer's length.
    let n = unsafe { libc::read(input_fd(), b.as_mut_ptr().cast(), b.len()) };
    if n < 0 { Err(errno()) } else { Ok(n as usize) }
}

/// Whether input can be read without waiting.
pub fn has_input() -> bool {
    poll_one(input_fd(), libc::POLLIN, 0) > 0
}

/// What ended a wait. Nothing means that the time was over.
#[derive(Clone, Copy, Default)]
pub struct Ready {
    pub input: bool,
    pub resized: bool,
    /// The process was stopped, so the terminal may show anything.
    pub resumed: bool,
}

/// Waits until `deadline`, or without limit when it is zero.
pub fn wait(deadline: u64) -> Result<Ready, i32> {
    loop {
        if LOST.load(SeqCst) {
            return Err(libc::ETIMEDOUT);
        }
        let resumed = RESUMED.swap(false, SeqCst);
        let left = deadline.saturating_sub(now());
        let left = if resumed { 0 } else { left };
        let endless = deadline == 0 && !resumed;
        let mut fds = [input_fd(), WAKE_READ.load(SeqCst)].map(|fd| libc::pollfd {
            fd,
            events: libc::POLLIN,
            revents: 0,
        });
        #[cfg(target_os = "linux")]
        let n = {
            let t = libc::timespec {
                tv_sec: (left / 1_000_000_000) as _,
                tv_nsec: (left % 1_000_000_000) as _,
            };
            let limit = if endless {
                std::ptr::null()
            } else {
                &raw const t
            };
            // SAFETY: `fds` holds two valid pollfd values, and `t` outlives the call.
            unsafe { libc::ppoll(fds.as_mut_ptr(), 2, limit, std::ptr::null()) }
        };
        #[cfg(not(target_os = "linux"))]
        let n = {
            let ms = if endless {
                -1
            } else {
                left.div_ceil(1_000_000).min(i32::MAX as u64) as i32
            };
            // SAFETY: `fds` holds two valid pollfd values.
            unsafe { libc::poll(fds.as_mut_ptr(), 2, ms) }
        };
        if n < 0 && errno() != libc::EINTR {
            return Err(errno());
        }
        let woken = n > 0 && fds[1].revents != 0;
        if woken {
            let mut b = [0u8; 64];
            // SAFETY: the read is bounded by the buffer's length.
            while unsafe { libc::read(fds[1].fd, b.as_mut_ptr().cast(), b.len()) } > 0 {}
        }
        let resumed = RESUMED.swap(false, SeqCst) || resumed;
        if n > 0 || resumed || deadline != 0 && now() >= deadline {
            return Ok(Ready {
                input: n > 0 && fds[0].revents != 0,
                resized: woken || resumed,
                resumed,
            });
        }
    }
}

/// Columns, rows, and the size in pixels.
pub fn size() -> (u16, u16, u16, u16) {
    // SAFETY: `w` is a valid winsize that the ioctl only fills.
    let w = unsafe {
        let mut w: libc::winsize = std::mem::zeroed();
        libc::ioctl(output_fd(), libc::TIOCGWINSZ, &mut w);
        w
    };
    let or = |v: u16, default: u16| if v == 0 { default } else { v };
    (or(w.ws_col, 80), or(w.ws_row, 24), w.ws_xpixel, w.ws_ypixel)
}
