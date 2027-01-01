//! Program-mode BIR budgets. The checked step cone decides which code charges,
//! and the generated return and interrupt edges restore their deadlines.

use crate::P;
use core::cell::Cell;

std::thread_local! {
    static STEPS_LEFT: Cell<u64> = const { Cell::new(u64::MAX) };
}

pub struct StepFrame {
    own: Option<(u64, u64)>,
    contract: Option<u64>,
}

impl StepFrame {
    /// `None` inherits the active deadline without reserving a narrower one.
    pub fn enter(limit: Option<u64>) -> Self {
        let own = limit.map(|limit| {
            STEPS_LEFT.with(|left| {
                let saved = left.get();
                let entry = saved.min(limit);
                left.set(entry);
                (saved, entry)
            })
        });
        Self {
            own,
            contract: None,
        }
    }

    /// Like the native charge, a failed reservation leaves the counter intact.
    /// The emitter supplies the trap at the charged instruction's BIR origin.
    #[inline]
    pub fn charge(&self, count: u64) -> bool {
        STEPS_LEFT.with(|left| {
            if let Some(next) = left.get().checked_sub(count) {
                left.set(next);
                true
            } else {
                false
            }
        })
    }

    /// An ordinary native program suspends step deadlines across contracts.
    /// Each activation has its own save word; calls inside the contract may
    /// still set and consume their own bounded deadlines.
    pub fn begin_contract(&mut self) {
        self.contract = Some(STEPS_LEFT.with(|left| left.replace(u64::MAX)));
    }

    pub fn end_contract(&mut self) {
        if let Some(saved) = self.contract.take() {
            STEPS_LEFT.with(|left| left.set(saved));
        }
    }

    /// Leaving restores the outer deadline minus the actual steps consumed.
    pub fn leave(mut self) {
        self.end_contract();
        if let Some((saved, entry)) = self.own {
            STEPS_LEFT.with(|left| {
                let spent = entry.wrapping_sub(left.get());
                left.set(saved.wrapping_sub(spent));
            });
        }
    }
}

/// A saved heap-allocation or buffer-copy deadline in the shared runtime state.
pub struct Deadline {
    cell: P<u64>,
    saved: u64,
}

impl Deadline {
    pub fn narrow(counter: P<u64>, deadline: P<u64>, limit: u64) -> Self {
        let saved = deadline.read();
        deadline.write(saved.min(counter.read().saturating_add(limit)));
        Self {
            cell: deadline,
            saved,
        }
    }

    pub fn leave(self) {
        self.cell.write(self.saved);
    }
}

#[cfg(test)]
mod tests {
    use super::{Deadline, StepFrame};
    use crate::Slot;

    #[test]
    fn nested_runtime_deadlines_never_restore_the_counter() {
        let counter_slot = Slot::with(10);
        let counter = counter_slot.ptr();
        let deadline_slot = Slot::with(20);
        let deadline = deadline_slot.ptr();
        let outer = Deadline::narrow(counter, deadline, 4);
        assert_eq!(deadline.read(), 14);
        counter.write(12);
        let inner = Deadline::narrow(counter, deadline, 10);
        assert_eq!(deadline.read(), 14);
        inner.leave();
        assert_eq!(deadline.read(), 14);
        outer.leave();
        assert_eq!(deadline.read(), 20);
        assert_eq!(counter.read(), 12);
    }

    #[test]
    fn runtime_deadline_uses_saturating_counter_arithmetic() {
        let counter = Slot::with(u64::MAX - 1);
        let deadline = Slot::with(u64::MAX - 2);
        let frame = Deadline::narrow(counter.ptr(), deadline.ptr(), 5);
        assert_eq!(deadline.ptr().read(), u64::MAX - 2);
        frame.leave();
    }

    #[test]
    fn nested_deadlines_charge_the_parent_for_inherited_work() {
        let outer = StepFrame::enter(Some(8));
        assert!(outer.charge(1));
        let inner = StepFrame::enter(Some(3));
        assert!(StepFrame::enter(None).charge(2));
        assert!(!inner.charge(2));
        assert!(inner.charge(1));
        inner.leave();
        assert!(!outer.charge(5));
        assert!(outer.charge(4));
        assert!(!outer.charge(1));
        outer.leave();
    }

    #[test]
    fn contract_work_does_not_consume_the_enclosing_step_deadline() {
        let mut outer = StepFrame::enter(Some(2));
        assert!(outer.charge(1));
        outer.begin_contract();
        assert!(StepFrame::enter(None).charge(300));
        let inner = StepFrame::enter(Some(3));
        assert!(inner.charge(3));
        assert!(!inner.charge(1));
        inner.leave();
        outer.end_contract();
        assert!(outer.charge(1));
        assert!(!outer.charge(1));
        outer.leave();
    }

    #[test]
    fn leaving_inside_a_contract_restores_the_parent() {
        let outer = StepFrame::enter(Some(4));
        let mut inner = StepFrame::enter(Some(2));
        assert!(inner.charge(1));
        inner.begin_contract();
        assert!(inner.charge(300));
        inner.leave();
        assert!(outer.charge(3));
        assert!(!outer.charge(1));
        outer.leave();
    }
}
