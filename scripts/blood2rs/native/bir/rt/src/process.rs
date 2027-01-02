//! Process diagnostics for program entry. C export trap recovery is a separate ABI.

#[cfg(unix)]
use core::ffi::{c_char, c_int, c_void};
#[cfg(unix)]
use std::io::{self, Write};

#[cfg(any(target_vendor = "apple", target_os = "linux", target_os = "android"))]
#[path = "process_stdio.rs"]
mod stdio;
#[cfg(any(target_vendor = "apple", target_os = "linux", target_os = "android"))]
#[doc(hidden)]
pub use stdio::reserve_startup_stdio;

/// Run POSIX startup actions before any generated Blood body can execute.
#[cfg(any(target_vendor = "apple", target_os = "linux", target_os = "android"))]
#[doc(hidden)]
pub extern "C" fn init_native_program() {
    reserve_startup_stdio();
    #[cfg(all(
        target_pointer_width = "64",
        any(target_os = "macos", target_os = "linux", target_os = "android")
    ))]
    crate::thread_altstack::init_program();
}

#[cfg(unix)]
unsafe extern "C" {
    fn _exit(status: c_int) -> !;
    fn fflush(stream: *mut c_void) -> c_int;
    fn dup2(from: c_int, to: c_int) -> c_int;
    fn printf(format: *const c_char, ...) -> c_int;
    fn dprintf(fd: c_int, format: *const c_char, ...) -> c_int;
}

#[cfg(target_os = "macos")]
unsafe extern "C" {
    fn _NSGetArgc() -> *mut c_int;
    fn _NSGetArgv() -> *mut *mut *mut c_char;
}

/// Installs the C startup entry for a generated POSIX program. The binary
/// declares `#![no_main]` and passes a safe Rust function taking argc and the
/// exposed argv word. This preserves both C argv identity and inherited signal
/// dispositions rather than running Rust's process startup first.
#[cfg(unix)]
#[macro_export]
macro_rules! native_program_entry {
    ($run:path) => {
        // SAFETY: A default-priority constructor has the C void ABI and lives
        // in the platform's startup section, never in a BIR fragment or library.
        #[cfg(any(target_vendor = "apple", target_os = "linux", target_os = "android"))]
        #[cfg_attr(
            target_vendor = "apple",
            unsafe(link_section = "__DATA,__mod_init_func")
        )]
        #[cfg_attr(not(target_vendor = "apple"), unsafe(link_section = ".init_array"))]
        #[used]
        static __BLOOD_STARTUP_STDIO: extern "C" fn() = $crate::process::init_native_program;

        // SAFETY: The converter invokes this once at the binary root. The C
        // startup object expects its sole main symbol to use this POSIX ABI.
        #[unsafe(export_name = "main")]
        extern "C" fn __blood_program_main(
            argc: ::core::ffi::c_int,
            argv: *mut *mut ::core::ffi::c_char,
            _envp: *mut *mut ::core::ffi::c_char,
        ) -> ::core::ffi::c_int {
            $run(argc as u32 as u64, argv.expose_provenance() as u64)
        }
    };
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

const fn nul_terminated<const N: usize>(text: &str) -> [u8; N] {
    let input = text.as_bytes();
    assert!(N > 0 && N - 1 == input.len());
    let mut output = [0; N];
    let mut i = 0;
    while i < input.len() {
        output[i] = input[i];
        i += 1;
    }
    output
}

/// The relative native site format. Both the record and its C strings are
/// stored in one static, so neither offset needs a link-time relocation.
#[repr(C)]
pub struct Site<const OWNER: usize> {
    owner_offset: i32,
    expression: i32,
    owner: [u8; OWNER],
}

impl<const OWNER: usize> Site<OWNER> {
    pub const fn new(expression: i32, owner: &str) -> Self {
        Self {
            owner_offset: 8,
            expression,
            owner: nul_terminated(owner),
        }
    }

    pub fn word(&'static self) -> u64 {
        core::ptr::from_ref(self).expose_provenance() as u64
    }
}

#[repr(C)]
pub struct LocatedSite<const OWNER: usize, const LOCATION: usize> {
    owner_offset: i32,
    located: i32,
    location_offset: i32,
    owner: [u8; OWNER],
    location: [u8; LOCATION],
}

impl<const OWNER: usize, const LOCATION: usize> LocatedSite<OWNER, LOCATION> {
    pub const fn new(located: i32, owner: &str, location: &str) -> Self {
        assert!(OWNER <= i32::MAX as usize - 12);
        Self {
            owner_offset: 12,
            located,
            location_offset: 12 + OWNER as i32,
            owner: nul_terminated(owner),
            location: nul_terminated(location),
        }
    }

    pub fn word(&'static self) -> u64 {
        core::ptr::from_ref(self).expose_provenance() as u64
    }
}

#[cfg(unix)]
#[cold]
pub fn diagnostic(message: core::fmt::Arguments<'_>) {
    let _ = writeln!(io::stderr().lock(), "{message}");
}

#[cfg(unix)]
fn diagnostic_text(text: &str) -> Option<(c_int, *const c_char)> {
    let size = c_int::try_from(text.len()).ok()?;
    if text.as_bytes().contains(&0) {
        return None;
    }
    let ptr = if size == 0 {
        c"".as_ptr()
    } else {
        text.as_ptr().cast::<c_char>()
    };
    Some((size, ptr))
}

/// Contract diagnostics use the original stderr descriptor, not a Rust stream lock.
#[cfg(unix)]
#[cold]
pub fn contract_blame(caller: bool, owner: &str, expression: i32) {
    let role = if caller { c"caller" } else { c"callee" };
    if let Some((size, ptr)) = diagnostic_text(owner) {
        // SAFETY: The role and format are NUL-terminated, and the checked label is
        // readable for the full precision. The only other substitution is an int.
        unsafe {
            dprintf(
                2,
                c"blood blame: %s %.*s (expr %d)\n".as_ptr(),
                role.as_ptr(),
                size,
                ptr,
                expression,
            )
        };
    } else {
        let role = if caller { "caller" } else { "callee" };
        diagnostic(format_args!(
            "blood blame: {role} {owner} (expr {expression})"
        ));
    }
}

#[cfg(unix)]
#[cold]
pub fn trap(message: &str) -> ! {
    if let Some((size, ptr)) = diagnostic_text(message) {
        // SAFETY: The format is static and the message is readable for the full
        // precision. Native software traps write directly to descriptor 2.
        unsafe { dprintf(2, c"%.*s\n".as_ptr(), size, ptr) };
    } else {
        diagnostic(format_args!("{message}"));
    }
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

#[cfg(test)]
mod site_tests {
    use super::{LocatedSite, Site};

    #[test]
    fn site_words_point_to_native_relative_records() {
        static SITE: Site<6> = Site::new(9, "owner");
        static LOCATED: LocatedSite<6, 10> = LocatedSite::new(-2, "owner", "file:1234");
        assert_eq!(SITE.owner, *b"owner\0");
        assert_eq!(LOCATED.location, *b"file:1234\0");
        assert_eq!(
            SITE.owner_offset as usize,
            core::mem::offset_of!(Site<6>, owner)
        );
        assert_eq!(SITE.expression, 9);
        assert_eq!(
            LOCATED.owner_offset as usize,
            core::mem::offset_of!(LocatedSite<6, 10>, owner)
        );
        assert_eq!(
            LOCATED.location_offset as usize,
            core::mem::offset_of!(LocatedSite<6, 10>, location)
        );
        assert_eq!(LOCATED.located, -2);
        assert_eq!(SITE.word(), core::ptr::from_ref(&SITE).addr() as u64);
        assert_eq!(LOCATED.word(), core::ptr::from_ref(&LOCATED).addr() as u64);
    }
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
