//! Thresholds of glibc's `malloc` (`tune_glibc_mmap`).
//!
//! By default glibc maps blocks of 128 KiB or more and raises that limit as they are freed. A
//! growing vector is then moved between the heap and mappings, and every new mapping costs page
//! faults. With both limits fixed, blocks of up to 32 MiB stay on the heap.
use std::ffi::{CStr, c_int};
use std::sync::atomic::{AtomicBool, AtomicU8, Ordering};

/// glibc's own limit. Smaller programs never call `mallopt`.
const TRIGGER: usize = 128 * 1024;
/// 32 MiB, and 64 KiB for headers and alignment.
const MMAP: c_int = 33_619_968;
/// Twice as much, as glibc itself would choose.
const TRIM: c_int = 67_239_936;

/// Set by the first call, whether or not it changes anything.
static DONE: AtomicBool = AtomicBool::new(false);

/// Whether a block of `size` bytes is the first large one. Later calls are always told no.
#[inline]
fn is_first(size: usize, done: &AtomicBool) -> bool {
    size >= TRIGGER && !done.load(Ordering::Acquire) && !done.swap(true, Ordering::AcqRel)
}

/// Fixes the limits before the first large block is made, unless the user chose some or another
/// thread runs. `mallopt` and reading the environment are only safe with one thread.
///
/// Runs inside of an allocation, so it must not allocate through Rust.
#[inline]
pub fn tune(size: usize) {
    if is_first(size, &DONE) {
        set_limits();
    }
}

/// From now on [`tune`] does nothing.
pub fn leave() {
    DONE.store(true, Ordering::Release);
}

#[cold]
fn set_limits() {
    if !single_threaded() || user_chose() {
        return;
    }
    // SAFETY: both parameters are documented, no lock of `malloc` is held, and there is one thread.
    unsafe {
        libc::mallopt(libc::M_MMAP_THRESHOLD, MMAP);
        libc::mallopt(libc::M_TRIM_THRESHOLD, TRIM);
    }
}

/// Whether glibc knows of no other thread. Before 2.32 it cannot tell, which counts as no.
fn single_threaded() -> bool {
    // SAFETY: the name is a C string. If the symbol exists, it is a `char` that lives as long as
    // the program and that other threads may write, so it is read as an atomic.
    unsafe {
        let flag = libc::dlsym(libc::RTLD_DEFAULT, c"__libc_single_threaded".as_ptr());
        !flag.is_null() && AtomicU8::from_ptr(flag.cast()).load(Ordering::Acquire) != 0
    }
}

/// Whether the environment sets one of the limits (`env_has_malloc_override`).
fn user_chose() -> bool {
    const NAMES: [&CStr; 3] = [
        c"MALLOC_MMAP_THRESHOLD_",
        c"MALLOC_TRIM_THRESHOLD_",
        c"GLIBC_TUNABLES",
    ];
    // SAFETY: the kernel answers without side effects. The names are C strings, and there is no other
    // thread that could change the environment.
    unsafe {
        // The environment of a program with raised rights is not to be trusted. glibc ignores it too.
        libc::getauxval(libc::AT_SECURE) == 0
            && NAMES
                .iter()
                .any(|name| !libc::getenv(name.as_ptr()).is_null())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tune_glibc_mmap_covers_32_mib_and_guard_with_2x_trim() {
        assert_eq!(TRIGGER, 131_072);
        assert!(MMAP as usize >= (32 << 20) + 8 + 64);
        assert_eq!(TRIM, MMAP * 2);
    }

    #[test]
    fn tune_glibc_mmap_ignores_sub_128_kib_allocations_and_latches_once() {
        let done = AtomicBool::new(false);
        assert!(!is_first(TRIGGER - 1, &done));
        assert!(!done.load(Ordering::Relaxed));
        assert!(is_first(TRIGGER, &done));
        assert!(done.load(Ordering::Relaxed));
        assert!(!is_first(TRIGGER * 2, &done));
    }
}
