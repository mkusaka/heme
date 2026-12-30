//! What Blood's test runtime gives: errors of any kind, and counts of allocations.
use heme_alloc::Heap;
use std::alloc::{GlobalAlloc, Layout};
use std::cell::Cell;
use std::sync::{Arc, Mutex};

/// Any error, with its text and where a test passed it on. It has no `Debug`, or `From` would not
/// cover every type that has.
pub struct AnyError(String);

impl<E: std::fmt::Debug> From<E> for AnyError {
    #[track_caller]
    fn from(e: E) -> Self {
        AnyError(format!("{e:?} at {}", std::panic::Location::caller()))
    }
}

pub type TestResult = Result<(), AnyError>;

/// Makes every default action a plain one, as it is when `blood test` starts a test.
///
/// On macOS, `exec` puts the action of a signal back to the default but keeps the flags of the handler that the parent had.
/// `cargo nextest` has handlers with `SA_SIGINFO`, and to `std.rt.term_exit`, here and in Blood, such a signal does not
/// have its default action. Actions that are ignored on purpose stay so.
fn plain_defaults() {
    if cfg!(miri) {
        return;
    }
    static ONCE: std::sync::Once = std::sync::Once::new();
    ONCE.call_once(|| {
        for signal in 1..32 {
            let mut now = std::mem::MaybeUninit::<libc::sigaction>::zeroed();
            // SAFETY: `now` is a valid place for the answer, and the call changes nothing.
            if unsafe { libc::sigaction(signal, std::ptr::null(), now.as_mut_ptr()) } != 0 {
                continue;
            }
            // SAFETY: it was filled with zeroes before the call, which is a valid value.
            let mut now = unsafe { now.assume_init() };
            if now.sa_sigaction == libc::SIG_DFL && now.sa_flags != 0 {
                now.sa_flags = 0;
                // SAFETY: the default action needs no function.
                unsafe { libc::sigaction(signal, &now, std::ptr::null_mut()) };
            }
        }
    });
}

/// How often a test is measured at most.
const MEASUREMENTS: usize = 5;

/// Runs the body of a test. It fails at its first failure of any kind but one: when it went over a limit of steps, it is measured
/// again, see [`TooManySteps`](crate::steps::TooManySteps). Each measurement is reported with the name of the test and the limit.
#[track_caller]
pub fn check(mut test: impl FnMut() -> TestResult) {
    plain_defaults();
    let mut counts = Vec::new();
    loop {
        let cause = match std::panic::catch_unwind(std::panic::AssertUnwindSafe(&mut test)) {
            Ok(Ok(())) => break,
            Ok(Err(e)) => panic!("{}", e.0),
            Err(cause) => cause,
        };
        let Some(over) = cause.downcast_ref::<crate::steps::TooManySteps>() else {
            std::panic::resume_unwind(cause);
        };
        counts.push(over.used);
        let thread = std::thread::current();
        eprintln!(
            "{}: measurement {} of at most {MEASUREMENTS}: {} instructions, the limit is {}",
            thread.name().unwrap_or("a test"),
            counts.len(),
            over.used,
            over.max
        );
        assert!(
            counts.len() < MEASUREMENTS,
            "over the limit of {} instructions each time: {counts:?}",
            over.max
        );
    }
    if !counts.is_empty() {
        eprintln!(
            "below the limit in measurement {}, over it before: {counts:?}",
            counts.len() + 1
        );
    }
}

/// What Blood draws for the parameters of a test behind its seed: one number below each width, or any for `u64::MAX`.
/// The tape goes on where they end, for a test that draws from it itself.
pub fn case_words(seed: u64, widths: &[u64]) -> (Vec<u64>, crate::Tape) {
    let mut tape = crate::Tape::fresh(seed);
    let draw = |&w: &u64| {
        if w == u64::MAX {
            tape.pick_any()
        } else {
            tape.pick(w)
        }
    };
    let words = widths.iter().map(draw).collect();
    (words, tape)
}
/// A `[u8; N]` parameter, from eight bytes a word.
pub fn case_bytes<const N: usize>(words: &[u64]) -> [u8; N] {
    std::array::from_fn(|i| words[i / 8].to_le_bytes()[i % 8])
}

/// What the body of a property answers.
pub trait Passed {
    fn passed(self) -> bool;
}
impl Passed for () {
    fn passed(self) -> bool {
        true
    }
}
impl Passed for bool {
    fn passed(self) -> bool {
        self
    }
}

/// The seed of one attempt, as `derive_trial_seed` of `pkg/verify` makes it.
fn trial_seed(seed: u64, attempt: u64) -> u64 {
    let step = attempt
        .wrapping_add(1)
        .wrapping_mul(crate::tape_rng::SPLITMIX_GAMMA);
    crate::tape_rng::splitmix_mix(crate::tape_rng::splitmix_mix(seed).wrapping_add(step))
}

fn default_seed(name: &str) -> u64 {
    let fnv1a = |h: u64, b: u8| (h ^ u64::from(b)).wrapping_mul(0x100_0000_01b3);
    name.bytes().fold(0xcbf2_9ce4_8422_2325, fnv1a).max(1)
}

/// `verify.property`: runs `body` with the choices that Blood draws for `trials` attempts. The seed 0
/// stands for the hash of the name. A failure is not made smaller.
#[track_caller]
pub fn property<R: Passed>(
    name: &str,
    seed: u64,
    trials: u64,
    mut body: impl FnMut(&mut crate::Tape) -> R,
) {
    assert!(
        trials > 0,
        "{name}: 0 trials configured, so nothing was sampled"
    );
    let seed = match seed {
        0 => default_seed(name),
        _ => seed,
    };
    for trial in 0..trials {
        let mut tape = crate::Tape::fresh(trial_seed(seed, trial));
        let run = std::panic::AssertUnwindSafe(|| assert!(body(&mut tape).passed()));
        if let Err(cause) = std::panic::catch_unwind(run) {
            eprintln!("{name}: trial {trial} of seed {seed}");
            std::panic::resume_unwind(cause);
        }
    }
}

/// `std.Draw` for the types used in property parameters and `Gen.any`.
pub trait Draw {
    fn draw(tape: &mut crate::Tape) -> Self;
}

impl Draw for bool {
    fn draw(tape: &mut crate::Tape) -> Self {
        tape.bool()
    }
}

macro_rules! draw_int {
    ($unsigned:ty, $signed:ty) => {
        impl Draw for $unsigned {
            fn draw(tape: &mut crate::Tape) -> Self {
                tape.uint_span(0, Self::MAX as u64) as Self
            }
        }
        impl Draw for $signed {
            fn draw(tape: &mut crate::Tape) -> Self {
                let neg = tape.bool();
                let mag = tape.uint_span(0, Self::MAX as u64) as Self;
                if neg { -1 - mag } else { mag }
            }
        }
    };
}
draw_int!(u8, i8);
draw_int!(u16, i16);
draw_int!(u32, i32);
draw_int!(u64, i64);

impl<T: Draw, const N: usize> Draw for [T; N] {
    fn draw(tape: &mut crate::Tape) -> Self {
        std::array::from_fn(|_| T::draw(tape))
    }
}

/// The `std.Gen.Memory` layer shared by a property's parameters, body and helpers.
pub struct Gen {
    tape: crate::Tape,
    rejected: bool,
    notes: Vec<String>,
}

static GEN: crate::service::Service<Mutex<Gen>> = crate::service::Service::new();

impl Gen {
    fn with<R>(f: impl FnOnce(&mut Self) -> R) -> R {
        let active = GEN.required("std.Gen");
        f(&mut active.lock().unwrap())
    }
    pub fn any<T: Draw>() -> T {
        Self::with(|g| T::draw(&mut g.tape))
    }
    pub fn argument<T: Draw + std::fmt::Debug>(label: &str) -> T {
        let value = Self::any();
        Self::show(label, &value);
        value
    }
    pub fn below(n: u64) -> u64 {
        Self::with(|g| g.tape.pick(n))
    }
    pub fn range(lo: u64, hi: u64) -> u64 {
        Self::with(|g| g.tape.uint_span(lo, hi))
    }
    pub fn range_i64(lo: i64, hi: i64) -> i64 {
        Self::with(|g| g.tape.int_span(lo, hi))
    }
    pub fn bool() -> bool {
        Self::any()
    }
    pub fn bytes(max: u64) -> Vec<u8> {
        Self::with(|g| {
            let len = g.tape.uint_span(0, max);
            (0..len).map(|_| u8::draw(&mut g.tape)).collect()
        })
    }
    pub fn cursor() -> u64 {
        Self::with(|g| g.tape.at as u64)
    }
    pub fn show(name: &str, value: &impl std::fmt::Debug) {
        Self::with(|g| g.notes.push(format!("{name}={value:?}")));
    }
    pub fn reject() {
        Self::with(|g| g.rejected = true);
    }
    pub fn is_rejected() -> bool {
        Self::with(|g| g.rejected)
    }
}

/// Blood's default `prop` run counts the all-zero probe, then uses consecutive biased
/// tapes. Unlike `verify.property`, an explicit `@seed(0)` means seed zero.
pub fn prop(name: &str, seed: Option<u64>, trials: u64, mut body: impl FnMut() -> TestResult) {
    assert!((1..=1_000_000).contains(&trials));
    let start = seed.unwrap_or_else(|| default_seed(name));
    check(|| {
        let mut accepted = 0;
        for attempt in 0..(10 * trials).max(100) {
            let seed = start.wrapping_add(attempt.wrapping_sub(1));
            let tape = if attempt == 0 {
                // A strict replay with no recorded choices always draws zero. No drift check here.
                crate::Tape::replaying_strict(&[])
            } else {
                crate::Tape::fresh_biased(seed)
            };
            let state = Arc::new(Mutex::new(Gen {
                tape,
                rejected: false,
                notes: Vec::new(),
            }));
            let _scope = GEN.provide(Arc::clone(&state));
            let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(&mut body));
            let state = state.lock().unwrap_or_else(|e| e.into_inner());
            if !matches!(result, Ok(Ok(()))) {
                let case = if attempt == 0 {
                    "zero probe".into()
                } else {
                    format!("seed {seed}")
                };
                eprintln!(
                    "{name}: trial {attempt}, {case}: {}",
                    state.notes.join(", ")
                );
                return result.unwrap_or_else(|cause| std::panic::resume_unwind(cause));
            }
            if !state.rejected {
                accepted += 1;
                if accepted == trials {
                    return Ok(());
                }
            }
        }
        panic!("{name}: accepted only {accepted} of {trials} trials")
    });
}

/// Counts what each thread asks for. A test binary makes it the global allocator.
pub struct Counting;

thread_local! {
    static ALLOCS: Cell<u64> = const { Cell::new(0) };
    static BYTES: Cell<u64> = const { Cell::new(0) };
}

pub(crate) fn note(size: usize) {
    // A thread that ends still allocates after its counters are gone.
    let _ = ALLOCS.try_with(|n| n.set(n.get() + 1));
    let _ = BYTES.try_with(|n| n.set(n.get() + size as u64));
}

// SAFETY: every call goes on unchanged to the allocator that programs have.
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 {
        note(l.size());
        // SAFETY: the caller upholds the contract.
        unsafe { Heap.alloc(l) }
    }
    unsafe fn alloc_zeroed(&self, l: Layout) -> *mut u8 {
        note(l.size());
        // SAFETY: as above.
        unsafe { Heap.alloc_zeroed(l) }
    }
    unsafe fn realloc(&self, p: *mut u8, l: Layout, n: usize) -> *mut u8 {
        note(n);
        // SAFETY: as above.
        unsafe { Heap.realloc(p, l, n) }
    }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) {
        // SAFETY: as above.
        unsafe { Heap.dealloc(p, l) }
    }
}

/// How often this thread has allocated. Only counts under [`Counting`].
pub fn heap_allocs() -> u64 {
    ALLOCS.get()
}
/// How many bytes this thread has asked for. Only counts under [`Counting`].
pub fn heap_bytes() -> u64 {
    BYTES.get()
}

/// `@budget(max_heap_allocs: n)`: stops when the code it guards allocates more often.
pub struct AllocBudget {
    start: u64,
    max: u64,
}
impl AllocBudget {
    pub fn new(max: u64) -> Self {
        AllocBudget {
            start: heap_allocs(),
            max,
        }
    }
}
impl Drop for AllocBudget {
    fn drop(&mut self) {
        let made = heap_allocs() - self.start;
        assert!(
            made <= self.max || std::thread::panicking(),
            "{made} allocations, at most {} allowed",
            self.max
        );
    }
}

/// `std.test.expect_trap_msg`: `f` stops, with a text that has `want` in it. A `requires` that does not
/// hold is an `assert!` here.
#[track_caller]
pub fn expect_trap_msg(want: &str, f: impl FnOnce()) {
    // The words of Rust for the stops of Blood.
    let said: &[&str] = match want {
        "requires_violation" => &["assertion failed"],
        "bounds_check" => &[
            "bounds_check",
            "out of range",
            "out of bounds",
            "index starts at",
            "past the end",
        ],
        "integer_overflow" => &["with overflow"],
        "division_by_zero" => &["divide by zero"],
        _ => &[want],
    };
    let e = std::panic::catch_unwind(std::panic::AssertUnwindSafe(f)).expect_err("no stop");
    let text = e
        .downcast_ref::<String>()
        .map(String::as_str)
        .or(e.downcast_ref::<&str>().copied());
    assert!(
        said.iter().any(|w| text.unwrap_or("").contains(w)),
        "{want}: {text:?}"
    );
}

/// The same in a child process that has only this thread, for tests of signals: one that is sent to
/// the process may otherwise end up in the thread of the harness, which does not block it.
#[cfg(test)]
#[track_caller]
pub fn check_alone(test: impl FnMut() -> TestResult) {
    // SAFETY: the other thread of a test process waits, so no lock is held that the child needs.
    let child = unsafe { libc::fork() };
    if child == 0 {
        let run = std::panic::AssertUnwindSafe(|| check(test));
        let failed = std::panic::catch_unwind(run).is_err();
        // SAFETY: the child ends here, without the ends of the harness.
        unsafe { libc::_exit(if failed { 101 } else { 0 }) };
    }
    let mut status = 0;
    // SAFETY: `status` is writable, and the child is ours.
    let got = unsafe { libc::waitpid(child, &raw mut status, 0) };
    assert_eq!((got, status), (child, 0), "the child that ran the test");
}

/// `std.test.expect_trap`: `f` stops.
#[track_caller]
pub fn expect_trap(f: impl FnOnce()) {
    // A child runs it, as in Blood: a failed allocation ends the whole process here.
    // SAFETY: nextest gives each test a process of its own, and the other threads of it only wait.
    let child = unsafe { libc::fork() };
    if child == 0 {
        let went_on = std::panic::catch_unwind(std::panic::AssertUnwindSafe(f)).is_ok();
        // SAFETY: the child ends here.
        unsafe { libc::_exit(if went_on { 0 } else { 101 }) };
    }
    let mut status = 0;
    // SAFETY: `status` is writable, and the child is ours.
    assert_eq!(unsafe { libc::waitpid(child, &mut status, 0) }, child);
    assert_ne!(status, 0, "no stop");
}

#[cfg(test)]
mod property_tests {
    /// The seeds and the first choices are what a Blood program with the same calls printed.
    #[test]
    fn attempts_draw_what_blood_draws() {
        let want = [
            (5, 0, 7_687_626_429_108_956_431, 704, 86),
            (5, 1, 9_893_497_053_500_765_580, 547, 63),
            (5, 2, 14_449_662_404_081_437_896, 355, 40),
            (
                1_311_768_467_463_790_321,
                0,
                16_431_377_225_426_611_534,
                874,
                16,
            ),
            (
                1_311_768_467_463_790_321,
                1,
                3_943_967_015_477_376_802,
                80,
                14,
            ),
            (
                1_311_768_467_463_790_321,
                2,
                15_030_693_473_877_699_472,
                576,
                47,
            ),
        ];
        for (seed, attempt, derived, pick, span) in want {
            assert_eq!(super::trial_seed(seed, attempt), derived);
            let mut tape = crate::Tape::fresh(derived);
            assert_eq!((tape.pick(1000), tape.uint_span(5, 90)), (pick, span));
        }
    }

    #[test]
    fn seed_0_is_the_hash_of_the_name() {
        let first = |seed| {
            let mut got = 0;
            super::property("property", seed, 1, |tape| got = tape.pick_any());
            got
        };
        assert_eq!(first(0), first(6_402_547_591_711_310_984));
        assert_ne!(first(0), first(1));
    }
}
