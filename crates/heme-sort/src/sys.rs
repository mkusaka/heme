//! Process-level state: inherited SIGPIPE, watched signals, resource limits.
use crate::cli::{Fault, Res};
use std::sync::atomic::{AtomicBool, AtomicI32, Ordering};

static SIGPIPE_IGNORED: AtomicBool = AtomicBool::new(false);
static CAUGHT: AtomicI32 = AtomicI32::new(0);

/// The current handler of `signal`.
fn disposition(signal: i32) -> libc::sighandler_t {
    // SAFETY: a null `act` only queries, and `old` is a valid out pointer.
    unsafe {
        let mut old: libc::sigaction = std::mem::zeroed();
        libc::sigaction(signal, std::ptr::null(), &mut old);
        old.sa_sigaction
    }
}

/// Bit `fd` is set when standard descriptor `fd` was closed at startup.
static CLOSED: AtomicI32 = AtomicI32::new(0);

/// Before `main`, Rust's runtime ignores SIGPIPE and opens `/dev/null` on
/// closed standard descriptors, so a loader-time constructor has to record what
/// the caller chose.
#[cfg_attr(miri, expect(dead_code))]
extern "C" fn remember_environment() {
    SIGPIPE_IGNORED.store(
        disposition(libc::SIGPIPE) == libc::SIG_IGN,
        Ordering::Relaxed,
    );
    for fd in 0..=1 {
        // SAFETY: F_GETFD takes no pointers and fails cleanly on a closed descriptor.
        if unsafe { libc::fcntl(fd, libc::F_GETFD) } == -1 {
            CLOSED.fetch_or(1 << fd, Ordering::Relaxed);
        }
    }
}

/// The error that using standard descriptor `fd` should have produced.
pub fn check_open(fd: i32) -> std::io::Result<()> {
    if CLOSED.load(Ordering::Relaxed) & 1 << fd == 0 {
        Ok(())
    } else {
        Err(std::io::Error::from_raw_os_error(libc::EBADF))
    }
}

// Miri cannot run `sigaction`.
#[cfg(not(miri))]
#[used]
#[cfg_attr(
    target_vendor = "apple",
    unsafe(link_section = "__DATA,__mod_init_func")
)]
#[cfg_attr(not(target_vendor = "apple"), unsafe(link_section = ".init_array"))]
static CONSTRUCTOR: extern "C" fn() = remember_environment;

pub fn sigpipe_was_ignored() -> bool {
    SIGPIPE_IGNORED.load(Ordering::Relaxed)
}

/// Ends the process the way an unhandled `signal` would.
pub fn die_of(signal: i32) {
    // SAFETY: both calls are async-signal-safe and take no pointers.
    unsafe {
        libc::signal(signal, libc::SIG_DFL);
        libc::raise(signal);
    }
}

extern "C" fn catch(signal: i32) {
    CAUGHT.store(signal, Ordering::Relaxed);
}

/// Defers termination signals so that temporary files can be removed first.
pub fn watch_signals() {
    for signal in [libc::SIGINT, libc::SIGTERM, libc::SIGHUP] {
        // `nohup` and shells ignore some of these on purpose.
        if disposition(signal) == libc::SIG_IGN {
            continue;
        }
        // SAFETY: `catch` only stores to an atomic. Without SA_RESTART a blocked
        // read returns early, so an idle pipe cannot delay termination.
        unsafe {
            let mut act: libc::sigaction = std::mem::zeroed();
            act.sa_sigaction = catch as extern "C" fn(i32) as libc::sighandler_t;
            libc::sigemptyset(&mut act.sa_mask);
            libc::sigaction(signal, &act, std::ptr::null_mut());
        }
    }
}

#[cfg(test)]
thread_local!(static INJECTED: std::cell::Cell<i32> = const { std::cell::Cell::new(0) });

/// Pretends that this thread caught `signal`, or none for 0.
#[cfg(test)]
pub fn inject(signal: i32) {
    INJECTED.set(signal);
}

pub fn check_signals() -> Res<()> {
    #[cfg(test)]
    CAUGHT.store(INJECTED.get(), Ordering::Relaxed);
    match CAUGHT.load(Ordering::Relaxed) {
        0 => Ok(()),
        signal => Err(Fault::Interrupted(signal)),
    }
}

/// Asks macOS to run the calling worker thread on performance cores, as Blood's
/// thread pool does.
pub fn prefer_fast_cores() {
    #[cfg(target_os = "macos")]
    // SAFETY: the call only changes the scheduling class of this thread. Failure
    // leaves the default, which is fine.
    unsafe {
        libc::pthread_set_qos_class_self_np(libc::qos_class_t::QOS_CLASS_USER_INITIATED, 0);
    }
}

/// Soft limit on open files; 256 when unknown.
pub fn nofile() -> u64 {
    // SAFETY: `limit` is a valid out pointer.
    let limit = unsafe {
        let mut limit: libc::rlimit = std::mem::zeroed();
        (libc::getrlimit(libc::RLIMIT_NOFILE, &mut limit) == 0).then_some(limit.rlim_cur)
    };
    limit.filter(|n| *n > 0).unwrap_or(256)
}

pub fn physical_memory() -> u64 {
    // SAFETY: `sysconf` takes no pointers.
    let (pages, size) = unsafe {
        (
            libc::sysconf(libc::_SC_PHYS_PAGES),
            libc::sysconf(libc::_SC_PAGESIZE),
        )
    };
    match (u64::try_from(pages), u64::try_from(size)) {
        (Ok(p), Ok(s)) if p > 0 && s > 0 => p.saturating_mul(s),
        _ => 16 << 30,
    }
}
