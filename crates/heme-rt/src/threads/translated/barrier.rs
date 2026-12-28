use crate::threads::translated::*;

/// Maximum duration of a single native park call on the 32-bit `wake` word so a thread suspended
/// across an exact `2^32`-generation wrap re-checks the 64-bit `gen` counter instead of sleeping
/// forever.
pub(crate) const BARRIER_WRAP_SLICE_NS: u64 = 50_000_000;

/// Reusable generation-based barrier for `parties` cooperating tasks.
#[derive(Debug)]
pub struct Barrier {
    pub(crate) num_parties: u64,
    pub(crate) arrived: Atomic<u64>,
    pub(crate) gen_: Atomic<u64>,
    pub(crate) wake: Atomic<u32>,
    pub(crate) poison: Atomic<u32>,
    pub(crate) poison_owner: Atomic<u64>,
}

#[inline]
pub(crate) fn barrier_check_unpoisoned(b: &Barrier) {
    mutex_trap_unrecoverable(mutex_is_poisoned_state(
        b.poison.load(rt::sync::Ordering::Acquire),
    ));
}

impl Barrier {
    /// Creates a `Barrier` synchronizing `parties` callers per generation. Traps when `parties == 0`.
    pub fn new(parties: u64) -> Barrier {
        assert!(parties > 0);
        Barrier {
            num_parties: parties,
            arrived: Atomic::<u64>::new(0),
            gen_: Atomic::<u64>::new(0),
            wake: Atomic::<u32>::new(0),
            poison: Atomic::<u32>::new(MUTEX_UNLOCKED),
            poison_owner: Atomic::<u64>::new(0),
        }
    }
}

impl Barrier {
    /// Returns the number of callers required to complete each generation.
    #[inline]
    pub fn parties(&self) -> u64 {
        self.num_parties
    }
}

/// Parks once on `wake_addr` while `*wake_addr == expected`. Under VM fibers (`fibers == true`),
/// parks directly with `.None` (0 synthetic timers) to preserve VM deadlock detection and O(1)
/// memory; natively, bounds each park to [[BARRIER_WRAP_SLICE_NS]] (50 ms) so a thread suspended
/// across an exact `2^32`-generation wrap re-checks `gen` and `poison`.
pub(crate) fn barrier_park_once(wake_addr: &Atomic<u32>, expected: u32, fibers: bool) {
    if fibers {
        park_point(wake_addr, expected, None, 0);
        return;
    }
    park_point(wake_addr, expected, Some(BARRIER_WRAP_SLICE_NS), 0);
}

pub(crate) fn barrier_wait_until(b: &Barrier, target_gen: u64) {
    barrier_check_unpoisoned(b);
    if b.gen_.load(rt::sync::Ordering::Acquire) >= target_gen {
        return;
    }
    let wake_addr = &b.wake;
    let fibers: bool = os::fibers_active();
    loop {
        let w: u32 = b.wake.load(rt::sync::Ordering::Acquire);
        os::fence(rt::sync::Ordering::SeqCst);
        barrier_check_unpoisoned(b);
        if b.gen_.load(rt::sync::Ordering::Acquire) >= target_gen {
            return;
        }
        barrier_park_once(wake_addr, w, fibers);
    }
}

pub(crate) fn barrier_wait_multi(b: &Barrier) -> bool {
    barrier_check_unpoisoned(b);
    let wake_addr = &b.wake;
    let node = mutex_unwind_blank();
    let depth: u64 = mutex_unwind_depth();
    // Link before `arrived.fetch_add` so a leader trapping right after claiming the final slot
    // (before determining `pos + 1 == num_parties`, waiting on `my_gen`, storing `next_gen`, or
    // waking `wake`) poisons the barrier and wakes every peer instead of deadlocking them.
    let tok: u64 = if depth != 0 {
        // SAFETY: the node stays in this frame until `mutex_unwind_leave` has taken it off the list again.
        sync_unwind_link_waking(
            unsafe { Node::of(&node) },
            &b.poison,
            &b.poison_owner,
            wake_addr,
            depth,
        )
    } else {
        MUTEX_UNWIND_SKIP
    };
    let prev: u64 = b.arrived.fetch_add(1, rt::sync::Ordering::AcqRel);
    let my_gen: u64 = prev / b.num_parties;
    let pos: u64 = prev % b.num_parties;
    let next_gen: u64 = my_gen + 1;
    if pos + 1 == b.num_parties {
        let end_2__: rt::Flow<
            std::convert::Infallible,
            _,
            std::convert::Infallible,
            std::convert::Infallible,
        > = 'defer_2: {
            // When more than `num_parties` callers overlap, wait for the previous generation's leader
            // to publish `my_gen` before publishing `next_gen` so happens-before stays transitive.
            if b.gen_.load(rt::sync::Ordering::Acquire) < my_gen {
                barrier_wait_until(b, my_gen);
            } else {
                barrier_check_unpoisoned(b);
            }
            b.gen_.store(next_gen, rt::sync::Ordering::Release);
            os::fence(rt::sync::Ordering::SeqCst);
            let _ = b.wake.fetch_add(1, rt::sync::Ordering::AcqRel);
            os::wake_all(wake_addr);
            break 'defer_2 rt::Flow::Return(true);
        };
        mutex_unwind_leave(tok);
        match end_2__ {
            rt::Flow::Return(v) => return v,
        }
    }
    // Followers have already recorded their arrival; unlink before waiting so a trap inside this
    // follower's wait does not poison healthy peers that can still finish `my_gen`.
    mutex_unwind_leave(tok);
    barrier_wait_until(b, next_gen);
    false
}

impl Barrier {
    /// Blocks until all `parties` callers in the current generation have called `wait`.
    ///
    /// Returns `true` for the single leader caller that completed the generation, and `false` for all
    /// other callers in that generation. For a 1-party barrier, returns `true` immediately. Traps if
    /// the barrier was poisoned by a leader trap across an `@export` boundary.
    #[inline]
    pub fn wait(&self) -> bool {
        if self.num_parties == 1 {
            return true;
        }
        barrier_wait_multi(self)
    }
}
