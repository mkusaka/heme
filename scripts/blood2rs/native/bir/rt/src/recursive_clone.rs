//! Program-mode native recursive clone stack. Pending jobs point to
//! destination slots inside fresh, still-live allocations, not source storage.

use crate::{P, memory};
use core::{cell::RefCell, mem::MaybeUninit};

pub type CloneSlot = P<()>;

#[repr(C)]
#[derive(Clone, Copy)]
struct Job {
    slot: CloneSlot,
    clone: fn(CloneSlot),
}

const INLINE: usize = 64;
const RECORD_BYTES: usize = core::mem::size_of::<Job>();
const MAX_CAP: usize = (i64::MAX as usize) / RECORD_BYTES;
const _: () = assert!(RECORD_BYTES == 16);

struct Agenda {
    inline: [MaybeUninit<Job>; INLINE],
    heap: u64,
    len: usize,
    cap: usize,
    busy: bool,
}

std::thread_local! {
    static AGENDA: RefCell<Agenda> = const { RefCell::new(Agenda {
        inline: [MaybeUninit::uninit(); INLINE],
        heap: 0,
        len: 0,
        cap: INLINE,
        busy: false,
    }) };
}

impl Agenda {
    fn get(&self, index: usize) -> Job {
        if self.heap == 0 {
            // SAFETY: The agenda only reads live entries below len. Each was
            // initialized by push, and a Job is plain data with no destructor.
            unsafe { self.inline[index].assume_init_read() }
        } else {
            P::<Job>::from_address(self.heap).element(index).read()
        }
    }

    #[cold]
    fn grow(&mut self) {
        let Some(cap) = self.cap.checked_mul(2).filter(|&cap| cap <= MAX_CAP) else {
            super::recursive_drop::trap_cell_drop_oom();
        };
        let heap = memory::alloc((cap * RECORD_BYTES) as u64);
        if heap == 0 {
            super::recursive_drop::trap_cell_drop_oom();
        }
        let jobs = P::<Job>::from_address(heap);
        for index in 0..self.len {
            jobs.element(index).write(self.get(index));
        }
        if self.heap != 0 {
            memory::dealloc(self.heap);
        }
        self.heap = heap;
        self.cap = cap;
    }

    fn push(&mut self, job: Job) {
        if self.len == self.cap {
            self.grow();
        }
        if self.heap == 0 {
            self.inline[self.len].write(job);
        } else {
            P::<Job>::from_address(self.heap)
                .element(self.len)
                .write(job);
        }
        self.len += 1;
    }

    fn pop(&mut self) -> Option<Job> {
        let index = self.len.checked_sub(1)?;
        let job = self.get(index);
        self.len = index;
        Some(job)
    }

    fn finish(&mut self) {
        if self.heap != 0 {
            memory::dealloc(self.heap);
        }
        self.heap = 0;
        self.cap = INLINE;
        self.busy = false;
    }
}

/// Run the root immediately, then clone pending destination slots in LIFO
/// order. No TLS borrow lives across a cloner; nested clones only enqueue.
pub fn schedule(slot: CloneSlot, clone: fn(CloneSlot)) {
    let job = Job { slot, clone };
    let root = AGENDA.with_borrow_mut(|agenda| {
        if agenda.busy {
            agenda.push(job);
            false
        } else {
            agenda.busy = true;
            true
        }
    });
    if !root {
        return;
    }
    (job.clone)(job.slot);
    while let Some(next) = AGENDA.with_borrow_mut(Agenda::pop) {
        (next.clone)(next.slot);
    }
    AGENDA.with_borrow_mut(Agenda::finish);
}

#[cfg(test)]
mod tests {
    use super::{AGENDA, CloneSlot, schedule};
    use crate::P;
    use core::cell::Cell;

    std::thread_local! { static NEXT: Cell<u64> = const { Cell::new(130) }; }

    fn child(slot: CloneSlot) {
        assert_eq!(slot.expose_address(), NEXT.get());
        NEXT.set(NEXT.get() - 1);
    }

    fn root(_: CloneSlot) {
        // Dummy words identify records only; the test cloner never dereferences them.
        for i in 1..=130 {
            schedule(P::from_address(i), child);
        }
        assert_eq!(NEXT.get(), 130);
    }

    #[test]
    fn clones_pending_slots_in_lifo_order_and_releases_spills() {
        schedule(P::from_address(0), root);
        assert_eq!(NEXT.get(), 0);
        AGENDA.with_borrow(|agenda| {
            assert_eq!(agenda.heap, 0);
            assert_eq!(agenda.cap, 64);
            assert_eq!(agenda.len, 0);
            assert!(!agenda.busy);
        });
    }
}
