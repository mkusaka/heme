use crate::threads::translated::*;

/// Monotonic lock-free identifier per runtime root (`RtRoot`), wrapping on 64-bit exhaustion.
pub fn next_unique_id() -> u64 {
    os::root_unique_id()
        .fetch_add(1, rt::sync::Ordering::Relaxed)
        .wrapping_add(1)
}

/// Returns this runtime root's once-latched non-zero 64-bit seed, atomically storing `initial | 1`
/// on the first call and returning the latched value on every subsequent call.
pub fn latch_process_seed(initial: u64) -> u64 {
    let slot = os::root_process_seed();
    let cur: u64 = slot.load(rt::sync::Ordering::Acquire);
    if cur != 0 {
        return cur;
    }
    let desired: u64 = initial | 1;
    let (prev, won): (u64, bool) = slot.compare_exchange(
        0,
        desired,
        rt::sync::Ordering::AcqRel,
        rt::sync::Ordering::Acquire,
    );
    if won { desired } else { prev }
}
