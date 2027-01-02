//! Native process/thread arena block allocation. Scratch growth, items and drops are checked
//! Blood runtime units, not Rust allocations with a different layout or lifetime.
use core::ffi::c_void;
use core::ptr;

#[cfg(target_pointer_width = "64")]
#[path = "arena_drop.rs"]
pub mod drops;

#[cfg(any(target_os = "linux", target_os = "android"))]
mod host {
    use super::{c_void, ptr};
    use core::ffi::c_int;

    unsafe extern "C" {
        fn mmap(
            address: *mut c_void,
            bytes: usize,
            protection: c_int,
            flags: c_int,
            file: c_int,
            offset: i64,
        ) -> *mut c_void;
        fn munmap(address: *mut c_void, bytes: usize) -> c_int;
    }

    pub fn allocate(bytes: usize, header: usize) -> Option<*mut u8> {
        let total = bytes
            .checked_add(header)
            .filter(|&n| n <= isize::MAX as usize)?;
        // SAFETY: The compiler specifies Linux's private anonymous mapping ABI. No file is
        // opened, the OS chooses the address, and total is a nonzero representable byte count.
        let base = unsafe { mmap(ptr::null_mut(), total, 3, 0x22, -1, 0) }.cast::<u8>();
        if base.is_null() || base.addr() == usize::MAX {
            return None;
        }
        // SAFETY: The fresh anonymous mapping is writable and has header bytes before the
        // arena payload. Its native padded prefix begins with the total length as a u64.
        unsafe { base.cast::<u64>().write(total as u64) };
        Some(base.wrapping_add(header))
    }

    pub fn release(payload: *mut u8, header: usize) {
        let base = payload.wrapping_sub(header);
        // SAFETY: Checked teardown calls this once for a live block allocated above or by
        // std's matching mmap path, with the same header size and its intact length word.
        unsafe { munmap(base.cast(), base.cast::<u64>().read() as usize) };
    }
}

#[cfg(target_os = "macos")]
mod host {
    use super::{c_void, ptr};
    use core::ffi::c_int;

    unsafe extern "C" {
        fn posix_memalign(destination: *mut *mut c_void, align: usize, bytes: usize) -> c_int;
        fn free(address: *mut c_void);
    }

    pub fn allocate(bytes: usize, _: usize) -> Option<*mut u8> {
        let mut block = ptr::null_mut();
        // SAFETY: The destination points to initialized writable pointer storage. The arena
        // block uses the native constant 64-byte alignment, valid for posix_memalign.
        let result = unsafe { posix_memalign(&mut block, 64, bytes) };
        if result == 0 {
            Some(block.cast())
        } else {
            None
        }
    }

    pub fn release(payload: *mut u8, _: usize) {
        // SAFETY: Checked teardown supplies the start of a live posix_memalign allocation
        // on this target, and intervening drop/scratch-release work has already finished.
        unsafe { free(payload.cast()) };
    }
}

/// Allocate the native block for a configured thread arena. A disabled arena returns
/// `Some(0)`; `None` means the caller owes Blood's arena-out-of-memory trap.
#[cfg(any(target_os = "macos", target_os = "linux", target_os = "android"))]
pub fn allocate_block<const TAIL: usize, const MAP_HEADER: usize>(capacity: u64) -> Option<u64> {
    const { assert!(TAIL >= 16 && MAP_HEADER == 64) }
    if capacity < TAIL as u64 {
        return Some(0);
    }
    let size = usize::try_from(capacity).ok()?;
    let payload = host::allocate(size, MAP_HEADER)?;
    // SAFETY: The fresh writable allocation extends for size bytes. A configured native
    // arena contains at least ARENA_TAIL_BYTES, including its two terminal u64 words.
    unsafe { payload.add(size - 16).write_bytes(0, 16) };
    Some(payload.expose_provenance() as u64)
}

/// Release the current thread's block, after releasing the converted arena scratch state.
#[cfg(any(target_os = "macos", target_os = "linux", target_os = "android"))]
pub fn release_block<const MAP_HEADER: usize>(payload: u64) {
    const { assert!(MAP_HEADER == 64) }
    if payload != 0 {
        host::release(
            ptr::with_exposed_provenance_mut(payload as usize),
            MAP_HEADER,
        );
    }
}

/// Native program startup. A lazily adopted arena still resets the two entry cells;
/// an allocation refusal leaves the trap to the checked program entry.
#[cfg(all(
    target_pointer_width = "64",
    any(target_os = "macos", target_os = "linux", target_os = "android")
))]
pub fn program_init<const TAIL: usize, const MAP_HEADER: usize>(
    capacity: u64,
    pre_adopt: bool,
) -> bool {
    use crate::memory::state::TlsWord::{ArenaBase, ArenaWatermark};
    if capacity == 0 {
        return true;
    }
    let base = if pre_adopt {
        let Some(base) = allocate_block::<TAIL, MAP_HEADER>(capacity) else {
            return false;
        };
        base
    } else {
        0
    };
    ArenaBase.set(base);
    ArenaWatermark.set(0);
    true
}

/// The program entry destroys arena-owned values before releasing the scratch
/// chain and freeing the captured arena base. The caller handles C-stream flush
/// before this and the Blood buffer-cache flush afterward.
#[cfg(all(
    target_pointer_width = "64",
    any(target_os = "macos", target_os = "linux", target_os = "android")
))]
pub fn program_exit<const MAP_HEADER: usize>(release_scratch: Option<fn()>) {
    use crate::memory::state::TlsWord::ArenaBase;
    let base = ArenaBase.get();
    if base != 0 {
        drops::restore(0);
        if let Some(release) = release_scratch {
            release();
        }
        ArenaBase.set(0);
        release_block::<MAP_HEADER>(base);
    }
}

/// Native foreign-thread teardown: release linked scratch overflow before returning
/// the actual base block. The callback is the closed `std.rt.arena_release`, if linked.
#[cfg(any(target_os = "macos", target_os = "linux", target_os = "android"))]
pub fn foreign_exit<const MAP_HEADER: usize>(release_scratch: Option<fn()>) {
    use crate::memory::state::TlsWord::{ArenaBase, ArenaWatermark};
    if ArenaBase.get() != 0 {
        if let Some(release) = release_scratch {
            release();
        }
        ArenaWatermark.set(0);
    }
    let base = ArenaBase.get();
    if base != 0 {
        ArenaBase.set(0);
        release_block::<MAP_HEADER>(base);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::memory::{load_u64, store_u64};

    #[test]
    fn thread_exit_releases_scratch_before_clearing_the_native_cells() {
        use crate::memory::state::TlsWord::{ArenaBase, ArenaWatermark};
        fn release_scratch() {
            assert_eq!(ArenaWatermark.get(), 31);
            assert_eq!(load_u64(ArenaBase.get(), 0), 17);
        }
        let base = allocate_block::<64, 64>(128).unwrap();
        store_u64(base, 0, 17);
        ArenaBase.set(base);
        ArenaWatermark.set(31);
        foreign_exit::<64>(Some(release_scratch));
        assert_eq!(ArenaBase.get(), 0);
        assert_eq!(ArenaWatermark.get(), 0);
        // A second exit finds no arena and owes no cleanup.
        foreign_exit::<64>(Some(|| panic!("arena already released")));
    }

    #[test]
    fn program_exit_drops_values_before_releasing_scratch() {
        use crate::{
            P, Slot,
            memory::state::TlsWord::{ArenaBase, ArenaWatermark},
        };
        fn release_scratch() {
            assert_eq!(ArenaWatermark.get(), 0);
            assert_eq!(load_u64(ArenaBase.get(), 0), 27);
        }
        assert!(program_init::<64, 64>(128, true));
        let base = ArenaBase.get();
        store_u64(base, 0, 17);
        let node = Slot::<[u64; 5]>::uninit();
        drops::link_drop(
            node.ptr().expose_address(),
            8,
            P::from_address(base),
            1,
            |data, len| {
                assert_eq!(len, 1);
                assert_eq!(ArenaWatermark.get(), 32);
                data.project::<u64>(0).write(27);
            },
        );
        ArenaWatermark.set(32);
        program_exit::<64>(Some(release_scratch));
        assert_eq!(ArenaBase.get(), 0);
    }

    #[test]
    fn arena_block_has_the_native_alignment_and_empty_tail() {
        assert_eq!(allocate_block::<64, 64>(0), Some(0));
        assert_eq!(allocate_block::<64, 64>(63), Some(0));
        let block = allocate_block::<64, 64>(128).unwrap();
        assert_ne!(block, 0);
        assert_eq!(block % 64, 0);
        assert_eq!(load_u64(block, 112), 0);
        assert_eq!(load_u64(block, 120), 0);
        store_u64(block, 0, 19);
        assert_eq!(load_u64(block, 0), 19);
        release_block::<64>(block);
    }
}
