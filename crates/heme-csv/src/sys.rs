//! Standard descriptors that were closed at startup.
use std::sync::atomic::{AtomicI32, Ordering};

/// Bit `fd` is set when standard descriptor `fd` was closed at startup.
static CLOSED: AtomicI32 = AtomicI32::new(0);

/// Before `main`, Rust's runtime opens `/dev/null` on closed standard
/// descriptors, so a loader-time constructor has to record them.
extern "C" fn remember_closed() {
    for fd in 0..=1 {
        // SAFETY: F_GETFD takes no pointers and fails cleanly on a closed descriptor.
        if unsafe { libc::fcntl(fd, libc::F_GETFD) } == -1 {
            CLOSED.fetch_or(1 << fd, Ordering::Relaxed);
        }
    }
}

#[used]
#[cfg_attr(
    target_vendor = "apple",
    unsafe(link_section = "__DATA,__mod_init_func")
)]
#[cfg_attr(not(target_vendor = "apple"), unsafe(link_section = ".init_array"))]
static CONSTRUCTOR: extern "C" fn() = remember_closed;

/// The error that using standard descriptor `fd` should have produced.
pub fn check_open(fd: i32) -> std::io::Result<()> {
    if CLOSED.load(Ordering::Relaxed) & 1 << fd == 0 {
        Ok(())
    } else {
        Err(std::io::Error::from_raw_os_error(libc::EBADF))
    }
}
