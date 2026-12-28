//! The scopes of `std.tasks` and their cancellation on loom. Every node and every frame lies in a block that is freed as soon as Blood
//! would leave its frame, so a touch after that is an error, and a wake that is lost is a deadlock.
use crate::threads::translated::loomed::{model, settle, setup};
use crate::threads::translated::*;
use loom::thread::spawn;
use std::sync::atomic::Ordering::{Relaxed, SeqCst};

fn put<T>(value: T) -> (&'static T, u64) {
    let at = os::alloc(size_of::<T>() as u64, align_of::<T>() as u64);
    // SAFETY: new memory with room for it, which stays to the end of the run.
    unsafe {
        let p: *mut T = std::ptr::with_exposed_provenance_mut(at as usize);
        p.write(value);
        (&*p, at)
    }
}
fn gone(at: u64) {
    // SAFETY: loom looks whether somebody still has it.
    unsafe { os::free(at, 16) };
}
const NOBODY: CancelToken = CancelToken {
    cancel_addr: 0,
    parent_addr: 0,
};
fn frame(parent: CancelToken) -> (&'static ScopeFrame, u64) {
    put(det_scope_enter(parent, None, 1))
}
/// `PoolTasks.token`.
fn token(f: &ScopeFrame) -> CancelToken {
    make_cancel_token(os::address(&f.cancel_cell), scope_hub_deferred(f))
}
/// `CancelToken.wait`, with its two records in blocks.
fn wait(tok: CancelToken, word: (&'static Atomic<u32>, u64), node: (&'static CancelWaitNode, u64)) {
    if cancel_wait_register(tok, node.0) {
        loop {
            let seq = word.0.load(std::sync::atomic::Ordering::Acquire);
            if det_is_cancelled(tok) {
                break;
            }
            park_point(word.0, seq, None, 0);
        }
        cancel_wait_unregister(node.0);
    }
    assert!(det_is_cancelled(tok));
    gone(node.1);
    gone(word.1);
}
fn waiter() -> ((&'static Atomic<u32>, u64), (&'static CancelWaitNode, u64)) {
    let word = put(Atomic::<u32>::new(0));
    // SAFETY: the word stays to the end of the run.
    let node = put(cancel_wait_futex_node(unsafe { Word::of32(word.0) }));
    (word, node)
}

/// A cancel wakes who waits, wherever the wait has come to.
#[test]
fn a_cancel_wakes_who_waits() {
    model(|| {
        setup();
        let f = frame(NOBODY);
        let tok = token(f.0);
        let (word, node) = waiter();
        settle();
        let t = spawn(move || wait(tok, word, node));
        native_cancel(tok);
        t.join().unwrap();
    });
}
/// A thread that gives up while the cancel is about to wake it stays until the cancel has let go of its node.
#[test]
fn a_node_goes_only_after_its_wake() {
    model(|| {
        setup();
        let f = frame(NOBODY);
        let tok = token(f.0);
        let (word, node) = waiter();
        settle();
        let t = spawn(move || {
            if cancel_wait_register(tok, node.0) {
                cancel_wait_unregister(node.0);
            }
            gone(node.1);
            gone(word.1);
        });
        native_cancel(tok);
        t.join().unwrap();
    });
}
/// Two waits at once: the list of a hub keeps both, in whatever order they come and go.
#[test]
fn two_waits_share_a_hub() {
    model(|| {
        setup();
        let f = frame(NOBODY);
        let tok = token(f.0);
        let (a, b) = (waiter(), waiter());
        settle();
        let t = spawn(move || {
            if cancel_wait_register(tok, a.1.0) {
                cancel_wait_unregister(a.1.0);
            }
            gone(a.1.1);
            gone(a.0.1);
        });
        assert!(cancel_wait_register(tok, b.1.0));
        t.join().unwrap();
        native_cancel(tok);
        assert!(b.0.0.load(Relaxed) == 1);
        cancel_wait_unregister(b.1.0);
        gone(b.1.1);
    });
}
/// A scope opens inside of another one while that is cancelled, and a wait in the inner one hears of it.
#[test]
fn a_cancel_reaches_a_scope_that_is_just_linked() {
    model(|| {
        setup();
        let outer = frame(NOBODY);
        let tok = token(outer.0);
        let inner = frame(tok);
        let (word, node) = waiter();
        settle();
        let t = spawn(move || {
            let tok = token(inner.0);
            wait(tok, word, node);
            inner.0.cancel_cell.store(SCOPE_CANCELLED, SeqCst);
            // SAFETY: the frame is there until `gone`.
            native_cancel_hub_fire_at(unsafe { Hub::of(&inner.0.hub) });
            retire_cancel_hub(&inner.0.hub);
            gone(inner.1);
        });
        native_cancel(tok);
        t.join().unwrap();
    });
}
/// Two scopes in one parent come and go, on two threads. The list of the parent is empty after that.
#[test]
fn two_scopes_come_and_go() {
    model(|| {
        setup();
        let outer = frame(NOBODY);
        let tok = token(outer.0);
        let (a, b) = (frame(tok), frame(tok));
        settle();
        let live = |f: (&'static ScopeFrame, u64)| {
            scope_task_cancel_key(f.0);
            retire_cancel_hub(&f.0.hub);
            gone(f.1);
        };
        let t = spawn(move || live(a));
        live(b);
        t.join().unwrap();
        assert!(outer.0.hub.inner.children.load(Relaxed) == 0);
    });
}
/// A hub that nobody has linked yet is linked by a worker while the owner of the scope closes it: it is on no list afterwards.
#[test]
fn a_scope_closes_while_a_worker_links_it() {
    model(|| {
        setup();
        let outer = frame(NOBODY);
        let inner = frame(token(outer.0));
        let key = pool_task_cancel_key(inner.0);
        settle();
        let t =
            spawn(move || cancel_hub_ensure_linked(cancel_token_hub(make_cancel_token(key, 0))));
        retire_cancel_hub(&inner.0.hub);
        t.join().unwrap();
        assert!(outer.0.hub.inner.children.load(Relaxed) == 0);
        assert!(inner.0.hub.inner.linked.load(Relaxed) == HUB_UNINIT);
    });
}
/// A task cancels the inner scope while the outer one is cancelled from elsewhere: who waits is woken once or twice, but wakes.
#[test]
fn two_cancels_at_once() {
    model(|| {
        setup();
        let outer = frame(NOBODY);
        let tok = token(outer.0);
        let inner = frame(tok);
        let mine = token(inner.0);
        let (word, node) = waiter();
        assert!(cancel_wait_register(mine, node.0));
        settle();
        let t = spawn(move || native_cancel(mine));
        let u = spawn(move || native_cancel(tok));
        loop {
            let seq = word.0.load(std::sync::atomic::Ordering::Acquire);
            if det_is_cancelled(mine) {
                break;
            }
            park_point(word.0, seq, None, 0);
        }
        cancel_wait_unregister(node.0);
        gone(node.1);
        gone(word.1);
        t.join().unwrap();
        u.join().unwrap();
    });
}
/// `park_cancel` looks at the scope before it goes on the list and not after it, so the list itself has to say that it came too late.
#[test]
fn a_park_in_a_scope_ends_with_it() {
    model(|| {
        setup();
        let f = frame(NOBODY);
        let tok = token(f.0);
        let word = put(Atomic::<u32>::new(0));
        settle();
        let t = spawn(move || {
            exchange_scope(Some(tok));
            // SAFETY: the word stays to the end of the run.
            park_cancel(unsafe { Word::of32(word.0) }, 0, None);
            assert!(det_is_cancelled(tok));
        });
        native_cancel(tok);
        t.join().unwrap();
    });
}
