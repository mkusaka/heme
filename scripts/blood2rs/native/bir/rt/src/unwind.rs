//! Interrupt transitions on the shared Blood TLS words. The checked backend
//! supplies their addresses; this module does not allocate any separate TLS.
use crate::P;

#[inline]
pub fn begin(mask: P<u64>) -> u32 {
    let current = mask.read();
    let previous = current as u32;
    let hi = current & !(u32::MAX as u64);
    mask.write(hi | u64::from(previous.saturating_add(1)));
    previous
}

#[inline]
pub fn end(mask: P<u64>, previous: u32) {
    let hi = mask.read() & !(u32::MAX as u64);
    mask.write(hi | u64::from(previous));
}

#[inline]
pub fn take_interrupt(state: P<u64>, interrupted: u64, running: u64) -> bool {
    if state.read() != interrupted {
        return false;
    }
    state.write(running);
    true
}

#[cfg(test)]
mod tests {
    use super::{begin, end, take_interrupt};
    use crate::Slot;

    #[test]
    fn nested_unwind_restores_depth_without_clearing_a_pending_interrupt() {
        let slot = Slot::with(0);
        let mask = slot.ptr();
        let outer = begin(mask);
        let inner = begin(mask);
        assert_eq!(mask.read(), 2);
        let pending = 1u64 << 63;
        mask.write(mask.read() | pending);
        end(mask, inner);
        assert_eq!(mask.read(), pending | 1);
        end(mask, outer);
        assert_eq!(mask.read(), pending);
    }

    #[test]
    fn unwind_mask_is_the_same_tls_word_seen_by_raw_runtime_loads() {
        // Pinned native singleton and TLS_MASK_DEPTH, as used by generated code.
        const OFFSET: u64 = 280;
        let address = crate::memory::cells::thread_address::<512, 16>();
        let mask = crate::P::<()>::from_address(address).project::<u64>(OFFSET as usize);
        let pending = 1u64 << 63;
        crate::memory::store_u64(address, OFFSET, pending | 6);
        let previous = begin(mask);
        assert_eq!(previous, 6);
        assert_eq!(crate::memory::load_u64(address, OFFSET), pending | 7);
        end(mask, previous);
        assert_eq!(crate::memory::load_u64(address, OFFSET), pending | 6);
        crate::memory::store_u64(address, OFFSET, 0);
    }

    #[test]
    fn mask_depth_saturates_without_touching_upper_bits() {
        let slot = Slot::with(0x7123_4567_ffff_ffff);
        let mask = slot.ptr();
        assert_eq!(begin(mask), u32::MAX);
        assert_eq!(mask.read(), 0x7123_4567_ffff_ffff);
    }

    #[test]
    fn taking_an_interrupt_only_resets_the_calling_threads_native_tls() {
        // Pinned native singleton and continuation-state ABI used by generated code.
        const OFFSET: u64 = 288;
        const RUNNING: u64 = 0;
        const PARKING: u64 = u64::MAX - 1;
        const INTERRUPTED: u64 = u64::MAX;

        let parent = crate::memory::cells::thread_address::<512, 16>();
        crate::memory::store_u64(parent, OFFSET, INTERRUPTED);
        std::thread::spawn(|| {
            let child = crate::memory::cells::thread_address::<512, 16>();
            let state = crate::P::<()>::from_address(child).project::<u64>(OFFSET as usize);
            assert_eq!(crate::memory::load_u64(child, OFFSET), RUNNING);
            assert!(!take_interrupt(state, INTERRUPTED, RUNNING));
            crate::memory::store_u64(child, OFFSET, PARKING);
            assert!(!take_interrupt(state, INTERRUPTED, RUNNING));
            assert_eq!(crate::memory::load_u64(child, OFFSET), PARKING);
            crate::memory::store_u64(child, OFFSET, INTERRUPTED);
            assert!(take_interrupt(state, INTERRUPTED, RUNNING));
            assert!(!take_interrupt(state, INTERRUPTED, RUNNING));
        })
        .join()
        .unwrap();

        let state = crate::P::<()>::from_address(parent).project::<u64>(OFFSET as usize);
        assert_eq!(crate::memory::load_u64(parent, OFFSET), INTERRUPTED);
        assert!(take_interrupt(state, INTERRUPTED, RUNNING));
        assert_eq!(crate::memory::load_u64(parent, OFFSET), RUNNING);
    }

    #[test]
    fn only_interrupted_state_is_taken_and_reset() {
        let slot = Slot::with(u64::MAX);
        let state = slot.ptr();
        assert!(take_interrupt(state, u64::MAX, 0));
        assert_eq!(state.read(), 0);
        state.write(1);
        assert!(!take_interrupt(state, u64::MAX, 0));
        assert_eq!(state.read(), 1);
    }
}
