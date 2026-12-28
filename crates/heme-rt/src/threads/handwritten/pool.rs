//! The thread pool of a process: the scheduler of `std/rt/sync.blood`, behind [`crate::tasks`].
//!
//! It follows Blood's in what a program can notice:
//!
//! - Nothing runs before the first fork. A carrier (a pool thread) starts when a queued job has no
//!   free one, and stays. One past the target that finds nothing for five seconds leaves.
//! - A thread runs program code only with a token. There are as many as CPUs, or as `BLOOD_THREADS`
//!   says. The forking thread holds one from its fork to the end of its join. A thread that is about
//!   to block gives its token away, so any number of blocked jobs starve nobody.
//! - A carrier takes the oldest job. A thread that joins runs the jobs of that scope itself, the
//!   newest first, and no others.
//! - A thread with nothing to do looks a few times, a few microseconds in all, and then sleeps. It
//!   never yields the processor, which on a busy machine puts it behind every other process.
//! - Carriers are never joined. They end with the process.
//!
//! One lock guards the queue, where Blood has a deque for every carrier. A fork is a share of a
//! parallel step, not a small task, so the lock is free nearly always. Blood's rescue thread, which
//! lends tokens when every holder sleeps in a system call that the runtime was not told of, is left
//! out.
use std::any::Any;
use std::cell::{Cell, OnceCell};
use std::collections::VecDeque;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, OnceLock, PoisonError};
use std::thread::Thread;
use std::time::{Duration, Instant};

/// `POOL_MAX_SLOTS`.
const MAX_SLOTS: u64 = 4_096;
/// `SPIN_SCANS`: how often a join looks before it sleeps.
const SPIN_SCANS: u32 = 24;
/// How often a carrier without work looks.
const IDLE_SCANS: u32 = 4;
/// `CARRIER_IDLE_NS`.
const CARRIER_IDLE: Duration = if cfg!(test) {
    Duration::from_millis(200)
} else {
    Duration::from_secs(5)
};
/// How long no carrier is started after the system refused one, at first and at most.
const BACKOFF: (Duration, Duration) = (Duration::from_millis(10), Duration::from_secs(1));
/// `WORKER_STACK_BYTES`.
const STACK: usize = 8 << 20;

/// No code that holds one of these locks can panic.
pub fn lock<T: ?Sized>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

/// `pool_spin_pause`: longer with each look, up to 16 hints.
fn pause(looks: u32) {
    for _ in 0..(looks.min(7) + 1) << 1 {
        std::hint::spin_loop();
    }
}

/// The waits of `std/rt/futex.blood`: a thread sleeps on a word as long as it has a value. On other systems, and on a macOS
/// from before 14.4, which lacks the calls (Blood's programs do not start there), `std::thread::park` does it.
mod word {
    use std::sync::atomic::AtomicU32;
    use std::time::Duration;

    #[cfg(target_os = "macos")]
    mod os {
        use super::*;
        use std::ffi::{CStr, c_int, c_void};
        use std::sync::OnceLock;

        type Wait = unsafe extern "C" fn(*mut c_void, u64, usize, u32) -> c_int;
        type WaitFor = unsafe extern "C" fn(*mut c_void, u64, usize, u32, u32, u64) -> c_int;
        type Wake = unsafe extern "C" fn(*mut c_void, usize, u32) -> c_int;
        struct Calls {
            wait: Wait,
            wait_for: WaitFor,
            wake: Wake,
        }
        /// `OS_CLOCK_MACH_ABSOLUTE_TIME`.
        const CLOCK: u32 = 32;

        fn calls() -> Option<&'static Calls> {
            static CALLS: OnceLock<Option<Calls>> = OnceLock::new();
            CALLS
                .get_or_init(|| {
                    // SAFETY: the name ends in a zero byte.
                    let find =
                        |name: &CStr| unsafe { libc::dlsym(libc::RTLD_DEFAULT, name.as_ptr()) };
                    let wait = find(c"os_sync_wait_on_address");
                    let wait_for = find(c"os_sync_wait_on_address_with_timeout");
                    let wake = find(c"os_sync_wake_by_address_any");
                    if wait.is_null() || wait_for.is_null() || wake.is_null() {
                        return None;
                    }
                    // SAFETY: these are the types of <os/os_sync_wait_on_address.h>.
                    unsafe {
                        Some(Calls {
                            wait: std::mem::transmute::<*mut c_void, Wait>(wait),
                            wait_for: std::mem::transmute::<*mut c_void, WaitFor>(wait_for),
                            wake: std::mem::transmute::<*mut c_void, Wake>(wake),
                        })
                    }
                })
                .as_ref()
        }
        pub fn wait(word: &AtomicU32, value: u32, left: Option<Duration>) -> bool {
            let Some(calls) = calls() else { return false };
            let at = word.as_ptr().cast();
            // SAFETY: `word` is borrowed, so it stays in place, and it has the four bytes that are looked at.
            unsafe {
                match left {
                    None => (calls.wait)(at, value.into(), 4, 0),
                    // A wait may end early, so a longer one is cut (`DARWIN_WAIT_MAX_NS`). Zero is not allowed.
                    Some(d) => {
                        let ns = d.as_nanos().clamp(1, 2_147_483_647_000_000_000) as u64;
                        (calls.wait_for)(at, value.into(), 4, 0, CLOCK, ns)
                    }
                }
            };
            true
        }
        pub fn wake(word: &AtomicU32) -> bool {
            let Some(calls) = calls() else { return false };
            // SAFETY: as in `wait`. That nobody sleeps there is not an error for us.
            unsafe { (calls.wake)(word.as_ptr().cast(), 4, 0) };
            true
        }
    }

    #[cfg(target_os = "linux")]
    mod os {
        use super::*;

        pub fn wait(word: &AtomicU32, value: u32, left: Option<Duration>) -> bool {
            let time = left.map(|d| libc::timespec {
                tv_sec: d.as_secs().min(0x7fff_ffff) as _,
                tv_nsec: d.subsec_nanos() as _,
            });
            let time = time.as_ref().map_or(std::ptr::null(), std::ptr::from_ref);
            // SAFETY: `word` is borrowed, so it stays in place, and `time` is null or lives until the call returns.
            unsafe {
                libc::syscall(
                    libc::SYS_futex,
                    word.as_ptr(),
                    libc::FUTEX_WAIT | libc::FUTEX_PRIVATE_FLAG,
                    value,
                    time,
                )
            };
            true
        }
        pub fn wake(word: &AtomicU32) -> bool {
            // SAFETY: `word` is borrowed, so it stays in place.
            unsafe {
                libc::syscall(
                    libc::SYS_futex,
                    word.as_ptr(),
                    libc::FUTEX_WAKE | libc::FUTEX_PRIVATE_FLAG,
                    1,
                )
            };
            true
        }
    }

    #[cfg(not(any(target_os = "macos", target_os = "linux")))]
    mod os {
        use super::*;

        pub fn wait(_: &AtomicU32, _: u32, _: Option<Duration>) -> bool {
            false
        }
        pub fn wake(_: &AtomicU32) -> bool {
            false
        }
    }

    /// Sleeps while `word` is `value`, at most for `left`. May return for no reason. `false`: this system has no such call.
    pub use os::wait;
    /// Wakes a thread that sleeps on `word`. `false`: this system has no such call.
    pub use os::wake;
}

/// Where one thread sleeps.
#[derive(Debug)]
pub struct Parker {
    /// 1 once somebody has woken the thread.
    woken: AtomicU32,
    thread: Thread,
}

thread_local! {
    static PARKER: OnceCell<Arc<Parker>> = const { OnceCell::new() };
    /// Whether this thread holds a token.
    static HOLDS: Cell<bool> = const { Cell::new(false) };
    /// How many pool jobs this thread is inside of.
    static DEPTH: Cell<u32> = const { Cell::new(0) };
    /// Whether this thread is a carrier.
    static CARRIER: Cell<bool> = const { Cell::new(false) };
}

impl Parker {
    pub fn current() -> Arc<Parker> {
        PARKER.with(|p| {
            Arc::clone(p.get_or_init(|| {
                Arc::new(Parker {
                    woken: AtomicU32::new(0),
                    thread: std::thread::current(),
                })
            }))
        })
    }

    pub fn wake(&self) {
        self.woken.store(1, Ordering::Release);
        if !word::wake(&self.woken) {
            self.thread.unpark();
        }
    }

    /// Forgets an earlier wake.
    fn reset(&self) {
        self.woken.store(0, Ordering::Relaxed);
    }

    /// Sleeps until a wake, or until `end`. Returns whether it was woken.
    fn sleep(&self, end: Option<Instant>) -> bool {
        loop {
            if self.woken.swap(0, Ordering::Acquire) == 1 {
                return true;
            }
            let left = end.map(|e| e.saturating_duration_since(Instant::now()));
            if left == Some(Duration::ZERO) {
                return self.woken.swap(0, Ordering::Acquire) == 1;
            }
            if !word::wait(&self.woken, 0, left) {
                match left {
                    None => std::thread::park(),
                    Some(left) => std::thread::park_timeout(left),
                }
            }
        }
    }
}

/// Threads that wait for something to change.
#[derive(Debug, Default)]
pub struct Waiters {
    count: AtomicUsize,
    list: Mutex<Vec<Arc<Parker>>>,
}

impl Waiters {
    pub const fn new() -> Waiters {
        Waiters {
            count: AtomicUsize::new(0),
            list: Mutex::new(Vec::new()),
        }
    }

    /// Adds a thread. What it waits for has to be looked at once more after this.
    pub fn add(&self, p: &Arc<Parker>) {
        let mut list = lock(&self.list);
        list.push(Arc::clone(p));
        // With the lock, or the count could be 0 while another thread is on the list.
        self.count.fetch_add(1, Ordering::SeqCst);
    }

    /// Returns whether the thread was still there.
    pub fn remove(&self, p: &Arc<Parker>) -> bool {
        let mut list = lock(&self.list);
        let Some(i) = list.iter().position(|q| Arc::ptr_eq(p, q)) else {
            return false;
        };
        list.remove(i);
        self.count.fetch_sub(1, Ordering::SeqCst);
        true
    }

    fn has(&self, p: &Arc<Parker>) -> bool {
        lock(&self.list).iter().any(|q| Arc::ptr_eq(p, q))
    }

    /// Wakes the thread that waits the longest. Call after the change.
    pub fn wake_one(&self) {
        std::sync::atomic::fence(Ordering::SeqCst);
        if self.count.load(Ordering::SeqCst) == 0 {
            return;
        }
        let mut list = lock(&self.list);
        if !list.is_empty() {
            let p = list.remove(0);
            self.count.fetch_sub(1, Ordering::SeqCst);
            // Under the lock, so that no wake arrives after `remove`.
            p.wake();
        }
    }

    /// Wakes every thread. Call after the change.
    pub fn wake_all(&self) {
        std::sync::atomic::fence(Ordering::SeqCst);
        if self.count.load(Ordering::SeqCst) == 0 {
            return;
        }
        let mut list = lock(&self.list);
        self.count.fetch_sub(list.len(), Ordering::SeqCst);
        for p in list.drain(..) {
            p.wake();
        }
    }
}

/// Counts the jobs of one scope.
#[derive(Default)]
pub struct Live {
    /// Jobs that have not ended.
    count: AtomicUsize,
    /// Those of them that have not begun.
    queued: AtomicUsize,
    waiters: Waiters,
    /// Whether somebody waits for less than all of them to end.
    places: AtomicBool,
    /// What the first job that panicked left.
    panic: Mutex<Option<Box<dyn Any + Send>>>,
}

impl Live {
    pub fn count(&self) -> usize {
        self.count.load(Ordering::SeqCst)
    }

    pub fn take_panic(&self) -> Option<Box<dyn Any + Send>> {
        lock(&self.panic).take()
    }

    /// Keeps the first panic for the owner of the scope.
    pub fn fail(&self, panic: Box<dyn Any + Send>) {
        lock(&self.panic).get_or_insert(panic);
    }

    fn end_one(&self) {
        let last = self.count.fetch_sub(1, Ordering::SeqCst) == 1;
        if last || self.places.load(Ordering::SeqCst) {
            self.waiters.wake_all();
        }
    }
}

struct Job {
    live: Arc<Live>,
    /// Names the job among those of its scope.
    id: usize,
    run: Box<dyn FnOnce() + Send>,
}

impl Job {
    /// Runs the job on this thread. A panic goes to the scope.
    fn run(self) {
        let Job { live, run, .. } = self;
        DEPTH.set(DEPTH.get() + 1);
        let result = catch_unwind(AssertUnwindSafe(run));
        DEPTH.set(DEPTH.get() - 1);
        if let Err(panic) = result {
            live.fail(panic);
        }
        live.end_one();
    }
}

#[derive(Default)]
struct State {
    /// Oldest first.
    queue: VecDeque<Job>,
    /// Carriers that sleep, the one that went last at the end.
    idle: Vec<Arc<Parker>>,
    /// Carriers that live.
    carriers: usize,
    /// Carriers that were started or woken and have not looked at the queue yet.
    coming: usize,
    /// Carriers that hold a token and look for work.
    looking: usize,
    /// No carrier is started before this, and how long the next such pause is.
    refused: Option<(Instant, Duration)>,
}

pub struct Pool {
    state: Mutex<State>,
    /// Jobs in the queue, for a look without the lock.
    queued: AtomicUsize,
    /// Tokens that threads hold, changed with the lock. More than the target for a while, when a
    /// blocked thread is back.
    held: AtomicUsize,
    /// How many tokens there are.
    target: usize,
    /// How many carriers may live.
    cap: usize,
}

static POOL: OnceLock<Pool> = OnceLock::new();

/// The pool. The first call reads the limits of the host, and starts no thread.
fn pool() -> &'static Pool {
    POOL.get_or_init(|| {
        crate::heme_alloc::threads_start();
        let cpus = cpus();
        let slots = slots(cpus);
        let limit = std::env::var("BLOOD_THREADS").ok();
        let limit = limit.and_then(|v| v.parse::<u64>().ok().filter(|n| *n > 0 && *n <= MAX_SLOTS));
        let want = limit.unwrap_or_else(|| quota().map_or(cpus, |q| q.min(cpus)));
        Pool {
            state: Mutex::default(),
            queued: AtomicUsize::new(0),
            held: AtomicUsize::new(0),
            target: want.min(slots) as usize,
            // One slot is that of the thread that forks.
            cap: slots as usize - 1,
        }
    })
}

/// `cpu_count`: the CPUs that this process may run on.
fn cpus() -> u64 {
    #[cfg(target_os = "linux")]
    {
        // SAFETY: the set is valid memory of the size that is passed.
        let n = unsafe {
            let mut set: libc::cpu_set_t = std::mem::zeroed();
            let size = std::mem::size_of_val(&set);
            if libc::sched_getaffinity(0, size, &mut set) == 0 {
                libc::CPU_COUNT(&set)
            } else {
                0
            }
        };
        if n > 0 {
            return n as u64;
        }
    }
    // SAFETY: takes no pointers.
    let n = unsafe { libc::sysconf(libc::_SC_NPROCESSORS_ONLN) };
    n.max(1) as u64
}

/// The `cgroup` directories of this process, from its own to the root. Only version 2.
#[cfg(target_os = "linux")]
fn cgroup_files(name: &str) -> Vec<String> {
    let Ok(text) = std::fs::read_to_string("/proc/self/cgroup") else {
        return Vec::new();
    };
    let Some(path) = text.lines().find_map(|l| l.strip_prefix("0::/")) else {
        return Vec::new();
    };
    let mut dir = std::path::PathBuf::from("/sys/fs/cgroup").join(path);
    let mut found = Vec::new();
    while dir.starts_with("/sys/fs/cgroup") {
        found.extend(std::fs::read_to_string(dir.join(name)));
        dir.pop();
    }
    found
}

/// The tightest CPU quota in whole CPUs, rounded up.
fn quota() -> Option<u64> {
    #[cfg(target_os = "linux")]
    return cgroup_files("cpu.max")
        .iter()
        .filter_map(|l| {
            let mut words = l.split_whitespace().map(str::parse::<u64>);
            let (max, period) = (words.next()?.ok()?, words.next()?.ok()?);
            (period > 0).then(|| max.div_ceil(period).max(1))
        })
        .min();
    #[cfg(not(target_os = "linux"))]
    None
}

/// `total_os_threads_max` and `pool_cap_for_budget`: how many threads the pool may have, the one
/// that forks included.
fn slots(cpus: u64) -> u64 {
    #[cfg(miri)]
    let processes = None;
    #[cfg(not(miri))]
    // SAFETY: `limit` is valid for the write.
    let processes = unsafe {
        let mut limit: libc::rlimit = std::mem::zeroed();
        let known = libc::getrlimit(libc::RLIMIT_NPROC, &mut limit) == 0;
        (known && limit.rlim_cur != libc::RLIM_INFINITY).then_some(limit.rlim_cur as u64)
    };
    #[cfg(target_os = "linux")]
    let pids = (cgroup_files("pids.max").iter())
        .filter_map(|l| pids_max(l))
        .min();
    #[cfg(not(target_os = "linux"))]
    let pids = None;
    budget_slots(cpus, processes, pids)
}

/// `pids_max_parse`: digits, then blanks and nothing else. `max` and `0` are no limit.
#[cfg(any(target_os = "linux", test))]
fn pids_max(text: &str) -> Option<u64> {
    let digits = text.trim_end_matches([' ', '\t', '\n', '\r']);
    let all = digits.bytes().all(|b| b.is_ascii_digit());
    all.then(|| digits.parse().ok())?.filter(|n| *n != 0)
}

/// The arithmetic of [`slots`]: a quarter of a finite limit at most, and two threads left over.
fn budget_slots(cpus: u64, processes: Option<u64>, pids: Option<u64>) -> u64 {
    let limits = [processes, pids];
    let limits = limits.into_iter().flatten().map(|n| n / 4);
    let budget = limits
        .fold((cpus.min(MAX_SLOTS) * 16).max(256), u64::min)
        .max(1);
    let slots = if budget <= 5 { budget } else { budget - 2 };
    slots.min(MAX_SLOTS)
}

/// What a fork or a wake-up has to do once the lock is gone.
enum Next {
    Nothing,
    Wake(Arc<Parker>),
    Start,
}

impl Pool {
    fn lock(&self) -> MutexGuard<'_, State> {
        lock(&self.state)
    }

    fn held(&self) -> usize {
        self.held.load(Ordering::Relaxed)
    }

    fn take_token(&self, _: &mut State) {
        self.held.fetch_add(1, Ordering::Relaxed);
    }

    fn give_token(&self, _: &mut State) {
        self.held.fetch_sub(1, Ordering::Relaxed);
    }

    /// Finds a carrier for a queued job that nobody is about to take, while a token is free.
    fn staff(&self, s: &mut State) -> Next {
        if s.queue.len() <= s.coming + s.looking || self.held() + s.coming >= self.target {
            return Next::Nothing;
        }
        if let Some(p) = s.idle.pop() {
            s.coming += 1;
            return Next::Wake(p);
        }
        let refused = s.refused.is_some_and(|(until, _)| Instant::now() < until);
        if s.carriers >= self.cap || refused {
            return Next::Nothing;
        }
        s.carriers += 1;
        s.coming += 1;
        Next::Start
    }

    fn act(&'static self, next: Next) {
        match next {
            Next::Nothing => {}
            Next::Wake(p) => p.wake(),
            Next::Start => {
                let thread = std::thread::Builder::new().stack_size(STACK);
                let started = thread.spawn(|| self.carry()).is_ok();
                let mut s = self.lock();
                if started {
                    s.refused = None;
                } else {
                    s.carriers -= 1;
                    s.coming -= 1;
                    let pause = s.refused.map_or(BACKOFF.0, |(_, p)| (p * 2).min(BACKOFF.1));
                    s.refused = Some((Instant::now() + pause, pause));
                }
            }
        }
    }

    /// Takes the newest job of `live`, or the one that `id` names.
    fn take_own(&self, live: &Arc<Live>, id: Option<usize>) -> Option<Job> {
        if live.queued.load(Ordering::SeqCst) == 0 {
            return None;
        }
        let mut s = self.lock();
        let own = |j: &Job| Arc::ptr_eq(&j.live, live) && id.is_none_or(|id| j.id == id);
        let i = s.queue.iter().rposition(own)?;
        let job = s.queue.remove(i);
        self.took(&job);
        job
    }

    fn took(&self, job: &Option<Job>) {
        if let Some(job) = job {
            self.queued.fetch_sub(1, Ordering::Relaxed);
            job.live.queued.fetch_sub(1, Ordering::SeqCst);
        }
    }

    /// Takes a token, one too many if there is none.
    fn retake(&self) {
        if !HOLDS.replace(true) {
            self.take_token(&mut self.lock());
        }
    }

    /// Gives the token back, and finds somebody who can use it. Returns whether there was one.
    fn release(&'static self) -> bool {
        if !HOLDS.replace(false) {
            return false;
        }
        let mut s = self.lock();
        self.give_token(&mut s);
        let next = self.staff(&mut s);
        drop(s);
        self.act(next);
        true
    }

    /// The life of a carrier.
    fn carry(&'static self) {
        #[cfg(all(target_os = "macos", not(miri)))]
        // SAFETY: only changes the scheduling class of this thread. A failure leaves the default.
        unsafe {
            libc::pthread_set_qos_class_self_np(libc::qos_class_t::QOS_CLASS_USER_INITIATED, 0);
        }
        CARRIER.set(true);
        let me = Parker::current();
        let mut s = self.lock();
        s.coming -= 1;
        loop {
            // Without a token, or with one too many, only sleep is left.
            let holds = HOLDS.get();
            if holds && self.held() > self.target {
                HOLDS.set(false);
                self.give_token(&mut s);
            } else if !holds && self.held() < self.target {
                HOLDS.set(true);
                self.take_token(&mut s);
            }
            if HOLDS.get() {
                if let Some(job) = self.next(&mut s) {
                    // The jobs behind this one may need more carriers.
                    let next = self.staff(&mut s);
                    drop(s);
                    self.act(next);
                    job.run();
                    s = self.lock();
                    continue;
                }
                // At most half as many as there are tokens look at the same time.
                if s.looking * 2 < self.target {
                    s.looking += 1;
                    drop(s);
                    for looks in 0..IDLE_SCANS {
                        if self.queued.load(Ordering::Relaxed) != 0 {
                            break;
                        }
                        pause(looks);
                    }
                    s = self.lock();
                    s.looking -= 1;
                    if !s.queue.is_empty() {
                        continue;
                    }
                }
                HOLDS.set(false);
                self.give_token(&mut s);
            }
            // The thread that forks counts as one of those that stay.
            let extra = s.carriers + 1 > self.target.max(2);
            me.reset();
            s.idle.push(Arc::clone(&me));
            drop(s);
            let woken = me.sleep(extra.then(|| Instant::now() + CARRIER_IDLE));
            s = self.lock();
            if woken {
                s.coming -= 1;
                continue;
            }
            let Some(i) = s.idle.iter().position(|p| Arc::ptr_eq(p, &me)) else {
                // Somebody chose this carrier at the last moment, and its wake is on the way.
                drop(s);
                me.sleep(None);
                s = self.lock();
                s.coming -= 1;
                continue;
            };
            s.idle.remove(i);
            if s.queue.is_empty() && s.carriers + 1 > self.target.max(2) {
                s.carriers -= 1;
                return;
            }
        }
    }

    fn next(&self, s: &mut State) -> Option<Job> {
        let job = s.queue.pop_front();
        self.took(&job);
        job
    }

    /// Runs jobs of `live` and then sleeps until `over`. With `help` off it only sleeps.
    fn wait(
        &'static self,
        live: &Arc<Live>,
        waiters: &Waiters,
        id: Option<usize>,
        help: bool,
        over: impl Fn() -> bool,
    ) {
        let mut looks = 0;
        while !over() {
            if help && let Some(job) = self.take_own(live, id) {
                self.retake();
                job.run();
                looks = 0;
                continue;
            }
            if HOLDS.get() && looks < SPIN_SCANS {
                pause(looks);
                looks += 1;
                continue;
            }
            let me = Parker::current();
            me.reset();
            waiters.add(&me);
            // Once more, now that a change would wake this thread.
            let job = if help { self.take_own(live, id) } else { None };
            if job.is_some() || over() {
                waiters.remove(&me);
                if let Some(job) = job {
                    self.retake();
                    job.run();
                    looks = 0;
                }
                continue;
            }
            let gave = self.release();
            me.sleep(None);
            waiters.remove(&me);
            if gave {
                self.retake();
            }
            looks = 0;
        }
        // Between a join and its next fork, a thread of the program runs as itself.
        if !CARRIER.get() && DEPTH.get() == 0 {
            self.release();
        }
    }
}

/// `Tasks.width`: how many tokens there are.
pub fn width() -> u64 {
    pool().target as u64
}

/// `Tasks.carrier_limit`: how many threads can hold a job at once, the calling one included.
pub fn carrier_limit() -> u64 {
    pool().cap as u64 + 1
}

/// Queues a job of `live`, and returns its name there. Without a carrier and without a chance to
/// start one, it runs here and now.
///
/// # Safety
/// The caller waits for the job, with [`join`] or [`join_one`], before anything that `run` borrows
/// goes away, also when a panic unwinds.
pub unsafe fn fork<'a>(live: &Arc<Live>, run: Box<dyn FnOnce() + Send + 'a>) -> usize {
    static IDS: AtomicUsize = AtomicUsize::new(0);
    // SAFETY: only the lifetime changes, and the caller keeps what is borrowed.
    let run = unsafe {
        std::mem::transmute::<Box<dyn FnOnce() + Send + 'a>, Box<dyn FnOnce() + Send + 'static>>(
            run,
        )
    };
    let pool = pool();
    let id = IDS.fetch_add(1, Ordering::Relaxed);
    let live = Arc::clone(live);
    live.count.fetch_add(1, Ordering::SeqCst);
    live.queued.fetch_add(1, Ordering::SeqCst);
    let own = Arc::clone(&live);
    let mut s = pool.lock();
    if !HOLDS.replace(true) {
        pool.take_token(&mut s);
    }
    s.queue.push_back(Job { live, id, run });
    pool.queued.fetch_add(1, Ordering::Relaxed);
    // With one token, the one that this thread holds, a carrier must still exist for later.
    let next =
        if s.carriers == 0 && pool.cap > 0 && s.refused.is_none_or(|(t, _)| Instant::now() >= t) {
            s.carriers += 1;
            s.coming += 1;
            Next::Start
        } else {
            pool.staff(&mut s)
        };
    let sure = s.carriers > 0 && !matches!(next, Next::Start);
    drop(s);
    pool.act(next);
    if !sure
        && pool.lock().carriers == 0
        && let Some(job) = pool.take_own(&own, Some(id))
    {
        job.run();
    }
    id
}

/// Waits until no job of `live` is left, and runs those that have not begun.
pub fn join(live: &Arc<Live>) {
    if live.count() != 0 {
        pool().wait(live, &live.waiters, None, true, || live.count() == 0);
    } else if HOLDS.get() && !CARRIER.get() && DEPTH.get() == 0 {
        pool().release();
    }
}

/// Waits until the job `id` of `live` has ended, which `over` tells after it woke `waiters`. Runs
/// that job if it has not begun, and no other.
pub fn join_one(live: &Arc<Live>, id: usize, waiters: &Waiters, over: impl Fn() -> bool) {
    pool().wait(live, waiters, Some(id), true, over);
}

/// Waits until fewer than `cap` jobs of `live` are left. A single place means that every job has to
/// end, so this thread runs it itself. Otherwise it only sleeps: the place of a job that ended would
/// stay empty while it runs another.
pub fn wait_place(live: &Arc<Live>, cap: usize) {
    let pool = pool();
    let help = cap == 1 || pool.cap == 0;
    if live.count() >= cap {
        live.places.store(true, Ordering::SeqCst);
        pool.wait(live, &live.waiters, None, help, || live.count() < cap);
        live.places.store(false, Ordering::SeqCst);
    }
}

/// `enter_blocking` and `exit_blocking`: gives the token away while `f` blocks.
pub fn blocking<R>(f: impl FnOnce() -> R) -> R {
    let gave = HOLDS.get() && pool().release();
    let r = f();
    if gave {
        pool().retake();
    }
    r
}

/// Sleeps on `waiters`, unless `ready` once the thread is registered, and at most until `end`. May
/// return for no reason.
pub fn block_on(waiters: &Waiters, end: Option<Instant>, ready: impl Fn() -> bool) {
    let me = Parker::current();
    me.reset();
    waiters.add(&me);
    // `ready` may sleep itself, on a lock, and use up a wake that was meant for this wait. That
    // wake took the thread off the list.
    if !ready() && waiters.has(&me) {
        blocking(|| me.sleep(end));
    }
    waiters.remove(&me);
}

/// `pool_yield_now`: lets a queued job run when no token is free.
pub fn yield_now() {
    let Some(pool) = POOL.get() else { return };
    if !HOLDS.get() || pool.queued.load(Ordering::Relaxed) == 0 {
        return;
    }
    if pool.held() >= pool.target {
        pool.release();
        std::thread::yield_now();
        pool.retake();
    }
}

/// `chan_can_spin`: whether a thread may look at a channel for a while instead of sleeping.
pub fn may_spin() -> bool {
    static CPUS: AtomicU32 = AtomicU32::new(0);
    if let Some(pool) = POOL.get() {
        return pool.target > 1 && pool.held() <= pool.target;
    }
    if CPUS.load(Ordering::Relaxed) == 0 {
        CPUS.store(cpus() as u32, Ordering::Relaxed);
    }
    CPUS.load(Ordering::Relaxed) > 1
}

/// Whether this thread has a token.
pub fn holds() -> bool {
    HOLDS.get()
}

/// Gives the token away before the thread blocks. Answers whether there was one, for [`exit_blocking`].
pub fn enter_blocking() -> bool {
    HOLDS.get() && pool().release()
}
/// Takes a token again after [`enter_blocking`].
pub fn exit_blocking(gave: bool) {
    if gave {
        pool().retake();
    }
}

/// `std.rt.pool_block_hint`: Blood calls it before each part of a long wait, so that a thread that
/// still has its place in the pool gives it away. Every wait of std comes after `enter_blocking`,
/// which has done that, and there are no deferred workers to start.
pub(crate) fn block_hint() {
    debug_assert!(!holds(), "a wait without `enter_blocking`");
}

/// Whether a wait can be woken by the end of its scope. It cannot here, so a wait inside a scope
/// looks at the scope every 20 ms, which is what Blood does where this answers no.
pub(crate) fn cancel_poll_trackable() -> bool {
    false
}
pub(crate) struct CancelNode;
pub(crate) fn cancel_poll_node(_cell: u64) -> CancelNode {
    CancelNode
}
pub(crate) fn cancel_poll_arm(_node: &CancelNode) -> bool {
    false
}
pub(crate) fn cancel_wait_unregister(_node: &CancelNode) {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_pool_takes_a_quarter_of_a_finite_limit() {
        assert_eq!(budget_slots(10, None, None), 254);
        assert_eq!(budget_slots(64, None, None), 1_022);
        assert_eq!(budget_slots(1_000, None, None), 4_096);
        assert_eq!(budget_slots(10, Some(400), None), 98);
        assert_eq!(budget_slots(10, Some(400), Some(40)), 8);
        assert_eq!(budget_slots(10, Some(20), None), 5);
        assert_eq!(budget_slots(10, None, Some(1)), 1);
    }

    #[test]
    fn pids_max_parse_rejects_trailing_junk_overflow_signs_and_embedded_nul() {
        for (text, want) in [
            ("1024", Some(1024)),
            ("1024  \t\r\n", Some(1024)),
            ("18446744073709551615\n", Some(u64::MAX)),
        ] {
            assert_eq!(pids_max(text), want, "{text:?}");
        }
        for text in [
            "18446744073709551616\n",
            "max\n",
            "max1",
            "",
            "   \n",
            "0\n",
            "-1\n",
            "+12\n",
            " 12\n",
            "123abc\n",
            "123 456\n",
            "123\njunk",
            "123\0\n",
            "123\x0b",
            "123\x0c",
        ] {
            assert_eq!(pids_max(text), None, "{text:?}");
        }
    }

    /// Runs the test `name` again in a process with `tokens` tokens, where nothing else uses the
    /// pool. Returns whether this is that process.
    fn alone(name: &str, tokens: &str) -> bool {
        if std::env::var("POOL_ALONE").is_ok_and(|n| n == name) {
            return true;
        }
        let exe = std::env::current_exe().unwrap();
        let mut again = std::process::Command::new(exe);
        again.args([
            "--exact",
            &format!("{}::{name}", module_path!().split_once("::").unwrap().1),
        ]);
        let out = again
            .env("POOL_ALONE", name)
            .env("BLOOD_THREADS", tokens)
            .output()
            .unwrap();
        let text = String::from_utf8_lossy(&out.stdout);
        assert!(out.status.success() && text.contains("1 passed"), "{text}");
        false
    }

    fn start(live: &Arc<Live>, run: impl FnOnce() + Send + 'static) {
        // SAFETY: `run` borrows nothing.
        unsafe { fork(live, Box::new(run)) };
    }

    #[test]
    #[cfg_attr(miri, ignore = "starts a process")]
    fn a_join_runs_the_newest_job_first() {
        if !alone("a_join_runs_the_newest_job_first", "1") {
            return;
        }
        let (live, order) = (Arc::<Live>::default(), Arc::new(Mutex::new(Vec::new())));
        for i in 0..5 {
            let order = Arc::clone(&order);
            start(&live, move || lock(&order).push((i, CARRIER.get())));
        }
        // This thread has the only token.
        std::thread::sleep(Duration::from_millis(20));
        join(&live);
        assert_eq!(*lock(&order), [4, 3, 2, 1, 0].map(|i| (i, false)));
    }

    #[test]
    #[cfg_attr(miri, ignore = "starts a process")]
    fn no_more_jobs_run_than_there_are_tokens_and_spare_carriers_leave() {
        if !alone(
            "no_more_jobs_run_than_there_are_tokens_and_spare_carriers_leave",
            "3",
        ) {
            return;
        }
        let (live, now, most) = (
            Arc::<Live>::default(),
            Arc::new(AtomicUsize::new(0)),
            Arc::new(AtomicUsize::new(0)),
        );
        assert!(POOL.get().is_none(), "nothing starts before the first fork");
        for _ in 0..40 {
            let (now, most) = (Arc::clone(&now), Arc::clone(&most));
            start(&live, move || {
                most.fetch_max(now.fetch_add(1, Ordering::SeqCst) + 1, Ordering::SeqCst);
                let end = Instant::now() + Duration::from_millis(2);
                while Instant::now() < end {}
                now.fetch_sub(1, Ordering::SeqCst);
            });
        }
        join(&live);
        assert_eq!(most.load(Ordering::SeqCst), 3);
        assert_eq!(pool().lock().carriers, 2);
        // Jobs that block need a carrier each, whatever the number of tokens.
        let all = Arc::new(std::sync::Barrier::new(12));
        for _ in 0..12 {
            let all = Arc::clone(&all);
            start(&live, move || _ = blocking(|| all.wait()));
        }
        join(&live);
        assert!(pool().lock().carriers >= 11);
        std::thread::sleep(CARRIER_IDLE * 3);
        let s = pool().lock();
        assert_eq!(
            (s.carriers, s.idle.len(), s.coming, s.looking, pool().held()),
            (2, 2, 0, 0, 0)
        );
    }
}
