//! Translated from `std.sys.TimerHeap`.
pub use crate::made::types::*;
use crate::sys::*;
use crate::*;
use std::sync::{Arc, Mutex};

// std/sys/timer_heap.blood
#[cfg(test)]
impl TimerHeap {
    /// An empty heap. Nothing is allocated until a slot is armed.
    pub fn new() -> TimerHeap {
        TimerHeap {
            heap: Vec::new(),
            pos: Vec::new(),
        }
    }
}

// std/sys/timer_heap.blood
#[cfg(test)]
impl TimerHeap {
    /// Gives `slot` the deadline `due`, moves the one it has, or (`None`) cancels it.
    pub fn set(&mut self, slot: u64, due: Option<u64>) {
        assert!(slot < rt::sys::TIMER_SLOTS);
        if let Some(value) = due {
            while (self.pos.len() as u64) <= slot {
                self.pos.push(rt::sys::TIMER_UNARMED);
            }
            let entry: TimerEntry = TimerEntry {
                due: value,
                slot: slot as u32,
            };
            let at: u32 = self.pos[slot as usize];
            if at >= rt::sys::TIMER_FIRED {
                let idx: u64 = self.heap.len() as u64;
                self.heap.push(entry);
                self.pos[slot as usize] = idx as u32;
                rt::sys::timer_sift_up(self, idx);
            } else {
                let idx: u64 = at as u64;
                let old: u64 = self.heap[idx as usize].due;
                if old == value {
                    return;
                }
                self.heap[idx as usize] = entry;
                if value < old {
                    rt::sys::timer_sift_up(self, idx);
                } else {
                    rt::sys::timer_sift_down(self, idx);
                }
            }
        } else {
            if slot >= self.pos.len() as u64 {
                return;
            }
            let at: u32 = self.pos[slot as usize];
            if at >= rt::sys::TIMER_FIRED {
                self.pos[slot as usize] = rt::sys::TIMER_UNARMED;
                return;
            }
            let idx: u64 = at as u64;
            let last: u64 = self.heap.len() as u64 - 1;
            self.pos[slot as usize] = rt::sys::TIMER_UNARMED;
            if idx == last {
                self.heap.truncate(last as usize);
                return;
            }
            let moved: TimerEntry = self.heap[last as usize];
            self.heap.truncate(last as usize);
            self.heap[idx as usize] = moved;
            self.pos[moved.slot as u64 as usize] = at;
            if idx > 0 && rt::sys::timer_before(moved, self.heap[((idx - 1) / 4) as usize]) {
                rt::sys::timer_sift_up(self, idx);
            } else {
                rt::sys::timer_sift_down(self, idx);
            }
        }
    }
}

// std/sys/timer_heap.blood
#[cfg(test)]
impl TimerHeap {
    /// How many slots have a deadline.
    #[inline]
    pub fn len(&self) -> u64 {
        self.heap.len() as u64
    }
}

// std/sys/timer_heap.blood
#[cfg(test)]
impl TimerHeap {
    /// The earliest deadline, when any slot has one.
    #[inline]
    pub fn next(&self) -> Option<u64> {
        if self.heap.is_empty() {
            None
        } else {
            Some(self.heap[0].due)
        }
    }
}

// std/sys/timer_heap.blood
#[cfg(test)]
impl TimerHeap {
    /// [[std.sys.TimerHeap.pop_due]] for [[std.sys.Poll.wait_timers]]: also marks the slot fired, for
    /// [[std.sys.TimerHeap.take_fired]].
    pub(crate) fn pop_fired(&mut self, now: u64) -> Option<u64> {
        rt::sys::timer_pop_due_mark(self, now, rt::sys::TIMER_FIRED)
    }
}
