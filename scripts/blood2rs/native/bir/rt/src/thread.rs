//! Native thread-local identity and thread-exit registration.
use core::cell::Cell;

#[cfg(any(target_os = "macos", target_os = "linux", target_os = "android"))]
#[path = "thread_exit.rs"]
pub mod exit;

#[repr(C, align(16))]
struct ThreadId(Cell<u8>);

std::thread_local! {
    static IDENTITY: ThreadId = const { ThreadId(Cell::new(0)) };
}

/// The address of a TLS byte, unique among concurrently live threads, but not
/// required to be distinct from the address of a thread that has already exited.
#[inline]
pub fn current_id() -> u64 {
    IDENTITY.with(|id| id.0.as_ptr().expose_provenance() as u64)
}

/// Return the checked task packet's scheduler words. The packet constructor puts
/// the payload size one word before any non-null environment pointer.
pub fn task_packet_words(job: crate::calls::FnValue) -> (u64, u64, u64) {
    let size = if job.env.is_null() {
        0
    } else {
        let word = job.env.cast::<u8>().wrapping_sub(8).cast::<u64>();
        // SAFETY: RtJobParts applies to a checked task packet, whose live address
        // points eight bytes past its aligned, initialized native size word.
        unsafe { word.read() }
    };
    (
        job.code.expose_provenance() as u64,
        job.env.expose_provenance() as u64,
        size,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        Slot,
        calls::{FnValue, task_packet_payload},
    };

    #[test]
    fn scheduler_words_read_only_a_present_task_packet_header() {
        fn job(_: *mut ()) {}
        let code = job as *const ();
        let empty = FnValue {
            code,
            env: core::ptr::null_mut(),
        };
        assert_eq!(task_packet_words(empty), (code.addr() as u64, 0, 0));
        let frame = Slot::<[u64; 3]>::uninit();
        let env = task_packet_payload(frame.ptr().project::<[u8; 24]>(0), 8, 16).as_raw();
        let packet = FnValue { code, env };
        assert_eq!(
            task_packet_words(packet),
            (code.addr() as u64, env.addr() as u64, 16)
        );
    }
}
