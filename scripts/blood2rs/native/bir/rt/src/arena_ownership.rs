//! In-arena destructor records. Callers supply the shared native TLS words.

use crate::P;

/// The 64-bit native drop record has five words. The last word names a generated
/// Rust drop loop, which is used only by the converted arena lifecycle.
#[repr(C)]
#[derive(Clone, Copy)]
struct Node {
    previous: u64,
    watermark: u64,
    payload: P<()>,
    len: u64,
    drop_items: fn(P<()>, u64),
}

pub const NODE_BYTES: u64 = 40;
pub const NODE_ALIGN: u64 = 8;
const _: () = {
    assert!(core::mem::size_of::<Node>() as u64 == NODE_BYTES);
    assert!(core::mem::align_of::<Node>() as u64 == NODE_ALIGN);
};

/// Append a record in caller-allocated arena storage and return its head word.
/// The checked allocator reserves this record before allocating its element span.
pub fn link_drop(
    node: u64,
    previous: u64,
    watermark: u64,
    payload: P<()>,
    len: u64,
    drop_items: fn(P<()>, u64),
) -> u64 {
    P::<Node>::from_address(node).write(Node {
        previous,
        watermark,
        payload,
        len,
        drop_items,
    });
    node
}

/// Pop newer records in LIFO order. Unlink before calling the disposer and leave
/// the original watermark in place throughout disposal, just like native BIR.
/// Reading the head again after each callback preserves nested arena activity.
pub fn restore(
    watermark: u64,
    get_head: impl Fn() -> u64,
    set_head: impl Fn(u64),
    set_watermark: impl FnOnce(u64),
) {
    loop {
        let head = get_head();
        if head == 0 {
            break;
        }
        let node = P::<Node>::from_address(head).read();
        if node.watermark < watermark {
            break;
        }
        set_head(node.previous);
        (node.drop_items)(node.payload, node.len);
    }
    set_watermark(watermark);
}

#[cfg(test)]
mod tests {
    use super::{Node, link_drop, restore};
    use crate::{P, Slot};
    use core::cell::Cell;

    thread_local! {
        static HEAD: Cell<u64> = const { Cell::new(0) };
        static WATERMARK: Cell<u64> = const { Cell::new(0) };
        static ORDER: Cell<u64> = const { Cell::new(0) };
    }

    fn drop_items(_: P<()>, len: u64) {
        assert_eq!(WATERMARK.get(), 144);
        if len == 2 {
            assert_ne!(HEAD.get(), 0);
        } else {
            assert_eq!(HEAD.get(), 0);
        }
        ORDER.set(ORDER.get() * 10 + len);
    }

    #[test]
    fn restore_pops_equal_watermarks_and_publishes_head_before_destructors() {
        let first = Slot::<Node>::uninit();
        let second = Slot::<Node>::uninit();
        let data = P::from_raw(core::ptr::null_mut());
        let a = link_drop(first.ptr().expose_address(), 0, 16, data, 1, drop_items);
        let b = link_drop(second.ptr().expose_address(), a, 32, data, 2, drop_items);
        HEAD.set(b);
        WATERMARK.set(144);
        restore(32, || HEAD.get(), |v| HEAD.set(v), |v| WATERMARK.set(v));
        assert_eq!(HEAD.get(), a);
        assert_eq!(WATERMARK.get(), 32);
        assert_eq!(ORDER.get(), 2);
        WATERMARK.set(144);
        restore(0, || HEAD.get(), |v| HEAD.set(v), |v| WATERMARK.set(v));
        assert_eq!(HEAD.get(), 0);
        assert_eq!(WATERMARK.get(), 0);
        assert_eq!(ORDER.get(), 21);
    }
}
