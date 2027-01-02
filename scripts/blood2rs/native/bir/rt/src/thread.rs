//! Native thread-local identity and thread-exit registration.
use core::cell::Cell;

#[cfg(any(target_os = "macos", target_os = "linux", target_os = "android"))]
#[path = "thread_exit.rs"]
pub mod exit;

#[repr(C, align(16))]
struct ThreadId(Cell<u8>);

std::thread_local! {
    static IDENTITY: ThreadId = const { ThreadId(Cell::new(0)) };
}

/// The address of a TLS byte, unique among concurrently live threads, but not
/// required to be distinct from the address of a thread that has already exited.
#[inline]
pub fn current_id() -> u64 {
    IDENTITY.with(|id| id.0.as_ptr().expose_provenance() as u64)
}
