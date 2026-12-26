//! Reading inputs. While a pager runs, blocking calls move to a helper thread, so quitting the
//! pager ends the run even when an idle pipe or an unopened FIFO would block forever.
use crate::sink::Sink;
use rustix::event::{PollFd, PollFlags, poll};
use rustix::fs::{OFlags, fcntl_getfl};
use std::ffi::OsStr;
use std::fs::{File, OpenOptions};
use std::io::{self, ErrorKind, IsTerminal, Read};
use std::os::fd::AsFd;
use std::os::unix::fs::{FileTypeExt, OpenOptionsExt};
use std::sync::mpsc::{Receiver, RecvTimeoutError, sync_channel};
use std::time::Duration;

const CHUNK: usize = 262_144;
/// How often a wait checks whether the pager is still there.
const PAGER_CHECK: Duration = Duration::from_millis(50);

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

fn wait_for<T>(rx: &Receiver<T>, sink: &mut Sink) -> Wait<Option<T>> {
    loop {
        if sink.pager_exited() {
            return Wait::PagerExited;
        }
        match rx.recv_timeout(PAGER_CHECK) {
            Ok(v) => return Wait::Ready(Some(v)),
            Err(RecvTimeoutError::Disconnected) => return Wait::Ready(None),
            Err(RecvTimeoutError::Timeout) => {}
        }
    }
}

fn open_input(path: &OsStr) -> io::Result<File> {
    OpenOptions::new()
        .read(true)
        .custom_flags(libc::O_NOCTTY)
        .open(path)
}

/// Open `path`, waiting for a FIFO writer only as long as the pager runs.
pub fn open(path: &OsStr, sink: &mut Sink) -> Wait<io::Result<File>> {
    if !sink.pager_running() {
        return Wait::Ready(open_input(path));
    }
    let (tx, rx) = sync_channel(1);
    let owned = path.to_owned();
    std::thread::spawn(move || drop(tx.send(open_input(&owned))));
    match wait_for(&rx, sink) {
        Wait::Ready(r) => Wait::Ready(r.unwrap_or_else(|| Err(ErrorKind::Other.into()))),
        Wait::PagerExited => Wait::PagerExited,
    }
}

pub struct Reader {
    file: File,
    chunks: Option<Receiver<io::Result<Vec<u8>>>>,
}

impl Reader {
    pub fn new(file: File) -> Self {
        Reader { file, chunks: None }
    }

    pub fn stdin() -> io::Result<Self> {
        Ok(Self::new(io::stdin().as_fd().try_clone_to_owned()?.into()))
    }

    pub fn is_terminal(&self) -> bool {
        self.file.is_terminal()
    }

    /// Append the next chunk to `buf`; `Ready(Ok(false))` is the end of the input.
    pub fn read(&mut self, buf: &mut Vec<u8>, sink: &mut Sink) -> Wait<io::Result<bool>> {
        if sink.pager_running() {
            return self.read_guarded(buf, sink);
        }
        loop {
            let at = buf.len();
            buf.resize(at + CHUNK, 0);
            let r = self.file.read(&mut buf[at..]);
            buf.truncate(at + r.as_ref().map_or(0, |n| *n));
            match r {
                Ok(n) => return Wait::Ready(Ok(n > 0)),
                Err(e) if e.kind() == ErrorKind::Interrupted => {}
                Err(e) if sink.pager_wanted() && would_block(&self.file, &e) => {
                    wait_readable(&self.file);
                }
                Err(e) => return Wait::Ready(Err(e)),
            }
        }
    }

    fn read_guarded(&mut self, buf: &mut Vec<u8>, sink: &mut Sink) -> Wait<io::Result<bool>> {
        if self.chunks.is_none() {
            let mut file = match self.file.try_clone() {
                Ok(f) => f,
                Err(e) => return Wait::Ready(Err(e)),
            };
            // A rendezvous channel reads at most one chunk past what the pager received.
            let (tx, rx) = sync_channel(0);
            std::thread::spawn(move || {
                loop {
                    let mut chunk = vec![0; CHUNK];
                    let r = match file.read(&mut chunk) {
                        Ok(0) => return,
                        Ok(n) => {
                            chunk.truncate(n);
                            Ok(chunk)
                        }
                        Err(e) if e.kind() == ErrorKind::Interrupted => continue,
                        Err(e) if would_block(&file, &e) => {
                            wait_readable(&file);
                            continue;
                        }
                        Err(e) => Err(e),
                    };
                    let failed = r.is_err();
                    if tx.send(r).is_err() || failed {
                        return;
                    }
                }
            });
            self.chunks = Some(rx);
        }
        match wait_for(self.chunks.as_ref().unwrap(), sink) {
            Wait::PagerExited => Wait::PagerExited,
            Wait::Ready(None) => Wait::Ready(Ok(false)),
            Wait::Ready(Some(Err(e))) => Wait::Ready(Err(e)),
            Wait::Ready(Some(Ok(chunk))) => {
                buf.extend_from_slice(&chunk);
                Wait::Ready(Ok(true))
            }
        }
    }
}

/// `EAGAIN` from a descriptor that is really nonblocking, not from a socket timeout.
fn would_block(file: &File, e: &io::Error) -> bool {
    e.kind() == ErrorKind::WouldBlock
        && fcntl_getfl(file).is_ok_and(|f| f.contains(OFlags::NONBLOCK))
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
    if ready.is_err()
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
