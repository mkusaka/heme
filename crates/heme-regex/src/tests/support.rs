//! What the translated tests need from Blood's test runtime.
use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;
use std::time::Instant;

struct Counting;

thread_local! {
    static ALLOCS: Cell<usize> = const { Cell::new(0) };
    static BYTES: Cell<usize> = const { Cell::new(0) };
}

fn note(bytes: usize) {
    // The counters may be gone while a thread shuts down; those allocations do not matter.
    let _ = ALLOCS.try_with(|n| n.set(n.get() + 1));
    let _ = BYTES.try_with(|n| n.set(n.get() + bytes));
}

// SAFETY: every call is passed on to the system allocator unchanged.
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 {
        note(l.size());
        // SAFETY: the caller upholds the contract for `l`.
        unsafe { System.alloc(l) }
    }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) {
        // SAFETY: the caller passes a block this allocator returned for `l`.
        unsafe { System.dealloc(p, l) }
    }
    unsafe fn realloc(&self, p: *mut u8, l: Layout, n: usize) -> *mut u8 {
        note(n);
        // SAFETY: the caller passes a block this allocator returned for `l`.
        unsafe { System.realloc(p, l, n) }
    }
}

#[global_allocator]
static ALLOCATOR: Counting = Counting;

/// Allocations this thread has made so far.
pub(super) fn heap_allocs() -> usize {
    ALLOCS.with(Cell::get)
}
/// Runs `f` under Blood's `@budget(max_heap_allocs: max)`: more allocations than that fail the test.
pub(super) fn heap_budget<T>(max: usize, f: impl FnOnce() -> T) -> T {
    let before = heap_allocs();
    let out = f();
    let made = heap_allocs() - before;
    assert!(
        made <= max,
        "heap budget exceeded: {made} allocations, at most {max} allowed"
    );
    out
}
/// Bytes this thread has asked for so far.
pub(super) fn heap_bytes() -> usize {
    BYTES.with(Cell::get)
}
pub(super) fn now_ns() -> usize {
    thread_local!(static START: Instant = Instant::now());
    START.with(|s| s.elapsed().as_nanos() as usize)
}
pub(super) fn repeat_str(s: &str, n: usize) -> String {
    s.repeat(n)
}

/// Blood's SplitMix64 stream, so seeded tests see the same inputs.
#[derive(Clone, Debug)]
pub(super) struct Rng {
    state: usize,
}

impl Rng {
    pub(super) fn seeded(seed: usize) -> Rng {
        Rng { state: seed }
    }
    pub(super) fn next(&mut self) -> usize {
        self.state = self.state.wrapping_add(11400714819323198485);
        Rng::mix(self.state)
    }
    fn mix(z: usize) -> usize {
        let z = (z ^ (z >> 30)).wrapping_mul(13787848793156543929);
        let z = (z ^ (z >> 27)).wrapping_mul(10723151780598845931);
        z ^ (z >> 31)
    }
    /// A number in `0..n`, each equally likely.
    pub(super) fn below(&mut self, n: usize) -> usize {
        let skip = (usize::MAX - n + 1) % n;
        loop {
            let x = self.next();
            if x >= skip {
                return x % n;
            }
        }
    }
}

/// The draws of one property trial and what it wants shown when it fails.
pub(super) struct Tape {
    rng: Rng,
    shown: Vec<String>,
}

impl Tape {
    pub(super) fn pick(&mut self, n: usize) -> usize {
        self.rng.below(n)
    }
    /// A number in `lo..=hi`.
    pub(super) fn uint_span(&mut self, lo: usize, hi: usize) -> usize {
        lo + self.rng.below(hi - lo + 1)
    }
    pub(super) fn show(&mut self, name: &str, value: &str) {
        self.shown.push(format!("{name} = {value}"));
    }
}

/// Runs `trial` with fresh draws. Unlike Blood's `verify.property` it does not shrink a failure.
pub(super) fn property(name: &str, seed: usize, trials: usize, trial: impl Fn(&mut Tape) -> bool) {
    // Blood mixes the seed first (`derive_trial_seed`), so that near seeds share no trials.
    let mut seeds = Rng::seeded(Rng::mix(seed));
    for k in 0..trials {
        let rng = Rng::seeded(seeds.next());
        let mut t = Tape { rng, shown: vec![] };
        assert!(trial(&mut t), "{name}, trial {k}: {}", t.shown.join(", "));
    }
}

/// Runs `f` with the 8 MiB stack a program's main thread has.
pub(super) fn on_main_sized_stack(f: fn()) {
    let t = std::thread::Builder::new().stack_size(8 << 20).spawn(f);
    t.unwrap().join().unwrap();
}
