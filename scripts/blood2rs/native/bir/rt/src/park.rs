//! Operating-system address wait/wake operations used by checked BIR Park.
use core::ffi::c_void;

// Native Blood uses the same address-wait ABI on all Darwin targets.
#[cfg(target_vendor = "apple")]
mod host {
    use super::c_void;
    unsafe extern "C" {
        fn os_sync_wait_on_address(
            addr: *mut c_void,
            expected: u64,
            size: usize,
            flags: u32,
        ) -> i32;
        fn os_sync_wake_by_address_any(addr: *mut c_void, size: usize, flags: u32) -> i32;
        fn os_sync_wake_by_address_all(addr: *mut c_void, size: usize, flags: u32) -> i32;
    }

    pub fn wait(addr: *mut c_void, expected: u32) {
        // SAFETY: Checked Blood's park primitive supplies an aligned, live four-byte atomic word
        // throughout the wait. BIR uses default process-local flags and ignores the return value.
        let _ = unsafe { os_sync_wait_on_address(addr, u64::from(expected), 4, 0) };
    }

    pub fn wake(addr: *mut c_void, all: bool) {
        if all {
            // SAFETY: BIR supplies a live aligned four-byte word that waiters can still access.
            let _ = unsafe { os_sync_wake_by_address_all(addr, 4, 0) };
        } else {
            // SAFETY: BIR supplies a live aligned four-byte word that a waiter can still access.
            let _ = unsafe { os_sync_wake_by_address_any(addr, 4, 0) };
        }
    }
}

#[cfg(any(target_os = "linux", target_os = "android"))]
mod host {
    use super::c_void;
    use core::ffi::c_long;

    #[cfg(target_arch = "aarch64")]
    const SYS_FUTEX: c_long = 98;
    #[cfg(target_arch = "x86_64")]
    const SYS_FUTEX: c_long = 202;
    const FUTEX_WAIT_PRIVATE: i32 = 128;
    const FUTEX_WAKE_PRIVATE: i32 = 129;

    unsafe extern "C" {
        fn syscall(number: c_long, ...) -> c_long;
    }

    pub fn wait(addr: *mut c_void, expected: u32) {
        // SAFETY: BIR supplies a live aligned four-byte atomic word; FUTEX_WAIT_PRIVATE uses
        // its supplied expected value and the null timeout, ignoring uaddr2 and val3.
        let _ = unsafe {
            syscall(
                SYS_FUTEX,
                addr,
                FUTEX_WAIT_PRIVATE,
                expected,
                0usize,
                0usize,
                0i32,
            )
        };
    }

    pub fn wake(addr: *mut c_void, all: bool) {
        let n = if all { i32::MAX } else { 1 };
        // SAFETY: BIR supplies a live aligned four-byte atomic word. FUTEX_WAKE_PRIVATE reads
        // the count, ignores the remaining optional arguments, and does not use the word after return.
        let _ = unsafe { syscall(SYS_FUTEX, addr, FUTEX_WAKE_PRIVATE, n, 0usize, 0usize, 0i32) };
    }
}

#[cfg(target_os = "windows")]
mod host {
    use super::c_void;

    #[link(name = "Synchronization")]
    unsafe extern "system" {
        fn WaitOnAddress(addr: *mut c_void, cmp: *const u32, size: usize, millis: u32) -> i32;
        fn WakeByAddressSingle(addr: *mut c_void);
        fn WakeByAddressAll(addr: *mut c_void);
    }

    pub fn wait(addr: *mut c_void, expected: u32) {
        // SAFETY: BIR supplies a live aligned four-byte atomic word. The comparison word is live
        // on this stack while the unbounded wait executes.
        let _ = unsafe { WaitOnAddress(addr, &expected, 4, u32::MAX) };
    }

    pub fn wake(addr: *mut c_void, all: bool) {
        if all {
            // SAFETY: BIR supplies a live aligned four-byte word that waiters can still access.
            unsafe { WakeByAddressAll(addr) };
        } else {
            // SAFETY: BIR supplies a live aligned four-byte word that a waiter can still access.
            unsafe { WakeByAddressSingle(addr) };
        }
    }
}

#[cfg(any(
    target_vendor = "apple",
    target_os = "linux",
    target_os = "android",
    target_os = "windows"
))]
pub fn wait(addr: u64, expected: u32) {
    host::wait(
        core::ptr::with_exposed_provenance_mut(addr as usize),
        expected,
    );
}

#[cfg(any(
    target_vendor = "apple",
    target_os = "linux",
    target_os = "android",
    target_os = "windows"
))]
pub fn wake(addr: u64, all: bool) {
    host::wake(core::ptr::with_exposed_provenance_mut(addr as usize), all);
}
