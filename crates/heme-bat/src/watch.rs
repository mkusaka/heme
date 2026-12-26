//! Interrupts a blocking `open` or `read` when the pager exits.
//!
//! A `SIGCHLD` handler without `SA_RESTART` makes the call return `EINTR`. A watcher thread
//! repeats the signal until the reader is done, because one that arrives just before the call
//! blocks would be lost. Polling the input instead would miss FIFO openings, and `poll` reports
//! the end of a FIFO unreliably on macOS.
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread::JoinHandle;
use std::time::Duration;

/// Time between checks while the pager runs.
const SLICE: Duration = Duration::from_millis(50);
/// Time between signals once it is gone.
const POKE: Duration = Duration::from_millis(10);

extern "C" fn on_sigchld(_: libc::c_int) {}

pub struct Watch {
    stop: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
    saved: libc::sigaction,
    was_blocked: bool,
}

/// Block or unblock SIGCHLD in this thread. Returns whether it was blocked.
fn mask_sigchld(how: libc::c_int) -> bool {
    // SAFETY: both sets are initialized locals.
    unsafe {
        let mut set: libc::sigset_t = std::mem::zeroed();
        let mut old: libc::sigset_t = std::mem::zeroed();
        libc::sigemptyset(&mut set);
        libc::sigaddset(&mut set, libc::SIGCHLD);
        libc::pthread_sigmask(how, &set, &mut old);
        libc::sigismember(&old, libc::SIGCHLD) == 1
    }
}

/// Whether child `pid` has exited, without reaping it.
pub fn has_exited(pid: u32) -> bool {
    // SAFETY: `info` is a local out-parameter; WNOWAIT leaves the child for its owner.
    unsafe {
        let mut info: libc::siginfo_t = std::mem::zeroed();
        let flags = libc::WEXITED | libc::WNOHANG | libc::WNOWAIT;
        // An error means that the child was already reaped.
        libc::waitid(libc::P_PID, pid, &mut info, flags) != 0 || info.si_signo != 0
    }
}

impl Watch {
    /// Watch `pid` on behalf of the calling thread.
    pub fn start(pid: u32) -> std::io::Result<Self> {
        // SAFETY: the handler does nothing, so it is async-signal-safe, and the structs are
        // initialized locals.
        let saved = unsafe {
            let mut new: libc::sigaction = std::mem::zeroed();
            let mut old: libc::sigaction = std::mem::zeroed();
            new.sa_sigaction = on_sigchld as *const () as libc::sighandler_t;
            if libc::sigaction(libc::SIGCHLD, &new, &mut old) != 0 {
                return Err(std::io::Error::last_os_error());
            }
            old
        };
        let mut watch = Watch {
            stop: Arc::new(AtomicBool::new(false)),
            thread: None,
            saved,
            was_blocked: mask_sigchld(libc::SIG_UNBLOCK),
        };
        let stop = watch.stop.clone();
        // SAFETY: always succeeds and has no preconditions.
        let reader = unsafe { libc::pthread_self() } as usize;
        let body = move || {
            let mut exited = false;
            while !stop.load(Ordering::Acquire) {
                exited = exited || has_exited(pid);
                if exited {
                    // SAFETY: the reader joins this thread before it ends, so its id is valid.
                    unsafe { libc::pthread_kill(reader as libc::pthread_t, libc::SIGCHLD) };
                }
                std::thread::park_timeout(if exited { POKE } else { SLICE });
            }
        };
        // On failure `watch` is dropped, which restores the signal state.
        watch.thread = Some(std::thread::Builder::new().spawn(body)?);
        Ok(watch)
    }
}

impl Drop for Watch {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Release);
        if let Some(t) = self.thread.take() {
            t.thread().unpark();
            let _ = t.join();
        }
        if self.was_blocked {
            mask_sigchld(libc::SIG_BLOCK);
        }
        // SAFETY: restores the disposition that `start` replaced.
        unsafe { libc::sigaction(libc::SIGCHLD, &self.saved, std::ptr::null_mut()) };
    }
}
