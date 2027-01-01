//! Process diagnostics for program entry. C export trap recovery is a separate ABI.

#[cfg(unix)]
use core::ffi::{c_char, c_int, c_void};
#[cfg(unix)]
use std::io::{self, Write};

#[cfg(unix)]
unsafe extern "C" {
    fn _exit(status: c_int) -> !;
    fn fflush(stream: *mut c_void) -> c_int;
    fn dup2(from: c_int, to: c_int) -> c_int;
    fn printf(format: *const c_char, ...) -> c_int;
}

#[cfg(target_os = "macos")]
unsafe extern "C" {
    fn _NSGetArgc() -> *mut c_int;
    fn _NSGetArgv() -> *mut *mut *mut c_char;
}

/// The actual process-entry argc and argv words, including non-UTF-8 argument bytes.
/// The program entry captures these before any Blood code runs.
#[cfg(target_os = "macos")]
pub fn darwin_args() -> (u64, u64) {
    // SAFETY: At the checked program's process entry, Darwin's C runtime has initialized
    // these live cells. We read them once before generated code or its workers can run.
    let (argc, argv) = unsafe { (_NSGetArgc().read(), _NSGetArgv().read()) };
    (argc as u64, argv.expose_provenance() as u64)
}

#[cfg(unix)]
#[cold]
pub fn diagnostic(message: core::fmt::Arguments<'_>) {
    let _ = writeln!(io::stderr().lock(), "{message}");
}

#[cfg(unix)]
#[cold]
pub fn trap(message: &str) -> ! {
    diagnostic(format_args!("{message}"));
    // SAFETY: Program-mode BIR traps are terminal. _exit needs no pointer and does not
    // unwind, run atexit handlers, or flush pending C streams after the trap.
    unsafe { _exit(101) }
}

#[cfg(unix)]
pub fn flush_c_streams() {
    // SAFETY: C's fflush accepts NULL to request flushing all open output streams.
    unsafe { fflush(core::ptr::null_mut()) };
}

#[cfg(unix)]
#[cold]
pub fn start_failure(name: &'static str) {
    let len = c_int::try_from(name.len()).expect("checked Blood failure name length");
    flush_c_streams();
    // SAFETY: The entry shim is the process root. Descriptors 1 and 2 are its stdout
    // and stderr. The checked name is static and readable through the printf precision.
    unsafe {
        dup2(2, 1);
        printf(
            c"blood failure: %.*s".as_ptr(),
            len,
            name.as_ptr().cast::<c_char>(),
        );
    }
}

#[cfg(unix)]
#[cold]
pub fn finish_failure() -> ! {
    // SAFETY: The C format is static and has no substitutions.
    unsafe { printf(c"\n".as_ptr()) };
    flush_c_streams();
    // SAFETY: The entry shim has already handled the result and its owned payload.
    unsafe { _exit(1) }
}

#[cfg(all(test, target_os = "macos"))]
mod tests {
    use super::darwin_args;
    use core::ffi::{CStr, c_char};
    use std::os::unix::ffi::OsStrExt;

    #[test]
    fn process_words_are_the_c_runtime_argument_table() {
        let (argc, argv) = darwin_args();
        let args: Vec<_> = std::env::args_os().collect();
        assert_eq!(argc, args.len() as u64);
        let table = core::ptr::with_exposed_provenance::<*const c_char>(argv as usize);
        for (i, arg) in args.iter().enumerate() {
            // SAFETY: Darwin supplies argc live, non-null pointers to terminated argv strings.
            let actual = unsafe { CStr::from_ptr(table.add(i).read()) };
            assert_eq!(actual.to_bytes(), arg.as_bytes());
        }
    }
}
