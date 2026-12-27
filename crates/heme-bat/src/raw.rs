//! What Blood's `extern service PagerSigSym` declares: threads and signals of the C library, and
//! the two functions that the C library calls. The rules for the forms are those of `heme_rt::raw`.
pub mod pager_sig_sym {
    use crate::{bbat_on_sigchld, bbat_pager_watch};
    use heme_rt::SigSet;
    use std::ffi::c_void;

    const _: () = assert!(size_of::<libc::sigset_t>() <= size_of::<SigSet>());
    const _: () = assert!(align_of::<libc::sigset_t>() <= align_of::<SigSet>());
    const _: () = assert!(size_of::<libc::pthread_t>() == size_of::<u64>());

    /// It only has to exist, so that a blocking call ends with `EINTR`.
    extern "C" fn sigchld_entry(sig: i32) {
        bbat_on_sigchld(sig);
    }
    extern "C" fn watch_entry(arg: *mut c_void) -> *mut c_void {
        bbat_pager_watch(arg as u64) as *mut c_void
    }
    /// The address of the handler, for `sigaction`.
    pub fn on_sigchld() -> u64 {
        sigchld_entry as extern "C" fn(i32) as usize as u64
    }
    /// Starts `bbat_pager_watch(arg)` in a thread of its own.
    pub fn create(tid: &mut u64, arg: u64) -> i32 {
        let mut made: libc::pthread_t = 0 as _;
        // SAFETY: the entry has the form that the call asks for, and takes a number, not a place in
        // memory. `made` is valid for the answer.
        let rc = unsafe {
            libc::pthread_create(&mut made, std::ptr::null(), watch_entry, arg as *mut c_void)
        };
        *tid = made as u64;
        rc
    }
    /// Waits for a thread from [`create`]. Blood joins each of them once.
    pub(crate) fn join(tid: u64) -> i32 {
        // SAFETY: `tid` comes from `create` and was not joined yet.
        unsafe { libc::pthread_join(tid as libc::pthread_t, std::ptr::null_mut()) }
    }
    pub fn self_id() -> u64 {
        // SAFETY: the call has no conditions.
        unsafe { libc::pthread_self() as u64 }
    }
    /// Sends `sig` to a thread that still runs: the watcher ends before the one it wakes.
    pub(crate) fn kill_thread(tid: u64, sig: i32) -> i32 {
        // SAFETY: `tid` is the caller of `create`, which joins the watcher before it ends.
        unsafe { libc::pthread_kill(tid as libc::pthread_t, sig) }
    }
    pub fn sigmask(how: i32, set: &SigSet, old: &mut SigSet) -> i32 {
        // SAFETY: both are at least as large and as aligned as `sigset_t`, as checked above, and
        // any bits are a valid value of it.
        unsafe {
            libc::pthread_sigmask(
                how,
                std::ptr::from_ref(set).cast(),
                std::ptr::from_mut(old).cast(),
            )
        }
    }
}

/// What `extern service GitEnvTestSys` declares. Only a test uses it, in a child with one thread.
#[cfg(test)]
pub(crate) mod git_env_test_sys {
    use heme_rt::CStr;

    fn at(text: CStr) -> *const libc::c_char {
        let CStr::Raw(addr) = text;
        std::ptr::with_exposed_provenance(addr as usize)
    }
    pub fn setenv(name: CStr, value: CStr, overwrite: i32) -> i32 {
        // SAFETY: a `CStr` is the address of a text with a NUL at its end, and the child has no
        // other thread that reads the environment.
        unsafe { libc::setenv(at(name), at(value), overwrite) }
    }
    pub fn unsetenv(name: CStr) -> i32 {
        // SAFETY: as above.
        unsafe { libc::unsetenv(at(name)) }
    }
}
