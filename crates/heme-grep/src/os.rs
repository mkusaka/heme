//! Small OS helpers.
use std::ffi::{CStr, OsStr};
use std::io;
use std::os::unix::ffi::OsStrExt;
use std::path::Path;

pub fn path(b: &[u8]) -> &Path {
    Path::new(OsStr::from_bytes(b))
}

/// The system's text for an error, without the "(os error N)" suffix Rust adds.
pub fn error_text(e: &io::Error) -> String {
    let Some(code) = e.raw_os_error() else {
        return e.to_string();
    };
    // SAFETY: strerror returns a valid NUL-terminated string, and it is copied before any other
    // call can overwrite it on this thread. Known codes point at immutable tables.
    let s = unsafe { CStr::from_ptr(libc::strerror(code)) };
    s.to_string_lossy().into_owned()
}

pub fn path_error(path: &[u8], e: &io::Error) -> String {
    format!("{}: {}", String::from_utf8_lossy(path), error_text(e))
}

pub fn is_tty(fd: i32) -> bool {
    // SAFETY: isatty only inspects the descriptor and reports failure for an invalid one.
    unsafe { libc::isatty(fd) == 1 }
}

/// Whether stdin should be searched when no path is given: a pipe, file or socket, not a device.
pub fn stdin_is_readable() -> bool {
    // SAFETY: an all-zero stat is a valid value, and fstat writes only into it.
    let mode = unsafe {
        let mut st: libc::stat = std::mem::zeroed();
        if libc::fstat(0, &mut st) != 0 {
            return false;
        }
        st.st_mode
    };
    matches!(
        mode & libc::S_IFMT,
        libc::S_IFIFO | libc::S_IFREG | libc::S_IFSOCK
    ) && !is_tty(0)
}

/// Restores the default SIGPIPE action, which Rust's runtime replaces with "ignore", unless the
/// parent process asked for it to be ignored.
pub fn reset_sigpipe() {
    if INHERITED_IGNORE.load() {
        return;
    }
    // SAFETY: SIG_DFL is a valid disposition for SIGPIPE, and no other thread is running yet.
    unsafe {
        libc::signal(libc::SIGPIPE, libc::SIG_DFL);
    }
}

struct Flag(std::sync::atomic::AtomicBool);

impl Flag {
    fn load(&self) -> bool {
        self.0.load(std::sync::atomic::Ordering::Relaxed)
    }
}

static INHERITED_IGNORE: Flag = Flag(std::sync::atomic::AtomicBool::new(false));
static STDOUT_CLOSED: Flag = Flag(std::sync::atomic::AtomicBool::new(false));

/// Whether the process started without a standard output. Rust's runtime opens `/dev/null` in its
/// place, which would hide the write error.
pub fn stdout_was_closed() -> bool {
    STDOUT_CLOSED.load()
}

/// Runs before `main`, while the inherited SIGPIPE disposition and descriptors are still visible.
extern "C" fn note_inherited_state() {
    // SAFETY: F_GETFD only inspects the descriptor and fails for a closed one.
    let closed = unsafe { libc::fcntl(1, libc::F_GETFD) } == -1;
    STDOUT_CLOSED
        .0
        .store(closed, std::sync::atomic::Ordering::Relaxed);
    // SAFETY: sigaction with a null new action only reads the current disposition.
    let ignored = unsafe {
        let mut old: libc::sigaction = std::mem::zeroed();
        libc::sigaction(libc::SIGPIPE, std::ptr::null(), &mut old) == 0
            && old.sa_sigaction == libc::SIG_IGN
    };
    INHERITED_IGNORE
        .0
        .store(ignored, std::sync::atomic::Ordering::Relaxed);
}

#[used]
#[cfg_attr(
    target_vendor = "apple",
    unsafe(link_section = "__DATA,__mod_init_func")
)]
#[cfg_attr(not(target_vendor = "apple"), unsafe(link_section = ".init_array"))]
static NOTE_INHERITED_STATE: extern "C" fn() = note_inherited_state;
