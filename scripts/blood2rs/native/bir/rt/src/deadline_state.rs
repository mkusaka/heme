//! Native allocation deadline words, co-located per counter to reuse a TLS lookup.

use core::cell::Cell;

struct Words {
    count: Cell<u64>,
    limit: Cell<u64>,
}

impl Words {
    const fn new() -> Self {
        Self {
            count: Cell::new(0),
            limit: Cell::new(u64::MAX),
        }
    }
}

std::thread_local! {
    static HEAP: Words = const { Words::new() };
    static COPIES: Words = const { Words::new() };
}

/// Select the native counter and deadline of a checked allocation-budget frame.
#[derive(Clone, Copy)]
pub enum Deadline {
    Heap,
    BufferCopies,
}

impl Deadline {
    #[inline]
    fn words(self) -> &'static std::thread::LocalKey<Words> {
        match self {
            Self::Heap => &HEAP,
            Self::BufferCopies => &COPIES,
        }
    }

    #[inline]
    pub(super) fn get_count(self) -> u64 {
        self.words().with(|words| words.count.get())
    }

    #[inline]
    pub(super) fn set_count(self, value: u64) {
        self.words().with(|words| words.count.set(value));
    }

    #[inline]
    pub(super) fn get_limit(self) -> u64 {
        self.words().with(|words| words.limit.get())
    }

    /// Narrow the inherited limit and return the exact deadline to restore.
    #[inline]
    pub fn enter(self, allowance: u64) -> u64 {
        self.words().with(|words| {
            let saved = words.limit.get();
            words
                .limit
                .set(saved.min(words.count.get().saturating_add(allowance)));
            saved
        })
    }

    /// Restore only the saved deadline. The consumption counter is monotonic.
    #[inline]
    pub fn restore(self, saved: u64) {
        self.words().with(|words| words.limit.set(saved));
    }
}
