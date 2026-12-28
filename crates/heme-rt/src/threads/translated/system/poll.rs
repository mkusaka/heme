//! The wake of a wait for descriptors whose scope was cancelled. These functions are those of `made`, which has them for tests only,
//! because nothing but this runtime cancels such a wait.
use crate as rt;
use crate::made::types::*;
use crate::*;

fn eventfd_write(fd: i32, value: EventFdBuf) -> Result<i64, Errno> {
    // SAFETY: `value` is readable for its size.
    let n = unsafe {
        libc::write(
            fd,
            std::ptr::from_ref(&value).cast(),
            size_of::<EventFdBuf>(),
        )
    };
    if n < 0 {
        Err(Errno {
            code: super::os::errno(0),
        })
    } else {
        Ok(n as i64)
    }
}
const WAKE_INFLIGHT_ONE: u64 = 8;

const NOTE_TRIGGER: u32 = 16777216;

/// Ends a [[std.sys.Poll.Live]] wait whose task scope was cancelled: `std.tasks` calls it from a
/// native cancel for the wait node armed on that scope, while the waiting thread still holds the
/// queue (its wait has not returned, so the cell is alive). Sets `WAKE_FLAG_CANCEL` and signals the
/// kernel channel through the same in-flight barrier as [[std.sys.Waker.wake]], but never sets
/// `WAKE_STATE_PENDING`, so the wait returns early and reports no event for it ([[wake_consume]]).
pub(crate) fn poll_cancel_wake(cell: u64) {
    let _ = rt::rt::atomic_fetch_or_at::<u32>(
        cell + rt::sys::WAKE_OFF_FLAGS,
        rt::sys::WAKE_FLAG_CANCEL,
        rt::sync::Ordering::SeqCst,
    );
    let kind: u32 = rt::sys::wake_cell_kind(cell);
    if kind == rt::sys::WAKE_KIND_MOCK {
        return;
    }
    let st_addr: u64 = cell + rt::sys::WAKE_OFF_STATE;
    let live: bool = loop {
        let cur: u64 = rt::rt::atomic_load_at::<u64>(st_addr, rt::sync::Ordering::Acquire);
        if (cur & rt::sys::WAKE_STATE_CLOSED) != 0 {
            break false;
        }
        let (_, ok) = rt::rt::atomic_cas_at::<u64>(
            st_addr,
            cur,
            cur + WAKE_INFLIGHT_ONE,
            rt::sync::Ordering::AcqRel,
            rt::sync::Ordering::Acquire,
        );
        if ok {
            break true;
        }
    };
    if !live {
        return;
    }
    let _ = wake_trigger(cell, kind);
    wake_end_inflight(cell);
}

/// Finishes an in-flight kernel wake syscall; wakes `Poll.close` if it is draining the barrier.
fn wake_end_inflight(cell: u64) {
    let prev: u64 = rt::rt::atomic_fetch_sub_at::<u64>(
        cell + rt::sys::WAKE_OFF_STATE,
        WAKE_INFLIGHT_ONE,
        rt::sync::Ordering::SeqCst,
    );
    let next: u64 = prev - WAKE_INFLIGHT_ONE;
    if (next & rt::sys::WAKE_STATE_CLOSED) != 0 && (next & rt::sys::WAKE_INFLIGHT_MASK) == 0 {
        rt::rt::atomic_store_at::<u32>(
            cell + rt::sys::WAKE_OFF_CLOSE_WAIT,
            0,
            rt::sync::Ordering::SeqCst,
        );
        rt::rt::wake_all_u32(cell + rt::sys::WAKE_OFF_CLOSE_WAIT);
    }
}

/// The kernel half of a wake: one `eventfd` write, `EVFILT_USER` trigger or loopback byte.
fn wake_trigger(cell: u64, kind: u32) -> bool {
    if kind == rt::sys::WAKE_KIND_EVENTFD && cfg!(target_os = "linux") {
        return linux_trigger_eventfd(rt::sys::wake_cell_fd(cell));
    }
    if kind == rt::sys::WAKE_KIND_KQUEUE && cfg!(target_os = "macos") {
        return darwin_trigger_wake(
            rt::sys::wake_cell_fd(cell),
            Token {
                raw: rt::sys::wake_cell_token(cell),
            },
        );
    }
    false
}

/// Triggers the registered Darwin `EVFILT_USER` wake knote, retrying `EINTR`.
fn darwin_trigger_wake(kq: i32, token: Token) -> bool {
    let ch: Kevent64 = darwin_wake_trigger_change(token);
    loop {
        let c: i32 = rt::darwin_kevent_one(kq, ch);
        if c != libc::EINTR {
            break c == 0;
        }
    }
}

/// Darwin `Kevent64` change triggering the registered `EVFILT_USER` wake knote cross-thread.
fn darwin_wake_trigger_change(token: Token) -> Kevent64 {
    Kevent64 {
        ident: rt::sys::WAKE_KQUEUE_IDENT,
        filter: rt::os::EVFILT_USER,
        flags: 0,
        fflags: NOTE_TRIGGER,
        data: 0,
        udata: token.raw,
        ext: [0u64; 2],
    }
}

/// Writes `1u64` to Linux `eventfd` `efd` from the stack, retrying `EINTR` and treating `EAGAIN`
/// (counter already saturated at `u64::MAX - 1`, so already readable) as success.
fn linux_trigger_eventfd(efd: i32) -> bool {
    if !cfg!(target_os = "linux") {
        return false;
    }
    let one = EventFdBuf { value: 1 };
    loop {
        let sent = match 'try_2: {
            Ok((match eventfd_write(efd, one) {
                Ok(v) => v,
                Err(e) => break 'try_2 Err(e),
            }) == 8)
        } {
            Ok(v) => v,
            Err(Errno { code }) => {
                if code == libc::EINTR {
                    continue;
                }
                code == libc::EAGAIN
            }
        };
        break sent;
    }
}
