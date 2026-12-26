//! Which standard descriptors were closed when the process started. The Rust runtime reopens them
//! on `/dev/null` before `main`. That keeps later files away from descriptors 0 to 2, but it would
//! also turn a write error into silently lost output.
use std::sync::atomic::{AtomicU8, Ordering};

static CLOSED: AtomicU8 = AtomicU8::new(0);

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

/// `EBADF` if standard descriptor `fd` was closed at startup.
pub fn check(fd: u8) -> std::io::Result<()> {
    if CLOSED.load(Ordering::Relaxed) & (1 << fd) != 0 {
        return Err(std::io::Error::from_raw_os_error(libc::EBADF));
    }
    Ok(())
}

/// Standard output as a plain file. `std::io::Stdout` reports success when the descriptor cannot be
/// written, for example with `1</dev/null`, and the output would be lost silently.
pub fn stdout() -> std::io::Result<std::fs::File> {
    use std::os::fd::AsFd;
    check(1)?;
    let fd = std::io::stdout().as_fd().try_clone_to_owned()?;
    Ok(std::fs::File::from(fd))
}

/// Makes writes to a standard output that was closed at startup fail. The Rust runtime reopened it
/// on `/dev/null` for writing, and the engine writes to the descriptor itself.
pub fn refuse_closed_stdout() {
    if check(1).is_ok() {
        return;
    }
    // SAFETY: the path is NUL-terminated, and descriptor 1 is replaced before anything uses it.
    unsafe {
        let fd = libc::open(c"/dev/null".as_ptr(), libc::O_RDONLY);
        if fd >= 0 {
            libc::dup2(fd, 1);
            libc::close(fd);
        }
    }
}
