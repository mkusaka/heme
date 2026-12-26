//! Small OS helpers.
use std::fs::File;
use std::io::{self, Seek};
use std::os::fd::{AsRawFd, FromRawFd};
use std::sync::atomic::{AtomicU8, Ordering};

/// The system's text for an error, without the "(os error N)" that Rust adds.
pub fn error_text(e: &io::Error) -> String {
    let text = e.to_string();
    match text.find(" (os error ") {
        Some(i) => text[..i].into(),
        None => text,
    }
}

pub fn is_tty(fd: i32) -> bool {
    // SAFETY: isatty only inspects the descriptor.
    unsafe { libc::isatty(fd) == 1 }
}

/// Whether a read would wait. Regular files never do.
pub fn would_block(f: &File) -> bool {
    let mut p = libc::pollfd {
        fd: f.as_raw_fd(),
        events: libc::POLLIN,
        revents: 0,
    };
    // SAFETY: `p` is one valid pollfd, and a zero timeout returns at once.
    unsafe { libc::poll(&mut p, 1, 0) == 0 }
}

/// How much of a regular file is still unread; zero for anything else.
pub fn bytes_left(f: &mut File) -> usize {
    let len = f
        .metadata()
        .ok()
        .filter(|m| m.is_file())
        .map_or(0, |m| m.len());
    let at = f.stream_position().unwrap_or(len);
    usize::try_from(len.saturating_sub(at)).unwrap_or(usize::MAX)
}

const PIPE_IGNORED: u8 = 8;
/// What the process inherited: closed standard descriptors, and an ignored SIGPIPE.
static INHERITED: AtomicU8 = AtomicU8::new(0);

/// Runs before `main`, because Rust's runtime reopens closed descriptors and ignores SIGPIPE.
#[cfg_attr(miri, allow(dead_code))]
extern "C" fn record() {
    let mut bits = 0;
    for fd in 0..3 {
        // SAFETY: F_GETFD only reads the descriptor's flags.
        if unsafe { libc::fcntl(fd, libc::F_GETFD) } == -1 {
            bits |= 1 << fd;
        }
    }
    // SAFETY: a null new action makes sigaction only read; an all-zero one is a valid target.
    let ignored = unsafe {
        let mut old: libc::sigaction = std::mem::zeroed();
        libc::sigaction(libc::SIGPIPE, std::ptr::null(), &mut old) == 0
            && old.sa_sigaction == libc::SIG_IGN
    };
    if ignored {
        bits |= PIPE_IGNORED;
    }
    INHERITED.store(bits, Ordering::Relaxed);
}

// SAFETY: the loader calls each pointer in this section once before `main`, and `record` uses
// only async-signal-safe calls and a static.
#[used]
#[cfg(not(miri))]
#[cfg_attr(
    target_vendor = "apple",
    unsafe(link_section = "__DATA,__mod_init_func")
)]
#[cfg_attr(not(target_vendor = "apple"), unsafe(link_section = ".init_array"))]
static RECORD: extern "C" fn() = record;

pub fn restore_sigpipe() {
    if INHERITED.load(Ordering::Relaxed) & PIPE_IGNORED == 0 {
        // SAFETY: SIG_DFL is a valid disposition for SIGPIPE.
        unsafe { libc::signal(libc::SIGPIPE, libc::SIG_DFL) };
    }
}

/// Ends the process as SIGPIPE would, unless it was inherited as ignored. macOS sends the signal
/// to the main thread, so a write on another thread can return first.
pub fn die_of_sigpipe(e: &io::Error) {
    if e.kind() == io::ErrorKind::BrokenPipe
        && INHERITED.load(Ordering::Relaxed) & PIPE_IGNORED == 0
    {
        // SAFETY: raising a signal for this thread touches no memory of the program.
        unsafe { libc::raise(libc::SIGPIPE) };
    }
}

/// A duplicate of a standard descriptor, or the error its use would have given.
pub fn standard(fd: i32) -> io::Result<File> {
    if INHERITED.load(Ordering::Relaxed) & (1 << fd) != 0 {
        return Err(io::Error::from_raw_os_error(libc::EBADF));
    }
    // SAFETY: dup takes any integer and reports failure as -1.
    let new = unsafe { libc::dup(fd) };
    if new == -1 {
        return Err(io::Error::last_os_error());
    }
    // SAFETY: `new` was just returned by dup, so nothing else owns it.
    Ok(unsafe { File::from_raw_fd(new) })
}
