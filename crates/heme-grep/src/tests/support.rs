//! What the translated tests need from Blood's test runtime.
use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;

struct Counting;

thread_local! {
    static BYTES: Cell<usize> = const { Cell::new(0) };
}

fn note(bytes: usize) {
    // The counter may be gone while a thread shuts down; those allocations do not matter.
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

/// Bytes this thread has asked for so far.
pub(super) fn heap_bytes() -> usize {
    BYTES.with(Cell::get)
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
    pub(super) fn bool(&mut self) -> bool {
        self.pick(2) == 1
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
pub(super) fn property(
    name: &str,
    seed: usize,
    trials: usize,
    mut trial: impl FnMut(&mut Tape) -> bool,
) {
    // Blood mixes the seed first (`derive_trial_seed`), so that near seeds share no trials.
    let mut seeds = Rng::seeded(Rng::mix(seed));
    for k in 0..trials {
        let rng = Rng::seeded(seeds.next());
        let mut t = Tape { rng, shown: vec![] };
        assert!(trial(&mut t), "{name}, trial {k}: {}", t.shown.join(", "));
    }
}

/// What a test replaced for its thread, put back at the end of the scope.
pub(super) struct Layers {
    env: Option<std::collections::HashMap<String, String>>,
    tty: Option<bool>,
    deterministic: bool,
}
impl Drop for Layers {
    fn drop(&mut self) {
        crate::sys::TEST_ENV.set(self.env.take());
        crate::sys::TEST_TTY.set(self.tty);
        crate::tasks::turns::DETERMINISTIC.set(self.deterministic);
    }
}
/// Replaces the environment and the terminal like the layers of the same names in Blood's tests.
pub(super) fn layers(names: &[&str]) -> Layers {
    let old = Layers {
        env: crate::sys::TEST_ENV.with_borrow(Clone::clone),
        tty: crate::sys::TEST_TTY.get(),
        deterministic: crate::tasks::turns::DETERMINISTIC.get(),
    };
    for name in names {
        const XTERM: (&str, &str) = ("TERM", "xterm-256color");
        let vars: &[(&str, &str)] = match *name {
            "FakeTty" | "FakePipe" => {
                crate::sys::TEST_TTY.set(Some(*name == "FakeTty"));
                continue;
            }
            "Tasks.Deterministic" | "PoolTasks" => {
                crate::tasks::turns::DETERMINISTIC.set(*name != "PoolTasks");
                continue;
            }
            "EmptyEnv" | "W15Env" | "Env.Test" => &[],
            "JFHome" => &[("HOME", "/tmp/b2_hgrep_jf_home")],
            "XtermEnv" => &[XTERM],
            "EnvNoColor" => &[("NO_COLOR", "1"), XTERM],
            "EnvNoColorEmpty" => &[("NO_COLOR", ""), XTERM],
            "EnvCliColorZero" => &[("CLICOLOR", "0"), XTERM],
            "EnvCliColorForce" => &[("CLICOLOR_FORCE", "1"), XTERM],
            "EnvTermDumb" => &[("TERM", "dumb")],
            "EnvTermDumbForced" => &[("TERM", "dumb"), ("FORCE_COLOR", "1")],
            "UserProfileOnlyEnv" => &[("USERPROFILE", "C:/Users/Alice")],
            // Nothing bgrep writes to standard error through these can fail it.
            "Stdio.Capture" | "Stdio.BrokenPipe" | "Stdio.Full" => continue,
            _ => panic!("unknown layer {name}"),
        };
        let own = |(k, v): &(&str, &str)| (k.to_string(), v.to_string());
        crate::sys::TEST_ENV.set(Some(vars.iter().map(own).collect()));
    }
    old
}

/// The errors of a decompressing test helper.
#[derive(Debug)]
pub(super) enum ToolError {
    Errno(crate::os::Errno),
    Io(crate::sys::IoError),
    Decompress(crate::DecompressError),
}
macro_rules! tool_error {
    ($($from:ty => $name:ident)*) => {$(
        impl From<$from> for ToolError {
            fn from(e: $from) -> ToolError {
                ToolError::$name(e)
            }
        }
    )*};
}
tool_error! {
    crate::os::Errno => Errno
    crate::sys::IoError => Io
    crate::DecompressError => Decompress
}
impl From<crate::StreamError> for ToolError {
    fn from(e: crate::StreamError) -> ToolError {
        match e {
            crate::StreamError::Errno(e) => ToolError::Errno(e),
            crate::StreamError::Decompress(e) => ToolError::Decompress(e),
        }
    }
}
