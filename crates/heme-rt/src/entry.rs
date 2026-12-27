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

/// Takes the place of the functions of the system that unwind a stack, in programs that abort on a panic. A stop of such a
/// program prints one line and ends it (`trap.rs`), so nobody asks for a backtrace. The standard library still brings the code
/// that would find the names for one, and with it 24 more functions that the system has to look up at every start.
///
/// Link such a program with LTO. Without it, Linux shows these names to shared libraries as well (`nm -D --defined-only`).
#[macro_export]
macro_rules! no_backtrace {
    () => {
        // Some linkers export a function of a program that has the name of one in a shared library, and that library would find it.
        // `lld` does so always, others without `lto`. Nothing outside of the program is to see these.
        #[cfg(all(not(test), panic = "abort", not(target_vendor = "apple")))]
        core::arch::global_asm!(
            ".hidden _Unwind_Backtrace", ".hidden _Unwind_GetDataRelBase", ".hidden _Unwind_GetIP", ".hidden _Unwind_GetIPInfo",
            ".hidden _Unwind_GetLanguageSpecificData", ".hidden _Unwind_GetRegionStart", ".hidden _Unwind_GetTextRelBase",
            ".hidden _Unwind_Resume", ".hidden _Unwind_SetGR", ".hidden _Unwind_SetIP",
        );
        /// Answers that the stack has ended.
        // SAFETY: the name is the one of the unwinder of the system, and this is meant to take its place in the program: it has the
        // same signature, touches nothing, and answers `_URC_END_OF_STACK`, as the original does behind the last frame.
        #[cfg(all(not(test), panic = "abort"))]
        #[unsafe(no_mangle)]
        extern "C" fn _Unwind_Backtrace(_: *mut std::ffi::c_void, _: *mut std::ffi::c_void) -> std::ffi::c_int {
            5
        }
        $crate::no_backtrace!(@never _Unwind_GetDataRelBase _Unwind_GetIP _Unwind_GetIPInfo _Unwind_GetLanguageSpecificData
            _Unwind_GetRegionStart _Unwind_GetTextRelBase _Unwind_Resume _Unwind_SetGR _Unwind_SetIP);
    };
    (@never $($name:ident)*) => {$(
        /// Only code that unwinds calls it, and none runs in a program that aborts.
        // SAFETY: the name is the one of the unwinder of the system, and this is meant to take its place in the program. It reads
        // none of the arguments that a caller passes and never returns, so no caller sees a wrong answer.
        #[cfg(all(not(test), panic = "abort"))]
        #[unsafe(no_mangle)]
        extern "C" fn $name() -> ! {
            std::process::abort()
        }
    )*};
}

/// Defines the C function `main`. The crate needs `#![cfg_attr(not(test), no_main)]`.
///
/// A program that was measured to gain from it names the allocator that keeps small blocks as well:
/// `main!(run, heme_rt::heme_alloc::SmallHeap)`.
#[macro_export]
macro_rules! main {
    ($run:path) => {
        $crate::main!($run, $crate::heme_alloc::Heap);
    };
    ($run:path, $heap:path) => {
        /// Blood's rules for blocks of memory.
        #[cfg(not(test))]
        #[global_allocator]
        static HEAP: $heap = $heap;

        $crate::no_backtrace!();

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

/// Opens something that can be neither read, written, nor opened anew by the name of its number.
///
/// A directory alone is not enough: on Linux `/dev/fd/2` leads to it, and a program that searches directories would search it.
fn nothing() -> libc::c_int {
    // On Linux a symbolic link itself. `/dev/fd` needs `/proc` as well, so without it there is no name either.
    #[cfg(target_os = "linux")]
    let (path, how) = (c"/proc/self", libc::O_PATH | libc::O_NOFOLLOW);
    // On macOS a directory that is only for looking up names in it: `/dev/fd/2` asks for the rights that were asked for here.
    #[cfg(target_os = "macos")]
    let (path, how) = (c"/", libc::O_SEARCH);
    #[cfg(not(any(target_os = "linux", target_os = "macos")))]
    let (path, how) = (c"/", libc::O_RDONLY | libc::O_DIRECTORY);
    // SAFETY: the calls take integers and constant C strings.
    unsafe {
        let got = libc::open(path.as_ptr(), how);
        if got == -1 {
            return libc::open(c"/".as_ptr(), libc::O_RDONLY | libc::O_DIRECTORY);
        }
        got
    }
}

/// Occupies a closed standard output and standard error with [`nothing`], so that no file that is opened later can take the
/// number and receive the output. A closed standard input stays closed: a file that takes its number is only read from where
/// the program asks for it.
fn guard_standard_streams() {
    for fd in [1, 2] {
        // SAFETY: the call only takes integers.
        if unsafe { libc::fcntl(fd, libc::F_GETFD) } != -1 {
            continue;
        }
        // With a closed standard input the lowest free number is 0 and not `fd`.
        let got = nothing();
        if got != -1 && got != fd {
            // SAFETY: the calls only take integers. `fd` is closed, and `got` is ours.
            unsafe {
                libc::dup2(got, fd);
                libc::close(got);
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

/// Null, or the array of the environment's entries, which ends with a null pointer.
fn environ_start() -> *const *const c_char {
    #[cfg(target_os = "macos")]
    // SAFETY: the function has no preconditions and answers the address of `environ`.
    let at = unsafe { *libc::_NSGetEnviron() }
        .cast_const()
        .cast::<*const c_char>();
    #[cfg(not(target_os = "macos"))]
    unsafe extern "C" {
        static environ: *const *const c_char;
    }
    #[cfg(not(target_os = "macos"))]
    // SAFETY: the C library defines `environ` before the program starts.
    let at = unsafe { environ };
    at
}

/// The `i`th entry of the environment. The others are passed over without a copy: a program that
/// starts another one reads all entries this way, one after the other.
pub fn environ_entry(i: usize) -> Option<Vec<u8>> {
    let mut at = environ_start();
    // SAFETY: as in `environ`. The pointer moves on only from an entry that is not the last.
    unsafe {
        if at.is_null() {
            return None;
        }
        for _ in 0..i {
            if (*at).is_null() {
                return None;
            }
            at = at.add(1);
        }
        (!(*at).is_null()).then(|| CStr::from_ptr(*at).to_bytes().to_vec())
    }
}

/// The environment as it is in memory, entries without `=` too.
pub fn environ() -> Vec<Vec<u8>> {
    let mut at = environ_start();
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

#[cfg(test)]
mod environ_tests {
    #[test]
    fn environ_entry_answers_each_entry_in_order_and_none_past_the_last() {
        let all = super::environ();
        assert!(!all.is_empty());
        for (i, entry) in all.iter().enumerate() {
            assert_eq!(super::environ_entry(i).as_ref(), Some(entry));
        }
        assert_eq!(super::environ_entry(all.len()), None);
        assert_eq!(super::environ_entry(all.len() + 1), None);
    }
}
