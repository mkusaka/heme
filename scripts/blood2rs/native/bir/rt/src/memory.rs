//! Byte-addressed operations on Blood's integer pointer words.
#[cfg(any(target_os = "macos", target_os = "linux", target_os = "android"))]
#[path = "arena_host.rs"]
pub mod arena;
#[path = "runtime_cells.rs"]
pub mod cells;
#[path = "runtime_state.rs"]
pub mod state;
#[cfg(unix)]
#[path = "host_traps.rs"]
pub mod traps;
#[path = "host_views.rs"]
pub mod views;

use core::{
    ffi::c_void,
    ptr,
    sync::atomic::{AtomicU64, Ordering},
};

unsafe extern "C" {
    fn malloc(size: usize) -> *mut c_void;
    fn free(ptr: *mut c_void);
    fn memcmp(lhs: *const c_void, rhs: *const c_void, len: usize) -> i32;
}

#[inline]
fn byte_ptr(base: u64, off: u64) -> *mut u8 {
    ptr::with_exposed_provenance_mut::<u8>(base as usize).wrapping_add(off as usize)
}

#[inline]
pub fn alloc(size: u64) -> u64 {
    // SAFETY: RtAlloc passes a size only. Blood checks the resulting pointer before use.
    unsafe { malloc(size as usize) }.expose_provenance() as u64
}

#[inline]
pub fn dealloc(addr: u64) {
    // SAFETY: Blood's runtime passes null or a live libc allocation base once, with no further uses.
    unsafe { free(byte_ptr(addr, 0).cast()) }
}

#[inline]
pub fn load_u8(base: u64, off: u64) -> u8 {
    // SAFETY: Blood's runtime provides a live one-byte read of initialized data.
    unsafe { byte_ptr(base, off).read() }
}

#[inline]
pub fn load_u64(base: u64, off: u64) -> u64 {
    // SAFETY: Blood's runtime provides eight initialized bytes. BIR only promises byte alignment.
    unsafe { byte_ptr(base, off).cast::<u64>().read_unaligned() }
}

#[inline]
pub fn store_u8(base: u64, off: u64, val: u8) {
    // SAFETY: Blood's runtime provides a live writable byte, with no conflicting access.
    unsafe { byte_ptr(base, off).write(val) }
}

#[inline]
pub fn store_u64(base: u64, off: u64, val: u64) {
    // SAFETY: Blood's runtime provides eight writable bytes, with no conflicting access.
    unsafe { byte_ptr(base, off).cast::<u64>().write_unaligned(val) }
}

#[inline]
pub fn copy(dst: u64, doff: u64, src: u64, soff: u64, len: u64) {
    if len == 0 {
        return;
    }
    // SAFETY: For a nonempty RtMemcpy Blood's runtime provides disjoint live ranges of len bytes.
    unsafe { ptr::copy_nonoverlapping(byte_ptr(src, soff), byte_ptr(dst, doff), len as usize) }
}

#[inline]
pub fn move_bytes(dst: u64, doff: u64, src: u64, soff: u64, len: u64) {
    if len == 0 {
        return;
    }
    // SAFETY: For a nonempty RtMemmove Blood's runtime provides live ranges of len bytes;
    // these can overlap because ptr::copy, like memmove, permits overlap.
    unsafe { ptr::copy(byte_ptr(src, soff), byte_ptr(dst, doff), len as usize) }
}

#[inline]
pub fn compare(lhs: u64, rhs: u64, len: u64) -> i32 {
    if len == 0 {
        return 0;
    }
    // SAFETY: Blood's runtime provides initialized byte ranges of len bytes. Calling libc keeps
    // even the magnitude of the C result rather than reducing it to an ordering.
    unsafe {
        memcmp(
            byte_ptr(lhs, 0).cast(),
            byte_ptr(rhs, 0).cast(),
            len as usize,
        )
    }
}

#[inline]
pub fn atomic_load_u64(base: u64, off: u64) -> u64 {
    // SAFETY: Blood provides a live, 8-aligned word obeying Rust's matching-size atomic rules.
    unsafe { AtomicU64::from_ptr(byte_ptr(base, off).cast()).load(Ordering::Acquire) }
}

#[inline]
pub fn atomic_store_u64(base: u64, off: u64, val: u64) {
    // SAFETY: Blood provides a live, 8-aligned word obeying Rust's matching-size atomic rules.
    unsafe { AtomicU64::from_ptr(byte_ptr(base, off).cast()).store(val, Ordering::Release) }
}

#[inline]
pub fn atomic_add_i64(base: u64, off: u64, delta: i64) -> i64 {
    // SAFETY: Blood provides a live, 8-aligned word obeying Rust's matching-size atomic rules.
    unsafe {
        AtomicU64::from_ptr(byte_ptr(base, off).cast()).fetch_add(delta as u64, Ordering::AcqRel)
            as i64
    }
}
