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
    fn mask_depth_saturates_without_touching_upper_bits() {
        let slot = Slot::with(0x7123_4567_ffff_ffff);
        let mask = slot.ptr();
        assert_eq!(begin(mask), u32::MAX);
        assert_eq!(mask.read(), 0x7123_4567_ffff_ffff);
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
