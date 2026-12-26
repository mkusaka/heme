//! Which standard descriptors were closed when the process started. The Rust runtime reopens
//! them on `/dev/null` before `main`, which would turn an error into lost output or empty input.
use std::io;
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
pub fn check(fd: u8) -> io::Result<()> {
    if CLOSED.load(Ordering::Relaxed) & (1 << fd) != 0 {
        return Err(io::Error::from_raw_os_error(libc::EBADF));
    }
    Ok(())
}

/// `check` for a path that names a standard descriptor, such as `/dev/stdin` or `/dev/fd/0`.
pub fn check_path(path: &[u8]) -> io::Result<()> {
    if !path.starts_with(b"/") {
        return Ok(());
    }
    let parts: Vec<&[u8]> = path
        .split(|b| *b == b'/')
        .filter(|p| !matches!(*p, b"" | b"."))
        .collect();
    match parts[..] {
        [b"dev", b"stdin"] => check(0),
        [b"dev", b"stdout"] => check(1),
        [b"dev", b"stderr"] => check(2),
        [b"dev", b"fd", [n @ b'0'..=b'2']] | [b"proc", b"self", b"fd", [n @ b'0'..=b'2']] => {
            check(n - b'0')
        }
        _ => Ok(()),
    }
}
