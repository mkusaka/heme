//! How a program starts.
//!
//! Rust's runtime ignores `SIGPIPE`, and Blood does not. A program therefore starts at the C entry
//! point:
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

/// Occupies every closed standard stream with `/dev/null`, so that no file that is opened later takes its number:
/// `__blood_reserve_stdio_fds`, which the compiler of Blood puts in front of a program. The input is only readable then, and
/// the outputs only writable. Without `/dev/null` it is the end for reading of a pipe that nobody writes to.
fn reserve_standard_streams() {
    let interrupted = || std::io::Error::last_os_error().raw_os_error() == Some(libc::EINTR);
    for fd in 0..3 {
        let open = loop {
            // SAFETY: the call only takes integers.
            if unsafe { libc::fcntl(fd, libc::F_GETFD) } != -1 {
                break true;
            }
            if !interrupted() {
                break false;
            }
        };
        if open {
            continue;
        }
        let how = if fd == 0 {
            libc::O_RDONLY
        } else {
            libc::O_WRONLY
        };
        let mut got = loop {
            // SAFETY: a constant C string.
            let got = unsafe { libc::open(c"/dev/null".as_ptr(), how) };
            if got >= 0 || !interrupted() {
                break got;
            }
        };
        if got < 0 {
            got = end_of_a_pipe(fd);
        }
        // Every lower number is taken, so what is opened gets this one. If it does not, `fcntl` is forbidden.
        // SAFETY: `got` is ours and nobody else has it.
        if got != fd && unsafe { libc::close(got) } != 0 {
            std::process::abort();
        }
    }
}

/// The end for reading of a pipe without a writer, under the number `fd`.
#[cold]
fn end_of_a_pipe(fd: c_int) -> c_int {
    let mut ends = [0; 2];
    // SAFETY: the calls take integers and an array of two, and both ends are ours.
    unsafe {
        if libc::pipe(ends.as_mut_ptr()) != 0 {
            std::process::abort();
        }
        let [read, write] = ends;
        if write == fd {
            while libc::dup2(read, fd) < 0 {
                if std::io::Error::last_os_error().raw_os_error() != Some(libc::EINTR) {
                    std::process::abort();
                }
            }
            if libc::close(read) != 0 {
                std::process::abort();
            }
            return fd;
        }
        if libc::close(write) != 0 {
            std::process::abort();
        }
        read
    }
}

/// Runs before anything else in the program.
///
/// # Safety
///
/// `argv` must point to `argc` valid C strings.
pub unsafe fn start(argc: c_int, argv: *const *const c_char) {
    reserve_standard_streams();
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
