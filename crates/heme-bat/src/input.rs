//! Reading inputs. While a pager runs, blocking calls are interrupted when it exits, so quitting
//! it ends the run even when an idle pipe or an unopened FIFO would block forever.
use crate::sink::Sink;
use rustix::buffer::spare_capacity;
use rustix::event::{PollFd, PollFlags, poll};
use rustix::fs::{Mode, OFlags, fcntl_getfl};
use rustix::io::Errno;
use std::ffi::OsStr;
use std::fs::{File, OpenOptions};
use std::io::{self, IsTerminal};
use std::os::fd::AsFd;
use std::os::unix::fs::{FileTypeExt, OpenOptionsExt};
use std::time::Duration;

const CHUNK: usize = 262_144;
/// The OS text of an error, without Rust's error number suffix.
pub fn error_text(e: &io::Error) -> String {
    let text = e.to_string();
    match text.rfind(" (os error ") {
        Some(i) => text[..i].into(),
        None => text,
    }
}

pub enum Wait<T> {
    Ready(T),
    PagerExited,
}

fn open_input(path: &OsStr) -> rustix::io::Result<File> {
    // Not through `std`, which would restart an interrupted `open`.
    let flags = OFlags::RDONLY | OFlags::NOCTTY | OFlags::CLOEXEC;
    rustix::fs::open(path, flags, Mode::empty()).map(File::from)
}

/// Open `path`, waiting for a FIFO writer only as long as the pager runs.
pub fn open(path: &OsStr, sink: &mut Sink) -> Wait<io::Result<File>> {
    if let Err(e) = sink.watch_pager() {
        return Wait::Ready(Err(e));
    }
    loop {
        if sink.pager_exited() {
            return Wait::PagerExited;
        }
        match open_input(path) {
            Err(Errno::INTR) => {}
            r => return Wait::Ready(r.map_err(Into::into)),
        }
    }
}

pub struct Reader(File);

impl Reader {
    pub fn new(file: File) -> Self {
        Reader(file)
    }

    pub fn stdin() -> io::Result<Self> {
        Ok(Self::new(io::stdin().as_fd().try_clone_to_owned()?.into()))
    }

    pub fn is_terminal(&self) -> bool {
        self.0.is_terminal()
    }

    /// Append the next chunk to `buf`; `Ready(Ok(false))` is the end of the input.
    pub fn read(&mut self, buf: &mut Vec<u8>, sink: &mut Sink) -> Wait<io::Result<bool>> {
        if let Err(e) = sink.watch_pager() {
            return Wait::Ready(Err(e));
        }
        loop {
            if sink.pager_exited() {
                return Wait::PagerExited;
            }
            buf.reserve(CHUNK);
            match rustix::io::read(&self.0, spare_capacity(buf)) {
                Ok(n) => return Wait::Ready(Ok(n > 0)),
                Err(Errno::INTR) => {}
                Err(Errno::AGAIN)
                    if (sink.pager_wanted() || sink.pager_running()) && nonblocking(&self.0) =>
                {
                    wait_readable(&self.0);
                }
                Err(e) => return Wait::Ready(Err(e.into())),
            }
        }
    }
}

/// Whether `EAGAIN` means that the descriptor does not block, not that a socket timed out.
fn nonblocking(file: &File) -> bool {
    fcntl_getfl(file).is_ok_and(|f| f.contains(OFlags::NONBLOCK))
}

/// Wait a bounded time: a nonblocking FIFO whose writer left may never report its end to `poll`
/// on macOS, but `read` does.
fn wait_readable(file: &File) {
    let slice = rustix::event::Timespec {
        tv_sec: 0,
        tv_nsec: 50_000_000,
    };
    let mut fds = [PollFd::new(file, PollFlags::IN)];
    let ready = poll(&mut fds, Some(&slice));
    if ready.is_err_and(|e| e != Errno::INTR)
        || !fds[0]
            .revents()
            .difference(PollFlags::IN | PollFlags::HUP)
            .is_empty()
    {
        std::thread::sleep(Duration::from_millis(10));
    }
}

/// Whether `path` names a terminal device. Only character devices are opened to find out.
pub fn is_tty_path(path: &OsStr) -> bool {
    std::fs::metadata(path).is_ok_and(|m| m.file_type().is_char_device())
        && OpenOptions::new()
            .read(true)
            .custom_flags(libc::O_NOCTTY | libc::O_NONBLOCK)
            .open(path)
            .is_ok_and(|f| f.is_terminal())
}

/// The descriptor a per-process alias such as `/dev/stdin` or `/dev/fd/3` names.
pub fn fd_alias(path: &str) -> Option<i32> {
    if !path.starts_with('/') || path.ends_with('/') || path.ends_with("/.") {
        return None;
    }
    let parts: Vec<&str> = path
        .split('/')
        .filter(|p| !matches!(*p, "" | "."))
        .collect();
    let number = |s: &str| {
        s.bytes()
            .all(|b| b.is_ascii_digit())
            .then(|| s.parse().ok())
            .flatten()
    };
    match parts[..] {
        ["dev", "stdin"] => Some(0),
        ["dev", "stdout"] => Some(1),
        ["dev", "stderr"] => Some(2),
        ["dev", "fd", n] | ["proc", "self" | "thread-self", "fd", n] => number(n),
        _ => None,
    }
}

/// Which standard descriptors were closed when the process started. The Rust runtime reopens
/// them on `/dev/null` before `main`, which would hide the difference.
mod startup {
    use std::sync::atomic::{AtomicU8, Ordering};

    pub static CLOSED: AtomicU8 = AtomicU8::new(0);

    extern "C" fn record() {
        for fd in 0..3 {
            // SAFETY: F_GETFD takes no argument and only reads the descriptor flags.
            if unsafe { libc::fcntl(fd, libc::F_GETFD) } == -1 {
                CLOSED.fetch_or(1 << fd, Ordering::Relaxed);
            }
        }
    }

    #[used]
    // SAFETY: the loader calls every pointer in this section before `main`; `record` only uses
    // async-signal-safe calls and a static, so it does not depend on the Rust runtime.
    #[cfg_attr(
        target_vendor = "apple",
        unsafe(link_section = "__DATA,__mod_init_func")
    )]
    #[cfg_attr(not(target_vendor = "apple"), unsafe(link_section = ".init_array"))]
    static RECORD: extern "C" fn() = record;
}

/// Whether `fd` was closed at startup. Call before opening anything else.
pub fn fd_is_closed(fd: i32) -> bool {
    if (0..3).contains(&fd) {
        return startup::CLOSED.load(std::sync::atomic::Ordering::Relaxed) & (1 << fd) != 0;
    }
    // SAFETY: F_GETFD takes no argument and only reads the descriptor flags.
    unsafe { libc::fcntl(fd, libc::F_GETFD) == -1 }
}
