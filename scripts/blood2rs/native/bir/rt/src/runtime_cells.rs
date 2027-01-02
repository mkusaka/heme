//! Native zero-filled runtime singleton storage. Checked accesses are lowered separately.
use core::cell::UnsafeCell;

#[repr(C, align(64))]
struct Root(UnsafeCell<[u8; 1024]>);

// SAFETY: The runtime checker admits shared accesses to the process root only as atomics
// or under its synchronization protocol. The singleton never moves or creates references
// to the bytes; the raw memory and atomic operations enforce the checked access protocol.
unsafe impl Sync for Root {}

static ROOT: Root = Root(UnsafeCell::new([0; 1024]));

#[repr(C, align(16))]
struct Thread(UnsafeCell<[u8; 512]>);

std::thread_local! {
    static THREAD: Thread = const { Thread(UnsafeCell::new([0; 512])) };
}

/// Address of the process root. The const arguments come from `compiler.rt_singleton`.
#[inline]
pub fn root_address<const BYTES: usize, const ALIGN: usize>() -> u64 {
    const {
        assert!(BYTES == core::mem::size_of::<Root>());
        assert!(ALIGN == core::mem::align_of::<Root>());
    }
    ROOT.0.get().expose_provenance() as u64
}

/// Address of the thread block, live until native thread exit. TLS destructor registration
/// on adopting arena/cache storage is handled separately from taking the address.
#[inline]
pub fn thread_address<const BYTES: usize, const ALIGN: usize>() -> u64 {
    const {
        assert!(BYTES == core::mem::size_of::<Thread>());
        assert!(ALIGN == core::mem::align_of::<Thread>());
    }
    THREAD.with(|t| t.0.get().expose_provenance() as u64)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::memory::{load_u64, store_u64};

    #[test]
    fn root_is_shared_and_thread_blocks_are_zeroed_and_distinct() {
        let root = root_address::<1024, 64>();
        let parent = thread_address::<512, 16>();
        assert_eq!(root % 64, 0);
        assert_eq!(parent % 16, 0);
        assert_eq!(load_u64(root, 1016), 0);
        assert_eq!(load_u64(parent, 504), 0);
        store_u64(parent, 504, 13);
        std::thread::spawn(move || {
            let child = thread_address::<512, 16>();
            assert_eq!(root_address::<1024, 64>(), root);
            assert_ne!(child, parent);
            assert_eq!(child % 16, 0);
            assert_eq!(load_u64(child, 504), 0);
            store_u64(child, 504, 42);
        })
        .join()
        .unwrap();
        assert_eq!(load_u64(parent, 504), 13);
        store_u64(parent, 504, 0);
    }
}
