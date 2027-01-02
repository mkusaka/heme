//! The closed program's two-word callable value. This is not a Rust closure.

use crate::P;

#[derive(Clone, Copy)]
#[repr(C)]
pub struct FnValue {
    pub code: *const (),
    pub env: *mut (),
}

impl FnValue {
    /// Restore the thunk's Rust function-pointer type at a checked indirect call.
    /// Only generated code may call this, with the signature of the callable's BIR type.
    #[inline]
    pub fn thunk<F: Copy>(self) -> F {
        const { assert!(core::mem::size_of::<F>() == core::mem::size_of::<*const ()>()) };
        // SAFETY: The Blood verifier checks the signature and conventions of every
        // MakeFn/MakeStackFn/CallFn and callable conversion. The scheduler's job ABI
        // also carries only a checked unit thunk. Generated callers supply that exact
        // function-pointer type F, retaining or recovering exposed pointer provenance.
        unsafe { core::mem::transmute_copy(&self.code) }
    }

    /// Publish both pointer fields of a checked callable before the scheduler
    /// transports its header through integer words. This does not touch the environment.
    #[inline(always)]
    pub fn task_words(self) -> [u64; 2] {
        [
            self.code.expose_provenance() as u64,
            self.env.expose_provenance() as u64,
        ]
    }

    /// Recover the callable header from the same words. The checked capture
    /// guarantees that any referenced environment lives through dispatch.
    #[inline(always)]
    pub fn from_task_words([code, env]: [u64; 2]) -> Self {
        Self {
            code: core::ptr::with_exposed_provenance(code as usize),
            env: core::ptr::with_exposed_provenance_mut(env as usize),
        }
    }

    /// The native tuple from `RtJobParts` (only the checked `|| -> ()` type).
    /// A non-null environment is a packet with a size word immediately before it.
    #[inline(always)]
    pub fn job_parts(self) -> [u64; 3] {
        let [code, env] = self.task_words();
        let size = if self.env.is_null() {
            0
        } else {
            let header = self.env.cast::<u8>().wrapping_sub(core::mem::size_of::<u64>());
            P::from_raw(header.cast::<u64>()).read()
        };
        [code, env, size]
    }
}

/// Invoke the checked zero-argument/unit thunk transported by `RtJobParts`.
/// The program-mode scheduler adapter restores the shared arena afterward.
#[inline(always)]
pub fn invoke_packet(code: u64, env: u64) {
    let task = FnValue::from_task_words([code, env]);
    let thunk: fn(*mut ()) = task.thunk();
    thunk(task.env);
}

/// Run a native Program job and restore its arena. The no-drop fast path
/// restores just the watermark, as the native runtime does.
#[inline(always)]
pub fn run_program_job(code: u64, env: u64) {
    use crate::memory::{arena::drops, state::TlsWord};
    let watermark = TlsWord::ArenaWatermark.get();
    invoke_packet(code, env);
    if TlsWord::ArenaDrops.get() == 0 {
        TlsWord::ArenaWatermark.set(watermark);
    } else {
        drops::restore(watermark);
    }
}

/// Initialize the native task packet frame and return its payload address.
/// The native pool obtains the payload size from the word immediately before it.
/// `payload_at` and `size` come from the target's checked task-packet plan; callers
/// populate the capture cells at their recorded offsets before publishing the packet.
#[inline(always)]
pub fn task_packet_payload<const N: usize>(
    frame: P<[u8; N]>,
    payload_at: usize,
    size: u64,
) -> P<()> {
    assert!(payload_at >= 8 && payload_at <= N && size <= (N - payload_at) as u64);
    // SAFETY: The checked stack closure supplies a live writable frame of N
    // bytes. Zero is valid for each storage byte; typed fields are initialized
    // by the caller before any field read or publication.
    unsafe { frame.as_raw().cast::<u8>().write_bytes(0, N) };
    frame.project::<u64>(payload_at - 8).write(size);
    frame.project(payload_at)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Slot;

    #[test]
    fn scheduler_words_transport_callable_without_a_task_header() {
        use core::sync::atomic::{AtomicU64, Ordering};
        fn read_capture(env: *mut (), n: u64) -> u64 {
            if env.is_null() {
                n + 1
            } else {
                P::from_raw(env.cast::<u64>()).read() + n
            }
        }
        let mut capture = 29u64;
        for (env, expected) in [(core::ptr::null_mut(), 14), ((&raw mut capture).cast(), 42)] {
            let original = FnValue {
                code: read_capture as *const (),
                env,
            };
            let stored = original.task_words().map(AtomicU64::new);
            let reconstructed = FnValue::from_task_words(stored.map(|w| w.load(Ordering::Relaxed)));
            let thunk: fn(*mut (), u64) -> u64 = reconstructed.thunk();
            assert_eq!(thunk(reconstructed.env, 13), expected);
        }
    }

    #[test]
    fn callable_header_preserves_code_and_environment_words() {
        fn add_at_env(env: *mut (), value: i64) -> i64 {
            if env.is_null() { value + 1 } else { value + 2 }
        }

        let mut stack = 0u64;
        let env = (&raw mut stack).cast();
        let v = FnValue {
            code: add_at_env as *const (),
            env,
        };
        assert_eq!(
            core::mem::size_of::<FnValue>(),
            2 * core::mem::size_of::<usize>()
        );
        assert_eq!(
            core::mem::offset_of!(FnValue, env),
            core::mem::size_of::<usize>()
        );
        let thunk: fn(*mut (), i64) -> i64 = v.thunk();
        assert_eq!(thunk(v.env, 40), 42);
        assert_eq!(thunk(core::ptr::null_mut(), 40), 41);
    }

    #[test]
    fn indirect_thunk_reads_a_capture_table_and_keeps_inout_identity() {
        fn add_capture(env: *mut (), destination: P<u16>) -> u16 {
            let table = P::from_raw(env.cast::<*mut ()>());
            let captured = P::from_raw(table.read().cast::<u16>()).read();
            let previous = destination.read();
            destination.write(previous + captured);
            previous
        }

        let captured = Slot::with(5u16);
        let table = Slot::with([captured.ptr().as_raw().cast::<()>()]);
        let destination = Slot::with(7u16);
        let value = FnValue {
            code: add_capture as *const (),
            env: table.ptr().as_raw().cast(),
        };
        let call: fn(*mut (), P<u16>) -> u16 = value.thunk();
        assert_eq!(call(value.env, destination.ptr()), 7);
        assert_eq!(destination.ptr().read(), 12);
    }

    #[test]
    fn task_packet_places_its_size_immediately_before_an_aligned_payload() {
        #[derive(Clone, Copy)]
        #[repr(C, align(16))]
        struct Storage([u8; 48]);

        let frame = Slot::<Storage>::uninit();
        let bytes = frame.ptr().project::<[u8; 48]>(0);
        let payload = task_packet_payload(bytes, 16, 32);
        assert_eq!(payload.as_raw().addr(), frame.ptr().as_raw().addr() + 16);
        assert_eq!(bytes.project::<u64>(8).read(), 32);
        assert_eq!(bytes.project::<u64>(0).read(), 0);
        assert_eq!(payload.project::<[u8; 32]>(0).read(), [0; 32]);
    }

    #[test]
    fn packet_word_round_trip_invokes_the_checked_unit_thunk() {
        fn add(env: *mut ()) {
            let value = P::from_raw(env.cast::<u8>());
            value.write(value.read() + 7);
        }
        let storage = Slot::<[u8; 16]>::uninit();
        let payload = task_packet_payload(storage.ptr(), 8, 8);
        payload.project::<u8>(0).write(4);
        let task = FnValue { code: add as *const (), env: payload.as_raw() };
        let [code, env, _] = task.job_parts();
        invoke_packet(code, env);
        assert_eq!(payload.project::<u8>(0).read(), 11);
    }

    #[test]
    fn program_job_restores_empty_and_nonempty_arena_drop_chains() {
        use crate::memory::{arena::drops, state::TlsWord};
        use core::cell::Cell;

        std::thread_local! { static DROPPED: Cell<u64> = const { Cell::new(0) }; }

        #[derive(Clone, Copy)]
        struct Capture {
            node: P<[u64; 5]>,
            data: P<u8>,
        }

        fn count_drop(_: P<u8>, count: u64) {
            DROPPED.set(DROPPED.get() + count);
        }

        fn job(env: *mut ()) {
            TlsWord::ArenaWatermark.set(256);
            if !env.is_null() {
                let capture = P::from_raw(env.cast::<Capture>()).read();
                drops::link_drop(capture.node.expose_address(), 128, capture.data, 2, count_drop);
            }
        }

        let code = (job as *const ()).expose_provenance() as u64;
        assert_eq!(TlsWord::ArenaDrops.get(), 0);
        TlsWord::ArenaWatermark.set(64);
        run_program_job(code, 0);
        assert_eq!(TlsWord::ArenaWatermark.get(), 64);
        assert_eq!(TlsWord::ArenaDrops.get(), 0);
        assert_eq!(DROPPED.get(), 0);

        let data = Slot::with([1u8, 2]);
        let outer = Slot::<[u64; 5]>::uninit();
        let inner = Slot::<[u64; 5]>::uninit();
        let outer_word = outer.ptr().expose_address();
        drops::link_drop(outer_word, 16, data.ptr().project(0), 1, count_drop);
        let capture = Slot::with(Capture {
            node: inner.ptr(),
            data: data.ptr().project(0),
        });
        run_program_job(code, capture.ptr().expose_address());
        assert_eq!(TlsWord::ArenaWatermark.get(), 64);
        assert_eq!(TlsWord::ArenaDrops.get(), outer_word);
        assert_eq!(DROPPED.get(), 2);
        drops::restore(0);
        assert_eq!(DROPPED.get(), 3);
    }

    #[test]
    fn job_parts_never_reads_a_null_environment_and_uses_the_preceding_size_word() {
        fn job(_env: *mut ()) {}
        let bare = FnValue { code: job as *const (), env: core::ptr::null_mut() };
        let [code, env, size] = bare.job_parts();
        assert_eq!(code, job as *const () as usize as u64);
        assert_eq!([env, size], [0, 0]);
        let storage = Slot::<[u8; 24]>::uninit();
        let payload = task_packet_payload(storage.ptr(), 8, 16);
        let bound = FnValue { env: payload.as_raw(), ..bare };
        assert_eq!(bound.job_parts(), [code, payload.expose_address(), 16]);
    }
}
