//! Native five-word arena drop chain. Element destruction is the generated checked glue.
use crate::{P, memory::state::TlsWord};
use core::mem::{align_of, size_of};

/// Contract between a checked arena allocation and its moved element cleanup.
pub type DropSlice = fn(P<u8>, u64);

#[repr(C)]
#[derive(Clone, Copy)]
struct DropNode {
    previous: u64,
    watermark: u64,
    data: P<u8>,
    len: u64,
    drop_slice: DropSlice,
}

pub const NODE_BYTES: u64 = 40;
pub const NODE_ALIGN: u64 = 8;
const _: () = {
    assert!(size_of::<DropNode>() as u64 == NODE_BYTES);
    assert!(align_of::<DropNode>() as u64 == NODE_ALIGN);
};

/// Publish a node allocated in the current arena, after all its elements have initialized.
pub fn link_drop(node: u64, watermark: u64, data: P<u8>, len: u64, drop_slice: DropSlice) {
    P::<DropNode>::from_address(node).write(DropNode {
        previous: TlsWord::ArenaDrops.get(),
        watermark,
        data,
        len,
        drop_slice,
    });
    TlsWord::ArenaDrops.set(node);
}

/// Pop entries with saved watermarks at or above the requested watermark. Unlink each
/// entry before invoking its destructor: checked cleanup can itself enter an arena scope.
pub fn restore(watermark: u64) {
    loop {
        let head = TlsWord::ArenaDrops.get();
        if head == 0 {
            break;
        }
        let node = P::<DropNode>::from_address(head);
        if node
            .project::<u64>(core::mem::offset_of!(DropNode, watermark))
            .read()
            < watermark
        {
            break;
        }
        let entry = node.read();
        TlsWord::ArenaDrops.set(entry.previous);
        (entry.drop_slice)(entry.data, entry.len);
    }
    TlsWord::ArenaWatermark.set(watermark);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Slot;
    use core::cell::Cell;

    std::thread_local! { static SEEN: Cell<u64> = const { Cell::new(0) }; }

    fn record(data: P<u8>, len: u64) {
        assert_eq!(len, 1);
        SEEN.set(SEEN.get() * 10 + u64::from(data.read()));
    }

    fn drop_inner(data: P<u8>, len: u64) {
        let outer = P::<DropNode>::from_address(TlsWord::ArenaDrops.get());
        assert_eq!(outer.read().watermark, 4);
        record(data, len);
    }

    #[test]
    fn restores_only_the_requested_marks_and_pops_before_running_cleanup() {
        let inner = Slot::<DropNode>::uninit();
        let outer = Slot::<DropNode>::uninit();
        let mut one = 1;
        let mut two = 2;
        assert_eq!(TlsWord::ArenaDrops.get(), 0);
        link_drop(
            outer.ptr().expose_address(),
            4,
            P::from_raw(&mut one),
            1,
            record,
        );
        link_drop(
            inner.ptr().expose_address(),
            8,
            P::from_raw(&mut two),
            1,
            drop_inner,
        );
        restore(8);
        assert_eq!(SEEN.get(), 2);
        assert_eq!(TlsWord::ArenaDrops.get(), outer.ptr().expose_address());
        assert_eq!(TlsWord::ArenaWatermark.get(), 8);
        restore(4);
        assert_eq!(SEEN.get(), 21);
        assert_eq!(TlsWord::ArenaDrops.get(), 0);
        assert_eq!(TlsWord::ArenaWatermark.get(), 4);
        restore(0);
    }
}
