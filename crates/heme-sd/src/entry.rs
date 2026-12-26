//! Process entry and the standard streams.
//!
//! Rust's runtime opens `/dev/null` in place of a standard stream that was closed by the parent,
//! so losing all output would look like a success. The program therefore starts at the C entry
//! point and fills such a gap itself, in a way that makes every use of the stream fail.
#[cfg(not(test))]
use std::{fs::File, io, os::fd::AsFd};

#[cfg(not(test))]
/// Occupies closed standard descriptors with `/dev/null`, opened for the opposite direction.
/// Reads and writes then fail with `EBADF`, as on the closed descriptor, and no file opened later
/// can take the number of a standard stream and receive its output.
fn guard_standard_streams() {
    for (fd, mode) in [
        (0, libc::O_WRONLY),
        (1, libc::O_RDONLY),
        (2, libc::O_RDONLY),
    ] {
        // SAFETY: both calls only take integers and a NUL-terminated constant. `open` returns
        // the lowest free descriptor, which is `fd` because the lower ones are in use by now.
        unsafe {
            if libc::fcntl(fd, libc::F_GETFD) == -1 {
                libc::open(c"/dev/null".as_ptr(), mode);
            }
        }
    }
}

#[cfg(not(test))]
pub fn prepare() {
    guard_standard_streams();
    // SAFETY: ignoring a signal installs no handler. Writes to a closed pipe then fail with EPIPE.
    unsafe { libc::signal(libc::SIGPIPE, libc::SIG_IGN) };
}

#[cfg(not(test))]
/// Copies the arguments after the program name.
///
/// # Safety
///
/// `argv` must point to `argc` valid NUL-terminated strings.
pub unsafe fn arguments(argc: libc::c_int, argv: *const *const libc::c_char) -> Vec<Vec<u8>> {
    (1..usize::try_from(argc).unwrap_or(0))
        .map(|i| {
            // SAFETY: `i` is below `argc`, and the caller vouches for the strings.
            unsafe { std::ffi::CStr::from_ptr(*argv.add(i)) }
                .to_bytes()
                .to_vec()
        })
        .collect()
}

#[cfg(not(test))]
/// A standard stream as a plain file. The types in `std::io` add buffering and take `EBADF` for
/// the end of input or a successful write.
pub fn plain(stream: impl AsFd) -> io::Result<File> {
    Ok(File::from(stream.as_fd().try_clone_to_owned()?))
}
