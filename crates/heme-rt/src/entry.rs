//! How a program starts.
//!
//! Rust's runtime opens `/dev/null` in place of a standard stream that is closed, so losing all
//! output would look like a success, and it ignores `SIGPIPE`. Blood does neither. A program
//! therefore starts at the C entry point:
//!
//! ```ignore
//! heme_rt::main!(run); // fn run() -> u8
//! ```
use std::ffi::{CStr, c_char, c_int};
use std::sync::OnceLock;

static ARGS: OnceLock<Vec<Vec<u8>>> = OnceLock::new();

/// Defines the C function `main`. The crate needs `#![cfg_attr(not(test), no_main)]`.
#[macro_export]
macro_rules! main {
    ($run:path) => {
        /// Blood's rules for large blocks.
        #[cfg(not(test))]
        #[global_allocator]
        static HEAP: $crate::heme_alloc::Heap = $crate::heme_alloc::Heap;

        /// The C entry point.
        ///
        /// # Safety
        ///
        /// `argv` must point to `argc` valid C strings, as the system guarantees.
        #[cfg(not(test))]
        #[unsafe(no_mangle)]
        pub unsafe extern "C" fn main(
            argc: std::ffi::c_int,
            argv: *const *const std::ffi::c_char,
        ) -> std::ffi::c_int {
            // SAFETY: the system passes the process arguments.
            unsafe { $crate::entry::start(argc, argv) };
            std::ffi::c_int::from($run())
        }
    };
}

/// Occupies closed standard descriptors with `/dev/null`, opened for the opposite direction. Reads
/// and writes then fail with `EBADF`, as on a closed descriptor, and no file that is opened later
/// can take the number of a standard stream and receive its output.
fn guard_standard_streams() {
    for (fd, mode) in [
        (0, libc::O_WRONLY),
        (1, libc::O_RDONLY),
        (2, libc::O_RDONLY),
    ] {
        // SAFETY: both calls only take integers and a constant C string. `open` returns the lowest
        // free descriptor, which is `fd` because the lower ones are in use by now.
        unsafe {
            if libc::fcntl(fd, libc::F_GETFD) == -1 {
                libc::open(c"/dev/null".as_ptr(), mode);
            }
        }
    }
}

/// Runs before anything else in the program.
///
/// # Safety
///
/// `argv` must point to `argc` valid C strings.
pub unsafe fn start(argc: c_int, argv: *const *const c_char) {
    guard_standard_streams();
    crate::trap::install();
    let args = (0..usize::try_from(argc).unwrap_or(0)).map(|i| {
        // SAFETY: `i` is below `argc`, and the caller vouches for the strings.
        unsafe { CStr::from_ptr(*argv.add(i)) }.to_bytes().to_vec()
    });
    let _ = ARGS.set(args.collect());
}

/// The `i`th word of the command line, the name of the program first.
pub fn argument(i: usize) -> Option<Vec<u8>> {
    use std::os::unix::ffi::OsStringExt;
    match ARGS.get() {
        Some(args) => args.get(i).cloned(),
        // A test, which starts with Rust's own `main`.
        None => std::env::args_os().nth(i).map(OsStringExt::into_vec),
    }
}

/// The environment as it is in memory, entries without `=` too.
pub fn environ() -> Vec<Vec<u8>> {
    #[cfg(target_os = "macos")]
    // SAFETY: the function has no preconditions and answers the address of `environ`.
    let mut at = unsafe { *libc::_NSGetEnviron() }.cast_const();
    #[cfg(not(target_os = "macos"))]
    unsafe extern "C" {
        static environ: *const *const c_char;
    }
    #[cfg(not(target_os = "macos"))]
    // SAFETY: the C library defines `environ` before the program starts.
    let mut at = unsafe { environ };
    let mut out = Vec::new();
    // SAFETY: `environ` is null or an array of C strings that ends with a null pointer. Nothing in
    // these programs changes the environment.
    unsafe {
        while !at.is_null() && !(*at).is_null() {
            out.push(CStr::from_ptr(*at).to_bytes().to_vec());
            at = at.add(1);
        }
    }
    out
}
