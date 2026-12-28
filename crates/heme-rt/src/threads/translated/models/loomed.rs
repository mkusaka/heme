//! `cfg(loom)` only: the same code on loom's model of memory. The translated code is not changed for it. An [`Atomic`] here is only a
//! place; what it holds is one of loom's atomics, found by the address. `alloc` and `free` tell loom that the memory comes and goes,
//! so it also finds a touch of a round that is freed, and a touch that is not ordered before the free.
use super::Futex;
use loom::sync::atomic::{AtomicU32, AtomicU64};
use std::cell::UnsafeCell;
use std::collections::{BTreeMap, HashMap};
use std::sync::Arc;
use std::sync::atomic::Ordering;

#[derive(Clone)]
enum Held {
    Narrow(Arc<AtomicU32>),
    Wide(Arc<AtomicU64>),
}
type Block = Arc<loom::cell::UnsafeCell<bool>>;
type Sleepers = Arc<(loom::sync::Mutex<()>, loom::sync::Condvar)>;
#[derive(Default)]
struct Memory {
    words: HashMap<usize, Held>,
    /// Where a block begins: how long it is, and whether it is still there.
    blocks: BTreeMap<usize, (usize, Block)>,
    sleepers: HashMap<usize, Sleepers>,
    /// Memory of one thread alone: from where to where, and whose it is. It is plain memory, and another thread there is an error.
    own: BTreeMap<usize, (usize, u64)>,
    /// Who made each block, and the number of the block.
    made: HashMap<usize, (u64, usize)>,
    keep: Vec<Box<[u128]>>,
    /// Blocks that only the first thread knows yet, while a model with a pool is set up.
    setup: Option<Vec<usize>>,
    /// These blocks when they are done: every word in them has to be made before threads start.
    shared: std::collections::HashSet<usize>,
    threads: u64,
    /// Time goes on only when a wait with a limit runs out.
    clock: u64,
}
loom::lazy_static! {
    static ref MEMORY: std::sync::Mutex<Memory> = std::sync::Mutex::default();
}
fn memory<R>(f: impl FnOnce(&mut Memory) -> R) -> R {
    f(&mut MEMORY.lock().unwrap())
}
/// Every touch of the memory is a read of its block for loom: it has to come before the free, and after the allocation.
pub(crate) fn touch(at: usize) {
    // A word outside of every block is part of a value that the borrow checker watches.
    let Some(block) = memory(|m| {
        m.blocks
            .range(..=at)
            .next_back()
            .filter(|(start, (len, _))| at < *start + len)
            .map(|(_, (_, block))| block.clone())
    }) else {
        return;
    };
    // SAFETY: loom hands out a pointer to its own `bool`, and checks that nobody writes it now.
    block.with(|there| assert!(unsafe { *there }, "touched after the free"));
}
pub fn alloc(bytes: u64, align: u64) -> u64 {
    // The memory is not given back before the run ends, so that an address does not mean two things in one run.
    let mut block = vec![0u128; (bytes + align) as usize / 16 + 1].into_boxed_slice();
    let base = block.as_mut_ptr().expose_provenance() as u64;
    let cell = (base + align - 1) & align.wrapping_neg();
    let me = thread_id();
    memory(|m| {
        m.keep.push(block);
        if let Some(s) = &mut m.setup {
            s.push(cell as usize);
            m.own.insert(cell as usize, (bytes as usize, me));
        }
        m.made.insert(cell as usize, (me, m.made.len()));
        m.blocks.insert(
            cell as usize,
            (bytes as usize, Arc::new(loom::cell::UnsafeCell::new(true))),
        )
    });
    cell
}
/// Words that a thread met before anybody had made them known: the number of the block, the place in it, and the size. loom wants an
/// atomic to be made before threads share it, so [`settle`] makes these at the start, and the model begins again.
loom::thread_local!(static SETTLING: std::cell::Cell<bool> = std::cell::Cell::new(false));
fn settling() -> bool {
    SETTLING.with(std::cell::Cell::get)
}
static MET: std::sync::Mutex<std::collections::BTreeSet<(usize, usize, u8)>> =
    std::sync::Mutex::new(std::collections::BTreeSet::new());
const AGAIN: &str = "a new word";
/// From here to [`settle`] what is allocated is plain memory of this thread.
pub fn setup() {
    let _ = root(0);
    memory(|m| m.setup = Some(Vec::new()));
}
/// Call when everything is built and before the first `spawn`.
pub fn settle() {
    memory(|m| {
        for at in m.setup.take().unwrap_or_default() {
            m.own.remove(&at);
            m.shared.insert(at);
        }
    });
    SETTLING.with(|s| s.set(true));
    let blocks: HashMap<usize, usize> =
        memory(|m| m.made.iter().map(|(at, (_, n))| (*n, *at)).collect());
    for (block, offset, size) in MET.lock().unwrap_or_else(|e| e.into_inner()).clone() {
        let Some(at) = blocks
            .get(&block)
            .map(|b| std::ptr::with_exposed_provenance::<()>(b + offset))
        else {
            continue;
        };
        // SAFETY: the block is there, and a word of this size was met at this place.
        unsafe {
            if size == 4 {
                (*at.cast::<Atomic<u32>>()).held();
            } else {
                (*at.cast::<Atomic<u64>>()).held();
            }
        }
    }
    SETTLING.with(|s| s.set(false));
}
/// Runs a model until no thread meets a word that `settle` does not know yet.
pub fn model(f: impl Fn() + Sync + Send + Clone + 'static) {
    MET.lock().unwrap_or_else(|e| e.into_inner()).clear();
    let count = || MET.lock().unwrap_or_else(|e| e.into_inner()).len();
    for _ in 0..400 {
        let before = count();
        let runs = Arc::new(std::sync::atomic::AtomicU64::new(0));
        let n = runs.clone();
        let f = f.clone();
        let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(move || {
            let mut b = loom::model::Builder::new();
            b.max_branches = 50_000;
            b.check(move || {
                // A run that met a new word ends the search: with the word made, the paths are others.
                assert!(
                    MET.lock().unwrap_or_else(|e| e.into_inner()).len() == before,
                    "{AGAIN}"
                );
                n.fetch_add(1, Ordering::Relaxed);
                f();
            });
        }));
        if count() == before {
            eprintln!("Completed in {} iterations", runs.load(Ordering::Relaxed));
            return r.unwrap_or_else(|e| std::panic::resume_unwind(e));
        }
    }
    panic!("the words never settle");
}
/// These words belong to this thread until [`disown`].
pub fn own(at: usize, bytes: usize) {
    let me = thread_id();
    memory(|m| m.own.insert(at, (bytes, me)));
}
pub fn disown(at: usize) {
    if !std::thread::panicking() {
        memory(|m| m.own.remove(&at));
    }
}
/// Whether a word of a shared block was not made by [`settle`]. It is remembered, and stays plain memory for the rest of this run, which
/// does not count: the model starts again.
fn is_new(at: usize, size: u8) -> bool {
    let met =
        memory(|m| {
            if settling() || m.words.contains_key(&at) {
                return None;
            }
            let (start, _) = m
                .blocks
                .range(..=at)
                .next_back()
                .filter(|(start, (len, _))| at < *start + len)?;
            let (maker, n) = m.made[start];
            (m.shared.contains(start) || (!m.shared.is_empty() && maker != thread_id()))
                .then_some((n, at - start, size))
        });
    if let Some(word) = met {
        MET.lock().unwrap_or_else(|e| e.into_inner()).insert(word);
    }
    met.is_some()
}
fn is_own(at: usize) -> bool {
    let Some(owner) = memory(|m| {
        m.own
            .range(..=at)
            .next_back()
            .filter(|(start, (len, _))| at < *start + len)
            .map(|(_, (_, owner))| *owner)
    }) else {
        return false;
    };
    assert!(owner == thread_id(), "a word of another thread");
    true
}
/// # Safety
/// As in `os::free`; here loom looks whether it is kept.
pub unsafe fn free(cell: u64, _align: u64) {
    let block = memory(|m| m.blocks[&(cell as usize)].1.clone());
    // SAFETY: loom's own `bool`, and loom checks that nobody else is at it.
    block.with_mut(|there| unsafe {
        assert!(*there, "freed twice");
        *there = false;
    });
}

pub trait Word: Copy + PartialEq + std::fmt::Debug {
    fn sum(self, v: Self) -> Self;
    fn less(self, v: Self) -> Self;
    fn both(self, v: Self) -> Self;
    fn new(v: Self) -> Held_;
    fn load(h: &Held_, o: Ordering) -> Self;
    fn store(h: &Held_, v: Self, o: Ordering);
    fn swap(h: &Held_, v: Self, o: Ordering) -> Self;
    fn exchange(h: &Held_, a: Self, b: Self, ok: Ordering, no: Ordering) -> Result<Self, Self>;
    fn add(h: &Held_, v: Self, o: Ordering) -> Self;
    fn sub(h: &Held_, v: Self, o: Ordering) -> Self;
    fn or(h: &Held_, v: Self, o: Ordering) -> Self;
}
pub struct Held_(Held);
macro_rules! word {
    ($t:ty, $kind:ident, $atomic:ident) => {
        impl Word for $t {
            fn sum(self, v: Self) -> Self { self.wrapping_add(v) }
            fn less(self, v: Self) -> Self { self.wrapping_sub(v) }
            fn both(self, v: Self) -> Self { self | v }
            fn new(v: Self) -> Held_ { Held_(Held::$kind(Arc::new($atomic::new(v)))) }
            fn load(h: &Held_, o: Ordering) -> Self { word!(@ h $kind).load(o) }
            fn store(h: &Held_, v: Self, o: Ordering) { word!(@ h $kind).store(v, o) }
            fn swap(h: &Held_, v: Self, o: Ordering) -> Self { word!(@ h $kind).swap(v, o) }
            fn exchange(h: &Held_, a: Self, b: Self, ok: Ordering, no: Ordering) -> Result<Self, Self> { word!(@ h $kind).compare_exchange(a, b, ok, no) }
            fn add(h: &Held_, v: Self, o: Ordering) -> Self { word!(@ h $kind).fetch_add(v, o) }
            fn sub(h: &Held_, v: Self, o: Ordering) -> Self { word!(@ h $kind).fetch_sub(v, o) }
            fn or(h: &Held_, v: Self, o: Ordering) -> Self { word!(@ h $kind).fetch_or(v, o) }
        }
    };
    (@ $h:ident $kind:ident) => { match &$h.0 { Held::$kind(a) => a, _ => panic!("one address with two sizes") } };
}
word!(u32, Narrow, AtomicU32);
word!(u64, Wide, AtomicU64);

loom::lazy_static! {
    static ref TOTAL: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
}
/// loom takes `SeqCst` on an operation for `AcqRel`: it has no order over all of them, and reports a lost wake where one operation of each
/// side, both `SeqCst`, exclude it. After this call such an operation has a fence on both sides. That is more than the language gives,
/// so only the models that need it ask for it.
pub fn one_order() {
    TOTAL.store(true, Ordering::Relaxed);
}
struct Total(bool);
fn total(o: Ordering) -> Total {
    let on = o == Ordering::SeqCst && TOTAL.load(Ordering::Relaxed);
    if on {
        fence(Ordering::SeqCst);
    }
    Total(on)
}
impl Drop for Total {
    fn drop(&mut self) {
        if self.0 && !std::thread::panicking() {
            fence(Ordering::SeqCst);
        }
    }
}

/// The place of an atomic. It takes the room of the real one.
#[repr(transparent)]
pub struct Atomic<T>(UnsafeCell<T>);
// SAFETY: nothing reads or writes the cell itself. It is only an address.
unsafe impl<T: Send> Sync for Atomic<T> {}
impl<T> Drop for Atomic<T> {
    fn drop(&mut self) {
        if !std::thread::panicking() {
            memory(|m| m.words.remove(&self.0.get().addr()));
        }
    }
}
impl<T: Word> std::fmt::Debug for Atomic<T> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        self.load(Ordering::Relaxed).fmt(f)
    }
}
impl<T: Word> Atomic<T> {
    pub fn place(&self) -> usize {
        self.0.get().expose_provenance()
    }
    fn held(&self) -> Held_ {
        touch(self.place());
        if let Some(h) = memory(|m| m.words.get(&self.place()).cloned()) {
            return Held_(h);
        }
        // The first look at the word of a value that was made with `new`, and has come to its place since.
        // SAFETY: nobody writes to the cell after `new`.
        let new = T::new(unsafe { *self.0.get() }).0;
        Held_(memory(|m| {
            m.words.entry(self.place()).or_insert(new).clone()
        }))
    }
    pub fn new(v: T) -> Atomic<T> {
        Atomic(UnsafeCell::new(v))
    }
    /// A step on a word of this thread alone. What it was, or `None` when others may know the word.
    fn alone(&self, f: impl FnOnce(T) -> T) -> Option<T> {
        // SAFETY: `is_own` looked that this is the only thread that may be here. In a run with a new word nothing counts, and the
        // threads of loom take turns on one thread of the system.
        (is_own(self.place()) || is_new(self.place(), size_of::<T>() as u8)).then(|| unsafe {
            let was = *self.0.get();
            *self.0.get() = f(was);
            was
        })
    }
    pub fn into_inner(self) -> T {
        self.load(Ordering::Relaxed)
    }
    pub fn load(&self, o: Ordering) -> T {
        self.alone(|v| v).unwrap_or_else(|| {
            let _order = total(o);
            T::load(&self.held(), o)
        })
    }
    pub fn store(&self, v: T, o: Ordering) {
        if self.alone(|_| v).is_some() {
            return;
        }
        touch(self.place());
        if memory(|m| m.words.contains_key(&self.place())) {
            let _order = total(o);
            return T::store(&self.held(), v, o);
        }
        // The first write: only the thread that made the memory knows it yet.
        let new = T::new(v).0;
        memory(|m| m.words.insert(self.place(), new));
    }
    pub fn swap(&self, v: T, o: Ordering) -> T {
        self.alone(|_| v).unwrap_or_else(|| {
            let _order = total(o);
            T::swap(&self.held(), v, o)
        })
    }
    pub fn compare_exchange(&self, a: T, b: T, ok: Ordering, no: Ordering) -> (T, bool) {
        if let Some(was) = self.alone(|x| if x == a { b } else { x }) {
            return (was, was == a);
        }
        let _order = total(ok);
        match T::exchange(&self.held(), a, b, ok, no) {
            Ok(v) => (v, true),
            Err(v) => (v, false),
        }
    }
    pub fn fetch_add(&self, v: T, o: Ordering) -> T {
        self.alone(|x| x.sum(v)).unwrap_or_else(|| {
            let _order = total(o);
            T::add(&self.held(), v, o)
        })
    }
    pub fn fetch_sub(&self, v: T, o: Ordering) -> T {
        self.alone(|x| x.less(v)).unwrap_or_else(|| {
            let _order = total(o);
            T::sub(&self.held(), v, o)
        })
    }
    pub fn fetch_or(&self, v: T, o: Ordering) -> T {
        self.alone(|x| x.both(v)).unwrap_or_else(|| {
            let _order = total(o);
            T::or(&self.held(), v, o)
        })
    }
}

/// The futex of the kernel: whether the word is still `expected` and going to sleep are one step for those who wake.
fn sleepers(at: usize) -> Sleepers {
    if let Some(s) = memory(|m| m.sleepers.get(&at).cloned()) {
        return s;
    }
    let new = Arc::new((loom::sync::Mutex::new(()), loom::sync::Condvar::new()));
    memory(|m| m.sleepers.entry(at).or_insert(new).clone())
}
/// `park_point` without the pool. The time of a wait runs out in a thread of its own, so loom also tries every moment for that.
pub fn park_point(word: &impl Futex, expected: u32, timeout_ns: Option<u64>, _min_last_now: u64) {
    // A barrier and a semaphore look again every 50 ms in case a counter went round. That would hide a wake that is lost, so here
    // those waits have no end.
    // The short wait of an owner whose last waker is about to let go.
    if timeout_ns == Some(50_000) {
        return loom::thread::yield_now();
    }
    let Some(ns) = timeout_ns.filter(|ns| *ns != 50_000_000) else {
        return park(word, expected);
    };
    let s = sleepers(word.place());
    let over = Arc::new(loom::cell::Cell::new(false));
    let timer = loom::thread::spawn({
        let (s, over) = (s.clone(), Shareable(over.clone()));
        move || {
            let over = over;
            let _guard = s.0.lock().unwrap();
            over.0.set(true);
            s.1.notify_all();
        }
    });
    let mut guard = s.0.lock().unwrap();
    let mut slept = false;
    if word.load(Ordering::SeqCst) == expected {
        while !over.get() && !slept {
            guard = s.1.wait(guard).unwrap();
            slept = word.load(Ordering::SeqCst) != expected;
        }
        if !slept {
            memory(|m| m.clock += ns);
        }
    }
    drop(guard);
    timer.join().unwrap();
}
/// The lock beside it orders every use of what is in here.
struct Shareable<T>(T);
// SAFETY: as said, and loom looks at the cell inside.
unsafe impl<T> Send for Shareable<T> {}
pub fn park(word: &impl Futex, expected: u32) {
    let s = sleepers(word.place());
    let guard = s.0.lock().unwrap();
    if word.load(Ordering::SeqCst) == expected {
        drop(s.1.wait(guard).unwrap());
    }
}
pub fn wake_one(word: &Atomic<u32>) {
    let s = sleepers(word.place());
    let _guard = s.0.lock().unwrap();
    s.1.notify_one();
}
pub fn wake_all(word: &Atomic<u32>) {
    wake_all_at(word.place() as u64);
}
pub fn wake_all_at(address: u64) {
    let s = sleepers(address as usize);
    let _guard = s.0.lock().unwrap();
    s.1.notify_all();
}
pub fn fence(o: Ordering) {
    loom::sync::atomic::fence(o);
}
pub fn monotonic_ns() -> u64 {
    1_000 + memory(|m| m.clock)
}
loom::thread_local! {
    static ID: std::cell::Cell<u64> = std::cell::Cell::new(memory(|m| { m.threads += 1; m.threads }));
    static TLS: u64 = { let at = alloc(512, 64); own(at as usize, 512); at };
    static STATE: [std::cell::Cell<u64>; 32] = std::array::from_fn(|_| std::cell::Cell::new(0));
}
pub fn thread_id() -> u64 {
    ID.with(std::cell::Cell::get)
}
pub fn tls_address() -> u64 {
    TLS.with(|t| *t)
}
fn tls_word(offset: u64) -> &'static Atomic<u64> {
    // SAFETY: the block of this thread, which stays to the end of the run.
    unsafe { &*std::ptr::with_exposed_provenance((tls_address() + offset) as usize) }
}
pub fn tls_get(offset: u64) -> u64 {
    tls_word(offset).load(Ordering::Relaxed)
}
pub fn tls_set(offset: u64, value: u64) {
    tls_word(offset).store(value, Ordering::Relaxed);
}
pub fn rt_state_get(cell: u8) -> u64 {
    STATE.with(|s| s[cell as usize].get())
}
pub fn rt_state_set(cell: u8, value: u64) {
    STATE.with(|s| s[cell as usize].set(value));
}
loom::lazy_static! {
    static ref ROOT: u64 = alloc(512, 64);
}
pub fn root(offset: u64) -> &'static Atomic<u64> {
    // SAFETY: a block that stays to the end of the run.
    unsafe { &*std::ptr::with_exposed_provenance((*ROOT + offset) as usize) }
}
