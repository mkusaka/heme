//! What Blood's tests take from its standard library, and short names for events.
use crate::input::*;
use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::{Cell, RefCell};
use std::sync::{Mutex, MutexGuard};

thread_local!(static COUNT: Cell<usize> = const { Cell::new(0) });

struct Counting;

// SAFETY: every call goes to the system's allocator unchanged.
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 {
        let _ = COUNT.try_with(|c| c.set(c.get() + 1));
        // SAFETY: the caller keeps the contract of `alloc`.
        unsafe { System.alloc(l) }
    }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) {
        // SAFETY: `p` came from `alloc` above with the same layout.
        unsafe { System.dealloc(p, l) }
    }
}

#[global_allocator]
static ALLOCATOR: Counting = Counting;

static HOSTS: Mutex<()> = Mutex::new(());

thread_local! {
    static HELD: RefCell<(usize, Option<MutexGuard<'static, ()>>)> = const { RefCell::new((0, None)) };
}

/// Hosts share what signals need, so the tests that have one take turns. A thread may have
/// several.
pub struct Turn;

impl Turn {
    pub fn take() -> Turn {
        HELD.with_borrow_mut(|held| {
            if held.0 == 0 {
                held.1 = Some(HOSTS.lock().unwrap_or_else(|e| e.into_inner()));
            }
            held.0 += 1;
        });
        Turn
    }
}

impl Drop for Turn {
    fn drop(&mut self) {
        HELD.with_borrow_mut(|held| {
            held.0 -= 1;
            if held.0 == 0 {
                held.1 = None;
            }
        });
    }
}

/// Runs `f` and returns how often this thread allocated in it.
pub fn count_allocs<T>(f: impl FnOnce() -> T) -> (T, usize) {
    let before = COUNT.get();
    let r = f();
    (r, COUNT.get() - before)
}

/// Runs `f`, which must not allocate.
pub fn no_allocs<T>(f: impl FnOnce() -> T) -> T {
    let (r, n) = count_allocs(f);
    assert_eq!(n, 0, "allocations");
    r
}

/// Appending as Blood's `Bytes` does it.
pub trait Push {
    fn push_str(&mut self, s: &str);
}

impl Push for Vec<u8> {
    fn push_str(&mut self, s: &str) {
        self.extend_from_slice(s.as_bytes());
    }
}

/// Lets a test compare a decoder's answer with an event directly.
impl PartialEq<Event> for Option<Event> {
    fn eq(&self, other: &Event) -> bool {
        self.as_ref() == Some(other)
    }
}

pub const KEY_TAB: u32 = TAB as u32;
pub const KEY_ENTER: u32 = ENTER as u32;
pub const KEY_ESCAPE: u32 = ESCAPE as u32;
pub const KEY_BACKSPACE: u32 = BACKSPACE as u32;
pub const KEY_INSERT: u32 = INSERT as u32;
pub const KEY_DELETE: u32 = DELETE as u32;
pub const KEY_LEFT: u32 = LEFT as u32;
pub const KEY_RIGHT: u32 = RIGHT as u32;
pub const KEY_UP: u32 = UP as u32;
pub const KEY_DOWN: u32 = DOWN as u32;
pub const KEY_PAGE_UP: u32 = PAGE_UP as u32;
pub const KEY_PAGE_DOWN: u32 = PAGE_DOWN as u32;
pub const KEY_HOME: u32 = HOME as u32;
pub const KEY_END: u32 = END as u32;
pub const KEY_F1: u32 = F1 as u32;
pub const MOD_SHIFT: u8 = SHIFT;
pub const MOD_ALT: u8 = ALT;
pub const MOD_CTRL: u8 = CTRL;
pub const MOD_SUPER: u8 = 8;

/// A press of the key `code`.
pub fn k(code: impl Into<u32>, mods: u8) -> Event {
    let code = code.into();
    Event::Key {
        code,
        mods,
        kind: KeyKind::Press,
        key: code,
        us_key: None,
    }
}

pub fn unk(at: usize, len: usize) -> Event {
    Event::Unknown { at, len }
}

pub fn pasted(at: usize, len: usize) -> Event {
    Event::Paste { at, len }
}

pub fn is_unknown(e: Option<Event>) -> bool {
    matches!(e, Some(Event::Unknown { .. }))
}

/// Whether the event types `c`.
pub fn types(e: &Event, c: u32) -> bool {
    e.typed().is_some_and(|t| t.0 as u32 == c)
}

/// Numbers from a seed, for the tests that take random input.
pub struct Random(pub u64);

impl Random {
    pub fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ z >> 30).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ z >> 27).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ z >> 31
    }

    pub fn below(&mut self, n: usize) -> usize {
        (self.next() % n as u64) as usize
    }
}

pub fn mode(mode: u32, value: u8) -> Event {
    Event::Mode { mode, value }
}
