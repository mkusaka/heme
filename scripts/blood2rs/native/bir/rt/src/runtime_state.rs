//! Per-thread scalar and address-word cells shared by the checked runtime and budget operations.
use core::cell::Cell;
use core::sync::atomic::{AtomicU32, AtomicU64, Ordering};

#[path = "deadline_state.rs"]
mod deadline_state;
pub use deadline_state::Deadline;

macro_rules! cells {
    ($($cell:ident = $initial:expr),+ $(,)?) => {
        std::thread_local! {
            $(static $cell: Cell<u64> = const { Cell::new($initial) };)+
        }
    };
}

cells! {
    HEAP_BYTES = 0,
    ACTIVE_SCOPE = 0,
    ARENA_BASE = 0,
    ARENA_WATERMARK = 0,
    ARENA_DROPS = 0,
}

/// Native TLS runtime words. These accessors move only bits; lowering handles any
/// target-specific setup or teardown action that accompanies a state operation.
#[derive(Clone, Copy)]
pub enum TlsWord {
    HeapAllocs,
    HeapBytes,
    HeapDeadline,
    BufferCopies,
    CopyDeadline,
    ActiveScope,
    ArenaBase,
    ArenaWatermark,
    ArenaDrops,
}

impl TlsWord {
    #[inline]
    pub fn get(self) -> u64 {
        match self {
            Self::HeapAllocs => Deadline::Heap.get_count(),
            Self::HeapBytes => HEAP_BYTES.get(),
            Self::HeapDeadline => Deadline::Heap.get_limit(),
            Self::BufferCopies => Deadline::BufferCopies.get_count(),
            Self::CopyDeadline => Deadline::BufferCopies.get_limit(),
            Self::ActiveScope => ACTIVE_SCOPE.get(),
            Self::ArenaBase => ARENA_BASE.get(),
            Self::ArenaWatermark => ARENA_WATERMARK.get(),
            Self::ArenaDrops => ARENA_DROPS.get(),
        }
    }

    #[inline]
    pub fn set(self, value: u64) {
        match self {
            Self::HeapAllocs => Deadline::Heap.set_count(value),
            Self::HeapBytes => HEAP_BYTES.set(value),
            Self::HeapDeadline => Deadline::Heap.restore(value),
            Self::BufferCopies => Deadline::BufferCopies.set_count(value),
            Self::CopyDeadline => Deadline::BufferCopies.restore(value),
            Self::ActiveScope => ACTIVE_SCOPE.set(value),
            Self::ArenaBase => ARENA_BASE.set(value),
            Self::ArenaWatermark => ARENA_WATERMARK.set(value),
            Self::ArenaDrops => ARENA_DROPS.set(value),
        }
    }
}

/// Two program-entry cells. Unlike `environ`, Blood's setters update these private
/// copies, not the C runtime's argument table. Native stores truncate argc to i32.
struct Args {
    argc: AtomicU32,
    argv: AtomicU64,
}

impl Args {
    const fn new() -> Self {
        Self {
            argc: AtomicU32::new(0),
            argv: AtomicU64::new(0),
        }
    }
}

static ARGS: Args = Args::new();

#[derive(Clone, Copy)]
pub enum ArgWord {
    Count,
    Vector,
}

impl ArgWord {
    #[inline]
    pub fn get(self) -> u64 {
        self.read(&ARGS)
    }

    #[inline]
    pub fn set(self, value: u64) {
        self.write(&ARGS, value);
    }

    fn read(self, state: &Args) -> u64 {
        match self {
            Self::Count => u64::from(state.argc.load(Ordering::Relaxed)),
            Self::Vector => state.argv.load(Ordering::Relaxed),
        }
    }

    fn write(self, state: &Args, value: u64) {
        match self {
            Self::Count => state.argc.store(value as u32, Ordering::Relaxed),
            Self::Vector => state.argv.store(value, Ordering::Relaxed),
        }
    }
}

/// Seed the checked program's private argument cells from the actual C entry frame,
/// before starting the program or spawning any managed worker.
pub fn init_args(argc: u64, argv: u64) {
    ArgWord::Count.set(argc);
    ArgWord::Vector.set(argv);
}

#[cfg(target_os = "macos")]
unsafe extern "C" {
    fn _NSGetEnviron() -> *mut *mut *mut core::ffi::c_char;
}

#[cfg(target_os = "linux")]
unsafe extern "C" {
    static mut environ: *mut *mut core::ffi::c_char;
}

/// Load the current libc table, not a snapshot; native environment updates can replace it.
#[cfg(any(target_os = "macos", target_os = "linux"))]
pub fn environment_address() -> u64 {
    #[cfg(target_os = "macos")]
    // SAFETY: Darwin provides a live process-wide environment cell. The checked runtime
    // serializes environment modifications with reads, just as native Blood requires.
    let table = unsafe { _NSGetEnviron().read_volatile() };
    #[cfg(target_os = "linux")]
    // SAFETY: libc provides the process-wide cell for the entire program, and the checked
    // runtime serializes environment modifications with reads. No reference is formed.
    let table = unsafe { (&raw const environ).read_volatile() };
    table.expose_provenance() as u64
}

#[cfg(test)]
mod tests {
    use super::{ArgWord, Args, Deadline, TlsWord};

    #[test]
    fn budget_frame_uses_the_same_words_as_explicit_runtime_state() {
        TlsWord::HeapAllocs.set(40);
        TlsWord::HeapDeadline.set(70);
        TlsWord::BufferCopies.set(u64::MAX - 2);
        TlsWord::CopyDeadline.set(u64::MAX - 1);

        let heap = Deadline::Heap.enter(20);
        assert_eq!(heap, 70);
        assert_eq!(TlsWord::HeapDeadline.get(), 60);
        let nested = Deadline::Heap.enter(100);
        assert_eq!(nested, 60);
        assert_eq!(TlsWord::HeapDeadline.get(), 60);

        let copies = Deadline::BufferCopies.enter(3);
        assert_eq!(copies, u64::MAX - 1);
        assert_eq!(TlsWord::CopyDeadline.get(), u64::MAX - 1);
        let nested_copies = Deadline::BufferCopies.enter(0);
        assert_eq!(nested_copies, u64::MAX - 1);
        assert_eq!(TlsWord::CopyDeadline.get(), u64::MAX - 2);
        assert_eq!(TlsWord::HeapDeadline.get(), 60);
        Deadline::BufferCopies.restore(nested_copies);
        assert_eq!(TlsWord::CopyDeadline.get(), u64::MAX - 1);
        TlsWord::HeapAllocs.set(41);
        Deadline::Heap.restore(nested);
        assert_eq!(TlsWord::HeapDeadline.get(), 60);
        Deadline::Heap.restore(heap);
        Deadline::BufferCopies.restore(copies);
        assert_eq!(TlsWord::HeapDeadline.get(), 70);
        assert_eq!(TlsWord::HeapAllocs.get(), 41);
        assert_eq!(TlsWord::BufferCopies.get(), u64::MAX - 2);
    }

    #[test]
    fn process_args_start_zero_and_use_the_native_word_widths() {
        let state = Args::new();
        assert_eq!(ArgWord::Count.read(&state), 0);
        assert_eq!(ArgWord::Vector.read(&state), 0);
        ArgWord::Count.write(&state, 0x1111_1111_ffff_ffff);
        ArgWord::Vector.write(&state, 0x1234_5678_9abc_def0);
        assert_eq!(ArgWord::Count.read(&state), u64::from(u32::MAX));
        assert_eq!(ArgWord::Vector.read(&state), 0x1234_5678_9abc_def0);
    }

    #[test]
    fn each_thread_gets_native_defaults_and_independent_state() {
        assert_eq!(TlsWord::HeapAllocs.get(), 0);
        assert_eq!(TlsWord::HeapDeadline.get(), u64::MAX);
        assert_eq!(TlsWord::CopyDeadline.get(), u64::MAX);
        TlsWord::HeapAllocs.set(3);
        TlsWord::HeapDeadline.set(7);
        std::thread::spawn(|| {
            assert_eq!(TlsWord::HeapAllocs.get(), 0);
            assert_eq!(TlsWord::HeapDeadline.get(), u64::MAX);
            TlsWord::HeapAllocs.set(8);
        })
        .join()
        .unwrap();
        assert_eq!(TlsWord::HeapAllocs.get(), 3);
        assert_eq!(TlsWord::HeapDeadline.get(), 7);
    }
}
