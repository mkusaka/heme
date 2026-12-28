//! `@budget(max_steps: n)` in tests: how much work a function may do.
//!
//! Blood counts the steps of its interpreter. A native program has none, so the instructions that
//! the processor completes stand for them, one for one. A step is one operation of Blood's
//! intermediate form with its check, and an optimized build needs less than one instruction for it:
//! 8000 nested links in `pkg/md`, for which the authors of Blood note 8 million steps, take 2.4
//! million instructions at `opt-level = 1`, and 200000 ampersands, for 150 million steps, take 32
//! million. The limits of these tests are far below what quadratic work would take, so they do not
//! have to be exact. A build with `opt-level = 0` can exceed them.
//!
//! Only macOS tells a process its own count without special rights. Elsewhere the absolute limit is
//! not checked (nor on a virtual Mac, as those of GitHub are), and [`growth`], which runs everywhere, compares processor time.
//!
//! The count is that of the whole process. `cargo nextest` runs each test in its own process; under
//! `cargo test`, tests that run at the same time are counted too, so run those with one thread.

/// Instructions that this process has completed.
#[cfg(all(target_os = "macos", not(miri)))]
fn instructions() -> Option<u64> {
    let mut info = std::mem::MaybeUninit::<libc::rusage_info_v4>::zeroed();
    // SAFETY: the buffer has the type that this flavor asks for.
    let rc = unsafe {
        libc::proc_pid_rusage(
            libc::getpid(),
            libc::RUSAGE_INFO_V4,
            info.as_mut_ptr().cast(),
        )
    };
    // SAFETY: it was filled with zeroes before the call, which is a valid value.
    (rc == 0)
        .then(|| unsafe { info.assume_init() }.ri_instructions)
        .filter(|n| *n > 0)
}
#[cfg(not(all(target_os = "macos", not(miri))))]
fn instructions() -> Option<u64> {
    None
}

/// Whether this system counts the instructions of a process. If not, no absolute limit is checked. A virtual Mac answers 0.
pub fn counted() -> bool {
    instructions().is_some()
}

/// How many pages the system has put in place for this process.
fn faults() -> u64 {
    if cfg!(miri) {
        return 0;
    }
    let mut usage = std::mem::MaybeUninit::<libc::rusage>::zeroed();
    // SAFETY: `usage` is a valid place for the answer, and zeroes are a valid value of it.
    let usage = unsafe {
        libc::getrusage(libc::RUSAGE_SELF, usage.as_mut_ptr());
        usage.assume_init()
    };
    (usage.ru_minflt + usage.ru_majflt) as u64
}

/// The start of a stretch of work. The count of the system has more in it than the work: the questions themselves, and what the
/// kernel does when the process touches a page for the first time. Both are measured and taken off, each with the least that it
/// cost in many tries, so that rather too little is taken off than too much.
struct Mark {
    instructions: u64,
    faults: u64,
}
impl Mark {
    fn new() -> Option<Mark> {
        Some(Mark {
            instructions: instructions()?,
            faults: faults(),
        })
    }
    /// The instructions since then, and the page faults among them.
    fn since(&self) -> Option<(u64, u64)> {
        let faults = faults() - self.faults;
        Some((instructions()? - self.instructions, faults))
    }
    fn work(&self) -> Option<u64> {
        let (all, faults) = self.since()?;
        let (asking, fault) = costs();
        Some(all.saturating_sub(asking + faults * fault))
    }
}

/// The least that the questions cost, and the least that a page fault costs.
fn costs() -> (u64, u64) {
    static COSTS: std::sync::OnceLock<(u64, u64)> = std::sync::OnceLock::new();
    *COSTS.get_or_init(|| {
        const TIMES: usize = 64;
        let asking = (0..TIMES)
            .filter_map(|_| Mark::new()?.since())
            .filter(|(_, faults)| *faults == 0)
            .map(|(all, _)| all)
            .min()
            .unwrap_or(0);
        // SAFETY: the call takes an integer.
        let page = unsafe { libc::sysconf(libc::_SC_PAGESIZE) } as usize;
        // Large enough to come from the system, which gives it a page at a time.
        let mut fresh: Vec<u8> = vec![0; page * TIMES * 4];
        let fault = fresh
            .chunks_mut(page)
            .filter_map(|c| {
                let mark = Mark::new()?;
                std::hint::black_box(c)[0] = 1;
                mark.since()
            })
            .filter(|(_, faults)| *faults == 1)
            .map(|(all, _)| all.saturating_sub(asking))
            .min()
            .unwrap_or(0);
        (asking, fault)
    })
}

/// Nanoseconds of processor time that this thread has used.
fn cpu_ns() -> u64 {
    let mut t = libc::timespec {
        tv_sec: 0,
        tv_nsec: 0,
    };
    // SAFETY: `t` is a valid place for the answer.
    let rc = unsafe { libc::clock_gettime(libc::CLOCK_THREAD_CPUTIME_ID, &mut t) };
    assert_eq!(rc, 0, "no clock for the time of a thread");
    t.tv_sec as u64 * 1_000_000_000 + t.tv_nsec as u64
}

/// What a panic for too many steps carries, so that [`crate::testing::check`] can tell it from every other failure.
///
/// Interrupts that the kernel handles while the work runs are counted, too, and nothing tells them apart. They come by chance, in
/// about one of 300 measurements on a busy machine. This noise only ever adds instructions and never takes any away, so the least
/// of several measurements is the closest to the work, and the true count is not above it. That is why a test that went over a
/// limit is measured again, with the same limit: to ask whether it ever stays below is to compare the least of the measurements
/// with the limit. Work that is too much is over it every time, and the test fails.
pub struct TooManySteps {
    pub used: u64,
    pub max: u64,
}

/// Stops when the code it guards does more work than `max` steps.
pub struct StepBudget {
    start: Option<Mark>,
    max: u64,
}
impl StepBudget {
    pub fn new(max: u64) -> Self {
        costs();
        StepBudget {
            start: Mark::new(),
            max,
        }
    }
}
impl Drop for StepBudget {
    fn drop(&mut self) {
        let Some(used) = self.start.as_ref().and_then(Mark::work) else {
            return;
        };
        if std::env::var_os("HEME_SHOW_STEPS").is_some() {
            eprintln!("steps: {used} instructions of {}", self.max);
        }
        if used > self.max && !std::thread::panicking() {
            let max = self.max;
            std::panic::panic_any(TooManySteps { used, max });
        }
    }
}

/// How many times the work of `small` is in `large`. Each runs three times, and the least counts.
pub fn growth(mut small: impl FnMut(), mut large: impl FnMut()) -> f64 {
    if !counted() {
        return growth_of_time(&mut small, &mut large);
    }
    let least = |f: &mut dyn FnMut()| {
        (0..3)
            .map(|_| {
                let start = instructions();
                f();
                instructions().unwrap_or(0) - start.unwrap_or(0)
            })
            .min()
            .unwrap()
    };
    let small = least(&mut small);
    least(&mut large) as f64 / small.max(1) as f64
}

/// The same with processor time.
///
/// A larger input can need fresh pages from the system on every run where the smaller one needs none, and that is no work of the
/// program. So the memory of one run is kept for the next, and a first run of each, which does not count, has put the pages in
/// place. Both take turns, and there are two ways to compare them. What else disturbs a run only ever makes it longer, so the least
/// of each counts. But on a processor that others keep busy, the short run finds a quiet moment and the long one never does. The two
/// runs of one turn see much the same disturbance, so the median of their ratios does not have that error; it has others when the
/// disturbance comes and goes. Work that grows too fast shows in both, so the lower one is the answer.
fn growth_of_time(small: &mut dyn FnMut(), large: &mut dyn FnMut()) -> f64 {
    const TURNS: usize = 15;
    const LEAST_NS: u64 = 60_000_000;
    keep_memory();
    large();
    small();
    let cost = |f: &mut dyn FnMut()| {
        let start = cpu_ns();
        f();
        cpu_ns() - start
    };
    let (mut least_small, mut least_large) = (u64::MAX, u64::MAX);
    let (mut ratios, mut all) = (Vec::new(), 0);
    while ratios.len() < TURNS || all < LEAST_NS {
        let (a, b) = (cost(small), cost(large));
        (least_small, least_large) = (least_small.min(a), least_large.min(b));
        ratios.push(b as f64 / a.max(1) as f64);
        all += a + b;
    }
    ratios.sort_by(f64::total_cmp);
    let (least, median) = (
        least_large as f64 / least_small.max(1) as f64,
        ratios[ratios.len() / 2],
    );
    if least < median { least } else { median }
}

/// Tells the allocator of this process, once, to give no memory back, and to take none from outside of its heap. Only [`growth`] asks
/// for it, which only tests call.
fn keep_memory() {
    #[cfg(all(target_os = "linux", target_env = "gnu"))]
    {
        static ONCE: std::sync::Once = std::sync::Once::new();
        // SAFETY: the calls take integers. glibc writes each into a word of its own, without a lock against threads that allocate at
        // the same time: they see the old limit or the new one, and both are valid. `cargo nextest` has no other test in the process.
        ONCE.call_once(|| unsafe {
            libc::mallopt(libc::M_MMAP_MAX, 0);
            libc::mallopt(libc::M_TRIM_THRESHOLD, libc::c_int::MAX);
        });
    }
}
