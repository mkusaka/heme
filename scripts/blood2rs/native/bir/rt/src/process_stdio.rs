//! Process-mode POSIX descriptor reservation, before the checked main.

use core::ffi::{c_char, c_int};

unsafe extern "C" {
    fn fcntl(fd: c_int, command: c_int, ...) -> c_int;
    fn open(path: *const c_char, flags: c_int, ...) -> c_int;
    fn close(fd: c_int) -> c_int;
    fn dup2(from: c_int, to: c_int) -> c_int;
    fn pipe(pair: *mut c_int) -> c_int;

    #[cfg_attr(target_vendor = "apple", link_name = "__error")]
    #[cfg_attr(target_os = "linux", link_name = "__errno_location")]
    #[cfg_attr(target_os = "android", link_name = "__errno")]
    fn errno_address() -> *mut c_int;
}

const EINTR: c_int = 4;
const F_GETFD: c_int = 1;
const O_RDONLY: c_int = 0;
const O_WRONLY: c_int = 1;

fn startup_trap() -> ! {
    #[cfg(target_arch = "aarch64")]
    // SAFETY: An unrecoverable native startup failure executes a hardware trap.
    unsafe {
        core::arch::asm!("brk #1", options(noreturn, nostack));
    }
    #[cfg(target_arch = "x86_64")]
    // SAFETY: An unrecoverable native startup failure executes a hardware trap.
    unsafe {
        core::arch::asm!("ud2", options(noreturn, nostack));
    }
    #[cfg(not(any(target_arch = "aarch64", target_arch = "x86_64")))]
    std::process::abort();
}

fn retry_interrupted(mut call: impl FnMut() -> c_int, errno: *const c_int) -> c_int {
    loop {
        let result = call();
        // SAFETY: The startup caller supplies this thread's live errno cell.
        if result >= 0 || unsafe { errno.read() } != EINTR {
            return result;
        }
    }
}

/// Reserves closed fds 0, 1 and 2 without CLOEXEC, preserving the initial errno.
/// Do not try to mend a descriptor after checked code or its workers start.
#[doc(hidden)]
pub extern "C" fn reserve_startup_stdio() {
    // SAFETY: C startup has initialized this thread's errno cell before constructors.
    let errno = unsafe { errno_address() };
    // SAFETY: errno remains live on the same thread throughout this routine.
    let initial_errno = unsafe { errno.read() };
    for fd in 0..3 {
        // SAFETY: F_GETFD does not take a variadic third argument or a pointer.
        if retry_interrupted(|| unsafe { fcntl(fd, F_GETFD) }, errno) >= 0 {
            continue;
        }
        let mode = if fd == 0 { O_RDONLY } else { O_WRONLY };
        // SAFETY: The C string is static; the modes do not include O_CREAT.
        let mut got = retry_interrupted(|| unsafe { open(c"/dev/null".as_ptr(), mode) }, errno);
        if got < 0 {
            let mut pair = [0, 0];
            // SAFETY: pipe writes two descriptors to this live two-element array.
            if unsafe { pipe(pair.as_mut_ptr()) } != 0 {
                startup_trap();
            }
            let [reader, writer] = pair;
            if writer == fd {
                // SAFETY: Both numbers are the live descriptors returned by pipe.
                if retry_interrupted(|| unsafe { dup2(reader, fd) }, errno) < 0 {
                    startup_trap();
                }
                // SAFETY: dup2 left the original reader open. Close that original only.
                if unsafe { close(reader) } != 0 {
                    startup_trap();
                }
                continue;
            }
            // SAFETY: Closing the live writer leaves an EOF-only read end.
            if unsafe { close(writer) } != 0 {
                startup_trap();
            }
            got = reader;
        }
        // SAFETY: got is a live descriptor from open or pipe. A different descriptor
        // is not the one being reserved and must be closed, as in native startup.
        if got != fd && unsafe { close(got) } != 0 {
            startup_trap();
        }
    }
    // SAFETY: C startup supplied this thread's errno cell, which is still live.
    unsafe { errno.write(initial_errno) };
}
