//! `@budget(max_steps: n)` in tests: how much work a function may do.
//!
//! Blood counts the steps of its interpreter. A native program has none, so the instructions that
//! the processor completes stand for them, one for one. A step is one operation of Blood's
//! intermediate form with its check, and an optimized build needs less than one instruction for it:
//! 8000 nested links in `pkg/md`, for which the authors of Blood note 8 million steps, take 2.4
//! million instructions at `opt-level = 1`, and 200000 ampersands, for 150 million steps, take 32
//! million. The limits of these tests are far below what quadratic work would take, so they do not
//! have to be exact. A build with `opt-level = 0` can exceed them.
//!
//! Only macOS tells a process its own count without special rights. Elsewhere the absolute limit is
//! not checked, and [`growth`], which runs everywhere, compares processor time.
//!
//! The count is that of the whole process. `cargo nextest` runs each test in its own process; under
//! `cargo test`, tests that run at the same time are counted too, so run those with one thread.

/// Instructions that this process has completed.
#[cfg(target_os = "macos")]
#[allow(dead_code, reason = "Blood has it, and nothing here uses it")]
fn instructions() -> Option<u64> {
    let mut info = std::mem::MaybeUninit::<libc::rusage_info_v4>::zeroed();
    // SAFETY: the buffer has the type that this flavor asks for.
    let rc = unsafe {
        libc::proc_pid_rusage(
            libc::getpid(),
            libc::RUSAGE_INFO_V4,
            info.as_mut_ptr().cast(),
        )
    };
    // SAFETY: it was filled with zeroes before the call, which is a valid value.
    (rc == 0)
        .then(|| unsafe { info.assume_init() }.ri_instructions)
        .filter(|n| *n > 0)
}
#[cfg(not(target_os = "macos"))]
#[allow(dead_code, reason = "Blood has it, and nothing here uses it")]
fn instructions() -> Option<u64> {
    None
}
