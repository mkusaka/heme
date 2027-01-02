//! Per-thread scalar and address-word cells shared by the checked runtime and budget operations.
use core::cell::Cell;

macro_rules! cells {
    ($($cell:ident = $initial:expr),+ $(,)?) => {
        std::thread_local! {
            $(static $cell: Cell<u64> = const { Cell::new($initial) };)+
        }
    };
}

cells! {
    HEAP_ALLOCS = 0,
    HEAP_BYTES = 0,
    HEAP_DEADLINE = u64::MAX,
    BUFFER_COPIES = 0,
    COPY_DEADLINE = u64::MAX,
    ACTIVE_SCOPE = 0,
}

/// The TLS runtime words for which no special entry or teardown action is needed.
#[derive(Clone, Copy)]
pub enum TlsWord {
    HeapAllocs,
    HeapBytes,
    HeapDeadline,
    BufferCopies,
    CopyDeadline,
    ActiveScope,
}

impl TlsWord {
    #[inline]
    fn cell(self) -> &'static std::thread::LocalKey<Cell<u64>> {
        match self {
            Self::HeapAllocs => &HEAP_ALLOCS,
            Self::HeapBytes => &HEAP_BYTES,
            Self::HeapDeadline => &HEAP_DEADLINE,
            Self::BufferCopies => &BUFFER_COPIES,
            Self::CopyDeadline => &COPY_DEADLINE,
            Self::ActiveScope => &ACTIVE_SCOPE,
        }
    }

    #[inline]
    pub fn get(self) -> u64 {
        self.cell().get()
    }

    #[inline]
    pub fn set(self, value: u64) {
        self.cell().set(value);
    }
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
    use super::TlsWord;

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
