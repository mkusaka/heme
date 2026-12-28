//! For the tests: Blood's tests make memory and words out of addresses. Each condition is answered here, for all of them.
use crate::threads::translated::*;

pub(crate) fn cell(bytes: u64, align: u64) -> u64 {
    os::alloc(bytes, align)
}
pub(crate) fn round_cell(bytes: u64, align: u64) -> Round {
    // SAFETY: the tests ask for the size of the round with its arms, and free it at the end.
    unsafe { Round::at(os::alloc(bytes, align)) }
}
pub(crate) fn line_cell(bytes: u64, align: u64) -> Line {
    line_at(os::alloc(bytes, align))
}
pub(crate) fn line_at(address: u64) -> Line {
    // SAFETY: memory of a test that lives to its end, used by one thread, or an address that only `wait_line_unlink` refuses.
    unsafe { Line::at(address) }
}
pub(crate) fn free(cell: u64, align: u64) {
    // SAFETY: a `defer` of the test that allocated it, after the last use.
    unsafe { os::free(cell, align) }
}
/// A word of the memory of the test itself.
pub(crate) fn word<T: rt::sync::Prim>(address: u64) -> &'static Atomic<T> {
    assert!(address != 0);
    // SAFETY: memory of the test from `cell`, aligned to 8, that lives until its tasks are joined.
    unsafe { &*std::ptr::with_exposed_provenance(address as usize) }
}
pub(crate) fn wait_round_init_at(
    round_a: Round,
    arm_count: u32,
    backend: u32,
    target: u64,
    gen_: u64,
    deadline_ns: u64,
) {
    // SAFETY: the test gives memory of that size.
    unsafe {
        crate::threads::translated::wait_round_init_at(
            round_a,
            arm_count,
            backend,
            target,
            gen_,
            deadline_ns,
        )
    }
}
pub(crate) fn wait_round_arm_at(round_a: Round, index: u32) -> Arm {
    // SAFETY: the tests only ask for arms that they made.
    unsafe { crate::threads::translated::wait_round_arm_at(round_a, index) }
}
pub(crate) fn wait_arm_init(arm_a: Arm, gen_: u64, index: u32, kind: u32) {
    // SAFETY: the tests give the index by which they took the arm, while no line holds it.
    unsafe { crate::threads::translated::wait_arm_init(arm_a, gen_, index, kind) }
}
pub(crate) fn wait_round_reset(
    round_a: Round,
    arm_count: u32,
    target: u64,
    deadline_ns: u64,
) -> u64 {
    // SAFETY: the tests give the number of arms that they made the round with.
    unsafe { crate::threads::translated::wait_round_reset(round_a, arm_count, target, deadline_ns) }
}
pub(crate) fn wait_round_free(round_a: Round) {
    // SAFETY: the last use of the round in the test.
    unsafe { crate::threads::translated::wait_round_free(round_a) }
}
/// The words of a lock as numbers, for tests that keep them in a structure.
pub(crate) fn numbers<T>(
    (state, owner, slot): (&Atomic<u32>, &Atomic<u64>, &MutexSlot<T>),
) -> (u64, u64, u64) {
    (os::address(state), os::address(owner), slot.addr())
}
/// The value behind a lock that is poisoned: the tests play the thread that was stopped while it had the value in its hands.
pub(crate) fn moved_out<T>(slot: u64) -> T {
    // SAFETY: the lock is poisoned, so nobody reads the slot again, and the box is freed without its value.
    unsafe { std::ptr::with_exposed_provenance::<T>(slot as usize).read() }
}
pub(crate) fn node(node: &MutexUnwindNode) -> Node {
    // SAFETY: a node in the frame of the test, which takes it off the list before it ends.
    unsafe { Node::of(node) }
}
pub(crate) fn boxed(raw: u64) -> Boxed {
    // SAFETY: a number that `shared_raw_ptr` gave, while the test keeps a handle.
    unsafe { Boxed::at(raw) }
}
pub(crate) fn put<T>(place: u64, value: T) {
    // SAFETY: memory of the test itself, aligned, that only this thread uses.
    unsafe { std::ptr::with_exposed_provenance_mut::<T>(place as usize).write(value) }
}
/// The value behind a lock that this thread holds, for a test that locks by hand.
pub(crate) fn lent<'a, T>(slot: u64) -> &'a mut T {
    // SAFETY: the test holds the lock while it has this.
    unsafe { &mut *std::ptr::with_exposed_provenance_mut::<T>(slot as usize) }
}
