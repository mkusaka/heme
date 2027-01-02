//! Iterative Program-mode disposal of native recursive ownership records.

use crate::{P, memory};
use core::{cell::RefCell, mem::MaybeUninit};

const INLINE: usize = 64;
const MAX_JOBS: usize = (i64::MAX as usize) / core::mem::size_of::<Job>();

#[repr(C)]
#[derive(Clone, Copy)]
struct Job {
    words: [u64; 3],
    dispose: fn([u64; 3]),
}

const _: () = assert!(core::mem::size_of::<Job>() == 32);

struct Queue {
    inline: [MaybeUninit<Job>; INLINE],
    heap: u64,
    capacity: usize,
    len: usize,
    draining: bool,
}

std::thread_local! {
    static QUEUE: RefCell<Queue> = const { RefCell::new(Queue {
        inline: [MaybeUninit::uninit(); INLINE],
        heap: 0,
        capacity: INLINE,
        len: 0,
        draining: false,
    }) };
}

impl Queue {
    fn at(&self, index: usize) -> Job {
        debug_assert!(index < self.len);
        if self.heap != 0 {
            P::<Job>::from_address(self.heap).element(index).read()
        } else {
            // SAFETY: Every index below len has been initialized by a prior push.
            // The copied record has no Rust destructor and the caller does not read
            // stale entries after pop, regardless of their remaining bytes.
            unsafe { self.inline[index].assume_init_read() }
        }
    }

    #[cold]
    fn grow(&mut self, oom: fn() -> !) {
        let Some(capacity) = self.capacity.checked_mul(2).filter(|n| *n <= MAX_JOBS) else {
            oom();
        };
        let heap = memory::alloc((capacity * core::mem::size_of::<Job>()) as u64);
        if heap == 0 {
            oom();
        }
        let records = P::<Job>::from_address(heap);
        for i in 0..self.len {
            records.element(i).write(self.at(i));
        }
        if self.heap != 0 {
            memory::dealloc(self.heap);
        }
        self.heap = heap;
        self.capacity = capacity;
    }

    fn push(&mut self, record: Job, oom: fn() -> !) {
        if self.len == self.capacity {
            self.grow(oom);
        }
        if self.heap == 0 {
            self.inline[self.len].write(record);
        } else {
            P::<Job>::from_address(self.heap)
                .element(self.len)
                .write(record);
        }
        self.len += 1;
    }

    fn pop(&mut self) -> Option<Job> {
        let top = self.len.checked_sub(1)?;
        let record = self.at(top);
        self.len = top;
        Some(record)
    }

    fn finish(&mut self) {
        if self.heap != 0 {
            memory::dealloc(self.heap);
        }
        self.heap = 0;
        self.capacity = INLINE;
        self.draining = false;
    }
}

/// Dispose the root immediately. Nested calls enqueue copies of their records,
/// because the parent can be freed before the nested disposer runs. No borrow
/// of the queue survives a disposer call. In Program mode an OOM or Blood trap
/// terminates the process; recoverable native-export trap cleanup is separate.
pub fn schedule(words: [u64; 3], dispose: fn([u64; 3]), oom: fn() -> !) {
    let record = Job { words, dispose };
    let outer = QUEUE.with_borrow_mut(|queue| {
        if queue.draining {
            queue.push(record, oom);
            false
        } else {
            queue.draining = true;
            true
        }
    });
    if !outer {
        return;
    }
    (record.dispose)(record.words);
    while let Some(next) = QUEUE.with_borrow_mut(Queue::pop) {
        (next.dispose)(next.words);
    }
    QUEUE.with_borrow_mut(Queue::finish);
}

#[cfg(unix)]
#[cold]
pub fn trap_cell_drop_oom() -> ! {
    crate::process::trap("blood trap: arena_out_of_memory in <std.rt> (expr 0)")
}

/// Local pointer stack for a specialized recursive drain. The newest live
/// child is kept separately by the caller, so linear tails never push.
#[cfg(unix)]
pub struct PendingCells {
    inline: [MaybeUninit<u64>; INLINE],
    heap: u64,
    len: usize,
    cap: usize,
}

#[cfg(unix)]
impl Default for PendingCells {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(unix)]
impl PendingCells {
    pub fn new() -> Self {
        Self {
            inline: [MaybeUninit::uninit(); INLINE],
            heap: 0,
            len: 0,
            cap: INLINE,
        }
    }

    fn read(&self, index: usize) -> u64 {
        if self.heap == 0 {
            // SAFETY: All reads are from entries initialized by push, before
            // the entry is reused and after choosing inline storage.
            unsafe { self.inline[index].assume_init_read() }
        } else {
            P::<u64>::from_address(self.heap).element(index).read()
        }
    }

    #[cold]
    fn grow(&mut self) {
        let capacity = self
            .cap
            .checked_mul(2)
            .filter(|n| *n <= i64::MAX as usize / 8);
        let fresh = capacity.map_or(0, |n| memory::alloc(n as u64 * 8));
        if fresh == 0 {
            self.finish();
            trap_cell_drop_oom();
        }
        let slots = P::<u64>::from_address(fresh);
        for i in 0..self.len {
            slots.element(i).write(self.read(i));
        }
        if self.heap != 0 {
            memory::dealloc(self.heap);
        }
        self.heap = fresh;
        self.cap *= 2;
    }

    pub fn push(&mut self, ptr: P<()>) {
        if self.len == self.cap {
            self.grow();
        }
        let word = ptr.expose_address();
        if self.heap == 0 {
            self.inline[self.len].write(word);
        } else {
            P::<u64>::from_address(self.heap)
                .element(self.len)
                .write(word);
        }
        self.len += 1;
    }

    pub fn pop(&mut self) -> P<()> {
        if self.len == 0 {
            return P::from_address(0);
        }
        self.len -= 1;
        P::from_address(self.read(self.len))
    }

    pub fn finish(&mut self) {
        if self.heap != 0 {
            memory::dealloc(self.heap);
        }
        self.heap = 0;
        self.len = 0;
        self.cap = INLINE;
    }
}

#[cfg(test)]
mod tests {
    #[cfg(unix)]
    use super::{P, PendingCells};
    use super::{QUEUE, schedule};
    use core::cell::Cell;

    thread_local! { static NEXT: Cell<u64> = const { Cell::new(130) }; }

    fn unexpected_oom() -> ! {
        panic!("allocation for test drop queue failed")
    }

    fn child(words: [u64; 3]) {
        assert_eq!(words, [NEXT.get(), 23, 42]);
        NEXT.set(NEXT.get() - 1);
    }

    fn root(words: [u64; 3]) {
        assert_eq!(words, [23, 42, 77]);
        for i in 1..=130 {
            schedule([i, 23, 42], child, unexpected_oom);
        }
        assert_eq!(NEXT.get(), 130);
    }

    #[cfg(unix)]
    #[test]
    fn local_pending_cells_spill_and_pop_in_reverse_field_order() {
        let mut pending = PendingCells::new();
        for i in 1..=130 {
            pending.push(P::from_address(i));
        }
        assert_eq!(pending.cap, 256);
        for i in (1..=130).rev() {
            assert_eq!(pending.pop().expose_address(), i);
        }
        assert!(pending.pop().as_raw().is_null());
        pending.finish();
        assert_eq!(pending.heap, 0);
        assert_eq!(pending.cap, 64);
    }

    #[test]
    fn spills_twice_drains_lifo_and_releases_heap_storage() {
        schedule([23, 42, 77], root, unexpected_oom);
        assert_eq!(NEXT.get(), 0);
        QUEUE.with_borrow(|q| {
            assert_eq!(q.heap, 0);
            assert_eq!(q.len, 0);
            assert!(!q.draining);
        });
    }
}
